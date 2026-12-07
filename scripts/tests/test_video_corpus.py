"""Synthetic video conformance controls. Host processes are injected here."""
import copy
import importlib.util
import io
import json
import os
from pathlib import Path
import struct
import sys
import tempfile
import unittest
from unittest import mock
from contextlib import redirect_stdout

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import corpus_check as check
import corpus_synth as synth
import mpeg2_scrubber_fixtures as scrubber
import video_synth as video
from video_corpus_audit import validate_native, validate_gold
import pydicom

spec = importlib.util.spec_from_file_location("corpus_coverage_controls", Path(__file__).with_name("test_corpus_check.py"))
coverage_controls = importlib.util.module_from_spec(spec)
spec.loader.exec_module(coverage_controls)


class PortableScrubberFixtures(unittest.TestCase):
    def test_requires_the_declared_gop_for_both_portable_cases(self):
        for name in ("video_mpeg2_es.dcm", "video_mpeg2_ts.dcm"):
            with self.subTest(name=name):
                case = scrubber.definition(name)
                self.assertEqual(case["gop"], 12)
                with mock.patch.object(scrubber, "VIDEO_CASES", [dict(case, gop=13)]):
                    with self.assertRaisesRegex(ValueError, "definition differs from the portable Scrubber workload"):
                        scrubber.definition(name)

    def test_keeps_each_independent_marker_at_its_presentation_ordinal(self):
        rows = [{"n": ordinal, "identity": ordinal} for ordinal in range(60)]
        self.assertEqual(scrubber.verified_ordinals(rows), list(range(60)))
        rows[23]["identity"], rows[24]["identity"] = rows[24]["identity"], rows[23]["identity"]
        with self.assertRaisesRegex(ValueError, "picture markers differ from their presentation order"):
            scrubber.verified_ordinals(rows)


