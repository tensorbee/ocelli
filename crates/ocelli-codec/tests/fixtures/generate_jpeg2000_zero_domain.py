#!/usr/bin/env python3
"""Generate the F-270 zero-domain and coefficient-domain supplemental
fixtures: the qualified one-pixel odd-origin controls, the x-only and
y-only zero-reduced-axis controls, the existing-empty-precinct
discriminator, and the oversized-positive-pass-QCD coefficient-domain
reproducer, each with its OpenJPEG 2.5.4 reference decode.

These supplemental controls sit outside the fixed 42-case measurement
matrix of ``generate_jpeg2000_matrix.py`` and change none of its counts
or source pins. Two coordinator amendments own them:

- The zero-precinct resolution amendment (T.800 B-14 and B-16): a
  resolution whose reduced tile-component domain has zero extent on
  either axis carries no precincts and therefore no packets, while an
  existing precinct whose bands contribute no code-blocks still
  requires its empty packet header (B.6, B.9).
- The coefficient-domain amendment: a positive-pass code-block supports
  at most 31 magnitude bit-planes in the ``u32`` magnitude / ``i32``
  signed reconstruction representation, refused with a named error
  before any shift or signed conversion; the zero-pass all-zero
  shortcut stays accepted.

Constructions, all independently qualified by the rule that OpenJPEG's
decode equals every hand-defined source sample:

- ``one_pixel_odd_32769``, ``one_pixel_odd_40000``,
  ``one_pixel_odd_48064``: a 65 by 65 constant image at stored value v,
  encoded ``-F 65,65,1,16,u -n 3 -d 1,1 -T 1,1 -t 64,64`` onto the
  canvas [1, 66) x [1, 66). The four tile-parts cover [1, 65) and the
  true one-pixel tile [65, 66) on each axis. The retained final
  tile-part is isolated with its coding bytes unchanged: the shared
  main header keeps its endpoints (66, 66), the image and tile-grid
  origins move to (65, 65), and the sole tile-part is reindexed from
  Isot 3 to 0. OpenJPEG decodes each isolated stream to exactly v.
- ``axis_x_only_32769``: the same 65 by 65 constant encoded
  ``-d 1,0 -T 1,0``, whose final tile is the true one-pixel tile
  [65, 66) x [64, 65). Its B-14 reduced domains are empty on x and
  nonempty on y at resolutions 0 and 1, so only resolution 2 has
  packets. Isolated with origins (65, 64) and endpoints (66, 65).
- ``axis_y_only_32769``: the mirror with ``-d 0,1 -T 0,1``, final tile
  [64, 65) x [65, 66), isolated with origins (64, 65) and endpoints
  (65, 66).
- ``even_origin_one_pixel_32769``: a one-pixel extent at offset
  (64, 64) with tile-grid origin (64, 64), so the sole tile
  [64, 65) x [64, 65) is its own image and no isolation is needed.
  Every resolution has a nonempty reduced domain, so packets exist at
  all three resolutions even where a band's B-15 domain is empty: this
  is the existing-empty-precinct positive control, asserting that the
  B-16 skip consumes nothing here. It does not discriminate a shortcut
  that skips resolutions whose bands are all empty, because the tile
  carries no high-band data and that shortcut's decode stays exact on
  it; the varied even-origin one-by-two fixture below is that
  discriminator.
- ``even_origin_1x2_varied``: a one-by-two extent at offset (64, 64)
  with tile-grid origin (64, 64), source sample
  ``(7919*x + 313*y + 47*x*y) mod 65536``. Resolution 1's reduced
  domain [32, 33) x [32, 33) is nonempty while its B-15 bands are all
  zero-size, and resolution 2's LH_1 [32, 33) x [32, 33) carries a
  nonzero coefficient: a shortcut that skips a resolution whose bands
  are all empty drops resolution 1's required header and loses LH_1,
  so this fixture is the discriminator that fails that shortcut while
  the zero-domain fixtures and the 1x1 positive control stay correct
  under it.
- ``coefficient_domain_71``: the 71 by 71 source
  ``sample(x, y) = (7919*x + 313*y + 47*x*y) mod 65536``, unsigned
  16-bit big-endian, encoded ``-F 71,71,1,16,u -n 3 -d 1,1 -T 1,1 -t
  64,64``. OpenJPEG's decode equals the source exactly.
- ``coefficient_domain_71_oversized_qcd``: the same codestream with
  only its QCD edited, guard bits 7 and every style-0 exponent 31.
  These are representable header fields; the edit is a malformed-input
  robustness control, not evidence that the edited stream is
  well-formed. Its positive-pass budgets are 37 planes, above the 31
  the coefficient representation supports.

References are decoded with opj_decompress 2.5.4 to PGX and converted
to the adapter's ``out`` container: unsigned little-endian 16-bit
words. The generator refuses any reference that differs from the
hand-defined source samples.

Run with ``--write`` to (re)generate the tracked ``.j2k`` and
``*_openjpeg.raw`` bytes. Run without arguments to re-encode
everything in a temporary directory and verify the tracked bytes and
the recorded digests, refusing a mismatch.
"""

