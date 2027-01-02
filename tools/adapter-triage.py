#!/usr/bin/env python3
"""Measure reproducible syntax indicators in Track R's Rust adapters."""

import argparse
from collections import Counter
from functools import cache
import json
from pathlib import Path
import re
import subprocess


ROOT = Path(__file__).resolve().parents[1]
ADAPTER = re.compile(r"borg-rs/src/borg[^/]*\.rs$")
TOKEN = re.compile(
    r"""//[^\n]*|/\*|(?:b|c)?r([#]{0,255})".*?"\1|(?:b|c)?"(?:\\.|[^"\\])*" """
    r"""|b?'(?:\\(?:u\{[a-fA-F0-9_]+\}|x[0-9a-fA-F]{2}|.)|[^'\\\n])' """
    r"""|[A-Za-z_]\w*|::|==|!=|<=|>=|\S""",
    re.S | re.X,
)
BLOCK_COMMENT = re.compile(r"/\*|\*/")
IDENTIFIER = re.compile(r"[A-Za-z_]\w*$")
TEST_ATTRIBUTE = re.compile(r'test|cfg\((?:test|feature="test-[^"]+")\)')
CLOSER = {"(": ")", "[": "]", "{": "}"}


def git(*args):
    return subprocess.check_output(["git", "-C", str(ROOT), *args], text=True)


def tokenize(source):
    """Keep offsets, including one token for each string or character literal."""
    tokens = []
    offset = 0
    while match := TOKEN.search(source, offset):
        value = match[0]
        offset = match.end()
        if value == "/*":
            depth = 1
            while depth:
                delimiter = BLOCK_COMMENT.search(source, offset)
                if delimiter is None:
                    raise ValueError("unclosed Rust block comment")
                depth += 1 if delimiter[0] == "/*" else -1
                offset = delimiter.end()
        elif not value.startswith("//"):
            tokens.append((value, match.start(), match.end()))
    return tokens


def pairs(values):
    stack = []
    ends = {}
    for i, value in enumerate(values):
        if value in CLOSER:
            stack.append(i)
        elif value in CLOSER.values():
            if not stack or CLOSER[values[stack[-1]]] != value:
                raise ValueError("unbalanced Rust delimiters")
            ends[stack.pop()] = i
    if stack:
        raise ValueError("unclosed Rust delimiter")
    return ends


def item_end(values, ends, i):
    """Find a function or module body, or its declaration terminator."""
    while i < len(values):
        if values[i] in ("{", ";"):
            return i
        i = ends.get(i, i) + 1
    return i


def public_functions(source):
    """List named public and crate-visible free functions in a module."""
    values = [token[0] for token in tokenize(source)]
    ends = pairs(values)
    names = set()
    i = 0
    while i < len(values):
        if i in ends:
            i = ends[i] + 1
            continue
        if values[i] == "pub":
            declaration = i + 1
            if values[declaration:declaration + 3] == ["(", "crate", ")"]:
                declaration += 3
            while declaration < len(values) and values[declaration] in ("const", "async", "unsafe", "extern"):
                declaration += 1
                if declaration < len(values) and values[declaration].startswith('"'):
                    declaration += 1
            if values[declaration:declaration + 1] == ["fn"] and declaration + 1 < len(values):
                names.add(values[declaration + 1])
        i += 1
    return names


def typed_imports(values, glob_functions):
    names = set()
    for i in range(len(values) - 3):
        if values[i:i + 3] != ["use", "crate", "::"] or values[i + 3] != "track_r":
            continue
        end = values.index(";", i)
        path = values[i + 3:end]
        groups = [path]
        if "{" in path:
            group = path.index("{")
            prefix = path[:group]
            groups = [prefix + item.split() for item in " ".join(path[group + 1:-1]).split(",")]
        for item in groups:
            if not item:
                continue
            if item[-1] == "*":
                names.update(glob_functions(tuple(item[2:-2:2])))
                continue
            name = item[-1]
            if name == "self":
                name = item[-3]
            if IDENTIFIER.fullmatch(name):
                names.add(name)
    return names


def typed_call_count(values, imports):
    """Count direct calls through an explicit Track R path or named import."""
    count = 0
    for i, token in enumerate(values):
        if token not in imports and token != "track_r":
            continue
        if i and values[i - 1] in (".", "::") and token != "track_r":
            continue
        if i >= 2 and token == "track_r" and values[i - 1] == "::" and values[i - 2] != "crate":
            continue
        end = i + 1
        while end + 1 < len(values) and values[end] == "::" and IDENTIFIER.fullmatch(values[end + 1]):
            end += 2
        if end < len(values) and values[end] in ("(", "!"):
            count += 1
    return count