class VideoDeclarations(unittest.TestCase):
    def test_exact_twelve_video_cases_cover_nine_codec_container_triplets(self):
        actual = {(case["codec"], case["container"], case["depth"]) for case in video.VIDEO_CASES}
        self.assertEqual(actual, {("h264", "mp4", 8), ("h264", "mpegts", 8), ("hevc", "mp4", 8),
                                 ("hevc", "mpegts", 8), ("hevc", "mp4", 10), ("hevc", "mpegts", 10),
                                 ("mpeg2", "mpeg2video", 8), ("mpeg2", "mpegts", 8), ("mpeg2", "mpegps", 8)})
        expected_suffixes = {("h264", "mp4", 8): "102", ("h264", "mpegts", 8): "102.1",
                             ("hevc", "mp4", 8): "107", ("hevc", "mpegts", 8): "107",
                             ("hevc", "mp4", 10): "108", ("hevc", "mpegts", 10): "108",
                             ("mpeg2", "mpeg2video", 8): "100", ("mpeg2", "mpegts", 8): "100.1",
                             ("mpeg2", "mpegps", 8): "100"}
        for case in video.VIDEO_CASES:
            self.assertEqual(case["syntax"], "1.2.840.10008.1.2.4." + expected_suffixes[(case["codec"], case["container"], case["depth"])])
            self.assertEqual((case["frames"], case["rate"]), (60, 25))
            # The field-picture clip is all intra with a group header and a
            # random access point on every frame, so its gop is 1.
            self.assertEqual(case["gop"], 1 if case.get("scan") == "interlaced-field" else 12)
            self.assertEqual(case.get("allIntra", False), case.get("scan") == "interlaced-field")
            self.assertEqual(case["fragments"], 3 if case["syntax"].endswith(".1") else 1)
            self.assertEqual(case["sopClass"], "1.2.840.10008.5.1.4.1.1.77.1.4.1")
            self.assertEqual(case["modality"], "XC")
            self.assertEqual(case["validationScope"], "stream-transfer-syntax")
            self.assertEqual(case["gaps"], ["iod-depth-conflict"] if case["depth"] == 10 else [])
        self.assertEqual(len(video.VIDEO_CASES), 12)
        self.assertEqual(len(check.REGISTRY_TRANSFER_SYNTAXES), 19)
        self.assertEqual(len(check.VIDEO_TRANSFER_SYNTAXES), 16)
        self.assertFalse(any(case["syntax"].endswith((".103", ".105", ".106")) for case in video.VIDEO_CASES))
        self.assertEqual([case["name"] for case in video.VIDEO_CASES if "scan" in case],
                         ["video_mpeg2_es_interlaced.dcm", "video_mpeg2_es_fields.dcm"])
        self.assertEqual([case["scan"] for case in video.VIDEO_CASES if "scan" in case],
                         ["interlaced-frame", "interlaced-field"])
        self.assertEqual([case["name"] for case in video.VIDEO_CASES if "photometric" in case],
                         ["video_mpeg2_es_mono2.dcm"])
        self.assertEqual([case["photometric"] for case in video.VIDEO_CASES if "photometric" in case],
                         ["MONOCHROME2"])

    def test_all_depths_and_fragment_shapes_have_independent_pixel_declarations(self):
        # Labelled arbitrary stream bytes test encapsulation only, not decoding.
        encoded = bytes(range(251)) * 3
        with tempfile.TemporaryDirectory() as directory:
            for case in video.VIDEO_CASES:
                path = Path(directory) / case["name"]
                synth.write_video_instance(path, encoded, case)
                ds = pydicom.dcmread(path)
                items = synth.pixel_items(ds.PixelData)
                self.assertEqual(items[0], b"")
                self.assertEqual(len(items) - 1, case["fragments"])
                self.assertTrue(all(len(fragment) % 2 == 0 for fragment in items[1:]))
                self.assertEqual(b"".join(items[1:]), encoded + b"\0")
                self.assertEqual(int(ds.NumberOfFrames), 60)
                self.assertEqual(str(ds.file_meta.TransferSyntaxUID), case["syntax"])
                photometric = video.case_photometric(case)
                if photometric == "YBR_PARTIAL_420":
                    self.assertEqual((int(ds.SamplesPerPixel), ds.PhotometricInterpretation, int(ds.PlanarConfiguration)), (3, photometric, 0))
                else:
                    # Plan item 5. The monochrome wrapper declares one sample
                    # and, per PS3.3 C.7.6.3.1.3, no Planar Configuration
                    # element at all.
                    self.assertEqual((int(ds.SamplesPerPixel), ds.PhotometricInterpretation), (1, photometric))
                    self.assertNotIn("PlanarConfiguration", ds)
                depth = case["depth"]
                self.assertEqual((int(ds.BitsAllocated), int(ds.BitsStored), int(ds.HighBit), int(ds.PixelRepresentation)),
                                 (16 if depth == 10 else 8, depth, depth - 1, 0))
                self.assertEqual(int(ds[0x7fe00003].value), len(encoded))

    def test_main10_marker_is_native_unsigned_right_aligned_words(self):
        # PS3.5 8.2.11 unsigned16/10/9. Original8bit studio symbols scaled by4.
        for number in (0, 1, 255, 256, 299, 65535):
            raw = video.raw_frame(number, 64, 64, 10)
            self.assertEqual(len(raw), 64 * 64 * 3)
            self.assertEqual(video.identity_from_luma(raw[:8192], 64, 64, 10), number)
            words = struct.unpack("<6144H", raw)
            self.assertTrue(all(word <= 1023 for word in words))
            self.assertTrue(all(word == 512 for word in words[4096:]))
        white = video.raw_frame(65535, 64, 64, 10)
        self.assertEqual(struct.unpack_from("<H", white)[0], 940)
        bad = bytearray(white[:8192]); struct.pack_into("<H", bad, 0, 1024)
        with self.assertRaisesRegex(ValueError, "right-aligned"):
            video.identity_from_luma(bad, 64, 64, 10)

    def test_actual_native_depth_gold_checks_chroma_words_and_digests(self):
        class LabelledDecoder:
            def __init__(self, data): self.stdout, self.running = io.BytesIO(data), True
            def wait(self): self.running = False; return 0
            def poll(self): return None if self.running else 0
            def kill(self): self.running = False
        raw = video.raw_frame(0, 64, 64, 10)
        with mock.patch.object(video.subprocess, "Popen", return_value=LabelledDecoder(raw)):
            frames = video.decoded_gold(Path("labelled-main10.mp4"), 64, 64, 1, 10)
        import hashlib
        self.assertEqual(frames[0]["cb"], hashlib.sha256(raw[8192:10240]).hexdigest())
        bad = bytearray(raw); struct.pack_into("<H", bad, 8192, 32768)
        with mock.patch.object(video.subprocess, "Popen", return_value=LabelledDecoder(bad)), self.assertRaisesRegex(ValueError, "right-aligned"):
            video.decoded_gold(Path("labelled-main10.mp4"), 64, 64, 1, 10)

    def test_no_frame_rate_conversion_and_single_thread_codec_owners(self):
        command = video.decoder_command(Path("synthetic.mp4"), 10)
        self.assertNotIn("-vsync", command)
        self.assertEqual(command[command.index("-fps_mode") + 1], "passthrough")
        self.assertEqual(command[command.index("-pix_fmt") + 1], "yuv420p10le")
        for case in video.VIDEO_CASES:
            command = video.corpus_encoder_command(case, Path("synthetic.bin"))
            if case["codec"] == "hevc":
                params = command[command.index("-x265-params") + 1]
                self.assertIn("pools=none:frame-threads=1", params)
                self.assertIn("level-idc=5.1", params)
            elif case["codec"] == "mpeg2":
                self.assertGreater(len(command) - 1 - command[::-1].index("-threads"), command.index("-c:v"))
                self.assertEqual(command[command.index("-level:v") + 1], "8")

    def test_benchmark_route_reuses_same_writer_without_extra_folder_inputs(self):
        def generated(out, workload):
            out.mkdir(parents=True)
            (out / f"video_{workload}.mp4").write_bytes(b"labelled encoded fixture")
            (out / f"video_{workload}_gold.json").write_text("{}")
            return {}
        with tempfile.TemporaryDirectory() as directory, mock.patch.object(video, "generate", side_effect=generated):
            for workload, frames, rate, width, height in [("hd", 300, 30, 1920, 1080), ("sd", 250, 25, 720, 576)]:
                target = synth.write_benchmark_video(Path(directory) / workload, workload)
                self.assertEqual(list(target.parent.iterdir()), [target])
                ds = pydicom.dcmread(target)
                self.assertEqual((int(ds.NumberOfFrames), int(ds.CineRate), int(ds.Columns), int(ds.Rows)), (frames, rate, width, height))
                self.assertEqual(str(ds.file_meta.TransferSyntaxUID), "1.2.840.10008.1.2.4.102")


