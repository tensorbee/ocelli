#!/usr/bin/env python3
"""Cross-read every oracle sidecar's DICOM attributes with pydicom.

HLD section 11 diffs metadata alongside pixels "because a wrong rescale slope
can still produce a plausible image". That makes the sidecar load-bearing
output of F-010: a sidecar that transcribed a rescale slope wrongly would send
F-011 chasing a pixel difference that is really a metadata bug.

So the sidecar's `attributes` block is read a second time, here, by a different
library in a different language, and the two readings have to agree. This is
the `fixture` row of the design plan's test table: expected values come from
PS3.3 through pydicom, and from the generator's own constants for the named
rows below, never from what the harness printed.

Since F-X007 the output holds two shapes of sidecar and the top-level `kind`
field says which. `"stack"` is one frame of one instance and keeps every check
it has always had. `"volume-reformat"` is one orthogonal reformat of an
assembled series, and what is cross-read there is the PER-MEMBER geometry,
because that is where its load-bearing metadata lives: a wrong
ImagePositionPatient places a slice in the wrong plane and the reformat still
looks like an image. Completeness is strict in both directions on both
partitions, and a sidecar carrying neither `kind` is refused rather than
guessed at.

Two checks, and both are needed:

1. Every attribute in every sidecar matches pydicom's reading of the same file.
   Broad, and it cannot be wrong in the same direction as the harness unless
   two independent parsers share a bug.
2. A hand-written expectation table for named synthetic rows, whose values are
   known by construction from `scripts/corpus_synth.py` and PS3.3. Narrow, and
   it would catch two parsers agreeing on the wrong thing.

Failure output for a REAL corpus row names the relative path and the attribute
only, never the value, following `corpus_check.py`'s convention. Synthetic rows
carry no patient identity and print their values, because that is what makes a
mismatch diagnosable.

Exit codes: 0 pass, 1 mismatch, 3 pydicom is not importable under this
interpreter (the caller tries the next one, and a skip is never a pass).

Usage:
  python3 tools/oracle/check_sidecars.py --out tools/oracle/out
"""

from __future__ import annotations

import argparse
import json
import struct
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
CORPUS = ROOT / "corpus" / "data"
MANIFEST = ROOT / "corpus" / "manifest.tsv"
UNSUPPORTED = ROOT / "tools" / "oracle" / "unsupported.json"
VOLUME_PARAMS = ROOT / "tools" / "oracle" / "volume-params.json"
VOLUME_TRUTH = ROOT / "tools" / "oracle" / "volume-truth.json"
METADATA_TRUTH = ROOT / "tools" / "oracle" / "metadata-truth.json"

try:
    import pydicom
except ImportError as error:  # pragma: no cover, exercised by the caller
    print(f"SKIP: this interpreter cannot import pydicom ({error})",
          file=sys.stderr)
    raise SystemExit(3) from error


# The sidecar field name, and the pydicom keyword it is read from. File Meta
# and the two multi-valued VOI attributes are special cased below.
SCALARS = {
    "sopClassUID": "SOPClassUID",
    "modality": "Modality",
    "photometricInterpretation": "PhotometricInterpretation",
    "samplesPerPixel": "SamplesPerPixel",
    "planarConfiguration": "PlanarConfiguration",
    "rows": "Rows",
    "columns": "Columns",
    "bitsAllocated": "BitsAllocated",
    "bitsStored": "BitsStored",
    "highBit": "HighBit",
    "pixelRepresentation": "PixelRepresentation",
    "numberOfFrames": "NumberOfFrames",
    "rescaleSlope": "RescaleSlope",
    "rescaleIntercept": "RescaleIntercept",
    "rescaleType": "RescaleType",
    "voiLutFunction": "VOILUTFunction",
    "presentationLutShape": "PresentationLUTShape",
    "sliceThickness": "SliceThickness",
    "lossyImageCompression": "LossyImageCompression",
    "lossyImageCompressionMethod": "LossyImageCompressionMethod",
}

SEQUENCES = {
    "windowCenter": "WindowCenter",
    "windowWidth": "WindowWidth",
    "pixelSpacing": "PixelSpacing",
    "imagePositionPatient": "ImagePositionPatient",
    "imageOrientationPatient": "ImageOrientationPatient",
}


MISSING = object()


