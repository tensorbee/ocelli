"""Manifest name extraction for the source-provenance check.

The blocked token is built in the test. The whole word is not written here.
Expected hits come from the prefix rule, not from a run of the checker.
"""

import importlib.util
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BLOCKED = "gro" + "k"
MPEG2 = "m" + "peg2"
DECODER = "lib" + MPEG2
FFMPEG_NEXT = "ff" + "mpeg-next"
FFMPEG_SYS_NEXT = "ff" + "mpeg-sys-next"
LIBAVCODEC = "lib" + "avcodec"
FFMPEG = "ff" + "mpeg"
VIEWER = "d" + "wv"

# One address per BLOCKED_URLS pattern, each matched by that pattern alone,
# so deleting any one pattern turns its address green and this suite red.
URLS = (
    ("first viewer repository", "github.com/ivmartel/" + VIEWER),
    ("second viewer organisation", "github.com/hor" + "osproject/x"),
    ("JPEG 2000 codec organisation", "github.com/Gr" + "okImageCompression/x"),
    ("second viewer site", "hor" + "osproject.org/download"),
    ("decoder homepage", "http://" + DECODER + ".sourceforge.net/"),
    ("decoder project page, short form",
     "https://sourceforge.net/p/" + DECODER + "/code/"),
    ("decoder downloads",
     "https://downloads.sourceforge.net/" + DECODER + "/" + DECODER
     + ".tar.gz"),
    ("decoder GitHub mirror", "https://github.com/someone/" + DECODER),
    ("decoder project page, no scheme",
     "sourceforge.net/projects/" + DECODER),
    ("decoder at videolan, no scheme",
     "download.videolan.org/pub/" + DECODER + "/"),
    ("ffmpeg mirror at videolan, no scheme",
     "git.videolan.org/?p=" + FFMPEG + ".git"),
    ("ffmpeg GitHub repository", "github.com/FF" + "mpeg/FF" + "mpeg"),
    ("ffmpeg git host", "git." + FFMPEG + ".org/" + FFMPEG + ".git"),
    ("ffmpeg forge", "code." + FFMPEG + ".org/" + FFMPEG + "/" + FFMPEG),
    ("ffmpeg git path", FFMPEG + ".org/git"),
    ("ffmpeg trac", FFMPEG + ".org/trac/" + FFMPEG),
    ("ffmpeg doxygen source listing",
     FFMPEG + ".org/doxygen/trunk/x_source.html"),
)


