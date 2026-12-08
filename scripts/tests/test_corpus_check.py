#!/usr/bin/env python3
"""Tests for scripts/corpus_check.py --coverage.

Needs nothing but the standard library, because the coverage mode reads the
manifest and nothing else. That is the point of it: deviation D-04 means CI has
no corpus and no GPU, and coverage is the part of F-009 that CI can still see.

    python3 -m unittest discover -s scripts/tests -v

Every case here builds a manifest in a temporary file and points the module at
it. Nothing touches the real corpus/manifest.tsv.
"""

from __future__ import annotations

import hashlib
import io
import os
import sys
import tempfile
import types
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(ROOT / "scripts"))

import corpus_check  # noqa: E402
import populate_corpus  # noqa: E402


# The advisory the report prints when the real layer has no chroma anywhere.
# Keyed on the note itself, not on the word "chroma", which also appears in the
# always-printed counts line and would make the negative assertion vacuous.
CHROMA_NOTE = "NOTE: every real class-two case is greyscale"


def row(path: str, modality: str, syntax: str, category: str) -> str:
    return "\t".join([path, modality, syntax, category, "synthetic, F-009",
                      "CC0-1.0", "https://creativecommons.org/publicdomain/zero/1.0/",
                      "0" * 64, ""])


def complete_rows() -> list[str]:
    """A manifest that satisfies every coverage condition, minimally."""
    rows = []
    for index, syntax in enumerate(corpus_check.REGISTRY_TRANSFER_SYNTAXES):
        rows.append(row(f"syntax/case{index}.dcm", "CT", syntax,
                        "synthetic, mono16"))
    rows.append(row("synthetic/colour.dcm", "OT", "1.2.840.10008.1.2.1",
                    "synthetic, colour"))
    rows.append(row("real/ct/1.dcm", "CT", "1.2.840.10008.1.2.1",
                    "real, mono16, burned-in-unchecked"))
    rows.append(row("real/us/1.dcm", "US", "1.2.840.10008.1.2.1",
                    "real, us, burned-in-unchecked"))
    from video_synth import VIDEO_CASES, case_photometric
    rows.extend(row("synthetic/" + case["name"], "OT", case["syntax"],
                    f"synthetic, {'mono8' if case_photometric(case) == 'MONOCHROME2' else 'colour'}, video, {case['codec']}-{case['container']}-{case['depth']}bit" + (", iod-depth-conflict" if case["gaps"] else "")) for case in VIDEO_CASES)
    return rows


