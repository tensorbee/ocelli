#!/usr/bin/env python3
"""Build the identity clips and the independent gold the F-241 consumer
tests read.

Every clip here is synthetic. No patient data, no DICOM and no real-world
recording is involved anywhere in this directory. ffmpeg is run as a host
tool and never read, per docs/SOURCE-POLICY.md. The frames are written by
this script as raw I420 planar bytes and piped to ffmpeg, so the picture
content is fixed by this file and not by a filter graph.

## The identity pattern

Frame ``n`` carries ``n`` as a 16-bit code in eight 16 by 16 blocks, the
plan's AC10 and AC11 rule, so a frame's identity can be read back from its
pixels. The clip is 64 by 64, which is four by four blocks of 16. The eight
code blocks are the two top block rows, read left to right then top to
bottom. Each block carries two bits of the code, most significant pair
first, as one flat luma value of four:

    bits 00 -> 16, 01 -> 89, 10 -> 162, 11 -> 235

The spacing of 73 keeps the four levels apart under the clip's quantisation,
and every level is inside the studio range's 16 to 235. Every other luma
sample is 128 and both chroma planes are 128 everywhere, so the code blocks
are the only structure a reader needs.

A reader that wants frame ``n``'s code averages each code block's luma,
picks the nearest of the four levels, assembles the two-bit pairs most
significant first and checks the result against ``n``. The reader in the
tests is written from this paragraph, not from the production demuxer or
converter, which is the independence the gold exists to keep.

## The gold

``identity_gold.json`` records, per clip, the decoded plane digests ffmpeg
wrote when the clip was built, one SHA-256 per frame per plane of the tight
row-major I420 planes. H.264 and HEVC define decoder output exactly, so a
conforming decoder has no tolerance, and the consumer tests compare the
browser's decoded planes against these digests byte for byte, AC12. The
MPEG-2 clip, ``identity_mpeg2.mp4``, codes twelve frames with two B-frames
per group of pictures, so its presentation order differs from its decode
order, which the F-242 browser case shuffles against. The MPEG-2 digests
are ffmpeg's own decode output, recorded for reference. H.262 does not
define IDCT output exactly, so no test compares a decoder's MPEG-2 planes
against them byte for byte, and the byte-for-byte rule of AC12 is H.264's
and HEVC's alone. The file also
records the ffmpeg version line and this script's own SHA-256, so a
rebuilt clip that no longer matches names the tool or the source that
moved before any test blames a decoder.

The digests are of the decoded bytes, not of the pre-encode pattern. A
lossless encode would make those the same thing and prove nothing about a
lossy decoder's output.

Run without arguments to rebuild every clip in a temporary directory and
compare the digests with the recorded gold. Pass ``--write`` to rebuild the
clips and the gold in place.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent

SIZE = 64
BLOCK = 16
FRAMES = 60
RATE = 25
# The two top block rows, read left to right then top to bottom. Each entry
# is a (column, row) in block coordinates.
CODE_BLOCKS = [(col, row) for row in range(2) for col in range(4)]
LEVELS = (16, 89, 162, 235)
NEUTRAL = 128
FRAME_BYTES = SIZE * SIZE + 2 * ((SIZE // 2) * (SIZE // 2))

FFMPEG = "ffmpeg"

# One thread, bitexact flags and a fixed quantiser, so the same ffmpeg build
# writes the same bytes. CRF 12 keeps the flat code blocks flat without
# pretending the encode is lossless. Input options come before the input and
# output options after it, which is ffmpeg's own order rule.
INPUT = ["-f", "rawvideo", "-pix_fmt", "yuv420p", "-s", f"{SIZE}x{SIZE}",
         "-r", str(RATE), "-i", "pipe:0"]
COMMON = ["-hide_banner", "-loglevel", "error", "-y", "-threads", "1",
          "-fflags", "+bitexact"]
RAWH264 = ["-c:v", "libx264", "-profile:v", "high", "-pix_fmt", "yuv420p",
           "-crf", "12",
           "-x264-params", "keyint=12:min-keyint=12:scenecut=0:bframes=2:threads=1"]
RAWH265 = ["-c:v", "libx265", "-tag:v", "hvc1", "-pix_fmt", "yuv420p",
           "-crf", "12",
           "-x265-params", "keyint=12:min-keyint=12:scenecut=0:bframes=2:"
                           "pools=none:frame-threads=1:log-level=error"]
# The MPEG-2 module's own encode, the demux slice's ``mpeg2_gop4``
# parameters: fixed quantiser 6, group of pictures 4 and two B-frames, so
# the presentation order differs from the decode order.
RAWMPEG2 = ["-c:v", "mpeg2video", "-q:v", "6", "-g", "4", "-bf", "2",
            "-pix_fmt", "yuv420p"]

# Each clip carries its own frame count: the H.264 and HEVC clips code the
# full sixty-frame range, and the MPEG-2 clip codes twelve frames, codes 0
# to 11, whose B-frames make the presentation order differ from the decode
# order.
CLIPS = {
    "identity.mp4": ("mp4", RAWH264, FRAMES),
    "identity.m2t": ("mpegts", RAWH264, FRAMES),
    "identity_hevc.mp4": ("mp4", RAWH265, FRAMES),
    "identity.h265": ("hevc", RAWH265, FRAMES),
    "identity_mpeg2.mp4": ("mp4", RAWMPEG2, 12),
}


def level_of(bits: int) -> int:
    """The flat luma one code block carries for its two-bit pair."""
    return LEVELS[bits & 3]


def code_pair(block_index: int, code: int) -> int:
    """The two-bit pair block ``block_index`` carries for frame code ``code``.

    Block 0 carries the most significant pair. With 8 blocks of 2 bits the
    code is 16 bits wide.
    """
    return (code >> (14 - 2 * block_index)) & 3


def raw_frame(code: int) -> bytes:
    """One tight I420 frame: 64 by 64 luma, 32 by 32 chroma, 6144 bytes."""
    luma = bytearray([NEUTRAL]) * (SIZE * SIZE)
    for index, (col, row) in enumerate(CODE_BLOCKS):
        value = level_of(code_pair(index, code))
        x0 = col * BLOCK
        y0 = row * BLOCK
        for y in range(y0, y0 + BLOCK):
            base = y * SIZE + x0
            luma[base:base + BLOCK] = bytes([value]) * BLOCK
    chroma = bytes([NEUTRAL]) * ((SIZE // 2) * (SIZE // 2))
    return bytes(luma) + chroma + chroma


def run_ffmpeg(command: list[str], stdin: bytes, name: str) -> bytes:
    result = subprocess.run(command, input=stdin, capture_output=True)
    if result.returncode != 0:
        raise SystemExit(f"ffmpeg failed for {name}: {result.stderr.decode()}")
    if not result.stdout:
        raise SystemExit(f"ffmpeg wrote no bytes for {name}")
    return result.stdout


def encode(raw: bytes, container: str, codec: list[str]) -> bytes:
    """Pipe the raw frames through one ffmpeg encode and return the bytes.

    The encode lands in a temporary file rather than a pipe, because the MP4
    muxer seeks. The bytes are the muxer's own and the file is removed by
    the caller's TemporaryDirectory."""
    command = [
        FFMPEG, *COMMON,
        *INPUT,
        *codec, "-map_metadata", "-1", "-flags:v", "+bitexact",
        "-r", str(RATE), "-f", container, "clip.out",
    ]
    result = subprocess.run(command, input=raw, capture_output=True)
    if result.returncode != 0:
        raise SystemExit(f"ffmpeg failed for {container}: {result.stderr.decode()}")
    clip = Path("clip.out").read_bytes()
    Path("clip.out").unlink()
    if not clip:
        raise SystemExit(f"ffmpeg wrote no bytes for {container}")
    return clip


