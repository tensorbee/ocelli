#!/usr/bin/env python3
"""The cornerstone-core 2.6.1 migration guide against its committed name list.

F-306. `docs/guides/legacy-cornerstone.md` maps every cornerstone-core 2.6.1
and cornerstoneWADOImageLoader 4.1.5 name the migration target relies on to
its Ocelli replacement. `docs/guides/legacy-cornerstone-names.json` is the
committed list of those names, built from the target's own source and not
from any count, routine choice 32 of the operator's 2026-12-03 decisions.

Default mode refuses:

- a list entry with no call-map row, or with two, and a row whose ID is not
  in the list or whose legacy cell does not carry the list's legacy name,
- a row whose Ocelli cell is empty, or whose checked names say `nothing`
  while the Ocelli cell does not say "nothing" and give a reason,
- a checked name that the built `@ocelli/core` or `@ocelli/react`
  declarations do not export, or a `Type.member` whose exported type has no
  such member, read through `scripts/guide_census_ts.mjs` and the
  `typescript` package rather than by a regular expression over `.d.ts`,
- a code span in the checked-names column that is not `Name` or `Name.member`,
  or text outside the spans other than commas,
- a name in an Ocelli cell's code spans that does not resolve: every
  identifier path, followed segment by segment through the declared types
  from an export, a receiver the guide declares or a cited field, every
  object-literal key, a quoted event name missing from `OCELLI_EVENTS`, any
  other quoted string that is not one of the string-literal values of the
  member it is compared with by `===` or `!==` or given to as a key's value,
  a comparison written `==` or `!=`, and bracket access. `NOT_API`,
  `PLACEHOLDERS` as call arguments and `LEGACY_TERMS` in rows `V1` and `V2`
  are the only exemptions,
- a `pending` placeholder, as a comment or a visible marker, unless
  `--allow-pending` is given,
- an example anchor the worked example does not contain, and no anchor at
  all once the worked example exists.

`--target PATH` also re-derives the list from the target's non-test source,
read only, and refuses a name the source uses that the list lacks, a listed
name the source no longer has, and a name whose evidence changed between
"accessed" and "declared only".

Usage:
  python3 scripts/guide_census.py
  python3 scripts/guide_census.py --allow-pending
  python3 scripts/guide_census.py --target /data/projects/dicom-tools/frontend
  python3 scripts/guide_census.py --allow-pending --target /data/projects/dicom-tools/frontend
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
GUIDE = ROOT / "docs" / "guides" / "legacy-cornerstone.md"
NAMES = ROOT / "docs" / "guides" / "legacy-cornerstone-names.json"
HELPER = ROOT / "scripts" / "guide_census_ts.mjs"
DECLARATIONS = (ROOT / "packages" / "core" / "dist" / "index.d.ts",
                ROOT / "packages" / "react" / "dist" / "index.d.ts")
EXAMPLE = ROOT / "packages" / "core" / "browser" / "stack-consumer" / "src" / "main.tsx"

MAP_START = "<!-- call-map:start -->"
MAP_END = "<!-- call-map:end -->"
ANCHOR = re.compile(r"<!-- example-anchor: (.+?) -->")
# A placeholder, as the HTML comment that names its owner and as the bold
# paragraph a reader sees, in any case and spacing. Either alone refuses, so
# deleting the comment cannot hide the paragraph that would ship.
PENDING = re.compile(r"<!--\s*pending\s*:\s*([^.\n]*)", re.IGNORECASE)
# The visible marker is the word Pending opening an emphasis, bold or
# italic in either spelling, a list item, or a table cell.
VISIBLE_PENDING = re.compile(
    r"(?:(?:^|(?<=[\s|>(]))(?:\*{1,2}|_{1,2})\s*"
    r"|^[ \t>]*(?:[-*+]|\d+\.)\s+"
    r"|\|[ \t]*)"
    r"pending\b[ \t]*([^.*_|\n]*)",
    re.IGNORECASE | re.MULTILINE)
# The receivers the guide declares above its call map, and the exported type
# each one names.
RECEIVERS = {"view": "StackView", "pool": "StackDecodePool",
             "display": "StackDisplay", "map": "StackPixelMap", "facts": "FrameFacts"}
SPAN = re.compile(r"`([^`]*)`")
# Code spans in an Ocelli cell that are not API names: a shell command, a
# path, the Rust sample type, the application's arithmetic and token, an
# event name. Every other span is resolved or refused.
NOT_API = frozenset({"npm install", "@ocelli/wasm/dist", "vendor/", "f32", "_cb", "frame=N",
                     "min(hardwareConcurrency or 1, 4)"})
# The parameter names a call in an Ocelli cell may show as its arguments.
# Only these, alone and not called, are passed unresolved. Any other
# argument, a dotted path or a call included, is resolved like the rest.
PLACEHOLDERS = frozenset({"owner", "host", "index", "indices", "entries", "wasm", "key",
                          "listener", "view", "display"})
# A quoted dotted name is an event name, checked against `OCELLI_EVENTS`.
EVENT_NAME = re.compile(r'"([A-Za-z]+(?:\.[A-Za-z-]+)+)"')
# The legacy viewport fields V1 and V2 convert from, named in their formulas.
LEGACY_TERMS = frozenset({"scale", "translation"})
# The rows whose Ocelli cells write the legacy viewport fields in a formula.
LEGACY_TERM_ROWS = frozenset({"V1", "V2"})
TOKEN = re.compile(r'"[^"]*"|[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*|\S')
# A checked-names cell is `nothing`, or code spans that are each `Name` or
# `Name.member`, separated by commas and nothing else.
CHECKED_SPAN = re.compile(r"[A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)?")
CHECKED_NAME = re.compile(r"`([A-Za-z_$][\w$]*)(?:\.([A-Za-z_$][\w$]*))?`")
KINDS = {"call", "global", "scheme", "image-field", "viewport-field"}
EVIDENCE = {"access", "declared"}


def list_problems(document: object) -> list[str]:
    """The list's own shape: IDs and keys unique, every field present."""
    problems: list[str] = []
    if not isinstance(document, dict) or not isinstance(document.get("names"), list):
        return ["the name list is not an object with a `names` array"]
    target = document.get("target")
    if not isinstance(target, dict) or not all(
            isinstance(target.get(k), str) for k in ("head", "src", "wrapper")) \
            or not isinstance(target.get("types"), list):
        problems.append("the name list's `target` lacks head, src, wrapper or types")
    seen_ids: set[str] = set()
    seen_keys: set[str] = set()
    for entry in document["names"]:
        if not isinstance(entry, dict):
            problems.append("a name list entry is not an object")
            continue
        ident = entry.get("id")
        if not isinstance(ident, str) or not ident:
            problems.append("a name list entry has no id")
            continue
        if ident in seen_ids:
            problems.append(f"{ident}: listed twice in the name list")
        seen_ids.add(ident)
        if not isinstance(entry.get("legacy"), str) or not entry["legacy"]:
            problems.append(f"{ident}: no legacy name")
        if entry.get("kind") not in KINDS:
            problems.append(f"{ident}: kind is not one of {sorted(KINDS)}")
        if entry.get("evidence") not in EVIDENCE:
            problems.append(f"{ident}: evidence is not one of {sorted(EVIDENCE)}")
        keys = entry.get("keys")
        if not isinstance(keys, list) or not keys or not all(isinstance(k, str) for k in keys):
            problems.append(f"{ident}: no keys")
            continue
        for key in keys:
            if key in seen_keys:
                problems.append(f"{ident}: key {key} belongs to two entries")
            seen_keys.add(key)
    return problems