def load():
    spec = importlib.util.spec_from_file_location(
        "provenance_names", ROOT / "source_provenance_check.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


P = load()


class Prefix(unittest.TestCase):
    def test_prefix_and_the_lib_prefix(self) -> None:
        self.assertEqual(P.blocked_in_name(BLOCKED + "j2k"), BLOCKED)
        self.assertEqual(P.blocked_in_name("lib" + BLOCKED), BLOCKED)
        self.assertEqual(P.blocked_in_name("lib" + BLOCKED + "j2k"), BLOCKED)
        self.assertIsNone(P.blocked_in_name("liberty"))
        self.assertIsNone(P.blocked_in_name("a" + BLOCKED))

    def test_final_segment_only(self) -> None:
        self.assertEqual(P.blocked_in_name("@scope/" + BLOCKED + "j2k"), BLOCKED)
        self.assertIsNone(P.blocked_in_name(BLOCKED + "j2k/liberty"))


class Grammars(unittest.TestCase):
    def test_cargo_toml_dependency_key(self) -> None:
        text = "[dependencies]\n" + BLOCKED + 'j2k = "1"\n'
        self.assertIn(BLOCKED + "j2k", P.dependency_names("Cargo.toml", text))
        self.assertTrue(self._depends("Cargo.toml", text))

    def test_workspace_and_target_tables(self) -> None:
        text = (
            "[workspace.dependencies]\n"
            + BLOCKED + ' = "1"\n'
            + "[target.'cfg(unix)'.dependencies]\nliberty = \"1\"\n"
        )
        names = P.dependency_names("Cargo.toml", text)
        self.assertIn(BLOCKED, names)
        self.assertIn("liberty", names)
        self.assertTrue(self._depends("Cargo.toml", text))

    def test_cargo_lock_name(self) -> None:
        text = 'name = "lib' + BLOCKED + '"\n'
        self.assertTrue(self._depends("Cargo.lock", text))

    def test_uv_lock_name(self) -> None:
        text = 'name = "lib' + BLOCKED + 'j2k"\n'
        self.assertTrue(self._depends("uv.lock", text))

    def test_pep508_name_stops_at_a_marker(self) -> None:
        text = (
            "[project]\ndependencies = [\n"
            '  "' + BLOCKED + 'j2k>=1",\n'
            '  "liberty[extra]==1",\n'
            "]\n"
        )
        names = P.dependency_names("pyproject.toml", text)
        self.assertEqual(names, [BLOCKED + "j2k", "liberty[extra]==1"][:1]
                         + ["liberty"])
        self.assertNotIn("liberty[extra]==1", names)
        self.assertTrue(self._depends("pyproject.toml", text))

    def test_package_json_keys_and_bundled_list(self) -> None:
        text = (
            '{"dependencies": {"' + BLOCKED + '": "1"},'
            ' "bundledDependencies": ["liberty"]}'
        )
        names = P.dependency_names("package.json", text)
        self.assertIn(BLOCKED, names)
        self.assertIn("liberty", names)
        self.assertTrue(self._depends("package.json", text))

    def test_package_lock_final_segment(self) -> None:
        text = (
            '{"packages": {'
            '"": {"name": "root"},'
            '"node_modules/lib' + BLOCKED + 'j2k": {"version": "1"}'
            "}}"
        )
        names = P.dependency_names("package-lock.json", text)
        self.assertIn("lib" + BLOCKED + "j2k", names)
        self.assertNotIn("root", names)
        self.assertTrue(self._depends("package-lock.json", text))

    def test_markdown_is_not_a_manifest_hit(self) -> None:
        text = "The name " + BLOCKED + "j2k is not a dependency.\n"
        self.assertEqual(P.check_text("notes.md", text), [])

    def test_agent_trailer_with_a_negation_stays_clean(self) -> None:
        text = (
            "Ocelli-Generated-By: " + BLOCKED + "\n"
            "This names the agent. It is not a read-blocked project.\n"
        )
        self.assertEqual(P.check_text("review.md", text), [])

    def test_agent_trailer_without_a_negation_is_refused(self) -> None:
        text = "Ocelli-Generated-By: " + BLOCKED + "\nThis names the agent.\n"
        problems = P.check_text("review.md", text)
        self.assertTrue(any("out of bounds" in problem for problem in problems))

    def _depends(self, rel: str, text: str) -> bool:
        return any(
            "depends on " + BLOCKED in problem
            for problem in P.check_text(rel, text))


class Mpeg2(unittest.TestCase):
    """AC19, the decoder rows of the policy table.

    The names are spelled in parts, as BLOCKED above is, so this file never
    carries a blocked name or a blocked URL as one unqualified string.
    """

    def test_the_mpeg2_decoder_dependency_is_refused_in_both_manifests(self) -> None:
        for rel, text in self._manifests(DECODER):
            with self.subTest(rel):
                self.assertTrue(self._depends(rel, text))

    def test_the_ffmpeg_decoder_crates_are_refused_in_both_manifests(
            self) -> None:
        for name in (FFMPEG_NEXT, FFMPEG_SYS_NEXT, LIBAVCODEC):
            for rel, text in self._manifests(name):
                with self.subTest(name=name, manifest=rel):
                    self.assertTrue(self._depends(rel, text))

    def test_ffmpeg_bindings_under_other_names_are_refused(self) -> None:
        # The @ffmpeg/ npm scope and ffmpeg as a token anywhere, and the
        # named rsmpeg binding. A host-tool wrapper is refused as well,
        # deliberately, because a declared dependency is not a host tool.
        for name in ("@" + FFMPEG + "/core", "@" + FFMPEG + "/util",
                     "ac-" + FFMPEG, "rs" + "mpeg", FFMPEG + "-static",
                     "@" + FFMPEG + "-installer/" + FFMPEG):
            with self.subTest(name):
                text = '{"dependencies": {"' + name + '": "1"}}'
                self.assertTrue(self._depends("package.json", text))

    def test_a_scoped_ffmpeg_package_in_the_npm_lock_is_refused(
            self) -> None:
        for name in ("core", "util"):
            with self.subTest(name):
                text = ('{"packages": {"": {"name": "root"}, '
                        '"node_modules/@' + FFMPEG + '/' + name
                        + '": {"version": "1"}}}')
                self.assertIn("@" + FFMPEG + "/" + name,
                              P.dependency_names("package-lock.json", text))
                self.assertTrue(self._depends("package-lock.json", text))

    def test_ffmpeg_inside_a_longer_token_is_not_a_token_match(self) -> None:
        self.assertIsNone(P.blocked_dependency("my" + FFMPEG + "tool"))
        self.assertIsNone(P.blocked_dependency("ac-" + FFMPEG + "x"))

    def test_a_cargo_rename_is_read_by_its_package_name(self) -> None:
        for real in (FFMPEG_NEXT, DECODER):
            with self.subTest(real):
                text = ("[dependencies]\nvideo = { package = \"" + real
                        + '", version = "1" }\n')
                self.assertIn(real, P.dependency_names("Cargo.toml", text))
                self.assertTrue(self._depends("Cargo.toml", text))

    def test_every_url_pattern_refuses_its_address(self) -> None:
        for label, url in URLS:
            with self.subTest(label):
                text = "The source is at " + url + ", not to be read.\n"
                problems = P.check_text("notes.md", text)
                self.assertTrue(
                    any("links a read-blocked project" in problem
                        for problem in problems), url)

    def test_every_url_pattern_is_the_only_match_for_an_address(
            self) -> None:
        sole = set()
        for _label, url in URLS:
            hits = [index for index, pattern in enumerate(P.BLOCKED_URLS)
                    if pattern.search(url)]
            if len(hits) == 1:
                sole.add(hits[0])
        self.assertEqual(sole, set(range(len(P.BLOCKED_URLS))))

    def test_download_and_manual_pages_stay_allowed(self) -> None:
        for url in ("https://" + FFMPEG + ".org/download.html",
                    "https://" + FFMPEG + ".org/" + FFMPEG + ".html"):
            with self.subTest(url):
                text = "Install the host tool from " + url + ".\n"
                self.assertEqual(P.check_text("notes.md", text), [])

    def test_an_unqualified_mention_is_refused(self) -> None:
        text = "This plan takes its approach from " + DECODER + ".\n"
        problems = P.check_text("notes.md", text)
        self.assertTrue(
            any("out of bounds" in problem for problem in problems))

    def test_ffmpeg_as_a_host_tool_passes(self) -> None:
        text = ("The synthetic clips are made by running ffmpeg as a host "
                "tool.\n")
        self.assertEqual(P.check_text("F-000-plan.md", text), [])

    def test_a_read_blocked_mention_passes(self) -> None:
        text = DECODER + " is read-blocked by the source policy.\n"
        self.assertEqual(P.check_text("notes.md", text), [])

    def test_a_longer_word_does_not_negate(self) -> None:
        # The negations are listed words, not open stems, so "blocking" or
        # "avoidance" beside a blocked name is still a refusal.
        for word in ("blocking", "refusing", "avoidance", "forbiddingly"):
            text = "A " + word + " design taken from " + DECODER + ".\n"
            problems = P.check_text("notes.md", text)
            self.assertTrue(
                any("out of bounds" in problem for problem in problems), word)

    def test_a_negated_libmpeg2_mention_passes(self) -> None:
        text = DECODER + " must not be read.\n"
        self.assertEqual(P.check_text("notes.md", text), [])

    def test_blocks_negates(self) -> None:
        text = "The source policy blocks " + DECODER + ".\n"
        self.assertEqual(P.check_text("notes.md", text), [])

    def _manifests(self, name: str) -> tuple[tuple[str, str], ...]:
        return (("Cargo.toml", "[dependencies]\n\"" + name + '" = "1"\n'),
                ("package.json", '{"dependencies": {"' + name + '": "1"}}'))

    def _depends(self, rel: str, text: str) -> bool:
        return any(
            "depends on " + DECODER in problem
            or "depends on " + FFMPEG in problem
            or "depends on avcodec" in problem
            or "depends on rs" + "mpeg" in problem
            for problem in P.check_text(rel, text))


class Negations(unittest.TestCase):
    """The negation list is the pre-F-242 list plus blocked and blocks."""

    def test_sentences_the_old_list_refused_are_still_refused(self) -> None:
        for text in (
                "The reviewer refused the first draft, so this one follows "
                + VIEWER + "'s annotation module.\n",
                "Forbidden shortcuts aside, the layout follows " + VIEWER
                + ".\n"):
            with self.subTest(text):
                self.assertTrue(self._refused(text))

    def test_a_word_containing_a_negation_does_not_negate(self) -> None:
        # north, noted and another hold the trailing boundary. piano and
        # unblocked hold the leading one.
        for word in ("north", "noted", "another", "piano", "unblocked"):
            with self.subTest(word):
                text = ("The " + word + " design here follows " + DECODER
                        + ".\n")
                self.assertTrue(self._refused(text))

    def test_a_negation_outside_the_window_does_not_count(self) -> None:
        far = "x" * (P.NEGATION_WINDOW + 50)
        self.assertTrue(self._refused(
            "Never. " + far + " The design follows " + DECODER + ".\n"))
        self.assertTrue(self._refused("Never. " + "x" * 250
                                      + " The design follows " + DECODER
                                      + ".\n"))
        self.assertFalse(self._refused(
            "Never. " + "x" * 150 + " The design follows " + DECODER
            + ".\n"))

    def _refused(self, text: str) -> bool:
        return any("out of bounds" in problem
                   for problem in P.check_text("notes.md", text))


class Tree(unittest.TestCase):
    def test_full_scan_reports_every_hit_in_index_order(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
            env.update(GIT_CONFIG_GLOBAL=os.devnull, GIT_CONFIG_SYSTEM=os.devnull)
            root = Path(directory)
            script = root / "scripts" / "source_provenance_check.py"
            script.parent.mkdir()
            script.write_bytes((ROOT / script.name).read_bytes())
            # Span three batches and leave clean files between the hits.
            for i in range(21):
                (root / f"{i:02}.md").write_text(BLOCKED if i % 3 == 0 else "clean")
            subprocess.run(["git", "init", "-q"], cwd=root, env=env, check=True)
            subprocess.run(["git", "add", "*.md"], cwd=root, env=env, check=True)

            def scan(*args: str) -> str:
                result = subprocess.run(["python3", str(script), *args], cwd=root, env=env,
                                        capture_output=True, text=True, check=False)
                self.assertEqual(result.returncode, 1, result.stderr)
                return result.stdout

            full = scan()
            self.assertEqual(full, scan("--staged"))
            self.assertEqual([line.strip().split(":")[0] for line in full.splitlines()
                              if ".md:1:" in line], [f"{i:02}.md" for i in range(0, 21, 3)])


    def test_the_tracked_tree_stays_clean(self) -> None:
        completed = subprocess.run(
            ["python3", "scripts/source_provenance_check.py"],
            cwd=ROOT.parent, capture_output=True, text=True, check=False)
        self.assertEqual(completed.returncode, 0, completed.stdout + completed.stderr)
        self.assertIn("OK: source-provenance policy clean", completed.stdout)
