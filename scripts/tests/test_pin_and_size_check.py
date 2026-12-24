#!/usr/bin/env python3
"""Tests for the licence half of scripts/pin_and_size_check.py."""

from __future__ import annotations

import gzip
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

    def test_a_planted_byte_in_each_patched_file_is_refused(self):
        # A patched file is exempt from the archive inventory, so it is held
        # to its own recorded bytes instead, and the refusal names it. F-239
        # records the D-31 colour-decode files, F-243 the D-20 JPEG-LS
        # files, F-269 the JPEG-LS context test file, and F-270 the D-31
        # dequantisation and geometry files, and a planted byte in each is
        # refused by name.
        self.assertEqual(sorted(pin_and_size_check.RITK_PATCHED_HASHES), [
            "Cargo.lock",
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


class OpenjphVendor(unittest.TestCase):
    def test_the_exact_standalone_test_lock_is_required(self):
        with tempfile.TemporaryDirectory() as directory:
            vendor = Path(directory) / "openjph-core-0.1.0"
            shutil.copytree(pin_and_size_check.OPENJPH_VENDOR, vendor)
            self.assertEqual(pin_and_size_check.check_openjph_vendor(vendor), [])
            lock = vendor / "Cargo.lock"
            lock.write_bytes(lock.read_bytes() + b" ")
            self.assertEqual(pin_and_size_check.check_openjph_vendor(vendor), [
                "openjph-core Cargo.lock has undeclared changes beyond the "
                "exact D-31 colour-transform or F-329 test-lock patch"
            ])


class ReconstructionVendors(unittest.TestCase):
    def test_exact_reconstruction_pins_pass(self):
        self.assertEqual(pin_and_size_check.check_reconstruction_vendors(), [])

    def test_workspace_selects_the_exact_local_patch(self):
        with tempfile.TemporaryDirectory() as directory:
            manifest = Path(directory) / "Cargo.toml"
            source = (ROOT / "Cargo.toml").read_text()
            exact = 'jxl-grid = { path = "vendor/jxl-grid-0.6.2" }'
            self.assertIn(exact, source)
            manifest.write_text(source.replace(exact, exact.replace("0.6.2", "0.6.1")))
            problems = pin_and_size_check.check_reconstruction_vendors(workspace=manifest)
        self.assertEqual(problems, ["jxl-grid-0.6.2 workspace must select the exact vendor patch"])

    def test_vendor_inventory_reviewed_files_and_extras_are_distinct(self):
        package = "jxl-grid-0.6.2"
        pin_failure = "is absent or differs from its pin"
        cases = (
            ("PACKAGE-INVENTORY.sha256", f"{package} published-package inventory digest does not match"),
            ("LICENSE-MIT", f"{package} LICENSE-MIT {pin_failure}"),
            ("src/lib.rs", f"{package} src/lib.rs {pin_failure}"),
            ("PATCH-PROVENANCE.md", f"{package} PATCH-PROVENANCE.md {pin_failure}"),
            ("unrecorded.txt", f"{package} carries an unrecorded file: unrecorded.txt"),
        )
        with tempfile.TemporaryDirectory() as directory:
            vendor = Path(directory)
            for crate, version in pin_and_size_check.RECONSTRUCTION_VENDORS:
                name = f"{crate}-{version}"
                shutil.copytree(ROOT / "vendor" / name, vendor / name)
            for filename, expected in cases:
                with self.subTest(filename=filename):
                    file = vendor / package / filename
                    original = file.read_bytes() if file.exists() else None
                    file.write_bytes((original or b"") + b"\n")
                    try:
                        self.assertEqual(pin_and_size_check.check_reconstruction_vendors(vendor),
                                         [expected])
                    finally:
                        if original is None:
                            file.unlink()
                        else:
                            file.write_bytes(original)

    def test_registry_identity_cannot_coexist_with_local_package(self):
        with tempfile.TemporaryDirectory() as directory:
            lockfile = Path(directory) / "Cargo.lock"
            lockfile.write_text((ROOT / "Cargo.lock").read_text() + """
[[package]]
name = "jxl-grid"
version = "0.6.2"
source = "registry+https://github.com/rust-lang/crates.io-index"
""")
            problems = pin_and_size_check.check_reconstruction_vendors(lockfile=lockfile)
        self.assertIn("jxl-grid-0.6.2 lock must select exactly one local package identity", problems)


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
        # join the panic surface. F-247's AC24 write set: the presentation
        # mask's two exports join beside them, and nothing else changes.
        # F-299 AC15: Part 10 by URL's two join next. F-300's plan, steps 6
        # and 7 and its interface block, adds the window rules, the modality
        # text and the VOI LUT table's pointer and length last.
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
                "mask_ptr",
                "mask_len",
                "stage_part10",
                "staged_identity",
                "set_window_rules",
                "stage_modality",
                "voi_lut_ptr",
                "voi_lut_len",
            ),
        )

    def test_a_missing_part10_by_url_export_is_refused(self):
        # F-299 AC15. Each of the two is refused alone when the bindings
        # omit it while every other decode export is present.
        for missing in ("stage_part10", "staged_identity"):
            names = [
                name for name in pin_and_size_check.DECODE_EXPORTS
                if name != missing
            ]
            text = "\n".join(
                f"export function {name}(): void;" for name in names)
            with tempfile.TemporaryDirectory() as directory:
                package = self.bindings(directory, text)
                problems = pin_and_size_check.check_decode_exports(package)
            self.assertEqual(
                problems, [f"decode bindings do not export {missing}"])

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


