#!/usr/bin/env python3
"""Generate and verify two synthetic MPEG-2 inputs for the portable Folder browser gate."""
from __future__ import annotations

import argparse
import io
import json
from pathlib import Path

import pydicom
from pydicom.encaps import generate_fragments, parse_basic_offsets

from corpus_synth import case_video, fixed_uid
from video_corpus_audit import digest, validate_gold
from video_synth import VIDEO_CASES

ROOT = Path(__file__).resolve().parents[1]
MANIFEST = "fixture-manifest.json"
EXTENT = (720, 576)
FRAME_COUNT = 60
SOURCE_FILES = (
    "scripts/mpeg2_scrubber_fixtures.py",
    "scripts/corpus_synth.py",
    "scripts/video_synth.py",
    "scripts/video_corpus_cases.json",
    "crates/ocelli-codec/tests/fixtures/video/identity/generate_identity.py",
)
CASES = {
    "video_mpeg2_es.dcm": ("1.2.840.10008.1.2.4.100", "mpeg2video", "Mpeg2Es", "mpegvideo", 1),
    "video_mpeg2_ts.dcm": ("1.2.840.10008.1.2.4.100.1", "mpegts", "MpegTs", "mpegts", 3),
}


def definition(name: str) -> dict:
    syntax, container, _, _, fragments = CASES[name]
    cases = [case for case in VIDEO_CASES if case["name"] == name]
    expected = (syntax, container, "mpeg2", 8, *EXTENT, FRAME_COUNT, 25, 12, fragments)
    keys = ("syntax", "container", "codec", "depth", "width", "height", "frames", "rate",
            "gop", "fragments")
    if len(cases) != 1 or tuple(cases[0][key] for key in keys) != expected:
        raise ValueError(f"{name} definition differs from the portable Scrubber workload")
    return cases[0]


def verified_ordinals(rows: list[dict]) -> list[int]:
    ordinals = [row["identity"] for row in rows]
    if (any(type(row[key]) is not int for row in rows for key in ("n", "identity")) or
            ordinals != list(range(FRAME_COUNT)) or [row["n"] for row in rows] != ordinals):
        raise ValueError("independent MPEG-2 picture markers differ from their presentation order")
    return ordinals


def verify_wrapper(path: Path, clip: Path, case: dict) -> tuple[str, str]:
    dataset = pydicom.dcmread(path)
    label = path.stem
    series, sop = fixed_uid("series:" + label), fixed_uid("sop:" + label)
    observed = (dataset.file_meta.TransferSyntaxUID, dataset.SOPClassUID, dataset.Modality,
                dataset.Columns, dataset.Rows, int(dataset.NumberOfFrames), dataset.CineRate,
                dataset.BitsAllocated, dataset.BitsStored, dataset.HighBit, dataset.PixelRepresentation,
                dataset.SamplesPerPixel, dataset.PlanarConfiguration, dataset.PhotometricInterpretation,
                dataset.SeriesInstanceUID, dataset.SOPInstanceUID, dataset.file_meta.MediaStorageSOPInstanceUID)
    expected = (case["syntax"], case["sopClass"], "XC", *EXTENT, FRAME_COUNT, 25, 8, 8, 7, 0, 3, 0,
                "YBR_PARTIAL_420", series, sop, sop)
    if observed != expected or float(dataset.FrameTime) != 40 or not dataset["PixelData"].is_undefined_length:
        raise ValueError(f"{path.name} Part 10 fields differ from the portable Scrubber case")
    payload = io.BytesIO(dataset.PixelData)
    offsets = parse_basic_offsets(payload)
    fragments = list(generate_fragments(payload))
    encoded = clip.read_bytes()
    padded = encoded + b"\0" * (len(encoded) % 2)
    if (offsets or len(fragments) != case["fragments"] or b"".join(fragments) != padded or
            dataset[0x7FE00003].value != len(encoded)):
        raise ValueError(f"{path.name} encapsulation does not contain the independently decoded stream")
    return series, sop


