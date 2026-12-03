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
    update.write_text(code)
    patch = subprocess.check_output(['git', 'diff', '--', str(update.relative_to(source))], cwd=source)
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
    if not trace:
        raise ValueError(f'{directory}: no observation traces')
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
    return trace, directory, deltas

sources = {name: instrument(name, root) for name, root in (('donor', donor), ('candidate', candidate))}
report = {
    'pin': {
        'rust_donor': baseline_ids['donor']['port_commit'],
        'track_r_candidate': baseline_ids['candidate']['port_commit'],
        'angband': baseline_ids['donor']['upstream_commit'],
        'instrumentation_sha256': sha256(instrumentation.encode()).hexdigest(),
        'save_sha256': sha256(save.read_bytes()).hexdigest(),
    }
}
for case in ('fresh', 'saved'):
    native, directory, deltas = replay(sources['donor'], 'native', 'off', case)
    for mode in ('check', 'switch'):
        actual, current, _ = replay(sources['candidate'], mode, mode, case)
        for index, (before, after) in enumerate(zip(native, actual)):
            if before != after:
                raise ValueError(f'{case}/{mode} first differing update {index}: {before} != {after}')
        if len(native) != len(actual):
            raise ValueError(f'{case}/{mode} different observation sequence lengths')
        for stream in ('keys.log', 'state.log', 'messages.log'):
            if (directory / stream).read_bytes() != (current / stream).read_bytes():
                raise ValueError(f'{case}/{mode} differing {stream}')
    for required in ('depth_transitions', 'monsters_decreased_on_same_depth', 'objects_decreased_on_same_depth'):
        if not deltas[required]:
            raise ValueError(f'{case}: no observations for {required}')
    report[case] = {
        'updates': len(native),
        'depths': sorted({int(row[1]) for row in native}),
        'deltas': dict(deltas),
        'trace_sha256': sha256(b'\n'.join(b' '.join(line) for line in native)).hexdigest(),
    }
print(json.dumps(report, indent=2))
(output / 'world-receipt.json').write_text(json.dumps(report, indent=2) + '\n')
