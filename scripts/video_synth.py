#!/usr/bin/env python3
"""Synthetic F-241 and F-242 clips and independent decoded identity evidence.

This is a host fixture generator, never a decoder shipped by Ocelli. It reuses
exactly the existing sixteen-bit, eight-block identity source. Larger pictures
pad its 64 by 64 picture with neutral I420 samples. No measurements are taken.
Generated clips and gold belong in ignored directories, never the source tree.
"""
from __future__ import annotations

import argparse
from array import array
import sys
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent.parent
IDENTITY_SOURCE = ROOT / "crates/ocelli-codec/tests/fixtures/video/identity/generate_identity.py"
VIDEO_CASES = tuple(json.loads((Path(__file__).with_name("video_corpus_cases.json")).read_text())["cases"])
WORKLOADS = {
    "hd": {"width": 1920, "height": 1080, "frames": 300, "rate": 30, "gop": 30},
    "sd": {"width": 720, "height": 576, "frames": 250, "rate": 25, "gop": 30},
}
# H.262 Table 8-3 level indications and PS3.5 8.2.5/8.2.6 transfer
# syntaxes. Each generated stream occupies one DICOM fragment.
MPEG2_BENCH_WORKLOADS = {
    name: {
        **workload, "frames": 300, "codec": "mpeg2", "depth": 8,
        "container": "mpegts", "mpeg2_level": level, "b_frames": 2,
        "syntax": syntax, "fragments": 1,
    }
    for name, workload, level, syntax in (
        ("sd", WORKLOADS["sd"], 8, "1.2.840.10008.1.2.4.100"),
        ("hd", WORKLOADS["hd"], 4, "1.2.840.10008.1.2.4.101"),
    )
}
_spec = importlib.util.spec_from_file_location("ocelli_identity_fixture", IDENTITY_SOURCE)
assert _spec is not None and _spec.loader is not None
_identity = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_identity)


# The field-distinct source of the two interlaced cases. Outside the marker
# block every even row carries one studio level and every odd row another,
# 56 apart, so a decoder that swaps field parity or line-doubles one field
# cannot reproduce the source and the decoded evidence refuses it.
INTERLACE_EVEN_LEVEL = 100
INTERLACE_ODD_LEVEL = 156
# Decoded band tolerance. Coding at q 2 moves a uniform row's mean by little,
# and this margin still cannot bridge the 56-level gap between the parities.
INTERLACE_BAND_TOLERANCE = 12
# The scans whose source frames carry the field-distinct pattern.
INTERLACE_SCANS = ("interlaced-frame", "interlaced-field")


