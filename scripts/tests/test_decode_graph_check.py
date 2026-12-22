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
from subprocess import CompletedProcess
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import decode_graph_check as d  # noqa: E402


class CargoOutput(unittest.TestCase):
    @patch.object(d.subprocess, "run")
    def test_successful_graph_uses_plain_stdout_without_progress(self, run):
        graph = "ocelli-wasm v0.1.0\nflate2 v1.1.0\n"
        run.return_value = CompletedProcess([], 0, graph, "  Downloaded flate2 v1.1.0\n")

        self.assertEqual(d.cargo_tree(["--prefix", "none"]), (0, graph))
        self.assertIn("--color=never", run.call_args.args[0])

    @patch.object(d.subprocess, "run")
    def test_failed_graph_keeps_cargo_diagnostic(self, run):
        diagnostic = "error: could not resolve the dependency graph\n"
        run.return_value = CompletedProcess([], 101, "", diagnostic)

        self.assertEqual(d.cargo_tree([]), (101, diagnostic))

    @patch.object(d.subprocess, "run")
    def test_workspace_features_use_plain_cargo_output(self, run):
        run.return_value = CompletedProcess([], 0, "wgpu v30.0.1|std,webgpu\n", "")

        self.assertEqual(d.wgpu_features("wasm32-unknown-unknown"), (0, {"std", "webgpu"}))
        self.assertIn("--color=never", run.call_args.args[0])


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


class LazyDicomReaders(unittest.TestCase):
    """The parser-only routes and F-330's document worker.

    The two lazy reader routes name only `dep:ocelli-dicom`. The document
    worker is the same parser ownership plus the JSON and content-tree
    types, so its exact edge set is pinned and every missing or extra edge
    is refused. The graph checks below still bound all three routes to the
    parser-only allowed set, with no codec or renderer.
    """

    def test_parser_is_owned_by_the_named_features(self):
        manifest = d.load(d.WASM_CRATE)
        for worker in ("conformance-worker", "waveform-worker"):
            with self.subTest(worker=worker):
                self.assertEqual(manifest["features"][worker],
                                 ["dep:ocelli-dicom"])
        self.assertEqual(set(manifest["features"]["document-worker"] or []),
                         d.DOCUMENT_WORKER_FEATURES)
        self.assertEqual(d.check_features(manifest), [])

    def test_document_worker_exact_edges_are_enforced(self):
        message = ("document-worker must enable exactly the document "
                   "codec edges ocelli-dicom, serde and serde_json, and "
                   "nothing else")
        for missing in ("dep:ocelli-dicom", "dep:serde", "dep:serde_json"):
            with self.subTest(missing=missing):
                manifest = d.load(d.WASM_CRATE)
                manifest["features"]["document-worker"] = [
                    edge for edge in d.DOCUMENT_WORKER_FEATURES
                    if edge != missing]
                self.assertIn(message, d.check_features(manifest))
        for extra in ("dep:ocelli-codec", "dep:ocelli-pixel", "dep:wgpu",
                      "render-worker", "video-worker"):
            with self.subTest(extra=extra):
                manifest = d.load(d.WASM_CRATE)
                manifest["features"]["document-worker"] = sorted(
                    d.DOCUMENT_WORKER_FEATURES | {extra})
                self.assertIn(message, d.check_features(manifest))
        manifest = d.load(d.WASM_CRATE)
        del manifest["features"]["document-worker"]
        self.assertIn(message, d.check_features(manifest))

    def test_renderer_or_alternate_entry_is_refused(self):
        for worker in ("conformance-worker", "waveform-worker"):
            with self.subTest(worker=worker):
                manifest = d.load(d.WASM_CRATE)
                manifest["features"][worker].append("render-worker")
                manifest["features"]["extras"] = [worker]
                self.assertIn(f"{worker} must enable only ocelli-dicom",
                              d.check_features(manifest))
                self.assertIn(f"feature extras enables {worker} from outside its route",
                              d.check_features(manifest))
        manifest = d.load(d.WASM_CRATE)
        manifest["features"]["document-worker"].append("render-worker")
        manifest["features"]["extras"] = ["document-worker"]
        problems = d.check_features(manifest)
        self.assertIn(
            "document-worker must enable exactly the document codec edges "
            "ocelli-dicom, serde and serde_json, and nothing else",
            problems)
        self.assertIn(
            "feature extras enables document-worker from outside its route",
            problems)

    def test_reader_graph_has_parser_and_no_codec_or_renderer(self):
        graph = "ocelli-wasm v0.1.0\nocelli-dicom v0.1.0\n"
        for worker in d.DICOM_READER_FEATURES:
            with self.subTest(worker=worker):
                self.assertEqual(d.classify_dicom_reader_graph(worker, 0, graph), [])
                self.assertIn(f"{worker} links crates outside the reviewed route: ocelli-codec, wgpu",
                              d.classify_dicom_reader_graph(
                                  worker, 0, graph + "ocelli-codec v0.1.0\nwgpu v30.0.1\n"))

    def test_failed_graph_and_graph_without_parser_are_distinct(self):
        graph = "ocelli-wasm v0.1.0\n"
        for worker in d.DICOM_READER_FEATURES:
            with self.subTest(worker=worker):
                self.assertEqual(d.classify_dicom_reader_graph(worker, 1, graph),
                                 [f"{worker} graph did not resolve"])
                self.assertEqual(d.classify_dicom_reader_graph(worker, 0, graph),
                                 [f"{worker} does not link the parser"])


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


