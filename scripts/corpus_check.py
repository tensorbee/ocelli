#!/usr/bin/env python3
"""Verify the golden corpus against corpus/manifest.tsv.

The corpus is not in git (see `corpus/README.md`). The manifest is, and it is
what makes a local corpus either the corpus the tolerance policy was written
against or provably not it.

    HLD section 25.1: "Write it down once and hold it. Tuning tolerance per
    failure is how a suite stops meaning anything."

A silently different corpus does the same damage from the other direction: the
tolerance holds and the thing it is measured against moved.

Every row carries a licence and a licence URL, because a DICOM corpus assembled
from public collections carries per-collection terms and a citation
requirement, and the answer to "may we redistribute this" should not require
archaeology.

Usage:
  uv run scripts/corpus_check.py                      # verify presence + digests
  uv run scripts/corpus_check.py --manifest-only      # shape only, no data needed
  uv run scripts/corpus_check.py --coverage           # what the corpus is MISSING
  uv run scripts/corpus_check.py --fetch              # download rows carrying a url
  uv run scripts/corpus_check.py --decode-digests     # decode digests for this host
  uv run scripts/corpus_check.py --record-platform-digests  # append reviewed lossy rows
  uv run scripts/corpus_check.py --add FILE --modality CT --category stack-window
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import os
import platform
import re
import sys
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "corpus" / "manifest.tsv"
COLUMNS = ["path", "modality", "transfer_syntax", "category", "source",
           "licence", "licence_url", "sha256", "url"]
HEADER = "\t".join(COLUMNS)

# Every transfer syntax the codec registry will claim. The UIDs and their names
# are PS3.5 Annex A, which is the authority for them. HLD section 21
# (docs/hld/18-codec-registry.md) specifies the registry that claims them and
# names the two open Appendix A gates, A1 for HTJ2K and A2 for JPEG-LS, but it
# carries no list of syntaxes, so this list is not a transcription of it.
#
# Nineteen of them. Condition 4 of F-009 required sixteen rows at minimum.
# F-229 added the three JPEG XL UIDs from PS3.5 A.4.12. Neither open gate has
# anything to be answered against until its syntaxes have cases.
REGISTRY_TRANSFER_SYNTAXES = (
    "1.2.840.10008.1.2",          # Implicit VR Little Endian
    "1.2.840.10008.1.2.1",        # Explicit VR Little Endian
    "1.2.840.10008.1.2.1.99",     # Deflated Explicit VR Little Endian
    "1.2.840.10008.1.2.2",        # Explicit VR Big Endian, retired
    "1.2.840.10008.1.2.5",        # RLE Lossless
    "1.2.840.10008.1.2.4.50",     # JPEG Baseline, process 1
    "1.2.840.10008.1.2.4.51",     # JPEG Extended, process 2 and 4
    "1.2.840.10008.1.2.4.57",     # JPEG Lossless, process 14
    "1.2.840.10008.1.2.4.70",     # JPEG Lossless, process 14 SV1
    "1.2.840.10008.1.2.4.80",     # JPEG-LS Lossless
    "1.2.840.10008.1.2.4.81",     # JPEG-LS Near-Lossless
    "1.2.840.10008.1.2.4.90",     # JPEG 2000 Lossless Only
    "1.2.840.10008.1.2.4.91",     # JPEG 2000
    "1.2.840.10008.1.2.4.201",    # HTJ2K Lossless Only
    "1.2.840.10008.1.2.4.202",    # HTJ2K Lossless Only, RPCL
    "1.2.840.10008.1.2.4.203",    # HTJ2K
    "1.2.840.10008.1.2.4.110",    # JPEG XL Lossless
    "1.2.840.10008.1.2.4.111",    # JPEG XL JPEG Recompression
    "1.2.840.10008.1.2.4.112",    # JPEG XL
)

# Stream capability is distinct from the nineteen image syntax requirement.
VIDEO_TRANSFER_SYNTAXES = tuple("1.2.840.10008.1.2.4." + suffix for suffix in
    ("100", "100.1", "101", "101.1", "102", "102.1", "103", "103.1", "104", "104.1", "105", "105.1", "106", "106.1", "107", "108"))

# Known syntaxes with no frame decoder still require a corpus row.
# F-229 recorded JPEG XL JPEG Recompression here before F-259 qualification.
UNAVAILABLE_REGISTRY_SYNTAXES: tuple[str, ...] = ()
UNAVAILABLE_REFUSAL = "known DICOM transfer syntax has no registered decoder"

# Plan item 5. PS3.3 C.7.6.3.1.3 declares Planar Configuration only when
# Samples per Pixel is greater than 1, so the 8-bit monochrome MPEG-2 wrapper
# carries no such element. PS3.5 8.2.5 and 8.2.6 accept that wrapper under
# all four MPEG-2 video syntaxes, non-fragmentable and fragmentable. The
# list is canonical in video_synth, whose case_photometric enforces the same
# rule, and is imported at the use site below.

# The `category` column is a comma-separated token list. Two facts are read out
# of it, and both are properties the manifest can be asked about with no corpus
# present, which is what makes them survivable under deviation D-04.
LAYER_TOKENS = ("synthetic", "real")

# HLD section 25.1 sets one tolerance for monochrome 16-bit and a different one
# for colour and ultrasound. An untested class has an untested tolerance, so
# the corpus is not done until both are present.
MONOCHROME_16_BIT = "mono16"
# The 8-bit monochrome video wrapper of plan item 5. A MONOCHROME2 instance
# under an MPEG-2 stream syntax is not colour, so it needs its own class token
# to stay countable in the tolerance-class audit below.
MONOCHROME_8_BIT = "mono8"
COLOUR_OR_ULTRASOUND = ("colour", "us")
CLASS_TOKENS = (MONOCHROME_16_BIT, MONOCHROME_8_BIT) + COLOUR_OR_ULTRASOUND

# Documentary tokens that a later edit to the SAME row can falsify. Unlike
# `burned-in-unchecked`, which only story E22.3 can settle, `chroma-untested`
# is settled the moment someone adds a `colour` token beside it, and a stale
# one would read as a live gap forever.
CONTRADICTORY_TOKENS = (("colour", "chroma-untested"),)

MONOCHROME_PHOTOMETRIC = {"MONOCHROME1", "MONOCHROME2"}
COLOUR_PHOTOMETRIC = {
    "PALETTE COLOR", "RGB", "YBR_FULL", "YBR_FULL_422",
    "YBR_PARTIAL_422", "YBR_ICT", "YBR_RCT", "XYB",
}


def corpus_dir() -> Path:
    return ROOT / "corpus" / "data"


def load() -> list[dict[str, str]]:
    if not MANIFEST.exists():
        sys.exit(f"missing {MANIFEST.relative_to(ROOT)}")
    lines = MANIFEST.read_text(encoding="utf-8").splitlines()
    if not lines or lines[0] != HEADER:
        sys.exit(f"manifest header must be: {HEADER}")

    rows, seen = [], set()
    for number, line in enumerate(lines[1:], start=2):
        if not line.strip():
            continue
        fields = line.split("\t")
        if len(fields) != len(COLUMNS):
            sys.exit(f"manifest line {number} has {len(fields)} fields, "
                     f"expected {len(COLUMNS)}")
        row = dict(zip(COLUMNS, fields))
        if Path(row["path"]).is_absolute() or ".." in Path(row["path"]).parts:
            sys.exit(f"manifest line {number}: path must be relative and "
                     f"must not escape the corpus directory")
        if row["path"] in seen:
            sys.exit(f"manifest line {number}: duplicate path {row['path']}")
        seen.add(row["path"])
        if len(row["sha256"]) != 64 or not all(
                c in "0123456789abcdef" for c in row["sha256"]):
            sys.exit(f"manifest line {number}: sha256 is not a 64-char "
                     f"lowercase hex digest")
        for required in ("modality", "category", "source", "licence",
                         "licence_url"):
            if not row[required].strip():
                sys.exit(f"manifest line {number}: {required} is empty. "
                         f"A case whose licence is unrecorded cannot be "
                         f"redistributed or cited, so it is not a fixture.")
        rows.append(row)
    return rows


DECODE_DIGESTS = ROOT / "corpus" / "decode-digests.tsv"
DECODE_HEADER = "path\tfile_sha256\tplatform\tdecoder\tdecode_sha256"

# F-309. A lossless decode is exact, so one row with platform `any` and decoder
# `-` holds on every host. A lossy decode runs floating-point wavelet or DCT
# arithmetic inside a compiled codec, and arm64 and x86_64 builds of the same
# wheel round differently, so each lossy path carries one reviewed row per
# platform key and never an `any` row.
ANY_PLATFORM = "any"
NO_DECODER = "-"
# `sys.platform` then `platform.machine()`, for example darwin-arm64 or
# linux-x86_64. Python's version is not in the key, because the arithmetic is
# in the compiled codec and the wheel pins below select it.
PLATFORM_FIELD = re.compile(r"^[a-z0-9]+-[a-z0-9_]+$")

# The packages whose versions are recorded beside a lossy digest. imagecodecs
# always, as the operator's 2026-12-08 ruling requires, plus the route's own
# decoder package where it is not imagecodecs. A wheel version on one platform
# key is one wheel, whose hash uv.lock pins, so the bundled library versions
# are not separate fields.
ROUTE_PACKAGES = {
    "pylibjpeg": ("pylibjpeg-openjpeg",),
    "pyjpegls": ("pyjpegls",),
}

# The review a lossy row must pass before it is recorded and on every check,
# keyed by source case name. Each value is the worst-pixel absolute error the
# Mac measured, with no margin, by the operator's 2026-12-08 answer 1. The
# sources are typed into `PlatformDigestReview` in
# scripts/tests/test_corpus_synth.py. A host over a bound is refused and
# escalated, and the bound is never raised to pass.
LOSSY_REVIEW_MAX_ABS = {
    "j2k_lossy.dcm": 2,
    "htj2k_lossy.dcm": 41,
    "jpegxl_lossy.dcm": 18,
    "jpegxl_xyb_rgb8.dcm": 21,
    "j2k_lossy_ybr_ict.dcm": 2,
    "htj2k_lossy_ybr_ict.dcm": 1,
    "jpeg_baseline_rgb8.dcm": 4,
    "jpeg_extended_12.dcm": 2,
    "jpegls_near_lossless.dcm": 3,
    "jpegls_banded_near_lossless.dcm": 0,
}

# The record command's second opinion, against the route's own decode. Both
# values are the S52 Linux host's measured disagreement. OpenJPEG through
# imagecodecs shares the route's lineage, so it catches a wrapper, dtype or
# byte-order fault. OpenJPH is an independent implementation. JPEG XL has no
# second decoder, by the operator's 2026-12-08 answer 2.
SECOND_DECODER_MAX_ABS = {"jpeg2k": 0, "htj2k": 1}
SECOND_DECODER_BY_SYNTAX = {
    "1.2.840.10008.1.2.4.91": "jpeg2k",
    "1.2.840.10008.1.2.4.203": "htj2k",
}


def digest(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def tokens(row: dict[str, str]) -> set[str]:
    return {part.strip() for part in row["category"].split(",") if part.strip()}


def metadata_problems(rows: list[dict[str, str]], base: Path) -> list[str]:
    """Compare coverage-driving labels with non-patient DICOM attributes."""
    import pydicom
    from pydicom.errors import InvalidDicomError

    problems: list[str] = []
    tags = ["Modality", "SamplesPerPixel", "PhotometricInterpretation",
            "BitsAllocated", "BitsStored", "HighBit", "PixelRepresentation", "PlanarConfiguration"]
    for row in rows:
        relative = row["path"]
        path = base / relative
        if not path.is_file():
            problems.append(f"{relative}: file is absent for metadata audit")
            continue
        try:
            ds = pydicom.dcmread(path, stop_before_pixels=True,
                                 specific_tags=tags)
            modality = str(ds.get("Modality", "")).strip()
            syntax = str(ds.file_meta.get("TransferSyntaxUID", "")).strip()
            samples = int(ds.get("SamplesPerPixel", 0))
            photometric = str(ds.get("PhotometricInterpretation", "")).strip()
            bits_allocated = int(ds.get("BitsAllocated", 0))
        except (InvalidDicomError, OSError, TypeError, ValueError) as error:
            problems.append(f"{relative}: metadata cannot be read, "
                            f"{type(error).__name__}")
            continue

        if modality != row["modality"].strip():
            problems.append(
                f"{relative}: manifest modality does not match the file")
        if syntax != row["transfer_syntax"].strip():
            problems.append(
                f"{relative}: manifest transfer syntax does not match the file")

        claimed = tokens(row)
        if MONOCHROME_16_BIT in claimed and not (
                samples == 1 and bits_allocated == 16 and
                photometric in MONOCHROME_PHOTOMETRIC):
            problems.append(
                f"{relative}: mono16 category does not match the pixel module")
        if MONOCHROME_8_BIT in claimed and not (
                samples == 1 and bits_allocated == 8 and
                photometric in MONOCHROME_PHOTOMETRIC):
            problems.append(
                f"{relative}: mono8 category does not match the pixel module")

        stream = syntax in VIDEO_TRANSFER_SYNTAXES
        if stream:
            expected_depth = 10 if syntax.endswith(".108") else 8
            expected = (3, "YBR_PARTIAL_420", 16 if expected_depth == 10 else 8, expected_depth, expected_depth - 1, 0, 0)
            if samples == 1 and photometric == "MONOCHROME2":
                from video_synth import MONO_VIDEO_MPEG2_SYNTAXES
                if syntax not in MONO_VIDEO_MPEG2_SYNTAXES:
                    problems.append(
                        f"{relative}: monochrome video is only accepted under "
                        f"an MPEG-2 stream syntax")
                # An absent PlanarConfiguration reads as -1 here, and PS3.3
                # C.7.6.3.1.3 wants it absent when Samples per Pixel is 1.
                expected = (1, "MONOCHROME2", 8, 8, 7, 0, -1)
            try:
                actual = (samples, photometric, bits_allocated, int(ds.get("BitsStored", 0)), int(ds.get("HighBit", -1)),
                          int(ds.get("PixelRepresentation", -1)), int(ds.get("PlanarConfiguration", -1)))
            except (TypeError, ValueError):
                actual = None
            if "video" not in claimed or actual != expected:
                problems.append(f"{relative}: video declarations do not match the stream syntax")
        is_colour = (
            (stream and photometric == "YBR_PARTIAL_420" and samples == 3) or
            (photometric == "PALETTE COLOR" and samples == 1) or
            (photometric in COLOUR_PHOTOMETRIC - {"PALETTE COLOR"} and
             samples == 3)
        )
        if "colour" in claimed and not is_colour:
            problems.append(
                f"{relative}: colour category does not match the pixel module")
        if "us" in claimed and modality != "US":
            problems.append(
                f"{relative}: us category does not match Modality")
    return problems


def audit_metadata(rows: list[dict[str, str]]) -> int:
    """Audit only the attributes used by corpus coverage policy."""
    problems = metadata_problems(rows, corpus_dir())
    print(f"metadata audit over {len(rows)} corpus rows")
    if problems:
        print("\nFAIL: manifest labels do not match DICOM metadata")
        for problem in problems:
            print(f"  {problem}")
        print("\nOnly relative paths and non-patient attribute names are "
              "reported.")
        return 1
    print("OK: modality, transfer syntax and tolerance-class metadata agree")
    return 0


def coverage(rows: list[dict[str, str]]) -> int:
    """Answer the two coverage conditions from the manifest alone.

    This mode reads no DICOM and needs no corpus directory, deliberately.
    Deviation D-04 means CI has neither a GPU nor the corpus, so coverage is
    the part of F-009 that CI can still see. A manifest that has stopped
    covering the codec registry then fails on the pull request rather than at
    the moment someone tries to answer gate A1.

    That is a claim about a file, so here is the file: it runs in the `guards`
    job of `.github/workflows/ci.yml`. The `corpus` gate stays out of
    `--floor` because its other half verifies digests against a corpus CI
    does not have.

    Everything reported here names what is absent. "Coverage is incomplete" is
    a sentence nobody can act on.
    """
    problems: list[str] = []

    # A blank transfer syntax is named per path rather than discarded. `load()`
    # does not require the column to be non-empty and `--add` defaults the flag
    # to the empty string, so such a row is reachable through the documented
    # path, and silently dropping it would leave it counted for nothing and
    # reported as nothing. Condition 4 of this story is "at least one case per
    # transfer syntax", and a row claiming none is exactly as much of a hole as
    # a row claiming no tolerance class.
    for row in rows:
        if not row["transfer_syntax"].strip():
            problems.append(
                f"{row['path']}: declares no transfer syntax. The column is "
                f"what condition 4 is counted from, so a blank one is a case "
                f"that covers nothing. `--add` defaults --transfer-syntax to "
                f"empty, so read it out of the file rather than omitting it.")

    present = {row["transfer_syntax"].strip() for row in rows} - {""}
    missing = [uid for uid in REGISTRY_TRANSFER_SYNTAXES if uid not in present]
    if missing:
        problems.append(
            "no case for these transfer syntaxes the codec registry claims:")
        problems += [f"    {uid}" for uid in missing]

    unknown = sorted(present - set(REGISTRY_TRANSFER_SYNTAXES) - set(VIDEO_TRANSFER_SYNTAXES))
    if unknown:
        problems.append(
            "these transfer syntaxes are in the manifest and not in the "
            "registry, so either the registry list or the row is wrong:")
        problems += [f"    {uid}" for uid in unknown]

    video_rows = {row["path"]: row for row in rows if row["transfer_syntax"] in VIDEO_TRANSFER_SYNTAXES}
    from video_synth import VIDEO_CASES
    for case in VIDEO_CASES:
        row = video_rows.get("synthetic/" + case["name"])
        if row is None or row["transfer_syntax"] != case["syntax"] or not set(case["gaps"]).issubset(tokens(row)) or f"{case['codec']}-{case['container']}-{case['depth']}bit" not in tokens(row):
            problems.append(f"missing required video codec/container case: {case['name']}")
    for row in rows:
        found = tokens(row)
        stream = row["transfer_syntax"] in VIDEO_TRANSFER_SYNTAXES
        if stream != ("video" in found):
            problems.append(f"{row['path']}: video category and stream transfer syntax disagree")
        layers = found & set(LAYER_TOKENS)
        if len(layers) != 1:
            problems.append(
                f"{row['path']}: category declares {len(layers)} layer tokens, "
                f"needs exactly one of {', '.join(LAYER_TOKENS)}. A case is "
                f"generated by this repository or it is not, and 'at least one "
                f"row is not synthetic' is otherwise unanswerable.")
        if not found & set(CLASS_TOKENS):
            problems.append(
                f"{row['path']}: category declares no tolerance class. One of "
                f"{', '.join(CLASS_TOKENS)} is required by HLD section 25.1, "
                f"and a row in neither class is a hole rather than a case.")
        for claim, gap in CONTRADICTORY_TOKENS:
            if {claim, gap} <= found:
                problems.append(
                    f"{row['path']}: carries both '{claim}' and '{gap}', which "
                    f"contradict. The gap this row recorded has been closed, "
                    f"so drop '{gap}' rather than leaving it to read as a live "
                    f"gap that nothing checks.")

    def satisfies(subset: list[dict[str, str]], wanted: tuple[str, ...]) -> bool:
        return any(tokens(row) & set(wanted) for row in subset)

    image_rows = [row for row in rows if row["transfer_syntax"] not in VIDEO_TRANSFER_SYNTAXES]
    real = [row for row in image_rows if "real" in tokens(row)]
    for label, subset, why in (
            ("the corpus", image_rows, "an untested class has an untested tolerance"),
            ("the real layer", real,
             "a class only ever exercised against bytes this repository "
             "generated has never seen a vendor's padding or odd-length "
             "values")):
        if not satisfies(subset, (MONOCHROME_16_BIT,)):
            problems.append(f"{label} has no monochrome 16-bit case "
                            f"(HLD 25.1 class one), and {why}")
        if not satisfies(subset, COLOUR_OR_ULTRASOUND):
            problems.append(f"{label} has no colour or ultrasound case "
                            f"(HLD 25.1 class two), and {why}")

    if not real:
        problems.append(
            "every row is synthetic. At least one row must be not synthetic, "
            "because a corpus built only from generated cases has never seen "
            "a real vendor's padding, private blocks or odd-length values.")

    print(f"coverage over {len(rows)} manifest rows, "
          f"{len(real)} of them real")
    print(f"  transfer syntaxes: {len(REGISTRY_TRANSFER_SYNTAXES) - len(missing)}"
          f" of {len(REGISTRY_TRANSFER_SYNTAXES)}")
    print(f"  stream codec/container cases: {len(video_rows)} of {len(VIDEO_CASES)} required, not sixteen profile conformance claims")
    print(f"  monochrome 16-bit rows: "
          f"{sum(1 for r in image_rows if MONOCHROME_16_BIT in tokens(r))}")
    class_two = [r for r in image_rows if tokens(r) & set(COLOUR_OR_ULTRASOUND)]
    real_class_two = [r for r in class_two if "real" in tokens(r)]
    real_chroma = [r for r in real_class_two if "colour" in tokens(r)]
    print(f"  colour or ultrasound rows: {len(class_two)} "
          f"({len(real_class_two)} real, of which {len(real_chroma)} carry "
          f"chroma)")

    # Not a failure, and deliberately not one. HLD 25.1's class two is
    # "Colour and ultrasound", and a greyscale ultrasound satisfies that as
    # written, so failing here would be the check disagreeing with the policy
    # it implements. But 25.1 gives the REASON for the class as "chroma
    # subsampling and YBR conversion legitimately differ", and a greyscale
    # ultrasound exercises neither. Printing `colour or ultrasound rows: 6`
    # and stopping would let a reader conclude the class is covered against
    # real data when no real case has any chroma in it at all.
    if real_class_two and not real_chroma:
        print("  NOTE: every real class-two case is greyscale, so no real "
              "case exercises chroma")
        print("        subsampling or YBR conversion, which HLD 25.1 gives as "
              "the reason for")
        print("        the class. The only chroma in the corpus is generated "
              "by this repository.")
        print("        See corpus/README.md, the real-layer table.")

    if problems:
        print("\nFAIL: corpus coverage")
        for problem in problems:
            print(f"  {problem}")
        print("\nSee corpus/README.md for what each condition is for. Do not")
        print("close the gap by relaxing this check.")
        return 1
    print("OK: coverage complete")
    return 0


def verify(rows: list[dict[str, str]], fetch: bool) -> int:
    base = corpus_dir()
    missing, wrong, ok = [], [], 0

    for row in rows:
        target = base / row["path"]
        if not target.exists() and fetch and row["url"]:
            target.parent.mkdir(parents=True, exist_ok=True)
            print(f"  fetching {row['path']}")
            urllib.request.urlretrieve(row["url"], target)
        if not target.exists():
            missing.append(row["path"])
            continue
        actual = digest(target)
        if actual != row["sha256"]:
            wrong.append(f"{row['path']}: expected {row['sha256'][:12]}..., "
                         f"got {actual[:12]}...")
        else:
            ok += 1

    print(f"corpus directory: {base}")
    print(f"  {ok} verified, {len(missing)} missing, {len(wrong)} mismatched, "
          f"{len(rows)} in manifest")

    if wrong:
        print("\nFAIL: a corpus case does not match its manifest digest.")
        print("This is not a stale-checksum problem to fix by updating the")
        print("manifest. It means the thing the tolerance policy is measured")
        print("against has moved, and the diff results were not comparable.")
        for problem in wrong:
            print(f"  {problem}")
        return 1

    if missing:
        print("\nFAIL: corpus cases are absent.")
        print("Run scripts/populate_corpus.py, with --seed when real cases")
        print("are not directly fetchable. See corpus/README.md.")
        for path in missing[:20]:
            print(f"  {path}")
        if len(missing) > 20:
            print(f"  ... and {len(missing) - 20} more")
        return 1

    if not rows:
        print("\nThe manifest is empty. The corpus is acquired by F-009")
        print("(E2.1) and the oracle cannot gate anything until it exists.")
    return 0


def _route_module():
    """The test module owns the read-back routes. Import it only here."""
    path = ROOT / "scripts" / "tests" / "test_corpus_synth.py"
    spec = importlib.util.spec_from_file_location(
        "ocelli_decode_routes", path)
    if spec is None or spec.loader is None:
        sys.exit(f"FAIL: cannot load {path}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


REEXEC_MARKER = "OCELLI_CORPUS_DECODER_REEXEC"


def _reexec_for_decoders() -> int:
    """Run this process again under the interpreter that has the decoders."""
    import corpus_tests
    interpreter, origin = corpus_tests.resolve()
    if interpreter is None:
        print("FAIL: no interpreter can import the corpus decoders")
        print(origin)
        return 1
    # Normalised and not resolved. A virtual environment's `bin/python` is a
    # symlink to its base interpreter, so resolving both sides mistakes the
    # venv, which has the decoders, for a bare base that does not. CPython
    # drops `..` from `sys.executable`, so both sides are normalised.
    here = os.path.normpath(os.path.abspath(sys.executable))
    there = os.path.normpath(os.path.abspath(interpreter))
    if here == there:
        print("FAIL: the resolved interpreter cannot import numpy, pydicom "
              "and imagecodecs")
        return 1
    # One hop at most, whatever the path spellings.
    if os.environ.get(REEXEC_MARKER):
        print(f"FAIL: already re-executed once under {sys.executable}, and "
              f"it cannot import numpy, pydicom and imagecodecs")
        return 1
    os.environ[REEXEC_MARKER] = "1"
    os.execv(str(interpreter), [str(interpreter), *sys.argv])
    return 1


def platform_key() -> str:
    """The running host's platform key, for example linux-x86_64."""
    return f"{sys.platform}-{platform.machine()}"