class StreamCoverage(unittest.TestCase):
    def audit(self, lines):
        rows = [dict(zip(check.COLUMNS, line.split("\t"))) for line in lines]
        output = io.StringIO()
        with redirect_stdout(output):
            result = check.coverage(rows)
        return result, output.getvalue()

    def test_missing_one_or_all_video_rows_fails_without_losing_image_requirement(self):
        complete = coverage_controls.complete_rows()
        for removed in ["video_h264_ts.dcm", "video_"]:
            result, output = self.audit([line for line in complete if removed not in line])
            self.assertEqual(result, 1)
            self.assertIn("missing required video codec/container case", output)
        removed_image = check.REGISTRY_TRANSFER_SYNTAXES[0]
        result, output = self.audit([line for line in complete if line.split("\t")[2] != removed_image])
        self.assertEqual(result, 1); self.assertIn(removed_image, output)

    def test_stream_token_image_token_and_fabricated_stereo_are_refused(self):
        original = coverage_controls.complete_rows()
        for old, new in [("colour, video, h264-mp4", "colour, h264-mp4"),
                         ("synthetic, mono16", "synthetic, mono16, video"),
                         ("1.2.840.10008.1.2.4.102\t", "1.2.840.10008.1.2.4.105\t")]:
            changed = [line.replace(old, new) for line in original]
            self.assertEqual(self.audit(changed)[0], 1)
        self.assertEqual(self.audit(original)[0], 0)

    def test_video_rows_cannot_fill_a_missing_image_tolerance_class(self):
        lines = [line for line in coverage_controls.complete_rows() if "video" in line or "colour" not in line and ", us" not in line]
        result, output = self.audit(lines)
        self.assertEqual(result, 1); self.assertIn("has no colour or ultrasound", output)

    def test_metadata_audit_rejects_wrong_video_depth_and_ordinary_partial420(self):
        case = video.VIDEO_CASES[4]
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory); target = root / "synthetic" / case["name"]
            synth.write_video_instance(target, b"labelled synthetic", case)
            row = {"path": "synthetic/" + case["name"], "category": "synthetic, colour, video", "modality": "XC", "transfer_syntax": case["syntax"]}
            self.assertEqual(check.metadata_problems([row], root), [])
            ds = pydicom.dcmread(target); ds.BitsStored = 8; ds.HighBit = 7; ds.save_as(target, enforce_file_format=True)
            self.assertTrue(check.metadata_problems([row], root))
            ds.file_meta.TransferSyntaxUID = "1.2.840.10008.1.2.1"
            del ds.PixelData
            ds.save_as(target, enforce_file_format=True)
            ordinary = {**row, "transfer_syntax": "1.2.840.10008.1.2.1", "category": "synthetic, colour"}
            self.assertTrue(check.metadata_problems([ordinary], root))

    def test_metadata_audit_accepts_the_mono2_mpeg2_wrapper(self):
        case = next(case for case in video.VIDEO_CASES if case.get("photometric") == "MONOCHROME2")
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory); target = root / "synthetic" / case["name"]
            synth.write_video_instance(target, b"labelled synthetic", case)
            row = {"path": "synthetic/" + case["name"], "category": "synthetic, mono8, video, mpeg2-mpeg2video-8bit",
                   "modality": "XC", "transfer_syntax": case["syntax"]}
            self.assertEqual(check.metadata_problems([row], root), [])

    def test_metadata_audit_refuses_mono2_outside_mpeg2_and_under_a_colour_claim(self):
        case = next(case for case in video.VIDEO_CASES if case.get("photometric") == "MONOCHROME2")
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory); target = root / "synthetic" / case["name"]
            synth.write_video_instance(target, b"labelled synthetic", case)
            row = {"path": "synthetic/" + case["name"], "category": "synthetic, mono8, video",
                   "modality": "XC", "transfer_syntax": case["syntax"]}
            colour = {**row, "category": "synthetic, colour, video, mpeg2-mpeg2video-8bit"}
            self.assertTrue(any("colour category does not match the pixel module" in problem
                                for problem in check.metadata_problems([colour], root)))
            ds = pydicom.dcmread(target)
            ds.file_meta.TransferSyntaxUID = "1.2.840.10008.1.2.4.102"
            ds.save_as(target, enforce_file_format=True)
            h264 = {**row, "transfer_syntax": "1.2.840.10008.1.2.4.102"}
            self.assertTrue(any("monochrome video is only accepted under an MPEG-2 stream syntax" in problem
                                for problem in check.metadata_problems([h264], root)))

    def test_metadata_audit_accepts_mono2_under_the_fragmentable_mpeg2_syntaxes(self):
        # PS3.5 8.2.5 and 8.2.6 both accept the monochrome wrapper, so the
        # fragmentable MPEG-2 syntaxes are refused nowhere.
        case = next(case for case in video.VIDEO_CASES if case.get("photometric") == "MONOCHROME2")
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            target = root / "synthetic" / case["name"]
            target.parent.mkdir()
            for suffix in ("100.1", "101.1"):
                syntax = "1.2.840.10008.1.2.4." + suffix
                variant = {**case, "syntax": syntax, "fragments": 3}
                synth.write_video_instance(target, b"labelled synthetic", variant)
                row = {"path": "synthetic/" + case["name"], "category": "synthetic, mono8, video",
                       "modality": "XC", "transfer_syntax": syntax}
                self.assertEqual(check.metadata_problems([row], root), [])

    def test_the_mono8_check_bites_on_bits_allocated(self):
        case = next(case for case in video.VIDEO_CASES if case.get("photometric") == "MONOCHROME2")
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory); target = root / "synthetic" / case["name"]
            synth.write_video_instance(target, b"labelled synthetic", case)
            row = {"path": "synthetic/" + case["name"], "category": "synthetic, mono8, video",
                   "modality": "XC", "transfer_syntax": case["syntax"]}
            self.assertEqual(check.metadata_problems([row], root), [])
            ds = pydicom.dcmread(target); ds.BitsAllocated = 16
            ds.save_as(target, enforce_file_format=True)
            self.assertTrue(any("mono8 category does not match the pixel module" in problem
                                for problem in check.metadata_problems([row], root)))

    def test_the_monochrome_mpeg2_syntax_list_is_the_four_video_syntaxes(self):
        self.assertEqual(video.MONO_VIDEO_MPEG2_SYNTAXES,
                         tuple("1.2.840.10008.1.2.4." + suffix
                               for suffix in ("100", "100.1", "101", "101.1")))

    def test_monochrome2_outside_mpeg2_is_refused_at_the_case(self):
        case = dict(next(case for case in video.VIDEO_CASES if case.get("photometric") == "MONOCHROME2"))
        case["syntax"] = "1.2.840.10008.1.2.4.102"
        with self.assertRaisesRegex(ValueError, "MPEG-2 video transfer syntax"):
            video.case_photometric(case)
        for suffix in ("100", "100.1", "101", "101.1"):
            case["syntax"] = "1.2.840.10008.1.2.4." + suffix
            self.assertEqual(video.case_photometric(case), "MONOCHROME2")


