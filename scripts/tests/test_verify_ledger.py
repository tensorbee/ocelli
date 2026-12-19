#!/usr/bin/env python3
"""F-310 AC11 and AC12. The unavailable capability in the ledger and trailer.

    python3 -B -m unittest discover -s scripts/tests -p test_verify_ledger.py

The expected trailer tail and the refused values are the plan's,
`.claude/plans/F-310-design.md` AC11, not read off the implementation.
"""

from __future__ import annotations

import argparse
import contextlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

import verify_ledger  # noqa: E402

TREE = "1" * 40
OTHER = "2" * 40
CASES = ["video_h264_mp4", "video_h264_ts", "video_hevc_main_mp4",
         "video_hevc_main_ts"]


def native_record(host: str, available: bool) -> dict:
    backend = {"darwin": "videotoolbox", "linux": "vaapi"}[host] if available else "none"
    return {
        "schema": "ocelli-native-video-record-v1", "host": host,
        "expected": backend,
        "backend": backend,
        "registered": available, "primed": True if available else None,
        "state": "available" if available else "unavailable",
        "reason": None if available else f"no-backend-declared-for-{host}",
        "profile": "equipped-native" if available else "equipped",
        "binarySha256": "a" * 64,
        "invocations": ["video/native-scrubber"], "cases": CASES,
    }


def tree_record(tree: str, native: dict) -> dict:
    return {"schema": "ocelli-viewer-capability-tree-v1", "tree": tree,
            "nativeVideo": native}


