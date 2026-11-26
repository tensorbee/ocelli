#!/usr/bin/env python3
"""Tests for the licence half of scripts/pin_and_size_check.py."""

from __future__ import annotations

import hashlib
import contextlib
import io
import json
import os
import subprocess
import sys
import shutil
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

import pin_and_size_check  # noqa: E402


class PackageLicences(unittest.TestCase):
    def fixture(self, directory: str) -> tuple[Path, Path]:
        root = Path(directory) / "root"
        package = Path(directory) / "pkg"
        root.mkdir()
        package.mkdir()
        (root / "LICENSE-MIT").write_bytes(b"the MIT grant\n")
        (root / "LICENSE-APACHE").write_bytes(b"the Apache grant\n")
        return root, package

    def test_both_packaged_licences_are_required_and_byte_identical(self):
        with tempfile.TemporaryDirectory() as directory:
            root, package = self.fixture(directory)
            for name in ("LICENSE-MIT", "LICENSE-APACHE"):
                (package / name).write_bytes((root / name).read_bytes())

            self.assertEqual(
                pin_and_size_check.check_package_licences(package, root), [])

    def test_an_absent_packaged_licence_is_refused_by_name(self):
        with tempfile.TemporaryDirectory() as directory:
            root, package = self.fixture(directory)
            (package / "LICENSE-MIT").write_bytes(
                (root / "LICENSE-MIT").read_bytes())

            problems = pin_and_size_check.check_package_licences(package, root)

            self.assertEqual(len(problems), 1, problems)
            self.assertIn("LICENSE-APACHE", problems[0])
            self.assertIn("absent", problems[0])

    def test_an_absent_repository_licence_is_refused_by_name(self):
        with tempfile.TemporaryDirectory() as directory:
            root, package = self.fixture(directory)
            for name in ("LICENSE-MIT", "LICENSE-APACHE"):
                (package / name).write_bytes((root / name).read_bytes())
            (root / "LICENSE-APACHE").unlink()

            problems = pin_and_size_check.check_package_licences(package, root)

            self.assertEqual(len(problems), 1, problems)
            self.assertIn("repository licence LICENSE-APACHE", problems[0])
            self.assertIn("absent", problems[0])

    def test_packaged_licences_must_be_regular_files(self):
        with tempfile.TemporaryDirectory() as directory:
            root, package = self.fixture(directory)
            for name in ("LICENSE-MIT", "LICENSE-APACHE"):
                (package / name).symlink_to(root / name)

            problems = pin_and_size_check.check_package_licences(package, root)

            self.assertEqual(len(problems), 2, problems)
            for name in ("LICENSE-MIT", "LICENSE-APACHE"):
                self.assertTrue(any(name in problem and "regular file" in problem
                                    for problem in problems), problems)

    def test_a_changed_packaged_licence_is_refused(self):
        with tempfile.TemporaryDirectory() as directory:
            root, package = self.fixture(directory)
            (package / "LICENSE-MIT").write_bytes(b"changed grant\n")
            (package / "LICENSE-APACHE").write_bytes(
                (root / "LICENSE-APACHE").read_bytes())

            problems = pin_and_size_check.check_package_licences(package, root)

            self.assertEqual(len(problems), 1, problems)
            self.assertIn("LICENSE-MIT", problems[0])
            self.assertIn("byte-identical", problems[0])

    def test_with_size_runs_the_package_licence_check(self):
        with mock.patch.object(pin_and_size_check, "check_pins", return_value=[]), \
             mock.patch.object(pin_and_size_check, "check_size", return_value=[]), \
             mock.patch.object(pin_and_size_check, "check_wasm_paths", return_value=[]), \
             mock.patch.object(pin_and_size_check, "check_package_licences",
                               return_value=[]) as licences:
            status = pin_and_size_check.main(["--with-size"])

        self.assertEqual(status, 0)
        licences.assert_called_once_with()


class RitkVendor(unittest.TestCase):
    def check(self, vendor: Path = pin_and_size_check.RITK_VENDOR,
              trees: tuple[str, ...] = ("ritk-codecs v0.6.0\nanyhow v1.0.104",)):
        return pin_and_size_check.check_ritk_vendor(
            vendor=vendor,
            workspace=ROOT / "Cargo.toml",
            dependency_trees=trees,
        )

    def copy_vendor(self, directory: str) -> Path:
        copied = Path(directory) / "ritk-codecs-0.6.0"
        shutil.copytree(pin_and_size_check.RITK_VENDOR, copied)
        return copied

    def test_exact_vendor_inventory_provenance_and_no_rayon_are_accepted(self):
        self.assertEqual(self.check(), [])

    def test_a_removed_published_file_is_refused(self):
        with tempfile.TemporaryDirectory() as directory:
            vendor = self.copy_vendor(directory)
            (vendor / "src" / "lib.rs").unlink()
            problems = self.check(vendor)
        self.assertTrue(any("published file is absent: src/lib.rs" in problem
                            for problem in problems), problems)

    def test_a_non_manifest_source_change_is_refused(self):
        with tempfile.TemporaryDirectory() as directory:
            vendor = self.copy_vendor(directory)
            # An unpatched published source file. src/jpeg_2000/tag_tree.rs is
            # untouched by every recorded patch (F-270 moved the probe here
            # from codestream.rs, which it now patches), so its bytes are
            # checked against the archive inventory.
            (vendor / "src" / "jpeg_2000" / "tag_tree.rs").write_text("changed\n")
            problems = self.check(vendor)
        self.assertTrue(any("published file changed" in problem
                            for problem in problems), problems)

    def test_a_planted_byte_in_each_patched_source_file_is_refused(self):
        # A patched file is exempt from the archive inventory, so it is held
        # to its own recorded bytes instead, and the refusal names it. F-239
        # records the D-31 colour-decode files, F-243 the D-20 JPEG-LS
        # files, F-269 the JPEG-LS context test file, and F-270 the D-31
        # dequantisation and geometry files, and a planted byte in each is
        # refused by name.
        self.assertEqual(sorted(pin_and_size_check.RITK_PATCHED_HASHES), [
            "src/jpeg_2000/codestream.rs",
            "src/jpeg_2000/ebcot/decoder.rs",
            "src/jpeg_2000/ebcot/tests.rs",
            "src/jpeg_2000/image.rs",
            "src/jpeg_2000/mod.rs",
            "src/jpeg_2000/mq_coder/decoder.rs",
            "src/jpeg_2000/packet/mod.rs",
            "src/jpeg_2000/packet/reader.rs",
            "src/jpeg_2000/packet/tests.rs",
            "src/jpeg_2000/quantization.rs",
            "src/jpeg_2000/subband.rs",
            "src/jpeg_2000/tests_codestream.rs",
            "src/jpeg_2000/wavelet.rs",
            "src/jpeg_2000/wavelet_9_7.rs",
            "src/jpeg_ls/bitstream.rs",
            "src/jpeg_ls/context/mod.rs",
            "src/jpeg_ls/context/tests.rs",
            "src/jpeg_ls/decoder.rs",
            "src/jpeg_ls/encoder.rs",
            "src/jpeg_ls/scan.rs",
            "src/jpeg_ls/tests/conformance.rs",
            "src/lib.rs",
        ])
        for name in sorted(pin_and_size_check.RITK_PATCHED_HASHES):
            with self.subTest(source=name), \
                 tempfile.TemporaryDirectory() as directory:
                vendor = self.copy_vendor(directory)
                source = vendor / name
                source.write_bytes(source.read_bytes() + b" ")
                problems = self.check(vendor)
            self.assertEqual(problems, [
                f"ritk-codecs {name} has undeclared changes beyond its "
                "recorded patch"
            ])

    def test_coordinated_source_and_inventory_tamper_is_refused(self):
        with tempfile.TemporaryDirectory() as directory:
            vendor = self.copy_vendor(directory)
            source = vendor / "src" / "lib.rs"
            source.write_bytes(source.read_bytes() + b"// coordinated tamper\n")
            inventory = vendor / "PACKAGE-INVENTORY.sha256"
            rows = inventory.read_text().splitlines()
            replacement = hashlib.sha256(source.read_bytes()).hexdigest()
            inventory.write_text("\n".join(
                f"{replacement}  ./src/lib.rs" if row.endswith("  ./src/lib.rs") else row
                for row in rows
            ) + "\n")
            problems = self.check(vendor)
        self.assertTrue(any("inventory digest" in problem for problem in problems),
                        problems)

    def test_unrelated_edits_to_either_patched_manifest_are_refused(self):
        for manifest_name in ("Cargo.toml", "Cargo.toml.orig"):
            with self.subTest(manifest=manifest_name), \
                 tempfile.TemporaryDirectory() as directory:
                vendor = self.copy_vendor(directory)
                manifest = vendor / manifest_name
                manifest.write_bytes(manifest.read_bytes() + b"\n# unrelated edit\n")
                problems = self.check(vendor)
            self.assertTrue(any(
                manifest_name in problem and "undeclared changes" in problem
                for problem in problems
            ), problems)

    def test_false_append_to_patch_provenance_is_refused(self):
        with tempfile.TemporaryDirectory() as directory:
            vendor = self.copy_vendor(directory)
            provenance = vendor / "PATCH-PROVENANCE.md"
            provenance.write_bytes(
                provenance.read_bytes() + b"\nThe Rust source was changed locally.\n"
            )
            problems = self.check(vendor)
        self.assertTrue(any(
            "PATCH-PROVENANCE.md" in problem and "undeclared changes" in problem
            for problem in problems
        ), problems)

    def test_rayon_in_either_target_graph_is_refused(self):
        problems = self.check(trees=(
            "ritk-codecs v0.6.0\nrayon v1.11.0",
            "ritk-codecs v0.6.0\nrayon-core v1.13.0",
        ))
        self.assertEqual(sum("Rayon" in problem for problem in problems), 2,
                         problems)

    def test_both_manifest_patches_are_required(self):
        with tempfile.TemporaryDirectory() as directory:
            vendor = self.copy_vendor(directory)
            original = (vendor / "Cargo.toml.orig").read_text()
            (vendor / "Cargo.toml.orig").write_text(original.replace(
                "jpeg-decoder = { workspace = true, default-features = false }",
                "jpeg-decoder = { workspace = true }"))
            problems = self.check(vendor)
        self.assertTrue(any("Cargo.toml.orig" in problem and
                            "default-features" in problem
                            for problem in problems), problems)


