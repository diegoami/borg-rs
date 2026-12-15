#!/usr/bin/env python3
"""Digest a directory's files for harness/build.sh's staged v16 engine.

    stage-digest.py DIR --files0 LIST   the NUL-separated paths in LIST
    stage-digest.py DIR --walk          every file under DIR
    ... [--exclude NAME]                skip a top-level file

The digest covers each file's relative path, kind (file or symlink), its
permission bits (for a file) and its contents (or link target). It does not
cover timestamps, owners, directories or empty directories. Paths are sorted, so the same files give the same digest wherever they
are listed from. Each record carries the path's byte length, so a path with
a newline in it cannot imitate other records. Anything but a regular file or
a symlink is an error, so a FIFO cannot block the hash.
"""
import hashlib
import os
import stat
import sys


def entry(root, rel):
    path = os.path.join(root, rel)
    st = os.lstat(path)
    if not (stat.S_ISLNK(st.st_mode) or stat.S_ISREG(st.st_mode)):
        sys.exit(f"stage-digest: unsupported file kind: {rel!r}")
    if stat.S_ISLNK(st.st_mode):
        return "l", hashlib.sha256(os.readlink(path).encode("utf-8", "surrogateescape")).hexdigest()
    kind = "f%o" % stat.S_IMODE(st.st_mode)
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            digest.update(chunk)
    return kind, digest.hexdigest()


def main(argv):
    exclude = set()
    args = list(argv)
    while "--exclude" in args:
        i = args.index("--exclude")
        exclude.add(args[i + 1])
        del args[i:i + 2]
    if len(args) < 2 or args[1] not in ("--files0", "--walk"):
        sys.exit(__doc__)
    root = args[0]
    if args[1] == "--files0":
        with open(args[2], "rb") as handle:
            rels = [os.fsdecode(p) for p in handle.read().split(b"\0") if p]
    else:
        if not os.path.isdir(root):
            sys.exit(f"stage-digest: not a directory: {root}")

        def fail(error):
            raise error  # an unreadable directory must not be skipped silently

        rels = []
        for base, dirs, files in os.walk(root, onerror=fail):
            for name in dirs:
                if os.path.islink(os.path.join(base, name)):
                    files.append(name)  # a symlink to a directory is an entry
            rels += [os.path.relpath(os.path.join(base, n), root) for n in files]
    total = hashlib.sha256()
    for rel in sorted(set(rels) - exclude, key=os.fsencode):
        kind, digest = entry(root, rel)
        raw = os.fsencode(rel)
        total.update(f"{kind} {digest} {len(raw)} ".encode() + raw + b"\n")
    print(total.hexdigest())


if __name__ == "__main__":
    main(sys.argv[1:])
