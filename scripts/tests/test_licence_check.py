"""SPDX Annex D and the licence readers.

The expressions are the ones Annex D's precedence decides. They are not
copied from a run of this checker.
"""

import hashlib
import importlib.util
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import textwrap
import tomllib
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
REPO = ROOT.parent
ALLOW = {
    "mit", "apache-2.0", "bsd-2-clause", "bsd-3-clause",
    "apache-2.0 with llvm-exception",
}


def load():
    spec = importlib.util.spec_from_file_location(
        "licence_check_under_test", ROOT / "licence_check.py")
    module = importlib.util.module_from_spec(spec)
    # dataclass looks the class module up in sys.modules while the class
    # body runs. Register the module before executing it.
    sys.modules[spec.name] = module
    spec.loader.exec_module(module)
    return module


L = load()


def _case_arm(shell: str, name: str) -> str:
    """The body of one case arm in bin/ocelli.sh, label line to `;;`."""
    lines = shell.splitlines()
    begin = next(index for index, line in enumerate(lines)
                 if line.strip() == f"{name})")
    end = next(index for index, line in enumerate(lines[begin:], begin)
               if index > begin and line.strip() == ";;")
    return "\n".join(lines[begin:end])


def _cargo_tail(arm: str) -> str:
    """The cargo arguments of a wasm-pack build line, after the separator.

    The separator is the standalone `--` token, so a `--config` flag past
    it is not mistaken for one.
    """
    items = arm.split()
    separator = len(items) - 1 - items[::-1].index("--")
    return " ".join(items[separator + 1:])


def _flag_value(tokens, flag: str) -> str | None:
    """The value after `flag` in a shell line or a command tuple, or None."""
    items = tokens.split() if isinstance(tokens, str) else list(tokens)
    return items[items.index(flag) + 1] if flag in items else None


def _feature_set(tokens) -> set[str]:
    """Every feature the cargo arguments activate, from any spelling.

    Collects repeated `--features value`, `--features=value`, `-F value`
    and `-Fvalue` tokens and splits each comma list. `--all-features` is
    refused by the caller, because it is not a set of feature names.
    """
    items = tokens.split() if isinstance(tokens, str) else list(tokens)
    features: set[str] = set()
    index = 0
    while index < len(items):
        item = items[index]
        if item in ("--features", "-F") and index + 1 < len(items):
            features.update(items[index + 1].split(","))
            index += 2
            continue
        for prefix in ("--features=", "-F"):
            if item.startswith(prefix) and item != "-F":
                features.update(item[len(prefix):].split(","))
                break
        index += 1
    return features


class Spdx(unittest.TestCase):
    def test_and_binds_before_or(self) -> None:
        node = L.parse_expression("MIT OR Apache-2.0 AND GPL-3.0-only")
        self.assertEqual(node[0], "or")
        self.assertEqual(node[2][0], "and")
        self.assertTrue(L.expression_allowed(
            "MIT OR Apache-2.0 AND GPL-3.0-only", ALLOW))

    def test_parentheses_force_the_other_grouping(self) -> None:
        node = L.parse_expression("(MIT OR Apache-2.0) AND GPL-3.0-only")
        self.assertEqual(node[0], "and")
        self.assertEqual(node[1][0], "or")
        self.assertFalse(L.expression_allowed(
            "(MIT OR Apache-2.0) AND GPL-3.0-only", ALLOW))

    def test_with_is_a_whole_compound(self) -> None:
        self.assertTrue(L.expression_allowed(
            "Apache-2.0 WITH LLVM-exception", ALLOW))
        self.assertFalse(L.expression_allowed(
            "GPL-2.0-only WITH Classpath-exception-2.0", ALLOW))

    def test_identifiers_are_case_insensitive_and_operators_are_not(self) -> None:
        self.assertTrue(L.expression_allowed("mit", ALLOW))
        self.assertFalse(L.expression_allowed("MIT or Apache-2.0", ALLOW))

    def test_non_expressions_are_refused(self) -> None:
        for text in ("LicenseRef-x", "UNLICENSED", "SEE LICENSE IN x", ""):
            with self.subTest(text=text):
                self.assertFalse(L.expression_allowed(text, ALLOW))

    def test_a_disjunction_is_satisfied_by_one_permissive_term(self) -> None:
        self.assertTrue(L.expression_allowed(
            "MIT OR Apache-2.0 OR LGPL-2.1-or-later", ALLOW))

    def test_an_identifier_may_start_with_a_digit(self) -> None:
        allow = ALLOW | {"0bsd", "zlib", "cc0-1.0"}
        self.assertTrue(L.expression_allowed(
            "BSD-3-Clause AND 0BSD AND MIT AND Zlib AND CC0-1.0", allow))


class CargoDenyPin(unittest.TestCase):
    def test_a_different_version_names_the_install_command(self) -> None:
        self._with_stub("#!/bin/sh\necho 'cargo-deny 0.1.0'\n", "0.19.0")

    def test_a_missing_binary_names_the_install_command(self) -> None:
        empty = tempfile.mkdtemp()
        with patch.dict(os.environ, {"PATH": empty}):
            _found, problems = L._cargo_deny_version()
        self.assertTrue(any(L.CARGO_DENY_INSTALL in problem for problem in problems))

    def _with_stub(self, script: str, needle: str) -> None:
        directory = tempfile.mkdtemp()
        cargo = Path(directory) / "cargo"
        cargo.write_text(script)
        cargo.chmod(0o755)
        with patch.dict(os.environ, {"PATH": directory}):
            _found, problems = L._cargo_deny_version()
        self.assertTrue(problems)
        self.assertTrue(any(needle in problem for problem in problems))
        self.assertTrue(any(L.CARGO_DENY_INSTALL in problem for problem in problems))


class Tables(unittest.TestCase):
    def setUp(self) -> None:
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        self._patch = patch.object(L, "ROOT", self.root)
        self._patch.start()
        self.addCleanup(self._patch.stop)
        (self.root / "deny.toml").write_text(
            '[licenses]\nallow = ["MIT", "Apache-2.0", "BSD-3-Clause"]\n')
        (self.root / "ci").mkdir()
        (self.root / "uv.lock").write_text(textwrap.dedent("""\
            version = 1
            [[package]]
            name = "pyyaml"
            version = "6.0.3"
            [[package]]
            name = "ocelli-tooling"
            version = "0.0.0"
            """))
        (self.root / "ci" / "licences.toml").write_text(textwrap.dedent("""\
            [[python]]
            package = "pyyaml"
            version = "6.0.3"
            spdx = "MIT"
            metadata = "MIT"

            [[exception]]
            ecosystem = "npm"
            package = "caniuse-lite"
            version = "1.0.0"
            licence = "CC-BY-4.0"
            reason = "data"
            scope = "dev-only"
            decided = "2026-11-05"
            decided_by = "operator"
            """))
        for rel in ("package-lock.json", "tools/oracle/package-lock.json",
                    "tools/bench/package-lock.json"):
            path = self.root / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(json.dumps({"packages": {
                "": {"name": "root"},
                "node_modules/left-pad": {"version": "1.0.0", "license": "MIT"},
            }}))
        for folder, name in (("packages/core", "@ocelli/core"),
                             ("packages/react", "@ocelli/react")):
            path = self.root / folder
            path.mkdir(parents=True)
            (path / "package.json").write_text(
                '{"name": "' + name + '", "dependencies": {}}')
        subprocess.run(["git", "init", "-q"], cwd=self.root, check=True)
        subprocess.run(["git", "add", "-A"], cwd=self.root, check=True)

    def test_a_gpl_entry_is_refused_in_each_lockfile(self) -> None:
        for rel in ("package-lock.json", "tools/oracle/package-lock.json",
                    "tools/bench/package-lock.json"):
            path = self.root / rel
            data = json.loads(path.read_text())
            data["packages"]["node_modules/probe-copyleft"] = {
                "version": "0.0.1", "license": "GPL-3.0-only"}
            path.write_text(json.dumps(data))
        problems = L.npm_problems(L.allowlist())
        for rel in ("package-lock.json", "tools/oracle/package-lock.json",
                    "tools/bench/package-lock.json"):
            self.assertTrue(
                any(rel in problem and "GPL-3.0-only" in problem
                    for problem in problems),
                problems)

    def test_a_missing_licence_is_refused(self) -> None:
        path = self.root / "package-lock.json"
        data = json.loads(path.read_text())
        data["packages"]["node_modules/rechoir"] = {"version": "0.6.2"}
        path.write_text(json.dumps(data))
        problems = L.npm_problems(L.allowlist())
        self.assertTrue(any("has no licence and no exception" in p for p in problems))

    def test_an_exception_needs_every_field_and_a_known_scope(self) -> None:
        rows = [{"ecosystem": "npm", "package": "x", "version": "1",
                 "licence": "MIT", "scope": "dev-only"}]
        problems = L.exception_problems(rows)
        self.assertTrue(any("missing reason" in p for p in problems))
        self.assertTrue(any("missing decided" in p for p in problems))
        self.assertTrue(any("missing decided_by" in p for p in problems))

    def test_a_stale_exception_is_refused(self) -> None:
        problems = L.stale_problems()
        self.assertTrue(any("caniuse-lite@1.0.0" in p for p in problems))

    def _waiver(self, version: str) -> None:
        path = self.root / "ci" / "licences.toml"
        path.write_text(path.read_text() + textwrap.dedent(f"""
            [[licence_file]]
            package = "pyyaml"
            version = "{version}"
            path = "pyyaml/licenses/LICENSE"
            licence = "MIT"
            reason = "probe"
            scope = "tool"
            decided = "2026-11-05"
            decided_by = "lead"
            markers = ["GPLv2"]
            """))

    def test_a_waiver_version_absent_from_the_lock_is_stale(self) -> None:
        self._waiver("1999.0.0")
        problems = L.stale_problems()
        self.assertTrue(any(
            "stale licence file pyyaml@1999.0.0" in problem
            for problem in problems), problems)

    def test_a_lock_upgrade_makes_the_waiver_stale(self) -> None:
        self._waiver("6.0.3")
        self.assertFalse(any(
            "stale licence file" in problem for problem in L.stale_problems()))
        lock = self.root / "uv.lock"
        lock.write_text(lock.read_text().replace(
            'version = "6.0.3"', 'version = "6.0.4"', 1))
        problems = L.stale_problems()
        self.assertTrue(any(
            "stale licence file pyyaml@6.0.3" in problem
            for problem in problems), problems)

    def test_a_shipped_exception_is_refused(self) -> None:
        (self.root / "packages" / "core" / "package.json").write_text(
            '{"name": "@ocelli/core", "dependencies": {"dcmjs": "0.52.2"}}')
        (self.root / "packages" / "react" / "package.json").write_text(
            '{"name": "@ocelli/react", "dependencies": {"@ocelli/core": "0.1.0"}}')
        data = json.loads((self.root / "package-lock.json").read_text())
        data["packages"]["node_modules/dcmjs"] = {
            "version": "0.52.2", "license": "MIT", "dependencies": {}}
        data["packages"]["node_modules/@ocelli/core"] = {
            "version": "0.1.0", "license": "MIT", "link": True,
            "resolved": "packages/core"}
        (self.root / "package-lock.json").write_text(json.dumps(data))
        (self.root / "ci" / "licences.toml").write_text(textwrap.dedent("""\
            [[python]]
            package = "pyyaml"
            version = "6.0.3"
            spdx = "MIT"
            metadata = "MIT"

            [[exception]]
            ecosystem = "npm"
            package = "dcmjs"
            version = "0.52.2"
            licence = "MIT"
            reason = "probe"
            scope = "dev-only"
            decided = "2026-11-05"
            decided_by = "probe"
            """))
        subprocess.run(["git", "add", "-A"], cwd=self.root, check=True)
        problems = L.npm_problems(L.allowlist())
        self.assertTrue(any("published runtime closure" in p for p in problems))

    def _plant_caniuse(self, root_dev: bool, oracle: bool) -> None:
        root_lock = self.root / "package-lock.json"
        data = json.loads(root_lock.read_text())
        entry: dict = {"version": "1.0.0", "license": "CC-BY-4.0"}
        if root_dev:
            entry["dev"] = True
        data["packages"]["node_modules/caniuse-lite"] = entry
        root_lock.write_text(json.dumps(data))
        if oracle:
            path = self.root / "tools/oracle/package-lock.json"
            data = json.loads(path.read_text())
            data["packages"]["node_modules/caniuse-lite"] = {
                "version": "1.0.0", "license": "CC-BY-4.0"}
            path.write_text(json.dumps(data))

    def test_a_false_scope_is_refused(self) -> None:
        self._plant_caniuse(root_dev=True, oracle=True)
        problems = L.scope_problems()
        self.assertTrue(any(
            "tools/oracle/package-lock.json" in problem and "false" in problem
            for problem in problems), problems)
        text = (self.root / "ci" / "licences.toml").read_text().replace(
            'scope = "dev-only"', 'scope = "dev-only, tool"', 1)
        (self.root / "ci" / "licences.toml").write_text(text)
        self.assertEqual(L.scope_problems(), [])

    def test_root_dev_only_must_match_the_dev_flag(self) -> None:
        self._plant_caniuse(root_dev=False, oracle=False)
        problems = L.scope_problems()
        self.assertTrue(any(
            problem.endswith("is false for package-lock.json")
            for problem in problems), problems)
        self.assertFalse(any("tools/" in problem for problem in problems))

    def test_a_tools_lock_is_tooling_scope(self) -> None:
        (self.root / "ci" / "licences.toml").write_text(textwrap.dedent("""\
            [[python]]
            package = "pyyaml"
            version = "6.0.3"
            spdx = "MIT"
            metadata = "MIT"

            [[exception]]
            ecosystem = "npm"
            package = "rechoir"
            version = "0.6.2"
            licence = "MIT"
            reason = "legacy"
            scope = "dev-only"
            decided = "2026-11-05"
            decided_by = "operator"
            """))
        path = self.root / "tools/oracle/package-lock.json"
        data = json.loads(path.read_text())
        data["packages"]["node_modules/rechoir"] = {
            "version": "0.6.2", "license": "MIT"}
        path.write_text(json.dumps(data))
        problems = L.scope_problems()
        self.assertTrue(any(
            "rechoir" in problem and "false" in problem for problem in problems),
            problems)
        text = (self.root / "ci" / "licences.toml").read_text().replace(
            'scope = "dev-only"', 'scope = "tool"')
        (self.root / "ci" / "licences.toml").write_text(text)
        self.assertEqual(L.scope_problems(), [])

    def test_python_rows_must_cover_the_lock_and_be_allowed(self) -> None:
        problems = L.python_problems(L.allowlist())
        self.assertEqual(problems, [])
        text = (self.root / "ci" / "licences.toml").read_text().replace(
            'spdx = "MIT"', 'spdx = "GPL-3.0-only"', 1)
        (self.root / "ci" / "licences.toml").write_text(text)
        problems = L.python_problems(L.allowlist())
        self.assertTrue(any("GPL-3.0-only" in p for p in problems))
        (self.root / "ci" / "licences.toml").write_text("")
        problems = L.python_problems(L.allowlist())
        self.assertTrue(any("has no licence row" in p for p in problems))
        self.assertFalse(any("ocelli-tooling" in p for p in problems))