def _project_metadata_truth(
        document: dict, volume_document: dict) -> tuple[dict, dict, dict, dict]:
    """Project the two domain-owned truth documents into checker views."""
    attributes: dict[str, dict] = {}
    resolved: dict[str, dict] = {}
    sources: dict[str, dict] = {}
    for row_path, entry in document["entries"].items():
        for pointer, field in entry["fields"].items():
            prefix = "/attributes/"
            if pointer.startswith(prefix):
                attributes.setdefault(row_path, {})[pointer[len(prefix):]] = field["value"]
                continue
            prefix = "/cornerstoneMetadata/"
            if pointer.startswith(prefix):
                module, name = pointer[len(prefix):].split("/", 1)
                resolved.setdefault(row_path, {})[f"{module}.{name}"] = field["value"]
                source_pointer = field.get("sourcePointer")
                expected_pointer = f"/metadataSources/cornerstoneMetadata/{module}/{name}"
                if source_pointer != expected_pointer:
                    raise ValueError(
                        f"{row_path}: {pointer} must bind {expected_pointer}")
                sources.setdefault(row_path, {})[f"{module}.{name}"] = field["scope"]
    volume_series = {}
    for subject_id, subject in volume_document["subjects"].items():
        series = subject.get("seriesDirectory")
        if series is not None:
            volume_series[series] = subject
    return attributes, resolved, sources, volume_series


def _load_metadata_truth() -> tuple[dict, dict, dict, dict]:
    """Load and project the two tracked truth documents."""
    return _project_metadata_truth(
        json.loads(METADATA_TRUTH.read_text()),
        json.loads(VOLUME_TRUTH.read_text()))


# F-013 replaces both in-source expected-value tables. Keeping the projections
# here would let Python and Rust silently validate different truths.
EXPECTED, EXPECTED_CORNERSTONE, EXPECTED_SOURCES, METADATA_VOLUME_SERIES = (
    _load_metadata_truth())


# Hand-written, from PS3.3 C.7.6.2.1.1 and scripts/corpus_synth.py's own
# constants, for the two synthetic volume subjects. These are the numbers the
# whole of F-X007 rests on, so they are asserted against pydicom's independent
# reading of the same files rather than against what the harness measured.
#
#   SERIES_ORIENTATION = ["0.8", "0.6", "0.0", "0.0", "0.0", "-1.0"]
#   SERIES_NORMAL = (-0.6, 0.8, 0.0), which is row x col and is unit length
#   SERIES_SPACING = 2.5, SERIES_SLICES = 10
#   NONUNIFORM_SLICE = 7, NONUNIFORM_OFFSET = 1.25
#   NON_SQUARE_SPACING = ["0.5", "0.25"], and PS3.3 C.7.6.2.1.1 reads that as
#   [between rows, between columns]
#
# case_series writes ImagePositionPatient as f"{d_k * axis:.6f}" for each axis
# of the normal, so the projection of slice k onto the normal is d_k.
SERIES_NORMAL = tuple(METADATA_VOLUME_SERIES["synthetic/ct_series_uniform"]["normal"])
SERIES_TRUTH = {
    path: entry["projectionsMm"] for path, entry in METADATA_VOLUME_SERIES.items()
}

# HLD 25.1, "Geometry: world coordinates within 1e-6 mm". The same tolerance
# tools/oracle/volume-truth.json declares, and this file sets no other.
GEOMETRY_TOLERANCE_MM = 1e-6

# The two tags scripts/corpus_synth.py deliberately does NOT rely on, checked
# on the files rather than described in a comment. SpacingBetweenSlices
# (0018,0088) is absent from every member of both series and SliceThickness
# (0018,0050) is 2.5 on every member of both, so a reader that took either tag
# would answer 2.5 for a series whose gaps are 2.5, 3.75 and 1.25.
SERIES_SLICE_THICKNESS = METADATA_VOLUME_SERIES[
    "synthetic/ct_series_uniform"]["sliceThickness"]


def _numeric(value):
    """A DICOM numeric string or number as a float, or None."""
    if value is None:
        return None
    return float(value)


def _as_list(value):
    if value is None:
        return None
    if isinstance(value, (list, tuple)) or type(value).__name__ == "MultiValue":
        return [float(item) for item in value]
    return [float(value)]


