#!/usr/bin/env python3
"""Read the standing viewer browser commands and verify their receipt inventory."""
import argparse
import hashlib
import json
import re
import shlex
from pathlib import Path

DIRECT = re.compile(
    r"^\s*(.*?)\b(?:node|viewer_browser_device_case ([a-z0-9/-]+)) "
    r"(examples/folder-viewer/tests/browser/\S+\.mjs)(.*?) (?:&&|;;)$"
)
SHA256 = re.compile(r"[0-9a-f]{64}")
TREE = re.compile(r"[0-9a-f]{40}")
NATIVE_CASE = "video/native-scrubber"
EQUIPPED = "equipped-native"
# F-310. An equipped host whose viewer has no native video backend runs the
# portable commands with the equipped bindings, and reports the native
# Scrubber unavailable by name.
EQUIPPED_NO_NATIVE = "equipped"
PORTABLE = "portable"
PROFILES = (PORTABLE, EQUIPPED_NO_NATIVE, EQUIPPED)
HOSTED_CPU = "hosted-cpu"
DEVICE_CASES = {
    "documents/remote-volume-capture",
    "slab/remote-four-blends",
    "segmentation/surface3d-tier-a",
    "segmentation/remote-segmentation",
    "prompted-segmentation/device",
    "fusion/direct-remote",
}
EQUIPPED_GUARD = 'if [ "${OCELLI_F262_PROFILE:-portable}" = equipped-native ]; then'
VARIANTS = {
    ("window-link", ("--browser", "--viewer", "$viewer_browser_binary")): "physical-browser",
    ("fusion", ("$fusion_browser_tier",)): "configured-tier",
    ("fusion", ("--direct-remote", "--tier-a")): "direct-remote",
    ("segmentation", ("--mpr-planar-tier-c",)): "mpr-planar-tier-c",
    ("segmentation", ("--editing",)): "editing",
}

def _inventory(repo, profile):
    if profile not in PROFILES:
        raise ValueError("unknown viewer browser profile")
    shell = (repo / "bin/ocelli.sh").read_text()
    _, start, remainder = shell.partition("\nviewer_browser_capture() {\n")
    gate, end, _ = remainder.partition("\n}\n")
    if not start or not end:
        raise ValueError("missing standing viewer browser capture function")
    rows = []
    equipped_rows = []
    device_cases = []
    equipped = False
    commands = gate.replace("\\" + "\n", " ")
    for line in commands.splitlines():
        clause = line.strip()
        if clause == EQUIPPED_GUARD:
            equipped = True
        elif clause == "fi" or clause == "fi ;;":
            equipped = False
        if line.lstrip().startswith("#"):
            continue
        match = DIRECT.match(line)
        if not match:
            if "node examples/folder-viewer/tests/browser/" in line or "viewer_browser_device_case " in line:
                raise ValueError(f"unrecognized browser command: {line.strip()}")
            continue
        assignments, device_case, script, args = match.groups()
        if not (repo / script).is_file():
            raise ValueError(f"missing gate script: {script}")
        arguments = shlex.split(args)
        environment = dict(value.split("=", 1) for value in shlex.split(assignments))
        stem = Path(script).stem
        binding = VARIANTS.get((stem, tuple(arguments)))
        if arguments and binding is None:
            if len(arguments) != 1 or not re.fullmatch(r"--[a-z0-9-]+", arguments[0]):
                raise ValueError(f"{stem}: command arguments need a named binding")
            binding = arguments[0].removeprefix("--")
        variant = binding or "default"
        if stem == "remote-waveform":
            variant = f"dpr-{environment['F265_DPR']}"
        elif stem == "window-link" and not arguments:
            variant = "selftest"
        name = f"{stem}/{variant}"
        if device_case is not None:
            if device_case != name or name not in DEVICE_CASES or equipped:
                raise ValueError(f"{name}: invalid hosted device case binding")
            device_cases.append(name)
        (equipped_rows if equipped else rows).append(
            {"invocation": name, "script": script, "args": arguments, "env": environment,
                     "kind": "secondary-selftest" if name == "window-link/selftest" else "browser-candidate",
                     "observation": "unverified"})
    if (equipped_rows and [row["invocation"] for row in equipped_rows] != [NATIVE_CASE]) or (
            any(row["invocation"] == NATIVE_CASE for row in rows)):
        raise ValueError("native Scrubber needs one explicit equipped-only registration")
    if profile == EQUIPPED:
        if len(equipped_rows) != 1:
            raise ValueError("missing equipped native Scrubber registration")
        rows.extend(equipped_rows)
    if len(rows) != len({row["invocation"] for row in rows}) or not rows:
        raise ValueError("empty or duplicate gate inventory")
    return rows, device_cases

