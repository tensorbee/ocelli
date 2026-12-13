"""Tests for scripts/target_part10_check.py, F-299 AC16's read-only check.

Each expectation derives from the rule the check observes, not from the
script: PS3.10 7.1 puts `DICM` after a 128-byte preamble, PS3.3 C.7.6.3
names Float Pixel Data (7FE0,0008) and Double Float Pixel Data (7FE0,0009),
and the URL shapes are the target frontend's, quoted in the script's table.
The script must print nothing taken from the file or the URL.

Needs pydicom, which `.venv` carries, to build the synthetic bodies.
"""

from __future__ import annotations

import contextlib
import io
import logging
import os
import subprocess
import sys
import threading
import unittest
import warnings
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import pydicom  # noqa: E402
from pydicom.dataset import Dataset, FileMetaDataset  # noqa: E402
from pydicom.uid import ExplicitVRLittleEndian  # noqa: E402

import target_part10_check as check  # noqa: E402

# Distinctive identifiers, so a leak into the output is detectable.
ACC, SERIES, SOP = "ACC 7731", "1.2.826.0.1.99.5", "1.2.826.0.1.99.6"
SOURCE, CID, ITEM, SUBJECT, INDEX = "3", "cand-4411", "9", "s12", "2"
COOKIE = "session=k3y-5ecret"

EXPECTED_PATHS = [
    "/files/ACC%207731/1.2.826.0.1.99.5/1.2.826.0.1.99.6.dcm?view=orig",
    "/files/ACC%207731/1.2.826.0.1.99.5/1.2.826.0.1.99.6.dcm?view=pseudo",
    "/files/ACC%207731/1.2.826.0.1.99.5/1.2.826.0.1.99.6.dcm?view=anon",
    "/api/refine/sources/3/series/1.2.826.0.1.99.5/instances/1.2.826.0.1.99.6.dcm",
    "/api/assurance/candidates/cand-4411/items/9/files/2?side=before",
    "/api/assurance/candidates/cand-4411/items/9/files/2?side=after",
    "/api/assurance/candidates/cand-4411/series/s12/files/2",
]
LABELS = ["files view=orig", "files view=pseudo", "files view=anon",
          "refine instance", "assurance item side=before",
          "assurance item side=after", "assurance series"]


def part10(pixel_tag: str = "PixelData") -> bytes:
    """A 2 by 1 MONOCHROME2 instance written as a PS3.10 file."""
    meta = FileMetaDataset()
    meta.MediaStorageSOPClassUID = "1.2.840.10008.5.1.4.1.1.7"
    meta.MediaStorageSOPInstanceUID = SOP
    meta.TransferSyntaxUID = ExplicitVRLittleEndian
    ds = Dataset()
    ds.file_meta = meta
    ds.SOPClassUID = meta.MediaStorageSOPClassUID
    ds.SOPInstanceUID = SOP
    ds.StudyInstanceUID = "2.25.1"
    ds.SeriesInstanceUID = SERIES
    ds.Rows, ds.Columns = 1, 2
    ds.SamplesPerPixel = 1
    ds.PhotometricInterpretation = "MONOCHROME2"
    if pixel_tag == "PixelData":
        ds.BitsAllocated, ds.BitsStored, ds.HighBit = 16, 16, 15
        ds.PixelRepresentation = 0
        ds.PixelData = b"\x01\x00\x02\x00"
    elif pixel_tag == "FloatPixelData":
        ds.BitsAllocated = 32
        ds.FloatPixelData = b"\x00\x00\x80\x3f\x00\x00\x00\x40"
    else:
        ds.BitsAllocated = 64
        ds.DoubleFloatPixelData = b"\x00" * 16
    out = io.BytesIO()
    ds.save_as(out, enforce_file_format=True)
    return out.getvalue()


GOOD = part10()
SCRIPT = Path(__file__).resolve().parent.parent / "target_part10_check.py"


def part10_without_pixels() -> bytes:
    """GOOD's data set with no pixel element at all."""
    ds = pydicom.dcmread(io.BytesIO(GOOD))
    del ds.PixelData
    out = io.BytesIO()
    ds.save_as(out, enforce_file_format=True)
    return out.getvalue()


