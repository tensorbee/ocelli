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
            # An unpatched published source file. src/lib.rs is one of the
            # recorded D-31 patches, so its bytes are checked against the
            # patch record instead of the archive inventory.
            (vendor / "src" / "jpeg_2000" / "codestream.rs").write_text("changed\n")
            problems = self.check(vendor)
        self.assertTrue(any("published file changed" in problem
                            for problem in problems), problems)

    def test_a_planted_byte_in_each_patched_source_file_is_refused(self):
        # A patched file is exempt from the archive inventory, so it is held
        # to its own recorded bytes instead, and the refusal names it. F-239
        # records the D-31 colour-decode files, F-243 the D-20 JPEG-LS
        # files, and F-269 the JPEG-LS context test file, and a planted
        # byte in each is refused by name.
        self.assertEqual(sorted(pin_and_size_check.RITK_PATCHED_HASHES), [
            "src/jpeg_2000/image.rs",
            "src/jpeg_2000/mod.rs",
            "src/jpeg_2000/packet/reader.rs",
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
            "wasm-pack": 'printf "%s\\n" "$@" > "$OCELLI_REMAP_CAPTURE"\n',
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

    def test_three_arms_share_ordered_target_array_and_allow_spaces(self):
        import tomllib
        for arm in ("wasm", "wasm-decode", "gate panic"):
            with self.subTest(arm=arm):
                done = self.run_arm(arm, CARGO_BUILD_RUSTFLAGS="--cfg unrelated", CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS="--cfg extra_target")
                self.assertEqual(done.returncode, 0, done.stderr)
                args = self.capture.read_text().splitlines()
                self.assertEqual(args[-2], "--config")
                flags = tomllib.loads(args[-1])["target"]["wasm32-unknown-unknown"]["rustflags"]
                self.assertTrue(flags[0].endswith("=/checkout"), flags)
                self.assertIn(str(self.root), flags[0])
                self.assertTrue(flags[-2].endswith("=/cargo"), flags)
                self.assertTrue(flags[-1].endswith("=/rustc/" + "1" * 40), flags)
                if arm == "wasm-decode":
                    self.assertIn("decode-worker", args)
                if arm == "gate panic":
                    self.assertIn("panic-probe", args)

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