def _read(path: Path) -> dict:
    """Read one file's attributes the way the page reads them."""
    dataset = pydicom.dcmread(str(path), stop_before_pixels=True)
    read = {"transferSyntaxUID": str(dataset.file_meta.TransferSyntaxUID)}
    for field, keyword in SCALARS.items():
        value = dataset.get(keyword, None)
        if value is None or value == "":
            read[field] = None
        elif keyword in {"RescaleSlope", "RescaleIntercept", "SliceThickness",
                         "NumberOfFrames"}:
            read[field] = _numeric(value)
        elif isinstance(value, int):
            read[field] = int(value)
        else:
            read[field] = str(value)
    for field, keyword in SEQUENCES.items():
        read[field] = _as_list(dataset.get(keyword, None))
    return read


def _equal(left, right) -> bool:
    if left is MISSING or right is MISSING:
        return left is MISSING and right is MISSING
    if left is None or right is None:
        return left is None and right is None
    if isinstance(left, list) or isinstance(right, list):
        if not isinstance(left, list) or not isinstance(right, list):
            return False
        return len(left) == len(right) and all(
            _equal(a, b) for a, b in zip(left, right))
    if isinstance(left, (int, float)) and isinstance(right, (int, float)):
        return struct.pack(">d", float(left)) == struct.pack(">d", float(right))
    return str(left) == str(right)


def _show(row_path: str, value) -> str:
    """A value, unless the row is real, in which case only its shape."""
    if row_path.startswith("real/"):
        return "<withheld, real corpus row>"
    if value is MISSING:
        return "<missing JSON member>"
    return json.dumps(value)


def _compare_metadata_sources(
        row_path: str, expected: dict, sidecar: dict,
        problems: list[str]) -> None:
    """Append resolved-source mismatches for one sidecar."""
    sources = sidecar.get("metadataSources") or {}
    for key, value in expected.items():
        module_name, _, field = key.partition(".")
        module = (sources.get("cornerstoneMetadata") or {}).get(module_name)
        actual = module.get(field, MISSING) if isinstance(module, dict) else MISSING
        if not _equal(value, actual):
            problems.append(
                f"{row_path}: resolved {key} source is "
                f"{_show(row_path, actual)} and metadata truth says "
                f"{_show(row_path, value)}")


def _coverage(sidecars: dict, expected_assertions: dict) -> list[str]:
    """The expectation table still ASSERTS every case the corpus renders.

    Naming a row is not covering it. A row can sit in EXPECTED with five
    assertions, none of them about photometric interpretation, and a check that
    only asked which rows are named would call that value covered. So a row
    counts towards a field only when its own entry asserts THAT FIELD.
    """
    problems = []
    for field in ("photometricInterpretation", "pixelRepresentation"):
        present = {
            json.dumps(side["attributes"].get(field))
            for side in sidecars.values()
            if side.get("attributes")
        }
        covered = {
            json.dumps(sidecars[path]["attributes"].get(field))
            for path, expected in expected_assertions.items()
            if field in expected
            and path in sidecars
            and sidecars[path].get("attributes")
        }
        missing = sorted(present - covered)
        if missing:
            problems.append(
                f"the expectation table in check_sidecars.py ASSERTS {field} "
                f"on no row whose value is {', '.join(missing)}, and the "
                f"corpus renders one. The design plan asks for at least one "
                f"hand-written row per photometric interpretation and per "
                f"pixel representation, and naming a row without asserting "
                f"the field is not covering it."
            )
    return problems


def _dot(a, b) -> float:
    return sum(x * y for x, y in zip(a, b))