class CoverageMode(unittest.TestCase):

    def coverage(self, rows: list[str]) -> tuple[int, str]:
        """Run --coverage over a temporary manifest, returning status and text."""
        with tempfile.TemporaryDirectory(prefix="ocelli-manifest-") as tmp:
            manifest = Path(tmp) / "manifest.tsv"
            manifest.write_text("\n".join([corpus_check.HEADER, *rows]) + "\n",
                                encoding="utf-8")
            original = corpus_check.MANIFEST
            corpus_check.MANIFEST = manifest
            try:
                captured = io.StringIO()
                with redirect_stdout(captured):
                    status = corpus_check.coverage(corpus_check.load())
            finally:
                corpus_check.MANIFEST = original
        return status, captured.getvalue()

    def test_a_complete_manifest_passes(self) -> None:
        status, text = self.coverage(complete_rows())
        self.assertEqual(status, 0, text)

    def test_a_missing_transfer_syntax_fails_and_is_named(self) -> None:
        """Removing one row must name that syntax, not just report a count.
        A coverage report that says "something is missing" is a coverage
        report nobody acts on."""
        rows = complete_rows()
        dropped = corpus_check.REGISTRY_TRANSFER_SYNTAXES[9]
        rows = [r for r in rows if r.split("\t")[2] != dropped
                or r.split("\t")[0].startswith(("real/", "synthetic/"))]
        status, text = self.coverage(rows)
        self.assertEqual(status, 1)
        self.assertIn(dropped, text)

    def test_every_registry_syntax_is_reported_when_the_manifest_is_empty(self) -> None:
        status, text = self.coverage([])
        self.assertEqual(status, 1)
        for syntax in corpus_check.REGISTRY_TRANSFER_SYNTAXES:
            self.assertIn(syntax, text)

    def test_a_synthetic_only_manifest_fails(self) -> None:
        """A corpus that has never seen a real vendor file has never seen
        padding, private blocks or an odd-length value."""
        rows = [r for r in complete_rows() if not r.startswith("real/")]
        rows.append(row("synthetic/us.dcm", "US", "1.2.840.10008.1.2.1",
                        "synthetic, us"))
        status, text = self.coverage(rows)
        self.assertEqual(status, 1)
        self.assertIn("not synthetic", text)

    def test_a_manifest_with_no_colour_or_ultrasound_fails(self) -> None:
        """HLD section 25.1 sets a different tolerance for this class, and an
        untested class has an untested tolerance."""
        rows = [r for r in complete_rows()
                if "colour" not in r.split("\t")[3]
                and " us" not in r.split("\t")[3]]
        status, text = self.coverage(rows)
        self.assertEqual(status, 1)
        # Not "colour or ultrasound": the always-printed counts line contains
        # it, so that assertion would hold on a passing run too.
        self.assertIn("the corpus has no colour or ultrasound", text)

    def test_a_manifest_with_no_monochrome_16_bit_fails(self) -> None:
        rows = [r.replace("mono16", "colour") for r in complete_rows()]
        status, text = self.coverage(rows)
        self.assertEqual(status, 1)
        self.assertIn("the corpus has no monochrome 16-bit", text)

    def test_real_rows_covering_only_one_class_fail(self) -> None:
        """The synthetic layer can satisfy both classes on its own. The real
        layer has to as well, or the second class is only ever exercised
        against bytes this repository generated."""
        rows = [r for r in complete_rows() if not r.startswith("real/us/")]
        rows.append(row("synthetic/us2.dcm", "US", "1.2.840.10008.1.2.1",
                        "synthetic, us"))
        status, text = self.coverage(rows)
        self.assertEqual(status, 1)
        # Not just "real": that word appears in the always-printed summary
        # line "44 of them real", so asserting it would pass on a green run.
        self.assertIn("the real layer has no colour or ultrasound", text)

    def test_a_row_with_no_tolerance_class_token_fails(self) -> None:
        """A row that declares no class cannot be counted for or against
        either one, so it is a hole rather than a case."""
        rows = complete_rows()
        rows.append(row("synthetic/unclassified.dcm", "CT",
                        "1.2.840.10008.1.2.1", "synthetic"))
        status, text = self.coverage(rows)
        self.assertEqual(status, 1)
        self.assertIn("synthetic/unclassified.dcm", text)

    def test_a_row_that_is_neither_real_nor_synthetic_fails(self) -> None:
        rows = complete_rows()
        rows.append(row("synthetic/nolayer.dcm", "CT", "1.2.840.10008.1.2.1",
                        "mono16"))
        status, text = self.coverage(rows)
        self.assertEqual(status, 1)
        self.assertIn("synthetic/nolayer.dcm", text)

    def test_a_row_claiming_both_layers_fails(self) -> None:
        """A case is generated by this repository or it is not. A row claiming
        both would be counted as evidence that the real layer covers a class
        it does not cover."""
        rows = complete_rows()
        rows.append(row("synthetic/bothlayers.dcm", "CT",
                        "1.2.840.10008.1.2.1", "synthetic, real, mono16"))
        status, text = self.coverage(rows)
        self.assertEqual(status, 1)
        self.assertIn("synthetic/bothlayers.dcm", text)


    def test_a_row_with_no_transfer_syntax_is_named(self) -> None:
        """Condition 4 of this story is "at least one case per transfer
        syntax". A row declaring none is neither counted for coverage nor
        reported as unknown, so it is simply invisible, and it is reachable
        through the documented path because `--add` defaults the flag to the
        empty string."""
        rows = complete_rows()
        rows.append(row("real/ghost.dcm", "CT", "", "real, mono16"))
        status, text = self.coverage(rows)
        self.assertEqual(status, 1)
        self.assertIn("real/ghost.dcm: declares no transfer syntax", text)

    def test_a_transfer_syntax_outside_the_registry_is_named(self) -> None:
        """An extra row with a mistyped UID leaves every registry syntax still
        covered, so only this arm speaks. It is the arm that catches a typo on
        the documented `--add` path."""
        rows = complete_rows()
        rows.append(row("synthetic/typo.dcm", "CT", "1.2.840.10008.1.2.4.999",
                        "synthetic, mono16"))
        status, text = self.coverage(rows)
        self.assertEqual(status, 1)
        self.assertIn("not in the registry", text)
        self.assertIn("1.2.840.10008.1.2.4.999", text)

    def test_a_real_layer_with_no_chroma_is_reported_and_does_not_fail(self) -> None:
        """HLD 25.1 names chroma subsampling and YBR conversion as the REASON
        for class two. A greyscale ultrasound satisfies the class as written
        and exercises neither, so the report has to say so. It is not a
        failure: the check stays faithful to 25.1's wording."""
        status, text = self.coverage(complete_rows())
        self.assertEqual(status, 0, text)
        self.assertIn(CHROMA_NOTE, text)

    def test_a_row_claiming_chroma_and_no_chroma_at_once_fails(self) -> None:
        """`chroma-untested` is documentary, like `burned-in-unchecked`. What
        makes it different is that a later change can settle it: add a `colour`
        token to that row and the two now contradict each other, with nothing
        to notice. A documentary token that can be falsified by an edit to the
        same row should be falsified loudly."""
        rows = complete_rows()
        rows.append(row("real/settled.dcm", "US", "1.2.840.10008.1.2.1",
                        "real, colour, chroma-untested"))
        status, text = self.coverage(rows)
        self.assertEqual(status, 1)
        self.assertIn("real/settled.dcm", text)
        self.assertIn("chroma-untested", text)

    def test_a_real_colour_row_settles_the_chroma_note(self) -> None:
        rows = complete_rows()
        rows.append(row("real/colour.dcm", "US", "1.2.840.10008.1.2.1",
                        "real, colour"))
        status, text = self.coverage(rows)
        self.assertEqual(status, 0, text)
        self.assertNotIn(CHROMA_NOTE, text)


