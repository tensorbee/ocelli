#!/usr/bin/env python3
"""F-299 AC16. Does each migration target route serve a Part 10 file Ocelli can draw.

F-299 loads a frame by URL through `stage_part10`, which refuses a body
without the PS3.10 section 7.1 header, a 128-byte preamble then the four
bytes `DICM`, and refuses a frame whose only pixel element is Float Pixel
Data (7FE0,0008) or Double Float Pixel Data (7FE0,0009), PS3.3 C.7.6.3,
because F-299 does not decode either. Whether the migration target's real
files meet both is a fact about the operator's data, and this script is how
the operator observes it without the data leaving the operator's machine.

It fetches one file from each route the target's frontend loads into its
viewer, with GET only, and prints two booleans per route and nothing else
from the file: no URL, no identifier, no header and no byte of the body.

- `dicm_at_128`: the body carries `DICM` at offset 128, PS3.10 7.1.
- `no_float_pixel_data`: the data set's one pixel element is Pixel Data
  (7FE0,0010), `true`, or Float Pixel Data (7FE0,0008) or Double Float Pixel
  Data (7FE0,0009), `false`. PS3.3 C.7.6.3 has an image carry exactly one of
  the three. It is `unknown` when the body is not Part 10 or did not parse,
  because a claim about an unreadable body is no claim. Parsed means the file
  meta carries a Transfer Syntax UID that is a valid UID, PS3.10 7.1 Type 1,
  no top-level element was cut short of its declared length, and exactly one
  of the three pixel elements is present. This checks the element values
  pydicom reads. The reader can ignore trailing bytes and does not validate
  every byte of a sequence delimiter or deflate terminator.

A route that answers anything but 200, or that could not be reached, prints
`not observed` with the HTTP status when there is one. The request goes
straight to the base given, over HTTP or HTTPS only, through no proxy, and a
redirect is not followed, so the session cookie never travels to another URL
or host. The exit code is 0 only when every route printed `true` twice, so a
missing route keeps F-299's AC16 open exactly as the plan says.

Output discipline. Every line on stdout comes from `say`, which prints only a
line from a fixed vocabulary and replaces anything else with a fixed refusal.
Nothing is written to stderr: while the check runs, `sys.stdout` and
`sys.stderr` point at a sink, warnings are ignored and the pydicom logger is
disabled. A usage error names at most one of this script's own flags, never
an argument the operator typed, and any other failure prints one fixed
sentence instead of a traceback. Exit 2 is a usage error, 1 an open row.

The routes, and the URL each is built as, from the target's frontend on
`feature/operator-workspace`, read-only:

| Label | URL | Source |
|-------|-----|--------|
| files view=orig, pseudo, anon | `/files/{acc}/{series}/{sop}.dcm?view=` | `StudyPage.tsx` |
| refine instance | `/api/refine/sources/{source}/series/{series}/instances/{sop}.dcm` | `api/refine.ts` |
| assurance item side=before, after | `/api/assurance/candidates/{cid}/items/{item}/files/{index}?side=` | `AssuranceRefinement.tsx` |
| assurance series | `/api/assurance/candidates/{cid}/series/{subject}/files/{index}` | `AssuranceRefinement.tsx` |

Each path segment is encoded as JavaScript's `encodeURIComponent` encodes
it. The frontend encodes the candidate id that way and sends the item,
subject and index as they are, which is the same URL for the plain ids the
target issues, and encoding them here keeps any other value from breaking
the URL or reaching the output. The frontend's trailing `frame=` is not
sent, because the target's routes take no frame parameter.

Usage, on the operator's machine with the target running and signed in.
Supply `OCELLI_TARGET_COOKIE` in the checker's environment.

    .venv/bin/python scripts/target_part10_check.py --base http://127.0.0.1:8000 \\
      --study ACC SERIES SOP --refine SOURCE SERIES SOP \\
      --assurance-item CID ITEM INDEX --assurance-series CID SUBJECT INDEX
"""

from __future__ import annotations

import argparse
import contextlib
import io
import logging
import os
import sys
import urllib.error
import urllib.parse
import urllib.request
import warnings
from collections.abc import Callable, Iterator

import pydicom
from pydicom.dataelem import RawDataElement
from pydicom.uid import UID

COOKIE_ENV = "OCELLI_TARGET_COOKIE"
PREAMBLE = 128
MAGIC = b"DICM"
PIXEL_DATA = 0x7FE00010
FLOAT_PIXEL_DATA = 0x7FE00008
DOUBLE_FLOAT_PIXEL_DATA = 0x7FE00009
UNDEFINED_LENGTH = 0xFFFFFFFF

# The fixed vocabulary. `say` prints nothing outside it.
LABELS = ("files view=orig", "files view=pseudo", "files view=anon",
          "refine instance", "assurance item side=before",
          "assurance item side=after", "assurance series")
OUTCOMES = frozenset(
    [f"dicm_at_128={a} no_float_pixel_data={b}"
     for a in ("true", "false") for b in ("true", "false", "unknown")]
    + ["not observed (unreachable)", "not observed (no identifiers given)"]
    + [f"not observed (http {code})" for code in range(100, 1000)])