class DicomObjectVendor(unittest.TestCase):
    """F-244 and D-18. The published package, one recorded patch, and no other change."""

    def check(self, vendor: Path = pin_and_size_check.DICOM_OBJECT_VENDOR,
              workspace: Path = ROOT / "Cargo.toml"):
        return pin_and_size_check.check_dicom_object_vendor(
            vendor=vendor, workspace=workspace)

    def copy_vendor(self, directory: str) -> Path:
        copied = Path(directory) / "dicom-object-0.10.0"
        shutil.copytree(pin_and_size_check.DICOM_OBJECT_VENDOR, copied)
        return copied

    def test_the_exact_vendor_inventory_patch_and_provenance_are_accepted(self):
        self.assertEqual(self.check(), [])

    def test_a_planted_byte_in_any_vendored_file_is_refused_by_name(self):
        names = sorted(
            str(path.relative_to(pin_and_size_check.DICOM_OBJECT_VENDOR))
            for path in pin_and_size_check.DICOM_OBJECT_VENDOR.rglob("*")
            if path.is_file())
        self.assertEqual(len(names), pin_and_size_check.DICOM_OBJECT_PUBLISHED_FILES
                         + len(pin_and_size_check.DICOM_OBJECT_ADDITIONS))
        for name in names:
            with self.subTest(file=name), \
                 tempfile.TemporaryDirectory() as directory:
                vendor = self.copy_vendor(directory)
                path = vendor / name
                path.write_bytes(path.read_bytes() + b"\n")
                problems = self.check(vendor)
            self.assertTrue(any(name in problem or "inventory digest" in problem
                                for problem in problems), problems)

    def test_a_second_patch_beside_the_first_is_refused(self):
        with tempfile.TemporaryDirectory() as directory:
            vendor = self.copy_vendor(directory)
            collector = vendor / "src" / "collector.rs"
            text = collector.read_text()
            self.assertIn("first = false;", text)
            collector.write_text(text.replace(
                "LazyDataToken::ItemStart { len: _ } => { /* no-op */ }",
                "LazyDataToken::ItemStart { len: _ } => { first = true; }"))
            problems = self.check(vendor)
        self.assertTrue(any("src/collector.rs has undeclared changes" in problem
                            for problem in problems), problems)

    def test_removing_the_patch_is_refused(self):
        with tempfile.TemporaryDirectory() as directory:
            vendor = self.copy_vendor(directory)
            collector = vendor / "src" / "collector.rs"
            collector.write_text(collector.read_text().replace(
                "                    first = false;\n                }\n"
                "                LazyDataToken::ItemStart",
                "                }\n                LazyDataToken::ItemStart"))
            problems = self.check(vendor)
        self.assertTrue(any("src/collector.rs has undeclared changes" in problem
                            for problem in problems), problems)

    def test_coordinated_source_and_inventory_tamper_is_refused(self):
        with tempfile.TemporaryDirectory() as directory:
            vendor = self.copy_vendor(directory)
            source = vendor / "src" / "mem.rs"
            source.write_bytes(source.read_bytes() + b"// coordinated tamper\n")
            inventory = vendor / "PACKAGE-INVENTORY.sha256"
            replacement = hashlib.sha256(source.read_bytes()).hexdigest()
            inventory.write_text("\n".join(
                f"{replacement}  ./src/mem.rs" if row.endswith("  ./src/mem.rs")
                else row for row in inventory.read_text().splitlines()) + "\n")
            problems = self.check(vendor)
        self.assertTrue(any("inventory digest" in problem for problem in problems),
                        problems)

    def test_an_unrecorded_file_is_refused(self):
        with tempfile.TemporaryDirectory() as directory:
            vendor = self.copy_vendor(directory)
            (vendor / "src" / "extra.rs").write_text("// extra\n")
            problems = self.check(vendor)
        self.assertTrue(any("carries an unrecorded file: src/extra.rs" in problem
                            for problem in problems), problems)

    def test_registry_wiring_is_refused(self):
        with tempfile.TemporaryDirectory() as directory:
            workspace = Path(directory) / "Cargo.toml"
            workspace.write_text((ROOT / "Cargo.toml").read_text().replace(
                'dicom-object = { version = "=0.10.0", '
                'path = "vendor/dicom-object-0.10.0", ',
                'dicom-object = { version = "0.10", '))
            problems = self.check(workspace=workspace)
        self.assertIn(
            "workspace dicom-object dependency is not the exact path and version",
            problems)


class DecodeExports(unittest.TestCase):
    def bindings(self, directory: str, text: str) -> Path:
        package = Path(directory) / "pkg-decode"
        package.mkdir()
        (package / "ocelli_wasm.d.ts").write_text(text)
        return package

    def test_the_panic_surface_is_accepted(self):
        text = "\n".join(
            f"export function {name}(): void;"
            for name in pin_and_size_check.DECODE_EXPORTS
        ) + "\n"
        with tempfile.TemporaryDirectory() as directory:
            package = self.bindings(directory, text)
            self.assertEqual(
                pin_and_size_check.check_decode_exports(package), [])

    def test_a_canvas_name_is_refused(self):
        text = "\n".join(
            f"export function {name}(): void;"
            for name in pin_and_size_check.DECODE_EXPORTS
        ) + "\nexport function attachOffscreenCanvas(): void;\n"
        with tempfile.TemporaryDirectory() as directory:
            package = self.bindings(directory, text)
            problems = pin_and_size_check.check_decode_exports(package)
        self.assertTrue(
            any("attachOffscreenCanvas" in problem for problem in problems),
            problems)

    def test_the_decode_export_list_names_the_metadata_exports(self):
        # F-249 plan Approach step 7 and AC14: the three metadata exports
        # join the panic surface, and nothing else changes.
        self.assertEqual(
            pin_and_size_check.DECODE_EXPORTS,
            (
                "install_panic_hook",
                "ocelli_version",
                "panic_record_len",
                "panic_record_ptr",
                "metadata",
                "metadata_ptr",
                "release_metadata",
            ),
        )

    def test_a_missing_metadata_export_is_refused(self):
        for missing in ("metadata", "metadata_ptr", "release_metadata"):
            names = [
                name for name in pin_and_size_check.DECODE_EXPORTS
                if name != missing
            ]
            text = "\n".join(
                f"export function {name}(): void;" for name in names)
            with tempfile.TemporaryDirectory() as directory:
                package = self.bindings(directory, text)
                problems = pin_and_size_check.check_decode_exports(package)
            self.assertIn(
                f"decode bindings do not export {missing}", problems)

    def test_a_missing_video_export_hidden_by_a_longer_name_is_refused(self):
        # F-249 slice 3 review N6: `video_error` is a prefix of
        # `video_error_code`, so only the exact `name(` match refuses it.
        names = [
            name for name in pin_and_size_check.VIDEO_EXPORTS
            if name != "video_error"
        ]
        self.assertIn("video_error_code", names)
        text = "\n".join(f"export function {name}(): void;" for name in names)
        with tempfile.TemporaryDirectory() as directory:
            package = self.bindings(directory, text)
            problems = pin_and_size_check.check_video_exports(package)
        self.assertEqual(
            problems, ["video bindings do not export video_error"])

    def test_a_missing_panic_export_is_refused(self):
        names = [
            name for name in pin_and_size_check.DECODE_EXPORTS
            if name != "ocelli_version"
        ]
        text = "\n".join(f"export function {name}(): void;" for name in names)
        with tempfile.TemporaryDirectory() as directory:
            package = self.bindings(directory, text)
            problems = pin_and_size_check.check_decode_exports(package)
        self.assertTrue(
            any("ocelli_version" in problem for problem in problems),
            problems)


class VideoExports(unittest.TestCase):
    """The bridge surface of the video and mpeg2 packs.

    The mpeg2 pack is checked against its own declared list, so an
    mpeg2-only export the built pack lacks is a refusal and not a check
    that silently read the video list.
    """

    def bindings(self, directory: str, names: tuple[str, ...]) -> Path:
        package = Path(directory) / "pkg-mpeg2"
        package.mkdir()
        (package / "ocelli_wasm.d.ts").write_text(
            "\n".join(f"export function {name}(): void;" for name in names)
            + "\n")
        return package

    def test_the_declared_mpeg2_surface_is_accepted(self):
        with tempfile.TemporaryDirectory() as directory:
            package = self.bindings(directory, pin_and_size_check.MPEG2_EXPORTS)
            self.assertEqual(
                pin_and_size_check.check_video_exports(
                    package, "mpeg2", pin_and_size_check.MPEG2_EXPORTS),
                [])

    def test_an_mpeg2_only_export_missing_from_the_pack_is_refused(self):
        # The review's M3 shape: the mpeg2 list names an export the built
        # pack does not carry. The check reads the list it is handed, so
        # the pack's refusal names the missing export, however the list
        # got that name.
        declared = ("video_open", "video_show", "video_decode_rust")
        with tempfile.TemporaryDirectory() as directory:
            package = self.bindings(directory, ("video_open", "video_show"))
            problems = pin_and_size_check.check_video_exports(
                package, "mpeg2", declared)
        self.assertTrue(
            any("video_decode_rust" in problem for problem in problems),
            problems)

    def test_a_missing_mpeg2_bindings_file_names_the_mpeg2_pack(self):
        with tempfile.TemporaryDirectory() as directory:
            package = Path(directory) / "pkg-mpeg2"
            package.mkdir()
            problems = pin_and_size_check.check_video_exports(
                package, "mpeg2", pin_and_size_check.MPEG2_EXPORTS)
        self.assertTrue(
            any("The mpeg2 pack did not emit bindings" in problem
                for problem in problems),
            problems)