class Ledger(unittest.TestCase):
    def setUp(self) -> None:
        self.directory = tempfile.TemporaryDirectory()
        root = Path(self.directory.name)
        self.capabilities = root / "viewer-browser"
        self.capabilities.mkdir()
        self.patches = [
            patch.object(verify_ledger, "LEDGER", root / "ledger.json"),
            patch.object(verify_ledger, "CAPABILITY_DIR", self.capabilities),
            # The recording host is this test's to set, so the darwin and
            # linux rows run on any machine.
            patch.object(verify_ledger, "recording_host", lambda: self.host),
        ]
        self.host = "linux"
        for item in self.patches:
            item.start()

    def tearDown(self) -> None:
        for item in self.patches:
            item.stop()
        self.directory.cleanup()

    def write(self, body: object, tree: str = TREE) -> None:
        text = body if isinstance(body, str) else json.dumps(body)
        (self.capabilities / f"capability-{tree}.json").write_text(text)

    def record(self, profile: str = "sprint") -> None:
        args = argparse.Namespace(
            corpus="pass", tree=TREE, gates="fmt,viewer-browser",
            profile=profile, agent="test", comparison_report="")
        with contextlib.redirect_stdout(io.StringIO()):
            verify_ledger.cmd_record(args)

    def trailer(self) -> str:
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            self.assertEqual(verify_ledger.cmd_trailer(
                argparse.Namespace(tree=TREE)), 0)
        return out.getvalue().splitlines()[0]

    def test_linux_record_accepts_vaapi(self) -> None:
        self.write(tree_record(TREE, native_record("linux", True)))
        self.record()
        entry = verify_ledger.entry_for(TREE)
        self.assertEqual((entry["host"], entry["unavailable"]), ("linux", []))

    def test_win32_record_derives_unavailable_and_the_trailer_names_it(self) -> None:
        self.host = "win32"
        self.write(tree_record(TREE, native_record("win32", False)))
        self.record()
        entry = verify_ledger.entry_for(TREE)
        self.assertEqual(entry["host"], "win32")
        self.assertEqual(entry["unavailable"], [{
            "capability": "native-video", "host": "win32",
            "reason": "no-backend-declared-for-win32",
            "invocations": ["video/native-scrubber"], "cases": CASES}])
        self.assertTrue(self.trailer().endswith(
            f"tree={TREE[:12]} unavailable=native-video@win32"))

    def test_mac_record_keeps_the_trailer_bytes_of_today(self) -> None:
        self.host = "darwin"
        self.write(tree_record(TREE, native_record("darwin", True)))
        self.record()
        entry = verify_ledger.entry_for(TREE)
        self.assertEqual((entry["host"], entry["unavailable"]), ("darwin", []))
        self.assertEqual(
            self.trailer(),
            f"Ocelli-Verify: profile=sprint gates=fmt,viewer-browser "
            f"corpus=pass tree={TREE[:12]}")

    def test_feature_profile_needs_no_capability_record(self) -> None:
        self.record("feature")
        self.assertNotIn("unavailable", verify_ledger.entry_for(TREE))

    def refused(self, profile: str = "sprint") -> str:
        with self.assertRaises(SystemExit) as raised:
            self.record(profile)
        self.assertIsNone(verify_ledger.entry_for(TREE))
        return str(raised.exception.code)

    def test_absent_record_refuses_sprint_and_release(self) -> None:
        for profile in ("sprint", "release"):
            self.assertIn("no native video capability record for tree",
                          self.refused(profile))

    def test_record_for_another_tree_refuses(self) -> None:
        self.write(tree_record(OTHER, native_record("linux", True)))
        self.assertIn(f"names tree {OTHER[:12]}, not {TREE[:12]}",
                      self.refused())

    def test_malformed_records_refuse(self) -> None:
        good = native_record("linux", True)
        for body in (
            "{not json",
            tree_record(TREE, {**good, "host": "plan9"}),
            tree_record(TREE, {**good, "reason": "no-backend-declared-for-linux"}),
            tree_record(TREE, {**good, "cases": CASES[:3]}),
            tree_record(TREE, {**good, "extra": 1}),
            tree_record(TREE, {**native_record("darwin", True), "profile": "equipped"}),
            tree_record(TREE, {**good, "binarySha256": "x"}),
            tree_record(TREE, {**good, "expected": "videotoolbox"}),
            {**tree_record(TREE, good), "schema": "other"},
            {"schema": "ocelli-viewer-capability-tree-v1", "nativeVideo": good},
        ):
            self.write(body)
            self.assertIn("is malformed", self.refused(), body)


    def test_a_self_contradictory_available_record_refuses(self) -> None:
        # A record for a host with no declared backend cannot claim availability.
        self.host = "win32"
        forged = {**native_record("win32", False), "state": "available",
                  "reason": None, "profile": "equipped-native",
                  "binarySha256": "x"}
        self.write(tree_record(TREE, forged))
        self.assertIn("is malformed", self.refused())
        self.write(tree_record(TREE, {**forged, "binarySha256": "a" * 64}))
        self.assertIn("is malformed", self.refused())
        self.host = "darwin"
        healthy = native_record("darwin", True)
        for body in ({**healthy, "registered": False},
                     {**healthy, "primed": False},
                     {**healthy, "primed": None},
                     {**healthy, "backend": "none"},
                     {**healthy, "expected": "none", "backend": "none"}):
            self.write(tree_record(TREE, body))
            self.assertIn("is malformed", self.refused(), body)

    def test_a_record_made_on_another_host_refuses(self) -> None:
        self.write(tree_record(TREE, native_record("darwin", True)))
        self.assertIn("was made on darwin, not on this host linux", self.refused())
        self.host = "darwin"
        self.write(tree_record(TREE, native_record("linux", True)))
        self.assertIn("was made on linux, not on this host darwin", self.refused())


class CheckCommit(unittest.TestCase):
    def check(self, value: str | None) -> tuple[int, str]:
        line = f"Ocelli-Verify: profile=sprint gates=fmt corpus=pass tree={TREE[:12]}"
        if value is not None:
            line += f" unavailable={value}"

        def fake_git(*args: str) -> str:
            return f"subject\n\n{line}\n" if args[0] == "log" else TREE

        out = io.StringIO()
        with patch.object(verify_ledger, "git", fake_git), \
                contextlib.redirect_stdout(out):
            code = verify_ledger.cmd_check_commit(argparse.Namespace(
                rev="HEAD", require_corpus=False, require_comparison=False))
        return code, out.getvalue()

    def test_closed_unavailable_vocabulary(self) -> None:
        for value in (None, "native-video@linux", "native-video@win32",
                      "native-video@darwin,native-video@linux"):
            self.assertEqual(self.check(value)[0], 0, value)
        for value in ("native-video@plan9", "gpu@linux", "native-video",
                      "native-video@linux,", ""):
            code, output = self.check(value)
            self.assertEqual(code, 1, value)
            self.assertIn("unavailable capability outside the closed set",
                          output)


if __name__ == "__main__":
    unittest.main()
