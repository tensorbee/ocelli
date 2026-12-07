"""F-241 fixture source controls. These do not encode or take measurements."""
import importlib.util
from pathlib import Path
import unittest
from unittest import mock
from io import BytesIO
import tempfile

SOURCE = Path(__file__).resolve().parents[1] / "video_synth.py"
spec = importlib.util.spec_from_file_location("video_synth", SOURCE)
assert spec and spec.loader
video = importlib.util.module_from_spec(spec)
spec.loader.exec_module(video)


class VideoFixtureTests(unittest.TestCase):
    def test_fixed_workloads_match_ac23(self):
        self.assertEqual(video.WORKLOADS["hd"], dict(width=1920, height=1080, frames=300, rate=30, gop=30))
        self.assertEqual(video.WORKLOADS["sd"], dict(width=720, height=576, frames=250, rate=25, gop=30))

    def test_mpeg2_benchmark_encodes_the_requested_profile_level_and_reordering(self):
        case = dict(codec="mpeg2", depth=8, width=1920, height=1080, rate=30,
                    frames=300, gop=30, container="mpegts", mpeg2_level=4, b_frames=2)
        argv = video.corpus_encoder_command(case, Path("benchmark.ts"))
        self.assertEqual(argv[argv.index("-profile:v") + 1], "4")
        self.assertEqual(argv[argv.index("-level:v") + 1], "4")
        self.assertEqual(argv[argv.index("-bf") + 1], "2")
        self.assertIn("+cgop+bitexact", argv)

    def test_all_three_hundred_independent_pixel_identities(self):
        # 0 and256 must differ. A modulo256 source or reader fails this row.
        for number in range(300):
            plane = video.raw_frame(number, 64, 64)[:4096]
            self.assertEqual(video.identity_from_luma(plane, 64, 64), number)
        self.assertNotEqual(video.raw_frame(0, 64, 64), video.raw_frame(256, 64, 64))

    def test_padding_keeps_the_original_sixteen_bit_picture_and_neutral_chroma(self):
        raw = video.raw_frame(299, 1920, 1080)
        self.assertEqual(len(raw), 1920 * 1080 * 3 // 2)
        self.assertEqual(video.identity_from_luma(raw[:1920 * 1080], 1920, 1080), 299)
        self.assertEqual(raw[64], 128)
        self.assertEqual(set(raw[1920 * 1080:]), {128})
        # Independent high pair: frame65535 consists of eight white markers.
        white = video.raw_frame(65535, 64, 64)
        self.assertTrue(all(value == 235 for value in white[:64 * 32]))

    def test_closed_group_and_profile_are_encoder_inputs(self):
        argv = video.encoder_command(1920, 1080, 30, 30, Path("fixture.mp4"))
        self.assertEqual(argv[argv.index("-profile:v") + 1], "high")
        self.assertEqual(argv[argv.index("-level:v") + 1], "4.1")
        self.assertEqual(argv[argv.index("-x264-params") + 1],
                         "keyint=30:min-keyint=30:scenecut=0:open-gop=0:bframes=2:threads=1")
        self.assertEqual(argv[argv.index("-r") + 1], "30")

    def test_invalid_dimensions_and_identity_are_refused(self):
        for value in [-1, 65536, True, 1.5]:
            with self.assertRaises(ValueError):
                video.raw_frame(value, 64, 64)
        for width, height in [(63, 64), (64, 63), (65, 64), (64, 65)]:
            with self.assertRaises(ValueError):
                video.raw_frame(1, width, height)
        with self.assertRaises(ValueError):
            video.identity_from_luma(bytes(4095), 64, 64)


class BitFieldTests(unittest.TestCase):
    """The bit-field helpers the field-picture rewrite reads and writes."""

    def test_reads_hand_made_bytes(self):
        self.assertEqual(video._get_bits(b"\xab\xcd", 0, 8), 0xAB)
        self.assertEqual(video._get_bits(b"\xab\xcd", 4, 8), 0xBC)
        self.assertEqual(video._get_bits(b"\xab\xcd", 8, 4), 0xC)
        self.assertEqual(video._get_bits(b"\xab\xcd", 12, 4), 0xD)
        self.assertEqual(video._get_bits(b"\x80", 0, 1), 1)
        self.assertEqual(video._get_bits(b"\x40", 1, 1), 1)
        self.assertEqual(video._get_bits(b"\x01", 7, 1), 1)
        self.assertEqual(video._get_bits(b"\xab\xcd", 0, 16), 0xABCD)

    def test_set_then_get_round_trips(self):
        for offset, width, value in [(0, 3, 5), (5, 7, 100), (11, 12, 576), (28, 4, 3), (31, 1, 1)]:
            with self.subTest(offset=offset, width=width):
                data = bytearray(8)
                video._set_bits(data, offset, width, value)
                self.assertEqual(video._get_bits(bytes(data), offset, width), value)

    def test_set_leaves_neighbouring_bits_alone(self):
        data = bytearray(b"\xff\xff\xff\xff")
        # 576 is 001001000000, so only bits 12 to 23 move.
        video._set_bits(data, 12, 12, 576)
        self.assertEqual(bytes(data), b"\xff\xf2\x40\xff")
        wide = bytearray(b"\xde\xad\xbe\xef")
        video._set_bits(wide, 28, 4, 0xA)
        self.assertEqual(bytes(wide), b"\xde\xad\xbe\xea")
        with self.assertRaises(ValueError):
            video._set_bits(bytearray(2), 0, 4, 16)


class FieldPictureRewriteTests(unittest.TestCase):
    """The header rewrite that turns coded half-height pictures into fields.

    Every expected byte here is computed by hand from the rewrite table, not
    by running the rewriter.
    """

    def miniature(self):
        """One field pair: sequence header, extension, display extension,
        group, picture headers, coding extensions and fake slices.

        The coding extension carries top_field_first 1 and q_scale_type,
        intra_vlc_format and alternate_scan each 1 before the rewrite, so
        the test sees the rewrite clear the first and preserve the others.
        """
        seq_header = b"\x00\x00\x01\xb3" + bytes.fromhex("2d012016ffffffff")
        seq_ext = b"\x00\x00\x01\xb5" + bytes.fromhex("148a0000040000")
        display = b"\x00\x00\x01\xb5" + bytes.fromhex("2011223344556677")
        # A group header counted at the doubled 50 Hz rate: Table 6-11's
        # time_code_pictures is 37 (bits 19 to 24), the marker_bit at bit 12
        # is set, closed_gop at bit 25 is set and broken_link is 0.
        group = b"\x00\x00\x01\xb8" + bytes.fromhex("000812c0")
        picture_top = b"\x00\x00\x01\x00" + bytes.fromhex("008ffff8")
        picture_bottom = b"\x00\x00\x01\x00" + bytes.fromhex("014ffff8")
        coding = b"\x00\x00\x01\xb5" + bytes.fromhex("8ffff3dd80")
        slice_start = b"\x00\x00\x01\x01\x5a\xa5"
        source = (seq_header + seq_ext + display + group + picture_top + coding + slice_start
                  + seq_header + seq_ext + group + picture_bottom + coding + slice_start)
        return source, seq_header, seq_ext, display, group, picture_top, picture_bottom, coding, slice_start

    def test_the_field_pair_is_rewritten_byte_for_byte(self):
        source, seq_header, seq_ext, _display, _group, picture_top, picture_bottom, coding, slice_start = self.miniature()
        expected = (
            # Sequence header: vertical_size bits 12 to 23 set to 576, so
            # bytes 1 and 2 become 00000010 01000000, and frame_rate_code
            # bits 28 to 31 set to 3, so byte 3 becomes 00010011.
            b"\x00\x00\x01\xb3" + bytes.fromhex("2d024013ffffffff")
            # Sequence extension: progressive_sequence is bit 12, cleared,
            # so byte 1 becomes 10000010. low_delay and the rest untouched.
            + b"\x00\x00\x01\xb5" + bytes.fromhex("14820000040000")
            # Display extension removed. The group is kept before the top
            # field. 6.2.2.6 lays the header out as time_code, 25 bits, then
            # closed_gop, then broken_link, and Table 6-11 lays time_code
            # out as drop_frame_flag (1 bit), hours (5), minutes (6),
            # marker_bit (1), seconds (6) and pictures (6). The zeroed count
            # with its marker is the 25-bit value 1 << 12 = 4096, and bit 12
            # is the weight-8 bit of the second byte, so bytes 0 to 2 become
            # 00 08 00: the pictures count 37 is cleared and the marker
            # stays. Bits 25 and 26 stay as encoded, so byte 3 keeps
            # closed_gop 1 (01000000) and broken_link 0.
            + b"\x00\x00\x01\xb8" + bytes.fromhex("00080040") + picture_top
            # Coding extension: picture_structure bits 22 to 23 become 01,
            # so byte 2 becomes 11110001, and top_field_first,
            # frame_pred_frame_dct, repeat_first_field, chroma_420_type and
            # progressive_frame all become 0, while q_scale_type,
            # intra_vlc_format and alternate_scan stay 1, so byte 3 becomes
            # 00011100 and byte 4 becomes 00.
            + b"\x00\x00\x01\xb5" + bytes.fromhex("8ffff11c00") + slice_start
            # The bottom field carries no sequence header, extension or
            # group. Its temporal_reference 5 is rewritten to the top
            # field's 2, which was read and not assumed, so its picture
            # header becomes identical to the top field's.
            + picture_top
            # picture_structure bits 22 to 23 become 10, byte 2 is 11110010.
            + b"\x00\x00\x01\xb5" + bytes.fromhex("8ffff21c00") + slice_start)
        self.assertEqual(video._rewrite_field_picture_stream(source, 3, 576), expected)
        # The untouched inputs stay in the output where the table keeps them.
        self.assertNotIn(picture_bottom, expected)
        self.assertNotIn(coding, expected)

    def test_the_rewrite_clears_top_field_first_and_preserves_the_coding_flags(self):
        source, *_rest = self.miniature()
        rewritten = video._rewrite_field_picture_stream(source, 3, 576)
        codings = [rewritten[start + 4:end] for start, code, end in video._start_code_units(rewritten)
                   if code == 0xB5 and video._get_bits(rewritten[start + 4:start + 5], 0, 4) == 8]
        self.assertEqual(len(codings), 2)
        for structure, payload in enumerate(codings, start=1):
            self.assertEqual(video._get_bits(payload, 22, 2), structure)
            # top_field_first cleared, as 6.3.10 requires in a field picture.
            self.assertEqual(video._get_bits(payload, 24, 1), 0)
            # The three coding flags the rewrite must never touch.
            self.assertEqual(video._get_bits(payload, 27, 1), 1)
            self.assertEqual(video._get_bits(payload, 28, 1), 1)
            self.assertEqual(video._get_bits(payload, 29, 1), 1)

    def test_the_group_time_code_is_zeroed_in_the_rewrite(self):
        source, _seq, _ext, _display, group, *_rest = self.miniature()
        rewritten = video._rewrite_field_picture_stream(source, 3, 576)
        # The pre-rewrite 50 Hz count is an impossible value under the 25 Hz
        # sequence, and 6.3.8 gives time_code no part in decoding. What is
        # written is the 25-bit value 4096: a zero time_code whose Table
        # 6-11 marker_bit, header bit 12, stays set, because 5.3 forbids a
        # marker_bit 0. The pictures count 37 is cleared, and closed_gop and
        # broken_link stay as encoded.
        self.assertIn(b"\x00\x00\x01\xb8\x00\x08\x00\x40", rewritten)
        rewritten_group = next(rewritten[start + 4:end] for start, code, end
                               in video._start_code_units(rewritten) if code == 0xB8)
        self.assertEqual(video._get_bits(rewritten_group, 0, 25), 4096)
        self.assertEqual(video._get_bits(rewritten_group, 12, 1), 1)
        self.assertEqual(video._get_bits(rewritten_group, 25, 1), 1)
        self.assertEqual(video._get_bits(rewritten_group, 26, 1), 0)
        self.assertNotIn(group, rewritten)

    def test_temporal_reference_is_read_from_the_stream_not_assumed(self):
        source, _seq, _ext, _display, _group, picture_top, picture_bottom, _coding, _slice = self.miniature()
        rewritten = video._rewrite_field_picture_stream(source, 3, 576)
        # Both output picture headers carry the top field's reference 2,
        # which the rewrite read from the stream: the bottom field's input
        # carried 5 and the output never reproduces it.
        self.assertEqual(rewritten.count(picture_top), 2)
        self.assertNotIn(picture_bottom, rewritten)

    def rewrite_one(self, picture, coding):
        source, seq_header, seq_ext, _display, _group, _top, _bottom, _coding, slice_start = self.miniature()
        return video._rewrite_field_picture_stream(
            seq_header + seq_ext + b"\x00\x00\x01\x00" + picture
            + b"\x00\x00\x01\xb5" + coding + slice_start, 3, 576)

    def test_refuses_by_name(self):
        for payload, coding, sentence in [
                (bytes.fromhex("0017fff8"), bytes.fromhex("8ffff34180"), "not intra"),
                (bytes.fromhex("008ffff8"), bytes.fromhex("8ffff30180"), "frame_pred_frame_dct 0"),
                (bytes.fromhex("008ffff8"), bytes.fromhex("8ffff36180"), "concealment_motion_vectors 1"),
                (bytes.fromhex("008ffff8"), bytes.fromhex("8ffff10000"), "not coded as a frame")]:
            with self.subTest(sentence=sentence):
                with self.assertRaisesRegex(ValueError, sentence):
                    self.rewrite_one(payload, coding)

    def test_a_picture_without_a_coding_extension_is_refused(self):
        source, seq_header, seq_ext, _display, _group, picture_top, _bottom, _coding, slice_start = self.miniature()
        with self.assertRaisesRegex(ValueError, "no picture coding extension"):
            video._rewrite_field_picture_stream(seq_header + seq_ext + picture_top + slice_start, 3, 576)

    def test_the_header_probe_reads_the_rewritten_pair_back(self):
        source, *_rest = self.miniature()
        rewritten = video._rewrite_field_picture_stream(source, 3, 576)
        headers = video._probe_picture_headers(rewritten)
        self.assertEqual(headers, {"pictures": 2, "progressiveSequence": 0,
                                   "pictureStructures": [1, 2], "topFieldFirst": [0, 0],
                                   "progressiveFrame": [0, 0]})

    def test_the_header_probe_reads_a_frame_picture_by_its_own_bits(self):
        seq_ext = b"\x00\x00\x01\xb5" + bytes.fromhex("14820000040000")
        picture = b"\x00\x00\x01\x00" + bytes.fromhex("008ffff8")
        coding = b"\x00\x00\x01\xb5" + bytes.fromhex("8ffff3db80")
        headers = video._probe_picture_headers(seq_ext + picture + coding)
        self.assertEqual(headers, {"pictures": 1, "progressiveSequence": 0,
                                   "pictureStructures": [3], "topFieldFirst": [1],
                                   "progressiveFrame": [1]})

    def test_the_header_probe_refuses_a_picture_without_a_coding_extension(self):
        picture = b"\x00\x00\x01\x00" + bytes.fromhex("008ffff8")
        with self.assertRaisesRegex(ValueError, "no picture coding extension"):
            video._probe_picture_headers(picture)

    def test_field_planes_split_even_and_odd_rows(self):
        frame = video.raw_frame(1, 64, 64)
        top, bottom = video._field_planes(frame, 64, 64)
        self.assertEqual(len(top), 64 * 32 * 3 // 2)
        self.assertEqual(len(bottom), 64 * 32 * 3 // 2)
        luma = frame[:64 * 64]
        self.assertEqual(top[:64 * 32], b"".join(luma[y * 64:(y + 1) * 64] for y in range(0, 64, 2)))
        self.assertEqual(bottom[:64 * 32], b"".join(luma[y * 64:(y + 1) * 64] for y in range(1, 64, 2)))


class InterlaceSourceTests(unittest.TestCase):
    """The field-distinct source that makes a parity defect visible.

    The two interlaced scans band every row outside the marker block: even
    rows carry one studio level and odd rows another. Every other case's
    frames are byte for byte what they always were.
    """

    def test_frames_without_a_scan_are_unchanged(self):
        plain = video.raw_frame(7, 720, 576)
        self.assertEqual(plain, video.raw_frame(7, 720, 576, 8))
        self.assertEqual(plain, video.raw_frame(7, 720, 576, 8, None))
        # Luma rows below the marker block are still neutral, as ever.
        self.assertEqual(plain[64 * 720:720 * 576],
                         bytes([128]) * (720 * 576 - 64 * 720))
        # So is every chroma sample of every non-interlaced case.
        self.assertEqual(plain[720 * 576:], bytes([128]) * (720 * 576 // 2))

    def test_interlaced_scans_band_the_rows_outside_the_marker_block(self):
        plain = video.raw_frame(7, 720, 576)
        for scan in video.INTERLACE_SCANS:
            banded = video.raw_frame(7, 720, 576, 8, scan)
            with self.subTest(scan=scan):
                marker = b"".join(plain[y * 720:y * 720 + 64] for y in range(64))
                kept = b"".join(banded[y * 720:y * 720 + 64] for y in range(64))
                self.assertEqual(kept, marker)
                self.assertEqual(banded[64 * 720:65 * 720],
                                 bytes([video.INTERLACE_EVEN_LEVEL]) * 720)
                self.assertEqual(banded[65 * 720:66 * 720],
                                 bytes([video.INTERLACE_ODD_LEVEL]) * 720)

    def test_interlaced_scans_band_the_chroma_rows_outside_the_marker_block(self):
        # One 4:2:0 chroma row covers two luma rows, so the marker block
        # covers the first 32 chroma rows. Below it the top-field rows carry
        # the even level and the bottom-field rows the odd level, in cb and
        # cr alike, so a chroma field swap or line-doubling is visible.
        luma_size, chroma_size = 720 * 576, 720 * 576 // 4
        for scan in video.INTERLACE_SCANS:
            frame = video.raw_frame(7, 720, 576, 8, scan)
            with self.subTest(scan=scan):
                for name, offset in (("cb", luma_size), ("cr", luma_size + chroma_size)):
                    plane = frame[offset:offset + chroma_size]
                    self.assertEqual(plane[:32 * 360], bytes([128]) * 32 * 360, name)
                    self.assertEqual(plane[32 * 360:33 * 360],
                                     bytes([video.INTERLACE_EVEN_LEVEL]) * 360, name)
                    self.assertEqual(plane[33 * 360:34 * 360],
                                     bytes([video.INTERLACE_ODD_LEVEL]) * 360, name)
                    self.assertEqual(plane[34 * 360:35 * 360],
                                     bytes([video.INTERLACE_EVEN_LEVEL]) * 360, name)

    def test_ten_bit_scans_scale_the_band(self):
        frame = video.raw_frame(7, 128, 64, 10, "interlaced-field")
        words = video._ten_bit_words(frame[:128 * 64 * 2])
        # Columns 64 and beyond of the last two rows carry the band.
        self.assertEqual(words[62 * 128 + 70], video.INTERLACE_EVEN_LEVEL * 4)
        self.assertEqual(words[63 * 128 + 70], video.INTERLACE_ODD_LEVEL * 4)

    def test_an_unknown_scan_is_refused(self):
        with self.assertRaisesRegex(ValueError, "interlaced scan"):
            video.raw_frame(7, 720, 576, 8, "progressive")


class InterlaceReadbackTests(unittest.TestCase):
    """The header read-back refuses a bad header set, not only a bad clip.

    Each refusal is fed a mismatching header dict, so weakening a condition
    here goes red even while every published clip is still correct.
    """

    def case(self, scan):
        return next(case for case in video.VIDEO_CASES if case.get("scan") == scan)

    def frame_headers(self, **changes):
        headers = {"pictures": 4, "progressiveSequence": 0,
                   "pictureStructures": [3, 3, 3, 3],
                   "topFieldFirst": [1, 1, 1, 1], "progressiveFrame": [0, 0, 0, 0]}
        headers.update(changes)
        return headers

    def field_headers(self, **changes):
        headers = {"pictures": 4, "progressiveSequence": 0,
                   "pictureStructures": [1, 2, 1, 2],
                   "topFieldFirst": [0, 0, 0, 0], "progressiveFrame": [0, 0, 0, 0]}
        headers.update(changes)
        return headers

    def test_correct_header_sets_are_accepted(self):
        video._assert_interlace_headers(self.case("interlaced-frame"), self.frame_headers())
        video._assert_interlace_headers(self.case("interlaced-field"), self.field_headers())

    def test_a_frame_header_set_regression_is_refused_by_name(self):
        case = self.case("interlaced-frame")
        for headers, sentence in [
                (self.frame_headers(progressiveSequence=1), "progressive_sequence 1"),
                (self.frame_headers(pictureStructures=[3, 1, 3, 3]), "field picture"),
                (self.frame_headers(topFieldFirst=[1, 1, 0, 1]), "not top field first"),
                (self.frame_headers(progressiveFrame=[0, 0, 1, 0]), "not top field first")]:
            with self.subTest(sentence=sentence):
                with self.assertRaisesRegex(ValueError, sentence):
                    video._assert_interlace_headers(case, headers)

    def test_a_field_header_set_regression_is_refused_by_name(self):
        case = self.case("interlaced-field")
        for headers, sentence in [
                (self.field_headers(progressiveSequence=1), "progressive_sequence 1"),
                (self.field_headers(pictureStructures=[1, 1, 2, 2]), "alternate"),
                (self.field_headers(pictureStructures=[2, 1, 2, 1]), "alternate"),
                (self.field_headers(topFieldFirst=[0, 1, 0, 0]), "alternate")]:
            with self.subTest(sentence=sentence):
                with self.assertRaisesRegex(ValueError, sentence):
                    video._assert_interlace_headers(case, headers)

    def test_group_headers_with_marker_and_closed_gop_are_accepted(self):
        stream = (b"\x00\x00\x01\xb3" + bytes.fromhex("2d012016ffffffff")
                  + b"\x00\x00\x01\xb8" + bytes.fromhex("00080040")
                  + b"\x00\x00\x01\xb8" + bytes.fromhex("000812c0"))
        video._assert_group_headers(stream)

    def test_a_group_header_regression_is_refused_by_name(self):
        for payload, sentence in [
                (bytes.fromhex("00000000"), "marker_bit 0"),
                (bytes.fromhex("00080000"), "closed_gop 0"),
                (bytes.fromhex("00000040"), "marker_bit 0")]:
            with self.subTest(sentence=sentence):
                with self.assertRaisesRegex(ValueError, sentence):
                    video._assert_group_headers(b"\x00\x00\x01\xb8" + payload)


class FieldDctProbeTests(unittest.TestCase):
    """The slice parse that measures intra dct_type per 6.2.4 and 6.2.5.

    Slice payloads are hand-made from the tables: quantiser_scale_code 5
    bits, extra_bit_slice 0, macroblock_address_increment 1 (Table B.1),
    macroblock_type 1 or 01 (Table B.2), then the one-bit dct_type.
    """

    def picture(self, coding_type=1):
        # temporal_reference 0 in bits 0 to 9, picture_coding_type in 10 to
        # 12 with bit 10 the most significant, so the value sits in the
        # low three weights of the second byte.
        return b"\x00\x00\x01\x00" + bytes([0x00, coding_type << 3])

    def coding(self, structure=3, frame_pred_frame_dct=0):
        # Extension id 8 in bits 0 to 3, picture_structure in 22 to 23,
        # frame_pred_frame_dct at bit 25, the second bit of the fourth byte.
        return b"\x00\x00\x01\xb5" + bytes([0x80, 0x00, structure,
                                            0x40 if frame_pred_frame_dct else 0x00])

    def stream(self, *units):
        return b"".join(units)

    def test_first_macroblock_dct_type_is_parsed_by_its_own_bits(self):
        # increment 1, type 1, dct_type 1 (field), dct_type 0 (frame), and
        # type 01, which carries a quantiser_scale_code after dct_type.
        self.assertEqual(video._first_macroblock_dct_type(bytes.fromhex("0380")), 1)
        self.assertEqual(video._first_macroblock_dct_type(bytes.fromhex("0300")), 0)
        self.assertEqual(video._first_macroblock_dct_type(bytes.fromhex("02c0ff")), 1)

    def test_a_macroblock_the_probe_cannot_read_is_refused_by_name(self):
        for payload, sentence in [
                (bytes.fromhex("04ff"), "slice header"),
                (bytes.fromhex("00ff"), "increment other than 1"),
                (bytes.fromhex("0200ff"), "not intra")]:
            with self.subTest(sentence=sentence):
                with self.assertRaisesRegex(ValueError, sentence):
                    video._first_macroblock_dct_type(payload)

    def test_the_probe_counts_field_dct_in_i_frame_picture_slices_only(self):
        field_slice = b"\x00\x00\x01\x01" + bytes.fromhex("0380")
        frame_slice = b"\x00\x00\x01\x01" + bytes.fromhex("0300")
        counted = video._probe_field_dct(self.stream(
            self.picture(), self.coding(), field_slice, frame_slice,
            self.picture(coding_type=2), self.coding(), field_slice))
        self.assertEqual(counted, {"slices": 2, "fieldDct": 1})

    def test_field_pictures_and_frame_pred_frame_dct_are_never_counted(self):
        # A field picture has no dct_type at all, and neither does a frame
        # picture coded with frame_pred_frame_dct 1, so none of these streams
        # carries field-DCT evidence and every one refuses publication.
        field_slice = b"\x00\x00\x01\x01" + bytes.fromhex("0380")
        for coding in (self.coding(structure=1), self.coding(structure=2),
                       self.coding(frame_pred_frame_dct=1)):
            with self.subTest(structure=coding[6] & 3, fpfd=(coding[7] >> 6) & 1):
                with self.assertRaisesRegex(ValueError, "no measured field-DCT"):
                    video._probe_field_dct(self.stream(self.picture(), coding, field_slice))

    def test_a_zero_count_refuses_publication(self):
        frame_slice = b"\x00\x00\x01\x01" + bytes.fromhex("0300")
        with self.assertRaisesRegex(ValueError, "no measured field-DCT"):
            video._probe_field_dct(self.stream(self.picture(), self.coding(), frame_slice))
        with self.assertRaisesRegex(ValueError, "no measured field-DCT"):
            video._probe_field_dct(self.stream(self.picture(), self.coding()))


class CorpusEncoderCommandTests(unittest.TestCase):
    """F-242 corpus encoder argv. Exact lists, never a host encode."""

    def corpus_case(self, name):
        return next(case for case in video.VIDEO_CASES if case["name"] == name)

    def test_existing_mpeg2_commands_are_unchanged(self):
        for name, container in [("video_mpeg2_es.dcm", "mpeg2video"),
                                ("video_mpeg2_ts.dcm", "mpegts")]:
            with self.subTest(name=name):
                self.assertEqual(video.corpus_encoder_command(self.corpus_case(name), Path("clip.bin")), [
                    "ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-threads", "1",
                    "-fflags", "+bitexact", "-f", "rawvideo", "-pix_fmt", "yuv420p",
                    "-s", "720x576", "-r", "25", "-i", "pipe:0", "-an",
                    "-c:v", "mpeg2video", "-profile:v", "4", "-level:v", "8", "-q:v", "2",
                    "-g", "12", "-bf", "0", "-sc_threshold", "1000000000", "-threads", "1",
                    "-pix_fmt", "yuv420p", "-color_range", "tv", "-colorspace", "bt470bg",
                    "-color_primaries", "bt470bg", "-color_trc", "gamma28",
                    "-map_metadata", "-1", "-flags:v", "+cgop+bitexact", "-f", container, "clip.bin"])

    def test_interlaced_frame_picture_commands_field_dct_field_me_top_first(self):
        self.assertEqual(video.corpus_encoder_command(self.corpus_case("video_mpeg2_es_interlaced.dcm"), Path("clip.bin")), [
            "ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-threads", "1",
            "-fflags", "+bitexact", "-f", "rawvideo", "-pix_fmt", "yuv420p",
            "-s", "720x576", "-r", "25", "-i", "pipe:0", "-an",
            "-c:v", "mpeg2video", "-profile:v", "4", "-level:v", "8", "-q:v", "2",
            "-g", "12", "-bf", "0", "-sc_threshold", "1000000000", "-threads", "1", "-vf", "setfield=tff",
            "-pix_fmt", "yuv420p", "-color_range", "tv", "-colorspace", "bt470bg",
            "-color_primaries", "bt470bg", "-color_trc", "gamma28",
            "-map_metadata", "-1", "-flags:v", "+cgop+ilme+ildct+bitexact", "-f", "mpeg2video", "clip.bin"])

    def test_field_picture_case_encodes_half_height_fields_at_double_rate(self):
        # The rewrite that turns these pictures into field pictures is
        # _rewrite_field_picture_stream, run on this command's output.
        self.assertEqual(video.corpus_encoder_command(self.corpus_case("video_mpeg2_es_fields.dcm"), Path("clip.bin")), [
            "ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-threads", "1",
            "-fflags", "+bitexact", "-f", "rawvideo", "-pix_fmt", "yuv420p",
            "-s", "720x288", "-r", "50", "-i", "pipe:0", "-an",
            "-c:v", "mpeg2video", "-profile:v", "4", "-level:v", "8", "-q:v", "2",
            "-g", "1", "-bf", "0", "-sc_threshold", "1000000000", "-threads", "1",
            "-pix_fmt", "yuv420p", "-color_range", "tv", "-colorspace", "bt470bg",
            "-color_primaries", "bt470bg", "-color_trc", "gamma28",
            "-map_metadata", "-1", "-flags:v", "+cgop+bitexact", "-f", "mpeg2video", "clip.bin"])

    def test_program_stream_case_uses_the_vob_muxer(self):
        argv = video.corpus_encoder_command(self.corpus_case("video_mpeg2_ps.dcm"), Path("clip.bin"))
        self.assertEqual(argv[argv.index("-f", argv.index("-c:v") + 1):][:2], ["-f", "vob"])
        self.assertEqual(argv[argv.index("-flags:v") + 1], "+cgop+bitexact")
        self.assertNotIn("-vf", argv)

    def test_monochrome2_variant_encodes_the_identical_progressive_stream(self):
        progressive = video.corpus_encoder_command(self.corpus_case("video_mpeg2_es.dcm"), Path("clip.bin"))
        mono2 = video.corpus_encoder_command(self.corpus_case("video_mpeg2_es_mono2.dcm"), Path("clip.bin"))
        self.assertEqual(mono2, progressive)
        self.assertEqual(video.case_photometric(self.corpus_case("video_mpeg2_es_mono2.dcm")), "MONOCHROME2")
        self.assertEqual(video.case_photometric(self.corpus_case("video_mpeg2_es.dcm")), "YBR_PARTIAL_420")
        with self.assertRaises(ValueError):
            video.case_photometric({"codec": "mpeg2", "photometric": "YBR_FULL"})


class EncoderCleanupTests(unittest.TestCase):
    def test_a_broken_input_close_still_reaps_its_owned_host_encoder(self):
        from types import SimpleNamespace

        class BrokenInput(BytesIO):
            def write(self, _data):
                raise BrokenPipeError("labelled encoder input failure")

            def close(self):
                super().close()
                raise BrokenPipeError("labelled encoder close failure")

        class OwnedEncoder:
            def __init__(self):
                self.stdin = BrokenInput()
                self.running = True
                self.killed = 0
                self.waited = 0

            def poll(self):
                return None if self.running else 1

            def kill(self):
                self.killed += 1
                self.running = False

            def wait(self):
                self.waited += 1
                self.running = False
                return 1

        process = OwnedEncoder()
        with tempfile.TemporaryDirectory() as directory:
            with mock.patch.object(video.subprocess, "run", return_value=SimpleNamespace(stdout="labelled ffmpeg version\n")):
                with mock.patch.object(video.subprocess, "Popen", return_value=process):
                    with self.assertRaises(BrokenPipeError):
                        video.generate(Path(directory), "hd")
            self.assertFalse((Path(directory) / "video_hd.mp4").exists())
        self.assertEqual(process.killed, 1)
        self.assertEqual(process.waited, 1)
        self.assertTrue(process.stdin.closed)


class ActualProbeTests(unittest.TestCase):
    def test_actual_profile_rate_and_rap_must_match_the_defined_workload(self):
        import json
        from types import SimpleNamespace
        definition = video.WORKLOADS["hd"]
        stream = dict(codec_name="h264", profile="High", level=41, width=1920,
                      height=1080, pix_fmt="yuv420p", r_frame_rate="30/1")
        frames = [{"key_frame": int(n % 30 == 0)} for n in range(300)]
        with mock.patch.object(video.subprocess, "run", return_value=SimpleNamespace(stdout=json.dumps(dict(streams=[stream], frames=frames)))):
            result = video.probe_clip(Path("labelled.mp4"), definition)
        self.assertEqual(result["random_access"], list(range(0, 300, 30)))
        for field, wrong in [("profile", "Main"), ("level", 40), ("r_frame_rate", "25/1"), ("height", 1088)]:
            with mock.patch.object(video.subprocess, "run", return_value=SimpleNamespace(stdout=json.dumps(dict(streams=[{**stream, field: wrong}], frames=frames)))):
                with self.assertRaisesRegex(ValueError, "actual fixture"):
                    video.probe_clip(Path("labelled.mp4"), definition)
        frames[15]["key_frame"] = 1
        with mock.patch.object(video.subprocess, "run", return_value=SimpleNamespace(stdout=json.dumps(dict(streams=[stream], frames=frames)))):
            with self.assertRaisesRegex(ValueError, "random access positions"):
                video.probe_clip(Path("labelled.mp4"), definition)


class CorpusProbeTests(unittest.TestCase):
    """probe_corpus_clip's acceptance, with the host ffprobe injected."""

    def payload(self, case, frames):
        import json
        stream = {"codec_name": "mpeg2video", "profile": "Main", "level": 8,
                  "width": case["width"], "height": case["height"], "pix_fmt": "yuv420p",
                  "r_frame_rate": f"{case['rate']}/1"}
        return json.dumps({"streams": [stream], "format": {"format_name": "mpegvideo"},
                           "frames": [{"key_frame": 1} for _ in range(frames)]})

    def field_case(self):
        return next(case for case in video.VIDEO_CASES if case.get("scan") == "interlaced-field")

    def test_mpeg2_benchmark_probe_requires_b_pictures_progressive_and_each_group(self):
        import json
        from types import SimpleNamespace

        case = video.MPEG2_BENCH_WORKLOADS["sd"]
        observed = json.loads(self.payload(case, case["frames"]))
        observed["format"]["format_name"] = "mpegts"
        for index, frame in enumerate(observed["frames"]):
            frame["key_frame"] = int(index % 30 == 0)
            frame["pict_type"] = "I" if frame["key_frame"] else "B"
            frame["interlaced_frame"] = 0
        # H.262 6.2.2.6 and Table 6-11. Header marker bit 12 and closed bit 25.
        group = bytes.fromhex("000001b800080040")
        cases = (
            ({**observed, "frames": [{**frame, "pict_type": "P"} for frame in observed["frames"]]}, group * 10, "reordered B"),
            ({**observed, "frames": [{**observed["frames"][0], "interlaced_frame": 1}, *observed["frames"][1:]]}, group * 10, "progressive pictures"),
            (observed, group * 9, "group headers differ"),
        )
        for input_, elementary, message in cases:
            responses = [SimpleNamespace(stdout=json.dumps(input_)), SimpleNamespace(stdout=elementary)]
            with mock.patch.object(video.subprocess, "run", side_effect=responses):
                with self.assertRaisesRegex(ValueError, message):
                    video.probe_corpus_clip(Path("labelled.ts"), case)
        responses = [SimpleNamespace(stdout=json.dumps(observed)), SimpleNamespace(stdout=group * 10)]
        with mock.patch.object(video.subprocess, "run", side_effect=responses):
            self.assertEqual(video.probe_corpus_clip(Path("labelled.ts"), case)["closed_gop_count"], 10)

    def test_field_picture_case_accepts_all_intra_frames_and_bare_name_argv(self):
        from types import SimpleNamespace
        case = self.field_case()
        with mock.patch.object(video.subprocess, "run", return_value=SimpleNamespace(stdout=self.payload(case, case["frames"]))):
            result = video.probe_corpus_clip(Path("clip.bin"), case)
        self.assertEqual(result["random_access"], list(range(case["frames"])))
        # The recorded argv carries the clip by its bare name, so two runs
        # into two directories record identical gold.
        self.assertEqual(result["probe_argv"][-1], "clip.bin")

    def test_field_picture_case_refuses_a_missing_key_frame(self):
        import json
        from types import SimpleNamespace
        case = self.field_case()
        observed = json.loads(self.payload(case, case["frames"]))
        observed["frames"][7]["key_frame"] = 0
        with mock.patch.object(video.subprocess, "run", return_value=SimpleNamespace(stdout=json.dumps(observed))):
            with self.assertRaisesRegex(ValueError, "random access positions"):
                video.probe_corpus_clip(Path("clip.bin"), case)

    def test_an_all_intra_declaration_requires_every_frame_to_be_a_rap(self):
        import json
        from types import SimpleNamespace
        case = dict(self.field_case(), gop=2)
        observed = json.loads(self.payload(case, case["frames"]))
        # The key frames sit exactly on the declared gop, so the random
        # access check alone would pass and the declaration is what refuses.
        for n, frame in enumerate(observed["frames"]):
            frame["key_frame"] = int(n % case["gop"] == 0)
        with mock.patch.object(video.subprocess, "run", return_value=SimpleNamespace(stdout=json.dumps(observed))):
            with self.assertRaisesRegex(ValueError, "all-intra"):
                video.probe_corpus_clip(Path("clip.bin"), case)

    def ps_case(self):
        return next(case for case in video.VIDEO_CASES if case["container"] == "mpegps")

    def test_a_program_stream_must_carry_mpeg2_pack_marker_bits(self):
        # ffprobe accepts the mpegps and mpeg demuxer names for MPEG-1
        # system layer too, so the probe reads the first pack header: an
        # MPEG-2 pack begins 01 after its start code, an MPEG-1 pack 0010.
        import json
        from types import SimpleNamespace
        case = self.ps_case()
        observed = json.loads(self.payload(case, case["frames"]))
        observed["format"]["format_name"] = "mpeg"
        for n, frame in enumerate(observed["frames"]):
            frame["key_frame"] = int(n % case["gop"] == 0)
        with tempfile.TemporaryDirectory() as directory:
            good = Path(directory) / "good.vob"
            good.write_bytes(b"\x00\x00\x01\xba\x44" + bytes(64))
            mpeg1 = Path(directory) / "mpeg1.vob"
            mpeg1.write_bytes(b"\x00\x00\x01\xba\x24" + bytes(64))
            absent = Path(directory) / "absent.vob"
            absent.write_bytes(bytes(67))
            for clip, sentence in ((good, None), (mpeg1, "no MPEG-2 pack header"),
                                   (absent, "no MPEG-2 pack header")):
                with mock.patch.object(video.subprocess, "run", return_value=SimpleNamespace(stdout=json.dumps(observed))):
                    if sentence is None:
                        video.probe_corpus_clip(clip, case)
                    else:
                        with self.assertRaisesRegex(ValueError, sentence):
                            video.probe_corpus_clip(clip, case)


class DecodedGoldTests(unittest.TestCase):
    class LabelledProcess:
        """Owned host process substitute, not a decoded or measured result."""
        def __init__(self, payload, status=0):
            self.stdout = BytesIO(payload)
            self.status = status
            self.running = True
            self.killed = 0

        def wait(self):
            self.running = False
            return self.status

        def poll(self):
            return None if self.running else self.status

        def kill(self):
            self.killed += 1
            self.running = False

    def test_all_actual_decoded_pixels_are_checked_before_gold(self):
        import hashlib
        frame0, frame1 = (video.raw_frame(n, 64, 64) for n in (0, 1))
        process = self.LabelledProcess(frame0 + frame1)
        with mock.patch.object(video.subprocess, "Popen", return_value=process):
            rows = video.decoded_gold(Path("labelled.mp4"), 64, 64, 2)
        self.assertEqual([row["identity"] for row in rows], [0, 1])
        self.assertEqual(rows[1]["y"], hashlib.sha256(frame1[:4096]).hexdigest())
        self.assertTrue(process.stdout.closed)
        self.assertEqual(process.killed, 0)

    def test_decoded_gold_checks_the_field_band_when_a_scan_is_given(self):
        good = video.raw_frame(0, 720, 576, 8, "interlaced-field")
        process = self.LabelledProcess(good)
        with mock.patch.object(video.subprocess, "Popen", return_value=process):
            rows = video.decoded_gold(Path("clip.bin"), 720, 576, 1, 8, "interlaced-field")
        self.assertEqual(rows[0]["identity"], 0)

    def test_a_swapped_field_parity_refuses_the_gold(self):
        # The marker rows stay in place, so the pixel identity passes and
        # the band check is what refuses the frame.
        good = video.raw_frame(0, 720, 576, 8, "interlaced-field")
        luma = good[:720 * 576]
        rows = [luma[y * 720:(y + 1) * 720] for y in range(576)]
        swapped = bytearray(luma)
        for y in range(64, 576):
            swapped[y * 720:(y + 1) * 720] = rows[y + 1] if y % 2 == 0 else rows[y - 1]
        process = self.LabelledProcess(bytes(swapped) + good[720 * 576:])
        with mock.patch.object(video.subprocess, "Popen", return_value=process):
            with self.assertRaisesRegex(ValueError, "field parity"):
                video.decoded_gold(Path("clip.bin"), 720, 576, 1, 8, "interlaced-field")

    def test_a_line_doubled_single_field_refuses_the_gold(self):
        good = video.raw_frame(0, 720, 576, 8, "interlaced-field")
        luma = good[:720 * 576]
        doubled = bytearray(luma)
        for y in range(65, 576):
            doubled[y * 720:(y + 1) * 720] = luma[64 * 720:65 * 720]
        process = self.LabelledProcess(bytes(doubled) + good[720 * 576:])
        with mock.patch.object(video.subprocess, "Popen", return_value=process):
            with self.assertRaisesRegex(ValueError, "field parity"):
                video.decoded_gold(Path("clip.bin"), 720, 576, 1, 8, "interlaced-field")

    def test_a_swapped_chroma_field_parity_refuses_the_gold(self):
        # The luma plane stays intact, so the pixel identity and the luma
        # band pass and the chroma band is what refuses the frame.
        good = video.raw_frame(0, 720, 576, 8, "interlaced-field")
        luma_size, chroma_size = 720 * 576, 720 * 576 // 4
        cb = good[luma_size:luma_size + chroma_size]
        rows = [cb[y * 360:(y + 1) * 360] for y in range(576 // 2)]
        swapped = bytearray(cb)
        for y in range(32, 576 // 2):
            swapped[y * 360:(y + 1) * 360] = rows[y + 1] if y % 2 == 0 else rows[y - 1]
        payload = good[:luma_size] + bytes(swapped) + good[luma_size + chroma_size:]
        process = self.LabelledProcess(payload)
        with mock.patch.object(video.subprocess, "Popen", return_value=process):
            with self.assertRaisesRegex(ValueError, "field parity"):
                video.decoded_gold(Path("clip.bin"), 720, 576, 1, 8, "interlaced-field")

    def test_a_line_doubled_chroma_field_refuses_the_gold(self):
        good = video.raw_frame(0, 720, 576, 8, "interlaced-field")
        luma_size, chroma_size = 720 * 576, 720 * 576 // 4
        cb = good[luma_size:luma_size + chroma_size]
        doubled = bytearray(cb)
        for y in range(33, 576 // 2):
            doubled[y * 360:(y + 1) * 360] = cb[32 * 360:33 * 360]
        payload = good[:luma_size] + bytes(doubled) + good[luma_size + chroma_size:]
        process = self.LabelledProcess(payload)
        with mock.patch.object(video.subprocess, "Popen", return_value=process):
            with self.assertRaisesRegex(ValueError, "field parity"):
                video.decoded_gold(Path("clip.bin"), 720, 576, 1, 8, "interlaced-field")

    def test_wrong_identity_short_picture_extra_picture_and_host_failure_refuse(self):
        frame0, frame1 = (video.raw_frame(n, 64, 64) for n in (0, 1))
        cases = [(frame0 + frame0, 0, "pixel identity", 1),
                 (frame0 + frame1[:-1], 0, "short picture", 1),
                 (frame0 + frame1 + b"x", 0, "extra pictures", 1),
                 (frame0 + frame1, 1, "decoder failed", 0)]
        for payload, status, sentence, killed in cases:
            with self.subTest(sentence=sentence):
                process = self.LabelledProcess(payload, status)
                with mock.patch.object(video.subprocess, "Popen", return_value=process):
                    with self.assertRaisesRegex(ValueError, sentence):
                        video.decoded_gold(Path("labelled.mp4"), 64, 64, 2)
                self.assertTrue(process.stdout.closed)
                self.assertFalse(process.running)
                self.assertEqual(process.killed, killed)


class BenchmarkWriterCompositionTests(unittest.TestCase):
    """Actual writer AST with labelled fake encoder and wrapper, never encoding."""

    def writer(self):
        import ast
        import hashlib
        import json
        from types import SimpleNamespace

        source = SOURCE.with_name("corpus_synth.py")
        parsed = ast.parse(source.read_text())
        function = next(node for node in parsed.body
                        if isinstance(node, ast.FunctionDef) and node.name == "write_benchmark_video")
        calls = []

        def fake_generate(root, workload):
            calls.append(workload)
            root.mkdir(parents=True, exist_ok=True)
            (root / f"video_{workload}.mp4").write_bytes(f"labelled stream {workload}".encode())
            gold = {"workload": workload, "generator_sha256": "a" * 64,
                    "identity_generator_sha256": "b" * 64,
                    "observed": {"labelled": True}, "decoded_frames": [{"identity": 299}]}
            (root / f"video_{workload}_gold.json").write_text(json.dumps(gold))
            return gold

        def fake_wrap(target, stream, _definition):
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(b"labelled wrapped bytes " + stream)

        namespace = {"Path": Path, "json": json, "hashlib": hashlib,
                     "digest": lambda path: hashlib.sha256(path.read_bytes()).hexdigest(),
                     "video_synth": SimpleNamespace(generate=fake_generate, WORKLOADS={"hd": {}, "sd": {}}),
                     "write_video_instance": fake_wrap}
        exec(compile(ast.Module(body=[function], type_ignores=[]), str(source), "exec"), namespace)
        return namespace, calls

    def test_both_workloads_share_only_the_declared_pool_and_bind_wrapped_digests(self):
        import hashlib
        import json

        namespace, calls = self.writer()
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            digests = []
            for workload in ("hd", "sd"):
                target = namespace["write_benchmark_video"](root, workload)
                self.assertEqual(target, root / "dicom" / f"video_{workload}.dcm")
                gold = json.loads((root / "stream" / f"video_{workload}_gold.json").read_text())
                expected = hashlib.sha256(target.read_bytes()).hexdigest()
                self.assertEqual(gold.get("dicom_sha256"), expected)
                self.assertEqual(gold["generator_sha256"], "a" * 64)
                self.assertEqual(gold["identity_generator_sha256"], "b" * 64)
                self.assertEqual(gold["observed"], {"labelled": True})
                self.assertEqual(gold["decoded_frames"], [{"identity": 299}])
                digests.append(expected)
            self.assertEqual(calls, ["hd", "sd"])
            self.assertNotEqual(*digests)

    def test_hd_then_sd_can_be_produced_under_one_output_root(self):
        namespace, calls = self.writer()
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            namespace["write_benchmark_video"](root, "hd")
            namespace["write_benchmark_video"](root, "sd")
            self.assertEqual(calls, ["hd", "sd"])
            self.assertEqual({path.name for path in (root / "dicom").iterdir()},
                             {"video_hd.dcm", "video_sd.dcm"})

    def test_unrelated_input_is_refused_before_generator_acquisition(self):
        namespace, calls = self.writer()
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "dicom").mkdir()
            (root / "dicom" / "unrelated.txt").write_text("labelled unrelated input")
            with self.assertRaises(ValueError):
                namespace["write_benchmark_video"](root, "hd")
            self.assertEqual(calls, [])
            self.assertFalse((root / "stream").exists())

    def test_mpeg2_cannot_mix_a_different_dicom_pool(self):
        import ast

        source = SOURCE.with_name("corpus_synth.py")
        function = next(node for node in ast.parse(source.read_text()).body
                        if isinstance(node, ast.FunctionDef) and node.name == "write_benchmark_mpeg2")
        generate = mock.Mock(side_effect=AssertionError("encoder must not start"))
        namespace = {"Path": Path, "video_synth": video, "generate_corpus_clip": generate,
                     "__file__": str(source)}
        exec(compile(ast.Module(body=[function], type_ignores=[]), str(source), "exec"), namespace)
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "dicom").mkdir()
            (root / "dicom" / "video_sd.dcm").write_bytes(b"labelled unrelated H.264 input")
            with self.assertRaisesRegex(ValueError, "input directory is not isolated"):
                namespace["write_benchmark_mpeg2"](root, "sd")
            generate.assert_not_called()

    def test_wrapper_failure_does_not_publish_a_wrapped_digest(self):
        import json

        namespace, _calls = self.writer()
        def refusing_wrapper(*_args):
            raise ValueError("labelled wrapper failure")
        namespace["write_video_instance"] = refusing_wrapper
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            with self.assertRaisesRegex(ValueError, "labelled wrapper failure"):
                namespace["write_benchmark_video"](root, "hd")
            gold = json.loads((root / "stream" / "video_hd_gold.json").read_text())
            self.assertNotIn("dicom_sha256", gold)


if __name__ == "__main__":
    unittest.main()