def decoder_identity(route: str) -> str:
    """The installed versions a lossy decode through `route` depends on."""
    from importlib import metadata
    names = ("imagecodecs", *ROUTE_PACKAGES.get(route, ()))
    return ",".join(f"{name}={metadata.version(name)}" for name in names)


def lossy_error(decoded, reference) -> tuple[int, float]:
    """Worst and mean absolute difference, in stored units."""
    import numpy as np
    error = np.abs(np.asarray(decoded).astype(np.int64)
                   - np.asarray(reference).astype(np.int64))
    if error.size == 0:
        return 0, 0.0
    return int(error.max()), float(error.mean())


def review_lossy(name: str, decoded, reference) -> list[str]:
    """F-309's review of one lossy decode against the generator's reference.

    The worst pixel and not the mean, as HLD 25.1 and the conformance test
    bound it, and because no Mac mean was ever recorded. A positive bound also
    requires a positive error, since a lossy codestream that decodes to its
    reference is not the lossy decode.
    """
    import corpus_synth
    source = corpus_synth.EMPTY_BOT_CASES.get(name, name)
    bound = LOSSY_REVIEW_MAX_ABS.get(source)
    if bound is None:
        return [f"syntax/{name} is lossy and has no review bound in "
                f"LOSSY_REVIEW_MAX_ABS, so its digest cannot be reviewed"]
    if decoded.dtype != reference.dtype or decoded.shape != reference.shape:
        return [f"syntax/{name} decodes to {decoded.dtype.str} "
                f"{tuple(decoded.shape)} and its reference is "
                f"{reference.dtype.str} {tuple(reference.shape)}"]
    worst, _mean = lossy_error(decoded, reference)
    if worst > bound:
        return [f"syntax/{name} worst absolute error {worst} exceeds its "
                f"bound {bound}, the Mac's measured maximum. Escalate rather "
                f"than raising the bound."]
    if bound > 0 and worst == 0:
        return [f"syntax/{name} decodes with no error against its reference "
                f"and its measured maximum is {bound}, so this is not the "
                f"lossy decode"]
    return []


