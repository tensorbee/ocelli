#!/usr/bin/env python3
"""Generate the six F-271 ICC profile fixtures in the test builders' shape.

F-271. Writes the six minimal matrix/TRC profiles the AC12 comparison and the
`verify_icc_inverse` instrument measure, into
`crates/ocelli-pixel/tests/fixtures/icc/`, byte for byte in the shape the
`profile`, `xyz`, `curv` and `para` builders of `crates/ocelli-pixel/tests/icc.rs`
assemble: the 7.2 header, a six-tag table, each payload padded to its
four-byte boundary, the size field written last. The pin test
`icc_fixtures_match_the_test_builders` in the same file is the regression that
keeps the committed bytes and the builders identical.

Only the Python standard library is used. The corpus generator
`scripts/corpus_synth.py` cannot be reused: it emits nine tags, an MD5 profile
ID, rendering intent 1 and a date, so its bytes can never equal the six-tag
builders' output, and `table2` and `adobe` are not among its kinds at all.

Provenance. The four sRGB-colourant words are the s15Fixed16 encodings of the
decimals the ICC's sRGB characterisation note (registry.color.org, April 2015)
publishes as its B.2 D50 colourants, the same words `tests/icc.rs` encodes as
R_XYZ, G_XYZ and B_XYZ. The Adobe words are the Adobe RGB 1998 D50 colourants
as the existing fixtures already encode them, `tests/icc.rs`'s ADOBE_R_XYZ,
ADOBE_G_XYZ and ADOBE_B_XYZ; the four-page sRGB note publishes no Adobe
colourants. The curves are the fixtures' own: identity `curv 0x0100`, the
Adobe gamma `curv 0x0233`, the two-entry linear table `curv [0x0000,
0xFFFF]`, and the `para` type 3 carrying the IEC 61966-2-1 decode parameters.
The D50 PCS illuminant words are ICC.1:2022 7.2.16 as 0xF6D6, 0x10000, 0xD32D.
No profile here is copied from any shipped profile; every byte is assembled
from the published words. The `lut` profile is deliberately absent: a
lookup-table profile is refused, not measured.

Regenerating over the committed files must print the same sizes and SHA-256s
and leave `git diff` empty.
"""

import hashlib
from pathlib import Path

FIXTURES = Path("crates/ocelli-pixel/tests/fixtures/icc")

# ICC.1:2022 7.2.16, the PCS illuminant as the fixtures' header carries it.
D50_WORDS = bytes(
    [0x00, 0x00, 0xF6, 0xD6, 0x00, 0x01, 0x00, 0x00, 0x00, 0x00, 0xD3, 0x2D]
)

# The sRGB note's B.2 D50 colourants, each decimal times 65,536 rounded to the
# nearest whole step. Same words `tests/icc.rs` encodes as R_XYZ, G_XYZ, B_XYZ.
R_XYZ = [0x0000_6FA0, 0x0000_38F2, 0x0000_038F]
G_XYZ = [0x0000_6296, 0x0000_B78A, 0x0000_18DA]
B_XYZ = [0x0000_24A0, 0x0000_0F85, 0x0000_B6C4]

# The Adobe RGB 1998 D50 colourants, encoded the same way. Same words
# `tests/icc.rs` encodes as ADOBE_R_XYZ, ADOBE_G_XYZ, ADOBE_B_XYZ.
ADOBE_R_XYZ = [0x0000_9C18, 0x0000_4FA5, 0x0000_04FC]
ADOBE_G_XYZ = [0x0000_348D, 0x0000_A02C, 0x0000_0F95]
ADOBE_B_XYZ = [0x0000_2631, 0x0000_102F, 0x0000_BE9C]

# The IEC 61966-2-1 decode parameters as s15Fixed16Number words, the same
# five `tests/icc.rs` passes to `para` for the type 3 curve.
SRGB_PARA_WORDS = [0x0002_6666, 0x0000_F2A7, 0x0000_0D59, 0x0000_13D0, 0x0000_0A5B]