PASSED = "AC16 observed on every route"
OPEN = "AC16 not satisfied, the row stays open"
STOPPED = "the check stopped on an unexpected error, nothing more is printed"
REFUSED = "a line outside the check's vocabulary was withheld"
NOT_TEXT = "usage error: an argument is not valid text"
UNKNOWN_ARGUMENT = "usage error: an argument this check does not take"
FLAGS = ("--base", "--study", "--refine", "--assurance-item",
         "--assurance-series")
FLAG_ERRORS = {flag: f"usage error: {flag} is missing or has the wrong "
                     f"number of values" for flag in FLAGS}


def component(value: str) -> str:
    """Encode one path segment as `encodeURIComponent` does."""
    return urllib.parse.quote(value, safe="!*'()")


def routes(args: argparse.Namespace) -> list[tuple[str, str | None]]:
    """Every route as (label, path), the path None when not given."""
    out: list[tuple[str, str | None]] = []
    for view in ("orig", "pseudo", "anon"):
        path = None
        if args.study is not None:
            acc, series, sop = (component(v) for v in args.study)
            path = f"/files/{acc}/{series}/{sop}.dcm?view={view}"
        out.append((f"files view={view}", path))
    path = None
    if args.refine is not None:
        source, series, sop = (component(v) for v in args.refine)
        path = (f"/api/refine/sources/{source}/series/{series}"
                f"/instances/{sop}.dcm")
    out.append(("refine instance", path))
    for side in ("before", "after"):
        path = None
        if args.assurance_item is not None:
            cid, item, index = (component(v) for v in args.assurance_item)
            path = (f"/api/assurance/candidates/{cid}/items/{item}"
                    f"/files/{index}?side={side}")
        out.append((f"assurance item side={side}", path))
    path = None
    if args.assurance_series is not None:
        cid, subject, index = (component(v) for v in args.assurance_series)
        path = (f"/api/assurance/candidates/{cid}/series/{subject}"
                f"/files/{index}")
    out.append(("assurance series", path))
    return out


def direct_opener() -> urllib.request.OpenerDirector:
    """An opener that speaks HTTP and HTTPS to the URL's own host and nothing else.

    `build_opener` would add a ProxyHandler, which sends the URL and the
    cookie to any proxy the environment or the system names, a redirect
    handler, and file, FTP and data handlers. None is added here. With no
    redirect handler a 3xx reaches the default error handler and is reported
    as its status, and a scheme other than http or https is unreachable.
    """
    opener = urllib.request.OpenerDirector()
    for handler in (urllib.request.UnknownHandler(),
                    urllib.request.HTTPHandler(),
                    urllib.request.HTTPSHandler(),
                    urllib.request.HTTPDefaultErrorHandler(),
                    urllib.request.HTTPErrorProcessor()):
        opener.add_handler(handler)
    return opener


def fetch(url: str, cookie: str | None) -> tuple[int | None, bytes | None]:
    """GET one URL. Answer (status, body), the body only on 200."""
    opener = direct_opener()
    try:
        # Built inside the try, because a base with no scheme raises
        # ValueError here, and its message carries the whole URL.
        request = urllib.request.Request(url, method="GET")
        if cookie:
            request.add_unredirected_header("Cookie", cookie)
        with opener.open(request, timeout=60) as response:
            if response.status != 200:
                return response.status, None
            return 200, response.read()
    except urllib.error.HTTPError as error:
        return error.code, None
    except Exception:  # noqa: BLE001
        # Every other failure, among them ValueError for a base with no
        # scheme and http.client.InvalidURL for a space in the path, is "not
        # observed". Their messages carry the URL, so none may reach a
        # traceback.
        return None, None


def is_part10(body: bytes) -> bool:
    """PS3.10 7.1: a 128-byte preamble, then `DICM`."""
    return body[PREAMBLE:PREAMBLE + len(MAGIC)] == MAGIC


@contextlib.contextmanager
def quiet_pydicom() -> Iterator[None]:
    """Silence pydicom's warnings and logger, which quote the body's bytes."""
    logger = logging.getLogger("pydicom")
    was_disabled = logger.disabled
    logger.disabled = True
    try:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            yield
    finally:
        logger.disabled = was_disabled


def cut_short(element: object) -> bool:
    """True when a raw element holds fewer bytes than its header declared.

    pydicom reads a truncated body without raising and keeps the short value.
    """
    return (isinstance(element, RawDataElement)
            and element.length != UNDEFINED_LENGTH
            and element.value is not None
            and len(element.value) != element.length)


