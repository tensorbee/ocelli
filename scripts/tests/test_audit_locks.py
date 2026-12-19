"""Offline controls for the dependency audit evidence collector."""
import base64
from contextlib import redirect_stdout
import copy
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import audit_locks
from audit_locks import (consumer_identity, consumer_tarballs, json_file, npm_audit_command, npm_result,
                         rust_result, scan, staged_tree, tracked_paths, uv_result,
                         verify_consumer_evidence, working_manifests)


class AuditReportShape(unittest.TestCase):
    def test_missing_malformed_and_nonobject_reports(self):
        with tempfile.TemporaryDirectory() as work:
            output = Path(work) / "report.json"
            with self.assertRaises(FileNotFoundError):
                json_file(output)
            output.write_text("truncated", encoding="utf-8")
            with self.assertRaises(json.JSONDecodeError):
                json_file(output)
            output.write_text("[]", encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "expected a JSON object"):
                json_file(output)

    def check_reports(self, parser, good, variants):
        self.assertEqual(parser(good), 0)
        for update, error in variants:
            with self.subTest(error=error):
                bad = copy.deepcopy(good)
                update(bad)
                with self.assertRaisesRegex(ValueError, error):
                    parser(bad)

    def test_npm_error_empty_graph_and_counts_are_distinct(self):
        totals = {"info": 0, "low": 0, "moderate": 0, "high": 0, "critical": 0, "total": 0}
        good = {"auditReportVersion": 2, "vulnerabilities": {},
                "metadata": {"dependencies": {"total": 1}, "vulnerabilities": totals}}
        self.check_reports(npm_result, good, [
            (lambda row: row.update(error={"code": "EAUDIT"}), "complete npm v2"),
            (lambda row: row.update(auditReportVersion=1), "complete npm v2"),
            (lambda row: row["metadata"]["dependencies"].update(total=0), "empty npm"),
            (lambda row: row["metadata"]["vulnerabilities"].update(total=-1), "nonnegative count"),
            (lambda row: row["metadata"]["vulnerabilities"].update(total=1), "inconsistent npm"),
            (lambda row: row["vulnerabilities"].update(pkg={"severity": "low"}), "inconsistent npm"),
        ])

    def test_rustsec_report_validates_db_graph_settings_and_counts(self):
        good = {"database": {"advisory-count": 1}, "lockfile": {"dependency-count": 1},
                "settings": {"ignore": []}, "warnings": {},
                "vulnerabilities": {"found": False, "list": [], "count": 0}}
        self.check_reports(rust_result, good, [
            (lambda row: row.update(error="missing"), "missing RustSec database"),
            (lambda row: row["database"].update({"advisory-count": 0}), "missing RustSec database"),
            (lambda row: row["lockfile"].update({"dependency-count": 0}), "empty Cargo"),
            (lambda row: row["settings"].update(ignore=["ignored"]), "unexpected RustSec ignore"),
            (lambda row: row["warnings"].update(unmaintained={}), "invalid RustSec warnings"),
            (lambda row: row["vulnerabilities"].update(count=1), "inconsistent RustSec"),
            (lambda row: row["vulnerabilities"].update(found=True), "inconsistent RustSec"),
        ])

    def test_uv_report_validates_graph_and_both_counts(self):
        good = {"summary": {"audited_packages": 1, "vulnerabilities": 0, "adverse_statuses": 0},
                "vulnerabilities": [], "adverse_statuses": []}
        self.check_reports(uv_result, good, [
            (lambda row: row.update(error="unreachable"), "missing Python dependency"),
            (lambda row: row["summary"].update(audited_packages=0), "missing Python dependency"),
            (lambda row: row["summary"].update(vulnerabilities=1), "count for vulnerabilities"),
            (lambda row: row["summary"].update(adverse_statuses=1), "count for adverse_statuses"),
        ])