def profile(class_tag: bytes, space: bytes, pcs: bytes, tags: list) -> bytes:
    """The 7.2 header over the 7.3 tag table, mirrors `tests/icc.rs::profile`."""
    out = bytearray(128)
    # 7.2.4 version 4.4.0.0.
    out[8:12] = bytes([0x04, 0x40, 0x00, 0x00])
    out[12:16] = class_tag
    out[16:20] = space
    out[20:24] = pcs
    out[36:40] = b"acsp"
    out[68:80] = D50_WORDS
    entries = bytearray()
    entries += len(tags).to_bytes(4, "big")
    offset = 128 + 4 + len(tags) * 12
    for signature, payload in tags:
        entries += signature
        entries += offset.to_bytes(4, "big")
        entries += len(payload).to_bytes(4, "big")
        offset += len(payload)
        offset = (offset + 3) // 4 * 4
    out += entries
    for _signature, payload in tags:
        out += payload
        while len(out) % 4:
            out.append(0)
    out[0:4] = len(out).to_bytes(4, "big")
    return bytes(out)


def xyz(value: list) -> bytes:
    """An `XYZType` payload, ICC.1:2022 10.31 Table 85."""
    out = bytearray(20)
    out[0:4] = b"XYZ "
    for index, word in enumerate(value):
        out[8 + index * 4 : 12 + index * 4] = word.to_bytes(4, "big")
    return bytes(out)


def curv(entries: list) -> bytes:
    """A `curveType` payload, ICC.1:2022 10.6 Table 35."""
    out = bytearray(12 + len(entries) * 2)
    out[0:4] = b"curv"
    out[8:12] = len(entries).to_bytes(4, "big")
    for index, entry in enumerate(entries):
        out[12 + index * 2 : 14 + index * 2] = entry.to_bytes(2, "big")
    return bytes(out)


def para(function: int, parameters: list) -> bytes:
    """A `parametricCurveType` payload, ICC.1:2022 10.18 Table 67."""
    out = bytearray(12 + len(parameters) * 4)
    out[0:4] = b"para"
    out[8:10] = function.to_bytes(2, "big")
    for index, parameter in enumerate(parameters):
        out[12 + index * 4 : 16 + index * 4] = parameter.to_bytes(4, "big")
    return bytes(out)


def six_tag(colourants: list, curves: list) -> bytes:
    """The six-tag matrix profile: rXYZ gXYZ bXYZ rTRC gTRC bTRC."""
    red, green, blue = colourants
    return profile(
        b"mntr",
        b"RGB ",
        b"XYZ ",
        [
            (b"rXYZ", xyz(red)),
            (b"gXYZ", xyz(green)),
            (b"bXYZ", xyz(blue)),
            (b"rTRC", curves[0]),
            (b"gTRC", curves[1]),
            (b"bTRC", curves[2]),
        ],
    )


def main() -> None:
    profiles = {
        # Identity TRC, the sRGB note's printed colourants.
        "gamma1.icc": six_tag(
            [R_XYZ, G_XYZ, B_XYZ], [curv([0x0100])] * 3
        ),
        # The Adobe gamma 563/256, the sRGB colourants.
        "gamma22.icc": six_tag(
            [R_XYZ, G_XYZ, B_XYZ], [curv([0x0233])] * 3
        ),
        # The IEC 61966-2-1 decode as a `para` type 3, the sRGB colourants.
        "srgb_para.icc": six_tag(
            [R_XYZ, G_XYZ, B_XYZ],
            [para(3, SRGB_PARA_WORDS)] * 3,
        ),
        # The colourant swap: rXYZ holds the green colourant, gXYZ the red.
        "swap.icc": six_tag(
            [G_XYZ, R_XYZ, B_XYZ], [curv([0x0100])] * 3
        ),
        # The two-entry table spanning the input range exactly.
        "table2.icc": six_tag(
            [R_XYZ, G_XYZ, B_XYZ], [curv([0x0000, 0xFFFF])] * 3
        ),
        # The Adobe RGB 1998 colourants with the Adobe gamma.
        "adobe.icc": six_tag(
            [ADOBE_R_XYZ, ADOBE_G_XYZ, ADOBE_B_XYZ], [curv([0x0233])] * 3
        ),
    }
    FIXTURES.mkdir(parents=True, exist_ok=True)
    for name, payload in profiles.items():
        (FIXTURES / name).write_bytes(payload)
        digest = hashlib.sha256(payload).hexdigest()
        print(f"{name}\t{len(payload)}\t{digest}")


if __name__ == "__main__":
    main()