def no_float_pixel_data(body: bytes) -> bool | None:
    """True for Pixel Data, False for a float one, None if it did not parse.

    The read keeps the pixel elements, `stop_before_pixels` would drop the
    very tag this answers about. See the module docstring for what parsed
    means.
    """
    try:
        with quiet_pydicom():
            dataset = pydicom.dcmread(io.BytesIO(body))
            syntax = dataset.file_meta.get("TransferSyntaxUID")
            if not syntax or not UID(str(syntax)).is_valid:
                return None
            if any(cut_short(dataset.get_item(tag)) for tag in dataset.keys()):
                return None
            present = [tag for tag in (PIXEL_DATA, FLOAT_PIXEL_DATA,
                                       DOUBLE_FLOAT_PIXEL_DATA)
                       if tag in dataset]
    except Exception:  # noqa: BLE001, any parse failure is "unknown"
        return None
    if len(present) != 1:
        return None
    return present[0] == PIXEL_DATA


def word(value: bool | None) -> str:
    return "unknown" if value is None else str(value).lower()


def observe(base: str, path: str, cookie: str | None) -> tuple[str, bool]:
    """One route's printed line and whether both answers were true."""
    status, body = fetch(base.rstrip("/") + path, cookie)
    if body is None:
        why = "unreachable" if status is None else f"http {status}"
        return f"not observed ({why})", False
    part10 = is_part10(body)
    floats = no_float_pixel_data(body) if part10 else None
    return (f"dicm_at_128={word(part10)} no_float_pixel_data={word(floats)}",
            part10 and floats is True)


class UsageError(Exception):
    """A refusal of the arguments, carrying one line of the vocabulary."""

    def __init__(self, line: str) -> None:
        super().__init__(line)
        self.line = line


class Parser(argparse.ArgumentParser):
    """argparse, except that an error names a flag and never a value.

    argparse's own message quotes what the operator typed, for example
    "unrecognized arguments: --studyy ACC SERIES SOP", so it is read only to
    find which of this script's flags it is about.
    """

    def error(self, message: str):  # type: ignore[override]
        for flag in FLAGS:
            if message.startswith(f"argument {flag}:"):
                raise UsageError(FLAG_ERRORS[flag])
        prefix = "the following arguments are required: "
        if message.startswith(prefix):
            for flag in FLAGS:
                if flag in message[len(prefix):].split(", "):
                    raise UsageError(FLAG_ERRORS[flag])
        raise UsageError(UNKNOWN_ARGUMENT)


def say(out: io.TextIOBase, line: str) -> None:
    """The only writer. Prints a vocabulary line, or the refusal instead."""
    label, _, outcome = line.partition(": ")
    known = (line in (PASSED, OPEN, STOPPED, NOT_TEXT, UNKNOWN_ARGUMENT, HELP)
             or line in FLAG_ERRORS.values()
             or (label in LABELS and outcome in OUTCOMES))
    try:
        out.write((line if known else REFUSED) + "\n")
        out.flush()
    except Exception:  # noqa: BLE001, a closed stream has nobody to tell
        pass


class _Sink(io.TextIOBase):
    """A text stream that keeps nothing."""

    def write(self, text: str) -> int:
        return len(text)


def main(argv: list[str] | None = None) -> int:
    """Run the check with stdout and stderr silenced, printing only via `say`."""
    out = sys.stdout
    try:
        with contextlib.redirect_stdout(_Sink()), \
                contextlib.redirect_stderr(_Sink()):
            return check(list(sys.argv[1:] if argv is None else argv),
                         lambda line: say(out, line))
    except UsageError as usage:
        say(out, usage.line)
        return 2
    except BaseException:  # noqa: BLE001, a traceback could quote anything
        say(out, STOPPED)
        return 1


def build_parser() -> Parser:
    parser = Parser(
        prog="target_part10_check.py", add_help=False,
        description="F-299 AC16, read-only. Prints two booleans per route.")
    parser.add_argument("--base", required=True,
                        help="the target's origin, e.g. http://127.0.0.1:8000")
    parser.add_argument("--study", nargs=3,
                        metavar=("ACCESSION", "SERIES", "SOP"))
    parser.add_argument("--refine", nargs=3,
                        metavar=("SOURCE", "SERIES", "SOP"))
    parser.add_argument("--assurance-item", nargs=3,
                        metavar=("CID", "ITEM", "INDEX"))
    parser.add_argument("--assurance-series", nargs=3,
                        metavar=("CID", "SUBJECT", "INDEX"))
    return parser


# The help text is built from the parser alone, so it holds no argument.
HELP = build_parser().format_help().rstrip("\n")


def check(argv: list[str], emit: Callable[[str], None]) -> int:
    """Parse, fetch every route and emit one line each, then the verdict."""
    if any(a in ("-h", "--help") for a in argv):
        emit(HELP)
        return 0
    for value in argv:
        # Invalid UTF-8 in argv arrives as lone surrogates, which no URL
        # can carry and which `component` would raise on.
        try:
            value.encode("utf-8")
        except UnicodeEncodeError:
            raise UsageError(NOT_TEXT) from None
    args = build_parser().parse_args(argv)
    cookie = os.environ.get(COOKIE_ENV)
    every = True
    for label, path in routes(args):
        if path is None:
            line, good = "not observed (no identifiers given)", False
        else:
            line, good = observe(args.base, path, cookie)
        emit(f"{label}: {line}")
        every = every and good
    emit(PASSED if every else OPEN)
    return 0 if every else 1


if __name__ == "__main__":
    sys.exit(main())