from __future__ import annotations

import argparse
import hashlib
import struct
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
OPJ_COMPRESS = "/opt/homebrew/bin/opj_compress"
OPJ_DECOMPRESS = "/opt/homebrew/bin/opj_decompress"
TOOLS = {
    "opj_compress": "2.5.4, sha256 faaaf7fb212b40f07989ff12c5a9e8a6a30b917b7a54c3603dad0be36d9f98f9",
    "opj_decompress": "2.5.4, sha256 29f46b837c299a9001d73ec07ec39f157d80c3fa482c3b91121189302ce0282a",
}

# Tracked digests, SHA-256. A moved digest re-opens the record rather
# than being edited to fit.
DIGESTS = {
    "one_pixel_odd_32769.j2k": "9d9369b989c8676f60a88193bd4d8a1883fcc956efdb97bcbac27f9ceed808e5",
    "one_pixel_odd_32769_openjpeg.raw": "3be90d393f91241448d7dceadad32d91c1c94f307805937b46ed01ea669c17c3",
    "one_pixel_odd_40000.j2k": "1e9a8031c8ecbbd3c7f81f76a323dce07174944a1c528d50532bef14f1d9408f",
    "one_pixel_odd_40000_openjpeg.raw": "ac7b7d34e3d4bbc6baaee4ef5f6a79d03d1b138b8fe73e3d67d83fbaf3eefda1",
    "one_pixel_odd_48064.j2k": "d8cfab480a14a3b3ea9eae123666543e1b0ad13f5b0cbb3b9c13746ebecaa9ed",
    "one_pixel_odd_48064_openjpeg.raw": "cf9092c7c774b7bd4382c2ce341b162b72b320d8c01fd5d1f1e407c33c2de02e",
    "axis_x_only_32769.j2k": "82ac67a43f5d8fb01f3c4e806e2bc1613f7d981493378356b0f4ae3c22effccd",
    "axis_x_only_32769_openjpeg.raw": "3be90d393f91241448d7dceadad32d91c1c94f307805937b46ed01ea669c17c3",
    "axis_y_only_32769.j2k": "2bd1847180f7cde6ad312e159914d4ed380bfc1005df9aac3b0ca5676224780f",
    "axis_y_only_32769_openjpeg.raw": "3be90d393f91241448d7dceadad32d91c1c94f307805937b46ed01ea669c17c3",
    "even_origin_one_pixel_32769.j2k": "2f572446ad76949d490a159adf6d6a4b1ff8b8baa52b8e39fdaf4510405416f5",
    "even_origin_one_pixel_32769_openjpeg.raw": "3be90d393f91241448d7dceadad32d91c1c94f307805937b46ed01ea669c17c3",
    "even_origin_1x2_varied.j2k": "d13836bc19fb0b2161fb8e619f2d9c4cd6ffcc92effae989b6d6426ccc16eaef",
    "even_origin_1x2_varied_openjpeg.raw": "6f6aaf6d6f18dcfc45567289834518b3609f81a2bda2bce9ca0d80f28a10dfcd",
    "coefficient_domain_71.j2k": "233d36ae1c7f1481fbfeee57451bab765399747c58b53c55c9d614773845d32e",
    "coefficient_domain_71_openjpeg.raw": "eee2d7d6ea790bd8d00dde983cdf1d09325776457a877162d748ba206b429ee3",
    "coefficient_domain_71_oversized_qcd.j2k": "92f89b02ecdf355bc19fa3e4a3334657a0b9f958bc7a9ef7746b5876e180f418",
}


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def run(cmd: list[str]) -> None:
    proc = subprocess.run(cmd, capture_output=True, text=True)
    if proc.returncode != 0:
        raise SystemExit(
            f"FAILED ({proc.returncode}) {' '.join(cmd)}\n{proc.stdout}\n{proc.stderr}"
        )


