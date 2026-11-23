"""The decode-graph checker's mpeg2-worker feature set, F-242's refusal.

The gate arm runs this file beside `test_pin_and_size_check.py` in the
`wasm` gate, the same pattern that gate's own unit suite travels with.
"""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import decode_graph_check as d  # noqa: E402


class Mpeg2WorkerFeatureSet(unittest.TestCase):
    def manifest(self) -> dict:
        """The tree's own manifest, which the merged decode-worker exact
        set already holds, so the only refusal in play is the mpeg2
        one."""
        return d.load(d.WASM_CRATE)

    def test_the_declared_set_is_accepted(self):
        manifest = self.manifest()
        manifest["features"]["mpeg2-worker"] = ["video-worker"]
        self.assertEqual(d.check_features(manifest), [])

    def test_mpeg2_worker_enabling_a_dependency_is_refused(self):
        manifest = self.manifest()
        manifest["features"]["mpeg2-worker"] = ["video-worker", "dep:wgpu"]
        problems = d.check_features(manifest)
        self.assertTrue(
            any("mpeg2-worker must enable video-worker and nothing else"
                in problem for problem in problems),
            problems)

    def test_an_absent_mpeg2_worker_feature_is_refused_by_name(self):
        manifest = self.manifest()
        del manifest["features"]["mpeg2-worker"]
        problems = d.check_features(manifest)
        self.assertTrue(
            any("mpeg2-worker is not a feature" in problem
                for problem in problems),
            problems)


if __name__ == "__main__":
    unittest.main()
