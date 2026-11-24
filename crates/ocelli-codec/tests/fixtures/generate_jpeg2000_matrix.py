#!/usr/bin/env python3
"""Generate the F-270 measurement matrix: 42 tracked codestreams and their
OpenJPEG 2.5.4 reference decodes in DICOM container bytes.

Twelve distinct source images, eleven 64 by 64 and one 65 by 63:

- m8, m12, m16: an x ramp to full scale with a small y term and a
  deterministic noise band in rows 40 to 43, at 8, 12 and 16 bits.
- c8, c12, c16: the saturated RGB reference with pure red, green, blue and
  white corners at the same three precisions, MCT 1.
- m16_65x63: the 16-bit ramp at 65 by 63 for the odd-origin rows.
- ct12, ct16: the pinned CT-like signed monochrome source, 64 by 64, centre
  (31.5, 31.5): ``r2 <= 64`` gives ``hi``, else ``r2 <= 400`` gives noise,
  else ``lo``, with ``lo = -2^(bits-1)``, ``hi = 2^(bits-1) - 1``, noise
  ``n = (x*2654435761 + y*40503) & 0xFFFF`` and value
  ``min(hi, lo + n*(hi-lo)//0xFFFF)``, written as raw signed 16-bit
  big-endian words and encoded with ``-F 64,64,1,bits,s``.
- sc16: the pinned signed colour source, the CT-like source per channel with
  distinct additive noise phases 0, 21845 and 43690, component-sequential
  raw, encoded with ``-F 64,64,3,16,s``.
- ct16c32: the CT-like 16-bit signed source at centre (32, 32), the
  synthesized-marker reproducer source.
- ct16c32u: the unsigned reproducer source, the same construction with
  ``lo = 0``, ``hi = 65535``, centre (32, 32), unsigned big-endian words.

References are decoded with opj_decompress 2.5.4 to PGX at the declared
precision and converted to the DICOM container bytes the adapter's `out`
buffer holds: unsigned 8-bit one byte per sample, 12 and 16 bit unsigned
little-endian 16-bit words, signed little-endian two's-complement 16-bit
words, colour interleaved. PGX words carry the sample in the low bits, so the
reader masks to the declared precision before sign extension.

Run with ``--write`` to (re)generate the tracked ``.j2k`` and
``*_openjpeg.raw`` bytes and the digest report. Run without arguments to
re-encode everything in a temporary directory and verify the tracked bytes
and the recorded digests, refusing a mismatch.
"""

from __future__ import annotations

import argparse
import json
import struct
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPORT = HERE / "generate_jpeg2000_matrix.json"
OPJ_COMPRESS = "/opt/homebrew/bin/opj_compress"
OPJ_DECOMPRESS = "/opt/homebrew/bin/opj_decompress"
TOOLS = {
    "opj_compress": "2.5.4, sha256 faaaf7fb212b40f07989ff12c5a9e8a6a30b917b7a54c3603dad0be36d9f98f9",
    "opj_decompress": "2.5.4, sha256 29f46b837c299a9001d73ec07ec39f157d80c3fa482c3b91121189302ce0282a",
}


def sha256(data: bytes) -> str:
    return hashlib_sha256(data).hexdigest()


def hashlib_sha256(data: bytes):
    import hashlib
    return hashlib.sha256(data)


def run(cmd: list[str]) -> None:
    proc = subprocess.run(cmd, capture_output=True, text=True)
    if proc.returncode != 0:
        raise SystemExit(
            f"FAILED ({proc.returncode}) {' '.join(cmd)}\n{proc.stdout}\n{proc.stderr}"
        )


# ── Source images ─────────────────────────────────────────────────────────────


def ramp16(x: int, y: int, w: int) -> int:
    v = x * 65535 // (w - 1)
    v += y * 7
    if 40 <= y < 44:
        v ^= (x * 2654435761 + y * 40503) & 0x3FF
    return min(v, 65535)


