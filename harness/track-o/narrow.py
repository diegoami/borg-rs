#!/usr/bin/env python3
"""Narrow every `&mut BorgState` parameter the compiler accepts as `&BorgState`.

Fixpoint: narrow all candidates, then revert the function enclosing each
compiler error (or the fn item an error names), until every configuration
compiles. Only signatures change; the compiler proves the result.
usage (from borg-rs/): python3 ../harness/track-o/narrow.py src [--only a.rs,b.rs]
"""
import json, re, subprocess, sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parent))
import ratchet

SRC = Path(sys.argv[1]).resolve()
ONLY = None
if '--only' in sys.argv:
    ONLY = set(sys.argv[sys.argv.index('--only') + 1].split(','))
MUT = re.compile(r'(\b\w+\s*:\s*)&\s*mut\s+((?:crate::state::)?BorgState)\b')
CONFIGS = [
    ['cargo', 'check', '--release', '--message-format=json', '--features', 'vanilla-angband'],
    ['cargo', 'check', '--release', '--message-format=json'],
    ['cargo', 'check', '--release', '--tests', '--message-format=json', '--features', 'vanilla-angband'],
    ['cargo', 'check', '--release', '--tests', '--message-format=json'],
    # Test-only features compile code that the others leave out.
    ['cargo', 'check', '--release', '--tests', '--message-format=json', '--features', 'test-town-review'],
    ['cargo', 'check', '--release', '--tests', '--message-format=json', '--features', 'test-force-nested'],
]

orig = {p: p.read_text() for p in SRC.rglob('*.rs')}


def candidates(path, text):
    code = ratchet.blank(text)
    out = []
    seen = {}
    for f in ratchet.functions(text, code):
        sig_start = f.start - len(f.signature)
        params_end = code.find('->', sig_start, f.start)
        params_end = f.start if params_end < 0 else params_end
        k = seen.get(f.name, 0)
        seen[f.name] = k + 1
        if MUT.search(code[sig_start:params_end]):
            out.append(((path, f.name, k), sig_start, params_end))
    return out


cands = {}
for p, t in orig.items():
    if ONLY and p.name not in ONLY:
        continue
    for key, a, b in candidates(p, t):
        cands[key] = True  # True = narrowed


def render(path):
    text = orig[path]
    pieces = []
    last = 0
    for key, a, b in candidates(path, text):
        if cands.get(key):
            pieces.append(text[last:a])
            pieces.append(MUT.sub(r'\1&\2', text[a:b]))
            last = b
    pieces.append(text[last:])
    return ''.join(pieces)


def write_all():
    for p in orig:
        new = render(p)
        if p.read_text() != new:
            p.write_text(new)


def enclosing_key(path, line):
    text = path.read_text()
    code = ratchet.blank(text)
    # offset of line start
    off = 0
    for _ in range(line - 1):
        off = code.index('\n', off) + 1
    off = code.find('\n', off) - 1  # the end of the line: a signature line counts
    best = None
    seen = {}
    keyed = []
    for f in ratchet.functions(text, code):
        k = seen.get(f.name, 0)
        seen[f.name] = k + 1
        sig_start = f.start - len(f.signature)
        keyed.append(((path, f.name, k), sig_start, f.end))
    for key, a, b in keyed:
        if a <= off < b and (best is None or a > best[1]):
            best = (key, a)
    return best[0] if best else None


def keys_named(name):
    return [k for k in cands if k[1] == name and cands[k]]


for it in range(200):
    write_all()
    errors = []
    for cfg in CONFIGS:
        r = subprocess.run(cfg, capture_output=True, text=True)
        for line in r.stdout.splitlines():
            try:
                m = json.loads(line)
            except ValueError:
                continue
            if m.get('reason') != 'compiler-message':
                continue
            msg = m['message']
            if msg['level'] != 'error':
                continue
            errors.append(msg)
        if errors:
            break
    if not errors:
        print(f'fixpoint after {it} iterations')
        break
    reverted = set()
    for msg in errors:
        rendered = msg.get('rendered') or ''
        named = [n.split('::')[-1] for n in re.findall(r'fn\([^)]*\)[^{`\n]*\{([\w:]+)\}', rendered)]
        hit = False
        for n in set(named):
            for k in keys_named(n):
                reverted.add(k); hit = True
        for sp in msg['spans']:
            if not sp['is_primary']:
                continue
            path = (Path.cwd().parent / sp['file_name']).resolve()
            if path not in orig:
                continue
            k = enclosing_key(path, sp['line_start'])
            if k and cands.get(k):
                reverted.add(k); hit = True
        if not hit:
            # Try every span (secondary too)
            for sp in msg['spans']:
                path = (Path.cwd().parent / sp['file_name']).resolve()
                if path in orig:
                    k = enclosing_key(path, sp['line_start'])
                    if k and cands.get(k):
                        reverted.add(k); hit = True
        if not hit:
            print('UNRESOLVED', rendered[:2000])
            sys.exit(1)
    for k in reverted:
        cands[k] = False
    print(f'iteration {it}: {len(errors)} errors, reverted {len(reverted)}, narrowed {sum(cands.values())}', flush=True)
else:
    sys.exit('no fixpoint')
print('narrowed', sum(cands.values()), 'of', len(cands))