def _check_volume_sidecars(volumes: dict, partial: bool, truth_path: Path = VOLUME_TRUTH) -> list[str]:
    """Cross-read every volume sidecar's per-member geometry with pydicom.

    The stack partition already checks the pixel-module attributes of the same
    files. What is new here is the geometry: ImagePositionPatient,
    ImageOrientationPatient, PixelSpacing and SliceThickness are what decide
    where a slice sits in the volume, and a wrong one produces a reformat that
    still looks like an image.

    Files are read once and reused, because the `volume` block is repeated
    identically in all three orientation sidecars of a subject and reading each
    member three times over would be three times the work for one answer.
    """
    problems: list[str] = []
    declared = json.loads(VOLUME_PARAMS.read_text())
    truth = json.loads(truth_path.read_text())
    subjects = {entry["id"]: entry for entry in declared["subjects"]}
    orientations = declared["orientations"]

    # A subject volume-truth.json declares as refused produces no reformat and
    # no sidecar, by design. `real/ct_cmb_mml` is the one: twenty-seven
    # instances at nine distinct positions, so it is not one spatial volume.
    # The refusal is checked by the run itself, strict in both directions, and
    # what this exclusion does is stop the completeness check demanding a
    # sidecar for a frame nobody claims should exist.
    refused = {
        subject_id
        for subject_id, entry in (truth.get("subjects") or {}).items()
        if entry.get("expectedRefusal") is not None
    }
    expected_frames = {
        f"{subject_id}__{orientation}"
        for subject_id in subjects
        if subject_id not in refused
        for orientation in orientations
    }
    if not partial:
        for missing in sorted(expected_frames - set(volumes)):
            problems.append(
                f"{missing}: volume-params.json declares this reformat and no "
                f"sidecar was produced for it")
    for extra in sorted(set(volumes) - expected_frames):
        problems.append(
            f"{extra}: a volume sidecar for a reformat volume-params.json "
            f"does not declare")

    datasets: dict[str, object] = {}

    def dataset_for(row_path: str):
        if row_path not in datasets:
            datasets[row_path] = pydicom.dcmread(
                str(CORPUS / row_path), stop_before_pixels=True)
        return datasets[row_path]

    for frame_id, sidecar in sorted(volumes.items()):
        block = sidecar.get("volume") or {}
        subject_id = block.get("id")
        subject = subjects.get(subject_id)
        if subject is None:
            problems.append(
                f"{frame_id}: names subject {subject_id}, which "
                f"volume-params.json does not declare")
            continue
        members = block.get("members") or []
        if [member["path"] for member in members] != subject["members"]:
            problems.append(
                f"{frame_id}: its member list is not the one "
                f"volume-params.json declares for {subject_id}")
            continue

        directory = subject["seriesDirectory"]
        synthetic = directory in SERIES_TRUTH
        projections = []
        for member in members:
            row_path = member["path"]
            if not (CORPUS / row_path).is_file():
                problems.append(f"{row_path}: not present under corpus/data")
                continue
            dataset = dataset_for(row_path)
            for field, keyword in (
                    ("imagePositionPatient", "ImagePositionPatient"),
                    ("imageOrientationPatient", "ImageOrientationPatient"),
                    ("pixelSpacing", "PixelSpacing")):
                expected = _as_list(dataset.get(keyword, None))
                actual = member.get(field, "<absent from the sidecar>")
                if not _equal(expected, actual):
                    problems.append(
                        f"{frame_id}: {row_path} {field} is "
                        f"{_show(row_path, actual)} in the sidecar and "
                        f"{_show(row_path, expected)} in the file")
            expected_thickness = _numeric(dataset.get("SliceThickness", None))
            actual_thickness = member.get("sliceThickness",
                                          "<absent from the sidecar>")
            if not _equal(expected_thickness, actual_thickness):
                problems.append(
                    f"{frame_id}: {row_path} sliceThickness is "
                    f"{_show(row_path, actual_thickness)} in the sidecar "
                    f"and {_show(row_path, expected_thickness)} in the file")

            if not synthetic:
                continue
            position = _as_list(dataset.get("ImagePositionPatient", None))
            if position is not None:
                projections.append(_dot(position, SERIES_NORMAL))
            # SpacingBetweenSlices (0018,0088) is deliberately absent and
            # SliceThickness (0018,0050) is deliberately the nominal 2.5 on
            # BOTH series. A reader that took either would answer 2.5 for a
            # series whose gaps are 2.5, 3.75 and 1.25, which is the trap the
            # non-uniform series exists for. Asserted on the FILES, because an
            # absence is not something a sidecar can carry.
            if "SpacingBetweenSlices" in dataset:
                problems.append(
                    f"{row_path}: carries SpacingBetweenSlices, and "
                    f"scripts/corpus_synth.py case_series omits it so the "
                    f"ground truth is the projected IPP difference")
            if not _equal(SERIES_SLICE_THICKNESS, expected_thickness):
                problems.append(
                    f"{row_path}: SliceThickness is not "
                    f"{SERIES_SLICE_THICKNESS}, so the two series no longer "
                    f"look identical to a reader that trusts that tag")

        if not synthetic:
            continue
        # The hand-written fixture. PS3.3 C.7.6.2.1.1 and the generator's own
        # constants, read out of the files by a second library in a second
        # language, so the harness's measurement and this one cannot be wrong
        # in the same direction unless two parsers share a bug.
        expected_projections = SERIES_TRUTH[directory]
        if len(projections) != len(expected_projections):
            problems.append(
                f"{frame_id}: {len(projections)} member(s) carry a position "
                f"and PS3.3 with scripts/corpus_synth.py gives "
                f"{len(expected_projections)}")
            continue
        for index, (actual, expected) in enumerate(
                zip(projections, expected_projections)):
            if abs(actual - expected) > GEOMETRY_TOLERANCE_MM:
                problems.append(
                    f"{frame_id}: {members[index]['path']} projects onto the "
                    f"slice normal at {actual} mm and PS3.3 C.7.6.2.1.1 with "
                    f"scripts/corpus_synth.py gives {expected} mm, outside HLD "
                    f"25.1's {GEOMETRY_TOLERANCE_MM} mm")
    return problems