class DecodeSize(unittest.TestCase):
    """AC11: the decode record's two ceilings and the explicit accept path.

    D9: the gzip figure is measured at compression level 9 and its ceiling
    is the recorded gzip times 1 + TOLERANCE, the same rule as the raw
    bytes. The gate applies the two ceilings and nothing else, so a stale
    record, the recorded raw bytes no longer equal to the built module's
    size, is never a gate refusal. The accept path refuses a missing
    build, a module that does not declare the decode surface and the
    no-op where the built raw bytes still equal the recorded ones.
    """

    # A planted module body large enough that the level 9 and level 6
    # gzip figures differ, so a test can tell the recorded level from the
    # figure alone and the ceiling arithmetic has room under the 5
    # percent tolerance. The lines vary in length, which is what keeps
    # the two levels from converging on the same output size.
    _WORDS = (b"ocelli", b"decode", b"module", b"body", b"segment",
              b"padding", b"rows", b"walker",
              b"the lazy load measures raw and gzip")
    _FRAGMENT = b" ".join(_WORDS + _WORDS + _WORDS)
    BODY = (_FRAGMENT + b"\n") * 700
    MODULE = b"\0asm\x01\0\0\0" + BODY

    def gzip9(self) -> int:
        # The hand computation of D9's measurement: the stdlib gzip of
        # the planted bytes at compression level 9.
        return len(gzip.compress(self.MODULE, 9))

    def base_record(self, **overrides) -> dict:
        record = {
            "bytes": len(self.MODULE),
            "tolerance": 0.05,
            "gzip_bytes": self.gzip9(),
            "gzip_level": 9,
        }
        record.update(overrides)
        return record

    def fixture(self, record: dict) -> tuple[Path, Path]:
        temp = tempfile.TemporaryDirectory(prefix="f202-ac11-")
        self.addCleanup(temp.cleanup)
        root = Path(temp.name)
        pkg = root / "crates" / "ocelli-wasm" / "pkg-decode"
        pkg.mkdir(parents=True)
        (pkg / "ocelli_wasm_bg.wasm").write_bytes(self.MODULE)
        (pkg / "ocelli_wasm.d.ts").write_text(
            "\n".join(f"export function {name}(): void;"
                      for name in pin_and_size_check.DECODE_EXPORTS) + "\n")
        ci = root / "ci"
        ci.mkdir()
        budget = ci / "wasm-decode-size.json"
        budget.write_text(json.dumps(record) + "\n")
        render = ci / "wasm-size-budget.json"
        render.write_text('{"bytes": 2207285, "tolerance": 0.05}\n')
        video = ci / "wasm-video-size.json"
        video.write_text('{"bytes": 1000, "tolerance": 0.05}\n')
        mpeg2 = ci / "wasm-mpeg2-size.json"
        mpeg2.write_text('{"bytes": 1000, "tolerance": 0.05}\n')
        # M3 of the pass 1 review. The render, video and mpeg2 records are
        # patched into the fixture directory beside the decode one, so a
        # mutation that writes any of them from a unit run goes red here
        # instead of writing the repository's own record.
        patched = {"ROOT": root, "DECODE_PKG": pkg, "DECODE_BUDGET": budget,
                   "BUDGET": render, "VIDEO_BUDGET": video,
                   "MPEG2_BUDGET": mpeg2}
        for name, path in patched.items():
            patch_ = mock.patch.object(pin_and_size_check, name, path)
            patch_.start()
            self.addCleanup(patch_.stop)
        return budget, render

    def gate(self, record: dict):
        budget, render = self.fixture(record)
        before = budget.read_bytes()
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            problems = pin_and_size_check.check_decode_size()
        # M1 of the pass 1 review. The gate judges the record and writes
        # nothing. A gate that rewrote the record it just judged is the
        # silent budget edit AC11 refuses, and only a byte comparison here
        # catches it, because every assertion beside it reads the problems
        # list the rewrite would still accompany.
        self.assertEqual(budget.read_bytes(), before)
        return problems, budget, render, output.getvalue()

    def accept(self, cause: str):
        # Runs against the fixture already in place: the caller calls
        # fixture() first, and the patched DECODE_BUDGET is the record
        # this accept reads and writes.
        budget = pin_and_size_check.DECODE_BUDGET
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            problems = pin_and_size_check.accept_decode_size(cause)
        return problems, budget, output.getvalue()

    def test_gate_keeps_the_two_ceiling_rule_for_a_stale_record(self):
        # The gate applies the two ceilings and nothing else. A stale
        # record, the recorded raw bytes no longer equal to the built
        # module's size, is refused only at accept time, never here: the
        # recorded baseline sits 500 bytes above the built module and
        # both figures are inside their ceilings, so the gate is green.
        problems, _, _, _ = self.gate(self.base_record(
            bytes=len(self.MODULE) + 500))
        self.assertEqual(problems, [])

    def test_gate_refuses_a_decode_module_over_the_raw_ceiling(self):
        problems, _, _, _ = self.gate(
            self.base_record(bytes=len(self.MODULE) // 2))
        self.assertTrue(
            any("decode wasm module is" in problem and "ceiling" in problem
                for problem in problems),
            problems)

    def test_gate_refuses_gzip_over_its_ceiling(self):
        # D9: the gzip ceiling is the recorded gzip times 1 + TOLERANCE,
        # the same rule as the raw bytes, so a rebuild whose gzip exceeds
        # that ceiling fails.
        problems, _, _, _ = self.gate(
            self.base_record(gzip_bytes=self.gzip9() // 2))
        self.assertTrue(
            any("gzip" in problem and "ceiling" in problem
                for problem in problems),
            problems)

    def test_gate_accepts_gzip_within_tolerance_above_the_recorded_figure(self):
        # The anti-hard-ceiling half of D9: a built module whose gzip
        # sits between the recorded figure and the recorded figure times
        # 1 + TOLERANCE passes. A hard no-tolerance gzip ceiling would
        # refuse this module, because its gzip is above the recorded
        # figure.
        self.assertGreaterEqual(self.gzip9(), 64)
        problems, _, _, _ = self.gate(
            self.base_record(gzip_bytes=self.gzip9() - 3))
        self.assertEqual(problems, [])

    def test_gate_passes_a_module_exactly_at_the_raw_ceiling(self):
        # M2 and M4 of the pass 1 review. The ceiling is the recorded
        # bytes times 1 + TOLERANCE and nothing wider (AC11, D9), so the
        # boundary itself is the test: a module of exactly the ceiling
        # passes and one byte more is refused. A widened multiplier and a
        # >= comparison both survive the over-ceiling tests, which use
        # half the figure, and both die here.
        baseline = 1_000_000
        module = b"\0" * int(baseline * (1 + 0.05))
        budget, render = self.fixture(self.base_record(
            bytes=baseline, gzip_bytes=len(gzip.compress(module, 9))))
        (pin_and_size_check.DECODE_PKG
         / "ocelli_wasm_bg.wasm").write_bytes(module)
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            problems = pin_and_size_check.check_decode_size()
        self.assertEqual(problems, [], output.getvalue())

    def test_gate_refuses_a_module_one_byte_over_the_raw_ceiling(self):
        baseline = 1_000_000
        module = b"\0" * (int(baseline * (1 + 0.05)) + 1)
        budget, render = self.fixture(self.base_record(
            bytes=baseline, gzip_bytes=len(gzip.compress(module, 9))))
        (pin_and_size_check.DECODE_PKG
         / "ocelli_wasm_bg.wasm").write_bytes(module)
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            problems = pin_and_size_check.check_decode_size()
        self.assertTrue(
            any("decode wasm module is" in problem and "ceiling" in problem
                for problem in problems),
            problems)

    def require_measured_gzip_boundary(self) -> None:
        # The two boundary tests below write their recorded figures as the
        # literals measured against this fixture's payload, not as a search
        # over the gate's own ceiling expression. A search with
        # `int(r * (1 + 0.05))` skips one ceiling value in every 21, so a
        # host whose zlib lands the built figure on a skipped value found
        # no recorded figure at all and raised StopIteration, an ERROR and
        # not a red. The guard turns that host difference into the plain
        # failure the mutation needs.
        built = self.gzip9()
        if built != 942:
            self.fail(
                f"the fixture's level 9 gzip figure is {built}, not the 942 "
                "the boundary figures in these tests were measured against")

    def test_gate_passes_gzip_exactly_at_its_ceiling(self):
        # M3 and M20 of the pass 1 review, on the gzip ceiling. The
        # recorded figure 898 is the hand computation of the boundary for
        # this payload, whose level 9 figure is 942: the gate's ceiling is
        # the recorded figure times 1 + TOLERANCE rounded down, so
        # int(898 * 1.05) = 942 and the built module passes exactly at it.
        # A widened multiplier and a >= comparison die here where the
        # half-figure over-ceiling test cannot see them.
        self.require_measured_gzip_boundary()
        problems, _, _, _ = self.gate(self.base_record(gzip_bytes=898))
        self.assertEqual(problems, [])

    def test_gate_refuses_gzip_one_byte_over_its_ceiling(self):
        # The recorded figure 897 is the same hand computation one step
        # down: int(897 * 1.05) = 941, one byte under the built 942, so
        # the built module is refused by the gzip ceiling alone.
        self.require_measured_gzip_boundary()
        problems, _, _, _ = self.gate(self.base_record(gzip_bytes=897))
        self.assertTrue(
            any("gzip" in problem and "ceiling" in problem
                for problem in problems),
            problems)

    def test_gate_refuses_a_record_without_a_gzip_figure(self):
        record = self.base_record()
        del record["gzip_bytes"]
        problems, _, _, _ = self.gate(record)
        self.assertTrue(
            any("gzip figure" in problem for problem in problems),
            problems)

    def test_gate_refuses_a_gzip_figure_measured_below_level_nine(self):
        for level in (6, None):
            with self.subTest(level=level):
                record = self.base_record()
                if level is None:
                    del record["gzip_level"]
                else:
                    record["gzip_level"] = level
                problems, _, _, _ = self.gate(record)
                self.assertTrue(
                    any("gzip level" in problem and "not 9" in problem
                        for problem in problems),
                    problems)

    def test_gate_refuses_a_widened_tolerance(self):
        problems, _, _, _ = self.gate(self.base_record(tolerance=0.5))
        self.assertEqual(
            problems, ["decode size tolerance is 0.5, not 0.05."])

    def test_accept_writes_the_decode_record_raw_and_gzip_and_only_it(self):
        old = self.base_record(bytes=len(self.MODULE) // 2,
                               gzip_bytes=self.gzip9() // 2)
        cause = "F-202 AC11: the lazy decode load walks the metadata rows."
        budget, render = self.fixture(old)
        problems, budget, output = self.accept(cause)
        self.assertEqual(problems, [], output)
        recorded = json.loads(budget.read_text())
        self.assertEqual(recorded["bytes"], len(self.MODULE))
        # The figure is the level 9 measurement. The payload is shaped so
        # the level 6 figure differs, which is what makes the recorded
        # level visible in the figure alone.
        self.assertNotEqual(self.gzip9(),
                            len(gzip.compress(self.MODULE, 6)))
        self.assertEqual(recorded["gzip_bytes"], self.gzip9())
        self.assertEqual(recorded["gzip_level"], 9)
        self.assertEqual(recorded["tolerance"], 0.05)
        self.assertEqual(recorded["artifact_sha256"],
                         hashlib.sha256(self.MODULE).hexdigest())
        self.assertIn("--accept-decode-size", recorded["note"])
        self.assertIn("compression level 9", recorded["note"])
        self.assertIn("stale", recorded["note"])
        self.assertIn(cause, recorded["note"])
        # The chain entry is the shape the render record keeps: from, to,
        # delta, delta_fraction and cause, with the outgoing record
        # nested whole as the first previous.
        entry = recorded["rebaselined"]
        self.assertEqual(entry["from"], len(self.MODULE) // 2)
        self.assertEqual(entry["to"], len(self.MODULE))
        self.assertEqual(entry["delta"],
                         len(self.MODULE) - len(self.MODULE) // 2)
        self.assertEqual(
            entry["delta_fraction"],
            round((len(self.MODULE) - len(self.MODULE) // 2)
                  / (len(self.MODULE) // 2), 4))
        self.assertEqual(entry["cause"], cause)
        self.assertEqual(entry["previous"], old)
        # The accept writes the decode record and nothing else. The
        # render, video and mpeg2 records are read through the paths the
        # fixture patched, so a mutation that wrote any of them goes red
        # here rather than overwriting the repository's own record.
        self.assertEqual(render.read_bytes(),
                         b'{"bytes": 2207285, "tolerance": 0.05}\n')
        self.assertEqual(pin_and_size_check.VIDEO_BUDGET.read_bytes(),
                         b'{"bytes": 1000, "tolerance": 0.05}\n')
        self.assertEqual(pin_and_size_check.MPEG2_BUDGET.read_bytes(),
                         b'{"bytes": 1000, "tolerance": 0.05}\n')
        self.assertEqual(sorted(path.name for path in budget.parent.iterdir()),
                         ["wasm-decode-size.json", "wasm-mpeg2-size.json",
                          "wasm-size-budget.json", "wasm-video-size.json"])

    def test_accept_nests_the_prior_chain_entry_under_previous(self):
        old_entry = {"from": 10, "to": 20, "delta": 10,
                     "delta_fraction": 1.0, "cause": "an earlier story",
                     "previous": {"bytes": 10, "tolerance": 0.05}}
        old = self.base_record(bytes=len(self.MODULE) // 2,
                               rebaselined=old_entry)
        self.fixture(old)
        problems, budget, _ = self.accept("a cause")
        self.assertEqual(problems, [])
        entry = json.loads(budget.read_text())["rebaselined"]
        self.assertEqual(entry["previous"], old_entry)
        self.assertNotEqual(entry["previous"], old)

    def test_accept_refuses_a_no_op(self):
        # The complete-and-unmoved half of the H1 ruling: a record that
        # already carries its gzip figure measured at level 9, and whose
        # raw bytes equal the built module's, is still refused as a
        # no-op. The incomplete half of the ruling is the test beside
        # this one, where the same equality of raw bytes completes the
        # record instead.
        budget, _ = self.fixture(self.base_record())
        fixture = budget.read_bytes()
        problems, _, output = self.accept("a cause")
        self.assertEqual(len(problems), 1, output)
        self.assertIn("Nothing moved", problems[0])
        self.assertEqual(budget.read_bytes(), fixture)

    def test_accept_completes_an_incomplete_record_that_has_not_moved(self):
        # The coordinator ruling on H1. A record that carries no gzip
        # figure measured at level 9 is incomplete, not unmoved, so the
        # accept completes it instead of refusing a no-op: the raw bytes
        # are kept when they equal the build, the measured figure and its
        # level are recorded, and the history entry names the completion
        # and its cause. Both ways a record can be incomplete are here:
        # no figure at all, and a figure measured below level 9.
        for broken in ("figure", "level"):
            with self.subTest(broken=broken):
                record = self.base_record()
                if broken == "figure":
                    del record["gzip_bytes"]
                else:
                    record["gzip_level"] = 6
                budget, _ = self.fixture(record)
                problems, budget, output = self.accept("a completion cause")
                self.assertEqual(problems, [], output)
                recorded = json.loads(budget.read_text())
                self.assertEqual(recorded["bytes"], len(self.MODULE))
                self.assertEqual(recorded["gzip_bytes"], self.gzip9())
                self.assertEqual(recorded["gzip_level"], 9)
                entry = recorded["rebaselined"]
                self.assertEqual(entry["from"], len(self.MODULE))
                self.assertEqual(entry["to"], len(self.MODULE))
                self.assertEqual(entry["delta"], 0)
                self.assertEqual(entry["cause"], "a completion cause")
                self.assertIn("completion", entry)

    def test_accept_names_the_completion_when_the_record_also_moved(self):
        # An incomplete record whose raw bytes moved is both a
        # re-baseline and a completion, so the entry carries the moved
        # from and to and the completion beside them.
        record = self.base_record(bytes=len(self.MODULE) // 2)
        del record["gzip_bytes"]
        self.fixture(record)
        problems, budget, _ = self.accept("a move and a completion")
        self.assertEqual(problems, [])
        entry = json.loads(budget.read_text())["rebaselined"]
        self.assertEqual(entry["from"], len(self.MODULE) // 2)
        self.assertEqual(entry["to"], len(self.MODULE))
        self.assertIn("completion", entry)

    def test_accept_does_not_double_the_full_stop_in_the_note(self):
        # L5 of the pass 1 review. The cause is recorded verbatim, so a
        # cause that already ends in a full stop is not given a second
        # one beside it.
        budget, _ = self.fixture(self.base_record(
            bytes=len(self.MODULE) // 2))
        problems, budget, _ = self.accept("the rows moved.")
        self.assertEqual(problems, [])
        note = json.loads(budget.read_text())["note"]
        self.assertIn("Cause: the rows moved. The gzip figure", note)
        self.assertNotIn("moved..", note)

    def test_accept_refuses_a_missing_build(self):
        budget, _ = self.fixture(self.base_record())
        (pin_and_size_check.DECODE_PKG / "ocelli_wasm_bg.wasm").unlink()
        fixture = budget.read_bytes()
        output = io.StringIO()
        with contextlib.redirect_stdout(output):
            problems = pin_and_size_check.accept_decode_size("a cause")
        self.assertEqual(len(problems), 1, output.getvalue())
        self.assertIn("no .wasm found under", problems[0])
        self.assertIn("wasm-decode", problems[0])
        self.assertEqual(budget.read_bytes(), fixture)

    def test_accept_refuses_a_module_with_the_render_feature_set(self):
        # A decode module built with the render feature set exports the
        # canvas name. The accept refuses it rather than re-baselining
        # the decode record for the wrong module.
        budget, _ = self.fixture(self.base_record())
        dts = pin_and_size_check.DECODE_PKG / "ocelli_wasm.d.ts"
        dts.write_text(
            dts.read_text() + "export function attachOffscreenCanvas(): void;\n")
        fixture = budget.read_bytes()
        problems, _, _ = self.accept("a cause")
        self.assertTrue(
            any("attachOffscreenCanvas" in problem for problem in problems),
            problems)
        self.assertEqual(budget.read_bytes(), fixture)

    def test_accept_refuses_bindings_missing_a_declared_export(self):
        budget, _ = self.fixture(self.base_record())
        dts = pin_and_size_check.DECODE_PKG / "ocelli_wasm.d.ts"
        names = [name for name in pin_and_size_check.DECODE_EXPORTS
                 if name != "ocelli_version"]
        dts.write_text(
            "\n".join(f"export function {name}(): void;" for name in names))
        fixture = budget.read_bytes()
        problems, _, _ = self.accept("a cause")
        self.assertTrue(
            any("ocelli_version" in problem for problem in problems),
            problems)
        self.assertEqual(budget.read_bytes(), fixture)

    def test_accept_writes_a_first_baseline_without_a_chain(self):
        budget, _ = self.fixture(self.base_record())
        budget.unlink()
        problems, _, _ = self.accept("the first one")
        self.assertEqual(problems, [])
        recorded = json.loads(budget.read_text())
        self.assertEqual(recorded["bytes"], len(self.MODULE))
        self.assertEqual(recorded["gzip_bytes"], self.gzip9())
        self.assertNotIn("rebaselined", recorded)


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
        # AC11. The decode module carries the same discriminating payload
        # DecodeSize plants, because a 4-byte module compresses
        # identically at levels 6 and 9 and the accept test's gzip
        # assertion could then not tell a level 6 measurement from the
        # level 9 figure D9 names.
        (self.wasm / "pkg-decode" / "ocelli_wasm_bg.wasm").write_bytes(
            DecodeSize.MODULE)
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
        for record in (self.video_budget, self.mpeg2_budget, self.volume_budget):
            record.write_text('{"bytes": 10000, "tolerance": 0.05}\n')
        # AC11. The decode gate applies a gzip ceiling beside the raw
        # one, so the fixture decode record carries the level 9 gzip
        # figure of the planted module, computed by the stdlib rather
        # than invented, and the raw baseline is the planted module's
        # own measured size, so the decode gate is green here unless a
        # test plants a reason for it not to be.
        self.decode_budget.write_text(json.dumps({
            "bytes": len(DecodeSize.MODULE),
            "tolerance": 0.05,
            "gzip_bytes": len(gzip.compress(
                (self.wasm / "pkg-decode"
                 / "ocelli_wasm_bg.wasm").read_bytes(),
                pin_and_size_check.GZIP_LEVEL)),
            "gzip_level": pin_and_size_check.GZIP_LEVEL,
        }) + "\n")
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

    def test_volume_bindings_require_remote_stage_and_discard_exports(self):
        for missing in ("volume_stage_remote", "volume_discard_remote_stage"):
            with self.subTest(missing=missing):
                names = [name for name in pin_and_size_check.VOLUME_EXPORTS
                         if name != missing]
                self.plant_volume_bindings(names)
                self.assertEqual(self.check_volume_bindings(),
                                 [f"volume bindings do not export {missing}"])

    def test_volume_bindings_require_gpu_tensor_exports(self):
        for missing in (
            "prepareVolumeGpuTensor",
            "packVolumeGpuTensor",
            "volumeGpuInferenceDevice",
            "preparePromptVolume",
            "preparePromptLabelmap",
            "publishPromptLabelmap",
            "exportPromptLabelmap",
        ):
            with self.subTest(missing=missing):
                names = [name for name in pin_and_size_check.VOLUME_EXPORTS
                         if name != missing]
                self.plant_volume_bindings(names)
                self.assertEqual(self.check_volume_bindings(),
                                 [f"volume bindings do not export {missing}"])

    def test_volume_bindings_require_held_segmentation_exports(self):
        for missing in (
            "volume_construct_seg_sources",
            "volume_alloc_segmentation",
            "volume_change_segmentation",
            "volume_change_remote_segmentation",
        ):
            with self.subTest(missing=missing):
                names = [name for name in pin_and_size_check.VOLUME_EXPORTS
                         if name != missing]
                self.plant_volume_bindings(names)
                self.assertEqual(self.check_volume_bindings(),
                                 [f"volume bindings do not export {missing}"])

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

    def test_decode_accept_writes_only_its_own_record_when_clean(self):
        # AC11's clean positive, through main(): --accept-decode-size
        # with --cause measures the planted pkg-decode module raw and
        # gzip at level 9, records the cause and the render-style chain,
        # and writes nothing else. The planted module is the setUp one
        # minus its last 64 bytes, so the accept is a genuine move and
        # not the no-op it must refuse, and its gzip figure still tells
        # a level 6 measurement from the level 9 figure D9 names. The
        # render, video and mpeg2 records beside it are byte-identical.
        self.plant(DecodeSize.MODULE[:-64], "pkg-decode")
        render_before = self.budget.read_bytes()
        video_before = self.video_budget.read_bytes()
        mpeg2_before = self.mpeg2_budget.read_bytes()
        cause = "F-202 AC11: the lazy decode load."
        status, output = self.main(["--accept-decode-size", "--cause", cause])
        self.assertEqual(status, 0, output)
        self.assertIn("re-baselined", output)
        recorded = json.loads(self.decode_budget.read_text())
        module = (self.wasm / "pkg-decode"
                  / "ocelli_wasm_bg.wasm").read_bytes()
        self.assertEqual(recorded["bytes"], len(module))
        self.assertEqual(recorded["gzip_bytes"], len(gzip.compress(module, 9)))
        self.assertEqual(recorded["gzip_level"], 9)
        self.assertEqual(recorded["tolerance"], 0.05)
        self.assertIn(cause, recorded["note"])
        self.assertIn("--accept-decode-size", recorded["note"])
        self.assertEqual(recorded["rebaselined"]["from"],
                         len(DecodeSize.MODULE))
        self.assertEqual(recorded["rebaselined"]["to"], len(module))
        self.assertEqual(recorded["rebaselined"]["cause"], cause)
        self.assertEqual(recorded["rebaselined"]["previous"]["bytes"],
                         len(DecodeSize.MODULE))
        self.assertEqual(self.budget.read_bytes(), render_before)
        self.assertEqual(self.video_budget.read_bytes(), video_before)
        self.assertEqual(self.mpeg2_budget.read_bytes(), mpeg2_before)

    def test_decode_accept_without_a_cause_is_refused(self):
        # AC11 records the cause beside the measurement, so the accept
        # flag without --cause is refused before anything is written.
        fixture = self.decode_budget.read_bytes()
        status, output = self.main(["--accept-decode-size"])
        self.assertEqual(status, 1, output)
        self.assertIn("--cause", output)
        self.assertNotIn("re-baselined", output)
        self.assertEqual(self.decode_budget.read_bytes(), fixture)

    def test_decode_accept_refuses_a_leaking_package_without_writing_its_record(self):
        # The F-281 pre-write refusal guards the decode accept too: one
        # scan runs before the write, and a leaking pkg-decode module
        # leaves its record byte for byte unchanged.
        self.plant(b"\0asm/Users/someone/src/lib.rs", "pkg-decode")
        render_before = self.budget.read_bytes()
        fixture = self.decode_budget.read_bytes()
        status, output = self.main(["--accept-decode-size", "--cause", "c"])
        self.assertEqual(status, 1, output)
        self.assertIn("wasm path", output)
        self.assertNotIn("re-baselined", output)
        self.assertEqual(self.decode_budget.read_bytes(), fixture)
        self.assertEqual(self.budget.read_bytes(), render_before)

    def test_decode_accept_refuses_a_no_op_when_nothing_moved(self):
        # The built module's raw bytes still equal the recorded bytes, so
        # there is nothing moved to re-baseline and the accept refuses
        # instead of silently re-certifying the same figure.
        module = (self.wasm / "pkg-decode"
                  / "ocelli_wasm_bg.wasm").read_bytes()
        self.decode_budget.write_text(json.dumps({
            "bytes": len(module),
            "tolerance": 0.05,
            "gzip_bytes": len(gzip.compress(module, 9)),
            "gzip_level": 9,
        }) + "\n")
        fixture = self.decode_budget.read_bytes()
        status, output = self.main(["--accept-decode-size", "--cause", "c"])
        self.assertEqual(status, 1, output)
        self.assertIn("Nothing moved", output)
        self.assertNotIn("re-baselined", output)
        self.assertEqual(self.decode_budget.read_bytes(), fixture)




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
