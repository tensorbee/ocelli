"""The decode-graph checker's mpeg2-worker feature set, F-242's refusal.

The gate arm runs this file beside `test_pin_and_size_check.py` in the
`wasm` gate, the same pattern that gate's own unit suite travels with.

F-203 adds the volume-worker feature beside it: the same exact-set
refusal, and the volume graph check that pins what the fifth module
links.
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


class VolumeWorkerFeatureSet(unittest.TestCase):
    """F-203's volume-worker feature: the exact set in the decode-worker's
    pattern, and the manifest loop's acceptance beside the two video
    route names."""

    def manifest(self) -> dict:
        return d.load(d.WASM_CRATE)

    def test_the_declared_set_is_accepted(self):
        manifest = self.manifest()
        manifest["features"]["volume-worker"] = sorted(d.VOLUME_FEATURES)
        self.assertEqual(d.check_features(manifest), [])

    def test_the_tree_declares_the_exact_set(self):
        # The manifest itself, not a patched copy: the feature must exist
        # in the tree with exactly the F-203 edges.
        manifest = self.manifest()
        self.assertEqual(
            set(manifest["features"]["volume-worker"] or []),
            d.VOLUME_FEATURES)

    def test_volume_worker_enabling_an_extra_dependency_is_refused(self):
        manifest = self.manifest()
        manifest["features"]["volume-worker"] = sorted(
            d.VOLUME_FEATURES | {"dep:wgpu"})
        problems = d.check_features(manifest)
        self.assertTrue(
            any("volume-worker must enable" in problem
                for problem in problems),
            problems)

    def test_an_absent_volume_worker_feature_is_refused_by_name(self):
        manifest = self.manifest()
        del manifest["features"]["volume-worker"]
        problems = d.check_features(manifest)
        self.assertTrue(
            any("volume-worker is not a feature" in problem
                for problem in problems),
            problems)


class VolumeGraph(unittest.TestCase):
    """F-203's volume graph check, in the classify_video_graph pattern:
    the volume build resolves, links the renderer, the parser and the
    volume crate, and names nothing outside the reviewed route."""

    @staticmethod
    def tree(packages: list[str]) -> str:
        return "\n".join(f"{name} v0.1.0" for name in packages) + "\n"

    def render(self) -> str:
        return self.tree(["ocelli-wasm", "wgpu", "naga", "ocelli-render",
                          "ocelli-viewport", "ocelli-cache", "ocelli-core"])

    def test_the_clean_volume_graph_is_accepted(self):
        # The render set plus the decode route's pinned packages plus the
        # volume crate itself, and nothing else.
        volume = self.tree(["ocelli-wasm", "wgpu", "naga", "ocelli-render",
                            "ocelli-viewport", "ocelli-cache", "ocelli-core",
                            "ocelli-volume", "ocelli-dicom", "ocelli-codec",
                            "ocelli-pixel", "dicom-core", "jpeg-decoder"])
        self.assertEqual(
            d.classify_volume_graph(0, volume, 0, self.render()), [])

    def test_an_unresolved_volume_graph_is_refused(self):
        problems = d.classify_volume_graph(1, "", 0, self.render())
        self.assertTrue(
            any("volume-worker graph did not resolve" in problem
                for problem in problems),
            problems)

    def test_a_volume_graph_without_the_volume_crate_is_refused(self):
        volume = self.tree(["ocelli-wasm", "wgpu", "ocelli-render",
                            "ocelli-dicom", "ocelli-codec", "ocelli-pixel"])
        problems = d.classify_volume_graph(0, volume, 0, self.render())
        self.assertTrue(
            any("does not link ocelli-volume" in problem
                for problem in problems),
            problems)

    def test_a_volume_graph_without_the_parser_is_refused(self):
        volume = self.tree(["ocelli-wasm", "wgpu", "ocelli-render",
                            "ocelli-volume"])
        problems = d.classify_volume_graph(0, volume, 0, self.render())
        self.assertTrue(
            any("does not link the parser" in problem
                for problem in problems),
            problems)

    def test_a_package_outside_the_reviewed_route_is_refused_by_name(self):
        volume = self.tree(["ocelli-wasm", "wgpu", "naga", "ocelli-render",
                            "ocelli-viewport", "ocelli-cache", "ocelli-core",
                            "ocelli-volume", "ocelli-dicom", "ocelli-codec",
                            "ocelli-pixel", "some-future-decoder"])
        problems = d.classify_volume_graph(0, volume, 0, self.render())
        self.assertTrue(
            any("some-future-decoder" in problem
                for problem in problems),
            problems)


if __name__ == "__main__":
    unittest.main()
