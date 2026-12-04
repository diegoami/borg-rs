"""Compare internal Borg world observations on two fixed replay cases."""

import argparse
from collections import Counter
from hashlib import sha256
from pathlib import Path
import json
import os
import subprocess

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("--donor", type=Path, required=True, help="Source root of the staged Rust donor.")
parser.add_argument("--candidate", type=Path, required=True, help="Source root of the staged Track R candidate.")
parser.add_argument("--save-root", type=Path, required=True, help="Root of the saved seed-602 control.")
parser.add_argument("--output", type=Path, required=True, help="New directory for build and replay receipts.")
args = parser.parse_args()
donor = args.donor.resolve()
candidate = args.candidate.resolve()
save_root = args.save_root.resolve()
output = args.output.resolve()
instrumentation = Path(__file__).with_name('observation_world.rs').read_text()
read_instrumentation = Path(__file__).with_name('observation_reads.rs').read_text()
read_kinds = (
    "terminal", "cave", "grid", "player", "pack", "equipment", "quiver", "stock",
    "inventory_notice", "home_notice", "clear_reactions",
)
hooks = {
    "engine.rs": {
        "pub fn term_geometry()": 'fixture_read(FixtureRead::Terminal, []);',
        "pub fn cave_size()": 'fixture_read(FixtureRead::Cave, []);',
        "pub fn map_info(x: i32, y: i32)": 'fixture_read(FixtureRead::Grid, [i64::from(x), i64::from(y)]);',
        "pub fn player_notice()": 'fixture_read(FixtureRead::Player, []);',
        "pub fn inven_object(": 'fixture_read(FixtureRead::Pack, [i as i64]);',
        "pub fn equip_object(": 'fixture_read(FixtureRead::Equipment, [i as i64]);',
        "pub fn quiver_object(": 'fixture_read(FixtureRead::Quiver, [i as i64]);',
        "pub fn store_stock(": 'fixture_read(FixtureRead::Stock, [store as i64]);',
    },
    "borg_trait.rs": {"pub fn borg_notice(": 'crate::engine::fixture_inventory_notice(st, notice_swap);'},
    "borg_home_notice.rs": {
        "pub fn borg_notice_home(": 'crate::engine::fixture_home_notice(st, in_item, no_items);',
    },
    "borg_messages_react.rs": {
        "pub fn borg_clear_reactions(": 'crate::engine::fixture_message_clear(st, false);',
    },
}


def build_identity(source):
    path = source / 'build/rust/BUILD_ID'
    return dict(line.split('=', 1) for line in path.read_text().splitlines() if '=' in line)

baseline_ids = {name: build_identity(path) for name, path in (('donor', donor), ('candidate', candidate))}
if baseline_ids['donor'].get('port_commit') != 'a4ccd0db06a35f680074a6a0218f1c5ab18285bf':
    raise ValueError('baseline is not the pinned Rust donor')
if baseline_ids['candidate'].get('upstream_commit') != baseline_ids['donor'].get('upstream_commit'):
    raise ValueError('baseline Angband revisions differ')
save = save_root / 'final.save'
if not save.is_file():
    raise ValueError(f'{save}: expected the living seed-602 control')
output.mkdir(parents=True)


def instrument(label, baseline):
    source = output / label
    subprocess.run(['git', 'clone', '--shared', '--quiet', str(baseline), str(source)], check=True)
    update = source / 'borg-rs/src/borg_update.rs'
    code = update.read_text()
    begin = code.index('pub fn borg_update(')
    finish = code.index('fn expire_kills(')
    at = code.rfind('    st.borg.goal.g = st.borg.c;', begin, finish)
    if at == -1:
        raise ValueError(f'{label}: cannot find end-of-update anchor')
    anchor = code.index('\n}', at)
    code = code[:anchor] + """
    if std::env::var_os("BORG_TRACK_R_WORLD_TRACE").is_some() {
        track_r_world_trace(st);
    }""" + code[anchor:] + '\n' + instrumentation
    clear = '    st.msgs.len = 0;'
    if code.count(clear) != 1:
        raise ValueError(f"{label}: expected exactly one inline message reset")
    code = code.replace(clear, '    engine::fixture_message_clear(st, true);\n' + clear)
    update.write_text(code)
    for name, entries in hooks.items():
        path = source / 'borg-rs/src' / name
        code = path.read_text()
        for signature, hook in entries.items():
            if code.count(signature) != 1:
                raise ValueError(f"{label}: expected exactly one hook for {signature}")
            brace = code.index('{', code.index(signature))
            code = code[:brace + 1] + '\n    ' + hook + code[brace + 1:]
        if name == 'engine.rs':
            code += '\n' + read_instrumentation
        path.write_text(code)
    patch = subprocess.check_output(['git', 'diff', '--', 'borg-rs/src'], cwd=source)
    (output / f'{label}-instrumentation.patch').write_bytes(patch)
    env = dict(os.environ, BORG_IMPL='rust')
    with (output / f'{label}-build.log').open('w') as log:
        subprocess.run(['bash', 'harness/build.sh'], cwd=source, env=env, stdout=log, stderr=subprocess.STDOUT, check=True)
    return source