def call_map(guide: str) -> tuple[list[dict[str, str]], list[str]]:
    """The call-map table's rows, between the two markers."""
    if MAP_START not in guide or MAP_END not in guide:
        return [], ["the guide has no call map between its two markers"]
    body = guide.split(MAP_START, 1)[1].split(MAP_END, 1)[0]
    rows: list[dict[str, str]] = []
    problems: list[str] = []
    for line in body.splitlines():
        stripped = line.strip()
        if not stripped.startswith("|"):
            continue
        cells = [cell.strip() for cell in stripped.strip("|").split("|")]
        if cells and (cells[0] == "ID" or set(cells[0]) <= {"-", ":"}):
            continue
        if len(cells) != 4:
            problems.append(f"call-map row `{stripped[:40]}` has {len(cells)} cells, not 4")
            continue
        rows.append({"id": cells[0], "legacy": cells[1], "ocelli": cells[2], "names": cells[3]})
    return rows, problems


def map_problems(entries: list[dict], rows: list[dict[str, str]]) -> list[str]:
    """Every entry has exactly one row, and every row says what replaces it."""
    problems: list[str] = []
    by_id: dict[str, list[dict[str, str]]] = {}
    for row in rows:
        by_id.setdefault(row["id"], []).append(row)
    listed = {entry["id"] for entry in entries}
    for entry in entries:
        found = by_id.get(entry["id"], [])
        if not found:
            problems.append(f"{entry['id']} {entry['legacy']}: no row in the call map")
            continue
        if len(found) > 1:
            problems.append(f"{entry['id']} {entry['legacy']}: {len(found)} rows in the call map, not one")
        row = found[0]
        if entry["legacy"] not in row["legacy"]:
            problems.append(f"{entry['id']}: the row's legacy cell does not name {entry['legacy']}")
        if not row["ocelli"]:
            problems.append(f"{entry['id']} {entry['legacy']}: the Ocelli cell is empty")
        elif row["names"] == "nothing":
            reason = row["ocelli"][len("nothing"):].lstrip(" ,.")
            if not row["ocelli"].startswith("nothing") or not reason:
                problems.append(f"{entry['id']} {entry['legacy']}: checked names say nothing, "
                                "but the Ocelli cell does not say nothing with a reason")
        elif not CHECKED_NAME.search(row["names"]):
            problems.append(f"{entry['id']} {entry['legacy']}: no checked name, and not `nothing`")
        else:
            problems += checked_cell_problems(entry["id"], row["names"])
    for ident in sorted(set(by_id) - listed):
        problems.append(f"{ident}: a call-map row with no entry in the name list")
    return problems