class RegistryTable(unittest.TestCase):

    def test_the_registry_list_has_no_duplicates(self) -> None:
        table = corpus_check.REGISTRY_TRANSFER_SYNTAXES
        self.assertEqual(len(table), len(set(table)))

    def test_the_registry_list_is_the_codec_registry_table(self) -> None:
        """PS3.5 Annex A, typed in rather than read back from the module under
        test. Nineteen syntaxes: the two native ones, deflate, the retired
        big-endian one, RLE, four JPEG, two JPEG-LS, two JPEG 2000, three
        HTJ2K and three JPEG XL. The JPEG XL UIDs are PS3.5 A.4.12.

        HLD section 21 specifies the registry and names the two open gates but
        lists no syntaxes, so the standard is the only source for this.
        """
        self.assertEqual(corpus_check.UNAVAILABLE_REGISTRY_SYNTAXES, ())
        self.assertEqual(
            corpus_check.UNAVAILABLE_REFUSAL,
            "known DICOM transfer syntax has no registered decoder")
        self.assertEqual(list(corpus_check.REGISTRY_TRANSFER_SYNTAXES), [
            "1.2.840.10008.1.2",
            "1.2.840.10008.1.2.1",
            "1.2.840.10008.1.2.1.99",
            "1.2.840.10008.1.2.2",
            "1.2.840.10008.1.2.5",
            "1.2.840.10008.1.2.4.50",
            "1.2.840.10008.1.2.4.51",
            "1.2.840.10008.1.2.4.57",
            "1.2.840.10008.1.2.4.70",
            "1.2.840.10008.1.2.4.80",
            "1.2.840.10008.1.2.4.81",
            "1.2.840.10008.1.2.4.90",
            "1.2.840.10008.1.2.4.91",
            "1.2.840.10008.1.2.4.201",
            "1.2.840.10008.1.2.4.202",
            "1.2.840.10008.1.2.4.203",
            "1.2.840.10008.1.2.4.110",
            "1.2.840.10008.1.2.4.111",
            "1.2.840.10008.1.2.4.112",
        ])


class UnavailableDecodeDigests(unittest.TestCase):
    """F-229. A known syntax with no decoder keeps its row and has no digest.

    `verify_decode_digests` is pointed at a temporary corpus, a temporary
    digest table and a stub route table. The three refusals here are all
    reached before any file is decoded, so the DICOM tooling is stubbed in
    `sys.modules` and this module still needs only the standard library.
    """

    STUB_UNAVAILABLE = "1.2.840.10008.1.2.4.110"
    GENERAL = "1.2.840.10008.1.2.4.112"

    def run_check(self, syntax: str, route: str, recorded: bool) -> tuple[int, str]:
        with tempfile.TemporaryDirectory(prefix="ocelli-digests-") as scratch:
            base = Path(scratch)
            case = base / "data" / "syntax" / "case.dcm"
            case.parent.mkdir(parents=True)
            case.write_bytes(b"not decoded by this test\n")
            sha = corpus_check.digest(case)
            table = base / "decode-digests.tsv"
            lines = [corpus_check.DECODE_HEADER]
            if recorded:
                lines.append(f"syntax/case.dcm\t{sha}\tany\t-\t{'0' * 64}")
            table.write_text("\n".join(lines) + "\n", encoding="utf-8")
            rows = [{"path": "syntax/case.dcm", "sha256": sha,
                     "transfer_syntax": syntax}]
            routes = types.SimpleNamespace(
                READ_BACK={"case.dcm": route},
                corpus_synth=types.SimpleNamespace(
                    LOSSY_TRANSFER_SYNTAXES=frozenset(),
                    EMPTY_BOT_CASES={}))
            stubs = {name: types.ModuleType(name)
                     for name in ("imagecodecs", "numpy", "pydicom")}
            out = io.StringIO()
            with mock.patch.dict(sys.modules, stubs), \
                    mock.patch.object(corpus_check, "UNAVAILABLE_REGISTRY_SYNTAXES",
                                      (self.STUB_UNAVAILABLE,)), \
                    mock.patch.object(corpus_check, "DECODE_DIGESTS", table), \
                    mock.patch.object(corpus_check, "corpus_dir",
                                      lambda: base / "data"), \
                    mock.patch.object(corpus_check, "_route_module",
                                      lambda: routes), \
                    redirect_stdout(out):
                status = corpus_check.verify_decode_digests(rows)
            return status, out.getvalue()

    def test_an_unavailable_row_with_no_digest_passes(self) -> None:
        status, out = self.run_check(self.STUB_UNAVAILABLE, "unavailable", False)
        self.assertEqual(status, 0, out)
        self.assertIn("OK: 0 syntax decode digests match", out)

    def test_an_unavailable_row_routed_to_a_decoder_fails(self) -> None:
        status, out = self.run_check(self.STUB_UNAVAILABLE, "jpegxl", False)
        self.assertEqual(status, 1)
        self.assertIn("syntax/case.dcm must expect the unavailable refusal", out)

    def test_an_unavailable_row_with_a_decode_digest_fails(self) -> None:
        status, out = self.run_check(self.STUB_UNAVAILABLE, "unavailable", True)
        self.assertEqual(status, 1)
        self.assertIn("syntax/case.dcm is unavailable and has a decode digest", out)

    def test_an_available_row_expecting_the_refusal_fails(self) -> None:
        status, out = self.run_check(self.GENERAL, "unavailable", False)
        self.assertEqual(status, 1)
        self.assertIn("is not in UNAVAILABLE_REGISTRY_SYNTAXES", out)


MAC = "darwin-arm64"
LINUX = "linux-x86_64"
J2K_LOSSY = "1.2.840.10008.1.2.4.91"
J2K_LOSSLESS = "1.2.840.10008.1.2.4.90"
JPEGXL_LOSSY = "1.2.840.10008.1.2.4.112"
# `decoder_identity("pylibjpeg")` on the Mac, from pyproject.toml's exact pins.
J2K_IDENTITY = "imagecodecs=2026.10.10,pylibjpeg-openjpeg=2.5.0"
DIGEST_MAC = "a" * 64
DIGEST_LINUX = "b" * 64
DIGEST_OTHER = "c" * 64