def second_decoder_review(name: str, kind: str, dataset,
                          decoded) -> tuple[list[str], str]:
    """The record command's second opinion on one J2K or HTJ2K decode."""
    import imagecodecs
    import numpy as np
    from pydicom.encaps import generate_frames
    decode = {"jpeg2k": imagecodecs.jpeg2k_decode,
              "htj2k": imagecodecs.htj2k_decode}[kind]
    count = int(dataset.get("NumberOfFrames", 1) or 1)
    frames = [decode(fragment) for fragment in generate_frames(
        dataset.PixelData, number_of_frames=count)]
    second = frames[0] if count == 1 else np.stack(frames)
    bound = SECOND_DECODER_MAX_ABS[kind]
    if second.dtype != decoded.dtype or second.shape != decoded.shape:
        return ([f"syntax/{name} second decoder {kind} gives "
                 f"{second.dtype.str} {tuple(second.shape)} and the route "
                 f"gives {decoded.dtype.str} {tuple(decoded.shape)}"],
                f"{kind} shape or dtype differs")
    worst, mean = lossy_error(second, decoded)
    summary = f"{kind} against the route max {worst} of {bound}, mean {mean:.4f}"
    if worst > bound:
        return ([f"syntax/{name} second decoder {kind} disagrees with the "
                 f"route by {worst}, over its bound {bound}"], summary)
    return [], summary