class AuditLocks(unittest.TestCase):
    def setUp(self):
        self.work = tempfile.TemporaryDirectory()
        self.addCleanup(self.work.cleanup)
        self.root = Path(self.work.name).resolve()
        self.reports = self.root / "reports"
        self.reports.mkdir()

    def test_tracks_root_and_new_nested_locks(self):
        subprocess.run(["git", "init", "--quiet"], cwd=self.root, check=True)
        names = ("package-lock.json", "tools/new/nested/package-lock.json")
        for name in names:
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text("{}", encoding="utf-8")
            subprocess.run(["git", "add", name], cwd=self.root, check=True)
        self.assertEqual(tracked_paths(self.root, "package-lock.json", ":(glob)**/package-lock.json"),
                         list(names))

    def test_source_binding_matches_actual_git_tree_and_refuses_working_manifest_drift(self):
        subprocess.run(["git", "init", "--quiet"], cwd=self.root, check=True)
        manifest = self.root / "package.json"
        manifest.write_text("{}", encoding="utf-8")
        subprocess.run(["git", "add", manifest.name], cwd=self.root, check=True)
        expected = subprocess.check_output(["git", "write-tree"], cwd=self.root, text=True).strip()
        self.assertEqual(staged_tree(self.root), expected)
        self.assertEqual(working_manifests(self.root), {manifest.name: hashlib.sha256(b"{}").hexdigest()})
        manifest.write_text('{"unstaged":true}', encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "working manifest differs"):
            working_manifests(self.root)
        self.assertEqual(staged_tree(self.root), expected)

    def test_npm_views_are_explicit(self):
        combined = npm_audit_command(runtime=False, workspace=True)
        runtime = npm_audit_command(runtime=True, workspace=False)
        self.assertTrue({"--include=dev", "--include=prod", "--include=optional", "--include=peer"}
                        <= set(combined))
        self.assertNotIn("--include=dev", runtime)
        self.assertIn("--omit=dev", runtime)
        self.assertIn("--workspaces=false", runtime)

    def test_nonempty_report_directory_is_refused(self):
        (self.reports / "old-report.json").touch()
        argv = ["audit_locks.py", "--consumer", str(self.root / "consumer"),
                "--consumer-evidence", str(self.root / "receipt.json"), "--out", str(self.reports)]
        with (patch.object(sys, "argv", argv),
              patch.object(audit_locks.subprocess, "check_output", return_value=str(self.root)),
              self.assertRaisesRegex(ValueError, "new or empty")):
            audit_locks.main()

    def test_refuses_missing_lock_and_working_index_mismatch_before_tool_run(self):
        subprocess.run(["git", "init", "--quiet"], cwd=self.root, check=True)
        name = self.root / "package-lock.json"
        command = [sys.executable, "-c", "print('{}')"]
        def run():
            return scan("example", name, command, self.root, self.reports, dict(os.environ),
                        lambda result: 0, repo=self.root)
        self.assertEqual(run()["status"], "incomplete")
        name.write_text('{"staged":1}', encoding="utf-8")
        self.assertIn("missing or unresolved in the Git index", run()["error"])
        subprocess.run(["git", "add", name.name], cwd=self.root, check=True)
        self.assertEqual(run()["status"], "clean")
        name.write_text('{"unstaged":1}', encoding="utf-8")
        (self.reports / "example.json").unlink()
        mismatch = run()
        self.assertEqual(mismatch["status"], "incomplete")
        self.assertIn("differs from Git index", mismatch["error"])
        self.assertFalse((self.reports / "example.json").exists())

    def test_scan_refuses_report_drift_or_inconsistent_exit(self):
        lock = self.root / "package-lock.json"
        lock.write_text("{}", encoding="utf-8")
        for script, message in [
            ("import sys; print('{}'); sys.exit(1)", "exit and complete report disagree"),
            ("print('not JSON')", "Expecting value"),
            ("print('[]')", "expected a JSON object"),
            ("from pathlib import Path; Path('package-lock.json').write_text('changed'); print('{}')",
             "lock changed during scan"),
        ]:
            with self.subTest(message=message):
                result = scan("example", lock, [sys.executable, "-c", script], self.root,
                              self.reports, dict(os.environ), lambda report: 0)
                self.assertEqual(result["status"], "incomplete")
                self.assertIn(message, result["error"])

    def test_scan_refuses_index_changes_during_collection(self):
        subprocess.run(["git", "init", "--quiet"], cwd=self.root, check=True)
        lock = self.root / "package-lock.json"
        lock.write_text("{}", encoding="utf-8")
        subprocess.run(["git", "add", lock.name], cwd=self.root, check=True)
        script = (
            "import subprocess; from pathlib import Path; "
            "path = Path('package-lock.json'); path.write_text('staged during scan'); "
            "subprocess.run(['git', 'add', str(path)], check=True); "
            "path.write_text('{}'); print('{}')"
        )
        result = scan("example", lock, [sys.executable, "-c", script], self.root, self.reports,
                      dict(os.environ), lambda report: 0, repo=self.root)
        self.assertEqual(result["status"], "incomplete")
        self.assertIn("Git index lock changed", result["error"])

    def make_consumer(self):
        candidate = self.root / "consumer"
        candidate.mkdir()
        entries = {}
        for short in ("core", "react", "wasm"):
            relative = f"node_modules/@ocelli/{short}"
            on_disk = candidate / relative
            on_disk.mkdir(parents=True)
            name, version = f"@ocelli/{short}", "0.0.1"
            metadata = json.dumps({"name": name, "version": version}).encode()
            (on_disk / "package.json").write_bytes(metadata)
            tarball = candidate / f"{short}.tgz"
            with tarfile.open(tarball, "w:gz") as archive:
                member = tarfile.TarInfo("package/package.json")
                member.size = len(metadata)
                archive.addfile(member, io.BytesIO(metadata))
            match = base64.b64encode(hashlib.sha512(tarball.read_bytes()).digest()).decode()
            entries[relative] = {"version": version, "resolved": f"file:{short}.tgz",
                                 "integrity": f"sha512-{match}"}
        (candidate / "package-lock.json").write_text(json.dumps({"packages": entries}), encoding="utf-8")
        return candidate

    def test_consumers_require_matching_sha512(self):
        candidate = self.make_consumer()
        self.assertEqual(set(consumer_tarballs(candidate)), {"@ocelli/core", "@ocelli/react", "@ocelli/wasm"})
        with (candidate / "core.tgz").open("ab") as archive:
            archive.write(b"byte drift")
        with self.assertRaisesRegex(ValueError, "SHA512 mismatch"):
            consumer_tarballs(candidate)

    def test_consumers_refuse_missing_tarball_and_workspace_link(self):
        candidate = self.make_consumer()
        (candidate / "core.tgz").unlink()
        with self.assertRaisesRegex(ValueError, "does not resolve to a .tgz"):
            consumer_tarballs(candidate)
        lock = candidate / "package-lock.json"
        doc = json.loads(lock.read_text())
        doc["packages"]["node_modules/@ocelli/core"]["link"] = True
        lock.write_text(json.dumps(doc), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "not a local tarball installation"):
            consumer_tarballs(candidate)

    def test_consumer_manifest_must_be_a_readable_regular_file(self):
        candidate = self.make_consumer()
        with patch.object(tarfile.TarFile, "extractfile", return_value=None):
            with self.assertRaisesRegex(ValueError, "unreadable tarball manifest"):
                consumer_tarballs(candidate)
        tarball = candidate / "core.tgz"
        with tarfile.open(tarball, "w:gz") as archive:
            member = tarfile.TarInfo("package/package.json")
            member.type = tarfile.DIRTYPE
            archive.addfile(member)
        lock = candidate / "package-lock.json"
        doc = json.loads(lock.read_text())
        match = base64.b64encode(hashlib.sha512(tarball.read_bytes()).digest()).decode()
        doc["packages"]["node_modules/@ocelli/core"]["integrity"] = f"sha512-{match}"
        lock.write_text(json.dumps(doc), encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "invalid tarball manifest"):
            consumer_tarballs(candidate)

    def test_installed_manifest_must_match_locked_archive(self):
        candidate = self.make_consumer()
        manifest = candidate / "node_modules/@ocelli/core/package.json"
        manifest.write_text(
            '{"name": "@ocelli/core", "version": "0.0.2"}', encoding="utf-8",
        )
        with self.assertRaisesRegex(ValueError, "name or version differs"):
            consumer_tarballs(candidate)
        manifest.write_text(
            '{"name": "@ocelli/core", "version": "0.0.1", "dependencies": {"other": "1.0.0"}}',
            encoding="utf-8",
        )
        with self.assertRaisesRegex(ValueError, "manifest differs from its locked tarball"):
            consumer_tarballs(candidate)

    def test_packaging_evidence_binds_tree_lock_and_tarballs(self):
        candidate = self.make_consumer()
        evidence = self.root / "consumer-evidence.json"
        tree = "a" * 40
        identity = consumer_identity(candidate, tree)
        evidence.write_text(json.dumps(identity), encoding="utf-8")
        self.assertEqual(verify_consumer_evidence(candidate, evidence, tree), identity)
        with self.assertRaisesRegex(ValueError, "does not match the staged tree"):
            verify_consumer_evidence(candidate, evidence, "b" * 40)
        with (candidate / "package-lock.json").open("a", encoding="utf-8") as lock:
            lock.write("\n")
        with self.assertRaisesRegex(ValueError, "does not match the staged tree"):
            verify_consumer_evidence(candidate, evidence, tree)

    def test_consumer_tarball_drift_during_an_otherwise_successful_scan(self):
        output = self.root / "audit"
        evidence = self.root / "consumer-evidence.json"
        evidence.write_text("{}", encoding="utf-8")
        argv = ["audit_locks.py", "--consumer", str(self.root / "consumer"),
                "--consumer-evidence", str(evidence), "--out", str(output)]
        npm_inventory = ["package-lock.json", "tools/bench/package-lock.json", "tools/oracle/package-lock.json"]
        rust_inventory = ["Cargo.lock", "vendor/probe/Cargo.lock", "tools/probe/Cargo.lock"]
        def tool(command, cwd, logfile, env):
            logfile.write_text("probe version", encoding="utf-8")
            return 0
        summaries = [{"tarballs": "before"}, {"tarballs": "after"}]
        with (patch.object(sys, "argv", argv),
              patch.object(audit_locks, "tracked_paths", side_effect=[npm_inventory, rust_inventory]),
              patch.object(audit_locks, "staged_tree", return_value="a" * 40),
              patch.object(audit_locks, "working_manifests", return_value={}),
              patch.object(audit_locks, "verify_consumer_evidence", side_effect=summaries),
              patch.object(audit_locks, "capture", side_effect=tool),
              patch.object(audit_locks, "scan", side_effect=lambda *a, **k: {"status": "clean", "findings": 0}),
              patch.object(audit_locks.subprocess, "check_output", side_effect=[str(self.root), "head", "db"]),
              redirect_stdout(io.StringIO())):
            self.assertEqual(audit_locks.main(), 2)
        recorded = json.loads((output / "manifest.json").read_text())["scans"]
        self.assertEqual(recorded["npm-consumer-evidence"]["status"], "incomplete")
        self.assertIn("packaging evidence changed", recorded["npm-consumer-evidence"]["error"])
        self.assertIn("rust-path-vendor%2Fprobe%2FCargo.lock", recorded)
        self.assertIn("rust-path-tools%2Fprobe%2FCargo.lock", recorded)


if __name__ == "__main__":
    unittest.main()