class PlatformDecodeDigests(unittest.TestCase):
    """F-309. Lossy rows are selected by platform, lossless rows are not.

    The same stub arrangement as `UnavailableDecodeDigests`: a temporary
    corpus and table, a stub route table whose decode returns a digest chosen
    by the test, and the DICOM tooling stubbed in `sys.modules`, so this needs
    only the standard library. The review rule's arithmetic is proved on real
    arrays in `PlatformDigestReview` in `test_corpus_synth.py`. Here it is
    stubbed, and what is proved is that the check and the record command call
    it, and what they do with its answer.
    """

    def setUp(self) -> None:
        self.scratch = tempfile.TemporaryDirectory(prefix="ocelli-platform-")
        self.base = Path(self.scratch.name)
        (self.base / "data" / "syntax").mkdir(parents=True)
        self.table = self.base / "decode-digests.tsv"
        self.cases: dict[str, str] = {}
        self.decoded: dict[str, str] = {}
        self.empty_bot: dict[str, str] = {}
        self.key = LINUX
        self.identity = J2K_IDENTITY
        self.review: dict[str, list[str]] = {}
        self.reviewed: list[tuple[str, object, object]] = []
        self.second: dict[str, list[str]] = {}
        self.manifest_sha: dict[str, str] = {}
        self.add_file("ref.dcm")

    def tearDown(self) -> None:
        self.scratch.cleanup()

    def add_file(self, name: str) -> str:
        path = self.base / "data" / "syntax" / name
        path.write_bytes(f"stub bytes for {name}\n".encode("ascii"))
        return corpus_check.digest(path)

    def add_case(self, name: str, syntax: str, decoded: str) -> None:
        self.add_file(name)
        self.cases[name] = syntax
        self.decoded[name] = decoded

    def sha(self, name: str) -> str:
        return corpus_check.digest(self.base / "data" / "syntax" / name)

    def line(self, name: str, platform: str, decoder: str, decode: str) -> str:
        return "\t".join([f"syntax/{name}", self.sha(name), platform, decoder,
                          decode])

    def write_table(self, lines: list[str],
                    header: str | None = None) -> None:
        head = corpus_check.DECODE_HEADER if header is None else header
        self.table.write_text("\n".join([head, *lines]) + "\n",
                              encoding="utf-8")

    def invoke(self, record: bool = False) -> tuple[int, str]:
        rows = [{"path": f"syntax/{name}",
                 "sha256": self.manifest_sha.get(name, self.sha(name)),
                 "transfer_syntax": syntax}
                for name, syntax in self.cases.items()]
        rows.append({"path": "syntax/ref.dcm",
                     "sha256": self.manifest_sha.get("ref.dcm",
                                                     self.sha("ref.dcm")),
                     "transfer_syntax": "1.2.840.10008.1.2.1"})
        routes = types.SimpleNamespace(
            READ_BACK={name: "pylibjpeg" for name in self.cases},
            read_back=lambda dataset, name: ("decoded", name),
            decode_array_sha256=lambda array: self.decoded[array[1]],
            corpus_synth=types.SimpleNamespace(
                LOSSY_TRANSFER_SYNTAXES=frozenset({J2K_LOSSY, JPEGXL_LOSSY}),
                SYNTAX_REFERENCE={name: "ref.dcm" for name in self.cases},
                EMPTY_BOT_CASES=self.empty_bot,
                MULTIFRAME_EMPTY_BOT=frozenset()))
        stubs = {name: types.ModuleType(name)
                 for name in ("imagecodecs", "numpy", "pydicom")}
        stubs["pydicom"].dcmread = lambda path: types.SimpleNamespace(
            pixel_array=("reference", Path(path).name))

        def review(name: str, decoded: object, reference: object) -> list[str]:
            self.reviewed.append((name, decoded, reference))
            return self.review.get(name, [])

        def second(name: str, kind: str, dataset: object,
                   decoded: object) -> tuple[list[str], str]:
            return self.second.get(name, []), f"{kind} stub"

        out = io.StringIO()
        with mock.patch.dict(sys.modules, stubs), \
                mock.patch.object(corpus_check, "DECODE_DIGESTS", self.table), \
                mock.patch.object(corpus_check, "corpus_dir",
                                  lambda: self.base / "data"), \
                mock.patch.object(corpus_check, "_route_module",
                                  lambda: routes), \
                mock.patch.object(corpus_check, "platform_key",
                                  lambda: self.key), \
                mock.patch.object(corpus_check, "decoder_identity",
                                  lambda route: self.identity), \
                mock.patch.object(corpus_check, "review_lossy", review), \
                mock.patch.object(corpus_check, "lossy_error",
                                  lambda decoded, reference: (1, 0.5)), \
                mock.patch.object(corpus_check, "second_decoder_review",
                                  second), \
                redirect_stdout(out):
            if record:
                status = corpus_check.record_platform_digests(rows)
            else:
                status = corpus_check.verify_decode_digests(rows)
        return status, out.getvalue()

    def lossy_case_with_both_platforms(self) -> None:
        self.add_case("case.dcm", J2K_LOSSY, DIGEST_LINUX)
        self.write_table([
            self.line("case.dcm", MAC, J2K_IDENTITY, DIGEST_MAC),
            self.line("case.dcm", LINUX, J2K_IDENTITY, DIGEST_LINUX),
        ])

    # The tracked table ------------------------------------------------------

    def test_the_migration_keeps_every_mac_digest_byte_identical(self) -> None:
        """AC1. The table before F-309 was git blob 65b7459c at 58c9722f, a
        three-column file whose SHA-256 is typed in here. Projecting the
        migrated table's `any` and `darwin-arm64` rows back onto those three
        columns, in file order, must rebuild it byte for byte, so no Mac
        digest was rewritten, reordered, dropped or re-recorded."""
        lines = corpus_check.DECODE_DIGESTS.read_text(
            encoding="utf-8").splitlines()
        self.assertEqual(
            lines[0], "path\tfile_sha256\tplatform\tdecoder\tdecode_sha256")
        old = ["path\tfile_sha256\tdecode_sha256"]
        for line in lines[1:]:
            path, file_sha, platform, _decoder, decode_sha = line.split("\t")
            if platform in ("any", MAC):
                old.append("\t".join([path, file_sha, decode_sha]))
        rebuilt = ("\n".join(old) + "\n").encode("utf-8")
        self.assertEqual(
            hashlib.sha256(rebuilt).hexdigest(),
            "f67dbd2e78ea78a4e4c60f12e91dcb43291be0d55b6ca7e55b10f8071662687c")

    # The check --------------------------------------------------------------

    def test_a_lossy_row_selects_this_platforms_row(self) -> None:
        self.lossy_case_with_both_platforms()
        status, out = self.invoke()
        self.assertEqual(status, 0, out)
        self.assertIn("OK: 1 syntax decode digests match on linux-x86_64", out)

    def test_the_same_table_selects_the_mac_row_on_the_mac(self) -> None:
        self.lossy_case_with_both_platforms()
        self.decoded["case.dcm"] = DIGEST_MAC
        self.key = MAC
        status, out = self.invoke()
        self.assertEqual(status, 0, out)
        self.assertIn("match on darwin-arm64", out)

    def test_a_lossy_row_without_this_platform_fails_and_names_it(self) -> None:
        """AC3. The Mac row's digest is what this decode produces, so a
        lookup falling back to another platform would pass."""
        self.add_case("case.dcm", J2K_LOSSY, DIGEST_MAC)
        self.write_table([self.line("case.dcm", MAC, J2K_IDENTITY, DIGEST_MAC)])
        status, out = self.invoke()
        self.assertEqual(status, 1, out)
        self.assertIn(
            "syntax/case.dcm has no decode digest for platform linux-x86_64",
            out)
        self.assertIn("platforms recorded: darwin-arm64", out)

    def test_a_lossless_row_passes_on_its_any_row(self) -> None:
        self.add_case("exact.dcm", J2K_LOSSLESS, DIGEST_OTHER)
        self.write_table([self.line("exact.dcm", "any", "-", DIGEST_OTHER)])
        status, out = self.invoke()
        self.assertEqual(status, 0, out)
        self.assertEqual(self.reviewed, [])

    def test_a_lossless_row_with_a_platform_row_fails(self) -> None:
        """AC4. A lossless decode is exact on every host, so a platform row
        beside it could only hide a lossless regression on that host."""
        self.add_case("exact.dcm", J2K_LOSSLESS, DIGEST_OTHER)
        self.write_table([
            self.line("exact.dcm", "any", "-", DIGEST_OTHER),
            self.line("exact.dcm", LINUX, J2K_IDENTITY, DIGEST_OTHER),
        ])
        status, out = self.invoke()
        self.assertEqual(status, 1, out)
        self.assertIn("syntax/exact.dcm is lossless and has a decode digest "
                      "for platform linux-x86_64", out)

    def test_a_lossless_row_with_only_a_platform_row_fails(self) -> None:
        self.add_case("exact.dcm", J2K_LOSSLESS, DIGEST_OTHER)
        self.write_table([
            self.line("exact.dcm", LINUX, J2K_IDENTITY, DIGEST_OTHER)])
        status, out = self.invoke()
        self.assertEqual(status, 1, out)
        self.assertIn("is lossless and has a decode digest for platform", out)

    def test_a_lossless_row_naming_a_decoder_fails(self) -> None:
        self.add_case("exact.dcm", J2K_LOSSLESS, DIGEST_OTHER)
        self.write_table([
            self.line("exact.dcm", "any", J2K_IDENTITY, DIGEST_OTHER)])
        status, out = self.invoke()
        self.assertEqual(status, 1, out)
        self.assertIn("syntax/exact.dcm is lossless and its decoder field is",
                      out)

    def test_a_lossy_row_marked_any_fails(self) -> None:
        """AC5. The `any` row's digest is what this decode produces, and a
        Linux row is present and matches too, so only the refusal of the
        wildcard itself can turn this red."""
        self.add_case("case.dcm", J2K_LOSSY, DIGEST_LINUX)
        self.write_table([
            self.line("case.dcm", "any", J2K_IDENTITY, DIGEST_LINUX),
            self.line("case.dcm", LINUX, J2K_IDENTITY, DIGEST_LINUX),
        ])
        status, out = self.invoke()
        self.assertEqual(status, 1, out)
        self.assertIn("syntax/case.dcm is lossy and has a platform any row",
                      out)

    def test_a_decoder_identity_change_fails(self) -> None:
        """AC6. Both the imagecodecs pin and the route's own package count."""
        for running in ("imagecodecs=2026.10.11,pylibjpeg-openjpeg=2.5.0",
                        "imagecodecs=2026.10.10,pylibjpeg-openjpeg=2.5.1"):
            with self.subTest(running=running):
                self.lossy_case_with_both_platforms()
                self.identity = running
                status, out = self.invoke()
                self.assertEqual(status, 1, out)
                self.assertIn(f"recorded with decoder {J2K_IDENTITY}", out)
                self.assertIn(f"this host runs {running}", out)

    def test_duplicate_platform_rows_fail(self) -> None:
        """AC7. Keyed on (path, platform). Keying on the path alone would
        refuse every second platform, which the two-platform pass above
        rejects."""
        self.add_case("case.dcm", J2K_LOSSY, DIGEST_LINUX)
        self.write_table([
            self.line("case.dcm", LINUX, J2K_IDENTITY, DIGEST_LINUX),
            self.line("case.dcm", LINUX, J2K_IDENTITY, DIGEST_LINUX),
        ])
        status, out = self.invoke()
        self.assertEqual(status, 1, out)
        self.assertIn("decode digest line 3: duplicate syntax/case.dcm for "
                      "platform linux-x86_64", out)

    def test_a_malformed_platform_fails(self) -> None:
        for platform in ("", "linux", "Linux x86_64", "linux-x86_64-extra"):
            with self.subTest(platform=platform):
                self.add_case("case.dcm", J2K_LOSSY, DIGEST_LINUX)
                self.write_table([
                    self.line("case.dcm", platform, J2K_IDENTITY,
                              DIGEST_LINUX),
                    self.line("case.dcm", LINUX, J2K_IDENTITY, DIGEST_LINUX),
                ])
                status, out = self.invoke()
                self.assertEqual(status, 1, out)
                self.assertIn("decode digest line 2: malformed platform", out)

    def test_five_fields_are_required(self) -> None:
        self.add_case("case.dcm", J2K_LOSSY, DIGEST_LINUX)
        self.write_table([
            f"syntax/case.dcm\t{self.sha('case.dcm')}\t{DIGEST_LINUX}"])
        status, out = self.invoke()
        self.assertEqual(status, 1, out)
        self.assertIn("decode digest line 2 has 3 fields, expected 5", out)

    def test_the_three_column_header_is_refused(self) -> None:
        self.add_case("case.dcm", J2K_LOSSY, DIGEST_LINUX)
        self.write_table([], header="path\tfile_sha256\tdecode_sha256")
        status, out = self.invoke()
        self.assertEqual(status, 1, out)
        self.assertIn("decode digest header must be: path\tfile_sha256\t"
                      "platform\tdecoder\tdecode_sha256", out)

    def test_a_matching_digest_that_fails_review_fails(self) -> None:
        """AC9. A hand-typed row whose digest matches still has to pass the
        review, so review is not something only the record command does."""
        self.lossy_case_with_both_platforms()
        self.review["case.dcm"] = ["syntax/case.dcm worst error 3 exceeds 2"]
        status, out = self.invoke()
        self.assertEqual(status, 1, out)
        self.assertIn("syntax/case.dcm worst error 3 exceeds 2", out)
        self.assertEqual(self.reviewed, [
            ("case.dcm", ("decoded", "case.dcm"), ("reference", "ref.dcm"))])

    # The record command -----------------------------------------------------

    def test_record_appends_a_reviewed_row_for_this_platform(self) -> None:
        self.add_case("case.dcm", J2K_LOSSY, DIGEST_LINUX)
        self.write_table([self.line("case.dcm", MAC, J2K_IDENTITY, DIGEST_MAC)])
        before = self.table.read_bytes()
        status, out = self.invoke(record=True)
        self.assertEqual(status, 0, out)
        self.assertIn("1 rows recorded for linux-x86_64", out)
        after = self.table.read_bytes()
        self.assertTrue(after.startswith(before))
        self.assertEqual(
            after[len(before):].decode("utf-8"),
            self.line("case.dcm", LINUX, J2K_IDENTITY, DIGEST_LINUX) + "\n")
        status, out = self.invoke()
        self.assertEqual(status, 0, out)

    def test_record_skips_lossless_rows(self) -> None:
        """AC4, the record half."""
        self.add_case("case.dcm", J2K_LOSSY, DIGEST_LINUX)
        self.add_case("exact.dcm", J2K_LOSSLESS, DIGEST_OTHER)
        self.write_table([
            self.line("case.dcm", MAC, J2K_IDENTITY, DIGEST_MAC),
            self.line("exact.dcm", "any", "-", DIGEST_OTHER),
        ])
        status, out = self.invoke(record=True)
        self.assertEqual(status, 0, out)
        text = self.table.read_text(encoding="utf-8")
        self.assertNotIn(f"syntax/exact.dcm\t{self.sha('exact.dcm')}\t{LINUX}",
                         text)
        self.assertIn(f"syntax/case.dcm\t{self.sha('case.dcm')}\t{LINUX}", text)

    def assert_record_writes_nothing(self, needle: str) -> None:
        before = self.table.read_bytes()
        status, out = self.invoke(record=True)
        self.assertEqual(status, 1, out)
        self.assertIn(needle, out)
        self.assertIn("nothing was written", out)
        self.assertEqual(self.table.read_bytes(), before)

    def test_record_writes_nothing_when_review_fails(self) -> None:
        """AC10. The second case passes its review, so a partial append of
        the good row would show up as changed bytes."""
        self.add_case("bad.dcm", J2K_LOSSY, DIGEST_LINUX)
        self.add_case("good.dcm", J2K_LOSSY, DIGEST_OTHER)
        self.write_table([
            self.line("bad.dcm", MAC, J2K_IDENTITY, DIGEST_MAC),
            self.line("good.dcm", MAC, J2K_IDENTITY, DIGEST_MAC),
        ])
        self.review["bad.dcm"] = ["syntax/bad.dcm worst error 3 exceeds 2"]
        self.assert_record_writes_nothing(
            "syntax/bad.dcm worst error 3 exceeds 2")

    def test_record_writes_nothing_when_twins_disagree(self) -> None:
        self.add_case("case.dcm", J2K_LOSSY, DIGEST_LINUX)
        self.add_case("case_empty_bot.dcm", J2K_LOSSY, DIGEST_OTHER)
        self.empty_bot["case_empty_bot.dcm"] = "case.dcm"
        self.write_table([
            self.line("case.dcm", MAC, J2K_IDENTITY, DIGEST_MAC),
            self.line("case_empty_bot.dcm", MAC, J2K_IDENTITY, DIGEST_MAC),
        ])
        self.assert_record_writes_nothing(
            "syntax/case_empty_bot.dcm decodes to a different digest from "
            "its source syntax/case.dcm")

    def test_record_writes_nothing_when_second_decoder_disagrees(self) -> None:
        self.add_case("case.dcm", J2K_LOSSY, DIGEST_LINUX)
        self.write_table([self.line("case.dcm", MAC, J2K_IDENTITY, DIGEST_MAC)])
        self.second["case.dcm"] = ["syntax/case.dcm jpeg2k disagrees by 1"]
        self.assert_record_writes_nothing(
            "syntax/case.dcm jpeg2k disagrees by 1")

    def test_record_asks_no_second_decoder_of_jpeg_xl(self) -> None:
        """The operator's 2026-12-08 answer 2. JPEG XL rows are reviewed by
        the reference bound and twin agreement only."""
        self.add_case("xl.dcm", JPEGXL_LOSSY, DIGEST_LINUX)
        self.write_table([self.line("xl.dcm", MAC, J2K_IDENTITY, DIGEST_MAC)])
        self.second["xl.dcm"] = ["a second decoder was asked of JPEG XL"]
        status, out = self.invoke(record=True)
        self.assertEqual(status, 0, out)

    def test_a_reference_unlike_its_manifest_row_is_not_reviewed(self) -> None:
        """Review pass 1, D2. An unverified reference cannot review, so the
        row is a failure rather than counted as checked."""
        self.lossy_case_with_both_platforms()
        self.manifest_sha["ref.dcm"] = "0" * 64
        status, out = self.invoke()
        self.assertEqual(status, 1, out)
        self.assertIn("syntax/case.dcm reference syntax/ref.dcm is absent or "
                      "does not match the manifest", out)
        self.assertEqual(self.reviewed, [])

    def test_record_refuses_a_reference_unlike_its_manifest_row(self) -> None:
        self.add_case("case.dcm", J2K_LOSSY, DIGEST_LINUX)
        self.write_table([self.line("case.dcm", MAC, J2K_IDENTITY, DIGEST_MAC)])
        self.manifest_sha["ref.dcm"] = "0" * 64
        self.assert_record_writes_nothing(
            "syntax/case.dcm reference syntax/ref.dcm is absent or does not "
            "match the manifest")

    def test_record_refuses_a_case_unlike_its_manifest_row(self) -> None:
        self.add_case("case.dcm", J2K_LOSSY, DIGEST_LINUX)
        self.write_table([self.line("case.dcm", MAC, J2K_IDENTITY, DIGEST_MAC)])
        self.manifest_sha["case.dcm"] = "0" * 64
        self.assert_record_writes_nothing(
            "syntax/case.dcm is absent or does not match the manifest")

    def test_record_refuses_a_lossy_row_marked_any(self) -> None:
        self.add_case("case.dcm", J2K_LOSSY, DIGEST_LINUX)
        self.write_table([
            self.line("case.dcm", "any", J2K_IDENTITY, DIGEST_LINUX)])
        self.assert_record_writes_nothing(
            "syntax/case.dcm is lossy and has a platform any row")

    def test_record_refuses_an_invalid_host_key(self) -> None:
        self.add_case("case.dcm", J2K_LOSSY, DIGEST_LINUX)
        self.write_table([self.line("case.dcm", MAC, J2K_IDENTITY, DIGEST_MAC)])
        self.key = "Linux X86"
        self.assert_record_writes_nothing(
            "this host's platform key 'Linux X86' is not a valid platform "
            "field")

    def test_record_leaves_no_temporary_file(self) -> None:
        self.add_case("case.dcm", J2K_LOSSY, DIGEST_LINUX)
        self.write_table([self.line("case.dcm", MAC, J2K_IDENTITY, DIGEST_MAC)])
        status, out = self.invoke(record=True)
        self.assertEqual(status, 0, out)
        self.assertEqual(sorted(p.name for p in self.base.iterdir()),
                         ["data", "decode-digests.tsv"])

    def test_a_failed_replace_leaves_the_table_and_no_temporary_file(self) -> None:
        self.add_case("case.dcm", J2K_LOSSY, DIGEST_LINUX)
        self.write_table([self.line("case.dcm", MAC, J2K_IDENTITY, DIGEST_MAC)])
        before = self.table.read_bytes()

        def refuse(source: object, target: object) -> None:
            raise OSError("stub replace failure")

        with mock.patch.object(corpus_check.os, "replace", refuse), \
                self.assertRaises(OSError):
            self.invoke(record=True)
        self.assertEqual(self.table.read_bytes(), before)
        self.assertEqual(sorted(p.name for p in self.base.iterdir()),
                         ["data", "decode-digests.tsv"])

    def test_record_is_idempotent(self) -> None:
        """AC11."""
        self.add_case("case.dcm", J2K_LOSSY, DIGEST_LINUX)
        self.write_table([self.line("case.dcm", MAC, J2K_IDENTITY, DIGEST_MAC)])
        status, out = self.invoke(record=True)
        self.assertEqual(status, 0, out)
        once = self.table.read_bytes()
        status, out = self.invoke(record=True)
        self.assertEqual(status, 0, out)
        self.assertIn("0 rows recorded for linux-x86_64", out)
        self.assertEqual(self.table.read_bytes(), once)

    def test_record_never_rewrites_an_existing_row(self) -> None:
        """AC11. A changed digest and a changed identity each refuse."""
        for digest_now, identity_now in (
                (DIGEST_OTHER, J2K_IDENTITY),
                (DIGEST_LINUX,
                 "imagecodecs=2026.10.11,pylibjpeg-openjpeg=2.5.0")):
            with self.subTest(digest=digest_now, identity=identity_now):
                self.lossy_case_with_both_platforms()
                self.decoded["case.dcm"] = digest_now
                self.identity = identity_now
                self.assert_record_writes_nothing(
                    "syntax/case.dcm already has a linux-x86_64 row")