DecodeRow = tuple[str, str, str]   # file_sha256, decoder, decode_sha256


def read_decode_table() -> tuple[dict[str, dict[str, DecodeRow]] | None,
                                 list[str]]:
    """The table as path to platform to row, or None when unreadable."""
    if not DECODE_DIGESTS.is_file():
        return None, [f"missing {DECODE_DIGESTS}"]
    lines = DECODE_DIGESTS.read_text(encoding="utf-8").splitlines()
    if not lines or lines[0] != DECODE_HEADER:
        return None, [f"decode digest header must be: {DECODE_HEADER}"]
    recorded: dict[str, dict[str, DecodeRow]] = {}
    problems: list[str] = []
    for number, line in enumerate(lines[1:], start=2):
        if not line.strip():
            continue
        fields = line.split("\t")
        if len(fields) != 5:
            problems.append(f"decode digest line {number} has {len(fields)} "
                            f"fields, expected 5")
            continue
        path, file_sha, where, decoder, decode_sha = fields
        if where != ANY_PLATFORM and not PLATFORM_FIELD.match(where):
            problems.append(f"decode digest line {number}: malformed platform "
                            f"{where!r}, expected {ANY_PLATFORM} or a key "
                            f"such as darwin-arm64")
            continue
        platforms = recorded.setdefault(path, {})
        if where in platforms:
            problems.append(f"decode digest line {number}: duplicate {path} "
                            f"for platform {where}")
            continue
        platforms[where] = (file_sha, decoder, decode_sha)
    return recorded, problems