# ── Source images ─────────────────────────────────────────────────────────────


def constant_raw(path: Path, w: int, h: int, value: int) -> None:
    """One unsigned 16-bit component, big-endian, as opj's raw input wants."""
    body = bytearray()
    for _ in range(w * h):
        body += struct.pack(">H", value)
    path.write_bytes(bytes(body))


def varied71_raw(path: Path) -> None:
    body = bytearray()
    for y in range(71):
        for x in range(71):
            body += struct.pack(">H", (7919 * x + 313 * y + 47 * x * y) % 65536)
    path.write_bytes(bytes(body))


# ── Codestream surgery ────────────────────────────────────────────────────────


def tile_parts(cod: bytes) -> list[tuple[int, int, int]]:
    """(Isot, SOT offset, Psot) for every tile-part, walking Psot links."""
    if cod[:2] != b"\xff\x4f":
        raise ValueError("not a J2K codestream")
    parts = []
    p = 2
    while p < len(cod):
        marker = cod[p:p + 2]
        if marker == b"\xff\xd9":
            break
        if marker == b"\xff\x90":
            isot = int.from_bytes(cod[p + 4:p + 6], "big")
            psot = int.from_bytes(cod[p + 6:p + 10], "big")
            parts.append((isot, p, psot))
            p += psot if psot else 12
            continue
        p += 2 + int.from_bytes(cod[p + 2:p + 4], "big")
    return parts


def isolate_final_tile(cod: bytes, origins: tuple[int, int, int, int]) -> bytes:
    """Retain the main header and the final tile-part, move the SIZ image
    and tile-grid origins to `origins` (XOsiz, YOsiz, XTOsiz, YTOsiz) with
    the endpoints and tile extents retained, and reindex the sole
    tile-part to Isot 0. Coding bytes are untouched."""
    parts = tile_parts(cod)
    main_end = parts[0][1]
    isot, sot, psot = parts[-1]
    main = bytearray(cod[:main_end])
    siz = main.index(b"\xff\x51")

    def set32(offset: int, value: int) -> None:
        main[offset:offset + 4] = int(value).to_bytes(4, "big")

    # SIZ: marker, Lsiz, Rsiz, Xsiz+6, Ysiz+10, XOsiz+14, YOsiz+18,
    # XTsiz+22, YTsiz+26, XTOsiz+30, YTOsiz+34. Endpoints and extents stay.
    set32(siz + 14, origins[0])
    set32(siz + 18, origins[1])
    set32(siz + 30, origins[2])
    set32(siz + 34, origins[3])
    tile = bytearray(cod[sot:sot + psot])
    if int.from_bytes(tile[4:6], "big") != isot:
        raise ValueError("final tile-part Isot mismatch")
    tile[4:6] = int(0).to_bytes(2, "big")
    return bytes(main) + bytes(tile) + b"\xff\xd9"