def _authorised(**extra: object) -> dict:
    row = {
        "licence": "MIT",
        "reason": "recorded",
        "scope": "tool",
        "decided": "2026-11-05",
        "decided_by": "lead",
    }
    row.update(extra)
    return row


class WheelBytes(unittest.TestCase):
    def test_empty_marker_and_library_rules(self) -> None:
        self.assertTrue(L.licence_bytes_problems("a/LICENSE", b"", None))
        self.assertEqual(
            L.licence_bytes_problems(
                "a/LICENSE", b"", _authorised(empty=True)), [])
        marked = L.licence_bytes_problems(
            "a/LICENSE", b"see GPLv2\n", None)
        self.assertTrue(any("copyleft marker" in p for p in marked))
        recorded = L.licence_bytes_problems(
            "a/LICENSE-lzf", b"see GPLv2\n",
            _authorised(markers=["GPLv2"], licence="BSD-2-Clause",
                        reason="the alternative is not taken",
                        spdx="GPL-3.0-only", note="unrelated"))
        self.assertEqual(recorded, [])
        # spdx and note can match while licence and reason do not. The check
        # reads the fields the waiver rule requires, so the matching pair
        # does not rescue the row.
        diverged = L.licence_bytes_problems(
            "a/LICENSE-lzf", b"see GPLv2\n",
            _authorised(markers=["GPLv2"], spdx="BSD-2-Clause",
                        note="the alternative is not taken",
                        licence="MIT",
                        reason="the alternative is not taken"))
        self.assertTrue(any("GPLv2" in problem for problem in diverged), diverged)
        silent_reason = L.licence_bytes_problems(
            "a/LICENSE-lzf", b"see GPLv2\n",
            _authorised(markers=["GPLv2"], licence="BSD-2-Clause",
                        reason="recorded", spdx="BSD-2-Clause",
                        note="the alternative is not taken"))
        self.assertTrue(any("GPLv2" in problem for problem in silent_reason),
                        silent_reason)

    def test_the_placeholder_licence_pairs_only_with_an_empty_file(self) -> None:
        empty = _authorised(
            package="imagecodecs", version="2026.10.10",
            path="imagecodecs/licenses/LICENSE-heif",
            empty=True, licence=L.PLACEHOLDER_LICENCE)
        self.assertEqual(L.licence_file_waiver_problems([empty]), [])
        claimed = dict(empty, licence="BSD-3-Clause")
        problems = L.licence_file_waiver_problems([claimed])
        self.assertTrue(any(
            "is valid only on an empty file" in problem for problem in problems),
            problems)
        marker = _authorised(
            package="imagecodecs", version="2026.10.10",
            path="imagecodecs/licenses/LICENSE-lzf",
            markers=["GPLv2"], licence=L.PLACEHOLDER_LICENCE)
        problems = L.licence_file_waiver_problems([marker])
        self.assertTrue(any(
            "is valid only on an empty file" in problem for problem in problems),
            problems)

    def test_a_lead_waiver_names_an_allowlisted_expression(self) -> None:
        base = _authorised(
            package="et-xmlfile", version="2.0.0",
            path="et_xmlfile-2.0.0.dist-info/LICENCE.python",
            markers=["GNU General Public License"], licence="Python-2.0")
        self.assertEqual(L.licence_file_waiver_problems([base]), [])
        copyleft = dict(base, licence="GPL-3.0-only")
        problems = L.licence_file_waiver_problems([copyleft])
        self.assertTrue(any(
            "allowlisted expression a lead may waive" in problem
            for problem in problems), problems)
        self.assertFalse(any(
            "parseable SPDX" in problem for problem in problems), problems)
        conjunction = dict(base, licence="MIT AND GPL-3.0-only")
        problems = L.licence_file_waiver_problems([conjunction])
        self.assertTrue(any(
            "allowlisted expression a lead may waive" in problem
            for problem in problems), problems)
        # A lead may not record text that offers a copyleft licence even as
        # an alternative. That is the operator's decision, as lzf is.
        disjunction = dict(base, licence="MIT OR GPL-3.0-only")
        problems = L.licence_file_waiver_problems([disjunction])
        self.assertTrue(any(
            "allowlisted expression a lead may waive" in problem
            for problem in problems), problems)
        permissive = dict(base, licence="MIT OR Apache-2.0")
        self.assertEqual(L.licence_file_waiver_problems([permissive]), [])
        grouped = dict(base, licence="(MIT OR Apache-2.0) AND GPL-3.0-only")
        problems = L.licence_file_waiver_problems([grouped])
        self.assertTrue(any(
            "allowlisted expression a lead may waive" in problem
            for problem in problems), problems)
        other = dict(base, decided_by="reviewer", licence="GPL-3.0-only")
        problems = L.licence_file_waiver_problems([other])
        self.assertTrue(any(
            "allowlisted expression a lead may waive" in problem
            for problem in problems), problems)
        placeholder = _authorised(
            package="imagecodecs", version="2026.10.10",
            path="imagecodecs/licenses/LICENSE-heif",
            empty=True, licence=L.PLACEHOLDER_LICENCE)
        self.assertEqual(L.licence_file_waiver_problems([placeholder]), [])

    def test_an_operator_waiver_may_name_any_parseable_expression(self) -> None:
        base = _authorised(
            package="imagecodecs", version="2026.10.10",
            path="imagecodecs/licenses/LICENSE-lzf",
            markers=["GPLv2"], licence="GPL-3.0-only",
            decided_by="operator",
            reason="the alternative is not taken")
        self.assertEqual(L.licence_file_waiver_problems([base]), [])
        compound = dict(base, licence="GPL-3.0-or-later WITH GCC-exception-3.1")
        self.assertEqual(L.licence_file_waiver_problems([compound]), [])
        disjunction = dict(base, licence="MIT OR GPL-3.0-only")
        self.assertEqual(L.licence_file_waiver_problems([disjunction]), [])
        broken = dict(base, licence="SEE LICENSE IN FILE")
        problems = L.licence_file_waiver_problems([broken])
        self.assertTrue(any(
            "is not a parseable SPDX expression" in problem
            for problem in problems), problems)
        self.assertFalse(any(
            "a lead may waive" in problem for problem in problems), problems)
        lowercase = dict(base, licence="MIT or Apache-2.0")
        problems = L.licence_file_waiver_problems([lowercase])
        self.assertTrue(any(
            "is not a parseable SPDX expression" in problem
            for problem in problems), problems)
        placeholder = dict(
            base, markers=[], empty=True, licence=L.PLACEHOLDER_LICENCE)
        self.assertEqual(L.licence_file_waiver_problems([placeholder]), [])

    def test_a_bare_waiver_is_refused(self) -> None:
        row = {
            "package": "pydicom",
            "version": "3.0.2",
            "path": "pydicom-3.0.2.dist-info/licenses/LICENSE",
            "markers": ["GNU General Public License"],
        }
        problems = L.licence_file_waiver_problems([row])
        for field in L.EXCEPTION_FIELDS:
            self.assertTrue(
                any(f"missing {field}" in problem for problem in problems),
                problems)
        scanned = L.licence_bytes_problems(
            row["path"], b"GNU General Public License\n", row)
        self.assertTrue(any("copyleft marker" in problem for problem in scanned),
                        scanned)
        extra = L.bundle_list_problems(
            ["pkg/.dylibs/extra.dylib"], "darwin-arm64", set())
        self.assertTrue(any("not on the recorded list" in p for p in extra))
        self.assertEqual(
            L.bundle_list_problems(
                ["pkg/.dylibs/libz.dylib"], "darwin-arm64",
                {"pkg/.dylibs/libz.dylib"}),
            [])
        missing = L.bundle_list_problems(["pkg.libs/libz.so"], "freebsd-x86_64", None)
        self.assertTrue(any("no recorded bundled-library list" in p for p in missing))


class SyntheticWheel(unittest.TestCase):
    def setUp(self) -> None:
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        self.root = Path(self.directory.name)
        self._patch = patch.object(L, "ROOT", self.root)
        self._patch.start()
        self.addCleanup(self._patch.stop)
        (self.root / "uv.lock").write_text(textwrap.dedent("""\
            version = 1
            [[package]]
            name = "pyyaml"
            version = "6.0.3"
            """))
        (self.root / "ci").mkdir()
        (self.root / "ci" / "licences.toml").write_text(textwrap.dedent("""\
            [[python]]
            package = "pyyaml"
            version = "6.0.3"
            spdx = "MIT"
            metadata = "MIT"

            [bundle.darwin-arm64.pyyaml]
            libs = []
            """))
        self.site = self.root / "site-packages"
        self.dist = self.site / "pyyaml-6.0.3.dist-info"
        folder = self.dist / "licenses"
        folder.mkdir(parents=True)
        (self.dist / "METADATA").write_text(
            "Metadata-Version: 2.1\nName: pyyaml\nVersion: 6.0.3\nLicense: MIT\n")
        (folder / "LICENSE").write_text("MIT License\n")

    def test_a_clean_tree_is_quiet(self) -> None:
        self.assertEqual(L.installed_problems(self.site, "darwin", "arm64"), [])

    def test_a_marker_and_a_bundled_library_are_refused(self) -> None:
        (self.dist / "licenses" / "LICENSE").write_text(
            "GNU General Public License\n")
        libs = self.site / "pyyaml.libs"
        libs.mkdir()
        (libs / "libextra.so").write_bytes(b"x")
        problems = L.installed_problems(self.site, "darwin", "arm64")
        self.assertTrue(any("copyleft marker" in p for p in problems), problems)
        self.assertTrue(
            any("not on the recorded list" in p for p in problems), problems)

    def test_a_waiver_applies_only_at_its_own_version(self) -> None:
        (self.dist / "licenses" / "LICENSE").write_text("see GPLv2\n")
        (self.root / "ci" / "licences.toml").write_text(textwrap.dedent("""\
            [[python]]
            package = "pyyaml"
            version = "6.0.3"
            spdx = "MIT"
            metadata = "MIT"

            [[licence_file]]
            package = "pyyaml"
            version = "6.0.3"
            path = "pyyaml-6.0.3.dist-info/licenses/LICENSE"
            markers = ["GPLv2"]
            spdx = "BSD-2-Clause"
            licence = "BSD-2-Clause"
            reason = "the alternative is not taken"
            scope = "tool"
            decided = "2026-11-05"
            decided_by = "lead"
            note = "a different sentence"

            [bundle.darwin-arm64.pyyaml]
            libs = []
            """))
        self.assertEqual(L.installed_problems(self.site, "darwin", "arm64"), [])
        text = (self.root / "ci" / "licences.toml").read_text().replace(
            'version = "6.0.3"\npath =', 'version = "1999.0.0"\npath =', 1)
        (self.root / "ci" / "licences.toml").write_text(text)
        problems = L.installed_problems(self.site, "darwin", "arm64")
        self.assertTrue(any("copyleft marker" in problem for problem in problems),
                        problems)

    def test_a_dist_info_root_licence_is_scanned(self) -> None:
        (self.dist / "LICENCE.rst").write_text(
            "GNU General Public License version 3\n")
        problems = L.installed_problems(self.site, "darwin", "arm64")
        self.assertTrue(any(
            "LICENCE.rst" in problem and "copyleft marker" in problem
            for problem in problems), problems)