def decode_planes(clip: bytes, container: str) -> bytes:
    """Decode one clip back to tight raw I420."""
    command = [
        FFMPEG, "-hide_banner", "-loglevel", "error",
        "-f", container, "-i", "pipe:0",
        "-f", "rawvideo", "-pix_fmt", "yuv420p", "pipe:1",
    ]
    raw = run_ffmpeg(command, clip, container)
    if len(raw) % FRAME_BYTES != 0:
        raise SystemExit(f"decoded length {len(raw)} is not whole frames")
    return raw


def read_pair(luma: bytes, block_index: int) -> int:
    """Read one block's pair back from a decoded luma plane, the gold's own
    check that the pattern survived the encode. This is the same reading the
    tests' independent reader does, written here against this script's own
    constants and against no production code."""
    col, row = CODE_BLOCKS[block_index]
    x0 = col * BLOCK
    y0 = row * BLOCK
    total = 0
    for y in range(y0, y0 + BLOCK):
        base = y * SIZE + x0
        total += sum(luma[base:base + BLOCK])
    mean = total / (BLOCK * BLOCK)
    nearest = min(LEVELS, key=lambda level: abs(level - mean))
    return LEVELS.index(nearest)


def verify_identity(raw: bytes, frames: int = FRAMES) -> None:
    """Every decoded frame must read back as its own number."""
    count = len(raw) // FRAME_BYTES
    if count != frames:
        raise SystemExit(f"decoded {count} frames, not {frames}")
    for frame_index in range(count):
        body = raw[frame_index * FRAME_BYTES:(frame_index + 1) * FRAME_BYTES]
        luma = body[:SIZE * SIZE]
        assembled = 0
        for block_index in range(len(CODE_BLOCKS)):
            assembled = (assembled << 2) | read_pair(luma, block_index)
        if assembled != frame_index:
            raise SystemExit(
                f"frame {frame_index} reads back as {assembled}: "
                "the encode smeared the identity pattern"
            )