class AuditComposition(unittest.TestCase):
    def test_existing_image_digest_success_does_not_hide_a_failed_video_audit(self):
        from types import SimpleNamespace
        import video_corpus_audit
        rows = [{"path": "synthetic/" + case["name"], "sha256": "a" * 64, "transfer_syntax": case["syntax"], "category": "synthetic, colour, video"}
                for case in video.VIDEO_CASES]
        with tempfile.TemporaryDirectory() as directory:
            table = Path(directory) / "image-digests.tsv"; table.write_text(check.DECODE_HEADER + "\n")
            with mock.patch.object(check, "DECODE_DIGESTS", table), mock.patch.object(check, "_route_module", return_value=SimpleNamespace(READ_BACK={})), \
                 mock.patch.object(video_corpus_audit, "audit_video_rows", return_value=1) as audit, redirect_stdout(io.StringIO()):
                self.assertEqual(check.verify_decode_digests(rows), 1)
                audit.assert_called_once_with(rows, check.corpus_dir())


class NativeArtifactProvenance(unittest.TestCase):
    def test_default_build_records_the_actual_unique_example_artifact(self):
        from types import SimpleNamespace
        import video_corpus_audit as audit
        with tempfile.TemporaryDirectory() as directory:
            executable = Path(directory) / "video_corpus"; executable.write_bytes(b"labelled native artifact"); executable.chmod(0o700)
            expected = Path(audit.__file__).resolve().parents[1] / "crates/ocelli-dicom/examples/video_corpus.rs"
            message = {"reason": "compiler-artifact", "target": {"name": "video_corpus", "kind": ["example"], "src_path": str(expected)}, "executable": str(executable)}
            success = SimpleNamespace(returncode=0, stdout=json.dumps(message) + "\n" + json.dumps({"reason": "build-finished", "success": True}))
            with mock.patch.dict(os.environ, {}, clear=True), mock.patch.object(audit.subprocess, "run", return_value=success) as run:
                producer, evidence = audit.resolve_native_producer()
            self.assertEqual(producer, [str(executable)])
            self.assertEqual(evidence["artifact_sha256"], audit.digest(executable))
            self.assertNotEqual(evidence["artifact_sha256"], evidence["wrapper_sha256"])
            self.assertIn("--locked", run.call_args.args[0]); self.assertIn("--release", run.call_args.args[0])
            self.assertEqual(run.call_args.kwargs["env"]["CARGO_BUILD_JOBS"], "1")
            for messages in [[], [message, message], [{**message, "executable": str(executable) + "-missing"}],
                             [{**message, "target": {**message["target"], "name": "wrong_example"}}],
                             [{**message, "target": {**message["target"], "src_path": str(expected) + "-wrong"}}]]:
                output = "\n".join(json.dumps(row) for row in messages)
                with mock.patch.dict(os.environ, {}, clear=True), mock.patch.object(audit.subprocess, "run", return_value=SimpleNamespace(returncode=0, stdout=output)), self.assertRaises(ValueError):
                    audit.resolve_native_producer()
            with mock.patch.dict(os.environ, {}, clear=True), mock.patch.object(audit.subprocess, "run", return_value=SimpleNamespace(returncode=101, stdout="")), self.assertRaises(ValueError):
                audit.resolve_native_producer()
            with mock.patch.dict(os.environ, {"OCELLI_VIDEO_CORPUS_EXAMPLE": str(executable)}), mock.patch.object(audit.subprocess, "run") as run:
                producer, evidence = audit.resolve_native_producer()
            run.assert_not_called(); self.assertEqual(producer, [str(executable)])
            self.assertEqual(evidence["mode"], "explicit-executable")