def mono_pixels(w: int, h: int, bits: int) -> list[int]:
    shift = 16 - bits
    return [ramp16(x, y, w) >> shift for y in range(h) for x in range(w)]


def colour_pixels(w: int, h: int, bits: int) -> list[tuple[int, int, int]]:
    shift = 16 - bits

    def base(x: int, y: int) -> tuple[int, int, int]:
        if (x, y) == (0, 0):
            return (65535, 0, 0)
        if (x, y) == (63, 0):
            return (0, 65535, 0)
        if (x, y) == (0, 63):
            return (0, 0, 65535)
        if (x, y) == (63, 63):
            return (65535, 65535, 65535)
        return (
            ramp16(x, y, w),
            ramp16((x + 21) % w, y, w),
            ramp16(x, (y + 21) % h, w),
        )

    return [tuple(v >> shift for v in base(x, y)) for y in range(h) for x in range(w)]


def write_pnm(path: Path, pixels, bits: int, colour: bool, w: int, h: int) -> None:
    maxval = (1 << bits) - 1
    magic = "P6" if colour else "P5"
    if colour:
        rows = pixels
    else:
        rows = [(v,) for v in pixels]
    body = b"".join(
        (struct.pack(">H", v) if maxval > 255 else bytes([v])) for row in rows for v in row
    )
    path.write_bytes(f"{magic}\n{w} {h}\n{maxval}\n".encode() + body)


