#!/usr/bin/env python3
"""Measure reproducible syntax indicators in Track R's Rust adapters."""

import argparse
from collections import Counter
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
TEST_CFG = re.compile(r'cfg\((?:test|feature="test-[^"]+")\)')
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


def typed_imports(values):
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
            if not item or item[-1] == "*":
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


def functions(path, source):
    tokens = tokenize(source)
    values = [t[0] for t in tokens]
    ends = pairs(values)
    imports = typed_imports(values)
    line = 1
    token_lines = []
    last = 0
    for _, start, _ in tokens:
        line += source.count("\n", last, start)
        token_lines.append(line)
        last = start
    i = 0
    while i < len(values):
        if values[i:i + 2] == ["#", "["] and TEST_CFG.fullmatch(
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
    paths = [path for path in git("ls-tree", "-r", "--name-only", commit, "--", "borg-rs/src").splitlines()
             if ADAPTER.fullmatch(path)]
    if not paths:
        raise ValueError(f"{ref}: no adapters found")
    totals = Counter(adapter_files=len(paths))
    for key in ("raw_adapter_lines", "function_bodies", "body_lines", "bodies_with_direct_track_r_calls",
                "body_lines_with_direct_track_r_calls", "comparison_rich_bodies_with_direct_track_r_calls",
                "comparison_rich_bodies_without_direct_track_r_calls"):
        totals[key] = 0
    listing = []
    for path in paths:
        source = git("show", f"{commit}:{path}")
        totals["raw_adapter_lines"] += len(source.splitlines())
        for row in functions(path, source):
            totals["function_bodies"] += 1
            totals["body_lines"] += row["body_lines"]
            has_call = row["direct_track_r_calls"] > 0
            if has_call:
                totals["bodies_with_direct_track_r_calls"] += 1
                totals["body_lines_with_direct_track_r_calls"] += row["body_lines"]
            if row["comparison_tokens"] >= 3 and row["branch_tokens"] >= 3:
                kind = "with" if has_call else "without"
                totals[f"comparison_rich_bodies_{kind}_direct_track_r_calls"] += 1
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
    print(json.dumps([measure(ref, args.functions) for ref in args.refs], indent=2))


if __name__ == "__main__":
    main()
