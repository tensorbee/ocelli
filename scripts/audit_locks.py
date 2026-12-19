#!/usr/bin/env python3
"""Capture F-329 audit evidence; existing advisory_check.py owns policy.

The consumer argument is a clean installation made from the three candidate
tarballs by the package workflow. This collector never installs packages.
Exit 0 means all scans completed with no findings, 1 means findings were
reported, and 2 means at least one scan or prerequisite was incomplete.
"""
from __future__ import annotations

import argparse
import base64
from collections.abc import Callable
import datetime as dt
import hashlib
import hmac
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
from urllib.parse import quote, unquote, urlsplit


RUSTSEC = "https://github.com/RustSec/advisory-db.git"
PLATFORMS = ("macos", "linux", "windows")


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def json_file(path: Path) -> dict:
    report = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(report, dict):
        raise ValueError("expected a JSON object")
    return report


def tracked_paths(repo: Path, *pathspecs: str) -> list[str]:
    tracked = subprocess.check_output(["git", "ls-files", "-z", "--", *pathspecs], cwd=repo)
    return sorted({os.fsdecode(part) for part in tracked.split(b"\0") if part})


def index_digest(repo: Path, lock: Path) -> str:
    relative = lock.relative_to(repo).as_posix()
    result = subprocess.run(["git", "show", f":{relative}"], cwd=repo,
                            capture_output=True, check=False)
    if result.returncode:
        raise ValueError(f"lock is missing or unresolved in the Git index: {relative}")
    return hashlib.sha256(result.stdout).hexdigest()


def staged_tree(repo: Path) -> str:
    # Recreate the index in private storage. Reading the real index and its
    # objects is enough, even on a host that refuses index.lock in the checkout.
    entries = subprocess.check_output(["git", "ls-files", "--stage", "-z"], cwd=repo)
    objects = subprocess.check_output(
        ["git", "rev-parse", "--path-format=absolute", "--git-path", "objects"], cwd=repo, text=True,
    ).strip()
    with tempfile.TemporaryDirectory(prefix="ocelli-audit-tree-") as scratch:
        path = Path(scratch)
        (path / "objects").mkdir()
        env = os.environ | {
            "GIT_INDEX_FILE": str(path / "index"),
            "GIT_OBJECT_DIRECTORY": str(path / "objects"),
            "GIT_ALTERNATE_OBJECT_DIRECTORIES": objects,
        }
        subprocess.run(["git", "update-index", "-z", "--index-info"], cwd=repo, env=env,
                       input=entries, check=True, capture_output=True)
        return subprocess.check_output(["git", "write-tree"], cwd=repo, env=env, text=True).strip()


def working_manifests(repo: Path) -> dict[str, str]:
    names = tracked_paths(repo, "package.json", "Cargo.toml", "pyproject.toml",
                          ":(glob)**/package.json", ":(glob)**/Cargo.toml", ":(glob)**/pyproject.toml")
    result = {}
    for name in names:
        path = repo / name
        result[name] = digest(path)
        if result[name] != index_digest(repo, path):
            raise ValueError(f"working manifest differs from Git index: {name}")
    return result


def consumer_tarballs(consumer: Path) -> dict:
    lock = json_file(consumer / "package-lock.json")
    verified = {}
    for short in ("core", "react", "wasm"):
        name = f"@ocelli/{short}"
        relative = f"node_modules/{name}"
        installed = consumer / relative
        item = lock["packages"][relative]
        resolved = urlsplit(item["resolved"])
        if (item.get("link") or resolved.scheme != "file" or resolved.netloc
                or resolved.query or resolved.fragment or not resolved.path
                or installed.resolve() != installed or not installed.is_dir()):
            raise ValueError(f"consumer {name} is not a local tarball installation")
        tarball = consumer / unquote(resolved.path)
        if not tarball.is_file() or tarball.suffix != ".tgz":
            raise ValueError(f"consumer {name} does not resolve to a .tgz file")
        expected = [base64.b64decode(value[7:], validate=True) for value in item["integrity"].split()
                    if value.startswith("sha512-")]
        with tarball.open("rb") as source:
            actual = hashlib.file_digest(source, "sha512").digest()
        if not any(hmac.compare_digest(actual, value) for value in expected):
            raise ValueError(f"consumer {name} tarball SHA512 mismatch or missing integrity")
        with tarfile.open(tarball, "r:gz") as archive:
            manifest = archive.getmember("package/package.json")
            if not manifest.isfile() or manifest.size > 64 * 1024:
                raise ValueError(f"consumer {name} has an invalid tarball manifest")
            extracted = archive.extractfile(manifest)
            if extracted is None:
                raise ValueError(f"consumer {name} has an unreadable tarball manifest")
            with extracted as source:
                metadata = json.load(source)
        on_disk = json_file(installed / "package.json")
        if any(not isinstance(data, dict) or data.get("name") != name or data.get("version") != item["version"]
               for data in (metadata, on_disk)):
            raise ValueError(f"consumer {name} name or version differs from its locked tarball")
        if on_disk != metadata:
            raise ValueError(f"consumer {name} installed manifest differs from its locked tarball")
        verified[name] = {"version": item["version"], "sha512": base64.b64encode(actual).decode()}
    return verified