def select_row(relative: str, lossy: bool, platforms: dict[str, DecodeRow],
               key: str) -> tuple[DecodeRow | None, list[str]]:
    """The one row the running host is checked against, with no fallback."""
    if not platforms:
        return None, [f"{relative} has no decode digest row"]
    if not lossy:
        problems = [
            f"{relative} is lossless and has a decode digest for platform "
            f"{where}. A lossless decode is exact on every host, so it "
            f"carries one row, platform {ANY_PLATFORM}"
            for where in sorted(platforms) if where != ANY_PLATFORM]
        row = platforms.get(ANY_PLATFORM)
        if row is None:
            problems.append(f"{relative} has no decode digest row for "
                            f"platform {ANY_PLATFORM}")
        elif row[1] != NO_DECODER:
            problems.append(f"{relative} is lossless and its decoder field is "
                            f"{row[1]}, not {NO_DECODER}")
        return (None if problems else row), problems
    if ANY_PLATFORM in platforms:
        return None, [f"{relative} is lossy and has a platform {ANY_PLATFORM} "
                      f"row. A lossy decode differs by host, so each platform "
                      f"records its own reviewed row"]
    row = platforms.get(key)
    if row is None:
        return None, [f"{relative} has no decode digest for platform {key}, "
                      f"platforms recorded: {', '.join(sorted(platforms))}. "
                      f"Record reviewed rows with --record-platform-digests"]
    return row, []