def part10_with_two_pixel_elements() -> bytes:
    """GOOD's data set carrying Pixel Data and Float Pixel Data both."""
    ds = pydicom.dcmread(io.BytesIO(GOOD))
    ds.FloatPixelData = b"\x00\x00\x80\x3f\x00\x00\x00\x40"
    out = io.BytesIO()
    ds.save_as(out, enforce_file_format=True)
    return out.getvalue()


def bad_syntax_body() -> bytes:
    """GOOD with a Transfer Syntax UID value that is not a UID, same length."""
    uid = ExplicitVRLittleEndian.encode() + b"\x00"
    assert GOOD.count(uid) == 1
    return GOOD.replace(uid, b"SMITH^JOHN-TS7731XXX")


def script(argv: list[bytes], env: dict[str, str] | None = None
           ) -> tuple[int, bytes, bytes]:
    """Run the script as the operator would, capturing both real streams."""
    full = {k: v for k, v in os.environ.items() if k != check.COOKIE_ENV}
    full[check.COOKIE_ENV] = COOKIE
    full.update(env or {})
    done = subprocess.run([sys.executable, str(SCRIPT), *argv], env=full,
                          capture_output=True, timeout=60, check=False)
    return done.returncode, done.stdout, done.stderr


class Server:
    """A local HTTP server answering a table of path to (status, body)."""

    def __init__(self, table: dict[str, tuple[int, bytes, dict[str, str]]]):
        self.table = table
        self.seen: list[tuple[str, str, str | None]] = []
        owner = self

        class Handler(BaseHTTPRequestHandler):
            def _answer(self) -> None:
                owner.seen.append((self.command, self.path,
                                   self.headers.get("Cookie")))
                status, body, headers = owner.table.get(
                    self.path, (404, b"", {}))
                self.send_response(status)
                for name, value in headers.items():
                    self.send_header(name, value)
                self.send_header("Content-Length", str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            do_GET = _answer
            do_POST = _answer
            do_HEAD = _answer

            def log_message(self, *args) -> None:
                pass

        self.httpd = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        self.base = f"http://127.0.0.1:{self.httpd.server_address[1]}"
        self.thread = threading.Thread(target=self.httpd.serve_forever,
                                       daemon=True)

    def __enter__(self) -> "Server":
        self.thread.start()
        return self

    def __exit__(self, *exc) -> None:
        self.httpd.shutdown()
        self.httpd.server_close()


def every_route(body: bytes) -> dict[str, tuple[int, bytes, dict[str, str]]]:
    return {path: (200, body, {}) for path in EXPECTED_PATHS}


def run(base: str, cookie: str | None = COOKIE, routes: bool = True
        ) -> tuple[int, list[str]]:
    argv = ["--base", base]
    if routes:
        argv += ["--study", ACC, SERIES, SOP, "--refine", SOURCE, SERIES, SOP,
                 "--assurance-item", CID, ITEM, INDEX,
                 "--assurance-series", CID, SUBJECT, INDEX]
    env = {k: v for k, v in os.environ.items() if k != check.COOKIE_ENV}
    if cookie is not None:
        env[check.COOKIE_ENV] = cookie
    out = io.StringIO()
    with mock.patch.dict(os.environ, env, clear=True), \
            contextlib.redirect_stdout(out):
        code = check.main(argv)
    return code, out.getvalue().splitlines()


class TargetPart10Check(unittest.TestCase):
    def test_well_formed_files_on_every_route_pass(self) -> None:
        with Server(every_route(GOOD)) as server:
            code, lines = run(server.base)
        self.assertEqual(code, 0)
        self.assertEqual(lines[:-1], [
            f"{label}: dicm_at_128=true no_float_pixel_data=true"
            for label in LABELS])

    def test_builds_the_target_frontend_urls_with_get_and_the_cookie(self) -> None:
        with Server(every_route(GOOD)) as server:
            run(server.base)
        self.assertEqual([path for _, path, _ in server.seen], EXPECTED_PATHS)
        self.assertEqual({method for method, _, _ in server.seen}, {"GET"})
        self.assertEqual({cookie for _, _, cookie in server.seen}, {COOKIE})

    def test_prints_no_identifier_and_no_cookie(self) -> None:
        with Server(every_route(GOOD)) as server:
            _, lines = run(server.base)
        text = "\n".join(lines)
        for secret in (ACC, "7731", SERIES, SOP, CID, SUBJECT, "k3y-5ecret",
                       "127.0.0.1"):
            self.assertNotIn(secret, text)

    def test_every_assurance_segment_is_encoded_and_none_reaches_output(self) -> None:
        # Review pass 2, D1. A space in the item, subject or index made an
        # invalid URL, and the uncaught InvalidURL traceback printed it.
        args = ["--assurance-item", "cand 1", "item 5", "idx 3",
                "--assurance-series", "cand 1", "Subject 7731", "idx 3"]
        with Server(every_route(GOOD)) as server:
            env = {check.COOKIE_ENV: COOKIE}
            out, err = io.StringIO(), io.StringIO()
            with mock.patch.dict(os.environ, env, clear=True), \
                    contextlib.redirect_stdout(out), \
                    contextlib.redirect_stderr(err):
                check.main(["--base", server.base, *args])
        self.assertEqual(sorted(path for _, path, _ in server.seen), [
            "/api/assurance/candidates/cand%201/items/item%205/files/idx%203?side=after",
            "/api/assurance/candidates/cand%201/items/item%205/files/idx%203?side=before",
            "/api/assurance/candidates/cand%201/series/Subject%207731/files/idx%203",
        ])
        text = out.getvalue() + err.getvalue()
        for secret in ("cand", "item 5", "Subject", "7731", "idx"):
            self.assertNotIn(secret, text)

    def test_a_base_without_a_scheme_is_not_observed_and_prints_nothing(self) -> None:
        # Review pass 3, D1. Request() raised ValueError outside the try for
        # a scheme-less base, and the traceback printed the whole path. Pass 4
        # found http.client.InvalidURL, which is not a ValueError, the same way.
        for base in ("localhost", "http//127.0.0.1:8000", "",
                     "http://127.0.0.1:1/a b", "http://127.0.0.1:1:x",
                     "http://bad host", "http://127.0.0.1:1/a\nb"):
            out, err = io.StringIO(), io.StringIO()
            argv = ["--base", base, "--study", ACC, SERIES, SOP]
            with mock.patch.dict(os.environ, {check.COOKIE_ENV: COOKIE}, clear=True), \
                    contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
                code = check.main(argv)
            self.assertEqual(code, 1)
            text = out.getvalue() + err.getvalue()
            for secret in ("7731", SERIES, SOP, "k3y-5ecret"):
                self.assertNotIn(secret, text)

    def test_a_body_without_the_preamble_is_not_part10(self) -> None:
        # PS3.10 7.1: the same data set with its 128-byte preamble removed
        # carries DICM at offset 0, not 128.
        bare = GOOD[128:]
        table = every_route(GOOD)
        table[EXPECTED_PATHS[0]] = (200, bare, {})
        with Server(table) as server:
            code, lines = run(server.base)
        self.assertEqual(code, 1)
        self.assertEqual(lines[0], "files view=orig: dicm_at_128=false "
                                   "no_float_pixel_data=unknown")
        self.assertEqual(lines[-1], "AC16 not satisfied, the row stays open")

    def test_float_and_double_float_pixel_data_are_reported(self) -> None:
        table = every_route(GOOD)
        table[EXPECTED_PATHS[3]] = (200, part10("FloatPixelData"), {})
        table[EXPECTED_PATHS[6]] = (200, part10("DoubleFloatPixelData"), {})
        with Server(table) as server:
            code, lines = run(server.base)
        self.assertEqual(code, 1)
        self.assertEqual(lines[3], "refine instance: dicm_at_128=true "
                                   "no_float_pixel_data=false")
        self.assertEqual(lines[6], "assurance series: dicm_at_128=true "
                                   "no_float_pixel_data=false")
        self.assertEqual(lines[0], "files view=orig: dicm_at_128=true "
                                   "no_float_pixel_data=true")

    def test_a_refused_route_is_not_observed(self) -> None:
        table = every_route(GOOD)
        table[EXPECTED_PATHS[4]] = (401, b"", {})
        with Server(table) as server:
            code, lines = run(server.base)
        self.assertEqual(code, 1)
        self.assertEqual(lines[4], "assurance item side=before: "
                                   "not observed (http 401)")

    def test_a_redirect_is_not_followed(self) -> None:
        with Server(every_route(GOOD)) as elsewhere:
            table = every_route(GOOD)
            table[EXPECTED_PATHS[0]] = (
                302, b"", {"Location": elsewhere.base + EXPECTED_PATHS[0]})
            with Server(table) as server:
                code, lines = run(server.base)
        self.assertEqual(code, 1)
        self.assertEqual(lines[0], "files view=orig: not observed (http 302)")
        self.assertEqual(elsewhere.seen, [])

    def test_a_route_without_identifiers_keeps_the_row_open(self) -> None:
        with Server(every_route(GOOD)) as server:
            code, lines = run(server.base, routes=False)
        self.assertEqual(code, 1)
        self.assertEqual(server.seen, [])
        self.assertEqual(lines[:-1], [
            f"{label}: not observed (no identifiers given)"
            for label in LABELS])

    def test_an_unreachable_target_is_not_observed(self) -> None:
        with Server({}) as server:
            base = server.base
        code, lines = run(base)
        self.assertEqual(code, 1)
        self.assertEqual(lines[0], "files view=orig: not observed (unreachable)")

    def test_no_request_goes_through_a_configured_proxy(self) -> None:
        # Review pass 5, D1. The URL and the cookie must reach only the base
        # host, whatever proxy the environment names.
        with Server({}) as proxy, Server(every_route(GOOD)) as server:
            env = {k: v for k, v in os.environ.items()
                   if k.lower() != "no_proxy"}
            for name in ("http_proxy", "HTTP_PROXY", "https_proxy",
                         "HTTPS_PROXY", "all_proxy", "ALL_PROXY"):
                env[name] = proxy.base
            with mock.patch.dict(os.environ, env, clear=True):
                code, lines = run(server.base)
        self.assertEqual(proxy.seen, [])
        self.assertEqual([path for _, path, _ in server.seen], EXPECTED_PATHS)
        self.assertEqual(code, 0)

    def test_a_usage_error_names_a_flag_and_never_a_value(self) -> None:
        # Review pass 5, D2. argparse quotes unrecognized arguments.
        cases = [
            (["--studyy", ACC, SERIES, SOP], check.FLAG_ERRORS["--base"]),
            (["--base", "http://127.0.0.1:1", "--studyy", ACC, SERIES, SOP],
             check.UNKNOWN_ARGUMENT),
            (["--base", "http://127.0.0.1:1", "--study", ACC, SERIES, SOP,
              "extra9"], check.UNKNOWN_ARGUMENT),
            (["--base", "http://127.0.0.1:1", "--study", ACC, SERIES],
             check.FLAG_ERRORS["--study"]),
        ]
        for argv, line in cases:
            code, out, err = script([a.encode() for a in argv])
            self.assertEqual(code, 2)
            self.assertEqual(out, line.encode() + b"\n")
            self.assertEqual(err, b"")
            for secret in (b"7731", SERIES.encode(), b"extra9"):
                self.assertNotIn(secret, out + err)

    def test_an_identifier_that_is_not_utf8_is_refused_quietly(self) -> None:
        # Review pass 5, N1. Invalid UTF-8 reaches Python as a surrogate.
        code, out, err = script([b"--base", b"http://127.0.0.1:1",
                                 b"--study", b"ACC\xff7731", b"S", b"O"])
        self.assertEqual((code, out, err),
                         (2, check.NOT_TEXT.encode() + b"\n", b""))

    def test_bodies_that_do_not_parse_are_unknown(self) -> None:
        # Review pass 5, S1. PS3.10 7.1 needs the file meta's Transfer
        # Syntax UID, and PS3.3 C.7.6.3 has exactly one pixel element. Each
        # body below reads leniently in pydicom without raising.
        no_pixels = part10_without_pixels()
        bodies = {
            "header only": GOOD[:132],
            "cut 1 byte short": GOOD[:-1],
            "cut 2 bytes short": GOOD[:-2],
            "cut inside the pixel element header": GOOD[:-12],
            "no pixel element": no_pixels,
            "two pixel elements": part10_with_two_pixel_elements(),
        }
        for name, body in bodies.items():
            with self.subTest(name):
                self.assertIsNone(check.no_float_pixel_data(body))
                table = every_route(GOOD)
                table[EXPECTED_PATHS[2]] = (200, body, {})
                with Server(table) as server:
                    code, lines = run(server.base)
                self.assertEqual(code, 1)
                self.assertEqual(lines[2], "files view=anon: dicm_at_128=true "
                                           "no_float_pixel_data=unknown")

    def test_a_transfer_syntax_that_is_not_a_uid_is_unknown_and_unquoted(self) -> None:
        # Review pass 5, S2 and S1. pydicom warns with the element's bytes.
        body = bad_syntax_body()
        self.assertIsNone(check.no_float_pixel_data(body))
        with Server(every_route(body)) as server:
            code, out, err = script(
                [b"--base", server.base.encode(), b"--study", ACC.encode(),
                 SERIES.encode(), SOP.encode()],
                env={"PYTHONWARNINGS": "always"})
        self.assertEqual(code, 1)
        self.assertEqual(err, b"")
        self.assertNotIn(b"SMITH", out)
        self.assertIn(b"files view=orig: dicm_at_128=true "
                      b"no_float_pixel_data=unknown\n", out)

    def test_reading_a_body_warns_and_logs_nothing(self) -> None:
        # Review pass 5, S2, at the read itself, so a caller that does not
        # silence stderr, and a pydicom logger an operator has configured,
        # still receive none of the body.
        records = io.StringIO()
        handler = logging.StreamHandler(records)
        logger = logging.getLogger("pydicom")
        logger.addHandler(handler)
        err = io.StringIO()
        try:
            with warnings.catch_warnings(), contextlib.redirect_stderr(err):
                warnings.simplefilter("always")
                check.no_float_pixel_data(bad_syntax_body())
        finally:
            logger.removeHandler(handler)
        self.assertNotIn("SMITH", records.getvalue() + err.getvalue())
        self.assertEqual(err.getvalue(), "")

    def test_an_unexpected_failure_prints_one_fixed_sentence(self) -> None:
        # The class behind passes 2 to 5: no exception reaches a traceback.
        def boom(*_args):
            raise RuntimeError(f"failed at {SOP}")
        out, err = io.StringIO(), io.StringIO()
        with mock.patch.object(check, "fetch", boom), \
                contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = check.main(["--base", "http://127.0.0.1:1",
                               "--study", ACC, SERIES, SOP])
        self.assertEqual(code, 1)
        self.assertEqual(out.getvalue(), check.STOPPED + "\n")
        self.assertEqual(err.getvalue(), "")

    def test_nothing_written_to_stderr_during_the_check_escapes(self) -> None:
        def noisy(*_args):
            print(f"leak {SOP}", file=sys.stderr)
            print(f"leak {SOP}")
            return None, None
        out, err = io.StringIO(), io.StringIO()
        with mock.patch.object(check, "fetch", noisy), \
                contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            check.main(["--base", "http://127.0.0.1:1",
                        "--study", ACC, SERIES, SOP])
        self.assertNotIn(SOP, out.getvalue() + err.getvalue())
        self.assertEqual(err.getvalue(), "")

    def test_a_line_outside_the_vocabulary_is_withheld(self) -> None:
        with mock.patch.object(check, "observe",
                               lambda *_a: (f"dicm_at_128={SOP}", False)):
            _, lines = run("http://127.0.0.1:1")
        self.assertEqual(lines[0], check.REFUSED)
        self.assertNotIn(SOP, "\n".join(lines))

    def test_help_prints_the_flags_and_exits_zero(self) -> None:
        code, out, err = script([b"--help", b"--study", b"ACC7731"])
        self.assertEqual((code, err), (0, b""))
        self.assertIn(b"--assurance-series", out)
        self.assertNotIn(b"7731", out)

    def test_the_synthetic_bodies_are_what_they_claim(self) -> None:
        # The fixtures' own premise, read back by an independent parser.
        self.assertEqual(GOOD[128:132], b"DICM")
        ds = pydicom.dcmread(io.BytesIO(part10("FloatPixelData")))
        self.assertIn(0x7FE00008, ds)
        ds = pydicom.dcmread(io.BytesIO(part10("DoubleFloatPixelData")))
        self.assertIn(0x7FE00009, ds)


if __name__ == "__main__":
    unittest.main()