def consumer_identity(consumer: Path, tree: str) -> dict:
    return {"schema": "ocelli-package-consumer-v1", "tree": tree,
            "lock_sha256": digest(consumer / "package-lock.json"),
            "tarballs": consumer_tarballs(consumer)}


def verify_consumer_evidence(consumer: Path, evidence: Path, tree: str) -> dict:
    actual = consumer_identity(consumer, tree)
    if json_file(evidence) != actual:
        raise ValueError("packaging evidence does not match the staged tree, consumer lock and tarballs")
    return actual


def npm_audit_command(*, runtime: bool, workspace: bool) -> list[str]:
    command = ["npm", "audit", "--package-lock-only", "--json", "--audit-level=info",
               "--include=prod", "--include=optional", "--include=peer"]
    command.append("--omit=dev" if runtime else "--include=dev")
    if not workspace:
        command.append("--workspaces=false")
    return command


def nonnegative_count(value: object) -> int:
    if type(value) is not int or value < 0:
        raise ValueError("expected a nonnegative count")
    return value


def npm_result(report: dict) -> int:
    if "error" in report or report["auditReportVersion"] != 2:
        raise ValueError("not a complete npm v2 audit report")
    findings = report["vulnerabilities"]
    totals = report["metadata"]["vulnerabilities"]
    installed = report["metadata"]["dependencies"]
    if not isinstance(findings, dict) or nonnegative_count(installed["total"]) == 0:
        raise ValueError("empty npm dependency inventory")
    levels = ("info", "low", "moderate", "high", "critical")
    counts = {level: nonnegative_count(totals[level]) for level in levels}
    if (len(findings) != nonnegative_count(totals["total"])
            or any(counts[level] != sum(row["severity"] == level for row in findings.values())
                   for level in levels) or sum(counts.values()) != len(findings)):
        raise ValueError("inconsistent npm vulnerability counts")
    return len(findings)


def rust_result(report: dict) -> int:
    if "error" in report or nonnegative_count(report["database"]["advisory-count"]) == 0:
        raise ValueError("missing RustSec database")
    if nonnegative_count(report["lockfile"]["dependency-count"]) == 0:
        raise ValueError("empty Cargo dependency inventory")
    if report["settings"]["ignore"]:
        raise ValueError("unexpected RustSec ignore rules")
    vulnerabilities = report["vulnerabilities"]
    count = nonnegative_count(vulnerabilities["count"])
    if len(vulnerabilities["list"]) != count or vulnerabilities["found"] is not bool(count):
        raise ValueError("inconsistent RustSec vulnerability count")
    report_warnings = report.get("warnings", {})
    if not isinstance(report_warnings, dict) or any(not isinstance(rows, list) for rows in report_warnings.values()):
        raise ValueError("invalid RustSec warnings")
    return count + sum(len(rows) for rows in report_warnings.values())


def uv_result(report: dict) -> int:
    summary = report["summary"]
    if "error" in report or nonnegative_count(summary["audited_packages"]) == 0:
        raise ValueError("missing Python dependency inventory")
    total = 0
    for key in ("vulnerabilities", "adverse_statuses"):
        count = nonnegative_count(summary[key])
        if not isinstance(report[key], list) or len(report[key]) != count:
            raise ValueError(f"inconsistent Python audit count for {key}")
        total += count
    return total


