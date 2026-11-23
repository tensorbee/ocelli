"""Synthetic stream audit. Host ffmpeg is an independent tool, never shipped."""
from __future__ import annotations
import hashlib
import json
import os
import re
from pathlib import Path
import subprocess
import tempfile
from video_synth import VIDEO_CASES, case_photometric, decoded_gold, probe_corpus_clip, raw_frame, decoder_command, corpus_encoder_command

CASES = {"synthetic/" + case["name"]: case for case in VIDEO_CASES}
CAP = 64 * 1024 * 1024


def digest(path: Path) -> str:
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def validate_native(facts: dict, case: dict, input_digest: str, stream_digest: str) -> None:
    keys = {"validationScope", "gaps", "sopClass", "modality", "highBit", "pixelRepresentation", "schemaVersion", "case", "inputSha256", "streamSha256", "syntax", "bitsStored", "codec", "container",
            "codecString", "samples", "codedSize", "visibleSize", "timescale", "pts", "randomAccess", "declarations",
            "fragments", "offsetTableEntries"}
    if set(facts) != keys or facts["schemaVersion"] != 1 or facts["case"] != case["name"]:
        raise ValueError("native video facts schema differs")
    mono = case_photometric(case) == "MONOCHROME2"
    expected = {"validationScope": "stream-transfer-syntax", "gaps": case["gaps"], "sopClass": case["sopClass"], "modality": "XC",
                "highBit": case["depth"] - 1, "pixelRepresentation": 0, "inputSha256": input_digest, "streamSha256": stream_digest, "syntax": case["syntax"],
                "bitsStored": case["depth"], "codec": {"h264": "H264", "hevc": "H265", "mpeg2": "Mpeg2"}[case["codec"]],
                "container": {"mp4": "Mp4", "mpegts": "MpegTs", "mpeg2video": "Mpeg2Es", "mpegps": "ProgramStream"}[case["container"]],
                "samples": case["frames"], "visibleSize": {"width": case["width"], "height": case["height"]},
                "fragments": case["fragments"], "offsetTableEntries": 0,
                "declarations": {"rows": case["height"], "columns": case["width"], "frames": case["frames"],
                    "bitsAllocated": 16 if case["depth"] == 10 else 8,
                    # The native declaration mirrors the wrapper, and PS3.3
                    # C.7.6.3.1.3 wants no Planar Configuration element when
                    # Samples per Pixel is 1, which the Rust side reports as
                    # a JSON null.
                    "samplesPerPixel": 1 if mono else 3,
                    "planarConfiguration": None if mono else 0}}
    if any(facts[key] != value for key, value in expected.items()):
        raise ValueError("native video facts differ from the synthetic case")
    grid = facts["codedSize"]
    if not isinstance(grid, dict) or set(grid) != {"width", "height"} or any(not isinstance(grid[key], int) or grid[key] < case[key] for key in grid):
        raise ValueError("native coded grid is smaller than its visible grid")
    pts = facts["pts"]
    if not isinstance(pts, list) or len(pts) != case["frames"]:
        raise ValueError("native presentation table differs")
    for value in pts:
        if not isinstance(value, str) or str(int(value)) != value or not -(1 << 63) <= int(value) < (1 << 63):
            raise ValueError("native presentation timestamp is not canonical i64")
    scale = facts["timescale"]
    # H.222.0 2.4.3.7 stamps a PTS on the access unit whose first picture
    # start code commences in a PES packet and gives no rule for the rest, so
    # the F-242 groundwork records that the elementary stream and the program
    # stream framings contribute no presentation times: the sample table
    # counts presentation positions with no timescale. The audit holds the
    # producer to exactly that shape, positions and nothing else.
    if case["container"] in ("mpeg2video", "mpegps"):
        if scale is not None:
            raise ValueError("elementary stream has fabricated presentation times"
                             if case["container"] == "mpeg2video" else
                             "program stream has fabricated presentation times")
        if pts != [str(position) for position in range(case["frames"])]:
            raise ValueError("native presentation positions differ from the sample order")
    elif not isinstance(scale, int) or isinstance(scale, bool) or not 0 < scale <= 0xffffffff or any(
            (int(pts[n]) - int(pts[n - 1])) * case["rate"] != scale for n in range(1, len(pts))):
        raise ValueError("native PTS intervals differ from independent host rate")
    if facts["randomAccess"] != list(range(0, case["frames"], case["gop"])):
        raise ValueError("native random access positions differ")
    codec_string = facts["codecString"]
    if case["codec"] == "mpeg2":
        if codec_string is not None:
            raise ValueError("MPEG-2 has an invented WebCodecs registration")
    elif not isinstance(codec_string, str) or not codec_string.startswith("avc" if case["codec"] == "h264" else ("hvc", "hev")):
        raise ValueError("native codec configuration differs")