def checked_cell_problems(ident: str, cell: str) -> list[str]:
    """A checked-names cell holds only `Name` or `Name.member` spans and commas."""
    problems = [f"{ident}: the checked name `{span}` is not `Name` or `Name.member`"
                for span in SPAN.findall(cell) if not CHECKED_SPAN.fullmatch(span)]
    outside = SPAN.sub("", cell).replace(",", "").strip()
    if outside:
        problems.append(f"{ident}: the checked names hold `{outside}` outside a code span")
    return problems


def checked_names(rows: list[dict[str, str]]) -> list[tuple[str, str, str | None]]:
    """(row id, exported name, member or None) for every checked name."""
    found: list[tuple[str, str, str | None]] = []
    for row in rows:
        if row["names"] == "nothing":
            continue
        for match in CHECKED_NAME.finditer(row["names"]):
            found.append((row["id"], match.group(1), match.group(2)))
    return found


def _members(exports: dict, name: str | None) -> dict:
    members = exports.get(name, {}) if name is not None else {}
    return members if isinstance(members, dict) else {m: None for m in members}


def before_is_equals(tokens: list[str], position: int) -> bool:
    return position > 0 and tokens[position - 1] == "="


def _is_literal_set(exports: dict, name: str | None) -> bool:
    members = _members(exports, name)
    return bool(members) and all(value == "literal" for value in members.values())