def _reference_array(routes, name: str, manifest: dict[str, str], base: Path,
                     cache: dict[str, object]) -> tuple[object, str | None]:
    """The generator's reference for `name`, after its own manifest digest."""
    import pydicom
    synth = routes.corpus_synth
    relative = f"syntax/{synth.SYNTAX_REFERENCE[name]}"
    if relative not in cache:
        target = base / relative
        if (relative not in manifest or not target.is_file()
                or digest(target) != manifest[relative]):
            cache[relative] = None
        else:
            cache[relative] = pydicom.dcmread(str(target)).pixel_array
    reference = cache[relative]
    if reference is None:
        return None, (f"syntax/{name} reference {relative} is absent or does "
                      f"not match the manifest, so its decode is not reviewed")
    if name in synth.MULTIFRAME_EMPTY_BOT:
        reference = synth.multiframe_reference(reference)
    return reference, None


def verify_decode_digests(rows: list[dict[str, str]]) -> int:
    """Compare recorded decode digests after each file matches the manifest.

    A decode digest is not consulted for a file whose own sha256 disagrees
    with the manifest. The route table lives in the test module so the gate
    and the conformance tests cannot drift.

    F-309. A lossless path is checked against its one `any` row. A lossy path
    is checked against the row for this host's platform key only, after its
    decoder identity matches, and a matching digest must still pass
    `review_lossy`, so a hand-typed row cannot bypass the review.
    """
    try:
        import imagecodecs  # noqa: F401
        import numpy  # noqa: F401
        import pydicom  # noqa: F401
    except ImportError:
        return _reexec_for_decoders()

    recorded, problems = read_decode_table()
    if recorded is None:
        print("FAIL: decode digests")
        for problem in problems:
            print(f"  {problem}")
        return 1

    manifest = {row["path"]: row["sha256"] for row in rows}
    manifest_syntax = {row["path"]: row["transfer_syntax"] for row in rows}
    routes = _route_module()
    key = platform_key()
    import pydicom
    base = corpus_dir()
    references: dict[str, object] = {}
    checked = 0
    for name in routes.READ_BACK:
        relative = f"syntax/{name}"
        if relative not in manifest:
            problems.append(f"{relative} is not in the manifest")
            continue
        target = base / relative
        if not target.is_file():
            problems.append(f"{relative} is absent, so its decode digest is "
                            f"not checked")
            continue
        actual = digest(target)
        if actual != manifest[relative]:
            problems.append(
                f"{relative} file digest does not match the manifest, so "
                f"its decode digest is not checked")
            continue
        syntax = manifest_syntax.get(relative, "")
        if syntax in UNAVAILABLE_REGISTRY_SYNTAXES:
            # The row is present so the catalogue stays complete. Decode is
            # the unavailable refusal, not a pixel digest.
            if routes.READ_BACK.get(name) != "unavailable":
                problems.append(
                    f"{relative} must expect the unavailable refusal")
                continue
            if relative in recorded:
                problems.append(
                    f"{relative} is unavailable and has a decode digest")
            continue
        route = routes.READ_BACK.get(name)
        if route == "unavailable":
            problems.append(
                f"{relative} expects the unavailable refusal and its syntax "
                f"is not in UNAVAILABLE_REGISTRY_SYNTAXES")
            continue
        lossy = syntax in routes.corpus_synth.LOSSY_TRANSFER_SYNTAXES
        row, refused = select_row(relative, lossy, recorded.get(relative, {}),
                                  key)
        if row is None:
            problems += refused
            continue
        file_sha, decoder, decode_sha = row
        if lossy:
            running = decoder_identity(route)
            if decoder != running:
                problems.append(
                    f"{relative} row for {key} was recorded with decoder "
                    f"{decoder} and this host runs {running}. A codec change "
                    f"is a deliberate re-record, never a silent digest change")
                continue
        if file_sha != manifest[relative]:
            problems.append(
                f"{relative} decode-digest file sha256 does not match the "
                f"manifest, so the decode digest is not checked")
            continue
        dataset = pydicom.dcmread(str(target))
        array = routes.read_back(dataset, name)
        decoded = routes.decode_array_sha256(array)
        if decoded != decode_sha:
            problems.append(
                f"{relative} decode digest is {decoded} and the table has "
                f"{decode_sha}")
            continue
        if lossy:
            reference, missing = _reference_array(routes, name, manifest,
                                                  base, references)
            if missing is not None:
                problems.append(missing)
                continue
            review = review_lossy(name, array, reference)
            if review:
                problems += review
                continue
        checked += 1

    extra = sorted(set(recorded) - {f"syntax/{name}" for name in routes.READ_BACK})
    for path in extra:
        problems.append(f"{path} is in the decode digest table and is not a "
                        f"syntax case")

    if problems:
        print("FAIL: decode digests")
        for problem in problems:
            print(f"  {problem}")
        return 1
    print(f"OK: {checked} syntax decode digests match on {key}")
    from video_corpus_audit import audit_video_rows
    return audit_video_rows(rows, corpus_dir())


