#!/usr/bin/env python3
"""Generate the supplemental 192 by 192 H.264 and HEVC demonstration clips.

This is not a corpus case and it never edits `corpus/manifest.tsv` or
`video_corpus_cases.json`. The four approved corpus clips stay unchanged. The
supplemental clips exist because the NVIDIA HEVC VLD driver refuses 64 by 64
pictures: its minimum is 144 by 144. A 192 by 192 picture is a real picture at
a conformant size, not a padded or fictional dimension.

The clips use the same synthetic identity source the corpus uses, so every
frame carries its index in the marker block and the rest of the picture is the
neutral patch. The generator refuses to publish a clip unless its own software
decode reads every frame identity back. It also writes the independent
FFmpeg NV12 SHA-256 gold beside each raw stream, for the product native API's
exact-plane comparison.

Usage:
    uv run python examples/folder-viewer/tests/browser/native-video-supplemental.py \
        --out /tmp/ocelli-f311-supplemental
"""
from __future__ import annotations

import argparse
import hashlib
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "scripts"))
import corpus_synth  # noqa: E402


def definition(name: str, codec: str, container: str) -> dict:
    syntax = {
        ("h264", "mp4"): "1.2.840.10008.1.2.4.102",
        ("h264", "mpegts"): "1.2.840.10008.1.2.4.102.1",
        ("hevc", "mp4"): "1.2.840.10008.1.2.4.107",
        ("hevc", "mpegts"): "1.2.840.10008.1.2.4.107",
    }[(codec, container)]
    return {
        "name": name,
        "syntax": syntax,
        "codec": codec,
        "container": container,
        "depth": 8,
        "width": 192,
        "height": 192,
        "frames": 60,
        "rate": 25,
        "gop": 12,
        "fragments": 1,
        "sopClass": "1.2.840.10008.5.1.4.1.1.77.1.4.1",
        "modality": "XC",
        "validationScope": "stream-transfer-syntax",
        "gaps": [],
    }


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def nv12_gold(stream: Path, width: int, height: int, frames: int) -> Path:
    """The independent FFmpeg software decode, one NV12 SHA-256 per frame."""
    raw = stream.with_suffix(".nv12")
    subprocess.run(
        ["ffmpeg", "-v", "error", "-y", "-threads", "1", "-i", str(stream),
         "-vf", "format=nv12", "-pix_fmt", "nv12", "-f", "rawvideo", str(raw)],
        check=True,
    )
    data = raw.read_bytes()
    frame_bytes = width * height * 3 // 2
    if len(data) != frame_bytes * frames:
        raise ValueError(f"FFmpeg wrote {len(data)} bytes for {frames} frames")
    hashes = [hashlib.sha256(data[index * frame_bytes:(index + 1) * frame_bytes]).hexdigest()
              for index in range(frames)]
    raw.unlink()
    gold = stream.with_suffix(".nv12.sha256")
    gold.write_text("\n".join(hashes) + "\n")
    return gold


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True,
                        help="ignored directory for the generated clips")
    args = parser.parse_args()
    out = args.out
    if out.resolve().is_relative_to(ROOT):
        parser.error("--out must be outside the source tree")
    out.mkdir(parents=True, exist_ok=True)
    cases = [
        definition("video_h264_supplemental_192.dcm", "h264", "mp4"),
        definition("video_h264_supplemental_192_ts.dcm", "h264", "mpegts"),
        definition("video_hevc_supplemental_192.dcm", "hevc", "mp4"),
        definition("video_hevc_supplemental_192_ts.dcm", "hevc", "mpegts"),
    ]
    written = []
    for case in cases:
        corpus_synth.case_video(out, case)
        target = out / "synthetic" / case["name"]
        stream = out / "video_streams" / (Path(case["name"]).stem + ".bin")
        gold = nv12_gold(stream, case["width"], case["height"], case["frames"])
        written.append({"name": case["name"], "codec": case["codec"],
                        "container": case["container"], "width": case["width"],
                        "height": case["height"], "frames": case["frames"],
                        "path": str(target), "sha256": digest(target),
                        "stream": str(stream), "nv12Gold": str(gold)})
    print(json.dumps({"schema": "ocelli-native-video-supplemental-v1",
                      "clips": written}, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