def span_problems(ident: str, span: str, owners: set[str], exports: dict) -> list[str]:
    """The names one code span of an Ocelli cell cites, each resolved or refused.

    An identifier path starts at an export, at a receiver the guide declares,
    or at a field of a type the row's checked column cites, and every
    further segment must be a member of the type the one before it has. An
    object-literal key, shorthand or before a colon, must be a field of a
    cited type. A quoted dotted name must be in `OCELLI_EVENTS`. Any other
    quoted string must be compared with `===` or `!==` to, or be the value of
    a key of, a member whose type is a union of string literals, and be one
    of them. Bracket access is refused. The one exemption is a call argument
    that is exactly one of `PLACEHOLDERS`, neither dotted nor called.
    """
    if span.strip() in NOT_API:
        return []
    problems: list[str] = []
    cited_types = {field: kind for owner in owners
                   for field, kind in _members(exports, owner).items()}
    tokens = TOKEN.findall(span)
    braces = 0
    parens = 0
    expect: str | None = None
    for position, token in enumerate(tokens):
        if token == "{":
            braces += 1
        elif token == "}":
            braces -= 1
        elif token == "(":
            parens += 1
        elif token == ")":
            parens -= 1
        if token in ("=", "!", ":"):
            continue
        if token == "[":
            problems.append(f"{ident}: the Ocelli cell's `{span}` uses bracket access, "
                            "which the census does not resolve")
            expect = None
            continue
        if token.startswith('"'):
            event = EVENT_NAME.fullmatch(token)
            value = token.strip('"')
            if before_is_equals(tokens, position) and tokens[position - 3:position] not in (
                    ["=", "=", "="], ["!", "=", "="]):
                problems.append(f"{ident}: the Ocelli cell compares `{value}` with `=`, `==` "
                                "or `!=`, write `===` or `!==`")
            if event:
                if event.group(1) not in _members(exports, "OCELLI_EVENTS"):
                    problems.append(f"{ident}: the Ocelli cell names the event `{event.group(1)}`, "
                                    "which `OCELLI_EVENTS` in the built declarations does not hold")
            elif expect is None or not _is_literal_set(exports, expect):
                problems.append(f"{ident}: the Ocelli cell's string `{value}` is not compared "
                                "with, or the value of, a member typed by string literals")
            elif value not in _members(exports, expect):
                problems.append(f"{ident}: the Ocelli cell's string `{value}` is not one of "
                                f"the values `{expect}` admits in the built declarations")
            expect = None
            continue
        expect = None
        if not re.match(r"[A-Za-z_$]", token):
            continue
        after = tokens[position + 1] if position + 1 < len(tokens) else ""
        before = tokens[position - 1] if position > 0 else ""
        segments = token.split(".")
        if after == ":" or (braces > 0 and before in ("{", ",") and after in (",", "}")):
            if token not in cited_types:
                problems.append(f"{ident}: the Ocelli cell's key `{token}` is not a field of a "
                                "type its checked names cite")
            else:
                expect = cited_types[token]
            continue
        if (parens > 0 and braces == 0 and token in PLACEHOLDERS and before in ("(", ",")
                and after in (")", ",")):
            continue
        if ident in LEGACY_TERM_ROWS and segments[0] in LEGACY_TERMS and len(segments) == 1:
            continue
        head = segments[0]
        if head in RECEIVERS:
            current: str | None = RECEIVERS[head]
        elif head in exports:
            current = head
        elif head in cited_types and len(segments) == 1:
            expect = cited_types[head]
            continue
        else:
            problems.append(f"{ident}: the Ocelli cell cites `{token}`, which resolves to no "
                            "export, declared receiver or cited field in the built declarations")
            continue
        for depth, member in enumerate(segments[1:], start=1):
            members = _members(exports, current)
            if current is None or _is_literal_set(exports, current) or member not in members:
                problems.append(f"{ident}: the Ocelli cell cites `{'.'.join(segments[:depth + 1])}`, "
                                "which the built declarations do not have")
                current = None
                break
            current = members[member]
        expect = current
    return problems