def record_platform_digests(rows: list[dict[str, str]]) -> int:
    """Append this host's reviewed lossy rows, or write nothing at all.

    Every lossy path is decoded and reviewed: the reference bound, the
    `_empty_bot` twin agreeing with its source, and the second decoder where
    one exists. Only when every review passes are the missing rows for this
    platform key appended, through a sibling file and `os.replace`. An
    existing row is never rewritten, and a lossless path is never given a
    platform row.
    """
    try:
        import imagecodecs  # noqa: F401
        import numpy  # noqa: F401
        import pydicom  # noqa: F401
    except ImportError:
        return _reexec_for_decoders()

    recorded, problems = read_decode_table()
    key = platform_key()
    if recorded is not None and not PLATFORM_FIELD.match(key):
        problems.append(f"this host's platform key {key!r} is not a valid "
                        f"platform field")
    if recorded is None or problems:
        print("FAIL: platform decode digests, nothing was written")
        for problem in problems:
            print(f"  {problem}")
        return 1

    manifest = {row["path"]: row["sha256"] for row in rows}
    manifest_syntax = {row["path"]: row["transfer_syntax"] for row in rows}
    routes = _route_module()
    synth = routes.corpus_synth
    import pydicom
    base = corpus_dir()
    references: dict[str, object] = {}
    digests: dict[str, str] = {}
    appended: list[str] = []
    print(f"reviewing lossy decodes on {key}")
    for name in routes.READ_BACK:
        relative = f"syntax/{name}"
        if relative not in manifest:
            problems.append(f"{relative} is not in the manifest")
            continue
        syntax = manifest_syntax.get(relative, "")
        if syntax not in synth.LOSSY_TRANSFER_SYNTAXES:
            continue    # a lossless path is never platform keyed
        target = base / relative
        if not target.is_file() or digest(target) != manifest[relative]:
            problems.append(f"{relative} is absent or does not match the "
                            f"manifest")
            continue
        platforms = recorded.get(relative, {})
        if ANY_PLATFORM in platforms:
            problems.append(f"{relative} is lossy and has a platform "
                            f"{ANY_PLATFORM} row")
            continue
        route = routes.READ_BACK[name]
        dataset = pydicom.dcmread(str(target))
        array = routes.read_back(dataset, name)
        decoded = routes.decode_array_sha256(array)
        digests[name] = decoded
        identity = decoder_identity(route)
        reference, missing = _reference_array(routes, name, manifest, base,
                                              references)
        if missing is not None:
            problems.append(missing)
            continue
        problems += review_lossy(name, array, reference)
        worst, mean = lossy_error(array, reference)
        bound = LOSSY_REVIEW_MAX_ABS.get(synth.EMPTY_BOT_CASES.get(name, name))
        report = f"  {relative}: max {worst} of {bound}, mean {mean:.4f}"
        kind = SECOND_DECODER_BY_SYNTAX.get(syntax)
        if kind is not None:
            second, summary = second_decoder_review(name, kind, dataset, array)
            problems += second
            report += f", {summary}"
        else:
            report += ", no second decoder"
        print(report)
        existing = platforms.get(key)
        if existing is not None:
            if existing != (manifest[relative], identity, decoded):
                problems.append(
                    f"{relative} already has a {key} row, {existing[2]} with "
                    f"decoder {existing[1]}, and this host decodes {decoded} "
                    f"with decoder {identity}. An existing row is never "
                    f"rewritten")
            continue
        appended.append("\t".join([relative, manifest[relative], key,
                                   identity, decoded]))

    for name, source in synth.EMPTY_BOT_CASES.items():
        if name in digests and source in digests \
                and digests[name] != digests[source]:
            problems.append(f"syntax/{name} decodes to a different digest "
                            f"from its source syntax/{source}")

    if problems:
        print("FAIL: platform decode digests, nothing was written")
        for problem in problems:
            print(f"  {problem}")
        return 1
    if appended:
        old = DECODE_DIGESTS.read_bytes()
        if old and not old.endswith(b"\n"):
            old += b"\n"
        import tempfile
        handle, name = tempfile.mkstemp(prefix=DECODE_DIGESTS.name + ".",
                                        suffix=".tmp",
                                        dir=DECODE_DIGESTS.parent)
        try:
            with os.fdopen(handle, "wb") as staged:
                staged.write(old + "".join(
                    f"{line}\n" for line in appended).encode("utf-8"))
                staged.flush()
                os.fsync(staged.fileno())
            os.replace(name, DECODE_DIGESTS)
        except BaseException:
            Path(name).unlink(missing_ok=True)
            raise
    print(f"{len(appended)} rows recorded for {key}")
    return 0