class WorkspaceLicence(unittest.TestCase):
    def test_a_comment_does_not_inherit_the_workspace_licence(self) -> None:
        self.assertFalse(L.inherits_workspace_licence(
            '[package]\nlicense = "MIT" # was license.workspace = true\n'))
        self.assertTrue(L.inherits_workspace_licence(
            "[package]\nlicense.workspace = true\n"))


class RealTree(unittest.TestCase):
    def test_notices_and_holder_match_the_tree(self) -> None:
        self.assertEqual(L.notices_problems(), [])
        self.assertEqual(L.holder_problems(), [])
        self.assertEqual(L.scope_problems(), [])
        self.assertEqual(L.licence_file_waiver_problems(), [])
        self.assertEqual(L.stale_problems(), [])
        self.assertEqual(L.python_problems(L.allowlist()), [])
        locked = dict(L.uv_packages())
        for row in L.licence_file_rows():
            self.assertEqual(
                locked.get(str(row.get("package"))), str(row.get("version")),
                row)


# The four licence names and the two excluded names are the plan's file rule.
# The elected texts are the plan's left-most allowlisted disjunct, not a run
# of the generator.
_PIN_TEXTS = {
    "mit": b"MIT-STANDARD\nCopyright (c) <copyright-holder>\n",
    "apache-2.0": (
        b"APACHE-STANDARD\nCopyright [yyyy] [name of copyright owner]\n"),
    "zlib": b"ZLIB-STANDARD\nCopyright (c) <copyright-holder>\n",
}
_PIN_ALLOW = {"mit", "apache-2.0", "zlib", "bsd-3-clause"}
_NO_FILE = (
    "The published crate carries no licence file. "
    "The text below is the standard text of the licence it declares."
)
_STD_BEGIN = b"-----BEGIN RUST STANDARD LIBRARY NOTICE-----\n"
_STD_END = b"-----END RUST STANDARD LIBRARY NOTICE-----"
_STDLIB_SHA256 = (
    "0a65bb747c49c7bb816cbc7188319bd6e4e8d08091c1190b8a3c0971c47968ed"
)


def _notice(name, version, expression, files=(), authors=("Ann Author <ann@example.com>",),
           repository="", notice="packaged", earlier=(), commit="",
           pin_repository="", earlier_commit="", earlier_repository=""):
    return L.CrateNotice(
        name=name,
        version=version,
        source="crates.io",
        expression=expression,
        authors=authors,
        files=files,
        repository=repository,
        notice=notice,
        earlier=earlier,
        commit=commit,
        pin_repository=pin_repository,
        earlier_commit=earlier_commit,
        earlier_repository=earlier_repository,
    )


def _render(crates, std=b"<std-notice>"):
    return L.render_notices(list(crates), _PIN_TEXTS, std, "1.97.1", _PIN_ALLOW)