def export_problems(rows: list[dict[str, str]], exports: dict[str, list[str]]) -> list[str]:
    """Every checked name, and every name an Ocelli cell's code spans cite, is real."""
    problems: list[str] = []
    owners: dict[str, set[str]] = {}
    for ident, name, _member in checked_names(rows):
        owners.setdefault(ident, set()).add(name)
    for row in rows:
        for span in SPAN.findall(row["ocelli"]):
            problems += span_problems(row["id"], span, owners.get(row["id"], set()), exports)
    for ident, name, member in checked_names(rows):
        if name not in exports:
            problems.append(f"{ident}: `{name}` is not exported by the built @ocelli/core "
                            "or @ocelli/react declarations")
        elif member is not None and member not in exports[name]:
            problems.append(f"{ident}: `{name}` has no member `{member}` in the built declarations")
    return problems


def pending_problems(guide: str) -> list[str]:
    """Every placeholder, its comment or its visible paragraph, whatever it names."""
    return ([f"the guide still carries the placeholder `pending: {owner.strip()}`"
             for owner in PENDING.findall(guide)]
            + [f"the guide still shows a visible `Pending {owner.strip()}` marker"
               for owner in VISIBLE_PENDING.findall(guide)])


def placeholder_count(guide: str) -> int:
    """Placeholders, not markers: each carries a comment and a visible paragraph."""
    return max(len(PENDING.findall(guide)), len(VISIBLE_PENDING.findall(guide)))


def anchor_problems(guide: str, example: str | None,
                    path: Path = EXAMPLE) -> list[str]:
    """Every example anchor the guide cites is text the worked example holds.

    Once the worked example exists the guide must cite it at least once.
    """
    problems: list[str] = []
    shown = path.relative_to(ROOT) if path.is_relative_to(ROOT) else path
    anchors = ANCHOR.findall(guide)
    if example is not None and not anchors:
        problems.append(f"{shown} exists and the guide cites no "
                        "example anchor in it")
    if anchors and example is None:
        problems.append(f"the guide cites {len(anchors)} example anchors and "
                        f"{shown} does not exist")
        return problems
    for anchor in anchors:
        if example is not None and anchor not in example:
            problems.append(f"example anchor `{anchor}` is not in {shown}")
    return problems


def _key_for(path: str, keys: set[str]) -> str | None:
    for key in keys:
        if path == key or path.startswith(key + "."):
            return key
    return None


def target_problems(entries: list[dict], census: dict) -> list[str]:
    """The list against what the target's source uses and declares."""
    problems: list[str] = []
    keys = {key for entry in entries for key in entry["keys"]}
    accessed: set[str] = set()
    declared: set[str] = set()
    extra: dict[str, list[str]] = {}
    for access in census["accesses"]:
        path = access["path"]
        key = _key_for(path, keys)
        if key is not None:
            accessed.add(key)
        elif not any(k.startswith(path + ".") for k in keys):
            extra.setdefault(path, []).append(access["site"])
    for scheme in census["schemes"]:
        key = f"scheme:{scheme['scheme']}"
        if key in keys:
            accessed.add(key)
        else:
            extra.setdefault(key, []).append(scheme["site"])
    for path in census["declared"]:
        key = _key_for(path, keys)
        if key is not None:
            declared.add(key)
        elif not any(k.startswith(path + ".") for k in keys):
            extra.setdefault(path, []).append("declared")
    for path in sorted(extra):
        problems.append(f"the target uses {path} ({', '.join(sorted(set(extra[path]))[:3])}) "
                        "and the name list does not")
    for entry in entries:
        for key in entry["keys"]:
            if entry["evidence"] == "access" and key not in accessed:
                if key in declared:
                    problems.append(f"{entry['id']} {key}: listed as accessed, the target only declares it")
                else:
                    problems.append(f"{entry['id']} {key}: listed, the target no longer has it")
            elif entry["evidence"] == "declared":
                if key in accessed:
                    problems.append(f"{entry['id']} {key}: listed as declared only, the target now uses it")
                elif key not in declared:
                    problems.append(f"{entry['id']} {key}: listed, the target no longer has it")
    return problems