class WasmPaths(unittest.TestCase):
    """F-281: inspect shipped bytes, with planted prefixes from the story."""

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="f281-scan-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.wasm = self.root / "crates" / "ocelli-wasm"
        for name in ("pkg", "pkg-decode"):
            out = self.wasm / name
            out.mkdir(parents=True)
            (out / "ocelli_wasm_bg.wasm").write_bytes(b"\0asm /cargo/registry /rustc/hash /checkout/crates/x.rs")
        self.budget = self.root / "ci" / "wasm-size-budget.json"
        self.budget.parent.mkdir()
        self.budget.write_text('{"bytes": 10000, "tolerance": 0.05}\n')
        # F-241's check_size keeps judging the decode and video records on
        # a clean accept, and F-242's keeps judging the mpeg2 record the
        # same way, so this path-scoped fixture supplies all of those
        # unrelated surfaces once, in setUp: a decode, a video and an
        # mpeg2 record, present bindings in all three packages. Export
        # constants are emptied only inside main()'s context so the checks
        # cannot read real d.ts content. Writing these in setUp rather
        # than main() is what makes an unchanged-record assertion in a
        # test mean the accept path did not write, not that the helper
        # rewrote the same bytes. The production decode, video and mpeg2
        # size and export checks keep their own separate tests and are
        # never weakened here.
        self.decode_budget = self.budget.parent / "wasm-decode-size.json"
        self.video_budget = self.budget.parent / "wasm-video-size.json"
        self.mpeg2_budget = self.budget.parent / "wasm-mpeg2-size.json"
        self.volume_budget = self.budget.parent / "wasm-volume-size.json"
        for record in (self.decode_budget, self.video_budget,
                       self.mpeg2_budget, self.volume_budget):
            record.write_text('{"bytes": 10000, "tolerance": 0.05}\n')
        self.plant(b"\0asm", "pkg-decode", "ocelli_wasm.d.ts")
        self.plant(b"\0asm", "pkg-video", "ocelli_wasm.d.ts")
        self.plant(b"\0asm", "pkg-mpeg2", "ocelli_wasm.d.ts")
        # F-203's pkg-volume d.ts and glue, planted empty so the volume
        # bindings check reads files with no render-only export in them.
        # The production volume check keeps its own tests and is never
        # weakened here.
        self.plant(b"\0asm", "pkg-volume", "ocelli_wasm.d.ts")
        self.plant(b"\0asm", "pkg-volume", "ocelli_wasm.js")
        # S48 review S4. pkg-video and pkg-mpeg2 are shipped modules, so a
        # present directory must carry its .wasm. The fixture builds both,
        # beside the d.ts files the export checks read. F-203's pkg-volume
        # joins the same presence rule, so the fixture builds it too.
        self.plant(b"\0asm", "pkg-video")
        self.plant(b"\0asm", "pkg-mpeg2")
        self.plant(b"\0asm", "pkg-volume")

    def scan(self):
        with mock.patch.object(pin_and_size_check, "_wasm_sysroot_src", return_value=None):
            return pin_and_size_check.check_wasm_paths(
                wasm_dir=self.wasm, home=Path("/Users/someone"),
                cargo_home=Path("/external/cargo"),
                checkout_roots=[self.root])

    def plant(self, data, directory="pkg", name="ocelli_wasm_bg.wasm"):
        out = self.wasm / directory
        out.mkdir(exist_ok=True)
        (out / name).write_bytes(data)

    def main(self, argv, home="/Users/someone"):
        with contextlib.ExitStack() as stack:
            for name in ("check_pins", "check_ritk_vendor", "check_dicom_object_vendor", "check_openjph_vendor", "check_package_licences"):
                stack.enter_context(mock.patch.object(pin_and_size_check, name, return_value=[]))
            stack.enter_context(mock.patch.object(pin_and_size_check, "_wasm_sysroot_src", return_value=None))
            stack.enter_context(mock.patch.object(pin_and_size_check, "ROOT", self.root))
            stack.enter_context(mock.patch.object(pin_and_size_check, "PKG", self.wasm / "pkg"))
            stack.enter_context(mock.patch.object(pin_and_size_check, "DECODE_PKG", self.wasm / "pkg-decode"))
            stack.enter_context(mock.patch.object(pin_and_size_check, "BUDGET", self.budget))
            # F-241's check_size keeps judging the decode and video records
            # on a clean accept, and F-242's keeps judging the mpeg2 record
            # the same way, so this path-scoped helper supplies all of
            # those unrelated surfaces: a decode, a video, an mpeg2 and a
            # volume record, present bindings in all four packages and
            # export constants emptied so the checks cannot read real d.ts
            # content. The production decode, video and mpeg2 size and
            # export checks keep their own separate tests and are never
            # weakened here.
            stack.enter_context(mock.patch.object(pin_and_size_check, "DECODE_BUDGET", self.decode_budget))
            stack.enter_context(mock.patch.object(pin_and_size_check, "DECODE_EXPORTS", ()))
            stack.enter_context(mock.patch.object(pin_and_size_check, "VIDEO_PKG", self.wasm / "pkg-video"))
            stack.enter_context(mock.patch.object(pin_and_size_check, "VIDEO_BUDGET", self.video_budget))
            stack.enter_context(mock.patch.object(pin_and_size_check, "VIDEO_EXPORTS", ()))
            stack.enter_context(mock.patch.object(pin_and_size_check, "MPEG2_PKG", self.wasm / "pkg-mpeg2"))
            stack.enter_context(mock.patch.object(pin_and_size_check, "MPEG2_BUDGET", self.mpeg2_budget))
            stack.enter_context(mock.patch.object(pin_and_size_check, "MPEG2_EXPORTS", ()))
            stack.enter_context(mock.patch.object(pin_and_size_check, "VOLUME_PKG", self.wasm / "pkg-volume"))
            stack.enter_context(mock.patch.object(pin_and_size_check, "VOLUME_BUDGET", self.volume_budget))
            # Slice C2b's export check reads the declared surface; the
            # shared fixture's pkg-volume d.ts is empty, so the surface is
            # emptied here the same way the decode, video and mpeg2
            # surfaces are. The dedicated export tests below call
            # check_volume_exports directly with the real tuple.
            stack.enter_context(mock.patch.object(pin_and_size_check, "VOLUME_EXPORTS", ()))
            stack.enter_context(mock.patch.object(pin_and_size_check, "wasm_bytes", side_effect=lambda pkg=None: sum(p.stat().st_size for p in (pkg or self.wasm / "pkg").glob("*.wasm"))))
            stack.enter_context(mock.patch.dict(os.environ, {"HOME": str(home), "PWD": str(self.root)}))
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                status = pin_and_size_check.main(argv)
            return status, output.getvalue()

    def test_leaking_accept_refuses_without_rewriting_record(self):
        self.plant(b"\0asm/Users/someone/.cargo/registry/src/x.rs")
        before = self.budget.read_bytes()
        status, output = self.main(["--accept-size"])
        self.assertEqual(status, 1, output)
        self.assertEqual(self.budget.read_bytes(), before)
        self.assertIn("wasm path", output)

    def test_video_accept_refuses_a_leaking_package_without_writing_its_record(self):
        # The video record's own pre-write path refusal: --accept-video
        # alone runs the scan first and never touches its budget when a
        # package leaks. The fixture record content is the exact setUp
        # bytes, so equality after the refusal proves the write did not
        # happen, and the render budget beside it is untouched too.
        self.plant(b"\0asm/Users/someone/.cargo/registry/src/x.rs", "pkg-video")
        render_before = self.budget.read_bytes()
        fixture = self.video_budget.read_bytes()
        status, output = self.main(["--accept-video"])
        self.assertEqual(status, 1, output)
        self.assertIn("wasm path", output)
        self.assertNotIn("re-baselined", output)
        self.assertEqual(self.video_budget.read_bytes(), fixture)
        self.assertEqual(self.budget.read_bytes(), render_before)

    def test_video_accept_writes_only_its_own_record_when_clean(self):
        # The clean positive, isolated to the fixture's own records: the
        # video accept writes its measured record and nothing else. The
        # planted fixture module is 4 bytes, so the record carries the
        # measurement, not the fixture's 10000, and no accept flag is
        # being run against any real record here.
        self.plant(b"\0asm", "pkg-video")
        render_before = self.budget.read_bytes()
        status, output = self.main(["--accept-video"])
        self.assertEqual(status, 0, output)
        self.assertIn("re-baselined", output)
        recorded = json.loads(self.video_budget.read_text())
        self.assertEqual(recorded["bytes"], len(b"\0asm"))
        self.assertEqual(recorded["tolerance"], 0.05)
        self.assertIn("--accept-video", recorded["note"])
        self.assertEqual(self.budget.read_bytes(), render_before)

    def test_video_accept_keeps_the_record_history_and_provenance(self):
        # S48 review S1. The approved F-241 amendment composed the video
        # record's history by hand, so an accept carries measured_history
        # into the new record instead of deleting the chain, with the
        # outgoing measurement appended to it as its newest entry. S48
        # review D1: the prior record as a whole becomes previous_record,
        # and nothing of the old record's own certification is copied to
        # the top level, where every key describes the new measurement
        # alone. artifact_sha256 is the digest of the new module, the
        # same bytes the recorded byte count measured, and ceiling_bytes
        # is recomputed so it cannot disagree with the ceiling
        # check_video_size computes from bytes and tolerance.
        self.plant(b"\0asm", "pkg-video")
        old_record = {
            "bytes": 10000,
            "tolerance": 0.05,
            "ceiling_bytes": 10500,
            "cause": "The approved F-241 video-only size record amendment.",
            "measured_history": [
                {"record": "before the amendment", "bytes": 2336767},
            ],
            "deltas": {"seam_bytes": 613009},
            "artifact_sha256": "cc8dd3f96723872d4b6e02a4585d1fb0743296cdfafb6d4825b14750aa9b251f",
            "source_provenance": {"source_checkpoint": "a5b92d40"},
            "previous_record": {"bytes": 2310913, "tolerance": 0.05},
        }
        self.video_budget.write_text(json.dumps(old_record) + "\n")
        status, output = self.main(["--accept-video"])
        self.assertEqual(status, 0, output)
        recorded = json.loads(self.video_budget.read_text())
        self.assertEqual(recorded["bytes"], len(b"\0asm"))
        self.assertNotIn("cause", recorded)
        self.assertNotIn("deltas", recorded)
        self.assertNotIn("source_provenance", recorded)
        # The top-level hash certifies the module this accept measured,
        # not the previous artefact's.
        self.assertEqual(
            recorded["artifact_sha256"],
            hashlib.sha256(b"\0asm").hexdigest())
        # The history is the old chain plus the outgoing measurement,
        # taken from the old record, as its newest entry.
        self.assertEqual(recorded["measured_history"], [
            {"record": "before the amendment", "bytes": 2336767},
            {"bytes": 10000,
             "sha256": "cc8dd3f96723872d4b6e02a4585d1fb0743296cdfafb6d4825b14750aa9b251f"},
        ])
        # The prior record as a whole, including the keys the accept does
        # not otherwise carry, survives under previous_record.
        self.assertEqual(recorded["previous_record"], old_record)
        self.assertEqual(
            recorded["ceiling_bytes"], int(len(b"\0asm") * (1 + 0.05)))

    def test_video_accept_does_not_repeat_the_outgoing_measurement_in_history(self):
        # S48 review N1. The hand-composed history may already end with
        # the outgoing measurement, the same bytes and artifact_sha256
        # the old record certifies at its top level, so the accept
        # appends nothing and the current measurement is listed once.
        self.plant(b"\0asm", "pkg-video")
        old_record = {
            "bytes": 10000,
            "tolerance": 0.05,
            "ceiling_bytes": 10500,
            "measured_history": [
                {"record": "remapped video, build 10dc3db1",
                 "bytes": 2943774,
                 "sha256": "cc8dd3f96723872d4b6e02a4585d1fb0743296cdfafb6d4825b14750aa9b251f"},
                {"bytes": 10000,
                 "sha256": "cc8dd3f96723872d4b6e02a4585d1fb0743296cdfafb6d4825b14750aa9b251f"},
            ],
            "artifact_sha256": "cc8dd3f96723872d4b6e02a4585d1fb0743296cdfafb6d4825b14750aa9b251f",
        }
        self.video_budget.write_text(json.dumps(old_record) + "\n")
        status, output = self.main(["--accept-video"])
        self.assertEqual(status, 0, output)
        recorded = json.loads(self.video_budget.read_text())
        # The history is the old chain unchanged: the trailing entry that
        # already names the outgoing bytes and hash is not duplicated.
        self.assertEqual(recorded["measured_history"], [
            {"record": "remapped video, build 10dc3db1",
             "bytes": 2943774,
             "sha256": "cc8dd3f96723872d4b6e02a4585d1fb0743296cdfafb6d4825b14750aa9b251f"},
            {"bytes": 10000,
             "sha256": "cc8dd3f96723872d4b6e02a4585d1fb0743296cdfafb6d4825b14750aa9b251f"},
        ])
        # The prior record as a whole still survives under previous_record.
        self.assertEqual(recorded["previous_record"], old_record)

    def test_video_accept_appends_when_the_last_history_entry_hashes_differently(self):
        # S48 review N1. The dedup compares bytes and sha256 together, so
        # a last history entry with the outgoing byte count but a
        # different digest is not the outgoing measurement: the accept
        # appends the outgoing entry and the history grows by one. Under
        # bytes-only matching this entry would be dropped from the
        # provenance chain.
        self.plant(b"\0asm", "pkg-video")
        old_record = {
            "bytes": 10000,
            "tolerance": 0.05,
            "ceiling_bytes": 10500,
            "measured_history": [
                {"bytes": 10000, "sha256": "0" * 64},
            ],
            "artifact_sha256": "cc8dd3f96723872d4b6e02a4585d1fb0743296cdfafb6d4825b14750aa9b251f",
        }
        self.video_budget.write_text(json.dumps(old_record) + "\n")
        status, output = self.main(["--accept-video"])
        self.assertEqual(status, 0, output)
        recorded = json.loads(self.video_budget.read_text())
        # The rebuilt module has the same byte count and a different
        # digest, so the trailing entry does not match and the outgoing
        # measurement joins the history as its newest entry.
        self.assertEqual(recorded["measured_history"], [
            {"bytes": 10000, "sha256": "0" * 64},
            {"bytes": 10000,
             "sha256": "cc8dd3f96723872d4b6e02a4585d1fb0743296cdfafb6d4825b14750aa9b251f"},
        ])
        # The prior record as a whole still survives under previous_record.
        self.assertEqual(recorded["previous_record"], old_record)

    def test_video_size_refuses_a_record_whose_ceiling_bytes_disagrees(self):
        # S48 review S1. ceiling_bytes is a derived copy of the ceiling
        # the checker computes, so a record whose stored copy disagrees
        # is refused by name rather than drifting silently. The module is
        # far under the computed ceiling, so the only problem is the
        # record's own inconsistency.
        self.plant(b"\0asm", "pkg-video")
        self.video_budget.write_text(json.dumps({
            "bytes": 10000,
            "tolerance": 0.05,
            "ceiling_bytes": 9999,
        }) + "\n")
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("ceiling_bytes is 9,999", output)
        self.assertIn("not the computed ceiling 10,500", output)

    def test_combined_video_accept_and_size_refuse_before_the_write(self):
        # The combined flags: the write is skipped rather than happening
        # before the failing scan, so the video record survives byte for
        # byte and the output never claims a re-baseline.
        self.plant(b"\0asm/Users/someone/src/lib.rs", "pkg-video")
        render_before = self.budget.read_bytes()
        fixture = self.video_budget.read_bytes()
        status, output = self.main(["--accept-video", "--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("wasm path", output)
        self.assertNotIn("re-baselined", output)
        self.assertEqual(self.video_budget.read_bytes(), fixture)
        self.assertEqual(self.budget.read_bytes(), render_before)

    def test_mpeg2_accept_refuses_a_leaking_package_without_writing_its_record(self):
        # The mpeg2 record's own pre-write path refusal: --accept-mpeg2
        # alone runs the scan first and never touches its budget when a
        # package leaks. The fixture record content is the exact setUp
        # bytes, so equality after the refusal proves the write did not
        # happen, and the video budget beside it is untouched too.
        self.plant(b"\0asm/Users/someone/.cargo/registry/src/x.rs", "pkg-mpeg2")
        video_before = self.video_budget.read_bytes()
        fixture = self.mpeg2_budget.read_bytes()
        status, output = self.main(["--accept-mpeg2"])
        self.assertEqual(status, 1, output)
        self.assertIn("wasm path", output)
        self.assertNotIn("re-baselined", output)
        self.assertEqual(self.mpeg2_budget.read_bytes(), fixture)
        self.assertEqual(self.video_budget.read_bytes(), video_before)

    def test_mpeg2_accept_writes_only_its_own_record_when_clean(self):
        # The clean positive, isolated to the fixture's own records: the
        # mpeg2 accept writes its measured record and nothing else. The
        # planted fixture module is 4 bytes, so the record carries the
        # measurement, not the fixture's 10000, and no accept flag is
        # being run against any real record here.
        self.plant(b"\0asm", "pkg-mpeg2")
        video_before = self.video_budget.read_bytes()
        status, output = self.main(["--accept-mpeg2"])
        self.assertEqual(status, 0, output)
        self.assertIn("re-baselined", output)
        recorded = json.loads(self.mpeg2_budget.read_text())
        self.assertEqual(recorded["bytes"], len(b"\0asm"))
        self.assertEqual(recorded["tolerance"], 0.05)
        self.assertIn("--accept-mpeg2", recorded["note"])
        self.assertEqual(self.video_budget.read_bytes(), video_before)

    def test_mpeg2_accept_keeps_the_record_cause(self):
        # The placeholder carries the operator decision's cause sentence,
        # and the accept rewrites the measurement, never the reason the
        # module exists. A record with no cause leaves none, so a first
        # accept on a bare record still writes the same shape as before.
        self.plant(b"\0asm", "pkg-mpeg2")
        self.mpeg2_budget.write_text(json.dumps({
            "unmeasured": True,
            "tolerance": 0.05,
            "cause": "The operator decision of 2026-11-22, the lazy split.",
        }) + "\n")
        status, output = self.main(["--accept-mpeg2"])
        self.assertEqual(status, 0, output)
        recorded = json.loads(self.mpeg2_budget.read_text())
        self.assertEqual(
            recorded["cause"],
            "The operator decision of 2026-11-22, the lazy split.")
        self.assertEqual(recorded["bytes"], len(b"\0asm"))

    def test_mpeg2_accept_on_a_bare_record_writes_no_cause(self):
        self.plant(b"\0asm", "pkg-mpeg2")
        status, output = self.main(["--accept-mpeg2"])
        self.assertEqual(status, 0, output)
        recorded = json.loads(self.mpeg2_budget.read_text())
        self.assertNotIn("cause", recorded)

    def test_mpeg2_unmeasured_record_is_refused_until_a_real_accept(self):
        # F-242. The placeholder record names no bytes, so --with-size
        # refuses it by name and never invents a measurement. A record that
        # carries bytes but is still marked unmeasured is refused the same
        # way: only --accept-mpeg2 after a real build clears the marker.
        # The refusal disappears once --accept-mpeg2 has written a real
        # record beside a built pkg-mpeg2.
        self.plant(b"\0asm", "pkg-mpeg2")
        self.mpeg2_budget.write_text(
            '{"unmeasured": true, "tolerance": 0.05}\n')
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("wasm-mpeg2-size.json is unmeasured", output)
        self.mpeg2_budget.write_text(
            '{"unmeasured": true, "bytes": 4, "tolerance": 0.05}\n')
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("wasm-mpeg2-size.json is unmeasured", output)
        status, output = self.main(["--accept-mpeg2"])
        self.assertEqual(status, 0, output)
        recorded = json.loads(self.mpeg2_budget.read_text())
        self.assertNotIn("unmeasured", recorded)
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 0, output)
        self.assertIn("mpeg2 wasm size", output)

    def test_combined_mpeg2_accept_and_size_refuse_before_the_write(self):
        # The combined flags: the write is skipped rather than happening
        # before the failing scan, so the mpeg2 record survives byte for
        # byte and the output never claims a re-baseline.
        self.plant(b"\0asm/Users/someone/src/lib.rs", "pkg-mpeg2")
        video_before = self.video_budget.read_bytes()
        fixture = self.mpeg2_budget.read_bytes()
        status, output = self.main(["--accept-mpeg2", "--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("wasm path", output)
        self.assertNotIn("re-baselined", output)
        self.assertEqual(self.mpeg2_budget.read_bytes(), fixture)
        self.assertEqual(self.video_budget.read_bytes(), video_before)

    def test_volume_accept_refuses_a_leaking_package_without_writing_its_record(self):
        # F-203, in the video accept's shape: --accept-volume alone runs
        # the scan first and never touches its budget when a package
        # leaks. The fixture record content is the exact setUp bytes, so
        # equality after the refusal proves the write did not happen, and
        # the render budget beside it is untouched too.
        self.plant(b"\0asm/Users/someone/.cargo/registry/src/x.rs", "pkg-volume")
        render_before = self.budget.read_bytes()
        fixture = self.volume_budget.read_bytes()
        status, output = self.main(["--accept-volume"])
        self.assertEqual(status, 1, output)
        self.assertIn("wasm path", output)
        self.assertNotIn("re-baselined", output)
        self.assertEqual(self.volume_budget.read_bytes(), fixture)
        self.assertEqual(self.budget.read_bytes(), render_before)

    def test_volume_accept_writes_only_its_own_record_when_clean(self):
        # The clean positive, isolated to the fixture's own records: the
        # volume accept writes its measured record and nothing else. The
        # planted fixture module is 4 bytes, so the record carries the
        # measurement, not the fixture's 10000, and no accept flag is
        # being run against any real record here.
        self.plant(b"\0asm", "pkg-volume")
        render_before = self.budget.read_bytes()
        status, output = self.main(["--accept-volume"])
        self.assertEqual(status, 0, output)
        self.assertIn("re-baselined", output)
        recorded = json.loads(self.volume_budget.read_text())
        self.assertEqual(recorded["bytes"], len(b"\0asm"))
        self.assertEqual(recorded["tolerance"], 0.05)
        self.assertIn("--accept-volume", recorded["note"])
        self.assertEqual(self.budget.read_bytes(), render_before)

    def test_combined_volume_accept_and_size_refuse_before_the_write(self):
        # The combined flags, in the mpeg2 shape: the write is skipped
        # rather than happening before the failing scan, so the volume
        # record survives byte for byte and the output never claims a
        # re-baseline.
        self.plant(b"\0asm/Users/someone/src/lib.rs", "pkg-volume")
        video_before = self.video_budget.read_bytes()
        fixture = self.volume_budget.read_bytes()
        status, output = self.main(["--accept-volume", "--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("wasm path", output)
        self.assertNotIn("re-baselined", output)
        self.assertEqual(self.volume_budget.read_bytes(), fixture)
        self.assertEqual(self.video_budget.read_bytes(), video_before)

    def test_volume_record_is_judged_on_a_render_accept_too(self):
        # N4's rule for the fifth module: the first baseline and the
        # render re-baseline still judge the volume record beside the
        # decode, video and mpeg2 records.
        self.plant(b"\0asm")
        status, output = self.main(["--accept-size"])
        self.assertEqual(status, 0, output)
        self.assertIn("volume wasm size", output)

    def test_volume_overrun_is_refused_by_name(self):
        # The not-accept join of check_size: --with-size judges the
        # volume module against its own record, and an overrun names the
        # volume module and its own --accept-volume, never the render
        # budget.
        self.volume_budget.write_text('{"bytes": 1, "tolerance": 0.05}\n')
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("volume wasm module", output)
        self.assertIn("--accept-volume", output)

    def test_volume_missing_record_refuses_without_inventing_bytes(self):
        # A missing record is a failure, not an invitation to write one.
        # The refusal names the accept command and the build command, and
        # no record file appears.
        self.volume_budget.unlink()
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("wasm-volume-size.json is absent", output)
        self.assertIn("--accept-volume", output)
        self.assertFalse(self.volume_budget.exists())

    def test_volume_record_without_bytes_refuses_by_name(self):
        # Slice C1 review N1. A record that lost its bytes key is
        # unmeasured state, refused by name in the mpeg2 check's pattern,
        # not a KeyError traceback out of the checker.
        self.volume_budget.write_text('{"tolerance": 0.05}\n')
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("wasm-volume-size.json is unmeasured", output)
        self.assertIn("--accept-volume", output)

    def test_volume_record_with_a_disagreeing_stored_ceiling_is_refused(self):
        # Slice C1 review S4, the video check's S48 review S1 refusal
        # carried to the volume record. The stored ceiling_bytes is a
        # derived copy of the same computation, so one byte below the
        # ceiling the checker itself computes is the only refusal a clean
        # module trips, which proves the refusal reads the stored key and
        # not the overrun.
        record = json.loads(self.volume_budget.read_text())
        record["ceiling_bytes"] = int(
            record["bytes"] * (1 + record["tolerance"])) - 1
        self.volume_budget.write_text(json.dumps(record) + "\n")
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("volume size record's ceiling_bytes", output)
        self.assertIn("--accept-volume", output)

    def check_volume_bindings(self):
        """The volume export check against the fixture's pkg-volume, with
        the declared surface the production constant names. The package is
        passed explicitly, because the check's default argument was bound
        at definition time and a mock patch would not reach it."""
        pkg = self.wasm / "pkg-volume"
        return pin_and_size_check.check_volume_exports(pkg)

    def plant_volume_bindings(self, names):
        """Plant a pkg-volume d.ts exporting exactly `names`."""
        lines = "".join(f"export function {name}(): void;\n" for name in names)
        self.plant(lines.encode(), "pkg-volume", "ocelli_wasm.d.ts")

    def test_volume_bindings_export_exactly_the_declared_surface(self):
        # AC14. The declared surface, planted whole, is clean: the volume
        # surface, the canvas binds the volume submodule adds, the canvas
        # and CPU canvas exports render-worker implies, the session
        # surface, the panic surface and wasm-bindgen's own initialiser.
        self.plant_volume_bindings(pin_and_size_check.VOLUME_EXPORTS)
        self.assertEqual(self.check_volume_bindings(), [])

    def test_volume_bindings_refuse_a_missing_volume_export(self):
        # A d.ts that lost one volume export is refused by name, so a
        # binding the page's bulk channel or message layer needs cannot
        # disappear quietly.
        names = [name for name in pin_and_size_check.VOLUME_EXPORTS
                 if name != "volume_plane"]
        self.plant_volume_bindings(names)
        problems = self.check_volume_bindings()
        self.assertEqual(len(problems), 1, problems)
        self.assertIn("volume bindings do not export volume_plane",
                      problems[0])

    def test_volume_bindings_refuse_an_undeclared_export(self):
        # Any `export function` the declared tuple does not name is
        # refused, so no readback can enter the volume module unnoticed.
        self.plant_volume_bindings(
            list(pin_and_size_check.VOLUME_EXPORTS) + ["sneakyReadback"])
        problems = self.check_volume_bindings()
        self.assertEqual(len(problems), 1, problems)
        self.assertIn(
            "volume bindings export sneakyReadback, which the volume "
            "module does not declare", problems[0])

    def test_volume_bindings_refuse_a_pixel_getter(self):
        # AC14's own sentence: a getImageData-shaped export is refused for
        # what it is, beside the undeclared-export refusal the exact-set
        # check gives it. Pixels never leave the worker.
        self.plant_volume_bindings(
            list(pin_and_size_check.VOLUME_EXPORTS) + ["getImageData"])
        problems = self.check_volume_bindings()
        self.assertEqual(len(problems), 2, problems)
        self.assertIn(
            "volume bindings export the pixel getter getImageData",
            " ".join(problems))
        self.assertIn(
            "volume bindings export getImageData, which the volume module "
            "does not declare", " ".join(problems))

    def test_volume_bindings_refuse_the_render_only_export_in_the_dts(self):
        # Slice C1 review S3, coordinator ruling. The cfg arm on the
        # cpu_resize module keeps previewCpuCanvasResize out of the
        # volume build, so a volume pack whose emitted d.ts carries the
        # binding means that arm was edited away. Slice C2b's export check
        # scans both emitted files for it beside the exact-set check.
        self.plant(b"export function previewCpuCanvasResize(): void;\n",
                   "pkg-volume", "ocelli_wasm.d.ts")
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("previewCpuCanvasResize", output)
        self.assertIn("ocelli_wasm.d.ts", output)

    def test_volume_bindings_refuse_the_render_only_export_in_the_glue(self):
        # The same refusal in the emitted glue, which the volume route
        # ships beside the d.ts, so a binding in either file is caught.
        self.plant(b"export function previewCpuCanvasResize() {\n"
                   b"    wasm.previewCpuCanvasResize();\n"
                   b"}\n",
                   "pkg-volume", "ocelli_wasm.js")
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("previewCpuCanvasResize", output)
        self.assertIn("ocelli_wasm.js", output)

    def test_volume_bindings_absence_is_refused_by_name(self):
        # Slice C1 review pass 2 S1. The volume check refuses a pack whose
        # bindings were never emitted, so a glue file the build did not
        # write is named here instead of surfacing as a FileNotFoundError
        # traceback out of the bindings reader, or passing silently if the
        # refusal were dropped.
        (self.wasm / "pkg-volume" / "ocelli_wasm.js").unlink()
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("The volume pack did not emit bindings", output)
        self.assertIn("ocelli_wasm.js", output)

    def test_volume_bindings_refusal_survives_a_missing_record(self):
        # Slice C1 review pass 2 N1. The bindings refusal runs before the
        # record checks and joins every early return, so a pack carrying
        # the render-only binding is refused by that name even when the
        # record is missing, and the absent-record refusal cannot hide it.
        self.plant(b"export function previewCpuCanvasResize(): void;\n",
                   "pkg-volume", "ocelli_wasm.d.ts")
        self.volume_budget.unlink()
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("previewCpuCanvasResize", output)
        self.assertIn("wasm-volume-size.json is absent", output)

    def test_volume_bindings_refusal_survives_an_unmeasured_record(self):
        # Slice C1 review D1. The unmeasured return joins the bindings
        # problems in one expression, so a leaking pack is named beside the
        # unmeasured refusal and the unmeasured record cannot hide it. The
        # dead `+ bindings` statement this return carried before the fix
        # left the leak out of the answer entirely.
        self.plant(b"export function previewCpuCanvasResize(): void;\n",
                   "pkg-volume", "ocelli_wasm.d.ts")
        self.volume_budget.write_text(
            '{"bytes": 1000, "unmeasured": true, "tolerance": 0.05}\n')
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("wasm-volume-size.json is unmeasured", output)
        self.assertIn("volume bindings export the render-only "
                      "previewCpuCanvasResize", output)

    def test_volume_bindings_refusal_survives_a_wrong_tolerance(self):
        # Slice C1 review D1, the tolerance return. A record whose
        # tolerance is not the shared 5 percent still names the leaking
        # pack beside it.
        self.plant(b"export function previewCpuCanvasResize(): void;\n",
                   "pkg-volume", "ocelli_wasm.d.ts")
        self.volume_budget.write_text(
            '{"bytes": 1000, "tolerance": 0.10}\n')
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("volume size tolerance is 0.1", output)
        self.assertIn("volume bindings export the render-only "
                      "previewCpuCanvasResize", output)

    def test_video_bindings_refusal_survives_a_wrong_tolerance(self):
        # Slice C1 review D1, the video tolerance return, which had the
        # same single-sentence shape: a pack whose bindings were never
        # emitted is named beside the tolerance refusal, so neither can
        # hide the other.
        (self.wasm / "pkg-video" / "ocelli_wasm.d.ts").unlink()
        self.video_budget.write_text('{"bytes": 10000, "tolerance": 0.10}\n')
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("video size tolerance is 0.1", output)
        self.assertIn("The video pack did not emit bindings", output)

    def test_volume_accept_refuses_leaking_bindings_without_writing_its_record(self):
        # Slice C1 review D2. The accept path runs the bindings check
        # before its write, so --accept-volume on a pack carrying the
        # render-only binding exits nonzero and the record's
        # artifact_sha256 never certifies the leaking module's bytes.
        self.plant(b"export function previewCpuCanvasResize(): void;\n",
                   "pkg-volume", "ocelli_wasm.d.ts")
        fixture = self.volume_budget.read_bytes()
        status, output = self.main(["--accept-volume"])
        self.assertEqual(status, 1, output)
        self.assertIn("volume bindings export the render-only "
                      "previewCpuCanvasResize", output)
        self.assertNotIn("re-baselined", output)
        self.assertEqual(self.volume_budget.read_bytes(), fixture)

    def test_video_accept_refuses_missing_bindings_without_writing_its_record(self):
        # Slice C1 review D2, the video accept path: a pack whose bindings
        # were never emitted is refused before the record is written, so
        # the accept never certifies a module the gate cannot check.
        (self.wasm / "pkg-video" / "ocelli_wasm.d.ts").unlink()
        fixture = self.video_budget.read_bytes()
        status, output = self.main(["--accept-video"])
        self.assertEqual(status, 1, output)
        self.assertIn("The video pack did not emit bindings", output)
        self.assertNotIn("re-baselined", output)
        self.assertEqual(self.video_budget.read_bytes(), fixture)

    def test_mpeg2_accept_refuses_missing_bindings_without_writing_its_record(self):
        # Slice C1 review pass 4, the mpeg2 accept path: the bindings
        # check runs before the record write, in the shape the video and
        # volume accepts already use, so a leaking mpeg2 pack is refused
        # by name and its record never certifies the leaking module's
        # bytes.
        (self.wasm / "pkg-mpeg2" / "ocelli_wasm.d.ts").unlink()
        fixture = self.mpeg2_budget.read_bytes()
        status, output = self.main(["--accept-mpeg2"])
        self.assertEqual(status, 1, output)
        self.assertIn("The mpeg2 pack did not emit bindings", output)
        self.assertNotIn("re-baselined", output)
        self.assertEqual(self.mpeg2_budget.read_bytes(), fixture)

    def test_volume_accept_names_a_leak_once_with_size(self):
        # Slice C1 review pass 4 N2. --accept-volume --with-size runs the
        # export check and the size check, and both read the same emitted
        # bindings, so the leak sentence printed twice read as two
        # findings. De-duplicating the printed problems names it once,
        # and the run still exits 1.
        self.plant(b"export function previewCpuCanvasResize(): void;\n",
                   "pkg-volume", "ocelli_wasm.d.ts")
        fixture = self.volume_budget.read_bytes()
        status, output = self.main(["--accept-volume", "--with-size"])
        self.assertEqual(status, 1, output)
        self.assertEqual(
            output.count("volume bindings export the render-only "
                         "previewCpuCanvasResize"), 1, output)
        self.assertNotIn("re-baselined", output)
        self.assertEqual(self.volume_budget.read_bytes(), fixture)

    def test_video_bindings_refusal_survives_a_missing_record(self):
        # Slice C1 review pass 2 N1, the same ordering applied to the video
        # check, which had the same shape: a pack whose bindings were never
        # emitted is refused by that name even when the record is missing,
        # so neither refusal can hide the other.
        (self.wasm / "pkg-video" / "ocelli_wasm.d.ts").unlink()
        self.video_budget.unlink()
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("The video pack did not emit bindings", output)
        self.assertIn("wasm-video-size.json is absent", output)

    def test_mpeg2_bindings_refusal_survives_a_missing_module(self):
        # F-203 slice C1 fix round 4, the review's outside-this-slice
        # finding: check_mpeg2_size's early returns are the pass 3 D1
        # shape on F-242's module. The no-.wasm return joins the bindings
        # problems, so a pack that never built names its missing bindings
        # beside the build sentence. The check is called directly, so the
        # path scan's presence rule cannot supply either sentence, and
        # the two problems prove the join.
        (self.wasm / "pkg-mpeg2" / "ocelli_wasm_bg.wasm").unlink()
        (self.wasm / "pkg-mpeg2" / "ocelli_wasm.d.ts").unlink()
        with mock.patch.object(pin_and_size_check, "ROOT", self.root), \
             mock.patch.object(pin_and_size_check, "MPEG2_PKG",
                               self.wasm / "pkg-mpeg2"), \
             mock.patch.object(pin_and_size_check, "MPEG2_BUDGET",
                               self.mpeg2_budget), \
             mock.patch.object(pin_and_size_check, "MPEG2_EXPORTS", ()):
            problems = pin_and_size_check.check_mpeg2_size()
        self.assertEqual(len(problems), 2, problems)
        self.assertIn("no .wasm found", problems[0])
        self.assertIn("The mpeg2 pack did not emit bindings", problems[1])

    def test_mpeg2_bindings_refusal_survives_a_missing_record(self):
        # The absent-record return joins the bindings problems in one
        # expression, in the shape the volume and video checks already
        # use, so a missing record cannot hide a pack whose bindings
        # were never emitted.
        (self.wasm / "pkg-mpeg2" / "ocelli_wasm.d.ts").unlink()
        self.mpeg2_budget.unlink()
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("The mpeg2 pack did not emit bindings", output)
        self.assertIn("wasm-mpeg2-size.json is absent", output)

    def test_mpeg2_bindings_refusal_survives_an_unmeasured_record(self):
        # The unmeasured return joins the bindings problems too, so an
        # unmeasured record cannot hide the missing bindings either.
        (self.wasm / "pkg-mpeg2" / "ocelli_wasm.d.ts").unlink()
        self.mpeg2_budget.write_text(
            '{"bytes": 1000, "unmeasured": true, "tolerance": 0.05}\n')
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("wasm-mpeg2-size.json is unmeasured", output)
        self.assertIn("The mpeg2 pack did not emit bindings", output)

    def test_mpeg2_bindings_refusal_survives_a_wrong_tolerance(self):
        # The tolerance return had the same single-sentence shape: a pack
        # whose bindings were never emitted is named beside the tolerance
        # refusal, so neither can hide the other.
        (self.wasm / "pkg-mpeg2" / "ocelli_wasm.d.ts").unlink()
        self.mpeg2_budget.write_text('{"bytes": 10000, "tolerance": 0.10}\n')
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("mpeg2 size tolerance is 0.1", output)
        self.assertIn("The mpeg2 pack did not emit bindings", output)

    def test_present_volume_dir_requires_its_module(self):
        # F-203 joins the S48 review S4 rule: pkg-volume is served by the
        # showcase, so a present directory that carries no .wasm is
        # refused by name, and the refusal clears once the module is
        # built. An absent directory is not required.
        (self.wasm / "pkg-volume" / "ocelli_wasm_bg.wasm").unlink()
        problems = self.scan()
        self.assertTrue(any("pkg-volume" in p and "wasm-volume" in p
                            for p in problems), problems)
        self.plant(b"\0asm", "pkg-volume")
        self.assertEqual(self.scan(), [])
        shutil.rmtree(self.wasm / "pkg-volume")
        self.assertEqual(self.scan(), [])

    def test_logical_and_physical_home_spellings_are_both_scanned(self):
        homes = tempfile.TemporaryDirectory(prefix="f281-homes-")
        self.addCleanup(homes.cleanup)
        physical = Path(homes.name) / "physical home"
        physical.mkdir()
        physical = physical.resolve()
        logical = Path(homes.name) / "configured home"
        logical.symlink_to(physical, target_is_directory=True)
        for spelling in (logical, physical):
            with self.subTest(spelling=spelling):
                self.plant(b"\0asm" + str(spelling).encode() + b"/private-source/lib.rs")
                with mock.patch.object(pin_and_size_check, "_wasm_sysroot_src", return_value=None):
                    problems = pin_and_size_check.check_wasm_paths(
                        wasm_dir=self.wasm, home=logical, checkout_roots=[])
                with self.subTest(surface="scan"):
                    self.assertTrue(problems)
                with self.subTest(surface="accept"):
                    before = self.budget.read_bytes()
                    status, output = self.main(["--accept-size"], home=logical)
                    self.assertEqual(status, 1, output)
                    self.assertEqual(self.budget.read_bytes(), before)
        for data in (b"\0asm /cargo /rustc/hash /checkout", str(logical).encode() + b"x/source", str(physical).encode() + b"x/source"):
            with self.subTest(clean=data):
                self.plant(data)
                with mock.patch.object(pin_and_size_check, "_wasm_sysroot_src", return_value=None):
                    self.assertEqual(pin_and_size_check.check_wasm_paths(
                        wasm_dir=self.wasm, home=logical, checkout_roots=[]), [])
                status, output = self.main(["--accept-size"], home=logical)
                self.assertEqual(status, 0, output)

    def test_with_size_reports_path_and_ceiling(self):
        self.plant(b"\0asm/Users/someone/src/x.rs" * 40)
        self.budget.write_text('{"bytes": 1, "tolerance": 0.05}\n')
        status, output = self.main(["--with-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("wasm path", output)
        self.assertIn("byte ceiling", output)

    def test_home_boundary_and_generic_markers(self):
        for data in (b"/Users/someonex/src/lib.rs", b"/Users/someonex/cargo/git/x.rs"):
            with self.subTest(data=data):
                self.plant(data)
                self.assertEqual(self.scan(), [])
        for data in (b"xyz/Users/someone/src/lib.rs", b"/elsewhere/.cargo/registry/src/x.rs", b"/other/.rustup/toolchains/x/lib.rs"):
            with self.subTest(data=data):
                self.plant(data)
                self.assertTrue(self.scan())

    def test_optional_outdirs_and_all_files_are_discovered(self):
        self.assertEqual(self.scan(), [])
        self.plant(b"/Users/someone/src/lib.rs", "pkg-video")
        self.assertTrue(self.scan())
        shutil.rmtree(self.wasm / "pkg-video")
        self.plant(b"clean", "pkg-future")
        self.plant(b"/external/cargo/git/x.rs", "pkg-future", "glue.js")
        self.assertTrue(self.scan())

    def test_text_matching_reuses_boundary_discipline(self):
        self.plant(b'const healthy="/Users/someonex/src/x";', name="glue.js")
        self.assertEqual(self.scan(), [])
        self.plant(b'const leaked="/Users/someone/src/x";', name="glue.js")
        self.assertTrue(self.scan())

    def test_missing_required_outputs_and_empty_scan_refuse(self):
        for name in ("pkg", "pkg-decode"):
            p = self.wasm / name / "ocelli_wasm_bg.wasm"
            saved = p.read_bytes()
            p.unlink()
            self.assertTrue(self.scan())
            p.write_bytes(saved)
        shutil.rmtree(self.wasm)
        self.assertTrue(self.scan())

    def test_present_video_and_mpeg2_dirs_require_their_module(self):
        # S48 review S4. pkg-video and pkg-mpeg2 are shipped modules, so a
        # present directory that carries no .wasm is refused by name, and
        # the refusal clears once the module is built. An absent directory
        # is not required, because the release stage builds only the render
        # and decode packs and still runs this scan.
        (self.wasm / "pkg-video" / "ocelli_wasm_bg.wasm").unlink()
        (self.wasm / "pkg-mpeg2" / "ocelli_wasm_bg.wasm").unlink()
        problems = self.scan()
        self.assertTrue(any("pkg-video" in p and "wasm-video" in p
                            for p in problems), problems)
        self.assertTrue(any("pkg-mpeg2" in p and "wasm-mpeg2" in p
                            for p in problems), problems)
        self.plant(b"\0asm", "pkg-video")
        self.plant(b"\0asm", "pkg-mpeg2")
        self.assertEqual(self.scan(), [])
        shutil.rmtree(self.wasm / "pkg-video")
        shutil.rmtree(self.wasm / "pkg-mpeg2")
        self.assertEqual(self.scan(), [])

    def test_sysroot_omission_is_named_and_other_patterns_remain(self):
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            self.assertEqual(self.scan(), [])
        self.assertIn("sysroot", output.getvalue())
        self.assertIn("omitted", output.getvalue())
        self.plant(b"/Users/someone/src/lib.rs")
        self.assertTrue(self.scan())

    def test_publication_preflight_keeps_both_independent_checks(self):
        command = (ROOT / ".claude/commands/release.md").read_text()
        # Canonical F-281's mandatory publication order, restored
        # unconditionally: redistribution validation first, then the
        # scan-only validation. The command is the actual three-way merged
        # .claude/commands/release.md, so the assertion fails if the scan
        # step is ever removed rather than passing by absence.
        self.assertLess(command.index("--require-redistribution"), command.index("--scan-wasm-paths"))
        vendor = self.root / "notice"
        vendor.mkdir()
        shutil.copy2(pin_and_size_check.OPENJPH_VENDOR / "LICENSE", vendor / "LICENSE")
        real_check = pin_and_size_check.check_openjph_redistribution
        with mock.patch.object(pin_and_size_check, "check_openjph_redistribution", side_effect=lambda: real_check(vendor)):
            self.assertEqual(self.main(["--require-redistribution"])[0], 0)
            self.assertEqual(self.main(["--scan-wasm-paths"])[0], 0)
            self.plant(b"/other/.cargo/registry/src/x.rs")
            self.assertEqual(self.main(["--scan-wasm-paths"])[0], 1)
            (vendor / "LICENSE").unlink()
            status, output = self.main(["--require-redistribution"])
            self.assertEqual(status, 1)
            self.assertIn("notice", output)

    def test_removing_the_publication_scan_step_fails_the_order(self):
        # The absent-scan negative for the ordering assertion above: a
        # release command whose scan step is removed cannot satisfy the
        # order at all, because index raises. This keeps the unconditional
        # contract meaningful rather than letting a future conditional or
        # optional branch pass on the step's absence.
        command = (ROOT / ".claude/commands/release.md").read_text()
        self.assertIn("--scan-wasm-paths", command)
        without_scan = command.replace("--scan-wasm-paths", "--pins", 1)
        self.assertNotIn("--scan-wasm-paths", without_scan)
        with self.assertRaises(ValueError):
            without_scan.index("--scan-wasm-paths")

    def test_scan_only_does_not_run_vendor_or_rewrite_record(self):
        before = self.budget.read_bytes()
        with mock.patch.object(pin_and_size_check, "ROOT", self.root), mock.patch.dict(os.environ, {"HOME": "/Users/someone", "PWD": str(self.root)}), mock.patch.object(pin_and_size_check, "check_pins", side_effect=AssertionError("scan-only must not run pins")):
            self.assertEqual(pin_and_size_check.main(["--scan-wasm-paths"]), 0)
            self.plant(b"xyz/Users/someone/src/lib.rs")
            self.assertEqual(pin_and_size_check.main(["--scan-wasm-paths"]), 1)
        self.assertEqual(self.budget.read_bytes(), before)




class WasmRemapShell(unittest.TestCase):
    """F-281: real shell arms, fake tools, no actual compilation."""

    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="f281-shell-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name) / "checkout with space"
        (self.root / "bin").mkdir(parents=True)
        shutil.copy2(ROOT / "bin/ocelli.sh", self.root / "bin/ocelli.sh")
        self.tools = Path(self.temp.name) / "tools"
        self.tools.mkdir()
        self.home = Path(self.temp.name) / "builder home"
        (self.home / ".cargo").mkdir(parents=True)
        self.capture = Path(self.temp.name) / "arguments"
        for name, body in {
            "wasm-pack": 'printf "%s\\n" "$@" > "$OCELLI_REMAP_CAPTURE"\nprintf \'cfg=%s\\n\' "${CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS-}" >> "$OCELLI_REMAP_CAPTURE"\n',
            "node": "exit 0\n",
            "rustc": 'if [ "${F281_FAIL_RUSTC:-}" = yes ]; then exit 9; fi\ncase "$1" in --print) printf "%s\\n" "$HOME/toolchain" ;; -vV) printf "%s\\n" "commit-hash: 1111111111111111111111111111111111111111" ;; esac\n',
        }.items():
            tool = self.tools / name
            tool.write_text("#!/bin/sh\n" + body)
            tool.chmod(0o755)
        self.env = dict(os.environ, HOME=str(self.home), PATH=str(self.tools) + ":/usr/bin:/bin", OCELLI_REMAP_CAPTURE=str(self.capture))
        for name in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_HOME", "CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS", "CARGO_BUILD_RUSTFLAGS"):
            self.env.pop(name, None)

    def run_arm(self, arm="wasm", **values):
        env = dict(self.env, **values)
        return subprocess.run(["bash", str(self.root / "bin/ocelli.sh"), *arm.split()], cwd=self.root, env=env, capture_output=True, text=True)

    def test_generic_flags_refuse_even_when_empty(self):
        for name in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS"):
            for value in ("", "-C opt-level=0"):
                with self.subTest(name=name, value=value):
                    done = self.run_arm(**{name: value})
                    self.assertNotEqual(done.returncode, 0, done.stdout + done.stderr)
                    self.assertIn(name, done.stderr)
                    self.assertIn("precedence", done.stderr)
                    self.assertFalse(self.capture.exists())

    def remap_arguments(self, done):
        """The captured wasm-pack argv plus the cfg line its environment carried."""
        lines = self.capture.read_text().splitlines()
        cfg = [line[len("cfg="):] for line in lines if line.startswith("cfg=")]
        return lines[:-1], (cfg[-1] if cfg else "")

    def test_four_arms_share_ordered_target_array_and_allow_spaces(self):
        import tomllib
        for arm, cfg in (("wasm", "--cfg extra_target"),
                         ("wasm-decode", "--cfg extra_target"),
                         ("wasm-video", "--cfg web_sys_unstable_apis"),
                         ("wasm-mpeg2", "--cfg web_sys_unstable_apis"),
                         ("wasm-volume", "--cfg extra_target"),
                         ("gate panic", "--cfg extra_target")):
            with self.subTest(arm=arm):
                done = self.run_arm(arm, CARGO_BUILD_RUSTFLAGS="--cfg unrelated", CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="--cfg extra_target")
                self.assertEqual(done.returncode, 0, done.stderr)
                args, observed = self.remap_arguments(done)
                self.assertEqual(args[-2], "--config")
                flags = tomllib.loads(args[-1])["target"]["wasm32-unknown-unknown"]["rustflags"]
                self.assertTrue(flags[0].endswith("=/checkout"), flags)
                self.assertIn(str(self.root), flags[0])
                self.assertTrue(flags[-2].endswith("=/cargo"), flags)
                self.assertTrue(flags[-1].endswith("=/rustc/" + "1" * 40), flags)
                if arm == "wasm-decode":
                    self.assertIn("decode-worker", args)
                if arm == "wasm-volume":
                    # F-203. The volume arm selects its own feature and
                    # out-dir, and no unstable-apis cfg rides it.
                    self.assertIn("volume-worker", args)
                    self.assertIn("pkg-volume", args)
                if arm == "gate panic":
                    self.assertIn("panic-probe", args)
                # The video caller's WebCodecs cfg is set by the arm itself
                # and must survive beside the remap array; the other arms
                # keep whatever environment they were given.
                self.assertEqual(observed, cfg, args)

    def test_video_caller_keeps_feature_outdir_cfg_and_remaps(self):
        import tomllib
        done = self.run_arm("wasm-video")
        self.assertEqual(done.returncode, 0, done.stderr)
        args, observed = self.remap_arguments(done)
        self.assertIn("--no-default-features", args)
        self.assertIn("--features", args)
        self.assertEqual(args[args.index("--features") + 1], "video-worker")
        self.assertEqual(args[args.index("--out-dir") + 1], "pkg-video")
        self.assertEqual(args[args.index("--config") + 1], args[-1])
        flags = tomllib.loads(args[-1])["target"]["wasm32-unknown-unknown"]["rustflags"]
        self.assertTrue(flags[0].endswith("=/checkout"), flags)
        self.assertTrue(flags[-2].endswith("=/cargo"), flags)
        self.assertTrue(flags[-1].endswith("=/rustc/" + "1" * 40), flags)
        self.assertEqual(observed, "--cfg web_sys_unstable_apis")

    def test_mpeg2_caller_keeps_feature_outdir_cfg_and_remaps(self):
        # F-242. The mpeg2 arm mirrors the video one: the same remap
        # composition, the same WebCodecs cfg the arm sets itself, the
        # mpeg2-worker feature and the pkg-mpeg2 out-dir.
        import tomllib
        done = self.run_arm("wasm-mpeg2")
        self.assertEqual(done.returncode, 0, done.stderr)
        args, observed = self.remap_arguments(done)
        self.assertIn("--no-default-features", args)
        self.assertIn("--features", args)
        self.assertEqual(args[args.index("--features") + 1], "mpeg2-worker")
        self.assertEqual(args[args.index("--out-dir") + 1], "pkg-mpeg2")
        self.assertEqual(args[args.index("--config") + 1], args[-1])
        flags = tomllib.loads(args[-1])["target"]["wasm32-unknown-unknown"]["rustflags"]
        self.assertTrue(flags[0].endswith("=/checkout"), flags)
        self.assertTrue(flags[-2].endswith("=/cargo"), flags)
        self.assertTrue(flags[-1].endswith("=/rustc/" + "1" * 40), flags)
        self.assertEqual(observed, "--cfg web_sys_unstable_apis")

    def test_new_cargo_home_does_not_require_an_existing_directory(self):
        cargo = Path(self.temp.name) / "new cargo home"
        self.assertFalse(cargo.exists())
        done = self.run_arm(CARGO_HOME=str(cargo))
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn(str(cargo), self.capture.read_text())

    def test_safe_symlink_keeps_its_literal_remap_namespace(self):
        alias = Path(self.temp.name) / "logical cargo home"
        alias.symlink_to(self.home / ".cargo", target_is_directory=True)
        done = self.run_arm(CARGO_HOME=str(alias))
        self.assertEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertIn("--remap-path-prefix=" + str(alias) + "=/cargo", self.capture.read_text())

    def test_resolved_root_and_replacement_sources_refuse_before_build(self):
        for values in ({"CARGO_HOME": "/private/tmp/../.."},
                       {"CARGO_HOME": "/private/tmp/../../cargo"},
                       {"HOME": "/private/tmp/../.."},
                       {"HOME": "/private/tmp/../../checkout"}):
            with self.subTest(values=values):
                source = next(iter(values.values()))
                self.assertIn(str(Path(source).resolve()), ("/", "/cargo", "/checkout"))
                self.capture.unlink(missing_ok=True)
                done = self.run_arm(**values)
                self.assertNotEqual(done.returncode, 0, done.stdout + done.stderr)
                self.assertFalse(self.capture.exists())
        alias = Path(self.temp.name) / "cargo alias"
        alias.symlink_to("/cargo", target_is_directory=True)
        done = self.run_arm(CARGO_HOME=str(alias))
        self.assertNotEqual(done.returncode, 0, done.stdout + done.stderr)
        self.assertFalse(self.capture.exists())

    def test_unusable_inputs_refuse_before_tools_build(self):
        for values in ({"HOME": ""}, {"HOME": "/"}, {"CARGO_HOME": "/"}, {"CARGO_HOME": "/cargo"}, {"HOME": '/builder/"quoted'}, {"CARGO_HOME": "back\\slash"}, {"F281_FAIL_RUSTC": "yes"}):
            with self.subTest(values=values):
                done = self.run_arm(**values)
                self.assertNotEqual(done.returncode, 0)
                self.assertFalse(self.capture.exists())


if __name__ == "__main__":
    unittest.main()