def inventory(repo, profile=PORTABLE):
    return _inventory(repo, profile)[0]

def hosted_device_cases(repo):
    cases = _inventory(repo, PORTABLE)[1]
    if set(cases) != DEVICE_CASES:
        raise ValueError("hosted viewer browser device case inventory changed")
    return cases

def hosted_inventory(repo):
    device_cases = hosted_device_cases(repo)
    return [row for row in inventory(repo) if row["invocation"] not in device_cases]

def check(rows, receipt_path, expected_tree, profile=PORTABLE, *, hosted_pending=None):
    receipt = json.loads(receipt_path.read_text())
    if receipt.get("profile", PORTABLE) != profile:
        raise ValueError("standing command receipt uses another viewer browser profile")
    if hosted_pending is not None:
        if (profile != PORTABLE or receipt.get("executionScope") != HOSTED_CPU or
                receipt.get("deviceCasesPending") != hosted_pending):
            raise ValueError("standing command receipt uses another hosted CPU scope")
    elif "executionScope" in receipt or "deviceCasesPending" in receipt:
        raise ValueError("hosted CPU receipt cannot certify the complete standing gate")
    if not TREE.fullmatch(expected_tree) or receipt.get("tree") != expected_tree:
        raise ValueError("receipt needs the requested exact tree")
    results = receipt["runs"]
    if [row["invocation"] for row in results] != [row["invocation"] for row in rows]:
        raise ValueError("missing, duplicate, extra, or out-of-order standing invocation")
    root = receipt_path.parent
    for row in results:
        if row["status"] == "unverified":
            if hosted_pending is not None:
                raise ValueError(f"{row['invocation']}: hosted CPU case requires a direct result")
            if profile == EQUIPPED and row["invocation"] == NATIVE_CASE:
                raise ValueError("equipped native Scrubber requires a direct result")
            if not row.get("reason") or "exit" in row or "log" in row:
                raise ValueError(f"{row['invocation']}: unverified needs a reason and no observed result")
            continue
        if row["status"] not in {"completed", "failed"} or type(row["exit"]) is not int:
            raise ValueError(f"{row['invocation']}: invalid observation status or direct exit")
        if (row["exit"] == 0) != (row["status"] == "completed"):
            raise ValueError(f"{row['invocation']}: exit and status disagree")
        log = (root / row["log"]).resolve()
        if not log.is_relative_to(root.resolve()) or not log.is_file():
            raise ValueError(f"{row['invocation']}: capture requires a receipt-local log")
        digest = row["sha256"]
        if not SHA256.fullmatch(digest) or hashlib.sha256(log.read_bytes()).hexdigest() != digest:
            raise ValueError(f"{row['invocation']}: log digest mismatch")
    return {status: sum(row["status"] == status for row in results)
            for status in ("completed", "failed", "unverified")}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("repo", type=Path)
    parser.add_argument("--receipt", type=Path)
    parser.add_argument("--tree")
    parser.add_argument("--profile", choices=PROFILES, default=PORTABLE)
    parser.add_argument("--hosted-cpu", action="store_true")
    args = parser.parse_args()
    if args.hosted_cpu and args.profile != PORTABLE:
        parser.error("--hosted-cpu requires the portable profile")
    try:
        pending = hosted_device_cases(args.repo) if args.hosted_cpu else None
        rows = hosted_inventory(args.repo) if args.hosted_cpu else inventory(args.repo, args.profile)
        if args.receipt:
            if not args.tree:
                parser.error("--receipt requires --tree")
            print(json.dumps(check(rows, args.receipt, args.tree, args.profile,
                                   hosted_pending=pending), indent=2))
        else:
            print(json.dumps(rows, indent=2))
    except (ValueError, KeyError, OSError) as error:
        parser.exit(1, f"{error}\n")

if __name__ == "__main__":
    main()