def _node(*args: str) -> dict:
    result = subprocess.run(["node", str(HELPER), *args], capture_output=True, text=True,
                            check=False, cwd=ROOT)
    if result.returncode != 0:
        sys.exit(f"FAIL: {HELPER.name} {args[0]} exited {result.returncode}: {result.stderr.strip()}")
    return json.loads(result.stdout)


def read_exports(paths: tuple[Path, ...]) -> dict[str, dict[str, str | None]]:
    """Each export's members, each mapped to the exported type its value has."""
    merged: dict[str, dict[str, str | None]] = {}
    for names in _node("exports", *(str(path) for path in paths)).values():
        for name, members in names.items():
            merged[name] = {**merged.get(name, {}), **members}
    return merged


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--target", type=Path, help="the migration target's frontend, read only")
    parser.add_argument("--guide", type=Path, default=GUIDE)
    parser.add_argument("--names", type=Path, default=NAMES)
    parser.add_argument("--declarations", type=Path, nargs="+", default=list(DECLARATIONS))
    parser.add_argument("--example", type=Path, default=EXAMPLE)
    parser.add_argument("--allow-pending", action="store_true",
                        help="report the guide's placeholders without refusing them. "
                             "The packages gate passes it. Only /release runs the census "
                             "without it, the last preflight item of "
                             ".claude/commands/release.md")
    args = parser.parse_args(argv)

    problems: list[str] = []
    document = json.loads(args.names.read_text(encoding="utf-8"))
    problems += list_problems(document)
    if problems:
        print("FAIL: the cornerstone name list is malformed")
        for problem in problems:
            print(f"  {problem}")
        return 1
    entries = document["names"]
    guide = args.guide.read_text(encoding="utf-8")
    rows, parse = call_map(guide)
    problems += parse
    problems += map_problems(entries, rows)

    missing = [path for path in args.declarations if not path.is_file()]
    if missing:
        problems.append(f"{missing[0].relative_to(ROOT) if missing[0].is_relative_to(ROOT) else missing[0]} "
                        "is absent, run `npm run build` first")
    else:
        problems += export_problems(rows, read_exports(tuple(args.declarations)))

    example = args.example.read_text(encoding="utf-8") if args.example.is_file() else None
    problems += anchor_problems(guide, example, args.example)
    pending = pending_problems(guide)
    placeholders = placeholder_count(guide)
    if not args.allow_pending:
        problems += pending

    if args.target is not None:
        target = document["target"]
        head = subprocess.run(["git", "-C", str(args.target), "rev-parse", "HEAD"],
                              capture_output=True, text=True, check=False).stdout.strip()
        census = _node("target", str(args.target / target["src"]), target["wrapper"], *target["types"])
        print(f"target {args.target} at {head or 'no git HEAD'}, list recorded at {target['head']}, "
              f"{len(census['files'])} non-test sources read")
        if head and head != target["head"]:
            print("NOTE: the target HEAD differs from the recorded one, so this run is new AC3 evidence")
        problems += target_problems(entries, census)

    if problems:
        print(f"FAIL: the migration guide does not match its {len(entries)} listed names")
        for problem in problems:
            print(f"  {problem}")
        return 1
    print(f"guide_census: {len(entries)} names, {len(rows)} call-map rows, "
          f"{len(checked_names(rows))} checked Ocelli names, "
          f"{len(ANCHOR.findall(guide))} example anchors"
          + (f", {placeholders} placeholders allowed by --allow-pending" if placeholders else ""))
    return 0


if __name__ == "__main__":
    sys.exit(main())