def functions(path, source, glob_functions):
    tokens = tokenize(source)
    values = [t[0] for t in tokens]
    ends = pairs(values)
    imports = typed_imports(values, glob_functions)
    line = 1
    token_lines = []
    last = 0
    for _, start, _ in tokens:
        line += source.count("\n", last, start)
        token_lines.append(line)
        last = start
    i = 0
    while i < len(values):
        if values[i:i + 2] == ["#", "["] and TEST_ATTRIBUTE.fullmatch(
            "".join(values[i + 2:ends[i + 1]])
        ):
            body = item_end(values, ends, ends[i + 1] + 1)
            i = ends.get(body, body) + 1
            continue
        if values[i] != "fn" or i + 1 >= len(values) or not IDENTIFIER.fullmatch(values[i + 1]):
            i += 1
            continue
        body = item_end(values, ends, i + 2)
        if body >= len(values) or values[body] != "{":
            i = body + 1
            continue
        end = ends[body]
        contents = values[body + 1:end]
        comparisons = 0
        for value, start, stop in tokens[body + 1:end]:
            if value in ("==", "!=", "<=", ">=") or (
                value in ("<", ">") and source[start - 1].isspace() and source[stop:stop + 1].isspace()
            ):
                comparisons += 1
        branches = sum(token in ("if", "else", "match") for token in contents)
        calls = typed_call_count(contents, imports)
        yield {
            "file": path, "line": token_lines[i], "function": values[i + 1],
            "body_lines": len(set(token_lines[body + 1:end])),
            "comparison_tokens": comparisons, "branch_tokens": branches,
            "direct_track_r_calls": calls,
        }
        i = end + 1


def measure(ref, include_functions):
    commit = git("rev-parse", "--verify", f"{ref}^{{commit}}").strip()
    files = git("ls-tree", "-r", "--name-only", commit, "--", "borg-rs/src").splitlines()
    paths = [path for path in files if ADAPTER.fullmatch(path)]
    module_paths = set(files)

    @cache
    def glob_functions(parts):
        module = "/".join(("borg-rs/src/track_r", *parts))
        candidates = [module + ".rs", module + "/mod.rs"] if parts else [module + "/mod.rs"]
        for path in candidates:
            if path in module_paths:
                try:
                    return public_functions(git("show", f"{commit}:{path}"))
                except ValueError as exc:
                    raise ValueError(f"{path}: {exc}") from exc
        return set()

    if not paths:
        raise ValueError(f"{ref}: no adapters found")
    totals = Counter(adapter_files=len(paths))
    for key in ("raw_adapter_lines", "function_bodies", "body_lines", "bodies_with_direct_track_r_calls",
                "body_lines_with_direct_track_r_calls", "comparison_rich_bodies_with_direct_track_r_calls",
                "comparison_rich_bodies_without_direct_track_r_calls",
                "comparison_rich_body_lines_without_direct_track_r_calls"):
        totals[key] = 0
    listing = []
    for path in paths:
        source = git("show", f"{commit}:{path}")
        totals["raw_adapter_lines"] += len(source.splitlines())
        try:
            rows = list(functions(path, source, glob_functions))
        except ValueError as exc:
            raise ValueError(f"{ref}:{path}: {exc}") from exc
        for row in rows:
            totals["function_bodies"] += 1
            totals["body_lines"] += row["body_lines"]
            has_call = row["direct_track_r_calls"] > 0
            if has_call:
                totals["bodies_with_direct_track_r_calls"] += 1
                totals["body_lines_with_direct_track_r_calls"] += row["body_lines"]
            if row["comparison_tokens"] >= 3 and row["branch_tokens"] >= 3:
                kind = "with" if has_call else "without"
                totals[f"comparison_rich_bodies_{kind}_direct_track_r_calls"] += 1
                if not has_call:
                    totals["comparison_rich_body_lines_without_direct_track_r_calls"] += row["body_lines"]
            if include_functions:
                listing.append(row)
    report = {"commit": commit, **totals}
    if include_functions:
        report["functions"] = listing
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("refs", nargs="*", default=["HEAD"], help="Git revisions to measure")
    parser.add_argument("--functions", action="store_true", help="include the per-function inventory")
    args = parser.parse_args()
    try:
        reports = [measure(ref, args.functions) for ref in args.refs]
    except ValueError as exc:
        parser.exit(1, f"{parser.prog}: {exc}\n")
    print(json.dumps(reports, indent=2))


if __name__ == "__main__":
    main()