def validate_gold(gold: dict, case: dict) -> None:
    keys = {"schemaVersion", "case", "tools", "encoder_argv", "decoder_argv", "source_depth", "source_sha256",
            "clip_sha256", "generator_sha256", "identity_generator_sha256", "observed", "decoded_frames",
            "part10_sha256", "case_definition_sha256", "writer_sha256"}
    if set(gold) != keys or gold["schemaVersion"] != 1 or gold["case"] != case or gold["source_depth"] != case["depth"]:
        raise ValueError("stream gold schema differs")
    for key in keys:
        if key.endswith("sha256") and (not isinstance(gold[key], str) or re.fullmatch("[0-9a-f]{64}", gold[key]) is None):
            raise ValueError("stream gold digest is malformed")
    if set(gold["tools"]) != {"ffmpeg", "ffprobe"} or any(not isinstance(value, str) or not value for value in gold["tools"].values()):
        raise ValueError("stream gold tool versions are absent")
    encoder, decoder = gold["encoder_argv"], gold["decoder_argv"]
    if not isinstance(encoder, list) or not encoder or not all(isinstance(value, str) for value in encoder) or encoder != corpus_encoder_command(case, Path(encoder[-1])):
        raise ValueError("stream gold encoder command differs")
    if not isinstance(decoder, list) or "-i" not in decoder or not all(isinstance(value, str) for value in decoder):
        raise ValueError("stream gold decoder command is absent")
    source = Path(decoder[decoder.index("-i") + 1])
    if source.name != Path(encoder[-1]).name or decoder != decoder_command(source, case["depth"]):
        raise ValueError("stream gold native-depth decoder command differs")
    original = hashlib.sha256()
    for index in range(case["frames"]):
        original.update(raw_frame(index, case["width"], case["height"], case["depth"],
                                  case.get("scan")))
    if original.hexdigest() != gold["source_sha256"]:
        raise ValueError("stream gold source picture digest differs")


def native_refusal_controls(base: Path, producer: list[str], environment: dict) -> list[dict]:
    """Actual native same-case refusals, without decoding or changing product policy."""
    import copy
    import pydicom
    from pydicom.encaps import encapsulate
    case = next(case for case in VIDEO_CASES if case["name"] == "video_mpeg2_es.dcm")
    original = pydicom.dcmread(base / "synthetic" / case["name"])
    encoded = (base / "video_streams" / "video_mpeg2_es.bin").read_bytes()
    cases = []
    populated = copy.deepcopy(original); populated.PixelData = encapsulate([encoded])
    cases.append(("nonempty-basic-offset-table", populated))
    fragmented = copy.deepcopy(original); fragmented.PixelData = encapsulate([encoded], fragments_per_frame=2, has_bot=False)
    cases.append(("nonfragmentable-multiple-fragments", fragmented))
    wrong_depth = copy.deepcopy(original); wrong_depth.BitsStored = 7; wrong_depth.HighBit = 6
    cases.append(("wrong-video-bit-descriptor", wrong_depth))
    wrong_modality = copy.deepcopy(original); wrong_modality.Modality = "OT"
    cases.append(("wrong-nominal-video-modality", wrong_modality))
    records = []
    with tempfile.TemporaryDirectory(prefix="ocelli-video-refusals-") as scratch:
        root = Path(scratch); target = root / "synthetic" / case["name"]; target.parent.mkdir()
        for label, dataset in cases:
            dataset.save_as(target, enforce_file_format=True)
            result = subprocess.run([*producer, case["name"], str(root), str(root / "stream.bin"), str(root / "facts.json")],
                                    capture_output=True, env=environment)
            if result.returncode == 0:
                raise ValueError("native conformance refusal control accepted: " + label)
            records.append({"control": label, "native_exit": result.returncode, "mutated_input_sha256": digest(target)})
    return records