class GoldProvenance(unittest.TestCase):
    def test_native_depth_commands_and_source_digest_cannot_be_omitted_or_damaged(self):
        import hashlib
        case = video.VIDEO_CASES[0]; clip = Path("video_h264_mp4.bin")
        source = hashlib.sha256(b"".join(video.raw_frame(n, 64, 64) for n in range(60))).hexdigest()
        gold = {"schemaVersion": 1, "case": case, "tools": {"ffmpeg": "labelled version", "ffprobe": "labelled version"},
                "encoder_argv": video.corpus_encoder_command(case, clip), "decoder_argv": video.decoder_command(clip),
                "source_depth": 8, "source_sha256": source, "clip_sha256": "a" * 64, "generator_sha256": "b" * 64,
                "identity_generator_sha256": "c" * 64, "part10_sha256": "d" * 64, "case_definition_sha256": "e" * 64,
                "writer_sha256": "f" * 64, "observed": {}, "decoded_frames": []}
        validate_gold(gold, case)
        for key, wrong in [("source_sha256", "0" * 64), ("source_depth", 10), ("decoder_argv", []), ("tools", {})]:
            changed = copy.deepcopy(gold); changed[key] = wrong
            with self.subTest(field=key), self.assertRaises(ValueError): validate_gold(changed, case)
        del gold["encoder_argv"]
        with self.assertRaises(ValueError): validate_gold(gold, case)