def add(args: argparse.Namespace) -> int:
    source = Path(args.add).expanduser().resolve()
    if not source.is_file():
        sys.exit(f"not a file: {source}")
    base = corpus_dir().resolve()
    try:
        relative = source.relative_to(base).as_posix()
    except ValueError:
        sys.exit(f"{source} is not inside the corpus directory {base}. "
                 f"Copy it there first, then add it.")

    rows = load()
    if any(r["path"] == relative for r in rows):
        sys.exit(f"{relative} is already in the manifest")

    row = "\t".join([
        relative, args.modality, args.transfer_syntax, args.category,
        args.source, args.licence, args.licence_url, digest(source), args.url,
    ])
    with MANIFEST.open("a", encoding="utf-8") as handle:
        handle.write(row + "\n")
    print(f"added {relative}")
    print("Commit the manifest row. Never commit the file itself, "
          ".githooks/pre-commit refuses it.")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--manifest-only", action="store_true")
    parser.add_argument("--coverage", action="store_true")
    parser.add_argument("--metadata", action="store_true")
    parser.add_argument("--fetch", action="store_true")
    parser.add_argument("--decode-digests", action="store_true")
    parser.add_argument("--record-platform-digests", action="store_true")
    parser.add_argument("--add", metavar="FILE")
    parser.add_argument("--modality", default="")
    parser.add_argument("--transfer-syntax", dest="transfer_syntax", default="")
    parser.add_argument("--category", default="")
    parser.add_argument("--source", default="")
    parser.add_argument("--licence", default="")
    parser.add_argument("--licence-url", dest="licence_url", default="")
    parser.add_argument("--url", default="")
    args = parser.parse_args()

    if args.add:
        return add(args)

    rows = load()
    if args.metadata:
        return audit_metadata(rows)
    if args.coverage:
        return coverage(rows)
    if args.manifest_only:
        print(f"OK: manifest shape valid, {len(rows)} rows")
        return 0
    if args.decode_digests:
        return verify_decode_digests(rows)
    if args.record_platform_digests:
        return record_platform_digests(rows)
    return verify(rows, args.fetch)


if __name__ == "__main__":
    sys.exit(main())