def _self_test() -> int:
    """Exercise the helpers that only ever run on a mismatch.

    `_show` decides whether a value reaches the terminal, and it is reached
    only when a comparison has already failed, which no gate run ever does. A
    redaction nobody has watched work is not a redaction, and the regression
    that leaks a real corpus value into gate output would otherwise be
    invisible to every check in this repository.
    """
    problems: list[str] = []

    def check(condition: bool, what: str) -> None:
        if not condition:
            problems.append(what)

    # The redaction. A real row's value never reaches the terminal, whatever
    # its type. corpus/README.md: every real row carries burned-in-unchecked.
    for value in (12, "MONOCHROME2", [0.5, 0.25], None):
        shown = _show("real/ct_cmb_mml/00000001.dcm", value)
        check(shown == "<withheld, real corpus row>",
              f"a real row's value {value!r} was shown as {shown}")
        check(json.dumps(value) not in shown,
              f"a real row's value {value!r} leaked into {shown}")
    # A synthetic row has no patient identity, and its value is what makes a
    # mismatch diagnosable.
    check(_show("synthetic/ct_unsigned_16.dcm", 12) == "12",
          "a synthetic row's value was withheld, which makes a mismatch "
          "undiagnosable for no benefit")
    check(_show("syntax/reference_mono12.dcm", "MONOCHROME2") == '"MONOCHROME2"',
          "a syntax row's value was withheld")

    # The comparison. Absence is not zero, and a shorter list is not a prefix.
    check(_equal(None, None), "None does not equal None")
    check(not _equal(None, 0), "None compared equal to 0")
    check(not _equal(0, None), "0 compared equal to None")
    check(_equal(1, 1.0), "1 does not equal 1.0")
    check(not _equal(0.0, -0.0), "signed zero compared equal")
    check(not _equal(MISSING, None), "a missing member compared equal to null")
    check(_equal([0.5, 0.25], [0.5, 0.25]), "equal lists compared unequal")
    check(not _equal([0.5], [0.5, 0.25]), "a shorter list compared equal")
    check(not _equal([0.25, 0.5], [0.5, 0.25]), "order was ignored")
    check(not _equal(40, [40]), "a scalar compared equal to a one-element list")
    check(not _equal("MONOCHROME1", "MONOCHROME2"), "two strings compared equal")

    # A resolved field must bind the exact raw-DICOM provenance pointer. This
    # is a parser refusal, so exercise it without changing either tracked truth
    # document.
    malformed = {
        "entries": {
            "synthetic/case.dcm": {
                "fields": {
                    "/cornerstoneMetadata/module/field": {
                        "scope": "top-level",
                        "sourcePointer": "/wrong",
                        "value": 1,
                    }
                }
            }
        }
    }
    try:
        _project_metadata_truth(malformed, {"subjects": {}})
    except ValueError as error:
        check("must bind" in str(error),
              "a malformed source binding failed for the wrong reason")
    else:
        check(False, "a malformed source binding was accepted")

    # The source scope comparison is independent of the field value. Its
    # mismatch branch is reached only on a damaged sidecar, so watch it here.
    source_problems: list[str] = []
    _compare_metadata_sources(
        "synthetic/case.dcm", {"module.field": "per-frame"},
        {"metadataSources": {
            "cornerstoneMetadata": {"module": {"field": "top-level"}}
        }}, source_problems)
    check(len(source_problems) == 1 and "resolved module.field source" in source_problems[0],
          "a changed metadata source scope was not reported")

    if problems:
        print("FAIL: check_sidecars self test")
        for problem in problems:
            print(f"  {problem}")
        return 1
    print("OK: check_sidecars self test, redaction and comparison")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--out", default=str(ROOT / "tools" / "oracle" / "out"))
    parser.add_argument(
        "--self-test", action="store_true", dest="self_test",
        help="check the redaction and comparison helpers, which only ever run "
             "on a mismatch, and exit")
    parser.add_argument(
        "--partial", action="store_true",
        help="the run rendered a subset of the manifest, so the four "
             "completeness claims do not apply: a sidecar for every row, a "
             "sidecar for every named fixture row, an assertion for every "
             "value the corpus renders, and a sidecar for every declared "
             "reformat. Every per-sidecar comparison and every fixture "
             "assertion still runs.")
    parser.add_argument("--development-unsupported", type=Path)
    parser.add_argument("--development-volume-truth", type=Path)
    args = parser.parse_args()
    if args.self_test:
        return _self_test()
    out = Path(args.out)

    if not out.is_dir():
        print(f"FAIL: {out} does not exist, so there is nothing to check")
        return 1

    sidecars = {}
    volumes = {}
    problems: list[str] = []
    for path in sorted(out.glob("*.json")):
        if path.name == "run.json":
            continue
        sidecar = json.loads(path.read_text())
        # The discriminator, not the file name. F-011 dispatches on this field
        # and so does this checker, so a sidecar carrying neither value is
        # refused rather than guessed at: a shape nobody recognises is a shape
        # nobody checked.
        kind = sidecar.get("kind")
        if kind == "stack":
            sidecars[sidecar["row"]["path"]] = sidecar
        elif kind == "volume-reformat":
            volumes[path.stem] = sidecar
        else:
            problems.append(
                f"{path.name}: kind is {json.dumps(kind)}, and every sidecar "
                f"is \"stack\" or \"volume-reformat\"")

    # The set of sidecars on disk, checked against the manifest independently
    # of what the driver believed it wrote.
    manifest_rows = []
    for index, line in enumerate(MANIFEST.read_text().splitlines()):
        if index == 0 or not line:
            continue
        manifest_rows.append(line.split("\t")[0])
    unsupported = json.loads((args.development_unsupported or UNSUPPORTED).read_text())
    if bool(args.development_unsupported) != bool(args.development_volume_truth):
        parser.error("developmental cross-read requires both policies")
    if args.development_unsupported:
        from hashlib import sha256
        run = json.loads((out / "run.json").read_text())
        volume_bytes = args.development_volume_truth.read_bytes()
        volume_policy = json.loads(volume_bytes)
        if (run.get("qualification") != "developmental-strict-reference"
                or unsupported.get("cornerstone3DVersion") != "5.28.0"
                or volume_policy.get("cornerstone3DVersion") != "5.28.0"
                or sha256(volume_bytes).hexdigest() != run.get("volumeTruthSha256")
                or sha256(args.development_unsupported.read_bytes()).hexdigest()
                != run.get("unsupportedSha256")):
            parser.error("developmental cross-read policies disagree with the run record")
    claimed = {row for entry in unsupported["entries"] for row in entry["rows"]}
    expected_rows = set(manifest_rows) - claimed
    if not args.partial:
        for missing in sorted(expected_rows - set(sidecars)):
            problems.append(f"{missing}: no sidecar in {out}, and "
                            f"unsupported.json does not account for the row")
    for extra in sorted(set(sidecars) - set(manifest_rows)):
        problems.append(f"{extra}: a sidecar for a path the manifest does not "
                        f"carry")

    if not sidecars:
        print(f"FAIL: no stack sidecars in {out}")
        return 1

    problems.extend(_check_volume_sidecars(volumes, args.partial, args.development_volume_truth or VOLUME_TRUTH))

    compared = 0
    for row_path, sidecar in sorted(sidecars.items()):
        attributes = sidecar.get("attributes")
        if attributes is None:
            # The page could not parse the file independently. That is recorded
            # rather than hidden, and it must be recorded.
            if not sidecar.get("attributesError"):
                problems.append(
                    f"{row_path}: the sidecar has neither attributes nor an "
                    f"attributesError, so nothing says why they are absent")
            continue

        source = CORPUS / row_path
        if not source.is_file():
            problems.append(f"{row_path}: not present under corpus/data")
            continue
        try:
            truth = _read(source)
        except Exception as error:  # noqa: BLE001, a parse failure IS the news
            problems.append(f"{row_path}: pydicom could not read it ({error})")
            continue

        for field, expected in truth.items():
            actual = attributes.get(field, MISSING)
            if not _equal(expected, actual):
                problems.append(
                    f"{row_path}: {field} is {_show(row_path, actual)} in the "
                    f"sidecar and {_show(row_path, expected)} in the file")
        compared += 1

    expected_assertions = EXPECTED
    if args.development_unsupported:
        # corpus_synth.py imports the unsigned RGB8 reference and sets
        # PhotometricInterpretation to XYB before JPEG XL encapsulation.
        expected_assertions = {**EXPECTED, "syntax/jpegxl_xyb_rgb8.dcm": {
            "photometricInterpretation": "XYB", "bitsAllocated": 8,
            "bitsStored": 8, "highBit": 7, "samplesPerPixel": 3,
            "pixelRepresentation": 0,
        }}
    fixtures = 0
    for row_path, expected in sorted(expected_assertions.items()):
        sidecar = sidecars.get(row_path)
        if sidecar is None:
            if not args.partial:
                problems.append(
                    f"{row_path}: the hand-written expectation table names "
                    f"this row and no sidecar was produced for it")
            continue
        attributes = sidecar.get("attributes") or {}
        for field, value in expected.items():
            actual = attributes.get(field, MISSING)
            if not _equal(value, actual):
                problems.append(
                    f"{row_path}: {field} is {_show(row_path, actual)} and "
                    f"PS3.3 with scripts/corpus_synth.py says "
                    f"{_show(row_path, value)}")
        fixtures += 1

    resolved = 0
    for row_path, expected in sorted(EXPECTED_CORNERSTONE.items()):
        sidecar = sidecars.get(row_path)
        if sidecar is None:
            if not args.partial:
                problems.append(
                    f"{row_path}: EXPECTED_CORNERSTONE names this row and no "
                    f"sidecar was produced for it")
            continue
        modules = sidecar.get("cornerstoneMetadata") or {}
        for key, value in expected.items():
            module_name, _, field = key.partition(".")
            module = modules.get(module_name)
            if not isinstance(module, dict):
                problems.append(
                    f"{row_path}: the sidecar carries no {module_name} from "
                    f"the reference, so the values that drove the render are "
                    f"recorded by nothing")
                continue
            actual = module.get(field, MISSING)
            if not _equal(value, actual):
                problems.append(
                    f"{row_path}: the reference resolved {key} as "
                    f"{_show(row_path, actual)} and scripts/corpus_synth.py "
                    f"writes {_show(row_path, value)}")
        resolved += 1

    for row_path, expected in sorted(EXPECTED_SOURCES.items()):
        sidecar = sidecars.get(row_path)
        if sidecar is None:
            continue
        _compare_metadata_sources(row_path, expected, sidecar, problems)

    # `_coverage` is a claim about the expectation table against THE WHOLE
    # CORPUS, so it is one of the three completeness checks a partial run
    # cannot make. Left running, it fails any `--rows` selection whose sidecars
    # happen to carry a value no selected EXPECTED row asserts, with a message
    # that is then also false: `--rows real/` would report that the table
    # asserts photometricInterpretation on no MONOCHROME2 row, when it does, on
    # a row that run did not render.
    if not args.partial:
        problems.extend(_coverage(sidecars, expected_assertions))

    if problems:
        print("FAIL: oracle sidecar metadata")
        for problem in problems:
            print(f"  {problem}")
        return 1
    print(f"OK: {compared} stack sidecar(s) agree with pydicom, {fixtures} "
          f"hand-written fixture row(s) agree with PS3.3, {resolved} row(s) "
          f"of resolved reference metadata agree with the generator, "
          f"{len(volumes)} volume reformat sidecar(s) agree with pydicom on "
          f"their per-member geometry")
    return 0


if __name__ == "__main__":
    sys.exit(main())