def edit_qcd(cod: bytes, guard: int, exponent: int) -> bytes:
    """Retarget the style-0 QCD's guard bits and every per-band exponent.
    Segment lengths are unchanged, so all packet bytes stay in place."""
    out = bytearray(cod)
    qcd = out.index(b"\xff\x5c")
    length = int.from_bytes(out[qcd + 2:qcd + 4], "big")
    out[qcd + 4] = (guard << 5) | 0x00
    for i in range(length - 3):
        out[qcd + 5 + i] = exponent << 3
    return bytes(out)


# ── Reference reading ─────────────────────────────────────────────────────────


def reference_raw(pgx: Path, expected: list[int]) -> bytes:
    """opj's PGX decode as the adapter's out container: unsigned
    little-endian 16-bit words. Refuses any disagreement with the
    hand-defined source samples."""
    raw = pgx.read_bytes()
    newline = raw.index(b"\n")
    tokens = raw[:newline].decode("ascii").split()
    if tokens[:2] != ["PG", "ML"] or tokens[2] != "+" or int(tokens[3]) != 16:
        raise ValueError(f"unexpected PGX header in {pgx.name}")
    w, h = int(tokens[4]), int(tokens[5])
    body = raw[newline + 1:]
    samples = [int.from_bytes(body[i * 2:i * 2 + 2], "big") for i in range(w * h)]
    if samples != expected:
        raise ValueError(
            f"{pgx.name}: OpenJPEG decode {samples[:8]} differs from the "
            f"hand-defined source {expected[:8]}"
        )
    return struct.pack("<%dH" % len(samples), *samples)


def decode_reference(codestream: Path, out: Path, expected: list[int]) -> None:
    run([OPJ_DECOMPRESS, "-i", str(codestream), "-o", str(out) + ".pgx"])
    # opj names single-component output with a _0 suffix.
    component = Path(str(out) + "_0.pgx") if Path(str(out) + "_0.pgx").exists() else Path(str(out) + ".pgx")
    out.write_bytes(reference_raw(component, expected))


# ── The fixtures ──────────────────────────────────────────────────────────────