def verified_manifest(out: Path) -> dict:
    staged = {path: digest(ROOT / path) for path in SOURCE_FILES}
    tools = None
    rows = []
    for name, (syntax, _, container, probe_format, fragments) in CASES.items():
        case = definition(name)
        relative = Path("synthetic") / name
        clip = out / "video_streams" / relative.with_suffix(".bin").name
        gold_path = clip.with_suffix(".gold.json")
        gold = json.loads(gold_path.read_text())
        validate_gold(gold, case)
        recorded_source = {
            "scripts/corpus_synth.py": gold["writer_sha256"],
            "scripts/video_synth.py": gold["generator_sha256"],
            "scripts/video_corpus_cases.json": gold["case_definition_sha256"],
            SOURCE_FILES[-1]: gold["identity_generator_sha256"],
        }
        if any(staged[key] != source_sha for key, source_sha in recorded_source.items()):
            raise ValueError(f"{name} generator evidence differs from the current checkout")
        part10_digest, stream_digest = digest(out / relative), digest(clip)
        if (gold["part10_sha256"], gold["clip_sha256"]) != (part10_digest, stream_digest):
            raise ValueError(f"{name} output hashes differ from the generation record")
        observed = gold["observed"]
        stream = observed["stream"]
        if (probe_format not in observed["format"].split(",") or
                (observed["frames"], stream["codec_name"], stream["width"], stream["height"],
                 stream["pix_fmt"], stream["r_frame_rate"], observed["random_access"]) != (
                     FRAME_COUNT, "mpeg2video", *EXTENT, "yuv420p", "25/1", list(range(0, FRAME_COUNT, case["gop"])))):
            raise ValueError(f"{name} independent stream probe differs from its workload")
        if tools is not None and gold["tools"] != tools:
            raise ValueError("the portable MPEG-2 cases were encoded with differing tool versions")
        tools = gold["tools"]
        series, sop = verify_wrapper(out / relative, clip, case)
        rows.append({"name": name, "relativePath": relative.as_posix(), "transferSyntax": syntax,
                     "container": container, "part10Sha256": part10_digest, "streamSha256": stream_digest,
                     "goldSha256": digest(gold_path), "width": EXTENT[0], "height": EXTENT[1],
                     "frames": FRAME_COUNT, "rate": 25, "gop": case["gop"],
                     "keyOrdinals": observed["random_access"],
                     "bitsStored": 8, "photometric": "YBR_PARTIAL_420",
                     "fragments": fragments, "seriesUid": series, "sopInstanceUid": sop,
                     "decodedOrdinals": verified_ordinals(gold["decoded_frames"])})
    return {"schemaVersion": 1, "authority": "portable-generated", "purpose": "folder-mpeg2-scrubber",
            "sourceFiles": staged, "tools": tools, "cases": rows}


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group(required=True)
    modes.add_argument("--out", type=Path, help="generate into a fresh private directory outside the checkout")
    modes.add_argument("--verify", type=Path, help="recheck the exact directory and its fixture manifest")
    args = parser.parse_args()
    out = (args.out or args.verify).resolve()
    if out.is_relative_to(ROOT):
        parser.error("portable MPEG-2 outputs belong outside the checkout")
    manifest = out / MANIFEST
    if args.out is not None:
        out.mkdir(mode=0o700)
        for name in CASES:
            case_video(out, definition(name))
        with manifest.open("x", encoding="utf-8") as stream:
            json.dump(verified_manifest(out), stream, indent=2)
            stream.write("\n")
    elif json.loads(manifest.read_text()) != verified_manifest(out):
        raise ValueError("portable MPEG-2 manifest differs from verified prepared inputs")
    print(json.dumps({"manifest": str(manifest), "sha256": digest(manifest)}))


if __name__ == "__main__":
    main()