class ForeignWorkerNameRefusals(unittest.TestCase):
    """Slice C1 review pass 1, S1. The manifest loop refuses any other
    feature that names a worker feature, because naming one re-links that
    worker's codec and parser edges from outside its route. The volume and
    mpeg2 worker names carry those edges too, so they join the decode and
    video ones in the refused tuple."""

    def manifest_with_extras(self, name: str) -> dict:
        manifest = d.load(d.WASM_CRATE)
        manifest["features"]["extras"] = [name]
        return manifest

    def test_a_feature_naming_volume_worker_is_refused(self):
        problems = d.check_features(self.manifest_with_extras("volume-worker"))
        self.assertTrue(
            any("feature extras enables volume-worker from outside its route"
                in problem for problem in problems),
            problems)

    def test_a_feature_naming_mpeg2_worker_is_refused(self):
        problems = d.check_features(self.manifest_with_extras("mpeg2-worker"))
        self.assertTrue(
            any("feature extras enables mpeg2-worker from outside its route"
                in problem for problem in problems),
            problems)


class VolumeGraph(unittest.TestCase):
    """F-203's volume graph check, in the classify_video_graph pattern:
    the volume build resolves, links the renderer, the parser and the
    volume and compute crates, and names only the reviewed route. Slice C1
    review pass 1, S2: because `ocelli-volume` is already in the render
    graph through `ocelli-render` and `ocelli-viewport`, the package-set
    subtraction cannot see the route's edge, so the checker also takes a
    depth-1 walk of the volume build and refuses a volume crate that is
    not a direct dependency of `ocelli-wasm`."""

    @staticmethod
    def tree(packages: list[str]) -> str:
        return "\n".join(f"{name} v0.1.0" for name in packages) + "\n"

    def render(self) -> str:
        return self.tree(["ocelli-wasm", "wgpu", "naga", "ocelli-render",
                          "ocelli-viewport", "ocelli-cache", "ocelli-core"])

    def direct(self) -> str:
        """The depth-1 walk of the volume build: the root and its own
        dependency list, including volume assembly and F-129's reslice provider."""
        return self.tree(["ocelli-wasm", "wgpu", "ocelli-cache",
                          "ocelli-core", "ocelli-render", "ocelli-viewport",
                          "ocelli-volume", "ocelli-compute", "ocelli-dicom", "ocelli-codec",
                          "ocelli-pixel", "wasm-bindgen", "web-sys"])

    def classify(self, volume: str, render: str | None = None,
                 direct: str | None = None,
                 direct_code: int = 0) -> list[str]:
        return d.classify_volume_graph(0, volume, 0, render or self.render(),
                                       direct_code,
                                       self.direct() if direct is None
                                       else direct)

    def test_the_clean_volume_graph_is_accepted(self):
        # The render set plus the decode route's pinned packages plus the
        # direct volume and reslice providers.
        volume = self.tree(["ocelli-wasm", "wgpu", "naga", "ocelli-render",
                            "ocelli-viewport", "ocelli-cache", "ocelli-core",
                            "ocelli-volume", "ocelli-compute", "ocelli-dicom", "ocelli-codec",
                            "ocelli-pixel", "dicom-core", "jpeg-decoder"])
        self.assertEqual(self.classify(volume), [])

    def test_an_indirect_reslice_provider_is_refused(self):
        volume = self.direct() + self.tree(["naga", "dicom-core", "jpeg-decoder"])
        direct = self.direct().replace("ocelli-compute v0.1.0\n", "")
        self.assertEqual(
            self.classify(volume, direct=direct),
            ["the volume build does not directly link its reslice compute provider"])

    def test_an_unresolved_volume_graph_is_refused(self):
        problems = d.classify_volume_graph(1, "", 0, self.render(), 0, "")
        self.assertTrue(
            any("volume-worker graph did not resolve" in problem
                for problem in problems),
            problems)

    def test_a_volume_graph_without_the_volume_crate_is_refused(self):
        volume = self.tree(["ocelli-wasm", "wgpu", "ocelli-render",
                            "ocelli-dicom", "ocelli-codec", "ocelli-pixel"])
        problems = self.classify(volume)
        self.assertTrue(
            any("does not link ocelli-volume" in problem
                for problem in problems),
            problems)

    def test_an_indirect_volume_crate_is_refused_by_the_depth_one_walk(self):
        # S2. The full tree still names ocelli-volume because the render
        # graph links it through ocelli-render and ocelli-viewport, so
        # only the depth-1 walk sees the dropped `dep:ocelli-volume`.
        # The direct edge is what the volume-worker feature adds, and a
        # feature without it fails the graph half of the check too.
        volume = self.tree(["ocelli-wasm", "wgpu", "naga", "ocelli-render",
                            "ocelli-viewport", "ocelli-cache", "ocelli-core",
                            "ocelli-volume", "ocelli-dicom", "ocelli-codec",
                            "ocelli-pixel"])
        direct = self.tree(["ocelli-wasm", "wgpu", "ocelli-cache",
                            "ocelli-core", "ocelli-render",
                            "ocelli-viewport"])
        problems = self.classify(volume, direct=direct)
        self.assertTrue(
            any("does not name ocelli-volume as a direct dependency"
                in problem for problem in problems),
            problems)

    def test_an_unresolved_depth_one_walk_is_refused(self):
        volume = self.tree(["ocelli-wasm", "wgpu", "naga", "ocelli-render",
                            "ocelli-viewport", "ocelli-cache", "ocelli-core",
                            "ocelli-volume", "ocelli-dicom", "ocelli-codec",
                            "ocelli-pixel"])
        problems = self.classify(volume, direct="", direct_code=1)
        self.assertTrue(
            any("the volume build's direct walk did not resolve"
                in problem for problem in problems),
            problems)

    def test_a_volume_graph_without_the_parser_is_refused(self):
        volume = self.tree(["ocelli-wasm", "wgpu", "ocelli-render",
                            "ocelli-volume"])
        problems = self.classify(volume)
        self.assertTrue(
            any("does not link the parser" in problem
                for problem in problems),
            problems)

    def test_a_package_outside_the_reviewed_route_is_refused_by_name(self):
        volume = self.tree(["ocelli-wasm", "wgpu", "naga", "ocelli-render",
                            "ocelli-viewport", "ocelli-cache", "ocelli-core",
                            "ocelli-volume", "ocelli-dicom", "ocelli-codec",
                            "ocelli-pixel", "some-future-decoder"])
        problems = self.classify(volume)
        self.assertTrue(
            any("some-future-decoder" in problem
                for problem in problems),
            problems)


if __name__ == "__main__":
    unittest.main()