def build(work: Path) -> dict[str, bytes]:
    built: dict[str, bytes] = {}

    def encode(raw: Path, tag: str, offset: tuple[int, int], torigin: tuple[int, int],
               extent: tuple[int, int] = (65, 65)) -> Path:
        out = work / f"{tag}.j2k"
        run([OPJ_COMPRESS, "-i", str(raw), "-o", str(out),
             "-F", f"{extent[0]},{extent[1]},1,16,u", "-n", "3",
             "-d", f"{offset[0]},{offset[1]}",
             "-T", f"{torigin[0]},{torigin[1]}", "-t", "64,64"])
        return out

    def reference(codestream: Path, tag: str, expected: list[int]) -> None:
        target = work / f"{tag}_openjpeg.raw"
        decode_reference(codestream, target, expected)
        built[f"{tag}.j2k"] = codestream.read_bytes()
        built[f"{tag}_openjpeg.raw"] = target.read_bytes()

    # The three qualified one-pixel odd-origin constants: the final
    # tile-part of the canvas [1, 66) x [1, 66), isolated with origins
    # moved to (65, 65) and endpoints (66, 66) retained.
    for value in (32769, 40000, 48064):
        raw = work / f"const65_{value}.raw"
        constant_raw(raw, 65, 65, value)
        tag = f"one_pixel_odd_{value}"
        full = encode(raw, f"full65_{value}", (1, 1), (1, 1))
        isolated = work / "isolated.j2k"
        isolated.write_bytes(isolate_final_tile(full.read_bytes(), (65, 65, 65, 65)))
        reference(isolated, tag, [value])

    # x-only and y-only zero-reduced-axis true one-pixel tiles.
    raw = work / "const65_32769.raw"
    for tag, offset, torigin, origins, endpoints in (
        ("axis_x_only_32769", (1, 0), (1, 0), (65, 64, 65, 64), (66, 65)),
        ("axis_y_only_32769", (0, 1), (0, 1), (64, 65, 64, 65), (65, 66)),
    ):
        full = encode(raw, f"full_{tag}", offset, torigin)
        isolated = work / "isolated.j2k"
        isolated.write_bytes(isolate_final_tile(full.read_bytes(), origins))
        # Endpoints are retained by the surgery, so assert them.
        cod = isolated.read_bytes()
        siz = cod.index(b"\xff\x51")
        for field, want in ((6, endpoints[0]), (10, endpoints[1])):
            got = int.from_bytes(cod[siz + field:siz + field + 4], "big")
            if got != want:
                raise ValueError(f"{tag}: endpoint at SIZ+{field} is {got}, want {want}")
        reference(isolated, tag, [32769])

    # The existing-empty-precinct positive control: a one-pixel extent at
    # offset (64, 64) whose sole tile [64, 65) x [64, 65) needs no
    # surgery. Resolutions 0 to 2 all carry precincts; the bands at
    # resolutions 1 and 2 are partly empty per B-15. This control does
    # not discriminate the skip-empty-bands shortcut (no high-band data
    # exists to lose); the varied one-by-two fixture below does.
    raw = work / "const1_32769.raw"
    constant_raw(raw, 1, 1, 32769)
    tag = "even_origin_one_pixel_32769"
    sole = encode(raw, tag, (64, 64), (64, 64), extent=(1, 1))
    reference(sole, tag, [32769])

    # The skip-empty-bands discriminator with surviving detail content:
    # a one-by-two extent at offset (64, 64) whose sole tile
    # [64, 65) x [64, 66) needs no surgery. Resolution 1's B-15 bands are
    # all zero-size while its reduced domain [32, 33) x [32, 33) is
    # nonempty, so its packet header is required, and resolution 2's LH_1
    # [32, 33) x [32, 33) carries the nonzero detail coefficient a
    # skip-empty-resolutions shortcut would lose. The source is the
    # checkpoint formula so the lost coefficient is observable.
    raw = work / "varied1x2.raw"
    body = bytearray()
    for y in range(2):
        for x in range(1):
            body += struct.pack(">H", (7919 * x + 313 * y + 47 * x * y) % 65536)
    raw.write_bytes(bytes(body))
    tag = "even_origin_1x2_varied"
    sole = encode(raw, tag, (64, 64), (64, 64), extent=(1, 2))
    reference(sole, tag, [(7919 * x + 313 * y + 47 * x * y) % 65536
                          for y in range(2) for x in range(1)])

    # The coefficient-domain reproducer and its oversized-QCD edit.
    raw = work / "varied71.raw"
    varied71_raw(raw)
    expected = [(7919 * x + 313 * y + 47 * x * y) % 65536 for y in range(71) for x in range(71)]
    valid = encode(raw, "coefficient_domain_71", (1, 1), (1, 1), extent=(71, 71))
    reference(valid, "coefficient_domain_71", expected)
    edited = work / "coefficient_domain_71_oversized_qcd.j2k"
    edited.write_bytes(edit_qcd(valid.read_bytes(), guard=7, exponent=31))
    built["coefficient_domain_71_oversized_qcd.j2k"] = edited.read_bytes()

    return built


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()

    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        built = build(work)

    problems = []
    if args.write:
        for name, data in built.items():
            (HERE / name).write_bytes(data)
            print(f"wrote {name} ({len(data)} bytes, sha256 {sha256(data)})")
    for name, data in built.items():
        tracked = HERE / name
        if not tracked.exists():
            problems.append(f"{name}: tracked bytes are absent")
            continue
        actual = tracked.read_bytes()
        if actual != data:
            problems.append(f"{name}: regenerated bytes differ from tracked bytes")
        want = DIGESTS.get(name)
        if want is None:
            problems.append(f"{name}: no recorded digest")
        elif sha256(actual) != want:
            problems.append(f"{name}: tracked digest moved")
    if problems:
        for problem in problems:
            print(f"FAILED: {problem}")
        return 1
    print(f"OK: {len(built)} supplemental fixtures regenerate byte-identically "
          f"and match their recorded digests")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