def ct_pixel(x: int, y: int, bits: int, cx: float, cy: float, phase: int, unsigned: bool) -> int:
    if unsigned:
        lo, hi = 0, (1 << bits) - 1
    else:
        lo, hi = -(1 << (bits - 1)), (1 << (bits - 1)) - 1
    r2 = (x - cx) ** 2 + (y - cy) ** 2
    if r2 <= 64:
        return hi
    if r2 <= 400:
        n = (x * 2654435761 + y * 40503 + phase) & 0xFFFF
        return min(hi, lo + n * (hi - lo) // 0xFFFF)
    return lo


def write_ct_raw(path: Path, w: int, h: int, bits: int, cx: float, cy: float,
                 phases: tuple[int, ...] = (0,), unsigned: bool = False) -> None:
    """Component-sequential raw, opj's raw layout."""
    body = bytearray()
    for phase in phases:
        for y in range(h):
            for x in range(w):
                v = ct_pixel(x, y, bits, cx, cy, phase, unsigned)
                body += struct.pack(">H" if unsigned else ">h", v)
    path.write_bytes(bytes(body))


# ── Reference reading ─────────────────────────────────────────────────────────


def read_pgx(path: Path) -> tuple[int, int, bool, int, list[int]]:
    """One PGX component: width, height, signed, precision, and the masked,
    sign-extended samples in row-major order."""
    raw = path.read_bytes()
    newline = raw.index(b"\n")
    header = raw[:newline].decode("ascii")
    tokens = header.split()
    if tokens[0] != "PG" or tokens[1] != "ML":
        raise ValueError(f"unexpected PGX header in {path.name}: {header}")
    signed = tokens[2] == "-"
    precision = int(tokens[3])
    w, h = int(tokens[4]), int(tokens[5])
    width_bytes = 1 if precision <= 8 else 2
    body = raw[newline + 1:]
    if len(body) != w * h * width_bytes:
        raise ValueError(f"{path.name}: PGX body {len(body)}B is not {w}x{h}x{width_bytes}B")
    mask = (1 << precision) - 1
    sign_bit = 1 << (precision - 1)
    samples = []
    for i in range(w * h):
        word = int.from_bytes(body[i * width_bytes:(i + 1) * width_bytes], "big")
        word &= mask
        if signed and word & sign_bit:
            word -= 1 << precision
        samples.append(word)
    return w, h, signed, precision, samples


def reference_raw(paths: list[Path], bits: int, signed: bool, rows: int,
                  columns: int) -> bytes:
    """Convert opj's PGX components to the DICOM container bytes the adapter
    writes: interleaved, little-endian, two's complement for signed."""
    planes = []
    for path in paths:
        w, h, pgx_signed, precision, samples = read_pgx(path)
        if (w, h) != (columns, rows) or pgx_signed != signed or precision != bits:
            raise ValueError(
                f"{path.name}: PGX {w}x{h} signed={pgx_signed} precision={precision}"
                f" does not match the case ({columns}x{rows}, signed={signed}, {bits} bits)"
            )
        planes.append(samples)
    out = bytearray()
    words = 1 if bits <= 8 else 2
    for i in range(rows * columns):
        for plane in planes:
            out += int(plane[i]).to_bytes(words, "little", signed=signed)
    return bytes(out)


def at_limit_counts(paths: list[Path], bits: int, signed: bool) -> list[list[int]]:
    """opj's at-limit samples from its own decode: per component (at lo, at hi)."""
    counts = []
    for path in paths:
        _, _, _, _, samples = read_pgx(path)
        if signed:
            lo, hi = -(1 << (bits - 1)), (1 << (bits - 1)) - 1
        else:
            lo, hi = 0, (1 << bits) - 1
        counts.append([samples.count(lo), samples.count(hi)])
    return counts


# ── The matrix ────────────────────────────────────────────────────────────────

# tag -> (source, opj_compress args, truncated sibling, bits, signed, colour,
#         rows, columns, assert_both_limits)
CASES: list[dict] = []


def case(tag: str, source: str, args: list[str], *, bits: int, signed: bool,
         colour: bool, rows: int = 64, columns: int = 64,
         sibling: str | None = None, assert_both_limits: bool = False,
         rewrite_of: str | None = None) -> None:
    CASES.append({
        "tag": tag, "source": source, "args": args, "bits": bits,
        "signed": signed, "colour": colour, "rows": rows, "columns": columns,
        "sibling": sibling, "assert_both_limits": assert_both_limits,
        "rewrite_of": rewrite_of,
    })


def build_cases() -> None:
    for base, bits in (("m8", 8), ("m12", 12), ("m16", 16)):
        case(f"{base}_n1_full", base, ["-I", "-n", "1"], bits=bits, signed=False, colour=False)
        case(f"{base}_n1_r8", base, ["-I", "-n", "1", "-r", "8"], bits=bits, signed=False,
             colour=False, sibling=f"{base}_n1_full")
        case(f"{base}_n1_r4", base, ["-I", "-n", "1", "-r", "4"], bits=bits, signed=False,
             colour=False, sibling=f"{base}_n1_full")
    for base, bits in (("c8", 8), ("c12", 12), ("c16", 16)):
        case(f"{base}_n1_full", base, ["-I", "-n", "1", "-mct", "1"], bits=bits,
             signed=False, colour=True)
        case(f"{base}_n1_r8", base, ["-I", "-n", "1", "-r", "8", "-mct", "1"], bits=bits,
             signed=False, colour=True, sibling=f"{base}_n1_full")
        case(f"{base}_n1_r4", base, ["-I", "-n", "1", "-r", "4", "-mct", "1"], bits=bits,
             signed=False, colour=True, sibling=f"{base}_n1_full")
    case("c16_n1_mct0_r8", "c16", ["-I", "-n", "1", "-r", "8", "-mct", "0"], bits=16,
         signed=False, colour=True)
    case("m16_n2_full", "m16", ["-I", "-n", "2"], bits=16, signed=False, colour=False)
    case("m16_n2_r8", "m16", ["-I", "-n", "2", "-r", "8"], bits=16, signed=False,
         colour=False, sibling="m16_n2_full")
    case("m16_n6_full", "m16", ["-I", "-n", "6"], bits=16, signed=False, colour=False)
    case("rev16_n1_full", "m16", ["-n", "1"], bits=16, signed=False, colour=False)
    case("rev16_n1_r8", "m16", ["-n", "1", "-r", "8"], bits=16, signed=False,
         colour=False, sibling="rev16_n1_full")
    # The two scalar-derived rewrites of the -n 2 -r 8 and -n 6 parents, on
    # the model of generate_jpeg2000_style1.py: the expounded QCD is replaced
    # by style 1 carrying the single NLLL pair at the same guard bits.
    case("style1_n2_r8", "m16", ["rewrite"], bits=16, signed=False, colour=False,
         rewrite_of="m16_n2_r8")
    case("style1_n6_full", "m16", ["rewrite"], bits=16, signed=False, colour=False,
         rewrite_of="m16_n6_full")
    # The signed monochrome rows, encoded by opj itself through raw input,
    # no Ssiz flip anywhere.
    case("ct12_n1_r8", "ct12", ["-F", "64,64,1,12,s", "-I", "-n", "1", "-r", "8"],
         bits=12, signed=True, colour=False)
    case("ct12_n4_r30", "ct12", ["-F", "64,64,1,12,s", "-I", "-n", "4", "-r", "30"],
         bits=12, signed=True, colour=False, assert_both_limits=True)
    case("ct16_n4_r30", "ct16", ["-F", "64,64,1,16,s", "-I", "-n", "4", "-r", "30"],
         bits=16, signed=True, colour=False, assert_both_limits=True)
    # The signed colour row, MCT 1.
    case("sc16_n1_r8", "sc16", ["-F", "64,64,3,16,s", "-I", "-n", "1", "-r", "8",
                                "-mct", "1"], bits=16, signed=True, colour=True,
         assert_both_limits=True)
    # The synthesized-marker reproducer rows, the CT-like 16-bit source at
    # centre (32, 32), watched-failing refusals on base.
    case("ct16c32_n4_r30", "ct16c32", ["-F", "64,64,1,16,s", "-I", "-n", "4", "-r", "30"],
         bits=16, signed=True, colour=False)
    case("ct16c32_n4_r20", "ct16c32", ["-F", "64,64,1,16,s", "-I", "-n", "4", "-r", "20"],
         bits=16, signed=True, colour=False)
    case("ct16c32u_n4_r30", "ct16c32u", ["-F", "64,64,1,16,u", "-I", "-n", "4", "-r", "30"],
         bits=16, signed=False, colour=False)
    # The odd-origin rows per the round-2 D2 and round-3 DEF1 rulings.
    case("odd_rev_n3", "m16", ["-n", "3", "-d", "1,1"], bits=16, signed=False,
         colour=False)
    case("odd_irv_n3", "m16", ["-I", "-n", "3", "-d", "1,1"], bits=16,
         signed=False, colour=False)
    case("tileodd_rev_n3", "m16", ["-n", "3", "-T", "1,1", "-t", "64,64", "-d", "1,1"],
         bits=16, signed=False, colour=False)
    case("odd_irv_n1_r8", "m16", ["-I", "-n", "1", "-r", "8", "-d", "1,1"],
         bits=16, signed=False, colour=False)
    case("odd65_rev_n3", "m16_65x63", ["-n", "3", "-d", "1,1"], bits=16,
         signed=False, colour=False, rows=63, columns=65)
    case("odd_rev_n3_d32", "m16", ["-n", "3", "-d", "3,2"], bits=16, signed=False,
         colour=False)
    case("odd_irv_n3_d32", "m16", ["-I", "-n", "3", "-d", "3,2"], bits=16,
         signed=False, colour=False)
    case("mtile_rev_n3", "m16", ["-n", "3", "-T", "0,0", "-t", "32,32", "-d", "1,1"],
         bits=16, signed=False, colour=False)
    # The default-precinct boundary row per the round-3 S1 ruling.
    case("prec_rev_n3", "m16", ["-n", "3", "-d", "32760,32760"], bits=16,
         signed=False, colour=False)

    assert len(CASES) == 42, f"{len(CASES)} cases, expected 42"


def qcd_sqcd(path: Path) -> int:
    raw = path.read_bytes()
    i = raw.index(b"\xff\x5c")
    return raw[i + 4]


def siz_fields(path: Path) -> dict:
    raw = path.read_bytes()
    i = raw.index(b"\xff\x51")
    body = raw[i + 4:i + 4 + 37]
    f = lambda o: struct.unpack(">I", body[o:o + 4])[0]
    return {
        "Xsiz": f(2), "Ysiz": f(6), "XOsiz": f(10), "YOsiz": f(14),
        "XTsiz": f(18), "YTsiz": f(22), "XTOsiz": f(26), "YTOsiz": f(30),
    }


def generate(work: Path) -> tuple[dict[str, dict], dict[str, Path]]:
    """Encode every case into `work`; return per-tag digests and the raw
    reference bytes' paths is not used, the bytes are returned in the report."""
    sources: dict[str, Path] = {}
    for name, bits in (("m8", 8), ("m12", 12), ("m16", 16)):
        path = work / f"{name}.pgm"
        write_pnm(path, mono_pixels(64, 64, bits), bits, False, 64, 64)
        sources[name] = path
    for name, bits in (("c8", 8), ("c12", 12), ("c16", 16)):
        path = work / f"{name}.ppm"
        write_pnm(path, colour_pixels(64, 64, bits), bits, True, 64, 64)
        sources[name] = path
    path = work / "m16_65x63.pgm"
    write_pnm(path, [ramp16(x, y, 65) for y in range(63) for x in range(65)],
              16, False, 65, 63)
    sources["m16_65x63"] = path
    sources["ct12"] = work / "ct12.raw"
    write_ct_raw(sources["ct12"], 64, 64, 12, 31.5, 31.5)
    sources["ct16"] = work / "ct16.raw"
    write_ct_raw(sources["ct16"], 64, 64, 16, 31.5, 31.5)
    sources["sc16"] = work / "sc16.raw"
    write_ct_raw(sources["sc16"], 64, 64, 16, 31.5, 31.5, (0, 21845, 43690))
    sources["ct16c32"] = work / "ct16c32.raw"
    write_ct_raw(sources["ct16c32"], 64, 64, 16, 32.0, 32.0)
    sources["ct16c32u"] = work / "ct16c32u.raw"
    write_ct_raw(sources["ct16c32u"], 64, 64, 16, 32.0, 32.0, unsigned=True)

    produced: dict[str, dict] = {}
    for entry in CASES:
        tag = entry["tag"]
        encoded = work / f"{tag}.j2k"
        if entry["rewrite_of"] is not None:
            # Scalar-derived rewrite: the parent's expounded QCD is replaced
            # by style 1 carrying the single NLLL pair at the same guard bits
            # (generate_jpeg2000_style1.py's surgery).
            parent = (work / f"{entry['rewrite_of']}.j2k").read_bytes()
            i = parent.index(b"\xff\x5c")
            length = struct.unpack(">H", parent[i + 2:i + 4])[0]
            payload = parent[i + 4:i + 2 + length]
            if payload[0] & 0x1F != 2:
                raise SystemExit(f"{entry['rewrite_of']} is not scalar expounded")
            qcd_style_one = (b"\xff\x5c\x00\x05"
                             + bytes([(payload[0] & 0xE0) | 1]) + payload[1:3])
            encoded.write_bytes(parent[:i] + qcd_style_one + parent[i + 2 + length:])
        else:
            run([OPJ_COMPRESS, "-i", str(sources[entry["source"]]), "-o", str(encoded)]
                + entry["args"])
        if entry["sibling"] is not None:
            # Every truncated codestream is strictly smaller than its
            # untruncated sibling.
            sib = work / f"{entry['sibling']}.j2k"
            if not (encoded.stat().st_size < sib.stat().st_size):
                raise SystemExit(
                    f"{tag} ({encoded.stat().st_size}B) is not smaller than"
                    f" {entry['sibling']} ({sib.stat().st_size}B)"
                )
        # Reference decode to PGX at the declared precision; opj appends the
        # component index to the stem.
        stem = work / f"{tag}_ref.pgx"
        run([OPJ_DECOMPRESS, "-i", str(encoded), "-o", str(stem)])
        components = 3 if entry["colour"] else 1
        paths = []
        for c in range(components):
            produced_name = work / f"{tag}_ref_{c}.pgx"
            if not produced_name.exists():
                single = work / f"{tag}_ref.pgx"
                if single.exists():
                    produced_name = single
                else:
                    raise SystemExit(f"opj produced no reference for {tag}")
            paths.append(produced_name)
        counts = at_limit_counts(paths, entry["bits"], entry["signed"])
        if entry["assert_both_limits"]:
            for lo, hi in counts:
                if not (lo > 0 and hi > 0):
                    raise SystemExit(
                        f"{tag}: opj's at-limit counts {counts} are not both nonzero"
                    )
        raw = reference_raw(paths, entry["bits"], entry["signed"],
                            entry["rows"], entry["columns"])
        produced[tag] = {
            "codestream_sha256": sha256(encoded.read_bytes()),
            "reference_sha256": sha256(raw),
            "codestream_bytes": encoded.stat().st_size,
            "args": entry["args"] if entry["rewrite_of"] is None
            else [f"scalar-derived rewrite of {entry['rewrite_of']}"],
            "source": entry["source"],
            "bits": entry["bits"],
            "signed": entry["signed"],
            "colour": entry["colour"],
            "rows": entry["rows"],
            "columns": entry["columns"],
            "opj_at_limit": counts,
            "qcd_sqcd": qcd_sqcd(encoded),
            "siz": siz_fields(encoded),
            "_raw": raw,
        }
    return produced, sources


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true")
    args = parser.parse_args()
    build_cases()

    with tempfile.TemporaryDirectory(prefix="ocelli-f270-") as directory:
        work = Path(directory)
        produced, sources = generate(work)

        if args.write:
            report: dict = {"_tools": TOOLS, "_sources": {}}
            for name, path in sources.items():
                report["_sources"][name] = sha256(path.read_bytes())
            for tag, entry in produced.items():
                report[tag] = {k: v for k, v in entry.items() if not k.startswith("_")}
                (HERE / f"{tag}.j2k").write_bytes(
                    (work / f"{tag}.j2k").read_bytes())
                (HERE / f"{tag}_openjpeg.raw").write_bytes(entry["_raw"])
            REPORT.write_text(json.dumps(report, indent=1, sort_keys=True))
            print(f"wrote 42 codestreams and references; report at {REPORT.name}")
        else:
            if not REPORT.exists():
                raise SystemExit("no digest report; run with --write first")
            recorded = json.loads(REPORT.read_text())
            problems = []
            for tag, entry in produced.items():
                codestream = (HERE / f"{tag}.j2k").read_bytes()
                reference = (HERE / f"{tag}_openjpeg.raw").read_bytes()
                if sha256(codestream) != entry["codestream_sha256"]:
                    problems.append(f"{tag}: tracked codestream does not reproduce")
                if sha256(reference) != entry["reference_sha256"]:
                    problems.append(f"{tag}: tracked reference does not reproduce")
                if sha256(codestream) != recorded[tag]["codestream_sha256"]:
                    problems.append(f"{tag}: tracked codestream digest moved")
                if sha256(reference) != recorded[tag]["reference_sha256"]:
                    problems.append(f"{tag}: tracked reference digest moved")
            if problems:
                raise SystemExit("\n".join(problems))
            print("OK: all 42 codestreams and references reproduce exactly")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