def resolve_native_producer(supplied: list[str] | None = None) -> tuple[list[str], dict]:
    """Build once, then identify and execute the actual native artifact."""
    root = Path(__file__).resolve().parents[1]
    override = os.environ.get("OCELLI_VIDEO_CORPUS_EXAMPLE")
    producer = supplied if supplied is not None else ([override] if override else None)
    build = {"mode": "explicit-executable"}
    if producer is None:
        wrapper = root / "bin/ocelli.sh"
        command = [str(wrapper), "cargo", "build", "--locked", "--release", "-p", "ocelli-dicom", "--example", "video_corpus", "--message-format=json"]
        result = subprocess.run(command, capture_output=True, text=True, env={**os.environ, "CARGO_BUILD_JOBS": "1"})
        if result.returncode != 0:
            raise ValueError("native corpus example build failed")
        artifacts = []
        expected = (root / "crates/ocelli-dicom/examples/video_corpus.rs").resolve()
        for line in result.stdout.splitlines():
            message = json.loads(line)
            if message.get("reason") != "compiler-artifact":
                continue
            target = message.get("target", {})
            if target.get("name") != "video_corpus" or target.get("kind") != ["example"]:
                continue
            executable, source = message.get("executable"), target.get("src_path")
            if not isinstance(executable, str) or not isinstance(source, str) or Path(source).resolve() != expected:
                raise ValueError("native corpus example artifact differs")
            artifacts.append(executable)
        if len(artifacts) != 1:
            raise ValueError("native corpus example build has no unique executable")
        producer = [artifacts[0]]
        build = {"mode": "cargo-artifact", "argv": command, "wrapper_sha256": digest(wrapper)}
    if len(producer) != 1 or not Path(producer[0]).is_file() or not os.access(producer[0], os.X_OK):
        raise ValueError("native corpus producer is not one executable")
    return producer, {**build, "artifact_sha256": digest(Path(producer[0]))}


def audit_video_rows(rows: list[dict[str, str]], base: Path, producer: list[str] | None = None) -> int:
    selected = [row for row in rows if "video" in {token.strip() for token in row.get("category", "").split(",")}]
    if not selected:
        return 0
    try:
        producer, build_record = resolve_native_producer(producer)
    except (OSError, KeyError, TypeError, ValueError, subprocess.SubprocessError):
        print("FAIL: native synthetic stream audit producer could not be resolved")
        return 1
    environment = {**os.environ, "CARGO_BUILD_JOBS": "1"}
    checked = 0
    for row in selected:
        relative = row["path"]
        try:
            case = CASES[relative]
            target = base / relative
            if target.stat().st_size > CAP or digest(target) != row["sha256"]:
                raise ValueError("Part10 size or digest differs from manifest")
            clip = base / "video_streams" / (Path(case["name"]).stem + ".bin")
            gold = json.loads(clip.with_suffix(".gold.json").read_text())
            validate_gold(gold, case)
            if gold["part10_sha256"] != row["sha256"]:
                raise ValueError("stream gold identity differs")
            if digest(clip) != gold["clip_sha256"]:
                raise ValueError("encoded clip digest differs")
            with tempfile.TemporaryDirectory(prefix="ocelli-video-audit-") as scratch:
                stream, facts_path = Path(scratch) / "stream.bin", Path(scratch) / "facts.json"
                argv = [*producer, case["name"], str(base), str(stream), str(facts_path)]
                result = subprocess.run(argv, capture_output=True, env=environment)
                if result.returncode != 0:
                    raise ValueError("native synthetic stream extraction refused")
                if stream.stat().st_size > CAP or digest(stream) != gold["clip_sha256"]:
                    raise ValueError("native extracted stream digest differs")
                if facts_path.stat().st_size > 1024 * 1024:
                    raise ValueError("native facts exceed their bound")
                facts = json.loads(facts_path.read_text())
                validate_native(facts, case, row["sha256"], gold["clip_sha256"])
                observed = probe_corpus_clip(stream, case)
                if observed["stream"] != gold["observed"]["stream"] or observed["random_access"] != gold["observed"]["random_access"]:
                    raise ValueError("independent extracted stream probe differs")
                decoded = decoded_gold(stream, case["width"], case["height"], case["frames"], case["depth"])
                if decoded != gold["decoded_frames"]:
                    raise ValueError("independent native-depth plane digests differ")
                # Scoped evidence records actual command and producer identity, never full metadata.
                record = {"schemaVersion": 1, "case": case["name"], "validationScope": case["validationScope"], "gaps": case["gaps"], "producer_argv": argv,
                          "producer_source_sha256": digest(Path(__file__).resolve().parents[1] / "crates/ocelli-dicom/examples/video_corpus.rs"),
                          "producer_sha256": digest(Path(producer[0])), "producer_build": build_record, "native_facts": facts,
                          "source_depth": case["depth"], "decoded_frames": decoded}
                (clip.with_suffix(".audit.json")).write_text(json.dumps(record, indent=2, sort_keys=True) + "\n")
            checked += 1
        except (OSError, KeyError, TypeError, ValueError, subprocess.SubprocessError):
            print(f"FAIL: {relative}: synthetic stream audit refused")
            return 1
    if any(row["path"] == "synthetic/video_mpeg2_es.dcm" for row in selected):
        try:
            refusals = native_refusal_controls(base, producer, environment)
            (base / "video_streams" / "native-refusals.audit.json").write_text(json.dumps(refusals, indent=2) + "\n")
        except (OSError, KeyError, TypeError, ValueError, subprocess.SubprocessError):
            print("FAIL: synthetic native conformance refusal controls")
            return 1
    print(f"OK: {checked} synthetic stream cases extracted and independently decoded")
    return 0