def replay(source, label, mode, save):
    directory = output / save / label
    directory.parent.mkdir(exist_ok=True)
    flags = 'menu,key-limit=4500'
    env = {
        'PATH': os.environ['PATH'],
        'BORG_IMPL': 'rust',
        'BORG_SHADOW': mode,
        'BORG_TRACK_R_WORLD_TRACE': '1',
        'BORGH_DATA_ROOT': str(source / 'angband/lib'),
        'RUN_TIMEOUT_SECONDS': '180',
    }
    if save == 'saved':
        flags = 'menu,keep-load-rng,save=final.save,key-limit=4500'
        env['SAVE_ROOT'] = str(save_root)
    subprocess.run(['bash', 'harness/run.sh', str(directory), '602', '0', '0', '22000',
                    flags, '--', '-exact-turns'], cwd=source, env=env, check=True)
    process = json.loads((directory / 'process.json').read_text())
    executable = source / 'build/rust/game/angband'
    binary_sha = sha256(executable.read_bytes()).hexdigest()
    if any(process[f'executable_sha256_{phase}'] != binary_sha for phase in ('before', 'after')):
        raise ValueError(f'{directory}: replay did not use the rebuilt executable')
    raw = (directory / 'stderr.log').read_bytes().splitlines()
    trace = [line.split()[1:] for line in raw if line.startswith(b'track-r-world ')]
    reads = [line.split()[1:] for line in raw if line.startswith(b'track-r-reads ')]
    if not trace or len(trace) != len(reads) or any(len(row) != 1 + len(read_kinds) for row in reads):
        raise ValueError(f'{directory}: incomplete observation or read trace')
    fields = ['grid', 'monsters', 'objects', 'inventory', 'detections', 'uniques', 'player', 'shops']
    deltas = Counter()
    for prev, current in zip(trace, trace[1:]):
        if prev[1] != current[1]:
            deltas['depth_transitions'] += 1
        else:
            for index, field in enumerate(('monsters', 'objects'), 8 + len(fields)):
                if int(current[index]) < int(prev[index]):
                    deltas[f'{field}_decreased_on_same_depth'] += 1
        for index, field in enumerate(fields, 8):
            if prev[index] != current[index]:
                deltas[field] += 1
    return trace, reads, directory, deltas

def trial_counts(directory):
    trials = {"wear_trial", "trade_trial"}
    counts = Counter()
    with (directory / 'track-r-effects.jsonl').open() as stream:
        for line in stream:
            event = json.loads(line)["event"]
            if event in trials:
                counts[event] += 1
    if counts.keys() != trials:
        raise ValueError(f"{directory}: did not exercise both wear and trade trials")
    return dict(counts)


sources = {name: instrument(name, root) for name, root in (('donor', donor), ('candidate', candidate))}
report = {
    'pin': {
        'rust_donor': baseline_ids['donor']['port_commit'],
        'track_r_candidate': baseline_ids['candidate']['port_commit'],
        'angband': baseline_ids['donor']['upstream_commit'],
        'instrumentation_sha256': sha256((instrumentation + read_instrumentation).encode()).hexdigest(),
        'save_sha256': sha256(save.read_bytes()).hexdigest(),
        'patch_sha256': {
            label: sha256((output / f'{label}-instrumentation.patch').read_bytes()).hexdigest()
            for label in sources
        },
    }
}
read_totals = Counter()
modes = ('check', 'switch', 'full') if os.environ.get('TRACK_R_FULL_REPLAY') == '1' else ('check', 'switch')
for case in ('fresh', 'saved'):
    native, native_reads, directory, deltas = replay(sources['donor'], 'native', 'off', case)
    trials_by_mode = {}
    for mode in modes:
        actual, actual_reads, current, _ = replay(sources['candidate'], mode, mode, case)
        trials_by_mode[mode] = trial_counts(current)
        for index, (before, after) in enumerate(zip(native, actual)):
            if before != after:
                raise ValueError(f'{case}/{mode} first differing update {index}: {before} != {after}')
        if len(native) != len(actual):
            raise ValueError(f'{case}/{mode} different observation sequence lengths')
        for index, (before, after) in enumerate(zip(native_reads, actual_reads, strict=True)):
            if before != after:
                raise ValueError(f'{case}/{mode} first differing ordered reads {index}: {before} != {after}')
        for stream in ('keys.log', 'state.log', 'messages.log'):
            if (directory / stream).read_bytes() != (current / stream).read_bytes():
                raise ValueError(f'{case}/{mode} differing {stream}')
    if any(trials != trials_by_mode['check'] for trials in trials_by_mode.values()):
        raise ValueError(f'{case}: different wear or trade trial counts between modes')
    for required in ('depth_transitions', 'monsters_decreased_on_same_depth', 'objects_decreased_on_same_depth'):
        if not deltas[required]:
            raise ValueError(f'{case}: no observations for {required}')
    read_counts = Counter()
    for row in native_reads:
        read_counts.update(dict(zip(read_kinds, map(int, row[1:]), strict=True)))
    read_totals.update(read_counts)
    report[case] = {
        'updates': len(native),
        'depths': sorted({int(row[1]) for row in native}),
        'deltas': dict(deltas),
        'trace_sha256': sha256(b'\n'.join(b' '.join(line) for line in native)).hexdigest(),
        'read_counts': dict(read_counts),
        'candidate_trial_effects': trials_by_mode['check'],
        'ordered_reads_sha256': sha256(b'\n'.join(b' '.join(line) for line in native_reads)).hexdigest(),
    }
for kind in read_kinds:
    if not read_totals[kind]:
        raise ValueError(f'no ordered observations for {kind}')
print(json.dumps(report, indent=2))
(output / 'world-receipt.json').write_text(json.dumps(report, indent=2) + '\n')