class DecoderReexec(unittest.TestCase):
    """The decode-digest modes re-execute under the decoder interpreter.

    A virtual environment's `bin/python` is a symlink to its base
    interpreter, so on a host whose bare `python3` IS that base the two
    resolve to one file. Comparing resolved paths then mistook the venv for
    the running interpreter and refused before any digest was compared,
    which is what `bin/ocelli.sh gate corpus` did on the S52 Linux host.
    """

    def reexec(self, interpreter: Path, running: str,
               marked: bool = False) -> tuple[int, list[str], str]:
        calls: list[str] = []
        out = io.StringIO()
        resolve = lambda: (interpreter, "stub")  # noqa: E731
        environment = {k: v for k, v in os.environ.items()
                       if k != corpus_check.REEXEC_MARKER}
        if marked:
            environment[corpus_check.REEXEC_MARKER] = "1"
        with mock.patch.dict(sys.modules, {"corpus_tests": types.SimpleNamespace(
                    resolve=resolve)}), \
                mock.patch.dict(os.environ, environment, clear=True), \
                mock.patch.object(corpus_check.sys, "executable", running), \
                mock.patch.object(corpus_check.os, "execv",
                                  lambda path, argv: calls.append(path)), \
                redirect_stdout(out):
            status = corpus_check._reexec_for_decoders()
        return status, calls, out.getvalue()

    def test_a_venv_symlinked_to_this_interpreter_is_still_entered(self) -> None:
        with tempfile.TemporaryDirectory(prefix="ocelli-venv-") as tmp:
            venv_python = Path(tmp) / "bin" / "python"
            venv_python.parent.mkdir()
            venv_python.symlink_to(sys.executable)
            _status, calls, out = self.reexec(venv_python, sys.executable)
        self.assertEqual(calls, [str(venv_python)], out)

    def test_a_dotted_spelling_of_this_interpreter_is_not_entered(self) -> None:
        """Review pass 1, D1. CPython drops `..` from `sys.executable` in the
        child, so an unnormalised comparison never matched and the child
        exec'd itself again without end."""
        with tempfile.TemporaryDirectory(prefix="ocelli-venv-") as tmp:
            (Path(tmp) / "bin").mkdir()
            dotted = Path(tmp) / "bin" / ".." / "bin" / "python"
            plain = str(Path(tmp) / "bin" / "python")
            status, calls, out = self.reexec(dotted, plain)
        self.assertEqual((status, calls), (1, []), out)
        self.assertIn("the resolved interpreter cannot import", out)

    def test_a_second_hop_is_refused(self) -> None:
        """Whatever the spellings, a process that was already re-executed
        does not exec again."""
        with tempfile.TemporaryDirectory(prefix="ocelli-venv-") as tmp:
            other = Path(tmp) / "elsewhere" / "python"
            status, calls, out = self.reexec(other, sys.executable,
                                             marked=True)
        self.assertEqual((status, calls), (1, []), out)
        self.assertIn("already re-executed once", out)

    def test_the_same_interpreter_is_not_entered_twice(self) -> None:
        status, calls, out = self.reexec(Path(sys.executable), sys.executable)
        self.assertEqual((status, calls), (1, []))
        self.assertIn("the resolved interpreter cannot import", out)