def build(out: Path, names: list[str] | None = None) -> dict:
    """Encode every clip, decode it back, verify the identity, and return
    the gold's clip section. The encodes run in the process's working
    directory, so the caller chooses it. A ``names`` list limits the build
    to those clips, so one clip can be added without re-encoding the rest."""
    clips = {}
    selected = CLIPS if names is None else {n: CLIPS[n] for n in names}
    for name, (container, codec, frames) in selected.items():
        raw = b"".join(raw_frame(code) for code in range(frames))
        clip = encode(raw, container, codec)
        decoded = decode_planes(clip, container)
        verify_identity(decoded, frames)
        encoded = []
        for frame_index in range(frames):
            body = decoded[frame_index * FRAME_BYTES:(frame_index + 1) * FRAME_BYTES]
            luma = SIZE * SIZE
            chroma = (SIZE // 2) * (SIZE // 2)
            encoded.append({
                "n": frame_index,
                "y": hashlib.sha256(body[:luma]).hexdigest(),
                "cb": hashlib.sha256(body[luma:luma + chroma]).hexdigest(),
                "cr": hashlib.sha256(body[luma + chroma:]).hexdigest(),
            })
        clips[name] = {
            "container": container,
            "bytes": len(clip),
            "sha256": hashlib.sha256(clip).hexdigest(),
            "frames": encoded,
        }
        (out / name).write_bytes(clip)
    return clips


def ffmpeg_version() -> str:
    result = subprocess.run([FFMPEG, "-version"], capture_output=True, text=True)
    if result.returncode != 0:
        raise SystemExit("ffmpeg is not runnable")
    return result.stdout.splitlines()[0].strip()


def gold_document(clips: dict) -> dict:
    return {
        "pattern": {
            "size": SIZE,
            "block": BLOCK,
            "frames": FRAMES,
            "rate": RATE,
            "code_blocks": CODE_BLOCKS,
            "levels": LEVELS,
            "neutral": NEUTRAL,
            "bits_per_block": 2,
        },
        "generator_sha256": hashlib.sha256(
            (HERE / "generate_identity.py").read_bytes()
        ).hexdigest(),
        "ffmpeg": ffmpeg_version(),
        "clips": clips,
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true",
                        help="write the clips and the gold in place")
    parser.add_argument("--clip", action="append", choices=sorted(CLIPS),
                        help="limit the run to these clips; with --write, "
                             "merge their gold entries into the recorded gold "
                             "instead of rebuilding it")
    arguments = parser.parse_args()
    if arguments.write:
        # The encodes write a scratch file in the working directory, so the
        # write mode runs there and the verify mode in a temporary one.
        os.chdir(HERE)
        clips = build(HERE, arguments.clip)
        gold_path = HERE / "identity_gold.json"
        if arguments.clip:
            # One clip's own write: the recorded gold's other clips stand,
            # and the generator's hash and the ffmpeg line move with it.
            gold = json.loads(gold_path.read_text())
            gold["clips"].update(clips)
            gold["generator_sha256"] = hashlib.sha256(
                (HERE / "generate_identity.py").read_bytes()
            ).hexdigest()
            gold["ffmpeg"] = ffmpeg_version()
        else:
            gold = gold_document(clips)
        gold_path.write_text(json.dumps(gold, indent=1, sort_keys=True) + "\n")
        print(f"wrote {len(clips)} clips and the gold to {HERE}")
        return
    recorded = json.loads((HERE / "identity_gold.json").read_text())
    with tempfile.TemporaryDirectory() as scratch:
        os.chdir(scratch)
        fresh = gold_document(build(Path(scratch), arguments.clip))
    for name, clip in fresh["clips"].items():
        if clip != recorded["clips"].get(name):
            raise SystemExit(f"the rebuilt {name} does not match the recorded gold")
    if arguments.clip and len(fresh["clips"]) != len(arguments.clip):
        raise SystemExit("a requested clip was not built")
    if fresh["generator_sha256"] != recorded["generator_sha256"]:
        raise SystemExit("the generator moved since the gold was written")
    if fresh["ffmpeg"] != recorded["ffmpeg"]:
        print("note: ffmpeg moved since the gold was written")
    print("identity gold verified")


if __name__ == "__main__":
    main()