def capture(command: list[str], cwd: Path, output: Path, env: dict[str, str], *, timeout: int = 180) -> int:
    with output.with_suffix(".stderr").open("wb") as errors, output.open("wb") as result:
        try:
            return subprocess.run(command, cwd=cwd, env=env, stdout=result, stderr=errors,
                                  timeout=timeout, check=False).returncode
        except (OSError, subprocess.TimeoutExpired) as exception:
            errors.write(f"{exception}\n".encode())
            return 2


def scan(
    label: str, lock: Path, command: list[str], cwd: Path, output: Path,
    env: dict[str, str], validate: Callable[[dict], int], *, repo: Path | None = None,
) -> dict:
    target = output / f"{label}.json"
    row = {"lock": str(lock), "command": command, "cwd": str(cwd), "stdout": target.name,
           "stderr": target.with_suffix(".stderr").name}
    try:
        row["lock_sha256"] = digest(lock)
        if repo is not None:
            row["index_sha256"] = index_digest(repo, lock)
            if row["index_sha256"] != row["lock_sha256"]:
                raise ValueError("working lock differs from Git index")
        code = capture(command, cwd, target, env)
        row["exit_code"] = code
        if digest(lock) != row["lock_sha256"]:
            raise ValueError("lock changed during scan")
        if repo is not None and index_digest(repo, lock) != row["index_sha256"]:
            raise ValueError("Git index lock changed during scan")
        findings = validate(json_file(target))
        # These tools use 0 for a clean collection and 1 for at least one
        # finding under the explicit report settings below.
        if code != int(findings != 0):
            raise ValueError("audit exit and complete report disagree")
        row.update(status="findings" if findings else "clean", findings=findings)
    except (KeyError, TypeError, ValueError, OSError) as exception:
        row.update(status="incomplete", error=str(exception))
    return row


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--consumer", type=Path, required=True)
    parser.add_argument("--consumer-evidence", type=Path, required=True,
                        help="receipt emitted by the package checker after its real installed proof")
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--uv", default="uv", help="pinned uv executable with audit support")
    args = parser.parse_args()
    repo = Path(subprocess.check_output(["git", "rev-parse", "--show-toplevel"], text=True).strip())
    output = args.out.resolve()
    output.mkdir(parents=True, exist_ok=True)
    if any(output.iterdir()):
        raise ValueError("report directory must be new or empty")
    consumer = args.consumer.resolve()
    evidence = args.consumer_evidence.resolve()
    tool_cache = output / "cache"
    env = {name: value for name, value in os.environ.items()
           if name.casefold() not in {"npm_config_omit", "npm_config_include", "node_env"}}
    env.update(npm_config_cache=str(tool_cache / "npm"), UV_CACHE_DIR=str(tool_cache / "uv"))
    uv = str(Path(args.uv).resolve()) if "/" in args.uv else args.uv
    scans = {}
    tree = staged_tree(repo)
    manifests = working_manifests(repo)
    manifest = {"started_utc": dt.datetime.now(dt.timezone.utc).isoformat(), "scans": scans,
                "tree": tree, "working_manifest_sha256": manifests,
                "head": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=repo, text=True).strip()}
    tool_versions = {}
    manifest["tools"] = tool_versions
    for tool, command in {"npm": ["npm", "--version"], "cargo-audit": ["cargo", "audit", "--version"],
                          "uv": [uv, "--version"]}.items():
        logfile = output / f"version-{tool}.out"
        code = capture(command, repo, logfile, env)
        tool_versions[tool] = {"exit_code": code, "version": logfile.read_text().strip()}
    try:
        manifest["consumer_evidence_sha256"] = digest(evidence)
        manifest["consumer_identity"] = verify_consumer_evidence(consumer, evidence, tree)
    except (KeyError, TypeError, ValueError, OSError, EOFError, tarfile.TarError) as exception:
        scans["npm-consumer-evidence"] = {"status": "incomplete", "error": str(exception)}
    npm_locks = tracked_paths(repo, "package-lock.json", ":(glob)**/package-lock.json")
    manifest["npm_locks"] = npm_locks
    expected_locks = {"package-lock.json": "root", "tools/bench/package-lock.json": "bench",
                      "tools/oracle/package-lock.json": "oracle"}
    if not expected_locks.keys() <= set(npm_locks):
        scans["npm-inventory"] = {"status": "incomplete", "error": "a standing npm lock is untracked"}
    for name in npm_locks:
        label = "npm-" + expected_locks.get(name, "path-" + quote(name, safe=""))
        lock = repo / name
        for runtime in (False, True):
            view = label + ("-runtime" if runtime else "")
            command = npm_audit_command(runtime=runtime, workspace=lock.parent == repo)
            scans[view] = scan(view, lock, command, lock.parent, output, env, npm_result, repo=repo)
    if "npm-consumer-evidence" not in scans:
        for runtime in (False, True):
            label = "npm-consumer-runtime" if runtime else "npm-consumer"
            command = npm_audit_command(runtime=runtime, workspace=False)
            scans[label] = scan(label, consumer / "package-lock.json", command, consumer, output, env, npm_result)
        try:
            if (digest(evidence) != manifest["consumer_evidence_sha256"]
                    or verify_consumer_evidence(consumer, evidence, tree) != manifest["consumer_identity"]):
                raise ValueError("packaging evidence changed during the consumer scan")
        except (KeyError, TypeError, ValueError, OSError, EOFError, tarfile.TarError) as exception:
            scans["npm-consumer-evidence"] = {"status": "incomplete", "error": str(exception)}

    cargo_locks = tracked_paths(repo, "Cargo.lock", ":(glob)**/Cargo.lock")
    database = output / "rustsec-db"
    status = capture(["git", "clone", "--depth=1", RUSTSEC, str(database)], repo,
                     output / "rustsec-fetch.out", env)
    if status:
        for lock_name in cargo_locks:
            scans[f"rust:{lock_name}"] = {"status": "incomplete", "error": "RustSec refresh failed"}
    else:
        manifest["rustsec_commit"] = subprocess.check_output(
            ["git", "-C", str(database), "rev-parse", "HEAD"], text=True).strip()
        for lock_name in cargo_locks:
            label = "rust-workspace" if lock_name == "Cargo.lock" else "rust-path-" + quote(lock_name, safe="")
            lock = repo / lock_name
            command = ["cargo", "audit", "--db", str(database), "--no-fetch", "--json",
                       "--deny", "warnings", "--file", str(lock)]
            scans[label] = scan(label, lock, command, repo, output, env, rust_result, repo=repo)
    if "Cargo.lock" not in cargo_locks or len(cargo_locks) < 2:
        scans["rust-inventory"] = {"status": "incomplete", "error": "tracked Cargo lock inventory is incomplete"}
    manifest["rustsec_locks"] = cargo_locks
    for platform in PLATFORMS:
        label = f"uv-{platform}"
        command = [uv, "audit", "--locked", "--output-format", "json", "--python-platform", platform]
        scans[label] = scan(label, repo / "uv.lock", command, repo, output, env, uv_result, repo=repo)

    try:
        if staged_tree(repo) != tree or working_manifests(repo) != manifests:
            raise ValueError("staged tree or working manifests changed during the audit")
        for row in scans.values():
            if "index_sha256" in row and digest(Path(row["lock"])) != row["index_sha256"]:
                raise ValueError(f"working lock changed after its scan: {row['lock']}")
    except (OSError, ValueError, subprocess.SubprocessError) as exception:
        scans["source-binding"] = {"status": "incomplete", "error": str(exception)}
    manifest["finished_utc"] = dt.datetime.now(dt.timezone.utc).isoformat()
    (output / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    for label, report in scans.items():
        print(f"{label}: {report['status']}" + (f" ({report['findings']})" if "findings" in report else ""))
    if any(report["status"] == "incomplete" for report in scans.values()) or any(
            item["exit_code"] for item in tool_versions.values()):
        return 2
    return int(any(report["status"] == "findings" for report in scans.values()))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, subprocess.SubprocessError) as failure:
        sys.stderr.write(f"audit collection incomplete: {failure}\n")
        sys.exit(2)
