#!/usr/bin/env python3
"""Small synthetic Folder browser boundary fixtures, never corpus gold."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path

from corpus_synth import write_video_instance

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "crates/ocelli-codec/tests/fixtures/video/h264_colr.mp4"


def generate(out: Path) -> dict:
    # The existing four-picture64x64/25fps fixture has no VUI colour code
    # points. Its nclx description therefore owns these ISO/IEC23001-8
    # matrix values. Keep all compressed pictures and every other field.
    original = SOURCE.read_bytes()
    marker = original.find(b"nclx")
    if marker < 0 or original.count(b"nclx") != 1 or marker + 11 > len(original):
        raise ValueError("synthetic fixture has no unique nclx description")
    definition = {"width": 64, "height": 64, "frames": 4, "rate": 25,
                  "depth": 8, "codec": "h264", "syntax": "1.2.840.10008.1.2.4.102", "fragments": 1}
    out.mkdir(parents=True, exist_ok=True)
    records = []
    for matrix in (9, 65535):
        stream = bytearray(original)
        stream[marker + 8:marker + 10] = matrix.to_bytes(2, "big")
        target = out / f"video_matrix_{matrix}.dcm"
        write_video_instance(target, bytes(stream), definition)
        records.append({"file": target.name, "matrix": matrix,
                        "part10_sha256": hashlib.sha256(target.read_bytes()).hexdigest(),
                        "stream_sha256": hashlib.sha256(stream).hexdigest()})
    identity_source = ROOT / "crates/ocelli-codec/tests/fixtures/video/identity/identity.mp4"
    identity = identity_source.read_bytes()
    # Deliberately inconsistent declarations reject a page that expands the
    # DICOM count or uses nominal CineRate instead of the actual sample table.
    declared = out / "video_declared_1.dcm"
    write_video_instance(declared, identity, {**definition, "frames": 1, "rate": 7})
    records.append({"file": declared.name, "declaredFrames": 1, "declaredRate": 7,
                    "actualSourceFrames": 60,
                    "source": str(identity_source.relative_to(ROOT)),
                    "source_sha256": hashlib.sha256(identity).hexdigest(),
                    "part10_sha256": hashlib.sha256(declared.read_bytes()).hexdigest()})
    evidence = {"schemaVersion": 1, "scope": "synthetic browser boundary controls, not positive corpus rows",
                "source": str(SOURCE.relative_to(ROOT)), "source_sha256": hashlib.sha256(original).hexdigest(),
                "generator_sha256": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(), "cases": records}
    (out / "fixtures.json").write_text(json.dumps(evidence, indent=2) + "\n")
    return evidence


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()
    print(json.dumps(generate(args.out), indent=2))


if __name__ == "__main__":
    main()
