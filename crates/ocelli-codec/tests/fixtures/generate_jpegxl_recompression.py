#!/usr/bin/env python3
"""Check or rebuild the synthetic JPEG XL reconstruction pairs.

Run without flags to verify the tracked SHA-256 values with the standard
library. Use --regenerate with the pinned DICOM tools and imagecodecs to
rebuild in memory and check exact bytes. Use --write to restore fixture
files only after every rebuilt byte passes its pin. Intermediate synthetic
DICOM files exist only in a temporary directory.
"""

import argparse
from hashlib import sha256
from pathlib import Path
from subprocess import run
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
DIGESTS = {
    "synthetic-multigroup.jpg": "c33dc934b06dfdc3b902aacc9750304d95ab8d77e49b4c91e7a1801c5f556ac1",
    "synthetic-multigroup.jxl": "f041781eda5fc2625e9850e14b8ff6081b4b50851add5cfce60a7fea75fe9e21",
    "synthetic-progressive.jpg": "172a8d43e951bda766c5630da050ee93a004228b35a48a4b5915fa788b55bd36",
    "synthetic-progressive.jxl": "c724120c3413801300e07bf0bfdba9b276ce167c9328ede8bf4c1fd1bbba1e8b",
    "synthetic-odd-ybr-422.jpg": "b3e8b29d48fd570880efd028c8f6a5b9e06e69c5711ced3a1f0ca6db11ab0a44",
    "synthetic-odd-ybr-422.jxl": "d9cd1b4b9a59ce6bf22fe44f99da2b3e5eeb93b50696011cfce58809b44bc117",
}


def check(data):
    for name, digest in DIGESTS.items():
        actual = sha256(data[name]).hexdigest()
        if actual != digest:
            raise SystemExit(f"{name}: SHA-256 {actual}, expected {digest}")
        print(f"{name} {len(data[name])} {actual}")


def make_pair(*, rows, columns, uid, pixel, profile, quality, sof, scans):
    import imagecodecs
    import pydicom
    from pydicom.dataset import FileDataset, FileMetaDataset
    from pydicom.encaps import generate_frames
    from pydicom.uid import ExplicitVRLittleEndian, SecondaryCaptureImageStorage

    with TemporaryDirectory(prefix="ocelli-jxl-recompression-") as scratch:
        raw = Path(scratch) / "synthetic.dcm"
        encoded = Path(scratch) / "encoded.dcm"
        meta = FileMetaDataset()
        meta.TransferSyntaxUID = ExplicitVRLittleEndian
        meta.MediaStorageSOPClassUID = SecondaryCaptureImageStorage
        meta.MediaStorageSOPInstanceUID = uid
        ds = FileDataset(raw, {}, file_meta=meta, preamble=b"\0" * 128)
        ds.SOPClassUID = meta.MediaStorageSOPClassUID
        ds.SOPInstanceUID = uid
        ds.Rows = rows
        ds.Columns = columns
        ds.SamplesPerPixel = 1
        ds.PhotometricInterpretation = "MONOCHROME2"
        ds.BitsAllocated = 8
        ds.BitsStored = 8
        ds.HighBit = 7
        ds.PixelRepresentation = 0
        ds.PixelData = bytes(pixel(x, y) for y in range(rows) for x in range(columns))
        ds.save_as(raw, enforce_file_format=True)
        run(["dcmcjpeg", profile, "--bits-force-8", "--quality", quality,
             "--uid-never", raw, encoded], check=True)
        jpeg, = generate_frames(pydicom.dcmread(encoded).PixelData, number_of_frames=1)

    # A DICOM fragment may have an even-length pad after the JPEG EOI.
    if jpeg.endswith(b"\xff\xd9\0"):
        jpeg = jpeg[:-1]
    if not jpeg.startswith(b"\xff\xd8") or not jpeg.endswith(b"\xff\xd9"):
        raise SystemExit("generated JPEG lost an image delimiter")
    if jpeg.count(sof) != 1 or jpeg.count(b"\xff\xda") != scans:
        raise SystemExit("generated JPEG changed profile or scan count")
    if any(tag in jpeg for tag in (b"ICC_PROFILE", b"Exif\0\0", b"http://ns.adobe.com/xap/1.0/")):
        raise SystemExit("generated JPEG contains metadata")
    jxl = bytes(imagecodecs.jpegxl_encode_jpeg(jpeg, numthreads=1))
    if imagecodecs.jpegxl_decode_jpeg(jxl, numthreads=1) != jpeg:
        raise SystemExit("libjxl did not restore the original JPEG bytes")
    return jpeg, jxl