class PopulationSeed(unittest.TestCase):

    def run_seed(self, content: bytes, expected: str) -> tuple[int, bool]:
        with tempfile.TemporaryDirectory(prefix="ocelli-populate-") as tmp:
            root = Path(tmp)
            seed = root / "seed"
            data = root / "data"
            manifest = root / "manifest.tsv"
            source = seed / "real" / "case.dcm"
            source.parent.mkdir(parents=True)
            source.write_bytes(content)
            manifest.write_text(
                f"path\tsha256\nreal/case.dcm\t{expected}\n",
                encoding="utf-8",
            )

            old_data = populate_corpus.DATA
            old_manifest = populate_corpus.MANIFEST
            populate_corpus.DATA = data
            populate_corpus.MANIFEST = manifest
            try:
                captured = io.StringIO()
                with redirect_stdout(captured):
                    status = populate_corpus.copy_seed(seed)
                copied = (data / "real" / "case.dcm").is_file()
            finally:
                populate_corpus.DATA = old_data
                populate_corpus.MANIFEST = old_manifest
        return status, copied

    def test_a_matching_seed_case_is_copied(self) -> None:
        content = b"synthetic test bytes"
        expected = populate_corpus.hashlib.sha256(content).hexdigest()
        self.assertEqual(self.run_seed(content, expected), (0, True))

    def test_a_mismatched_seed_case_is_refused(self) -> None:
        self.assertEqual(self.run_seed(b"different", "0" * 64), (1, False))


if __name__ == "__main__":
    unittest.main()
