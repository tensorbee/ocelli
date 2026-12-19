"""Offline controls for the optional installed package evidence hook."""
from contextlib import redirect_stdout
import io
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import package_check


class PackageEvidence(unittest.TestCase):
    def test_unstaged_or_untracked_packaging_inputs_are_refused(self):
        for status, untracked in ((1, ""), (0, "future-source.ts\0")):
            with self.subTest(status=status, untracked=bool(untracked)):
                outcomes = [subprocess.CompletedProcess("diff", status, stdout=""),
                            subprocess.CompletedProcess("ls-files", 0, stdout=untracked)]
                with (patch.object(package_check, "run", side_effect=outcomes),
                      self.assertRaisesRegex(ValueError, "working sources matching the staged tree")):
                    package_check.packaging_tree()

    def test_source_drift_stops_the_receipt_before_consumer_identity(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)
            with (patch.object(package_check, "packaging_tree", return_value="changed"),
                  patch.object(package_check.audit_locks, "consumer_identity") as identity):
                with self.assertRaisesRegex(ValueError, "staged tree changed"):
                    package_check.write_consumer_evidence(path, "original")
            identity.assert_not_called()
            self.assertFalse((path / "consumer-evidence.json").exists())

    def test_consumer_proof_is_required_before_the_receipt_is_written(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "node_modules").mkdir()
            for name in [package_check.RELEASE_POLICY, package_check.RELEASE_COMMAND]:
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("", encoding="utf-8")
            for name in package_check.PACKAGES:
                path = root / "packages" / name / "package.json"
                path.parent.mkdir(parents=True)
                path.write_text("{}", encoding="utf-8")
            receipt = {"schema": "ocelli-package-consumer-v1", "tree": "test",
                       "lock_sha256": "lock", "tarballs": {}}
            for mode, problems in (("fail", ["consumer proof refused"]), ("pass", []),
                                   ("existing", []), ("drift", [])):
                with self.subTest(mode=mode):
                    output = root / mode
                    output.mkdir()
                    if mode == "existing":
                        (output / "stale.json").touch()
                    arguments = ["package_check.py", "--no-publish-dry-run",
                                 "--consumer-evidence", str(output)]
                    def pack(destination):
                        return destination / f"{destination.name}.tgz", []
                    with (patch.object(sys, "argv", arguments),
                          patch.object(package_check, "ROOT", root),
                          patch.object(package_check, "run", return_value=subprocess.CompletedProcess(
                              "probe", 0, stdout="", stderr="")),
                          patch.object(package_check, "packaging_tree",
                                       side_effect=["test", "changed" if mode == "drift" else "test"]),
                          patch.object(package_check, "release_policy_problems", return_value=[]),
                          patch.object(package_check, "workspace_version", return_value="0.0.1"),
                          patch.object(package_check, "check_manifest", return_value=[]),
                          patch.object(package_check, "tarball_paths", side_effect=pack),
                          patch.object(package_check, "check_tarball", return_value=[]),
                          patch.object(package_check, "embedded_document_problems", return_value=[]),
                          patch.object(package_check, "wasm_identity_from_tarball", return_value=[]),
                          patch.object(package_check, "check_consumer", return_value=problems) as proof,
                          patch.object(package_check.audit_locks, "consumer_identity", return_value=receipt),
                          redirect_stdout(io.StringIO())):
                        self.assertEqual(package_check.main(), int(mode != "pass"))
                    if mode == "existing":
                        proof.assert_not_called()
                    else:
                        proof.assert_called_once()
                    path = output / "consumer-evidence.json"
                    if mode != "pass":
                        self.assertFalse(path.exists())
                    else:
                        self.assertEqual(json.loads(path.read_text()), receipt)


if __name__ == "__main__":
    unittest.main()