def raw_frame(code: int, width: int, height: int, depth: int = 8,
              scan: str | None = None) -> bytes:
    """One tight studio-range I420 picture, with the original marker at0,0.

    Without a scan the picture is the marker on a neutral field, byte for
    byte what every progressive case has always received. An interlaced scan
    instead fills every row outside the marker block with the two field
    levels, so the identity marker stays readable and the two fields of a
    decoded frame differ by a known, checkable pattern.
    """
    if not isinstance(code, int) or isinstance(code, bool) or not 0 <= code <= 65535:
        raise ValueError("identity must be an unsigned sixteen-bit integer")
    if width < 64 or height < 64 or width % 2 or height % 2:
        raise ValueError("fixture requires even dimensions of at least64")
    if scan is not None and scan not in INTERLACE_SCANS:
        raise ValueError("fixture scan must be an interlaced scan or absent")
    original = _identity.raw_frame(code)
    luma = bytearray([128]) * (width * height)
    for y in range(64):
        luma[y * width:y * width + 64] = original[y * 64:(y + 1) * 64]
    chroma = bytearray([128]) * (width * height // 4)
    if scan is not None:
        for y in range(height):
            value = INTERLACE_EVEN_LEVEL if y % 2 == 0 else INTERLACE_ODD_LEVEL
            row = bytes([value]) * width
            if y < 64:
                luma[y * width + 64:(y + 1) * width] = row[64:]
            else:
                luma[y * width:(y + 1) * width] = row
        # Chroma is field-distinct too. One 4:2:0 chroma row covers two luma
        # rows, so the marker block covers the first 32 chroma rows, and
        # below it every even chroma row carries the top-field level and
        # every odd chroma row the bottom-field level, in cb and cr alike.
        # A decoder that swaps or line-doubles the chroma fields then
        # refuses the same way the luma band refuses it.
        for y in range(32, height // 2):
            value = INTERLACE_EVEN_LEVEL if y % 2 == 0 else INTERLACE_ODD_LEVEL
            chroma[y * (width // 2):(y + 1) * (width // 2)] = bytes([value]) * (width // 2)
    chroma = bytes(chroma)
    raw = bytes(luma) + chroma + chroma
    if depth == 8:
        return raw
    if depth != 10:
        raise ValueError("fixture depth must be eight or ten")
    # PS3.5 8.2.11: unsigned right-aligned10bit words in16bit containers.
    words = array("H", (value * 4 for value in raw))
    if sys.byteorder != "little":
        words.byteswap()
    return words.tobytes()


def _ten_bit_words(data: bytes) -> array:
    values = array("H")
    values.frombytes(data)
    if sys.byteorder != "little":
        values.byteswap()
    if any(value > 1023 for value in values):
        raise ValueError("fixture decoder returned non-right-aligned ten-bit words")
    return values


def identity_from_luma(luma: bytes, width: int, height: int, depth: int = 8) -> int:
    """Read the documented marker independently of its generator's helpers.

    Eight blocks, four columns and two rows, carry the most significant pair
    first. Read each central8 by8 square to avoid encoded block boundaries.
    This decodes a pixel identity, never a timestamp or reported frame index.
    """
    if depth not in (8, 10):
        raise ValueError("fixture depth must be eight or ten")
    if width < 64 or height < 32 or len(luma) != width * height * (2 if depth == 10 else 1):
        raise ValueError("identity reader requires the exact visible luma plane")
    values = luma
    if depth == 10:
        values = _ten_bit_words(luma)
    scale = 4 if depth == 10 else 1
    code = 0
    for row in range(2):
        for column in range(4):
            total = sum(values[y * width + x]
                        for y in range(row * 16 + 4, row * 16 + 12)
                        for x in range(column * 16 + 4, column * 16 + 12))
            pair = min(range(4), key=lambda candidate: abs(total - (16 + 73 * candidate) * scale * 64))
            code = code * 4 + pair
    return code


def encoder_command(width: int, height: int, rate: int, gop: int, output: Path) -> list[str]:
    """The AC23 High4.1, closed GOP30, single-thread host encode."""
    return ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-threads", "1",
            "-fflags", "+bitexact", "-f", "rawvideo", "-pix_fmt", "yuv420p",
            "-s", f"{width}x{height}", "-r", str(rate), "-i", "pipe:0", "-an",
            "-c:v", "libx264", "-profile:v", "high", "-level:v", "4.1",
            "-pix_fmt", "yuv420p", "-crf", "12", "-x264-params",
            f"keyint={gop}:min-keyint={gop}:scenecut=0:open-gop=0:bframes=2:threads=1",
            "-map_metadata", "-1", "-flags:v", "+bitexact", "-f", "mp4", str(output)]


def decoder_command(clip: Path, depth: int = 8) -> list[str]:
    if depth not in (8, 10):
        raise ValueError("fixture depth must be eight or ten")
    return ["ffmpeg", "-hide_banner", "-loglevel", "error", "-threads", "1",
            "-i", str(clip), "-map", "0:v:0", "-an", "-pix_fmt",
            "yuv420p10le" if depth == 10 else "yuv420p", "-fps_mode", "passthrough", "-threads", "1", "-f", "rawvideo", "pipe:1"]


_START_CODE = b"\x00\x00\x01"

# H.262 Table 6-4's frame_rate_code for the case rate. Every synthetic case
# runs at 25, whose code is 3. The table carries the other integer rates of
# the table so a future case is not invented silently, and a rate outside
# the table is refused rather than guessed.
_FIELD_PICTURE_RATE_CODES = {24: 2, 25: 3, 30: 5, 50: 6, 60: 8}


def _get_bits(data: bytes, offset: int, width: int) -> int:
    """Read `width` bits at `offset`, where bit 0 is the most significant."""
    value = 0
    for position in range(offset, offset + width):
        value = (value << 1) | ((data[position >> 3] >> (7 - (position & 7))) & 1)
    return value


def _set_bits(data: bytearray, offset: int, width: int, value: int) -> None:
    """Write `width` bits at `offset`, leaving every neighbouring bit alone."""
    if not 0 <= value < (1 << width):
        raise ValueError("field-picture rewrite value exceeds its field")
    for position in range(offset, offset + width):
        shift = offset + width - 1 - position
        mask = 1 << (7 - (position & 7))
        if (value >> shift) & 1:
            data[position >> 3] |= mask
        else:
            data[position >> 3] &= ~mask & 0xFF


def _start_code_units(data: bytes) -> list[tuple[int, int, int]]:
    """(start, code, end) for every 00 00 01 prefix, end exclusive."""
    starts = [index for index in range(len(data) - 3)
              if data[index] == 0 and data[index + 1] == 0 and data[index + 2] == 1]
    return [(start, data[start + 3],
             starts[position + 1] if position + 1 < len(starts) else len(data))
            for position, start in enumerate(starts)]


def _field_planes(frame: bytes, width: int, height: int) -> tuple[bytes, bytes]:
    """Top and bottom field planes of one I420 picture, each half height.

    The top field takes the even rows of every plane and the bottom field
    the odd rows, so each field is itself a tight I420 picture of half the
    height.
    """
    luma_size, chroma_size = width * height, width * height // 4

    def split(plane: bytes, plane_width: int, plane_height: int):
        rows = [plane[y * plane_width:(y + 1) * plane_width]
                for y in range(plane_height)]
        return b"".join(rows[0::2]), b"".join(rows[1::2])

    top_luma, bottom_luma = split(frame[:luma_size], width, height)
    top_cb, bottom_cb = split(frame[luma_size:luma_size + chroma_size], width // 2, height // 2)
    top_cr, bottom_cr = split(frame[luma_size + chroma_size:], width // 2, height // 2)
    return top_luma + top_cb + top_cr, bottom_luma + bottom_cb + bottom_cr


def _rewrite_field_picture_stream(source: bytes, rate_code: int, height: int) -> bytes:
    """Rewrite half-height progressive I pictures into field pictures.

    ffmpeg's mpeg2video encoder cannot code field pictures, so AC7's clip is
    encoded as one half-height progressive I picture per field, in the order
    top, bottom, top, and the header bits are rewritten here. The frame
    height comes from the case, and so does the rate code. This is valid
    only because every picture is intra, coded with frame_pred_frame_dct 1
    and carries concealment_motion_vectors 0, which makes an intra
    macroblock's syntax the same in a frame picture and a field picture.
    Bit offsets below count from the first bit after the four-byte start
    code, bit 0 the most significant bit of the next byte.
    """
    picture, sequence_header, extension, group = 0x00, 0xB3, 0xB5, 0xB8
    out = bytearray()
    units = _start_code_units(source)
    pictures = 0
    top_reference = 0
    position = 0
    while position < len(units):
        start, code, end = units[position]
        payload = source[start + 4:end]
        is_top = pictures % 2 == 0
        if code == sequence_header:
            # Kept before a top field only: the two field pictures of one
            # coded frame must reach the decoder unseparated, and a sequence
            # header between them closes the top field as a lone picture.
            # vertical_size is bits 12 to 23, frame_rate_code bits 28 to 31.
            if is_top:
                block = bytearray(payload)
                _set_bits(block, 12, 12, height)
                _set_bits(block, 28, 4, rate_code)
                out += _START_CODE + bytes((code,)) + bytes(block)
        elif code == extension and _get_bits(payload, 0, 4) == 1:
            # Sequence extension, before a top field only. progressive_sequence
            # is bit 12 and must be 0 for field pictures. low_delay and every
            # other bit stay as encoded.
            if is_top:
                block = bytearray(payload)
                _set_bits(block, 12, 1, 0)
                out += _START_CODE + bytes((code,)) + bytes(block)
        elif code == extension and _get_bits(payload, 0, 4) == 2:
            # Sequence display extension, optional, dropped whole.
            pass
        elif code == group:
            # Kept before a top field, removed before a bottom field. The
            # pre-rewrite stream counts its time_code at the doubled 50 Hz
            # picture rate, so the count is zeroed: 6.3.8 gives time_code no
            # part in decoding, and a 50 Hz count under a 25 Hz sequence is
            # an impossible value. 6.2.2.6 lays the header out as time_code,
            # 25 bits, then closed_gop, then broken_link, and Table 6-11
            # lays time_code out as drop_frame_flag (1 bit), time_code_hours
            # (5), time_code_minutes (6), marker_bit (1), time_code_seconds
            # (6) and time_code_pictures (6). The marker is therefore bit 12
            # of the header, and 5.3 forbids a marker_bit 0, so the zeroed
            # time code is the 25-bit value 1 << 12 = 4096 and nothing else:
            # closed_gop and broken_link stay exactly as encoded.
            if is_top:
                block = bytearray(payload)
                _set_bits(block, 0, 25, 4096)
                out += _START_CODE + bytes((code,)) + bytes(block)
        elif code == picture:
            if position + 1 >= len(units) or units[position + 1][1] != extension:
                raise ValueError("field-picture rewrite found no picture coding extension")
            ext_start, _ext_code, ext_end = units[position + 1]
            ext = source[ext_start + 4:ext_end]
            if _get_bits(ext, 0, 4) != 8:
                raise ValueError("field-picture rewrite found no picture coding extension")
            if _get_bits(payload, 10, 3) != 1:
                raise ValueError("field-picture rewrite found a picture that is not intra")
            if _get_bits(ext, 22, 2) != 3:
                raise ValueError("field-picture rewrite found a picture not coded as a frame")
            if _get_bits(ext, 25, 1) != 1:
                raise ValueError("field-picture rewrite found frame_pred_frame_dct 0")
            if _get_bits(ext, 26, 1) != 0:
                raise ValueError("field-picture rewrite found concealment_motion_vectors 1")
            # temporal_reference is bits 0 to 9. Both fields of frame n carry
            # the value the top field already has, read rather than assumed.
            if is_top:
                top_reference = _get_bits(payload, 0, 10)
            header = bytearray(payload)
            _set_bits(header, 0, 10, top_reference)
            block = bytearray(ext)
            _set_bits(block, 22, 2, 1 if is_top else 2)  # picture_structure
            _set_bits(block, 24, 1, 0)  # top_field_first
            _set_bits(block, 25, 1, 0)  # frame_pred_frame_dct
            _set_bits(block, 30, 1, 0)  # repeat_first_field
            _set_bits(block, 31, 1, 0)  # chroma_420_type
            _set_bits(block, 32, 1, 0)  # progressive_frame
            out += _START_CODE + bytes((code,)) + bytes(header)
            out += _START_CODE + bytes((extension,)) + bytes(block)
            pictures += 1
            position += 2  # the coding extension was consumed with its header
            continue
        else:
            out += source[start:end]
        position += 1
    return bytes(out)


def _probe_picture_headers(data: bytes) -> dict:
    """Read the interlacing facts back from the clip's own MPEG-2 headers.

    No ffprobe label is trusted: the sequence extension and every picture
    coding extension are read with the repository's bit helpers, so an
    ffmpeg upgrade that ignores setfield or drops the rewrite cannot
    publish a progressive or bottom-first clip as interlaced.
    """
    progressive_sequence = None
    structures: list[int] = []
    tops: list[int] = []
    progressive_frames: list[int] = []
    units = _start_code_units(data)
    for position, (start, code, end) in enumerate(units):
        payload = data[start + 4:end]
        if code == 0xB5 and _get_bits(payload, 0, 4) == 1:
            if progressive_sequence is None:
                progressive_sequence = _get_bits(payload, 12, 1)
        elif code == 0x00:
            if position + 1 >= len(units) or units[position + 1][1] != 0xB5:
                raise ValueError("interlace probe found no picture coding extension")
            ext = data[units[position + 1][0] + 4:units[position + 1][2]]
            if _get_bits(ext, 0, 4) != 8:
                raise ValueError("interlace probe found no picture coding extension")
            structures.append(_get_bits(ext, 22, 2))
            tops.append(_get_bits(ext, 24, 1))
            progressive_frames.append(_get_bits(ext, 32, 1))
    if progressive_sequence is None or not structures:
        raise ValueError("interlace probe found no sequence extension or picture")
    return {"pictures": len(structures), "progressiveSequence": progressive_sequence,
            "pictureStructures": structures, "topFieldFirst": tops,
            "progressiveFrame": progressive_frames}


def _assert_interlace_headers(case: dict, headers: dict) -> None:
    """Refuse an interlaced clip whose own picture headers say otherwise.

    The picture header facts come from _probe_picture_headers, read from the
    clip's own sequence extension and picture coding extensions. A frame
    clip must be all frame pictures, top field first and never progressive,
    and a field clip must alternate top and bottom field pictures with
    top_field_first 0.
    """
    if headers["progressiveSequence"] != 0:
        raise ValueError("interlaced clip carries progressive_sequence 1")
    if case["scan"] == "interlaced-frame":
        if any(structure != 3 for structure in headers["pictureStructures"]):
            raise ValueError("interlaced frame clip carries a field picture")
        if not all(headers["topFieldFirst"]) or any(headers["progressiveFrame"]):
            raise ValueError("interlaced frame clip is not top field first")
    else:
        wanted = [1 if n % 2 == 0 else 2 for n in range(headers["pictures"])]
        if headers["pictureStructures"] != wanted or any(headers["topFieldFirst"]):
            raise ValueError("field picture clip does not alternate top and bottom fields")


def _assert_group_headers(data: bytes) -> None:
    """Every group header of a published clip must be syntactically intact.

    6.2.2.6 lays the header out as time_code, 25 bits, then closed_gop, then
    broken_link, and Table 6-11 puts the time_code marker_bit at header bit
    12. 5.3 forbids a marker_bit 0, and +cgop codes closed_gop 1, so the
    field-picture rewrite is read back here: a rewrite that clears either
    bit cannot publish.
    """
    for start, code, end in _start_code_units(data):
        if code != 0xB8:
            continue
        payload = data[start + 4:end]
        if _get_bits(payload, 12, 1) != 1:
            raise ValueError("published clip carries a group header with marker_bit 0")
        if _get_bits(payload, 25, 1) != 1:
            raise ValueError("published clip carries a group header with closed_gop 0")


def _first_macroblock_dct_type(payload: bytes) -> int:
    """dct_type of a slice's first macroblock, read per 6.2.4 and 6.2.5.

    The slice header is quantiser_scale_code, 5 bits, then extra_bit_slice,
    which the encoder writes 0 and never writes the slice extension behind.
    Table B.1 codes macroblock_address_increment 1 as the single bit 1, and
    an all-intra I picture codes every macroblock, so the first macroblock
    of a slice is addressed with increment 1. Table B.2 codes an I-picture
    macroblock_type as 1 (intra) or 01 (intra with quantiser_scale_code),
    and 6.2.5.1 puts a one-bit dct_type after it in a frame picture with
    frame_pred_frame_dct 0, before the macroblock's quantiser_scale_code.
    dct_type 1 is field DCT.
    """
    # The slice header is quantiser_scale_code (5 bits) then extra_bit_slice,
    # which must be 0 here because the encoder writes no slice extension.
    if _get_bits(payload, 5, 1) != 0:
        raise ValueError("field DCT probe found a slice header it cannot read")
    offset = 6
    if _get_bits(payload, offset, 1) != 1:
        raise ValueError("field DCT probe found a macroblock_address_increment other than 1")
    if _get_bits(payload, offset + 1, 1) == 1:
        return _get_bits(payload, offset + 2, 1)  # macroblock_type 1, then dct_type
    if _get_bits(payload, offset + 2, 1) != 1:
        raise ValueError("field DCT probe found a macroblock that is not intra")
    return _get_bits(payload, offset + 3, 1)  # macroblock_type 01, then dct_type


def _probe_field_dct(data: bytes) -> dict:
    """Measure field DCT in an interlaced frame-picture clip and refuse zero.

    The first macroblock of every I-picture slice is parsed with the
    repository's bit helpers. ffmpeg's -debug mb_type does not report an
    intra macroblock's dct_type, so this slice parse is the measurement: a
    count of zero means +ildct produced no field DCT and the clip carries no
    field-DCT evidence, and it refuses publication. The count is recorded in
    the gold.
    """
    picture, coding, extension = 0x00, 8, 0xB5
    intra_frame = False
    slices, field = 0, 0
    for start, code, end in _start_code_units(data):
        payload = data[start + 4:end]
        if code == picture:
            # picture_coding_type is bits 10 to 12, and 1 is intra.
            intra_frame = _get_bits(payload, 10, 3) == 1
        elif code == extension and _get_bits(payload, 0, 4) == coding:
            intra_frame = (intra_frame and _get_bits(payload, 22, 2) == 3
                           and _get_bits(payload, 25, 1) == 0)
        elif 0x01 <= code <= 0xAF and intra_frame:
            slices += 1
            field += _first_macroblock_dct_type(payload)
    if slices == 0 or field == 0:
        raise ValueError("interlaced frame clip carries no measured field-DCT macroblock")
    return {"slices": slices, "fieldDct": field}


def corpus_encoder_command(case: dict, output: Path) -> list[str]:
    """Host-only codec choices. The accepted benchmark encoder stays unchanged."""
    codec, depth = case["codec"], case["depth"]
    scan = case.get("scan")
    pixel = "yuv420p10le" if depth == 10 else "yuv420p"
    # AC7's field-picture clip is encoded as one half-height progressive I
    # picture per field, at twice the case rate and one picture per group,
    # because no ffmpeg option makes mpeg2video code field pictures. The
    # case declares gop 1, which is the truth about the clip: every frame
    # carries a group header and is an all-intra random access point. The
    # header bits that turn those pictures into field pictures are rewritten
    # by _rewrite_field_picture_stream after this command has run.
    width, height, rate = case["width"], case["height"], case["rate"]
    if scan == "interlaced-field":
        height, rate = height // 2, 2 * rate
    gop = case["gop"]
    command = ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-threads", "1",
               "-fflags", "+bitexact", "-f", "rawvideo", "-pix_fmt", pixel,
               "-s", f"{width}x{height}", "-r", str(rate), "-i", "pipe:0", "-an"]
    if codec == "h264" and depth == 8:
        command += ["-c:v", "libx264", "-profile:v", "high", "-level:v", "4.1", "-crf", "12",
                    "-x264-params", f"keyint={gop}:min-keyint={gop}:scenecut=0:open-gop=0:bframes=2:threads=1"]
    elif codec == "hevc" and depth in (8, 10):
        command += ["-c:v", "libx265", "-profile:v", "main10" if depth == 10 else "main", "-crf", "12",
                    "-x265-params", f"level-idc=5.1:keyint={gop}:min-keyint={gop}:scenecut=0:open-gop=0:"
                    "bframes=2:pools=none:frame-threads=1:wpp=0:log-level=error"]
        if case["container"] == "mp4":
            command += ["-tag:v", "hvc1"]
    elif codec == "mpeg2" and depth == 8:
        level = case.get("mpeg2_level", 8)
        b_frames = case.get("b_frames", 0)
        command += ["-c:v", "mpeg2video", "-profile:v", "4", "-level:v", str(level), "-q:v", "2",
                    "-g", str(gop), "-bf", str(b_frames), "-sc_threshold", "1000000000", "-threads", "1"]
        if b_frames:
            command += ["-mpv_flags", "+strict_gop"]
        if scan == "interlaced-frame":
            # AC7's interlaced frame-picture clip: field DCT, which
            # _probe_field_dct measures and records, and no field motion.
            # The clip carries 55 P pictures with 3888 forward-predicted
            # macroblocks, and ffmpeg coded every one of them with frame
            # motion, which was measured with ffmpeg's -debug mb_type and
            # is not deduced from the content. ffmpeg's -top is a
            # decoder option, so setfield marks each input frame top field
            # first and the encoder writes top_field_first 1.
            command += ["-vf", "setfield=tff"]
    else:
        raise ValueError("unsupported synthetic codec/depth")
    colour = "bt470bg" if codec == "mpeg2" else "bt709"
    flags = "+cgop+bitexact"
    if codec == "mpeg2" and case.get("scan") == "interlaced-frame":
        flags = "+cgop+ilme+ildct+bitexact"
    # The MPEG-PS muxer is named vob, not mpegps.
    container = "vob" if case["container"] == "mpegps" else case["container"]
    command += ["-pix_fmt", pixel, "-color_range", "tv", "-colorspace", colour,
                "-color_primaries", colour, "-color_trc", "gamma28" if codec == "mpeg2" else "bt709",
                "-map_metadata", "-1", "-flags:v", flags, "-f", container, str(output)]
    return command


# PS3.5 8.2.5 and 8.2.6 accept a MONOCHROME2 wrapper under the MPEG-2 video
# syntaxes, both non-fragmentable and fragmentable forms. This list is
# canonical here because case_photometric enforces the same rule, and
# corpus_check imports it rather than keeping its own copy.
MONO_VIDEO_MPEG2_SYNTAXES = ("1.2.840.10008.1.2.4.100", "1.2.840.10008.1.2.4.100.1",
                             "1.2.840.10008.1.2.4.101", "1.2.840.10008.1.2.4.101.1")


def case_photometric(case: dict) -> str:
    """The DICOM PhotometricInterpretation the wrapped instance declares.

    The colour cases are PS3.5 8.2.5 YBR_PARTIAL_420. Plan item 5's
    MONOCHROME2 variant declares the single Y plane as the frame, and the
    chroma it still carries is decoded but never drawn. It is accepted only
    under the four MPEG-2 video syntaxes, never under H.264 or HEVC.
    """
    photometric = case.get("photometric", "YBR_PARTIAL_420")
    if photometric not in ("YBR_PARTIAL_420", "MONOCHROME2"):
        raise ValueError("unsupported synthetic photometric")
    if photometric == "MONOCHROME2" and case.get("syntax") not in MONO_VIDEO_MPEG2_SYNTAXES:
        raise ValueError("MONOCHROME2 requires an MPEG-2 video transfer syntax")
    return photometric


def probe_corpus_clip(clip: Path, case: dict) -> dict:
    fields = "format=format_name:stream=codec_name,profile,level,width,height,pix_fmt,r_frame_rate:frame=key_frame"
    if case.get("b_frames"):
        fields += ",pict_type,interlaced_frame"
    command = ["ffprobe", "-v", "error", "-threads", "1", "-select_streams", "v:0", "-show_frames", "-show_entries",
               fields, "-of", "json", str(clip)]
    observed = json.loads(subprocess.run(command, capture_output=True, text=True, check=True).stdout)
    expected = {"codec_name": "mpeg2video" if case["codec"] == "mpeg2" else case["codec"],
                "profile": "High" if case["codec"] == "h264" else ("Main 10" if case["depth"] == 10 else "Main"),
                "level": {"h264": 41, "hevc": 153, "mpeg2": case.get("mpeg2_level", 8)}[case["codec"]],
                "width": case["width"], "height": case["height"],
                "pix_fmt": "yuv420p10le" if case["depth"] == 10 else "yuv420p",
                "r_frame_rate": f"{case['rate']}/1"}
    streams, frames = observed.get("streams"), observed.get("frames")
    if not isinstance(streams, list) or len(streams) != 1 or any(streams[0].get(key) != value for key, value in expected.items()):
        raise ValueError("actual corpus codec/profile/depth/grid/rate differs")
    if not isinstance(frames, list) or len(frames) != case["frames"] or any(frame.get("key_frame") not in (0, 1) for frame in frames):
        raise ValueError("actual corpus picture count differs")
    keys = [n for n, frame in enumerate(frames) if frame["key_frame"] == 1]
    if keys != list(range(0, case["frames"], case["gop"])):
        raise ValueError("actual corpus random access positions differ")
    if case.get("allIntra") and keys != list(range(case["frames"])):
        raise ValueError("an all-intra case declares a picture that is not a random access point")
    formats = str(observed.get("format", {}).get("format_name", "")).split(",")
    wanted = "mpegvideo" if case["container"] == "mpeg2video" else case["container"]
    # ffprobe reports the MPEG-PS demuxer as mpegps or mpeg depending on the
    # ffmpeg build, so both spellings are accepted for that container. Both
    # names also cover MPEG-1 system layer, so the spelling alone is not
    # airtight: the first pack header is read as well, and an MPEG-2 pack
    # begins with the marker bits 01 after its start code where an MPEG-1
    # pack begins with 0010.
    accepted = ("mpegps", "mpeg") if wanted == "mpegps" else (wanted,)
    if not any(name in formats for name in accepted):
        raise ValueError("actual corpus container differs")
    if wanted == "mpegps":
        data = clip.read_bytes()
        offset = data.find(b"\x00\x00\x01\xba")
        if offset < 0 or _get_bits(data[offset + 4:offset + 6], 0, 2) != 1:
            raise ValueError("program stream carries no MPEG-2 pack header")
    result = {"stream": streams[0], "frames": len(frames), "random_access": keys,
              "format": observed["format"]["format_name"], "probe_argv": command[:-1] + [clip.name]}
    if case.get("b_frames"):
        types = [frame.get("pict_type") for frame in frames]
        if any(kind not in ("I", "P", "B") for kind in types) or "B" not in types:
            raise ValueError("MPEG-2 benchmark requires reordered B pictures")
        if any(frame.get("interlaced_frame") != 0 for frame in frames):
            raise ValueError("MPEG-2 benchmark requires progressive pictures")
        copy = ["ffmpeg", "-v", "error", "-i", str(clip), "-map", "0:v:0",
                "-c", "copy", "-f", "mpeg2video", "pipe:1"]
        elementary = subprocess.run(copy, capture_output=True, check=True).stdout
        _assert_group_headers(elementary)
        groups = sum(code == 0xB8 for _, code, _ in _start_code_units(elementary))
        if groups != len(keys):
            raise ValueError("MPEG-2 benchmark group headers differ from the random access points")
        result.update(picture_types=types, closed_gop_count=groups,
                      elementary_argv=copy[:4] + [clip.name] + copy[5:])
    return result


def generate_corpus_clip(output: Path, case: dict) -> dict:
    """Publish a small synthetic clip only after independent decoded evidence."""
    output.parent.mkdir(parents=True, exist_ok=True)
    fields = case.get("scan") == "interlaced-field"
    with tempfile.TemporaryDirectory(prefix="ocelli-video-corpus-") as scratch:
        temporary = Path(scratch) / "clip.bin"
        command = corpus_encoder_command(case, temporary)
        raw_digest = hashlib.sha256()
        with tempfile.TemporaryFile() as errors:
            process = subprocess.Popen(command, stdin=subprocess.PIPE, stderr=errors)
            assert process.stdin is not None
            try:
                for index in range(case["frames"]):
                    frame = raw_frame(index, case["width"], case["height"], case["depth"],
                                      case.get("scan"))
                    raw_digest.update(frame)
                    if fields:
                        process.stdin.write(b"".join(_field_planes(frame, case["width"], case["height"])))
                    else:
                        process.stdin.write(frame)
                process.stdin.close()
                if process.wait() != 0:
                    raise ValueError("host corpus encoder failed")
            finally:
                try:
                    if not process.stdin.closed:
                        try:
                            process.stdin.close()
                        except BrokenPipeError:
                            pass
                finally:
                    if process.poll() is None:
                        process.kill()
                    process.wait()
        if fields:
            temporary.write_bytes(_rewrite_field_picture_stream(
                temporary.read_bytes(), _FIELD_PICTURE_RATE_CODES[case["rate"]],
                case["height"]))
        observed = probe_corpus_clip(temporary, case)
        if case.get("scan") is not None:
            # The interlacing facts are read back from the clip's own headers
            # and recorded in the gold, so the published clip cannot silently
            # lose its field structure. The header probe doubles as the
            # record that the field-picture clip was rewritten, and every
            # group header is read back with its marker_bit and closed_gop
            # intact.
            data = temporary.read_bytes()
            headers = _probe_picture_headers(data)
            _assert_interlace_headers(case, headers)
            _assert_group_headers(data)
            if case["scan"] == "interlaced-frame":
                observed["field_dct"] = _probe_field_dct(data)
            observed["picture_headers"] = headers
        gold = decoded_gold(temporary, case["width"], case["height"], case["frames"],
                            case["depth"], case.get("scan"))
        output.write_bytes(temporary.read_bytes())
    versions = {}
    for tool in ("ffmpeg", "ffprobe"):
        versions[tool] = subprocess.run([tool, "-version"], capture_output=True, text=True, check=True).stdout.splitlines()[0]
    # Every argv records the clip by its bare name, never the path it was
    # built at, so two runs into two directories write identical gold. The
    # probe runs before publishing, so its recorded argv is renamed here.
    observed["probe_argv"] = observed["probe_argv"][:-1] + [output.name]
    return {"schemaVersion": 1, "case": case, "tools": versions, "encoder_argv": command[:-1] + [output.name],
            "decoder_argv": decoder_command(Path(output.name), case["depth"]), "source_depth": case["depth"],
            "source_sha256": raw_digest.hexdigest(), "clip_sha256": hashlib.sha256(output.read_bytes()).hexdigest(),
            "generator_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
            "identity_generator_sha256": hashlib.sha256(IDENTITY_SOURCE.read_bytes()).hexdigest(),
            "observed": observed, "decoded_frames": gold}


def _read_exact(stream, length: int) -> bytes:
    out = bytearray()
    while len(out) < length:
        chunk = stream.read(length - len(out))
        if not chunk:
            break
        out.extend(chunk)
    return bytes(out)


def _assert_interlace_band(plane, width: int, height: int, depth: int,
                           band_start: int) -> None:
    """Every decoded interlaced plane must carry the two source field levels.

    Whole-row means are read below the marker block, row 64 of a luma plane
    and row 32 of a 4:2:0 chroma plane, where every even row was sourced at
    INTERLACE_EVEN_LEVEL and every odd row at INTERLACE_ODD_LEVEL. A decoder
    that swaps field parity moves both means to the opposite level, and one
    that decodes a single field and line-doubles it collapses both means
    onto one level, so either defect leaves the stated tolerance and
    refuses publication. Depth 10 words are read through the shared
    right-aligned reader and compared at their own scale.
    """
    values = _ten_bit_words(plane) if depth == 10 else plane
    scale = 4 if depth == 10 else 1
    for parity, level in ((0, INTERLACE_EVEN_LEVEL), (1, INTERLACE_ODD_LEVEL)):
        total = sum(sum(values[y * width:(y + 1) * width])
                    for y in range(band_start + parity, height, 2))
        mean = total / ((height - band_start) // 2 * width)
        if abs(mean - level * scale) > INTERLACE_BAND_TOLERANCE * scale:
            raise ValueError("decoded interlaced field parity differs from the source levels")


def decoded_gold(clip: Path, width: int, height: int, frames: int, depth: int = 8,
                 scan: str | None = None) -> list[dict]:
    """Host ffmpeg decode, byte digests and all actual pixel identities."""
    command = decoder_command(clip, depth)
    size = width * height * (2 if depth == 10 else 1)
    with tempfile.TemporaryFile() as errors:
        process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=errors)
        assert process.stdout is not None
        try:
            result = []
            for index in range(frames):
                data = _read_exact(process.stdout, size * 3 // 2)
                if len(data) != size * 3 // 2:
                    raise ValueError("fixture decoder returned a short picture")
                if depth == 10:
                    _ten_bit_words(data)
                identity = identity_from_luma(data[:size], width, height, depth)
                if identity != index:
                    raise ValueError(f"fixture pixel identity {identity} differs from frame {index}")
                if scan is not None:
                    _assert_interlace_band(data[:size], width, height, depth, 64)
                    # Cb and Cr are field-distinct in the source as well, so
                    # a chroma field swap or line-doubling refuses too.
                    chroma_width, chroma_height = width // 2, height // 2
                    _assert_interlace_band(data[size:size + size // 4],
                                           chroma_width, chroma_height, depth, 32)
                    _assert_interlace_band(data[size + size // 4:],
                                           chroma_width, chroma_height, depth, 32)
                planes = (data[:size], data[size:size + size // 4], data[size + size // 4:])
                result.append({"n": index, "identity": identity,
                               **dict(zip(("y", "cb", "cr"),
                                          (hashlib.sha256(p).hexdigest() for p in planes)))})
            if process.stdout.read(1):
                raise ValueError("fixture decoder returned extra pictures")
            if process.wait() != 0:
                raise ValueError("host fixture decoder failed")
            return result
        finally:
            process.stdout.close()
            if process.poll() is None:
                process.kill()
            process.wait()


def probe_clip(clip: Path, definition: dict) -> dict:
    """Confirm actual codec, visible grid, rate and random access positions."""
    command = ["ffprobe", "-v", "error", "-threads", "1", "-select_streams", "v:0", "-show_frames",
               "-show_entries", "stream=codec_name,profile,level,width,height,pix_fmt,r_frame_rate:frame=key_frame",
               "-of", "json", str(clip)]
    observed = json.loads(subprocess.run(command, capture_output=True, text=True, check=True).stdout)
    streams, frames = observed.get("streams"), observed.get("frames")
    if not isinstance(streams, list) or len(streams) != 1 or not isinstance(frames, list):
        raise ValueError("fixture probe has no unique video stream and frame list")
    expected = {"codec_name": "h264", "profile": "High", "level": 41,
                "width": definition["width"], "height": definition["height"],
                "pix_fmt": "yuv420p", "r_frame_rate": f"{definition['rate']}/1"}
    if any(streams[0].get(key) != value for key, value in expected.items()):
        raise ValueError("actual fixture codec, profile, dimensions or rate differs")
    if len(frames) != definition["frames"] or any(frame.get("key_frame") not in (0, 1) for frame in frames):
        raise ValueError("actual fixture frame count or key-frame facts differ")
    keys = [index for index, frame in enumerate(frames) if frame["key_frame"] == 1]
    if keys != list(range(0, definition["frames"], definition["gop"])):
        raise ValueError("actual fixture random access positions differ from its GOP")
    return {"stream": streams[0], "frames": len(frames), "random_access": keys}


def generate(output: Path, name: str) -> dict:
    """Generate one fixed workload, with no playback or process sampler."""
    definition = WORKLOADS[name]
    width, height, frames, rate, gop = (definition[k] for k in ("width", "height", "frames", "rate", "gop"))
    output.mkdir(parents=True, exist_ok=True)
    target = output / f"video_{name}.mp4"
    version = subprocess.run(["ffmpeg", "-version"], capture_output=True, text=True, check=True).stdout.splitlines()[0]
    with tempfile.TemporaryDirectory(prefix="ocelli-video-synth-") as scratch:
        temporary = Path(scratch) / target.name
        command = encoder_command(width, height, rate, gop, temporary)
        with tempfile.TemporaryFile() as errors:
            process = subprocess.Popen(command, stdin=subprocess.PIPE, stderr=errors)
            assert process.stdin is not None
            try:
                for index in range(frames):
                    process.stdin.write(raw_frame(index, width, height))
                process.stdin.close()
                if process.wait() != 0:
                    raise ValueError("host fixture encoder failed")
            finally:
                try:
                    if not process.stdin.closed:
                        try:
                            process.stdin.close()
                        except BrokenPipeError:
                            pass
                finally:
                    if process.poll() is None:
                        process.kill()
                    process.wait()
        observed = probe_clip(temporary, definition)
        gold = decoded_gold(temporary, width, height, frames)
        # Only publish after all decoded identities, including256..299, pass.
        target.write_bytes(temporary.read_bytes())
    record = {"workload": name, **definition, "codec": "h264", "profile": "High", "level": "4.1",
              "container": "mp4", "ffmpeg": version, "encoder_argv": command[:-1] + [target.name],
              "generator_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
              "identity_generator_sha256": hashlib.sha256(IDENTITY_SOURCE.read_bytes()).hexdigest(),
              "clip_sha256": hashlib.sha256(target.read_bytes()).hexdigest(),
              "observed": observed, "decoded_frames": gold}
    (output / f"video_{name}_gold.json").write_text(json.dumps(record, indent=2) + "\n")
    return record


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--workload", choices=tuple(WORKLOADS), required=True)
    args = parser.parse_args()
    generate(args.out, args.workload)


if __name__ == "__main__":
    main()