class ClosedNativeFacts(unittest.TestCase):
    def facts(self):
        case = video.VIDEO_CASES[0]
        return {"schemaVersion": 1, "validationScope": "stream-transfer-syntax", "gaps": [], "sopClass": case["sopClass"], "modality": "XC", "highBit": 7, "pixelRepresentation": 0, "case": case["name"], "inputSha256": "a" * 64, "streamSha256": "b" * 64,
                "syntax": case["syntax"], "bitsStored": 8, "codec": "H264", "container": "Mp4", "codecString": "avc1.640029",
                "samples": 60, "codedSize": {"width": 64, "height": 64}, "visibleSize": {"width": 64, "height": 64},
                "timescale": 25, "pts": [str(n) for n in range(60)], "randomAccess": [0, 12, 24, 36, 48],
                "declarations": {"rows": 64, "columns": 64, "frames": 60, "bitsAllocated": 8, "samplesPerPixel": 3, "planarConfiguration": 0},
                "fragments": 1, "offsetTableEntries": 0}

    def test_actual_source_binding_and_timestamps_are_required_not_stdout_success(self):
        facts = self.facts(); case = video.VIDEO_CASES[0]
        validate_native(facts, case, "a" * 64, "b" * 64)
        for key, wrong in [("inputSha256", "c" * 64), ("streamSha256", "d" * 64), ("samples", 3),
                           ("offsetTableEntries", 1), ("visibleSize", {"width": 32, "height": 64}), ("timescale", 24)]:
            changed = copy.deepcopy(facts); changed[key] = wrong
            with self.subTest(field=key), self.assertRaises(ValueError):
                validate_native(changed, case, "a" * 64, "b" * 64)
        facts["pts"][0] = "00"
        with self.assertRaises(ValueError): validate_native(facts, case, "a" * 64, "b" * 64)

    def test_mpegps_container_maps_to_the_rust_program_stream_variant(self):
        case = next(case for case in video.VIDEO_CASES if case["container"] == "mpegps")
        facts = {"schemaVersion": 1, "validationScope": case["validationScope"], "gaps": case["gaps"], "sopClass": case["sopClass"], "modality": "XC",
                 "highBit": case["depth"] - 1, "pixelRepresentation": 0, "case": case["name"], "inputSha256": "a" * 64, "streamSha256": "b" * 64,
                 "syntax": case["syntax"], "bitsStored": case["depth"], "codec": "Mpeg2", "container": "ProgramStream", "codecString": None,
                 "samples": case["frames"], "codedSize": {"width": case["width"], "height": case["height"]},
                 "visibleSize": {"width": case["width"], "height": case["height"]},
                 # H.222.0 2.4.3.7 stamps only the access unit whose first
                 # picture start code commences in a PES packet, so the F-242
                 # groundwork records that a program stream contributes no
                 # presentation times and the table counts positions with no
                 # timescale. This is the shape the built producer writes.
                 "timescale": None, "pts": [str(n) for n in range(case["frames"])],
                 "randomAccess": list(range(0, case["frames"], case["gop"])),
                 "declarations": {"rows": case["height"], "columns": case["width"], "frames": case["frames"],
                                  "bitsAllocated": 8, "samplesPerPixel": 3, "planarConfiguration": 0},
                 "fragments": case["fragments"], "offsetTableEntries": 0}
        validate_native(facts, case, "a" * 64, "b" * 64)
        for wrong in ("MpegTs", "Mpeg2Es", "Mp4"):
            changed = copy.deepcopy(facts); changed["container"] = wrong
            with self.subTest(container=wrong), self.assertRaises(ValueError):
                validate_native(changed, case, "a" * 64, "b" * 64)

    def test_program_stream_facts_carry_no_timescale_and_only_positions(self):
        """The audit accepts the program stream's no-timescale facts and
        refuses a fabricated clock or a reordered position table."""
        case = next(case for case in video.VIDEO_CASES if case["container"] == "mpegps")
        facts = {"schemaVersion": 1, "validationScope": case["validationScope"], "gaps": case["gaps"], "sopClass": case["sopClass"], "modality": "XC",
                 "highBit": case["depth"] - 1, "pixelRepresentation": 0, "case": case["name"], "inputSha256": "a" * 64, "streamSha256": "b" * 64,
                 "syntax": case["syntax"], "bitsStored": case["depth"], "codec": "Mpeg2", "container": "ProgramStream", "codecString": None,
                 "samples": case["frames"], "codedSize": {"width": case["width"], "height": case["height"]},
                 "visibleSize": {"width": case["width"], "height": case["height"]},
                 "timescale": None, "pts": [str(n) for n in range(case["frames"])],
                 "randomAccess": list(range(0, case["frames"], case["gop"])),
                 "declarations": {"rows": case["height"], "columns": case["width"], "frames": case["frames"],
                                  "bitsAllocated": 8, "samplesPerPixel": 3, "planarConfiguration": 0},
                 "fragments": case["fragments"], "offsetTableEntries": 0}
        validate_native(facts, case, "a" * 64, "b" * 64)
        for wrong in (case["rate"], 90000):
            changed = copy.deepcopy(facts); changed["timescale"] = wrong
            with self.subTest(timescale=wrong), self.assertRaises(ValueError):
                validate_native(changed, case, "a" * 64, "b" * 64)
        rotated = copy.deepcopy(facts)
        rotated["pts"] = rotated["pts"][1:] + rotated["pts"][:1]
        with self.assertRaises(ValueError):
            validate_native(rotated, case, "a" * 64, "b" * 64)

    def test_mono2_native_declarations_follow_the_case_photometric(self):
        case = next(case for case in video.VIDEO_CASES if case.get("photometric") == "MONOCHROME2")
        facts = {"schemaVersion": 1, "validationScope": case["validationScope"], "gaps": case["gaps"], "sopClass": case["sopClass"], "modality": "XC",
                 "highBit": case["depth"] - 1, "pixelRepresentation": 0, "case": case["name"], "inputSha256": "a" * 64, "streamSha256": "b" * 64,
                 "syntax": case["syntax"], "bitsStored": case["depth"], "codec": "Mpeg2", "container": "Mpeg2Es", "codecString": None,
                 "samples": case["frames"], "codedSize": {"width": case["width"], "height": case["height"]},
                 "visibleSize": {"width": case["width"], "height": case["height"]},
                 "timescale": None, "pts": [str(n) for n in range(case["frames"])],
                 "randomAccess": list(range(0, case["frames"], case["gop"])),
                 "declarations": {"rows": case["height"], "columns": case["width"], "frames": case["frames"],
                                  "bitsAllocated": 8, "samplesPerPixel": 1, "planarConfiguration": None},
                 "fragments": case["fragments"], "offsetTableEntries": 0}
        validate_native(facts, case, "a" * 64, "b" * 64)
        for wrong in ({"samplesPerPixel": 3, "planarConfiguration": None},
                      {"samplesPerPixel": 1, "planarConfiguration": 0}):
            changed = copy.deepcopy(facts); changed["declarations"].update(wrong)
            with self.subTest(declarations=wrong), self.assertRaises(ValueError):
                validate_native(changed, case, "a" * 64, "b" * 64)


if __name__ == "__main__":
    unittest.main()