class Binaries(unittest.TestCase):
    def test_binaries_collects_licence_files(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            crate = Path(tmp)
            (crate / "LICENSE-MIT").write_bytes(b"mit\n")
            (crate / "license-apache-2.0").write_bytes(b"apache\n")
            (crate / "NOTICE").write_bytes(b"notice\n")
            (crate / "LICENSES").mkdir()
            (crate / "LICENSES" / "Zlib.txt").write_bytes(b"zlib\n")
            (crate / "README.md").write_text("readme\n", encoding="utf-8")
            (crate / "src").mkdir()
            (crate / "src" / "lib.rs").write_text("fn main() {}\n", encoding="utf-8")
            found = [name for name, _blob in L.collect_licence_files(crate, None)]
        self.assertEqual(
            set(found),
            {"LICENSE-MIT", "license-apache-2.0", "NOTICE", "LICENSES/Zlib.txt"},
        )
        self.assertNotIn("README.md", found)
        self.assertNotIn("src/lib.rs", found)

    def test_binaries_elects_the_left_most_allowlisted_disjunct(self) -> None:
        zlib = _render([_notice("widget", "1.2.3", "Zlib OR Apache-2.0 OR MIT")])
        self.assertIn(b"ZLIB-STANDARD\n", zlib)
        self.assertNotIn(b"APACHE-STANDARD", zlib)
        self.assertNotIn(b"MIT-STANDARD", zlib)
        self.assertIn(b"authors: Ann Author <ann@example.com>", zlib)
        self.assertIn(_NO_FILE.encode(), zlib)

        legacy = _render([_notice("widget", "1.2.3", "MIT/Apache-2.0")])
        self.assertIn(b"MIT-STANDARD\n", legacy)
        self.assertNotIn(b"APACHE-STANDARD", legacy)

        chosen = _render([_notice("widget", "1.2.3", "GPL-3.0-only OR MIT")])
        self.assertIn(b"MIT-STANDARD\n", chosen)
        self.assertIn(b"expression: GPL-3.0-only OR MIT\n", chosen)
        self.assertNotIn(b"carrier: widget 1.2.3 GPL-3.0-only", chosen)

    def test_binaries_refuses_an_identifier_with_no_pinned_text(self) -> None:
        with self.assertRaises(L.BinariesError) as caught:
            _render([_notice("widget", "1.2.3", "BSD-3-Clause")])
        message = str(caught.exception)
        self.assertIn("widget", message)
        self.assertIn("1.2.3", message)
        self.assertIn("BSD-3-Clause", message)

    def test_a_shipped_file_is_kept_and_line_endings_become_lf(self) -> None:
        # CRLF and a lone CR each become one LF. No other byte changes.
        raw = b"line-a\r\nline-b\rline-c\n"
        blob = _render([_notice(
            "widget", "1.2.3", "MIT", files=(("LICENSE", raw),))])
        self.assertIn(b"line-a\nline-b\nline-c\n", blob)
        self.assertNotIn(b"\r", blob)
        self.assertNotIn(b"MIT-STANDARD", blob)
        self.assertNotIn(_NO_FILE.encode(), blob)

    def test_identical_texts_are_emitted_once_in_index_order(self) -> None:
        later = _notice("b", "1.0.0", "MIT", files=(("LICENSE", b"same\r\n"),))
        earlier = _notice("a", "1.0.0", "MIT", files=(("LICENSE", b"same\n"),))
        blob = _render([later, earlier])
        self.assertEqual(blob.count(b"same\n"), 1)
        self.assertLess(blob.find(b"name: a\n"), blob.find(b"name: b\n"))
        self.assertLess(blob.find(b"carrier: a 1.0.0 LICENSE"),
                        blob.find(b"carrier: b 1.0.0 LICENSE"))

    def test_a_version_bump_changes_the_output(self) -> None:
        first = _render([_notice("widget", "1.2.3", "MIT")])
        second = _render([_notice("widget", "1.2.4", "MIT")])
        self.assertNotEqual(first, second)

    def test_two_renders_match_and_leak_no_local_path(self) -> None:
        first = _render([_notice("widget", "1.2.3", "MIT")])
        second = _render([_notice("widget", "1.2.3", "MIT")])
        self.assertEqual(first, second)
        self.assertNotIn(b"/Users/", first)
        self.assertNotIn(b"/home/", first)
        self.assertNotIn(b".cargo/registry", first)
        self.assertNotIn(b"\r", first)

    def test_invalid_utf8_is_refused_naming_the_file(self) -> None:
        with self.assertRaises(L.BinariesError) as caught:
            _render([_notice(
                "widget", "1.2.3", "MIT", files=(("LICENSE", b"\xff"),))])
        self.assertIn("LICENSE", str(caught.exception))

    def test_a_workspace_member_is_absent_from_the_render(self) -> None:
        member = _notice("ocelli-core", "0.1.0", "MIT")
        other = _notice("widget", "1.2.3", "MIT")
        blob = L.render_notices(
            [member, other], _PIN_TEXTS, b"<std-notice>", "1.97.1",
            _PIN_ALLOW, skip_names={"ocelli-core"})
        text = blob.decode("utf-8")
        self.assertNotIn("ocelli-core", text)
        self.assertNotIn("Tensorbee", text)
        self.assertIn("name: widget\n", text)

    def test_the_standard_library_section_is_the_pinned_bytes(self) -> None:
        pinned = (REPO / "ci/notices/rust-std/COPYRIGHT-library.html").read_bytes()
        self.assertEqual(hashlib.sha256(pinned).hexdigest(), _STDLIB_SHA256)
        blob = _render([_notice("widget", "1.2.3", "MIT")], std=pinned)
        start = blob.find(_STD_BEGIN)
        stop = blob.find(_STD_END)
        self.assertGreaterEqual(start, 0)
        self.assertGreater(stop, start)
        self.assertEqual(blob[start + len(_STD_BEGIN):stop], pinned)

    def test_a_crates_io_source_drops_the_registry_path(self) -> None:
        self.assertEqual(L.source_label({
            "name": "adler2",
            "source": "registry+https://github.com/rust-lang/crates.io-index",
            "manifest_path": "/Users/someone/.cargo/registry/src/adler2-1.0.0/Cargo.toml",
        }), "crates.io")

    def test_a_path_inside_the_repository_is_relative(self) -> None:
        manifest = REPO / "vendor/openjph-core-0.1.0/Cargo.toml"
        self.assertEqual(L.source_label({
            "name": "openjph-core",
            "source": None,
            "manifest_path": str(manifest),
        }), "vendor/openjph-core-0.1.0")

    def test_a_path_outside_the_repository_is_refused(self) -> None:
        with self.assertRaises(L.BinariesError) as caught:
            L.source_label({
                "name": "elsewhere",
                "source": None,
                "manifest_path": "/tmp/elsewhere/Cargo.toml",
            })
        self.assertIn("elsewhere", str(caught.exception))

    def test_closure_lists_each_shipped_crate_once(self) -> None:
        records, members = L._rust_shipped()
        third = [package for ident, package in records.items()
                 if ident not in members]
        # Measured on this tree with the tool's own walk: 159. The render
        # half is a cargo tree walk at the shipped render build's own
        # feature set and target, the way the decode half already walks, so
        # a dev-dependency's feature unification in cargo metadata's resolve
        # cannot add a crate that is not built. The previous literal 161
        # counted zlib-rs 0.6.7 and termcolor 1.4.1, which the metadata
        # walk's unified resolve named but no shipped graph compiles.
        self.assertEqual(len(third), 159)
        blob = L.generate_third_party_licenses()
        text = blob.decode("utf-8")
        names = []
        versions = []
        for line in text.splitlines():
            if line.startswith("name: "):
                names.append(line.removeprefix("name: "))
            elif line.startswith("version: "):
                versions.append(line.removeprefix("version: "))
        got = list(zip(names, versions, strict=True))
        expected = sorted(
            (str(package["name"]), str(package["version"]))
            for package in third)
        self.assertEqual(got, expected)
        self.assertNotIn("proptest", names)
        self.assertNotIn("Tensorbee", text)
        # cargo metadata lists every workspace member. The closure record map
        # holds only the crates the shipped entry points reach.
        workspace = {
            str(records[ident]["name"])
            for ident in members if ident in records
        }
        self.assertTrue(workspace)
        for name in workspace:
            self.assertNotIn(f"name: {name}\n", text)
        self.assertFalse(any(name.startswith("ocelli-") for name in names))
        self.assertNotIn(b"/Users/", blob)
        self.assertNotIn(b"/home/", blob)
        self.assertNotIn(b".cargo/registry", blob)
        self.assertNotIn(b"\r", blob)

    def test_the_closure_includes_the_decode_module(self) -> None:
        # packages/wasm/scripts/stage.mjs ships two wasm modules: the render
        # module and the decode module. The decode module is built by
        # bin/ocelli.sh wasm-decode with --no-default-features --features
        # decode-worker, so the crates only that feature activates are in the
        # shipped closure too. jxl-oxide and alloc-stdlib ride the decode
        # graph and no shipped graph before F-202 slice L.
        records, members = L._rust_shipped()
        names = {str(package["name"]) for ident, package in records.items()
                 if ident not in members}
        self.assertIn("jxl-oxide", names)
        self.assertIn("alloc-stdlib", names)

    def test_the_decode_walk_uses_the_shipped_build_command(self) -> None:
        # The decode walk resolves the feature set the shipped build uses,
        # read from the two build scripts, not from this module. The
        # wasm-decode arm of bin/ocelli.sh is parsed for its cargo flags and
        # compared with the walk's, so a feature or a target the shipped
        # build gains that the walk does not resolve goes red here. The
        # feature set is collected from every cargo spelling, so a second
        # --features, the -F short form or --all-features goes red too. A
        # substring match cannot do that.
        stage = (REPO / "packages/wasm/scripts/stage.mjs").read_text(
            encoding="utf-8")
        self.assertIn('for (const command of ["wasm", "wasm-decode"])', stage)
        shell = (REPO / "bin/ocelli.sh").read_text(encoding="utf-8")
        arm = _case_arm(shell, "wasm-decode")
        tail = _cargo_tail(arm)
        command = L.DECODE_TREE_COMMAND
        # wasm-pack builds for wasm32-unknown-unknown unless the cargo tail
        # names another triple. The arm names none, so its target is that
        # default, and the walk's --target must equal it.
        arm_target = _flag_value(tail, "--target") or "wasm32-unknown-unknown"
        self.assertEqual(arm_target, _flag_value(command, "--target"))
        self.assertNotIn("--all-features", tail.split())
        self.assertNotIn("--all-features", command)
        self.assertEqual(_feature_set(tail), _feature_set(command))
        self.assertEqual(_feature_set(tail), {"decode-worker"})
        self.assertIn("--no-default-features", tail.split())
        self.assertIn("--no-default-features", command)
        # The walk keeps build edges, the same kinds the native walk keeps,
        # so a decode-only build dependency cannot leave the closure while
        # the gates stay green.
        self.assertEqual(_flag_value(command, "-e"),
                         _flag_value(L.NATIVE_TREE_COMMAND, "-e"))

    def test_the_render_walk_uses_the_shipped_build_command(self) -> None:
        # The render walk resolves the feature set the shipped render build
        # uses, read from the build script, not from this module. The wasm
        # arm of bin/ocelli.sh is parsed for its cargo flags and compared
        # with the walk's, so a feature or a target the shipped render build
        # gains that the walk does not resolve goes red here. The render
        # build is the default build: the arm must carry no feature spelling
        # at all and no --no-default-features, and the walk must resolve the
        # default feature set the same way.
        stage = (REPO / "packages/wasm/scripts/stage.mjs").read_text(
            encoding="utf-8")
        self.assertIn('for (const command of ["wasm", "wasm-decode"])', stage)
        shell = (REPO / "bin/ocelli.sh").read_text(encoding="utf-8")
        arm = _case_arm(shell, "wasm")
        tail = _cargo_tail(arm)
        command = L.RENDER_TREE_COMMAND
        # wasm-pack builds for wasm32-unknown-unknown unless the cargo tail
        # names another triple. The arm names none, so its target is that
        # default, and the walk's --target must equal it.
        arm_target = _flag_value(tail, "--target") or "wasm32-unknown-unknown"
        self.assertEqual(arm_target, _flag_value(command, "--target"))
        self.assertNotIn("--all-features", tail.split())
        self.assertNotIn("--all-features", command)
        self.assertEqual(_feature_set(tail), set())
        self.assertEqual(_feature_set(command), set())
        self.assertNotIn("--no-default-features", tail.split())
        self.assertNotIn("--no-default-features", command)
        # The walk keeps build edges, the same kinds the native walk keeps,
        # so a render-only build dependency cannot leave the closure while
        # the gates stay green.
        self.assertEqual(_flag_value(command, "-e"),
                         _flag_value(L.NATIVE_TREE_COMMAND, "-e"))

    def test_a_metadata_only_crate_stays_out_of_the_render_closure(self) -> None:
        # A dev-dependency in any workspace member unifies its features into
        # ocelli-wasm's metadata node, and cargo metadata's unified resolve
        # can then name a crate no shipped graph compiles. The render half of
        # the closure therefore reads the shipped graph from cargo tree, the
        # way the decode and native halves already do, so a crate the unified
        # resolve knows but the tree walk does not name stays out of the
        # closure. The fixture plants such a crate: it is reachable from
        # ocelli-wasm's own node on a normal edge in the resolve, and the
        # faked tree walk does not list it.
        def package(ident: str, name: str, version: str) -> dict:
            return {"id": ident, "name": name, "version": version,
                    "source": None,
                    "manifest_path": f"/scratch/{name}/Cargo.toml"}

        wasm_id = "path+file:///scratch/ocelli-wasm#0.1.0"
        core_id = "path+file:///scratch/ocelli-core#0.1.0"
        sample_id = "registry+https://example.com#sample-crate@1.0.0"
        planted_id = "registry+https://example.com#planted-crate@9.9.9"
        normal = {"kind": None, "target": None}
        document = {
            "packages": [
                package(wasm_id, "ocelli-wasm", "0.1.0"),
                package(core_id, "ocelli-core", "0.1.0"),
                package(sample_id, "sample-crate", "1.0.0"),
                package(planted_id, "planted-crate", "9.9.9"),
            ],
            "resolve": {
                "nodes": [
                    {"id": wasm_id, "deps": [
                        {"pkg": core_id, "dep_kinds": [normal]},
                        {"pkg": sample_id, "dep_kinds": [normal]},
                        {"pkg": planted_id, "dep_kinds": [normal]},
                    ]},
                    {"id": core_id, "deps": []},
                    {"id": sample_id, "deps": []},
                    {"id": planted_id, "deps": []},
                ],
            },
            "workspace_members": [wasm_id],
        }

        def fake_tree_pairs(command, label: str) -> set[tuple[str, str]]:
            render = getattr(L, "RENDER_TREE_COMMAND", None)
            if render is not None and command == render:
                return {("ocelli-wasm", "0.1.0"),
                        ("sample-crate", "1.0.0")}
            return set()

        with patch.object(L, "_cargo_metadata", return_value=document), \
                patch.object(L, "_tree_pairs", fake_tree_pairs):
            records, members = L._rust_shipped()
        # The fixture is honest: the planted crate sits in the unified
        # resolve, reachable from ocelli-wasm's own node.
        nodes = {node["id"]: node for node in document["resolve"]["nodes"]}
        self.assertIn(
            planted_id,
            [dep["pkg"] for dep in nodes[wasm_id]["deps"]])
        names = {str(record["name"]) for ident, record in records.items()
                 if ident not in members}
        self.assertIn("sample-crate", names)
        self.assertNotIn("planted-crate", names)

    def test_a_missing_record_error_names_the_module(self) -> None:
        # The shared walk's ShippedClosureError carries the module label the
        # caller passed, the same way _tree_pairs' own failure message does,
        # so the reader can tell the render half from the decode half without
        # re-running the tool.
        for label in ("ocelli-wasm render", "ocelli-wasm decode"):
            with patch.object(L, "_tree_pairs",
                              return_value={("ghost-crate", "9.9.9")}), \
                    self.assertRaises(L.ShippedClosureError) as caught:
                L._wasm_shipped(L.RENDER_TREE_COMMAND, label, {})
            self.assertIn(label, str(caught.exception))

    def test_tracked_file_matches_regeneration(self) -> None:
        self.assertEqual(L.binaries_problems(), [])

    def test_a_changed_pin_byte_is_refused_by_the_binaries_gate(self) -> None:
        # The binaries entry point, not pinned_digest_problems on its own.
        # A template the closure does not embed still fails here.
        path = REPO / "ci/notices/spdx/MIT.txt"
        original = path.read_bytes()
        try:
            path.write_bytes(original + b"\n")
            problems = L.binaries_problems()
        finally:
            path.write_bytes(original)
        self.assertTrue(any(
            "ci/notices/spdx/MIT.txt" in problem and "sha256" in problem
            for problem in problems), problems)
        self.assertEqual(L.pinned_digest_problems(), [])

    def test_a_template_that_names_another_holder_is_refused(self) -> None:
        foreign = (
            b"Copyright (C) 1995-2022 Jean-loup Gailly and Mark Adler\n"
            b"jloup@gzip.org\n"
            b"Permission is granted.\n"
        )
        pins = dict(_PIN_TEXTS)
        pins["zlib"] = foreign
        with self.assertRaises(L.BinariesError) as caught:
            L.render_notices(
                [_notice("widget", "1.2.3", "Zlib")], pins, b"<std>",
                "1.97.1", _PIN_ALLOW)
        self.assertIn("names another project's holder", str(caught.exception))
        self.assertIn("zlib", str(caught.exception))

    def test_an_unfilled_placeholder_in_the_output_is_refused(self) -> None:
        pins = dict(_PIN_TEXTS)
        pins["mit"] = (
            b"Copyright (c) <copyright-holder>\n"
            b"See [year] [fullname] below.\n"
        )
        with self.assertRaises(L.BinariesError) as caught:
            L.render_notices(
                [_notice("widget", "1.2.3", "MIT")], pins, b"<std>",
                "1.97.1", _PIN_ALLOW)
        self.assertIn("unfilled placeholder", str(caught.exception))

    def test_a_template_fallback_names_declared_authors_or_the_crate(self) -> None:
        named = _render([_notice("widget", "1.2.3", "MIT")])
        self.assertIn(b"Copyright (c) Ann Author <ann@example.com>", named)
        self.assertNotIn(b"<copyright-holder>", named)
        self.assertNotIn(b"[year]", named)
        self.assertNotIn(b"[fullname]", named)
        apache = _render([_notice("widget", "1.2.3", "Apache-2.0")])
        self.assertIn(b"authors: Ann Author <ann@example.com>", apache)
        self.assertIn(b"Copyright [yyyy] [name of copyright owner]", apache)
        self.assertNotIn(b"Copyright (c) Ann Author", apache)
        self.assertIn(_NO_FILE.encode(), apache)
        published = (REPO / "ci/notices/spdx/Apache-2.0.txt").read_bytes()
        self.assertEqual(
            L.fill_copyright(published, "Ann Author <ann@example.com>"),
            published)
        empty = _render([_notice(
            "widget", "1.2.3", "Zlib", authors=(),
            repository="https://example.com/widget")])
        self.assertIn(
            b"Copyright (c) the widget authors (https://example.com/widget)",
            empty)
        self.assertNotIn(b"<copyright-holder>", empty)

    def test_a_no_file_crate_without_a_pin_or_fallback_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "Cargo.toml").write_text(
                "[package]\nname = \"widget-not-pinned\"\n", encoding="utf-8")
            with self.assertRaises(L.BinariesError) as caught:
                L.crate_from_package({
                    "name": "widget-not-pinned",
                    "version": "9.9.9",
                    "license": "MIT",
                    "authors": [],
                    "repository": "https://example.com/widget",
                    "manifest_path": str(root / "Cargo.toml"),
                    "source": "registry+https://github.com/rust-lang/crates.io-index",
                })
        self.assertIn("widget-not-pinned", str(caught.exception))
        self.assertIn("no pinned upstream notice", str(caught.exception))
        self.assertIn("no recorded fallback", str(caught.exception))

    def test_a_recorded_fallback_uses_the_template(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "Cargo.toml").write_text("x\n", encoding="utf-8")
            package = {
                "name": "widget-fallback",
                "version": "1.2.3",
                "license": "MIT",
                "authors": [],
                "repository": "https://example.com/widget",
                "manifest_path": str(root / "Cargo.toml"),
                "source": "registry+https://github.com/rust-lang/crates.io-index",
            }
            with patch.object(
                    L, "fallback_reasons",
                    return_value={("widget-fallback", "1.2.3"):
                                  "upstream repository carries no licence file"}):
                notice = L.crate_from_package(package)
        self.assertEqual(notice.notice, "template")
        self.assertEqual(notice.files, ())
        blob = L.render_notices(
            [notice], _PIN_TEXTS, b"<std>", "1.97.1", _PIN_ALLOW)
        self.assertIn(
            b"the widget-fallback authors (https://example.com/widget)", blob)
        self.assertIn(L._NO_FILE_SENTENCE.encode(), blob)

    def test_upstream_notice_is_the_pinned_file(self) -> None:
        notice = _notice(
            "widget", "1.2.3", "MIT",
            files=(("LICENSE-MIT.txt", b"Copyright 2026 Mads Marquart\n"),),
            authors=(), notice="upstream")
        blob = _render([notice])
        self.assertIn(b"Copyright 2026 Mads Marquart\n", blob)
        self.assertIn(L._UPSTREAM_SENTENCE.encode(), blob)
        self.assertNotIn(b"MIT-STANDARD", blob)
        self.assertNotIn(b"Jean-loup", blob)

    def test_a_statement_notice_is_the_file_then_the_template(self) -> None:
        repo = "https://github.com/acme/widget"
        published = "a" * 40
        plain = _notice(
            "widget", "1.2.3", "Zlib",
            files=(("LICENSE.md", b"statement only\n"),),
            authors=("Mads Marquart <mads@marquart.dk>",),
            notice="statement",
            pin_repository=repo,
            commit=published)
        plain_blob = _render([plain]).decode("utf-8")
        plain_sentence = L.statement_sentence(repo, published, "LICENSE.md")
        self.assertIn(plain_sentence, plain_blob)
        self.assertIn(repo, plain_blob)
        self.assertIn(published, plain_blob)
        self.assertNotIn("at that commit", plain_blob)
        self.assertNotIn("licence file from its repository", plain_blob)
        self.assertLess(
            plain_blob.find("statement only"),
            plain_blob.find("Copyright (c) Mads Marquart <mads@marquart.dk>"))
        earlier_commit = "b" * 40
        earlier = _notice(
            "widget", "1.2.3", "MIT",
            files=(("LICENSE.md", b"statement only\n"),),
            authors=(),
            repository="https://example.com/widget",
            notice="statement",
            pin_repository=repo,
            commit=published,
            earlier=(("LICENSE.txt", b"Copyright (c) Steven Sheldon\n"),),
            earlier_repository=repo,
            earlier_commit=earlier_commit)
        text = _render([earlier]).decode("utf-8")
        earlier_sentence = L.statement_sentence(
            repo, published, "LICENSE.md", repo, earlier_commit, "LICENSE.txt")
        self.assertIn(earlier_sentence, text)
        self.assertIn(earlier_commit, text)
        self.assertNotIn("cfb19922", text)
        self.assertNotIn("at that commit", text)
        holder = text.find(
            "Copyright (c) the widget authors (https://example.com/widget)")
        self.assertLess(text.find("statement only"), holder)
        self.assertLess(holder, text.find("Copyright (c) Steven Sheldon"))
        self.assertNotIn("Copyright 2026", text)
        self.assertNotIn("licence file from its repository", text)
        with self.assertRaises(L.BinariesError) as caught:
            _render([_notice(
                "widget", "1.2.3", "MIT",
                files=(("LICENSE.md", b"statement only\n"),),
                notice="statement")])
        self.assertIn("statement names no repository or commit",
                      str(caught.exception))

    def test_the_objc2_family_is_absent_from_the_shipped_notices(self) -> None:
        """F-238, AC5. The shipped native graph compiles no objc2 crate, so
        the generated notices carry none of them.

        The pins and fallback reasons stay recorded in `sources.toml`. They
        are upstream facts that `verify-upstream` still re-fetches, and the
        crates leave the closure through the shipped feature set, not through
        the lockfile. The count beside the closure in
        `test_closure_lists_each_shipped_crate_once` moves for the same
        reason.
        """
        self.assertNotIn("not a grant",
                         (REPO / "ci/notices/sources.toml").read_text(
                             encoding="utf-8"))
        reasons = L.fallback_reasons()
        objc2 = (
            ("block2", "0.6.2"),
            ("objc2", "0.6.4"),
            ("objc2-encode", "4.1.0"),
            ("objc2-foundation", "0.3.2"),
            ("dispatch2", "0.3.1"),
            ("objc2-core-foundation", "0.3.2"),
            ("objc2-core-graphics", "0.3.2"),
            ("objc2-io-surface", "0.3.2"),
            ("objc2-metal", "0.3.2"),
            ("objc2-quartz-core", "0.3.2"),
        )
        for name, version in objc2:
            self.assertIn("no licence text", reasons[(name, version)])
        blob = L.generate_third_party_licenses()
        text = blob.decode("utf-8")
        for name, version in objc2:
            self.assertNotIn(f"carrier: {name} {version}", text)
            self.assertNotIn(f"name: {name}\n", text)
        self.assertNotIn("madsmtm/objc2", text)
        self.assertNotIn("derived from Apple SDKs", text)
        self.assertNotIn("Copyright (c) Steven Sheldon", text)
        # Whole-file guards that rode in the test this replaces and do not
        # belong to objc2 alone: the superseded commit, the superseded
        # sentence, the invented year, the zlib holder, and the unfilled
        # template placeholders.
        self.assertNotIn("cfb19922", text)
        self.assertNotIn("at that commit", text)
        self.assertNotIn("Copyright 2026 Mads Marquart", text)
        self.assertNotIn("Jean-loup Gailly", text)
        self.assertNotIn("[fullname]", text)
        self.assertNotIn("[year]", text)
        self.assertNotIn("<copyright-holder>", text)

    def test_the_archive_target_list_is_the_five_desktop_triples(self) -> None:
        # The native closure is the union over this named list, so a target
        # dropped from it takes that platform's crates out of the notices with
        # nothing else going red. Removing aarch64-apple-darwin leaves the
        # absence test above green, measured, because the arm64 and x86_64
        # Apple graphs hold the same crates today. The list is the decision,
        # and this pins it the way `shipped_native_check` pins its pair.
        self.assertEqual(
            L.NATIVE_ARCHIVE_TARGETS,
            ("aarch64-apple-darwin",
             "x86_64-apple-darwin",
             "x86_64-unknown-linux-gnu",
             "aarch64-unknown-linux-gnu",
             "x86_64-pc-windows-msvc"))

    def test_a_pin_from_another_commit_is_refused(self) -> None:
        published = "a" * 40
        other = "b" * 40
        rows = [{
            "name": "widget",
            "version": "1.0.0",
            "url": f"https://raw.githubusercontent.com/acme/widget/{other}/LICENSE",
        }]
        problems = L.published_commit_problems(
            rows, sha1_of=lambda _name, _version: published)
        self.assertEqual(problems, [
            "widget 1.0.0 pin URL commit "
            f"{other} differs from the published commit {published}"])
        self.assertEqual(L.published_commit_problems(), [])

    def test_a_missing_published_commit_is_refused_offline(self) -> None:
        rows = [{
            "name": "widget",
            "version": "1.0.0",
            "url": "https://raw.githubusercontent.com/acme/widget/"
                   + ("c" * 40) + "/LICENSE",
        }]
        with patch.object(L, "published_sha1", return_value=None):
            problems = L.published_commit_problems(rows)
        self.assertEqual(len(problems), 1)
        self.assertIn("differs from the published commit absent", problems[0])

    def test_a_tag_pin_is_accepted_when_unreachable_is_recorded(self) -> None:
        # The narrow tag rule. A pin URL may name a release tag instead of
        # the published commit only when the row records the published
        # commit as unreachable and its URL names that tag in the ref
        # position. The real case is the five dicom-* 0.10.0 crates, whose
        # published commits are unreachable upstream and which correspond
        # to the v0.10.0 tag. The rule reads the published commit to
        # require one, and never compares the tag URL with it.
        rows = [{
            "name": "widget",
            "version": "1.0.0",
            "url": "https://raw.githubusercontent.com/acme/widget/v1.0.0/LICENSE",
            "tag": "v1.0.0",
            "published_commit_unreachable": True,
        }]

        def published(_name, _version):
            return "a" * 40

        def repository(_name, _version):
            return "https://github.com/acme/widget"

        self.assertEqual(
            L.published_commit_problems(
                rows, sha1_of=published, repository_of=repository), [])
        # The ruling allows the tag to be the bare version too.
        bare = [dict(rows[0], tag="1.0.0",
                     url="https://raw.githubusercontent.com/acme/widget/"
                         "1.0.0/LICENSE")]
        self.assertEqual(
            L.published_commit_problems(
                bare, sha1_of=published, repository_of=repository), [])

    def test_a_tag_pin_without_the_unreachable_record_is_refused(self) -> None:
        # The refused case. A tag named while the published commit is
        # reachable, which is every tag row that does not record the
        # published commit as unreachable.
        rows = [{
            "name": "widget",
            "version": "1.0.0",
            "url": "https://raw.githubusercontent.com/acme/widget/v1.0.0/LICENSE",
            "tag": "v1.0.0",
        }]
        problems = L.published_commit_problems(
            rows, sha1_of=lambda _name, _version: "a" * 40)
        self.assertEqual(problems, [
            "widget 1.0.0 pin URL names tag v1.0.0 but does not record "
            "the published commit as unreachable"])

    def test_a_tag_pin_whose_url_names_another_tag_is_refused(self) -> None:
        rows = [{
            "name": "widget",
            "version": "1.0.0",
            "url": "https://raw.githubusercontent.com/acme/widget/v0.9.0/LICENSE",
            "tag": "v1.0.0",
            "published_commit_unreachable": True,
        }]
        self.assertEqual(L.published_commit_problems(rows), [
            "widget 1.0.0 pin URL does not name the recorded tag v1.0.0"])

    def _tag_row(self, url: str, tag: str, version: str = "1.0.0") -> dict:
        return {
            "name": "widget",
            "version": version,
            "url": url,
            "tag": tag,
            "published_commit_unreachable": True,
        }

    def test_a_tag_pin_whose_ref_is_a_branch_is_refused(self) -> None:
        # D1, probe P4's trigger. The ref segment is a branch, so the
        # pinned bytes are whatever the branch serves now. A tag naming
        # the branch is refused, and so is a tag recorded for the branch
        # under its own name.
        rows = [self._tag_row(
            "https://raw.githubusercontent.com/acme/widget/master/LICENSE",
            "v1.0.0")]
        self.assertEqual(L.published_commit_problems(rows), [
            "widget 1.0.0 pin URL does not name the recorded tag v1.0.0"])
        rows = [self._tag_row(
            "https://raw.githubusercontent.com/acme/widget/master/LICENSE",
            "master")]
        self.assertEqual(L.published_commit_problems(rows), [
            "widget 1.0.0 pin URL names tag master which does not name "
            "the crate version 1.0.0"])

    def test_a_tag_in_a_path_segment_does_not_name_the_tag(self) -> None:
        # D1, probe P5. The tag sits in the path, the ref is a branch.
        rows = [self._tag_row(
            "https://raw.githubusercontent.com/acme/widget/master/"
            "v1.0.0/LICENSE", "v1.0.0")]
        self.assertEqual(L.published_commit_problems(rows), [
            "widget 1.0.0 pin URL does not name the recorded tag v1.0.0"])

    def test_a_tag_pin_on_another_host_is_refused(self) -> None:
        # D1, probe P6. The commit rule requires raw.githubusercontent.com,
        # so a tag rule on another host is no exception to it.
        rows = [self._tag_row(
            "https://example.com/v1.0.0/LICENSE", "v1.0.0")]
        self.assertEqual(L.published_commit_problems(rows), [
            "widget 1.0.0 pin URL does not name the recorded tag v1.0.0"])

    def test_a_tag_for_another_version_is_refused(self) -> None:
        # D1, probe P11. The tag must name the crate's version, so the
        # v0.9.0 tag is no release tag of a 0.10.0 crate.
        rows = [self._tag_row(
            "https://raw.githubusercontent.com/acme/widget/v0.9.0/LICENSE",
            "v0.9.0", version="0.10.0")]
        self.assertEqual(L.published_commit_problems(rows), [
            "widget 0.10.0 pin URL names tag v0.9.0 which does not name "
            "the crate version 0.10.0"])

    def test_a_tag_must_name_the_version_exactly(self) -> None:
        # D1, probes N1, N2, N3, N5 and N8. The check is equality, never
        # a substring, so a tag that merely contains the version is a
        # refusal, and so is a branch-shaped name.
        repository = "https://github.com/acme/widget"
        for tag, version in (
                ("v10.10.0", "0.10.0"),
                ("0.10.0-dev", "0.10.0"),
                ("v0.10.0.1", "0.10.0"),
                ("dicom-ul-v0.10.0", "0.10.0"),
                ("v1.0.1", "1.0")):
            rows = [self._tag_row(
                "https://raw.githubusercontent.com/acme/widget/"
                f"{tag}/LICENSE", tag, version=version)]
            self.assertEqual(L.published_commit_problems(
                rows, sha1_of=lambda _name, _version: "a" * 40,
                repository_of=lambda _name, _version: repository), [
                f"widget {version} pin URL names tag {tag} which does not "
                f"name the crate version {version}"], tag)

    def test_a_tag_pin_must_sit_in_the_crate_repository(self) -> None:
        # D2, probe N7. The tag URL's owner and repo must equal the
        # repository field of the crate's registry Cargo.toml, so the
        # unreachability record is asked of the crate's own upstream and
        # a fork cannot answer for it.
        rows = [self._tag_row(
            "https://raw.githubusercontent.com/evil/fork/v1.0.0/LICENSE",
            "v1.0.0")]
        self.assertEqual(L.published_commit_problems(
            rows, sha1_of=lambda _name, _version: "a" * 40,
            repository_of=lambda _name, _version:
                "https://github.com/acme/widget"), [
            "widget 1.0.0 pin URL names tag v1.0.0 in evil/fork but the "
            "crate repository is acme/widget"])
        # A registry repository that is not a GitHub owner and repo
        # cannot bind the URL, so the exception is refused too.
        self.assertEqual(L.published_commit_problems(
            rows, sha1_of=lambda _name, _version: "a" * 40,
            repository_of=lambda _name, _version:
                "git@gitlab.com:acme/widget.git"), [
            "widget 1.0.0 pin URL names tag v1.0.0 but the crate "
            "repository is not a GitHub owner and repo"])

    def test_a_tag_pin_with_a_string_unreachable_flag_is_refused(self) -> None:
        # Probe P10. The record is the boolean true, not a string.
        rows = [self._tag_row(
            "https://raw.githubusercontent.com/acme/widget/v1.0.0/LICENSE",
            "v1.0.0")]
        rows[0]["published_commit_unreachable"] = "true"
        self.assertEqual(L.published_commit_problems(
            rows, sha1_of=lambda _name, _version: "a" * 40,
            repository_of=lambda _name, _version:
                "https://github.com/acme/widget"), [
            "widget 1.0.0 pin URL names tag v1.0.0 but does not record "
            "the published commit as unreachable"])

    def test_a_tag_row_without_a_published_commit_is_refused(self) -> None:
        # S1, probe P8. A crate with no published commit at all cannot
        # record one as unreachable, so the tag exception does not reach
        # it, offline and on the network.
        rows = [self._tag_row(
            "https://raw.githubusercontent.com/acme/widget/v1.0.0/LICENSE",
            "v1.0.0")]
        with patch.object(L, "published_sha1", return_value=None):
            self.assertEqual(L.published_commit_problems(
                rows, repository_of=lambda _name, _version:
                    "https://github.com/acme/widget"), [
                "widget 1.0.0 pin URL names tag v1.0.0 but no published "
                "commit is recorded for it"])
            self.assertEqual(L._unreachable_commit_problems(
                lambda _url: None, rows=rows), [
                "widget 1.0.0 pin URL names tag v1.0.0 but no published "
                "commit is recorded for it"])

    def test_verify_upstream_refuses_a_reachable_published_commit(self) -> None:
        # S1, probe P1, and D4. A crate whose published commit is
        # reachable must pin that commit. verify-upstream asks the GitHub
        # commits endpoint for the published commit object and refuses
        # when the endpoint answers. The probe runs inside
        # verify_upstream_problems, so removing that call turns this
        # test red.
        row = self._tag_row(
            "https://raw.githubusercontent.com/acme/widget/v1.0.0/LICENSE",
            "v1.0.0")
        published = "a" * 40
        commit_url = (f"https://api.github.com/repos/acme/widget/"
                      f"commits/{published}")
        asked: list[str] = []

        def fetch(url: str) -> bytes | None:
            asked.append(url)
            return b"reachable\n" if url == commit_url else None

        with patch.object(L, "published_sha1", return_value=published), \
                patch.object(L, "published_repository",
                             return_value="https://github.com/acme/widget"), \
                patch.object(L, "crate_pin_rows", return_value=[row]), \
                patch.object(L, "upstream_pin_rows", return_value=([], [])):
            problems = L.verify_upstream_problems(blob_at=fetch)
        self.assertEqual(asked, [commit_url])
        self.assertEqual(problems, [
            f"widget 1.0.0 published commit {published} is reachable, so "
            f"the pin must name the commit, not tag v1.0.0"])

    def test_the_network_half_probes_the_commit_object_not_a_file(self) -> None:
        # S1, probe N9. A reachable published commit that lacks the
        # pinned path is still reachable, so the network half asks the
        # commits endpoint for the commit object, never a file path. A
        # commit the endpoint cannot find is accepted, whatever a file
        # path at it would answer.
        row = self._tag_row(
            "https://raw.githubusercontent.com/acme/widget/v1.0.0/LICENSE",
            "v1.0.0")
        published = "a" * 40
        commit_url = (f"https://api.github.com/repos/acme/widget/"
                      f"commits/{published}")

        def absent_commit_present_file(url: str) -> bytes | None:
            return None if url == commit_url else b"file\n"

        with patch.object(L, "published_sha1", return_value=published), \
                patch.object(L, "published_repository",
                             return_value="https://github.com/acme/widget"), \
                patch.object(L, "crate_pin_rows", return_value=[row]):
            self.assertEqual(
                L._unreachable_commit_problems(absent_commit_present_file),
                [])

        def present_commit(_url: str) -> bytes | None:
            return b"commit object\n"

        with patch.object(L, "published_sha1", return_value=published), \
                patch.object(L, "published_repository",
                             return_value="https://github.com/acme/widget"), \
                patch.object(L, "crate_pin_rows", return_value=[row]):
            self.assertEqual(L._unreachable_commit_problems(present_commit), [
                f"widget 1.0.0 published commit {published} is reachable, "
                f"so the pin must name the commit, not tag v1.0.0"])

    def test_fetch_raw_pin_reads_404_and_422_as_absent(self) -> None:
        # The commits endpoint answers 404 for an unknown sha and 422
        # for a sha that names no commit object. Both mean the commit
        # is absent, so both are read as absent and not as an error.
        for code, url in (
                (404, "https://api.github.com/repos/acme/widget/commits/"
                      + ("a" * 40)),
                (422, "https://api.github.com/repos/acme/widget/commits/"
                      + ("b" * 40))):
            error = L.urllib.error.HTTPError(url, code, "refused", None,
                                             None)
            with patch.object(L.urllib.request, "urlopen",
                              side_effect=error):
                self.assertIsNone(L.fetch_raw_pin(url), code)
            error.close()

    def test_a_raw_pin_path_cannot_climb_out_of_its_ref(self) -> None:
        # D5, probe N6. A path with a .. segment resolves outside the
        # ref the URL names, so the pinned bytes are not fixed by the
        # URL. An empty segment and a percent escape are refused the
        # same way, for tag and commit URLs alike.
        repository = "https://github.com/acme/widget"
        for path in ("v1.0.0/../master/LICENSE", "v1.0.0//LICENSE",
                     "v1.0.0/%2e%2e/master/LICENSE"):
            rows = [self._tag_row(
                f"https://raw.githubusercontent.com/acme/widget/{path}",
                "v1.0.0")]
            problems = L.published_commit_problems(
                rows, sha1_of=lambda _name, _version: "a" * 40,
                repository_of=lambda _name, _version: repository)
            self.assertEqual(len(problems), 1, problems)
            self.assertIn("pin URL path", problems[0])
        # A commit URL is refused through the commit rule, because a
        # path that climbs out names no commit at all.
        rows = [{
            "name": "widget",
            "version": "1.0.0",
            "url": "https://raw.githubusercontent.com/acme/widget/"
                   + ("a" * 40) + "/../master/LICENSE",
        }]
        self.assertEqual(L.published_commit_problems(
            rows, sha1_of=lambda _name, _version: "a" * 40), [
            "widget 1.0.0 pin URL commit none differs from the published "
            "commit absent"])

    def test_an_earlier_tag_row_with_a_commit_url_is_compared(self) -> None:
        # D2, probe E1. On an earlier row a tag never bypasses the
        # claimed-commit comparison when the URL names a commit. The tag
        # exception is only for URLs that name no commit.
        claimed = "a" * 40
        other = "c" * 40
        row = {
            "name": "widget",
            "version": "1.0.0",
            "path": "ci/notices/crates/objc2-earlier/LICENSE.txt",
            "url": "https://raw.githubusercontent.com/acme/widget/"
                   + other + "/v1/LICENSE.txt",
            "sha256": "ab" * 32,
            "commit": claimed,
            "tag": "v1",
            "published_commit_unreachable": True,
        }
        problems = L.earlier_commit_problems(
            [row], blob_at=lambda _url: (_ for _ in ()).throw(
                AssertionError("fetched a commit the row does not claim")))
        self.assertEqual(problems, [
            "widget 1.0.0 earlier pin URL commit "
            f"{other} differs from the commit the row claims {claimed}"])

    def test_an_earlier_row_never_takes_the_tag_exception(self) -> None:
        # D3, probes E2, E3 and E4. The tag exception is only for
        # [[crate]] rows. An [[earlier]] row records no published
        # commit, so a tag URL is a refusal whatever the row claims,
        # and the shipped sentence cannot name a tag either.
        claimed = "a" * 40
        base = {
            "name": "widget",
            "version": "1.0.0",
            "path": "ci/notices/crates/objc2-earlier/LICENSE.txt",
            "url": "https://raw.githubusercontent.com/acme/widget/"
                   "v1.0.0/LICENSE.txt",
            "sha256": "ab" * 32,
            "commit": claimed,
            "tag": "v1.0.0",
            "published_commit_unreachable": True,
        }
        problems = L.earlier_commit_problems(
            [dict(base)], blob_at=lambda _url: (_ for _ in ()).throw(
                AssertionError("fetched a tag URL on an earlier row")))
        self.assertEqual(problems, [
            "widget 1.0.0 earlier pin URL commit none differs from the "
            f"commit the row claims {claimed}"])
        problems = L.earlier_commit_problems(
            [dict(base, version="", tag="master",
                  url="https://raw.githubusercontent.com/acme/widget/"
                      "master/LICENSE.txt")])
        self.assertEqual(len(problems), 1)
        self.assertIn("differs from the commit the row claims", problems[0])
        problems = L.earlier_commit_problems([dict(base, commit="")])
        self.assertEqual(len(problems), 1)
        self.assertIn(
            "differs from the commit the row claims absent", problems[0])
        with self.assertRaises(L.BinariesError):
            L.pin_repository_and_commit(dict(base, commit=""))

    def test_an_earlier_row_cannot_write_the_crate_marker(self) -> None:
        # D1, probe A1, through the gate path. TOML admits _crate_pin
        # as a bare key, so an [[earlier]] row could once grant itself
        # the tag exception by writing the marker the code was meant
        # to set alone. The gate reads the table through _table_rows,
        # which refuses any row key that starts with _, and crate
        # origin travels out of band, so the forged marker is refused.
        forged = {
            "name": "widget",
            "version": "1.0.0",
            "path": "ci/notices/crates/objc2-earlier/LICENSE.txt",
            "url": "https://raw.githubusercontent.com/acme/widget/"
                   "v1.0.0/LICENSE.txt",
            "sha256": "ab" * 32,
            "tag": "v1.0.0",
            "published_commit_unreachable": True,
            "_crate_pin": True,
        }
        with patch.object(L, "_load_sources",
                          return_value={"earlier": [forged]}):
            with self.assertRaises(L.BinariesError) as caught:
                L.earlier_commit_problems()
        self.assertIn("starts with _", str(caught.exception))

    def test_an_earlier_row_with_a_claim_cannot_write_it_either(self) -> None:
        # D1, probe A1b, through the gate path. The same forgery with
        # a claimed commit beside the marker is refused the same way.
        forged = {
            "name": "widget",
            "version": "1.0.0",
            "path": "ci/notices/crates/objc2-earlier/LICENSE.txt",
            "url": "https://raw.githubusercontent.com/acme/widget/"
                   "v1.0.0/LICENSE.txt",
            "sha256": "ab" * 32,
            "commit": "a" * 40,
            "tag": "v1.0.0",
            "published_commit_unreachable": True,
            "_crate_pin": True,
        }
        with patch.object(L, "_load_sources",
                          return_value={"earlier": [forged]}):
            with self.assertRaises(L.BinariesError) as caught:
                L.earlier_commit_problems()
        self.assertIn("starts with _", str(caught.exception))

    def test_the_binaries_gate_names_an_unreadable_table(self) -> None:
        # D1, mutation ME5 at the gate. A table the checker cannot
        # read, the `_` key refusal among them, is a refusal the gate
        # reports, not a crash. The refusal reaches the problem list
        # the same way a render refusal does.
        with patch.object(L, "_load_sources", return_value={}):
            problems = L.binaries_problems()
        self.assertEqual(problems, [
            "shipped binary notices: ci/notices/sources.toml has no "
            "file rows"])

    def test_a_crate_marker_inside_a_row_grants_nothing(self) -> None:
        # D1. Crate origin travels with the call, never in the row. A
        # row dict that carries _crate_pin is an [[earlier]] row as
        # far as this check is concerned, and its tag URL is refused
        # for the claimed commit it does not have, marker or not.
        forged = {
            "name": "widget",
            "version": "1.0.0",
            "path": "ci/notices/crates/objc2-earlier/LICENSE.txt",
            "url": "https://raw.githubusercontent.com/acme/widget/"
                   "v1.0.0/LICENSE.txt",
            "sha256": "ab" * 32,
            "tag": "v1.0.0",
            "published_commit_unreachable": True,
            "_crate_pin": True,
        }
        self.assertEqual(L.earlier_commit_problems([dict(forged)]), [
            "widget 1.0.0 earlier pin URL commit none differs from the "
            "commit the row claims absent"])
        self.assertEqual(
            L.earlier_commit_problems([dict(forged, commit="a" * 40)]), [
                "widget 1.0.0 earlier pin URL commit none differs from "
                "the commit the row claims " + "a" * 40])

    def test_a_tag_pin_url_is_taken_exactly(self) -> None:
        # N1, probes A2 and A2b. The ruling says the URL equals the
        # template exactly, so the check must not strip surrounding
        # whitespace before matching. A padded URL is not that string
        # and is refused, leading spaces, a trailing newline and a
        # trailing space alike.
        repository = "https://github.com/acme/widget"
        base = ("https://raw.githubusercontent.com/acme/widget/"
                "v1.0.0/LICENSE")
        for url in (base + "\n", "  " + base, base + " "):
            rows = [self._tag_row(url, "v1.0.0")]
            problems = L.published_commit_problems(
                rows, sha1_of=lambda _name, _version: "a" * 40,
                repository_of=lambda _name, _version: repository)
            self.assertEqual(problems, [
                "widget 1.0.0 pin URL carries surrounding whitespace, "
                "so it is not the template"], repr(url))

    def test_a_tag_pin_path_holds_only_plain_characters(self) -> None:
        # N1, probes A3, A4 and A4b. Each path segment may hold only
        # A-Za-z0-9._- characters. A backslash can carry a climbing
        # segment past the dot check, and a query or a fragment can
        # change what the raw host serves, so each is refused.
        repository = "https://github.com/acme/widget"
        for path in ("v1.0.0/..\\master/LICENSE",
                     "v1.0.0/LICENSE?ref=master",
                     "v1.0.0/LICENSE#x"):
            rows = [self._tag_row(
                f"https://raw.githubusercontent.com/acme/widget/{path}",
                "v1.0.0")]
            problems = L.published_commit_problems(
                rows, sha1_of=lambda _name, _version: "a" * 40,
                repository_of=lambda _name, _version: repository)
            self.assertEqual(len(problems), 1, (path, problems))
            self.assertIn("character outside A-Za-z0-9._-", problems[0])
        # The segment rule is anchored at the true end of the string,
        # so a trailing newline inside a segment is not plain either.
        self.assertIn("character outside A-Za-z0-9._-",
                      L._raw_path_problem("LICENSE\n") or "")

    def test_the_pass_three_probes_are_refused(self) -> None:
        # Every probe from the pass 3 review, as a unit test. Each
        # defect probe must be refused. The two controls are accepted
        # by the ruling itself, as the review's verdict table records.
        raw = "https://raw.githubusercontent.com"
        dicom = raw + "/Enet4/dicom-rs"
        sha = "5" * 40

        def crate(url, tag, version="0.10.0", flag=True, name="dicom-core"):
            row = {"name": name, "version": version, "url": url, "tag": tag}
            if flag is not None:
                row["published_commit_unreachable"] = flag
            return row

        def pc(rows, published=sha):
            return L.published_commit_problems(
                rows, sha1_of=lambda _name, _version: published)

        earlier = {
            "name": "block2", "version": "0.6.2",
            "path": "ci/notices/crates/objc2-earlier/LICENSE.txt",
            "url": raw + "/madsmtm/objc2/" + "c" * 40 + "/v1/LICENSE.txt",
            "sha256": "ab" * 32, "commit": "a" * 40, "tag": "v1",
            "published_commit_unreachable": True,
        }
        tag_earlier = dict(
            earlier, url=raw + "/madsmtm/objc2/v0.6.2/LICENSE.txt",
            tag="v0.6.2")
        branch_earlier = dict(
            tag_earlier, url=raw + "/madsmtm/objc2/master/LICENSE.txt",
            tag="master")
        del branch_earlier["version"]
        fork_alloc = crate(
            raw + "/evil/fork/v0.2.4/LICENSE", "v0.2.4", version="0.2.4",
            name="alloc-stdlib")
        alloc = crate(
            raw + "/dropbox/rust-alloc-no-stdlib/v0.2.4/LICENSE", "v0.2.4",
            version="0.2.4", name="alloc-stdlib")
        published = L.published_sha1("alloc-stdlib", "0.2.4")
        api = L._commit_object_url(
            L.published_repository("alloc-stdlib", "0.2.4"), published)
        probes = [
            ("P2", pc([crate(dicom + "/master/LICENSE-MIT", "Enet4")]),
             "does not name the recorded tag Enet4"),
            ("P3", pc([crate(dicom + "/master/LICENSE-MIT", "dicom-rs")]),
             "does not name the recorded tag dicom-rs"),
            ("P4", pc([crate(dicom + "/master/LICENSE-MIT", "master")]),
             "names tag master which does not name the crate version "
             "0.10.0"),
            ("P5", pc([crate(dicom + "/master/v0.10.0/LICENSE-MIT",
                             "v0.10.0")]),
             "does not name the recorded tag v0.10.0"),
            ("P6", pc([crate("https://example.com/v0.10.0/LICENSE-MIT",
                             "v0.10.0")]),
             "does not name the recorded tag v0.10.0"),
            ("P6b", pc([crate("https://gitlab.com/Enet4/dicom-rs/"
                              "v0.10.0/LICENSE-MIT", "v0.10.0")]),
             "does not name the recorded tag v0.10.0"),
            ("P11", pc([crate(dicom + "/v0.9.0/LICENSE-MIT", "v0.9.0")]),
             "names tag v0.9.0 which does not name the crate version "
             "0.10.0"),
            ("P8", pc([crate(dicom + "/v0.10.0/LICENSE-MIT", "v0.10.0")],
                      published=None),
             "names tag v0.10.0 but no published commit is recorded for it"),
            ("P9", pc([crate(dicom + "/v0.10.0/LICENSE-MIT", "v0.10.0",
                             flag=None)]),
             "does not record the published commit as unreachable"),
            ("P10", pc([crate(dicom + "/v0.10.0/LICENSE-MIT", "v0.10.0",
                              flag="true")]),
             "does not record the published commit as unreachable"),
            ("N1", pc([crate(dicom + "/v10.10.0/LICENSE-MIT", "v10.10.0")]),
             "names tag v10.10.0 which does not name the crate version "
             "0.10.0"),
            ("N2", pc([crate(dicom + "/0.10.0-dev/LICENSE-MIT",
                             "0.10.0-dev")]),
             "names tag 0.10.0-dev which does not name the crate version "
             "0.10.0"),
            ("N3", pc([crate(dicom + "/v0.10.0.1/LICENSE-MIT",
                             "v0.10.0.1")]),
             "names tag v0.10.0.1 which does not name the crate version "
             "0.10.0"),
            ("N4", pc([crate(dicom + "/v0.10.0-rc.1/LICENSE-MIT",
                             "v0.10.0-rc.1")]),
             "names tag v0.10.0-rc.1 which does not name the crate "
             "version 0.10.0"),
            ("N5", pc([crate(dicom + "/dicom-ul-v0.10.0/LICENSE-MIT",
                             "dicom-ul-v0.10.0")]),
             "names tag dicom-ul-v0.10.0 which does not name the crate "
             "version 0.10.0"),
            ("N6", pc([crate(dicom + "/v0.10.0/../master/LICENSE-MIT",
                             "v0.10.0")]),
             "pin URL path ../master/LICENSE-MIT has an empty, . or .. "
             "segment"),
            ("N7", pc([crate(raw + "/evil/fork/v0.10.0/LICENSE-MIT",
                             "v0.10.0")]),
             "names tag v0.10.0 in evil/fork but the crate repository is "
             "Enet4/dicom-rs"),
            ("N8", pc([crate(raw + "/a/b/v1.0.1/LICENSE", "v1.0.1",
                             version="1.0")]),
             "names tag v1.0.1 which does not name the crate version 1.0"),
            ("E1", L.earlier_commit_problems([earlier]),
             "differs from the commit the row claims " + "a" * 40),
            ("E2", L.earlier_commit_problems([tag_earlier]),
             "commit none differs from the commit the row claims "
             + "a" * 40),
            ("E3", L.earlier_commit_problems([branch_earlier]),
             "differs from the commit the row claims " + "a" * 40),
            ("E4", L.earlier_commit_problems(
                [dict(tag_earlier, commit="")]),
             "differs from the commit the row claims absent"),
            ("N7+P1 fork offline", L.published_commit_problems([fork_alloc]),
             "names tag v0.2.4 in evil/fork but the crate repository is "
             "dropbox/rust-alloc-no-stdlib"),
            ("N7+P1 fork network",
             L._unreachable_commit_problems(lambda _url: b"x",
                                            rows=[fork_alloc]),
             "names tag v0.2.4 in evil/fork but the crate repository is "
             "dropbox/rust-alloc-no-stdlib"),
            ("P1 network",
             L._unreachable_commit_problems(lambda _url: b"x", rows=[alloc]),
             f"published commit {published} is reachable, so the pin "
             f"must name the commit, not tag v0.2.4"),
            ("N9",
             L._unreachable_commit_problems(
                 lambda url: b"x" if url == api else None, rows=[alloc]),
             f"published commit {published} is reachable, so the pin "
             f"must name the commit, not tag v0.2.4"),
            ("P6 network",
             L._unreachable_commit_problems(
                 lambda _url: b"x",
                 rows=[crate("https://example.com/v0.10.0/LICENSE-MIT",
                             "v0.10.0")]),
             "names tag v0.10.0 but its URL names no GitHub repository"),
        ]
        for name, problems, expected in probes:
            self.assertEqual(len(problems), 1, (name, problems))
            self.assertIn(expected, problems[0], name)
        # The shipped sentence cannot name a tag either.
        with self.assertRaises(L.BinariesError):
            L.pin_repository_and_commit(dict(tag_earlier, commit=""))
        # Controls, accepted by the ruling.
        self.assertEqual(
            pc([crate(dicom + "/v0.10.0/LICENSE-MIT", "v0.10.0")]), [])
        self.assertEqual(L.published_commit_problems([alloc]), [])

    def test_verify_upstream_checks_a_crate_tag_pin_at_its_tag(self) -> None:
        # verify-upstream re-fetches a crate tag pin from its recorded
        # URL and compares bytes, the same check a commit pin gets,
        # without a claimed commit. Crate origin reaches the check out
        # of band, as the split upstream_pin_rows returns. The same
        # shape on an [[earlier]] row, outside that split, is refused
        # instead, because the tag exception is only for [[crate]]
        # rows.
        pinned = (REPO / "ci/notices/crates/objc2-earlier/LICENSE.txt"
                  ).read_bytes()
        digest = hashlib.sha256(pinned).hexdigest()
        row = {
            "name": "widget",
            "version": "1.0.0",
            "path": "ci/notices/crates/objc2-earlier/LICENSE.txt",
            "url": "https://raw.githubusercontent.com/acme/widget/v1.0.0/LICENSE.txt",
            "tag": "v1.0.0",
            "published_commit_unreachable": True,
            "sha256": digest,
        }
        with patch.object(L, "crate_pin_rows", return_value=[row]), \
                patch.object(L, "published_repository",
                             return_value="https://github.com/acme/widget"):
            crate_copies, earlier_rows = L.upstream_pin_rows()

        def local(url: str) -> bytes | None:
            for candidate in crate_copies + earlier_rows:
                if str(candidate.get("url") or "") == url:
                    return (REPO / str(candidate["path"])).read_bytes()
            raise AssertionError(f"no pin for {url}")

        self.assertEqual(L.earlier_commit_problems(
            crate_copies, blob_at=local, crate_origin=True,
            repository_of=lambda _name, _version:
                "https://github.com/acme/widget"), [])
        problems = L.earlier_commit_problems(
            [dict(row)], blob_at=local,
            repository_of=lambda _name, _version:
                "https://github.com/acme/widget")
        self.assertEqual(problems, [
            "widget 1.0.0 earlier pin URL commit none differs from the "
            "commit the row claims absent"])

    def test_verify_upstream_refuses_an_earlier_tag_row(self) -> None:
        # S1, review pass 5. Crate origin reaches
        # earlier_commit_problems out of band, through the split
        # upstream_pin_rows returns. No test drove
        # verify_upstream_problems with an [[earlier]] tag row in the
        # split's second half, so an edit that passes crate_origin for
        # the earlier rows too, or folds the two calls back into one,
        # would accept the row with no red test. published_repository
        # is stubbed so the row satisfies every tag-exception check
        # under that edit, which is what turns this test red there.
        pinned = (REPO / "ci/notices/crates/objc2-earlier/LICENSE.txt"
                  ).read_bytes()
        digest = hashlib.sha256(pinned).hexdigest()
        row = {
            "name": "widget",
            "version": "1.0.0",
            "path": "ci/notices/crates/objc2-earlier/LICENSE.txt",
            "url": ("https://raw.githubusercontent.com/acme/widget/"
                    "v1.0.0/LICENSE.txt"),
            "tag": "v1.0.0",
            "published_commit_unreachable": True,
            "sha256": digest,
        }

        def fetch(url: str) -> bytes | None:
            return pinned if url == row["url"] else None

        with patch.object(L, "upstream_pin_rows",
                          return_value=([], [dict(row)])), \
                patch.object(L, "crate_pin_rows", return_value=[]), \
                patch.object(L, "published_repository",
                             return_value="https://github.com/acme/widget"):
            problems = L.verify_upstream_problems(blob_at=fetch)
        self.assertEqual(problems, [
            "widget 1.0.0 earlier pin URL commit none differs from the "
            "commit the row claims absent"])

    def plant_dicom_core_registry(self) -> Path:
        """A registry root planting dicom-core 0.10.0's folder, N1 pass 6.

        Both binding tests patch `_registry_roots` to this root, so
        neither reads the host's cargo registry cache and both keep their
        power over the binding with `CARGO_HOME` pointing anywhere. The
        folder's Cargo.toml binds dicom-core 0.10.0 exactly, the shape
        the binding must keep.
        """
        temp = tempfile.TemporaryDirectory(prefix="f202-registry-")
        self.addCleanup(temp.cleanup)
        root = Path(temp.name) / "index"
        folder = root / "dicom-core-0.10.0"
        folder.mkdir(parents=True)
        (folder / "Cargo.toml").write_text(
            "[package]\n"
            "name = \"dicom-core\"\n"
            "version = \"0.10.0\"\n"
            "repository = \"https://github.com/Enet4/dicom-rs\"\n",
            encoding="utf-8")
        (folder / ".cargo_vcs_info.json").write_text(
            json.dumps({"git": {"sha1": "e" * 40}}), encoding="utf-8")
        return root

    def test_the_registry_folder_binds_only_an_exact_name_and_version(
            self) -> None:
        # N1, review pass 5. The registry folder name joins the crate
        # name and version with no separator, so a row naming `dicom`
        # at version `core-0.10.0` lands in `dicom-core-0.10.0`, and
        # through that folder the row inherited dicom-core's published
        # commit and repository. The folder binds only when the
        # Cargo.toml inside records that exact package name and
        # version.
        root = self.plant_dicom_core_registry()
        published = "e" * 40
        with patch.object(L, "_registry_roots", return_value=[root]):
            self.assertEqual(
                L.published_sha1("dicom-core", "0.10.0"), published)
            self.assertEqual(
                L.published_repository("dicom-core", "0.10.0"),
                "https://github.com/Enet4/dicom-rs")
            self.assertIsNone(L.published_sha1("dicom", "core-0.10.0"))
            self.assertEqual(
                L.published_repository("dicom", "core-0.10.0"), "")

    def test_verify_upstream_refuses_a_row_bound_through_another_crate(
            self) -> None:
        # N1, review pass 5, probe B3. A [[crate]] tag row whose name
        # and version resolve only through another crate's registry
        # folder ships nothing and binds no shipped crate. The exact
        # name and version bind the published commit and the
        # repository, so verify-upstream refuses the row at both, the
        # repository in the tag exception and the published commit in
        # the unreachability record.
        pinned = (REPO / "ci/notices/crates/objc2-earlier/LICENSE.txt"
                  ).read_bytes()
        row = {
            "name": "dicom",
            "version": "core-0.10.0",
            "path": "ci/notices/crates/objc2-earlier/LICENSE.txt",
            "url": ("https://raw.githubusercontent.com/Enet4/dicom-rs/"
                    "core-0.10.0/LICENSE-MIT"),
            "tag": "core-0.10.0",
            "published_commit_unreachable": True,
            "sha256": hashlib.sha256(pinned).hexdigest(),
        }

        def fetch(url: str) -> bytes | None:
            return pinned if url == row["url"] else None

        # N1, review pass 6. The row's binding power must not depend on
        # dicom-core 0.10.0 sitting in the host's cargo registry cache.
        # The planted registry patches `_registry_roots`, so the folder
        # is here under every `CARGO_HOME`, and removing the name and
        # version binding in `_registry_package` makes the row inherit
        # dicom-core's repository and published commit, which turns this
        # test red instead of leaving it green on an absent folder.
        with patch.object(L, "_registry_roots",
                          return_value=[self.plant_dicom_core_registry()]), \
                patch.object(L, "upstream_pin_rows",
                             return_value=([dict(row)], [])), \
                patch.object(L, "crate_pin_rows", return_value=[dict(row)]):
            problems = L.verify_upstream_problems(blob_at=fetch)
        self.assertEqual(problems, [
            "dicom core-0.10.0 pin URL names tag core-0.10.0 but the "
            "crate repository is not a GitHub owner and repo",
            "dicom core-0.10.0 pin URL names tag core-0.10.0 but no "
            "published commit is recorded for it",
        ])

    def test_binaries_gate_reads_the_published_commit(self) -> None:
        message = (
            "widget 1.0.0 pin URL commit " + ("b" * 40)
            + " differs from the published commit " + ("a" * 40))
        with patch.object(
                L, "published_commit_problems", return_value=[message]):
            problems = L.binaries_problems()
        self.assertTrue(
            any("differs from the published commit" in item for item in problems),
            problems)

    def test_the_attribution_paragraph_is_in_the_header(self) -> None:
        blob = _render([_notice("widget", "1.2.3", "MIT")])
        text = blob.decode("utf-8")
        paragraph = next(
            line for line in text.splitlines()
            if "Creative Commons Attribution 3.0 Unported" in line)
        for phrase in L._CC_BY_REQUIRED:
            self.assertIn(phrase, paragraph)
        self.assertNotIn("zlib", paragraph.casefold())
        self.assertLess(
            text.find(paragraph), text.find("## Crate index"))
        self.assertEqual(L.attribution_problems(blob), [])
        stripped = blob.replace(L._CC_BY_ATTRIBUTION.encode(), b"")
        self.assertEqual(
            L.attribution_problems(stripped),
            ["CC BY attribution paragraph is absent"])
        with patch.object(L, "render_closure", return_value=stripped):
            problems = L.binaries_problems()
        self.assertTrue(
            any("attribution paragraph is absent" in item for item in problems),
            problems)

    def test_an_earlier_pin_must_match_the_commit_it_names(self) -> None:
        claimed = "c" * 40
        other = "d" * 40
        digest = "ab" * 32
        row = {
            "name": "widget",
            "version": "1.0.0",
            "path": "ci/notices/crates/objc2-earlier/LICENSE.txt",
            "url": "https://raw.githubusercontent.com/acme/widget/"
                   + other + "/LICENSE.txt",
            "sha256": digest,
            "commit": claimed,
        }
        problems = L.earlier_commit_problems(
            [row], blob_at=lambda _url: (_ for _ in ()).throw(
                AssertionError("fetched a commit the row does not claim")))
        self.assertEqual(problems, [
            "widget 1.0.0 earlier pin URL commit "
            f"{other} differs from the commit the row claims {claimed}"])

        absent = dict(row, url=(
            "https://raw.githubusercontent.com/acme/widget/"
            + claimed + "/LICENSE.txt"), commit=claimed)
        problems = L.earlier_commit_problems(
            [absent], blob_at=lambda _url: None)
        self.assertEqual(problems, [
            f"widget 1.0.0 LICENSE.txt is absent at commit {claimed}"])

        problems = L.earlier_commit_problems(
            [absent], blob_at=lambda _url: b"not-the-pin\n")
        self.assertEqual(len(problems), 1)
        self.assertIn("sha256 is", problems[0])
        self.assertIn(claimed, problems[0])
        self.assertIn(digest, problems[0])

        pinned = (REPO / "ci/notices/crates/objc2-earlier/LICENSE.txt").read_bytes()
        real_digest = hashlib.sha256(pinned).hexdigest()
        good = dict(absent, sha256=real_digest)
        self.assertEqual(
            L.earlier_commit_problems([good], blob_at=lambda _url: pinned),
            [])

    def test_binaries_gate_reads_the_earlier_commit(self) -> None:
        message = "block2 0.6.2 LICENSE.txt is absent at commit " + ("e" * 40)
        with patch.object(L, "earlier_commit_problems", return_value=[message]):
            problems = L.binaries_problems()
        self.assertTrue(
            any("is absent at commit" in item for item in problems),
            problems)

    def test_the_binaries_gate_does_not_fetch(self) -> None:
        def explode(*_args, **_kwargs):
            raise AssertionError("the binaries gate fetched a pin")

        self.assertNotIn("verify-upstream", L.FLOOR_SECTIONS)
        with patch.object(L, "fetch_raw_pin", side_effect=explode), \
                patch.object(L.urllib.request, "urlopen", side_effect=explode):
            self.assertEqual(L.binaries_problems(), [])

    def test_verify_upstream_refuses_a_mismatched_pin(self) -> None:
        absent: set[str] = set()
        for row in L.crate_pin_rows():
            if row.get("published_commit_unreachable") is not True:
                continue
            published = L.published_sha1(
                str(row["name"]), str(row["version"]))
            if published:
                repository = L.published_repository(
                    str(row["name"]), str(row["version"]))
                absent.add(L._commit_object_url(repository, published))

        def local(url: str) -> bytes | None:
            if url in absent:
                # The unreachability half asks the commits endpoint for
                # the published commit object and expects it to be
                # absent.
                return None
            tables = list(L.crate_pin_rows())
            tables.extend(L._table_rows(
                L._load_sources(), "earlier", required=False))
            for row in tables:
                if str(row.get("url") or "") == url:
                    return (L.ROOT / str(row["path"])).read_bytes()
            raise AssertionError(f"no pin for {url}")

        with patch.object(L, "fetch_raw_pin", side_effect=local):
            self.assertEqual(L.verify_upstream_problems(), [])

        def mismatched(url: str):
            if url in absent:
                return None
            if url.endswith("/LICENSE.txt"):
                return None
            return b"not-the-pin\n"

        with patch.object(L, "fetch_raw_pin", side_effect=mismatched):
            buffer = io.StringIO()
            with patch("sys.stdout", buffer):
                code = L.main(["verify-upstream"])
        text = buffer.getvalue()
        self.assertEqual(code, 1)
        self.assertIn("FAIL: licence check", text)
        self.assertIn("sha256 is", text)
        self.assertIn("LICENSE.txt is absent at commit", text)

    def test_rust_std_pin_rewrite_keeps_every_file_row(self) -> None:
        original = (REPO / "ci/notices/sources.toml").read_text(encoding="utf-8")
        rewritten = L.rewrite_rust_std_pin(original, "1.93.0", "ab" * 32)
        data = tomllib.loads(rewritten)
        self.assertNotIn("identifier", data)
        idents = [row["identifier"] for row in data["file"]]
        self.assertEqual(
            idents, ["MIT", "Apache-2.0", "Zlib", "CC0-1.0", "rust-std"])
        self.assertEqual(data["file"][-1]["toolchain"], "1.93.0")
        self.assertEqual(data["file"][-1]["sha256"], "ab" * 32)
        before = tomllib.loads(original)
        self.assertEqual(
            [row["sha256"] for row in data["crate"]],
            [row["sha256"] for row in before["crate"]])
        self.assertEqual(data["file"][0]["sha256"], before["file"][0]["sha256"])
        self.assertEqual(rewritten.count("[[file]]"), original.count("[[file]]"))
        self.assertEqual(rewritten.count("[[crate]]"), original.count("[[crate]]"))
        self.assertEqual(
            rewritten.count("[[fallback]]"), original.count("[[fallback]]"))
        self.assertEqual(
            rewritten.count("[[earlier]]"), original.count("[[earlier]]"))

    def test_write_after_a_channel_change_round_trips_sources(self) -> None:
        # The documented route: change the channel, then --write binaries.
        with tempfile.TemporaryDirectory(prefix="ocelli-f220-") as tmp:
            dest = Path(tmp)
            _copy_worktree(dest)
            sources = dest / "ci/notices/sources.toml"
            html = dest / "ci/notices/rust-std/COPYRIGHT-library.html"
            licences = dest / "THIRD_PARTY_LICENSES"
            before = (sources.read_bytes(), html.read_bytes(), licences.read_bytes())
            toolchain = dest / "rust-toolchain.toml"
            toolchain.write_text(
                toolchain.read_text(encoding="utf-8").replace(
                    'channel = "1.97.1"', 'channel = "1.93.0"', 1),
                encoding="utf-8")
            victim = dest / "ci/notices/crates/block2-0.6.2/LICENSE.md"
            victim.unlink()
            env = os.environ.copy()
            env["CARGO_TARGET_DIR"] = str(dest / "target")
            failed = _run_licence(dest, ["--write", "binaries"], env)
            self.assertNotEqual(failed.returncode, 0, failed.stdout + failed.stderr)
            self.assertIn("is absent", failed.stdout + failed.stderr)
            self.assertEqual(sources.read_bytes(), before[0])
            self.assertEqual(html.read_bytes(), before[1])
            self.assertEqual(licences.read_bytes(), before[2])
            shutil.copy2(
                REPO / "ci/notices/crates/block2-0.6.2/LICENSE.md", victim)
            written = _run_licence(dest, ["--write", "binaries"], env)
            self.assertEqual(written.returncode, 0, written.stdout + written.stderr)
            data = tomllib.loads(sources.read_text(encoding="utf-8"))
            self.assertNotIn("identifier", data)
            self.assertEqual(
                [row["identifier"] for row in data["file"]],
                ["MIT", "Apache-2.0", "Zlib", "CC0-1.0", "rust-std"])
            self.assertEqual(data["file"][-1]["toolchain"], "1.93.0")
            self.assertEqual(
                data["file"][-1]["sha256"],
                hashlib.sha256(html.read_bytes()).hexdigest())
            self.assertEqual(len(data["crate"]), 22)
            # The five dicom tag rows ride the round trip with their
            # tag and unreachability records intact.
            dicom = next(row for row in data["crate"]
                         if row["name"] == "dicom-core")
            self.assertEqual(dicom["tag"], "v0.10.0")
            self.assertTrue(dicom["published_commit_unreachable"])
            checked = _run_licence(dest, ["binaries"], env)
            self.assertEqual(checked.returncode, 0, checked.stdout + checked.stderr)

    def test_an_allowlisted_gap_is_refused(self) -> None:
        with self.assertRaises(L.BinariesError) as caught:
            L.elect_terms("GPL-3.0-only", {"mit"})
        self.assertIn("has no allowlisted licence", str(caught.exception))

    def test_a_licence_path_that_escapes_the_crate_root_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises(L.BinariesError) as caught:
                L.collect_licence_files(Path(tmp), "../secret")
        self.assertIn("escapes the crate root", str(caught.exception))

    def test_an_absent_licence_file_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            with self.assertRaises(L.BinariesError) as caught:
                L.collect_licence_files(Path(tmp), "MISSING-LICENCE.txt")
        self.assertIn("is absent", str(caught.exception))

    def test_a_crate_with_no_file_and_no_expression_is_refused(self) -> None:
        with self.assertRaises(L.BinariesError) as caught:
            _render([_notice("widget", "1.2.3", "")])
        self.assertIn("no licence file and no licence expression",
                      str(caught.exception))

    def test_write_refuses_a_section_other_than_binaries(self) -> None:
        buffer = io.StringIO()
        with patch("sys.stdout", buffer):
            code = L.main(["--write", "holder"])
        self.assertEqual(code, 1)
        self.assertIn(
            "--write regenerates the binaries section only", buffer.getvalue())

    def test_a_toolchain_mismatch_names_the_regenerate_instruction(self) -> None:
        message = L.toolchain_mismatch_message("1.98.0", "1.97.1")
        self.assertIn("1.98.0", message)
        self.assertIn("rustup component add rust-docs", message)

    def test_offline_empty_cargo_home_names_fetch(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            env = os.environ.copy()
            env["CARGO_HOME"] = tmp
            result = subprocess.run(
                [os.environ.get("PYTHON", "python3"),
                 str(REPO / "scripts/licence_check.py"), "binaries"],
                cwd=REPO, env=env, capture_output=True, text=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("cargo fetch --locked", result.stdout + result.stderr)


def _copy_worktree(dest: Path) -> None:
    """Copy the tracked tree, then the notice pins, into a scratch directory."""
    listed = subprocess.run(
        ["git", "ls-files", "-z"], cwd=REPO, check=True, capture_output=True)
    for item in listed.stdout.split(b"\0"):
        if not item:
            continue
        relative = item.decode()
        source = REPO / relative
        if not source.is_file():
            continue
        target = dest / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, target)
    notices = REPO / "ci/notices"
    for source in notices.rglob("*"):
        if not source.is_file():
            continue
        target = dest / source.relative_to(REPO)
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, target)


def _run_licence(dest: Path, args: list[str], env: dict):
    return subprocess.run(
        [sys.executable, "scripts/licence_check.py", *args],
        cwd=dest, env=env, capture_output=True, text=True)