def make_odd_colour_pair():
    import imagecodecs

    cjpeg = run(["cjpeg", "-version"], capture_output=True, text=True, check=True)
    cjxl = run(["cjxl", "--version"], capture_output=True, text=True, check=True)
    if "libjpeg-turbo version 3.2.1 " not in cjpeg.stdout + cjpeg.stderr:
        raise SystemExit("pinned cjpeg 3.2.1 required")
    if "cjxl v0.13.0 " not in cjxl.stdout + cjxl.stderr:
        raise SystemExit("pinned cjxl 0.13.0 required")

    pixels = bytes(
        channel
        for y in range(3)
        for x in range(7)
        for channel in (27 + 24*x + 9*y, 210 - 14*x + 5*y, 35 + 8*x + 38*y)
    )
    with TemporaryDirectory(prefix="ocelli-jxl-odd-colour-") as scratch:
        root = Path(scratch)
        ppm = root / "source.ppm"
        jpg = root / "baseline.jpg"
        container = root / "reconstruction.jxl"
        ppm.write_bytes(b"P6\n7 3\n255\n" + pixels)
        run(["cjpeg", "-baseline", "-quality", "92", "-sample", "2x1,1x1,1x1",
             "-outfile", jpg, ppm], check=True)
        run(["cjxl", "--lossless_jpeg=1", jpg, container], check=True)
        jpeg, jxl = jpg.read_bytes(), container.read_bytes()
    # SOF0: 8 bits, 3 rows, 7 columns, and Y/Cb/Cr sampling 2x1 / 1x1 / 1x1.
    sof = bytes.fromhex("ffc00011080003000703012100021101031101")
    if jpeg.count(sof) != 1 or imagecodecs.jpegxl_decode_jpeg(jxl, numthreads=1) != jpeg:
        raise SystemExit("odd-width 4:2:2 JPEG or its exact reconstruction changed")
    return jpeg, jxl


def build():
    import imagecodecs
    import pydicom

    versions = (pydicom.__version__, imagecodecs.__version__, imagecodecs.jpegxl_version())
    if versions != ("3.0.2", "2026.10.10", "libjxl 0.12.0"):
        raise SystemExit(f"pinned pydicom, imagecodecs and libjxl versions required, got {versions}")
    version = run(["dcmcjpeg", "--version"], capture_output=True, text=True, check=True).stdout
    if "dcmcjpeg v3.7.0 " not in version or "IJG, Version 6b" not in version:
        raise SystemExit("pinned dcmcjpeg 3.7.0 with IJG 6b required")

    mono_jpeg, mono_jxl = make_pair(
        rows=288, columns=512, uid="2.25.259011",
        pixel=lambda x, y: (5 * x + 9 * y + (x // 16) * (y // 12)) % 256,
        profile="--encode-baseline", quality="80", sof=b"\xff\xc0", scans=1,
    )
    progressive_jpeg, progressive_jxl = make_pair(
        rows=24, columns=32, uid="2.25.259010",
        pixel=lambda x, y: (9 * x + 17 * y + 3 * x * y) % 256,
        profile="--encode-progressive", quality="90", sof=b"\xff\xc2", scans=6,
    )
    odd_jpeg, odd_jxl = make_odd_colour_pair()
    return {
        "synthetic-multigroup.jpg": mono_jpeg,
        "synthetic-multigroup.jxl": mono_jxl,
        "synthetic-progressive.jpg": progressive_jpeg,
        "synthetic-progressive.jxl": progressive_jxl,
        "synthetic-odd-ybr-422.jpg": odd_jpeg,
        "synthetic-odd-ybr-422.jxl": odd_jxl,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--regenerate", action="store_true")
    mode.add_argument("--write", action="store_true")
    args = parser.parse_args()
    if args.regenerate or args.write:
        generated = build()
        check(generated)
        if args.write:
            for name, data in generated.items():
                (HERE / name).write_bytes(data)
        else:
            for name, data in generated.items():
                if (HERE / name).read_bytes() != data:
                    raise SystemExit(f"{name}: tracked bytes differ from regeneration")
    else:
        check({name: (HERE / name).read_bytes() for name in DIGESTS})


if __name__ == "__main__":
    main()
