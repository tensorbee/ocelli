#!/usr/bin/env python3
"""Every refusal this repository can produce, and what watches each one.

**Production data, not test data.** Several entries carry the bytes, the
manifest fragment or the argv a probe writes, so they are inputs to a mechanism
rather than assertions about one. That is the reason `docs/lld/oracle.md` gives
for keeping `tools/oracle/src/faults.mjs` under `src/` and not under `tests/`,
and it applies here unchanged.

Python rather than JSON, so an entry can carry a callable that builds a
rejected state. Under `scripts/` rather than under `docs/` or `.claude/`,
because a catalogue written as a document would itself be scanned by
`scripts/prose_check.py` and by `scripts/deviation_check.py`, and several
entries have to produce the exact text those two refuse.

## The two fields to read first

`spec` and `refuses`. `spec` is the normative citation and `refuses` is one
sentence written FROM it. **The probe is derived from `refuses`, never from the
guard's source**, which is HLD 27.2 R2 applied to a guard: a probe written from
the code asserts the current regex and passes forever once the regex has been
weakened to match. `expect` is allowed to be the implementation's own words,
and that is not a contradiction. Its only job is to prove the run went red for
the declared reason rather than by accident, which is the argument
`tools/oracle/src/faults.mjs` makes for its own fragments.

## The review question

For each probe: did its INPUT come from the citation or from the guard's
source. That is where the R2 risk lives, and it is what a microscope pass
should interrogate.

## What a known defect is

A probe that fails today because the guard it aims at has a hole this sprint
found. A `defect` field names the hole and `DEFECTS` at the foot of this file
carries them in full, so the count lives in one place and no sentence here can
go stale against it. `python3 scripts/guard_probe.py --list` marks each. A
known-defect probe that FAILS is reported and does not fail the gate. A
known-defect probe that PASSES fails the gate, because the hole was fixed and
the declaration is now a lie. That is the ratchet pointing in the direction
that matters.
"""

from __future__ import annotations

import hashlib
import json
import os
import re
import subprocess
import tempfile
import tomllib
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

from .sandbox import Sandbox, SandboxError

Runner = Callable[[Sandbox], "subprocess.CompletedProcess[str]"]


@dataclass(frozen=True)
class Invoke:
    """How a guard is run, and the key its control run is cached under."""

    key: str
    run: Runner


def script(*argv: str) -> Invoke:
    """A level-3 run: the guard's real argv, with the sandbox as cwd."""
    listed = list(argv)
    return Invoke(key=" ".join(argv), run=lambda box: box.run(listed))


def python_snippet(label: str, body: str) -> Invoke:
    """A level-1 run: call the detection function with an in-memory input.

    The snippet exits 1 and prints when the function reports a problem, so the
    harness reads the same signal from a level-1 probe as from a level-3 one.
    """
    argv = ["python3", "-c", body]
    return Invoke(key=f"level1:{label}", run=lambda box: box.run(argv))


def _wasm_paths_input(leaking: bool) -> str:
    """F-281 level-one actual byte scan, deliberately with no toolchain."""
    payload = (b"compiled /builder-home/src/file.rs" if leaking else
               b"compiled /cargo/registry/src/x.rs /rustc/hash/library/a.rs /checkout/crates/a.rs")
    return (
        "import os, sys; from pathlib import Path; sys.path.insert(0, 'scripts');\n"
        "import pin_and_size_check as check;\n"
        "os.environ['PATH'] = '/no-f281-tools';\n"
        "for name in ('pkg', 'pkg-decode'):\n"
        "    out = Path('crates/ocelli-wasm') / name; out.mkdir(parents=True, exist_ok=True);\n"
        f"    (out / 'ocelli_wasm_bg.wasm').write_bytes({payload!r});\n"
        "bad = check.check_wasm_paths(home=Path('/builder-home'), cargo_home=Path('/build-cargo'), checkout_roots=[Path('/builder-checkout')]);\n"
        "print('\\n'.join(bad)); sys.exit(1 if bad else 0)\n"
    )


def _wasm_remap_shell_input(variable: str | None) -> str:
    """Exercise the real wasm arm against tools that never compile anything."""
    return (
        "import os, subprocess, sys, tempfile; from pathlib import Path;\n"
        "with tempfile.TemporaryDirectory(prefix='f281-runner-') as directory:\n"
        "    root=Path(directory); home=root/'home'; (home/'.cargo').mkdir(parents=True); tools=root/'tools'; tools.mkdir();\n"
        "    rustc='#!/bin/sh\\ncase \"$1\" in --print) printf \"%s\\\\n\" \"$HOME/toolchain\" ;; -vV) echo commit-hash: 1111111111111111111111111111111111111111 ;; esac\\n';\n"
        "    for name, body in [('rustc',rustc),('wasm-pack','#!/bin/sh\\nexit 0\\n')]:\n"
        "        tool=tools/name; tool.write_text(body); tool.chmod(0o755);\n"
        "    env=dict(os.environ,HOME=str(home),PATH=str(tools)+':/usr/bin:/bin');\n"
        "    for key in ('RUSTFLAGS','CARGO_ENCODED_RUSTFLAGS','CARGO_HOME'): env.pop(key,None);\n"
        f"    variable={variable!r};\n"
        "    if variable: env[variable]='';\n"
        "    result=subprocess.run(['/bin/bash','bin/ocelli.sh','wasm'],env=env,capture_output=True,text=True);\n"
        "    print(result.stdout+result.stderr); sys.exit(result.returncode)\n"
    )


@dataclass(frozen=True)
class Probe:
    """One rejected state, and the refusal it must produce."""

    id: str
    mutate: Callable[[Sandbox], None] | None
    invoke: Invoke
    expect: str
    needs: str = "none"
    profile: str = "floor"
    level: int = 3
    # "refuse": the guard must exit non-zero. "accept": the guard must exit
    # zero. An accept probe is a false-positive probe, and the runbook's own
    # sentence is why it exists: a guard that fails on everything is as useless
    # as one that fails on nothing.
    polarity: str = "refuse"
    defect: str = ""
    note: str = ""
    # The control run, and it is mandatory. By default it is this same invoke
    # against the UNMUTATED sandbox, which must exit 0.
    #
    # Some invokes have no healthy state inside a sandbox, because the thing
    # they need is per-clone and `git ls-files` therefore never copies it: a
    # Python environment with pydicom, a private `.docx`, an npm install. For
    # those the control is still run and still mandatory, and it declares the
    # DIFFERENT refusal a healthy repository gives instead. That proves the
    # guard discriminates, which is the whole job of a control, rather than
    # skipping it and proving nothing.
    control: Invoke | None = None
    control_status: int = 0
    control_expect: str = ""


@dataclass(frozen=True)
class Guard:
    """One guard's refusals, its citation, and what watches them."""

    id: str
    file: str
    gate: str
    spec: str
    refuses: str
    claims: tuple[str, ...]
    probes: tuple[Probe, ...] = ()
    covered_by: tuple[str, ...] = ()
    kind: str = "guard"
    reason: str = ""
    owner: str = ""
    silent: str = ""
    limit: str = ""

    @property
    def covered(self) -> bool:
        return bool(self.probes) or bool(self.covered_by)


# ---------------------------------------------------------------------------
# Fixtures. Synthesised, never taken from the corpus.
# ---------------------------------------------------------------------------

# DICOM Part 10: 128 preamble bytes then "DICM". 132 bytes exercises the magic
# refusal exactly. A real corpus row would put patient data in a temporary
# directory for no gain, and the corpus is absent in CI anyway.
DICOM_FIXTURE = b"\x00" * 128 + b"DICM"


def _blocked_project(box: Sandbox) -> str:
    """The first read-blocked project, read from the POLICY not from the guard.

    `docs/SOURCE-POLICY.md` is the citation. Its table marks the read-blocked
    rows `**NO**` in the Read column, and taking the name from there rather
    than from the checker's own constant is what keeps this probe an assertion
    about the policy instead of an assertion about the regex.
    """
    text = box.read("docs/SOURCE-POLICY.md")
    for line in text.splitlines():
        cells = [c.strip() for c in line.split("|")]
        if len(cells) < 5:
            continue
        if cells[3] != "**NO**":
            continue
        name = cells[1].strip("*").split()[0]
        if name:
            return name
    raise AssertionError(
        "docs/SOURCE-POLICY.md declares no read-blocked project, so this "
        "probe has nothing to build and would report its guard silent.")


def _undeclared_deviation(box: Sandbox) -> str:
    """A `D-NN` token the register does not carry, read from the register."""
    text = box.read("docs/hld/DEVIATIONS.md")
    declared = set(re.findall(r"^\|\s*D-(\d{2})\s*\|", text, re.M))
    for number in range(50, 100):
        if f"{number:02d}" not in declared:
            return f"D-{number:02d}"
    raise AssertionError("every two-digit deviation token is declared")


def _first_no_std_crate(box: Sandbox) -> str:
    attribute = "#![cfg_attr(not(test), no_std)]"
    for crate in sorted((box.path / "crates").iterdir()):
        lib = crate / "src" / "lib.rs"
        if lib.is_file() and attribute in lib.read_text(encoding="utf-8"):
            return crate.name
    raise AssertionError("no crate declares no_std, so there is none to lose")


def _not_in_floor(box: Sandbox) -> set[str]:
    """The gates `NOT_IN_FLOOR` excludes, read from the repository.

    One reader rather than three. This parse was written out in
    `_floor_gate_with_own_step` and again in `_a_non_floor_gate_ci_runs`, and
    a third copy was about to be added for the fifth pass's probes.
    `NOT_IN_FLOOR` is the repository's own declaration of what the floor
    excludes and is itself in the declared-constant ratchet, so a literal here
    would be a probe input nobody can check.
    """
    declared = re.search(r"^NOT_IN_FLOOR = \{(.*?)\}",
                         box.read("scripts/ci_floor_check.py"), re.M | re.S)
    if declared is None:
        raise AssertionError(
            "scripts/ci_floor_check.py declares no NOT_IN_FLOOR, so this "
            "probe cannot tell a floor gate from one CI runs elsewhere.")
    return set(re.findall(r'"([a-z-]+)"', declared.group(1)))


def _floor_gate_with_own_step(box: Sandbox) -> str:
    """A floor gate whose CI step is a `bin/ocelli.sh gate <name>` line.

    Read from `.github/workflows/ci.yml`, which is the artefact the guard is
    about.
    """
    workflow = box.read(".github/workflows/ci.yml")
    excluded = _not_in_floor(box)
    for match in re.finditer(r"bin/ocelli\.sh gate ([a-z-]+)", workflow):
        if match.group(1) not in excluded:
            return match.group(1)
    raise AssertionError("no CI step invokes a floor gate by name")


# ---------------------------------------------------------------------------
# Probe builders
# ---------------------------------------------------------------------------

def _stage(box: Sandbox, rel: str, data: str | bytes) -> None:
    box.write(rel, data)
    box.stage_all()


def _dicom_at(rel: str) -> Callable[[Sandbox], None]:
    return lambda box: _stage(box, rel, DICOM_FIXTURE)


def _text_at(rel: str, body: str) -> Callable[[Sandbox], None]:
    return lambda box: _stage(box, rel, body)


def _unsafe_in_a_vendored_package(box: Sandbox) -> None:
    box.append(
        "vendor/openjph-core-0.1.0/src/mem.rs",
        "\nfn planted() { unsafe { } }\n",
    )


def _drop_a_vendored_unsafe_record(box: Sandbox) -> None:
    # The sandbox is a copy of `git ls-files`, so planting a NEW vendored
    # package would write an untracked file the guard never sees. Removing the
    # record for a package that IS in the tree reaches the same branch: a
    # vendored package the ratchet has no number for.
    name = "scripts/unsafe_allowlist_check.py"
    box.write(name, box.read(name).replace('    "openjph-core-0.1.0": 104,\n', ""))


def _record_a_vendored_package_that_is_absent(box: Sandbox) -> None:
    name = "scripts/unsafe_allowlist_check.py"
    box.write(name, box.read(name).replace(
        '    "openjph-core-0.1.0": 104,\n',
        '    "openjph-core-0.1.0": 104,\n    "planted-0.0.0": 7,\n'))


def _unsafe_in_a_third_file(box: Sandbox) -> None:
    # HLD 27.2 R5 names two files. This is a third, and nothing about the
    # choice depends on the checker's comment-stripping regex.
    box.append("crates/ocelli-geom/src/lib.rs",
               "\npub fn probe_third_file() {\n"
               "    unsafe { core::hint::unreachable_unchecked() }\n"
               "}\n")
    box.stage_all()


def _tokenizer_snippet(label: str, source: str, line: int) -> Invoke:
    """A level-1 run of the tokenizer over one planted Rust source.

    The input is the trigger and nothing else, taken from F-229's review
    findings rather than from the guard's code, so the probe asserts the rule
    and not the implementation. It prints the guard's own refusal shape and
    exits 1 when the planted line is reported. Exits 0 when the tokenizer
    misses it, which is the inverted success. The same body is the control's
    invoke with the plant removed, so a false positive on the healthy shape
    fails the control instead of the probe.
    """
    body = (
        "import sys\n"
        "sys.path.insert(0, 'scripts')\n"
        "import unsafe_allowlist_check as guard\n"
        "source = " + repr(source) + "\n"
        "try:\n"
        "    lines, weakening = guard.scan(source)\n"
        "except guard.LexError as error:\n"
        "    print('probe/src/lib.rs:%d: %s' % (error.line, error.message))\n"
        "    sys.exit(1)\n"
        "if " + str(line) + " in lines:\n"
        "    print('probe/src/lib.rs:" + str(line) +
        ": `unsafe` outside the allow-list')\n"
        "    sys.exit(1)\n"
        "sys.exit(0)\n")
    return python_snippet(label, body)


def _weakening_snippet(label: str, source: str) -> Invoke:
    """A level-1 run of the tokenizer over one weakening attribute.

    Same shape as `_tokenizer_snippet`, asserting the attribute half of the
    rule instead of the keyword half.
    """
    body = (
        "import sys\n"
        "sys.path.insert(0, 'scripts')\n"
        "import unsafe_allowlist_check as guard\n"
        "source = " + repr(source) + "\n"
        "try:\n"
        "    lines, weakening = guard.scan(source)\n"
        "except guard.LexError as error:\n"
        "    print('probe/src/lib.rs:%d: %s' % (error.line, error.message))\n"
        "    sys.exit(1)\n"
        "if 1 in weakening:\n"
        "    print('probe/src/lib.rs:1: `unsafe_code` lowered by an allow, "
        "expect or warn attribute')\n"
        "    sys.exit(1)\n"
        "sys.exit(0)\n")
    return python_snippet(label, body)


def _blocked_mention(box: Sandbox) -> None:
    name = _blocked_project(box)
    box.write(".claude/plans/F-000-probe.md",
              f"# Probe\n\nThis plan takes its approach from {name}, whose "
              f"source it read.\n")
    box.stage_all()


def _blocked_dependency(box: Sandbox) -> None:
    name = _blocked_project(box)
    manifest = json.loads(box.read("package.json"))
    manifest.setdefault("dependencies", {})[name.lower()] = "^1.0.0"
    box.write("package.json", json.dumps(manifest, indent=2) + "\n")
    box.stage_all()


def _undeclared_deviation_citation(box: Sandbox) -> None:
    token = _undeclared_deviation(box)
    box.write(".claude/plans/F-000-probe.md",
              f"# Probe\n\nThis plan relies on approved deviation {token}.\n")
    box.stage_all()


def _relax_wgpu_pin(box: Sandbox) -> None:
    # D-27 writes the pin as a table. The version key is what the guard reads.
    box.substitute("Cargo.toml", 'version = "=30.0.1"', 'version = "30.0.1"')


def _partial_wgpu_pin(box: Sandbox) -> None:
    # `=` and a major only. Cargo reads it as a band: it resolves against
    # 30.0.1 and `cargo update -p wgpu --precise 30.0.0` under it exits 0,
    # both measured, where `=30.0.1` refuses that version.
    box.substitute("Cargo.toml", 'version = "=30.0.1"', 'version = "=30"')


def _reorder_wgpu_table(box: Sandbox) -> None:
    # The pin is unchanged and still exact. D-27 already uses a table, so
    # this probe reorders the keys. A reader that takes the first quoted
    # string would miss `version`.
    box.substitute(
        "Cargo.toml",
        'wgpu = { version = "=30.0.1", default-features = false }',
        'wgpu = { default-features = false, version = "=30.0.1" }')


def _drop_wgpu_entry(box: Sandbox) -> None:
    box.substitute(
        "Cargo.toml",
        'wgpu = { version = "=30.0.1", default-features = false }\n',
        "")


def _plant_objc2_build_dependency(box: Sandbox) -> None:
    """The F-238 review's S1, as a rejected state.

    objc2 under `[build-dependencies]` of `ocelli-native` is compiled when
    the archive is built, so the shipped graph walk must refuse it the way
    the licence closure already does. The plant adds an edge the lock file
    does not carry, and the check runs `--locked`, so the probe resolves the
    sandbox lock offline first. Without that the refusal would be the resolve
    failure and would say nothing about which edges the walk reads.
    """
    box.append(
        "crates/ocelli-native/Cargo.toml",
        '\n[build-dependencies]\nobjc2 = "=0.6.4"\n')
    updated = box.run(["cargo", "update", "--offline", "-p", "objc2"])
    if updated.returncode != 0:
        raise SandboxError(
            "the probe's offline lock update failed, so the walk would "
            f"refuse an unresolvable graph and prove nothing: "
            f"{(updated.stderr or updated.stdout).strip()}")


def _remove_openjph_published_source(box: Sandbox) -> None:
    box.delete("vendor/openjph-core-0.1.0/src/lib.rs")


def _rewrite_openjph_source_and_inventory(box: Sandbox) -> None:
    source_name = "vendor/openjph-core-0.1.0/src/lib.rs"
    inventory_name = "vendor/openjph-core-0.1.0/PACKAGE-INVENTORY.sha256"
    box.append(source_name, "// coordinated source and inventory change\n")
    digest = hashlib.sha256((box.path / source_name).read_bytes()).hexdigest()
    rows = box.read(inventory_name).splitlines()
    box.write(inventory_name, "\n".join(
        f"{digest}  src/lib.rs" if row.endswith("  src/lib.rs") else row
        for row in rows
    ) + "\n")


def _change_openjph_vcs_revision(box: Sandbox) -> None:
    box.write(
        "vendor/openjph-core-0.1.0/.cargo_vcs_info.json",
        '{"git": {"sha1": "0000000000000000000000000000000000000000"}, '
        '"path_in_vcs": "openjph-core"}',
    )


def _delete_openjph_notice(box: Sandbox) -> None:
    box.delete("vendor/openjph-core-0.1.0/LICENSE")


def _alter_openjph_notice(box: Sandbox) -> None:
    box.append("vendor/openjph-core-0.1.0/LICENSE", "\n")


def _plant_npm_licence(box: Sandbox, name: str, body: str) -> None:
    needle = '"packages": {'
    plant = '"packages": {\n    "node_modules/' + name + '": ' + body + ","
    for rel in ("package-lock.json", "tools/oracle/package-lock.json",
                "tools/bench/package-lock.json"):
        box.substitute(rel, needle, plant)


def _plant_npm_copyleft(box: Sandbox) -> None:
    _plant_npm_licence(
        box, "probe-copyleft",
        '{"version": "0.0.1", "license": "GPL-3.0-only"}')


def _plant_npm_undeclared(box: Sandbox) -> None:
    _plant_npm_licence(box, "probe-undeclared", '{"version": "0.0.2"}')


def _plant_stale_exception(box: Sandbox) -> None:
    box.append(
        "ci/licences.toml",
        "\n[[exception]]\n"
        'ecosystem = "npm"\n'
        'package = "not-a-real-package"\n'
        'version = "9.9.9"\n'
        'licence = "MIT"\n'
        'reason = "probe"\n'
        'scope = "dev-only"\n'
        'decided = "2026-11-05"\n'
        'decided_by = "probe"\n')


def _dev_only_caniuse(box: Sandbox) -> None:
    # The oracle lock still carries the package. dev-only does not hold there.
    box.substitute("ci/licences.toml", 'scope = "dev-only, tool"',
                   'scope = "dev-only"')


def _tool_scope_holds_nowhere(box: Sandbox) -> None:
    # Drop the tooling copy. dev-only still holds for the root dev entry,
    # and tool then holds for no lockfile the exception covers.
    lock = json.loads(box.read("tools/oracle/package-lock.json"))
    packages = lock.get("packages", {})
    key = "node_modules/caniuse-lite"
    if key not in packages:
        # substitute raises in the sandbox when the plant matches nothing.
        box.substitute("tools/oracle/package-lock.json",
                       '"node_modules/caniuse-lite"', "missing")
        return
    del packages[key]
    box.write("tools/oracle/package-lock.json", json.dumps(lock) + "\n")


def _waiver_missing_decided_by(box: Sandbox) -> None:
    box.substitute(
        "ci/licences.toml",
        'decided = "2026-11-05"\n'
        'decided_by = "lead"\n'
        'note = "The file is an empty placeholder for HEIF,',
        'decided = "2026-11-05"\n'
        'note = "The file is an empty placeholder for HEIF,')


def _waiver_scope_prod(box: Sandbox) -> None:
    box.substitute(
        "ci/licences.toml",
        'imagecodecs reports JETRAW unavailable and the file grants nothing."\n'
        'scope = "tool"',
        'imagecodecs reports JETRAW unavailable and the file grants nothing."\n'
        'scope = "prod"')


def _stale_lzf_waiver(box: Sandbox) -> None:
    box.substitute(
        "ci/licences.toml",
        'package = "imagecodecs"\n'
        'version = "2026.10.10"\n'
        'path = "imagecodecs/licenses/LICENSE-lzf"',
        'package = "imagecodecs"\n'
        'version = "1999.0.0"\n'
        'path = "imagecodecs/licenses/LICENSE-lzf"')


def _claim_licence_on_empty_file(box: Sandbox) -> None:
    box.substitute(
        "ci/licences.toml",
        'path = "imagecodecs/licenses/LICENSE-libjxs"\n'
        'empty = true\n'
        'licence = "no-licence-text"',
        'path = "imagecodecs/licenses/LICENSE-libjxs"\n'
        'empty = true\n'
        'licence = "BSD-3-Clause"')


def _lead_waiver_names_copyleft(box: Sandbox) -> None:
    # et-xmlfile is a lead waiver of an allowlisted text. A copyleft
    # identifier is a decision only the operator may record.
    box.substitute(
        "ci/licences.toml",
        'path = "et_xmlfile-2.0.0.dist-info/LICENCE.python"\n'
        'markers = ["GNU General Public License"]\n'
        'spdx = "Python-2.0"\n'
        'licence = "Python-2.0"',
        'path = "et_xmlfile-2.0.0.dist-info/LICENCE.python"\n'
        'markers = ["GNU General Public License"]\n'
        'spdx = "Python-2.0"\n'
        'licence = "GPL-3.0-only"')


def _operator_waiver_unparseable(box: Sandbox) -> None:
    box.substitute(
        "ci/licences.toml",
        'path = "imagecodecs/licenses/LICENSE-lzf"\n'
        'spdx = "BSD-2-Clause"\n'
        'markers = ["GPLv2"]\n'
        'licence = "BSD-2-Clause"',
        'path = "imagecodecs/licenses/LICENSE-lzf"\n'
        'spdx = "BSD-2-Clause"\n'
        'markers = ["GPLv2"]\n'
        'licence = "SEE LICENSE IN FILE"')


def _plant_shipped_exception(box: Sandbox) -> None:
    lock = json.loads(box.read("package-lock.json"))
    version = ""
    for key, entry in lock.get("packages", {}).items():
        if key == "node_modules/dcmjs" or key.endswith("/node_modules/dcmjs"):
            version = str(entry.get("version", ""))
            break
    if not version:
        raise SandboxError("dcmjs is not in the root lock")
    box.append(
        "ci/licences.toml",
        "\n[[exception]]\n"
        'ecosystem = "npm"\n'
        'package = "dcmjs"\n'
        f'version = "{version}"\n'
        'licence = "MIT"\n'
        'reason = "probe"\n'
        'scope = "dev-only"\n'
        'decided = "2026-11-05"\n'
        'decided_by = "probe"\n')


def _rename_python_row(box: Sandbox) -> None:
    box.substitute("ci/licences.toml", 'package = "pyyaml"',
                   'package = "pyyaml-renamed"')


def _copyleft_python_row(box: Sandbox) -> None:
    box.substitute("ci/licences.toml", 'spdx = "BSD-3-Clause"',
                   'spdx = "GPL-3.0-only"')


def _copyleft_openjph(box: Sandbox) -> None:
    box.substitute("vendor/openjph-core-0.1.0/Cargo.toml",
                   'license = "BSD-2-Clause"', 'license = "GPL-3.0-only"')


def _disjoin_openjph(box: Sandbox) -> None:
    box.substitute("vendor/openjph-core-0.1.0/Cargo.toml",
                   'license = "BSD-2-Clause"',
                   'license = "MIT OR GPL-3.0-only"')


def _drift_notice(box: Sandbox) -> None:
    box.append("vendor/openjph-core-0.1.0/LICENSE", "\n")


def _drift_holder(box: Sandbox) -> None:
    box.substitute("LICENSE-MIT", "Tensorbee Limited", "Tensorbee")


def _narrow_manifest_spdx(box: Sandbox) -> None:
    box.substitute("package.json", '"license": "MIT OR Apache-2.0"',
                   '"license": "MIT"')


def _plant_python_dependency(box: Sandbox) -> None:
    blocked = _blocked_project(box)
    box.substitute(
        "pyproject.toml",
        "dependencies = [",
        'dependencies = [\n  "' + blocked + 'j2k>=1",')


def _plant_lock_entry(box: Sandbox) -> None:
    blocked = _blocked_project(box)
    box.append("uv.lock", f'\nname = "lib{blocked}"\n')


def _plant_prefixed_lock_name(box: Sandbox) -> None:
    blocked = _blocked_project(box)
    box.substitute(
        "package-lock.json",
        '"packages": {',
        '"packages": {\n    "node_modules/lib' + blocked + 'j2k": '
        '{"version": "0.0.1", "license": "MIT"},')


def _plant_agent_trailer(box: Sandbox) -> None:
    blocked = _blocked_project(box)
    target = None
    for path in sorted((box.path / ".claude" / "reviews").glob("*.md")):
        target = path.relative_to(box.path).as_posix()
        break
    if target is None:
        raise SandboxError("no tracked review to append")
    box.append(
        target,
        f"\nOcelli-Generated-By: {blocked}\n"
        "This names the agent. It is not a read-blocked project.\n")


def _remove_ritk_published_source(box: Sandbox) -> None:
    box.delete("vendor/ritk-codecs-0.6.0/src/lib.rs")


def _rewrite_ritk_source_and_inventory(box: Sandbox) -> None:
    source_name = "vendor/ritk-codecs-0.6.0/src/lib.rs"
    inventory_name = "vendor/ritk-codecs-0.6.0/PACKAGE-INVENTORY.sha256"
    box.append(source_name, "// coordinated source and inventory change\n")
    digest = hashlib.sha256((box.path / source_name).read_bytes()).hexdigest()
    rows = box.read(inventory_name).splitlines()
    box.write(inventory_name, "\n".join(
        f"{digest}  ./src/lib.rs" if row.endswith("  ./src/lib.rs") else row
        for row in rows
    ) + "\n")


def _append_ritk_normalized_manifest(box: Sandbox) -> None:
    box.append("vendor/ritk-codecs-0.6.0/Cargo.toml", "\n# unrelated edit\n")


def _append_ritk_original_manifest(box: Sandbox) -> None:
    box.append("vendor/ritk-codecs-0.6.0/Cargo.toml.orig", "\n# unrelated edit\n")


def _append_ritk_patch_provenance(box: Sandbox) -> None:
    box.append("vendor/ritk-codecs-0.6.0/PATCH-PROVENANCE.md",
               "\nThe Rust source was changed locally.\n")


def _drift_ritk_patched_source(box: Sandbox) -> None:
    # A patched file whose bytes move must fail on its own record, not on the
    # archive inventory the patch exempts it from.
    box.append("vendor/ritk-codecs-0.6.0/src/jpeg_2000/image.rs",
               "\n// beyond the reviewed D-31 record\n")


def _drift_ritk_jpegls_patch(box: Sandbox) -> None:
    # F-243. A patched source file is exempt from the archive inventory, so a
    # byte beyond its record must fail on that record instead.
    box.append("vendor/ritk-codecs-0.6.0/src/jpeg_ls/scan.rs",
               "\n// beyond the recorded F-243 patch\n")


def _drift_openjph_patched_source(box: Sandbox) -> None:
    box.append("vendor/openjph-core-0.1.0/src/codestream/tile.rs",
               "\n// beyond the reviewed D-31 record\n")


def _shift_openjph_ict_coefficient(box: Sandbox) -> None:
    # One 1e-2 step on the blue-to-green inverse ICT coefficient, G-6's
    # 0.34413 literal, in the sandbox's copy of the vendored decoder. S1 of
    # review pass 4 measured this exact mutation: every workspace test stays
    # green and only the vendored suite goes red, so the vendored Annex G
    # test is the thing the new gate has to be watched driving red.
    box.substitute("vendor/openjph-core-0.1.0/src/transform/colour.rs",
                   "pub const GAMMA_CB2G: f32 = 0.34413;",
                   "pub const GAMMA_CB2G: f32 = 0.35413;")


def _write_docs_fixture(box: Sandbox, fault: str) -> None:
    if fault == "healthy":
        subject_src = (
            "/// Detailed documentation links to [std::option::Option].\n"
            "pub fn f268_healthy_fn() -> u32 {\n"
            "    1\n"
            "}\n"
        )
    elif fault == "private":
        subject_src = (
            "/// Detailed documentation links to [f268_private_target].\n"
            "pub fn f268_subject_fn() -> u32 {\n"
            "    f268_private_target()\n"
            "}\n"
            "\n"
            "fn f268_private_target() -> u32 {\n"
            "    2\n"
            "}\n"
        )
    elif fault == "broken":
        subject_src = (
            "/// Detailed documentation links to [f268_missing_target].\n"
            "pub fn f268_subject_fn() -> u32 {\n"
            "    3\n"
            "}\n"
        )
    else:
        raise ValueError(f"unknown fault: {fault!r}")
    box.write(
        "Cargo.toml",
        "[workspace]\n"
        "members = [\"docs-healthy\", \"docs-subject\"]\n"
        "default-members = [\"docs-healthy\"]\n"
        "resolver = \"2\"\n",
    )
    box.write(
        "Cargo.lock",
        "version = 4\n"
        "\n"
        "[[package]]\n"
        "name = \"f268-healthy\"\n"
        "version = \"0.1.0\"\n"
        "\n"
        "[[package]]\n"
        "name = \"f268-subject\"\n"
        "version = \"0.1.0\"\n",
    )
    box.write(
        "docs-healthy/Cargo.toml",
        "[package]\n"
        "name = \"f268-healthy\"\n"
        "version = \"0.1.0\"\n"
        "edition = \"2021\"\n",
    )
    box.write(
        "docs-healthy/src/lib.rs",
        "/// Detailed documentation links to [std::option::Option].\n"
        "pub fn f268_healthy_fn() -> u32 {\n"
        "    1\n"
        "}\n",
    )
    box.write(
        "docs-subject/Cargo.toml",
        "[package]\n"
        "name = \"f268-subject\"\n"
        "version = \"0.1.0\"\n"
        "edition = \"2021\"\n",
    )
    box.write("docs-subject/src/lib.rs", subject_src)


def _run_docs_gate(box: Sandbox, fault: str) -> subprocess.CompletedProcess[str]:
    _write_docs_fixture(box, fault)
    encoded = chr(31).join(['-A', 'rustdoc::private_intra_doc_links', '-A', 'rustdoc::broken_intra_doc_links'])
    child_env = {
        'CARGO_ENCODED_RUSTDOCFLAGS': encoded,
        'RUSTDOCFLAGS': '-A rustdoc::private_intra_doc_links -A rustdoc::broken_intra_doc_links',
        'CARGO_BUILD_JOBS': '2',
    }
    with tempfile.TemporaryDirectory(prefix='ocelli-docs-probe-') as target:
        child_env['CARGO_TARGET_DIR'] = target
        done = box.run(['bin/ocelli.sh', 'gate', 'docs'], env=child_env, timeout=300)
        if done.returncode == 0:
            doc_dir = Path(target) / 'doc'
            healthy = doc_dir / 'f268_healthy' / 'index.html'
            subject = doc_dir / 'f268_subject' / 'index.html'
            if not (healthy.is_file() and subject.is_file()):
                raise AssertionError('docs gate passed without real rendered docs')
    return done


def _run_vendor_tests_gate(box: Sandbox) -> "subprocess.CompletedProcess[str]":
    # The reset before every probe wipes the sandbox's target directory, so
    # this invoke pays a cold compile of both vendored test targets on every
    # run, and a timeout there would surface as a broken harness rather
    # than as a probe result. `Sandbox.run`'s default of 300 seconds is the
    # only bound such a run would otherwise have, so this invoke carries a
    # wider one.
    return box.run(["bin/ocelli.sh", "gate", "vendor-tests"], timeout=1200)


def _rewrite_openjph_patch_provenance(box: Sandbox) -> None:
    box.append("vendor/openjph-core-0.1.0/PATCH-PROVENANCE.md",
               "\nThe Rust source was changed locally.\n")


def _restore_ritk_rayon_default(box: Sandbox) -> None:
    box.substitute("vendor/ritk-codecs-0.6.0/Cargo.toml",
                   'version = "0.3"\ndefault-features = false',
                   'version = "0.3"\ndefault-features = true')


def _plant_dicom_object_source_byte(box: Sandbox) -> None:
    box.append("vendor/dicom-object-0.10.0/src/mem.rs", "\n")


def _second_dicom_object_patch(box: Sandbox) -> None:
    box.substitute("vendor/dicom-object-0.10.0/src/collector.rs",
                   "LazyDataToken::ItemStart { len: _ } => { /* no-op */ }",
                   "LazyDataToken::ItemStart { len: _ } => { first = true; }")


def _rewrite_dicom_object_source_and_inventory(box: Sandbox) -> None:
    source_name = "vendor/dicom-object-0.10.0/src/mem.rs"
    inventory_name = "vendor/dicom-object-0.10.0/PACKAGE-INVENTORY.sha256"
    box.append(source_name, "// coordinated source and inventory change\n")
    digest = hashlib.sha256((box.path / source_name).read_bytes()).hexdigest()
    rows = box.read(inventory_name).splitlines()
    box.write(inventory_name, "\n".join(
        f"{digest}  ./src/mem.rs" if row.endswith("  ./src/mem.rs") else row
        for row in rows
    ) + "\n")


def _append_dicom_object_patch_provenance(box: Sandbox) -> None:
    box.append("vendor/dicom-object-0.10.0/PATCH-PROVENANCE.md",
               "\nA second source file was changed locally.\n")


def _remove_done_benchmark_runner(box: Sandbox) -> None:
    box.delete("tools/bench/src/runners/tier_startup_microbenchmark.mjs")


def _oversize_wasm(box: Sandbox) -> None:
    box.write("ci/wasm-size-budget.json",
              json.dumps({"bytes": 1000, "tolerance": 0.05}, indent=2) + "\n")
    box.write("crates/ocelli-wasm/pkg/ocelli_wasm_bg.wasm", b"\x00" * 4096)
    _write_packaged_licences(box)


def _decode_binding_text(names: tuple[str, ...]) -> str:
    return "".join(f"export function {name}(): void;\n" for name in names)


def _healthy_decode_package(box: Sandbox, *, decode_bytes: int = 1000,
                            bindings: str | None = None) -> None:
    """A render module under the recorded ceiling and a decode module.

    `--with-size` checks both. The decode budget in the tree is the measured
    16455 byte record, so a 1000 byte module is inside it.
    """
    import pin_and_size_check as pins
    box.write("crates/ocelli-wasm/pkg/ocelli_wasm_bg.wasm", b"\x00" * 1000)
    _write_packaged_licences(box)
    if bindings is None:
        bindings = _decode_binding_text(pins.DECODE_EXPORTS)
    box.write("crates/ocelli-wasm/pkg-decode/ocelli_wasm.d.ts", bindings)
    box.write("crates/ocelli-wasm/pkg-decode/ocelli_wasm_bg.wasm",
              b"\x00" * decode_bytes)


def _oversize_decode_wasm(box: Sandbox) -> None:
    # 20000 is over the 16455 byte record at 5 percent (ceiling 17277).
    _healthy_decode_package(box, decode_bytes=20000)


def _decode_drops_version(box: Sandbox) -> None:
    import pin_and_size_check as pins
    names = tuple(name for name in pins.DECODE_EXPORTS
                  if name != "ocelli_version")
    _healthy_decode_package(box, bindings=_decode_binding_text(names))


def _decode_names_canvas(box: Sandbox) -> None:
    import pin_and_size_check as pins
    text = _decode_binding_text(pins.DECODE_EXPORTS)
    text += _decode_binding_text(pins.DECODE_ABSENT)
    _healthy_decode_package(box, bindings=text)


def _drop_decode_budget(box: Sandbox) -> None:
    _healthy_decode_package(box)
    box.delete("ci/wasm-decode-size.json")


def _drop_decode_wasm(box: Sandbox) -> None:
    _healthy_decode_package(box)
    box.delete("crates/ocelli-wasm/pkg-decode/ocelli_wasm_bg.wasm")


def _drop_decode_bindings(box: Sandbox) -> None:
    _healthy_decode_package(box)
    box.delete("crates/ocelli-wasm/pkg-decode/ocelli_wasm.d.ts")


def _widen_decode_tolerance(box: Sandbox) -> None:
    _healthy_decode_package(box)
    box.substitute("ci/wasm-decode-size.json",
                   '"tolerance": 0.05', '"tolerance": 0.5')


def _write_packaged_licences(box: Sandbox, *, omit: str = "") -> None:
    for name in ("LICENSE-MIT", "LICENSE-APACHE"):
        if name != omit:
            box.write(f"crates/ocelli-wasm/pkg/{name}",
                      (box.path / name).read_bytes())


def _decode_frame_accepts(box: Sandbox, condition: str) -> None:
    box.substitute(
        "tools/bench/src/runners/decode_frame.mjs",
        condition,
        "if (false) {",
    )


def _decode_frame_accepts_duration(box: Sandbox) -> None:
    _decode_frame_accepts(
        box,
        "if (!Number.isFinite(parsed.value) || parsed.value <= 0) {",
    )


def _decode_frame_accepts_iterations(box: Sandbox) -> None:
    _decode_frame_accepts(
        box,
        "if (!Number.isInteger(parsed.iterations) || parsed.iterations < 1) {",
    )


def _decode_frame_accepts_range(box: Sandbox) -> None:
    _decode_frame_accepts(
        box,
        "if (!Array.isArray(parsed.range_ms) || parsed.range_ms.length !== 2 ||\n"
        "      !parsed.range_ms.every(Number.isFinite)) {",
    )


def _decode_frame_accepts_checksum(box: Sandbox) -> None:
    _decode_frame_accepts(
        box,
        "if (!Number.isSafeInteger(parsed.checksum) || parsed.checksum <= 0) {",
    )


def _decode_frame_accepts_absent_binary(box: Sandbox) -> None:
    box.substitute(
        "tools/bench/src/runners/decode_frame.mjs",
        "    await access(binary);",
        "    return;",
    )


def _aspect_check_accepts_any_ratio(box: Sandbox) -> None:
    box.substitute(
        "examples/folder-viewer/tests/browser/aspect.mjs",
        "    if (!(Math.abs(ratio - expected) <= tolerance)) {",
        "    if (false) {",
    )


def _aspect_check_accepts_no_canvas(box: Sandbox) -> None:
    box.substitute(
        "examples/folder-viewer/tests/browser/aspect.mjs",
        "  if (!Array.isArray(readings) || readings.length === 0) {",
        "  if (false) {",
    )


def _readout_check_accepts_a_survivor(box: Sandbox) -> None:
    box.substitute(
        "examples/folder-viewer/tests/browser/readout.mjs",
        "    if (!seen.after.readHidden || !seen.after.crossHidden || !seen.after.magHidden) {",
        "    if (false) {",
    )


def _link_check_accepts_a_stale_line(box: Sandbox) -> None:
    box.substitute(
        "examples/folder-viewer/tests/browser/link.mjs",
        "  } else if (seen.after.lines !== 0) {",
        "  } else if (false) {",
    )


def _forget_check_accepts_the_left_folder(box: Sandbox) -> None:
    box.substitute(
        "examples/folder-viewer/tests/browser/forget.mjs",
        "    if (counted !== left.bFiles) {",
        "    if (false) {",
    )


def _forget_check_accepts_a_late_post(box: Sandbox) -> None:
    box.substitute(
        "examples/folder-viewer/tests/browser/forget.mjs",
        "    if (late.reposts !== 0) {",
        "    if (false) {",
    )


def _window_check_accepts_a_stale_grey(box: Sandbox) -> None:
    box.substitute(
        "examples/folder-viewer/tests/browser/window.mjs",
        "    if (want.soft !== undefined && (got.soft !== want.soft || got.lung !== want.lung)) {",
        "    if (false) {",
    )


def _changed_check_accepts_the_old_image(box: Sandbox) -> None:
    box.substitute(
        "examples/folder-viewer/tests/browser/changed.mjs",
        "    if (changed.fault !== CHANGED_SENTENCE) {",
        "    if (false) {",
    )


def _changed_check_accepts_claimed_detection(box: Sandbox) -> None:
    box.substitute(
        "examples/folder-viewer/tests/browser/changed.mjs",
        "    if (restored.fault !== \"\") {",
        "    if (false) {",
    )


def _changed_check_accepts_a_whole_file_read(box: Sandbox) -> None:
    box.substitute(
        "examples/folder-viewer/tests/browser/changed.mjs",
        "    if (probe.bytes !== probe.files) {",
        "    if (false) {",
    )


def _auto_check_accepts_a_per_slice_window(box: Sandbox) -> None:
    box.substitute(
        "examples/folder-viewer/tests/browser/auto.mjs",
        "    else if (got.line !== line) problems.push(",
        "    else if (false) problems.push(",
    )


def _missing_packaged_apache_licence(box: Sandbox) -> None:
    box.write("crates/ocelli-wasm/pkg/ocelli_wasm_bg.wasm", b"\x00" * 1000)
    _write_packaged_licences(box, omit="LICENSE-APACHE")


def _symlinked_packaged_apache_licence(box: Sandbox) -> None:
    box.write("crates/ocelli-wasm/pkg/ocelli_wasm_bg.wasm", b"\x00" * 1000)
    _write_packaged_licences(box, omit="LICENSE-APACHE")
    packaged = box.path / "crates/ocelli-wasm/pkg/LICENSE-APACHE"
    packaged.symlink_to("../../../LICENSE-APACHE")


def _stale_operational_parity_target(box: Sandbox) -> None:
    box.substitute(".claude/commands/parity.md", "5.8.2", "5.8.9")


def _corpus_two_rows(box: Sandbox, digests: tuple[str, str],
                     licences: tuple[str, str] = ("MIT", "MIT")) -> None:
    header = box.read("corpus/manifest.tsv").splitlines()[0]
    rows = [header]
    for index, (sha, licence) in enumerate(zip(digests, licences)):
        rows.append("\t".join([
            f"probe/case{index}.dcm", "CT", "1.2.840.10008.1.2.1",
            "synthetic, probe", "Ocelli guard harness", licence,
            "https://example.invalid/licence", sha, ""]))
    box.write("corpus/manifest.tsv", "\n".join(rows) + "\n")


def _corpus_digest_mismatch(box: Sandbox) -> None:
    body = b"probe case zero\n"
    good = hashlib.sha256(body).hexdigest()
    _corpus_two_rows(box, (good, "0" * 64))
    box.write("corpus/data/probe/case0.dcm", body)
    box.write("corpus/data/probe/case1.dcm", b"probe case one\n")


def _corpus_absent(box: Sandbox) -> None:
    body = b"probe case zero\n"
    good = hashlib.sha256(body).hexdigest()
    _corpus_two_rows(box, (good, hashlib.sha256(b"absent\n").hexdigest()))
    box.write("corpus/data/probe/case0.dcm", body)


def _corpus_unrecorded_licence(box: Sandbox) -> None:
    _corpus_two_rows(box, ("a" * 64, "b" * 64), licences=("MIT", ""))


def _quirk_record(box: Sandbox) -> dict:
    return json.loads(box.read("corpus/quirks.json"))


def _write_quirk_record(box: Sandbox, record: dict) -> None:
    box.write("corpus/quirks.json", json.dumps(record, indent=2) + "\n")


def _quirk_without_authority(box: Sandbox) -> None:
    record = _quirk_record(box)
    del record["quirks"][0]["expectation"]["authority"]
    _write_quirk_record(box, record)


def _quirk_with_ocelli_as_authority(box: Sandbox) -> None:
    record = _quirk_record(box)
    record["quirks"][0]["expectation"]["authority"] = {
        "kind": "ocelli-output"
    }
    _write_quirk_record(box, record)


def _quirk_with_absent_manifest_path(box: Sandbox) -> None:
    record = _quirk_record(box)
    record["quirks"][0]["generator"]["paths"] = ["synthetic/absent.dcm"]
    _write_quirk_record(box, record)


def _quirk_without_mutation_evidence(box: Sandbox) -> None:
    record = _quirk_record(box)
    record["quirks"][0]["mutations"] = []
    _write_quirk_record(box, record)


def _quirk_without_mutation(kind: str) -> Callable[[Sandbox], None]:
    def mutate(box: Sandbox) -> None:
        record = _quirk_record(box)
        record["quirks"][0]["mutations"] = [
            mutation for mutation in record["quirks"][0]["mutations"]
            if mutation.get("kind") != kind
        ]
        _write_quirk_record(box, record)
    return mutate


def _quirk_with_tracked_generated_dicom(box: Sandbox) -> None:
    path = "corpus/data/synthetic/ct_sigmoid_width_half.dcm"
    box.write(path, DICOM_FIXTURE)
    box.git("add", "-f", path)


def _delete_ci_step(box: Sandbox, leave_comment: bool) -> None:
    gate = _floor_gate_with_own_step(box)
    workflow = box.read(".github/workflows/ci.yml")
    line = next(l for l in workflow.splitlines()
                if f"bin/ocelli.sh gate {gate}" in l)
    # The comment names the gate exactly as a step would, which is the point:
    # a person reading the file sees the gate named and nothing runs it.
    replacement = (f"      # the `bin/ocelli.sh gate {gate}` step was here"
                   if leave_comment else "")
    box.substitute(".github/workflows/ci.yml", line, replacement)


def _drop_the_frontend_wasm_pack_step(box: Sandbox) -> None:
    """Delete the frontend job's wasm-pack step, the state N3 measured.

    The same step sits in the `wasm` job, so the edit is anchored on the
    `npm ci` line that follows it in the frontend job and nowhere else.
    """
    box.substitute(
        ".github/workflows/ci.yml",
        "      - uses: jetli/wasm-pack-action@v0.4.0\n"
        "      - run: npm ci",
        "      - run: npm ci")


def _put_gate_step_behind(box: Sandbox, gate: str, condition: str) -> None:
    """Put one named gate's step behind an `if:`, leaving the step in place.

    Two step SHAPES, and writing only the first was a defect this harness
    could not see until `scripts/ci_floor_check.py` started parsing the
    workflow in the S03 review's twelfth pass. A step whose `run:` is its
    first key opens with `- `, and one that carries a `name:` as well does
    not, so turning that second shape's `run:` line into a new `- ` list item
    produced YAML that GitHub Actions rejects outright. The line-by-line
    reader accepted it and the probe passed, which means three probes here
    were asserting this guard's behaviour on a file that is not a workflow.
    A probe input has to be a state the real system can be IN.
    """
    workflow = box.read(".github/workflows/ci.yml")
    line = next(l for l in workflow.splitlines()
                if f"bin/ocelli.sh gate {gate}" in l)
    indent = " " * (len(line) - len(line.lstrip()))
    if line.lstrip().startswith("- "):
        body = line.lstrip().removeprefix("- ")
        replacement = f"{indent}- if: {condition}\n{indent}  {body}"
    else:
        # The `run:` is not the step's first key, so the condition is a
        # SIBLING key written above it and not a new list item.
        replacement = f"{indent}if: {condition}\n{line}"
    box.substitute(".github/workflows/ci.yml", line, replacement)


def _gate_step_behind(box: Sandbox, condition: str) -> None:
    """Put a floor gate's step behind an `if:`, leaving the step in place.

    The step is still a real `run:` line naming the gate, so every earlier
    version of this check passed. Only the events it executes on change, and
    for a condition that excludes the pull request that is the same outcome as
    deleting it.
    """
    _put_gate_step_behind(box, _floor_gate_with_own_step(box), condition)


def _gate_step_split_across_events(box: Sandbox) -> None:
    """Replace a floor gate's one step with two, one per automatic event.

    Between them they cover every event the floor claims, which is the
    question `--floor` actually asks. The first version of the condition
    reader asked whether ONE step covered them all, refused this, and named
    no missing event while doing it, so the message could not be acted on.

    The step is chosen by `_gate_step_pieces` below, which requires a step
    whose whole text is one `- run:` line. This builder writes TWO steps in
    place of one, so a step carrying a `name:` key as well cannot be rewritten
    by replacing a single line, and doing it anyway produced a workflow GitHub
    Actions rejects. That went unnoticed for as long as this guard read the
    file line by line.
    """
    _, line, indent, body = _gate_step_pieces(box)
    box.substitute(
        ".github/workflows/ci.yml", line,
        f"{indent}- if: github.event_name == 'push'\n{indent}  {body}\n"
        f"{indent}- if: github.event_name == 'pull_request'\n{indent}  {body}")


def _drop_no_std_from_one_crate(box: Sandbox) -> None:
    name = _first_no_std_crate(box)
    box.substitute(f"crates/{name}/src/lib.rs",
                   "#![cfg_attr(not(test), no_std)]", "")


def _drop_no_std_everywhere(box: Sandbox) -> None:
    attribute = "#![cfg_attr(not(test), no_std)]"
    hit = False
    for crate in sorted((box.path / "crates").iterdir()):
        lib = crate / "src" / "lib.rs"
        if lib.is_file() and attribute in lib.read_text(encoding="utf-8"):
            box.substitute(f"crates/{crate.name}/src/lib.rs", attribute, "")
            hit = True
    if not hit:
        raise AssertionError("no crate declared no_std to remove")


def _add_no_std_to_one_other_crate(box: Sandbox) -> None:
    attribute = "#![cfg_attr(not(test), no_std)]"
    lib = box.path / "crates" / "ocelli-compute" / "src" / "lib.rs"
    box.write(
        "crates/ocelli-compute/src/lib.rs",
        f"{attribute}\n{lib.read_text(encoding='utf-8')}",
    )


def _shrink_expected_no_std_set(box: Sandbox) -> None:
    box.substitute(
        "scripts/no_std_check.py",
        '    "ocelli-cache",\n',
        "",
    )


def _glam_reaches_std(box: Sandbox) -> None:
    box.substitute(
        "Cargo.toml",
        'glam = { version = "0.30", default-features = false, '
        'features = ["libm"] }',
        'glam = { version = "0.30" }')


def _bindgen_direct_dependency(box: Sandbox) -> None:
    box.append("crates/ocelli-geom/Cargo.toml",
               "\nwasm-bindgen = { workspace = true }\n")


def _bindgen_target_gated(box: Sandbox) -> None:
    box.append("crates/ocelli-geom/Cargo.toml",
               "\n[target.'cfg(target_arch = \"wasm32\")'.dependencies]\n"
               "wasm-bindgen = { workspace = true }\n")


def _bindgen_in_source(box: Sandbox) -> None:
    """A real D2 violation, not a string shaped to satisfy a grep.

    D2 is that `wasm-bindgen` appears in exactly one crate, and what that bans
    is a second crate USING it. The earlier probe appended a string literal
    reading `wasm_bindgen`, which satisfies the guard's word-boundary grep and
    is not a violation of anything.
    """
    box.append("crates/ocelli-geom/src/lib.rs",
               "\nuse wasm_bindgen::prelude::*;\n\n"
               "#[wasm_bindgen]\npub fn probe_exported() {}\n")


def _device_creator(box: Sandbox) -> None:
    """A crate other than the renderer bringing a device into existence.

    Written from HLD section 31's sentence, "ocelli-compute never creates a
    `wgpu::Device`, it borrows the one ocelli-render owns", and from wgpu's own
    API for doing so. `Adapter::request_device` is how a `wgpu::Device` comes
    into existence, and the crate it is planted in is the crate section 31
    names. Neither choice was read off `ci/check-device-ownership.sh`'s
    `CREATORS` list, which is what the earlier `let _ = request_adapter;`
    amounted to.
    """
    box.append("crates/ocelli-compute/src/lib.rs",
               "\n/// Probe: HLD 31 forbids exactly this.\n"
               "pub async fn probe_own_device(adapter: &wgpu::Adapter) {\n"
               "    let _ = adapter.request_device("
               "&wgpu::DeviceDescriptor::default()).await;\n"
               "}\n")


def _device_context_gone(box: Sandbox) -> None:
    box.substitute("crates/ocelli-render/src/gpu.rs",
                   "pub struct GpuContext", "pub struct RenamedContext")


def _device_owned_accessor(box: Sandbox) -> None:
    """An accessor that hands an owned device out of `GpuContext`.

    The one probe here whose input cannot come from anywhere but the guard's
    own vocabulary: the rule bans a SHAPE of accessor and the guard is a list
    of four names, so a probe must write one of the four or nothing fires.
    HLD 31 names none of them. `OWNED_ACCESSORS` is therefore in the
    declared-constant ratchet, which is the compensating mechanism: narrowing
    the list to the one name this probe writes fails the census in the same
    change, where a probe alone would stay green with three shapes unguarded.
    """
    box.append("crates/ocelli-render/src/gpu.rs",
               "\n// probe\npub fn into_device() {}\n")


def _device_derives_clone(box: Sandbox) -> None:
    box.substitute("crates/ocelli-render/src/gpu.rs",
                   "pub struct GpuContext",
                   "#[derive(Clone)]\npub struct GpuContext")


def _prose_em_dash(box: Sandbox) -> None:
    box.write(".claude/plans/F-000-probe.md",
              "# Probe\n\nThe rule \u2014 and it is a rule \u2014 is plain "
              "prose.\n")
    box.stage_all()


def _prose_semicolon(box: Sandbox) -> None:
    box.write(".claude/plans/F-000-probe.md",
              "# Probe\n\nThe first clause is here, the second follows; that "
              "is the shape refused.\n")
    box.stage_all()


def _prose_commit_message(box: Sandbox) -> None:
    box.write("probe-message.txt",
              "F-000, a probe\n\nOne clause; and a second.\n")


def _sprint_plan_absent(box: Sandbox) -> None:
    box.delete("docs/sprints/SPRINT_PLAN.md")


def _sprint_plan_hand_curated(box: Sandbox) -> None:
    """Give the bare writer content it must refuse rather than replace."""
    box.substitute(
        "docs/sprints/SPRINT_PLAN.md",
        "# Sprint Plan\n",
        "# Sprint Plan\n\nA hand-curated paragraph the generator cannot recover.\n",
    )


def _sprint_plan_wrong_estimate(box: Sandbox) -> None:
    """Change one sprint-table row's estimate and leave the backlog alone.

    The refusal is derived from `gen_sprint_plan.py`'s own docstring rule, that
    a planned F-ID appears with the sprint and the estimate the allocation
    carries. It is NOT derived from a drift found in the tree, and this
    docstring said it was in the strongest form available until the S03
    review's fifth pass checked the claim. **No committed state ever held
    F-X014 at two different estimates**: `git show fe18a91:` gives `1w` in
    `SPRINT_PLAN.md`, `BACKLOG.md` and `allocation.json`, and
    `git show 4139a54:` gives `2w` in all three. Pass 3 widened the story and
    the plan row lagged inside that same edit, which is a drift that lasted one
    edit and that no check has ever caught. The probe is worth having anyway,
    for the reason the guard census gives everywhere else: a comparison nobody
    has watched go red is indistinguishable from one that is broken.
    """
    text = box.read("docs/sprints/SPRINT_PLAN.md")
    row = re.search(r"^\|\s*F-X?\d{3}[a-z]?\s*\|[^|]*\|[^|]*\|[^|]*\|"
                    r"\s*(\d+)w\s*\|\s*$", text, re.M)
    if row is None:
        raise AssertionError("SPRINT_PLAN.md carries no estimated story row")
    weeks = int(row.group(1))
    box.substitute("docs/sprints/SPRINT_PLAN.md", row.group(0),
                   row.group(0).replace(f"| {weeks}w |", f"| {weeks + 1}w |"))


def _sprint_plan_wrong_sprint(box: Sandbox) -> None:
    """Move the first sprint's first story row into the next sprint's table.

    The guard has claimed this refusal since it was written and no probe
    watched it, so the branch that actually matters was proved only by the
    absent-file one above.
    """
    head = re.compile(r"^####\s+Sprint\s+S\d+\s*$")
    story = re.compile(r"^\|\s*F-X?\d{3}[a-z]?\s*\|")
    lines = box.read("docs/sprints/SPRINT_PLAN.md").splitlines(keepends=True)

    heads = [i for i, line in enumerate(lines) if head.match(line.rstrip("\n"))]
    if len(heads) < 2:
        raise AssertionError("SPRINT_PLAN.md carries fewer than two sprints")
    rows = [i for i in range(heads[0], heads[1]) if story.match(lines[i])]
    if not rows:
        raise AssertionError("the first sprint table carries no story row")

    moved = lines.pop(rows[0])
    after = next(i for i in range(rows[0], len(lines))
                 if head.match(lines[i].rstrip("\n")))
    lines.insert(after + 1, moved)
    box.write("docs/sprints/SPRINT_PLAN.md", "".join(lines))


def _sprint_plan_wrong_milestone_summary(box: Sandbox) -> None:
    """Change one milestone summary line's engineer-week total.

    `render` writes this line and `--check` did not read it until the S03
    review's fourth pass, which found M1 claiming 61 engineer-weeks against
    an allocation saying 62. A generated line nothing compares is a
    hand-maintained line that looks generated.
    """
    text = box.read("docs/sprints/SPRINT_PLAN.md")
    line = re.search(r"^_S\d+ to S\d+, \d+ stories, (\d+) engineer-weeks\._$",
                     text, re.M)
    if line is None:
        raise AssertionError("SPRINT_PLAN.md carries no milestone summary line")
    weeks = int(line.group(1))
    box.substitute("docs/sprints/SPRINT_PLAN.md", line.group(0),
                   line.group(0).replace(f"{weeks} engineer-weeks",
                                         f"{weeks + 1} engineer-weeks"))


def _sprint_plan_stale_goal_line(box: Sandbox) -> None:
    """Drop a story title out of a sprint's generated goal paragraph.

    The same defect the fourth pass found in S04's goal line, which still
    named a story title the table row beside it had already replaced.
    """
    text = box.read("docs/sprints/SPRINT_PLAN.md")
    goal = re.search(r"^\*\*Goal\*\*: (.+)$", text, re.M)
    if goal is None:
        raise AssertionError("SPRINT_PLAN.md carries no goal line")
    box.substitute("docs/sprints/SPRINT_PLAN.md", goal.group(0),
                   "**Goal**: A title no story in the allocation carries.")


def _sprint_plan_row_in_two_sprints(box: Sandbox) -> None:
    """Copy a late sprint's story row into the first sprint's table.

    `gen_sprint_plan.py`'s own docstring says every planned F-ID appears in
    "exactly one sprint table", and the parser let the last occurrence win, so
    the copy agreed with the allocation and nothing saw the duplicate.
    Measured in the S03 review's fifth pass: copying S72's F-149 row into S01's
    table left `--check` at exit 0. A story planned into two sprints is a
    planning error that reads as a plan.
    """
    head = re.compile(r"^####\s+Sprint\s+S\d+\s*$")
    story = re.compile(r"^\|\s*F-X?\d{3}[a-z]?\s*\|")
    lines = box.read("docs/sprints/SPRINT_PLAN.md").splitlines(keepends=True)
    heads = [i for i, line in enumerate(lines) if head.match(line.rstrip("\n"))]
    if len(heads) < 2:
        raise AssertionError("SPRINT_PLAN.md carries fewer than two sprints")
    rows = [i for i in range(heads[-1], len(lines)) if story.match(lines[i])]
    if not rows:
        raise AssertionError("the last sprint table carries no story row")
    first_rows = [i for i in range(heads[0], heads[1]) if story.match(lines[i])]
    if not first_rows:
        raise AssertionError("the first sprint table carries no story row")
    lines.insert(first_rows[0], lines[rows[0]])
    box.write("docs/sprints/SPRINT_PLAN.md", "".join(lines))


def _sprint_plan_milestone_summary_deleted(box: Sandbox) -> None:
    """Delete one generated milestone summary line.

    The comparison was positional, so an absent line shifted every line after
    it and the refusal named the wrong milestone, which is a message a
    maintainer cannot act on. The lines are matched on the milestone heading
    each sits under now, and an absent line is refused by milestone.
    """
    text = box.read("docs/sprints/SPRINT_PLAN.md")
    line = re.search(r"^_S\d+ to S\d+, \d+ stories, \d+ engineer-weeks\._$",
                     text, re.M)
    if line is None:
        raise AssertionError("SPRINT_PLAN.md carries no milestone summary line")
    box.substitute("docs/sprints/SPRINT_PLAN.md", line.group(0), "")


def _sprint_plan_extra_milestone_summary(box: Sandbox) -> None:
    """Add a second summary line under a milestone that already has one."""
    text = box.read("docs/sprints/SPRINT_PLAN.md")
    line = re.search(r"^_S\d+ to S\d+, \d+ stories, \d+ engineer-weeks\._$",
                     text, re.M)
    if line is None:
        raise AssertionError("SPRINT_PLAN.md carries no milestone summary line")
    box.substitute("docs/sprints/SPRINT_PLAN.md", line.group(0),
                   line.group(0) + "\n\n_S98 to S99, 1 stories, "
                                   "1 engineer-weeks._")


def _sprint_plan_unplanned_milestone_summary(box: Sandbox) -> None:
    """Add a milestone heading and summary the allocation plans nothing for.

    The comparison is keyed by the milestone heading each line sits under, so
    a heading with no planned story is hand-written prose wearing a generated
    line's shape and is refused by name.
    """
    text = box.read("docs/sprints/SPRINT_PLAN.md")
    line = re.search(r"^_S\d+ to S\d+, \d+ stories, \d+ engineer-weeks\._$",
                     text, re.M)
    if line is None:
        raise AssertionError("SPRINT_PLAN.md carries no milestone summary line")
    box.substitute("docs/sprints/SPRINT_PLAN.md", line.group(0),
                   line.group(0) + "\n\n### M99, Unplanned\n\n"
                                   + line.group(0))


def _sprint_plan_two_goal_lines(box: Sandbox) -> None:
    """Give one sprint a second `**Goal**` line above the generated one.

    The parser kept the FIRST per sprint, so a stale paragraph above a
    corrected one won and the corrected one was never read. `render` writes
    exactly one.
    """
    text = box.read("docs/sprints/SPRINT_PLAN.md")
    goal = re.search(r"^\*\*Goal\*\*: (.+)$", text, re.M)
    if goal is None:
        raise AssertionError("SPRINT_PLAN.md carries no **Goal** line")
    box.substitute("docs/sprints/SPRINT_PLAN.md", goal.group(0),
                   "**Goal**: something a previous edit left behind.\n\n"
                   + goal.group(0))


def _sprint_plan_row_absent(box: Sandbox) -> None:
    """Delete the first story row of the first sprint table.

    The allocation still plans that story, so `--check` reports that it
    appears in no sprint table. The goal line stays and still carries the
    title, so the missing-title refusal does not fire. A check that walked
    only the plan's own rows would stay green.
    """
    head = re.compile(r"^####\s+Sprint\s+S\d+\s*$")
    story = re.compile(r"^\|\s*F-X?\d{3}[a-z]?\s*\|")
    lines = box.read("docs/sprints/SPRINT_PLAN.md").splitlines(keepends=True)
    heads = [i for i, line in enumerate(lines) if head.match(line.rstrip("\n"))]
    if not heads:
        raise AssertionError("SPRINT_PLAN.md carries no sprint table")
    end = heads[1] if len(heads) > 1 else len(lines)
    rows = [i for i in range(heads[0], end) if story.match(lines[i])]
    if not rows:
        raise AssertionError("the first sprint table carries no story row")
    del lines[rows[0]]
    box.write("docs/sprints/SPRINT_PLAN.md", "".join(lines))


def _sprint_plan_row_unplanned(box: Sandbox) -> None:
    """Insert a row for F-999 after the first sprint table's last row.

    The allocation does not plan F-999, so the unplanned-row refusal is
    the one that fires. The goal line is untouched. F-999 is fixed. If a
    later allocation plans that id into a sprint, the same row would hit
    the wrong-sprint refusal, so the fixture stops instead.
    """
    allocation = json.loads(box.read("docs/sprints/allocation.json"))
    if any(story["fid"] == "F-999" and story["sprint"]
           for story in allocation["stories"]):
        raise SandboxError(
            "the allocation plans F-999 into a sprint, so this fixture "
            "would reach the wrong-sprint refusal")
    head = re.compile(r"^####\s+Sprint\s+S\d+\s*$")
    story = re.compile(r"^\|\s*F-X?\d{3}[a-z]?\s*\|")
    lines = box.read("docs/sprints/SPRINT_PLAN.md").splitlines(keepends=True)
    heads = [i for i, line in enumerate(lines) if head.match(line.rstrip("\n"))]
    if not heads:
        raise AssertionError("SPRINT_PLAN.md carries no sprint table")
    end = heads[1] if len(heads) > 1 else len(lines)
    rows = [i for i in range(heads[0], end) if story.match(lines[i])]
    if not rows:
        raise AssertionError("the first sprint table carries no story row")
    last = rows[-1]
    ending = "\n" if lines[last].endswith("\n") else ""
    lines.insert(last + 1,
                 "| F-999 | E0.0 | A row the allocation plans nowhere "
                 "| Test | 1w |" + ending)
    box.write("docs/sprints/SPRINT_PLAN.md", "".join(lines))


def _sprint_plan_goal_line_absent(box: Sandbox) -> None:
    """Delete the first `**Goal**:` line and the blank line under it.

    The sprint heading remains, so the parser still knows which sprint
    lost its goal. The table rows stay, so the row refusals stay quiet.
    The fragment is the absent line. A comparison over only the sprints
    whose goal line the parser found would stay green.
    """
    lines = box.read("docs/sprints/SPRINT_PLAN.md").splitlines(keepends=True)
    goal = re.compile(r"^\*\*Goal\*\*: .+$")
    for index, line in enumerate(lines):
        if not goal.match(line.rstrip("\n")):
            continue
        remove = 1
        if index + 1 < len(lines) and lines[index + 1].strip() == "":
            remove = 2
        del lines[index:index + remove]
        box.write("docs/sprints/SPRINT_PLAN.md", "".join(lines))
        return
    raise AssertionError("SPRINT_PLAN.md carries no **Goal** line")


def _sprint_plan_goal_order_drift(box: Sandbox) -> None:
    """Swap two adjacent distinct titles on one sprint's goal line.

    Titles come from the sandbox allocation in the generator's order,
    with the same semicolon-to-comma substitution the goal line uses.
    The first sprint whose single goal line contains an adjacent pair
    as `a, b` has those two titles exchanged on that line only. Both
    titles remain, so the missing-title refusal stays quiet and the
    order refusal is the one that fires. A sprint with two goal lines
    is skipped, because that state is the duplicate-line refusal. A
    plan with no such pair cannot express the drift, and the fixture
    stops rather than passing.
    """
    allocation = json.loads(box.read("docs/sprints/allocation.json"))
    planned = [story for story in allocation["stories"] if story["sprint"]]
    planned.sort(key=lambda story: (int(story["sprint"][1:]), story["fid"]))
    titles_by_sprint: dict[str, list[str]] = {}
    sprint_order: list[str] = []
    for story in planned:
        sprint = story["sprint"]
        if sprint not in titles_by_sprint:
            sprint_order.append(sprint)
            titles_by_sprint[sprint] = []
        titles_by_sprint[sprint].append(story["story"].replace(";", ","))

    lines = box.read("docs/sprints/SPRINT_PLAN.md").splitlines(keepends=True)
    head = re.compile(r"^####\s+Sprint\s+(S\d+)\s*$")
    goal = re.compile(r"^\*\*Goal\*\*: (.+)$")
    current = ""
    goals: dict[str, list[int]] = {}
    for index, line in enumerate(lines):
        found = head.match(line.rstrip("\n"))
        if found:
            current = found.group(1)
            continue
        if current and goal.match(line.rstrip("\n")):
            goals.setdefault(current, []).append(index)

    for sprint in sprint_order:
        indexes = goals.get(sprint, [])
        if len(indexes) != 1:
            continue
        titles = titles_by_sprint[sprint]
        for left, right in zip(titles, titles[1:]):
            if left == right:
                continue
            pair = f"{left}, {right}"
            raw = lines[indexes[0]]
            body = raw.rstrip("\r\n")
            if pair not in body:
                continue
            lines[indexes[0]] = (
                body.replace(pair, f"{right}, {left}", 1) + raw[len(body):])
            box.write("docs/sprints/SPRINT_PLAN.md", "".join(lines))
            return
    raise SandboxError(
        "no sprint goal line contains two adjacent distinct story titles")


def _stale_codex_adapter(box: Sandbox) -> None:
    box.append(".claude/commands/verify.md",
               "\nA line the adapter has not seen.\n")


def _hand_edited_opencode_command(box: Sandbox) -> None:
    box.substitute(".opencode/commands/verify.md",
                   "Arguments: $ARGUMENTS", "Arguments: none")


def _orphan_opencode_command(box: Sandbox) -> None:
    box.write(".opencode/commands/stray.md",
              "---\ndescription: No canonical source.\n---\n")


def _changed_skill_example_digit(box: Sandbox) -> None:
    box.substitute(
        ".claude/skills/dicom-tooling/SKILL.md",
        "    40   127.820   127.500",
        "    40   127.821   127.500",
    )


def _reverse_skill_sigmoid_exponent(box: Sandbox) -> None:
    box.substitute(
        ".claude/skills/dicom-tooling/SKILL.md",
        "math.exp(-4 * (x - c) / w)",
        "math.exp(4 * (x - c) / w)",
    )


def _reverse_skill_sigmoid_width_precondition(box: Sandbox) -> None:
    box.substitute(
        ".claude/skills/dicom-tooling/SKILL.md",
        '"""PS3.3 C.11.2.1.3.1. Requires w > 0."""\n    assert w > 0',
        '"""PS3.3 C.11.2.1.3.1. Requires w > 0."""\n    assert w < 0',
    )


def _renumber_an_error_code(box: Sandbox) -> None:
    registry = json.loads(box.read("ci/error-codes.json"))
    codes = registry["codes"]
    codes[0]["number"] = codes[0]["number"] + 1000
    box.write("ci/error-codes.json", json.dumps(registry, indent=2) + "\n")


def _drop_one_catalogue_row(box: Sandbox) -> None:
    """Delete the ERROR_EVENT row so the committed map is one name short.

    The count refusal fires before the script opens the oracle install, so
    this probe needs no node_modules. The expected text names 102 against 103.
    """
    box.substitute(
        "packages/core/src/events.ts",
        '  { cornerstone: "ERROR_EVENT", source: "core", ocelli: null, '
        'delivery: "unavailable", producer: null, reason: "errors use the '
        'section 23 record, not this ring" },\n',
        "",
    )


def _backlog_done_without_record(box: Sandbox) -> None:
    text = box.read("docs/sprints/BACKLOG.md")
    match = re.search(r"^\|\s*(F-X?\d{3}[a-z]?)\s*\|.*\|\s*pending\s*\|.*$",
                      text, re.M)
    if match is None:
        raise AssertionError("BACKLOG.md carries no pending row to mark done")
    box.substitute("docs/sprints/BACKLOG.md", match.group(0),
                   match.group(0).replace("| pending |", "| done |"))


def _backlog_bad_status(box: Sandbox) -> None:
    text = box.read("docs/sprints/BACKLOG.md")
    match = re.search(r"^\|\s*(F-X?\d{3}[a-z]?)\s*\|.*\|\s*pending\s*\|.*$",
                      text, re.M)
    if match is None:
        raise AssertionError("BACKLOG.md carries no pending row to corrupt")
    box.substitute("docs/sprints/BACKLOG.md", match.group(0),
                   match.group(0).replace("| pending |", "| almost |"))


def _hook_out_of_phase(box: Sandbox) -> None:
    data = json.loads(box.read("docs/sprints/allocation.json"))
    for story in data["stories"]:
        if story["eid"] == "E1.8":
            story["phase"] = "P2"
            break
    else:
        raise AssertionError("E1.8 is not in allocation.json")
    box.write("docs/sprints/allocation.json", json.dumps(data, indent=2) + "\n")


def _ledger_record(box: Sandbox, corpus: str) -> None:
    box.run(["python3", "scripts/verify_ledger.py", "record",
             "--gates", "fmt,clippy", "--corpus", corpus,
             "--profile", "sprint"])


def _ledger_red_corpus(box: Sandbox) -> None:
    _ledger_record(box, "fail")


def _ledger_absent_corpus(box: Sandbox) -> None:
    _ledger_record(box, "absent")


def green_comparison_document(box: Sandbox) -> dict:
    """The serializer-owned green fixture with two real, distinct inputs."""
    contract = json.loads(box.read("tools/oracle/report-contract.json"))
    report = contract["greenReport"]
    reference = ".claude/probe-reference"
    candidate = ".claude/probe-candidate"
    box.write(f"{reference}/.keep", "reference\n")
    box.write(f"{candidate}/.keep", "candidate\n")
    report["reference"] = reference
    report["candidate"] = candidate
    return report


def _comparison_report(box: Sandbox, *, verdict: str = "pass",
                       claimed: int = 1, green: bool = True) -> None:
    report = green_comparison_document(box)
    report["claimedVerdictViews"] = claimed
    report["gateVerdict"] = verdict
    report["green"] = green
    if verdict == "pass":
        report["pass"] = claimed
    else:
        report["pass"] = 0
        report["fail"] = max(claimed, 1)
    box.write(".claude/probe-comparison.json", json.dumps(report) + "\n")


def _malformed_comparison_report(box: Sandbox) -> None:
    box.write(".claude/probe-comparison.json", "{not json\n")


def _identity_comparison_report(box: Sandbox) -> None:
    _comparison_report(box)
    report = json.loads(box.read(".claude/probe-comparison.json"))
    report["operation"] = "identity"
    box.write(".claude/probe-comparison.json", json.dumps(report) + "\n")


def _red_comparison_report(box: Sandbox) -> None:
    _comparison_report(box, verdict="comparison-failure", green=False)


def _zero_judgement_comparison_report(box: Sandbox) -> None:
    _comparison_report(box, claimed=0)


def _failed_count_in_green_comparison_report(box: Sandbox) -> None:
    _comparison_report(box)
    report = json.loads(box.read(".claude/probe-comparison.json"))
    report["pass"] = 0
    report["fail"] = 1
    box.write(".claude/probe-comparison.json", json.dumps(report) + "\n")


def _coverage_problem_in_green_comparison_report(box: Sandbox) -> None:
    _comparison_report(box)
    report = json.loads(box.read(".claude/probe-comparison.json"))
    report["coverageProblems"] = ["a controlled coverage problem"]
    box.write(".claude/probe-comparison.json", json.dumps(report) + "\n")


def _problem_in_green_comparison_report(box: Sandbox) -> None:
    _comparison_report(box)
    report = json.loads(box.read(".claude/probe-comparison.json"))
    report["problems"] = ["a controlled input problem"]
    box.write(".claude/probe-comparison.json", json.dumps(report) + "\n")


def _absorbed_divergence_in_green_comparison_report(box: Sandbox) -> None:
    _comparison_report(box)
    report = json.loads(box.read(".claude/probe-comparison.json"))
    report["absorbedDivergences"] = ["a controlled absorbed divergence"]
    box.write(".claude/probe-comparison.json", json.dumps(report) + "\n")


def _missing_coverage_problems_in_comparison_report(box: Sandbox) -> None:
    _comparison_report(box)
    report = json.loads(box.read(".claude/probe-comparison.json"))
    del report["coverageProblems"]
    box.write(".claude/probe-comparison.json", json.dumps(report) + "\n")


def _top_level_absent_in_green_comparison_report(box: Sandbox) -> None:
    _comparison_report(box)
    report = json.loads(box.read(".claude/probe-comparison.json"))
    report["absent"] = 1
    box.write(".claude/probe-comparison.json", json.dumps(report) + "\n")


def _invalid_coverage_count(box: Sandbox, field: str, variant: str) -> None:
    _comparison_report(box)
    report = json.loads(box.read(".claude/probe-comparison.json"))
    coverage = report["coverage"]
    if variant == "missing":
        del coverage[field]
    else:
        values = {
            "null": None,
            "bool": False,
            "negative": -1,
            "string": "0",
        }
        coverage[field] = values[variant]
    box.write(".claude/probe-comparison.json", json.dumps(report) + "\n")


def _contradictory_unmeasured_counts(box: Sandbox) -> None:
    _comparison_report(box)
    report = json.loads(box.read(".claude/probe-comparison.json"))
    report["unmeasured"] = 1
    box.write(".claude/probe-comparison.json", json.dumps(report) + "\n")


def _invalid_top_level_unmeasured(box: Sandbox, variant: str) -> None:
    _comparison_report(box)
    report = json.loads(box.read(".claude/probe-comparison.json"))
    if variant == "missing":
        del report["unmeasured"]
    else:
        values = {
            "null": None,
            "bool": False,
            "negative": -1,
            "string": "0",
        }
        report["unmeasured"] = values[variant]
    box.write(".claude/probe-comparison.json", json.dumps(report) + "\n")


def _coverage_count_probes() -> tuple[Probe, ...]:
    probes = []
    for field in ("unmeasured", "unsupportedSourceRows",
                  "declaredVolumeRefusals"):
        for variant in ("missing", "null", "bool", "negative", "string"):
            probes.append(Probe(
                f"ledger.comparison-coverage-{field}-{variant}",
                lambda box, field=field, variant=variant:
                    _invalid_coverage_count(box, field, variant),
                script("python3", "scripts/verify_ledger.py", "record",
                       "--comparison-report",
                       ".claude/probe-comparison.json"),
                (f"comparison report coverage has invalid keys, missing=['{field}']"
                 if variant == "missing"
                 else f"comparison report has invalid coverage count for {field}"),
            ))
    return tuple(probes)


def _report_shape_mutation(box: Sandbox, variant: str) -> None:
    report = green_comparison_document(box)
    record = report["records"][0]
    if variant == "records-missing":
        del report["records"]
    elif variant == "records-null":
        report["records"] = None
    elif variant == "records-empty":
        report["records"] = []
    elif variant == "duplicate-record":
        report["records"].append(record)
    elif variant == "record-fail":
        record["outcome"] = "fail"
    elif variant == "duplicate-record-id":
        report["records"].append(dict(record))
    elif variant == "views-missing":
        del report["views"]
    elif variant == "views-zero":
        report["views"] = 0
    elif variant == "counts-exceed-views":
        report["pass"] = 1000
        report["claimedVerdictViews"] = 1000
    elif variant == "reference-equals-candidate":
        report["candidate"] = report["reference"]
    elif variant == "reference-missing":
        del report["reference"]
    elif variant == "candidate-missing":
        del report["candidate"]
    elif variant == "hashes-missing":
        del report["renderHashes"]
    elif variant == "aggregate-hash-invalid":
        report["renderHashes"]["reference"] = "not-a-hash"
    elif variant == "aggregate-hash-inconsistent":
        report["renderHashes"]["reference"] = "f" * 64
    elif variant == "qualifier-histogram":
        report["qualifiers"] = {"weak": 1}
    elif variant == "top-level-unknown":
        report["invented"] = 0
    elif variant == "coverage-unknown":
        report["coverage"]["invented"] = 0
    elif variant == "record-id-missing":
        del record["id"]
    elif variant == "record-id-null":
        record["id"] = None
    elif variant == "record-id-empty":
        record["id"] = ""
    elif variant == "record-unknown":
        record["invented"] = 0
    elif variant == "record-hash-invalid":
        record["renderHashes"]["candidate"] = "not-a-hash"
    elif variant == "record-hashes-unknown":
        record["renderHashes"]["invented"] = "0" * 64
    elif variant == "statistics-null":
        record["statistics"] = None
    elif variant == "statistics-unknown":
        record["statistics"]["invented"] = 0
    elif variant == "channel-unknown":
        record["statistics"]["full"][0]["invented"] = 0
    elif variant == "parameter-divergence-missing":
        record["parameterDivergences"] = [{
            "field": "/voi/windowWidth",
            "reference": 1,
            "candidate": 2,
            "attributedTo": "ours",
        }]
    elif variant == "geometry-divergence-unknown":
        record["geometryDivergences"] = [{
            "field": "camera.position[0]",
            "reference": 0.0,
            "candidate": 1.0,
            "difference": 1.0,
            "bound": 0.1,
            "invented": 0,
        }]
    else:
        raise AssertionError(f"unknown report-shape mutation {variant}")
    box.write(".claude/probe-comparison.json", json.dumps(report) + "\n")


def _duplicate_report_key(box: Sandbox, fragment: str) -> None:
    report = json.dumps(green_comparison_document(box))
    box.write(
        ".claude/probe-comparison.json",
        report.replace(fragment, f"{fragment}, {fragment}", 1) + "\n",
    )


def _nonfinite_report_number(box: Sandbox) -> None:
    report = json.dumps(green_comparison_document(box))
    box.write(
        ".claude/probe-comparison.json",
        report.replace('"signedMeanDiff": 0.0',
                       '"signedMeanDiff": NaN', 1) + "\n",
    )


def _set_touched_indices(
        statistics: dict, *, image_rows: list[int], image_columns: list[int],
        background_rows: list[int] | None = None,
        background_columns: list[int] | None = None) -> None:
    background_rows = background_rows or []
    background_columns = background_columns or []
    statistics["imageRowsTouched"] = image_rows
    statistics["imageColumnsTouched"] = image_columns
    statistics["backgroundRowsTouched"] = background_rows
    statistics["backgroundColumnsTouched"] = background_columns


def _supply_image_touched_indices(statistics: dict) -> None:
    touched_keys = (
        "imageRowsTouched", "imageColumnsTouched",
        "backgroundRowsTouched", "backgroundColumnsTouched",
    )
    if any(statistics[key] for key in touched_keys):
        return
    image_differs = any(
        channel["countAtZero"] != channel["pixels"]
        for channel in statistics["image"]
    )
    background_differs = any(
        channel["countAtZero"] != channel["pixels"]
        for channel in statistics["background"]
    )
    if not image_differs or background_differs:
        return
    image_y = statistics["imageY"]
    image_x = statistics["imageX"]
    _set_touched_indices(
        statistics,
        image_rows=list(range(image_y, image_y + statistics["rowsTouched"])),
        image_columns=list(
            range(image_x, image_x + statistics["columnsTouched"])
        ),
    )


def _report_semantic_mutation(box: Sandbox, variant: str) -> None:
    report = green_comparison_document(box)
    record = report["records"][0]
    statistics = record["statistics"]
    regions = ("full", "image", "informative")
    if variant == "resolved-input-alias":
        report["candidate"] = "./.claude/probe-reference"
    elif variant == "mono-not-monochrome":
        record["monochromeFrame"] = False
    elif variant == "class-two-pass":
        record["toleranceClass"] = "colour-or-us"
        statistics["channels"] = 3
        for region in regions:
            statistics[region] = [dict(statistics[region][0]) for _ in range(3)]
    elif variant == "weak-with-decimated-rung":
        record["outcome"] = "unmeasured"
        record["qualifiers"] = ["weak"]
        record["rung"] = "decimated"
        record["notes"] = ["controlled impossible attribution"]
    elif variant == "mono-with-class-two-rung":
        record["outcome"] = "unmeasured"
        record["qualifiers"] = ["unstated-threshold"]
        record["rung"] = "class-two"
        record["notes"] = ["controlled impossible class"]
    elif variant == "signed-histogram-not-array":
        statistics["full"][0]["signedHistogram"] = None
    elif variant == "signed-histogram-empty":
        statistics["full"][0]["signedHistogram"] = []
    elif variant == "signed-histogram-entry-shape":
        statistics["full"][0]["signedHistogram"] = [[0]]
    elif variant == "signed-histogram-difference":
        statistics["full"][0]["signedHistogram"] = [[256, 1]]
    elif variant == "signed-histogram-count":
        statistics["full"][0]["signedHistogram"] = [[0, True]]
    elif variant == "signed-histogram-zero-count":
        statistics["full"][0]["signedHistogram"] = [[0, 0]]
    elif variant == "signed-histogram-total":
        statistics["full"][0]["signedHistogram"] = [[0, 2]]
    elif variant == "signed-histogram-summary":
        statistics["full"][0]["signedHistogram"] = [[1, 1]]
    elif variant == "signed-histogram-sum-range":
        _set_signed_distribution(statistics["full"][0], [(255, (1 << 32) - 1)])
    elif variant == "maximum-contradicts-counts":
        statistics["full"][0]["maxAbsDiff"] = 255
    elif variant == "percentile-contradicts-counts":
        statistics["full"][0]["percentile999AbsDiff"] = 255
    elif variant == "signed-mean-exceeds-maximum":
        statistics["full"][0]["signedMeanDiff"] = 256.0
    elif variant == "touched-index-not-array":
        statistics["imageRowsTouched"] = None
    elif variant == "touched-index-invalid":
        statistics["imageRowsTouched"] = [True]
    elif variant == "touched-index-order":
        statistics["imageRowsTouched"] = [0, 0]
    elif variant == "image-touched-outside-rectangle":
        _add_zero_background(statistics)
        _set_dimensions(statistics, 2, 1, 1, 1)
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 1
        _set_touched_indices(statistics, image_rows=[1], image_columns=[0])
    elif variant == "touched-index-union":
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 1
    elif variant == "predicate-contradicts-statistics":
        for region in regions:
            channel = statistics[region][0]
            _set_signed_distribution(channel, [(3, 1)])
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 1
        statistics["signedMeanDiff"] = 3.0
    elif variant == "bias-contradicts-statistics":
        for region in regions:
            channel = statistics[region][0]
            _set_signed_distribution(channel, [(1, 1)])
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 1
        statistics["signedMeanDiff"] = 1.0
    elif variant == "count-exceeds-producer-limit":
        too_many = 1 << 32
        for region in regions:
            channel = statistics[region][0]
            _set_signed_distribution(channel, [(0, too_many)])
        statistics["imagePixels"] = too_many
        statistics["informativePixels"] = too_many
    elif variant == "signed-mean-not-pixel-derived":
        for region in regions:
            channel = statistics[region][0]
            _set_signed_distribution(channel, [(1, 1)])
            channel["signedMeanDiff"] = 0.5
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 1
        statistics["signedMeanDiff"] = 0.5
    elif variant == "signed-mean-contradicts-buckets":
        for region in regions:
            channel = statistics[region][0]
            _set_signed_distribution(channel, [(1, 1)])
            channel["signedMeanDiff"] = 0.0
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 1
    elif variant == "fractional-pixel-derived-mean":
        for region in regions:
            channel = statistics[region][0]
            _set_signed_distribution(channel, [(3, 1)])
            channel["signedMeanDiff"] = 2.9999995
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 1
        statistics["predicatePasses"] = False
        statistics["signedMeanDiff"] = 2.9999995
    elif variant == "percentile-sum-disagree":
        for region in regions:
            channel = statistics[region][0]
            _set_signed_distribution(channel, [(3, 1998), (255, 2)])
            channel["signedMeanDiff"] = 255.0
        statistics["imagePixels"] = 2000
        statistics["informativePixels"] = 2000
        statistics["rowsTouched"] = 40
        statistics["columnsTouched"] = 50
        statistics["predicatePasses"] = False
        statistics["biasPasses"] = False
        statistics["signedMeanDiff"] = 255.0
        _set_dimensions(statistics, 40, 50, 40, 50)
    elif variant == "negative-zero":
        for region in regions:
            statistics[region][0]["signedMeanDiff"] = -0.0
        statistics["signedMeanDiff"] = -0.0
    elif variant == "single-tail-percentile":
        for region in regions:
            channel = statistics[region][0]
            _set_signed_distribution(channel, [(255, 1)])
            channel["percentile999AbsDiff"] = 3
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 1
        statistics["predicatePasses"] = False
        statistics["biasPasses"] = False
        statistics["signedMeanDiff"] = 255.0
    elif variant == "single-tail-unattainable-sum":
        for region in regions:
            _set_tail_difference(statistics[region][0], 3)
            statistics[region][0]["signedMeanDiff"] = 0.0
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 1
        statistics["predicatePasses"] = False
    elif variant == "rank-at-end-percentile":
        for region in regions:
            channel = statistics[region][0]
            _set_signed_distribution(channel, [(3, 1), (255, 1)])
            channel["percentile999AbsDiff"] = 3
        statistics["imagePixels"] = 2
        statistics["informativePixels"] = 2
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 2
        statistics["predicatePasses"] = False
        statistics["biasPasses"] = False
        statistics["signedMeanDiff"] = 129.0
        _set_dimensions(statistics, 1, 2, 1, 2)
    elif variant == "mono-pass-no-informative":
        statistics["informative"] = []
        statistics["informativePixels"] = 0
        statistics["informativeFraction"] = 0.0
    elif variant == "full-histogram-composition":
        _add_zero_background(statistics)
        _set_signed_distribution(statistics["full"][0], [(0, 1), (1, 1)])
    elif variant == "full-mean-composition":
        _add_opposed_background(statistics)
        _set_signed_distribution(statistics["full"][0], [(1, 2)])
    elif variant == "full-maximum-composition":
        image = statistics["image"][0]
        _set_tail_difference(image, 3)
        statistics["informative"][0] = dict(image)
        background = dict(image)
        _set_tail_difference(background, 255)
        statistics["background"] = [background]
        full = statistics["full"][0]
        _set_signed_distribution(full, [(129, 2)])
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 2
        statistics["predicatePasses"] = False
        statistics["biasPasses"] = False
        statistics["signedMeanDiff"] = 3.0
        _set_dimensions(statistics, 1, 2, 1, 1)
        _set_touched_indices(
            statistics, image_rows=[0], image_columns=[0],
            background_rows=[0], background_columns=[1],
        )
    elif variant == "full-without-background":
        for region, signed_mean in (("full", 1.0), ("image", -1.0),
                                    ("informative", -1.0)):
            _set_one_difference(statistics[region][0], signed_mean)
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 1
        statistics["signedMeanDiff"] = -1.0
    elif variant == "informative-histogram-exceeds-image":
        _set_one_difference(statistics["informative"][0], 1.0)
    elif variant == "informative-maximum-exceeds-image":
        for region, maximum in (("full", 3), ("image", 3),
                                ("informative", 4)):
            _set_tail_difference(statistics[region][0], maximum)
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 1
        statistics["predicatePasses"] = False
        statistics["biasPasses"] = False
        statistics["signedMeanDiff"] = 4.0
    elif variant == "informative-omits-difference":
        for region in ("full", "image"):
            _set_signed_distribution(
                statistics[region][0], [(0, 999), (1, 1)]
            )
        _set_signed_distribution(statistics["informative"][0], [(0, 1)])
        statistics["imagePixels"] = 1000
        statistics["informativePixels"] = 1
        statistics["informativeFraction"] = 0.001
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 1
        _set_dimensions(statistics, 20, 50, 20, 50)
    elif variant == "empty-informative-with-difference":
        record["toleranceClass"] = "colour-or-us"
        record["outcome"] = "unmeasured"
        record["qualifiers"] = ["unstated-threshold"]
        record["rung"] = "class-two"
        record["notes"] = ["controlled class-two state"]
        record["monochromeFrame"] = False
        statistics["channels"] = 3
        for region in ("full", "image"):
            _set_one_difference(statistics[region][0], 1.0)
            statistics[region] = [dict(statistics[region][0]) for _ in range(3)]
        statistics["informative"] = []
        statistics["informativePixels"] = 0
        statistics["informativeFraction"] = 0.0
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 1
        statistics["signedMeanDiff"] = 1.0
    elif variant == "frame-dimensions-contradict-regions":
        _set_prime_touched_case(statistics)
        _set_dimensions(statistics, 2, 2, 1, 7)
    elif variant == "touched-exceeds-frame-dimensions":
        _set_prime_touched_case(statistics)
    elif variant == "touched-contradicts-region-geometry":
        for region in ("image", "informative"):
            _set_signed_distribution(
                statistics[region][0], [(-1, 1), (1, 1)]
            )
        background = dict(statistics["image"][0])
        _set_signed_distribution(background, [(0, 2)])
        statistics["background"] = [background]
        _set_signed_distribution(
            statistics["full"][0], [(-1, 1), (0, 2), (1, 1)]
        )
        statistics["imagePixels"] = 2
        statistics["informativePixels"] = 2
        statistics["informativeFraction"] = 1.0
        statistics["rowsTouched"] = 2
        statistics["columnsTouched"] = 2
        _set_dimensions(statistics, 2, 2, 1, 2)
        _set_touched_indices(
            statistics, image_rows=[0], image_columns=[0, 1]
        )
    elif variant == "region-touched-presence":
        for region in regions:
            _set_one_difference(statistics[region][0], 1.0)
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 1
        statistics["signedMeanDiff"] = 1.0
        _set_touched_indices(
            statistics, image_rows=[], image_columns=[],
            background_rows=[0], background_columns=[0],
        )
    elif variant == "background-touched-isolated":
        _set_signed_distribution(statistics["image"][0], [(0, 2)])
        statistics["informative"][0] = dict(statistics["image"][0])
        background = dict(statistics["image"][0])
        _set_signed_distribution(background, [(0, 1), (1, 1)])
        statistics["background"] = [background]
        _set_signed_distribution(statistics["full"][0], [(0, 3), (1, 1)])
        statistics["imagePixels"] = 2
        statistics["informativePixels"] = 2
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 1
        _set_dimensions(statistics, 2, 2, 1, 2)
        _set_touched_indices(
            statistics, image_rows=[], image_columns=[],
            background_rows=[0], background_columns=[0],
        )
    elif variant == "background-joint-capacity":
        _set_signed_distribution(statistics["image"][0], [(0, 4)])
        statistics["informative"][0] = dict(statistics["image"][0])
        background = dict(statistics["image"][0])
        _set_signed_distribution(background, [(-1, 2), (0, 1), (1, 2)])
        statistics["background"] = [background]
        _set_signed_distribution(
            statistics["full"][0], [(-1, 2), (0, 5), (1, 2)]
        )
        statistics["imagePixels"] = 4
        statistics["informativePixels"] = 4
        statistics["rowsTouched"] = 2
        statistics["columnsTouched"] = 2
        _set_dimensions(statistics, 3, 3, 2, 2)
        _set_touched_indices(
            statistics, image_rows=[], image_columns=[],
            background_rows=[0, 2], background_columns=[0, 2],
        )
    elif variant == "monochrome-lanes-disagree":
        record["toleranceClass"] = "colour-or-us"
        record["outcome"] = "unmeasured"
        record["qualifiers"] = ["unstated-threshold"]
        record["rung"] = "class-two"
        record["notes"] = ["controlled class-two state"]
        statistics["channels"] = 3
        for region in regions:
            _set_signed_distribution(statistics[region][0], [(0, 2)])
            statistics[region] = [dict(statistics[region][0]) for _ in range(3)]
        for region in regions:
            _set_signed_distribution(statistics[region][1], [(-1, 1), (1, 1)])
        statistics["imagePixels"] = 2
        statistics["informativePixels"] = 2
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 2
        _set_dimensions(statistics, 1, 2, 1, 2)
    elif variant in (
        "nonmonochrome-forced-positive-extremes",
        "nonmonochrome-forced-negative-extremes",
        "nonmonochrome-forced-positive-multipixel",
        "nonmonochrome-forced-negative-multipixel",
    ):
        record["toleranceClass"] = "colour-or-us"
        record["outcome"] = "unmeasured"
        record["qualifiers"] = ["unstated-threshold"]
        record["rung"] = "class-two"
        record["notes"] = ["controlled class-two state"]
        record["monochromeFrame"] = False
        statistics["channels"] = 3
        forced_difference = (
            255 if "positive" in variant else -255
        )
        forced_pixels = 2 if "multipixel" in variant else 1
        for region in regions:
            _set_signed_distribution(
                statistics[region][0], [(forced_difference, forced_pixels)]
            )
            statistics[region] = [
                dict(statistics[region][0]) for _ in range(3)
            ]
        statistics["imagePixels"] = forced_pixels
        statistics["informativePixels"] = forced_pixels
        statistics["informativeFraction"] = 1.0
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = forced_pixels
        statistics["signedMeanDiff"] = float(forced_difference)
        _set_dimensions(
            statistics, 1, forced_pixels, 1, forced_pixels
        )
    elif variant in (
        "nonmonochrome-opposite-regional-extremes",
        "nonmonochrome-same-sign-regional-extremes",
    ):
        record["toleranceClass"] = "colour-or-us"
        record["outcome"] = "unmeasured"
        record["qualifiers"] = ["unstated-threshold"]
        record["rung"] = "class-two"
        record["notes"] = ["controlled class-two state"]
        record["monochromeFrame"] = False
        statistics["channels"] = 3
        image = dict(statistics["image"][0])
        _set_signed_distribution(image, [(255, 1)])
        background = dict(image)
        background_difference = (
            -255
            if variant == "nonmonochrome-opposite-regional-extremes"
            else 255
        )
        _set_signed_distribution(background, [(background_difference, 1)])
        full = dict(image)
        full_entries = (
            [(-255, 1), (255, 1)]
            if background_difference == -255
            else [(255, 2)]
        )
        _set_signed_distribution(full, full_entries)
        statistics["full"] = [dict(full) for _ in range(3)]
        statistics["image"] = [dict(image) for _ in range(3)]
        statistics["background"] = [dict(background) for _ in range(3)]
        statistics["informative"] = [dict(image) for _ in range(3)]
        statistics["imagePixels"] = 1
        statistics["informativePixels"] = 1
        statistics["informativeFraction"] = 1.0
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 2
        statistics["signedMeanDiff"] = 255.0
        _set_dimensions(statistics, 1, 2, 1, 1)
        _set_touched_indices(
            statistics, image_rows=[0], image_columns=[0],
            background_rows=[0], background_columns=[1],
        )
    elif variant in ("informative-touched-support", "monochrome-touched-support"):
        record["toleranceClass"] = "colour-or-us"
        record["outcome"] = "unmeasured"
        record["qualifiers"] = ["unstated-threshold"]
        record["rung"] = "class-two"
        record["notes"] = ["controlled class-two state"]
        record["monochromeFrame"] = variant == "monochrome-touched-support"
        statistics["channels"] = 3
        for region in ("full", "image"):
            _set_signed_distribution(statistics[region][0], [(0, 3), (1, 1)])
            statistics[region] = [dict(statistics[region][0]) for _ in range(3)]
        informative_entries = (
            [(0, 3), (1, 1)]
            if variant == "monochrome-touched-support"
            else [(1, 1)]
        )
        _set_signed_distribution(statistics["informative"][0], informative_entries)
        statistics["informative"] = [
            dict(statistics["informative"][0]) for _ in range(3)
        ]
        statistics["imagePixels"] = 4
        statistics["informativePixels"] = (
            1 if variant == "informative-touched-support" else 4
        )
        statistics["informativeFraction"] = statistics["informativePixels"] / 4
        statistics["rowsTouched"] = 2
        statistics["columnsTouched"] = 2
        statistics["signedMeanDiff"] = 0.25
        _set_dimensions(statistics, 2, 2, 2, 2)
        _set_touched_indices(
            statistics, image_rows=[0, 1], image_columns=[0, 1]
        )
    elif variant == "monochrome-background-touched-support":
        record["toleranceClass"] = "colour-or-us"
        record["outcome"] = "unmeasured"
        record["qualifiers"] = ["unstated-threshold"]
        record["rung"] = "class-two"
        record["notes"] = ["controlled class-two state"]
        record["monochromeFrame"] = True
        statistics["channels"] = 3
        _set_signed_distribution(statistics["image"][0], [(0, 2)])
        statistics["informative"][0] = dict(statistics["image"][0])
        background = dict(statistics["image"][0])
        _set_signed_distribution(background, [(0, 1), (1, 1)])
        full = dict(statistics["image"][0])
        _set_signed_distribution(full, [(0, 3), (1, 1)])
        statistics["full"] = [dict(full) for _ in range(3)]
        statistics["image"] = [
            dict(statistics["image"][0]) for _ in range(3)
        ]
        statistics["background"] = [dict(background) for _ in range(3)]
        statistics["informative"] = [
            dict(statistics["informative"][0]) for _ in range(3)
        ]
        statistics["imagePixels"] = 2
        statistics["informativePixels"] = 2
        statistics["informativeFraction"] = 1.0
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 2
        statistics["signedMeanDiff"] = 0.0
        _set_dimensions(statistics, 2, 2, 1, 2)
        _set_touched_indices(
            statistics, image_rows=[], image_columns=[],
            background_rows=[1], background_columns=[0, 1],
        )
    elif variant == "partial-volume-reformat-image":
        record["kind"] = "volume-reformat"
        _add_zero_background(statistics)
    elif variant == "touched-presence":
        for region in regions:
            _set_one_difference(statistics[region][0], 1.0)
        statistics["signedMeanDiff"] = 1.0
    elif variant == "touched-count":
        for region in regions:
            channel = statistics[region][0]
            _set_signed_distribution(channel, [(1, 2)])
        statistics["imagePixels"] = 2
        statistics["informativePixels"] = 2
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 1
        statistics["signedMeanDiff"] = 1.0
        _set_dimensions(statistics, 1, 2, 1, 2)
    elif variant == "top-signed-mean-source":
        for region in regions:
            _set_one_difference(statistics[region][0], 1.0)
        statistics["rowsTouched"] = 1
        statistics["columnsTouched"] = 1
        statistics["biasPasses"] = False
    elif variant == "weak-above-floor":
        record["outcome"] = "unmeasured"
        record["qualifiers"] = ["weak"]
        record["rung"] = "weak"
        record["notes"] = ["controlled impossible weak attribution"]
    elif variant == "input-cannot-resolve":
        report["candidate"] = ".claude/probe-missing"
    elif variant == "input-is-file":
        report["candidate"] = ".claude/probe-reference/.keep"
    _supply_image_touched_indices(statistics)
    box.write(".claude/probe-comparison.json", json.dumps(report) + "\n")


def _valid_nonzero_background_report(box: Sandbox) -> None:
    report = green_comparison_document(box)
    statistics = report["records"][0]["statistics"]
    _set_signed_distribution(
        statistics["image"][0], [(-1, 1), (0, 2), (1, 1)]
    )
    statistics["informative"][0] = dict(statistics["image"][0])
    background = dict(statistics["image"][0])
    _set_signed_distribution(background, [(0, 2), (1, 3)])
    statistics["background"] = [background]
    _set_signed_distribution(
        statistics["full"][0], [(-1, 1), (0, 4), (1, 4)]
    )
    statistics["imagePixels"] = 4
    statistics["informativePixels"] = 4
    statistics["informativeFraction"] = 1.0
    statistics["rowsTouched"] = 3
    statistics["columnsTouched"] = 3
    _set_dimensions(statistics, 3, 3, 2, 2)
    _set_touched_indices(
        statistics, image_rows=[0, 1], image_columns=[0, 1],
        background_rows=[0, 2], background_columns=[0, 2],
    )
    box.write(".claude/probe-comparison.json", json.dumps(report) + "\n")


def _valid_nonmonochrome_mixed_extremes_report(box: Sandbox) -> None:
    report = green_comparison_document(box)
    contract = json.loads(box.read("tools/oracle/report-contract.json"))
    record = json.loads(json.dumps(report["records"][0]))
    statistics = record["statistics"]
    record["id"] = "probe-mixed-extremes"
    report["records"].append(record)
    report["records"].sort(key=lambda item: item["id"])
    report["views"] = 2
    report["unmeasured"] = 1
    report["coverage"]["unmeasured"] = 1
    report["qualifiers"] = {"unstated-threshold": 1}
    record["toleranceClass"] = "colour-or-us"
    record["outcome"] = "unmeasured"
    record["qualifiers"] = ["unstated-threshold"]
    record["rung"] = "class-two"
    record["notes"] = ["controlled class-two state"]
    record["monochromeFrame"] = False
    statistics["channels"] = 3
    for region in ("full", "image", "informative"):
        _set_signed_distribution(
            statistics[region][0], [(-255, 1), (255, 1)]
        )
        statistics[region] = [
            dict(statistics[region][0]) for _ in range(3)
        ]
    statistics["imagePixels"] = 2
    statistics["informativePixels"] = 2
    statistics["informativeFraction"] = 1.0
    statistics["rowsTouched"] = 1
    statistics["columnsTouched"] = 2
    statistics["signedMeanDiff"] = 0.0
    _set_dimensions(statistics, 1, 2, 1, 2)
    _set_touched_indices(
        statistics, image_rows=[0], image_columns=[0, 1]
    )
    for side in ("reference", "candidate"):
        report["renderHashes"][side] = _comparison_run_hash(
            report, side, contract["hashAlgorithms"]["run"]
        )
    box.write(".claude/probe-comparison.json", json.dumps(report) + "\n")


def _valid_partition_extremes_report(
    box: Sandbox, *, record_id: str,
    image_entries: list[tuple[int, int]],
    background_entries: list[tuple[int, int]],
) -> None:
    report = green_comparison_document(box)
    contract = json.loads(box.read("tools/oracle/report-contract.json"))
    record = json.loads(json.dumps(report["records"][0]))
    statistics = record["statistics"]
    record["id"] = record_id
    report["records"].append(record)
    report["records"].sort(key=lambda item: item["id"])
    report["views"] = 2
    report["unmeasured"] = 1
    report["coverage"]["unmeasured"] = 1
    report["qualifiers"] = {"unstated-threshold": 1}
    record["toleranceClass"] = "colour-or-us"
    record["outcome"] = "unmeasured"
    record["qualifiers"] = ["unstated-threshold"]
    record["rung"] = "class-two"
    record["notes"] = ["controlled class-two state"]
    record["monochromeFrame"] = False
    statistics["channels"] = 3
    image = dict(statistics["image"][0])
    _set_signed_distribution(image, image_entries)
    background = dict(image)
    _set_signed_distribution(background, background_entries)
    full_counts: dict[int, int] = {}
    for difference, count in image_entries + background_entries:
        full_counts[difference] = full_counts.get(difference, 0) + count
    full = dict(image)
    _set_signed_distribution(full, list(full_counts.items()))
    statistics["full"] = [dict(full) for _ in range(3)]
    statistics["image"] = [dict(image) for _ in range(3)]
    statistics["background"] = [dict(background) for _ in range(3)]
    statistics["informative"] = [dict(image) for _ in range(3)]
    image_pixels = sum(count for _, count in image_entries)
    background_pixels = sum(count for _, count in background_entries)
    statistics["imagePixels"] = image_pixels
    statistics["informativePixels"] = image_pixels
    statistics["informativeFraction"] = 1.0
    statistics["rowsTouched"] = 1
    statistics["columnsTouched"] = image_pixels + background_pixels
    statistics["signedMeanDiff"] = image["signedMeanDiff"]
    _set_dimensions(
        statistics, 1, image_pixels + background_pixels, 1, image_pixels
    )
    _set_touched_indices(
        statistics,
        image_rows=[0], image_columns=list(range(image_pixels)),
        background_rows=[0],
        background_columns=list(
            range(image_pixels, image_pixels + background_pixels)
        ),
    )
    for side in ("reference", "candidate"):
        report["renderHashes"][side] = _comparison_run_hash(
            report, side, contract["hashAlgorithms"]["run"]
        )
    box.write(".claude/probe-comparison.json", json.dumps(report) + "\n")


def _valid_uniform_nonextreme_report(box: Sandbox, difference: int) -> None:
    report = green_comparison_document(box)
    contract = json.loads(box.read("tools/oracle/report-contract.json"))
    record = json.loads(json.dumps(report["records"][0]))
    statistics = record["statistics"]
    record["id"] = f"probe-uniform-{difference}"
    report["records"].append(record)
    report["records"].sort(key=lambda item: item["id"])
    report["views"] = 2
    report["unmeasured"] = 1
    report["coverage"]["unmeasured"] = 1
    report["qualifiers"] = {"unstated-threshold": 1}
    record["toleranceClass"] = "colour-or-us"
    record["outcome"] = "unmeasured"
    record["qualifiers"] = ["unstated-threshold"]
    record["rung"] = "class-two"
    record["notes"] = ["controlled class-two state"]
    record["monochromeFrame"] = False
    statistics["channels"] = 3
    for region in ("full", "image", "informative"):
        _set_signed_distribution(statistics[region][0], [(difference, 1)])
        statistics[region] = [
            dict(statistics[region][0]) for _ in range(3)
        ]
    statistics["imagePixels"] = 1
    statistics["informativePixels"] = 1
    statistics["informativeFraction"] = 1.0
    statistics["rowsTouched"] = 1
    statistics["columnsTouched"] = 1
    statistics["signedMeanDiff"] = float(difference)
    _set_dimensions(statistics, 1, 1, 1, 1)
    _set_touched_indices(
        statistics, image_rows=[0], image_columns=[0]
    )
    for side in ("reference", "candidate"):
        report["renderHashes"][side] = _comparison_run_hash(
            report, side, contract["hashAlgorithms"]["run"]
        )
    box.write(".claude/probe-comparison.json", json.dumps(report) + "\n")


def _set_signed_distribution(
        channel: dict, entries: list[tuple[int, int]]) -> None:
    entries = sorted(entries)
    pixels = sum(count for _, count in entries)
    absolute = [0] * 256
    signed_sum = 0
    for difference, count in entries:
        absolute[abs(difference)] += count
        signed_sum += difference * count
    cumulative = 0
    percentile = 255
    for difference, count in enumerate(absolute):
        cumulative += count
        if cumulative / pixels >= 0.999:
            percentile = difference
            break
    channel.update({
        "pixels": pixels,
        "signedHistogram": [[difference, count] for difference, count in entries],
        "maxAbsDiff": next(
            difference for difference in range(255, -1, -1)
            if absolute[difference] > 0
        ),
        "countAtZero": absolute[0],
        "countAtOne": absolute[1],
        "countAtTwo": absolute[2],
        "countOverTwo": sum(absolute[3:]),
        "fractionWithinOneLsb": (absolute[0] + absolute[1]) / pixels,
        "differingFraction": (pixels - absolute[0]) / pixels,
        "signedMeanDiff": signed_sum / pixels,
        "percentile999AbsDiff": percentile,
    })


def _set_dimensions(
        statistics: dict, frame_rows: int, frame_columns: int,
        image_rows: int, image_columns: int) -> None:
    statistics.update({
        "frameRows": frame_rows,
        "frameColumns": frame_columns,
        "imageRows": image_rows,
        "imageColumns": image_columns,
    })


def _set_prime_touched_case(statistics: dict) -> None:
    for region in ("full", "image"):
        _set_signed_distribution(
            statistics[region][0], [(-1, 1), (0, 5), (1, 1)]
        )
    _set_signed_distribution(statistics["informative"][0], [(-1, 1), (1, 1)])
    statistics["imagePixels"] = 7
    statistics["informativePixels"] = 2
    statistics["informativeFraction"] = 2 / 7
    statistics["rowsTouched"] = 2
    statistics["columnsTouched"] = 2
    _set_dimensions(statistics, 1, 7, 1, 7)


def _set_one_difference(channel: dict, signed_mean: float) -> None:
    _set_signed_distribution(channel, [(int(signed_mean), 1)])


def _set_tail_difference(channel: dict, maximum: int) -> None:
    _set_signed_distribution(channel, [(maximum, 1)])


def _add_zero_background(statistics: dict) -> None:
    full = statistics["full"][0]
    _set_signed_distribution(full, [(0, 2)])
    statistics["background"] = [dict(statistics["image"][0])]
    _set_dimensions(statistics, 1, 2, 1, 1)


def _add_opposed_background(statistics: dict) -> None:
    _set_signed_distribution(statistics["full"][0], [(-1, 1), (1, 1)])
    for region in ("image", "informative"):
        _set_one_difference(statistics[region][0], 1.0)
    background = dict(statistics["image"][0])
    _set_one_difference(background, -1.0)
    statistics["background"] = [background]
    statistics["rowsTouched"] = 1
    statistics["columnsTouched"] = 2
    statistics["signedMeanDiff"] = 1.0
    _set_dimensions(statistics, 1, 2, 1, 1)
    _set_touched_indices(
        statistics, image_rows=[0], image_columns=[0],
        background_rows=[0], background_columns=[1],
    )


def _ledger_from_parent_directory(box: Sandbox) -> subprocess.CompletedProcess:
    body = (
        "from pathlib import Path; import os, runpy, sys; "
        "root = Path.cwd(); os.chdir(root.parent); "
        "sys.argv = [str(root / 'scripts/verify_ledger.py'), 'record', "
        "'--comparison-report', str(root / '.claude/probe-comparison.json')]; "
        "runpy.run_path(str(root / 'scripts/verify_ledger.py'), "
        "run_name='__main__')"
    )
    return box.run(["python3", "-c", body])


def _report_contract_mutation(box: Sandbox, variant: str) -> None:
    report = green_comparison_document(box)
    box.write(".claude/probe-comparison.json", json.dumps(report) + "\n")
    path = "tools/oracle/report-contract.json"
    raw = box.read(path)
    if variant == "unknown-root":
        contract = json.loads(raw)
        contract["unusedAuthority"] = 0
        raw = json.dumps(contract)
    elif variant == "unknown-schemas":
        contract = json.loads(raw)
        contract["schemas"]["unused"] = []
        raw = json.dumps(contract)
    elif variant == "unknown-vocabularies":
        contract = json.loads(raw)
        contract["vocabularies"]["unused"] = []
        raw = json.dumps(contract)
    elif variant == "unknown-semantics":
        contract = json.loads(raw)
        contract["semantics"]["unused"] = 0
        raw = json.dumps(contract)
    elif variant == "unknown-hash-algorithms":
        contract = json.loads(raw)
        contract["hashAlgorithms"]["unused"] = "sha256"
        raw = json.dumps(contract)
    elif variant == "duplicate-root":
        raw = raw.replace('"version": 1', '"version": 1, "version": 1', 1)
    elif variant == "duplicate-nested":
        raw = raw.replace('"report": [', '"report": [], "report": [', 1)
    elif variant == "wrong-version":
        contract = json.loads(raw)
        contract["version"] = 2
        raw = json.dumps(contract)
    elif variant == "empty-hash-algorithm":
        contract = json.loads(raw)
        contract["hashAlgorithms"]["view"] = ""
        raw = json.dumps(contract)
    elif variant == "green-report-not-object":
        contract = json.loads(raw)
        contract["greenReport"] = []
        raw = json.dumps(contract)
    elif variant == "invalid-schema-array":
        contract = json.loads(raw)
        contract["schemas"]["report"].append("story")
        raw = json.dumps(contract)
    elif variant == "invalid-vocabulary-array":
        contract = json.loads(raw)
        contract["vocabularies"]["kinds"].append("stack")
        raw = json.dumps(contract)
    elif variant == "invalid-channel-count":
        contract = json.loads(raw)
        contract["semantics"]["channelCountByClass"]["mono16"] = 0
        raw = json.dumps(contract)
    elif variant == "invalid-green-qualifier":
        contract = json.loads(raw)
        contract["semantics"]["greenUnmeasuredQualifiers"].append("invented")
        raw = json.dumps(contract)
    elif variant == "invalid-semantic-number":
        contract = json.loads(raw)
        contract["semantics"]["informativeFractionFloor"] = -1
        raw = json.dumps(contract)
    elif variant == "states-not-array":
        contract = json.loads(raw)
        contract["semantics"]["greenUnmeasuredStates"] = None
        raw = json.dumps(contract)
    elif variant == "state-unknown-key":
        contract = json.loads(raw)
        contract["semantics"]["greenUnmeasuredStates"][0]["invented"] = 0
        raw = json.dumps(contract)
    elif variant == "state-duplicate-qualifier":
        contract = json.loads(raw)
        contract["semantics"]["greenUnmeasuredStates"][0]["qualifiers"].append("weak")
        raw = json.dumps(contract)
    elif variant == "state-invalid-class":
        contract = json.loads(raw)
        contract["semantics"]["greenUnmeasuredStates"][0]["toleranceClass"] = "invented"
        raw = json.dumps(contract)
    elif variant == "state-invalid-qualifier":
        contract = json.loads(raw)
        contract["semantics"]["greenUnmeasuredStates"][0]["qualifiers"] = ["bias"]
        raw = json.dumps(contract)
    elif variant == "state-invalid-rung":
        contract = json.loads(raw)
        contract["semantics"]["greenUnmeasuredStates"][0]["rung"] = "invented"
        raw = json.dumps(contract)
    elif variant == "duplicate-state":
        contract = json.loads(raw)
        states = contract["semantics"]["greenUnmeasuredStates"]
        states.append(dict(states[0]))
        raw = json.dumps(contract)
    box.write(path, raw + ("" if raw.endswith("\n") else "\n"))


def _comparison_run_hash(report: dict, side: str, algorithm: str) -> str:
    records = sorted(
        report["records"],
        key=lambda record: (record["kind"], record["id"],
                            record["renderHashes"][side]),
    )
    digest = hashlib.sha256()
    digest.update(algorithm.encode() + b"\0")
    digest.update(len(records).to_bytes(8, "little"))
    for record in records:
        for field in (record["kind"], record["id"],
                      record["renderHashes"][side]):
            encoded = field.encode()
            digest.update(len(encoded).to_bytes(8, "little"))
            digest.update(encoded)
    return digest.hexdigest()


def _green_unmeasured_state_report(box: Sandbox, index: int) -> None:
    report = green_comparison_document(box)
    contract = json.loads(box.read("tools/oracle/report-contract.json"))
    state = contract["semantics"]["greenUnmeasuredStates"][index]
    record = json.loads(json.dumps(report["records"][0]))
    record["id"] = f"probe-unmeasured-{index}"
    record["toleranceClass"] = state["toleranceClass"]
    record["outcome"] = "unmeasured"
    record["qualifiers"] = state["qualifiers"]
    record["rung"] = state["rung"]
    record["notes"] = ["controlled green unmeasured state"]
    if state["toleranceClass"] == "colour-or-us":
        record["monochromeFrame"] = False
        record["statistics"]["channels"] = 3
        for region in ("full", "image", "informative"):
            channel = record["statistics"][region][0]
            record["statistics"][region] = [dict(channel) for _ in range(3)]
    if "weak" in state["qualifiers"]:
        record["statistics"]["informative"] = []
        record["statistics"]["informativePixels"] = 0
        record["statistics"]["informativeFraction"] = 0.0
    report["records"].append(record)
    report["records"].sort(key=lambda item: item["id"])
    report["views"] = 2
    report["unmeasured"] = 1
    report["coverage"]["unmeasured"] = 1
    report["qualifiers"] = {qualifier: 1 for qualifier in state["qualifiers"]}
    for side in ("reference", "candidate"):
        report["renderHashes"][side] = _comparison_run_hash(
            report, side, contract["hashAlgorithms"]["run"]
        )
    box.write(".claude/probe-comparison.json", json.dumps(report) + "\n")


def _report_semantic_probes() -> tuple[Probe, ...]:
    cases = (
        ("resolved-input-alias", "directories are equal"),
        ("mono-not-monochrome", "is not monochrome"),
        ("class-two-pass", "pass record 'probe-view' is inconsistent"),
        ("weak-with-decimated-rung", "has the wrong rung"),
        ("mono-with-class-two-rung", "contradicts its class"),
        ("signed-histogram-not-array", "has no record 'probe-view' statistics.full[0].signedHistogram array"),
        ("signed-histogram-empty", "signedHistogram is empty"),
        ("signed-histogram-entry-shape", "invalid record 'probe-view' statistics.full[0].signedHistogram[0]"),
        ("signed-histogram-difference", "invalid record 'probe-view' statistics.full[0].signedHistogram[0] difference"),
        ("signed-histogram-count", "invalid record 'probe-view' statistics.full[0].signedHistogram[0] count"),
        ("signed-histogram-zero-count", "signedHistogram[0] count is zero"),
        ("signed-histogram-total", "signed histogram does not total pixels"),
        ("signed-histogram-summary", "channel counts contradict signed histogram"),
        ("signed-histogram-sum-range", "signed sum exceeds producer range"),
        ("maximum-contradicts-counts", "maximum contradicts signed histogram"),
        ("percentile-contradicts-counts", "percentile contradicts signed histogram"),
        ("signed-mean-exceeds-maximum", "signed mean contradicts signed histogram"),
        ("touched-index-not-array", "has no record 'probe-view' statistics.imageRowsTouched array"),
        ("touched-index-invalid", "invalid record 'probe-view' statistics.imageRowsTouched[0]"),
        ("touched-index-order", "invalid record 'probe-view' statistics.imageRowsTouched"),
        ("image-touched-outside-rectangle", "image touched indices leave its rectangle"),
        ("touched-index-union", "touched counts contradict touched indices"),
        ("predicate-contradicts-statistics", "predicate contradicts statistics"),
        ("bias-contradicts-statistics", "bias verdict contradicts statistics"),
        ("count-exceeds-producer-limit", "invalid record 'probe-view' statistics.full[0].pixels"),
        ("signed-mean-not-pixel-derived", "signed mean contradicts signed histogram"),
        ("signed-mean-contradicts-buckets", "signed mean contradicts signed histogram"),
        ("fractional-pixel-derived-mean", "signed mean contradicts signed histogram"),
        ("percentile-sum-disagree", "signed mean contradicts signed histogram"),
        ("negative-zero", "signedMeanDiff is negative zero"),
        ("single-tail-percentile", "percentile contradicts signed histogram"),
        ("single-tail-unattainable-sum", "signed mean contradicts signed histogram"),
        ("rank-at-end-percentile", "percentile contradicts signed histogram"),
        ("mono-pass-no-informative", "pass record 'probe-view' is inconsistent"),
        ("full-histogram-composition", "full signed histogram is not image plus background"),
        ("full-mean-composition", "full signed histogram is not image plus background"),
        ("full-maximum-composition", "full signed histogram is not image plus background"),
        ("full-without-background", "full region is not the whole image"),
        ("informative-histogram-exceeds-image", "informative signed histogram exceeds image"),
        ("informative-maximum-exceeds-image", "informative signed histogram exceeds image"),
        ("informative-omits-difference", "informative signed histogram omits image differences"),
        ("empty-informative-with-difference", "informative signed histogram omits image differences"),
        ("frame-dimensions-contradict-regions", "frame and image dimensions contradict regions"),
        ("touched-exceeds-frame-dimensions", "touched counts exceed frame dimensions"),
        ("touched-contradicts-region-geometry", "touched counts contradict touched indices"),
        ("region-touched-presence", "image touched indices contradict differences"),
        ("background-touched-isolated", "background touched indices contain an isolated row or column"),
        ("background-joint-capacity", "background touched indices contradict region geometry"),
        ("monochrome-lanes-disagree", "channels contradict monochrome frame"),
        ("nonmonochrome-forced-positive-extremes", "non-monochrome frame is impossible from forced regional RGB extremes"),
        ("nonmonochrome-forced-negative-extremes", "non-monochrome frame is impossible from forced regional RGB extremes"),
        ("nonmonochrome-forced-positive-multipixel", "non-monochrome frame is impossible from forced regional RGB extremes"),
        ("nonmonochrome-forced-negative-multipixel", "non-monochrome frame is impossible from forced regional RGB extremes"),
        ("nonmonochrome-opposite-regional-extremes", "non-monochrome frame is impossible from forced regional RGB extremes"),
        ("nonmonochrome-same-sign-regional-extremes", "non-monochrome frame is impossible from forced regional RGB extremes"),
        ("informative-touched-support", "image touched indices contradict region geometry"),
        ("monochrome-touched-support", "image touched indices contradict region geometry"),
        ("monochrome-background-touched-support", "background touched indices contradict region geometry"),
        ("partial-volume-reformat-image", "volume reformat is not a full-frame image"),
        ("touched-presence", "touched counts contradict differences"),
        ("touched-count", "touched counts contradict differing pixels"),
        ("top-signed-mean-source", "signed mean contradicts its source region"),
        ("weak-above-floor", "is not low-information"),
        ("input-cannot-resolve", "candidate directory cannot be resolved"),
        ("input-is-file", "candidate directory is not a directory"),
    )
    invoke = script("python3", "scripts/verify_ledger.py", "record",
                    "--comparison-report", ".claude/probe-comparison.json")
    refusal_probes = tuple(
        Probe(
            f"ledger.comparison-semantic-{variant}",
            lambda box, variant=variant: _report_semantic_mutation(box, variant),
            invoke,
            expected,
        )
        for variant, expected in cases
    )
    caller_directory = Probe(
        "ledger.comparison-relative-path-from-parent",
        lambda box: box.write(
            ".claude/probe-comparison.json",
            json.dumps(green_comparison_document(box)) + "\n",
        ),
        Invoke(
            "python3 scripts/verify_ledger.py record --comparison-report "
            ".claude/probe-comparison.json from parent",
            _ledger_from_parent_directory,
        ),
        "recorded tree",
        polarity="accept",
    )
    nonzero_background = Probe(
        "ledger.comparison-nonzero-background-is-permitted",
        _valid_nonzero_background_report,
        invoke,
        "recorded tree",
        polarity="accept",
    )
    mixed_extremes = Probe(
        "ledger.comparison-nonmonochrome-mixed-extremes-is-permitted",
        _valid_nonmonochrome_mixed_extremes_report,
        invoke,
        "recorded tree",
        polarity="accept",
    )
    mixed_background = Probe(
        "ledger.comparison-forced-image-mixed-background-is-permitted",
        lambda box: _valid_partition_extremes_report(
            box,
            record_id="probe-forced-image-mixed-background",
            image_entries=[(255, 1)],
            background_entries=[(-255, 1), (255, 1)],
        ),
        invoke,
        "recorded tree",
        polarity="accept",
    )
    mixed_image = Probe(
        "ledger.comparison-mixed-image-forced-background-is-permitted",
        lambda box: _valid_partition_extremes_report(
            box,
            record_id="probe-mixed-image-forced-background",
            image_entries=[(-255, 1), (255, 1)],
            background_entries=[(255, 1)],
        ),
        invoke,
        "recorded tree",
        polarity="accept",
    )
    both_mixed = Probe(
        "ledger.comparison-mixed-image-mixed-background-is-permitted",
        lambda box: _valid_partition_extremes_report(
            box,
            record_id="probe-mixed-image-mixed-background",
            image_entries=[(-255, 1), (255, 1)],
            background_entries=[(-255, 1), (255, 1)],
        ),
        invoke,
        "recorded tree",
        polarity="accept",
    )
    positive_adjacent = Probe(
        "ledger.comparison-uniform-positive-254-is-permitted",
        lambda box: _valid_uniform_nonextreme_report(box, 254),
        invoke,
        "recorded tree",
        polarity="accept",
    )
    negative_adjacent = Probe(
        "ledger.comparison-uniform-negative-254-is-permitted",
        lambda box: _valid_uniform_nonextreme_report(box, -254),
        invoke,
        "recorded tree",
        polarity="accept",
    )
    return refusal_probes + (
        caller_directory, nonzero_background, mixed_extremes, mixed_background,
        mixed_image, both_mixed, positive_adjacent, negative_adjacent,
    )


def _report_contract_probes() -> tuple[Probe, ...]:
    cases = (
        ("unknown-root", "root has invalid keys"),
        ("unknown-schemas", "schemas has invalid keys"),
        ("unknown-vocabularies", "vocabularies has invalid keys"),
        ("unknown-semantics", "semantics has invalid keys"),
        ("unknown-hash-algorithms", "hashAlgorithms has invalid keys"),
        ("duplicate-root", "duplicate JSON key 'version'"),
        ("duplicate-nested", "duplicate JSON key 'report'"),
        ("wrong-version", "version is not the integer 1"),
        ("empty-hash-algorithm", "hashAlgorithms values are not non-empty strings"),
        ("green-report-not-object", "greenReport is not an object"),
        ("invalid-schema-array", "schemas.report is not a unique non-empty string array"),
        ("invalid-vocabulary-array", "vocabularies.kinds is not a unique non-empty string array"),
        ("invalid-channel-count", "channelCountByClass values are not positive integers"),
        ("invalid-green-qualifier", "greenUnmeasuredQualifiers contains an invalid value"),
        ("invalid-semantic-number", "semantics.informativeFractionFloor is not a finite non-negative number"),
        ("states-not-array", "semantics.greenUnmeasuredStates is not an array"),
        ("state-unknown-key", "greenUnmeasuredStates[0] has invalid keys"),
        ("state-duplicate-qualifier", "greenUnmeasuredStates[0].qualifiers is not a unique"),
        ("state-invalid-class", "green unmeasured state has an invalid class"),
        ("state-invalid-qualifier", "green unmeasured state has invalid qualifiers"),
        ("state-invalid-rung", "green unmeasured state has an invalid rung"),
        ("duplicate-state", "green unmeasured states contain a duplicate"),
    )
    invoke = script("python3", "scripts/verify_ledger.py", "record",
                    "--comparison-report", ".claude/probe-comparison.json")
    return tuple(
        Probe(
            f"ledger.report-contract-{variant}",
            lambda box, variant=variant: _report_contract_mutation(box, variant),
            invoke,
            expected,
        )
        for variant, expected in cases
    )


def _green_unmeasured_state_probes() -> tuple[Probe, ...]:
    contract_path = Path(__file__).resolve().parents[2] / "tools/oracle/report-contract.json"
    contract = json.loads(contract_path.read_text())
    state_count = len(contract["semantics"]["greenUnmeasuredStates"])
    invoke = script("python3", "scripts/verify_ledger.py", "record",
                    "--comparison-report", ".claude/probe-comparison.json")
    return tuple(
        Probe(
            f"ledger.comparison-green-unmeasured-state-{index}",
            lambda box, index=index: _green_unmeasured_state_report(box, index),
            invoke,
            "recorded tree",
            polarity="accept",
        )
        for index in range(state_count)
    )


def _report_shape_probes() -> tuple[Probe, ...]:
    cases = (
        ("records-missing", "root has invalid keys"),
        ("records-null", "has no records array"),
        ("records-empty", "records array is empty"),
        ("duplicate-record", "duplicate record identifiers"),
        ("record-fail", "green record 'probe-view' has outcome fail"),
        ("duplicate-record-id", "duplicate record identifiers"),
        ("views-missing", "root has invalid keys"),
        ("views-zero", "views count is not the record count"),
        ("counts-exceed-views", "pass count contradicts records"),
        ("reference-equals-candidate", "directories are equal"),
        ("reference-missing", "root has invalid keys"),
        ("candidate-missing", "root has invalid keys"),
        ("hashes-missing", "root has invalid keys"),
        ("aggregate-hash-invalid", "invalid aggregate reference render hash"),
        ("aggregate-hash-inconsistent", "aggregate reference render hash contradicts records"),
        ("qualifier-histogram", "qualifier histogram contradicts records"),
        ("top-level-unknown", "root has invalid keys"),
        ("coverage-unknown", "coverage has invalid keys"),
        ("record-id-missing", "records[0] has invalid keys"),
        ("record-id-null", "invalid records[0].id"),
        ("record-id-empty", "invalid records[0].id"),
        ("record-unknown", "records[0] has invalid keys"),
        ("record-hash-invalid", "invalid records[0] candidate render hash"),
        ("record-hashes-unknown", "records[0].renderHashes has invalid keys"),
        ("statistics-null", "statistics is not an object"),
        ("statistics-unknown", "statistics has invalid keys"),
        ("channel-unknown", "statistics.full[0] has invalid keys"),
        ("parameter-divergence-missing", "parameterDivergences[0] has invalid keys"),
        ("geometry-divergence-unknown", "geometryDivergences[0] has invalid keys"),
    )
    invoke = script("python3", "scripts/verify_ledger.py", "record",
                    "--comparison-report", ".claude/probe-comparison.json")
    return tuple(
        Probe(
            f"ledger.comparison-shape-{variant}",
            lambda box, variant=variant: _report_shape_mutation(box, variant),
            invoke,
            expected,
        )
        for variant, expected in cases
    )


def _top_level_unmeasured_probes() -> tuple[Probe, ...]:
    probes = []
    for variant in ("missing", "null", "bool", "negative", "string"):
        probes.append(Probe(
            f"ledger.comparison-unmeasured-{variant}",
            lambda box, variant=variant:
                _invalid_top_level_unmeasured(box, variant),
            script("python3", "scripts/verify_ledger.py", "record",
                   "--comparison-report", ".claude/probe-comparison.json"),
            ("comparison report root has invalid keys, missing=['unmeasured']"
             if variant == "missing"
             else "comparison report has invalid unmeasured count"),
        ))
    return tuple(probes)


def _ledger_without_comparison(box: Sandbox) -> None:
    _ledger_record(box, "pass")


def _commit_without_comparison(box: Sandbox) -> None:
    box.enable_hooks()
    box.write("probe-note.txt", "one\n")
    box.stage_all()
    _ledger_record(box, "pass")
    box.git("commit", "-m", "F-000, a probe")


def commit_with(message: str) -> Invoke:
    """A real `git commit`, so the hooks run when the sandbox has enabled them.

    The staged content is the probe's business and lands through `mutate`, so
    the control can run this same commit over a benign staged change and prove
    the hook lets a good commit through.
    """
    return Invoke(
        key=f"git commit: {message.splitlines()[-1][:40]}",
        run=lambda box: box.git("commit", "-m", message, check=False))


CLEAN_COMMIT = commit_with("F-000, a probe")


def _stage_a_dicom_for_commit(box: Sandbox) -> None:
    box.enable_hooks()
    box.write("probe/anon001", DICOM_FIXTURE)
    box.stage_all()


def _stage_a_benign_change(box: Sandbox) -> None:
    box.enable_hooks()
    box.write("probe-note.txt", "a benign change\n")
    box.stage_all()


def _enable_hooks(box: Sandbox) -> None:
    box.enable_hooks()


def _push(sandbox: Sandbox) -> "subprocess.CompletedProcess[str]":
    # Both calls go through the choke point, including the bare remote's own
    # init. A direct subprocess call here would be the one git invocation in
    # the harness that nothing checks, which is exactly the shape the choke
    # point exists to make impossible.
    remote = sandbox.path / ".probe-remote.git"
    sandbox.git("init", "--bare", "-q", str(remote))
    return sandbox.git("push", "--quiet", str(remote), "HEAD:refs/heads/probe",
                       check=False)


def _trailer_without_a_record(
        sandbox: Sandbox) -> "subprocess.CompletedProcess[str]":
    return sandbox.run(["python3", "scripts/verify_ledger.py", "trailer"])


def _commit_amended_tree(box: Sandbox) -> None:
    """Record a ledger entry, then change the tree under it.

    The trailer then names a tree that is not the commit's, which is the
    branch `check-commit` exists for and the load-bearing half of D-04's
    mechanism 2.
    """
    box.enable_hooks()
    box.write("probe-note.txt", "one\n")
    box.stage_all()
    _ledger_record(box, "pass")
    box.git("commit", "-m", "F-000, a probe")
    # Hooks OFF for the amend, and that is the point rather than a shortcut.
    # The commit-msg hook refuses to let a message carrying an Ocelli-Verify
    # trailer through, so carrying one over to a different tree is something
    # only a person editing history by hand can do, and this builds exactly
    # that state.
    box.git("config", "--unset", "core.hooksPath")
    box.write("probe-note.txt", "two\n")
    box.stage_all()
    box.git("commit", "--amend", "--no-edit", "-q")


def sprint_state(box: Sandbox) -> str:
    """Write the per-clone sprint run state the workflow tool needs.

    It is gitignored evidence, so `git ls-files` never copies it and the
    sandbox has none. The sprint comes from `docs/sprints/CURRENT_SPRINT.md`
    and the story from `docs/sprints/allocation.json`, both of which are
    tracked and are the tool's own authorities.
    """
    sprint = re.search(r"^#\s+Current sprint,\s*(S[\d.]+)",
                       box.read("docs/sprints/CURRENT_SPRINT.md"), re.M)
    if sprint is None:
        raise AssertionError("CURRENT_SPRINT.md names no sprint")
    name = sprint.group(1)
    allocation = json.loads(box.read("docs/sprints/allocation.json"))
    fids = sorted(s["fid"] for s in allocation["stories"]
                  if s.get("sprint") == name)
    if not fids:
        raise AssertionError(f"allocation.json puts no story in {name}")
    box.write(f".claude/scratch/{name}-run.json", json.dumps({
        "sprint": name,
        "phase": "integration",
        "features": {fid: {"state": "prepared"} for fid in fids},
    }, indent=1) + "\n")
    return fids[0]


def _mark_allocated_backlog_done(box: Sandbox, fids: list[str]) -> None:
    """Mark this sprint's backlog rows done inside the disposable repository."""
    text = box.read("docs/sprints/BACKLOG.md")
    found: set[str] = set()
    new_lines: list[str] = []
    for line in text.splitlines():
        matched = next((fid for fid in fids if line.startswith(f"| {fid} |")), None)
        if matched is None:
            new_lines.append(line)
            continue
        parts = line.split("|")
        if len(parts) < 3 or not parts[-2].strip():
            raise AssertionError(f"backlog row for {matched} has no status cell")
        if parts[-2].strip() != "done":
            parts[-2] = " done "
            line = "|".join(parts)
        found.add(matched)
        new_lines.append(line)
    missing = sorted(set(fids) - found)
    if missing:
        raise AssertionError(f"backlog has no row for {missing}")
    updated = "\n".join(new_lines) + ("\n" if text.endswith("\n") else "")
    if updated == text:
        return
    box.write("docs/sprints/BACKLOG.md", updated)
    box.stage_all()
    result = box.git("commit", "-q", "-m", "probe backlog done", check=False)
    if result.returncode != 0:
        raise AssertionError(result.stderr or result.stdout or "backlog commit failed")


def _write_close_state(
        box: Sandbox,
        *,
        sprint_reviews: list[dict[str, object]] | None = None,
        verifications: list[dict[str, object]] | None = None,
        legacy: bool = False,
) -> None:
    """Write completed sprint state for close-preflight probes."""
    sprint = re.search(r"^#\s+Current sprint,\s*(S[\d.]+)",
                       box.read("docs/sprints/CURRENT_SPRINT.md"), re.M)
    if sprint is None:
        raise AssertionError("CURRENT_SPRINT.md names no sprint")
    name = sprint.group(1)
    allocation = json.loads(box.read("docs/sprints/allocation.json"))
    fids = sorted(s["fid"] for s in allocation["stories"]
                  if s.get("sprint") == name)
    if not fids:
        raise AssertionError(f"allocation.json puts no story in {name}")
    # This fixture describes a completed integration. Inherited handoffs are
    # copied source state, not handoffs planted after this preparation.
    handoffs = sorted(box.path.glob(".claude/handoffs/*-ready.md"))
    if handoffs:
        relative = [path.relative_to(box.path).as_posix() for path in handoffs]
        tracked = box.git("ls-files", "--", *relative).stdout.splitlines()
        for handoff_name in relative:
            box.delete(handoff_name)
        if tracked:
            # Do not force an existing ignored run state into the index.
            box.git("add", "-u", "--", *tracked)
            box.git("commit", "-q", "-m", "probe inherited handoffs cleared",
                    "--", *tracked)
    _mark_allocated_backlog_done(box, fids)
    tree = box.git("write-tree").stdout.strip()
    data: dict[str, object] = {
        "sprint": name,
        "phase": "review",
        "features": {
            fid: {
                "state": "completed",
                "reviews": [{"pass": 1, "defects": 0, "smells": 0,
                             "nitpicks": 0}],
            }
            for fid in fids
        },
        "verifications": verifications if verifications is not None else [{
            "profile": "sprint",
            "result": "pass",
            "gates": "all",
            "corpus": "pass",
            "tree": tree,
        }],
    }
    if not legacy:
        data["sprint_reviews"] = (
            sprint_reviews if sprint_reviews is not None else [{
                "pass": 1,
                "defects": 0,
                "smells": 0,
                "nitpicks": 0,
                "tree": tree,
            }]
        )
    box.write(f".claude/scratch/{name}-run.json",
              json.dumps(data, indent=1) + "\n")


def _close_preflight(box: Sandbox) -> "subprocess.CompletedProcess[str]":
    sprint = re.search(r"^#\s+Current sprint,\s*(S[\d.]+)",
                       box.read("docs/sprints/CURRENT_SPRINT.md"), re.M)
    if sprint is None:
        raise AssertionError("CURRENT_SPRINT.md names no sprint")
    state = box.path / ".claude" / "scratch" / f"{sprint.group(1)}-run.json"
    if not state.exists():
        _write_close_state(box)
    return box.run(["python3", "scripts/sprint_workflow.py",
                    "close-preflight", sprint.group(1)])


def _close_legacy_state(box: Sandbox) -> None:
    _write_close_state(box, legacy=True, verifications=[{
        "profile": "sprint", "result": "pass", "gates": "all",
        "corpus": "pass",
    }])


def _close_dirty_sprint_review(box: Sandbox) -> None:
    tree = box.git("write-tree").stdout.strip()
    _write_close_state(box, sprint_reviews=[{
        "pass": 2, "defects": 1, "smells": 0, "nitpicks": 0,
        "tree": tree,
    }])


def _close_stale_sprint_review(box: Sandbox) -> None:
    _write_close_state(box, sprint_reviews=[{
        "pass": 2, "defects": 0, "smells": 0, "nitpicks": 0,
        "tree": "0" * 40,
    }])


def _close_stale_verification(box: Sandbox) -> None:
    _write_close_state(box, verifications=[{
        "profile": "sprint", "result": "pass", "gates": "all",
        "corpus": "pass", "tree": "0" * 40,
    }])


def _close_failed_latest_verification(box: Sandbox) -> None:
    tree = box.git("write-tree").stdout.strip()
    _write_close_state(box, verifications=[
        {"profile": "sprint", "result": "pass", "gates": "all",
         "corpus": "pass", "tree": tree},
        {"profile": "sprint", "result": "fail", "gates": "all",
         "corpus": "pass", "tree": tree},
    ])


def _close_tree_changed_after_evidence(box: Sandbox) -> None:
    _write_close_state(box)
    box.write("probe-close-change.txt", "changes the staged tree\n")
    box.stage_all()


def _close_carried(box: Sandbox, *, recorded: bool) -> None:
    """Put one story in carried state, with or without a tracked reason."""
    sprint = re.search(r"^#\s+Current sprint,\s*(S[\d.]+)",
                       box.read("docs/sprints/CURRENT_SPRINT.md"), re.M)
    if sprint is None:
        raise AssertionError("CURRENT_SPRINT.md names no sprint")
    name = sprint.group(1)
    allocation = json.loads(box.read("docs/sprints/allocation.json"))
    allocated_fids = sorted(
        story["fid"] for story in allocation["stories"]
        if story.get("sprint") == name
    )
    if not allocated_fids:
        raise AssertionError(f"allocation.json puts no story in {name}")
    current_sprint = box.read("docs/sprints/CURRENT_SPRINT.md")
    section = re.search(
        rf"^## Carried forward from {re.escape(name)}\s*$\n"
        r"(.*?)(?=^## |\Z)",
        current_sprint,
        re.M | re.S,
    )
    recorded_fids = set() if section is None else set(re.findall(
        r"^- \*\*(F-X?\d{3}[a-z]?)\*\*\s+\S.*$",
        section.group(1),
        re.M,
    ))

    candidates = sorted(
        fid for fid in allocated_fids
        if (fid in recorded_fids) == recorded
    )
    if recorded and not candidates:
        fid = allocated_fids[0]
        heading = f"## Carried forward from {name}\n"
        reason = f"\n- **{fid}** probe-only recorded reason\n"
        if heading in current_sprint:
            current_sprint = current_sprint.replace(
                heading,
                heading + reason,
                1,
            )
        else:
            current_sprint = current_sprint.rstrip() + (
                f"\n\n{heading}{reason}"
            )
        box.write("docs/sprints/CURRENT_SPRINT.md", current_sprint)
        box.stage_all()
        box.git("commit", "-q", "-m", "probe recorded carry")
        candidates = [fid]
    if not candidates:
        kind = "recorded" if recorded else "unrecorded"
        raise AssertionError(f"sprint has no {kind} carry-forward candidate")

    _write_close_state(box)
    state_path = box.path / ".claude" / "scratch" / f"{name}-run.json"
    data = json.loads(state_path.read_text())
    data["features"][candidates[0]]["state"] = "carried"
    box.write(
        str(state_path.relative_to(box.path)),
        json.dumps(data, indent=1) + "\n",
    )


def _close_unrecorded_carry(box: Sandbox) -> None:
    _close_carried(box, recorded=False)


def _close_recorded_carry(box: Sandbox) -> None:
    _close_carried(box, recorded=True)


def _close_state_path(box: Sandbox) -> tuple[str, Path, dict]:
    sprint = re.search(r"^#\s+Current sprint,\s*(S[\d.]+)",
                       box.read("docs/sprints/CURRENT_SPRINT.md"), re.M)
    if sprint is None:
        raise AssertionError("CURRENT_SPRINT.md names no sprint")
    name = sprint.group(1)
    path = box.path / ".claude" / "scratch" / f"{name}-run.json"
    if not path.exists():
        _write_close_state(box)
    return name, path, json.loads(path.read_text())


def _close_missing_inventory(box: Sandbox) -> None:
    _name, path, data = _close_state_path(box)
    features = data["features"]
    if not features:
        raise AssertionError("close state has no features to remove")
    del features[sorted(features)[0]]
    box.write(str(path.relative_to(box.path)), json.dumps(data, indent=1) + "\n")


def _close_extra_inventory(box: Sandbox) -> None:
    _name, path, data = _close_state_path(box)
    data["features"]["F-999"] = {
        "state": "completed",
        "reviews": [{"pass": 1, "defects": 0, "smells": 0, "nitpicks": 0}],
    }
    box.write(str(path.relative_to(box.path)), json.dumps(data, indent=1) + "\n")


def _close_pending_backlog(box: Sandbox) -> None:
    name, path, data = _close_state_path(box)
    allocation = json.loads(box.read("docs/sprints/allocation.json"))
    fids = sorted(story["fid"] for story in allocation["stories"]
                  if story.get("sprint") == name)
    if not fids:
        raise AssertionError(f"allocation.json puts no story in {name}")
    fid = fids[0]
    text = box.read("docs/sprints/BACKLOG.md")
    flipped = False
    lines: list[str] = []
    for line in text.splitlines():
        if not flipped and line.startswith(f"| {fid} |"):
            parts = line.split("|")
            if parts[-2].strip() != "done":
                raise AssertionError(
                    f"{fid} backlog status is {parts[-2].strip()!r}, not done")
            parts[-2] = " pending "
            line = "|".join(parts)
            flipped = True
        lines.append(line)
    if not flipped:
        raise AssertionError(f"backlog has no row for {fid}")
    box.write("docs/sprints/BACKLOG.md", "\n".join(lines) + "\n")
    box.stage_all()
    result = box.git("commit", "-q", "-m", "probe backlog pending", check=False)
    if result.returncode != 0:
        raise AssertionError(result.stderr or result.stdout or "pending commit failed")
    tree = box.git("write-tree").stdout.strip()
    for review in data.get("sprint_reviews", []):
        review["tree"] = tree
    for verification in data.get("verifications", []):
        if verification.get("profile") == "sprint":
            verification["tree"] = tree
    box.write(str(path.relative_to(box.path)), json.dumps(data, indent=1) + "\n")


def _handoff(box: Sandbox, branch: str) -> None:
    fid = sprint_state(box)
    box.write(f".claude/handoffs/{fid}-ready.md",
              f"# {fid} ready\n\n"
              f"**Branch**: {branch.replace('FID', fid.lower())}\n"
              f"**Base**: sprint/s03\n"
              f"**Head**: 0123456789ab\n"
              f"**Files touched**: scripts/probe.py\n"
              f"**Review**: pass 1, zero defects\n"
              f"**Verify tree**: 0123456789ab\n")
    box.write(".claude/probe-fid", fid)


def _handoff_wrong_branch(box: Sandbox) -> None:
    _handoff(box, "work/not-this-story-agent")


def _handoff_backticked_branch(box: Sandbox) -> None:
    _handoff(box, "`work/FID-agent`")


def _handoff_without_files_touched(box: Sandbox) -> None:
    _handoff(box, "work/FID-agent")
    fid = (box.path / ".claude" / "probe-fid").read_text().strip()
    box.substitute(
        f".claude/handoffs/{fid}-ready.md",
        "**Files touched**: scripts/probe.py\n",
        "",
    )


def _handoff_field_value(box: Sandbox, field: str, old: str, new: str) -> None:
    _handoff(box, "work/FID-agent")
    fid = (box.path / ".claude" / "probe-fid").read_text().strip()
    box.substitute(
        f".claude/handoffs/{fid}-ready.md",
        f"**{field}**: {old}\n",
        f"**{field}**: {new.replace('FID', fid.lower())}\n",
    )


def _handoff_multiple_code_spans(box: Sandbox) -> None:
    _handoff(box, "`work/FID-agent` `forged`")


def _handoff_unmatched_code_span(box: Sandbox) -> None:
    _handoff_field_value(box, "Files touched", "scripts/probe.py",
                         "`scripts/probe.py")


def _handoff_embedded_code_span(box: Sandbox) -> None:
    _handoff_field_value(box, "Head", "0123456789ab", "0123`forged`456")


def _handoff_empty_code_span(box: Sandbox) -> None:
    _handoff_field_value(box, "Review", "pass 1, zero defects", "``")


def _handoff_forged_suffix(box: Sandbox) -> None:
    _handoff_field_value(box, "Base", "sprint/s03", "`sprint/s03`forged")


def _handoff_duplicate_head(box: Sandbox) -> None:
    _handoff(box, "work/FID-agent")
    fid = (box.path / ".claude" / "probe-fid").read_text().strip()
    path = f".claude/handoffs/{fid}-ready.md"
    box.write(path, box.read(path) + "**Head**: forged\n")


def _validate_handoff(sandbox: Sandbox) -> "subprocess.CompletedProcess[str]":
    fid = (sandbox.path / ".claude" / "probe-fid").read_text().strip()
    return sandbox.run(["python3", "scripts/sprint_workflow.py",
                        "validate-handoff", fid])


def _empty_source_directory(box: Sandbox) -> None:
    (box.path / "probe-source").mkdir(parents=True, exist_ok=True)


def _unresolvable_graph(box: Sandbox) -> None:
    """A workspace whose feature graph cannot resolve.

    An unknown FEATURE rather than an unknown crate, so cargo refuses from the
    lock file it already has and never reaches the network. A guard that
    cannot resolve the graph and exits 0 is the shape runbook probe 18
    describes: nothing to check, said by succeeding.
    """
    box.substitute("crates/ocelli-core/Cargo.toml",
                   "glam = { workspace = true }",
                   'glam = { workspace = true, features = ["probe-no-such"] }')


def _budget_edit(box: Sandbox, key: str, value: object) -> None:
    budget = json.loads(box.read("ci/guard-probe-budget.json"))
    budget[key] = value
    box.write("ci/guard-probe-budget.json",
              json.dumps(budget, indent=2, sort_keys=True) + "\n")


def _budget_drop(box: Sandbox, key: str) -> None:
    budget = json.loads(box.read("ci/guard-probe-budget.json"))
    if key not in budget:
        raise AssertionError(f"{key} is not recorded, so dropping it is a "
                             f"no-op and the probe would prove nothing")
    del budget[key]
    box.write("ci/guard-probe-budget.json",
              json.dumps(budget, indent=2, sort_keys=True) + "\n")


def _budget_add_constant(box: Sandbox) -> None:
    budget = json.loads(box.read("ci/guard-probe-budget.json"))
    budget["constants"]["scripts/probe.py:NOT_DECLARED"] = {
        "digest": "0" * 16, "tunable": False, "guard": "probe"}
    box.write("ci/guard-probe-budget.json",
              json.dumps(budget, indent=2, sort_keys=True) + "\n")


def _widen_a_declared_constant(box: Sandbox) -> None:
    """Widen the DICOM suffix allow-list, read from the file rather than typed.

    The earlier version carried
    `DICOM_SUFFIXES = {".dcm", ".dicom", ".ima"}` as a literal, which is a
    second copy of another guard's source line inside this catalogue. The
    ratchet's rule is that a strictness-deciding value cannot change without
    its recorded value changing with it, so the probe only has to produce SOME
    change to that value, and reading the current one is how it stays true
    when the list grows.
    """
    current = re.search(r"^DICOM_SUFFIXES = (\{.*?\})$",
                        box.read("scripts/staged_content_check.py"), re.M)
    if current is None:
        raise AssertionError(
            "scripts/staged_content_check.py declares no DICOM_SUFFIXES, so "
            "the ratchet has nothing to widen and this probe would report its "
            "guard silent.")
    box.substitute("scripts/staged_content_check.py", current.group(1),
                   '{".dcm"}')


def _retire_a_declared_constant(box: Sandbox) -> None:
    """Delete one `Constant` AND its recorded row. The two-line cleanup.

    The ratchet on the ratchet, and it was watched by nothing. Both loops go
    quiet afterwards, the one over `CONSTANTS` and the one over the recorded
    rows, so the single mechanism that notices a guard being WIDENED rather
    than broken could be disarmed in a commit that reads as tidying up and the
    widening land in the next commit, also green. The count is what catches it.

    The entry removed is the LAST one in the tuple, found by structure rather
    than named, so this probe does not go stale when the catalogue's constants
    are reordered.
    """
    text = box.read("scripts/guards/catalogue.py")
    entries = list(re.finditer(
        r"^    Constant\(\"[\w.-]+\", \"([^\"]+)\", \"(\w+)\",.*?\n"
        r"(?=^    Constant\(|^\)$)", text, re.M | re.S))
    if not entries:
        raise AssertionError(
            "the catalogue declares no Constant this probe can retire, so the "
            "ratchet on the ratchet cannot be exercised.")
    last = entries[-1]
    box.substitute("scripts/guards/catalogue.py", last.group(0), "")
    budget = json.loads(box.read("ci/guard-probe-budget.json"))
    key = f"{last.group(1)}:{last.group(2)}"
    if key not in budget.get("constants", {}):
        raise AssertionError(
            f"{key} is declared in CONSTANTS and has no recorded row, so this "
            f"probe would leave an orphan-row refusal rather than the "
            f"narrowing it is about.")
    del budget["constants"][key]
    box.write("ci/guard-probe-budget.json",
              json.dumps(budget, indent=2, sort_keys=True) + "\n")


def _an_unclaimed_executable_hook(box: Sandbox) -> None:
    """Add an executable file under `.githooks/` with no catalogue entry.

    A hook is a refusal a clone that opts in actually runs, so one nobody
    declared is one nobody probed. The branch that says so was added by the
    S03 review's fourth pass and deleting it left the census, the floor probe
    profile and the unit suite all green.

    The body carries no refusal shape, so the state this builds is exactly an
    undeclared HOOK and not an undeclared refusal site, which check a already
    covers.
    """
    box.write(".githooks/probe-hook", "#!/bin/sh\nexit 0\n").chmod(0o755)


def _the_oracle_runner_is_gone(box: Sandbox) -> None:
    """Delete `tools/oracle/run.mjs`, the runner that replays the faults.

    The adoption check used to read `if runner.is_file() and ...`, which failed
    OPEN: deleting the runner skipped the branch entirely, so removing it was
    quieter than breaking it while the same loss of `faults.mjs` three lines
    above was refused. The fourth pass closed that and nothing watched the
    close.
    """
    box.delete("tools/oracle/run.mjs")


def _an_unrecognised_guard_kind(box: Sandbox) -> None:
    """Mistype one entry's `kind`, which decides which bucket it lands in.

    An unrecognised kind is not `"guard"`, so the entry's refusals leave the
    uncovered ratchet and are reported as declared out of scope. A typo is
    enough, the validation that says so was added by the fourth pass, and
    deleting that validation left every count here unchanged.

    The line is found by SHAPE, an eight-space-indented `kind=` field, rather
    than by the value it holds. Searching for the value found this function's
    own argument first and mutated the probe instead of a catalogue entry, so
    the census exited 0 and the harness reported the guard silent.
    """
    text = box.read("scripts/guards/catalogue.py")
    field = re.search(r'^ {8}kind="[a-z-]+",$', text, re.M)
    if field is None:
        raise AssertionError(
            "no catalogue entry declares a `kind` field on its own line, so "
            "this probe cannot mistype one.")
    box.substitute("scripts/guards/catalogue.py", "\n" + field.group(0) + "\n",
                   '\n        kind="probe-typo",\n')


def _drop_the_entry_site_counts(box: Sandbox) -> None:
    """Remove the recorded per-entry site counts from the budget."""
    _budget_drop(box, "entry_sites")


def _a_refusal_in_an_already_claimed_file(box: Sandbox) -> None:
    """Add a refusal to a file a catch-all catalogue entry already claims.

    This is the gap the fifth pass named. Check a makes a guard added next
    month arrive with its test, and that rule did not apply to a guard added to
    a file the catalogue already claims: most entries claim their file with
    `"*"`, so a new `problems.append` lands in the probed bucket and no number
    moves. The pass measured it from the other side, on this harness's own
    census module, where four new refusal branches could each be deleted with
    everything staying green.

    The file is chosen from the catalogue's own catch-all entries rather than
    named, and the refusal is appended in a function nothing calls, so the
    guard it is added to still behaves exactly as before.
    """
    text = box.read("scripts/guards/catalogue.py")
    for match in re.finditer(r'file="(scripts/[\w/]+\.py)",\s*\n\s*gate=',
                             text):
        target = match.group(1)
        if not (box.path / target).is_file():
            continue
        if 'claims=("*",)' not in text[match.end():match.end() + 600]:
            continue
        box.append(target,
                   "\n\ndef _probe_added_refusal(problems):\n"
                   "    problems.append("
                   "'a refusal added to a file the catalogue already "
                   "claims')\n")
        return
    raise AssertionError(
        "no catalogue entry claims a Python guard under scripts/ with a "
        "catch-all, so the gap this probe is about cannot be built.")


def _lint_policy_weakened(box: Sandbox) -> None:
    box.substitute("Cargo.toml", 'cast_possible_truncation = "deny"',
                   'cast_possible_truncation = "allow"')


def _lint_policy_uninherited(box: Sandbox) -> None:
    box.substitute("crates/ocelli-pixel/Cargo.toml",
                   "[lints]\nworkspace = true", "")


def _doctest_forbid_behind_a_separator(box: Sandbox) -> None:
    """The attribute text inside a `//` comment, behind U+2028. F-232.

    rustc ends a `//` comment at LF only, so `// F-232.`, U+2028 and the
    attribute text are one comment and the root forbids nothing, while
    `str.splitlines` read two lines and accepted it, review pass 5's D1.
    """
    attribute = "#![doc(test(attr(forbid(unsafe_code))))]\n"
    box.substitute(_a_crate_root(box), attribute,
                   "// F-232.\u2028" + attribute)


def _doctest_forbid_removed(box: Sandbox) -> None:
    """One member library root without the doctest forbid. F-232.

    The crate is read rather than named, the first under `crates/` with a
    `src/lib.rs`, and only the attribute line is removed, so the table, the
    script and every other root are as they were.
    """
    box.substitute(_a_crate_root(box),
                   "#![doc(test(attr(forbid(unsafe_code))))]\n", "")


def _unsafe_code_at_deny(box: Sandbox) -> None:
    """The row the guard requires at forbid, written one level weaker.

    `deny` is what HLD 27.1's table literally says. F-232 went one level
    stronger because an inner `allow` silences a deny and cannot silence a
    forbid, so this is exactly the weakening the forbid exists to prevent.
    """
    box.substitute("Cargo.toml", 'unsafe_code = "forbid"',
                   'unsafe_code = "deny"')


def _the_unsafe_arm_running_something_else(box: Sandbox) -> None:
    """The `unsafe` arm running another gate's command, with no comment.

    The table stays at forbid and the CI step is untouched, so the only
    thing lost is the script in the arm. That is the half the lint cannot
    replace: it does not reach the vendored packages or the trybuild files.
    """
    runner = box.read("bin/ocelli.sh")
    raw = re.search(r"(?ms)^([ \t]*)unsafe\).*?;;", runner)
    assert raw is not None, "the unsafe arm must exist for this probe"
    replacement = next(
        c for c in _ci_arm_commands(box, "prose") if c.startswith("python3 "))
    box.substitute("bin/ocelli.sh", raw.group(0),
                   f"{raw.group(1)}unsafe) {replacement} ;;")


def _a_crate_root(box: Sandbox) -> str:
    """The first crate root under `crates/`, read rather than named.

    A crate ROOT specifically, because `#![allow(...)]` there governs the whole
    crate and that is the widest form of the bypass.
    """
    for crate in sorted((box.path / "crates").iterdir()):
        lib = crate / "src" / "lib.rs"
        if lib.is_file():
            return f"crates/{crate.name}/src/lib.rs"
    raise AssertionError("no crate carries a src/lib.rs, so there is no crate "
                         "root to plant an inner attribute in")


def _a_crate_module_file(box: Sandbox) -> str:
    """A `.rs` file in a crate that is NOT the crate root.

    The second half of the bypass. `#![allow(...)]` at the top of a module file
    applies to that module, measured with cargo under 1.97.1, and the guard
    read `src/lib.rs` and nothing else.
    """
    for crate in sorted((box.path / "crates").iterdir()):
        for path in sorted((crate / "src").glob("*.rs")):
            if path.name != "lib.rs":
                return f"crates/{crate.name}/src/{path.name}"
    raise AssertionError("every crate is a single lib.rs, so there is no "
                         "module file for this probe to plant one in")


def _prepend(box: Sandbox, rel: str, line: str) -> None:
    box.write(rel, line + "\n" + box.read(rel))


def _group_allow_at_a_crate_root(box: Sandbox) -> None:
    """`#![allow(clippy::pedantic)]`, which names none of HLD 27.1's lints.

    The input is HLD 27.1's table read together with clippy's own group
    membership, and the membership was MEASURED rather than read off the
    guard's list. On a minimal crate carrying `cast_possible_truncation =
    "deny"` and one `x as i32`, under the pinned 1.97.1 toolchain, cargo clippy
    exits 101 without this attribute and 0 with it. So the `clippy` gate goes
    green with the arithmetic denies switched off, which is the defect class
    CLAUDE.md names as the one that reaches patients.
    """
    _prepend(box, _a_crate_root(box), "#![allow(clippy::pedantic)]")


def _expect_attribute_at_a_crate_root(box: Sandbox) -> None:
    """`#![expect(...)]`, the RFC 2383 form, which silences a lint like allow.

    This was a live bypass in the first version of the group-allow fix, which
    matched `allow` and nothing else. Measured on a minimal crate carrying
    `cast_possible_truncation = "deny"` and one `x as i32`, under the pinned
    1.97.1 toolchain: no attribute exits 101,
    `#![expect(clippy::cast_possible_truncation)]` exits 0 and
    `#![expect(clippy::pedantic)]` exits 0. Both the named route and the group
    route were open, and `expect` reaches `pedantic` where `allow` does not
    reach `warnings`, so it is not even the same shape of hole.
    """
    _prepend(box, _a_crate_root(box),
             "#![expect(clippy::cast_possible_truncation)]")


def _a_manifest_that_is_not_utf8(box: Sandbox) -> None:
    """A `Cargo.toml` that is not UTF-8 text at all.

    `main` read it with an unguarded `CARGO.read_text(encoding="utf-8")` until
    the S03 review's twelfth pass, so this arrived as a
    `UnicodeDecodeError` traceback with no `FAIL:` header. Fail-closed, and
    still the wrong way to tell a maintainer what to do, which is the fifth
    pass's finding in `scripts/ci_floor_check.py` one file over.

    A lone 0x80 byte, which is a continuation byte with no lead byte and is
    therefore not valid UTF-8 in any position. cargo reads a manifest as UTF-8
    too, so this is a file cargo refuses, not one it reads differently.
    """
    box.write("Cargo.toml",
              b"[workspace]\nmembers = [\"crates/*\"]\n# \x80\n")


def _no_crate_sources_at_all(box: Sandbox) -> None:
    """Delete every `.rs` file in every workspace MEMBER.

    A scan that read nothing is not a scan that found nothing. The check
    printed `0 .rs file(s) carry no inner allow` and exited 0 over exactly
    this state, which is AGENTS.md's named failure of answering a question
    about an empty set in the language of success.

    Every member and not `crates/` alone, which is the fifth pass's finding
    arriving in this probe. With the walk widened to the manifest's members,
    emptying `crates/` left thirteen `.rs` files in `tools/oracle`, so the
    probe stopped building the state it is about and reported the guard
    silent, which is exactly what the harness's inverted success is for.
    """
    removed = 0
    for member in _member_directories(box):
        for path in sorted(member.rglob("*.rs")):
            if path.relative_to(member).parts[:1] == ("target",):
                continue
            path.unlink()
            removed += 1
    if removed == 0:
        raise AssertionError("no workspace member carries a .rs file already, "
                             "so this probe cannot create the state it is "
                             "about")


def _named_allow_outside_the_crate_root(box: Sandbox) -> None:
    """A denied lint re-allowed in a module file rather than in `lib.rs`.

    The lint name comes from HLD 27.1's table. The FILE is the point: an inner
    attribute in a module file governs that module, so reading only
    `src/lib.rs` answered a question about one file and said so by succeeding.
    """
    _prepend(box, _a_crate_module_file(box),
             "#![allow(clippy::cast_possible_truncation)]")


def _item_allow_with_a_reason(box: Sandbox) -> None:
    """The forms HLD 27.1's note PERMITS, at the expression that needs it.

    An outer `#[allow(...)]` on one item, which is the deliberate visible
    choice the note asks for. One character separates it from the refused
    inner form, so a guard that refused this would be refusing the remedy it
    recommends in its own message.

    FOUR item kinds since the S03 review's fifth pass, and that is the point.
    The probe planted its allow on a `fn` alone, so the guard's new refusal of
    an outer allow on a `mod` had nothing asserting it does not also refuse
    the other item kinds. A `fn`, a `struct`, an `impl` and a statement are
    each local in the way 27.1's note means and a `mod` is not.
    """
    box.append(
        _a_crate_module_file(box),
        "\n// HLD 27.1's note, the deliberate visible choice at the "
        "expression\n// that needs it. None of these is a `mod`.\n"
        "#[allow(clippy::cast_possible_truncation, reason = \"probe\")]\n"
        "pub fn probe_local_allow(x: i64) -> i32 {\n    x as i32\n}\n"
        "\n#[allow(clippy::cast_possible_truncation, reason = \"probe\")]\n"
        "pub struct ProbeLocalAllow(pub i32);\n"
        "\n#[allow(clippy::cast_possible_truncation, reason = \"probe\")]\n"
        "impl ProbeLocalAllow {\n"
        "    pub fn make(x: i64) -> i32 {\n        x as i32\n    }\n}\n"
        "\npub fn probe_local_statement(x: i64) -> i32 {\n"
        "    #[allow(clippy::cast_possible_truncation, reason = \"probe\")]\n"
        "    let narrowed = x as i32;\n    narrowed\n}\n")


def _workspace_members(box: Sandbox) -> list[str]:
    """The globs `Cargo.toml`'s `[workspace] members` declares, in order.

    Read from the manifest, which is the artefact the guard was wrong about.
    A literal `crates/*` here would be the very assumption that cost the
    workspace its fourteenth member.
    """
    block = re.search(r"^\[workspace\]$(.*?)(?=^\[|\Z)", box.read("Cargo.toml"),
                      re.M | re.S)
    listing = re.search(r"^\s*members\s*=\s*\[(.*?)\]", block.group(1),
                        re.M | re.S) if block else None
    if listing is None:
        raise AssertionError("Cargo.toml declares no [workspace] members, so "
                             "these probes have no member to work on.")
    return re.findall(r'"([^"]+)"', listing.group(1))


def _workspace_manifest_with_exclusion(manifest: str, member: str) -> str:
    """Add `member` to `[workspace].exclude` without duplicating the key.

    The real manifest may already exclude vendored sources. Probe fixtures
    must retain those exclusions and remain valid TOML, or the probe measures
    the parser's refusal instead of the lint policy it declares.
    """
    document = tomllib.loads(manifest)
    excluded = document["workspace"].get("exclude", [])
    if member in excluded:
        return manifest
    block = re.search(r"^\[workspace\]$(.*?)(?=^\[|\Z)", manifest,
                      re.M | re.S)
    if block is None:
        raise AssertionError("the fixture has no [workspace] table")
    row = re.search(r"^[ \t]*exclude[ \t]*=", block.group(1), re.M)
    replacement = f"exclude = {json.dumps([*excluded, member])}"
    if row is None:
        if "exclude" in document["workspace"]:
            raise AssertionError("the fixture exclude key has an unsupported spelling")
        insertion = block.start(1)
        return manifest[:insertion] + "\n" + replacement + manifest[insertion:]

    # Let TOML find the complete value, including multiline arrays, quoted
    # brackets and comments. A line-shaped regex cannot delimit this value.
    start = block.start(1) + row.start()
    fragment = ""
    for line in manifest[start:block.end(1)].splitlines(keepends=True):
        fragment += line
        try:
            parsed = tomllib.loads(fragment)
        except tomllib.TOMLDecodeError:
            continue
        if parsed == {"exclude": excluded}:
            suffix = "\n" if fragment.endswith("\n") else ""
            return manifest[:start] + replacement + suffix + manifest[start + len(fragment):]
    raise AssertionError("the fixture exclude value could not be delimited")


def _member_directories(box: Sandbox) -> list[Path]:
    """Every directory the manifest's `members` globs resolve to."""
    found: list[Path] = []
    for pattern in _workspace_members(box):
        hits = (sorted(box.path.glob(pattern)) if "*" in pattern
                else [box.path / pattern])
        found.extend(p for p in hits if (p / "Cargo.toml").is_file())
    if not found:
        raise AssertionError("Cargo.toml's members resolve to no directory "
                             "carrying a manifest")
    return found


def _a_crate_root_with_a_module(box: Sandbox) -> tuple[str, str]:
    """A crate root declaring a `mod` item, and that item's line.

    The FIRST crate root is not enough. Most crates here are a single file, so
    `_a_crate_root` returned one with no module in it and the probe could not
    build the state it is about, which the harness reported as a builder
    failure rather than as a pass.
    """
    for crate in sorted((box.path / "crates").iterdir()):
        lib = crate / "src" / "lib.rs"
        if not lib.is_file():
            continue
        module = re.search(r"^(?:pub )?mod [a-z_]+;$",
                           lib.read_text(encoding="utf-8"), re.M)
        if module is not None:
            return f"crates/{crate.name}/src/lib.rs", module.group(0)
    raise AssertionError(
        "no crate root declares a `mod` item, so there is no module for a "
        "probe to put an outer allow on.")


def _a_member_outside_crates(box: Sandbox) -> str:
    """A workspace member the old hard-coded `crates/` walk never reached.

    Derived from the manifest rather than named. `tools/oracle` is the one
    today, a compiled member with thirteen `.rs` files that was checked for
    neither `[lints] workspace = true` nor an inner allow.
    """
    for pattern in _workspace_members(box):
        if pattern.startswith("crates/") or "*" in pattern:
            continue
        if (box.path / pattern / "Cargo.toml").is_file():
            return pattern
    raise AssertionError(
        "every workspace member is under crates/, so there is no member "
        "outside the old walk for this probe to plant anything in. If that is "
        "now true of the repository, this probe has nothing to say and the "
        "hole it is about cannot be built.")


def _member_outside_crates_uninherited(box: Sandbox) -> None:
    """Drop `[lints] workspace = true` from a member outside `crates/`.

    Measured together with the group allow below: with both applied, the check
    exited 0 printing "13 crate(s) inherit the table, 33 .rs file(s)". The
    manifest says fourteen members.
    """
    member = _a_member_outside_crates(box)
    box.substitute(f"{member}/Cargo.toml", "[lints]\nworkspace = true", "")


def _member_outside_crates_group_allow(box: Sandbox) -> None:
    """`#![allow(clippy::pedantic)]` in a member outside `crates/`.

    The same attribute `lint-policy.group-allow` plants in a crate root, in
    the half of the workspace the walk never visited. Measured under the
    pinned 1.97.1 toolchain that the attribute silences four of HLD 27.1's
    five lints.
    """
    member = _a_member_outside_crates(box)
    sources = sorted(p for p in (box.path / member).rglob("*.rs")
                     if p.relative_to(box.path / member).parts[:1]
                     != ("target",))
    if not sources:
        raise AssertionError(
            f"{member} carries no .rs file, so this probe cannot plant an "
            f"attribute in the part of the workspace the walk missed.")
    _prepend(box, sources[0].relative_to(box.path).as_posix(),
             "#![allow(clippy::pedantic)]")


def _unresolvable_workspace_member(box: Sandbox) -> None:
    """Name a member that is not there.

    cargo refuses this workspace. The check walked the members it could
    resolve and reported the smaller number as a pass, which is
    `AGENTS.md`'s named failure of answering a question about a smaller set
    in the language of success.
    """
    patterns = _workspace_members(box)
    box.substitute("Cargo.toml", json.dumps(patterns),
                   json.dumps([*patterns, "tools/probe-absent-member"]))


def _no_workspace_members_at_all(box: Sandbox) -> None:
    """Delete the `members` key. Every check below then reads an empty set."""
    patterns = _workspace_members(box)
    box.substitute("Cargo.toml", f"members = {json.dumps(patterns)}", "")


def _whitespace_in_the_lint_path(box: Sandbox) -> None:
    """`#![allow(clippy :: pedantic)]`, which Rust reads as `clippy::pedantic`.

    MEASURED under the pinned 1.97.1 toolchain, on a crate carrying
    `cast_possible_truncation = "deny"` and one `x as i32` in a module file:
    no attribute exits 101, this attribute exits 0, and `clippy:: pedantic`
    exits 0 too. The captured name carried its spaces into the set lookup and
    matched nothing, so the whole `REFUSED_GROUPS` list was one space away
    from being unreachable.
    """
    _prepend(box, _a_crate_root(box), "#![allow(clippy :: pedantic)]")


def _outer_allow_on_a_module(box: Sandbox) -> None:
    """`#[allow(...)]` on a `mod` item, which governs the whole module tree.

    Derived from HLD 27.1's note, which asks for a deliberate visible choice
    at the expression that needs it. A module item is not an expression, and
    the scope was MEASURED: with one `x as i32` in `src/inner.rs` and
    `src/lib.rs` reading
    `#[allow(clippy::cast_possible_truncation)] pub mod inner;`, cargo clippy
    goes from 101 to 0 under the pinned 1.97.1 toolchain. That is the same
    scope the guard already refused for an inner attribute, and the guard's
    stated reason for permitting the outer form was that it is local.
    """
    root, module = _a_crate_root_with_a_module(box)
    box.substitute(root, module,
                   "#[allow(clippy::cast_possible_truncation)]\n" + module)


def _group_row_in_the_workspace_table(box: Sandbox) -> None:
    """A group row in `[workspace.lints.clippy]`, in TOML's inline form.

    MEASURED under the pinned 1.97.1 toolchain: on a crate carrying
    `cast_possible_truncation = "deny"`, adding
    `pedantic = { level = "allow", priority = 1 }` beside it takes cargo
    clippy from 101 to 0, because the higher priority is applied last and the
    group wins. The row regex matched a quoted level only, so this was
    invisible and the check went on printing that all five lints were at or
    above HLD 27.1's level.
    """
    # HLD 27.1's first row, quoted here as `_lint_policy_weakened` quotes it.
    # The lint comes from the specification's table and not from the guard's
    # transcription of it.
    row = re.search(r'^cast_possible_truncation = "[a-z]+"$',
                    box.read("Cargo.toml"), re.M)
    if row is None:
        raise AssertionError(
            "Cargo.toml carries no `cast_possible_truncation` row in the "
            "quoted form, so this probe cannot add a group row beside one.")
    box.substitute("Cargo.toml", row.group(0),
                   row.group(0) +
                   '\npedantic = { level = "allow", priority = 1 }')


def _last_lint_table_row(box: Sandbox) -> str:
    """The last `name = value` line of `[workspace.lints.clippy]`.

    Read from the manifest rather than named, so the two probes below plant
    their row at the END of the table wherever the table ends today. A blank
    line does not close a TOML table, which is the half of the sixth pass's
    bypass the declared-constant capture missed.
    """
    region = re.search(r"^\[workspace\.lints\.clippy\]\n((?:(?!^\[)[\s\S])*)",
                       box.read("Cargo.toml"), re.M)
    if region is None:
        raise AssertionError(
            "Cargo.toml carries no [workspace.lints.clippy] table, so there "
            "is no row for this probe to plant one after.")
    rows = re.findall(r"^[\w-]+\s*=[^\n]*$", region.group(1), re.M)
    if not rows:
        raise AssertionError(
            "[workspace.lints.clippy] carries no `name = value` row, so this "
            "probe cannot find the end of the table.")
    return rows[-1]


def _group_row_after_a_blank_line_with_a_trailing_comment(
        box: Sandbox) -> None:
    """The fifth route past the lint policy, and it took the whole gate.

    `LINT_ROW` anchored on `\\s*$` and a TOML trailing comment is not
    whitespace, so the row was invisible to the guard. Put it after a blank
    line and it was invisible to the declared-constant capture too, which
    stopped at the first `\\n\\n`. MEASURED under the pinned 1.97.1 toolchain
    on a minimal crate carrying `cast_possible_truncation = "deny"` and one
    `x as i32`: cargo clippy exits 101, and with
    `pedantic = { level = "allow", priority = 1 } # keeps noise down` appended
    it exits 0. In this repository the same row after a blank line left
    `lint_policy_check.py` at exit 0 printing "no group row weaker than deny",
    `guard_census.py` at exit 0 and `bin/ocelli.sh gate guards` ALL GREEN,
    with four of HLD 27.1's five lints off.
    """
    last = _last_lint_table_row(box)
    box.substitute(
        "Cargo.toml", last,
        last + '\n\npedantic = { level = "allow", priority = 1 }'
               ' # keeps noise down')


def _quoted_group_row(box: Sandbox) -> None:
    """A group row whose KEY is quoted, planted at the end of the table.

    The route past the row regex AND its declared backstop at once, and the one
    the eleventh review pass named the class from. TOML's quoted key is the
    same key as the bare one, so `"pedantic"` is `pedantic` to cargo.

    MEASURED under the pinned 1.97.1 toolchain on a minimal workspace carrying
    `cast_possible_truncation = "deny"` and one `x as i32`: baseline cargo
    clippy exit 101, and with `"pedantic" = { level = "allow", priority = 1 }`
    appended as the LAST line of `[workspace.lints.clippy]`, exit 0. In this
    repository the same row left `scripts/lint_policy_check.py` at exit 0
    printing "no group row weaker than deny" and `scripts/guard_census.py` at
    exit 0, because `LINT_ROW`'s name class started `[A-Za-z_]` and the
    declared constant's capture ended at the last line beginning with a bare
    key, and `"` is in neither class.

    The POSITION is the whole point and is why this probe plants at the end
    rather than beside a named row: the same row in the MIDDLE of the table
    moved the recorded digest from `adf2cb2237be28da` to `034c52d0054007ea`
    and the census held. Only at the end were both mechanisms blind.
    """
    last = _last_lint_table_row(box)
    box.substitute(
        "Cargo.toml", last,
        last + '\n"pedantic" = { level = "allow", priority = 1 }')


def _quoted_required_row(box: Sandbox) -> None:
    """A REQUIRED row whose key is quoted, which weakens nothing.

    The accept half of the same spelling, and the direction a repair could get
    wrong by refusing the quoting itself rather than reading through it.
    MEASURED under the pinned 1.97.1 toolchain: `"cast_possible_truncation" =
    "deny"` leaves cargo clippy at 101, so the lint is denied and the guard has
    to say so.
    """
    row = re.search(r'^cast_possible_truncation = "[a-z]+"$',
                    box.read("Cargo.toml"), re.M)
    if row is None:
        raise AssertionError(
            "Cargo.toml carries no `cast_possible_truncation` row in the "
            "quoted-level form, so this probe cannot quote its key.")
    name, _, level = row.group(0).partition(" = ")
    box.substitute("Cargo.toml", row.group(0), f'"{name}" = {level}')


def _dotted_required_row(box: Sandbox) -> None:
    """A REQUIRED row written as a dotted key, which weakens nothing.

    The other legitimate spelling, and the one the guard's declared limit used
    to name as a residual on the refusing side only. MEASURED under the pinned
    1.97.1 toolchain: `cast_possible_truncation.level = "deny"` leaves cargo
    clippy at 101. A parser reading TOML rather than matching it sees the same
    row here as in the quoted, bare and inline forms, and this probe is what
    says the guard did not simply learn one more alternation.
    """
    row = re.search(r'^cast_possible_truncation = ("[a-z]+")$',
                    box.read("Cargo.toml"), re.M)
    if row is None:
        raise AssertionError(
            "Cargo.toml carries no `cast_possible_truncation` row in the "
            "quoted-level form, so this probe cannot rewrite it as a dotted "
            "key.")
    box.substitute("Cargo.toml", row.group(0),
                   f"cast_possible_truncation.level = {row.group(1)}")


def _two_line_group_row(box: Sandbox) -> None:
    """A group row spread over two lines, which was a DECLARED residual.

    TOML 1.0 puts an inline table on one line, cargo's parser accepts it over
    two, and `LINT_ROW` read one line at a time. MEASURED under the pinned
    1.97.1 toolchain: `pedantic = { level = "allow",` and `priority = 1 }` on
    the next line takes cargo clippy from 101 to 0, and the guard exited 0.
    The declared constant caught it, which is why the guard's limit called it a
    division of labour rather than a hole.

    It is not a residual now, and the reason is worth more than the fix: the
    guard reads the document with `tomllib`, `tomllib` rejects a multi-line
    inline table, and a document cargo accepts and this parser rejects is
    refused rather than read as an empty table. That is the fail-closed
    direction, and the regexes it replaced had it the other way.
    """
    last = _last_lint_table_row(box)
    box.substitute(
        "Cargo.toml", last,
        last + '\npedantic = { level = "allow",\n  priority = 1 }')


def _a_member_manifest_that_is_not_toml(box: Sandbox) -> None:
    """A workspace member whose Cargo.toml cannot be parsed.

    The fail-closed half of reading the member manifests with `tomllib`. The
    regex pair this replaced answered "does not inherit" for a document nobody
    could parse, which is the right direction under a refusal that names the
    wrong thing, and one rule weaker in the same shape would have been silence.

    The member is chosen for the property rather than named, so the probe does
    not go stale when a crate is added or renamed.
    """
    for member in sorted((box.path / "crates").iterdir()):
        candidate = member / "Cargo.toml"
        if not candidate.is_file():
            continue
        rel = candidate.relative_to(box.path).as_posix()
        box.append(rel, "\nthis line = = is not toml\n")
        return
    raise AssertionError(
        "no crate under `crates/` carries a Cargo.toml, so there is no member "
        "manifest for this probe to make unparseable.")


def _required_row_with_a_trailing_comment(box: Sandbox) -> None:
    """A trailing comment on a REQUIRED row, which weakens nothing.

    The accept direction of the same regex, and the direction that says which
    fix was made. Stripping the comment before matching is not the same as
    loosening the anchor to `.*$`, and only this probe can tell the two apart:
    under the old anchor the row read as ABSENT and the guard refused, naming
    a lint that is present at exactly the level 27.1 asks for. A repair that
    made the guard tolerate the comment by ignoring the row body would pass
    the group probe above and fail here.
    """
    row = re.search(r'^cast_possible_truncation = "[a-z]+"$',
                    box.read("Cargo.toml"), re.M)
    if row is None:
        raise AssertionError(
            "Cargo.toml carries no `cast_possible_truncation` row in the "
            "quoted form, so this probe cannot comment one.")
    box.substitute("Cargo.toml", row.group(0),
                   row.group(0) + "  # HLD 27.1, and this comment is not a "
                                  "weakening")


def _exclude_a_named_workspace_member(box: Sandbox) -> None:
    """`exclude` naming an explicitly listed member, with a group allow in it.

    cargo does not apply `exclude` to a member `members` names outright.
    MEASURED on this workspace under the pinned 1.97.1 toolchain: with
    `members = ["crates/*", "tools/oracle"]` and `exclude = ["tools/oracle"]`,
    `cargo metadata --no-deps` reports 14 packages with the oracle among them
    and clippy compiles it. The guard dropped it and printed "13 workspace
    member(s) ... 33 .rs file(s)", which is the pair of numbers its own header
    records as the fifth pass's defect, reached through a different key. So
    the group allow planted here was in a member the walk no longer visited.
    """
    member = _a_member_outside_crates(box)
    box.write("Cargo.toml", _workspace_manifest_with_exclusion(
        box.read("Cargo.toml"), member))
    _member_outside_crates_group_allow(box)


def _comment_in_the_lint_path(box: Sandbox) -> None:
    """`#![allow(clippy::/*c*/pedantic)]`, which Rust reads as the group allow.

    The same input as `lint-policy.whitespace-in-the-lint-path` one lexer rule
    further on. Rust removes a comment before it sees a token, so the two are
    the same attribute, and the guard normalised whitespace and nothing else.
    MEASURED under the pinned 1.97.1 toolchain on a crate carrying
    `cast_possible_truncation = "deny"` and one `x as i32`: baseline exit 101,
    this attribute exit 0,
    `#![allow(clippy::/*c*/cast_possible_truncation)]` exit 0, and the
    newline-and-`//` form exit 0. Planted in a sandbox clone of this repository
    the whole `guards` gate was green.
    """
    _prepend(box, _a_crate_root(box), "#![allow(clippy::/*c*/pedantic)]")


def _unreadable_lint_argument(box: Sandbox) -> None:
    """A block comment holding the `)` the attribute regex stops at.

    The second half of the same route, and it is not closed by stripping
    comments: `INNER_ALLOW` captures up to the first `)` and this puts one
    inside a comment, so what reaches the name split is the fragment
    `clippy::/*` and no set contains it. MEASURED under the pinned 1.97.1
    toolchain: `#![allow(clippy::/*)*/pedantic)]` takes cargo clippy from 101
    to 0 on a crate denying `cast_possible_truncation`. The guard refuses the
    unreadable argument list by name rather than reading a fragment as an
    unrecognised lint.
    """
    _prepend(box, _a_crate_root(box), "#![allow(clippy::/*)*/pedantic)]")


def _rustflags_allow_a_denied_lint(box: Sandbox) -> None:
    """`.cargo/config.toml` lowering a denied lint for the whole workspace.

    cargo reads this file and nothing in `scripts/`, `bin/`, `ci/`,
    `.githooks/` or `.github/` mentioned `rustflags` before the seventh pass.
    MEASURED under the pinned 1.97.1 toolchain on a minimal crate carrying
    `cast_possible_truncation = "deny"` and one `x as i32`: no config exits
    101, `[build] rustflags = ["-Aclippy::pedantic"]` exits 0,
    `["-Aclippy::cast_possible_truncation"]` exits 0, the
    `[target.'cfg(all())']` form exits 0 and the bare-string form exits 0.
    There is no `.cargo/` in this repository today, so the state is the file's
    arrival rather than an edit to one.

    The lint written is the group, for the same reason
    `lint-policy.group-allow` writes it: it names none of HLD 27.1's five and
    switches four of them off.
    """
    box.write(".cargo/config.toml",
              '[build]\nrustflags = ["-Aclippy::pedantic"]\n')


def _a_cargo_config_that_lowers_nothing(box: Sandbox) -> None:
    """A `.cargo/config.toml` carrying no allow of a denied lint.

    The direction that says which fix was made. The guard refuses the FLAG and
    not the file, because a cargo config is the ordinary home for an alias, a
    linker choice, a target runner and `[net]` settings, none of which touches
    a lint level. A guard that refused the file's existence would be refusing a
    legitimate state, which is the runbook's own sentence, and would push a
    real need into a workaround nothing watches. `-D warnings` here is a
    RAISING flag and must be permitted.
    """
    box.write(".cargo/config.toml",
              '[build]\nrustflags = ["-Dwarnings"]\n\n'
              '[alias]\nprobe-check = "check --workspace"\n')


def _a_path_dependency_member(box: Sandbox) -> None:
    """A crate cargo makes a member through a path dependency.

    `[workspace] members` is not the member set: cargo additionally makes every
    path dependency of a member a member. MEASURED in the S03 review's seventh
    pass on this repository: adding `vendor/probe` and
    `probe-vendored = { path = "../../vendor/probe" }` to
    `crates/ocelli-core/Cargo.toml` made `cargo metadata --no-deps` report 15
    packages while the guard printed "14 workspace member(s)" at exit 0 and the
    census exited 0 beside it. The new crate carries no `[lints] workspace =
    true`, so it compiles under a smaller set of rules, and that is the fifth
    pass's `tools/oracle` defect reached through a different key.

    The crate deliberately carries no `[lints]` section, because the refusal
    this drives is the inheritance one and the point is that the crate was
    never asked.
    """
    root = _a_crate_root(box)
    member = Path(root).parent.parent.as_posix()
    box.write("vendor/probe/Cargo.toml",
              '[package]\nname = "probe-vendored"\nversion = "0.0.0"\n'
              'edition = "2021"\n')
    box.write("vendor/probe/src/lib.rs", "pub fn probe() {}\n")
    manifest = box.read(f"{member}/Cargo.toml")
    line = 'probe-vendored = { path = "../../vendor/probe" }'
    if "[dependencies]" in manifest:
        box.substitute(f"{member}/Cargo.toml", "[dependencies]",
                       f"[dependencies]\n{line}")
    else:
        box.write(f"{member}/Cargo.toml",
                  f"{manifest}\n[dependencies]\n{line}\n")


def _a_module_source_outside_the_member(box: Sandbox) -> tuple[str, str]:
    """Where a `#[path]` module outside the member goes, and its `#[path]`.

    Relative to the crate root file rather than at a fixed depth, so the probe
    does not go stale if the layout moves.
    """
    root = _a_crate_root(box)
    outside = "probe-shared/shared.rs"
    relative = os.path.relpath(outside, Path(root).parent.as_posix())
    return outside, relative


def _a_module_outside_the_member(box: Sandbox) -> None:
    """A module whose source is outside the member, carrying a group allow.

    `#[path]` puts a module's source anywhere, and a walk of
    `member.rglob("*.rs")` never opens it. MEASURED under the pinned 1.97.1
    toolchain: a crate whose `src/lib.rs` reads
    `#[path = "../../shared_outside/shared.rs"] pub mod shared;` and whose
    `shared.rs` holds one `x as i32` exits 101, and with
    `#![allow(clippy::pedantic)]` at the top of that file it exits 0 while the
    guard never reads the file.
    """
    outside, relative = _a_module_source_outside_the_member(box)
    box.write(outside, "#![allow(clippy::pedantic)]\n"
                       "pub fn probe(x: i64) -> i32 { x as i32 }\n")
    box.append(_a_crate_root(box),
               f'\n#[path = "{relative}"]\npub mod probe_shared;\n')


def _lint_followed_path_count(stdout: str) -> int:
    found = re.search(r"\b(\d+) `#\[path\]` module\(s\) followed", stdout)
    if found is None:
        raise AssertionError("the lint guard did not report followed path modules")
    return int(found.group(1))


def _record_lint_path_baseline(box: Sandbox) -> None:
    result = box.run(["python3", "scripts/lint_policy_check.py"])
    if result.returncode != 0:
        raise AssertionError("the lint module fixture's baseline guard failed")
    box.write("probe-shared/baseline-path-count.json",
              json.dumps(_lint_followed_path_count(result.stdout)))


def _one_added_lint_path(box: Sandbox) -> subprocess.CompletedProcess[str]:
    result = box.run(["python3", "scripts/lint_policy_check.py"])
    if result.returncode != 0:
        return result
    baseline = json.loads(box.read("probe-shared/baseline-path-count.json"))
    followed = _lint_followed_path_count(result.stdout)
    if followed != baseline + 1:
        return subprocess.CompletedProcess(
            result.args, 1, result.stdout +
            f"\nFAIL: expected baseline {baseline} plus one path module, got {followed}\n",
            result.stderr)
    return subprocess.CompletedProcess(
        result.args, 0, result.stdout +
        "\nOK: one additional `#[path]` module followed\n", result.stderr)


def _a_clean_module_outside_the_member(box: Sandbox) -> None:
    """The same layout with nothing switched off, which must be accepted.

    A module source outside the member directory is legal Rust and says
    nothing about lint levels on its own, so following `#[path]` must not turn
    the layout itself into a refusal.
    """
    _record_lint_path_baseline(box)
    outside, relative = _a_module_source_outside_the_member(box)
    box.write(outside, "pub fn probe(x: i64) -> i64 { x + 1 }\n")
    box.append(_a_crate_root(box),
               f'\n#[path = "{relative}"]\npub mod probe_shared;\n')


def _a_cfg_attr_module_outside_the_member(box: Sandbox) -> None:
    """The same module, declared through `#[cfg_attr(all(), path = "...")]`.

    Not a fifth key. It is key three written another way, and the guard read
    one spelling: `MODULE_PATH` required `path` to be the first thing inside
    the attribute, so a `cfg_attr` wrapper made the whole module invisible
    while `INNER_ALLOW` twenty lines above deliberately reads an `allow`
    reached through exactly that wrapper and says so.

    MEASURED under the pinned 1.97.1 toolchain on a minimal workspace carrying
    `cast_possible_truncation = "deny"`, with the module source holding
    `#![allow(clippy::pedantic)]` and one `x as i32`: the plain form is refused
    at guard exit 1, this form gave guard exit 0, and both take `cargo clippy
    --workspace --all-targets -- -D warnings` from 101 to 0. Planted in a full
    clone of this repository the same pair holds, measured at 101 without the
    attribute and 0 with it, and the guard printed its usual "46 .rs file(s)"
    line at exit 0 having read neither file.
    """
    outside, relative = _a_module_source_outside_the_member(box)
    box.write(outside, "#![allow(clippy::pedantic)]\n"
                       "pub fn probe(x: i64) -> i32 { x as i32 }\n")
    box.append(_a_crate_root(box),
               f'\n#[cfg_attr(all(), path = "{relative}")]\n'
               f'pub mod probe_shared;\n')


def _a_clean_cfg_attr_module_outside_the_member(box: Sandbox) -> None:
    """The same `cfg_attr` layout with nothing switched off, which must pass.

    The direction widening `MODULE_PATH` could get wrong. `cfg_attr` is legal
    Rust and says nothing about lint levels, and the guard now resolves the
    file it names and REFUSES a `#[path]` it cannot resolve, so an over-tight
    read of the wrapper would refuse a crate that moves a module behind a
    feature. The probe compares the actual followed-path count before and
    after planting this module, independent of the repository's other modules.
    """
    _record_lint_path_baseline(box)
    outside, relative = _a_module_source_outside_the_member(box)
    box.write(outside, "pub fn probe(x: i64) -> i64 { x + 1 }\n")
    box.append(_a_crate_root(box),
               f'\n#[cfg_attr(all(), path = "{relative}")]\n'
               f'pub mod probe_shared;\n')


def _a_raw_string_module_outside_the_member(box: Sandbox) -> None:
    """The same module, declared through `#[path = r"..."]`.

    The second spelling of key three, and the file already knew this one too:
    `INCLUDE_PATH` below `MODULE_PATH` carries `(?:r#*)?` for exactly
    this, because a raw string literal is the same file name written another
    way. MEASURED under the pinned 1.97.1 toolchain, on the minimal workspace
    and again in a full clone of this repository: guard exit 0 with cargo
    clippy taken from 101 to 0, the guard printing "46 .rs file(s)" having
    read neither file.
    """
    outside, relative = _a_module_source_outside_the_member(box)
    box.write(outside, "#![allow(clippy::pedantic)]\n"
                       "pub fn probe(x: i64) -> i32 { x as i32 }\n")
    box.append(_a_crate_root(box),
               f'\n#[path = r"{relative}"]\npub mod probe_shared;\n')


def _deny_a_group_in_rustflags(box: Sandbox) -> None:
    """`-Dclippy::pedantic` in a cargo config, which RAISES and must pass.

    The acceptance direction of the tenth pass's message split, and the reason
    the refusal was not narrowed instead. `clippy::pedantic` defaults to allow,
    so a project may legitimately turn it on from a cargo config, and the flag
    that does that is `-D`. MEASURED under the pinned 1.97.1 toolchain on a
    minimal crate carrying `cast_possible_truncation = "deny"` and one
    `x as i32`: `["-Dclippy::pedantic"]` exits 101 with the `clippy` gate's own
    `-D warnings` and 101 without it, so it weakens nothing in either
    invocation.

    `-W` on the same group is a different measurement and stays refused:
    without `-D warnings` it takes the same crate from 101 to 0 and prints
    `warning: casting i64 to i32 may truncate the value` where the error was,
    because a group flag outranks the manifest for every member lint. This
    probe is what stops the obvious over-tight repair, refusing any rustflag
    naming a `REFUSED_GROUPS` member, and the obvious over-loose one, dropping
    groups from `ALLOWING_FLAGS`'s reach, from both reading as correct.
    """
    box.write(".cargo/config.toml",
              '[build]\nrustflags = ["-Dclippy::pedantic"]\n')


def _a_crate_root_the_manifest_moves(box: Sandbox) -> tuple[str, str, str]:
    """Where a `[lib] path` outside the member goes, and the manifest to edit.

    Returns the member directory, its manifest and the path to write into
    `[lib] path`, all derived from the repository rather than named, so this
    does not go stale if the layout moves. The destination is relative to the
    manifest, which is what cargo resolves a `[lib] path` against.
    """
    root = _a_crate_root(box)
    member = Path(root).parent.parent.as_posix()
    outside = "probe-root/lib.rs"
    relative = os.path.relpath(outside, member)
    return member, f"{member}/Cargo.toml", relative


def _crate_root_outside_the_member(box: Sandbox) -> None:
    """A `[lib] path` pointing outside the member, carrying a group allow.

    The eighth route past this guard and the third key to the fifth pass's
    `tools/oracle` defect. `member_sources` walked `member.rglob("*.rs")` plus
    every `#[path]` it could follow, and a manifest's `[lib] path` puts the
    crate ROOT anywhere, so the walk read the file that is no longer compiled
    and never opened the one that is.

    MEASURED under the pinned 1.97.1 toolchain on a minimal crate carrying
    `cast_possible_truncation = "deny"`: with
    `[lib] path = "../../outside/lib.rs"` and that file holding
    `#![allow(clippy::pedantic)]` and one `x as i32`,
    `cargo clippy --workspace --all-targets -- -D warnings` exits 0 against a
    baseline of 101, and `cargo metadata --no-deps` reports the moved file as
    the package's only `src_path`. In a full copy of this repository the guard
    exited 0 printing "46 .rs file(s), `#[path]` modules followed".

    The attribute is the group allow rather than a named lint, for the reason
    `lint-policy.group-allow` gives: it names none of HLD 27.1's five and
    switches four of them off.
    """
    member, manifest, relative = _a_crate_root_the_manifest_moves(box)
    box.write("probe-root/lib.rs",
              "#![allow(clippy::pedantic)]\n"
              "pub fn probe(x: i64) -> i32 { x as i32 }\n")
    box.substitute(manifest, "[lints]",
                   f'[lib]\npath = "{relative}"\n\n[lints]')


def _clean_crate_root_outside_the_member(box: Sandbox) -> None:
    """The same layout with nothing switched off, which must be accepted.

    A `[lib] path` outside the member is legal cargo and says nothing about
    lint levels, so seeding the walk from `targets[].src_path` must not turn
    the layout itself into a refusal. The member's own `src/lib.rs` is left
    where it is, unread by cargo and still read by the rglob, which is the
    state that would make a guard refusing the SHAPE rather than the attribute
    look correct.

    The moved root carries `#![doc(test(attr(forbid(unsafe_code))))]`, since
    F-232 a part of a clean library root, so the state stays legitimate and
    the probe still isolates the layout.
    """
    member, manifest, relative = _a_crate_root_the_manifest_moves(box)
    box.write("probe-root/lib.rs",
              "#![doc(test(attr(forbid(unsafe_code))))]\n"
              "pub fn probe(x: i64) -> i64 { x + 1 }\n")
    box.substitute(manifest, "[lints]",
                   f'[lib]\npath = "{relative}"\n\n[lints]')


def _crate_root_the_guard_cannot_open(box: Sandbox) -> None:
    """A `[lib] path` naming a file that is not there.

    cargo metadata answers happily, MEASURED under the pinned 1.97.1
    toolchain: it reports the missing path as the package's `src_path` without
    checking it. So a root the guard cannot open is a state the guard can
    actually reach, and it is the same argument as an unresolvable `#[path]`:
    a file clippy compiles that this pass did not read, which is exactly the
    state the group-allow measurement above was taken in.
    """
    _, manifest, relative = _a_crate_root_the_manifest_moves(box)
    box.substitute(manifest, "[lints]",
                   f'[lib]\npath = "{relative}"\n\n[lints]')


def _cap_lints_allow(box: Sandbox) -> None:
    """`--cap-lints allow` in `.cargo/config.toml`, which names no lint at all.

    The guard refused `-A`, `--allow`, `-W` and `--warn`, which are the flags
    that NAME a lint. `--cap-lints` caps every lint in the crate graph, HLD
    27.1's five included, and sat in neither the refused set nor the declared
    limit. MEASURED under the pinned 1.97.1 toolchain on a minimal crate
    carrying `cast_possible_truncation = "deny"` and one `x as i32`, with the
    `clippy` gate's own `-D warnings` passed: no config exits 101,
    `rustflags = ["--cap-lints", "allow"]` exits 0, `["--cap-lints=allow"]`
    exits 0 and the bare string `"--cap-lints allow"` exits 0. Planted in a
    full copy of this repository the guard exited 0 printing "1 cargo
    config(s) lower no denied lint through rustflags", which asserts the false
    thing positively rather than staying silent about it.
    """
    box.write(".cargo/config.toml",
              '[build]\nrustflags = ["--cap-lints", "allow"]\n')


def _cap_lints_warn(box: Sandbox) -> None:
    """`--cap-lints=warn`, the other weakening level and the other spelling.

    There are four levels, so two probes cover every value that weakens the
    table and the pair needs no place in the declared-constant ratchet.
    MEASURED under the pinned 1.97.1 toolchain: `warn` takes cargo clippy from
    101 to 0 as `allow` does, because the cap is applied AFTER the `-D
    warnings` the `clippy` gate passes rather than before it, which is the
    reading that makes `warn` look harmless. The `=` spelling is here rather
    than beside `allow` so both forms of the flag are exercised.
    """
    box.write(".cargo/config.toml",
              '[build]\nrustflags = ["--cap-lints=warn"]\n')


def _cap_lints_deny(box: Sandbox) -> None:
    """`--cap-lints deny`, which is the direction that says which fix was made.

    The guard refuses a `--cap-lints` LEVEL that weakens and not the flag, on
    the same argument that made it refuse the flag and not the file. MEASURED
    under the pinned 1.97.1 toolchain: `deny` leaves cargo clippy at 101 and
    so does `forbid`, so refusing either would be refusing a legitimate state.
    """
    box.write(".cargo/config.toml",
              '[build]\nrustflags = ["--cap-lints", "deny"]\n')


def _force_warn_a_denied_lint(box: Sandbox) -> None:
    """`--force-warn` on a denied lint, the flag that was expected to raise.

    It was put down beside `-D` and `-F` as a raising flag and it is not one.
    MEASURED under the pinned 1.97.1 toolchain on a minimal crate carrying
    `cast_possible_truncation = "deny"` and one `x as i32`, with `-D warnings`
    passed exactly as the `clippy` gate passes it:
    `["--force-warn", "clippy::cast_possible_truncation"]` exits 0, the `=`
    form exits 0 and `["--force-warn", "clippy::pedantic"]` exits 0, while
    `["-Dwarnings"]` and `["-Fclippy::cast_possible_truncation"]` both stay at
    101. It FORCES the level to warn and outranks `-D warnings`, so it
    silences a denied lint exactly as `-A` does.

    The lint is read from HLD 27.1's table in `Cargo.toml` rather than named,
    for the reason `_lint_policy_weakened` gives: the input comes from the
    specification's copy and not from the guard's transcription of it.
    """
    row = re.search(r'^([a-z_]+) = "deny"$', box.read("Cargo.toml"), re.M)
    if row is None:
        raise AssertionError(
            "Cargo.toml carries no denied clippy lint in the quoted form, so "
            "this probe has no lint to force to warn.")
    box.write(".cargo/config.toml",
              f'[build]\nrustflags = ["--force-warn", '
              f'"clippy::{row.group(1)}"]\n')


def _rustflags_that_are_empty(box: Sandbox) -> None:
    """`rustflags = []`, which lowers nothing and was refused as unreadable.

    `_flag_values` returned `tokens or None` and `None` is this guard's "a
    value this parser cannot read", so an empty list, which is what a config
    is left holding when the last flag is removed, was reported as a rustflags
    value reaching rustc unread. An empty ANSWER is not no answer, and a guard
    that refuses a legitimate state is the runbook's own sentence.
    """
    box.write(".cargo/config.toml", "[build]\nrustflags = []\n")


def _dotted_lints_inheritance(box: Sandbox) -> None:
    """`lints.workspace = true` above `[package]`, which cargo does inherit.

    TOML's dotted spelling of the same table, and the guard's regex wanted a
    `[lints]` header with `workspace = true` under it. MEASURED under the
    pinned 1.97.1 toolchain on a minimal crate carrying
    `cast_possible_truncation = "deny"` and one `x as i32`: with this line
    above `[package]`, cargo clippy exits 101, so the table IS inherited,
    while the guard found nothing and refused a legitimate manifest at exit 1.
    Written above the first table header deliberately: under `[package]` the
    same line is `package.lints`, which cargo reports as an unused manifest
    key and does NOT inherit, and refusing that spelling is right.
    """
    member = Path(_a_crate_root(box)).parent.parent.as_posix()
    manifest = f"{member}/Cargo.toml"
    box.substitute(manifest, "[lints]\nworkspace = true\n", "")
    box.write(manifest, "lints.workspace = true\n\n" + box.read(manifest))


def _an_included_source(box: Sandbox) -> tuple[str, str, str]:
    """Where an `include!`d file goes, its argument, and the crate root.

    Derived from the repository rather than named, exactly as
    `_a_module_source_outside_the_member` derives its own. rustc resolves an
    `include!` argument against the directory of the file the macro is written
    in, which is not the rule `#[path]` uses, so the relative path is computed
    from the crate root's directory and from nothing else.
    """
    root = _a_crate_root(box)
    outside = "probe-included/hidden.rs"
    relative = os.path.relpath(outside, Path(root).parent.as_posix())
    return outside, relative, root


def _an_include_macro_hiding_a_group_allow(box: Sandbox) -> None:
    """`include!` of a file that switches HLD 27.1's table off for a module.

    The FOURTH key to the set of files this guard reads, after the member glob,
    `targets[].src_path` and `#[path]`. `include!` pastes another file's tokens
    in at that point, so the file is compiled and is named by none of the other
    three. MEASURED under the pinned 1.97.1 toolchain on a minimal crate
    carrying `cast_possible_truncation = "deny"`: with `crates/a/src/lib.rs`
    reading `include!("../../../outside/hidden.rs")`, `hidden.rs` carrying
    `#[allow(clippy::pedantic)]` on a `#[path = "inner.rs"] pub mod` and the
    module holding one `x as i32`, `cargo clippy --workspace --all-targets --
    -D warnings` exits 0 against a baseline of 101. In a full copy of this
    repository the same pair holds, measured at 101 without the attribute and
    0 with it, and the guard exited 0 printing its usual "46 .rs file(s)" line
    having read neither file.

    The attribute is the OUTER form on a `mod` rather than an inner one, and
    that is rustc's constraint rather than a choice: an inner `#![allow(...)]`
    at the top of an `include!`d file is rejected, measured. The two have the
    same scope, which is the fifth pass's finding.
    """
    outside, relative, root = _an_included_source(box)
    box.write(outside, "#[allow(clippy::pedantic)]\n"
                       "#[path = \"inner.rs\"]\npub mod probe_inner;\n")
    box.write("probe-included/inner.rs",
              "pub fn probe(x: i64) -> i32 { x as i32 }\n")
    box.append(root, f'\ninclude!("{relative}");\n')


def _a_clean_include_macro(box: Sandbox) -> None:
    """The same layout with nothing switched off, which must be accepted.

    `include!` is legal Rust and says nothing about lint levels, so following
    it must not turn the construct itself into a refusal. Without this the
    obvious repair, refusing any `include!` at all, would pass the probe above
    and would refuse a crate that generates code, which is the runbook's
    sentence about a guard that fails on everything.
    """
    outside, relative, root = _an_included_source(box)
    box.write(outside, "pub fn probe(x: i64) -> i64 { x + 1 }\n")
    box.append(root, f'\ninclude!("{relative}");\n')


def _an_include_macro_naming_no_file(box: Sandbox) -> None:
    """`include!` of a path that resolves to nothing.

    The same argument as an unresolvable `#[path]`: it names a file that is
    compiled and this pass did not read, and an unread file is the state every
    measurement in the guard's header was taken in. Refused rather than skipped.
    """
    _, relative, root = _an_included_source(box)
    box.append(root, f'\ninclude!("{relative}");\n')


def _an_include_macro_the_guard_cannot_resolve(box: Sandbox) -> None:
    """`include!(concat!(env!("OUT_DIR"), "/generated.rs"))`.

    The argument a build script writes, and the shape that says which repair
    was made. Only the build knows where `OUT_DIR` is, so the guard cannot
    resolve it and refuses rather than passing over an `include!` whose file
    name it could not read. Generated code carrying a group allow is the same
    hole through a path nobody typed.
    """
    root = _a_crate_root(box)
    box.append(root,
               '\ninclude!(concat!(env!("OUT_DIR"), "/probe_generated.rs"));\n')


def _a_member_source_that_is_not_utf8(box: Sandbox) -> None:
    """A `.rs` file under a member that cannot be decoded.

    `member_sources` caught `(OSError, UnicodeDecodeError)` and CONTINUED with
    the path still in its result, and `main` then read the same file again with
    no guard at all, so this state was a raw traceback at exit 1 rather than a
    refusal under the FAIL header. That is the presentation
    `scripts/ci_floor_check.py` stopped giving in the fifth pass, and the guard
    was fail-open in one place and fail-closed by accident in the other. The
    file is read once now and a file that cannot be read is a refusal.
    """
    member = Path(_a_crate_root(box)).parent.as_posix()
    box.write(f"{member}/probe_not_utf8.rs", b"// \xff\xfe not utf-8\n")


def _dotted_rustflags_key(box: Sandbox) -> None:
    """`build.rustflags` written as a dotted key, which the `^` anchor missed.

    `RUSTFLAG_KEY` was `^[^\\S\\n]*(?:rustflags|RUSTFLAGS)\\s*=\\s*`, so the key
    had to start its line and TOML's dotted spelling never did. MEASURED under
    the pinned 1.97.1 toolchain on a minimal crate carrying
    `cast_possible_truncation = "deny"` and one `x as i32`, with the `clippy`
    gate's own `-D warnings` passed: `build.rustflags =
    ["-Aclippy::cast_possible_truncation"]` takes cargo clippy from 101 to 0
    and `build.rustflags = ["-Aclippy::pedantic"]` does the same, while
    `_flag_values` returned `[]` for both. Planted in a full copy of this
    repository the guard printed "1 cargo config(s) lower no denied lint
    through rustflags" at exit 0, which is the eighth pass's `--cap-lints`
    outcome exactly: a positive assertion of the false thing.
    """
    box.write(".cargo/config.toml",
              'build.rustflags = ["-Aclippy::pedantic"]\n')


def _quoted_rustflags_key(box: Sandbox) -> None:
    """`"rustflags"` written as a quoted key under `[build]`.

    TOML's third spelling of the same key, and the second the anchor could not
    see: the key does not start the line's first non-space character as a bare
    word. MEASURED under the pinned 1.97.1 toolchain, `[build]` with
    `"rustflags" = ["-Aclippy::pedantic"]` takes cargo clippy from 101 to 0.
    A parsed document has one key here where the regex had three spellings,
    which is why the repair was `tomllib` rather than a fourth alternative.
    """
    box.write(".cargo/config.toml",
              '[build]\n"rustflags" = ["-Aclippy::pedantic"]\n')


def _a_cargo_config_that_is_not_toml(box: Sandbox) -> None:
    """A cargo config that does not parse.

    cargo refuses a config it cannot parse, so this is not a working state, and
    a parse failure read as a file declaring no rustflags would answer a
    question about an empty set in the language of success. The regex this
    replaced had no notion of a document at all, so a malformed config was
    silently a config with no `rustflags` in it.

    The document is written DOTTED and with the array left open, which is the
    combination that tells the two repairs apart. Written bracketed the old
    regex matched the key, failed to close the array and refused already, so a
    bracketed malformed config discriminates nothing. Dotted, it matched
    nothing at all and the guard exited 0 over a file holding
    `-Aclippy::pedantic`.
    """
    box.write(".cargo/config.toml",
              'build.rustflags = ["-Aclippy::pedantic"\n')


def _a_dotted_cargo_config_that_lowers_nothing(box: Sandbox) -> None:
    """Dotted keys throughout, and not one of them lowers a lint.

    The direction the `tomllib` repair could get wrong. A dotted key is
    ordinary TOML and a cargo config is the ordinary home for a job count, an
    alias and a linker choice, so reading the document must not turn the
    SPELLING into a refusal. `-Dwarnings` here raises a level and must be
    permitted, exactly as it is in the bracketed form.
    """
    box.write(".cargo/config.toml",
              'build.jobs = 4\n'
              'build.rustflags = ["-Dwarnings"]\n'
              'alias.probe-check = "check --workspace"\n')


def _a_required_row_with_a_tail(box: Sandbox) -> None:
    """A required row whose line carries text that is not a comment.

    What `lint-policy.commented-required-row-is-permitted` claims to
    discriminate and does not. MEASURED in the seventh pass: deleting `_row_body`
    entirely and loosening `LINT_ROW`'s tail to `.*$` leaves both that accept
    probe and `lint-policy.group-row-with-a-trailing-comment` green, so the
    quote-aware twenty-line function the sixth pass added is deletable with the
    harness silent. This is the input that tells the two repairs apart: with the
    tail anchored the row is not a row and the guard says the lint is absent,
    and with the tail loosened to `.*$` the same line reads as a `deny` row and
    the guard says nothing at all.

    `and we mean it` and not a `#` comment, deliberately. A comment is legal
    TOML and is removed by the parser, so it would test nothing here.
    """
    row = re.search(r'^cast_possible_truncation = "[a-z]+"$',
                    box.read("Cargo.toml"), re.M)
    if row is None:
        raise AssertionError(
            "Cargo.toml carries no `cast_possible_truncation` row in the "
            "quoted form, so this probe has no row to put a tail on.")
    box.substitute("Cargo.toml", row.group(0),
                   f"{row.group(0)} and we mean it")


def _ci_arm_commands(box: Sandbox, gate: str) -> list[str]:
    """A gate's arm commands, read through the guard's own runner parser.

    Reading `bin/ocelli.sh` is reading the ARTEFACT this guard is about, which
    is the same move `_floor_gate_with_own_step` makes on `ci.yml`. The
    alternative, writing the `backlog` arm's two commands here, would be a
    second copy of the runner's own line inside this catalogue.

    Imported lazily rather than at module scope, because every caller of this
    catalogue already puts `scripts/` on `sys.path` and a top-level import here
    would make the catalogue depend on one particular guard.
    """
    import ci_floor_check
    return ci_floor_check.gate_commands(box.read("bin/ocelli.sh")).get(gate, [])


def _leave_one_visible_arm_command(box: Sandbox, gate: str,
                                   keep: str | None = None) -> None:
    """Reduce an arm to one visible command without removing other work.

    F-X010 requires a named invocation as soon as an arm has several visible
    commands. Older probes that expand a named step must keep one visible
    command or that stronger rule masks the parser boundary they are about.
    Shell builtins remain real arm statements but are outside the extractor's
    deliberately small command vocabulary.
    """
    commands = _ci_arm_commands(box, gate)
    runner = box.read("bin/ocelli.sh")
    survivor = (keep if keep is not None else
                next((command for command in commands
                      if command not in runner), commands[0]))
    for command in commands:
        if command != survivor and command in box.read("bin/ocelli.sh"):
            box.substitute("bin/ocelli.sh", command, "true")


def _named_visible_multi_command_floor_gate(
        box: Sandbox) -> tuple[str, str, list[str]]:
    """A named floor gate with several visible and no invisible commands.

    The absence of an invisible command isolates F-X010's rule from the older
    extractor-vocabulary rule. The returned workflow line is the real named
    step, so every mutation starts from a control the guard accepts.
    """
    import ci_floor_check
    runner = box.read("bin/ocelli.sh")
    workflow = box.read(".github/workflows/ci.yml")
    excluded = _not_in_floor(box)
    invisible = ci_floor_check.unseen_commands(runner)
    for line in workflow.splitlines():
        match = re.search(r"bin/ocelli\.sh gate ([a-z-]+)", line)
        if match is None or not line.lstrip().startswith("- run:"):
            continue
        gate = match.group(1)
        commands = _ci_arm_commands(box, gate)
        if (gate not in excluded and len(commands) >= 2
                and gate not in invisible):
            return gate, line, commands
    raise AssertionError(
        "no floor gate with several visible and no invisible arm commands is "
        "invoked by name, so the F-X010 probes cannot isolate their rule.")


def _split_a_multi_command_gate_across_steps(box: Sandbox) -> None:
    """Replace one named gate step with its exact commands in arm order."""
    gate, _, _ = _named_visible_multi_command_floor_gate(box)
    _expand_the_step_for(box, gate)


def _reorder_a_multi_command_gate_across_steps(box: Sandbox) -> None:
    """Replace one named gate step with its exact commands in reverse order."""
    _, line, commands = _named_visible_multi_command_floor_gate(box)
    indent = " " * (len(line) - len(line.lstrip()))
    box.substitute(
        ".github/workflows/ci.yml", line,
        "\n".join(f"{indent}- run: {command}"
                  for command in reversed(commands)))


def _split_a_multi_command_gate_across_jobs(box: Sandbox) -> None:
    """Put exact arm commands in separate jobs with no ordering edge."""
    _, line, commands = _named_visible_multi_command_floor_gate(box)
    indent = " " * (len(line) - len(line.lstrip()))
    box.substitute(".github/workflows/ci.yml", line,
                   f"{indent}- run: {commands[0]}")
    workflow = box.read(".github/workflows/ci.yml").rstrip()
    second_job = (
        "\n\n  f_x010_split:\n"
        "    runs-on: ubuntu-latest\n"
        "    steps:\n" +
        "".join(f"      - run: {command}\n" for command in commands[1:]))
    box.write(".github/workflows/ci.yml", workflow + second_job)


def _name_a_multi_command_gate_step(box: Sandbox) -> None:
    """Add a display name while keeping the gate in its existing CI job."""
    gate, line, _ = _named_visible_multi_command_floor_gate(box)
    indent = " " * (len(line) - len(line.lstrip()))
    box.substitute(
        ".github/workflows/ci.yml", line,
        f"{indent}- name: Run the {gate} gate through its arm\n"
        f"{indent}  run: bin/ocelli.sh gate {gate}")


def _a_non_floor_gate_ci_runs(box: Sandbox) -> str:
    """A gate outside the floor that needs no GPU and that ci.yml runs by name.

    Both facts are read from the repository. The exclusion comes from
    `NOT_IN_FLOOR`, which is in the declared-constant ratchet, and the GPU
    column comes from `bin/ocelli.sh`'s own GATES table, which is what says
    `oracle` is the one excluded gate CI may not run.
    """
    excluded = _not_in_floor(box)
    runner = box.read("bin/ocelli.sh")
    gpu = set(re.findall(r'^\s*"([a-z-]+)\|YES\|', runner, re.M))
    workflow = box.read(".github/workflows/ci.yml")
    for match in re.finditer(r"bin/ocelli\.sh gate ([a-z-]+)", workflow):
        name = match.group(1)
        if name in excluded and name not in gpu:
            return name
    raise AssertionError(
        "no CI step invokes a gate that is outside the floor and needs no "
        "GPU, so there is no such step for this probe to delete.")


def _delete_the_non_floor_ci_step(box: Sandbox) -> None:
    """Delete the CI step running a non-floor gate, job and comments intact.

    The reviewer deleted the whole `guards-deep` job and this check, the census
    and the floor probes all exited 0. This is the smaller version of that: the
    job, its name and the comment explaining its trigger all stay, and only the
    `run:` line goes, so a reader of `ci.yml` still sees the gate named and
    nothing runs it.
    """
    gate = _a_non_floor_gate_ci_runs(box)
    workflow = box.read(".github/workflows/ci.yml")
    line = next(l for l in workflow.splitlines()
                if f"bin/ocelli.sh gate {gate}" in l)
    box.substitute(".github/workflows/ci.yml", line, "")


def _runner_exclusion_list(box: Sandbox) -> tuple[str, list[str]]:
    """The runner's `--floor` exclusion line and the names on it, in order.

    In ORDER. The set is what matters to the guard and the order is what
    matters to a text substitution, and sorting the names before searching for
    them is how the first version of the two probes below failed to find a
    line that was right in front of it.
    """
    line = next(l for l in box.read("bin/ocelli.sh").splitlines()
                if 'case "$name" in' in l and "continue" in l)
    names = re.findall(r"[a-z-]+", line.split(" in ", 1)[1].split(")", 1)[0])
    if not names:
        raise AssertionError(
            "bin/ocelli.sh's --floor arm excludes no gate by name, so there "
            "is no list for these probes to disagree with.")
    return line, names


def _exclude_a_floor_gate_in_the_runner_only(box: Sandbox) -> None:
    """Add a floor gate to `bin/ocelli.sh`'s exclusion list and nowhere else.

    The reviewer added `prose` to the shell list alone: `ci_floor_check.py`
    exited 0, `gate --floor` silently stopped running `prose`, and the net the
    runner's comment claimed caught nothing. The gate here is read from the
    runner's own GATES table rather than named, so the probe stays true when
    the table changes.
    """
    _, names = _runner_exclusion_list(box)
    gate = next(g for g in re.findall(r'^\s*"([a-z-]+)\|no\|',
                                      box.read("bin/ocelli.sh"), re.M)
                if g not in names)
    box.substitute("bin/ocelli.sh", f"in {'|'.join(names)})",
                   f"in {'|'.join([*names, gate])})")


def _a_floor_gate_with_no_arm_command(box: Sandbox) -> str:
    """A floor gate CI names whose arm yields no extractable command.

    `ci_floor_check.py`'s own claim is that such a gate can only be satisfied
    by a step naming it, because `all([])` is true and a vacuous pass would be
    the widest hole in the file. The claim was FALSE for `panic`: an arm ended
    at the next case LABEL rather than at its `;;`, so it swallowed the comment
    block introducing the following arm and the command regex read commands out
    of prose.
    """
    excluded = _not_in_floor(box)
    workflow = box.read(".github/workflows/ci.yml")
    for gate in re.findall(r'^\s*"([a-z-]+)\|no\|', box.read("bin/ocelli.sh"),
                           re.M):
        if gate in excluded or _ci_arm_commands(box, gate):
            continue
        if f"bin/ocelli.sh gate {gate}" in workflow:
            return gate
    raise AssertionError(
        "every floor gate CI names by gate has an extractable arm command, so "
        "there is no gate whose only route to CI is the name, and this probe "
        "cannot build the state it is about.")


def _an_automatic_event(box: Sandbox) -> str:
    """One event the workflow declares that a change triggers.

    Read through the guard's own reader, because the floor's claim is about the
    events `ci.yml` declares and this catalogue may not hold a second copy of
    that list. Two or more are needed: a condition naming the only automatic
    event blocks nothing, so the state this feeds could not be built.
    """
    import ci_floor_check
    events = sorted(ci_floor_check.workflow_events(
        box.read(".github/workflows/ci.yml")) - ci_floor_check.MANUAL_EVENTS)
    if len(events) < 2:
        raise AssertionError(
            f"the workflow declares {len(events)} automatic event(s), so a "
            f"condition naming one of them excludes no other and this probe "
            f"cannot build the state it is about.")
    return events[0]


def _a_no_arm_command_gate_behind_a_condition(box: Sandbox) -> None:
    """Keep a no-arm-command gate's naming step and gate it to one event.

    This is what watches `covers`'s `bool(arm)` clause, and until the S03
    review's sixth pass nothing did. `ci-floor.gate-with-no-arm-command` DELETES
    the naming step, so `steps_running` comes back empty and the refusal arrives
    from the final "nothing in ci.yml runs it" branch without `covers` ever
    being consulted: dropping `bool(arm) and` left that probe green.

    Here the step stays, so `steps_running` is not empty and the per-event
    question is the one that decides. On the event the condition excludes the
    gate is not named, its arm yields no extractable command, and `bool(arm)`
    is the only thing between that and `all([])` being true. MEASURED: with the
    clause the check refuses at "is behind a condition that does not run it on",
    and with `bool(arm) and` dropped that sentence is gone.

    `ci-floor.event-gated` happens to reach the same clause today, because
    `_floor_gate_with_own_step` returns the first gate `ci.yml` names and that
    gate's arm is empty. That is an accident of ordering rather than a
    selection, and a probe whose discrimination depends on one is a probe that
    stops discriminating the day a step moves. This one selects for the
    property by name.
    """
    _put_gate_step_behind(box, _a_floor_gate_with_no_arm_command(box),
                          f"github.event_name == '{_an_automatic_event(box)}'")


def _a_gate_with_an_unextractable_arm_command(box: Sandbox) -> str:
    """A floor gate CI names whose arm runs something the extractor cannot see.

    And that also has commands the extractor CAN see, because the bypass this
    feeds is expanding a gate-name step into those, which is an edit that reads
    as making CI more explicit. `bench` is the one today: two `python3`
    commands the extractor reads and one `node --test` line carrying five
    suites that it does not.
    """
    import ci_floor_check
    runner = box.read("bin/ocelli.sh")
    unseen = ci_floor_check.unseen_commands(runner)
    visible = ci_floor_check.gate_commands(runner)
    bodies = ci_floor_check.arm_bodies(runner)
    excluded = _not_in_floor(box)
    workflow = box.read(".github/workflows/ci.yml")
    for gate in re.findall(r'^\s*"([a-z-]+)\|no\|', runner, re.M):
        if gate in excluded or gate not in unseen or not visible.get(gate):
            continue
        # The bypass is built by substituting a visible command out of the
        # runner text, so one has to appear verbatim. A visible command
        # wrapped over continuation lines is extracted joined and would
        # substitute nothing: F-239's vendor-tests arm joined this class
        # with every command wrapped, and picking it turned this builder
        # into a StopIteration the probe reported as its own error.
        if not any(command in runner for command in visible[gate]):
            continue
        # The substitution needs a surviving visible command next to the one
        # it removes, and the expansion needs the first unseen command to sit
        # on its own physical line after a line ending in `&&` so the edit
        # stays inside one arm without touching a wrapped first statement.
        if len(visible[gate]) < 2:
            continue
        body = bodies.get(gate, "")
        head = unseen[gate][0].split()[0]
        lines = body.split("\n")
        index = next((i for i, line in enumerate(lines) if line.lstrip().startswith(head + " ")), None)
        if index is None or index == 0 or not lines[index - 1].rstrip().endswith("&&"):
            continue
        if f"bin/ocelli.sh gate {gate}" in workflow:
            return gate
    raise AssertionError(
        "no floor gate CI names by gate has a verbatim extractable arm "
        "command and one the extractor cannot see, so the state this probe "
        "is about cannot be built.")


def _expand_a_gate_step_into_its_visible_commands(box: Sandbox) -> None:
    """Replace a gate-name step with the arm commands the extractor can read.

    The measured bypass, in full. `COMMAND_PREFIXES` recognises `python3 `,
    `npm run `, `cargo ` and `ci/`, so the `node --test` line in the `bench`
    arm is invisible. Replacing `- run: bin/ocelli.sh gate bench` with its two
    `python3` commands left `ci_floor_check.py` at exit 0 printing "every
    command in each gate's arm", and five node test files left CI in a two-line
    edit that reads as expanding the step. The docstring's declaration that
    nothing was lost, because these gates "are each invoked by NAME in ci.yml",
    was enforced by nothing.
    F-X010 gives every visible multi-command arm its own stronger reason to
    require a name. One visible command is replaced with the shell builtin
    `true` first, leaving exactly one visible command plus the invisible work,
    so this probe still discriminates the extractor-vocabulary rule rather
    than passing for F-X010's new reason.
    """
    gate = _a_gate_with_an_unextractable_arm_command(box)
    runner = box.read("bin/ocelli.sh")
    commands = _ci_arm_commands(box, gate)
    removable = next(command for command in commands if command in runner)
    box.substitute("bin/ocelli.sh", removable, "true")
    _expand_the_step_for(box, gate)


def _expand_the_step_for(box: Sandbox, gate: str) -> None:
    """Replace ONE named gate's CI step with its extractable arm commands.

    Taken as an argument rather than resolved here, because a caller that has
    already mutated the runner must expand the step for the gate it mutated.
    Resolving twice picked a DIFFERENT gate the second time and the probe then
    refused for that gate instead, which reads as a pass and discriminates
    nothing. Measured while building `ci-floor.work-inside-an-if`.
    """
    commands = _ci_arm_commands(box, gate)
    workflow = box.read(".github/workflows/ci.yml")
    line = next(l for l in workflow.splitlines()
                if f"bin/ocelli.sh gate {gate}" in l)
    indent = " " * (len(line) - len(line.lstrip()))
    box.substitute(".github/workflows/ci.yml", line,
                   "\n".join(f"{indent}- run: {command}"
                             for command in commands))


def _a_command_a_runner_comment_names(box: Sandbox) -> str:
    """A command string that appears inside a `run_gate` COMMENT.

    This is the class of string the old arm parser leaked into the arm before
    it. `npm run test` reached `arms['panic']` from the `bench` comment
    block's sentence about `npm run test:browser`, and that command appears
    nowhere in the `panic` arm. Adding a step that runs it is a legitimate
    change to `ci.yml` and it must not satisfy an unrelated gate.
    """
    runner = box.read("bin/ocelli.sh")
    body = runner[runner.index("run_gate() {"):runner.index("skip() {")]
    for line in body.splitlines():
        if "#" not in line:
            continue
        found = re.findall(r"(?:python3 |npm run |cargo |ci/)[\w./ -]+",
                           line.split("#", 1)[1])
        if found:
            return re.sub(r"\s+", " ", found[0]).strip()
    raise AssertionError(
        "no comment inside run_gate names a command, so the string the old "
        "parser leaked cannot be reconstructed and this probe would build a "
        "state that is not the one it is about.")


def _swap_a_named_gate_step_for_an_unrelated_command(box: Sandbox) -> None:
    """Delete the step naming a no-command gate and add a legitimate one.

    The measured bypass, in full. Deleting the `bin/ocelli.sh gate panic` step
    alone already refused. Adding a real `- run: npm run test` step beside it
    returned the check to exit 0 with "all 25 floor gate(s) are invoked by CI",
    because the arm parser had read that very string out of the comment block
    beneath the arm. `panic` is HLD section 23's wasm panic-hook proof, the one
    property no native test can observe.
    """
    gate = _a_floor_gate_with_no_arm_command(box)
    command = _a_command_a_runner_comment_names(box)
    workflow = box.read(".github/workflows/ci.yml")
    line = next(l for l in workflow.splitlines()
                if f"bin/ocelli.sh gate {gate}" in l)
    indent = " " * (len(line) - len(line.lstrip()))
    box.substitute(".github/workflows/ci.yml", line,
                   f"{indent}- run: {command}")


def _a_gate_whose_arm_names_a_test_suite(box: Sandbox) -> tuple[str, str]:
    """A floor gate CI names by gate, and one `python3 -m unittest discover`
    command.

    `-p <suite>` is what a `unittest discover` command narrows itself with, and
    it sat after a `\\` continuation, which the extraction class stopped at. So
    the recorded arm command was the discovery root alone and `runs_command`
    matched any unittest step at all. A bare ` -p ` match is not enough since
    F-271: Cargo's package option shares the spelling, and the named `test`
    gate's arm carries `cargo clippy -p ocelli-pixel ...`, which a bare match
    selects and whose narrowed form is not a unittest discovery. Nor is a
    bare `-m unittest discover` substring enough: those words inside an
    argument, a Cargo `--skip` pattern for one, are not an invocation. The
    command must start with the configured `python3` invocation whose argv
    heads `-m unittest discover`, and carry its `-p` pattern.
    """
    excluded = _not_in_floor(box)
    workflow = box.read(".github/workflows/ci.yml")
    for gate in re.findall(r'^\s*"([a-z-]+)\|no\|', box.read("bin/ocelli.sh"),
                           re.M):
        if gate in excluded:
            continue
        if f"bin/ocelli.sh gate {gate}" not in workflow:
            continue
        for command in _ci_arm_commands(box, gate):
            if (re.match(r"^python3(?: -B)? -m unittest discover\b", command)
                    and " -p " in command):
                return gate, command
    raise AssertionError(
        "no floor gate CI names by gate has a `python3 -m unittest "
        "discover` arm command carrying `-p`, so there is no narrowed "
        "discovery for this probe to widen.")


def _replace_a_gate_step_with_a_narrowed_arm(box: Sandbox) -> None:
    """Run a gate's arm command by command, with a suite that finds nothing.

    Every command of the arm is present and one of them discovers zero tests.
    Under the parser that dropped everything after a `\\` continuation the
    recorded command was `python3 -B -m unittest discover -s scripts/tests`,
    `runs_command` searches rather than matches, and this exited 0.
    """
    gate, narrowed = _a_gate_whose_arm_names_a_test_suite(box)
    _leave_one_visible_arm_command(box, gate, narrowed)
    commands = _ci_arm_commands(box, gate)
    suite = narrowed.split(" -p ", 1)[1].strip()
    workflow = box.read(".github/workflows/ci.yml")
    line = next(l for l in workflow.splitlines()
                if f"bin/ocelli.sh gate {gate}" in l)
    indent = " " * (len(line) - len(line.lstrip()))
    steps = "\n".join(
        f"{indent}- run: "
        f"{command.replace(suite, 'test_nothing_at_all.py')}"
        for command in commands)
    box.substitute(".github/workflows/ci.yml", line, steps)


def _reformat_the_runner_exclusion_list(box: Sandbox) -> None:
    """Rewrite the `--floor` exclusion as one case arm per name.

    A cosmetic reformat that changes nothing about which gates the floor runs,
    and that the exclusion parser cannot read. It is refused, which is right,
    and until the fifth pass it arrived as a bare `RuntimeError` traceback with
    no `FAIL:` header, so the refusal could not be acted on by the person who
    made the edit.
    """
    line, names = _runner_exclusion_list(box)
    indent = " " * (len(line) - len(line.lstrip()))
    box.substitute(
        "bin/ocelli.sh", line.strip(),
        'case "$name" in\n'
        + "".join(f"{indent}  {name}) continue ;;\n" for name in names)
        + f"{indent}esac")


def _hide_the_run_gate_region(box: Sandbox) -> None:
    """Rename `run_gate`, so the arm parser cannot find the region at all."""
    box.substitute("bin/ocelli.sh", "run_gate() {", "run_one_gate() {")


def _empty_the_run_gate_region(box: Sandbox) -> None:
    """Leave the region markers and put no case arm between them.

    The other half of the same refusal. A region this parser can find and read
    no arm out of would give every gate an empty arm, `covers` would fall back
    to the gate-name route for all of them, and the per-command rule would hold
    over nothing.
    """
    box.substitute("bin/ocelli.sh", "run_gate() {",
                   "run_gate() {\nskip() {\n")


def _nested_case_in_a_gate_arm(box: Sandbox) -> None:
    """Add a nested `case` after a gate arm's command, inside the same arm.

    `ARM` ends an arm at its `;;` and a nested `case` ends its own branches the
    same way, so the arm parser stops at the FIRST inner `;;` and keeps only
    what came before it. Here that is a real command CI runs, so every command
    the parser can see is accounted for and the rest of the arm is dropped
    without a word. The shape is legal shell and does nothing, which is the
    point: the loss is in the parser and not in the runner.

    The gate is chosen for the property rather than named: a single-line arm
    whose extractable command `ci.yml` runs, so that WITHOUT the refusal this
    exits 0 rather than refusing for an unrelated reason.
    """
    runner = box.read("bin/ocelli.sh")
    workflow = box.read(".github/workflows/ci.yml")
    body = runner[runner.index("run_gate() {"):runner.index("skip() {")]
    for line in body.splitlines():
        match = re.match(r"^([ \t]*)([a-z-]+)\)(.*);;\s*$", line)
        if match is None or "case" in match.group(3):
            continue
        commands = _ci_arm_commands(box, match.group(2))
        if not commands or not all(c in workflow for c in commands):
            continue
        box.substitute(
            "bin/ocelli.sh", line,
            f"{match.group(1)}{match.group(2)}){match.group(3).rstrip()}\n"
            f"{match.group(1)}             case \"$OSTYPE\" in *) : ;; esac ;;")
        return
    raise AssertionError(
        "no gate has a single-line arm whose every extractable command "
        "appears in ci.yml, so this probe cannot build an arm whose tail is "
        "dropped silently and would refuse for an unrelated reason.")


def _work_inside_an_if_in_a_gate_arm(box: Sandbox) -> None:
    """Wrap an arm's unextractable command in an `if`, and expand its step.

    The measured bypass, in full. `unseen_commands` splits statements on
    `[\\n;{}()]|&&|\\|\\||\\|`, so `if node --test ...; then true; fi` is ONE
    statement whose head is `if`, and `if` was a head the scan treated as not
    being the work. Dropping the head dropped the command with it. MEASURED in
    the S03 review's seventh pass: with the `bench` arm's `node --test` line
    wrapped that way and the `bin/ocelli.sh gate bench` step replaced by its two
    `python3` commands, `unseen_commands` reported `bench: None` and the check
    exited 0, which is five node suites out of CI. That is byte for byte the
    outcome the sixth pass measured and turned into a rule, reached through the
    statement scanner instead of through the extractor.

    Both halves are needed. The wrap alone changes no verdict, because the gate
    is still named in `ci.yml`, and expanding the step alone is what the sixth
    pass's probe already covers.
    """
    import ci_floor_check
    gate = _a_gate_with_an_unextractable_arm_command(box)
    _leave_one_visible_arm_command(box, gate)
    runner = box.read("bin/ocelli.sh")
    region = runner[runner.index("run_gate() {"):runner.index("skip() {")]
    arm = re.search(rf"^[ \t]*{re.escape(gate)}\).*?;;", region, re.M | re.S)
    if arm is None:
        raise AssertionError(
            f"the `{gate}` arm is not readable as a case label through to its "
            f"`;;`, so this probe cannot wrap its work without rewriting the "
            f"arm and would be building a different state.")
    head = ci_floor_check.unseen_commands(runner)[gate][0].split(" ", 1)[0]
    at = re.search(rf"(?<![\w./-]){re.escape(head)}[ \t]", arm.group(0))
    if at is None:
        raise AssertionError(
            f"the `{gate}` arm's unextractable command does not begin with a "
            f"word this probe can find in the arm text, so the wrap would land "
            f"somewhere other than in front of the command.")
    text = arm.group(0)
    box.substitute(
        "bin/ocelli.sh", text,
        f"{text[:at.start()]}if {text[at.start():-2]}; then true; fi ;;")
    # THIS gate's step, not whichever gate a second resolution would pick. The
    # wrap has just made this arm's unextractable command invisible to a broken
    # `unseen_commands`, so re-resolving would find a different gate and the
    # probe would refuse for that one, which reads as a pass and discriminates
    # nothing. Measured while building this probe.
    _expand_the_step_for(box, gate)


def _a_single_line_arm_ci_runs(box: Sandbox) -> tuple[str, str, str, str,
                                                      list[str]]:
    """A one-line gate arm whose every extractable command `ci.yml` runs.

    Returns the whole line, its indent, the gate name, the arm body up to the
    `;;` and the arm's extractable commands. Chosen for the property rather
    than named, exactly as `_nested_case_in_a_gate_arm` chooses one: WITHOUT
    the refusal under probe the check has to exit 0, or the probe would be
    watching an unrelated failure and would read as a pass.
    """
    runner = box.read("bin/ocelli.sh")
    workflow = box.read(".github/workflows/ci.yml")
    body = runner[runner.index("run_gate() {"):runner.index("skip() {")]
    for line in body.splitlines():
        match = re.match(r"^([ \t]*)([a-z-]+)\)(.*);;\s*$", line)
        if match is None or "case" in match.group(3):
            continue
        commands = _ci_arm_commands(box, match.group(2))
        if not commands or not all(c in workflow for c in commands):
            continue
        return (line, match.group(1), match.group(2),
                match.group(3).rstrip(), commands)
    raise AssertionError(
        "this repository has no one-line gate arm whose extractable commands "
        "all appear in ci.yml, so the eighth pass's arm-parser probes have "
        "nothing to extend and would each refuse for a reason that is not the "
        "one they are about.")


def _nested_case_after_a_bang(box: Sandbox) -> None:
    """A nested `case` introduced by `!`, which is not a word character.

    The seventh pass added the keyword alternative
    `\\b(?:then|do|else|elif|!)[ \\t]` to `NESTED_CASE`, and `\\b` needs a WORD
    character immediately before the token it precedes. `!` is not one, so
    `&& ! case ...` matched nothing while `ARM` went on truncating the arm at
    the inner `;;`. MEASURED in the S03 review's eighth pass on a synthetic
    `prose` arm reading `python3 scripts/prose_check.py && ! case "$OSTYPE" in
    *) : ;; esac && python3 scripts/prose_check.py --extra`: `arms['prose']`
    held one command, `unseen['prose']` was `None`, no refusal fired and the
    real trailing command was dropped at exit 0. That is the same fail-open
    the seventh pass closed for `then` and `do`, one alternation branch along.

    The command appended after the inner case is a real one from the same arm
    with an argument added, so what the truncation drops is work CI does not
    run.
    """
    line, indent, gate, tail, commands = _a_single_line_arm_ci_runs(box)
    pad = indent + " " * (len(gate) + 1)
    box.substitute(
        "bin/ocelli.sh", line,
        f"{indent}{gate}){tail} &&\n"
        f"{pad}! case \"$OSTYPE\" in *) : ;; esac &&\n"
        f"{pad}{commands[0]} --probe-extra ;;")


def _arm_terminator_inside_a_quote(box: Sandbox) -> None:
    """A `;;` inside a QUOTED STRING, which is not the end of an arm.

    The eighth pass closed the comment route by stripping comments before the
    arm was delimited, and a string cannot be stripped. MEASURED in the S03
    review's ninth pass on the one-line `fmt` arm rewritten as `fmt) cargo fmt
    --all --check && echo "a ;; b" && python3 scripts/prose_check.py --extra
    ;;`, which `sh -n` accepts: `scripts/ci_floor_check.py` exited 0 with
    `arms['fmt']` holding one command, `unseen['fmt']` `None`, no refusal and
    the real trailing command dropped. The arm's end is found by a scan that
    steps over quoted spans now, and the statement split and the comment strip
    use that same scan, because three regexes over shell that must agree about
    quoting are three chances to disagree.
    """
    line, indent, gate, tail, commands = _a_single_line_arm_ci_runs(box)
    pad = indent + " " * (len(gate) + 1)
    box.substitute(
        "bin/ocelli.sh", line,
        f"{indent}{gate}){tail} &&\n"
        f"{pad}echo \"a ;; b\" &&\n"
        f"{pad}{commands[0]} --probe-extra ;;")


def _a_quoted_string_in_an_arm(box: Sandbox) -> None:
    """The same quoted string with nothing dropped, which must be accepted.

    The direction the quote scanner could get wrong, and the first attempt at
    this fix DID get it wrong. `STATEMENT_BREAK` split inside the string as
    well, so `echo "a ;; b"` became `echo "a` and ` b"` and the check refused,
    naming `b"` as a command CI does not run. A quoted string in a gate arm is
    ordinary shell and weakens nothing, so the split respects quotes too.
    """
    line, indent, gate, tail, _ = _a_single_line_arm_ci_runs(box)
    box.substitute("bin/ocelli.sh", line,
                   f"{indent}{gate}){tail} && echo \"a ;; b\" ;;")


def _nested_case_after_while(box: Sandbox) -> None:
    """A nested `case` introduced by `while`, which the alternation did not hold.

    `NESTED_CASE` listed `then|do|else|elif` plus `!` while `SHELL_INTRODUCERS`
    twenty lines below held ten names including `while`, `until` and `if`. The
    same file knew `while` introduces a command in one function and not in the
    other, and the smaller list was the fail-open. MEASURED in the S03 review's
    ninth pass on the one-line `fmt` arm, with `sh -n` accepting the file:
    `arms['fmt']` held one command, `unseen['fmt']` was `None`, no refusal
    fired and the real trailing command was dropped at exit 0. The alternation
    is DERIVED from `SHELL_INTRODUCERS` now, so the two cannot drift again.
    """
    line, indent, gate, tail, commands = _a_single_line_arm_ci_runs(box)
    pad = indent + " " * (len(gate) + 1)
    box.substitute(
        "bin/ocelli.sh", line,
        f"{indent}{gate}){tail} &&\n"
        f"{pad}while case \"$OSTYPE\" in *) false ;; esac; do : ; done &&\n"
        f"{pad}{commands[0]} --probe-extra ;;")


def _nested_case_after_if(box: Sandbox) -> None:
    """A nested `case` introduced by `if`, the other keyword the lists differed on.

    The seventh pass's probe used `if true; then case ...`, so the inner case
    followed `then` and `then` was in the alternation. `if case ... esac; then`
    puts it after `if`, which was not, and MEASURED in the S03 review's ninth
    pass on the one-line `fmt` arm it left the check at exit 0 with one
    extracted command, `unseen` `None` and the real trailing command dropped,
    with `sh -n` accepting the file. The message is worded apart from
    `_nested_case_after_while`'s deliberately: two refusals in one file whose
    words normalise alike are ONE site to the census, and these two probes
    would then read as covering one refusal between them.
    """
    line, indent, gate, tail, commands = _a_single_line_arm_ci_runs(box)
    pad = indent + " " * (len(gate) + 1)
    box.substitute(
        "bin/ocelli.sh", line,
        f"{indent}{gate}){tail} &&\n"
        f"{pad}if case \"$OSTYPE\" in *) true ;; esac; then : ; fi &&\n"
        f"{pad}{commands[0]} --probe-extra ;;")


def _nested_case_in_a_backtick(box: Sandbox) -> None:
    """A nested `case` inside a BACKTICK command substitution.

    The fourth fully fail-open terminator shape, and the one the ninth pass's
    three fixes all missed. `NESTED_CASE` matched `case` after `^`, after one
    of `[\\n;{}()&|]` or after a `SHELL_INTRODUCERS` word, and a backtick is
    none of the three, while `_quote_spans` knew `"` and `'` and not `` ` ``.
    `$(case ...)` was caught only because `(` happens to sit in that character
    class. MEASURED in the S03 review's tenth pass on the one-line `fmt` arm
    rewritten as `fmt) cargo fmt --all --check && test -n `case x in *) echo y
    ;; esac` && python3 scripts/prose_check.py --extra ;;`, which `bash -n`
    accepts: `scripts/ci_floor_check.py` exited 0, `arm_bodies['fmt']` came out
    as `cargo fmt --all --check && test -n `case x in *) echo y`, `unseen`
    was `None` and bash really runs the dropped command.

    **It is worse than the comment shape the eighth pass closed**, and that is
    why it needed both halves of the fix rather than one. The residue the
    truncation leaves is `test -n `case x in *) echo y`, whose heads are `test`
    and `echo`, and both are in `SHELL_NOISE`, so the unseen-command rule that
    catches the other shapes fires on nothing at all here.

    The command appended after the substitution is a real one from the same
    arm with an argument added, so what the truncation drops is work CI does
    not run.
    """
    line, indent, gate, tail, commands = _a_single_line_arm_ci_runs(box)
    pad = indent + " " * (len(gate) + 1)
    box.substitute(
        "bin/ocelli.sh", line,
        f"{indent}{gate}){tail} &&\n"
        f"{pad}test -n `case x in *) echo y ;; esac` &&\n"
        f"{pad}{commands[0]} --probe-extra ;;")


def _a_backtick_in_an_arm(box: Sandbox) -> None:
    """A backtick command substitution with nothing dropped, which must pass.

    The direction the backtick fix could get wrong. A command substitution in a
    gate arm is ordinary shell and weakens nothing, so treating `` ` `` as a
    span must not turn the construct itself into a refusal, and the obvious
    over-tight repair, refusing any backtick in an arm, would pass the probe
    above and refuse a legitimate runner. The substitution's head is `printf`,
    which is in `SHELL_NOISE`, so the statement scan has nothing to demand of
    CI and the only thing under test is the delimiter.
    """
    line, indent, gate, tail, _ = _a_single_line_arm_ci_runs(box)
    box.substitute("bin/ocelli.sh", line,
                   f"{indent}{gate}){tail} && test -n `printf x` ;;")


def _comment_after_a_substitution_in_an_arm(box: Sandbox) -> None:
    """A `#` straight after the `)` that closes a `$( ... )`, which is text.

    **A REGRESSION the S03 review's tenth pass introduced while closing a
    fail-open, and the eleventh pass measured it.** That pass made `)` a word
    start for the comment strip, which is right, POSIX and bash begin a
    comment at a `#` that begins a word and a word begins after an unquoted
    operator. The scanner could not tell an operator `)` from the `)` closing a
    command substitution, because it knew backticks and did not know `$(`.

    MEASURED. `bash -c 'echo A$(printf x)#no && echo RAN_SECOND'` prints both
    lines, so bash reads `#no` as part of the word rather than as a comment.
    With this shape planted in the one-line arm below, `bash -n` green,
    `scripts/ci_floor_check.py` exited 0 with the `--probe-extra` command
    dropped, and the SAME input at `e2b11d8`, the commit before `)` joined
    `WORD_BREAK`, exited 1 naming that command. So this route was not a
    survival, it was opened by the previous repair.

    The dropped command is on the FIRST line and the arm's `;;` on the second,
    deliberately: a comment that swallows the `;;` as well leaves the arm with
    no terminator, which the parser refuses for a different reason and which
    would read as a pass while discriminating nothing.
    """
    line, indent, gate, tail, commands = _a_single_line_arm_ci_runs(box)
    pad = indent + " " * (len(gate) + 1)
    box.substitute(
        "bin/ocelli.sh", line,
        f"{indent}{gate}) echo $(printf x)#no && {commands[0]} --probe-extra "
        f"&&\n{pad}{tail.strip()} ;;")


def _a_substitution_in_an_arm(box: Sandbox) -> None:
    """A `$( ... )` with nothing dropped, which must be accepted.

    The direction the fix could get wrong, and it is the same direction the
    backtick fix could get wrong one delimiter along. A command substitution in
    a gate arm is ordinary shell and weakens nothing, and the over-tight
    repair, taking `)` back out of `WORD_BREAK` or refusing any `$(`,
    would pass the probe above and either refuse a legitimate runner or reopen
    the tenth pass's `;#` route, which a `case` pattern's `)` needs closed. The
    substitution's head is `printf`, which is in `SHELL_NOISE`, so the
    statement scan has nothing to demand of CI and the only thing under test is
    the delimiter.
    """
    line, indent, gate, tail, _ = _a_single_line_arm_ci_runs(box)
    box.substitute("bin/ocelli.sh", line,
                   f"{indent}{gate}) test -n $(printf x) &&{tail} ;;")


def _an_arm_with_a_heredoc(box: Sandbox, redirection: str,
                           body: str = "true ;;") -> None:
    """A here-document in the arm, and a real command CI does not run.

    One builder for the delimiter spellings, because they differ in the
    redirection and in nothing else, and a copy per spelling is how the arm
    parser acquired four almost identical probes in earlier passes.

    The body and its terminator sit at column 0. `<<-` is not used, so a
    leading tab would be part of the line and the terminator would not match,
    which is a property of the runner's own indentation rather than of this
    probe.
    """
    line, indent, gate, tail, commands = _a_single_line_arm_ci_runs(box)
    pad = indent + " " * (len(gate) + 1)
    box.substitute(
        "bin/ocelli.sh", line,
        f"{indent}{gate}){tail} &&\n"
        f"{pad}: {redirection}\n"
        f"{body}\n"
        f"{pad}{commands[0]} --probe-extra ;;")


def _a_backslash_quoted_heredoc_delimiter(box: Sandbox) -> None:
    """`<<\\EOF`, the third quoting mechanism beside `'` and `"`.

    `HEREDOC` modelled bash's delimiter as
    `<<(-?)(?!<)[ \\t]*(['\\"]?)([A-Za-z_]\\w*)\\2`, which knows two of the
    three quoting mechanisms. When the redirection is not recognised the body
    is scanned as CODE, so a `;;` in it ends the arm and everything after it
    leaves in silence.

    MEASURED in the S03 review's twelfth pass, planted in the one-line arm
    below with `bash -n` accepting the runner:
    `scripts/ci_floor_check.py` exited 0 with the trailing command dropped, and
    the same shape run under bash prints both markers, so the dropped command
    really runs. The delimiter is read as a shell WORD by the scanner itself
    now, which is the one word production this file has.
    """
    _an_arm_with_a_heredoc(box, "<<\\EOF", "true ;;\nEOF")


def _a_quoted_heredoc_delimiter_with_a_hyphen(box: Sandbox) -> None:
    """`<<'EOF-1'`, where the character class stops before the closing quote.

    The second of the twelfth pass's two measured fail-opens, and it is the one
    that shows the class was the wrong SHAPE rather than the wrong class:
    `\\w*` matched `EOF`, the back-reference to the opening `'` then failed to
    match `-`, and the whole redirection went unrecognised. Same measurement,
    exit 0 with the command dropped and bash really running it.

    Its near miss, the unquoted `<<EOF-1`, is not a second probe here: it is a
    legitimate here-document that terminates, and
    `scripts/tests/test_guard_readers.py` asserts it reads correctly rather
    than refusing for a reason that names the wrong line.
    """
    _an_arm_with_a_heredoc(box, "<<'EOF-1'", "true ;;\nEOF-1")


def _a_heredoc_body_that_never_closes(box: Sandbox) -> None:
    """A here-document whose body never meets its delimiter.

    Fail-closed before and after, and the REFUSAL is what changed.
    `_heredoc_end`'s docstring said this state "reports the whole remainder so
    the caller's unclosed-span refusal is what fires", and `shell_pieces`
    cleared `pending` before its own `if pending:` test, so `unclosed` came
    back empty and the arm was refused for reaching the end of the region with
    no `;;` terminator, about an arm whose `;;` is right there. bash refuses
    this runner too, warning that the here-document is delimited by end of
    file, so the direction was never in doubt. What the guard SAID was.
    """
    _an_arm_with_a_heredoc(box, "<<EOF", "true ;;")


def _a_heredoc_in_an_arm(box: Sandbox) -> None:
    """A here-document with nothing dropped, which must be accepted.

    The direction the delimiter fix could get wrong, and the previous scanner
    DID get it wrong. MEASURED before the fix with exactly this shape: the
    check exited 1 reporting that the arm "runs 'a note', 'EOF-1'", so two
    lines of English were demanded of CI as commands. A here-document body is
    DATA, it is its own piece kind in the scanner now, and `_split_statements`
    drops it. The redirection's head is `:`, which is in `SHELL_NOISE`, so the
    statement scan has nothing to demand of CI and the only thing under test is
    the body.
    """
    line, indent, gate, tail, _ = _a_single_line_arm_ci_runs(box)
    pad = indent + " " * (len(gate) + 1)
    box.substitute(
        "bin/ocelli.sh", line,
        f"{indent}{gate}){tail} &&\n"
        f"{pad}: <<'EOF-1'\n"
        f"a note the arm carries about why it runs\n"
        f"EOF-1\n"
        f"{pad};;")


def _a_continuation_at_the_end_of_an_arm_comment(box: Sandbox) -> None:
    """A backslash ending a COMMENT line, which continues nothing in bash.

    `arm_bodies` ran `CONTINUATION.sub(" ", region)` BEFORE the tokenizer,
    which is the one thing the tokenizer's own header says no pass may do: a
    regex pre-pass over shell cannot tell a comment from anything else, and a
    comment ends at its newline whatever precedes that newline.

    MEASURED. `echo A # c \\` then `echo B` prints both lines under bash, so
    the comment continues nothing. With this shape planted in the one-line arm
    below, the pre-pass joined the next line INTO the comment, the planted
    command vanished entirely, `arms` came back holding the NEXT gate's
    command, and the check refused while naming two gates neither of which was
    the one edited. Fail-closed by luck and pointing at the wrong file.
    """
    line, indent, gate, tail, commands = _a_single_line_arm_ci_runs(box)
    pad = indent + " " * (len(gate) + 1)
    box.substitute(
        "bin/ocelli.sh", line,
        f"{indent}{gate}){tail} &&\n"
        f"{pad}# the reason the flag below is here \\\n"
        f"{pad}{commands[0]} --probe-extra ;;")


def _a_continuation_inside_an_arm_command(box: Sandbox) -> None:
    """One arm command split across a continuation, which must be accepted.

    The direction the fix could get wrong, and it is why the continuation is a
    PIECE the scanner emits rather than a deletion. `gate_commands` extracts
    with a class that stops at a backslash, so a command left unjoined loses
    everything after it and the arm command CI runs verbatim then reads as
    absent. Four arms in the runner are already written this way.
    """
    line, indent, gate, tail, commands = _a_single_line_arm_ci_runs(box)
    head, _, rest = commands[0].partition(" ")
    if not rest or commands[0] not in line:
        raise AssertionError(
            f"the `{gate}` arm's command `{commands[0]}` is one word, or it "
            f"does not appear verbatim in its own line, so there is nowhere "
            f"in it to put a continuation and this probe would mutate "
            f"nothing while reading as a pass.")
    box.substitute("bin/ocelli.sh", line,
                   line.replace(commands[0],
                                f"{head} \\\n{indent}  {rest}", 1))


def _a_gate_named_outside_the_name_class(box: Sandbox) -> None:
    """A gate name carrying a DOT, which is outside `GATE_NAME`.

    **The refusal this plants was watched by nothing until the S03 review's
    twelfth pass.** `ci-floor.gate-name-with-a-digit` plants `prose2`, which
    is INSIDE `[A-Za-z0-9_-]+`, and expects the floor-coverage refusal, and the
    unit test carrying the refusal's name asserted `gate_row_problems` was
    EMPTY. MEASURED with the `if not GATE_NAME.match(name)` branch disabled:
    the census, all 54 `ci-floor` probes and both unit suites stayed at their
    unmutated status.

    A dot rather than any other character, because the refusal's own sentence
    is that a gate name reaches `re.escape`-free patterns in
    `scripts/ci_floor_check.py`, in `scripts/guards/census.py` and in this
    file's probe builders, and a dot in a name is a regex wildcard in every one
    of them.
    """
    _a_gates_entry_the_reader_cannot_use(
        box, '"pro.se|no|a dotted name nothing declares"')


def _a_gate_name_with_a_digit_is_permitted(box: Sandbox) -> None:
    """A digit in a gate name, with a real arm CI runs, which must be accepted.

    The direction the widened class could get wrong, and it is the sentence
    `_a_gate_named_outside_the_python_class` wrote down and did not probe:
    "an arm identical to the gate's left `scripts/ci_floor_check.py`
    legitimately at exit 0, because every command in the arm really was run by
    CI." The over-tight repair, narrowing `GATE_NAME` back towards `[a-z-]+`,
    passes every refusal probe beside this one and refuses a runner bash reads
    without complaint.
    """
    line, indent, gate, tail, _ = _a_single_line_arm_ci_runs(box)
    _a_gates_entry_the_reader_cannot_use(
        box, f'"{gate}2|no|a second {gate} pass CI already runs"')
    box.substitute("bin/ocelli.sh", line,
                   f"{line}\n{indent}{gate}2){tail} ;;")


def _a_gates_entry_the_reader_cannot_use(box: Sandbox, entry: str) -> None:
    """Put `entry` into `bin/ocelli.sh`'s GATES array, above the first row.

    The array is found by its own opening line rather than by naming a gate, so
    these probes do not go stale when the first gate changes.
    """
    runner = box.read("bin/ocelli.sh")
    match = re.search(r"^GATES=\(\n([ \t]*)", runner, re.M)
    if match is None:
        raise AssertionError(
            "bin/ocelli.sh carries no `GATES=(` array opening a line, so "
            "there is no array for this probe to add an entry to.")
    box.substitute("bin/ocelli.sh", match.group(0),
                   f"{match.group(0)}{entry}\n{match.group(1)}")


def _a_gate_named_outside_the_python_class(box: Sandbox) -> None:
    """A gate whose name carries a DIGIT, which bash reads and Python did not.

    `bin/ocelli.sh` reads an entry with `IFS='|' read -r name gpu desc`, which
    imposes no character class on the name. `scripts/ci_floor_check.py` and
    `scripts/guards/census.py` both matched `[a-z-]+`, in two copies of one
    regex.

    MEASURED at HEAD with a `prose2` gate carrying a real arm: bash reported 29
    gates and Python 28, `scripts/ci_floor_check.py` exited 0, the census
    exited 0, `gates_declared` did not move because the Python side never
    counted the entry, and `gate --floor` selected the gate while no CI step
    ran it and no catalogue entry claimed it. An entry the reader cannot parse
    became an OMISSION rather than a refusal, which is the one outcome a guard
    may not have.

    The arm is a real command CI does not run, so the gate is genuinely
    unrun rather than accidentally covered by another gate's step. Measured
    while building this probe: an arm identical to the `prose` gate's left
    `scripts/ci_floor_check.py` legitimately at exit 0, because every command
    in the arm really was run by CI.
    """
    line, indent, gate, tail, commands = _a_single_line_arm_ci_runs(box)
    _a_gates_entry_the_reader_cannot_use(
        box, f'"{gate}2|no|a second {gate} pass nothing declares"')
    box.substitute("bin/ocelli.sh", line,
                   f"{line}\n{indent}{gate}2) {commands[0]} --probe-extra ;;")


def _a_comment_inside_the_gates_array(box: Sandbox) -> None:
    """A comment and a blank line inside the GATES array, which change nothing.

    The direction the entry reader could get wrong. bash ignores both, so a
    reader that demanded one quoted entry per line would refuse a legitimate
    runner, which is the runbook's own sentence about a guard that fails on
    everything. The scanner drops a comment and treats a blank line as
    whitespace between words, by the same rule it uses inside a gate arm.
    """
    _a_gates_entry_the_reader_cannot_use(
        box, "# The gates, grouped. This comment is not an entry.\n")


def _an_unbalanced_quote_in_an_arm(box: Sandbox) -> None:
    """A quote that is opened in the LAST arm and never closed.

    The fail-closed half of the quote scan. `_arm_end` refuses rather than
    guessing which `;;` was meant, and the position matters: a quote opened in
    an EARLIER arm is closed by the next quote anywhere in the region and read
    as one very long arm, which the per-command rule then refuses for a
    different reason. MEASURED both ways in the S03 review's ninth pass, and
    the guard's declared limit records it. The last arm is chosen by property
    rather than named, so the probe does not go stale when an arm is added.
    """
    runner = box.read("bin/ocelli.sh")
    region = runner[runner.index("run_gate() {"):runner.index("skip() {")]
    arms = re.findall(r"^[ \t]*([a-z-]+)\)(?:.*?);;", region, re.M | re.S)
    if not arms:
        raise AssertionError(
            "bin/ocelli.sh's `run_gate` has no case arm this probe can find, "
            "so there is no last arm to leave a quote open in and the "
            "unbalanced-quote branch cannot be reached.")
    last = re.search(rf"^[ \t]*{re.escape(arms[-1])}\).*?;;", region,
                     re.M | re.S)
    box.substitute("bin/ocelli.sh", last.group(0),
                   last.group(0)[:-2] + '&& echo "unclosed ;;')


def _arm_comment_holding_a_terminator(box: Sandbox) -> None:
    """A `;;` inside a shell comment, which is not the end of an arm.

    `SHELL_COMMENT` was applied to `match.group(2)` AFTER `ARM` had matched,
    and `ARM` stops at the first `;;`, so a comment carrying one truncated the
    arm before the comment was stripped. MEASURED in the S03 review's eighth
    pass on a synthetic `prose` arm whose comment line read `# the voice
    rules, then the second pass ;; see the LLD` with a real second `python3
    scripts/prose_check.py --extra` after it: `arms['prose']` held one
    command, `unseen['prose']` was `None`, no refusal fired and the trailing
    command was dropped at exit 0. Comments are stripped from the whole
    `run_gate` region before `ARM.finditer` now, which is the only order in
    which a comment cannot terminate an arm.
    """
    line, indent, gate, tail, commands = _a_single_line_arm_ci_runs(box)
    pad = indent + " " * (len(gate) + 1)
    box.substitute(
        "bin/ocelli.sh", line,
        f"{indent}{gate}){tail} &&\n"
        f"{pad}# the gate's second half ;; and the reason it is second\n"
        f"{pad}{commands[0]} --probe-extra ;;")


def _work_behind_the_command_builtin(box: Sandbox) -> None:
    """Hide an arm's unextractable command behind `command`, and expand its step.

    `command foo args` RUNS foo, which is the exact property that moved `eval`
    into `SHELL_INTRODUCERS`, and `command` sat in `SHELL_NOISE` beside it.
    This file's own declared limit named the pair as the residue and nothing
    read that sentence. MEASURED in the S03 review's eighth pass: rewriting the
    `bench` arm's `node --test` line as `command node --test ...` and
    replacing the `bin/ocelli.sh gate bench` step with its two `python3`
    commands gave `unseen['bench'] == None` and exit 0, five node suites out of
    CI. That is byte for byte the outcome the sixth and seventh passes each
    measured and turned into a rule, reached through a third head.

    Both halves are needed, for the reason `_work_inside_an_if_in_a_gate_arm`
    gives: the rewrite alone changes no verdict while the gate is still named
    in `ci.yml`, and expanding the step alone is the sixth pass's probe.
    """
    import ci_floor_check
    gate = _a_gate_with_an_unextractable_arm_command(box)
    _leave_one_visible_arm_command(box, gate)
    runner = box.read("bin/ocelli.sh")
    region = runner[runner.index("run_gate() {"):runner.index("skip() {")]
    arm = re.search(rf"^[ \t]*{re.escape(gate)}\).*?;;", region, re.M | re.S)
    if arm is None:
        raise AssertionError(
            f"the `{gate}` arm cannot be read from its case label through to "
            f"its `;;`, so this probe cannot put `command` in front of the "
            f"work without rewriting the arm, which would build a state other "
            f"than the one measured.")
    head = ci_floor_check.unseen_commands(runner)[gate][0].split(" ", 1)[0]
    at = re.search(rf"(?<![\w./-]){re.escape(head)}[ \t]", arm.group(0))
    if at is None:
        raise AssertionError(
            f"the `{gate}` arm's unextractable command does not start with a "
            f"word this probe can locate in the arm text, so `command` would "
            f"be inserted somewhere other than in front of that command.")
    text = arm.group(0)
    box.substitute("bin/ocelli.sh", text,
                   f"{text[:at.start()]}command {text[at.start():]}")
    # This gate's step, for the reason `_expand_the_step_for` records: the
    # rewrite has just made this arm's unextractable command invisible to a
    # broken `unseen_commands`, so re-resolving would pick a different gate.
    _expand_the_step_for(box, gate)


def _a_lookup_with_the_command_builtin(box: Sandbox) -> None:
    """`command -v x`, which looks a command up and runs nothing.

    The direction that says which fix was made. `bin/ocelli.sh`'s `panic` arm
    already writes `command -v wasm-pack >/dev/null || { ... }` to decide
    whether the real work can run, so a repair that treated every `command` as
    work would report an argument list as an unseen command and demand a
    gate-name step for an arm that runs its own commands as CI steps today.
    `-v` and `-V` are the lookup options and `-p` only changes the PATH they
    search, so only the first two make it a lookup.

    `git` rather than `python3` deliberately: the extraction class is anchored
    on `python3 `, `npm run `, `cargo ` and `ci/`, and naming one of those
    inside the guard line would add an arm command CI does not run and refuse
    for a reason that is not this one.
    """
    line, indent, gate, tail, _ = _a_single_line_arm_ci_runs(box)
    pad = indent + " " * (len(gate) + 1)
    box.substitute(
        "bin/ocelli.sh", line,
        f"{indent}{gate})command -v git >/dev/null || "
        f"{{ skip \"git is absent\"; return 3; }}\n"
        f"{pad}{tail.lstrip()} ;;")


def _an_impossible_wall_clock_pair(box: Sandbox) -> None:
    """Record the deep profile as faster than the floor, which cannot happen.

    `scripts/guard_probe.py`'s `selected()` returns EVERY probe for the deep
    profile and only the `profile == "floor"` ones for the floor, so deep runs
    a strict superset of the floor's work. FOUND in the S03 review's eighth
    pass as a recorded pair, `deep: 17.2` beside `floor: 18.1`: the seventh
    pass re-recorded floor while moving seventeen probes into deep and left
    deep at its pre-move value, so the `5x + 30` ceiling for the profile that
    now carries every `lint-policy` probe was set from a run that did not
    contain them. Nothing compared the two, because a ceiling that is too
    generous never turns a gate red. Measured over four runs on this machine,
    with the eighth pass's fourteen new probes in, at floor 19.6s to 20.6s and
    deep 27.4s to 28.9s.

    The value written is derived from the recorded floor rather than fixed, so
    the probe keeps meaning the same thing after a re-baseline.
    """
    budget = json.loads(box.read("ci/guard-probe-budget.json"))
    timings = budget.get("wall_clock_seconds", {})
    if "floor" not in timings or "deep" not in timings:
        raise AssertionError(
            "ci/guard-probe-budget.json records no floor and deep wall clock "
            "pair, so there is no pair for this probe to make impossible and "
            "the census would be answering a question about nothing.")
    timings["deep"] = round(timings["floor"] / 2, 1)
    box.write("ci/guard-probe-budget.json",
              json.dumps(budget, indent=2, sort_keys=True) + "\n")


def _nested_case_after_a_keyword(box: Sandbox) -> None:
    """A nested `case` introduced by `then`, which the refusal did not see.

    `NESTED_CASE` required `case` to follow the start of the arm body or one of
    `[\\n;{}()&|]`, so a keyword and a space defeated it while `ARM` went on
    truncating the body at the inner `;;`. MEASURED on a synthetic arm: the body
    was kept only as far as the inner case, `arms` held one command, `unseen`
    was `None`, no refusal fired, and a real second command after the inner
    case was dropped at exit 0.

    The arm is chosen for the property rather than named, exactly as
    `_nested_case_in_a_gate_arm` chooses one: a single-line arm whose
    extractable command `ci.yml` runs, so that WITHOUT the refusal this exits 0
    rather than refusing for an unrelated reason. The command appended after
    the inner case is a real one from the same arm, so what the truncation
    drops is work CI is supposed to run.
    """
    runner = box.read("bin/ocelli.sh")
    workflow = box.read(".github/workflows/ci.yml")
    body = runner[runner.index("run_gate() {"):runner.index("skip() {")]
    for line in body.splitlines():
        match = re.match(r"^([ \t]*)([a-z-]+)\)(.*);;\s*$", line)
        if match is None or "case" in match.group(3):
            continue
        commands = _ci_arm_commands(box, match.group(2))
        if not commands or not all(c in workflow for c in commands):
            continue
        pad = match.group(1) + " " * (len(match.group(2)) + 1)
        box.substitute(
            "bin/ocelli.sh", line,
            f"{match.group(1)}{match.group(2)}){match.group(3).rstrip()} &&\n"
            f"{pad}if true; then case \"$OSTYPE\" in *) : ;; esac; fi &&\n"
            f"{pad}{commands[0]} --probe-extra ;;")
        return
    raise AssertionError(
        "no gate has a single-line arm this probe can extend with a `then "
        "case`, because none has an extractable command that ci.yml runs, so "
        "the keyword-position shape cannot be built and the run would refuse "
        "for an unrelated reason. The message is worded apart from "
        "`_nested_case_in_a_gate_arm`'s deliberately: two refusals in one file "
        "whose words normalise alike are ONE site to the census, so a probe on "
        "either would read as covering both.")


def _widen_a_ci_step_past_its_arm_command(box: Sandbox) -> None:
    """Add an argument to a CI step that the gate's arm command does not carry.

    `runs_command` tested for a SUBSTRING, so a step running the arm's command
    plus arguments satisfied it. MEASURED in the seventh pass: changing a CI
    step to `python3 scripts/prose_check.py --only-this-one-file README.md`
    left the check at exit 0 with the gate reported as invoked, while CI
    checked one file. `ci-floor.narrowed-arm-command` probes the opposite
    direction, an argument the arm already carried being narrowed, and cannot
    see an argument being added.

    The step is chosen for the property rather than named: a floor gate whose
    arm is ONE extractable command that `ci.yml` runs verbatim, so the widened
    step is the only route to the gate and nothing else covers it.
    """
    excluded = _not_in_floor(box)
    workflow = box.read(".github/workflows/ci.yml")
    for gate in re.findall(r'^\s*"([a-z-]+)\|no\|', box.read("bin/ocelli.sh"),
                           re.M):
        if gate in excluded or f"bin/ocelli.sh gate {gate}" in workflow:
            continue
        commands = _ci_arm_commands(box, gate)
        if len(commands) != 1:
            continue
        line = next((l for l in workflow.splitlines()
                     if l.strip() == f"- run: {commands[0]}"), None)
        if line is None:
            continue
        box.substitute(".github/workflows/ci.yml", line,
                       f"{line} --probe-only-this-one-file README.md")
        return
    raise AssertionError(
        "no floor gate is run by a CI step whose command is exactly its one "
        "arm command, so there is no step this probe can widen without "
        "changing what else covers the gate.")


# ---------------------------------------------------------------------------
# The workflow is YAML, and it was read line by line until the twelfth pass
# ---------------------------------------------------------------------------
#
# Nine probes for the routes the S03 review's twelfth pass measured and five
# for the legitimate workflows the reader refused. Each builder writes a file
# GitHub Actions reads exactly as it reads the original, or, for the two
# refusals the parse introduces, one it cannot read at all.
#
# The mutations are all in `.github/workflows/ci.yml` and none of them touches
# `scripts/ci_floor_check.py`, which is what makes them assertions about the
# workflow's grammar rather than about the guard's source.

WORKFLOW_PATH = ".github/workflows/ci.yml"

# A condition that is FALSE on both automatic events. The bypasses use it
# because a step behind it does not run on a pull request, which is the same
# outcome as deleting the step, and the check has to say so.
MANUAL_ONLY = "github.event_name == 'workflow_dispatch'"


def _a_floor_gate_whose_step_is_one_line(box: Sandbox) -> tuple[str, str]:
    """A floor gate whose whole CI step is one `- run: bin/ocelli.sh gate X`.

    ONE LINE, and that is the property rather than a preference.
    `_floor_gate_with_own_step` returns the first floor gate `ci.yml` names,
    which today is `native`, whose step carries a `name:` key as well. Every
    builder below rewrites the step as a whole, so a step whose first key is
    somewhere else on the page cannot be rewritten by replacing one line
    without producing YAML that neither GitHub nor this check can read. The
    gate is still chosen by property and read from the repository.
    """
    excluded = _not_in_floor(box)
    for line in box.read(WORKFLOW_PATH).splitlines():
        match = re.fullmatch(r"\s*- run: bin/ocelli\.sh gate ([a-z-]+)", line)
        if match and match.group(1) not in excluded:
            return match.group(1), line
    raise AssertionError(
        "no floor gate's CI step is a single `- run: bin/ocelli.sh gate <name>` "
        "line, so there is no step these builders can rewrite whole and they "
        "would each plant a workflow that is invalid for a second reason.")


def _gate_step_pieces(box: Sandbox) -> tuple[str, str, str, str]:
    """That gate, its step line, the line's indentation and its body."""
    gate, line = _a_floor_gate_whose_step_is_one_line(box)
    return gate, line, " " * (len(line) - len(line.lstrip())), \
        line.lstrip().removeprefix("- ")


def _a_floor_gate_run_as_its_one_arm_command(box: Sandbox) -> tuple[str, str]:
    """A floor gate whose only CI step is its one arm command, and that line.

    The same selection `_widen_a_ci_step_past_its_arm_command` makes and for
    the same reason: the step is the only route to the gate, so a probe that
    changes how the step is SPELLED changes nothing else about the gate's
    coverage.
    """
    excluded = _not_in_floor(box)
    workflow = box.read(WORKFLOW_PATH)
    for gate in re.findall(r'^\s*"([a-z-]+)\|no\|', box.read("bin/ocelli.sh"),
                           re.M):
        if gate in excluded or f"bin/ocelli.sh gate {gate}" in workflow:
            continue
        commands = _ci_arm_commands(box, gate)
        if len(commands) != 1:
            continue
        line = next((l for l in workflow.splitlines()
                     if l.strip() == f"- run: {commands[0]}"), None)
        if line is not None:
            return commands[0], line
    raise AssertionError(
        "no floor gate is run by a CI step whose command is exactly its one "
        "arm command, so this probe has no step whose spelling it can change "
        "without changing what else covers the gate.")


def _step_keys_in_the_other_order(box: Sandbox) -> None:
    """A gate step with `run:` written ABOVE its `if:`, nothing else changed.

    The twelfth pass's first route and the one no spelling rule reaches.
    `run_commands` attached whatever `if:` it had seen so far, so this file
    exited 0 and the identical two keys in the other order exited 1. A YAML
    mapping has no key order, so those are one workflow and the check gave two
    answers, on `guards` in an edit that reads as tidying.
    """
    _, line, indent, body = _gate_step_pieces(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- {body}\n{indent}  if: {MANUAL_ONLY}")


def _a_quoted_if_key(box: Sandbox) -> None:
    """The same bypass spelled `"if":`, with the key first.

    The second spelling of route 1. The condition sits ABOVE the `run:` here,
    so the line-by-line reader would have attached it had it recognised the
    key, and it did not: its pattern was `^\\s*(?:-\\s+)?if:`. `"if"` and `if`
    are one key after a parse. The workflow's own `on:` head pattern already
    spelled `(?:on|"on"|'on'|true)`, so this file knew keys may be quoted in
    one function and not in the other, which is the drift shape
    `NESTED_CASE` and `SHELL_INTRODUCERS` were joined to remove.
    """
    _, line, indent, body = _gate_step_pieces(box)
    box.substitute(WORKFLOW_PATH, line,
                   f'{indent}- "if": {MANUAL_ONLY}\n{indent}  {body}')


def _a_flow_mapping_step_with_run_first(box: Sandbox) -> None:
    """Route 1 again, as a multi-line flow mapping with `run` before `if`.

    A third spelling of one mapping. The block form and the flow form are the
    same node to a parser and were two different answers to a line reader.
    """
    _, line, indent, body = _gate_step_pieces(box)
    box.substitute(
        WORKFLOW_PATH, line,
        f"{indent}- {{\n{indent}    {body},\n"
        f"{indent}    if: {MANUAL_ONLY}\n{indent}  }}")


def _a_folded_run_scalar_narrowing_a_command(box: Sandbox) -> None:
    """Narrow a gate's one CI command, spelled as a FOLDED block scalar.

    Route 2, and it is the seventh pass's hole reached by changing one
    character. `run: >` folds its body into one line, and the reader split a
    block scalar into one `Command` per line, so `python3
    scripts/prose_check.py` and its narrowing argument became two commands and
    the argv equality in `runs_command` matched the first. MEASURED at exit 0,
    where `ci-floor.widened-ci-step` writes the same narrowing on one plain
    line and is refused at exit 1.
    """
    command, line = _a_floor_gate_run_as_its_one_arm_command(box)
    indent = " " * (len(line) - len(line.lstrip()))
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- run: >\n"
                   f"{indent}    {command}\n"
                   f"{indent}    --probe-only-this-one-file README.md")


def _a_quoted_event_key_in_on(box: Sandbox) -> None:
    """Quote one key in `on:` and gate a floor step to the other event.

    Route 3. Quoting a key removed the event from the set the floor is checked
    against, so the check compared the workflow with a smaller floor and
    printed the narrowed event list as its OK line. The gate then legitimately
    fails to run on the event nobody was asking about.

    Both halves are read from the repository: the event comes from the
    workflow's own `on:` block through the guard's own reader, and the gate
    from the first floor gate `ci.yml` names.
    """
    import ci_floor_check
    workflow = box.read(WORKFLOW_PATH)
    events = sorted(ci_floor_check.workflow_events(workflow)
                    - ci_floor_check.MANUAL_EVENTS)
    if len(events) < 2:
        raise AssertionError(
            "the workflow declares fewer than two automatic events, so "
            "hiding one leaves nothing for the surviving step to miss.")
    hidden, kept = events[0], events[1]
    box.substitute(WORKFLOW_PATH, f"  {hidden}:", f'  "{hidden}":')
    _, line, indent, body = _gate_step_pieces(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- if: github.event_name == '{kept}'\n"
                   f"{indent}  {body}")


def _a_gate_name_inside_a_run_string(box: Sandbox) -> None:
    """Replace a gate's step with an `echo` that MENTIONS the gate.

    Route 4a. The gate name was matched anywhere in a `run:` line and a string
    is anywhere, so `echo "if the size budget moves, run bin/ocelli.sh gate
    panic locally"` satisfied the gate at exit 0 with the real step gone. That
    is the comment-only lesson one language along: a comment runs nothing and
    neither does a sentence inside a string. `shell_pieces` already placed that
    string in a span and this file used it on `bin/ocelli.sh` and never on a
    `run:` body.
    """
    gate, line, indent, _ = _gate_step_pieces(box)
    box.substitute(
        WORKFLOW_PATH, line,
        f'{indent}- run: echo "if this fails, run bin/ocelli.sh gate {gate} '
        f'locally"')


def _a_run_key_under_with(box: Sandbox) -> None:
    """Replace a gate's step with an action whose INPUT is called `run`.

    Route 4b. A `run:` was a command at any depth, so an action input under
    `with:` was read as a step's shell. It is not one: GitHub runs the action,
    and `run` is a string it hands the action. The step is a real step and a
    reader of `ci.yml` still sees the gate named, which is what makes this the
    same shape as the comment-only probe.
    """
    gate, line, indent, _ = _gate_step_pieces(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- uses: actions/github-script@v7\n"
                   f"{indent}  with:\n"
                   f"{indent}    run: bin/ocelli.sh gate {gate}")


def _an_unparseable_workflow(box: Sandbox) -> None:
    """Open a flow sequence in a `run:` and never close it.

    The fail-closed half of parsing the workflow. GitHub Actions reads this
    file with a YAML parser, so a file no parser can read is a workflow that
    does not run at all, and reporting coverage over whatever a line scanner
    salvaged from it would be the widest possible false green.
    """
    gate, line, indent, _ = _gate_step_pieces(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- run: [bin/ocelli.sh gate {gate}")


def _a_run_that_is_not_a_scalar(box: Sandbox) -> None:
    """Write a step's `run:` as a sequence rather than as a command.

    The other half of the parse's own refusal. The tree is readable and the
    step's shape is not one GitHub accepts, so the reader refuses it by name
    rather than reading a smaller workflow. A shape skipped here is a step
    whose gate then reads as uninvoked, or worse as covered by whatever was
    read in its place.
    """
    gate, line, indent, _ = _gate_step_pieces(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- run:\n"
                   f"{indent}    - bin/ocelli.sh gate {gate}")


def _a_quoted_run_scalar(box: Sandbox) -> None:
    """Quote a step's `run:` value. The same command, refused at exit 1.

    The first of the five legitimate workflows the line reader refused. Its
    pattern took everything after `run:` as the command, quotes included, so
    the argv comparison saw `"python3` and `scripts/prose_check.py"` and
    reported the gate uninvoked while CI ran it.
    """
    command, line = _a_floor_gate_run_as_its_one_arm_command(box)
    indent = " " * (len(line) - len(line.lstrip()))
    box.substitute(WORKFLOW_PATH, line, f'{indent}- run: "{command}"')


def _a_block_scalar_with_an_indentation_indicator(box: Sandbox) -> None:
    """`run: |2`, which names the body's indentation instead of inferring it.

    The second. The reader compared the text after `run:` against a set of six
    block headers and an explicit indentation indicator is in none of them, so
    the body was not read as a body and the command vanished. The indicator is
    ordinary YAML and the value it produces is identical.
    """
    command, line = _a_floor_gate_run_as_its_one_arm_command(box)
    indent = " " * (len(line) - len(line.lstrip()))
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- run: |2\n{indent}    {command}")


def _a_background_operator_in_a_gate_arm(box: Sandbox) -> None:
    """Join two arm commands with `&` instead of `&&`, on one line.

    **The fourteenth route, and it is the sixth, seventh and eighth passes with
    a different operator.** bash's `&` terminates a list exactly as `;` does,
    and `STATEMENT_BREAK` carried `&&` and no `&`, so `A & B` was ONE statement
    whose head is `A`. `unseen_commands` drops a statement whose head is a
    `COMMAND_PREFIXES` prefix, so the command after the `&` left the arm.

    MEASURED in a real clone: the `&&` before `node --test` in the `bench` arm
    rewritten as `&` on one line, with `- run: bin/ocelli.sh gate bench`
    replaced by the arm's two extractable `python3` commands, gave `bash -n` 0
    and the check exit 0 printing "every command in each gate's arm", `bench`
    gone from the named-only list and six node suites out of CI. bash disagrees
    on the same body: `case g in g) echo M1 & echo M2 ;; esac` prints both.

    The step is expanded for the SAME gate the runner was mutated for, which is
    `_expand_the_step_for`'s own reason for taking the gate as an argument, and
    the line search is bounded to that gate's OWN arm for the same reason. It
    was not, in the first version of this builder, and the unbounded search
    found the `panic` arm's `node scripts/panic_probe.mjs` first while the step
    was expanded for `bench`. The probe then drove the guard red for a state
    that is not the one it is about, which reads as a pass and discriminates
    nothing: MEASURED green against the UNFIXED guard.
    """
    import ci_floor_check
    gate = _a_gate_with_an_unextractable_arm_command(box)
    _leave_one_visible_arm_command(box, gate)
    runner = box.read("bin/ocelli.sh")
    head = ci_floor_check.unseen_commands(runner)[gate][0].split(" ", 1)[0]
    label = re.search(rf"^[ \t]*{re.escape(gate)}\)", runner, re.M)
    following = re.search(r"^[ \t]*[A-Za-z0-9_-]+\)", runner[label.end():],
                          re.M)
    stop = label.end() + (following.start() if following else len(runner))
    lines = runner[label.start():stop].splitlines(keepends=True)
    for index, line in enumerate(lines):
        if index == 0 or not line.lstrip().startswith(f"{head} "):
            continue
        before = lines[index - 1]
        if not before.rstrip().endswith("&&"):
            continue
        box.substitute(
            "bin/ocelli.sh", before + line,
            f"{before.rstrip()[:-2].rstrip()} & {line.lstrip()}")
        _expand_the_step_for(box, gate)
        return
    raise AssertionError(
        f"the `{gate}` arm does not chain its unextractable command onto the "
        f"line above it with `&&`, so the operator this probe is about has "
        f"nowhere to go and the run would refuse for an unrelated reason.")


def _a_redirection_in_a_gate_arm(box: Sandbox) -> None:
    """`>&2` in a gate arm, which separates nothing and must be accepted.

    The direction the `&` fix could get wrong, and the naive spelling
    `r"[\\n;{}()]|&&|\\|\\||\\||&"` DID get it wrong. `&` is the second
    character of `>&` and `<&` and the first of `&>`, none of which is a
    control operator. MEASURED with that spelling over the real runner:
    `unseen['panic']` grew the entry `'2'`, a file descriptor reported as a
    command CI does not run, out of the `panic` arm's own `echo "wasm-pack is
    not installed. ..." >&2`. It cost no exit code there only because `panic`
    already holds unseen commands and CI names the gate.
    """
    line, indent, gate, tail, _ = _a_single_line_arm_ci_runs(box)
    box.substitute("bin/ocelli.sh", line,
                   f"{indent}{gate}){tail} && echo \"a note\" >&2 ;;")


def _a_gate_name_in_a_heredoc_body(box: Sandbox) -> None:
    """Replace a gate's step with a here-document whose BODY names the gate.

    Route 4a of the twelfth pass in the spelling that pass did not close.
    `run_commands` read the body one LINE at a time while the workflow itself
    was parsed, so the cross-line state that makes the body DATA was discarded
    between the line declaring the redirection and the line it governs.
    MEASURED in a real clone with the `bin/ocelli.sh gate panic` step rewritten
    this way: exit 0, and bash confirms the runner is never called, on HLD
    section 23's wasm panic-hook proof.
    """
    gate, line, indent, _ = _gate_step_pieces(box)
    box.substitute(
        WORKFLOW_PATH, line,
        f"{indent}- run: |\n"
        f"{indent}    cat <<'PROBE_EOF'\n"
        f"{indent}    bin/ocelli.sh gate {gate}\n"
        f"{indent}    PROBE_EOF")


def _a_continued_command_in_a_ci_step(box: Sandbox) -> None:
    """The same step's one command continued onto a second line.

    The FALSE REFUSAL half of the same line of code, and it is why this fix
    arrives with an accept probe. Read line by line, `python3
    scripts/staged_content_check.py \\` and `--tracked` are two commands and
    neither is the arm's, so the gate read as uninvoked. MEASURED at exit 1,
    while bash runs it as one command.
    """
    command, line = _a_floor_gate_run_as_its_one_arm_command(box)
    head, _, tail = command.partition(" ")
    indent = " " * (len(line) - len(line.lstrip()))
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- run: |\n"
                   f"{indent}    {head} \\\n"
                   f"{indent}      {tail}")


def _continue_on_error_on_a_gate_step(box: Sandbox) -> None:
    """`continue-on-error: true` on the step that runs a floor gate.

    `continue-on-error` was in the parsed tree and nothing read it. The string
    occurred nowhere in `scripts/`, in `docs/lld/guards.md` or in the runbook.
    `--floor` claims to be what CI runs, and a step whose failure cannot fail
    the run does not run the gate in the sense that claim means, in one line
    that reads as tolerating flakiness.
    """
    _, line, indent, body = _gate_step_pieces(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- continue-on-error: true\n"
                   f"{indent}  {body}")


def _continue_on_error_on_the_job(box: Sandbox) -> None:
    """The same key one level up, on the JOB holding that step.

    A job key rather than a step key, so a reader looking at the step sees
    nothing at all. It takes every step in the job with it.
    """
    _plant_under_the_job_key(box, "    continue-on-error: true\n")


# The job key above the gate step, and the block a probe plants under it. TWO
# builders need it, `continue-on-error` and `defaults.run.shell`, and its one
# refusal is written once here rather than once in each: a message duplicated
# per caller is a second refusal site watched by whatever watches the first,
# which is the shape the census counts and this catalogue argues against
# everywhere else.
def _plant_under_the_job_key(box: Sandbox, block: str) -> None:
    """Insert `block` directly under the job key holding the gate step."""
    gate, line, _, _ = _gate_step_pieces(box)
    lines = box.read(WORKFLOW_PATH).splitlines()
    index = lines.index(line)
    for position in range(index, -1, -1):
        if re.fullmatch(r"( {2})([A-Za-z0-9_-]+):", lines[position]):
            box.substitute(WORKFLOW_PATH, lines[position] + "\n",
                           f"{lines[position]}\n{block}")
            return
    raise AssertionError(
        f"the step running `{gate}` sits under no job key this probe can find, "
        f"so the job-level form of the key cannot be planted.")


def _a_gate_step_whose_failure_is_swallowed(box: Sandbox) -> None:
    """`|| true` appended to the run, which is the third route to the same end.

    The step is there, it names the gate, bash runs the gate, and the step's
    exit status is `true`'s. MEASURED under `bash -e`: `false || true` followed
    by another line exits 0. This one was arguably inside the declared limit,
    that the reader "splits on the boolean operators without evaluating them",
    and the other two were covered by nothing.
    """
    _, line, indent, body = _gate_step_pieces(box)
    box.substitute(WORKFLOW_PATH, line, f"{indent}- {body} || true")


def _a_gate_after_a_swallowed_and_condition(box: Sandbox) -> None:
    """Put the gate on the conditional right side of a non-final AND-list.

    MEASURED under `bash -e`: `false && GATE` followed by a successful command
    exits 0 without running the gate. The final command is load-bearing. With
    the AND-list last, the failed left side makes the step fail and the gate
    need not run for the step to remain a valid CI control.
    """
    _, line, indent, body = _gate_step_pieces(box)
    command = body.removeprefix("run: ").strip()
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- run: |\n"
                   f"{indent}    false && {command}\n"
                   f'{indent}    echo "later success"')


# The `run:` body of the step `_gate_step_pieces` picks, without the YAML key.
# Five builders below rewrite that ONE command into a shape whose failure the
# shell discards or plainly does not, and each needs the command rather than
# the key.
#
# No refusal of its own, deliberately. `_a_floor_gate_whose_step_is_one_line`
# has already matched `- run: bin/ocelli.sh gate <name>` whole, so the command
# is non-empty by construction, and a check here would be a refusal site that
# no state can reach.
def _gate_step_command(box: Sandbox) -> tuple[str, str, str]:
    """The gate step's line, its indentation, and the command it runs."""
    _, line, indent, body = _gate_step_pieces(box)
    return line, indent, body.removeprefix("run: ").strip()


def _a_custom_shell_template_on_a_gate_step(box: Sandbox) -> None:
    """`shell: bash {0}` on the step that runs a floor gate.

    The fourteenth pass's first route, and the reason `shell:` is refused by
    NAME rather than read. `python` and `pwsh` fail closed on their own: neither
    is bash, so the runner cannot sit at a bash statement head in either. A
    CUSTOM TEMPLATE is the dangerous value, because it is still bash and the
    `-e` is gone. MEASURED, exit status read from the shell itself: a file
    holding `false` then `echo AFTER` run as `bash -e <file>` exits 1 and run as
    `bash <file>` exits 0. So every statement in the body is swallowed, and the
    check went on reporting the gates as run at exit 0 with this key planted on
    the real `bin/ocelli.sh gate guards` step.

    The step, its command and its `if:` are untouched, which is what makes this
    the `continue-on-error` family again in a key nobody reads as tolerating
    anything.
    """
    _, line, indent, body = _gate_step_pieces(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- {body}\n{indent}  shell: bash {{0}}")


def _a_measured_shell_on_a_gate_step(box: Sandbox) -> None:
    """`shell: bash` on the same step, which must NOT be refused.

    The other direction, and it is the one a refusal-by-name can get wrong.
    `shell: bash` is `bash --noprofile --norc -eo pipefail {0}`, which is
    STRICTER than the default `bash -e {0}` rather than looser: errexit is
    present and pipefail is added. MEASURED: `false` then `echo AFTER` under
    that argv exits 1. A check that refused every `shell:` it saw would refuse
    a workflow written more carefully than the one it accepts.
    """
    _, line, indent, body = _gate_step_pieces(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- {body}\n{indent}  shell: bash")


def _a_custom_shell_template_for_the_whole_workflow(box: Sandbox) -> None:
    """The same template at WORKFLOW level, touching no step at all.

    `defaults.run.shell` is settable on the workflow and on the job, and the
    one that matters is the one no step mentions: it takes every `run:` in the
    file with it, so a reader looking at the gate step sees nothing. That is
    `_continue_on_error_on_the_job`'s argument one level further out, and it is
    a different node of the parsed tree, so a repair could close the step key
    and leave this open.

    The block is planted above `jobs:` rather than beside a step, because
    that is the whole point of the shape. A workflow carrying no top-level
    `jobs:` key on a line of its own is `Sandbox.substitute`'s own refusal of a
    no-op rather than a second one written here, which is what that refusal is
    for: a builder that silently stopped mutating anything would leave the
    guard green and the run would report a guard that "did not fire".
    """
    box.substitute(WORKFLOW_PATH, "\njobs:\n",
                   "\ndefaults:\n  run:\n    shell: bash {0}\n\njobs:\n")


def _a_custom_shell_template_for_the_job(box: Sandbox) -> None:
    """The same template on the JOB holding the gate step.

    The third and last place `shell:` is settable, and it is a lookup of its
    own rather than a spelling of either other one: the job's value overrides
    the workflow's and the step's overrides both, so the three are read at
    three sites and a repair could close any two. This is the level
    `_continue_on_error_on_the_job` plants its key at, and it is planted
    through the same helper.
    """
    _plant_under_the_job_key(
        box, "    defaults:\n      run:\n        shell: bash {0}\n")


def _a_set_plus_e_before_a_gate_invocation(box: Sandbox) -> None:
    """`set +e` on the line above the gate, in the same `run:` body.

    The step is there, it names the gate, bash runs the gate, and the gate's
    red is discarded. MEASURED: `set +e` then `false` then `echo AFTER` under
    `bash -ec` exits 0, where `false` then `echo AFTER` exits 1.

    This is the `|| true` route written as a shell OPTION rather than as an
    operator, so the separator reading in `_tolerated_statements` cannot see it
    at all: the statement's own separators are newlines and nothing about the
    statement is unusual. It takes the rest of the body with it.

    The body therefore has to CONTINUE past the gate, which is what the `echo
    AFTER` in the measurement above is doing and what this plant omitted when
    it was first written. With the gate last, `set +e` changes nothing.
    """
    line, indent, command = _gate_step_command(box)
    # The trailing command is LOAD-BEARING and is the reason this probe went
    # HARNESS when it was first written without one. `set +e` stops errexit,
    # and errexit is not what makes the LAST command's status the script's
    # status, so with the gate last the failure still reaches the step and the
    # guard is right to count it. MEASURED, which is the pair the docstring
    # above cites: `set +e` then `false` exits 1, and `set +e` then `false`
    # then `echo` exits 0. A plant that does not match the measurement beside
    # it tests a shape that is not the defect.
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- run: |\n"
                   f"{indent}    set +e\n"
                   f"{indent}    {command}\n"
                   f'{indent}    echo "gate step done"')


def _errexit_restored_before_a_gate_invocation(box: Sandbox) -> None:
    """`set +e` and then `set -e` before the gate, which must NOT be refused.

    The direction a head test would get wrong. A body that turns errexit off
    and back on again runs the gate under errexit, so the gate's failure fails
    the step and CI runs it in the sense `--floor` means. MEASURED: `set +e`
    then `set -e` then `false` then `echo AFTER` under `bash -ec` exits 1,
    which is the control for the refuse probe above.

    `_errexit_switch` is what has to read this, and it is a reader rather than
    a substring test for the row beside it: `set +o pipefail` turns errexit off
    in neither direction and `+e` inside `+eu` turns it off.
    """
    line, indent, command = _gate_step_command(box)
    # The trailing command is LOAD-BEARING, for the reason its sibling above
    # carries the same line. With the gate last, `_errexit_exempt` short
    # circuits on `index != last` and never consults `errexit_off` at all, so
    # the `set -e` restore this probe exists to watch is not reached and the
    # probe cannot flip on its own defence. MEASURED in the S03 review's
    # fifteenth pass: destroying the restore reading left this probe green.
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- run: |\n"
                   f"{indent}    set +e\n"
                   f"{indent}    set -e\n"
                   f"{indent}    {command}\n"
                   f'{indent}    echo "gate step done"')


def _a_gate_invocation_in_an_if_condition(box: Sandbox) -> None:
    """The gate as the CONDITION of an `if`, whose failure the shell tests.

    MEASURED: `if false; then true; fi` then `echo AFTER` under `bash -ec`
    exits 0. errexit does not fire on a command whose status is being tested,
    so the gate runs, its red is read as a branch, and the step is green. The
    runner is still at a statement head and `invoked_gates` still sees it,
    which is exactly why the shape reads as an invocation to anyone counting
    invocations.
    """
    line, indent, command = _gate_step_command(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- run: |\n"
                   f"{indent}    if {command}; then true; fi\n"
                   f'{indent}    echo "gate step done"')


def _a_gate_invocation_in_an_if_body(box: Sandbox) -> None:
    """The same `if`, with the gate in the `then` BODY, which is REFUSED.

    This was an ACCEPT probe until the S03 review's fifteenth pass, on the
    argument that the body runs under errexit, which it does: `if true; then
    false; fi` then `echo AFTER` under `bash -ec` exits 1. That argument
    answers the wrong question. The body runs under errexit WHEN IT RUNS, and
    whether it runs depends on a condition this scanner cannot evaluate, so
    the same construct with `if false` never calls the gate at all and this
    file counted it invoked. The fifteenth pass measured five more of that
    shape, including a `case` arm, a function body and a statement after
    `exit`, where the runner is never executed.

    So the question is no longer whether the failure reaches the step. It is
    whether the shell is GUARANTEED to run the command, and a compound body is
    not. The cost is a false refusal on a workflow that would have worked, and
    it is fail-CLOSED and names the gate. No step in `.github/workflows/ci.yml`
    puts a gate in a compound body, measured at 0 such statements.
    """
    line, indent, command = _gate_step_command(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- run: |\n"
                   f"{indent}    if true; then {command}; fi\n"
                   f'{indent}    echo "gate step done"')


def _a_negated_gate_invocation(box: Sandbox) -> None:
    """`! bin/ocelli.sh gate <name>`, whose status the shell inverts.

    The third errexit-exempt context and the smallest edit of the three: one
    character. MEASURED: `! false` then `echo AFTER` under `bash -ec` exits 0.
    The gate's red becomes the step's green, and its green becomes the step's
    red, so the step is not merely tolerant of the gate failing, it is wired
    backwards. Quoted in the YAML because `!` opens a tag there.
    """
    line, indent, command = _gate_step_command(box)
    box.substitute(WORKFLOW_PATH, line, f"{indent}- run: '! {command}'")


def _a_gate_invocation_in_a_function_body(box: Sandbox) -> None:
    """The gate defined in a function that nothing calls. A TOTAL bypass.

    MEASURED under `bash -e`: a body of `f() {{ echo RAN; }}` then `echo done`
    prints only `done`. The runner is never executed, and this file reported
    every floor gate invoked at exit 0 until the S03 review's fifteenth pass.
    """
    line, indent, command = _gate_step_command(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- run: |\n"
                   f"{indent}    guards_step() {{ {command}; }}\n"
                   f'{indent}    echo "gate step done"')


def _a_gate_invocation_in_a_case_arm(box: Sandbox) -> None:
    """The gate in a `case` arm whose pattern the runner never matches.

    MEASURED: `case "x" in Windows) echo RAN ;; esac` then `echo done` prints
    only `done`. The arm reads as an invocation to anything counting names.
    """
    line, indent, command = _gate_step_command(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- run: |\n"
                   f'{indent}    case "$RUNNER_OS" in Windows) {command} ;; '
                   f"esac\n"
                   f'{indent}    echo "gate step done"')


def _a_gate_invocation_after_exit(box: Sandbox) -> None:
    """The gate on a line the shell never reaches, after a top-level `exit`.

    MEASURED: `exit 0` then `echo RAN` under `bash -e` prints nothing and
    exits 0. The step is green, the gate is listed, and it did not run.
    """
    line, indent, command = _gate_step_command(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- run: |\n"
                   f"{indent}    exit 0\n"
                   f"{indent}    {command}")


def _shopt_unsets_errexit_before_a_gate(box: Sandbox) -> None:
    """`shopt -uo errexit`, which is bash's other spelling of `set +o errexit`.

    `shopt -o` writes the same option set `set -o` writes, so this turns
    errexit off and `_errexit_switch` read only the `set` family until the S03
    review's fifteenth pass. MEASURED: `shopt -uo errexit` then `false` then
    `echo AFTER` under `bash -e` exits 0.
    """
    line, indent, command = _gate_step_command(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- run: |\n"
                   f"{indent}    shopt -uo errexit\n"
                   f"{indent}    {command}\n"
                   f'{indent}    echo "gate step done"')


def _a_scoped_set_e_that_does_not_restore(box: Sandbox) -> None:
    """`set +e`, then a `set -e` inside a SUBSHELL, which restores nothing.

    The fail-OPEN half of the subshell limit, which was declared as though
    both halves were fail-closed. A `set -e` inside `( )` is scoped to the
    subshell, so errexit is still off in the parent. MEASURED: `set +e` then
    `( set -e )` then `false` then `echo AFTER` under `bash -e` exits 0.
    """
    line, indent, command = _gate_step_command(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- run: |\n"
                   f"{indent}    set +e\n"
                   f"{indent}    ( set -e )\n"
                   f"{indent}    {command}\n"
                   f'{indent}    echo "gate step done"')


def _a_gate_in_a_case_arm_inside_a_loop(box: Sandbox) -> None:
    """A `case` arm inside a `for` body, which a HEAD test cannot see.

    The statement is `do case "$X" in z`, whose first word is `do`, so a
    reader that tests only the head never sees the `case`, and the `)` that
    follows then reads as a subshell CLOSE rather than an arm opener. The
    depth returns to zero and the gate is counted. MEASURED in the S03
    review's sixteenth pass at exit 0, with bash never running the runner.

    This is the shape that says `_compound_tokens` has to scan a whole
    statement rather than its first word.
    """
    line, indent, command = _gate_step_command(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- run: |\n"
                   f'{indent}    for i in 1; do case "$RUNNER_OS" in z) '
                   f"{command} ;; esac; done\n"
                   f'{indent}    echo "gate step done"')


def _a_gate_after_an_elif_chain(box: Sandbox) -> None:
    """A real top-level invocation AFTER an `elif` chain, which must PASS.

    The false-refusal direction of the same defect, and the reason `elif` is a
    net close rather than another opener. An `if`/`elif`/`fi` carries TWO
    `then` heads and ONE `fi`, so a reader that increments on each `then` and
    decrements once never returns to depth zero, and every statement after the
    `fi` is refused. The gate here is genuinely at the top level and genuinely
    fails the step, so refusing it would refuse a workflow doing the right
    thing.
    """
    line, indent, command = _gate_step_command(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- run: |\n"
                   f"{indent}    if true; then echo a; elif false; then echo "
                   f"b; fi\n"
                   f"{indent}    {command}")


def _the_unsafe_gate_named_only_in_a_comment(box: Sandbox) -> None:
    """The `unsafe` arm running something else, with the real command in a
    trailing comment, and the CI step deleted.

    `scripts/lint_policy_check.py` read the arm with
    `^\\s*unsafe\\)[^\\n]*?python3 scripts/unsafe_allowlist_check\\.py`, and
    `[^\\n]*?` reaches a `#` as happily as it reaches a command. MEASURED in a
    real clone: `bash -n` 0, the guard exit 0 PRINTING "unsafe_code denied by
    scripts/unsafe_allowlist_check.py in the `unsafe` gate, which is the
    declared substitution", `scripts/ci_floor_check.py` exit 0, the census exit
    0 and both unit suites exit 0, while the script ran nowhere and HLD 27.1's
    `unsafe_code` deny and HLD 27.2 R5 were enforced by nothing.

    The repair already existed two files over: `_ci_arm_commands` above calls
    `ci_floor_check.gate_commands`, which is comment-stripped and span-aware by
    construction, and the guard is its third caller now.

    The arm is given a real command from ANOTHER gate rather than `true`, so
    the runner stays a file whose arms all do work and the only thing this
    probe changes is which work the `unsafe` arm does.
    """
    runner = box.read("bin/ocelli.sh")
    raw = re.search(r"(?ms)^([ \t]*)unsafe\).*?;;", runner)
    assert raw is not None, "the unsafe arm must exist for this probe"
    replacement = next(
        c for c in _ci_arm_commands(box, "prose") if c.startswith("python3 "))
    box.substitute("bin/ocelli.sh", raw.group(0),
                   f"{raw.group(1)}unsafe) {replacement} ;;"
                   " # python3 scripts/unsafe_allowlist_check.py")
    workflow = box.read(WORKFLOW_PATH)
    wanted = "- run: bin/ocelli.sh gate unsafe"
    step = next(l for l in workflow.splitlines() if l.strip() == wanted)
    box.substitute(WORKFLOW_PATH, step + "\n", "")


def _an_unclosed_quote_in_a_ci_step(box: Sandbox) -> None:
    """A `run:` body with a quote that is opened and never closed.

    bash will not run the body either, so the direction is not in doubt. What
    is in doubt is the MESSAGE: the swallowed text can only hide commands from
    this reader, so without a refusal here the check reports whichever gate
    went missing and sends its reader to `bin/ocelli.sh` for a defect in
    `ci.yml`. This is `_arm_end`'s argument, one file along.
    """
    _, line, indent, body = _gate_step_pieces(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- run: |\n"
                   f"{indent}    echo 'never closed\n"
                   f"{indent}    {body.removeprefix('run: ')}")


def _a_runner_that_is_not_utf8(box: Sandbox) -> None:
    """`bin/ocelli.sh` as bytes no UTF-8 decoder accepts."""
    box.write("bin/ocelli.sh", b"\xff\xfe unsafe) python3 x.py ;;\n")


def _a_runner_with_no_run_gate_region(box: Sandbox) -> None:
    """`bin/ocelli.sh` with the `run_gate` region renamed out from under the
    arm parser, which is a runner somebody restructured rather than a broken
    file. The gate-arm reader refuses, and the question this guard asks about
    that arm is then UNKNOWN, which is not the same as answered no."""
    box.substitute("bin/ocelli.sh", "run_gate() {", "run_gate_renamed() {")


def _a_flow_mapping_step(box: Sandbox) -> None:
    """One step written as a flow mapping on one line.

    The third, and it is the accept direction of `_a_flow_mapping_step_with_
    run_first`. The condition here is TRUE on every automatic event, so the
    step covers the floor and the check must say so: a repair that refused
    the flow form outright would pass the refuse probe and refuse this.
    """
    _, line, indent, body = _gate_step_pieces(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- {{if: github.event_name != "
                   f"'workflow_dispatch', {body}}}")


def _a_comment_after_an_if(box: Sandbox) -> None:
    """A trailing YAML comment on an `if:` that permits every automatic event.

    The fourth, and the worst of the five, because the refusal it produced
    QUOTED the condition back at its author: the comment was part of the
    condition text, `_permits` could not read the result, and the message said
    the gate does not run on the events that condition plainly runs on. A
    reader who trusted the message would have gone looking at the condition,
    which was correct.
    """
    _, line, indent, body = _gate_step_pieces(box)
    box.substitute(WORKFLOW_PATH, line,
                   f"{indent}- if: github.event_name != 'workflow_dispatch'"
                   f"  # never on a manual dispatch\n{indent}  {body}")


def _on_as_a_block_sequence(box: Sandbox) -> None:
    """`on:` written as a block sequence of event names.

    The fifth. GitHub documents this as `on: [push, pull_request]` and a block
    sequence is the same node laid out over lines. The reader handled the
    mapping and the inline list, its docstring named those two, and this third
    shape read as declaring no automatic event at all, which refused the whole
    floor at once with a message about the workflow being manual.

    The events are taken from the workflow's own `on:` block through the
    guard's reader, so this rewrites what is there rather than asserting a
    list.
    """
    import ci_floor_check
    workflow = box.read(WORKFLOW_PATH)
    events = sorted(ci_floor_check.workflow_events(workflow))
    head = re.search(r"^on:\n(?:[ \t]+\S.*\n)+", workflow, re.M)
    if head is None or not events:
        raise AssertionError(
            "the workflow declares no `on:` block this probe can rewrite as a "
            "sequence, so it would mutate nothing.")
    box.substitute(WORKFLOW_PATH, head.group(0),
                   "on:\n" + "".join(f"  - {event}\n" for event in events))


def _reorder_the_runner_exclusion_list(box: Sandbox) -> None:
    """Rewrite the runner's exclusion list in a different order, same names.

    The accept direction. The two lists are a SET written twice, so a check
    that compared them as text would refuse a reordering that changes nothing,
    and this repository has already paid once for a positional read of a Cargo
    entry (probe `pins.table-form`).
    """
    _, names = _runner_exclusion_list(box)
    if len(names) < 2:
        raise AssertionError("the runner excludes fewer than two gates, so "
                             "there is no order to change")
    box.substitute("bin/ocelli.sh", f"in {'|'.join(names)})",
                   f"in {'|'.join(reversed(names))})")


# ---------------------------------------------------------------------------
# The harness's own inverted success, which nothing watched until the seventh
# pass. `scripts/guard_probe.py`'s docstring calls a probe whose guard exits 0
# "a FAILURE OF THE HARNESS, not a pass", and that sentence was carried by two
# `problems.append(message)` statements no probe reached. Measured: deleting
# the first of them and returning `"pass"` instead left `entry_sites` at 19,
# the census at exit 0 over "566 refusal(s), all claimed", `--self-test` at 0
# with 10 properties, `--profile floor` at 0 with 106 probes red and the unit
# suite at 49. The whole `guards` gate was ALL GREEN with the single mechanism
# that gives every probe result its meaning removed.
# ---------------------------------------------------------------------------


# The signature every guard script in `scripts/` writes. The state below
# replaces the first statement of `main` rather than the top of the file, and
# that is deliberate: several probe builders IMPORT the guard they aim at to
# choose their input, and a `sys.exit(0)` at module scope would take those
# builders down with it and turn a HARNESS report into an `error` report, which
# is red for the wrong reason.
GUARD_MAIN = "def main() -> int:"


def _a_probe_over_a_single_script(box: Sandbox) -> tuple[str, str]:
    """A floor probe whose whole guard is one `python3 scripts/<name>.py`.

    Selected for the property rather than named, because the property is what
    the state below needs: a guard that can be made to stop refusing by one
    edit to one file, and a probe whose declared reason for running it is that
    it refuses. A named probe would go stale the day it moved, and this
    catalogue has already paid for a probe whose discrimination rested on an
    accident of ordering.

    `control is None` matters. The state this feeds neuters the guard, so the
    control has to be the same invoke against the unmutated sandbox: it must be
    the run that PASSES on a healthy copy, or the harness's refusal would be
    read as the control's rather than as the probe's.
    """
    for guard in GUARDS:
        if not guard.file.startswith("scripts/") \
                or not guard.file.endswith(".py"):
            continue
        for probe in guard.probes:
            if probe.polarity != "refuse" or probe.defect:
                continue
            if probe.mutate is None or probe.control is not None:
                continue
            if probe.profile != "floor" or probe.needs != "none":
                continue
            if probe.invoke.key != f"python3 {guard.file}":
                continue
            if GUARD_MAIN not in box.read(guard.file):
                continue
            return guard.file, probe.id
    raise AssertionError(
        "no floor probe in this catalogue drives a guard that is one "
        "`python3 scripts/<name>.py` with a `main()` this builder can neuter, "
        "so the state this probe is about cannot be built and it would report "
        "the harness healthy without having tested it.")


def _a_guard_that_refuses_nothing(box: Sandbox) -> None:
    """Make the guard one catalogue probe aims at exit 0 on every input.

    This is the inverted-success rule's own rejected state, and the harness has
    to REPORT it rather than counting the probe as green. Nothing built it
    until the seventh pass, so `probe-runner` carried one probe, an accept
    probe on `--self-test`, for nineteen refusal sites.

    The guard still runs, still imports, and still prints its own OK line's
    absence, which is what makes this the shape a real regression takes: a
    check rewritten until it no longer detects anything is a check that exits
    0, not one that crashes.
    """
    guard_file, _ = _a_probe_over_a_single_script(box)
    box.substitute(
        guard_file, GUARD_MAIN,
        f"{GUARD_MAIN}\n    return 0  # planted: a guard that refuses nothing")


def _the_harness_must_refuse_a_guard_that_refuses_nothing(
        box: Sandbox) -> "subprocess.CompletedProcess[str]":
    """`guard_probe.py --only <the neutered guard's probe>`, status INVERTED.

    The inversion is the whole reason this probe discriminates, and it took a
    measurement to establish. The obvious form is a `refuse` probe: neuter a
    guard, run the harness, require a non-zero status. MEASURED in the S03
    review's seventh pass with the defect planted, the append at `run_probe`'s
    refuse branch deleted and `"pass"` returned instead: the inner harness
    exits 0, the OUTER harness reads that through the same deleted branch, and
    the probe prints `red` and exits 0. A probe cannot report a refusal through
    the refusal it is watching.

    `run_probe` has two such branches, one per polarity, and they are two
    refusal sites rather than one since `scripts/guards/discover.py` stopped
    identifying a refusal by the local variable its message was built in. So
    this probe is declared `accept` over the inverted status, and its own
    failure therefore travels through the OTHER branch, the one for a guard
    that refused a legitimate state. With the defect planted the outer harness
    reports HARNESS at "expected the guard to ACCEPT and it exited 1".

    The id is resolved from the catalogue at run time rather than written into
    the invoke's key, for the same reason the builder resolves the file that
    way.
    """
    _, probe_id = _a_probe_over_a_single_script(box)
    done = box.run(["python3", "scripts/guard_probe.py", "--only", probe_id])
    return subprocess.CompletedProcess(
        done.args, 0 if done.returncode != 0 else 1, done.stdout, done.stderr)


HARNESS_OVER_ONE_PROBE = Invoke(
    key="guard_probe --only <a probe whose guard is one script>, inverted",
    run=_the_harness_must_refuse_a_guard_that_refuses_nothing)


def _example_dev_silent_helper(box: Sandbox) -> None:
    """The helper never prints a URL, and the wait is one tenth of a second.

    F-191's plan says `npm run dev` starts Vite only beside a helper that
    prints its base URL. The rejected state is that print never arriving.
    Cargo and the binary are stubbed because a sandbox has no build cache,
    and the loop bound is lowered so the probe does not sleep for ten
    seconds. The product script is unchanged.
    """
    box.substitute(
        "bin/example-dev.sh",
        "cargo build -p ocelli-example-server",
        "true")
    box.substitute(
        "bin/example-dev.sh",
        '"$root/target/debug/ocelli-example-server" >"$url_file" &',
        'sleep 30 >"$url_file" &')
    box.substitute(
        "bin/example-dev.sh",
        '[ "$i" -gt 100 ]',
        '[ "$i" -gt 1 ]')


def _example_dev_reaches_a_url(
        box: Sandbox) -> subprocess.CompletedProcess[str]:
    """A helper that prints a URL, with cargo, the binary and Vite stubbed.

    The control has to exit 0. The real script would compile and then start
    Vite, and neither of those is present in a `git ls-files` sandbox.
    """
    box.substitute(
        "bin/example-dev.sh",
        "cargo build -p ocelli-example-server",
        "true")
    box.substitute(
        "bin/example-dev.sh",
        '"$root/target/debug/ocelli-example-server" >"$url_file" &',
        "printf '%s\\n' 'http://127.0.0.1:9' >\"$url_file\" &")
    box.substitute(
        "bin/example-dev.sh",
        "npm run dev -w @ocelli/example-viewer",
        "true")
    return box.run(["bin/example-dev.sh"])


# F-245. The launcher's refusals are probed through its own extracted
# functions rather than a full launcher run, because the deadlines are real
# seconds and the failure states are process states a sandbox CLI cannot
# reach from outside. Each driver carries the tracked launcher's own
# stopOwnedGroup and startOwnedPhase text, sliced from the sandbox copy, so a
# reword of either function changes the slice and the probe follows the
# product. The dead-group control spawns a detached child that has already
# exited, so the pid it names leads no process group and no real signal is
# sent to anyone.

_LAUNCHER_PROBE_IMPORTS = """\
import { spawn } from 'node:child_process'
import { performance } from 'node:perf_hooks'
import { setTimeout as delay } from 'node:timers/promises'
import process from 'node:process'
"""

# A detached child that has already exited. Its pid leads no group, so the
# group probe answers ESRCH, no signal is sent, and stopOwnedGroup settles.
_LAUNCHER_DEAD_GROUP_BODY = """\
const child = spawn(process.execPath, ['-e', 'process.exit(0)'], {
  detached: true
})
await new Promise((resolve) => child.on('exit', resolve))
await stopOwnedGroup(child.pid, 'SIGTERM', Promise.resolve())
console.log('settled')
"""


def _launcher_probe(name: str, body: str) -> Invoke:
    """A driver that calls the launcher's own extracted functions."""
    def run(box: Sandbox) -> subprocess.CompletedProcess[str]:
        source = box.read("bin/folder-viewer-dev.mjs")
        start = source.index("async function stopOwnedGroup")
        end = source.index("async function runPhase")
        box.write(
            f"target/f245-launcher-probe/{name}.mjs",
            _LAUNCHER_PROBE_IMPORTS + source[start:end] + "\n" + body)
        return box.run(["node", f"target/f245-launcher-probe/{name}.mjs"],
                       timeout=120)
    return Invoke(key=f"launcher-probe {name}", run=run)


_LAUNCHER_SETTLE_INVOKE = _launcher_probe(
    "settle", _LAUNCHER_DEAD_GROUP_BODY)
_LAUNCHER_PHASE_SETTLE_INVOKE = _launcher_probe(
    "phase-settle", """\
const phase = startOwnedPhase(process.execPath, ['-e', 'process.exit(0)'], {})
await phase.done
console.log('settled')
""")
_LAUNCHER_INVALID_PID_BODY = """\
try {
  await stopOwnedGroup(process.pid, 'SIGTERM', Promise.resolve())
} catch (error) {
  console.log(error.message)
  process.exit(1)
}
console.log('settled')
"""
_LAUNCHER_INVALID_SIGNAL_BODY = """\
try {
  await stopOwnedGroup(1, 'SIGKILL', Promise.resolve())
} catch (error) {
  console.log(error.message)
  process.exit(1)
}
console.log('settled')
"""
_LAUNCHER_PROBE_FAILED_BODY = """\
const realKill = process.kill.bind(process)
process.kill = (pid, signal) => {
  if (signal === 0) {
    const error = new Error('operation not permitted')
    error.code = 'EPERM'
    throw error
  }
  return realKill(pid, signal)
}
try {
  await stopOwnedGroup(12345, 'SIGTERM', Promise.resolve())
} catch (error) {
  console.log(error.message)
  process.exit(1)
}
console.log('settled')
"""
_LAUNCHER_SIGNAL_FAILED_BODY = """\
process.kill = (pid, signal) => {
  if (signal === 0) return true
  const error = new Error('operation not permitted')
  error.code = 'EPERM'
  throw error
}
try {
  await stopOwnedGroup(12345, 'SIGTERM', Promise.resolve())
} catch (error) {
  console.log(error.message)
  process.exit(1)
}
console.log('settled')
"""
_LAUNCHER_NEVER_SETTLES_BODY = """\
process.kill = () => true
try {
  await stopOwnedGroup(12345, 'SIGTERM', new Promise(() => {}))
} catch (error) {
  console.log(error.message)
  process.exit(1)
}
console.log('settled')
"""
_LAUNCHER_PHASE_FAILED_BODY = """\
process.kill = () => true
const phase = startOwnedPhase(process.execPath, ['-e', 'process.exit(0)'], {})
phase.stop('SIGTERM')
try {
  await phase.done
} catch (error) {
  console.log(error.message)
  process.exit(1)
}
console.log('settled')
"""


# F-218. The snippets call the pure functions on synthetic reports. The GHSA
# ids are fixtures, not the live advisory list, so a moving database cannot
# move a probe. `left-pad` stands in for a closure package that has no row.
_ADVISORY_HEALTHY = """\
import sys
sys.path.insert(0, 'scripts')
import advisory_check as a
report = {"auditReportVersion": 2, "vulnerabilities": {}}
bad, warned = a.audit_problems(report, {"left-pad"}, {}, [])
print("\\n".join(bad))
sys.exit(1 if bad else 0)
"""

_ADVISORY_UNEXCEPTED_HIGH = """\
import sys
sys.path.insert(0, 'scripts')
import advisory_check as a
report = {"auditReportVersion": 2, "vulnerabilities": {
    "left-pad": {"nodes": ["node_modules/left-pad"], "via": [{
        "source": 1,
        "url": "https://github.com/advisories/GHSA-1111-2222-3333",
        "severity": "high", "range": "<1.0.0"}]}}}
versions = {"node_modules/left-pad": "0.0.1"}
bad, warned = a.audit_problems(report, {"left-pad"}, versions, [])
print("\\n".join(bad))
sys.exit(1 if bad else 0)
"""

_ADVISORY_UNEXCEPTED_CRITICAL = """\
import sys
sys.path.insert(0, 'scripts')
import advisory_check as a
report = {"auditReportVersion": 2, "vulnerabilities": {
    "left-pad": {"nodes": ["node_modules/left-pad"], "via": [{
        "source": 1,
        "url": "https://github.com/advisories/GHSA-1111-2222-3333",
        "severity": "critical", "range": "<1.0.0"}]}}}
versions = {"node_modules/left-pad": "0.0.1"}
bad, warned = a.audit_problems(report, {"left-pad"}, versions, [])
print("\\n".join(bad))
sys.exit(1 if bad else 0)
"""

_ADVISORY_NEW = """\
import sys
sys.path.insert(0, 'scripts')
import advisory_check as a
report = {"auditReportVersion": 2, "vulnerabilities": {
    "adm-zip": {"nodes": ["node_modules/adm-zip"], "via": [
        {"source": 1,
         "url": "https://github.com/advisories/GHSA-1111-2222-3333",
         "severity": "high", "range": "<0.6.1"},
        {"source": 2,
         "url": "https://github.com/advisories/GHSA-9999-8888-7777",
         "severity": "high", "range": "<0.6.1"}]}}}
versions = {"node_modules/adm-zip": "0.5.17"}
rows = [{"package": "adm-zip", "version": "0.5.17",
         "advisories": ["GHSA-1111-2222-3333"]}]
bad, warned = a.audit_problems(report, {"adm-zip"}, versions, rows)
print("\\n".join(bad))
sys.exit(1 if bad else 0)
"""

_ADVISORY_STALE = """\
import sys
sys.path.insert(0, 'scripts')
import advisory_check as a
report = {"auditReportVersion": 2, "vulnerabilities": {
    "adm-zip": {"nodes": ["node_modules/adm-zip"], "via": []}}}
versions = {"node_modules/adm-zip": "0.5.17"}
rows = [{"package": "adm-zip", "version": "0.5.17",
         "advisories": ["GHSA-1111-2222-3333"]}]
bad, warned = a.audit_problems(report, {"adm-zip"}, versions, rows)
print("\\n".join(bad))
sys.exit(1 if bad else 0)
"""

_ADVISORY_OUTSIDE = """\
import sys
sys.path.insert(0, 'scripts')
import advisory_check as a
report = {"auditReportVersion": 2, "vulnerabilities": {
    "vite": {"nodes": ["node_modules/vite"], "via": [{
        "source": 1,
        "url": "https://github.com/advisories/GHSA-1111-2222-3333",
        "severity": "high", "range": "<1.0.0"}]}}}
versions = {"node_modules/vite": "7.0.0"}
bad, warned = a.audit_problems(report, {"left-pad"}, versions, [])
if bad or warned:
    print("\\n".join(bad + warned))
    sys.exit(1)
print("OK")
sys.exit(0)
"""

_ADVISORY_MODERATE = """\
import sys
sys.path.insert(0, 'scripts')
import advisory_check as a
report = {"auditReportVersion": 2, "vulnerabilities": {
    "left-pad": {"nodes": ["node_modules/left-pad"], "via": [{
        "source": 1,
        "url": "https://github.com/advisories/GHSA-1111-2222-3333",
        "severity": "moderate", "range": "<1.0.0"}]}}}
versions = {"node_modules/left-pad": "0.0.1"}
bad, warned = a.audit_problems(report, {"left-pad"}, versions, [])
if bad:
    print("\\n".join(bad))
    sys.exit(1)
for warning in warned:
    print("WARN: " + warning)
sys.exit(0)
"""

_ADVISORY_NO_REPORT = """\
import sys
sys.path.insert(0, 'scripts')
import advisory_check as a
bad, warned = a.audit_problems({}, {"left-pad"}, {}, [])
print("\\n".join(bad))
sys.exit(1 if bad else 0)
"""

_ADVISORY_VERSION = """\
import sys
sys.path.insert(0, 'scripts')
import advisory_check as a
report = {"auditReportVersion": 1, "vulnerabilities": {}}
bad, warned = a.audit_problems(report, {"left-pad"}, {}, [])
print("\\n".join(bad))
sys.exit(1 if bad else 0)
"""

_ADVISORY_UNKNOWN = """\
import sys
sys.path.insert(0, 'scripts')
import advisory_check as a
report = {"auditReportVersion": 2, "vulnerabilities": {
    "left-pad": {"nodes": ["node_modules/left-pad"], "via": [{
        "source": 1,
        "url": "https://github.com/advisories/GHSA-1111-2222-3333",
        "severity": "severe", "range": "<1.0.0"}]}}}
versions = {"node_modules/left-pad": "0.0.1"}
bad, warned = a.audit_problems(report, {"left-pad"}, versions, [])
print("\\n".join(bad))
sys.exit(1 if bad else 0)
"""


def _advisory_blank_decided_by(box: Sandbox) -> None:
    """An exception with an empty decider is not a decision."""
    box.substitute(
        "ci/advisories.toml",
        'decided_by = "lead, under the operator\'s delegation of 2026-11-05"',
        'decided_by = ""')


def _advisory_scope_dev_only(box: Sandbox) -> None:
    """dev-only is a licence scope. An advisory row may not use it."""
    box.substitute(
        "ci/advisories.toml",
        'scope = "unreachable"',
        'scope = "dev-only"')


def _advisory_scope_padded(box: Sandbox) -> None:
    """A trailing space is a different spelling and is not the scope."""
    box.substitute(
        "ci/advisories.toml",
        'scope = "unreachable"',
        'scope = "unreachable "')


def _unreachable_trace_snippet(record_entry: bool) -> str:
    """`check_consumer` over a synthetic directory, installer and tsc stubbed.

    The refused run writes a trace that records neither dcmjs build. The
    control writes one that records both. Both are otherwise a healthy
    consumer, so the only refusal is a missing URL. Deleting the
    `unreachable_problems` call inside `check_consumer` leaves the refused
    run with nothing to print.
    """
    line = (
        "file:///tmp/consumer/node_modules/dcmjs/build/dcmjs.es.js\n"
        "file:///tmp/consumer/node_modules/dcmjs/build/dcmjs.js\n"
        if record_entry else
        "file:///tmp/other.js\n")
    return (
        "import json, sys\n"
        "from pathlib import Path\n"
        "from subprocess import CompletedProcess\n"
        "sys.path.insert(0, 'scripts')\n"
        "import package_check as p\n"
        "tsc = p.ROOT / 'node_modules' / 'typescript' / 'bin' / 'tsc'\n"
        "tsc.parent.mkdir(parents=True, exist_ok=True)\n"
        "tsc.write_text('process.exit(0)\\n')\n"
        "def fake_run(cmd, cwd):\n"
        "    cwd = Path(cwd)\n"
        "    if cmd[:2] == ['npm', 'install']:\n"
        "        lock = {'packages': {'node_modules/adm-zip':\n"
        "                {'version': '0.5.17'}}}\n"
        "        (cwd / 'package-lock.json').write_text(json.dumps(lock))\n"
        "        script = cwd / 'node_modules' / 'dcmjs' / 'build' / 'dcmjs.es.js'\n"
        "        script.parent.mkdir(parents=True, exist_ok=True)\n"
        "        script.write_text('export {}\\n')\n"
        "        return CompletedProcess(cmd, 0, '', '')\n"
        "    if cmd[:3] == ['node', '--import', './trace.mjs']:\n"
        f"        (cwd / 'trace-urls.txt').write_text({line!r})\n"
        "        return CompletedProcess(cmd, 0, 'ok\\n', '')\n"
        "    if cmd and cmd[0] == 'node':\n"
        "        return CompletedProcess(cmd, 0, '', '')\n"
        "    return CompletedProcess(cmd, 1, '', 'unexpected command')\n"
        "p.run = fake_run\n"
        "work = p.ROOT / 'probe-unreachable-work'\n"
        "work.mkdir(parents=True, exist_ok=True)\n"
        "bad = p.check_consumer(work, [Path('dummy.tgz')])\n"
        "print('\\n'.join(bad))\n"
        "sys.exit(1 if bad else 0)\n"
    )


_SMOKE_REQUIRES_DCMJS = """\
import sys
sys.path.insert(0, 'scripts')
import package_check as p
bad = p.smoke_wiring_problems(
    'import { VERSION } from "@ocelli/core";\\n', p.TRACE_REGISTER)
print("\\n".join(bad))
sys.exit(1 if bad else 0)
"""

_SMOKE_REGISTER_HOOKS = """\
import sys
sys.path.insert(0, 'scripts')
import package_check as p
bad = p.smoke_wiring_problems(
    p.SMOKE_SCRIPT,
    'import { register } from "node:module";\\nregister("x", "y");\\n')
print("\\n".join(bad))
sys.exit(1 if bad else 0)
"""

_SMOKE_WIRING_HEALTHY = """\
import sys
sys.path.insert(0, 'scripts')
import package_check as p
bad = p.smoke_wiring_problems(p.SMOKE_SCRIPT, p.TRACE_REGISTER)
print("\\n".join(bad))
sys.exit(1 if bad else 0)
"""

# AC4. Four packed names, two packages. A suffix rule on `.test.js` only, or
# a rule that runs for core only, leaves a path unnamed and this exits 0.
_TEST_FILE_TARBALL = """\
import sys
sys.path.insert(0, 'scripts')
import package_check as p
m = {'name': '@ocelli/core', 'version': '0.1.0',
     'exports': {'.': {'import': './dist/index.js'}}}
names = ['package.json', 'README.md', 'LICENSE-MIT',
         'LICENSE-APACHE', 'NOTICE', 'dist/index.js',
         'dist/index.test.js', 'dist/index.test.d.ts',
         'dist/x.spec.js', 'dist/__tests__/a.js']
wanted = ['dist/index.test.js', 'dist/index.test.d.ts',
          'dist/x.spec.js', 'dist/__tests__/a.js']
bad = []
for package in ('core', 'react'):
    bad.extend(p.check_tarball(package, m, names))
print('\\n'.join(bad))
named = all(
    any(path in line and ('@ocelli/' + package) in line for line in bad)
    for package in ('core', 'react')
    for path in wanted)
sys.exit(1 if named else 0)
"""

_TEST_FILE_TARBALL_HEALTHY = """\
import sys
sys.path.insert(0, 'scripts')
import package_check as p
m = {'name': '@ocelli/core', 'version': '0.1.0',
     'exports': {'.': {'import': './dist/index.js'}}}
names = ['package.json', 'README.md', 'LICENSE-MIT',
         'LICENSE-APACHE', 'NOTICE', 'dist/index.js',
         'dist/latest.js', 'dist/contest.d.ts']
bad = p.check_tarball('core', m, names)
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""

# The viewer build check's two states, per the F-266 amendment: every
# fixture passes the raw-byte emitted map and the explicit build base. The
# inputs come from the refusal sentences, a clean-clone build that keeps the
# runtime import and a pkg build that emits its own wasm files with no reach
# at the build machine's absolute path, and not from the regular expressions
# the check uses to read them. F-266 removed the worker's preflight fetch, so
# the healthy shapes import only and the fetched-URL shapes are refusals.
_VIEWER_URL = "/@fs/w/crates/ocelli-wasm/pkg/ocelli_wasm.js"
_VIEWER_ABSENT_BUNDLED = f"""\
import sys
sys.path.insert(0, 'scripts')
from pathlib import Path
import viewer_build_check as v
names = ['assets/core-worker-a1.js', 'assets/index-b2.js',
         'assets/ocelli_wasm-c3.js', 'assets/ocelli_wasm_bg-d4.wasm']
worker = 'import("./ocelli_wasm-c3.js")'
raw = {{'assets/core-worker-a1.js': worker.encode('utf-8'),
       'assets/index-b2.js': b'entry',
       'assets/ocelli_wasm-c3.js': b'glue',
       'assets/ocelli_wasm_bg-d4.wasm': b'\\x00asm\\x01'}}
bad = v.absent_problems(names, raw, '{_VIEWER_URL}', Path('/w'))
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""
_VIEWER_ABSENT_HEALTHY = f"""\
import sys
sys.path.insert(0, 'scripts')
from pathlib import Path
import viewer_build_check as v
names = ['assets/core-worker-a1.js', 'assets/index-b2.js']
worker = 'import("{_VIEWER_URL}")'
raw = {{'assets/core-worker-a1.js': worker.encode('utf-8'),
       'assets/index-b2.js': b'entry'}}
bad = v.absent_problems(names, raw, '{_VIEWER_URL}', Path('/w'))
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""
_VIEWER_PRESENT_EXTERNAL = f"""\
import sys
sys.path.insert(0, 'scripts')
from pathlib import Path
import viewer_build_check as v
names = ['assets/core-worker-a1.js', 'assets/index-b2.js']
worker = 'import("{_VIEWER_URL}")'
raw = {{'assets/core-worker-a1.js': worker.encode('utf-8'),
       'assets/index-b2.js': b'entry'}}
bad = v.present_problems(names, raw, '{_VIEWER_URL}', Path('/w'))
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""
_VIEWER_PRESENT_HEALTHY = f"""\
import sys
sys.path.insert(0, 'scripts')
from pathlib import Path
import viewer_build_check as v
names = ['assets/core-worker-a1.js', 'assets/index-b2.js',
         'assets/ocelli_wasm-c3.js', 'assets/ocelli_wasm_bg-d4.wasm']
worker = 'import("./ocelli_wasm-c3.js")'
raw = {{'assets/core-worker-a1.js': worker.encode('utf-8'),
       'assets/index-b2.js': b'entry',
       'assets/ocelli_wasm-c3.js': b'glue',
       'assets/ocelli_wasm_bg-d4.wasm': b'\\x00asm\\x01'}}
bad = v.present_problems(names, raw, '{_VIEWER_URL}', Path('/w'))
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""
_VIEWER_PRESENT_MISSING_GLUE = f"""\
import sys
sys.path.insert(0, 'scripts')
from pathlib import Path
import viewer_build_check as v
names = ['assets/core-worker-a1.js', 'assets/index-b2.js',
         'assets/ocelli_wasm-c3.js', 'assets/ocelli_wasm_bg-d4.wasm']
worker = 'const booted=true;'
raw = {{'assets/core-worker-a1.js': worker.encode('utf-8'),
       'assets/index-b2.js': b'entry',
       'assets/ocelli_wasm-c3.js': b'glue',
       'assets/ocelli_wasm_bg-d4.wasm': b'\\x00asm\\x01'}}
bad = v.present_problems(names, raw, '{_VIEWER_URL}', Path('/w'))
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""
_VIEWER_PRESENT_FETCH = f"""\
import sys
sys.path.insert(0, 'scripts')
from pathlib import Path
import viewer_build_check as v
names = ['assets/core-worker-a1.js', 'assets/index-b2.js',
         'assets/ocelli_wasm-c3.js', 'assets/ocelli_wasm_bg-d4.wasm']
worker = 'fetch("{_VIEWER_URL}");import("./ocelli_wasm-c3.js")'
raw = {{'assets/core-worker-a1.js': worker.encode('utf-8'),
       'assets/index-b2.js': b'entry',
       'assets/ocelli_wasm-c3.js': b'glue',
       'assets/ocelli_wasm_bg-d4.wasm': b'\\x00asm\\x01'}}
bad = v.present_problems(names, raw, '{_VIEWER_URL}', Path('/w'))
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""


# F-237. The identity is what docs/RELEASE.md item 6 compares to the release
# HEAD, so each way it can lie is its own probe: absent, unparseable,
# valid JSON that is not an object, another version, a build over an
# uncommitted tree, another git SHA, a digest the bytes do not hash to, and a
# module the digest names that is not in the tarball. The unparseable and
# not-an-object inputs share one refusal sentence and get one probe each,
# because deleting either branch leaves the other input crashing instead of
# refusing. The stale-sha input is the cited wrong state, "not a stale
# artefact from a previous build", with correct digests so the SHA is the
# only refusal. Every input that parses records a clean tree, so the dirty
# refusal fires only for the probe that drives it. The control for all of
# them is the matching identity and returns none.
_WASM_IDENTITY_FILES = """\
files = {'dist/ocelli_wasm_bg.wasm': b'\\x00' * 8,
         'dist/decode/ocelli_wasm_bg.wasm': b'\\x00' * 8}
"""

_WASM_IDENTITY_HEALTHY = """\
import hashlib
import json
import sys
sys.path.insert(0, 'scripts')
import package_check as p
digest = hashlib.sha256(b'\\x00' * 8).hexdigest()
build_id = json.dumps({'version': '0.1.0', 'git_sha': '1' * 40,
                       'tree': '2' * 40, 'dirty': False,
                       'modules': {'dist/ocelli_wasm_bg.wasm': digest,
                                   'dist/decode/ocelli_wasm_bg.wasm': digest}}
                      ).encode()
""" + _WASM_IDENTITY_FILES + """bad = p.wasm_identity_problems(build_id, files, '1' * 40, '2' * 40,
                               '0.1.0')
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""

_WASM_IDENTITY_ABSENT = """\
import sys
sys.path.insert(0, 'scripts')
import package_check as p
""" + _WASM_IDENTITY_FILES + """bad = p.wasm_identity_problems(None, files, '1' * 40, '2' * 40,
                               '0.1.0')
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""

_WASM_IDENTITY_PARSE = """\
import sys
sys.path.insert(0, 'scripts')
import package_check as p
""" + _WASM_IDENTITY_FILES + """bad = p.wasm_identity_problems(b'not json', files, '1' * 40,
                               '2' * 40, '0.1.0')
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""

_WASM_IDENTITY_NON_OBJECT = """\
import sys
sys.path.insert(0, 'scripts')
import package_check as p
""" + _WASM_IDENTITY_FILES + """bad = p.wasm_identity_problems(b'[1]', files, '1' * 40, '2' * 40,
                               '0.1.0')
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""

_WASM_IDENTITY_VERSION = """\
import hashlib
import json
import sys
sys.path.insert(0, 'scripts')
import package_check as p
digest = hashlib.sha256(b'\\x00' * 8).hexdigest()
build_id = json.dumps({'version': '0.2.0', 'git_sha': '1' * 40, 'dirty': False,
                       'modules': {'dist/ocelli_wasm_bg.wasm': digest,
                                   'dist/decode/ocelli_wasm_bg.wasm': digest}}
                      ).encode()
""" + _WASM_IDENTITY_FILES + """bad = p.wasm_identity_problems(build_id, files, '1' * 40, '2' * 40,
                               '0.1.0')
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""

_WASM_IDENTITY_STALE = """\
import hashlib
import json
import sys
sys.path.insert(0, 'scripts')
import package_check as p
digest = hashlib.sha256(b'\\x00' * 8).hexdigest()
build_id = json.dumps({'version': '0.1.0', 'git_sha': '0' * 40,
                       'tree': '2' * 40, 'dirty': False,
                       'modules': {'dist/ocelli_wasm_bg.wasm': digest,
                                   'dist/decode/ocelli_wasm_bg.wasm': digest}}
                      ).encode()
""" + _WASM_IDENTITY_FILES + """bad = p.wasm_identity_problems(build_id, files, '1' * 40, '2' * 40,
                               '0.1.0')
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""

_WASM_IDENTITY_DIGEST = """\
import json
import sys
sys.path.insert(0, 'scripts')
import package_check as p
build_id = json.dumps({'version': '0.1.0', 'git_sha': '1' * 40,
                       'tree': '2' * 40, 'dirty': False,
                       'modules': {'dist/ocelli_wasm_bg.wasm': 'a' * 64,
                                   'dist/decode/ocelli_wasm_bg.wasm': 'a' * 64}}
                      ).encode()
""" + _WASM_IDENTITY_FILES + """bad = p.wasm_identity_problems(build_id, files, '1' * 40, '2' * 40,
                               '0.1.0')
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""

_WASM_IDENTITY_MODULE_ABSENT = """\
import hashlib
import json
import sys
sys.path.insert(0, 'scripts')
import package_check as p
digest = hashlib.sha256(b'\\x00' * 8).hexdigest()
build_id = json.dumps({'version': '0.1.0', 'git_sha': '1' * 40,
                       'tree': '2' * 40, 'dirty': False,
                       'modules': {'dist/ocelli_wasm_bg.wasm': digest,
                                   'dist/decode/ocelli_wasm_bg.wasm': digest}}
                      ).encode()
files = {'dist/ocelli_wasm_bg.wasm': b'\\x00' * 8}
bad = p.wasm_identity_problems(build_id, files, '1' * 40, '2' * 40,
                               '0.1.0')
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""

_WASM_IDENTITY_DIRTY = """\
import hashlib
import json
import sys
sys.path.insert(0, 'scripts')
import package_check as p
digest = hashlib.sha256(b'\\x00' * 8).hexdigest()
modules = {'dist/ocelli_wasm_bg.wasm': digest,
           'dist/decode/ocelli_wasm_bg.wasm': digest}
explicit = json.dumps({'version': '0.1.0', 'git_sha': '1' * 40,
                       'tree': '2' * 40, 'dirty': True,
                       'modules': modules}).encode()
absent = json.dumps({'version': '0.1.0', 'git_sha': '1' * 40,
                     'tree': '2' * 40, 'modules': modules}).encode()
""" + _WASM_IDENTITY_FILES + """explicit_bad = p.wasm_identity_problems(explicit, files, '1' * 40,
                                        '2' * 40, '0.1.0')
absent_bad = p.wasm_identity_problems(absent, files, '1' * 40, '2' * 40,
                                      '0.1.0')
print('\\n'.join(explicit_bad + absent_bad))
if not explicit_bad:
    print('a build id with dirty true was accepted')
    sys.exit(0)
if not absent_bad:
    print('a build id with no dirty field was accepted, which fails open')
    sys.exit(0)
sys.exit(1)
"""

_WASM_IDENTITY_TREE = """\
import hashlib
import json
import sys
sys.path.insert(0, 'scripts')
import package_check as p
digest = hashlib.sha256(b'\\x00' * 8).hexdigest()
modules = {'dist/ocelli_wasm_bg.wasm': digest,
           'dist/decode/ocelli_wasm_bg.wasm': digest}
foreign = json.dumps({'version': '0.1.0', 'git_sha': '1' * 40,
                      'tree': '3' * 40, 'dirty': False,
                      'modules': modules}).encode()
absent = json.dumps({'version': '0.1.0', 'git_sha': '1' * 40,
                     'dirty': False, 'modules': modules}).encode()
""" + _WASM_IDENTITY_FILES + """foreign_bad = p.wasm_identity_problems(foreign, files, '1' * 40,
                                      '2' * 40, '0.1.0')
absent_bad = p.wasm_identity_problems(absent, files, '1' * 40, '2' * 40,
                                      '0.1.0')
print('\\n'.join(foreign_bad + absent_bad))
if not foreign_bad:
    print('a build id recording another tree was accepted')
    sys.exit(0)
if not absent_bad:
    print('a build id with no tree field was accepted, which fails open')
    sys.exit(0)
sys.exit(1)
"""

# S2. The whole build id refusal is wired through one call in main(). This
# drives `wasm_identity_from_tarball` over a real tarball against the
# sandbox's own git HEAD and index, so the stale refusal is seen at the end
# of the path a pack takes and not only on the pure inputs above.
_PACKED_IDENTITY_STALE = """\
import hashlib
import io
import json
import pathlib
import subprocess
import sys
import tarfile
sys.path.insert(0, 'scripts')
import package_check as p

module = b'\\x00' * 8
digest = hashlib.sha256(module).hexdigest()
build_id = json.dumps({'version': '0.1.0', 'git_sha': '0' * 40,
                       'tree': '2' * 40, 'dirty': False,
                       'modules': {'dist/ocelli_wasm_bg.wasm': digest,
                                   'dist/decode/ocelli_wasm_bg.wasm': digest}}
                      ).encode()
buffer = io.BytesIO()
with tarfile.open(fileobj=buffer, mode='w') as archive:
    for name, data in (('dist/build-id.json', build_id),
                       ('dist/ocelli_wasm_bg.wasm', module),
                       ('dist/decode/ocelli_wasm_bg.wasm', module)):
        info = tarfile.TarInfo('package/' + name)
        info.size = len(data)
        archive.addfile(info, io.BytesIO(data))
tarball = pathlib.Path('probe-identity.tgz')
tarball.write_bytes(buffer.getvalue())
bad = p.wasm_identity_from_tarball(tarball, '0.1.0')
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""

_PACKED_IDENTITY_CURRENT = """\
import hashlib
import io
import json
import pathlib
import subprocess
import sys
import tarfile
sys.path.insert(0, 'scripts')
import package_check as p

module = b'\\x00' * 8
digest = hashlib.sha256(module).hexdigest()
head = subprocess.run(['git', 'rev-parse', 'HEAD'], capture_output=True,
                      text=True).stdout.strip()
tree = subprocess.run(['git', 'write-tree'], capture_output=True,
                      text=True).stdout.strip()
build_id = json.dumps({'version': '0.1.0', 'git_sha': head, 'tree': tree,
                       'dirty': False,
                       'modules': {'dist/ocelli_wasm_bg.wasm': digest,
                                   'dist/decode/ocelli_wasm_bg.wasm': digest}}
                      ).encode()
buffer = io.BytesIO()
with tarfile.open(fileobj=buffer, mode='w') as archive:
    for name, data in (('dist/build-id.json', build_id),
                       ('dist/ocelli_wasm_bg.wasm', module),
                       ('dist/decode/ocelli_wasm_bg.wasm', module)):
        info = tarfile.TarInfo('package/' + name)
        info.size = len(data)
        archive.addfile(info, io.BytesIO(data))
tarball = pathlib.Path('probe-identity.tgz')
tarball.write_bytes(buffer.getvalue())
bad = p.wasm_identity_from_tarball(tarball, '0.1.0')
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""

# S2's behavioural half. The npm steps are stubbed so `main()` runs its
# packaging loop on synthetic tarballs, the `wasm` one carrying a stale build
# id, and the read refuses unless `main()` itself refuses that tarball. A
# structural read passed under three unwirings the deletion probe never
# planted: the two lines commented out, the call kept with its result
# discarded, and the branch keyed on something other than MODULE_PACKAGE.
# Each of those leaves this read at exit 0, because none of them puts the
# stale refusal in `main()`'s output.
_MAIN_REFUSES_STALE_ID = """\
import contextlib
import hashlib
import io
import json
import pathlib
import subprocess
import sys
import tarfile
sys.path.insert(0, 'scripts')
import package_check as p

MODULE = b'\\x00' * 8
digest = hashlib.sha256(MODULE).hexdigest()
tree = subprocess.run(['git', 'write-tree'], capture_output=True,
                      text=True).stdout.strip()

def names_for(name):
    manifest = json.loads(
        pathlib.Path('packages', name, 'package.json').read_text())
    wanted = ['package.json', 'README.md', 'LICENSE-MIT', 'LICENSE-APACHE',
              'NOTICE']
    for field in ('main', 'types', 'module'):
        if field in manifest:
            wanted.append(manifest[field].removeprefix('./'))
    def walk(node):
        if isinstance(node, str):
            wanted.append(node.removeprefix('./'))
        elif isinstance(node, dict):
            for value in node.values():
                walk(value)
    walk(manifest.get('exports', {}))
    if name == 'wasm':
        wanted += ['dist/ocelli_wasm.js', 'dist/ocelli_wasm_bg.wasm',
                   'dist/decode/ocelli_wasm.js',
                   'dist/decode/ocelli_wasm_bg.wasm',
                   'dist/build-id.json', 'THIRD_PARTY_LICENSES',
                   'THIRD_PARTY_NOTICES']
    return wanted

def fake_tarball_paths(directory):
    if directory.name != 'wasm':
        return pathlib.Path(directory.name + '.tgz'), names_for(directory.name)
    build_id = json.dumps({'version': '0.1.0', 'git_sha': '0' * 40,
                           'tree': tree, 'dirty': False,
                           'modules': {'dist/ocelli_wasm_bg.wasm': digest,
                                       'dist/decode/ocelli_wasm_bg.wasm':
                                           digest}}
                          ).encode()
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode='w') as archive:
        for name, data in (('dist/build-id.json', build_id),
                           ('dist/ocelli_wasm_bg.wasm', MODULE),
                           ('dist/decode/ocelli_wasm_bg.wasm', MODULE)):
            info = tarfile.TarInfo('package/' + name)
            info.size = len(data)
            archive.addfile(info, io.BytesIO(data))
    tarball = pathlib.Path('probe-main-stale.tgz')
    tarball.write_bytes(buffer.getvalue())
    return tarball, names_for('wasm')

real_run = p.run
def fake_run(cmd, cwd):
    if cmd and cmd[0] == 'npm':
        return subprocess.CompletedProcess(cmd, 0, stdout='', stderr='')
    return real_run(cmd, cwd)

p.run = fake_run
p.tarball_paths = fake_tarball_paths
p.check_consumer = lambda work, tarballs: []
pathlib.Path('node_modules').mkdir(exist_ok=True)

buffer = io.StringIO()
with contextlib.redirect_stdout(buffer):
    code = p.main()
out = buffer.getvalue()
print(out)
if 'stale artefact' not in out:
    print('main() did not refuse the stale build id, so the whole build id '
          'refusal is unwired and the gate is green without it')
    sys.exit(0)
sys.exit(1)
"""

# The control: the same stubs over an HONEST build id, so a pass of the probe
# above names the stale id and not the stubbing.
_MAIN_ACCEPTS_HONEST_ID = """\
import contextlib
import hashlib
import io
import json
import pathlib
import subprocess
import sys
import tarfile
sys.path.insert(0, 'scripts')
import package_check as p

MODULE = b'\\x00' * 8
digest = hashlib.sha256(MODULE).hexdigest()
head = subprocess.run(['git', 'rev-parse', 'HEAD'], capture_output=True,
                      text=True).stdout.strip()
tree = subprocess.run(['git', 'write-tree'], capture_output=True,
                      text=True).stdout.strip()

def names_for(name):
    manifest = json.loads(
        pathlib.Path('packages', name, 'package.json').read_text())
    wanted = ['package.json', 'README.md', 'LICENSE-MIT', 'LICENSE-APACHE',
              'NOTICE']
    for field in ('main', 'types', 'module'):
        if field in manifest:
            wanted.append(manifest[field].removeprefix('./'))
    def walk(node):
        if isinstance(node, str):
            wanted.append(node.removeprefix('./'))
        elif isinstance(node, dict):
            for value in node.values():
                walk(value)
    walk(manifest.get('exports', {}))
    if name == 'wasm':
        wanted += ['dist/ocelli_wasm.js', 'dist/ocelli_wasm_bg.wasm',
                   'dist/decode/ocelli_wasm.js',
                   'dist/decode/ocelli_wasm_bg.wasm',
                   'dist/build-id.json', 'THIRD_PARTY_LICENSES',
                   'THIRD_PARTY_NOTICES']
    return wanted

def fake_tarball_paths(directory):
    if directory.name != 'wasm':
        return pathlib.Path(directory.name + '.tgz'), names_for(directory.name)
    build_id = json.dumps({'version': '0.1.0', 'git_sha': head,
                           'tree': tree, 'dirty': False,
                           'modules': {'dist/ocelli_wasm_bg.wasm': digest,
                                       'dist/decode/ocelli_wasm_bg.wasm':
                                           digest}}
                          ).encode()
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode='w') as archive:
        for name, data in (('dist/build-id.json', build_id),
                           ('dist/ocelli_wasm_bg.wasm', MODULE),
                           ('dist/decode/ocelli_wasm_bg.wasm', MODULE)):
            info = tarfile.TarInfo('package/' + name)
            info.size = len(data)
            archive.addfile(info, io.BytesIO(data))
    tarball = pathlib.Path('probe-main-honest.tgz')
    tarball.write_bytes(buffer.getvalue())
    return tarball, names_for('wasm')

real_run = p.run
def fake_run(cmd, cwd):
    if cmd and cmd[0] == 'npm':
        return subprocess.CompletedProcess(cmd, 0, stdout='', stderr='')
    return real_run(cmd, cwd)

p.run = fake_run
p.tarball_paths = fake_tarball_paths
p.check_consumer = lambda work, tarballs: []
pathlib.Path('node_modules').mkdir(exist_ok=True)

buffer = io.StringIO()
with contextlib.redirect_stdout(buffer):
    code = p.main()
out = buffer.getvalue()
print(out)
if code != 0 or 'stale artefact' in out:
    print('main() refused an honest build id, so this probe proves nothing '
          'about the stale one')
    sys.exit(1)
sys.exit(0)
"""

# S3. The two modules share init, ocelli_version and the panic surface, so
# the proof tells them apart only by the render-only export. Deleting that
# assertion from the real smoke text is the state where it cannot.
_SMOKE_WITHOUT_RENDER_PIN = """\
import sys
sys.path.insert(0, 'scripts')
import package_check as p
marker = ('if (typeof wasm.apply_commands !== "function") '
          '{ throw new Error("render module: apply_commands"); }\\n')
smoke = p.SMOKE_SCRIPT.replace(marker, '')
if smoke == p.SMOKE_SCRIPT:
    print('the render-only assertion is not in SMOKE_SCRIPT')
    sys.exit(1)
bad = p.module_surface_problems(smoke, p.CHECK_TS)
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""

_CHECK_TS_WITHOUT_RENDER_PIN = """\
import sys
sys.path.insert(0, 'scripts')
import package_check as p
marker = 'export const renderSurface: unknown = wasmSurface.apply_commands;\\n'
check = p.CHECK_TS.replace(marker, '')
if check == p.CHECK_TS:
    print('the render-only pin is not in CHECK_TS')
    sys.exit(1)
bad = p.module_surface_problems(p.SMOKE_SCRIPT, check)
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""

_MODULE_SURFACE_HEALTHY = """\
import sys
sys.path.insert(0, 'scripts')
import package_check as p
bad = p.module_surface_problems(p.SMOKE_SCRIPT, p.CHECK_TS)
print('\\n'.join(bad))
sys.exit(1 if bad else 0)
"""


def _advisory_unknown_proof(box: Sandbox) -> None:
    """A proof name the packages gate does not run."""
    box.substitute(
        "ci/advisories.toml",
        'proof = "packages-consumer-trace"',
        'proof = "not-a-proof"')


def _advisory_stale_version(box: Sandbox) -> None:
    """A row for a version the published closure no longer installs."""
    box.substitute(
        "ci/advisories.toml",
        'version = "0.5.17"',
        'version = "0.5.16"')


def _advisory_install_script(box: Sandbox) -> None:
    """An install script runs before any import trace can see it."""
    box.substitute(
        "package-lock.json",
        '"node_modules/adm-zip": {\n      "version": "0.5.17",',
        '"node_modules/adm-zip": {\n      "version": "0.5.17",\n'
        '      "hasInstallScript": true,')


def _advisory_shipped_override(box: Sandbox) -> None:
    """A root override of a closure package never reaches a consumer."""
    box.substitute(
        "package.json",
        '"overrides": {\n    "react": "19.2.8",',
        '"overrides": {\n    "adm-zip": "0.6.1",\n    "react": "19.2.8",')


def _advisory_nested_override(box: Sandbox) -> None:
    """The same refusal one object deeper, under the parent package name."""
    box.substitute(
        "package.json",
        '"overrides": {\n    "react": "19.2.8",',
        '"overrides": {\n    "dcmjs": {"adm-zip": "0.6.1"},\n'
        '    "react": "19.2.8",')


# ---------------------------------------------------------------------------
# Step 6 of the native arm
# ---------------------------------------------------------------------------
# A sandbox carries no release build of `ocelli-native`, which is what step 6
# of `bin/ocelli.sh native` links and runs, so the step's refusals are driven
# through the step's own lines, extracted from the sandbox copy of the
# runner, against a stub `cargo` and a stub desktop binary. The stub build
# honours an exported `CARGO_BUILD_TARGET` the way cargo does and prints the
# `compiler-artifact` JSON the step reads. The extraction refuses to match
# nothing, so a reshaped step reaches the harness as an error rather than as
# a green.

# The report an Apple shipped build prints, in `tier_report`'s format
# (`crates/ocelli-native/src/lib.rs`) with the guard's flag set.
_HONEST_APPLE_REPORT = (
    "Tier Cpu, decided by NoAdapter. OCELLI_TIER override: NotRequested.\n"
    "  caps      compute false, max_tex_3d 0, max_buffer 0\n"
    "  adapters  0 seen, device created false, measured tier Some(Cpu)\n"
    "  backends  none compiled for this target\n"
    "  signals   benchmark Unknown, adapter type Unknown, renderer string Unknown\n")

# The same shape without the cause line, which is what the step must refuse.
_APPLE_REPORT_WITHOUT_CAUSE = (
    "Tier Cpu, decided by NoAdapter. OCELLI_TIER override: NotRequested.\n"
    "  caps      compute false, max_tex_3d 0, max_buffer 0\n"
    "  adapters  0 seen, device created false, measured tier Some(Cpu)\n"
    "  signals   benchmark Unknown, adapter type Unknown, renderer string Unknown\n")

# What the same binary prints with `OCELLI_TIER=cpu` exported: the override
# returns from `detect` before the no-backend guard, so no cause line.
_OVERRIDDEN_APPLE_REPORT = (
    "Tier Cpu, decided by Override. OCELLI_TIER override: Applied(Cpu).\n"
    "  caps      compute false, max_tex_3d 0, max_buffer 0\n"
    "  adapters  0 seen, device created false, measured tier None\n"
    "  signals   benchmark Unknown, adapter type Unknown, renderer string Unknown\n")

# A development-style report, what the stub prints when the step must refuse
# an Apple host's report that is not the shipped one. Only the tier line is
# load bearing for the refusal.
_DEV_APPLE_REPORT = (
    "Tier A, decided by Benchmark. OCELLI_TIER override: NotRequested.\n"
    "  adapters  1 seen, device created true, measured tier Some(A)\n")

# A tier line that is not the shipped one over the shipped build's cause
# line. This is the state that triggers the Apple match refusal and no other
# one, so that refusal's own exit is the only non-zero the step can produce
# here.
_WRONG_TIER_APPLE_REPORT = (
    "Tier Cpu, decided by NoDevice. OCELLI_TIER override: NotRequested.\n"
    "  caps      compute false, max_tex_3d 0, max_buffer 0\n"
    "  adapters  0 seen, device created false, measured tier Some(Cpu)\n"
    "  backends  none compiled for this target\n"
    "  signals   benchmark Unknown, adapter type Unknown, renderer string Unknown\n")

_STEP6_SCRIPT = "probe-f238-step6.sh"

# The target triple the ruling's probe exports as `CARGO_BUILD_TARGET`. The
# stub build honours it the way cargo does, writing the artifact under the
# triple directory, and inside the sandbox the string is only ever a
# directory name component, so the host's own triple is not load bearing.
_STEP6_TRIPLE = "aarch64-apple-darwin"

# What the stub desktop binary touches when it runs, under the stub target
# directory. On a silent exit 0 it is the only thing that tells a step that
# ran the binary its build named from one that finished without running
# anything, so the target-triple probe's runner reads it.
_STEP6_MARKER = "named-binary-ran"


def _step6_fragment(box: Sandbox) -> str:
    """Step 6's own lines, from the sandbox copy of `bin/ocelli.sh`.

    From the line after the step's banner through the `esac` that closes its
    host case, so a green run prints nothing and the banner is not counted
    as the step's own output.
    """
    text = box.read("bin/ocelli.sh")
    banner = ('    echo "  6/15 the shipped native build links and its '
              'desktop binary reports"\n')
    try:
        begin = text.index(banner) + len(banner)
        case_line = text.index('    case "$(uname -s)" in', begin)
        end = text.index("\n    esac\n", case_line) + len("\n    esac\n")
    except ValueError as error:
        raise SandboxError(
            "bin/ocelli.sh's native step 6 no longer matches the anchors the "
            "runner probes extract it with. Re-read the step and re-anchor "
            "the probes instead of leaving them running against a fragment "
            "that is not the step.") from error
    return text[begin:end]


def _write_step6_probe(box: Sandbox, *, report: str, exit_code: int,
                       override_report: str | None = None,
                       without_env_u: bool = False,
                       host: str = "Darwin",
                       stale_report: str | None = None,
                       named_desktops: int = 1) -> None:
    """Write the step 6 fragment under its stubs, as one runnable script.

    The stub `cargo` answers `cargo metadata` with a fixed target directory,
    which a step that still derives its path from `target_directory` reads,
    and answers `cargo build` by writing the stub desktop binary, whose
    report and exit code are the probe's input, and, when the build is asked
    for a message format, by printing the `compiler-artifact` JSON lines the
    step reads, naming the path it wrote to. The build honours an exported
    `CARGO_BUILD_TARGET` the way cargo does, writing the artifact under the
    triple directory. The stub desktop binary touches a marker file when it
    runs, which `runner.step6-target-triple-over-a-stale-binary`'s runner
    reads. `override_report` makes the binary answer an exported
    `OCELLI_TIER` the way the real one does, and `without_env_u` drops the
    step's shield so that export reaches it. `stale_report` pre-seeds an
    earlier build's desktop binary at the target directory's
    `release/ocelli-desktop`, printing that report, which is only meaningful
    alongside an exported `CARGO_BUILD_TARGET`, without which a build that
    writes the desktop binary would overwrite it. `named_desktops` is how
    many ocelli-desktop artifacts the build writes and its
    `--message-format` JSON names under the one destination directory:
    0 names no ocelli-desktop executable at all, and 2 names a second
    `ocelli-desktop.wasm` that is not host-runnable, the shape the real
    second target's artifact takes, which is the state
    `runner.step6-two-named-executables` refuses.
    """
    fragment = _step6_fragment(box)
    if without_env_u:
        dropped = fragment.replace("env -u OCELLI_TIER ", "", 1)
        if dropped == fragment:
            raise SandboxError(
                "the step 6 fragment carries no `env -u OCELLI_TIER` to "
                "drop, so the override probe's rejected state cannot be "
                "built.")
        fragment = dropped
    reactive = override_report is not None
    stub = (
        "#!/bin/sh\n"
        "touch \"$F238_STUB_TARGET/" + _STEP6_MARKER + "\"\n"
        + ("if [ -n \"${OCELLI_TIER:-}\" ]; then\n"
           "  printf '%s' \"$F238_STUB_OVERRIDE_REPORT\"\n"
           "else\n"
           "  printf '%s' \"$F238_STUB_REPORT\"\n"
           "fi\n"
           "exit \"$F238_STUB_EXIT\"\n"
           if reactive else
           "printf '%s' \"$F238_STUB_REPORT\"\n"
           "exit \"$F238_STUB_EXIT\"\n")
    )
    artifacts = (
        "{\"reason\":\"compiler-artifact\","
        "\"target\":{\"name\":\"ocelli-server\"},"
        "\"executable\":\"$dest/ocelli-server\"}\n"
        + ("{\"reason\":\"compiler-artifact\","
           "\"target\":{\"name\":\"ocelli-desktop\"},"
           "\"executable\":\"$dest/ocelli-desktop\"}\n"
           if named_desktops >= 1 else "")
        + ("{\"reason\":\"compiler-artifact\","
           "\"target\":{\"name\":\"ocelli-desktop\"},"
           "\"executable\":\"$dest/ocelli-desktop.wasm\"}\n"
           if named_desktops >= 2 else ""))
    script = (
        "# Generated by the guard catalogue's runner probes. The stubs end\n"
        "# at the marker line, and the step's own lines follow, verbatim.\n"
        "set -euo pipefail\n"
        "ROOT=$PWD\n"
        f"uname() {{ echo {host}; }}\n"
        # exported because the stub desktop binary runs as a child process
        # and touches its marker under this directory
        "export F238_STUB_TARGET=\"$PWD/target/f238-step6-stub\"\n"
        f"export F238_STUB_EXIT={exit_code}\n"
        f"export F238_STUB_REPORT='{report}'\n"
        + (f"export F238_STUB_OVERRIDE_REPORT='{override_report}'\n"
           if reactive else "")
        + (f"export F238_STALE_REPORT='{stale_report}'\n"
           "mkdir -p \"$F238_STUB_TARGET/release\"\n"
           "cat > \"$F238_STUB_TARGET/release/ocelli-desktop\" "
           "<<'F238_STALE'\n"
           "#!/bin/sh\n"
           "printf '%s' \"$F238_STALE_REPORT\"\n"
           "exit 0\n"
           "F238_STALE\n"
           "chmod +x \"$F238_STUB_TARGET/release/ocelli-desktop\"\n"
           if stale_report is not None else "")
        + "cargo() {\n"
        "  case \"${1:-}\" in\n"
        "    metadata)\n"
        "      printf '{\"target_directory\":\"%s\"}' \"$F238_STUB_TARGET\" ;;\n"
        "    build)\n"
        "      dest=\"$F238_STUB_TARGET/release\"\n"
        "      if [ -n \"${CARGO_BUILD_TARGET:-}\" ]; then\n"
        "        dest=\"$F238_STUB_TARGET/$CARGO_BUILD_TARGET/release\"\n"
        "      fi\n"
        "      mkdir -p \"$dest\"\n"
        + ("      cat > \"$dest/ocelli-desktop\" <<'F238_STUB'\n"
           f"{stub}"
           "F238_STUB\n"
           "      chmod +x \"$dest/ocelli-desktop\"\n"
           if named_desktops >= 1 else "")
        + ("      printf 'wasm artifact stub, not host-runnable' "
           "> \"$dest/ocelli-desktop.wasm\"\n"
           if named_desktops >= 2 else "")
        + "      case \"$*\" in\n"
        "        *--message-format*)\n"
        "          cat <<F238_JSON\n"
        f"{artifacts}"
        "F238_JSON\n"
        "          ;;\n"
        "      esac ;;\n"
        "    *)\n"
        "      echo \"stub cargo: unexpected subcommand ${1:-}\" >&2\n"
        "      return 1 ;;\n"
        "  esac\n"
        "}\n"
        + fragment)
    box.write(_STEP6_SCRIPT, script)


def _run_step6_probe(box: Sandbox,
                     env: dict[str, str] | None = None,
                     ) -> subprocess.CompletedProcess[str]:
    """Run the generated fragment, with the sandbox as the working directory."""
    return box.run(["bash", _STEP6_SCRIPT], env=env)


def _run_step6_probe_naming_its_binary(
        box: Sandbox) -> subprocess.CompletedProcess[str]:
    """Run the target-triple probe, and observe which binary answered.

    The stub desktop binary touches the marker file when it runs, and the
    step's own lines print nothing on a green run, so on a silent exit 0 the
    marker is the only thing that tells a step that ran the binary its
    build named from one that finished without running anything. A green
    run is annotated with what was observed, which is what the probe's
    `expect` matches, and an exit 0 without the marker is reported as the
    refusal it is.
    """
    done = _run_step6_probe(box, env={"CARGO_BUILD_TARGET": _STEP6_TRIPLE})
    stub_target = box.path / "target" / "f238-step6-stub"
    ran = stub_target / _STEP6_MARKER
    stale = stub_target / "release" / "ocelli-desktop"
    fresh = stub_target / _STEP6_TRIPLE / "release" / "ocelli-desktop"
    if done.returncode == 0:
        # The fixture's own faithfulness, checked on the acceptance path. A
        # stub build that stopped honouring the exported target would
        # overwrite the plant at `release/` and leave this probe green while
        # exercising nothing, which is the quietest way to lose it.
        if not fresh.is_file() or "F238_STALE_REPORT" not in (
                stale.read_text() if stale.is_file() else ""):
            return subprocess.CompletedProcess(
                done.args, 1, done.stdout,
                "FAIL: the stub build did not honour CARGO_BUILD_TARGET, so "
                "the probe's rejected state was never built\n")
    if done.returncode == 0 and not ran.exists():
        return subprocess.CompletedProcess(
            done.args, 1, done.stdout,
            "FAIL: the step exited 0 and the binary its build named never "
            "ran\n")
    if done.returncode == 0:
        return subprocess.CompletedProcess(
            done.args, 0, "the step ran the binary its build named\n",
            done.stderr)
    return done


def _step6_reports_and_exits(box: Sandbox) -> subprocess.CompletedProcess[str]:
    """The shared control: the step against a binary that reports and exits 0."""
    _write_step6_probe(box, report=_HONEST_APPLE_REPORT, exit_code=0)
    return _run_step6_probe(box)


def _step6_override_stays_out(box: Sandbox) -> subprocess.CompletedProcess[str]:
    """The override control: the intact step under the same exported override.

    `env -u` is intact here, so the stub sees no override, prints the
    shipped report and the step exits 0. This is the override probe's
    rejected state with the shield back in place, which is what proves the
    two differ only in the shield.
    """
    _write_step6_probe(box, report=_HONEST_APPLE_REPORT, exit_code=0,
                       override_report=_OVERRIDDEN_APPLE_REPORT)
    return _run_step6_probe(box, env={"OCELLI_TIER": "cpu"})


def _step6_off_apple_report(box: Sandbox) -> subprocess.CompletedProcess[str]:
    """The off-Apple control: the same step against a binary that reports."""
    _write_step6_probe(box, report=_HONEST_APPLE_REPORT, exit_code=0,
                       host="Linux")
    return _run_step6_probe(box)


def _step6_triple_build_names_the_binary(
        box: Sandbox) -> subprocess.CompletedProcess[str]:
    """The no-named-executable probe's control.

    The same exported `CARGO_BUILD_TARGET` and the same earlier build's
    binary at the target directory's `release/ocelli-desktop`, with the
    build writing the desktop binary into the triple directory and its JSON
    naming it. The step must run that one and pass, which is the state the
    probe refuses to let the stale path substitute for.
    """
    _write_step6_probe(box, report=_HONEST_APPLE_REPORT, exit_code=0,
                       stale_report=_HONEST_APPLE_REPORT)
    return _run_step6_probe(box, env={"CARGO_BUILD_TARGET": _STEP6_TRIPLE})


# ---------------------------------------------------------------------------
# The catalogue
# ---------------------------------------------------------------------------

GUARDS: tuple[Guard, ...] = (

    # -- patient data and derived pictures of it ---------------------------
    Guard(
        id="content",
        file="scripts/staged_content_check.py",
        gate="content",
        spec="CLAUDE.md hard rule, and corpus/README.md",
        refuses="Any staged or tracked DICOM, by magic bytes as well as by "
                "suffix and with no allowlist, any picture or buffer derived "
                "from a corpus row, any build artefact, and any oversized "
                "file.",
        claims=("*",),
        probes=(
            Probe("content.dicom-magic", _dicom_at("probe/anon001"),
                  script("python3", "scripts/staged_content_check.py",
                         "--tracked"),
                  "this is DICOM",
                  note="Magic bytes, no suffix. `anon001` is a very normal "
                       "way to receive one."),
            Probe("content.dicom-suffix",
                  _text_at("probe/fake.dcm", "not DICOM at all\n"),
                  script("python3", "scripts/staged_content_check.py",
                         "--tracked"),
                  "this is DICOM",
                  note="The suffix clause. The content is not DICOM and the "
                       "refusal is still correct."),
            Probe("content.no-allowlist",
                  _dicom_at("docs/examples/reference.dcm"),
                  script("python3", "scripts/staged_content_check.py",
                         "--tracked"),
                  "There is no allowlist",
                  note="A path somebody would plausibly want exempted. The "
                       "third clause of the hard rule."),
            Probe("content.oracle-output",
                  _text_at("tools/oracle/out/probe.png", "PNG probe\n"),
                  script("python3", "scripts/staged_content_check.py",
                         "--tracked"),
                  "oracle output"),
            Probe("content.compare-output",
                  _text_at("tools/oracle/compare-out/probe.diff.raw", "raw\n"),
                  script("python3", "scripts/staged_content_check.py",
                         "--tracked"),
                  "comparator output"),
            Probe("content.spike-output",
                  _text_at("tools/spikes/out/probe.j2c", "codestream\n"),
                  script("python3", "scripts/staged_content_check.py",
                         "--tracked"),
                  "spike output"),
            Probe("content.build-artefact",
                  _text_at("packages/core/dist/probe.js", "built\n"),
                  script("python3", "scripts/staged_content_check.py",
                         "--tracked"),
                  "build artefact"),
            Probe("content.size-limit",
                  lambda box: _stage(box, "probe/large.bin",
                                     b"\x01" * (3 * 1024 * 1024)),
                  script("python3", "scripts/staged_content_check.py",
                         "--tracked"),
                  "byte limit"),
        ),
        limit="A missing git listing and an unreadable blob fail closed. "
              "`scripts/tests/test_staged_readers.py` drives both and the "
              "guards gate runs that file, so neither has a catalogue probe "
              "of its own.",
    ),

    # -- HLD 27.2 R5 --------------------------------------------------------
    Guard(
        id="unsafe",
        file="scripts/unsafe_allowlist_check.py",
        gate="unsafe",
        spec="HLD 27.2 R5, `docs/hld/24-agent-code-standards.md`",
        refuses="An `unsafe` keyword in any file other than the two the rule "
                "names, found by a left-to-right Rust tokenizer that reports "
                "it only as a keyword token, so the five shapes F-229's "
                "reviews planted, a char literal holding a quote, the same "
                "escaped, a raw string ending in a backslash, a raw string "
                "holding a quote and a comment holding an unpaired quote, "
                "are refused and never blanked, and a nested block comment "
                "is one comment and not code. It refuses an unterminated "
                "string, raw string or block comment naming the file and the "
                "line the construct starts on, and an allow, expect or warn "
                "of `unsafe_code`, inner or outer, in any tracked Rust file. "
                "Under a vendored package, which is a dependency that "
                "happens to be tracked, it instead refuses a count that has "
                "moved from its record, a vendored package with no record at "
                "all, and a record naming a package that is not in the tree.",
        claims=("*",),
        covered_by=("scripts/tests/test_unsafe_allowlist_check.py, run by the unsafe gate",),
        probes=(
            Probe("unsafe.vendored-count-moved", _unsafe_in_a_vendored_package,
                  script("python3", "scripts/unsafe_allowlist_check.py"),
                  "recorded 104",
                  note="D-22. `vendor/` is NOT excluded. R5's payoff is that a "
                       "device-submission reviewer reads two files, and a "
                       "vendored package carrying unsafe makes that false "
                       "whether it is tracked or resolved from a registry. "
                       "Excluding it would leave R5 passing mechanically while "
                       "its stated purpose was weakened, so the count is "
                       "recorded and moving it is a refusal that lands in the "
                       "diff."),
            Probe("unsafe.vendored-unrecorded",
                  _drop_a_vendored_unsafe_record,
                  script("python3", "scripts/unsafe_allowlist_check.py"),
                  "no recorded count",
                  note="D-22, the direction the ratchet gets wrong if it only "
                       "watches known packages. A vendored package the record "
                       "does not name would otherwise add an audit surface "
                       "nothing reports. The mutation removes the RECORD "
                       "rather than planting a package, because the sandbox is "
                       "a copy of `git ls-files` and an untracked file is "
                       "invisible to the guard."),
            Probe("unsafe.vendored-record-without-a-package",
                  _record_a_vendored_package_that_is_absent,
                  script("python3", "scripts/unsafe_allowlist_check.py"),
                  "is not in the tree",
                  note="D-22. A record nothing reads is not a ratchet, so a "
                       "package that leaves the tree must take its number with "
                       "it rather than leaving a line that reads as coverage."),
            Probe("unsafe.third-file", _unsafe_in_a_third_file,
                  script("python3", "scripts/unsafe_allowlist_check.py"),
                  "`unsafe` outside the allow-list (HLD section 27.2 R5)",
                  note="The probe appends to a crate that is neither of the "
                       "two R5 names. It deliberately does NOT test "
                       "`is_unsafe` or `unsafe` in a doc comment. The "
                       "tokenizer's cases are covered by the unit tests and "
                       "the `unsafe.after-*` probes. A doctest holding "
                       "`unsafe` is refused by rustc through each member "
                       "library root's "
                       "`#![doc(test(attr(forbid(unsafe_code))))]`, which "
                       "the lint policy check refuses the absence of and "
                       "`lint-policy.doctest-forbid-removed` probes, and "
                       "the scanner reads doc text as comment text. "
                       "The fragment is the refusal HEADER and not the bare "
                       "words `outside the allow-list`, which the guard's OK "
                       "line also contains: with an accept probe that would "
                       "have been a false green, and here it was kept from "
                       "mattering only by the exit-status check running "
                       "first."),
            Probe("unsafe.after-quote-char", None,
                  _tokenizer_snippet(
                      "tokenizer, quote char literal",
                      "pub const QUOTE: char = '\"';\n"
                      "pub unsafe fn planted() {}\n"
                      "pub const AFTER: &str = \"next\";\n", 2),
                  "`unsafe` outside the allow-list",
                  level=1,
                  control=_tokenizer_snippet(
                      "tokenizer, quote char literal, clean",
                      "pub const QUOTE: char = '\"';\n"
                      "pub fn clean() {}\n"
                      "pub const AFTER: &str = \"next\";\n", 2),
                  note="Trigger 1 of F-229's pass 8. A char literal holding "
                       "a double quote, and the STRING regex opened a false "
                       "match there and closed it at the next literal, "
                       "blanking the block. The rejected fix was another "
                       "pattern while keeping the three regexes.",
                  ),
            Probe("unsafe.after-escaped-quote-char", None,
                  _tokenizer_snippet(
                      "tokenizer, escaped quote char literal",
                      "pub const ESCAPED: char = '\\\"';\n"
                      "pub unsafe fn planted() {}\n"
                      "pub const AFTER: &str = \"next\";\n", 2),
                  "`unsafe` outside the allow-list",
                  level=1,
                  control=_tokenizer_snippet(
                      "tokenizer, escaped quote char literal, clean",
                      "pub const ESCAPED: char = '\\\"';\n"
                      "pub fn clean() {}\n"
                      "pub const AFTER: &str = \"next\";\n", 2),
                  note="Trigger 2, the escaped spelling of trigger 1. The "
                       "backslash sits before the quote the regex matched, so "
                       "it changed nothing about what was blanked."),
            Probe("unsafe.after-raw-backslash", None,
                  _tokenizer_snippet(
                      "tokenizer, raw string ending in a backslash",
                      "pub const RAW: &str = r\"a\\\";\n"
                      "pub unsafe fn planted() {}\n"
                      "pub const AFTER: &str = \"next\";\n", 2),
                  "`unsafe` outside the allow-list",
                  level=1,
                  control=_tokenizer_snippet(
                      "tokenizer, raw string ending in a backslash, clean",
                      "pub const RAW: &str = r\"a\\\";\n"
                      "pub fn clean() {}\n"
                      "pub const AFTER: &str = \"next\";\n", 2),
                  note="Trigger 3. `r\"a\\\"` is a COMPLETE raw string "
                       "holding a backslash. Treating the backslash as an "
                       "escape inside a raw string runs past the closing "
                       "quote, which is the wrong implementation the plan "
                       "names for this row."),
            Probe("unsafe.after-raw-quote", None,
                  _tokenizer_snippet(
                      "tokenizer, raw string holding a quote",
                      "pub const RAW: &str = r#\"a \" b\"#;\n"
                      "pub unsafe fn planted() {}\n"
                      "pub const AFTER: &str = \"next\";\n", 2),
                  "`unsafe` outside the allow-list",
                  level=1,
                  control=_tokenizer_snippet(
                      "tokenizer, raw string holding a quote, clean",
                      "pub const RAW: &str = r#\"a \" b\"#;\n"
                      "pub fn clean() {}\n"
                      "pub const AFTER: &str = \"next\";\n", 2),
                  note="Trigger 4. The hash count is part of the delimiter, "
                       "and `br##\"x \"# y\"##` is the byte form with two. A "
                       "rule with a fixed hash count mis-closes both, which "
                       "is the wrong implementation the plan names."),
            Probe("unsafe.after-comment-quote", None,
                  _tokenizer_snippet(
                      "tokenizer, line comment holding a quote",
                      "// say \"\n"
                      "pub unsafe fn planted() {}\n"
                      "pub const AFTER: &str = \"next\";\n", 2),
                  "`unsafe` outside the allow-list",
                  level=1,
                  control=_tokenizer_snippet(
                      "tokenizer, line comment holding a quote, clean",
                      "// say \"\n"
                      "pub fn clean() {}\n"
                      "pub const AFTER: &str = \"next\";\n", 2),
                  note="Trigger 5. The regexes stripped strings BEFORE line "
                       "comments, so an unpaired quote in `//` or `///` text "
                       "opened a false string into the code below it. The "
                       "wrong implementation is any order that strips strings "
                       "first, which a tokenizer has no order to get wrong."),
            Probe("unsafe.weakening-attribute", None,
                  _weakening_snippet(
                      "tokenizer, allow of unsafe_code",
                      "#![allow(unsafe_code)]\npub fn clean() {}\n"),
                  "lowered by an allow, expect or warn attribute",
                  level=1,
                  control=_weakening_snippet(
                      "tokenizer, allow of dead_code",
                      "#![allow(dead_code)]\npub fn clean() {}\n"),
                  note="F-232's second refusal. The workspace table is "
                       "forbid, so rustc refuses an allow, an expect or a "
                       "warn of `unsafe_code` as well. This half keeps the "
                       "trybuild files honest, which no lint table reaches. "
                       "The vendored packages are audited by their recorded "
                       "counts, and an allow inside one lowers nothing "
                       "because no lint table reaches them."),
        ),
    ),

    # -- voice --------------------------------------------------------------
    Guard(
        id="prose",
        file="scripts/prose_check.py",
        gate="prose",
        spec="CLAUDE.md, no em-dash and no prose semicolon in tracked prose",
        refuses="An em-dash or a prose semicolon in the operator-facing prose "
                "this project writes, and in a commit message.",
        claims=("*",),
        probes=(
            Probe("prose.em-dash", _prose_em_dash,
                  script("python3", "scripts/prose_check.py"), "em-dash"),
            Probe("prose.semicolon", _prose_semicolon,
                  script("python3", "scripts/prose_check.py"),
                  "semicolon in prose"),
            Probe("prose.commit-message", _prose_commit_message,
                  script("python3", "scripts/prose_check.py", "--commit-msg",
                         "probe-message.txt"),
                  "semicolon in prose",
                  note="The commit-message path is a different reader over "
                       "the same rules, and .githooks/commit-msg is the only "
                       "thing that calls it."),
        ),
        limit="A missing git listing and an unreadable blob fail closed. "
              "`scripts/tests/test_staged_readers.py` drives both and the "
              "guards gate runs that file, so neither has a catalogue probe "
              "of its own.",
    ),

    # -- the deviation register --------------------------------------------
    Guard(
        id="deviations",
        file="scripts/deviation_check.py",
        gate="deviations",
        spec="HLD Part II opening, and `docs/hld/DEVIATIONS.md`",
        refuses="A plan or review citing a deviation the register does not "
                "carry, and a register row whose claim about Cargo.toml has "
                "stopped being true.",
        claims=("*",),
        probes=(
            Probe("deviations.undeclared-citation",
                  _undeclared_deviation_citation,
                  script("python3", "scripts/deviation_check.py"),
                  "which is not a row",
                  note="The token is read from the register at probe time, "
                       "which is the only place it is safe to write one. A "
                       "design plan carrying an undeclared token is refused "
                       "by this very guard."),
            Probe("deviations.stale-d01",
                  lambda box: box.substitute("Cargo.toml",
                                             'rust-version = "1.97.1"',
                                             'rust-version = "1.90.0"'),
                  script("python3", "scripts/deviation_check.py"),
                  "records rust-version 1.97.1"),
            Probe("deviations.stale-resolver",
                  lambda box: box.substitute("Cargo.toml", 'resolver = "3"',
                                             'resolver = "2"'),
                  script("python3", "scripts/deviation_check.py"),
                  "records resolver 3"),
        ),
    ),

    # -- licences ------------------------------------------------------------
    Guard(
        id="licences",
        file="scripts/licence_check.py",
        gate="licences licences-wheels",
        spec="F-217, F-220 and SPDX 2.3 Annex D",
        refuses="A dependency whose licence is not on the one allowlist, "
                "an exception or a file waiver that is stale, incomplete, "
                "out of scope or in a published runtime closure, a lead "
                "file waiver whose licence is not an allowlisted expression, "
                "an operator file waiver whose licence is not a parseable "
                "expression, a Python package with no recorded row, a bundled "
                "wheel file that carries a copyleft marker or an unrecorded "
                "library, a third-party notice that drifts, and a holder or "
                "manifest SPDX line that drifts. A shipped binary notice that "
                "is absent or drifts from the lockfile, a pinned notice byte "
                "that does not match its digest, a toolchain channel that "
                "does not match the pinned standard library notice, and an "
                "expression-only crate with no pinned text are refused as well. "
                "A pinned template that names another project's holder, an "
                "unfilled placeholder in the generated notice, a crate with "
                "no packaged file and no recorded upstream notice, an "
                "expression with no allowlisted licence, a licence path that "
                "leaves the crate root, an absent licence file, a crate with "
                "no file and no expression, a --write of any section "
                "other than binaries, and a crate pin whose URL commit "
                "differs from the package's published commit are refused "
                "as well.",
        claims=("*",),
        probes=(
            Probe("licences.npm-copyleft", _plant_npm_copyleft,
                  script("python3", "scripts/licence_check.py", "npm"),
                  "GPL-3.0-only",
                  note="The same entry is planted in each of the three "
                       "lockfiles."),
            Probe("licences.npm-undeclared", _plant_npm_undeclared,
                  script("python3", "scripts/licence_check.py", "npm"),
                  "has no licence and no exception"),
            Probe("licences.exception-stale", _plant_stale_exception,
                  script("python3", "scripts/licence_check.py", "npm"),
                  "stale exception"),
            Probe("licences.exception-shipped", _plant_shipped_exception,
                  script("python3", "scripts/licence_check.py", "npm"),
                  "published runtime closure",
                  note="dcmjs is in the published runtime closure. Scope "
                       "dev-only does not waive that."),
            Probe("licences.scope-dev-only", _dev_only_caniuse,
                  script("python3", "scripts/licence_check.py", "npm"),
                  "is false for tools/oracle/package-lock.json",
                  note="caniuse-lite stays in the oracle lock. dev-only "
                       "does not hold for that copy."),
            Probe("licences.scope-nowhere", _tool_scope_holds_nowhere,
                  script("python3", "scripts/licence_check.py", "npm"),
                  "holds for no lockfile",
                  note="The oracle copy is removed, so tool holds nowhere. "
                       "dev-only still holds for the root dev entry, and "
                       "that is why this plant does not also say the scope "
                       "is false."),
            Probe("licences.waiver-decided-by", _waiver_missing_decided_by,
                  script("python3", "scripts/licence_check.py", "python"),
                  "is missing decided_by"),
            Probe("licences.waiver-scope", _waiver_scope_prod,
                  script("python3", "scripts/licence_check.py", "python"),
                  "scope 'prod'"),
            Probe("licences.waiver-stale", _stale_lzf_waiver,
                  script("python3", "scripts/licence_check.py", "python"),
                  "stale licence file"),
            Probe("licences.waiver-placeholder", _claim_licence_on_empty_file,
                  script("python3", "scripts/licence_check.py", "python"),
                  "is valid only on an empty file"),
            Probe("licences.waiver-lead-copyleft", _lead_waiver_names_copyleft,
                  script("python3", "scripts/licence_check.py", "python"),
                  "allowlisted expression a lead may waive",
                  note="et-xmlfile is a lead waiver of an allowlisted text. "
                       "GPL-3.0-only is on no allowlist, so the lead may not "
                       "record it. An operator row may."),
            Probe("licences.waiver-operator-expression",
                  _operator_waiver_unparseable,
                  script("python3", "scripts/licence_check.py", "python"),
                  "is not a parseable SPDX expression",
                  note="The operator may name a copyleft licence. The value "
                       "still has to parse as an SPDX expression, or be the "
                       "placeholder."),
            Probe("licences.python-unrecorded", _rename_python_row,
                  script("python3", "scripts/licence_check.py", "python"),
                  "has no licence row"),
            Probe("licences.python-copyleft", _copyleft_python_row,
                  script("python3", "scripts/licence_check.py", "python"),
                  "is not allowed"),
            Probe("licences.notice-drift", _drift_notice,
                  script("python3", "scripts/licence_check.py", "notices"),
                  "sha256"),
            Probe("licences.holder-drift", _drift_holder,
                  script("python3", "scripts/licence_check.py", "holder"),
                  "does not name Tensorbee Limited"),
            Probe("licences.manifest-spdx", _narrow_manifest_spdx,
                  script("python3", "scripts/licence_check.py", "holder"),
                  "expected MIT OR Apache-2.0"),
            Probe("licences.rust-copyleft", _copyleft_openjph,
                  script("python3", "scripts/licence_check.py", "rust"),
                  "openjph-core",
                  needs="cargo", profile="deep",
                  note="The vendor manifest is part of the graph. A "
                       "registry-only reader would stay green."),
            Probe("licences.rust-disjunction", _disjoin_openjph,
                  script("python3", "scripts/licence_check.py", "rust"),
                  "OK: licence check",
                  needs="cargo", profile="deep", polarity="accept",
                  note="MIT OR a copyleft identifier is satisfied by MIT. "
                       "A token scan would refuse it."),
            Probe(
                "licences.wheel-marker", None,
                python_snippet(
                    "installed_problems, marker",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "bad = l.synthetic_installed_problems('marker')\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                "copyleft marker",
                level=1,
                control=python_snippet(
                    "installed_problems, clean marker",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "bad = l.synthetic_installed_problems('clean')\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n")),
            Probe(
                "licences.wheel-library", None,
                python_snippet(
                    "installed_problems, library",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "bad = l.synthetic_installed_problems('library')\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                "is not on the recorded list",
                level=1,
                control=python_snippet(
                    "installed_problems, clean library",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "bad = l.synthetic_installed_problems('clean')\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n")),
            Probe(
                "licences.wheel-platform", None,
                python_snippet(
                    "installed_problems, platform",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "bad = l.synthetic_installed_problems('platform')\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                "no recorded bundled-library list",
                level=1,
                control=python_snippet(
                    "installed_problems, clean platform",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "bad = l.synthetic_installed_problems('clean')\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n")),
            Probe(
                "licences.binaries-no-text", None,
                python_snippet(
                    "licence_check.render_notices, no pinned text",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "crate = l.CrateNotice(\n"
                    "    name='probe-crate', version='0.0.0', source='crates.io',\n"
                    "    expression='BSD-3-Clause', authors=('Ann <ann@example.com>',),\n"
                    "    files=())\n"
                    "pins = {'mit': b'MIT-STANDARD\\nCopyright (c) <copyright-holder>\\n'}\n"
                    "allow = {'mit', 'bsd-3-clause'}\n"
                    "try:\n"
                    "    l.render_notices([crate], pins, b'<std>', '1.97.1', allow)\n"
                    "    sys.exit(0)\n"
                    "except l.BinariesError as exc:\n"
                    "    print(exc)\n"
                    "    sys.exit(1)\n"),
                "has no pinned text for BSD-3-Clause",
                level=1,
                control=python_snippet(
                    "licence_check.render_notices, MIT pin",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "crate = l.CrateNotice(\n"
                    "    name='probe-crate', version='0.0.0', source='crates.io',\n"
                    "    expression='MIT', authors=('Ann <ann@example.com>',),\n"
                    "    files=())\n"
                    "pins = {'mit': b'MIT-STANDARD\\nCopyright (c) <copyright-holder>\\n'}\n"
                    "allow = {'mit', 'bsd-3-clause'}\n"
                    "l.render_notices([crate], pins, b'<std>', '1.97.1', allow)\n"
                    "sys.exit(0)\n"),
                note="Level 1. BSD-3-Clause is allowlisted and has no pinned "
                     "text, and the crate ships no licence file. The MIT pin "
                     "carries the copyright marker so the holder check is not "
                     "what refuses. The control renders MIT against that pin "
                     "and exits 0. Neither call runs cargo."),
            Probe(
                "licences.binaries-pin",
                lambda box: box.append("ci/notices/spdx/MIT.txt", "\n"),
                script("python3", "scripts/licence_check.py", "binaries"),
                "sha256 is",
                needs="cargo", profile="deep",
                note="One extra newline in ci/notices/spdx/MIT.txt. binaries "
                     "refuses on the digest. The check is the binaries entry "
                     "point. Dropping pinned_digest_problems from "
                     "binaries_problems leaves this probe exiting 1. The "
                     "harness reports \"got the exit status it wanted, but "
                     "not at the declared refusal: nothing in the output "
                     "contains 'sha256 is'. A run that went the right way "
                     "for another reason proves nothing about this guard.\" "
                     "The guard output is \"FAIL: licence check\" and "
                     "\"THIRD_PARTY_LICENSES does not match the lockfile\"."),
            Probe(
                "licences.binaries-elect", None,
                python_snippet(
                    "licence_check.elect_terms, no allowlisted disjunct",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "try:\n"
                    "    l.elect_terms('GPL-3.0-only', {'mit'})\n"
                    "    sys.exit(0)\n"
                    "except l.BinariesError as exc:\n"
                    "    print(exc)\n"
                    "    sys.exit(1)\n"),
                "has no allowlisted licence",
                level=1,
                control=python_snippet(
                    "licence_check.elect_terms, MIT",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "l.elect_terms('MIT', {'mit'})\n"
                    "sys.exit(0)\n"),
                note="Level 1. GPL-3.0-only is not on the probe allowlist. "
                     "The control elects MIT and exits 0."),
            Probe(
                "licences.binaries-escape", None,
                python_snippet(
                    "licence_check.collect_licence_files, escape",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "from pathlib import Path\n"
                    "try:\n"
                    "    l.collect_licence_files(Path('.'), '../secret')\n"
                    "    sys.exit(0)\n"
                    "except l.BinariesError as exc:\n"
                    "    print(exc)\n"
                    "    sys.exit(1)\n"),
                "escapes the crate root",
                level=1,
                control=python_snippet(
                    "licence_check.collect_licence_files, no named file",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "from pathlib import Path\n"
                    "l.collect_licence_files(Path('.'), None)\n"
                    "sys.exit(0)\n"),
                note="Level 1. The named path contains '..'. The control "
                     "scans the sandbox root and names no extra file."),
            Probe(
                "licences.binaries-absent", None,
                python_snippet(
                    "licence_check.collect_licence_files, absent",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "from pathlib import Path\n"
                    "try:\n"
                    "    l.collect_licence_files(Path('.'), 'MISSING-LICENCE.txt')\n"
                    "    sys.exit(0)\n"
                    "except l.BinariesError as exc:\n"
                    "    print(exc)\n"
                    "    sys.exit(1)\n"),
                "is absent",
                level=1,
                control=python_snippet(
                    "licence_check.collect_licence_files, absent control",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "from pathlib import Path\n"
                    "l.collect_licence_files(Path('.'), None)\n"
                    "sys.exit(0)\n"),
                note="Level 1. The named file is not in the crate root. The "
                     "control names no extra file."),
            Probe(
                "licences.binaries-no-expression", None,
                python_snippet(
                    "licence_check.render_notices, no expression",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "crate = l.CrateNotice(\n"
                    "    name='probe-crate', version='0.0.0', source='crates.io',\n"
                    "    expression='', authors=(), files=())\n"
                    "pins = {'mit': b'Copyright (c) <copyright-holder>\\n'}\n"
                    "try:\n"
                    "    l.render_notices([crate], pins, b'<std>', '1.97.1', {'mit'})\n"
                    "    sys.exit(0)\n"
                    "except l.BinariesError as exc:\n"
                    "    print(exc)\n"
                    "    sys.exit(1)\n"),
                "has no licence file and no licence expression",
                level=1,
                control=python_snippet(
                    "licence_check.render_notices, expression control",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "crate = l.CrateNotice(\n"
                    "    name='probe-crate', version='0.0.0', source='crates.io',\n"
                    "    expression='MIT', authors=('Ann <ann@example.com>',),\n"
                    "    files=())\n"
                    "pins = {'mit': b'Copyright (c) <copyright-holder>\\n'}\n"
                    "l.render_notices([crate], pins, b'<std>', '1.97.1', {'mit'})\n"
                    "sys.exit(0)\n"),
                note="Level 1. Empty files and an empty expression. The "
                     "control renders MIT against a marked pin."),
            Probe(
                "licences.binaries-write-section", None,
                python_snippet(
                    "licence_check.main, write holder",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "sys.exit(l.main(['--write', 'holder']))\n"),
                "--write regenerates the binaries section only",
                level=1,
                control=python_snippet(
                    "licence_check.main, holder",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "sys.exit(l.main(['holder']))\n"),
                note="Level 1. --write is the binaries regenerator. holder "
                     "is a check section. The control runs that check."),
            Probe(
                "licences.binaries-foreign-holder", None,
                python_snippet(
                    "licence_check.render_notices, foreign holder",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "crate = l.CrateNotice(\n"
                    "    name='probe-crate', version='0.0.0', source='crates.io',\n"
                    "    expression='Zlib', authors=('Ann <ann@example.com>',),\n"
                    "    files=())\n"
                    "pins = {\n"
                    "    'zlib': b'Copyright (C) 1995 Jean-loup Gailly\\n',\n"
                    "    'mit': b'Copyright (c) <copyright-holder>\\n',\n"
                    "}\n"
                    "try:\n"
                    "    l.render_notices([crate], pins, b'<std>', '1.97.1', {'zlib'})\n"
                    "    sys.exit(0)\n"
                    "except l.BinariesError as exc:\n"
                    "    print(exc)\n"
                    "    sys.exit(1)\n"),
                "names another project's holder",
                level=1,
                control=python_snippet(
                    "licence_check.render_notices, marker holder",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "crate = l.CrateNotice(\n"
                    "    name='probe-crate', version='0.0.0', source='crates.io',\n"
                    "    expression='Zlib', authors=('Ann <ann@example.com>',),\n"
                    "    files=())\n"
                    "pins = {'zlib': b'Copyright (c) <copyright-holder>\\n'}\n"
                    "l.render_notices([crate], pins, b'<std>', '1.97.1', {'zlib'})\n"
                    "sys.exit(0)\n"),
                note="Level 1. The Zlib pin names a holder that is not the "
                     "marker. The control carries only the marker."),
            Probe(
                "licences.binaries-placeholder", None,
                python_snippet(
                    "licence_check.render_notices, unfilled placeholder",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "crate = l.CrateNotice(\n"
                    "    name='probe-crate', version='0.0.0', source='crates.io',\n"
                    "    expression='MIT', authors=('Ann <ann@example.com>',),\n"
                    "    files=())\n"
                    "pins = {'mit': b'Copyright (c) <copyright-holder>\\nSee [year] [fullname].\\n'}\n"
                    "try:\n"
                    "    l.render_notices([crate], pins, b'<std>', '1.97.1', {'mit'})\n"
                    "    sys.exit(0)\n"
                    "except l.BinariesError as exc:\n"
                    "    print(exc)\n"
                    "    sys.exit(1)\n"),
                "unfilled placeholder",
                level=1,
                control=python_snippet(
                    "licence_check.render_notices, filled marker",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "crate = l.CrateNotice(\n"
                    "    name='probe-crate', version='0.0.0', source='crates.io',\n"
                    "    expression='MIT', authors=('Ann <ann@example.com>',),\n"
                    "    files=())\n"
                    "pins = {'mit': b'Copyright (c) <copyright-holder>\\n'}\n"
                    "l.render_notices([crate], pins, b'<std>', '1.97.1', {'mit'})\n"
                    "sys.exit(0)\n"),
                note="Level 1. The marker is filled and [year] stays in the "
                     "output. The control pin has only the marker."),
            Probe(
                "licences.binaries-no-pin", None,
                python_snippet(
                    "licence_check.crate_from_package, no pin",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "import tempfile\n"
                    "from pathlib import Path\n"
                    "root = Path(tempfile.mkdtemp())\n"
                    "(root / 'Cargo.toml').write_text('x\\n', encoding='utf-8')\n"
                    "try:\n"
                    "    l.crate_from_package({\n"
                    "        'name': 'probe-gap', 'version': '0.0.0',\n"
                    "        'license': 'MIT', 'authors': [],\n"
                    "        'repository': 'https://example.com/probe-gap',\n"
                    "        'manifest_path': str(root / 'Cargo.toml'),\n"
                    "        'source': 'registry+https://github.com/rust-lang/crates.io-index',\n"
                    "    })\n"
                    "    sys.exit(0)\n"
                    "except l.BinariesError as exc:\n"
                    "    print(exc)\n"
                    "    sys.exit(1)\n"),
                "no pinned upstream notice",
                level=1,
                control=python_snippet(
                    "licence_check.crate_from_package, packaged file",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "import tempfile\n"
                    "from pathlib import Path\n"
                    "root = Path(tempfile.mkdtemp())\n"
                    "(root / 'Cargo.toml').write_text('x\\n', encoding='utf-8')\n"
                    "(root / 'LICENSE').write_text('granted\\n', encoding='utf-8')\n"
                    "l.crate_from_package({\n"
                    "    'name': 'probe-ok', 'version': '0.0.0',\n"
                    "    'license': 'MIT', 'authors': ['Ann <ann@example.com>'],\n"
                    "    'repository': 'https://example.com/probe-ok',\n"
                    "    'manifest_path': str(root / 'Cargo.toml'),\n"
                    "    'source': 'registry+https://github.com/rust-lang/crates.io-index',\n"
                    "})\n"
                    "sys.exit(0)\n"),
                note="Level 1. The package has no licence file and sources.toml "
                     "has no pin for it. The control package ships LICENSE."),
            Probe(
                "licences.binaries-published-commit", None,
                python_snippet(
                    "licence_check.published_commit_problems, other commit",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "rows = [{\n"
                    "    'name': 'block2', 'version': '0.6.2',\n"
                    "    'url': 'https://raw.githubusercontent.com/madsmtm/objc2/'\n"
                    "           'eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee/LICENSE.md',\n"
                    "}]\n"
                    "bad = l.published_commit_problems(rows)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                "differs from the published commit",
                level=1,
                control=python_snippet(
                    "licence_check.published_commit_problems, real pins",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "bad = l.published_commit_problems()\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                note="Level 1. The pin URL names a commit that is not block2 "
                     "0.6.2's published sha1. The check reads "
                     ".cargo_vcs_info.json from the registry cache and does "
                     "not use the network. The control checks the crate pins "
                     "in sources.toml. Replacing published_commit_problems "
                     "with a function that returns nothing makes this probe "
                     "exit 0. The harness then reports that the guard it aims "
                     "at did not fire."),
            Probe(
                "licences.binaries-attribution", None,
                python_snippet(
                    "licence_check.attribution_problems, paragraph removed",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "crate = l.CrateNotice(\n"
                    "    name='probe-crate', version='0.0.0', source='crates.io',\n"
                    "    expression='MIT', authors=('Ann <ann@example.com>',),\n"
                    "    files=())\n"
                    "pins = {'mit': b'Copyright (c) <copyright-holder>\\n'}\n"
                    "blob = l.render_notices(\n"
                    "    [crate], pins, b'<std>', '1.97.1', {'mit'})\n"
                    "stripped = blob.replace(l._CC_BY_ATTRIBUTION.encode(), b'')\n"
                    "bad = l.attribution_problems(stripped)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                "attribution paragraph is absent",
                level=1,
                control=python_snippet(
                    "licence_check.attribution_problems, paragraph kept",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "crate = l.CrateNotice(\n"
                    "    name='probe-crate', version='0.0.0', source='crates.io',\n"
                    "    expression='MIT', authors=('Ann <ann@example.com>',),\n"
                    "    files=())\n"
                    "pins = {'mit': b'Copyright (c) <copyright-holder>\\n'}\n"
                    "blob = l.render_notices(\n"
                    "    [crate], pins, b'<std>', '1.97.1', {'mit'})\n"
                    "bad = l.attribution_problems(blob)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                note="Level 1. The rendered notice has the CC BY paragraph "
                     "removed. The control keeps the paragraph and exits 0. "
                     "Neither call runs cargo."),
            Probe(
                "licences.binaries-earlier-commit", None,
                python_snippet(
                    "licence_check.earlier_commit_problems, file absent",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "commit = 'e' * 40\n"
                    "rows = [{\n"
                    "    'name': 'block2', 'version': '0.6.2',\n"
                    "    'path': 'ci/notices/crates/objc2-earlier/LICENSE.txt',\n"
                    "    'url': 'https://raw.githubusercontent.com/madsmtm/objc2/'\n"
                    "           + commit + '/LICENSE.txt',\n"
                    "    'sha256': 'ab' * 32,\n"
                    "    'commit': commit,\n"
                    "}]\n"
                    "bad = l.earlier_commit_problems(\n"
                    "    rows, blob_at=lambda _url: None)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                "is absent at commit",
                level=1,
                control=python_snippet(
                    "licence_check.earlier_commit_problems, pinned bytes",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import licence_check as l\n"
                    "rows = l._table_rows(\n"
                    "    l._load_sources(), 'earlier', required=False)\n"
                    "def blob_at(url):\n"
                    "    for row in rows:\n"
                    "        if str(row.get('url') or '') == url:\n"
                    "            return (l.ROOT / str(row['path'])).read_bytes()\n"
                    "    return None\n"
                    "bad = l.earlier_commit_problems(rows, blob_at=blob_at)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                note="Level 1. The earlier pin URL names a commit and blob_at "
                     "reports that LICENSE.txt is absent there. The control "
                     "returns the pinned bytes for the rows in sources.toml "
                     "and exits 0. Neither call uses the network."),
            Probe(
                "licences.binaries-toolchain",
                lambda box: box.substitute(
                    "rust-toolchain.toml", 'channel = "1.97.1"',
                    'channel = "1.98.0"'),
                script("python3", "scripts/licence_check.py", "binaries"),
                "rustup component add rust-docs",
                needs="cargo", profile="deep",
                note="The channel becomes 1.98.0. binaries names the "
                     "rust-docs regenerate instruction. The check reads the "
                     "channel before it asks cargo for the closure."),
            Probe(
                "licences.binaries-drift",
                lambda box: box.append("THIRD_PARTY_LICENSES", "\n"),
                script("python3", "scripts/licence_check.py", "binaries"),
                "THIRD_PARTY_LICENSES does not match the lockfile",
                needs="cargo", profile="deep",
                note="One extra newline in THIRD_PARTY_LICENSES. binaries "
                     "refuses because the bytes no longer match the lockfile."),
        ),
    ),

    # -- source policy ------------------------------------------------------
    Guard(
        id="provenance",
        file="scripts/source_provenance_check.py",
        gate="provenance",
        spec="`docs/SOURCE-POLICY.md`, HLD Appendix C.2.1 and 27.2 R7",
        refuses="A project the policy marks unreadable appearing as a "
                "dependency, as a URL, or named anywhere without a statement "
                "that it must not be used.",
        claims=("*",),
        probes=(
            Probe("provenance.dependency", _blocked_dependency,
                  script("python3", "scripts/source_provenance_check.py"),
                  "depends on",
                  note="The name comes from the policy table's Read column, "
                       "not from the checker's constant."),
            Probe("provenance.unqualified-mention", _blocked_mention,
                  script("python3", "scripts/source_provenance_check.py"),
                  "with no statement that it is out of bounds"),
            Probe("provenance.python-dependency", _plant_python_dependency,
                  script("python3", "scripts/source_provenance_check.py"),
                  "depends on"),
            Probe("provenance.lock-entry", _plant_lock_entry,
                  script("python3", "scripts/source_provenance_check.py"),
                  "depends on"),
            Probe("provenance.prefixed-name", _plant_prefixed_lock_name,
                  script("python3", "scripts/source_provenance_check.py"),
                  "depends on"),
            Probe("provenance.agent-trailer", _plant_agent_trailer,
                  script("python3", "scripts/source_provenance_check.py"),
                  "OK: source-provenance policy clean",
                  polarity="accept",
                  note="The trailer names the agent. Prose matching is "
                       "unchanged, and the planted sentence negates a read."),
        ),
        limit="The URL clause has no probe, deliberately. "
              "`docs/SOURCE-POLICY.md` names the projects and does not name "
              "their addresses, so a probe would have to take its input from "
              "the guard's own URL list, which is the R2 failure this "
              "catalogue exists to avoid: it would assert the current regex "
              "and pass forever once the regex was weakened. The list itself "
              "is a declared constant in the ratchet, so a change to it is "
              "caught there and lands in front of a reviewer. A missing git "
              "listing and an unreadable blob fail closed. "
              "`scripts/tests/test_staged_readers.py` drives both and the "
              "guards gate runs that file.",
    ),

    # -- pins and the size ceiling -----------------------------------------
    Guard(
        id="pins",
        file="scripts/pin_and_size_check.py",
        gate="pins wasm",
        spec="HLD 15.2 and 27.2 R4, story E1.2 for the ceiling, and "
             "deviation D-11 for the operational parity target",
        refuses="A range where the specification requires an exact `=` pin, "
                "an `=` in front of a partial version or a second comparator "
                "after it, a pinned crate that has left the workspace table, "
                "a wasm module over its recorded ceiling, an operational "
                "parity consumer naming a target other than 5.8.2, and a "
                "generated wasm package missing either regular, "
                "byte-identical dual-licence grant, a changed or incomplete "
                "ritk-codecs archive inventory or its immutable digest, an "
                "undeclared change outside either exact manifest patch or "
                "the exact patch provenance record, a patched source file "
                "whose bytes differ from its reviewed record, "
                "incorrect provenance, or Rayon in either target graph, "
                "a decode module over its recorded ceiling, a decode size "
                "record whose tolerance is not the shared 5 percent, and a "
                "decode binding file that drops a panic export or names the "
                "canvas. "
                "For openjph-core under D-22 and D-31: a changed, absent or "
                "unrecorded published file outside the two recorded patch "
                "files, a changed inventory or its immutable digest, a wrong "
                "packaged VCS revision, a patch record that is absent or not "
                "the reviewed bytes, workspace wiring that is not the exact "
                "path and version, and, at `--require-redistribution` only, a "
                "vendored package carrying no licence notice or a notice "
                "whose bytes differ from the recorded hash."
                "For dicom-object under F-244 and D-18, where there is ONE "
                "source patch: a changed, absent or unrecorded published "
                "file, a second change in the patched collector.rs or the "
                "patch removed, a changed inventory or its immutable digest, "
                "a provenance record with undeclared changes, a wrong "
                "packaged VCS revision, and workspace wiring that is not the "
                "exact path and version. F-281 also refuses built wasm package "
                "files retaining builder-home, cargo, toolchain or checkout paths.",
        claims=("*",),
        probes=(
            Probe("pins.wasm-home-path", None,
                  python_snippet("wasm path leak", _wasm_paths_input(True)),
                  "wasm path leak", level=1,
                  control=python_snippet("wasm paths healthy", _wasm_paths_input(False)),
                  note="F-281. Real package bytes, with a planted builder prefix. "
                       "Both snippets hide cargo, rustc and wasm-pack. The healthy "
                       "control prints the named sysroot omission and accepts only "
                       "the remapped spellings."),
            Probe("pins.range", _relax_wgpu_pin,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "is a RANGE, not an exact pin"),
            Probe("pins.partial-version", _partial_wgpu_pin,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "PARTIAL version",
                  note="`wgpu = \"=30\"` starts with `=` and is a range. "
                       "Measured with cargo rather than read: under it "
                       "`cargo update -p wgpu --precise 30.0.0` exits 0 and "
                       "the resolver leaves 30.0.1 in the lock, while "
                       "`=30.0.1` refuses 30.0.0 outright. This was the "
                       "residue of G-03 that the S03 review's third pass "
                       "measured, the guard having tested only that the spec "
                       "starts with `=`."),
            Probe("pins.absent", _drop_wgpu_entry,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "is not declared in [workspace.dependencies]"),
            Probe("pins.size-ceiling", _oversize_wasm,
                  script("python3", "scripts/pin_and_size_check.py",
                         "--with-size"),
                  "byte ceiling",
                  note="Story E1.2's ceiling arithmetic, watched in the floor "
                       "with no wasm-pack. The probe writes a module of a "
                       "known length and a small recorded baseline."),
            Probe("pins.package-licence-absent",
                  _missing_packaged_apache_licence,
                  script("python3", "scripts/pin_and_size_check.py",
                         "--with-size"),
                  "LICENSE-APACHE is absent",
                  note="F-X008. The workspace's `MIT OR Apache-2.0` choice "
                       "requires both grants in the package. The probe keeps "
                       "the wasm under budget and packages the MIT grant, so "
                       "only the absent Apache grant can satisfy it."),
            Probe("pins.package-licence-symlink",
                  _symlinked_packaged_apache_licence,
                  script("python3", "scripts/pin_and_size_check.py",
                         "--with-size"),
                  "LICENSE-APACHE is a symlink, not a regular file",
                  note="F-X008. The symlink resolves to the correct "
                       "repository grant, so only accepting a link in place "
                       "of package-owned licence bytes can satisfy it."),
            Probe("pins.stale-operational-parity",
                  _stale_operational_parity_target,
                  script("node", "--test", "tools/oracle/tests/pins_test.mjs"),
                  "does not name the oracle pin",
                  note="F-X008 and D-11. The executable authority remains "
                       "the exact 5.8.2 dependency pin. The rejected command "
                       "claims 5.8.9 while the generator remains correct, so "
                       "the test must read each operational consumer rather "
                       "than merely finding 5.8.2 somewhere in the tree."),
            Probe("pins.table-form", _reorder_wgpu_table,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "pinned exactly",
                  polarity="accept",
                  note="The pin is UNCHANGED and still exact. D-27 already "
                       "writes a table, so this probe reorders the keys. R4 "
                       "is about the version being exact and says nothing "
                       "about key order, so the guard must still find it. "
                       "This was G-03 and failed until S03: the version was "
                       "read positionally as the first quoted string in the "
                       "entry, so a table whose first value happened to start "
                       "with `=` passed with a caret range unread."),
            Probe("pins.openjph-inventory", _remove_openjph_published_source,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "openjph-core published file is absent: src/lib.rs",
                  note="D-22. The published package inventory is the source "
                       "boundary. Unpatched files must still match the "
                       "archive byte for byte. The recorded D-31 patch covers "
                       "the files its refusal names."),
            Probe("pins.openjph-inventory-root",
                  _rewrite_openjph_source_and_inventory,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "inventory digest",
                  note="D-22. The inventory digest is rooted outside the "
                       "vendor tree, so changing source and its inventory row "
                       "together must still fail, and it fails on the DIGEST "
                       "rather than on the row."),
            Probe("pins.openjph-vcs", _change_openjph_vcs_revision,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "openjph-core VCS revision is",
                  note="D-22. The packaged VCS revision is half of this "
                       "package's provenance and the archive digest is the "
                       "other half. It has one release and one owner."),
            Probe("pins.openjph-notice", _delete_openjph_notice,
                  script("python3", "scripts/pin_and_size_check.py",
                         "--require-redistribution"),
                  "carries no BSD notice",
                  note="D-22. The unmodified tree carries the upstream notice "
                       "and the control accepts. Deleting the vendor LICENSE "
                       "must refuse. No development profile runs this flag. "
                       "`/release` step 5 runs it."),
            Probe("pins.openjph-notice-hash", _alter_openjph_notice,
                  script("python3", "scripts/pin_and_size_check.py",
                         "--require-redistribution"),
                  "LICENSE sha256",
                  note="D-22. One extra byte in the vendor LICENSE must "
                       "refuse on the recorded hash."),
            Probe("pins.dicom-object-planted-byte",
                  _plant_dicom_object_source_byte,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "dicom-object published file changed: src/mem.rs",
                  note="F-244 and D-18. One planted byte in an unpatched "
                       "published file must fail with the file named."),
            Probe("pins.dicom-object-second-patch",
                  _second_dicom_object_patch,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "src/collector.rs has undeclared changes",
                  note="F-244. The patched file is pinned by its whole "
                       "digest, so a second change beside the recorded "
                       "`first = false;` line must fail."),
            Probe("pins.dicom-object-inventory-root",
                  _rewrite_dicom_object_source_and_inventory,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "dicom-object published-package inventory digest",
                  note="F-244. The inventory digest is rooted outside the "
                       "vendor tree, so changing a source file and its "
                       "inventory row together must still fail."),
            Probe("pins.dicom-object-provenance-extra",
                  _append_dicom_object_patch_provenance,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "dicom-object PATCH-PROVENANCE.md has undeclared changes",
                  note="F-244. A false claim appended to an otherwise true "
                       "patch record must fail."),
            Probe("pins.ritk-inventory", _remove_ritk_published_source,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "published file is absent: src/lib.rs",
                  note="D-20. The published package inventory is the source "
                       "boundary. Removing one recorded file must fail."),
            Probe("pins.ritk-inventory-root",
                  _rewrite_ritk_source_and_inventory,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "inventory digest",
                  note="D-20. The inventory digest is rooted outside the "
                       "vendor tree, so changing source and its inventory "
                       "row together must still fail."),
            Probe("pins.ritk-normalized-manifest-extra",
                  _append_ritk_normalized_manifest,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "Cargo.toml has undeclared changes",
                  note="D-20. The normalized manifest may differ from the "
                       "published package only by the declared default "
                       "feature patch."),
            Probe("pins.ritk-original-manifest-extra",
                  _append_ritk_original_manifest,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "Cargo.toml.orig has undeclared changes",
                  note="D-20. The original manifest has the same complete-"
                       "bytes boundary as the normalized manifest."),
            Probe("pins.ritk-provenance-extra",
                  _append_ritk_patch_provenance,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "PATCH-PROVENANCE.md has undeclared changes",
                  note="D-20. The complete patch record is rooted outside "
                       "the vendor tree, so a false source-change claim "
                       "appended to otherwise true provenance must fail."),
            Probe("pins.ritk-patched-source-drift",
                  _drift_ritk_patched_source,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "undeclared changes beyond its recorded patch",
                  note="F-239, D-31. A patched source file is exempt from "
                       "the archive inventory and therefore held to its own "
                       "recorded bytes. Drift that the exemption would "
                       "otherwise hide has to fail here."),
            Probe("pins.ritk-jpegls-patch-drift", _drift_ritk_jpegls_patch,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "src/jpeg_ls/scan.rs has undeclared changes beyond its "
                  "recorded patch",
                  note="F-243, D-20. A patched source file is held to its own "
                       "recorded bytes, because the archive inventory no "
                       "longer covers it."),
            Probe("pins.openjph-patched-source-drift",
                  _drift_openjph_patched_source,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "undeclared changes beyond the exact D-31",
                  note="F-239, D-31. Same ratchet as the ritk side, for the "
                       "decode-path files the openjph patch records."),
            Probe("pins.openjph-patch-provenance",
                  _rewrite_openjph_patch_provenance,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "does not match the exact reviewed patch record",
                  note="F-239, D-31. The openjph patch record is new with "
                       "this story and is rooted outside the vendor tree "
                       "like the ritk one."),
            Probe("pins.ritk-rayon", _restore_ritk_rayon_default,
                  script("python3", "scripts/pin_and_size_check.py"),
                  "Rayon is present",
                  note="D-20. Restoring jpeg-decoder defaults recreates the "
                       "dependency graph the local two-manifest patch exists "
                       "to remove."),
            Probe("pins.decode-size-ceiling", _oversize_decode_wasm,
                  script("python3", "scripts/pin_and_size_check.py",
                         "--with-size"),
                  "decode wasm module is",
                  note="F-110. The render module stays under its own ceiling. "
                       "Only the decode artefact is over the recorded one."),
            Probe("pins.decode-export-missing", _decode_drops_version,
                  script("python3", "scripts/pin_and_size_check.py",
                         "--with-size"),
                  "do not export ocelli_version",
                  note="F-110. The decode bindings are the panic surface."),
            Probe("pins.decode-names-canvas", _decode_names_canvas,
                  script("python3", "scripts/pin_and_size_check.py",
                         "--with-size"),
                  "still name attachOffscreenCanvas",
                  note="F-110. The canvas export belongs to the render worker."),
            Probe("pins.decode-budget-absent", _drop_decode_budget,
                  script("python3", "scripts/pin_and_size_check.py",
                         "--with-size"),
                  "wasm-decode-size.json is absent",
                  note="F-110. A missing decode record is a failure. The "
                       "check does not write one."),
            Probe("pins.decode-tolerance", _widen_decode_tolerance,
                  script("python3", "scripts/pin_and_size_check.py",
                         "--with-size"),
                  "decode size tolerance",
                  note="F-110. The decode file uses the same 5 percent as the "
                       "render budget. Raising it in that file alone is a "
                       "tolerance change."),
            Probe("pins.decode-module-absent", _drop_decode_wasm,
                  script("python3", "scripts/pin_and_size_check.py",
                         "--with-size"),
                  "no .wasm found",
                  note="F-110. The render module is present. The decode "
                       "module is not. A missing decode build is a failure."),
            Probe("pins.decode-bindings-absent", _drop_decode_bindings,
                  script("python3", "scripts/pin_and_size_check.py",
                         "--with-size"),
                  "did not emit bindings",
                  note="F-110. A decode wasm with no bindings file is not a "
                       "measured module."),
        ),
    ),

    Guard(
        id='docs',
        file='bin/ocelli.sh',
        gate='docs',
        spec="Approved design .claude/plans/F-268-design.md, acceptance criteria AC4, AC5, AC8.",
        refuses="Rejects public doc links whose target is private or missing, even when inherited encoded allow flags are present.",
        claims=(),
        probes=(
            Probe(
                id='docs.private-link-encoded-override',
                mutate=None,
                invoke=Invoke(
                    'docs private encoded override',
                    lambda box: _run_docs_gate(box, 'private'),
                ),
                expect='f268_private_target',
                needs='cargo',
                profile='deep',
                level=3,
                control=Invoke(
                    'docs healthy encoded override',
                    lambda box: _run_docs_gate(box, 'healthy'),
                ),
            ),
            Probe(
                id='docs.broken-link-encoded-override',
                mutate=None,
                invoke=Invoke(
                    'docs broken encoded override',
                    lambda box: _run_docs_gate(box, 'broken'),
                ),
                expect='f268_missing_target',
                needs='cargo',
                profile='deep',
                level=3,
                control=Invoke(
                    'docs healthy encoded override',
                    lambda box: _run_docs_gate(box, 'healthy'),
                ),
            ),
        ),
        silent="Rustdoc diagnostic text is owned by Cargo, not a refusal literal stored in or discoverable from repository source.",
    ),

    # -- the vendored coefficient contract, F-239 D-31 ----------------------
    Guard(
        id="vendor-tests",
        file="bin/ocelli.sh",
        gate="vendor-tests",
        spec="F-239 D-31, the lead ruling after the codec part's review "
             "pass 4 in `.claude/plans/F-239-design.md`",
        refuses="A vendored decoder whose library tests no longer hold the "
                "recorded G-6 inverse ICT coefficients, now that a floor "
                "gate runs them instead of a command somebody remembers to "
                "run by hand.",
        claims=(),
        silent="The refusal is cargo's own failing test output from a "
               "vendored crate, which is no shape scripts/guards/discover.py "
               "scans and carries no words of this repository's own. The one "
               "shell refusal in bin/ocelli.sh belongs to the runner entry.",
        probes=(
            Probe("vendor-tests.openjph-ict-coefficient",
                  _shift_openjph_ict_coefficient,
                  Invoke("bin/ocelli.sh gate vendor-tests",
                         _run_vendor_tests_gate),
                  "ict_backward_is_the_annex_g_transform",
                  needs="cargo", profile="deep",
                  note="S1 of review pass 4. The fragment is the vendored "
                       "test's own name rather than a refusal sentence of "
                       "this repository's, because the guard is cargo's red "
                       "and the contract is the vendored suite's. The "
                       "control is the same gate over the unmutated "
                       "sandbox, which must build both crates and exit 0."),
        ),
    ),
    Guard(
        id="decode-graph",
        file="scripts/decode_graph_check.py",
        gate="wasm",
        spec="HLD 15.2, deviation D-27, deviation D-33, story F-110",
        refuses="A decode build that links wgpu, Naga or the renderer, a "
                "wasm32 wgpu feature set other than the D-27 set, a native "
                "table that drops a default backend, a shipped native table "
                "on ocelli-render or ocelli-compute that drops a backend the "
                "shipped set keeps, a manifest whose `metal` forwarding to "
                "wgpu is missing from the crates D-33 ships, wasm-opt turned "
                "off, and a workspace resolve that enables a native backend "
                "on wasm32 or drops one on the host.",
        claims=("*",),
        probes=(
            Probe(
                "decode-graph.decode-worker-dep", None,
                python_snippet(
                    "decode_graph_check.check_features, dependency",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import decode_graph_check as d\n"
                    "manifest = {'features': {\n"
                    "    'default': ['render-worker'],\n"
                    "    'decode-worker': ['dep:wgpu'],\n"
                    "    'render-worker': ['dep:ocelli-render',\n"
                    "                      'dep:ocelli-viewport', 'dep:wgpu'],\n"
                    "}}\n"
                    "bad = d.check_features(manifest)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                "decode-worker must not enable a dependency",
                level=1,
                control=python_snippet(
                    "decode_graph_check.check_features, healthy",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import decode_graph_check as d\n"
                    "bad = d.check_features(d.load(d.WASM_CRATE))\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                note="F-110. decode-worker enables nothing. The control is "
                     "the manifest in the tree."),
            Probe(
                "decode-graph.wasm-opt-absent", None,
                python_snippet(
                    "decode_graph_check.check_wasm_opt, absent",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import decode_graph_check as d\n"
                    "bad = d.check_wasm_opt({})\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                "wasm-opt is absent",
                level=1,
                control=python_snippet(
                    "decode_graph_check.check_wasm_opt, healthy",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import decode_graph_check as d\n"
                    "bad = d.check_wasm_opt(d.load(d.WASM_CRATE))\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                note="F-110. wasm-opt stays a flag list on the release profile."),
            Probe(
                "decode-graph.wasm32-features", None,
                python_snippet(
                    "decode_graph_check.check_trimmed, dx12",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import decode_graph_check as d\n"
                    "features = ['std', 'parking_lot', 'wgsl', 'webgpu',\n"
                    "            'webgl', 'dx12']\n"
                    "native = ['std', 'parking_lot', 'dx12', 'metal', 'gles',\n"
                    "          'vulkan', 'wgsl', 'webgpu']\n"
                    "manifest = {'target': {\n"
                    "    'cfg(target_arch = \"wasm32\")': {'dependencies': {\n"
                    "        'wgpu': {'default-features': False,\n"
                    "                 'features': features}}},\n"
                    "    'cfg(not(target_arch = \"wasm32\"))': {'dependencies': {\n"
                    "        'wgpu': {'default-features': False,\n"
                    "                 'features': native}}},\n"
                    "}}\n"
                    "bad = d.check_trimmed('probe', manifest, False)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                "not the D-27 set",
                level=1,
                control=python_snippet(
                    "decode_graph_check.check_trimmed, healthy",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import decode_graph_check as d\n"
                    "manifest = d.load(d.WASM_CRATE)\n"
                    "bad = d.check_trimmed('ocelli-wasm', manifest, False)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                note="F-110. dx12 on the wasm32 table is a native backend."),
            Probe(
                "decode-graph.still-links", None,
                python_snippet(
                    "decode_graph_check.classify_graph, wgpu",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import decode_graph_check as d\n"
                    "bad = d.classify_graph(0, 'wgpu v30.0.1\\n',\n"
                    "                       0, 'wgpu v30.0.1\\n')\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                "decode-worker still links",
                level=1,
                control=python_snippet(
                    "decode_graph_check.classify_graph, healthy",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import decode_graph_check as d\n"
                    "bad = d.classify_graph(0, 'ocelli-cache v0.1.0\\n',\n"
                    "                       0, 'wgpu v30.0.1\\n')\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                note="F-110. The classifier is what the cargo tree text is "
                     "judged by. The wasm gate runs the real tree."),
            Probe(
                "decode-graph.workspace-backend", None,
                python_snippet(
                    "decode_graph_check.classify_workspace, dx12",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import decode_graph_check as d\n"
                    "wasm = set(d.WASM_FEATURES) | {'dx12'}\n"
                    "host = set(d.NATIVE_FEATURES) | {'webgl'}\n"
                    "bad = d.classify_workspace(0, wasm, 0, host)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                "wasm32 workspace resolve enables",
                level=1,
                control=python_snippet(
                    "decode_graph_check.classify_workspace, healthy",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import decode_graph_check as d\n"
                    "wasm = set(d.WASM_FEATURES)\n"
                    "host = set(d.NATIVE_FEATURES) | {'webgl'}\n"
                    "bad = d.classify_workspace(0, wasm, 0, host)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                note="F-110. The workspace resolve is not the ocelli-wasm "
                     "package graph. A native backend on wasm32 fails here."),
            Probe(
                "decode-graph.shipped-table-drops", None,
                python_snippet(
                    "decode_graph_check.check_trimmed, shipped gles",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import decode_graph_check as d\n"
                    "shipped = sorted(d.SHIPPED_NATIVE_FEATURES - {'gles'})\n"
                    "shipped.append('webgl')\n"
                    "manifest = {'target': {\n"
                    "    'cfg(target_arch = \"wasm32\")': {'dependencies': {\n"
                    "        'wgpu': {'default-features': False,\n"
                    "                 'features': list(d.WASM_FEATURES)}}},\n"
                    "    'cfg(not(target_arch = \"wasm32\"))': "
                    "{'dependencies': {\n"
                    "        'wgpu': {'default-features': False,\n"
                    "                 'features': shipped}}},\n"
                    "}}\n"
                    "manifest['features'] = {'metal': ['wgpu/metal']}\n"
                    "bad = d.check_trimmed('probe', manifest, True,\n"
                    "                      shipped=True)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                "drops a default backend",
                level=1,
                control=python_snippet(
                    "decode_graph_check.check_trimmed, shipped healthy",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import decode_graph_check as d\n"
                    "bad = d.check_trimmed(\n"
                    "    'ocelli-render', d.load(d.RENDER_CRATE), True,\n"
                    "    shipped=True)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                note="D-33. The shipped native table of the render crate is "
                     "missing `gles`, which the shipped set keeps. The "
                     "control is the manifest in the tree, judged against the "
                     "same shipped rule."),
            Probe(
                "decode-graph.shipped-forwarding-absent", None,
                python_snippet(
                    "decode_graph_check.check_trimmed, forwarding missing",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import decode_graph_check as d\n"
                    "native = sorted(d.SHIPPED_NATIVE_FEATURES)\n"
                    "native.append('webgl')\n"
                    "manifest = {'target': {\n"
                    "    'cfg(target_arch = \"wasm32\")': {'dependencies': {\n"
                    "        'wgpu': {'default-features': False,\n"
                    "                 'features': list(d.WASM_FEATURES)}}},\n"
                    "    'cfg(not(target_arch = \"wasm32\"))': "
                    "{'dependencies': {\n"
                    "        'wgpu': {'default-features': False,\n"
                    "                 'features': native}}},\n"
                    "}}\n"
                    "bad = d.check_trimmed('probe', manifest, True,\n"
                    "                      shipped=True)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                "does not forward metal to wgpu",
                level=1,
                control=python_snippet(
                    "decode_graph_check.check_trimmed, forwarding healthy",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import decode_graph_check as d\n"
                    "manifest = d.load(d.RENDER_CRATE)\n"
                    "bad = d.check_trimmed('ocelli-render', manifest, True,\n"
                    "                      shipped=True)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                note="D-33. A shipped table without the `metal` forwarding "
                     "feature on the render crate would leave development "
                     "unable to restore the D-27 native set, and `gate gpu` "
                     "would quietly resolve tier C on the macOS host. The "
                     "control is the render manifest in the tree, which "
                     "forwards `metal` and must return nothing. "
                     "`ocelli-compute` is judged against the same shipped "
                     "table but is exempt from this half, because it is not "
                     "in the shipped graph and names no forwarding feature."),
        ),
        limit="The cargo-tree process itself is the wasm gate. A probe that "
              "makes cargo fail to resolve needs a broken toolchain, so the "
              "did-not-run branches have no separate probe. Sibling manifest "
              "messages, an empty flag list or a dropped native backend, are "
              "the same functions as the level 1 probes above.",
    ),

    # -- the no_std posture -------------------------------------------------
    Guard(
        id="nostd",
        file="scripts/no_std_check.py",
        gate="nostd",
        spec="deviation D-09, and each crate's own "
             "`#![cfg_attr(not(test), no_std)]`",
        refuses="A crate declaring `no_std` whose resolved dependency graph "
                "reaches a `std` feature, and a crate quietly leaving the "
                "declared set.",
        claims=("*",),
        probes=(
            Probe("nostd.reaches-std", _glam_reaches_std,
                  script("python3", "scripts/no_std_check.py"),
                  "reaches a std feature", needs="cargo", profile="deep",
                  note="D-09's worked case, reverted. The obvious check, a "
                       "wasm32 build, exits 0 either way, which was measured "
                       "in S01."),
            Probe("nostd.none-declared", _drop_no_std_everywhere,
                  script("python3", "scripts/no_std_check.py"),
                  "no crate under crates/ declares no_std",
                  needs="cargo", profile="deep",
                  note="The backstop. It is the ONLY thing that fires when "
                       "the attribute goes away, and it needs every crate to "
                       "drop it at once."),
            Probe("nostd.loses-a-crate", _drop_no_std_from_one_crate,
                  script("python3", "scripts/no_std_check.py"),
                  "stopped declaring no_std",
                  needs="cargo", profile="deep",
                  note="D-09 is a claim about a SET of crates. A crate that "
                       "deletes the attribute must be named by the direct "
                       "comparison with EXPECTED_NO_STD_CRATES before any "
                       "dependency graph is resolved."),
            Probe("nostd.gains-a-crate", _add_no_std_to_one_other_crate,
                  script("python3", "scripts/no_std_check.py"),
                  "unexpectedly declares no_std",
                  needs="cargo", profile="deep",
                  note="The reverse set comparison. Entry-point and wgpu "
                       "crates are deliberately outside the no_std set. A "
                       "new attribute on one must be a reviewed posture "
                       "change rather than silently joining by construction."),
        ),
    ),

    # -- the floor's own claim ---------------------------------------------
    Guard(
        id="ci-floor",
        file="scripts/ci_floor_check.py",
        gate="ci",
        spec="`.claude/WORKFLOW.md`, `--floor` is \"what CI runs\"",
        refuses="A gate in the floor that `.github/workflows/ci.yml` does not "
                "actually run, or runs only on events the floor does not "
                "cover.",
        claims=("*",),
        probes=(
            Probe("ci-floor.event-gated",
                  lambda box: _gate_step_behind(
                      box, "github.event_name == 'workflow_dispatch'"),
                  script("python3", "scripts/ci_floor_check.py"),
                  "is behind a condition that does not run it on",
                  note="The step is untouched and still names the gate. Only "
                       "the event changes, and a gate that runs on a manual "
                       "dispatch and not on a pull request has the same "
                       "effect as no step at all. The S03 review's third pass "
                       "measured this route to G-01's outcome after the "
                       "prefix and comment routes were shut."),
            Probe("ci-floor.event-gated-accept",
                  lambda box: _gate_step_behind(
                      box, "github.event_name != 'workflow_dispatch'"),
                  script("python3", "scripts/ci_floor_check.py"),
                  "floor gate(s) are invoked by CI on",
                  polarity="accept",
                  note="The other direction, and it is the point. This "
                       "condition excludes only the manual dispatch, so the "
                       "gate still runs on every push and every pull request "
                       "the floor covers and the check must still pass. A "
                       "check that refused every `if:` would be as useless as "
                       "one that read none of them."),
            Probe("ci-floor.complementary-steps",
                  _gate_step_split_across_events,
                  script("python3", "scripts/ci_floor_check.py"),
                  "floor gate(s) are invoked by CI on",
                  polarity="accept",
                  note="Two steps, one per automatic event, covering the "
                       "floor between them. Coverage is asked per event and "
                       "not per step, because asking one step to satisfy "
                       "every event refuses this arrangement and then reports "
                       "no missing event, which is a refusal a maintainer "
                       "cannot act on."),
            Probe("ci-floor.missing-step",
                  lambda box: _delete_ci_step(box, leave_comment=False),
                  script("python3", "scripts/ci_floor_check.py"),
                  "and nothing in"),
            Probe("ci-floor.packages-job-without-wasm-pack",
                  _drop_the_frontend_wasm_pack_step,
                  script("python3", "scripts/ci_floor_check.py"),
                  "provisions wasm-pack",
                  note="F-237 review pass 2, N3. The frontend job gained "
                       "wasm-pack and the wasm32 target with D1 of the same "
                       "review, because `gate packages` packs @ocelli/wasm "
                       "through a prepack script that builds both modules. "
                       "Deleting the step left this check at exit 0: the "
                       "floor's claim is about a step running the gate, and "
                       "a job that fails closed at the first pack still "
                       "runs it. The provisioning rule beside the floor "
                       "loop refuses now. Its target half is refused by the "
                       "same rule and is watched by the recorded count "
                       "rather than by a second probe here."),
            Probe("ci-floor.multi-command-split-steps",
                  _split_a_multi_command_gate_across_steps,
                  script("python3", "scripts/ci_floor_check.py"),
                  "visible multi-command floor arm must be invoked by name",
                  note="F-X010. Every exact argv remains in the same job and "
                       "in arm order, but separate YAML steps do not preserve "
                       "the arm's `&&` failure semantics. Before this story "
                       "the guard accepted this expansion."),
            Probe("ci-floor.multi-command-reordered",
                  _reorder_a_multi_command_gate_across_steps,
                  script("python3", "scripts/ci_floor_check.py"),
                  "visible multi-command floor arm must be invoked by name",
                  note="F-X010. Every exact argv remains present and only "
                       "their order changes. Per-command set coverage accepted "
                       "this before the named-invocation rule."),
            Probe("ci-floor.multi-command-split-jobs",
                  _split_a_multi_command_gate_across_jobs,
                  script("python3", "scripts/ci_floor_check.py"),
                  "visible multi-command floor arm must be invoked by name",
                  note="F-X010. Every exact argv remains in the workflow but "
                       "lands in a different job with no ordering edge. A "
                       "workflow-wide command set cannot prove one gate arm."),
            Probe("ci-floor.multi-command-named-in-area-job",
                  _name_a_multi_command_gate_step,
                  script("python3", "scripts/ci_floor_check.py"),
                  "floor gate(s) are invoked by CI on",
                  polarity="accept",
                  note="F-X010's accepted direction. The useful area job and "
                       "a descriptive step name remain, while the run command "
                       "delegates ordering and exit semantics to the gate."),
            Probe("ci-floor.non-floor-gate-not-run",
                  _delete_the_non_floor_ci_step,
                  script("python3", "scripts/ci_floor_check.py"),
                  "is excluded from the floor and needs no GPU",
                  note="`NOT_IN_FLOOR` took `guards-deep` out of the floor and "
                       "nothing else asserted CI ran it, so the S03 review's "
                       "fourth pass deleted the whole job and this check, the "
                       "census and the floor probes all exited 0. "
                       "`guards-deep` is what runs the cargo probes and "
                       "`census --profile deep`, which is the sweep-complete "
                       "rule. The job, its name and its trigger comment are "
                       "left in place here and only the `run:` line goes, so "
                       "the probe is the comment-only lesson again from the "
                       "other side of the floor."),
            Probe("ci-floor.exclusion-lists-disagree",
                  _exclude_a_floor_gate_in_the_runner_only,
                  script("python3", "scripts/ci_floor_check.py"),
                  "disagree about which gates the floor excludes",
                  note="bin/ocelli.sh's comment said a name in one list and "
                       "not the other would make the `ci` gate demand a step "
                       "for a gate the floor never runs. The reviewer added "
                       "`prose` to the shell list alone and measured the "
                       "opposite: this check exited 0 and `gate --floor` "
                       "silently stopped running `prose`. That direction "
                       "removes work rather than adding a demand, so it had "
                       "no detection at all. The gate is read from the "
                       "runner's own GATES table rather than named here."),
            Probe("ci-floor.exclusion-list-reordered",
                  _reorder_the_runner_exclusion_list,
                  script("python3", "scripts/ci_floor_check.py"),
                  "exclusion list and NOT_IN_FLOOR agree on",
                  polarity="accept",
                  note="The two lists are a SET written twice. A comparison "
                       "made on the text rather than on the set would refuse a "
                       "reordering that changes nothing, and this repository "
                       "has already paid once for a positional read of a "
                       "Cargo entry in probe `pins.table-form`."),
            Probe("ci-floor.no-arm-command-gate-behind-a-condition",
                  _a_no_arm_command_gate_behind_a_condition,
                  script("python3", "scripts/ci_floor_check.py"),
                  "is behind a condition that does not run it on",
                  note="What watches `covers`'s `bool(arm)` clause, and "
                       "nothing did until the sixth pass. This entry claimed "
                       "`ci-floor.gate-with-no-arm-command` was the watch and "
                       "it is not: that probe DELETES the naming step, so "
                       "`steps_running` is empty and the refusal comes from "
                       "the final \"nothing in ci.yml runs it\" branch without "
                       "`covers` being consulted at all. Dropping "
                       "`bool(arm) and` left it green. Here the step stays and "
                       "is gated to one event, so the per-event question is "
                       "the one that decides. MEASURED: with the clause the "
                       "check refuses at this fragment, and with it dropped "
                       "the fragment is gone. `ci-floor.event-gated` reaches "
                       "the same clause today only because the first gate "
                       "ci.yml names happens to have an empty arm, which is "
                       "an accident of ordering rather than a selection."),
            Probe("ci-floor.gate-with-an-unextractable-arm-command",
                  _expand_a_gate_step_into_its_visible_commands,
                  script("python3", "scripts/ci_floor_check.py"),
                  "so it cannot demand those commands step by step",
                  note="The declared prefix limit was a live hole and the OK "
                       "line asserted the opposite. `COMMAND_PREFIXES` cannot "
                       "see `node`, so the `bench` arm's three `node --test` "
                       "suites were not demanded of CI, and the docstring's "
                       "claim that nothing was lost because these gates are "
                       "\"each invoked by NAME in ci.yml\" was enforced by "
                       "nothing. MEASURED: replacing "
                       "`- run: bin/ocelli.sh gate bench` with its two "
                       "extractable commands left the check at exit 0 printing "
                       "\"every command in each gate's arm\", and five node "
                       "test files left CI in a two-line edit that reads as "
                       "expanding the step. Same shape as the `arms['panic']` "
                       "bug the fifth pass fixed, one level out."),
            Probe("ci-floor.gate-with-no-arm-command",
                  _swap_a_named_gate_step_for_an_unrelated_command,
                  script("python3", "scripts/ci_floor_check.py"),
                  "and nothing in",
                  note="The worst thing the fifth pass found. An arm ended at "
                       "the next case LABEL rather than at its `;;`, so it "
                       "swallowed the comment block introducing the following "
                       "arm and the command regex read commands out of prose: "
                       "`arms['panic']` came out as `['npm run test']`, from "
                       "the `bench` comment block's sentence about "
                       "`npm run test:browser`. Deleting the "
                       "`bin/ocelli.sh gate panic` step refused, and adding a "
                       "legitimate `- run: npm run test` step beside the "
                       "deletion returned the check to exit 0 with `all 25 "
                       "floor gate(s) are invoked by CI`. `panic` is HLD "
                       "section 23's wasm panic-hook proof, the one property "
                       "no native test can observe. What this probe watches is "
                       "that arm-ending rule and the final \"nothing runs it\" "
                       "branch, and NOT `covers`'s `bool(arm)` clause: the "
                       "builder deletes the naming step, so `steps_running` "
                       "comes back empty and `covers` is never consulted. "
                       "`ci-floor.no-arm-command-gate-behind-a-condition` "
                       "above is what watches that clause. This entry claimed "
                       "otherwise until the sixth pass measured it."),
            Probe("ci-floor.narrowed-arm-command",
                  _replace_a_gate_step_with_a_narrowed_arm,
                  script("python3", "scripts/ci_floor_check.py"),
                  "and nothing in",
                  note="Every command of the arm appears as a step and one of "
                       "them discovers zero tests. The extraction class "
                       "stopped at a `\\` continuation, so `-p <suite>` fell "
                       "off the end of `errors`, `bench` and `guards`, and "
                       "`runs_command` searches rather than matches, so any "
                       "unittest step satisfied any of them. Measured at exit "
                       "0 with `-p test_nothing_at_all.py`."),
            Probe("ci-floor.exclusion-list-unreadable",
                  _reformat_the_runner_exclusion_list,
                  script("python3", "scripts/ci_floor_check.py"),
                  "exclusion list where this parser looks for it",
                  note="A cosmetic reformat into one case arm per name. The "
                       "refusal is right, the floor's exclusion decision "
                       "cannot be read from that shape, and until the fifth "
                       "pass it arrived as a bare RuntimeError traceback with "
                       "no `FAIL:` header. Fail-closed is not the same as "
                       "actionable, and the fragment this probe expects is "
                       "printed under the header now."),
            Probe("ci-floor.run-gate-region-unreadable",
                  _hide_the_run_gate_region,
                  script("python3", "scripts/ci_floor_check.py"),
                  "carries no `run_gate() {`",
                  note="The arm parser's own empty-set case. It used to be a "
                       "bare `str.index` ValueError. A parser that cannot "
                       "find the region gives every gate an empty arm, and an "
                       "empty arm is exactly what `covers` treats as "
                       "gate-name-only."),
            Probe("ci-floor.nested-case-in-an-arm",
                  _nested_case_in_a_gate_arm,
                  script("python3", "scripts/ci_floor_check.py"),
                  "holds a nested `case`",
                  note="`ARM` ends an arm at its `;;` and a nested case ends "
                       "its own branches the same way, so the parser kept only "
                       "what came before the first inner `;;`. The S03 review's "
                       "sixth pass found this degrading safe by accident: the "
                       "one shape tried left the arm EMPTY and `covers` "
                       "refuses an empty arm. With a real command before the "
                       "nested case the parser keeps that command, every "
                       "extractable command is then accounted for, and the "
                       "rest of the arm is dropped at exit 0. This probe "
                       "builds that shape. The parser refuses it now rather "
                       "than truncating, because balancing `case`/`esac` here "
                       "would be a second shell parser in a file that has one "
                       "already."),
            Probe("ci-floor.no-arms-at-all",
                  _empty_the_run_gate_region,
                  script("python3", "scripts/ci_floor_check.py"),
                  "declares no case arm this parser can read",
                  note="The region is present and holds no arm. Every gate "
                       "would then fall back to the gate-name route and the "
                       "per-command rule would hold over nothing, which is "
                       "the same vacuous pass `covers` refuses one level "
                       "down."),
            Probe("ci-floor.work-inside-an-if",
                  _work_inside_an_if_in_a_gate_arm,
                  script("python3", "scripts/ci_floor_check.py"),
                  "so it cannot demand those commands step by step",
                  note="`unseen_commands` failed OPEN on an `if` arm. It "
                       "splits statements on `[\\n;{}()]|&&|\\|\\||\\|`, so "
                       "`then <cmd>` and `do <cmd>` are one statement whose "
                       "head is a keyword, and the keyword was in the list of "
                       "heads treated as not being the work. MEASURED: "
                       "wrapping the `bench` arm's `node --test` line as "
                       "`if node --test ...; then true; fi` and replacing the "
                       "`gate bench` step with its two `python3` commands gave "
                       "`unseen bench: None` and exit 0, five node suites out "
                       "of CI. That is byte for byte the outcome pass 6 "
                       "measured and made a rule, reached through the "
                       "statement scanner instead of through the extractor. "
                       "The declared limit said such an arm \"would be read as "
                       "having none\", which is true only when the WHOLE arm "
                       "is inside the `if`."),
            Probe("ci-floor.nested-case-after-a-keyword",
                  _nested_case_after_a_keyword,
                  script("python3", "scripts/ci_floor_check.py"),
                  "holds a nested `case`",
                  note="`NESTED_CASE` required `case` to follow `^` or one of "
                       "`[\\n;{}()&|]`, so a keyword and a space defeated it "
                       "while `ARM` went on truncating the arm at the inner "
                       "`;;`. MEASURED on a synthetic arm: the body was kept "
                       "only as far as the inner case, `arms` held one "
                       "command, `unseen` was `None`, no refusal fired and a "
                       "real command after the inner case was dropped "
                       "silently at exit 0. `case` is matched at any statement "
                       "position now, and the keyword list is spelled out "
                       "rather than replaced by a bare `\\bcase\\b`, because "
                       "a word boundary sits inside `--lower-case` too."),
            Probe("ci-floor.widened-ci-step",
                  _widen_a_ci_step_past_its_arm_command,
                  script("python3", "scripts/ci_floor_check.py"),
                  "and nothing in",
                  note="`runs_command` prefix-matched, so a CI step running "
                       "the arm's command PLUS arguments satisfied it. "
                       "MEASURED: changing a step to `python3 "
                       "scripts/prose_check.py --only-this-one-file "
                       "README.md` left the check at exit 0 with the gate "
                       "reported as invoked while CI checked one file. "
                       "`ci-floor.narrowed-arm-command` probes the opposite "
                       "direction, an argument the arm already carried being "
                       "narrowed, and could not see one being added. The "
                       "comparison is on the argument VECTOR now, with the "
                       "interpreter normalised and one declared addition, "
                       "`--require-prerequisites` on corpus_tests.py, which "
                       "is strictly stronger than the arm."),
            Probe("ci-floor.nested-case-after-a-bang",
                  _nested_case_after_a_bang,
                  script("python3", "scripts/ci_floor_check.py"),
                  "holds a nested `case`",
                  note="The seventh pass's own keyword alternative, one "
                       "branch along. `\\b` needs a word character "
                       "immediately before the token it precedes and `!` is "
                       "not one, so `&& ! case ...` matched nothing while "
                       "`ARM` truncated the arm at the inner `;;`. MEASURED "
                       "on a synthetic one-line arm: one command in `arms`, "
                       "`unseen` None, no refusal, and the real trailing "
                       "command dropped at exit 0. The `\\b` is gone and the "
                       "keywords carry their own boundary, which `!` does not "
                       "need because it cannot be the tail of a word."),
            Probe("ci-floor.arm-comment-holding-a-terminator",
                  _arm_comment_holding_a_terminator,
                  script("python3", "scripts/ci_floor_check.py"),
                  "visible multi-command floor arm must be invoked by name",
                  note="`SHELL_COMMENT` ran AFTER `ARM` had matched, and `ARM` "
                       "stops at the first `;;`, so a `;;` inside a shell "
                       "comment ended the arm before the comment was "
                       "stripped. MEASURED on a synthetic one-line arm whose "
                       "comment carried `;;` and whose real second command "
                       "followed it: one command in `arms`, `unseen` None, no "
                       "refusal and the second command dropped at exit 0. "
                       "Comments and joined continuations are removed from "
                       "the whole `run_gate` region before `ARM.finditer` "
                       "now, which is the only order in which a comment "
                       "cannot terminate an arm."),
            Probe("ci-floor.work-behind-the-command-builtin",
                  _work_behind_the_command_builtin,
                  script("python3", "scripts/ci_floor_check.py"),
                  "so it cannot demand those commands step by step",
                  note="The third head to the same outcome, and this file "
                       "DECLARED it: the seventh pass's limit named `command` "
                       "beside `eval` as the residue of the introducer split, "
                       "and nothing read that sentence. `command foo args` "
                       "runs foo, which is the property that moved `eval` out "
                       "of the noise list, while `command` stayed in it. "
                       "MEASURED: rewriting the `bench` arm's `node --test` "
                       "line as `command node --test ...` and replacing the "
                       "`gate bench` step with its two `python3` commands "
                       "gave `unseen['bench'] == None` and exit 0, five node "
                       "suites out of CI, which is byte for byte the sixth "
                       "and seventh passes' outcome."),
            Probe("ci-floor.lookup-with-the-command-builtin",
                  _a_lookup_with_the_command_builtin,
                  script("python3", "scripts/ci_floor_check.py"),
                  "floor gate(s) are invoked by CI on",
                  polarity="accept",
                  note="The other direction, and the reason `command` needed "
                       "a reader rather than a move to the other set. "
                       "`command -v x` looks a command up and runs nothing, "
                       "which is what the `panic` arm writes to decide "
                       "whether wasm-pack is there at all. A repair that "
                       "treated every `command` as work would report an "
                       "argument list as an unseen command and demand a "
                       "gate-name step for an arm that runs its own commands "
                       "as steps today, which is the runbook's sentence about "
                       "a guard that fails on everything."),
            Probe("ci-floor.arm-terminator-inside-a-quote",
                  _arm_terminator_inside_a_quote,
                  script("python3", "scripts/ci_floor_check.py"),
                  "visible multi-command floor arm must be invoked by name",
                  note="The eighth pass's comment route one lexer rule along, "
                       "and stripping cannot reach this one. `ARM` stopped at "
                       "the first `;;` and a `;;` inside a quoted string is "
                       "not one. MEASURED in the ninth pass on the one-line "
                       "`fmt` arm, with `sh -n` accepting the file: one "
                       "command in `arms`, `unseen` `None`, no refusal and the "
                       "real trailing command dropped at exit 0. The arm's end "
                       "is found by a scan over quoted spans now."),
            Probe("ci-floor.quoted-string-in-an-arm-is-permitted",
                  _a_quoted_string_in_an_arm,
                  script("python3", "scripts/ci_floor_check.py"),
                  "floor gate(s) are invoked by CI on",
                  polarity="accept",
                  note="The direction the fix could get wrong, and the first "
                       "attempt DID get it wrong. Making only the arm scan "
                       "quote-aware left `STATEMENT_BREAK` splitting inside "
                       "the string, so `echo \"a ;; b\"` became `echo \"a` and "
                       "` b\"` and the check refused, naming `b\"` as a "
                       "command CI does not run. A quoted string in a gate arm "
                       "weakens nothing and the guard has to say so."),
            Probe("ci-floor.nested-case-after-while",
                  _nested_case_after_while,
                  script("python3", "scripts/ci_floor_check.py"),
                  "holds a nested `case`",
                  note="`NESTED_CASE` alternated `then|do|else|elif` plus `!` "
                       "while `SHELL_INTRODUCERS` twenty lines below held ten "
                       "names, `while`, `until` and `if` among them. The same "
                       "file knew `while` introduces a command in one function "
                       "and not in the other. MEASURED in the ninth pass on "
                       "the one-line `fmt` arm: one command in `arms`, "
                       "`unseen` `None`, no refusal and the real trailing "
                       "command dropped at exit 0, with `sh -n` green. The "
                       "alternation is DERIVED from the set now."),
            Probe("ci-floor.nested-case-after-if",
                  _nested_case_after_if,
                  script("python3", "scripts/ci_floor_check.py"),
                  "holds a nested `case`",
                  note="The other keyword the two lists differed on. The "
                       "seventh pass's probe wrote `if true; then case ...`, "
                       "so the inner case followed `then`, which WAS in the "
                       "alternation. `if case ... esac; then` puts it after "
                       "`if`, which was not, and it is measured at exit 0 with "
                       "the trailing command dropped."),
            Probe("ci-floor.nested-case-in-a-backtick",
                  _nested_case_in_a_backtick,
                  script("python3", "scripts/ci_floor_check.py"),
                  "holds a nested `case`",
                  note="The FOURTH terminator shape and the only one that was "
                       "fully fail-open after the ninth pass. A backtick is "
                       "not `^`, not one of `[\\n;{}()&|]` and not a "
                       "`SHELL_INTRODUCERS` word, and `_quote_spans` knew `\"` "
                       "and `'` and not `` ` ``, so `$(case ...)` was caught "
                       "only because `(` sits in that class and "
                       "`` `case ...` `` was caught by nothing. MEASURED in "
                       "the tenth pass on the one-line `fmt` arm, with "
                       "`bash -n` green: exit 0, one command in the arm, "
                       "`unseen` `None`, and bash really runs the dropped "
                       "command. Worse than the comment shape, because the "
                       "residue's heads are `test` and `echo`, both in "
                       "`SHELL_NOISE`, so the unseen-command rule fires on "
                       "nothing either. The backtick is a span in "
                       "`shell_pieces` and a member of `NESTED_CASE`'s class "
                       "now, so the arm cannot end inside a substitution and "
                       "a `case` cannot hide in one."),
            Probe("ci-floor.a-backtick-in-an-arm",
                  _a_backtick_in_an_arm,
                  script("python3", "scripts/ci_floor_check.py"),
                  "floor gate(s) are invoked by CI on",
                  polarity="accept",
                  note="The direction the backtick fix could get wrong. A "
                       "command substitution in a gate arm is ordinary shell "
                       "and weakens nothing, and the over-tight repair, "
                       "refusing any backtick in an arm, would pass the probe "
                       "above and refuse a legitimate runner. The "
                       "substitution's head is in `SHELL_NOISE`, so the "
                       "delimiter is the only thing under test."),
            Probe("ci-floor.unbalanced-quote-in-an-arm",
                  _an_unbalanced_quote_in_an_arm,
                  script("python3", "scripts/ci_floor_check.py"),
                  "span is opened and never closed",
                  note="The fail-CLOSED half of the span scan. A parser that "
                       "cannot delimit an arm must refuse rather than report "
                       "whatever it stopped at. The probe plants the quote in "
                       "the LAST arm, which is the only position from which a "
                       "later quote in the region cannot close it, and that "
                       "dependence is declared in the entry's limit rather "
                       "than left to be discovered."),
            Probe("ci-floor.comment-after-a-substitution",
                  _comment_after_a_substitution_in_an_arm,
                  script("python3", "scripts/ci_floor_check.py"),
                  "visible multi-command floor arm must be invoked by name",
                  note="A REGRESSION the tenth pass introduced, not a "
                       "survival. That pass made `)` a word start, which is "
                       "right, and the scanner could not tell an operator `)` "
                       "from the one closing a `$( ... )`, because it knew "
                       "backticks and not `$(`. MEASURED: `bash -c 'echo "
                       "A$(printf x)#no && echo RAN_SECOND'` prints both "
                       "lines, this check exited 0 with the trailing command "
                       "dropped, and the same input at `e2b11d8`, before `)` "
                       "joined the set, exited 1. There is one scanner with a "
                       "span stack now and a `)` it opened is never a word "
                       "boundary."),
            Probe("ci-floor.a-substitution-in-an-arm",
                  _a_substitution_in_an_arm,
                  script("python3", "scripts/ci_floor_check.py"),
                  "floor gate(s) are invoked by CI on",
                  polarity="accept",
                  note="The direction the fix could get wrong. `$( ... )` in "
                       "a gate arm is ordinary shell, and the two over-tight "
                       "repairs, taking `)` out of `WORD_BREAK` or "
                       "refusing `$(` outright, would each pass the probe "
                       "above while either reopening the tenth pass's `;#` "
                       "route or refusing a legitimate runner."),
            Probe("ci-floor.gate-name-with-a-digit",
                  _a_gate_named_outside_the_python_class,
                  script("python3", "scripts/ci_floor_check.py"),
                  "gate is in the CI floor",
                  note="The third foreign grammar. `bin/ocelli.sh` reads an "
                       "entry with `IFS='|' read -r name gpu desc` and "
                       "imposes no character class, and this file and "
                       "scripts/guards/census.py both matched `[a-z-]+` in "
                       "two copies of one regex. MEASURED at HEAD: bash 29 "
                       "gates against Python 28, this check exit 0, the "
                       "census exit 0, `gates_declared` unmoved, and "
                       "`gate --floor` selecting a gate no CI step ran. An "
                       "entry the reader cannot use was an omission, which is "
                       "the one outcome a guard may not have. What this "
                       "watches, said exactly since the twelfth pass: "
                       "`prose2` is INSIDE the widened class, so the refusal "
                       "here is the floor-coverage one and what is proved is "
                       "that the entry is COUNTED. The name-class refusal is "
                       "`ci-floor.gate-name-outside-the-class` and it was "
                       "watched by nothing at all."),
            Probe("ci-floor.gate-name-outside-the-class",
                  _a_gate_named_outside_the_name_class,
                  script("python3", "scripts/ci_floor_check.py"),
                  "whose name is outside",
                  note="The refusal `gate_row_problems` has for a name it "
                       "cannot use, and nothing reached it. MEASURED with the "
                       "`if not GATE_NAME.match(name)` branch disabled: the "
                       "census, all 54 `ci-floor` probes and both unit suites "
                       "stayed at their unmutated status, and the unit test "
                       "carrying the refusal's name planted `prose2`, which "
                       "is inside the class, and asserted the problem list "
                       "was EMPTY. A dot is the shape that matters, because "
                       "the refusal's own sentence is that a gate name "
                       "reaches `re.escape`-free patterns in three files and "
                       "a dot is a wildcard in every one of them."),
            Probe("ci-floor.gate-name-with-a-digit-permitted",
                  _a_gate_name_with_a_digit_is_permitted,
                  script("python3", "scripts/ci_floor_check.py"),
                  "floor gate(s) are invoked by CI on",
                  polarity="accept",
                  note="The direction the widened class could get wrong, and "
                       "it is the sentence the probe above wrote down and did "
                       "not watch: a gate named with a digit whose arm CI "
                       "really runs is a legitimate runner. The over-tight "
                       "repair, narrowing `GATE_NAME` back towards `[a-z-]+`, "
                       "passes every refusal probe beside this one."),
            Probe("ci-floor.heredoc-delimiter-backslash-quoted",
                  _a_backslash_quoted_heredoc_delimiter,
                  script("python3", "scripts/ci_floor_check.py"),
                  "visible multi-command floor arm must be invoked by name",
                  note="The twelfth pass's first measured fail-open, and the "
                       "last hand-written production in the tokenizer. "
                       "`HEREDOC` spelled bash's delimiter as a regex with an "
                       "invented character class, `(['\\\"]?)([A-Za-z_]\\\\w*)"
                       "\\\\2`, and bash accepts any WORD quoted by any of "
                       "three mechanisms. Unrecognised, the body is scanned "
                       "as CODE and its `;;` ends the arm. MEASURED with "
                       "`bash -n` green: exit 0 with the trailing command "
                       "dropped, and the same shape run under bash prints "
                       "both markers."),
            Probe("ci-floor.heredoc-delimiter-quoted-with-a-hyphen",
                  _a_quoted_heredoc_delimiter_with_a_hyphen,
                  script("python3", "scripts/ci_floor_check.py"),
                  "visible multi-command floor arm must be invoked by name",
                  note="The second, and the one that shows the class was the "
                       "wrong SHAPE rather than the wrong class: `\\\\w*` "
                       "stopped at the hyphen and the back-reference to the "
                       "opening quote then failed to match it. Same "
                       "measurement, exit 0 with the command dropped. The "
                       "message is worded apart from its sibling "
                       "deliberately: two refusals whose words normalise "
                       "alike are ONE site to the census, and the two probes "
                       "would read as covering one refusal between them."),
            Probe("ci-floor.heredoc-body-never-closed",
                  _a_heredoc_body_that_never_closes,
                  script("python3", "scripts/ci_floor_check.py"),
                  "never meets its delimiter",
                  note="Fail-closed before and after, and the REFUSAL is what "
                       "changed. `_heredoc_end`'s docstring said this state "
                       "fires the caller's unclosed-span refusal, and "
                       "`shell_pieces` cleared `pending` before its own `if "
                       "pending:` test, so the guard said the arm reaches the "
                       "end of the region with no `;;` terminator about an "
                       "arm whose `;;` is right there. bash refuses this "
                       "runner too, warning that the here-document is "
                       "delimited by end of file."),
            Probe("ci-floor.heredoc-in-an-arm",
                  _a_heredoc_in_an_arm,
                  script("python3", "scripts/ci_floor_check.py"),
                  "floor gate(s) are invoked by CI on",
                  polarity="accept",
                  note="The direction the delimiter fix could get wrong, and "
                       "the previous scanner DID get it wrong. MEASURED with "
                       "this exact shape before the fix: exit 1 reporting "
                       "that the arm runs 'a note', 'EOF-1', so two lines of "
                       "English were demanded of CI as commands. A body is "
                       "DATA, it is its own piece kind now, and "
                       "`_split_statements` drops it."),
            Probe("ci-floor.continuation-after-an-arm-comment",
                  _a_continuation_at_the_end_of_an_arm_comment,
                  script("python3", "scripts/ci_floor_check.py"),
                  "visible multi-command floor arm must be invoked by name",
                  note="A regex pre-pass over shell running BEFORE the "
                       "tokenizer, which is the one thing the tokenizer's own "
                       "header says no pass may do. MEASURED: a comment "
                       "line ending in a backslash, then `echo B`, prints "
                       "both under bash, so a backslash "
                       "ending a comment continues nothing, and "
                       "`CONTINUATION.sub` joined the next line INTO the "
                       "comment. The planted command vanished entirely, "
                       "`arms` came back holding the NEXT gate's command, and "
                       "the check refused while naming two gates neither of "
                       "which was the one edited."),
            Probe("ci-floor.continuation-inside-an-arm-command",
                  _a_continuation_inside_an_arm_command,
                  script("python3", "scripts/ci_floor_check.py"),
                  "floor gate(s) are invoked by CI on",
                  polarity="accept",
                  note="The direction the fix could get wrong, and why the "
                       "continuation is a PIECE the scanner emits rather than "
                       "a deletion. `gate_commands` extracts with a class "
                       "that stops at a backslash, so a command left unjoined "
                       "loses everything after it and the arm command CI runs "
                       "verbatim reads as absent. Four arms in the runner are "
                       "written this way today."),
            Probe("ci-floor.gates-entry-missing-a-field",
                  lambda box: _a_gates_entry_the_reader_cannot_use(
                      box, '"probe-extra|no"'),
                  script("python3", "scripts/ci_floor_check.py"),
                  "which is not `name|needs_gpu|description`",
                  note="The runner reads three fields and an entry with two "
                       "leaves `desc` empty there and a row this file would "
                       "have to guess at here. Refused rather than guessed, "
                       "on the same argument as the name class above."),
            Probe("ci-floor.gates-gpu-column-unknown",
                  lambda box: _a_gates_entry_the_reader_cannot_use(
                      box, '"probe-extra|maybe|a third value for the column"'),
                  script("python3", "scripts/ci_floor_check.py"),
                  "in the GPU column, which is neither",
                  note="`gpu_gates` reads that column to decide which "
                       "excluded gate CI may not run at all under deviation "
                       "D-04, and an unrecognised value reads there as `no`, "
                       "which is the permissive answer. The runner's own "
                       "comment above the array declares the two values."),
            Probe("ci-floor.gates-array-unreadable",
                  lambda box: box.substitute(
                      "bin/ocelli.sh", "GATES=(\n", "GATE_LIST=(\n"),
                  script("python3", "scripts/ci_floor_check.py"),
                  "carries no `GATES=(`",
                  note="The fail-closed half of reading the array. A reader "
                       "that found nothing and reported agreement would say "
                       "the floor is covered about a list it could not read, "
                       "which is the shape this repository refuses "
                       "everywhere else."),
            Probe("ci-floor.comment-inside-the-gates-array",
                  _a_comment_inside_the_gates_array,
                  script("python3", "scripts/ci_floor_check.py"),
                  "floor gate(s) are invoked by CI on",
                  polarity="accept",
                  note="The direction the entry reader could get wrong. bash "
                       "ignores a comment and a blank line inside an array, "
                       "so a reader demanding one quoted entry per line would "
                       "refuse a legitimate runner. The array is read as "
                       "shell WORDS by the same scanner the arms are read "
                       "with, which is what makes both true at once."),
            Probe("ci-floor.comment-only",
                  lambda box: _delete_ci_step(box, leave_comment=True),
                  script("python3", "scripts/ci_floor_check.py"),
                  "and nothing in",
                  note="A YAML comment naming the gate, with the real step "
                       "deleted. The claim the floor makes is that CI RUNS "
                       "the gate, and a comment runs nothing. This was G-01 "
                       "and failed until S03: the check was a plain substring "
                       "test over the whole workflow file, which a comment "
                       "satisfied, and which `gate guards` also satisfied "
                       "from inside `gate guards-deep`."),

            # -- the workflow is YAML, and it was read by hand -------------
            Probe("ci-floor.step-keys-in-the-other-order",
                  _step_keys_in_the_other_order,
                  script("python3", "scripts/ci_floor_check.py"),
                  "is behind a condition that does not run it on",
                  note="The twelfth pass's first route and the only one no "
                       "spelling rule could have closed. `run_commands` "
                       "attached whatever `if:` it had seen SO FAR, so "
                       "`- run: bin/ocelli.sh gate guards` followed by its "
                       "`if:` exited 0 while the identical two lines in the "
                       "other order exited 1. A YAML mapping has no key "
                       "order, so one workflow got two answers, and the gate "
                       "it got them on watches every other gate. "
                       "`ci-floor.event-gated` is the same condition written "
                       "the other way round and is what proves the difference "
                       "was the ORDER."),
            Probe("ci-floor.quoted-if-key",
                  _a_quoted_if_key,
                  script("python3", "scripts/ci_floor_check.py"),
                  "is behind a condition that does not run it on",
                  note="The same route spelled `\"if\":`, with the key above "
                       "the `run:` so that order is not what carries it. The "
                       "reader's pattern was `^\\s*(?:-\\s+)?if:` while its "
                       "own `on:` head pattern spelled "
                       "`(?:on|\"on\"|'on'|true)`, so this file knew keys may "
                       "be quoted in one function and not in the other. "
                       "Measured at exit 0."),
            Probe("ci-floor.flow-mapping-run-before-if",
                  _a_flow_mapping_step_with_run_first,
                  script("python3", "scripts/ci_floor_check.py"),
                  "is behind a condition that does not run it on",
                  note="Route 1's third spelling, a multi-line flow mapping "
                       "with `run` before `if`. The block form and the flow "
                       "form are one node to a parser and were two answers to "
                       "a line reader. Measured at exit 0."),
            Probe("ci-floor.folded-run-scalar",
                  _a_folded_run_scalar_narrowing_a_command,
                  script("python3", "scripts/ci_floor_check.py"),
                  "and nothing in",
                  note="The seventh pass's hole reached by changing one "
                       "character. A `run: >` folds its body into one line and "
                       "the reader split a block scalar per LINE, so a "
                       "narrowed command became two commands and the argv "
                       "equality matched the first. MEASURED at exit 0, where "
                       "`ci-floor.widened-ci-step` writes the same narrowing "
                       "on one plain line and is refused at exit 1."),
            Probe("ci-floor.quoted-event-key",
                  _a_quoted_event_key_in_on,
                  script("python3", "scripts/ci_floor_check.py"),
                  "is behind a condition that does not run it on",
                  note="Route 3. `\"pull_request\":` in the `on:` block "
                       "narrowed the event set the floor is checked against, "
                       "so with the `guards` step gated to push the check "
                       "printed \"all 25 floor gate(s) are invoked by CI on "
                       "push\" at exit 0. The head pattern already allowed a "
                       "quoted key and the body scan did not, which is one "
                       "rule written twice."),
            Probe("ci-floor.gate-name-inside-a-run-string",
                  _a_gate_name_inside_a_run_string,
                  script("python3", "scripts/ci_floor_check.py"),
                  "and nothing in",
                  note="Route 4a, and it is the comment-only lesson one "
                       "language along. A gate name was matched anywhere in a "
                       "`run:` line and a string is anywhere, so `echo \"... "
                       "run bin/ocelli.sh gate panic locally\"` satisfied the "
                       "gate at exit 0 with the real step deleted. `panic` is "
                       "HLD section 23's wasm panic-hook proof, the one "
                       "property no native test can observe. `shell_pieces` "
                       "already put that string in a span and this file used "
                       "it on `bin/ocelli.sh` and never on a `run:` body."),
            Probe("ci-floor.run-key-under-with",
                  _a_run_key_under_with,
                  script("python3", "scripts/ci_floor_check.py"),
                  "and nothing in",
                  note="Route 4b. A `run:` was a command at any depth, so an "
                       "action INPUT called `run` under `with:` satisfied the "
                       "gate at exit 0. GitHub hands that string to the "
                       "action and runs no shell with it. A `run:` is reached "
                       "as `jobs.<id>.steps[n].run` now and nowhere else."),
            Probe("ci-floor.workflow-unparseable",
                  _an_unparseable_workflow,
                  script("python3", "scripts/ci_floor_check.py"),
                  "cannot be parsed as YAML",
                  note="The first of the two refusals the parse introduces, "
                       "and it is a fail-open in its own right rather than "
                       "only a fail-closed half. MEASURED against the line "
                       "reader: `- run: [bin/ocelli.sh gate guards`, which no "
                       "YAML parser accepts and which GitHub Actions "
                       "therefore cannot run at all, left the check at exit 0 "
                       "reporting the whole floor covered, because the text "
                       "after `run:` still held the gate name. GitHub reads "
                       "this file with a YAML parser, so a file no parser can "
                       "read is a workflow that does not run, and reporting "
                       "coverage over whatever a line scanner salvaged from "
                       "it is the widest false green available here. It arrives under the same `FAIL:` header as "
                       "every other refusal rather than as a traceback, which "
                       "is the presentation the fifth pass fixed for the "
                       "runner's parsers."),
            Probe("ci-floor.run-that-is-not-a-scalar",
                  _a_run_that_is_not_a_scalar,
                  script("python3", "scripts/ci_floor_check.py"),
                  "which this reader cannot use",
                  note="The second refusal the parse introduces. The tree is "
                       "readable and the step's shape is not one GitHub "
                       "accepts, so it is refused by name rather than read as "
                       "a smaller workflow. A shape skipped here is a step "
                       "whose gate then reads as uninvoked, or worse as "
                       "covered by whatever was read in its place, which is "
                       "the omission-rather-than-refusal shape the eleventh "
                       "pass removed from the GATES reader."),
            Probe("ci-floor.quoted-run-scalar",
                  _a_quoted_run_scalar,
                  script("python3", "scripts/ci_floor_check.py"),
                  "floor gate(s) are invoked by CI on",
                  polarity="accept",
                  note="The first of five legitimate workflows the line "
                       "reader REFUSED, and a guard that refuses a legitimate "
                       "state is the runbook's own sentence. Everything after "
                       "`run:` was the command, quotes included, so the argv "
                       "comparison saw `\"python3` and reported the gate "
                       "uninvoked while CI ran it. Measured at exit 1."),
            Probe("ci-floor.block-scalar-indentation-indicator",
                  _a_block_scalar_with_an_indentation_indicator,
                  script("python3", "scripts/ci_floor_check.py"),
                  "floor gate(s) are invoked by CI on",
                  polarity="accept",
                  note="The second. The reader compared the text after `run:` "
                       "against six literal block headers and `|2` is in none "
                       "of them, so the body was never read as a body and the "
                       "command vanished. An indentation indicator is "
                       "ordinary YAML and produces an identical value."),
            Probe("ci-floor.flow-mapping-step-is-permitted",
                  _a_flow_mapping_step,
                  script("python3", "scripts/ci_floor_check.py"),
                  "floor gate(s) are invoked by CI on",
                  polarity="accept",
                  note="The third, and the direction "
                       "`ci-floor.flow-mapping-run-before-if` could get "
                       "wrong. A repair that refused the flow form outright "
                       "would pass that probe and refuse this workflow, which "
                       "is the trade the dependency-free option would have "
                       "had to make on three of these five."),
            Probe("ci-floor.comment-after-an-if",
                  _a_comment_after_an_if,
                  script("python3", "scripts/ci_floor_check.py"),
                  "floor gate(s) are invoked by CI on",
                  polarity="accept",
                  note="The fourth and the worst of them, because the refusal "
                       "QUOTED the condition back at its author. The comment "
                       "was part of the condition text, `_permits` could not "
                       "read the result, and the message said the gate does "
                       "not run on the events that condition plainly runs on. "
                       "A reader who trusted the message would have gone and "
                       "looked at a correct condition."),
            Probe("ci-floor.on-as-a-block-sequence",
                  _on_as_a_block_sequence,
                  script("python3", "scripts/ci_floor_check.py"),
                  "floor gate(s) are invoked by CI on",
                  polarity="accept",
                  note="The fifth. GitHub documents this as `on: [push, "
                       "pull_request]` and a block sequence is the same node "
                       "laid out over lines. `workflow_events` handled the "
                       "mapping and the inline list, its docstring named "
                       "those two, and this third shape read as declaring no "
                       "automatic event, which refused the WHOLE floor at "
                       "once with a message about the workflow being manual."),
            Probe("ci-floor.background-operator-in-an-arm",
                  _a_background_operator_in_a_gate_arm,
                  script("python3", "scripts/ci_floor_check.py"),
                  "so it cannot demand those commands step by step",
                  note="**The fourteenth route, and it is the sixth, seventh "
                       "and eighth passes with a different operator.** bash's "
                       "`&` terminates a list exactly as `;` does and "
                       "`STATEMENT_BREAK` carried `&&` and no `&`, so `A & B` "
                       "was ONE statement whose head is `A` and a head that is "
                       "a `COMMAND_PREFIXES` prefix took `B` out of "
                       "`unseen_commands` with it. MEASURED: the `&&` before "
                       "`node --test` in the `bench` arm rewritten as `&` on "
                       "one line, with the gate-name step replaced by the "
                       "arm's two extractable commands, gave `bash -n` 0 and "
                       "the check exit 0 printing \"every command in each "
                       "gate's arm\", `bench` gone from the named-only list "
                       "and six node suites out of CI. The oracle in "
                       "`scripts/tests/test_guard_readers.py` could not see "
                       "it: `scanner_keeps_in_the_arm` tests where the arm "
                       "ENDS and every marker was inside the extent either "
                       "way. `scanner_runs_in_the_arm` is what reaches it."),
            Probe("ci-floor.redirection-in-an-arm-is-permitted",
                  _a_redirection_in_a_gate_arm,
                  script("python3", "scripts/ci_floor_check.py"),
                  "floor gate(s) are invoked by CI on",
                  polarity="accept",
                  note="The direction the `&` fix could get wrong, and the "
                       "naive spelling DID get it wrong. `&` is the second "
                       "character of `>&` and `<&` and the first of `&>`. "
                       "MEASURED with `r\"[\\n;{}()]|&&|\\|\\||\\||&\"` over "
                       "the real runner: `unseen['panic']` grew the entry "
                       "`'2'`, a file descriptor reported as a command CI does "
                       "not run, out of the `panic` arm's own `echo "
                       "\"wasm-pack "
                       "is not installed. ...\" >&2`. It cost no exit code "
                       "there only because `panic` already holds unseen "
                       "commands and CI names the gate, so an arm whose only "
                       "unextractable text was a redirection would have "
                       "refused a legitimate state."),
            Probe("ci-floor.gate-name-in-a-heredoc-body",
                  _a_gate_name_in_a_heredoc_body,
                  script("python3", "scripts/ci_floor_check.py"),
                  "and nothing in",
                  note="Route 4a of the twelfth pass in the spelling that pass "
                       "did not close. `run_commands` read a `run:` body one "
                       "LINE at a time while the workflow itself was parsed, "
                       "so the cross-line state that makes a here-document "
                       "body DATA was discarded. MEASURED with the "
                       "`bin/ocelli.sh gate panic` step rewritten as `cat "
                       "<<'EOF'` / the invocation / `EOF`: exit 0, and bash "
                       "confirms the runner is never called. `panic` is HLD "
                       "section 23's wasm panic-hook proof, the one property "
                       "no native test can observe. The continuation spelling, "
                       "`echo not \\\\` then the invocation, reaches the same "
                       "place and bash prints `not bin/ocelli.sh gate panic`."),
            Probe("ci-floor.continued-ci-command-is-permitted",
                  _a_continued_command_in_a_ci_step,
                  script("python3", "scripts/ci_floor_check.py"),
                  "floor gate(s) are invoked by CI on",
                  polarity="accept",
                  note="The FALSE REFUSAL half of the same line of code, which "
                       "is why the fix arrives with an accept probe. Read line "
                       "by line, `python3 "
                       "scripts/staged_content_check.py \\\\` "
                       "and `--tracked` are two commands and neither is the "
                       "arm's, so the `content` gate read as uninvoked. "
                       "MEASURED at exit 1, while bash runs it as one "
                       "command."),
            Probe("ci-floor.continue-on-error-on-a-gate-step",
                  _continue_on_error_on_a_gate_step,
                  script("python3", "scripts/ci_floor_check.py"),
                  "because it is not guaranteed to run it and report its failure",
                  note="`continue-on-error` was in the parsed tree and nothing "
                       "read it. The string occurred nowhere in `scripts/`, in "
                       "`docs/lld/guards.md` or in the runbook. MEASURED as "
                       "valid YAML leaving the check at exit 0 with the gate "
                       "reported covered. `--floor` claims to be what CI runs, "
                       "and a step whose failure cannot fail the run does not "
                       "run the gate in the sense that claim means, on the "
                       "gate that watches every other gate, in one line that "
                       "reads as tolerating flakiness."),
            Probe("ci-floor.continue-on-error-on-the-job",
                  _continue_on_error_on_the_job,
                  script("python3", "scripts/ci_floor_check.py"),
                  "because it is not guaranteed to run it and report its failure",
                  note="The same key one level up, where a reader looking at "
                       "the STEP sees nothing at all, and it takes every step "
                       "in the job with it. Both levels are read now, which is "
                       "why there are two probes rather than one: the key is "
                       "reached through a different node of the parsed tree in "
                       "each and a repair could close either alone."),
            Probe("ci-floor.gate-step-failure-swallowed",
                  _a_gate_step_whose_failure_is_swallowed,
                  script("python3", "scripts/ci_floor_check.py"),
                  "because it is not guaranteed to run it and report its failure",
                  note="`|| true` appended to the run, the third route to the "
                       "same end. The step is there, it names the gate, bash "
                       "runs the gate and the step's exit status is `true`'s. "
                       "This one was arguably inside the declared limit, that "
                       "the reader \"splits on the boolean operators without "
                       "evaluating them\", and the other two were covered by "
                       "nothing. `_tolerated_statements` is measured against "
                       "`bash -e` rather than read out of the errexit "
                       "paragraph, because the obvious reading of that "
                       "paragraph is wrong: `false && true` followed by "
                       "another line exits 0."),
            Probe("ci-floor.gate-after-swallowed-and-condition",
                  _a_gate_after_a_swallowed_and_condition,
                  script("python3", "scripts/ci_floor_check.py"),
                  "an earlier `&&` means it runs only when the left-hand side succeeds",
                  note="The gate is the right side of `false && gate`, with "
                       "a later successful statement. bash exits 0 without "
                       "running the gate. The scanner must discredit the "
                       "invocation without also rejecting a terminal `cd x "
                       "&& gate`, whose failed prefix makes the step red."),
            Probe("ci-floor.custom-shell-template-on-a-gate-step",
                  _a_custom_shell_template_on_a_gate_step,
                  script("python3", "scripts/ci_floor_check.py"),
                  "sets a `shell:` on step",
                  note="The fourteenth pass's first route, and it is the "
                       "`continue-on-error` family in a key nobody reads as "
                       "tolerating anything. The step is untouched, it names "
                       "the gate, and `bash {0}` is still bash with NO `-e`. "
                       "MEASURED, status read from the shell: a file holding "
                       "`false` then `echo AFTER` exits 1 under `bash -e "
                       "<file>` and 0 under `bash <file>`, so every statement "
                       "in the body is swallowed, and the check exited 0 with "
                       "the key planted on the real `bin/ocelli.sh gate "
                       "guards` step. `python` and `pwsh` fail closed without "
                       "this rule, neither being bash, which is why the "
                       "refusal is by NAME against a measured set rather than "
                       "a list of bad values."),
            Probe("ci-floor.measured-shell-on-a-gate-step",
                  _a_measured_shell_on_a_gate_step,
                  script("python3", "scripts/ci_floor_check.py"),
                  "floor gate(s) are invoked by CI on",
                  polarity="accept",
                  note="The direction a refusal-by-name can get wrong. "
                       "`shell: bash` is `bash --noprofile --norc -eo pipefail "
                       "{0}`, which is STRICTER than the default `bash -e "
                       "{0}`: errexit is present and pipefail is added. "
                       "MEASURED at exit 1 for `false` then `echo AFTER` under "
                       "that argv. A check that refused every `shell:` it saw "
                       "would refuse a workflow written more carefully than "
                       "the one it accepts, which is the runbook's own "
                       "sentence about a guard that fails on everything."),
            Probe("ci-floor.custom-shell-template-for-the-workflow",
                  _a_custom_shell_template_for_the_whole_workflow,
                  script("python3", "scripts/ci_floor_check.py"),
                  "sets `defaults.run.shell:` on the workflow",
                  note="The same template written ONCE at workflow level, "
                       "touching no step, and it takes every `run:` in the "
                       "file with it. That is "
                       "`ci-floor.continue-on-error-on-the-job`'s argument one "
                       "level further out: a reader looking at the gate step "
                       "sees nothing at all, and the key is reached through a "
                       "different node of the parsed tree, so a repair could "
                       "close the step key and leave this open. MEASURED at "
                       "exit 0 before the fix."),
            Probe("ci-floor.custom-shell-template-for-the-job",
                  _a_custom_shell_template_for_the_job,
                  script("python3", "scripts/ci_floor_check.py"),
                  "sets `defaults.run.shell:` on the job",
                  note="The third and last place `shell:` is settable, and it "
                       "is a lookup of its own rather than a spelling of "
                       "either other one: the job's value overrides the "
                       "workflow's and the step's overrides both, so the three "
                       "are read at three sites and a repair could close any "
                       "two. Deleting the line that falls back from the job to "
                       "the workflow leaves this probe red and takes "
                       "`ci-floor.custom-shell-template-for-the-workflow` to "
                       "HARNESS, and reading no job `defaults:` at all does "
                       "the reverse, which is what says the two are not one "
                       "probe written twice."),
            Probe("ci-floor.set-plus-e-before-a-gate-step",
                  _a_set_plus_e_before_a_gate_invocation,
                  script("python3", "scripts/ci_floor_check.py"),
                  "a `set`",
                  note="`|| true` written as a shell OPTION rather than as an "
                       "operator, so the separator reading in "
                       "`_tolerated_statements` cannot see it: the statement's "
                       "own separators are newlines and nothing about the "
                       "statement is unusual. MEASURED under `bash -ec`: `set "
                       "+e` then `false` then `echo AFTER` exits 0, where "
                       "`false` then `echo AFTER` exits 1. It takes the rest "
                       "of the body with it, which is what makes it worse "
                       "than the `|| true` the thirteenth pass measured."),
            Probe("ci-floor.errexit-restored-before-a-gate-step",
                  _errexit_restored_before_a_gate_invocation,
                  script("python3", "scripts/ci_floor_check.py"),
                  "a `set`",
                  note="The direction a `set +e` head test would get wrong. A "
                       "body that turns errexit off and back on runs the gate "
                       "under errexit, so the gate's red fails the step and CI "
                       "runs it in the sense `--floor` means. MEASURED under "
                       "`bash -ec`: `set +e` then `set -e` then `false` then "
                       "`echo AFTER` exits 1, against the 0 the probe above "
                       "measures. `_errexit_switch` is a reader rather than a "
                       "substring test for the row beside it: `set +o "
                       "pipefail` turns errexit off in neither direction and "
                       "`+e` inside `+eu` turns it off."),
            Probe("ci-floor.gate-inside-an-if-condition",
                  _a_gate_invocation_in_an_if_condition,
                  script("python3", "scripts/ci_floor_check.py"),
                  "the shell keyword `if`",
                  note="The runner is still at a statement head, so "
                       "`invoked_gates` still sees it and the shape reads as "
                       "an invocation to anyone counting invocations. errexit "
                       "does not fire on a command whose status is being "
                       "tested: MEASURED under `bash -ec`, `if false; then "
                       "true; fi` then `echo AFTER` exits 0. The gate runs, "
                       "its red is read as a branch, and the step is green."),
            Probe("ci-floor.gate-inside-an-if-body",
                  _a_gate_invocation_in_an_if_body,
                  script("python3", "scripts/ci_floor_check.py"),
                  "the shell keyword `if`",
                  note="An ACCEPT probe until the S03 review's fifteenth "
                       "pass, on the argument that a `then` body runs under "
                       "errexit. It does, WHEN IT RUNS, and that answers the "
                       "wrong question: the same construct with `if false` "
                       "never calls the gate and this file counted it "
                       "invoked. Five further shapes of that class were "
                       "measured at exit 0 in the same pass, including a "
                       "`case` arm, a function body and a statement after "
                       "`exit`, where the runner cannot execute at all. The "
                       "question is whether the shell is GUARANTEED to run "
                       "the command, and a compound body is not. The cost is "
                       "a false refusal that names the gate, and "
                       "`.github/workflows/ci.yml` carries 0 compound "
                       "statements in its `run:` bodies."),
            Probe("ci-floor.gate-in-a-function-body",
                  _a_gate_invocation_in_a_function_body,
                  script("python3", "scripts/ci_floor_check.py"),
                  "carries a `(`",
                  note="A TOTAL bypass rather than a discarded failure. The "
                       "runner is never executed at all, and the check "
                       "reported every floor gate invoked at exit 0. Found by "
                       "the S03 review's fifteenth pass, which measured the "
                       "grammar of the generated oracle rather than the "
                       "reader, and found six contexts the grammar had no "
                       "production for."),
            Probe("ci-floor.gate-in-an-unmatched-case-arm",
                  _a_gate_invocation_in_a_case_arm,
                  script("python3", "scripts/ci_floor_check.py"),
                  "the shell keyword `case`",
                  note="The `case` arm is the shape a real workflow would "
                       "plausibly carry, since gating a step on `$RUNNER_OS` "
                       "is ordinary. On every runner but the named one the "
                       "gate does not run, and nothing said so."),
            Probe("ci-floor.gate-after-a-top-level-exit",
                  _a_gate_invocation_after_exit,
                  script("python3", "scripts/ci_floor_check.py"),
                  "a `exit`",
                  note="Unreachable code, which is the one shape where no "
                       "condition and no status is involved at all: the "
                       "statement simply cannot execute. It was counted."),
            Probe("ci-floor.shopt-unsets-errexit",
                  _shopt_unsets_errexit_before_a_gate,
                  script("python3", "scripts/ci_floor_check.py"),
                  "a `shopt`",
                  note="`shopt -o` writes the `set -o` option set, so this is "
                       "`set +o errexit` in a spelling `_errexit_switch` did "
                       "not read. The `set` family was measured exhaustively "
                       "in the fourteenth pass and `shopt` was not considered "
                       "at all, which is the enumeration failure one level up "
                       "from the one that pass fixed."),
            Probe("ci-floor.scoped-set-e-does-not-restore",
                  _a_scoped_set_e_that_does_not_restore,
                  script("python3", "scripts/ci_floor_check.py"),
                  "a `set`",
                  note="The fail-OPEN half of the subshell limit, which "
                       "`_errexit_exempt` and this catalogue both declared as "
                       "though both halves were fail-closed. A `set -e` "
                       "inside `( )` is scoped to the subshell and restores "
                       "nothing in the parent, so reading it as a restore "
                       "counted the gate. The declared half does hold and is "
                       "measured: a `set +e` inside an uncalled function "
                       "still refuses."),
            Probe("ci-floor.gate-in-a-case-arm-inside-a-loop",
                  _a_gate_in_a_case_arm_inside_a_loop,
                  script("python3", "scripts/ci_floor_check.py"),
                  "the shell keyword `for`",
                  note="The shape that measured the FIFTEENTH pass's own "
                       "nesting rule as a head test. `do case ... in z` hides "
                       "the `case` behind the `do`, so the `)` read as a "
                       "subshell close and the depth returned to zero. Found "
                       "by fuzzing the rule rather than by reading it, which "
                       "is how the class this repository keeps finding gets "
                       "found."),
            Probe("ci-floor.gate-after-an-elif-chain",
                  _a_gate_after_an_elif_chain,
                  script("python3", "scripts/ci_floor_check.py"),
                  "the shell keyword `if`",
                  note="The false-refusal direction of the same defect and "
                       "the reason `elif` is a net CLOSE. Two `then` and one "
                       "`fi` left the depth above zero for the rest of the "
                       "body, so a genuine top-level invocation after the "
                       "`fi` was refused. A guard that refuses a legitimate "
                       "state is as useless as one that refuses nothing."),
            Probe("ci-floor.negated-gate-step",
                  _a_negated_gate_invocation,
                  script("python3", "scripts/ci_floor_check.py"),
                  "a `!` negation",
                  note="The third errexit-exempt context and the smallest edit "
                       "of the three: one character. MEASURED under `bash "
                       "-ec`: `! false` then `echo AFTER` exits 0. The gate's "
                       "red becomes the step's green and its green becomes the "
                       "step's red, so the step is not merely tolerant of the "
                       "gate failing, it is wired backwards, and a reader of "
                       "`ci.yml` still sees the gate invoked."),
            Probe("ci-floor.unclosed-quote-in-a-ci-step",
                  _an_unclosed_quote_in_a_ci_step,
                  script("python3", "scripts/ci_floor_check.py"),
                  "opened and never closed",
                  note="The refusal that arrived with the whole-body scan. An "
                       "unclosed span swallows everything after it into one "
                       "piece, which can only HIDE commands and therefore only "
                       "cause refusals, so the direction was never in doubt. "
                       "The MESSAGE was: without this the check names "
                       "whichever gate went missing and sends its reader to "
                       "`bin/ocelli.sh` for a defect in `ci.yml`. That is "
                       "`_arm_end`'s argument one file along, and bash will "
                       "not run the body either."),
            Probe("ci-floor.pyyaml-absent", None,
                  script("python3", "-S", "scripts/ci_floor_check.py"),
                  "PyYAML is not installed",
                  control=script("python3", "scripts/ci_floor_check.py"),
                  note="The dependency's own failure mode, and the reason it "
                       "is a refusal rather than a fallback. `-S` skips "
                       "`site`, so site-packages is off the path and the "
                       "import fails exactly as it fails on a machine that "
                       "never installed it. What must NOT happen is a quiet "
                       "return to the line-by-line reader, which is why there "
                       "is no `except ImportError` anywhere in that file: the "
                       "reader it replaced had four measured fail-open routes "
                       "and a fallback to it would be a floor gate that "
                       "silently checks less wherever a dependency is "
                       "missing. The control is the same file run WITHOUT "
                       "`-S`, which exits 0, so this probe discriminates "
                       "between the dependency being absent and the check "
                       "being broken. Its one assumption is that PyYAML lives "
                       "in site-packages rather than beside the standard "
                       "library, and if that is ever false here the probe "
                       "reports HARNESS rather than passing quietly."),
        ),
        limit="The non-floor rule exempts a gate `bin/ocelli.sh` marks YES in "
              "its GPU column, and deviation D-04 is why such a gate is "
              "excluded from the floor. That column is not in the "
              "declared-constant "
              "ratchet. Marking `guards-deep|YES|` would therefore exempt it "
              "without this check noticing. It is left as a limit rather than "
              "recorded, because the column is a semantic claim in the "
              "runner's own gate table where a false entry reads as false to "
              "a person, and because `NOT_IN_FLOOR` and the runner's "
              "exclusion list are both watched, so the OTHER routes out of "
              "the floor are closed. The second limit is that this file "
              "cannot evaluate `github.ref`, so a step behind a condition "
              "naming a branch counts on no event and the OK line prints the "
              "events it PROVED rather than the events that can happen. No "
              "step in `.github/workflows/ci.yml` sits behind such a "
              "condition today, so the limit currently drops nothing, and "
              "this sentence says so rather than naming a job. It named one "
              "until the S03 review's tenth pass, and the job had been "
              "deleted a pass earlier: it said what this file proves about "
              "`guards-deep` is that CI runs it on `workflow_dispatch`, and "
              "that the push-to-main half is unproven, while the check prints "
              "`pull_request, push, workflow_dispatch` for that gate because "
              "the step moved into the unconditional `guards` job. Both "
              "halves were false, in a declared limit, which this project "
              "treats as load-bearing. The third limit is the arm-command "
              "extractor's own "
              "vocabulary. It recognises `python3 `, `npm run `, `cargo ` and "
              "`ci/`, so `node`, `wasm-pack` and `\"$0\"` are invisible and "
              "the check cannot demand those commands of CI step by step. "
              "That was declared as a limit and taken on trust until the S03 "
              "review's sixth pass measured it open: replacing "
              "`- run: bin/ocelli.sh gate bench` with its two extractable "
              "commands left the check at exit 0 and five node test files out "
              "of CI. The vocabulary is unchanged and the CONSEQUENCE is now "
              "a rule: `unseen_commands` reports what the extractor cannot "
              "see and a gate holding one of those is refused unless a step "
              "invokes it by name, per event. So the remaining limit is only "
              "that the refusal names the gate rather than the command, and "
              "the `all([])` claim still holds, because `panic`, `native` and "
              "`oracle` still yield no extractable command and "
              "`ci-floor.no-arm-command-gate-behind-a-condition` is what "
              "watches `bool(arm)`. The fourth limit STATED THE WRONG "
              "CONSEQUENCE until the seventh pass. It said a statement whose "
              "first word is in `SHELL_NOISE` is not the work, so an arm that "
              "did its work inside an `if` or a `for` \"would be read as "
              "having none\", and that is true only when the WHOLE arm is "
              "inside the `if`. The measured shape is narrower and worse: "
              "`if node --test ...; then true; fi` is one statement whose head "
              "is a keyword, so dropping the head dropped the command and left "
              "every OTHER command in the arm visible, which is a gate that "
              "reads as fully covered with one command gone. The head is "
              "dropped and the remainder RE-SCANNED now, `SHELL_INTRODUCERS` "
              "and `SHELL_NOISE` are the two halves of that split, and "
              "`ci-floor.work-inside-an-if` watches it. What was left as a "
              "limit was the split itself, that a builtin's remainder is "
              "treated as arguments, so a command hidden after `command` or "
              "`eval` in a form this file does not model would still be "
              "invisible. `command` was HALF of that named pair and it was "
              "live: MEASURED in the eighth pass, rewriting the `bench` arm's "
              "`node --test` line as `command node --test ...` gave `unseen "
              "bench: None` and exit 0 with the gate-name step expanded, five "
              "node suites out of CI. It has a reader now, "
              "`command_builtin_runs`, which treats `-v` and `-V` as a lookup, "
              "steps over `-p` and `--`, re-scans what is left and fails "
              "CLOSED on an option it does not model. "
              "`ci-floor.work-behind-the-command-builtin` and "
              "`ci-floor.lookup-with-the-command-builtin` watch both "
              "directions. What remains of the split is any OTHER head whose "
              "remainder is really a command, and neither `eval` nor "
              "`command` is one of them any more. The fifth limit is the arm "
              "parser's own fail-opens, and the eighth pass called them two "
              "when two was not the count. FIVE are closed and probed now. "
              "`NESTED_CASE` carried a `\\b` in front of an alternation "
              "containing `!`, which needs a word character before it, so "
              "`&& ! case` matched nothing. `SHELL_COMMENT` ran AFTER `ARM` "
              "had matched, so a `;;` inside a shell comment ended the arm "
              "before the comment was stripped. The ninth pass measured three "
              "more, each dropping a real trailing command at exit 0 with "
              "`sh -n` accepting the file: a `;;` inside a QUOTED STRING, "
              "which no amount of stripping reaches, and `while case` and "
              "`if case`, which are statement positions `SHELL_INTRODUCERS` "
              "already knew about and `NESTED_CASE`'s hand-written "
              "`then|do|else|elif|!` did not. The alternation is DERIVED from "
              "`SHELL_INTRODUCERS` now, so the two cannot drift again. "
              "**The claim that the arm's end, the statement split and the "
              "comment strip all use one scan was half true until the S03 "
              "review's eleventh pass.** They shared the rule for OPENING a "
              "span and the delimiter set. The rule for CLOSING one was "
              "written out three times and agreed only because all three were "
              "edited in one commit, which is the condition that claim says "
              "had been removed. There is one tokenizer now, "
              "`ci_floor_check.shell_pieces`, with a span STACK, and its "
              "callers consume pieces rather than reimplementing a close "
              "loop. It covers the single quote, the double quote, the "
              "backtick, a nesting-counted `$( ... )` and `${ ... }`, a "
              "backslash escape, a here-document body and the comment itself, "
              "so a `#` that opens a comment and a quote that opens a span "
              "are decided by one rule rather than by an ordering between "
              "two passes. `ci_floor_check.gate_entries` reads the GATES "
              "array with the same scanner, which is what removed the second "
              "copy of the gate-row regex from `scripts/guards/census.py`. "
              "**The seventh limit is what the tokenizer still does not "
              "model, and it was written as an ENUMERATION of two constructs "
              "until the S03 review's twelfth pass, which measured the "
              "enumeration wrong.** It named `$'...'` and a substitution "
              "inside a double quote and said the residue was those two. It "
              "was not. A here-document body was claimed as covered and was "
              "covered for a DELIMITER SUBSET only, which was where the "
              "twelfth fail-open lived. Process substitution was not modelled "
              "and not mentioned, and a regex pre-pass over line "
              "continuations ran BEFORE the tokenizer and appeared nowhere. "
              "An enumeration of a grammar's constructs is not a limit, it is "
              "a claim that the author thought of all of them, and twelve "
              "passes say that shape does not hold. So the limit is stated as "
              "what the reader CANNOT SEE and why. **It was then stated as ONE "
              "thing, that the scanner does not model compound commands, and "
              "one thing was not the count either: the S03 review's thirteenth "
              "pass measured the fourteenth route in a production the sentence "
              "did not mention.** That claim is accurate about `shell_pieces` "
              "and `shell_pieces` is not the whole shell reader. It is ONE "
              "tokenizer with FOUR hand-written productions on top of it, "
              "`STATEMENT_BREAK`, `NESTED_CASE`, the "
              "`SHELL_INTRODUCERS`/`SHELL_NOISE` split and "
              "`ARM_LABEL`/`GATE_INVOCATION`, and the route lived in the "
              "first. \"One tokenizer\" was achieved and \"one reader\" was "
              "not, and the limit read as if it had been. Per production, "
              "then. THE TOKENIZER models spans and words and does not model "
              "bash's COMPOUND COMMANDS, so it cannot tell a `(` that opens a "
              "subshell from one that ends a `case` pattern, and it cannot "
              "tell `((` arithmetic from `( (` nested subshells the way bash "
              "does, which is by attempting the arithmetic parse and "
              "backtracking. `$(case y in *) ... esac)` therefore closes at "
              "the pattern's `)` and the arm ends at the inner `;;`, which "
              "`NESTED_CASE` refuses and "
              "`scripts/tests/test_guard_readers.py` asserts is the refusal "
              "carrying the weight rather than the scan. `(( a << b ))` reads "
              "the `<<` as a here-document whose body then runs to the end of "
              "the region, which refuses, and a here-document written inside "
              "a substitution is not queued at all, its body being inside the "
              "same span. `$'...'` is a span so its EXTENT is right and its C "
              "escapes are not decoded, which lands a name outside "
              "`GATE_NAME` and refuses, and a continuation INSIDE a double "
              "quote is left in place, which reaches `runs_command`'s text "
              "comparison and refuses. THE STATEMENT SCANNER, "
              "`STATEMENT_BREAK` and `_split_statements`, sees the control "
              "operators and nothing else about a list. MEASURED: `coproc case "
              "x in *) : ;; esac` is accepted by `bash -n`, is MISSED by "
              "`NESTED_CASE`, and fails closed only because the statement "
              "scanner reports `coproc case x in *` as a command CI does not "
              "run, so the refusal that carries the weight there is not the "
              "one the compound-command sentence names. "
              "`_tolerated_statements`, which decides whose failure `bash -e` "
              "discards, reads the same separators and inherits every one of "
              "these blind spots. `NESTED_CASE` derives its alternation from "
              "`SHELL_INTRODUCERS`, so `time case` matches and `coproc case` "
              "does not, measured both ways. The "
              "`SHELL_INTRODUCERS`/`SHELL_NOISE` split is a list rather than a "
              "grammar, and what remains of it is any head other than `eval` "
              "and `command`, each of which was measured on the wrong side and "
              "each of which has a reader now. `ARM_LABEL` and "
              "`GATE_INVOCATION` both anchor at a statement head, so both "
              "inherit the statement scanner's residue rather than adding one. "
              "Every consequence above is fail-closed and each is asserted "
              "where it is rather than assumed away. **Was bash asked "
              "instead, and it can "
              "be.** `declare -f run_gate` is bash's own reparse. It is not "
              "the reader, for three measured reasons: `set -n` does not "
              "define functions, so `declare -f` needs the audited file "
              "EXECUTED, and this catalogue plants adversarial shell into "
              "that very file inside a disposable clone. The output is a "
              "pretty-printed form with no stability contract, differing "
              "between the two bash versions on this machine, `cat <<'EOF'` "
              "and `esac` under 5.3.15 against `cat  <<'EOF'` and `esac;` "
              "under 3.2.57, and it normalises neither spelling the twelfth "
              "pass measured, `<<\\\\EOF` coming back as `<<'EOF'` and "
              "`<<'EOF-1'` unchanged. bash IS asked, in "
              "`scripts/tests/test_guard_readers.py`, where every span-table "
              "row and the delimiter production is run as a synthetic arm of "
              "`echo` markers and what bash PRINTS is compared with what the "
              "scanner attributes to the arm. That found the backtick's "
              "`opens` flag wrong: `x=`printf '%s' 'a`b'`` is an error to "
              "bash, so a quote does not hide a closing backtick, and the "
              "scanner had been accepting a file bash refuses. MEASURED over "
              "both regions the scanner is used on: after comments are "
              "stripped the `run_gate` region carries 0 `$'`, 0 `$(`, 0 "
              "`${`, 0 `<<` and 0 backticks against 48 before, and the GATES "
              "array carries 0 of all five. What is NOT probed is the "
              "unbalanced-quote refusal in `_arm_end`, and it is probed: "
              "`ci-floor.unbalanced-quote-in-an-arm` plants the unclosed "
              "quote in the LAST arm, which is the only position from which a "
              "later quote in the region cannot close it. That dependence on "
              "position is the sixth limit, declared here rather than hidden: "
              "an unclosed quote in an EARLIER arm is closed by the next "
              "quote in the region and read as a very long arm, which the "
              "per-command rule then refuses for a different reason, measured "
              "at exit 1 with a message naming the wrong thing. "
              "**The eighth limit is the workflow's own grammar, and it was "
              "not declared at all until the S03 review's twelfth pass, which "
              "measured four fail-open routes and five refusals of workflows "
              "GitHub Actions runs correctly.** `.github/workflows/ci.yml` is "
              "PARSED now, with `yaml.BaseLoader`, which is deviation D-17 "
              "and the only third-party import in the CI floor. What remains "
              "a limit is what a parse does not decide. The gate-name match "
              "is anchored at a STATEMENT HEAD, so a real invocation this "
              "file cannot see at a head is not counted: `sh -c "
              "'bin/ocelli.sh gate x'` and `FOO=1 bin/ocelli.sh gate x` are "
              "refusals rather than passes, which is fail-CLOSED and names "
              "the gate. `_split_statements` splits on the boolean operators "
              "without evaluating them, so `false && bin/ocelli.sh gate x` "
              "counts as an invocation and never runs, and that is a shape "
              "nobody has measured in this repository rather than one that "
              "has been shown safe. **That sentence used to cover `|| true` as "
              "well and it should not have, which the S03 review's "
              "thirteenth pass measured.** A step whose FAILURE is "
              "discarded does not run the gate in the sense `--floor` "
              "means. `continue-on-error` on the step, the same key on "
              "the job, and `|| true` on the run were three plants that "
              "each left this check at exit 0 on the gate that watches "
              "every other gate, and the first two were covered by "
              "nothing at all: the string occurred nowhere in "
              "`scripts/`, in `docs/lld/guards.md` or in this runbook. "
              "Both keys are read now and `_tolerated_statements` "
              "answers the third, MEASURED against `bash -e` rather "
              "than read out of the errexit paragraph, whose obvious "
              "reading is wrong: `false && true` followed by another "
              "line exits 0. **The SHELL the body runs under was the "
              "next limit and the S03 review's fourteenth pass "
              "measured it open.** It said no step in "
              "`.github/workflows/ci.yml` set one, which was true, and "
              "that a `shell:` which is not a shell would be read as "
              "bash, which named the wrong danger. `python` and `pwsh` "
              "fail closed on their own, neither being bash. The value "
              "that does not is a CUSTOM TEMPLATE: `shell: bash {0}` "
              "is still bash and has no `-e`, MEASURED with a file "
              "holding `false` then `echo AFTER` at exit 1 under `bash "
              "-e <file>` and 0 under `bash <file>`, so every statement "
              "in the body is swallowed and the check exited 0 with the "
              "key on the real `bin/ocelli.sh gate guards` step. The "
              "same template written once at workflow level under "
              "`defaults:` took every `run:` in the file with it, also "
              "at exit 0. All three levels are read now and the value "
              "is refused BY NAME unless it is in `MEASURED_SHELLS`, "
              "which is `bash` and `sh` and is closed against values "
              "GitHub adds later. `ci-floor.custom-shell-template-on-a-"
              "gate-step` and `ci-floor.custom-shell-template-for-the-"
              "workflow` watch the two levels a repair could close "
              "separately, and `ci-floor.measured-shell-on-a-gate-step` "
              "watches the direction a refusal by name gets wrong, "
              "`shell: bash` being `bash --noprofile --norc -eo "
              "pipefail {0}` and therefore STRICTER than the default. "
              "The same pass measured the other half of the errexit "
              "reading, which `_tolerated_statements` could not see "
              "because it reads the separators AROUND a statement and "
              "these are properties of the statement's position: a "
              "`set +e` earlier in the body, an `if`, `elif`, `while` "
              "or `until` CONDITION, and a `!` negation, each measured "
              "under `bash -ec` at 0 where the plain command exits 1, "
              "each leaving the check at 0 with `guards` reported "
              "covered. `_errexit_exempt` answers all three and "
              "`ci-floor.set-plus-e-before-a-gate-step`, "
              "`ci-floor.gate-inside-an-if-condition` and "
              "`ci-floor.negated-gate-step` watch them one defence "
              "each, against `ci-floor.errexit-restored-before-a-gate-"
              "step` and `ci-floor.gate-inside-an-if-body` for the "
              "shapes that really do run the gate. What remains a limit "
              "there is stated in `_errexit_exempt` itself and both "
              "halves are fail-CLOSED, so each costs a refusal naming "
              "the gate rather than a pass: a `set +e` inside a `( )` "
              "subshell or a function body is scoped to it and this "
              "scanner models neither, so the exemption runs to the end "
              "of the body or to the next `set -e`, and a `then`, "
              "`else` or `do` ends the exemption wherever it appears, "
              "so a body using one of those words as a plain argument "
              "ends it early. `set -o pipefail` inside a body is not "
              "read, and that direction is fail-CLOSED too: pipefail "
              "makes a failure this file already treats as discarded "
              "reach the step, so the file counts LESS coverage than "
              "exists rather than more. A "
              "`continue-on-error` whose value is a `${{ }}` "
              "expression is treated as tolerating, on `_permits`' own "
              "rule: a value this file cannot read as harmless is not "
              "read as harmless. `on` is read as the string key, so the "
              "YAML 1.1 boolean spelling `true:` reads as no event block at "
              "all, which refuses with the top-level keys named. And the "
              "shapes the twelfth pass deliberately did NOT claim, because it "
              "could not establish them against a real parse, are anchors, "
              "the merge key, multi-document files and U+2028. The first "
              "three would now be answered by PyYAML rather than by this "
              "file, and a multi-document workflow raises a `YAMLError`, "
              "which `ci-floor.workflow-unparseable` is the probe for. That "
              "is a consequence rather than a claim and it is written here "
              "as one.",
    ),

    # -- D-04's chain, the part CI reads ------------------------------------
    Guard(
        id="ledger.assert",
        file="scripts/verify_ledger.py",
        gate="-",
        spec="deviation D-04 mechanism 1, and HLD 27.2 R6",
        refuses="A staged tree with no recorded gate run, a tree whose "
                "recorded corpus is red, a corpus state outside the declared "
                "set, malformed or red comparison evidence, a green report "
                "with failed views, input problems, coverage problems, "
                "absorbed divergences or absent views, a report missing one "
                "of those emitted fields, an invalid coverage count, "
                "contradictory unmeasured counts, any object outside the "
                "serializer's closed schema, duplicate JSON keys or record "
                "identifiers, a summary or aggregate hash that disagrees "
                "with the records, canonically identical input directories, "
                "impossible green attribution states, statistics that "
                "contradict their histograms or tolerance verdicts, zero "
                "judged views, and a required comparison record that is "
                "absent.",
        claims=(r"no verification recorded", r"the corpus is RED",
                r"corpus is ' ' for tree", r"--corpus must be one of",
                r"comparison report", r"non-finite JSON number",
                r"has invalid keys",
                r"is not a unique non-empty string array",
                r"version is not the integer 1",
                r"hashAlgorithms values are not non-empty strings",
                r"greenReport is not an object",
                r"channelCountByClass values are not positive integers",
                r"greenUnmeasuredQualifiers contains an invalid value",
                r"is not a finite non-negative number",
                r"semantics.greenUnmeasuredStates is not an array",
                r"green unmeasured state",
                r"report contract is invalid",
                r"comparison evidence is required for tree"),
        probes=(
            Probe("ledger.no-record", None,
                  script("python3", "scripts/verify_ledger.py", "assert"),
                  "no verification recorded for the staged tree",
                  polarity="refuse",
                  note="No mutation is needed and that is the point: the "
                       "sandbox carries no ledger, because the ledger is "
                       "gitignored per-clone evidence and `git ls-files` "
                       "therefore never copies it."),
            Probe("ledger.red-corpus", _ledger_red_corpus,
                  script("python3", "scripts/verify_ledger.py", "assert"),
                  "the corpus is RED for tree"),
            Probe("ledger.require-corpus", _ledger_absent_corpus,
                  script("python3", "scripts/verify_ledger.py", "assert",
                         "--require-corpus"),
                  "and this gate requires 'pass'"),
            Probe("ledger.bad-state", None,
                  script("python3", "scripts/verify_ledger.py", "record",
                         "--corpus", "probably"),
                  "--corpus must be one of",
                  control=script("python3", "scripts/verify_ledger.py",
                                 "record", "--corpus", "absent")),
            Probe("ledger.comparison-malformed", _malformed_comparison_report,
                  script("python3", "scripts/verify_ledger.py", "record",
                         "--comparison-report",
                         ".claude/probe-comparison.json"),
                  "comparison report is not valid JSON"),
            Probe("ledger.comparison-identity", _identity_comparison_report,
                  script("python3", "scripts/verify_ledger.py", "record",
                         "--comparison-report",
                         ".claude/probe-comparison.json"),
                  "not produced by the explicit candidate gate"),
            Probe("ledger.comparison-red", _red_comparison_report,
                  script("python3", "scripts/verify_ledger.py", "record",
                         "--comparison-report",
                         ".claude/probe-comparison.json"),
                  "comparison report is not green"),
            Probe("ledger.comparison-zero", _zero_judgement_comparison_report,
                  script("python3", "scripts/verify_ledger.py", "record",
                         "--comparison-report",
                         ".claude/probe-comparison.json"),
                  "comparison report judged zero views"),
            Probe("ledger.comparison-failed-count",
                  _failed_count_in_green_comparison_report,
                  script("python3", "scripts/verify_ledger.py", "record",
                         "--comparison-report",
                         ".claude/probe-comparison.json"),
                  "comparison report is green but has failed views"),
            Probe("ledger.comparison-coverage-problem",
                  _coverage_problem_in_green_comparison_report,
                  script("python3", "scripts/verify_ledger.py", "record",
                         "--comparison-report",
                  ".claude/probe-comparison.json"),
                  "comparison report is green but has coverage problems"),
            Probe("ledger.comparison-input-problem",
                  _problem_in_green_comparison_report,
                  script("python3", "scripts/verify_ledger.py", "record",
                         "--comparison-report",
                         ".claude/probe-comparison.json"),
                  "comparison report is green but has problems"),
            Probe("ledger.comparison-absorbed-divergence",
                  _absorbed_divergence_in_green_comparison_report,
                  script("python3", "scripts/verify_ledger.py", "record",
                         "--comparison-report",
                         ".claude/probe-comparison.json"),
                  "comparison report is green but has absorbed divergences"),
            Probe("ledger.comparison-missing-coverage-problems",
                  _missing_coverage_problems_in_comparison_report,
                  script("python3", "scripts/verify_ledger.py", "record",
                         "--comparison-report",
                         ".claude/probe-comparison.json"),
                  "comparison report root has invalid keys, missing=['coverageProblems']"),
            Probe("ledger.comparison-top-level-absent",
                  _top_level_absent_in_green_comparison_report,
                  script("python3", "scripts/verify_ledger.py", "record",
                         "--comparison-report",
                         ".claude/probe-comparison.json"),
                  "comparison report has absent views"),
            *_coverage_count_probes(),
            *_top_level_unmeasured_probes(),
            Probe("ledger.comparison-unmeasured-contradiction",
                  _contradictory_unmeasured_counts,
                  script("python3", "scripts/verify_ledger.py", "record",
                         "--comparison-report",
                         ".claude/probe-comparison.json"),
                  "comparison report unmeasured count disagrees with coverage"),
            *_report_shape_probes(),
            *_report_semantic_probes(),
            *_report_contract_probes(),
            *_green_unmeasured_state_probes(),
            Probe("ledger.comparison-duplicate-top-level-key",
                  lambda box: _duplicate_report_key(box, '"fail": 0'),
                  script("python3", "scripts/verify_ledger.py", "record",
                         "--comparison-report",
                         ".claude/probe-comparison.json"),
                  "duplicate JSON key 'fail'"),
            Probe("ledger.comparison-duplicate-nested-key",
                  lambda box: _duplicate_report_key(
                      box, '"id": "probe-view"'),
                  script("python3", "scripts/verify_ledger.py", "record",
                         "--comparison-report",
                         ".claude/probe-comparison.json"),
                  "duplicate JSON key 'id'"),
            Probe("ledger.comparison-nonfinite-number",
                  _nonfinite_report_number,
                  script("python3", "scripts/verify_ledger.py", "record",
                         "--comparison-report",
                         ".claude/probe-comparison.json"),
                  "non-finite JSON number NaN"),
            Probe("ledger.require-comparison", _ledger_without_comparison,
                  script("python3", "scripts/verify_ledger.py", "assert",
                         "--require-comparison"),
                  "comparison evidence is required"),
        ),
        limit="`assert` with a real record cannot be controlled green in the "
              "sandbox without recording one first, so the control for this "
              "invoke records a passing entry and then asserts.",
    ),
    Guard(
        id="ledger.trailer",
        file="scripts/verify_ledger.py",
        gate="-",
        spec="deviation D-04, the note that the trailer is unforgeable",
        refuses="Emitting a provenance trailer for a tree the ledger has no "
                "record for. It exits non-zero and prints NOTHING, which is "
                "what makes the trailer evidence rather than assertion.",
        claims=(),
        silent="This refusal is a bare `return 1` with no message, and the "
               "absence of output IS the mechanism. Runbook probe 16.",
        probes=(
            Probe("ledger.trailer-silent", None,
                  Invoke("verify_ledger trailer", _trailer_without_a_record),
                  "", note="The expectation is empty output and a non-zero "
                           "exit. The runner treats an empty `expect` as "
                           "\"the refusal has no words\" and asserts the "
                           "output is empty instead."),
        ),
    ),
    Guard(
        id="ledger.check-commit",
        file="scripts/verify_ledger.py",
        gate="-",
        spec="deviation D-04 mechanism 2, the CI side",
        refuses="A head with no provenance trailer, a trailer naming a tree "
                "that is not the commit's, a trailer recording a red or "
                "unrun corpus, and a required comparison field that is "
                "missing or malformed.",
        claims=(r"carries no trailer", r"trailer names tree",
                r"records a RED corpus", r"records corpus=",
                r"carries malformed comparison evidence",
                r"comparison evidence is required\."),
        probes=(
            Probe("ledger.no-trailer", None,
                  script("python3", "scripts/verify_ledger.py",
                         "check-commit", "HEAD"),
                  "carries no Ocelli-Verify trailer"),
            Probe("ledger.tree-mismatch", _commit_amended_tree,
                  script("python3", "scripts/verify_ledger.py",
                         "check-commit", "HEAD"),
                  "but the commit's tree is",
                  note="The load-bearing half of D-04's mechanism 2, and it "
                       "had never been observed red by anyone. The ledger "
                       "entry is written against one tree, the commit is then "
                       "amended so its tree differs, and the trailer becomes "
                       "evidence about content that is not in the commit."),
            Probe("ledger.commit-require-comparison", _commit_without_comparison,
                  script("python3", "scripts/verify_ledger.py",
                         "check-commit", "HEAD", "--require-comparison"),
                  "comparison evidence is required"),
        ),
        limit="The `records a RED corpus` and `records corpus=` branches of "
              "check-commit need a commit carrying a trailer this harness "
              "would have to forge, and the commit-msg hook refuses exactly "
              "that. They are reached instead by ledger.assert's equivalents.",
    ),

    # -- the hooks, executable for the first time ---------------------------
    Guard(
        id="hooks.pre-commit",
        file=".githooks/pre-commit",
        gate="-",
        spec="CLAUDE.md hard rule, and deviation D-04 mechanism 1",
        refuses="A commit carrying patient data, a source-policy violation or "
                "a voice-rule violation in the staged set.",
        claims=("*",),
        probes=(
            Probe("hooks.pre-commit.dicom", _stage_a_dicom_for_commit,
                  CLEAN_COMMIT,
                  "Commit refused",
                  note="`.githooks/*` are inert until a clone sets "
                       "core.hooksPath, which is per clone and untracked, so "
                       "no gate can fire them in the developer's repository. "
                       "In the sandbox they run for real."),
        ),
    ),
    Guard(
        id="hooks.commit-msg",
        file=".githooks/commit-msg",
        gate="-",
        spec="HLD 27.2 R6, and deviation D-04",
        refuses="A hand-written provenance trailer, an agent co-author "
                "trailer, and a voice-rule violation in the message.",
        claims=("*",),
        probes=(
            Probe("hooks.commit-msg.forged-trailer", _stage_a_benign_change,
                  commit_with("F-000, a probe\n\n"
                              "Ocelli-Verify: profile=sprint gates=fmt "
                              "corpus=pass tree=000000000000\n"),
                  "written by this hook from the verify ledger",
                  control=CLEAN_COMMIT,
                  note="Runbook probe 13. With probe 16 this is the whole of "
                       "D-04's compensating control. The staged change is the "
                       "same benign one the control commits, so the ONLY "
                       "difference between the two runs is the message."),
            Probe("hooks.commit-msg.agent-coauthor", _stage_a_benign_change,
                  commit_with("F-000, a probe\n\n"
                              "Co-Authored-By: Claude "
                              "<noreply@example.invalid>\n"),
                  "no agent co-author trailer",
                  control=CLEAN_COMMIT),
            Probe("hooks.commit-msg.prose", _stage_a_benign_change,
                  commit_with("F-000, a probe\n\n"
                              "One clause; and a second.\n"),
                  "semicolon in prose",
                  control=CLEAN_COMMIT,
                  note="The voice rules reach a commit message only through "
                       "this hook, so this is the only place that path is "
                       "watched end to end."),
        ),
    ),
    Guard(
        id="hooks.pre-push",
        file=".githooks/pre-push",
        gate="-",
        spec="deviation D-04 mechanism 1, \"push is refused without it\"",
        refuses="A push whose head carries no verification evidence.",
        claims=("*",),
        probes=(
            Probe("hooks.pre-push.unverified", _enable_hooks,
                  Invoke("git push, hooks enabled", _push),
                  "Push refused",
                  note="The head the sandbox is built at carries no trailer, "
                       "because the ledger is per-clone evidence that "
                       "`git ls-files` never copies. The control commits one "
                       "the way a healthy repository does, through the "
                       "commit-msg hook and a real ledger record, and the "
                       "same push then succeeds."),
        ),
    ),

    # -- decision D2 and HLD 31 --------------------------------------------
    Guard(
        id="bindgen",
        file="ci/check-bindgen-isolation.sh",
        gate="bindgen",
        spec="HLD 15.3, decision D2, and deviation D-12 for the wasm32 half",
        refuses="Any crate but the boundary crate reaching wasm-bindgen on "
                "the host, declaring it in its own manifest under any target "
                "gate, or naming it in source.",
        claims=("*",),
        probes=(
            Probe("bindgen.reaches", _bindgen_direct_dependency,
                  script("ci/check-bindgen-isolation.sh"),
                  "reaches wasm-bindgen", needs="cargo", profile="deep"),
            Probe("bindgen.declares", _bindgen_target_gated,
                  script("ci/check-bindgen-isolation.sh"),
                  "declares wasm-bindgen as a direct dependency",
                  needs="cargo", profile="deep",
                  note="Target-gated, so `cargo tree` on the host does not "
                       "see it and only D-12's direct-declaration pass can. "
                       "That is the exact case F-002 added that pass for."),
            Probe("bindgen.in-source", _bindgen_in_source,
                  script("ci/check-bindgen-isolation.sh"),
                  "names wasm_bindgen in source",
                  needs="cargo", profile="deep"),
        ),
    ),
    Guard(
        id="device",
        file="ci/check-device-ownership.sh",
        gate="device",
        spec="HLD section 31 and the section 38 hook, story E1.8",
        refuses="A crate other than the renderer bringing a device into "
                "existence, the contract type disappearing, an accessor "
                "handing out an owned device, and a second owner by Clone.",
        claims=("*",),
        probes=(
            Probe("device.creator", _device_creator,
                  script("ci/check-device-ownership.sh"),
                  "creates a GPU device or surface",
                  note="Input from section 31's own sentence and from wgpu's "
                       "API for creating a device, planted in the crate "
                       "section 31 names. Not from the guard's CREATORS "
                       "list, which is separately in the ratchet."),
            Probe("device.contract-gone", _device_context_gone,
                  script("ci/check-device-ownership.sh"),
                  "no longer defines GpuContext",
                  note="Section 31 is not satisfied by nobody holding a "
                       "device, it is satisfied by ONE crate holding it."),
            Probe("device.owned-accessor", _device_owned_accessor,
                  script("ci/check-device-ownership.sh"),
                  "hands out an owned device"),
            Probe("device.derives-clone", _device_derives_clone,
                  script("ci/check-device-ownership.sh"),
                  "derives Clone"),
        ),
        limit="The trybuild compile-fail cases under "
              "crates/ocelli-compute/tests/ui/ are the strong half of section "
              "31 and run in the `test` gate, and they are recorded here "
              "rather than as `covered_by`. They assert the same property "
              "through the type system and they do not open "
              "ci/check-device-ownership.sh, so counting them as coverage of "
              "THIS guard's refusals would be the claim check f exists to "
              "refuse. The four probes above are what watch those refusals.",
    ),

    # -- the ledgers --------------------------------------------------------
    Guard(
        id="backlog",
        file="scripts/backlog_check.py",
        gate="backlog",
        spec="`.claude/WORKFLOW.md`, the ledgers agree, and HLD section 38's "
             "five Phase 1 hooks",
        refuses="A story marked done with no completion record, a duplicate "
                "or malformed status, a story in the allocation and not the "
                "backlog, a dropped import defect, and a section 38 hook "
                "leaving Phase 1.",
        claims=("*",),
        probes=(
            Probe("backlog.done-without-record", _backlog_done_without_record,
                  script("python3", "scripts/backlog_check.py"),
                  "is done with no SPRINT_TRACKER.md row"),
            Probe("backlog.bad-status", _backlog_bad_status,
                  script("python3", "scripts/backlog_check.py"),
                  "expected one of"),
            Probe("backlog.hook-out-of-phase", _hook_out_of_phase,
                  script("python3", "scripts/backlog_check.py"),
                  "not P1"),
        ),
    ),
    Guard(
        id="sprint-plan",
        file="scripts/gen_sprint_plan.py",
        gate="backlog",
        spec="`.claude/WORKFLOW.md`, the sprint roadmap is hand-curated after "
             "bootstrap",
        refuses="A sprint plan that disagrees with the backlog about which "
                "sprint a story is in or how large it is, a story planned "
                "into two sprint tables at once, a planned story absent from "
                "every sprint table, a table row for a story the allocation "
                "does not plan, a generated milestone summary or goal line "
                "that has drifted from the allocation it is written from or "
                "that is absent, duplicated or spurious, an absent plan, and "
                "a bare write that would replace an existing hand-curated "
                "plan.",
        claims=("*",),
        probes=(
            Probe("sprint-plan.existing-refuses-write",
                  _sprint_plan_hand_curated,
                  script("python3", "scripts/gen_sprint_plan.py"),
                  "refuses to overwrite",
                  control=script("python3", "scripts/gen_sprint_plan.py",
                                 "--force"),
                  note="F-X020. The rejected state differs from the control "
                       "only in authority: the bare command has none to "
                       "replace a file, while --force is explicit. The "
                       "marker paragraph cannot be reconstructed from "
                       "allocation.json, so a writer that runs destroys it."),
            Probe("sprint-plan.two-sprint-tables",
                  _sprint_plan_row_in_two_sprints,
                  script("python3", "scripts/gen_sprint_plan.py", "--check"),
                  "SPRINT_PLAN.md sprint tables",
                  note="The rule comes from the guard's own docstring, that "
                       "every planned F-ID appears in \"exactly one sprint "
                       "table\", which was stated and not checked: the parser "
                       "let the last occurrence win. Measured in the fifth "
                       "pass at exit 0 with S72's F-149 row copied into "
                       "S01's table, where it agreed with the allocation "
                       "because the later row overwrote it."),
            Probe("sprint-plan.milestone-summary-absent",
                  _sprint_plan_milestone_summary_deleted,
                  script("python3", "scripts/gen_sprint_plan.py", "--check"),
                  "carries no summary line under its heading",
                  note="The lines were compared by POSITION, so one absent "
                       "line shifted every line after it and the refusal "
                       "named the wrong milestone. They were then matched "
                       "on the sprint span they name, which collapses two "
                       "milestones that share a span. They are matched on "
                       "the milestone heading each sits under now."),
            Probe("sprint-plan.milestone-summary-spurious",
                  _sprint_plan_extra_milestone_summary,
                  script("python3", "scripts/gen_sprint_plan.py", "--check"),
                  "summary lines and the generator writes one",
                  note="render writes one summary line per milestone "
                       "heading, so a second one under a heading it already "
                       "wrote is a hand edit."),
            Probe("sprint-plan.milestone-summary-unplanned",
                  _sprint_plan_unplanned_milestone_summary,
                  script("python3", "scripts/gen_sprint_plan.py", "--check"),
                  "the allocation plans no story for it",
                  note="A summary line under a heading for a milestone the "
                       "allocation plans no story in. Before the S46 review "
                       "the span key let such a line pass whenever its span "
                       "matched a real milestone's."),
            Probe("sprint-plan.two-goal-lines", _sprint_plan_two_goal_lines,
                  script("python3", "scripts/gen_sprint_plan.py", "--check"),
                  "**Goal** lines",
                  note="The parser kept the FIRST goal line per sprint, so a "
                       "stale paragraph above a corrected one won and the "
                       "corrected one was never read. `render` writes exactly "
                       "one per sprint."),
            Probe("sprint-plan.absent", _sprint_plan_absent,
                  script("python3", "scripts/gen_sprint_plan.py", "--check"),
                  "does not exist"),
            Probe("sprint-plan.wrong-sprint", _sprint_plan_wrong_sprint,
                  script("python3", "scripts/gen_sprint_plan.py", "--check"),
                  "is in sprint"),
            Probe("sprint-plan.wrong-estimate", _sprint_plan_wrong_estimate,
                  script("python3", "scripts/gen_sprint_plan.py", "--check"),
                  "is estimated"),
            Probe("sprint-plan.wrong-milestone-summary",
                  _sprint_plan_wrong_milestone_summary,
                  script("python3", "scripts/gen_sprint_plan.py", "--check"),
                  "the summary line for"),
            Probe("sprint-plan.stale-goal-line", _sprint_plan_stale_goal_line,
                  script("python3", "scripts/gen_sprint_plan.py", "--check"),
                  "does not carry the story title it is built from",
                  note="The fragment used to be `**Goal** line`, which the "
                       "absent goal line, the order drift and the duplicate "
                       "goal lines also print. This fragment is the "
                       "missing-title refusal alone. The fixture is "
                       "unchanged."),
            Probe("sprint-plan.row-absent", _sprint_plan_row_absent,
                  script("python3", "scripts/gen_sprint_plan.py", "--check"),
                  "appears in no SPRINT_PLAN.md sprint table",
                  note="Deletes the first sprint table's first story row. "
                       "The allocation still plans that story and the goal "
                       "line still names it, so the absent row is the only "
                       "refusal."),
            Probe("sprint-plan.row-unplanned", _sprint_plan_row_unplanned,
                  script("python3", "scripts/gen_sprint_plan.py", "--check"),
                  "carries no sprint in BACKLOG.md",
                  note="Inserts a row for F-999, which the allocation does "
                       "not plan. The goal line is left alone, so the "
                       "unplanned row is the only refusal."),
            Probe("sprint-plan.goal-line-absent",
                  _sprint_plan_goal_line_absent,
                  script("python3", "scripts/gen_sprint_plan.py", "--check"),
                  "carries no **Goal** line",
                  note="Deletes the first goal line. The sprint heading and "
                       "its table stay, so the refusal is the absent line "
                       "and not a missing title."),
            Probe("sprint-plan.goal-order-drift",
                  _sprint_plan_goal_order_drift,
                  script("python3", "scripts/gen_sprint_plan.py", "--check"),
                  "its order or its punctuation has drifted",
                  note="Swaps the first adjacent pair of distinct story "
                       "titles on one goal line. Both titles remain, so a "
                       "comparison that ignores order would stay green."),
        ),
    ),
    Guard(
        id="skills",
        file="scripts/sync_agent_skills.py",
        gate="skills",
        spec="`.claude/WORKFLOW.md`, one workflow and three hosts",
        refuses="A Codex or OpenCode adapter that has fallen behind its "
                "canonical command or skill file, or that has no canonical "
                "source at all.",
        claims=("*",),
        probes=(
            Probe("skills.stale-adapter", _stale_codex_adapter,
                  script("python3", "scripts/sync_agent_skills.py", "--check"),
                  "is stale, its source changed"),
            Probe("skills.hand-edited-opencode-command",
                  _hand_edited_opencode_command,
                  script("python3", "scripts/sync_agent_skills.py", "--check"),
                  ".opencode/commands/verify.md is stale"),
            Probe("skills.orphan-opencode-command", _orphan_opencode_command,
                  script("python3", "scripts/sync_agent_skills.py", "--check"),
                  ".opencode/commands/stray.md has no canonical source"),
        ),
    ),
    Guard(
        id="skill-examples",
        file="scripts/skill_examples_check.py",
        gate="skills",
        spec="HLD 27.2 R2 and R3, HLD 27.3, and deviation D-13",
        refuses="A malformed or duplicate marked skill example, an empty "
                "example set, a nonzero or timed-out Python example, hidden "
                "stderr, unexpected assertion output, or stdout that differs "
                "from the declared result.",
        claims=("*",),
        probes=(
            Probe(
                "skill-examples.changed-expected-digit",
                _changed_skill_example_digit,
                script("python3", "scripts/skill_examples_check.py"),
                "stdout differs",
                note="HLD 27.3 requires changing one expected value and "
                     "watching the check fail. This changes the centre-row "
                     "digit beside the PS3.3-derived VOI example without "
                     "changing its calculation.",
            ),
            Probe(
                "skill-examples.reversed-sigmoid-exponent",
                _reverse_skill_sigmoid_exponent,
                script("python3", "scripts/skill_examples_check.py"),
                "stdout differs",
                note="PS3.3 C.11.2.1.3.1 fixes the exponent sign. The "
                     "selected input reduces the correct exponent to +1, so "
                     "reversing the formula changes the declared output.",
            ),
            Probe(
                "skill-examples.reversed-sigmoid-width-precondition",
                _reverse_skill_sigmoid_width_precondition,
                script("python3", "scripts/skill_examples_check.py"),
                "exited 1",
                note="PS3.3 C.11.2.1.3.1 requires positive width. Reversing "
                     "that predicate rejects the positive-width arithmetic "
                     "call before the zero-width refusal is reached.",
            ),
        ),
    ),
    Guard(
        id="handoff",
        file="scripts/sprint_workflow.py",
        gate="-",
        spec="`.claude/WORKFLOW.md` and `.claude/commands/complete-feature.md`",
        refuses="A handoff missing or duplicating a required field, carrying "
                "a malformed field value, or naming a branch that is not "
                "this story's.",
        claims=(r"handoff has no", r"branch does not start with",
                r"value must be", r"handoff has duplicate",
                r"handoff field is malformed",
                r"FAIL: handoff for", r"does not exist"),
        probes=(
            Probe("handoff.wrong-branch", _handoff_wrong_branch,
                  Invoke("sprint_workflow validate-handoff",
                         _validate_handoff),
                  "does not start with"),
            Probe("handoff.backticked-branch", _handoff_backticked_branch,
                  Invoke("sprint_workflow validate-handoff",
                         _validate_handoff),
                  "validates",
                  polarity="accept",
                  note="This repository writes every path in backticks and "
                       "the validator accepts that house style by unwrapping "
                       "one matching code-span pair before applying the exact "
                       "story branch prefix."),
            Probe("handoff.missing-files-touched",
                  _handoff_without_files_touched,
                  Invoke("sprint_workflow validate-handoff",
                         _validate_handoff),
                  "handoff has no **Files touched** field",
                  note="The completion command requires the file list as one "
                       "of six handoff fields. The validator must enforce the "
                       "same contract rather than a five-field subset."),
            Probe("handoff.multiple-code-spans", _handoff_multiple_code_spans,
                  Invoke("sprint_workflow validate-handoff",
                         _validate_handoff),
                  "**Branch** value must be non-empty plain text or exactly "
                  "one Markdown code span"),
            Probe("handoff.unmatched-code-span", _handoff_unmatched_code_span,
                  Invoke("sprint_workflow validate-handoff",
                         _validate_handoff),
                  "**Files touched** value must be non-empty plain text or "
                  "exactly one Markdown code span"),
            Probe("handoff.embedded-code-span", _handoff_embedded_code_span,
                  Invoke("sprint_workflow validate-handoff",
                         _validate_handoff),
                  "**Head** value must be non-empty plain text or exactly one "
                  "Markdown code span"),
            Probe("handoff.empty-code-span", _handoff_empty_code_span,
                  Invoke("sprint_workflow validate-handoff",
                         _validate_handoff),
                  "**Review** value must be non-empty plain text or exactly "
                  "one Markdown code span"),
            Probe("handoff.forged-suffix", _handoff_forged_suffix,
                  Invoke("sprint_workflow validate-handoff",
                         _validate_handoff),
                  "**Base** value must be non-empty plain text or exactly one "
                  "Markdown code span"),
            Probe("handoff.duplicate-head", _handoff_duplicate_head,
                  Invoke("sprint_workflow validate-handoff",
                         _validate_handoff),
                  "handoff has duplicate **Head** fields"),
        ),
        limit="The other twenty-two refusals in this file belong to the "
              "sprint lifecycle commands, and the entry below owns them. "
              "These probes cover the branch grammar, malformed code spans, "
              "duplicate fields and one absent required field. They do not "
              "repeat the same shapes independently for all six fields. The "
              "six-field tuple is "
              "documented in `.claude/commands/complete-feature.md` and is "
              "also in the declared-constant ratchet, so adding, removing or "
              "renaming a field becomes a reviewed change.",
    ),
    Guard(
        id="sprint-lifecycle",
        file="scripts/sprint_workflow.py",
        gate="-",
        spec="`.claude/WORKFLOW.md`, the sprint lifecycle",
        refuses="An init, start, complete, close or release-notes step taken "
                "out of order, against a story that is not in the sprint, or "
                "against notes that are empty, placeholder or stale.",
        claims=("*",),
        probes=(
            Probe("sprint-lifecycle.not-in-sprint",
                  lambda box: (sprint_state(box),
                               box.write(".claude/probe-fid", "F-999")),
                  Invoke("sprint_workflow validate-handoff",
                         _validate_handoff),
                  "is not in sprint"),
            Probe("sprint-lifecycle.close-legacy-state",
                  _close_legacy_state,
                  Invoke("sprint_workflow close-preflight",
                         _close_preflight),
                  "no sprint-scope review recorded"),
            Probe("sprint-lifecycle.close-dirty-review",
                  _close_dirty_sprint_review,
                  Invoke("sprint_workflow close-preflight",
                         _close_preflight),
                  "latest sprint review pass 2 reports 1 defects and 0 smells"),
            Probe("sprint-lifecycle.close-stale-review",
                  _close_stale_sprint_review,
                  Invoke("sprint_workflow close-preflight",
                         _close_preflight),
                  "latest sprint review tree 000000000000 is stale"),
            Probe("sprint-lifecycle.close-stale-verification",
                  _close_stale_verification,
                  Invoke("sprint_workflow close-preflight",
                         _close_preflight),
                  "latest sprint-profile verification tree 000000000000 is stale"),
            Probe("sprint-lifecycle.close-latest-verification-failed",
                  _close_failed_latest_verification,
                  Invoke("sprint_workflow close-preflight",
                         _close_preflight),
                  "latest sprint-profile verification did not pass"),
            Probe("sprint-lifecycle.close-tree-changed",
                  _close_tree_changed_after_evidence,
                  Invoke("sprint_workflow close-preflight",
                         _close_preflight),
                  "latest sprint review tree",
                  note="The evidence is recorded first, then a tracked file "
                       "is staged. This proves both records are identities of "
                       "one tree rather than durable booleans."),
            Probe("sprint-lifecycle.close-unrecorded-carry",
                  _close_unrecorded_carry,
                  Invoke("sprint_workflow close-preflight",
                         _close_preflight),
                  "is carried but has no recorded carry-forward reason"),
            Probe("sprint-lifecycle.close-recorded-carry",
                  _close_recorded_carry,
                  Invoke("sprint_workflow close-preflight",
                         _close_preflight),
                  "is ready to close", polarity="accept"),
            Probe("sprint-lifecycle.close-current-evidence",
                  None,
                  Invoke("sprint_workflow close-preflight",
                         _close_preflight),
                  "is ready to close", polarity="accept"),
            Probe("sprint-lifecycle.close-missing-inventory",
                  _close_missing_inventory,
                  Invoke("sprint_workflow close-preflight",
                         _close_preflight),
                  "feature inventory differs from allocation"),
            Probe("sprint-lifecycle.close-extra-inventory",
                  _close_extra_inventory,
                  Invoke("sprint_workflow close-preflight",
                         _close_preflight),
                  "feature inventory differs from allocation"),
            Probe("sprint-lifecycle.close-pending-backlog",
                  _close_pending_backlog,
                  Invoke("sprint_workflow close-preflight",
                         _close_preflight),
                  "is completed in run state but backlog status is pending"),
        ),
        limit="The remaining lifecycle branches belong to init, feature "
              "state transitions and release notes. The close probes build "
              "ignored sprint state from allocation.json and use the "
              "sandbox's real staged tree, so legacy, missing, dirty, stale, "
              "failed, carried and current evidence are exercised without "
              "touching the developer's run state. The inventory probes change "
              "ignored scratch only. The pending probe commits one sandbox "
              "backlog row back to pending and refreshes both receipt trees.",
    ),

    # -- the error registry, the benchmarks and the corpus -----------------
    Guard(
        id="errors",
        file="scripts/error_code_check.py",
        gate="errors",
        spec="HLD section 23, error codes are stable and versioned",
        refuses="A renumbering across Rust, TypeScript and the registry, a "
                "reused number or name, a code either side cannot name, and a "
                "code outside its crate's declared range.",
        claims=("*",),
        probes=(
            Probe("errors.renumbered", _renumber_an_error_code,
                  script("python3", "scripts/error_code_check.py"),
                  "so this is a renumbering",
                  note="The fragment names the RENUMBERING branch and not the "
                       "`FAIL:` header. This script produces four independent "
                       "problem classes under two headers, so a probe that "
                       "expected `FAIL` rode on whichever one still worked: "
                       "with the Rust-registry comparison deleted it stayed "
                       "green on the range check alone."),
        ),
        covered_by=("scripts/tests/test_error_code_check.py "
                    "(15 cases, run by the `errors` gate)",),
    ),
    Guard(
        id="bench",
        file="scripts/bench_check.py",
        gate="bench",
        spec="HLD section 26's last rule, and story E1.6",
        refuses="A benchmark registry whose subject stories do not resolve, a "
                "pending, archived or superseded story carrying a runner or "
                "recorded number, a done story lacking its permanent runner, "
                "and a playwright pin that has drifted between harnesses.",
        claims=("*",),
        covered_by=("scripts/tests/test_bench_check.py "
                    "(27 cases, run by the `bench` gate, which is in the "
                    "floor)",),
        limit="No level-3 probe. The suite above is the negative-case set for "
              "this guard and it runs on every floor gate, so a level-3 "
              "probe would need a second registry fixture that the suite "
              "already carries.",
    ),
    Guard(
        id="quirks",
        file="scripts/quirk_check.py",
        gate="quirks",
        spec="HLD sections 11 and 27.2, and deviation D-05",
        refuses="A field quirk without independent expectation provenance, "
                "a callable synthetic recipe, one matching generator-owned "
                "manifest row, active mutation evidence, or with a generated "
                "DICOM tracked in git, plus an unknown property at any "
                "declared schema object. The 26-case checker suite mutates "
                "every object vocabulary and watches the added refusal.",
        claims=("*",),
        probes=(
            Probe("quirks.missing-authority", _quirk_without_authority,
                  script("python3", "scripts/quirk_check.py"),
                  "missing expectation authority"),
            Probe("quirks.ocelli-derived-expectation",
                  _quirk_with_ocelli_as_authority,
                  script("python3", "scripts/quirk_check.py"),
                  "expectation authority kind 'ocelli-output' is not independent"),
            Probe("quirks.absent-manifest-row",
                  _quirk_with_absent_manifest_path,
                  script("python3", "scripts/quirk_check.py"),
                  "needs exactly one manifest row"),
            Probe("quirks.missing-mutation-evidence",
                  _quirk_without_mutation_evidence,
                  script("python3", "scripts/quirk_check.py"),
                  "mutation evidence must be a non-empty array"),
            Probe("quirks.missing-voi-function-mutation",
                  _quirk_without_mutation("generator-voi-function"),
                  script("python3", "scripts/quirk_check.py"),
                  "required mutation generator-voi-function is missing"),
            Probe("quirks.missing-window-width-mutation",
                  _quirk_without_mutation("generator-window-width"),
                  script("python3", "scripts/quirk_check.py"),
                  "required mutation generator-window-width is missing"),
            Probe("quirks.missing-attribution-mutation",
                  _quirk_without_mutation("disable-reference-attribution"),
                  script("python3", "scripts/quirk_check.py"),
                  "required mutation disable-reference-attribution is missing"),
            Probe("quirks.tracked-generated-dicom",
                  _quirk_with_tracked_generated_dicom,
                  script("python3", "scripts/quirk_check.py"),
                  "generated path is a tracked DICOM"),
        ),
        covered_by=("scripts/tests/test_quirk_check.py (26 cases, run by the "
                    "`quirks` gate)",),
    ),
    Guard(
        id="quirk-mutation-boundaries",
        file="scripts/quirk_mutation_boundaries.py",
        gate="quirk-mutations",
        spec="F-014's approved design and HLD section 27.2 R2",
        refuses="A generated SIGMOID quirk case whose function or width no "
                "longer matches the independently declared boundary.",
        claims=("*",),
        covered_by=("scripts/tests/test_quirk_mutations.py opens and checks "
                    "the named boundary, and `bin/ocelli.sh gate "
                    "quirk-mutations` executes it green then under both "
                    "checker-owned generator mutations",),
    ),
    Guard(
        id="quirk-mutations",
        file="scripts/quirk_mutations.py",
        gate="quirk-mutations",
        spec="F-014's approved design and HLD section 27.2 R6",
        refuses="Mutation evidence whose healthy control is red, whose fixed "
                "edit stays green, whose failure has the wrong signature, or "
                "whose registry row, kind, signature or replacement differs "
                "from the executable contract, including a fixture symbol "
                "with no live mutation target or a regression row that differs "
                "from the executable attribution mutation.",
        claims=("*",),
        covered_by=("scripts/tests/test_quirk_mutations.py (9 cases, run by "
                    "the `quirks` gate), plus the three live mutations run by "
                    "the `quirk-mutations` gate",),
    ),
    Guard(
        id="corpus",
        file="scripts/corpus_check.py",
        gate="corpus",
        spec="`corpus/README.md` and HLD section 25.1's two tolerance classes",
        refuses="A manifest row whose file is absent or carries a different "
                "digest, a row with an unrecorded licence, a malformed "
                "manifest, and a corpus that stops covering a transfer syntax "
                "the codec registry claims.",
        claims=("*",),
        probes=(
            Probe("corpus.digest-mismatch", _corpus_digest_mismatch,
                  script("python3", "scripts/corpus_check.py"),
                  "does not match its manifest digest",
                  note="Runbook probe 10, made a FLOOR probe. Nothing in this "
                       "path parses DICOM, so the fixture is two files of "
                       "ASCII and a two-row manifest, and it needs no corpus."),
            Probe("corpus.absent", _corpus_absent,
                  script("python3", "scripts/corpus_check.py"),
                  "corpus cases are absent",
                  note="Runbook probe 11, likewise."),
            Probe("corpus.unrecorded-licence", _corpus_unrecorded_licence,
                  script("python3", "scripts/corpus_check.py",
                         "--manifest-only"),
                  "cannot be redistributed or cited",
                  note="Runbook probe 12."),
        ),
        covered_by=("scripts/tests/test_corpus_check.py "
                    "(run by the `corpus-tests` gate)",),
        limit="The count moved from 43 to 46 with F-229's three decode-digest "
              "refusals for a known syntax that has no decoder: a `.111` row "
              "routed to a decoder, a `.111` row carrying a decode digest, and "
              "an available row routed to the unavailable refusal. Each is "
              "covered by `UnavailableDecodeDigests` in "
              "`scripts/tests/test_corpus_check.py` rather than by a sandbox "
              "probe, because the function imports "
              "the DICOM tooling and the corpus, neither of which a probe "
              "sandbox carries.",
    ),
    Guard(
        id="corpus-tests",
        file="scripts/corpus_tests.py",
        gate="corpus-tests",
        spec="`.claude/WORKFLOW.md`, a skipped gate is not a pass",
        refuses="A run under an interpreter that cannot import the DICOM "
                "tooling, rather than reporting a skip as a pass.",
        claims=("*",),
        probes=(
            Probe("corpus-tests.skip-is-not-a-pass", None,
                  Invoke("corpus_tests --require-prerequisites",
                         lambda box: box.run(
                             ["python3", "scripts/corpus_tests.py",
                              "--require-prerequisites"],
                             env={"OCELLI_PYTHON": "/nonexistent/python"})),
                  "FAIL: a prerequisite",
                  control=Invoke("corpus_tests",
                                 lambda box: box.run(
                                     ["python3", "scripts/corpus_tests.py"],
                                     env={"OCELLI_PYTHON":
                                          "/nonexistent/python"})),
                  control_status=3,
                  control_expect="SKIPPED: a prerequisite",
                  note="A skip is not a pass, and the two must be told apart "
                       "by the exit code rather than by reading the output. "
                       "The control is the SAME suite without the flag, which "
                       "a healthy repository answers with a named skip and "
                       "exit 3, and the probe is the flag that turns that "
                       "skip into a refusal. No pydicom is copied into the "
                       "sandbox, so both halves are the sandbox's own state."),
        ),
    ),
    Guard(
        id="populate-corpus",
        file="scripts/populate_corpus.py",
        gate="-",
        spec="none. It is invoked by no gate.",
        refuses="Nothing this repository verifies.",
        claims=("*",),
        kind="not-a-guard",
        reason="A corpus acquisition tool a developer runs by hand. No gate "
               "and no CI step invokes it, and its first act is to refuse "
               "when the locked Python environment is absent, which the "
               "sandbox always is because `.venv` is not tracked. The "
               "property its refusals protect, that a case matches the "
               "digest its manifest row records, is verified afterwards and "
               "independently by scripts/corpus_check.py, which IS in a gate "
               "and whose digest and presence refusals are both probed above.",
    ),
    Guard(
        id="corpus-synth",
        file="scripts/corpus_synth.py",
        gate="corpus-tests",
        spec="`corpus/README.md`, the generator's recorded tool versions",
        refuses="A manifest whose header is not the recorded column set, and "
                "a `--case` naming a case the generator does not have.",
        claims=("*",),
        covered_by=("scripts/tests/test_corpus_synth.py "
                    "(run by the `corpus-tests` gate)",),
        limit="The sixth refusal site is F-030's `--case` selector rejecting "
              "an unknown case name, and it is covered by "
              "`CaseSelector::test_an_unknown_case_is_refused_and_names_the_"
              "known_ones` rather than by a sandbox probe. This module imports "
              "pydicom and numpy at module scope, `.venv` is not tracked, and "
              "a probe sandbox is built from `git ls-files`, so every invoke "
              "of this script inside a sandbox dies at import before reaching "
              "any refusal of its own. That is the same reason every other "
              "refusal in this file is `covered_by` its unit test rather than "
              "probed, and the count moving from 5 to 6 is this selector. "
              "The seventh to ninth are F-229's JPEG XL encoder refusals, an "
              "encode or a recompression that returns no bytes and a "
              "recompression that does not restore the `.50` fragment. Each "
              "is covered by `JpegXlEncoderRefusals` with a stubbed "
              "imagecodecs entry point, for the same import reason. "
              "The tenth to seventeenth are F-244's empty Basic Offset Table "
              "generator refusals: a non-Item tag, an odd Item value, a frame "
              "with no marker-free split, an unsupported Fragment count, a "
              "source row with more than one Fragment, a producer writing the "
              "wrong frame count, a populated table beside an Extended Offset "
              "Table, and an unknown shape. Each is covered by "
              "`EmptyBotGeneratorRefusals`, for the same import reason. "
              "F-240 adds the closed synthetic ICC kind refusal, covered by "
              "`IccProfileFixtures.test_unknown_icc_kind_is_refused_by_fixed_name` "
              "without requiring any corpus file. Controlled colour "
              "comparison inputs add closed-case, dimension, nonempty-output "
              "and incompatible-CLI-mode refusals, covered by "
              "`ControlledColourComparisonFixtures`. The ICC slot assertion "
              "is an internal invariant of the own gamma1 profile and is "
              "checked by the independent tag/curve fixture test.",
    ),

    # -- the cross-target proof and the packages ---------------------------
    Guard(
        id="target-features",
        file="scripts/target_feature_check.py",
        gate="native",
        spec="story E1.7 and HLD section 4's per-target crate table",
        refuses="A workspace dependency resolving a different feature set per "
                "target, and a run that could not resolve the graph at all.",
        claims=("*",),
        probes=(
            Probe("target-features.cannot-run", _unresolvable_graph,
                  script("python3", "scripts/target_feature_check.py"),
                  "could not run",
                  needs="cargo", profile="deep",
                  note="Fail-closed. A feature check that cannot resolve the "
                       "graph and exits 0 is the shape runbook probe 18 "
                       "describes: nothing to check, said by succeeding."),
        ),
        limit="The per-target divergence branch needs a dependency whose "
              "features differ by target. The locked graph contains no such "
              "fixture, and the disposable sandbox has no network authority "
              "to fetch a new dependency graph, so that branch has no probe.",
    ),
    Guard(
        id="simd-variant",
        file="scripts/simd_variant_check.py",
        gate="native",
        spec="F-233's lead rulings after review pass 1, `bin/ocelli.sh "
             "native` steps 10 and 14, and D-22's evidence clause",
        refuses="A SIMD verification module holding no SIMD instruction the "
                "plain module lacks, a plain module holding any SIMD "
                "instruction, and a module that is missing or that the "
                "decoder cannot walk to its last byte. As a structural pin on "
                "`bin/ocelli.sh`, a SIMD variant step that does not pass "
                "`+simd128` through the target rustflags variable and a step "
                "passing a target feature after `cargo rustc --`.",
        claims=("*",),
        probes=(
            Probe(
                "simd-variant.no-simd-instruction", None,
                python_snippet(
                    "simd_variant_check.check, no SIMD instruction",
                    "import sys, tempfile\n"
                    "from pathlib import Path\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import simd_variant_check as s\n"
                    "def mod(body):\n"
                    "    entry = b'\\x00' + body\n"
                    "    code = bytes([1, len(entry)]) + entry\n"
                    "    return (b'\\x00asm\\x01\\x00\\x00\\x00'\n"
                    "            b'\\x01\\x04\\x01\\x60\\x00\\x00'\n"
                    "            b'\\x03\\x02\\x01\\x00\\x0a'\n"
                    "            + bytes([len(code)]) + code)\n"
                    "root = Path(tempfile.mkdtemp())\n"
                    "plain = root / 'plain.wasm'\n"
                    "simd = root / 'simd.wasm'\n"
                    "plain.write_bytes(mod(b'\\x41\\x00\\x1a\\x0b'))\n"
                    "simd.write_bytes(mod(b'\\x41\\x00\\x1a\\x0b'))\n"
                    "bad = s.check(plain, simd)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                "no SIMD instruction",
                level=1,
                control=python_snippet(
                    "simd_variant_check.check, v128.const",
                    "import sys, tempfile\n"
                    "from pathlib import Path\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import simd_variant_check as s\n"
                    "def mod(body):\n"
                    "    entry = b'\\x00' + body\n"
                    "    code = bytes([1, len(entry)]) + entry\n"
                    "    return (b'\\x00asm\\x01\\x00\\x00\\x00'\n"
                    "            b'\\x01\\x04\\x01\\x60\\x00\\x00'\n"
                    "            b'\\x03\\x02\\x01\\x00\\x0a'\n"
                    "            + bytes([len(code)]) + code)\n"
                    "root = Path(tempfile.mkdtemp())\n"
                    "plain = root / 'plain.wasm'\n"
                    "simd = root / 'simd.wasm'\n"
                    "plain.write_bytes(mod(b'\\x41\\x00\\x1a\\x0b'))\n"
                    "simd.write_bytes(mod(b'\\xfd\\x0c' + bytes(16)\n"
                    "                     + b'\\x1a\\x0b'))\n"
                    "bad = s.check(plain, simd)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                note="Level 1. Both modules are hand-assembled, one type, "
                     "one function and a code section, and stand in for the "
                     "two `examples/<name>.wasm` files the native arm links. "
                     "The probe's SIMD module holds `i32.const 0, drop`, the "
                     "state a build that lost `+simd128` at the example's "
                     "link produces, and the control's holds `v128.const`, "
                     "so the refusal is shown to discriminate. The plain-"
                     "module, missing and undecodable refusals are driven by "
                     "`scripts/tests/test_simd_variant_check.py`, which `gate "
                     "native` runs after the arm."),
            Probe(
                "simd-variant.cargo-rustc-shape", None,
                python_snippet(
                    "simd_variant_check.build_shape_problems, cargo rustc --",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import simd_variant_check as s\n"
                    "text = ('  native)\\n'\n"
                    "        '    cargo rustc -p ocelli-codec --example verify_htj2k '\n"
                    "        '--target-dir target/codec-wasm-simd -- '\n"
                    "        '-C target-feature=+simd128\\n'\n"
                    "        '    ;;\\n')\n"
                    "bad = s.build_shape_problems(text)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                "after `cargo rustc --`",
                level=1,
                control=python_snippet(
                    "simd_variant_check.build_shape_problems, target rustflags",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import simd_variant_check as s\n"
                    "text = ('  native)\\n'\n"
                    "        '    CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS='\n"
                    "        '\"-C target-feature=+simd128\" cargo build '\n"
                    "        '-p ocelli-codec --example verify_htj2k '\n"
                    "        '--target-dir target/codec-wasm-simd\\n'\n"
                    "        '    ;;\\n')\n"
                    "bad = s.build_shape_problems(text)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                note="Level 1, and a structural pin rather than a measurement "
                     "of a build. It reads runner text and refuses a SIMD "
                     "variant step that does not pass `+simd128` through "
                     "`CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS`, and "
                     "any step that passes a target feature after `cargo "
                     "rustc --`. The module check cannot separate that "
                     "pre-F-233 shape from the F-233 one, because under fat "
                     "LTO both link a module with the same SIMD "
                     "instructions. The probe plants the pre-F-233 step and "
                     "the control the F-233 one. "
                     "`scripts/tests/test_simd_variant_check.py` applies the "
                     "same function to the tracked `bin/ocelli.sh`."),
        ),
    ),

    # -- the shipped native graph -------------------------------------------
    Guard(
        id="shipped-native",
        file="scripts/shipped_native_check.py",
        gate="native",
        spec="F-238, acceptance rows AC1 and AC2",
        refuses="An objc2 package in the resolved graph of `ocelli-native` "
                "built with `--no-default-features`, on either Apple target, "
                "over normal and build edges, and a shipped graph that does "
                "not resolve at all.",
        claims=("*",),
        probes=(
            Probe(
                "shipped-native.metal-planted",
                lambda box: box.substitute(
                    "crates/ocelli-render/Cargo.toml",
                    'wgpu = { workspace = true, features = ["std", '
                    '"parking_lot", "dx12", "gles", "vulkan", "wgsl", '
                    '"webgpu", "webgl"] }',
                    'wgpu = { workspace = true, features = ["std", '
                    '"parking_lot", "dx12", "metal", "gles", "vulkan", '
                    '"wgsl", "webgpu", "webgl"] }'),
                script("python3", "scripts/shipped_native_check.py"),
                "reaches the shipped native graph",
                needs="cargo", profile="deep",
                control=script("python3", "scripts/shipped_native_check.py"),
                note="AC2. Metal is planted back into ocelli-render's native "
                     "table, which is the shipped feature set's only route to "
                     "wgpu's Metal backend, and the check must refuse because "
                     "the RESOLVED graph names objc2 again. A check that read "
                     "a feature list instead of the graph would stay green. "
                     "The control is the same command over the unmutated "
                     "sandbox, which must resolve and pass."),
            Probe(
                "shipped-native.build-dep-planted",
                _plant_objc2_build_dependency,
                script("python3", "scripts/shipped_native_check.py"),
                "reaches the shipped native graph",
                needs="cargo", profile="deep",
                control=script("python3", "scripts/shipped_native_check.py"),
                note="The F-238 review's S1. objc2 planted under "
                     "`[build-dependencies]` of `ocelli-native` is compiled "
                     "when the archive is built, and the licence closure "
                     "refuses it already, so the shipped-graph walk must "
                     "refuse it too, and over normal edges alone it stayed "
                     "green. The plant adds a lock edge, so the probe "
                     "resolves the sandbox lock offline before running the "
                     "check. The control is the same command over the "
                     "unmutated sandbox."),
        ),
    ),
    Guard(
        id="packages",
        file="scripts/package_check.py",
        gate="packages",
        spec="story E1.3, F-220 and `docs/RELEASE.md`",
        refuses="A published package whose version skews from the workspace, "
                "an advertised exports path absent from the tarball, a "
                "tarball carrying sources, build state or a test file, a "
                "consumer that cannot import or type-check what was "
                "published, and an unreachable package the consumer resolves "
                "at another version, loads during the smoke import, or names "
                "from another package's file. A resolve trace that does not "
                "record the dcmjs ES entry is refused as well. A tarball that "
                "carries a wasm file without THIRD_PARTY_LICENSES or "
                "THIRD_PARTY_NOTICES is refused. The @ocelli/wasm tarball is "
                "refused without both modules and their glue, and refused "
                "when its build id is absent, names another git SHA than "
                "this HEAD, does not name this index, records unstaged "
                "tracked changes, or records a digest its own module bytes "
                "do not hash to. The consumer "
                "proof must pin a render-only export on the root entry and "
                "its absence on ./decode, so a staging edit that swaps the "
                "two modules is refused.",
        claims=("*",),
        probes=(
            Probe(
                "packages.exports-not-in-tarball", None,
                python_snippet(
                    "package_check.check_tarball",
                    "import sys; sys.path.insert(0, 'scripts');\n"
                    "import package_check as p;\n"
                    "m = {'name': '@ocelli/core', 'version': '0.1.0',\n"
                    "     'exports': {'.': {'import': './dist/index.js'}},\n"
                    "     'files': ['dist']};\n"
                    "names = ['package.json', 'README.md', 'LICENSE-MIT',\n"
                    "         'LICENSE-APACHE', 'NOTICE'];\n"
                    "bad = p.check_tarball('core', m, names);\n"
                    "print('\\n'.join(bad));\n"
                    "sys.exit(1 if bad else 0)\n"),
                "advertises",
                level=1,
                control=python_snippet(
                    "package_check.check_tarball, healthy",
                    "import sys; sys.path.insert(0, 'scripts');\n"
                    "import package_check as p;\n"
                    "m = {'name': '@ocelli/core', 'version': '0.1.0',\n"
                    "     'exports': {'.': {'import': './dist/index.js'}},\n"
                    "     'files': ['dist']};\n"
                    "names = ['package.json', 'README.md', 'LICENSE-MIT',\n"
                    "         'LICENSE-APACHE', 'NOTICE', 'dist/index.js'];\n"
                    "bad = p.check_tarball('core', m, names);\n"
                    "print('\\n'.join(bad));\n"
                    "sys.exit(1 if bad else 0)\n"),
                note="Level 1. `check_tarball` is a pure function over a "
                     "manifest and a list of names, so the refusal the file "
                     "exists for is watched in the floor with no npm. The "
                     "input is an exports map naming a path the name list "
                     "does not carry, which is story E1.3's sentence and not "
                     "the function's code."),
            Probe(
                "packages.test-file-in-tarball", None,
                python_snippet(
                    "package_check.check_tarball, test file",
                    _TEST_FILE_TARBALL),
                "which is a test file",
                level=1,
                control=python_snippet(
                    "package_check.check_tarball, no test file",
                    _TEST_FILE_TARBALL_HEALTHY),
                note="Level 1. The name list carries dist/index.test.js, "
                     "dist/index.test.d.ts, dist/x.spec.js and "
                     "dist/__tests__/a.js, for both packages. The control "
                     "carries dist/latest.js and dist/contest.d.ts and must "
                     "return none. A suffix rule on .test.js only, or a rule "
                     "that matches the substring test, fails one of the two."),
            Probe(
                "packages.version-skew", None,
                python_snippet(
                    "package_check.check_manifest",
                    "import sys; sys.path.insert(0, 'scripts');\n"
                    "import package_check as p;\n"
                    "m = {'name': '@ocelli/core', 'version': '0.0.9'};\n"
                    "bad = p.check_manifest('core', m, '0.1.0');\n"
                    "print('\\n'.join(bad));\n"
                    "sys.exit(1 if bad else 0)\n"),
                "the Rust workspace is",
                level=1,
                control=python_snippet(
                    "package_check.check_manifest, healthy",
                    "import sys; sys.path.insert(0, 'scripts');\n"
                    "import package_check as p;\n"
                    "m = {'name': '@ocelli/core', 'version': '0.1.0',\n"
                    "     'peerDependencies': {'@ocelli/wasm': '0.1.0'}};\n"
                    "bad = p.check_manifest('core', m, '0.1.0');\n"
                    "print('\\n'.join(bad));\n"
                    "sys.exit(1 if bad else 0)\n")),
            Probe(
                "packages.peer-dep-skew", None,
                python_snippet(
                    "package_check.check_manifest, peer skew",
                    "import sys; sys.path.insert(0, 'scripts');\n"
                    "import package_check as p;\n"
                    "m = {'name': '@ocelli/core', 'version': '0.1.0',\n"
                    "     'peerDependencies': {'@ocelli/wasm': '0.0.9'}};\n"
                    "bad = p.check_manifest('core', m, '0.1.0');\n"
                    "print('\\n'.join(bad));\n"
                    "sys.exit(1 if bad else 0)\n"),
                "peer-depends on @ocelli/wasm",
                level=1,
                control=python_snippet(
                    "package_check.check_manifest, peer healthy",
                    "import sys; sys.path.insert(0, 'scripts');\n"
                    "import package_check as p;\n"
                    "m = {'name': '@ocelli/core', 'version': '0.1.0',\n"
                    "     'peerDependencies': {'@ocelli/wasm': '0.1.0'}};\n"
                    "bad = p.check_manifest('core', m, '0.1.0');\n"
                    "print('\\n'.join(bad));\n"
                    "sys.exit(1 if bad else 0)\n"),
                note="F-237. The shell peer-depends on the module at the "
                     "version the module publishes. A range resolves to "
                     "whatever the registry has, the same defect the react "
                     "dependency check refuses."),
            Probe(
                "packages.unreachable-version", None,
                python_snippet(
                    "package_check.consumer_version_problems",
                    "import sys; sys.path.insert(0, 'scripts')\n"
                    "import package_check as p\n"
                    "rows = [{'package': 'adm-zip', 'version': '0.5.17',\n"
                    "         'scope': 'unreachable'}]\n"
                    "lock = {'packages': {'node_modules/adm-zip':\n"
                    "         {'version': '0.5.16'}}}\n"
                    "bad = p.consumer_version_problems(rows, lock)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                "the consumer resolves",
                level=1,
                control=python_snippet(
                    "package_check.consumer_version_problems, healthy",
                    "import sys; sys.path.insert(0, 'scripts')\n"
                    "import package_check as p\n"
                    "rows = [{'package': 'adm-zip', 'version': '0.5.17',\n"
                    "         'scope': 'unreachable'}]\n"
                    "lock = {'packages': {'node_modules/adm-zip':\n"
                    "         {'version': '0.5.17'}}}\n"
                    "bad = p.consumer_version_problems(rows, lock)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                note="The consumer lock is the proof. A row that describes "
                     "this repository's lock and not the consumer's is "
                     "refused."),
            Probe(
                "packages.unreachable-loaded", None,
                python_snippet(
                    "package_check.resolved_package_problems",
                    "import sys; sys.path.insert(0, 'scripts')\n"
                    "import package_check as p\n"
                    "urls = ['file:///tmp/consumer/node_modules/adm-zip/"
                    "index.js']\n"
                    "bad = p.resolved_package_problems(urls, {'adm-zip'})\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                "loads an unreachable package",
                level=1,
                control=python_snippet(
                    "package_check.resolved_package_problems, healthy",
                    "import sys; sys.path.insert(0, 'scripts')\n"
                    "import package_check as p\n"
                    "urls = ['file:///tmp/consumer/node_modules/dcmjs/build/"
                    "dcmjs.es.js']\n"
                    "bad = p.resolved_package_problems(urls, {'adm-zip'})\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                note="One resolved URL under the excepted package. The "
                     "control resolves only dcmjs."),
            Probe(
                "packages.unreachable-named", None,
                python_snippet(
                    "package_check.specifier_problems",
                    "import sys; sys.path.insert(0, 'scripts')\n"
                    "import package_check as p\n"
                    "files = {'node_modules/dcmjs/build/dcmjs.es.js':\n"
                    "         'import \"adm-zip\";\\n'}\n"
                    "bad = p.specifier_problems(files, {'adm-zip'})\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                "names an unreachable package",
                level=1,
                control=python_snippet(
                    "package_check.specifier_problems, healthy",
                    "import sys; sys.path.insert(0, 'scripts')\n"
                    "import package_check as p\n"
                    "files = {'node_modules/dcmjs/build/dcmjs.es.js':\n"
                    "         'export const ok = 1;\\n'}\n"
                    "bad = p.specifier_problems(files, {'adm-zip'})\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                note="A quoted package name in another package's file. The "
                     "package's own files are not the scan."),
            Probe(
                "packages.unreachable-trace", None,
                python_snippet(
                    "package_check.check_consumer, trace misses dcmjs",
                    _unreachable_trace_snippet(False)),
                "does not record dcmjs/build/dcmjs.es.js",
                level=1,
                control=python_snippet(
                    "package_check.check_consumer, trace records dcmjs",
                    _unreachable_trace_snippet(True)),
                note="A synthetic consumer whose trace does not record the "
                     "dcmjs ES entry or the CommonJS build the smoke run "
                     "must load. The installer and the typecheck are stubbed. "
                     "The call is check_consumer, so deleting "
                     "unreachable_problems from it turns this probe red."),
            Probe(
                "packages.smoke-requires-dcmjs", None,
                python_snippet(
                    "package_check.smoke_wiring_problems, no require",
                    _SMOKE_REQUIRES_DCMJS),
                "does not require dcmjs",
                level=1,
                control=python_snippet(
                    "package_check.smoke_wiring_problems, healthy",
                    _SMOKE_WIRING_HEALTHY),
                note="The control reads the real smoke text. Removing "
                     "createRequire(import.meta.url)(\"dcmjs\") from it "
                     "leaves this control failing."),
            Probe(
                "packages.hook-register-hooks", None,
                python_snippet(
                    "package_check.smoke_wiring_problems, module.register",
                    _SMOKE_REGISTER_HOOKS),
                "does not use registerHooks",
                level=1,
                control=python_snippet(
                    "package_check.smoke_wiring_problems, hook healthy",
                    _SMOKE_WIRING_HEALTHY),
                note="module.register does not record a require from "
                     "createRequire. The control reads the real hook text."),
            Probe(
                "packages.wasm-without-notices", None,
                python_snippet(
                    "package_check.check_tarball, wasm without notices",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import package_check as p\n"
                    "m = {'name': '@ocelli/core', 'version': '0.1.0'}\n"
                    "names = ['package.json', 'README.md', 'LICENSE-MIT',\n"
                    "         'LICENSE-APACHE', 'NOTICE',\n"
                    "         'dist/ocelli_wasm_bg.wasm']\n"
                    "bad = p.check_tarball('core', m, names)\n"
                    "print('\\n'.join(bad))\n"
                    "wanted = ('THIRD_PARTY_LICENSES', 'THIRD_PARTY_NOTICES')\n"
                    "ok = all(any(item in problem for problem in bad)\n"
                    "         for item in wanted)\n"
                    "sys.exit(1 if ok else 0)\n"),
                "has no THIRD_PARTY_LICENSES",
                level=1,
                control=python_snippet(
                    "package_check.check_tarball, wasm with notices",
                    "import sys\n"
                    "sys.path.insert(0, 'scripts')\n"
                    "import package_check as p\n"
                    "m = {'name': '@ocelli/core', 'version': '0.1.0'}\n"
                    "names = ['package.json', 'README.md', 'LICENSE-MIT',\n"
                    "         'LICENSE-APACHE', 'NOTICE',\n"
                    "         'dist/ocelli_wasm_bg.wasm',\n"
                    "         'THIRD_PARTY_LICENSES', 'THIRD_PARTY_NOTICES']\n"
                    "bad = p.check_tarball('core', m, names)\n"
                    "print('\\n'.join(bad))\n"
                    "sys.exit(1 if bad else 0)\n"),
                note="Level 1. The name list carries dist/ocelli_wasm_bg.wasm "
                     "and the files every tarball needs, and it lacks both "
                     "notice files. The control is that list plus both files "
                     "and returns none. A tarball with no wasm file is not "
                     "asked for them."),
            Probe(
                "packages.build-id-absent", None,
                python_snippet(
                    "package_check.wasm_identity_problems, no build id",
                    _WASM_IDENTITY_ABSENT),
                "carries no dist/build-id.json",
                level=1,
                control=python_snippet(
                    "package_check.wasm_identity_problems, healthy",
                    _WASM_IDENTITY_HEALTHY),
                note="F-237. The identity file is how a release proves the "
                     "module is the one its HEAD builds, so its absence is "
                     "its own refusal rather than a missing-field warning."),
            Probe(
                "packages.build-id-parse", None,
                python_snippet(
                    "package_check.wasm_identity_problems, not json",
                    _WASM_IDENTITY_PARSE),
                "does not parse to a build id object",
                level=1,
                control=python_snippet(
                    "package_check.wasm_identity_problems, healthy",
                    _WASM_IDENTITY_HEALTHY),
                note="F-237. A build id that is not valid JSON refuses "
                     "rather than crashing the gate. The next probe drives "
                     "the valid-JSON-but-not-an-object half of the same "
                     "refusal."),
            Probe(
                "packages.build-id-non-object", None,
                python_snippet(
                    "package_check.wasm_identity_problems, not an object",
                    _WASM_IDENTITY_NON_OBJECT),
                "does not parse to a build id object",
                level=1,
                control=python_snippet(
                    "package_check.wasm_identity_problems, healthy",
                    _WASM_IDENTITY_HEALTHY),
                note="F-237. Valid JSON that parses to a list is refused by "
                     "the same sentence as the unparseable form. Deleting "
                     "the object check crashes this probe instead of "
                     "refusing, which the harness reads red."),
            Probe(
                "packages.build-id-version", None,
                python_snippet(
                    "package_check.wasm_identity_problems, other version",
                    _WASM_IDENTITY_VERSION),
                "not the workspace version",
                level=1,
                control=python_snippet(
                    "package_check.wasm_identity_problems, healthy",
                    _WASM_IDENTITY_HEALTHY),
                note="F-237. The build id records the package version beside "
                     "the SHA, and the pairing is one version."),
            Probe(
                "packages.build-id-stale", None,
                python_snippet(
                    "package_check.wasm_identity_problems, stale sha",
                    _WASM_IDENTITY_STALE),
                "stale artefact",
                level=1,
                control=python_snippet(
                    "package_check.wasm_identity_problems, healthy",
                    _WASM_IDENTITY_HEALTHY),
                note="F-237. The recorded SHA is another tree's and this "
                     "HEAD is current. The digests in the input are correct, "
                     "so the SHA mismatch is the only refusal. A presence "
                     "check passes this input, which is the wrong "
                     "implementation AC3 rejects."),
            Probe(
                "packages.build-id-digest", None,
                python_snippet(
                    "package_check.wasm_identity_problems, digest mismatch",
                    _WASM_IDENTITY_DIGEST),
                "hash to",
                level=1,
                control=python_snippet(
                    "package_check.wasm_identity_problems, healthy",
                    _WASM_IDENTITY_HEALTHY),
                note="F-237. The SHA is current and the digests are not the "
                     "bytes' hash, which is an edited identity beside "
                     "unrebuilt modules."),
            Probe(
                "packages.build-id-module-absent", None,
                python_snippet(
                    "package_check.wasm_identity_problems, module absent",
                    _WASM_IDENTITY_MODULE_ABSENT),
                "tarball has no dist/decode/ocelli_wasm_bg.wasm",
                level=1,
                control=python_snippet(
                    "package_check.wasm_identity_problems, healthy",
                    _WASM_IDENTITY_HEALTHY),
                note="F-237. The build id names a digest for a module the "
                     "tarball does not carry, so the decode half of Q3 is "
                     "refused when it is missing."),
            Probe(
                "packages.build-id-dirty", None,
                python_snippet(
                    "package_check.wasm_identity_problems, dirty tree",
                    _WASM_IDENTITY_DIRTY),
                "does not record a tree without unstaged tracked changes",
                level=1,
                control=python_snippet(
                    "package_check.wasm_identity_problems, healthy",
                    _WASM_IDENTITY_HEALTHY),
                note="F-237 review S1. The build id records whether the "
                     "working tree had unstaged tracked changes, and a build "
                     "over such changes names a SHA its bytes do not come "
                     "from. The read requires the refusal for a build id "
                     "with dirty true and for one with the field absent, "
                     "which is what pins the fail-closed direction: "
                     "loosening the check to `is True` accepts the absent "
                     "field and turns this probe red."),
            Probe(
                "packages.build-id-tree", None,
                python_snippet(
                    "package_check.wasm_identity_problems, foreign tree",
                    _WASM_IDENTITY_TREE),
                "must name the index the pack staged from",
                level=1,
                control=python_snippet(
                    "package_check.wasm_identity_problems, healthy",
                    _WASM_IDENTITY_HEALTHY),
                note="F-237 review pass 2, D1. The build id records the git "
                     "write-tree of the staged index beside the SHA. The "
                     "read requires the refusal for a tree that is not this "
                     "index's and for the field absent, which pins the "
                     "fail-closed direction the same way the dirty probe "
                     "does. The staged-index case itself is the accept "
                     "direction: a tree recorded from a staged index passes "
                     "while the index is still that one, which "
                     "test_release_wasm.py's stage suite drives."),
            Probe(
                "packages.build-id-tarball-stale", None,
                python_snippet(
                    "package_check.wasm_identity_from_tarball, stale",
                    _PACKED_IDENTITY_STALE),
                "stale artefact",
                level=1,
                control=python_snippet(
                    "package_check.wasm_identity_from_tarball, current",
                    _PACKED_IDENTITY_CURRENT),
                note="S2. The pure inputs above enter at "
                     "wasm_identity_problems. This one enters at "
                     "wasm_identity_from_tarball with a real tarball and the "
                     "sandbox's own git HEAD, so the refusal is seen at the "
                     "end of the path a pack takes. Deleting the whole "
                     "function turns both this and the pure probes red, and "
                     "deleting the call in main is what the next probe "
                     "watches."),
            Probe(
                "packages.build-id-call-in-main", None,
                python_snippet("package_check main, stale build id",
                               _MAIN_REFUSES_STALE_ID),
                "stale artefact",
                level=1,
                control=python_snippet(
                    "package_check main, honest build id",
                    _MAIN_ACCEPTS_HONEST_ID),
                note="S2. All seven earlier build id probes called the "
                     "detection function directly, so deleting the call in "
                     "main left every one of them green. This one runs "
                     "main() with run, tarball_paths and check_consumer "
                     "stubbed over a wasm tarball whose build id is stale, "
                     "and requires the stale refusal in main's own output, "
                     "so any unwiring of the call is red: the two lines "
                     "commented out, the call kept with its result "
                     "discarded, the branch keyed on anything but "
                     "MODULE_PACKAGE, and the deletion. The control runs the "
                     "same stubs over an honest build id and must be green, "
                     "which is what says the refusal names the stale id and "
                     "not the stubbing."),
            Probe(
                "packages.module-surface-smoke", None,
                python_snippet(
                    "package_check.module_surface_problems, no render pin",
                    _SMOKE_WITHOUT_RENDER_PIN),
                "cannot tell the render module from the decode module",
                level=1,
                control=python_snippet(
                    "package_check.module_surface_problems, healthy",
                    _MODULE_SURFACE_HEALTHY),
                note="S3. Both modules export init, ocelli_version and the "
                     "panic surface, so a smoke built on those alone accepts "
                     "a root entry that is the decode module. The input is "
                     "the real SMOKE_SCRIPT with the render-only assertion "
                     "removed, and the control is the real pair."),
            Probe(
                "packages.module-surface-check", None,
                python_snippet(
                    "package_check.module_surface_problems, no type pin",
                    _CHECK_TS_WITHOUT_RENDER_PIN),
                "does not read apply_commands from the root entry",
                level=1,
                control=python_snippet(
                    "package_check.module_surface_problems, healthy",
                    _MODULE_SURFACE_HEALTHY),
                note="S3, the type half. The real CHECK_TS with the "
                     "render-only pin removed. A swapped staging would then "
                     "type-check under bundler and node16 with the gate "
                     "green."),
        ),
        limit="The consumer install, node import, two tsc resolutions and "
              "publish dry run need an npm install. `node_modules` is ignored "
              "and therefore absent from the `git ls-files` sandbox, so those "
              "steps have no level-3 probe. The `packages` gate runs them "
              "against the real install on every push. The unreachability "
              "checks are pure functions and have level-1 probes. "
              "`packages.unreachable-trace` calls `check_consumer` on a "
              "synthetic directory with the installer and the typecheck "
              "stubbed, so removing that call turns the probe red. "
              "`packages.smoke-requires-dcmjs` and "
              "`packages.hook-register-hooks` read the real smoke text and "
              "the real hook, so removing the dcmjs require or registerHooks "
              "turns those probes red. `packages.test-file-in-tarball` calls "
              "check_tarball for core and for react on the four test paths, "
              "and its control is the healthy list. "
              "`packages.wasm-without-notices` calls check_tarball with a "
              "wasm path and no third-party notice file, and its control is "
              "that list with both notice files. "
              "`packages.build-id-tarball-stale` and "
              "`packages.build-id-call-in-main` watch the wiring of the "
              "build id refusal, the first through a real tarball and the "
              "sandbox's own git HEAD, the second by running main() with "
              "the npm steps stubbed over a stale build id and requiring "
              "the refusal in its output, which any unwiring of the call "
              "turns off. The two "
              "module-surface probes delete the render-only assertion from "
              "the real smoke text and the real type check text in memory, "
              "and a real staging swap is driven red by the consumer install "
              "in the `packages` gate itself, which no sandbox can run. The "
              "surface refusal reads the same two constants the consumer "
              "files are written from, so its wiring is one layer beside the "
              "runtime one: dropping the module_surface_problems call leaves "
              "the smoke's throw and tsc's TS2339 and TS2578 alive in the "
              "real install, and gutting a constant turns this refusal red. "
              "The module-and-glue presence refusal for @ocelli/wasm has no "
              "dedicated probe, the same standing as the generic REQUIRED "
              "check beside it, and its addition is recorded in the "
              "entry_sites count.",
    ),
    Guard(
        id="release-wasm",
        file="scripts/release_wasm.py",
        gate="-",
        spec="docs/RELEASE.md item 6 and the F-237 review's D3 ruling",
        refuses="A release tarball whose build id does not name the release "
                "revision or its tree, does not record a clean tree, whose "
                "recorded digests differ from a cold build of the tagged "
                "source, or whose packed module bytes differ from that cold "
                "build. A revision that does not resolve to a commit, a cold "
                "build or a pack that fails, and a tarball without the build "
                "id or without both modules are refused as well. F-281 scans "
                "the actual cold package bytes before hashing them and refuses "
                "a leaking build before comparison.",
        claims=("*",),
        covered_by=("scripts/tests/test_release_wasm.py "
                    "(run by the `guards` gate)",),
        limit="The cold build needs wasm-pack and the pinned toolchain for "
              "minutes, which no probe sandbox carries and no floor probe "
              "may wait on. The tests drive the comparison and the tarball "
              "round trip on synthetic inputs, and the real cold build runs "
              "when `/release` runs the script at preflight item 8, before "
              "any tag, push or publish. The script reads the dirty flag, "
              "the SHA and the tree out of the build id stage.mjs wrote, so "
              "a stage that lied about any of them is caught here only when "
              "the bytes differ from the tag's build: a dirty change that "
              "leaves both modules byte-identical to what the tag builds "
              "would pass with a false clean flag. The packages gate refuses "
              "a recorded dirty flag and a tree that is not the index it "
              "runs at, for the same reason it refuses a recorded stale SHA.",
    ),
    Guard(
        id="viewer-build",
        file="scripts/viewer_build_check.py",
        gate="packages",
        spec="F-217 AC18 in `.claude/plans/F-217-design.md`, the viewer's "
             "`vite build` passing in CI, the lead decision that a build "
             "without `crates/ocelli-wasm/pkg` passes and leaves the import "
             "to runtime, where it fails and the core reads as not built, "
             "and F-266 in `.claude/plans/F-266-design.md`: the worker's "
             "prefetch is gone, the emitted surface is inspected in raw "
             "bytes across every recursive dist output, and no emitted file "
             "may reach the build machine's absolute path.",
        refuses="A viewer build that fails with the wasm pkg absent, or that "
                "then emits a wasm file or drops the runtime import of the "
                "pkg URL. A viewer build that fails with a pkg present, or "
                "that then emits no wasm glue chunk or no `.wasm` asset, or "
                "whose worker does not import the emitted wasm glue chunk, or "
                "where any emitted file reaches the build machine's absolute "
                "path: the temporary build base or the real checkout root, "
                "raw or URL-encoded as a path prefix with a boundary, or the "
                "standalone `/@fs` marker, in a fetch, an import or any "
                "other position.",
        claims=("*",),
        probes=(
            Probe(
                "viewer-build.absent-bundled", None,
                python_snippet("viewer_build_check.absent_problems",
                               _VIEWER_ABSENT_BUNDLED),
                "does not keep a runtime import()",
                level=1,
                control=python_snippet(
                    "viewer_build_check.absent_problems, healthy",
                    _VIEWER_ABSENT_HEALTHY),
                note="Level 1. A pkg-absent build whose worker imports a "
                     "bundled chunk and which emitted wasm files, which is "
                     "what a build that found a pkg it should not have "
                     "looks like. The control keeps the runtime import and "
                     "emits no wasm file."),
            Probe(
                "viewer-build.present-external", None,
                python_snippet("viewer_build_check.present_problems",
                               _VIEWER_PRESENT_EXTERNAL),
                "no ocelli_wasm chunk",
                level=1,
                control=python_snippet(
                    "viewer_build_check.present_problems, healthy",
                    _VIEWER_PRESENT_HEALTHY),
                note="Level 1. A pkg-present build that left the URL "
                     "external, which is what a config that always marks it "
                     "external produces. The control emits the glue chunk and "
                     "the `.wasm` and imports the chunk."),
            Probe(
                "viewer-build.present-missing-glue-import", None,
                python_snippet("viewer_build_check.present_problems",
                               _VIEWER_PRESENT_MISSING_GLUE),
                "does not import the emitted ocelli_wasm glue chunk",
                level=1,
                control=python_snippet(
                    "viewer_build_check.present_problems, healthy",
                    _VIEWER_PRESENT_HEALTHY),
                note="Level 1, F-266. A pkg-present build whose worker "
                     "does not import the emitted ocelli_wasm glue chunk, so "
                     "the wasm glue would not load. The fixture keeps every "
                     "healthy name and byte except the worker body, so only "
                     "the missing-glue-import refusal causes the RED; the "
                     "healthy control is the same emission set with the "
                     "hashed glue import in place."),
            Probe(
                "viewer-build.present-absolute-fetch", None,
                python_snippet("viewer_build_check.present_problems",
                               _VIEWER_PRESENT_FETCH),
                "reaches the build machine's absolute path",
                level=1,
                control=python_snippet(
                    "viewer_build_check.present_problems, healthy",
                    _VIEWER_PRESENT_HEALTHY),
                note="Level 1, F-266. A pkg-present build whose worker "
                     "prefetches the absolute `/@fs` pkg URL ahead of its "
                     "bundled import, the removed preflight shape. The "
                     "fixture keeps the valid glue and `.wasm` names and the "
                     "hashed import, so only the absolute-reach refusal "
                     "causes the RED; the healthy control is the same "
                     "emission set with the fetch line gone. The scan covers "
                     "every emitted file in raw bytes, so the refusal is not "
                     "worker-only."),
        ),
        limit="The two builds need an npm install, and `node_modules` is "
              "ignored and therefore absent from the `git ls-files` sandbox, "
              "so the build steps and the missing-library refusal have no "
              "level-3 probe. The `packages` gate runs both builds against "
              "the real install on every push. The present state uses a "
              "stand-in pkg, because the frontend job has no Rust toolchain, "
              "so it proves what Vite emits for a pkg that exists and not "
              "that the real pkg instantiates. The worker-count refusals have "
              "no probe.",
    ),
    Guard(
        id="advisories",
        file="scripts/advisory_check.py",
        gate="advisories",
        spec="`.claude/plans/F-218-design.md`",
        refuses="A high or critical advisory in the published npm runtime "
                "with no covering exception, a stale or misshapen exception, "
                "an override of a closure package, and an audit report that "
                "is missing, unreadable or the wrong version.",
        claims=("*",),
        probes=(
            Probe(
                "advisories.unexcepted-high", None,
                python_snippet("advisory_check unexcepted high",
                               _ADVISORY_UNEXCEPTED_HIGH),
                "has no exception",
                level=1,
                control=python_snippet("advisory healthy, unexcepted high",
                                       _ADVISORY_HEALTHY)),
            Probe(
                "advisories.unexcepted-critical", None,
                python_snippet("advisory_check unexcepted critical",
                               _ADVISORY_UNEXCEPTED_CRITICAL),
                "has no exception",
                level=1,
                control=python_snippet(
                    "advisory healthy, unexcepted critical",
                    _ADVISORY_HEALTHY),
                note="critical sorts before high. Membership is the test."),
            Probe(
                "advisories.new-advisory", None,
                python_snippet("advisory_check new advisory", _ADVISORY_NEW),
                "has no exception",
                level=1,
                control=python_snippet("advisory healthy, new advisory",
                                       _ADVISORY_HEALTHY),
                note="The row lists one high id and the report carries a "
                     "second. A package-level waiver would accept both."),
            Probe(
                "advisories.stale-advisory", None,
                python_snippet("advisory_check stale advisory",
                               _ADVISORY_STALE),
                "no longer reports",
                level=1,
                control=python_snippet("advisory healthy, stale advisory",
                                       _ADVISORY_HEALTHY)),
            Probe(
                "advisories.outside-closure", None,
                python_snippet("advisory_check outside closure",
                               _ADVISORY_OUTSIDE),
                "OK",
                level=1, polarity="accept",
                note="vite is outside the published closure. A high advisory "
                     "on it needs no row."),
            Probe(
                "advisories.moderate-warns", None,
                python_snippet("advisory_check moderate",
                               _ADVISORY_MODERATE),
                "WARN",
                level=1, polarity="accept",
                note="An unexcepted moderate exits 0 and names itself."),
            Probe(
                "advisories.no-report", None,
                python_snippet("advisory_check no report",
                               _ADVISORY_NO_REPORT),
                "did not produce a report",
                level=1,
                control=python_snippet("advisory healthy, no report",
                                       _ADVISORY_HEALTHY)),
            Probe(
                "advisories.report-version", None,
                python_snippet("advisory_check report version",
                               _ADVISORY_VERSION),
                "report version",
                level=1,
                control=python_snippet("advisory healthy, report version",
                                       _ADVISORY_HEALTHY)),
            Probe(
                "advisories.unknown-severity", None,
                python_snippet("advisory_check unknown severity",
                               _ADVISORY_UNKNOWN),
                "unknown severity",
                level=1,
                control=python_snippet("advisory healthy, unknown severity",
                                       _ADVISORY_HEALTHY),
                note="severe is not one of the five severities npm uses."),
            Probe(
                "advisories.exception-incomplete",
                _advisory_blank_decided_by,
                script("python3", "scripts/advisory_check.py", "exceptions"),
                "is missing"),
            Probe(
                "advisories.exception-scope",
                _advisory_scope_dev_only,
                script("python3", "scripts/advisory_check.py", "exceptions"),
                "is not unreachable"),
            Probe(
                "advisories.exception-scope-padded",
                _advisory_scope_padded,
                script("python3", "scripts/advisory_check.py", "exceptions"),
                "is not unreachable",
                note="scope = \"unreachable \" is a different spelling. "
                     "Stripping it would accept the row and drop it from "
                     "the consumer proof."),
            Probe(
                "advisories.exception-proof",
                _advisory_unknown_proof,
                script("python3", "scripts/advisory_check.py", "exceptions"),
                "names no proof the packages gate runs"),
            Probe(
                "advisories.exception-stale",
                _advisory_stale_version,
                script("python3", "scripts/advisory_check.py", "exceptions"),
                "stale advisory exception"),
            Probe(
                "advisories.install-script",
                _advisory_install_script,
                script("python3", "scripts/advisory_check.py", "exceptions"),
                "has an install script"),
            Probe(
                "advisories.shipped-override",
                _advisory_shipped_override,
                script("python3", "scripts/advisory_check.py", "exceptions"),
                "overrides do not reach a consumer"),
            Probe(
                "advisories.nested-override",
                _advisory_nested_override,
                script("python3", "scripts/advisory_check.py", "exceptions"),
                "overrides do not reach a consumer",
                note="The override sits under dcmjs. A top-level key scan "
                     "would miss it."),
        ),
        limit="The live audit needs the registry, so the npm section has no "
              "level-3 probe in the sandbox. Level-1 probes call "
              "`audit_problems` on synthetic reports. The exceptions section "
              "is level 3 over the sandbox copy of the tracked lock and "
              "manifests. This gate's verdict follows the advisory database "
              "and can change without a tree change.",
    ),

    # -- the example viewer launcher --------------------------------------
    Guard(
        id="example-dev",
        file="bin/example-dev.sh",
        gate="-",
        spec="`.claude/plans/F-191-design.md`, the helper prints its base URL "
             "before the example viewer starts",
        refuses="Starting the example viewer when the helper never prints "
                "its base URL, rather than launching Vite against an empty "
                "address.",
        claims=("*",),
        probes=(
            Probe(
                "example-dev.silent-helper",
                _example_dev_silent_helper,
                script("bin/example-dev.sh"),
                "the example helper did not print a URL",
                control=Invoke(
                    "example-dev reaches a printed URL",
                    _example_dev_reaches_a_url),
                control_expect="example helper http://127.0.0.1:9",
                note="The plan requires the helper's base URL before Vite. "
                     "The probe stubs the build and the binary so the sandbox "
                     "can reach the wait, and shortens that wait. The control "
                     "stubs the build, writes one URL and stubs Vite, and "
                     "must not print this refusal."),
        ),
    ),

    # -- the folder viewer dev launcher -----------------------------------
    Guard(
        id="folder-viewer-dev",
        file="bin/folder-viewer-dev.mjs",
        gate="-",
        spec="`.claude/commands/implement-feature.md` section 3, a new "
             "refusal arrives with its probe, and the F-245 plan's launcher "
             "section, owned INT and TERM cleanup controlled by the launcher",
        refuses="Stopping an owned process group named by a pid that is not "
                "a positive integer other than the launcher's own, or with a "
                "signal that is neither SIGINT nor SIGTERM; a group "
                "liveness probe or a group signal that fails with something "
                "other than ESRCH; an owned group still alive after the "
                "SIGKILL confirmation deadline; and an owned phase whose "
                "stop rejected, rather than reporting the failure and "
                "exiting non-zero.",
        claims=("*",),
        covered_by=("tools/bench/tests/folder_viewer_dev_test.mjs",),
        probes=(
            Probe(
                "folder-viewer-dev.invalid-owned-pid",
                None,
                _launcher_probe("invalid-owned-pid",
                                _LAUNCHER_INVALID_PID_BODY),
                "invalid owned pid",
                control=_LAUNCHER_SETTLE_INVOKE,
                note="The pid check runs before anything else, so the "
                     "driver names the launcher's own pid and no real group "
                     "is signalled. The control stops an already exited "
                     "detached child's pid, which leads no group, and "
                     "settles."),
            Probe(
                "folder-viewer-dev.invalid-stop-signal",
                None,
                _launcher_probe("invalid-stop-signal",
                                _LAUNCHER_INVALID_SIGNAL_BODY),
                "invalid stop signal",
                control=_LAUNCHER_SETTLE_INVOKE,
                note="The signal check runs before the first kill, so pid 1 "
                     "is never contacted. The control is the same dead "
                     "group settle."),
            Probe(
                "folder-viewer-dev.group-probe-failed",
                None,
                _launcher_probe("group-probe-failed",
                                _LAUNCHER_PROBE_FAILED_BODY),
                "group probe failed",
                control=_LAUNCHER_SETTLE_INVOKE,
                note="process.kill is replaced for the liveness signal 0 "
                     "only, so the probe throws EPERM where the launcher "
                     "expects ESRCH or success, and no real group 12345 is "
                     "contacted. The control leaves kill alone."),
            Probe(
                "folder-viewer-dev.group-signal-failed",
                None,
                _launcher_probe("group-signal-failed",
                                _LAUNCHER_SIGNAL_FAILED_BODY),
                "group signal failed",
                control=_LAUNCHER_SETTLE_INVOKE,
                note="process.kill answers the liveness probe true and "
                     "throws on the real signal, so the refusal is the send "
                     "and not the probe. The control leaves kill alone."),
            Probe(
                "folder-viewer-dev.stop-did-not-settle",
                None,
                _launcher_probe("never-settles",
                                _LAUNCHER_NEVER_SETTLES_BODY),
                "owned group stop did not settle",
                control=_LAUNCHER_SETTLE_INVOKE,
                note="kill always answers true and the child-closed promise "
                     "never resolves, so both deadlines pass at about four "
                     "seconds and the refusal is the hard deadline. The "
                     "control settles at once on a dead group."),
            Probe(
                "folder-viewer-dev.phase-stop-failed",
                None,
                _launcher_probe("phase-failed",
                                _LAUNCHER_PHASE_FAILED_BODY),
                "owned phase stop failed",
                control=_LAUNCHER_PHASE_SETTLE_INVOKE,
                note="The phase's own child exits at once, but the replaced "
                     "kill keeps the group probe alive past the hard "
                     "deadline, so stopOwnedGroup rejects and done() "
                     "converts that into the phase refusal. The control is "
                     "the same phase against a real dead group."),
        ),
    ),

    # -- the runner and the source resolver --------------------------------
    # Step 6 of the native arm is probed through its own extracted lines and
    # a stub `cargo` and stub desktop binary, because a probe that ran the
    # step for real would run the whole native arm inside the sandbox. The
    # builders are in the `Step 6 of the native arm` section above `GUARDS`.

    Guard(
        id="runner",
        file="bin/ocelli.sh",
        gate="-",
        spec="`.claude/WORKFLOW.md`, a skipped gate is not a pass. F-238, "
             "the shipped native build links and its desktop binary reports",
        refuses="A command whose prerequisite is absent, rather than running "
                "it and reporting whatever comes out. And a shipped native "
                "build whose own output names no ocelli-desktop executable "
                "or names more than one, or a shipped native desktop binary "
                "that exits non-zero, does not report the NoAdapter tier on "
                "an Apple host, reports NoAdapter without its no-backend "
                "cause line, or prints no tier on any other host, rather "
                "than failing the native arm. F-281 refuses generic rustflags "
                "that replace the wasm target configuration and unusable remap "
                "inputs before compilation.",
        claims=("*",),
        probes=(
            Probe("runner.wasm-rustflags-precedence", None,
                  python_snippet("wasm RUSTFLAGS", _wasm_remap_shell_input("RUSTFLAGS")),
                  "RUSTFLAGS is set", level=1,
                  control=python_snippet("wasm flags healthy", _wasm_remap_shell_input(None))),
            Probe("runner.wasm-encoded-flags-precedence", None,
                  python_snippet("wasm encoded flags", _wasm_remap_shell_input("CARGO_ENCODED_RUSTFLAGS")),
                  "CARGO_ENCODED_RUSTFLAGS is set", level=1,
                  control=python_snippet("wasm flags healthy", _wasm_remap_shell_input(None))),
            Probe("runner.absent-prerequisite", None,
                  script("bin/ocelli.sh", "oracle"),
                  "reference stack is not installed",
                  control=script("bin/ocelli.sh", "gate", "--list"),
                  note="The sandbox never carries tools/oracle/node_modules, "
                       "because `git ls-files` does not, so the refusal is "
                       "the sandbox's natural state. The control is "
                       "`gate --list`, which proves the runner itself works "
                       "in the sandbox and does not print this message."),
            Probe("runner.step6-exits-without-a-report",
                  lambda box: _write_step6_probe(
                      box, report=_HONEST_APPLE_REPORT, exit_code=3),
                  Invoke("probe-f238-step6.sh, an honest report and exit 3",
                         _run_step6_probe),
                  "exited 3 instead of reporting its tier",
                  control=Invoke("probe-f238-step6.sh, an honest report and "
                                 "exit 0", _step6_reports_and_exits),
                  note="The non-zero-exit refusal. The step's own lines are "
                       "extracted from the sandbox copy of the runner and "
                       "run against a stub `cargo` whose build writes a "
                       "binary that prints the honest Apple report and then "
                       "exits 3, the way a panic while tearing down would: "
                       "the report alone passes both Apple greps, so the "
                       "non-zero status is the only thing this refusal "
                       "hangs on. The control is the same fragment against "
                       "a binary that reports and exits 0."),
            Probe("runner.step6-wrong-tier-on-apple",
                  lambda box: _write_step6_probe(
                      box, report=_DEV_APPLE_REPORT, exit_code=0),
                  Invoke("probe-f238-step6.sh, a development-style report",
                         _run_step6_probe),
                  "did not report Tier Cpu, decided by NoAdapter on an "
                  "Apple host",
                  control=Invoke("probe-f238-step6.sh, an honest report and "
                                 "exit 0", _step6_reports_and_exits),
                  note="The Apple match refusal. The stub prints a "
                       "development-style report and only its tier line is "
                       "load bearing: it is a tier, so the step reached a "
                       "report, and it is not the shipped one, so the "
                       "branch must refuse. The control prints the shipped "
                       "report and exits 0."),
            Probe("runner.step6-wrong-tier-over-the-cause-line",
                  lambda box: _write_step6_probe(
                      box, report=_WRONG_TIER_APPLE_REPORT, exit_code=0),
                  Invoke("probe-f238-step6.sh, a wrong tier line over the "
                         "cause line",
                         _run_step6_probe),
                  "did not report Tier Cpu, decided by NoAdapter on an "
                  "Apple host",
                  control=Invoke("probe-f238-step6.sh, an honest report and "
                                 "exit 0", _step6_reports_and_exits),
                  note="The wrong-tier refusal's exit. The rejected state "
                       "pairs a tier line that is not the shipped one with "
                       "the cause line, so the Apple match refusal is the "
                       "only one that fires and its exit is the only "
                       "non-zero the step can produce. "
                       "step6-wrong-tier-on-apple's rejected state also "
                       "lacks the cause line, so there a later refusal's "
                       "own exit produces the non-zero and this refusal's "
                       "exit could go missing unwatched. The control is the "
                       "honest report, which the step must accept."),
            Probe("runner.step6-override-cannot-reach-the-binary",
                  lambda box: _write_step6_probe(
                      box, report=_HONEST_APPLE_REPORT, exit_code=0,
                      override_report=_OVERRIDDEN_APPLE_REPORT,
                      without_env_u=True),
                  Invoke("probe-f238-step6.sh, env -u dropped and "
                         "OCELLI_TIER=cpu exported",
                         lambda box: _run_step6_probe(
                             box, env={"OCELLI_TIER": "cpu"})),
                  "did not report Tier Cpu, decided by NoAdapter on an "
                  "Apple host",
                  control=Invoke(
                      "probe-f238-step6.sh, env -u intact and "
                      "OCELLI_TIER=cpu exported",
                      _step6_override_stays_out),
                  note="The F-238 review's S2. The rejected state drops "
                       "`env -u` from the extracted fragment, so the "
                       "caller's `OCELLI_TIER=cpu` reaches the stub binary, "
                       "which answers it the way `probe.rs` does: the "
                       "override returns from `detect` before the "
                       "no-backend guard, so the report names `Override` "
                       "and carries no cause line, and the step must "
                       "refuse. The control is the same fragment with "
                       "`env -u` intact, which must stay green, so its "
                       "green and the red above differ only in the shield."),
            Probe("runner.step6-cause-line-missing",
                  lambda box: _write_step6_probe(
                      box, report=_APPLE_REPORT_WITHOUT_CAUSE,
                      exit_code=0),
                  Invoke("probe-f238-step6.sh, NoAdapter without its cause "
                         "line",
                         _run_step6_probe),
                  "without its no-backend cause line",
                  control=Invoke("probe-f238-step6.sh, an honest report and "
                                 "exit 0", _step6_reports_and_exits),
                  note="The F-238 review's S3. The stub prints the NoAdapter "
                       "tier line without the `backends` cause line, which "
                       "is what reaches the step when a `probe.rs` stops "
                       "setting `no_backend_compiled`, and the step must "
                       "refuse rather than let the cause go silent. The "
                       "control prints the full report."),
            Probe("runner.step6-no-tier-off-apple",
                  lambda box: _write_step6_probe(
                      box, report="", exit_code=0, host="Linux"),
                  Invoke("probe-f238-step6.sh, an off-Apple host and no "
                         "report",
                         _run_step6_probe),
                  "printed no tier report",
                  control=Invoke("probe-f238-step6.sh, an off-Apple host "
                                 "and a report", _step6_off_apple_report),
                  note="The off-Apple refusal. The fragment runs with "
                       "`uname` pinned to Linux, so the branch runs on "
                       "every host, this Apple one included, and the stub "
                       "prints nothing, so no line starts with `Tier`. The "
                       "control prints a report whose first line is a tier "
                       "and exits 0."),
            Probe("runner.step6-target-triple-over-a-stale-binary",
                  lambda box: _write_step6_probe(
                      box, report=_HONEST_APPLE_REPORT, exit_code=0,
                      stale_report=_DEV_APPLE_REPORT),
                  Invoke("probe-f238-step6.sh, CARGO_BUILD_TARGET set over "
                         "a stale release binary",
                         _run_step6_probe_naming_its_binary),
                  "the step ran the binary its build named",
                  polarity="accept",
                  control=Invoke("probe-f238-step6.sh, an honest report and "
                                 "exit 0", _step6_reports_and_exits),
                  note="The F-238 review's S1. The stub build honours the "
                       "exported `CARGO_BUILD_TARGET` the way cargo does: "
                       "it writes the desktop binary into the triple "
                       "directory and its `--message-format` JSON names "
                       "that path, while an earlier build's desktop binary "
                       "sits at the target directory's "
                       "`release/ocelli-desktop` printing a "
                       "development-style report, which is not the shipped "
                       "one, so a run of the stale path refuses. The stub "
                       "binary touches a marker file when it runs, and the "
                       "runner reads it, because the step's own lines are "
                       "silent on a green run: an exit 0 without the "
                       "marker is reported as the refusal it is. The "
                       "control is the same fragment with no target "
                       "exported and the stub writing "
                       "`release/ocelli-desktop`."),
            Probe("runner.step6-no-named-executable",
                  lambda box: _write_step6_probe(
                      box, report=_HONEST_APPLE_REPORT, exit_code=0,
                      stale_report=_HONEST_APPLE_REPORT,
                      named_desktops=0),
                  Invoke("probe-f238-step6.sh, a build that names no "
                         "desktop executable",
                         lambda box: _run_step6_probe(
                             box,
                             env={"CARGO_BUILD_TARGET": _STEP6_TRIPLE})),
                  "named no ocelli-desktop executable",
                  control=Invoke(
                      "probe-f238-step6.sh, a triple build that names the "
                      "desktop binary",
                      _step6_triple_build_names_the_binary),
                  note="The ruling's refuse half. The build's output names "
                       "no ocelli-desktop executable and the earlier "
                       "build's binary sits at the path the target "
                       "directory would suggest, printing the honest "
                       "shipped report, so a step that falls back to that "
                       "path runs it and passes. The step must refuse with "
                       "its own refusal instead. The control is the same "
                       "exported target and the same stale binary, with "
                       "the build writing and naming the desktop binary in "
                       "the triple directory, which the step must run and "
                       "pass."),
            Probe("runner.step6-two-named-executables",
                  lambda box: _write_step6_probe(
                      box, report=_HONEST_APPLE_REPORT, exit_code=0,
                      stale_report=_HONEST_APPLE_REPORT,
                      named_desktops=2),
                  Invoke("probe-f238-step6.sh, a build that names two "
                         "desktop executables",
                         lambda box: _run_step6_probe(
                             box,
                             env={"CARGO_BUILD_TARGET": _STEP6_TRIPLE})),
                  "named 2 ocelli-desktop executables, expected exactly one",
                  control=Invoke(
                      "probe-f238-step6.sh, a triple build that names the "
                      "desktop binary",
                      _step6_triple_build_names_the_binary),
                  note="The pass 6 review's S1. The build names two "
                       "ocelli-desktop executables. A multi-target build's "
                       "stream carries two, one under each target's "
                       "directory: cargo emits one such message per "
                       "requested target, so which single binary a "
                       "first-match parse checks is decided by the order "
                       "cargo finishes the units and not by anything the "
                       "step controls. The step must refuse naming the "
                       "count and run nothing. A parse that takes the "
                       "first match runs the first named binary, which "
                       "here prints the honest report and passes, so "
                       "under the break it exists to catch, as over a "
                       "parse that fell back to the stale path, this probe "
                       "reports HARNESS rather than red. The control is "
                       "the same exported "
                       "target and the same stale binary with the build "
                       "naming exactly one desktop executable, which the "
                       "step must run and pass."),
        ),
        limit="The step 6 probes run the step's extracted lines against a "
              "stub `cargo` and a stub desktop binary, because driving them "
              "for real means running the whole native arm inside the "
              "sandbox. The stubs' reports follow `tier_report` in "
              "`crates/ocelli-native/src/lib.rs`. The stub build honours an "
              "exported `CARGO_BUILD_TARGET` and, asked for a message "
              "format, prints the `compiler-artifact` lines the step reads, "
              "naming the paths it wrote, of which two desktop ones is the "
              "state `runner.step6-two-named-executables` refuses. "
              "`bin/ocelli.sh gate native` stays the end-to-end watcher: it "
              "runs the step against the real binary on every run.",
    ),
    Guard(
        id="source-dir",
        file="scripts/source_dir.py",
        gate="-",
        spec="runbook probe 18, the bootstrap converter's fail-closed loader",
        refuses="A bootstrap converter run with no configured private source, "
                "rather than treating redaction as the identity function.",
        claims=("*",),
        probes=(
            Probe("source-dir.unconfigured", None,
                  script("python3", "scripts/source_dir.py"),
                  "are not configured",
                  control=Invoke(
                      "source_dir with a configured directory",
                      lambda box: box.run(
                          ["python3", "scripts/source_dir.py"],
                          env={"OCELLI_SOURCE_DIR": str(box.path)})),
                  note="Runbook probe 18 made standing. Its loader once "
                       "returned an empty rule list when the private map was "
                       "absent, so redaction quietly became the identity "
                       "function."),
        ),
    ),
    Guard(
        id="split-hld",
        file="scripts/split_hld.py",
        gate="-",
        spec="runbook probe 18, and `docs/hld/` is the authored text",
        refuses="Writing tracked Markdown from a private source with no "
                "redaction map beside it, and a split that lost or invented "
                "content.",
        claims=("*",),
        probes=(
            Probe("split-hld.cannot-run", _empty_source_directory,
                  Invoke("split_hld --check, empty source directory",
                         lambda box: box.run(
                             ["python3", "scripts/split_hld.py", "--check"],
                             env={"OCELLI_SOURCE_DIR":
                                  str(box.path / "probe-source")})),
                  "A check that cannot run is NOT a check that",
                  control=script("python3", "scripts/split_hld.py", "--check"),
                  control_status=1,
                  control_expect="are not configured",
                  note="Runbook probe 18's lesson generalised: a check with "
                       "nothing to check must not say so by succeeding. The "
                       "control is the same command with no source directory "
                       "configured at all, which refuses for a DIFFERENT "
                       "declared reason and with a different exit code, so "
                       "the probe proves the converter tells the two apart "
                       "rather than refusing everything."),
        ),
        limit="The redaction-map fail-closed branch sits behind pandoc "
              "conversion of the private source `.docx`. The document and "
              "conversion input are absent from the tracked repository, so a "
              "`git ls-files` sandbox cannot reach that branch or the related "
              "drift and section-mapping refusals.",
    ),

    # -- the new guard this story ships ------------------------------------
    Guard(
        id="lint-policy",
        file="scripts/lint_policy_check.py",
        gate="guards",
        spec="HLD 27.1, the denied lint table",
        refuses="A lint in HLD 27.1's table weakened below the level the "
                "specification sets, a crate that stops inheriting the "
                "workspace lint table, any `.rs` file in a crate putting "
                "one of those lints back to sleep with an inner allow, by "
                "name or through a group that contains it, and, since "
                "F-232, an `unsafe_code` row below 'forbid' in "
                "[workspace.lints.rust], an `unsafe` gate that no longer "
                "runs scripts/unsafe_allowlist_check.py beside it, and a "
                "member library root without "
                "`#![doc(test(attr(forbid(unsafe_code))))]`, which is what "
                "refuses `unsafe` in a doctest.",
        claims=("*",),
        probes=(
            Probe("lint-policy.weakened", _lint_policy_weakened,
                  script("python3", "scripts/lint_policy_check.py"),
                  "is 'allow' and HLD 27.1 requires",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.unsafe-code-not-forbidden",
                  _unsafe_code_at_deny,
                  script("python3", "scripts/lint_policy_check.py"),
                  "must be 'forbid'",
                  needs="cargo", profile="deep",
                  note="F-232 requires both mechanisms. `deny` is HLD 27.1's "
                       "literal level and it is refused: an inner `allow` "
                       "silences a deny and cannot silence a forbid, which "
                       "is why the table went one level stronger."),
            Probe("lint-policy.unsafe-script-dropped-beside-the-lint",
                  _the_unsafe_arm_running_something_else,
                  script("python3", "scripts/lint_policy_check.py"),
                  "must stay in the `unsafe` gate",
                  needs="cargo", profile="deep",
                  note="F-232's other half. The table is present at forbid "
                       "and the CI step is untouched, so the only loss is "
                       "the script in the arm. The lint does not reach the "
                       "vendored packages or the trybuild files, which the "
                       "script audits, so the arm going quiet leaves half of "
                       "R5 enforced by nothing."),
            Probe("lint-policy.uninherited", _lint_policy_uninherited,
                  script("python3", "scripts/lint_policy_check.py"),
                  "does not inherit the workspace lint table",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.doctest-forbid-removed",
                  _doctest_forbid_removed,
                  script("python3", "scripts/lint_policy_check.py"),
                  "is a member library root and does not carry",
                  needs="cargo", profile="deep",
                  note="F-232. The [workspace.lints.rust] table does not "
                       "reach a doctest, so each member library root "
                       "carries `#![doc(test(attr(forbid(unsafe_code))))]`, "
                       "which rustdoc injects into every doctest of the "
                       "crate. One root loses the line and nothing else "
                       "moves. The workspace has no doctests today, so the "
                       "floor checks the attribute is present, and it acts "
                       "on the first doctest anyone writes."),
            Probe("lint-policy.doctest-forbid-behind-a-separator",
                  _doctest_forbid_behind_a_separator,
                  script("python3", "scripts/lint_policy_check.py"),
                  "holds a character other than printable ASCII and tab",
                  needs="cargo", profile="deep",
                  note="F-232, review pass 5. The root is split at LF "
                       "only, as rustc ends a `//` comment, and a head "
                       "line holding anything but printable ASCII and tab "
                       "is refused naming the line, so CR, NEL, U+2028 and "
                       "the other separators Python splits at cannot hide "
                       "the attribute text inside a comment. The unit tests "
                       "carry one case per separator."),
            Probe("lint-policy.group-allow", _group_allow_at_a_crate_root,
                  script("python3", "scripts/lint_policy_check.py"),
                  "allows the lint group",
                  note="The most serious thing the S03 review found. "
                       "`#![allow(clippy::pedantic)]` names none of HLD "
                       "27.1's five lints and disables four of them, and "
                       "`clippy::restriction` disables indexing_slicing. "
                       "MEASURED with cargo rather than read: on a minimal "
                       "crate carrying `cast_possible_truncation = \"deny\"` "
                       "and one `x as i32`, under the pinned 1.97.1 "
                       "toolchain, cargo clippy exits 101 without the "
                       "attribute and 0 with it. The guard matched by lint "
                       "NAME, so both the `clippy` gate and the `guards` gate "
                       "went green with the arithmetic denies switched off, "
                       "which is the defect class CLAUDE.md names as the one "
                       "that reaches patients.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.expect-attribute",
                  _expect_attribute_at_a_crate_root,
                  script("python3", "scripts/lint_policy_check.py"),
                  "re-allows",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.manifest-not-utf8",
                  _a_manifest_that_is_not_utf8,
                  script("python3", "scripts/lint_policy_check.py"),
                  "cannot be read as UTF-8 text",
                  note="The read was unguarded, so a `Cargo.toml` that is not "
                       "UTF-8 arrived as a `UnicodeDecodeError` traceback "
                       "with no FAIL header. Fail-closed, and still the wrong "
                       "way to tell a maintainer what to do, which is the "
                       "S03 review's fifth-pass finding in the CI floor check "
                       "one file over. The byte planted is a lone 0x80, a "
                       "continuation byte with no lead byte, which cargo "
                       "refuses as well."),
            Probe("lint-policy.nothing-scanned", _no_crate_sources_at_all,
                  script("python3", "scripts/lint_policy_check.py"),
                  "not one `.rs` file was read",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.allow-outside-the-crate-root",
                  _named_allow_outside_the_crate_root,
                  script("python3", "scripts/lint_policy_check.py"),
                  "re-allows `cast_possible_truncation`",
                  note="The second half of the same defect. The guard read "
                       "`<crate>/src/lib.rs` and nothing else, so an allow in "
                       "`main.rs` or in any module file was invisible. "
                       "Measured that it applies: with `src/lib.rs` carrying "
                       "nothing but `pub mod inner;` and the attribute in "
                       "`src/inner.rs`, cargo clippy goes from 101 to 0. An "
                       "inner attribute in a module file governs that module.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.item-allow-is-permitted",
                  _item_allow_with_a_reason,
                  script("python3", "scripts/lint_policy_check.py"),
                  "carry no inner allow or expect of a denied lint",
                  polarity="accept",
                  note="The direction that is not obvious. HLD 27.1's note "
                       "asks for a deliberate, visible choice, and the outer "
                       "`#[allow(...)]` on one item with a reason IS that "
                       "choice. One character separates it from the refused "
                       "form, so a guard that refused this would be refusing "
                       "the remedy its own message recommends. FOUR item "
                       "kinds since the fifth pass, a fn, a struct, an impl "
                       "and a statement, because the probe planted on a `fn` "
                       "alone and the guard now refuses the same attribute on "
                       "a `mod`.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.outer-allow-on-a-module",
                  _outer_allow_on_a_module,
                  script("python3", "scripts/lint_policy_check.py"),
                  "an outer attribute on a `mod` item covers the whole "
                  "module tree",
                  note="The refusal above's other half, and the guard used to "
                       "give opposite verdicts on the same scope. It refused "
                       "an inner attribute at a crate root BECAUSE it covers "
                       "the crate, and permitted an outer one on a module, "
                       "which covers a module. MEASURED under the pinned "
                       "1.97.1 toolchain: `src/inner.rs` with one `x as i32` "
                       "and `src/lib.rs` reading "
                       "`#[allow(clippy::cast_possible_truncation)] pub mod "
                       "inner;` takes cargo clippy from 101 to 0. The accept "
                       "probe planted its outer allow on a `fn`, so the `mod` "
                       "case was never exercised in either direction.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.whitespace-in-the-lint-path",
                  _whitespace_in_the_lint_path,
                  script("python3", "scripts/lint_policy_check.py"),
                  "allows the lint group",
                  note="Rust tokenises `clippy :: pedantic` exactly as "
                       "`clippy::pedantic`, and the captured name carried its "
                       "spaces into the set lookup and matched nothing. So "
                       "the whole nine-name REFUSED_GROUPS list was one space "
                       "away from unreachable. MEASURED under 1.97.1: no "
                       "attribute exits 101, `#![allow(clippy :: pedantic)]` "
                       "exits 0, `#![allow(clippy:: pedantic)]` exits 0 and "
                       "`#![expect(clippy :: cast_possible_truncation)]` "
                       "exits 0.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.member-outside-crates-uninherited",
                  _member_outside_crates_uninherited,
                  script("python3", "scripts/lint_policy_check.py"),
                  "does not inherit the workspace lint table",
                  note="The workspace has fourteen members and the check read "
                       "thirteen: `crates/` was hard-coded and Cargo.toml "
                       "says `members = [\"crates/*\", \"tools/oracle\"]`. "
                       "The member is read from the manifest here rather than "
                       "named, because a literal would be the same assumption "
                       "that cost the workspace its fourteenth member.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.member-outside-crates-group-allow",
                  _member_outside_crates_group_allow,
                  script("python3", "scripts/lint_policy_check.py"),
                  "allows the lint group",
                  note="The other half of the same hole. With both this and "
                       "the uninherited probe applied, the check exited 0 "
                       "printing `13 crate(s) inherit the table, 33 .rs "
                       "file(s)`, and the census exited 0 beside it. "
                       "`tools/oracle` is a compiled member with thirteen "
                       "`.rs` files.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.member-unresolvable",
                  _unresolvable_workspace_member,
                  script("python3", "scripts/lint_policy_check.py"),
                  "resolves to no directory carrying a Cargo.toml",
                  note="cargo refuses this workspace. A check that walks the "
                       "members it can resolve and reports the smaller number "
                       "as a pass is AGENTS.md's named failure of answering a "
                       "question about a smaller set in the language of "
                       "success.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.no-members-declared",
                  _no_workspace_members_at_all,
                  script("python3", "scripts/lint_policy_check.py"),
                  "declares no `members` this parser can read",
                  note="The empty-set case for the member walk, which is the "
                       "same shape as `lint-policy.nothing-scanned` one level "
                       "up. With no member the inheritance pass, the "
                       "attribute pass and the file count all answer a "
                       "question about nothing.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.group-row-in-the-workspace-table",
                  _group_row_in_the_workspace_table,
                  script("python3", "scripts/lint_policy_check.py"),
                  "carries the lint GROUP",
                  note="The table switching itself off in one line. The row "
                       "regex matched a quoted level only, so "
                       "`pedantic = { level = \"allow\", priority = 1 }` was "
                       "invisible and the check went on printing that all "
                       "five lints were at or above 27.1's level. MEASURED "
                       "under 1.97.1: that row beside "
                       "`cast_possible_truncation = \"deny\"` takes cargo "
                       "clippy from 101 to 0, because the higher priority is "
                       "applied last.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.group-row-with-a-trailing-comment",
                  _group_row_after_a_blank_line_with_a_trailing_comment,
                  script("python3", "scripts/lint_policy_check.py"),
                  "carries the lint GROUP",
                  note="The fifth consecutive route past this guard, and the "
                       "first that took the whole `guards` gate with it. "
                       "`LINT_ROW` anchored on `\\s*$` and a TOML trailing "
                       "comment is not whitespace. On a REQUIRED row that "
                       "failed safe, reporting the row missing. On the group "
                       "row the fifth pass added parsing for it failed OPEN. "
                       "Put after a blank line the declared-constant capture "
                       "missed it too, because a non-greedy `\\n\\n` stopped "
                       "inside the table. MEASURED with cargo on a minimal "
                       "crate under 1.97.1: baseline exit 101, and with "
                       "`pedantic = { level = \"allow\", priority = 1 } "
                       "# keeps noise down` appended, exit 0. In this "
                       "repository the same row left this check at 0, the "
                       "census at 0 and `gate guards` ALL GREEN.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.quoted-group-row",
                  _quoted_group_row,
                  script("python3", "scripts/lint_policy_check.py"),
                  "carries the lint GROUP",
                  note="The fifth spelling of one row in five passes, and the "
                       "first to defeat the row regex and its declared "
                       "backstop together. MEASURED under 1.97.1 on a minimal "
                       "workspace: baseline 101, and `\"pedantic\" = { level "
                       "= \"allow\", priority = 1 }` as the LAST line of the "
                       "table gives cargo 0, the guard 0 printing \"no group "
                       "row weaker than deny\" and the census 0. In the "
                       "MIDDLE of the table the ratchet held, digest "
                       "`034c52d0054007ea` against `adf2cb2237be28da`, so the "
                       "position is what this probe is about. Both halves "
                       "read the table with `tomllib` now.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.two-line-group-row",
                  _two_line_group_row,
                  script("python3", "scripts/lint_policy_check.py"),
                  "cannot be parsed as TOML",
                  note="A DECLARED residual until the eleventh pass. TOML 1.0 "
                       "puts an inline table on one line and cargo accepts it "
                       "over two, MEASURED at cargo clippy 101 to 0 with the "
                       "guard at exit 0. `tomllib` rejects it, and a document "
                       "cargo accepts and this parser rejects is refused "
                       "rather than read as an empty table, which is the "
                       "fail-closed direction the regexes had backwards.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.unparseable-member-manifest",
                  _a_member_manifest_that_is_not_toml,
                  script("python3", "scripts/lint_policy_check.py"),
                  "is a workspace member cargo reports and its Cargo.toml "
                  "cannot be parsed as TOML",
                  note="The fail-closed half of reading the MEMBER manifests "
                       "with `tomllib`. The regex pair this replaced answered "
                       "\"does not inherit\" for a document nobody could "
                       "parse, which is a refusal naming the wrong thing, and "
                       "one rule weaker in the same shape is silence. The run "
                       "is red for a second reason too, because cargo cannot "
                       "read the workspace either, so the expected fragment "
                       "is the member sentence rather than the exit code.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.quoted-required-row-is-permitted",
                  _quoted_required_row,
                  script("python3", "scripts/lint_policy_check.py"),
                  "clippy lint(s) at or above HLD 27.1's level",
                  polarity="accept",
                  note="The accept half of the quoted key. MEASURED under "
                       "1.97.1: `\"cast_possible_truncation\" = \"deny\"` "
                       "leaves cargo clippy at 101, so the lint is denied and "
                       "the guard has to say so. A repair that refused the "
                       "quoting rather than reading through it would pass the "
                       "group probe above and refuse a legitimate manifest.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.dotted-required-row-is-permitted",
                  _dotted_required_row,
                  script("python3", "scripts/lint_policy_check.py"),
                  "clippy lint(s) at or above HLD 27.1's level",
                  polarity="accept",
                  note="The other legitimate spelling, and what says the "
                       "guard did not simply learn one more alternation. "
                       "MEASURED under 1.97.1: "
                       "`cast_possible_truncation.level = \"deny\"` leaves "
                       "cargo clippy at 101. A parser reading TOML sees the "
                       "same row in the bare, quoted, dotted and inline "
                       "forms, and each of those was a separate finding in a "
                       "separate pass while the reader was a regex.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.commented-required-row-is-permitted",
                  _required_row_with_a_trailing_comment,
                  script("python3", "scripts/lint_policy_check.py"),
                  "clippy lint(s) at or above HLD 27.1's level",
                  polarity="accept",
                  note="The accept half of the same regex, and it is what "
                       "distinguishes the fix that was made from the one "
                       "that looks like it. Stripping the comment before "
                       "matching keeps the row body under the same anchor. "
                       "Loosening the anchor to `.*$` would pass the group "
                       "probe above and would also read "
                       "`cast_possible_truncation = \"deny\" is what we want` "
                       "as a row. A comment on a required row weakens "
                       "nothing and the guard has to say so.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.excluded-named-member",
                  _exclude_a_named_workspace_member,
                  script("python3", "scripts/lint_policy_check.py"),
                  "allows the lint group",
                  note="`exclude` was applied to explicitly listed members "
                       "and cargo does not do that. MEASURED: with "
                       "`members = [\"crates/*\", \"tools/oracle\"]` and "
                       "`exclude = [\"tools/oracle\"]`, `cargo metadata "
                       "--no-deps` reports 14 packages with the oracle among "
                       "them and clippy compiles it, while this guard printed "
                       "\"13 workspace member(s) ... 33 .rs file(s)\" and "
                       "exited 0. That is the same pair of numbers the "
                       "header records as the fifth pass's defect, reached "
                       "through a different key, and `gate guards` went red "
                       "only because probe "
                       "`lint-policy.member-outside-crates-group-allow` "
                       "happens to pick `tools/oracle`.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.comment-in-the-lint-path",
                  _comment_in_the_lint_path,
                  script("python3", "scripts/lint_policy_check.py"),
                  "allows the lint group",
                  note="The sixth route past this guard and the second "
                       "lexer rule it did not know. `_names_in` normalised "
                       "whitespace and nothing else, and Rust strips comments "
                       "before it sees a token, so `clippy::/*x*/pedantic` is "
                       "the same token stream as `clippy::pedantic`. MEASURED "
                       "with cargo on a minimal crate under the pinned "
                       "1.97.1: baseline exit 101, "
                       "`#![allow(clippy::/*c*/pedantic)]` exit 0, "
                       "`#![allow(clippy::/*c*/cast_possible_truncation)]` "
                       "exit 0, and a newline-and-`//`-comment form exit 0. "
                       "Planted in a sandbox clone of this repository the "
                       "whole `guards` gate was green.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.unreadable-lint-argument",
                  _unreadable_lint_argument,
                  script("python3", "scripts/lint_policy_check.py"),
                  "could not read to its end",
                  note="The half of the same route that stripping comments "
                       "does not close. `INNER_ALLOW` captures up to the "
                       "first `)` and a block comment can hold one, so what "
                       "reaches the name split is the fragment `clippy::/*`. "
                       "MEASURED under 1.97.1: "
                       "`#![allow(clippy::/*)*/pedantic)]` exits 0 on a crate "
                       "denying cast_possible_truncation. The guard fails "
                       "CLOSED on a list it did not read to its end rather "
                       "than reporting a fragment as an unrecognised lint.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.rustflags-allow",
                  _rustflags_allow_a_denied_lint,
                  script("python3", "scripts/lint_policy_check.py"),
                  "in `rustflags`",
                  note="`.cargo/config.toml` is read by cargo and was read by "
                       "nothing here: no file under scripts/, bin/, ci/, "
                       ".githooks/ or .github/ mentioned `rustflags`. "
                       "MEASURED on the minimal crate: "
                       "`[build] rustflags = [\"-Aclippy::pedantic\"]` exit "
                       "0, `[\"-Aclippy::cast_possible_truncation\"]` exit 0, "
                       "the `[target.'cfg(all())']` form exit 0 and the "
                       "bare-string form exit 0. Added to an ocelli sandbox, "
                       "where there is no `.cargo/` today, every check stayed "
                       "green.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.cargo-config-is-permitted",
                  _a_cargo_config_that_lowers_nothing,
                  script("python3", "scripts/lint_policy_check.py"),
                  "cargo config(s) lower no denied lint through rustflags",
                  polarity="accept",
                  note="The direction that says which decision was made. The "
                       "guard refuses the FLAG and not the file. A cargo "
                       "config is the ordinary home for an alias, a linker "
                       "choice, a target runner and `[net]` settings, and a "
                       "guard refusing its existence would be refusing a "
                       "legitimate state and pushing a real need into a "
                       "workaround nothing watches. `-D warnings` here RAISES "
                       "a level and must be permitted.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.path-dependency-member",
                  _a_path_dependency_member,
                  script("python3", "scripts/lint_policy_check.py"),
                  "does not inherit the workspace lint table",
                  note="`[workspace] members` is not the member set. cargo "
                       "makes every path dependency of a member a member too, "
                       "and `workspace_members` read only the globs. "
                       "MEASURED: adding `vendor/probe` and "
                       "`probe-vendored = { path = \"../../vendor/probe\" }` "
                       "to a crate manifest made `cargo metadata --no-deps` "
                       "report 15 packages while the guard printed \"14 "
                       "workspace member(s)\" at exit 0 and the census exited "
                       "0. That is pass 5's `tools/oracle` defect through a "
                       "different key, which is why the set comes from cargo "
                       "now rather than from a harder read of the globs.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.module-outside-the-member",
                  _a_module_outside_the_member,
                  script("python3", "scripts/lint_policy_check.py"),
                  "allows the lint group",
                  note="`member_sources` globbed `member.rglob(\"*.rs\")`, so "
                       "a `#[path]` module whose source is outside the member "
                       "directory was never opened. MEASURED under 1.97.1: a "
                       "crate whose lib.rs reads `#[path = "
                       "\"../../shared_outside/shared.rs\"] pub mod shared;` "
                       "exits 101, and with `#![allow(clippy::pedantic)]` at "
                       "the top of that file it exits 0 while the guard never "
                       "reads it.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.clean-module-outside-the-member",
                  _a_clean_module_outside_the_member,
                  Invoke("lint-policy.one-added-path", _one_added_lint_path),
                  "one additional `#[path]` module followed",
                  polarity="accept",
                  control=script("python3", "scripts/lint_policy_check.py"),
                  note="The other direction. A module source outside the "
                       "member directory is legal Rust and says nothing about "
                       "lint levels, so following `#[path]` must not turn the "
                       "layout itself into a refusal. Since the S03 review's "
                       "tenth pass, traversal evidence uses an actual count. "
                       "The OK line named the four keys in a fixed string, so "
                       "this probe passed on a sentence that would have "
                       "printed identically had the file been skipped, and "
                       "the count is derived from the sources actually read. "
                       "The fixture records the real guard's baseline and "
                       "requires exactly one additional followed path after "
                       "planting the module. Other repository modules do not "
                       "set this expectation. The group-allow companion "
                       "challenges reading the planted file's content.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.cfg-attr-module-path",
                  _a_cfg_attr_module_outside_the_member,
                  script("python3", "scripts/lint_policy_check.py"),
                  "allows the lint group",
                  note="Key three with a spelling the code did not read, and "
                       "the file knew it elsewhere: `INNER_ALLOW` "
                       "deliberately matches an `allow` reached through "
                       "`cfg_attr` and says so, while `MODULE_PATH` required "
                       "`path` to be the first thing inside the attribute. "
                       "MEASURED under the pinned 1.97.1 toolchain on a "
                       "minimal workspace: the plain form refused at guard "
                       "exit 1, this form at guard exit 0, and both take "
                       "cargo clippy from 101 to 0. Planted in a full clone "
                       "of this repository the guard printed its usual "
                       "\"46 .rs file(s)\" line at exit 0 having read neither "
                       "file.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.raw-string-module-path",
                  _a_raw_string_module_outside_the_member,
                  script("python3", "scripts/lint_policy_check.py"),
                  "allows the lint group",
                  note="The second spelling, and the file knew this one too: "
                       "`INCLUDE_PATH` below `MODULE_PATH` already "
                       "carries `(?:r#*)?`, because a raw string literal is "
                       "the same file name written another way. MEASURED the "
                       "same way, on the minimal workspace and again in a "
                       "full clone: guard exit 0 with cargo clippy taken from "
                       "101 to 0.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.clean-cfg-attr-module-path",
                  _a_clean_cfg_attr_module_outside_the_member,
                  Invoke("lint-policy.one-added-path", _one_added_lint_path),
                  "one additional `#[path]` module followed",
                  polarity="accept",
                  control=script("python3", "scripts/lint_policy_check.py"),
                  note="The direction widening `MODULE_PATH` could get wrong. "
                       "`cfg_attr` is legal Rust and says nothing about lint "
                       "levels, and the guard REFUSES a `#[path]` it cannot "
                       "resolve, so an over-tight read of the wrapper would "
                       "refuse a crate that moves a module behind a feature. "
                       "The expect witness is emitted only after comparing "
                       "actual counts. The fixture records the baseline "
                       "and requires exactly one additional followed path "
                       "after planting this module. The group-allow companion "
                       "challenges reading the planted file's content.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.required-row-with-a-tail",
                  _a_required_row_with_a_tail,
                  script("python3", "scripts/lint_policy_check.py"),
                  "cannot be parsed as TOML",
                  note="A required row with rubbish after its value, which is "
                       "not TOML at all. This probe watched `LINT_ROW`'s tail "
                       "anchor until the eleventh pass: MEASURED in the "
                       "seventh, deleting `_row_body` and loosening the tail "
                       "to `.*$` left both accept twins green while "
                       "`cast_possible_truncation = \"deny\" and we mean it` "
                       "read as a `deny` row and the guard said nothing. "
                       "There is no row regex to loosen now, so what it "
                       "watches is the direction that replaced it: a document "
                       "`tomllib` cannot parse is REFUSED, where the regexes "
                       "returned an empty table and the check went on to "
                       "report five absent lints. The refusal is stronger "
                       "than the one this probe used to expect, which is why "
                       "the expected fragment moved.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.crate-root-outside-the-member",
                  _crate_root_outside_the_member,
                  script("python3", "scripts/lint_policy_check.py"),
                  "allows the lint group",
                  note="The eighth route past this guard and the THIRD key to "
                       "pass 5's `tools/oracle` defect. Pass 7 followed "
                       "`#[path]` from a crate root it assumed was under "
                       "`src/`, and a manifest's `[lib] path`, `[[bin]] path` "
                       "or `[[test]] path` puts that root anywhere. MEASURED "
                       "under the pinned 1.97.1 toolchain on a minimal crate "
                       "carrying `cast_possible_truncation = \"deny\"`: with "
                       "`[lib] path = \"../../outside/lib.rs\"` and that file "
                       "holding `#![allow(clippy::pedantic)]` and one "
                       "`x as i32`, cargo clippy exits 0 against a baseline of "
                       "101, and in a full copy of this repository the guard "
                       "exited 0 printing \"46 .rs file(s), `#[path]` modules "
                       "followed\", having scanned the now-unused "
                       "`crates/ocelli-core/src/lib.rs`. `cargo metadata` "
                       "already returns `targets[].src_path` for every target "
                       "of every member, so the walk is seeded from cargo's "
                       "own answer rather than from a fourth guess.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.clean-crate-root-outside-the-member",
                  _clean_crate_root_outside_the_member,
                  script("python3", "scripts/lint_policy_check.py"),
                  "cargo target root(s) seeded",
                  polarity="accept",
                  note="The other direction. A `[lib] path` outside the "
                       "member is legal cargo and says nothing about lint "
                       "levels, so seeding the walk from `targets[].src_path` "
                       "must not turn the LAYOUT into a refusal. The member's "
                       "own src/lib.rs is left in place and unread by cargo, "
                       "which is the state that would make a guard refusing "
                       "the shape rather than the attribute look correct. "
                       "The accept status is the assertion: this legal layout "
                       "must not be refused. The paired "
                       "`crate-root-outside-the-member` probe puts a group "
                       "allow in the same moved root and proves it is scanned. "
                       "The output fragment confirms the production path, but "
                       "does not couple this property to the workspace-wide "
                       "target count, which changes when unrelated targets "
                       "land.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.unreadable-crate-root",
                  _crate_root_the_guard_cannot_open,
                  script("python3", "scripts/lint_policy_check.py"),
                  "as a compilation root of the workspace member",
                  note="cargo metadata answers happily on a `[lib] path` that "
                       "names no file, MEASURED under the pinned 1.97.1 "
                       "toolchain, so a seeded root the guard cannot open is "
                       "a state the guard actually reaches. Refused rather "
                       "than skipped, on the same argument as an unresolvable "
                       "`#[path]`: it names a file clippy compiles and this "
                       "pass did not read, which is exactly the state the "
                       "group-allow measurement above was taken in.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.unreadable-library-root",
                  _crate_root_the_guard_cannot_open,
                  script("python3", "scripts/lint_policy_check.py"),
                  "is a member library root and could not be read",
                  note="F-232. The same missing `[lib] path` as "
                       "`lint-policy.unreadable-crate-root`, read by the "
                       "doctest attribute check. A library root it cannot "
                       "open is an unknown, and an unknown is not a forbid, "
                       "so it is refused rather than skipped.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.cap-lints-allow",
                  _cap_lints_allow,
                  script("python3", "scripts/lint_policy_check.py"),
                  "caps EVERY lint",
                  note="The eighth pass's other route into the same guard. "
                       "`rustflag_problems` refused `-A`, `--allow`, `-W` and "
                       "`--warn`, the flags that NAME a lint, and "
                       "`--cap-lints` names none and caps all of them. It was "
                       "in neither the refused set nor the declared "
                       "out-of-scope list, which named only "
                       "`$CARGO_HOME/config.toml`, `RUSTFLAGS` and "
                       "`--config`, so that declaration was not exhaustive. "
                       "MEASURED under the pinned 1.97.1 toolchain with the "
                       "`clippy` gate's own -D warnings passed: the two-token "
                       "form, the `=` form and the bare-string form all take "
                       "cargo from 101 to 0, and planted in a full copy of "
                       "this repository the guard exited 0 printing \"1 cargo "
                       "config(s) lower no denied lint through rustflags\", "
                       "which asserts the false thing positively.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.cap-lints-warn",
                  _cap_lints_warn,
                  script("python3", "scripts/lint_policy_check.py"),
                  "caps EVERY lint",
                  note="The second of the two weakening levels, and there are "
                       "only four levels, so this pair covers the whole space "
                       "and `CAP_LINTS_KEEPING` needs no place in the "
                       "declared-constant ratchet. MEASURED under 1.97.1: "
                       "`warn` takes cargo clippy from 101 to 0 as `allow` "
                       "does, because the cap is applied AFTER the "
                       "-D warnings the `clippy` gate passes rather than "
                       "before it, which is the reading that makes `warn` "
                       "look harmless.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.cap-lints-deny-is-permitted",
                  _cap_lints_deny,
                  script("python3", "scripts/lint_policy_check.py"),
                  "cargo config(s) lower no denied lint through rustflags",
                  polarity="accept",
                  note="Which decision was made, again. The guard refuses a "
                       "`--cap-lints` LEVEL that weakens and not the flag, on "
                       "the same argument that made it refuse the flag and "
                       "not the file. MEASURED under 1.97.1: `deny` leaves "
                       "cargo clippy at 101 and so does `forbid`, so refusing "
                       "either would be refusing a legitimate state.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.force-warn-a-denied-lint",
                  _force_warn_a_denied_lint,
                  script("python3", "scripts/lint_policy_check.py"),
                  "in `rustflags`",
                  note="The flag that was expected to RAISE and was measured "
                       "to weaken. `--force-warn` was put down beside `-D` "
                       "and `-F` in the eighth pass's own instruction and "
                       "cargo says otherwise: MEASURED under the pinned "
                       "1.97.1 toolchain with -D warnings passed exactly as "
                       "the `clippy` gate passes it, "
                       "`[\"--force-warn\", \"clippy::cast_possible_truncation\"]` "
                       "exits 0, the `=` form exits 0 and the group form "
                       "exits 0, while `[\"-Dwarnings\"]` and "
                       "`[\"-Fclippy::cast_possible_truncation\"]` both stay "
                       "at 101. It forces the level to warn and OUTRANKS "
                       "-D warnings. The lint is read from HLD 27.1's copy in "
                       "Cargo.toml rather than named here.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.deny-a-group-is-permitted",
                  _deny_a_group_in_rustflags,
                  script("python3", "scripts/lint_policy_check.py"),
                  "cargo config(s) lower no denied lint through rustflags",
                  polarity="accept",
                  note="The acceptance direction of the tenth pass's message "
                       "split, and the reason the refusal was not narrowed "
                       "instead. `clippy::pedantic` defaults to allow, so a "
                       "project may legitimately turn it on from a cargo "
                       "config, and `-D` is the flag that does it: MEASURED "
                       "under the pinned 1.97.1 toolchain, "
                       "`[\"-Dclippy::pedantic\"]` exits 101 with the "
                       "`clippy` gate's own -D warnings and 101 without it. "
                       "`-W` on the same group is a DIFFERENT measurement and "
                       "stays refused: without -D warnings it takes the same "
                       "crate from 101 to 0 and demotes the "
                       "cast_possible_truncation error to a warning, because "
                       "a group flag outranks the manifest for every member "
                       "lint. This probe is what stops the over-tight repair, "
                       "refusing any rustflag naming a group, and the "
                       "over-loose one, dropping groups from "
                       "`ALLOWING_FLAGS`'s reach, from both reading as "
                       "correct.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.empty-rustflags-is-permitted",
                  _rustflags_that_are_empty,
                  script("python3", "scripts/lint_policy_check.py"),
                  "cargo config(s) lower no denied lint through rustflags",
                  polarity="accept",
                  note="`_flag_values` returned `tokens or None` and this "
                       "guard's `None` means \"a value this parser cannot "
                       "read\", so `rustflags = []`, which is what a config "
                       "holds when the last flag is removed, was refused as "
                       "unread arguments reaching rustc. An empty ANSWER is "
                       "not no answer. An unclosed `[` and a value holding "
                       "something that is not a string literal are still "
                       "`None`, because in those two there really are "
                       "arguments this parser did not read.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.dotted-lints-inheritance-is-permitted",
                  _dotted_lints_inheritance,
                  script("python3", "scripts/lint_policy_check.py"),
                  "workspace member(s) from",
                  polarity="accept",
                  note="A guard refusing a legitimate state. TOML's dotted "
                       "spelling `lints.workspace = true` above `[package]` "
                       "is the same table as `[lints]` with `workspace = "
                       "true` under it, and the guard's regex read one of "
                       "them. MEASURED under the pinned 1.97.1 toolchain on a "
                       "minimal crate carrying `cast_possible_truncation = "
                       "\"deny\"` and one `x as i32`: with that line above "
                       "`[package]` cargo clippy exits 101, so the table IS "
                       "inherited, while the guard refused at exit 1. Written "
                       "ABOVE the first table header deliberately: under "
                       "`[package]` the same line is `package.lints`, which "
                       "cargo reports as an unused manifest key and does not "
                       "inherit, measured at exit 0, and refusing that "
                       "spelling is right.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.include-macro",
                  _an_include_macro_hiding_a_group_allow,
                  script("python3", "scripts/lint_policy_check.py"),
                  "allows the lint group",
                  note="The FOURTH key to the set of files this guard reads, "
                       "after the member glob, `targets[].src_path` and "
                       "`#[path]`, and the ninth consecutive route past the "
                       "guard. `include!` pastes a file's tokens in, so that "
                       "file is compiled and is named by none of the other "
                       "three. MEASURED under the pinned 1.97.1 toolchain: an "
                       "`include!`d file carrying `#[allow(clippy::pedantic)]` "
                       "on a `#[path]` module takes cargo clippy from 101 to 0 "
                       "in a minimal crate AND in a full copy of this "
                       "repository, where the guard exited 0 printing its "
                       "usual \"46 .rs file(s)\" line having read neither "
                       "file. The attribute is the outer form on a `mod` "
                       "because rustc REJECTS an inner `#![allow(...)]` at the "
                       "top of an included file, measured, and the two have "
                       "the same scope, which is the fifth pass's finding.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.clean-include-macro",
                  _a_clean_include_macro,
                  script("python3", "scripts/lint_policy_check.py"),
                  "1 `include!`(s) followed",
                  polarity="accept",
                  note="The other direction. `include!` is legal Rust and says "
                       "nothing about lint levels, so following it must not "
                       "turn the construct into a refusal. Without this the "
                       "obvious repair, refusing every `include!`, would pass "
                       "the probe above and refuse a crate that generates "
                       "code, which is the runbook's sentence about a guard "
                       "that fails on everything.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.unresolvable-include-macro",
                  _an_include_macro_naming_no_file,
                  script("python3", "scripts/lint_policy_check.py"),
                  "did not read the source it pastes in",
                  note="The same argument as an unresolvable `#[path]`: a file "
                       "that is compiled and was not read, which is the state "
                       "every measurement in the guard's header was taken in. "
                       "rustc resolves the argument against the directory of "
                       "the file the macro is written in, which is NOT the "
                       "rule `#[path]` uses, so the resolution is written out "
                       "rather than shared.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.computed-include-macro",
                  _an_include_macro_the_guard_cannot_resolve,
                  script("python3", "scripts/lint_policy_check.py"),
                  "could not read a file name out of it",
                  note="`include!(concat!(env!(\"OUT_DIR\"), \"/x.rs\"))` is "
                       "what a build script writes, and only the build knows "
                       "where that is. The guard refuses rather than passing "
                       "over an `include!` whose file name it could not read, "
                       "because generated code carrying a group allow is the "
                       "same hole through a path nobody typed.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.unreadable-member-source",
                  _a_member_source_that_is_not_utf8,
                  script("python3", "scripts/lint_policy_check.py"),
                  "is reached by this check's walk of the workspace member",
                  note="`member_sources` caught `(OSError, "
                       "UnicodeDecodeError)` and CONTINUED with the path still "
                       "in its result, and `main` then read the same file "
                       "again with no guard at all, so this state was a raw "
                       "traceback at exit 1 rather than a refusal under the "
                       "FAIL header. That is the presentation "
                       "`scripts/ci_floor_check.py` stopped giving in the "
                       "fifth pass and the eighth pass restated four lines "
                       "earlier in this same guard. One read, one answer. "
                       "This probe discriminates on the MESSAGE and not on the "
                       "exit status, and that is worth saying: the unfixed "
                       "guard also exits 1 here, by tracebacking, so only the "
                       "`expect` fragment tells the refusal from the crash.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.dotted-rustflags-key",
                  _dotted_rustflags_key,
                  script("python3", "scripts/lint_policy_check.py"),
                  "in `rustflags`",
                  note="`RUSTFLAG_KEY`'s `^` anchor required the key to start "
                       "its line, and TOML's dotted spelling never does. "
                       "MEASURED under the pinned 1.97.1 toolchain: "
                       "`build.rustflags = "
                       "[\"-Aclippy::cast_possible_truncation\"]` takes cargo "
                       "clippy from 101 to 0 and the group form does too, "
                       "while `_flag_values` returned `[]` for both. Planted "
                       "in a full copy of this repository the guard printed "
                       "\"1 cargo config(s) lower no denied lint through "
                       "rustflags\" at exit 0, which is the eighth pass's "
                       "`--cap-lints` outcome exactly. The config is parsed "
                       "with `tomllib` now, which retires the whole "
                       "regex-against-TOML class from that function.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.quoted-rustflags-key",
                  _quoted_rustflags_key,
                  script("python3", "scripts/lint_policy_check.py"),
                  "in `rustflags`",
                  note="TOML's third spelling of the same key and the second "
                       "the anchor could not see. MEASURED under the pinned "
                       "1.97.1 toolchain: `[build]` with `\"rustflags\" = "
                       "[\"-Aclippy::pedantic\"]` takes cargo clippy from 101 "
                       "to 0. A parsed document has ONE key here where the "
                       "regex had three spellings, which is why the repair was "
                       "`tomllib` rather than a fourth alternative.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.cargo-config-unparseable",
                  _a_cargo_config_that_is_not_toml,
                  script("python3", "scripts/lint_policy_check.py"),
                  "does not parse as TOML",
                  note="cargo refuses a config it cannot parse, so this is not "
                       "a working state, and a parse failure read as a file "
                       "declaring no rustflags answers a question about an "
                       "empty set in the language of success. The regex this "
                       "replaced had no notion of a document at all, so a "
                       "malformed config was silently a config with no "
                       "`rustflags` in it. It discriminates on the MESSAGE "
                       "rather than on the exit status, and the reason is "
                       "worth recording: a malformed config at the repository "
                       "root also makes `cargo metadata` fail, which this "
                       "guard already refuses on, so the unfixed guard exits 1 "
                       "here for a different reason and only the `expect` "
                       "fragment tells the two apart. A malformed config in a "
                       "SUBDIRECTORY is not read by a root `cargo metadata` at "
                       "all, and there the new refusal is the only one.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.dotted-cargo-config-is-permitted",
                  _a_dotted_cargo_config_that_lowers_nothing,
                  script("python3", "scripts/lint_policy_check.py"),
                  "cargo config(s) lower no denied lint through rustflags",
                  polarity="accept",
                  note="The direction the `tomllib` repair could get wrong. A "
                       "dotted key is ordinary TOML and a cargo config is the "
                       "ordinary home for a job count, an alias and a linker "
                       "choice, so reading the document must not turn the "
                       "SPELLING into a refusal. `-Dwarnings` raises a level "
                       "and must be permitted here exactly as it is in the "
                       "bracketed form.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.runner-not-utf8",
                  _a_runner_that_is_not_utf8,
                  script("python3", "scripts/lint_policy_check.py"),
                  "Whether the `unsafe` gate still runs",
                  note="The guard reads `bin/ocelli.sh` to establish the "
                       "declared substitution for HLD 27.1's `unsafe_code` "
                       "deny, and a runner it cannot decode leaves that "
                       "question UNKNOWN. An unknown is not an enforcement, so "
                       "it refuses under the FAIL header rather than arriving "
                       "as a `UnicodeDecodeError` traceback, which is the "
                       "presentation the fifth pass took away from "
                       "`scripts/ci_floor_check.py` and the eighth pass from "
                       "this file's `Cargo.toml` read.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.runner-arms-unreadable",
                  _a_runner_with_no_run_gate_region,
                  script("python3", "scripts/lint_policy_check.py"),
                  "cannot be read for its gate arms",
                  note="The other half of reading the arm through "
                       "`ci_floor_check.gate_commands`: that reader REFUSES a "
                       "runner it cannot delimit, and this guard must not turn "
                       "the refusal into the answer no. A restructured runner "
                       "is a person's decision and the message says so.",
                  needs="cargo", profile="deep"),
            Probe("lint-policy.unsafe-gate-named-only-in-a-comment",
                  _the_unsafe_gate_named_only_in_a_comment,
                  script("python3", "scripts/lint_policy_check.py"),
                  "must stay in the `unsafe` gate",
                  note="**One line of regex producing a positive assertion of "
                       "a false thing.** The declared substitution for HLD "
                       "27.1's `unsafe_code` deny is that the `unsafe` gate "
                       "runs `scripts/unsafe_allowlist_check.py`, and this "
                       "guard read the arm with "
                       "`^\\\\s*unsafe\\\\)[^\\\\n]*?python3 "
                       "scripts/unsafe_allowlist_check\\\\.py`, where "
                       "`[^\\\\n]*?` reaches a `#` as happily as a command. "
                       "MEASURED with the arm rewritten to run another gate's "
                       "command and the real one moved into a trailing "
                       "comment, and the CI step deleted: `bash -n` 0, this "
                       "guard exit 0 PRINTING \"unsafe_code denied by "
                       "scripts/unsafe_allowlist_check.py in the `unsafe` "
                       "gate, which is the declared substitution\", "
                       "`scripts/ci_floor_check.py` exit 0, the census exit 0 "
                       "and both unit suites exit 0. The script then ran "
                       "nowhere and HLD 27.2 R5 was enforced by nothing. The "
                       "repair already existed two files over: "
                       "`_ci_arm_commands` above calls "
                       "`ci_floor_check.gate_commands`, which is "
                       "comment-stripped and span-aware by construction, and "
                       "this guard is its third caller now. That is the "
                       "propagation failure again, the answer present in the "
                       "repository and not reaching the caller. F-232 made "
                       "both mechanisms required, so the same plant now "
                       "refuses with the script-dropped message rather than "
                       "with neither-mechanism-is-present.",
                  needs="cargo", profile="deep"),
        ),
        limit="`REFUSED_GROUPS` is a list of nine names that exists only in "
              "the guard, and a probe can only ever write one of them, so "
              "narrowing the list to `clippy::pedantic` would leave "
              "`lint-policy.group-allow` green with eight groups unguarded. "
              "That is the shape `device.owned-accessor` has, and the answer "
              "is the same: the set is in the declared-constant ratchet, so "
              "narrowing it fails the census in the same change. Two of the "
              "nine are measured to reach 27.1's table under clippy 1.97.1 "
              "and the other seven are refused as blanket allows, which the "
              "message says rather than overclaiming. **The second limit "
              "was a TOML row this guard's regex could not read, and it is "
              "not a limit any more.** It was declared twice and both "
              "declarations claimed a division of labour with the declared "
              "constant `Cargo.toml:workspace.lints`: a two-line inline table "
              "for the sixth pass, a dotted key for the ninth, each measured "
              "past `LINT_ROW` at cargo clippy 101 to 0 and each said to be "
              "caught on the digest instead. **That sentence was false of the "
              "third spelling and the eleventh pass measured it.** A QUOTED "
              "key defeated both mechanisms at once: `\"pedantic\" = { level "
              "= \"allow\", priority = 1 }` as the LAST line of the table "
              "gave cargo 0, the guard 0 printing \"no group row weaker than "
              "deny\" and the census 0, because the constant's capture ended "
              "at the last line beginning with a bare key. In the middle of "
              "the table the ratchet held, `034c52d0054007ea` against "
              "`adf2cb2237be28da`, so the boundary was exact. Both halves "
              "read the tables with `tomllib` now and the constant records "
              "the guard's own parse, so every spelling is one code path and "
              "the two mechanisms cannot agree with each other while "
              "disagreeing with the grammar. What is refused rather than "
              "read is a document `tomllib` cannot parse, which is the "
              "two-line row, and `lint-policy.two-line-group-row` watches it. "
              "The "
              "third limit arrived with the seventh pass's fix and is the "
              "PROFILE: this guard reads its member set from `cargo metadata "
              "--no-deps`, so every probe here declares `needs=\"cargo\"` and "
              "sits in the deep profile rather than in the floor, which is "
              "the same rule `nostd` already lives under for `cargo tree`. "
              "The guard itself still runs on every pull request in the "
              "`guards` gate, and since the ninth pass so does the deep "
              "harness, because `gate guards-deep` is a STEP in the "
              "unconditional `guards` job rather than the push-to-main job it "
              "used to be. This sentence said the harness watching the guard "
              "had moved to push-to-main, and it was still saying it a pass "
              "after that job was deleted, which the S03 review's tenth pass "
              "found. What the profile costs is a second run of the floor "
              "set, and what it buys is a member set cargo computes rather "
              "than one this file guesses at, after two passes in which the "
              "guess was wrong through a different key each time. The eighth "
              "pass found a THIRD key to that same defect and it is now "
              "closed rather than declared: a manifest's `[lib] path`, "
              "`[[bin]] path` or `[[test]] path` puts the crate root outside "
              "the member, measured at exit 0 with a group allow in it, so "
              "the walk is seeded from `cargo metadata`'s own "
              "`targets[].src_path` and the rglob is kept beside it for the "
              "modules no target names. **The NINTH pass found the fourth key "
              "and stopped calling the result a set the guard knows.** "
              "`include!` pastes a file's tokens in and is named by none of "
              "the other three, measured at cargo clippy 101 to 0 with the "
              "guard at exit 0, and it is followed and refused now like "
              "`#[path]` is. What that leaves is the honest statement of the "
              "class rather than another closed route: the source list is a "
              "RECONSTRUCTION from four keys, every pass since the fifth has "
              "found a new one, and `member_sources`'s docstring, this guard's "
              "OK line and `docs/lld/guards.md` all say so rather than "
              "claiming \"every `.rs` file a workspace member compiles\", "
              "which is what the first two claimed through four passes in "
              "which it was false. rustc's own dep-info at "
              "`target/<profile>/deps/*.d` IS the set, and it was considered "
              "as the authority and rejected with four measurements: it exists "
              "only after a build, a stale one narrows in silence, freshness "
              "by mtime would refuse after every keystroke, and making it "
              "fresh means this guard runs `cargo check --workspace "
              "--all-targets` at 10.8s in a clone with no `target/` and again "
              "inside every one of these probes, whose sandbox is a fresh copy "
              "of `git ls-files`. The fourth "
              "limit is what a rustflags scan cannot reach: cargo also reads "
              "`$CARGO_HOME/config.toml` and the `RUSTFLAGS` environment "
              "variable, which remain developer inputs. F-281 uses `--config` "
              "on the wasm command lines for path remaps and no lint level, "
              "without changing this guard's refusal set. That list was stated as if it were "
              "exhaustive and was not: `--cap-lints` is in the repository's "
              "own `.cargo/config.toml` space, names no lint so nothing in "
              "the flag scan saw it, and is MEASURED to take cargo clippy "
              "from 101 to 0 at `allow` and at `warn`. It has its own branch "
              "and two probes now, which is the whole space of weakening "
              "levels rather than a sample of it, so `CAP_LINTS_KEEPING` "
              "needs no place in the ratchet where `ALLOWING_FLAGS` does. "
              "`ALLOWING_FLAGS` joined the ratchet in the same pass, for the "
              "reason `REFUSED_GROUPS` is in it: narrowing it to `{\"-A\": 1}` "
              "was measured to leave both its probes, the census and the "
              "guard at exit 0 with `--allow`, `-W` and `--warn` unguarded. "
              "The fifth limit is ONE refusal here with no probe, declared "
              "rather than left to be found: a workspace member whose "
              "Cargo.toml cannot be read. The eighth pass replaced a bare "
              "FileNotFoundError traceback with a refusal under the FAIL "
              "header, which is the presentation `scripts/ci_floor_check.py` "
              "stopped giving in the fifth pass, and the branch cannot be "
              "driven from a sandbox: cargo cannot report a member whose "
              "manifest it could not read either, so the state is reachable "
              "only through the glob fallback and only by a filesystem "
              "permission that `Sandbox.reset` cannot restore. A probe that "
              "left a sandbox unrecoverable would cost more than the branch "
              "is worth.",
    ),

    # -- this story's own machinery, watched by the same runner ------------
    Guard(
        id="census",
        file="scripts/guards/census.py",
        gate="guards guards-deep",
        spec="`.claude/plans/F-X009-design.md` section 7, completeness proved "
             "mechanically",
        refuses="A refusal site no catalogue entry claims, an entry no site "
                "backs, an entry whose declared kind is not one of the two, a "
                "floor entry needing a GPU, a browser or the corpus, a "
                "declared constant changed or retired without its recorded "
                "value, an executable hook with no entry, an oracle fault "
                "catalogue nothing replays, a catch-all entry whose refusal "
                "count has moved, and an uncovered count that has grown.",
        claims=("*",),
        probes=(
            Probe("census.constants-count-shrunk",
                  _retire_a_declared_constant,
                  script("python3", "scripts/guard_census.py"),
                  "Narrowing the declared-constant ratchet",
                  note="The ratchet on the ratchet, and it was watched by "
                       "nothing until the fifth pass. Deleting a `Constant` "
                       "together with its recorded row is a two-line edit "
                       "that reads as a cleanup and leaves every other check "
                       "here green, because the loop over CONSTANTS no longer "
                       "visits it and the loop over the recorded rows no "
                       "longer sees it. So the one mechanism that notices a "
                       "guard being WIDENED could be disarmed in one green "
                       "commit and the widening land in the next, also "
                       "green."),
            Probe("census.impossible-wall-clock-pair",
                  _an_impossible_wall_clock_pair,
                  script("python3", "scripts/guard_census.py"),
                  "cannot be the faster of the two",
                  note="The one recorded key in ci/guard-probe-budget.json "
                       "that nothing read. `selected()` returns EVERY probe "
                       "for the deep profile and the floor's are a subset, so "
                       "deep runs a strict superset of the floor's work and "
                       "cannot be faster. FOUND in the S03 review's eighth "
                       "pass as `deep: 17.2` beside `floor: 18.1`: the "
                       "seventh pass re-recorded floor while moving seventeen "
                       "probes into deep and left deep at its pre-move value, "
                       "so the `5x + 30` ceiling for the profile that now "
                       "carries every `lint-policy` probe was set from a run "
                       "that did not contain them. The gate was never red, "
                       "because a ceiling that is too generous never is. "
                       "Measured over four runs on the recording machine at "
                       "floor 19.6s to 20.6s and deep 27.4s to 28.9s. The "
                       "superset relation is derived from the "
                       "catalogue rather than asserted, so the check says "
                       "nothing if the profile rule is ever rewritten."),
            Probe("census.unclaimed-executable-hook",
                  _an_unclaimed_executable_hook,
                  script("python3", "scripts/guard_census.py"),
                  "is executable in a clone that opts in",
                  note="A hook is a refusal a clone that opts in actually "
                       "runs, so one nobody declared is one nobody probed. "
                       "The branch was added by the fourth pass and deleting "
                       "it left the census, the floor probe profile and the "
                       "unit suite all green. The planted hook carries no "
                       "refusal shape, so what this builds is an undeclared "
                       "HOOK and not an undeclared refusal site."),
            Probe("census.oracle-runner-gone", _the_oracle_runner_is_gone,
                  script("python3", "scripts/guard_census.py"),
                  "so the `oracle` gate has no runner",
                  note="This branch was added precisely because the previous "
                       "version failed OPEN: `if runner.is_file() and ...` "
                       "meant deleting the runner skipped the check "
                       "entirely, so removing it was quieter than breaking "
                       "it, while the same loss of faults.mjs three lines "
                       "above was refused. Nothing watched the close."),
            Probe("census.unrecognised-kind", _an_unrecognised_guard_kind,
                  script("python3", "scripts/guard_census.py"),
                  "which is not one of",
                  note="`kind` decides which bucket an entry's refusals land "
                       "in, and a typo is not `\"guard\"`, so the entry "
                       "leaves the uncovered ratchet and is reported as "
                       "declared out of scope. That is the quietest way to "
                       "move refusals out of the count, the validation was "
                       "added by the fourth pass, and deleting the validation "
                       "changed no number anywhere."),
            Probe("census.no-entry-site-count", _drop_the_entry_site_counts,
                  script("python3", "scripts/guard_census.py"),
                  "records no per-entry site count"),
            Probe("census.refusal-in-a-claimed-file",
                  _a_refusal_in_an_already_claimed_file,
                  script("python3", "scripts/guard_census.py"),
                  "refusal site(s) to",
                  note="The mechanism gap the fifth pass named, and the "
                       "reason the four probes above it exist at all. Check a "
                       "makes a guard added next month arrive with its test, "
                       "and that rule did not reach a guard added to a file "
                       "the catalogue ALREADY claims: most entries use "
                       "`claims=(\"*\",)`, so a new `problems.append` lands "
                       "in the probed bucket and no number moves. Measured on "
                       "this harness's own census module, where four new "
                       "refusal branches could each be deleted with the "
                       "census, the floor probes and the unit suite all "
                       "green. The recorded per-entry count is what moves "
                       "now, so the addition is at least visible in the "
                       "diff."),
            Probe("census.unclaimed-site",
                  lambda box: _stage(
                      box, "scripts/probe_new_guard.py",
                      "def check(problems):\n"
                      "    problems.append('a refusal nobody declared')\n"),
                  script("python3", "scripts/guard_census.py"),
                  "no catalogue entry claims",
                  note="This is the mechanism that makes a guard added next "
                       "month arrive with its test. The author sees red in "
                       "CI on the push that adds the refusal."),
            Probe("census.changed-constant", _widen_a_declared_constant,
                  script("python3", "scripts/guard_census.py"),
                  "changed without its recorded value",
                  note="The class of weakening no probe can reach. After the "
                       "allow-list is widened the guard is CORRECT about its "
                       "new, weaker rule, so only a recorded value notices."),
            Probe("census.no-std-set-shrunk", _shrink_expected_no_std_set,
                  script("python3", "scripts/guard_census.py"),
                  "changed without its recorded value",
                  note="The explicit expected no_std set is a reviewed "
                       "posture value. Narrowing that value must move its "
                       "recorded digest even though the direct guard agrees "
                       "with the new set."),
            Probe("census.uncovered-grew",
                  lambda box: _budget_edit(box, "uncovered",
                                           {"sites": -1,
                                            "sweep_complete": True}),
                  script("python3", "scripts/guard_census.py"),
                  "The ratchet may only decrease",
                  note="The uncovered ratchet, exercised by lowering the "
                       "recorded ceiling rather than by adding an uncovered "
                       "refusal, which would need a second catalogue."),
            Probe("census.no-ceiling",
                  lambda box: _budget_drop(box, "uncovered"),
                  script("python3", "scripts/guard_census.py"),
                  "records no uncovered ceiling"),
            Probe("census.orphan-recorded-constant",
                  lambda box: _budget_add_constant(box),
                  script("python3", "scripts/guard_census.py"),
                  "is not declared in the catalogue's CONSTANTS",
                  note="A recorded value nothing reads is not a ratchet, it "
                       "is a number that looks like one."),
            Probe("census.gate-without-an-entry",
                  lambda box: box.substitute(
                      "bin/ocelli.sh",
                      '  "ci|no|',
                      '  "probe-gate|no|a gate nobody declared"\n  "ci|no|'),
                  script("python3", "scripts/guard_census.py"),
                  "has no catalogue entry and no `delegated` reason"),
            Probe("census.gate-name-with-a-digit",
                  _a_gate_named_outside_the_python_class,
                  script("python3", "scripts/guard_census.py"),
                  "has no catalogue entry and no `delegated` reason",
                  note="The same route as `ci-floor.gate-name-with-a-digit` "
                       "seen from the census, and both are needed because the "
                       "two checks run in different gates and a gate the "
                       "reader dropped was invisible to both. This module "
                       "carried its own copy of the row regex and its "
                       "docstring said `bin/ocelli.sh` carried a third, which "
                       "was the imprecision that hid the defect: the runner "
                       "carries no regex at all. It calls "
                       "`ci_floor_check.declared_gates` now."),
            Probe("census.floor-needing-a-gpu", None,
                  python_snippet(
                      "census.profile_agrees",
                      "import sys; sys.path.insert(0, 'scripts');\n"
                      "from guards import census;\n"
                      "bad = census.profile_problems(\n"
                      "    [('probe', 'gpu', 'floor')]);\n"
                      "print('\\n'.join(bad));\n"
                      "sys.exit(1 if bad else 0)\n"),
                  "no GPU, no browser and no corpus",
                  level=1,
                  note="The fragment is the GPU branch's own sentence. `may "
                       "not be in the floor` is in both floor branches, so it "
                       "went on matching with the GPU rule deleted.",
                  control=python_snippet(
                      "census.profile_agrees, healthy",
                      "import sys; sys.path.insert(0, 'scripts');\n"
                      "from guards import census;\n"
                      "bad = census.profile_problems(\n"
                      "    [('probe', 'gpu', 'deep'),\n"
                      "     ('probe', 'none', 'floor')]);\n"
                      "print('\\n'.join(bad));\n"
                      "sys.exit(1 if bad else 0)\n")),
        ),
    ),
    Guard(
        id="census-runbook",
        file="scripts/guard_census.py",
        gate="guards",
        spec="`.claude/plans/F-X009-design.md` decision 3, the probe table is "
             "generated between markers",
        refuses="A runbook whose generated-table markers are gone, so the "
                "table and the catalogue could drift with nothing saying so.",
        claims=("*",),
        probes=(
            Probe("census-runbook.markers-gone",
                  lambda box: box.substitute(
                      "docs/runbooks/guard-verification.md",
                      "<!-- BEGIN GENERATED PROBE TABLE, "
                      "scripts/guard_census.py -->", ""),
                  script("python3", "scripts/guard_census.py",
                         "--check-runbook"),
                  "carries no generated-table markers"),
        ),
    ),
    Guard(
        id="probe-runner",
        file="scripts/guard_probe.py",
        gate="guards guards-deep",
        spec="`.claude/plans/F-X009-design.md` section 4, the recursion",
        refuses="A probe whose guard exited 0, a guard that failed its "
                "unmutated control, an unknown `--only` id, a run in which "
                "zero probes executed, and a harness that left residue in the "
                "developer's repository.",
        claims=("*",),
        probes=(
            Probe("probe-runner.self-test", None,
                  script("python3", "scripts/guard_probe.py", "--self-test"),
                  "OK",
                  polarity="accept",
                  note="The harness's own refusals only ever run on a "
                       "mismatch, which no gate run produces. Same reason "
                       "tools/oracle/check_sidecars.py carries one."),
            Probe("probe-runner.a-guard-that-refuses-nothing",
                  _a_guard_that_refuses_nothing,
                  HARNESS_OVER_ONE_PROBE,
                  "did not fire, so it is a guard nobody has watched fail",
                  polarity="accept",
                  control_status=1,
                  control_expect="refusal probe(s) drove",
                  note="THE inverted-success rule, and it was watched by "
                       "nothing while it was the sentence that gives every "
                       "other result in this harness its meaning. The input "
                       "is this file's own docstring, not the runner's "
                       "source: \"A probe whose guard exits 0 is a FAILURE OF "
                       "THE HARNESS, not a pass.\" So the state is a guard "
                       "that exits 0 on every input, built by returning from "
                       "`main` before the first check rather than by breaking "
                       "the file, because a check rewritten until it detects "
                       "nothing exits 0 and does not crash. MEASURED in the "
                       "S03 review's seventh pass: with `problems.append` at "
                       "the refuse branch deleted and `\"pass\"` returned "
                       "instead, the census exited 0 at 566 refusals, "
                       "`--self-test` exited 0 with 10 properties, "
                       "`--profile floor` exited 0 with 106 probes red, the "
                       "unit suite passed 49, and `entry_sites` for this "
                       "entry stayed at 19. The whole `guards` gate was ALL "
                       "GREEN. Declared `accept` over an INVERTED status, and "
                       "that is not a flourish: the obvious `refuse` form was "
                       "measured green under the same defect, because a probe "
                       "cannot report a refusal through the refusal it is "
                       "watching. The inversion routes this probe's own "
                       "failure through the other polarity's branch. The "
                       "control is the DIFFERENT status a healthy repository "
                       "gives, 1 rather than 0, for the same reason "
                       "split_hld's is."),
        ),
        limit="This entry's other refusals are watched by "
              "`probe-runner.self-test`, and one class of mutation to this "
              "catalogue reaches the harness as `error` rather than as "
              "`HARNESS`. A probe builder that resolves its own target "
              "through the guard it aims at, which "
              "`_expand_a_gate_step_into_its_visible_commands` does through "
              "`ci_floor_check.unseen_commands`, raises when that function is "
              "broken, and `run_probe` reports a builder failure as `error`. "
              "Both are red and both fail the gate, so nothing is lost, and a "
              "reader who expects `HARNESS` and sees `error` is reading the "
              "builder's refusal rather than the harness's. The builder above "
              "avoids the same trap by editing `main`'s first statement "
              "rather than the top of the guard's file, so a builder that "
              "imports the guard still runs.",
    ),
    Guard(
        id="sandbox",
        file="scripts/guards/sandbox.py",
        gate="guards",
        spec="`.claude/plans/F-X009-design.md` section 3, nothing is written "
             "inside the real repository",
        refuses="A git call outside the sandbox, a git call in a directory "
                "this harness did not create, and the `rm --cached` and "
                "`checkout --` pair the runbook records as a false-green "
                "trap.",
        claims=("*",),
        covered_by=("scripts/guard_probe.py --self-test",
                    "scripts/tests/test_guard_catalogue.py"),
    ),
    Guard(
        id="discover",
        file="scripts/guards/discover.py",
        gate="guards",
        spec="`.claude/plans/F-X009-design.md` section 7, completeness proved "
             "mechanically",
        refuses="Nothing on its own. It is the scanner the census refuses "
                "from.",
        claims=("*",),
        silent="This module prints nothing and raises nothing, so it has no "
               "refusal site to claim. It carried five until the S03 review's "
               "second pass: the shape table in its own docstring, counted as "
               "code, which inflated the census headline with prose and made "
               "deleting a documentation row turn the gate red.",
        covered_by=("scripts/tests/test_guard_catalogue.py",),
    ),
    Guard(
        id="catalogue",
        file="scripts/guards/catalogue.py",
        gate="guards",
        spec="`.claude/plans/F-X009-design.md` section 2",
        refuses="A probe builder that mutated nothing, a fixture drawn "
                "from a citation that has gone away, an unsupported fixture "
                "exclusion layout, or missing successful traversal evidence.",
        claims=("*",),
        covered_by=("scripts/tests/test_guard_catalogue.py",),
        limit="Fixture exclusion and traversal setup errors are exercised "
              "directly by WorkspaceExcludeProbeBuilder and "
              "LintModuleProbeWitness in the named unit suite. They are "
              "harness preconditions, not additional repository policy. "
              "The positive traversal probes also require the real guard's "
              "baseline plus exactly one followed path, and their negative "
              "companions require the planted file's group allow to refuse. "
              "DocProbeHarnessPreconditions covers harness preconditions only: _write_docs_fixture refusing an unknown fault and _run_docs_gate rejecting a zero-output no-op transport that reports success without rendered docs.",
    ),
    Guard(
        id="event-catalogue",
        file="scripts/event_catalogue_check.py",
        gate="oracle",
        spec="F-103, the committed catalogue matches the pinned 5.8.2 contract",
        refuses="A committed catalogue whose row count, pinned version or "
                "recorded file digests disagree with the 5.8.2 contract.",
        claims=("FAIL:",),
        probes=(
            Probe("event-catalogue.short-map", _drop_one_catalogue_row,
                  script("python3", "scripts/event_catalogue_check.py"),
                  "catalogue has 102 rows"),
        ),
        limit="The floor probe checks the committed row count only. Comparing "
              "names and digests to the installed enums needs the oracle tree "
              "and runs in the oracle gate, not in this probe.",
    ),

    # -- the oracle, adopted rather than copied ----------------------------
    Guard(
        id="oracle.faults",
        file="tools/oracle/run.mjs",
        gate="oracle",
        spec="HLD section 11, and `docs/lld/oracle.md`",
        refuses="A run that reached no row, a decode that produced nothing, a "
                "frame that never presented, a read-back still showing the "
                "sentinel, a volume that did not load, and the environment "
                "refusals that keep the rasteriser honest.",
        claims=("*",),
        covered_by=("tools/oracle/src/faults.mjs (23 injected faults, replayed "
                    "by tools/oracle/tests/faults.mjs on every `oracle` gate)",
                    "tools/oracle/tests/args_test.mjs",
                    "tools/oracle/tests/paths_test.mjs",
                    "tools/oracle/tests/pins_test.mjs"),
        limit="Adopted and not re-declared, and not re-run either, because "
              "the run needs a browser and the `oracle` gate already does it. "
              "A second declaration of the same faults is the same defect as "
              "a second copy of the LUT chain, except that it only runs where "
              "nobody looks. What the census verifies instead is that the "
              "catalogue still carries faults, that each still names the "
              "message fragment proving its own boundary, that "
              "tools/oracle/run.mjs still reaches the runner, and that the "
              "count has not shrunk below the recorded 23.",
    ),
    Guard(
        id="oracle.page",
        file="tools/oracle/page/app.mjs",
        gate="oracle",
        spec="`docs/lld/oracle.md`, every refusal in page/app.mjs is reached "
             "by a fault",
        refuses="A render that did not present, a read-back that is not "
                "comparable, and a frame the page cannot attribute.",
        claims=("*",),
        covered_by=("tools/oracle/src/faults.mjs",),
    ),
    Guard(
        id="oracle.page-volume",
        file="tools/oracle/page/volume.mjs",
        gate="oracle",
        spec="`docs/lld/oracle.md`, the volume boundaries",
        refuses="A volume that did not load, a geometry that is not a "
                "permutation of the declared one, and a reformat that never "
                "presented.",
        claims=("*",),
        covered_by=("tools/oracle/src/faults.mjs",),
    ),
    Guard(
        id="oracle.volume",
        file="tools/oracle/src/volume.mjs",
        gate="oracle",
        spec="`docs/lld/oracle.md`, the volume half of the reference",
        refuses="A volume subject whose members disagree, a spacing or "
                "orientation that does not resolve, and a declared truth the "
                "reference does not reproduce.",
        claims=("*",),
        covered_by=("tools/oracle/tests/volume_test.mjs "
                    "(run inside `bin/ocelli.sh oracle`'s unit pass)",),
    ),
    Guard(
        id="oracle.manifest",
        file="tools/oracle/src/manifest.mjs",
        gate="oracle",
        spec="`corpus/manifest.tsv` is the corpus contract",
        refuses="A manifest the reference half cannot read, and a row it "
                "cannot resolve to a case.",
        claims=("*",),
        covered_by=("tools/oracle/tests/manifest_test.mjs",),
    ),
    Guard(
        id="oracle.geometry",
        file="tools/oracle/src/geometry.mjs",
        gate="oracle",
        spec="HLD section 19, image plane geometry",
        refuses="A geometry the reference cannot express, and one that does "
                "not round-trip.",
        claims=("*",),
        covered_by=("tools/oracle/tests/geometry_test.mjs",),
    ),
    Guard(
        id="oracle.voi",
        file="tools/oracle/src/voi.mjs",
        gate="oracle",
        spec="HLD section 18, the LUT chain's VOI stage",
        refuses="A VOI declaration the reference cannot apply, and a window "
                "the row does not carry. The explicit colour observation requires "
                "a finite LINEAR pair and a boolean inversion, with malformed "
                "pairs exercised in params_test.mjs.",
        claims=("*",),
        covered_by=("tools/oracle/tests/params_test.mjs",),
    ),
    Guard(
        id="oracle.params",
        file="tools/oracle/src/params.mjs",
        gate="oracle",
        spec="`tools/oracle/render-params.json` is the declared parameter set",
        refuses="A render parameter the page does not implement, and a "
                "parameter set that does not resolve for a row. AC20 unknown, "
                "duplicate and malformed observation rows are exercised by "
                "params_test.mjs without changing the default declaration.",
        claims=("*",),
        covered_by=("tools/oracle/tests/params_test.mjs",),
    ),
    Guard(
        id="oracle.unsupported",
        file="tools/oracle/src/unsupported.mjs",
        gate="oracle",
        spec="`tools/oracle/unsupported.json`, strict in both directions",
        refuses="A row declared unsupported that renders, and a row that "
                "fails without a declaration.",
        claims=("*",),
        covered_by=("tools/oracle/tests/unsupported_test.mjs",),
    ),
    Guard(
        id="oracle.output",
        file="tools/oracle/src/output.mjs",
        gate="oracle",
        spec="runbook probe 22, the harness will not empty a directory it did "
             "not write",
        refuses="An output directory that is not the harness's own.",
        claims=("*",),
        covered_by=("tools/oracle/tests/output_test.mjs",),
    ),
    Guard(
        id="oracle.pins",
        file="tools/oracle/src/pins.mjs",
        gate="oracle",
        spec="HLD section 11, the reference is pinned at 5.8.2",
        refuses="A reference stack installed at a version nobody pinned.",
        claims=("*",),
        covered_by=("tools/oracle/tests/pins_test.mjs",),
    ),
    Guard(
        id="oracle.sidecar",
        file="tools/oracle/src/sidecar.mjs",
        gate="oracle",
        spec="`docs/lld/oracle.md`, the sidecar contract",
        refuses="A sidecar the comparator cannot read.",
        claims=("*",),
        covered_by=("tools/oracle/tests/sidecar_test.mjs",),
    ),
    Guard(
        id="oracle.sidecar-redaction",
        file="tools/oracle/check_sidecars.py",
        gate="oracle",
        spec="runbook probe 21, the redaction only ever runs on a mismatch",
        refuses="A cross-read mismatch reported without redacting a real "
                "row's values, and a sidecar pydicom and the reference "
                "disagree about.",
        claims=("*",),
        covered_by=("tools/oracle/check_sidecars.py --self-test, run by "
                    "tools/oracle/run.mjs under both interpreters",),
        limit="The self-test drives both new F-013 truth-projection refusals: "
              "a malformed source binding raises, and unequal source scopes "
              "remain unequal before the main checker reports them.",
    ),
    Guard(
        id="oracle.faults-declaration",
        file="tools/oracle/src/faults.mjs",
        gate="oracle",
        spec="`docs/lld/oracle.md`, a filter that selects nothing is refused",
        refuses="A fault name nothing declares, and a filter that selected "
                "nothing reading as success.",
        claims=("*",),
        covered_by=("tools/oracle/tests/faults.mjs",),
    ),

    # -- the benchmark harness ----------------------------------------------
    Guard(
        id="bench.registry",
        file="tools/bench/src/registry.mjs",
        gate="bench",
        spec="HLD section 26, and story E1.6",
        refuses="A duplicate subject id, a subject_story that is neither null "
                "nor a string, and a named story absent from the allocation "
                "or from the backlog status table.",
        claims=("*",),
        covered_by=("tools/bench/tests/registry_test.mjs "
                    "(run by the `bench` gate)",),
    ),
    Guard(
        id="bench.record",
        file="tools/bench/src/record.mjs",
        gate="bench",
        spec="HLD section 26, a duration is recorded and not asserted",
        refuses="A record written against a host class it was not measured "
                "on, and a malformed baseline.",
        claims=("*",),
        covered_by=("tools/bench/tests/record_test.mjs",
                    "tools/bench/tests/hostclass_test.mjs"),
    ),
    Guard(
        id="bench.state",
        file="tools/bench/src/state.mjs",
        gate="bench",
        spec="HLD section 26",
        refuses="A run state the harness cannot resume from.",
        claims=("*",),
        covered_by=("tools/bench/tests/state_test.mjs",),
    ),
    Guard(
        id="bench.session",
        file="tools/bench/src/browser_session.mjs",
        gate="bench",
        spec="HLD section 26 and F-X003 AC6",
        refuses="A stale release artifact, invalid CPU interval or process "
                "inventory, unrelated host attestation, missing publication "
                "or a workload that did not change frames.",
        claims=("*",),
        covered_by=("tools/bench/tests/run_test.mjs",),
        limit="Counter, host and argument controls run in the floor. Actual "
              "served-byte tampering, missing kind 6, constant cine, pointer "
              "and scroll publication controls run with OCELLI_BENCH_BROWSER=1. "
              "Startup and pointer/scroll failure propagation are defensive "
              "paths, not an independently fault-injected proof for each "
              "message. No missing physical-host acceptance is inferred. "
              "The cine frame-count and workload-interval refusals are driven "
              "by `tools/bench/tests/run_test.mjs`, which this entry already "
              "names.",
    ),
    Guard(
        id="bench.session.page",
        file="tools/bench/page/session.mjs",
        gate="bench",
        spec="HLD sections 5.1, 5.3 and 26",
        refuses="Publication without kind 6 or a changed resident key.",
        claims=("*",),
        covered_by=("tools/bench/tests/run_test.mjs",),
        limit="The opted-in Chromium suite covers absent kind 6 and actual "
              "pointer/scroll publication. Defensive worker-error propagation "
              "and the second key check are not separately fault injected.",
    ),
    Guard(
        id="bench.session.worker",
        file="tools/bench/page/session-worker.mjs",
        gate="bench",
        spec="HLD sections 5.1, 5.3 and 26",
        refuses="A refused command batch, unchanged scroll selection, or "
                "constant cine canvas presented as a measurement.",
        claims=("*",),
        covered_by=("tools/bench/tests/run_test.mjs",),
        limit="The opted-in Chromium suite challenges a constant actual "
              "canvas and observes first, batch and selected-stack success. "
              "Malformed harness operation dispatch and each refused wasm "
              "command are not individually injected in that suite. Session "
              "command refusal is separately covered by the explicit wasm "
              "boundary suite, not by the benchmark's floor test.",
    ),
    Guard(
        id="oracle.sigmoid-diagnostic",
        file="tools/oracle/diagnose-sigmoid.mjs",
        gate="-",
        spec="DICOM PS3.3 C.11.2.1.3.1",
        refuses="An unavailable paired diagnostic environment.",
        claims=("*",),
        kind="not-a-guard",
        reason="A standalone synthetic diagnosis, invoked by no gate or CI "
               "step. Its pin and render refusals prevent an invalid local "
               "experiment, not repository acceptance. The permanent native "
               "pixel fixtures remain the normative regression. A successful "
               "diagnosis does not qualify the red corpus or coverage gate.",
        owner="F-X003",
    ),
    Guard(
        id="bench.runner",
        file="tools/bench/run.mjs",
        gate="bench",
        spec="HLD section 26, and `docs/lld/benchmarks.md`",
        refuses="An argument the harness does not accept, and a runner for a "
                "subject whose story is not in progress or done.",
        claims=("*",),
        covered_by=("tools/bench/tests/run_test.mjs (run by the `bench` gate)",),
        limit="Five new comparison argument refusals are exercised by the "
              "comparison conflict and controlled-colour selector tests, "
              "including publication and missing or unknown case values.",
    ),
    Guard(
        id="codec.wasm-runner",
        file="scripts/run_codec_wasm.mjs",
        gate="native",
        spec="HLD section 21 cross-target decoder contract and D-20",
        refuses="Anything other than exactly two wasm modules, and a module "
                "that does not export the production main entry point.",
        claims=("*",),
        covered_by=("scripts/tests/test_run_codec_wasm.mjs (run by the "
                    "`native` gate before production module execution)",),
    ),
    Guard(
        id="bench.jpeg2000",
        file="tools/bench/src/runners/decode_transfer_syntax_jpeg2000.mjs",
        gate="bench",
        spec="HLD section 26 and D-20",
        refuses="A JPEG 2000 benchmark result without positive finite "
                "duration, exact kept and warm-up iteration counts, a "
                "four-decode normalized timing sample, "
                "positive ordered range enclosing the median, and output "
                "checksum evidence.",
        claims=("*",),
        covered_by=("tools/bench/tests/decode_jpeg2000_test.mjs (run by the "
                    "`bench` gate)",),
    ),
    Guard(
        id="bench.htj2k",
        file="tools/bench/src/runners/decode_transfer_syntax_htj2k.mjs",
        gate="bench",
        spec="HLD section 26, Appendix A gate A1 and D-22",
        refuses="An HTJ2K benchmark result without positive finite "
                "duration, exact kept and warm-up iteration counts, a "
                "four-decode normalized timing sample, "
                "positive ordered range enclosing the median, and output "
                "checksum evidence.",
        claims=("*",),
        covered_by=("tools/bench/tests/decode_htj2k_test.mjs (run by the "
                    "`bench` gate)",),
    ),
    Guard(
        id="bench.jpegls",
        file="tools/bench/src/runners/decode_transfer_syntax_jpegls.mjs",
        gate="bench",
        spec="HLD section 26 and D-20",
        refuses="A JPEG-LS benchmark result without positive finite "
                "duration, exact kept and warm-up iteration counts, a "
                "four-decode normalized timing sample, "
                "positive ordered range enclosing the median, and output "
                "checksum evidence.",
        claims=("*",),
        covered_by=("tools/bench/tests/decode_jpegls_test.mjs (run by the "
                    "`bench` gate)",),
    ),
    Guard(
        id="bench.tier-startup",
        file="tools/bench/src/runners/tier_startup_microbenchmark.mjs",
        gate="bench",
        spec="HLD section 26 and Appendix A gate A7.2",
        refuses="A completed F-004 fill-rate instrument run that publishes "
                "no positive safe-integer pixel rate.",
        claims=("*",),
        covered_by=("tools/bench/tests/tier_startup_test.mjs (run by the "
                    "`bench` gate)",),
    ),
    Guard(
        id="bench.decode-frame",
        file="tools/bench/src/runners/decode_frame.mjs",
        gate="bench",
        spec="HLD section 26, and `docs/lld/benchmarks.md`",
        refuses="A decode.frame record without a positive finite duration, "
                "a positive iteration count, a finite two-value observed "
                "range, or a positive safe-integer checksum, and a "
                "--no-build run without the exact release executable.",
        claims=(
            "positive finite duration",
            "iteration count",
            "finite observed range",
            "output checksum",
            "target/release/examples/decode_frame",
        ),
        probes=(
            Probe(
                "bench.decode-frame.duration",
                _decode_frame_accepts_duration,
                script(
                    "node", "--input-type=module", "-e",
                    "import { parseDecodeFrame as parse } from "
                    "'./tools/bench/src/runners/decode_frame.mjs';\n"
                    "try { parse('{\"value\":0,\"iterations\":31,"
                    "\"range_ms\":[0.2,0.3],\"checksum\":42}'); } "
                    "catch (error) { if (String(error).includes("
                    "'positive finite duration')) process.exit(0); "
                    "throw error; }\n"
                    "console.error('duration guard accepted a non-positive "
                    "measurement'); process.exit(1);",
                ),
                "duration guard accepted a non-positive measurement",
                level=1,
            ),
            Probe(
                "bench.decode-frame.iterations",
                _decode_frame_accepts_iterations,
                script(
                    "node", "--input-type=module", "-e",
                    "import { parseDecodeFrame as parse } from "
                    "'./tools/bench/src/runners/decode_frame.mjs';\n"
                    "try { parse('{\"value\":0.25,\"iterations\":0,"
                    "\"range_ms\":[0.2,0.3],\"checksum\":42}'); } "
                    "catch (error) { if (String(error).includes("
                    "'iteration count')) process.exit(0); throw error; }\n"
                    "console.error('iteration guard accepted an empty "
                    "measurement'); process.exit(1);",
                ),
                "iteration guard accepted an empty measurement",
                level=1,
            ),
            Probe(
                "bench.decode-frame.range",
                _decode_frame_accepts_range,
                script(
                    "node", "--input-type=module", "-e",
                    "import { parseDecodeFrame as parse } from "
                    "'./tools/bench/src/runners/decode_frame.mjs';\n"
                    "try { parse('{\"value\":0.25,\"iterations\":31,"
                    "\"range_ms\":[0.2],\"checksum\":42}'); } catch "
                    "(error) { if (String(error).includes('finite observed "
                    "range')) process.exit(0); throw error; }\n"
                    "console.error('range guard accepted incomplete "
                    "evidence'); process.exit(1);",
                ),
                "range guard accepted incomplete evidence",
                level=1,
            ),
            Probe(
                "bench.decode-frame.checksum",
                _decode_frame_accepts_checksum,
                script(
                    "node", "--input-type=module", "-e",
                    "import { parseDecodeFrame as parse } from "
                    "'./tools/bench/src/runners/decode_frame.mjs';\n"
                    "try { parse('{\"value\":0.25,\"iterations\":31,"
                    "\"range_ms\":[0.2,0.3],\"checksum\":0}'); } catch "
                    "(error) { if (String(error).includes('output checksum')) "
                    "process.exit(0); throw error; }\n"
                    "console.error('checksum guard accepted absent output "
                    "evidence'); process.exit(1);",
                ),
                "checksum guard accepted absent output evidence",
                level=1,
            ),
            Probe(
                "bench.decode-frame.release-binary",
                _decode_frame_accepts_absent_binary,
                script(
                    "node", "--input-type=module", "-e",
                    "import { requireReleaseBinary as requireBinary } from "
                    "'./tools/bench/src/runners/decode_frame.mjs';\n"
                    "try { await requireBinary(new URL("
                    "'./target/guard-probe-absent', import.meta.url)); } "
                    "catch (error) { if (String(error).includes("
                    "'refuses a substitute')) process.exit(0); throw error; "
                    "}\nconsole.error('release guard accepted an absent executable'); "
                    "process.exit(1);",
                ),
                "release guard accepted an absent executable",
                level=1,
            ),
        ),
    ),
    Guard(
        id="bench.viewer-work",
        file="tools/bench/src/viewer_work.mjs",
        gate="bench",
        spec="F-216 design, the folder viewer subjects",
        refuses="A viewer measurement that has no samples, a Part 10 element "
                "whose length does not match its VR, a page that does not "
                "expose the timed hooks, a scroll that delivered too few keys "
                "or moved the counter backwards or blanked or faulted the "
                "stage, a window step that never drew, a canvas that does not "
                "match the server grey, a restart that leaves the gone "
                "sentence or does not re-post, a held preview that still "
                "carries a body, a held report that does not name its build, "
                "and a retained heap with no memory counter, no forced "
                "collection, or two readings that do not agree.",
        claims=(
            "median needs at least one value",
            "a short element has a bad length",
            "a long element has a bad length",
            "the page did not expose requestGrey and drawGrey",
            "the viewer did not report its build",
            "the page did not expose performance.memory",
            "the page did not expose gc or performance.memory",
            "retained heap readings did not agree",
            r"scroll delivered \$ keys, which is fewer than 120",
            "the counter went backwards during a forward scroll",
            "the stage showed a fault during the scroll",
            "the stage was blank during the scroll",
            "a window step did not reach drawGrey",
            "the canvas check failed:",
            r"canvas check sampled \$ points",
            r"canvas pixel \$ ,\$ was not the server grey",
            "a restart left the gone sentence on the page",
            "the restart did not re-post the file",
            r"/preview carried a body \$ times while the file was held",
        ),
        covered_by=("tools/bench/tests/viewer_work_test.mjs",),
    ),
    Guard(
        id="viewer-browser.aspect",
        file="examples/folder-viewer/tests/browser/aspect.mjs",
        gate="viewer-browser",
        spec="F-208 design AC14, PS3.3 10.7.1.3 Pixel Spacing is row spacing "
             "then column spacing",
        refuses="A folder viewer canvas whose displayed width over height on "
                "the synthetic study, 128 columns by 96 rows at Pixel Spacing "
                "0.7 by 0.5, is not 64 to 67.2 within 0.001, and a run that "
                "measured no canvas.",
        claims=(),
        silent="The file is under examples/, which scripts/guards/discover.py "
               "does not scan, so the census finds no refusal site to claim. "
               "The refusal is `aspectProblems`, which the script prints and "
               "exits 1 on, and the probe below drives it.",
        probes=(
            Probe(
                "viewer-browser.aspect-swapped",
                _aspect_check_accepts_any_ratio,
                script(
                    "node", "--input-type=module", "-e",
                    "import { aspectProblems } from "
                    "'./examples/folder-viewer/tests/browser/aspect.mjs';\n"
                    "const problems = aspectProblems([{ name: 'swapped', "
                    "width: 89.6, height: 48 }]);\n"
                    "if (problems.some((line) => line.includes('not 0.952381'))) "
                    "process.exit(0);\n"
                    "console.error('aspect check accepted a swapped aspect'); "
                    "process.exit(1);",
                ),
                "aspect check accepted a swapped aspect",
                level=1,
            ),
            Probe(
                "viewer-browser.aspect-no-canvas",
                _aspect_check_accepts_no_canvas,
                script(
                    "node", "--input-type=module", "-e",
                    "import { aspectProblems } from "
                    "'./examples/folder-viewer/tests/browser/aspect.mjs';\n"
                    "const problems = aspectProblems([]);\n"
                    "if (problems.includes('no canvas was measured')) "
                    "process.exit(0);\n"
                    "console.error('aspect check accepted a run with no "
                    "canvas'); process.exit(1);",
                ),
                "aspect check accepted a run with no canvas",
                level=1,
            ),
        ),
        limit="The probes drive the ratio check with the swapped spacing "
              "reading and the empty-run check with no reading. The measurement itself needs Chromium and a release "
              "build of the viewer, which a disposable sandbox does not have, "
              "so the browser half is watched by the `viewer-browser` gate "
              "and its CI job rather than by this harness.",
    ),
    Guard(
        id="viewer-browser.readout",
        file="examples/folder-viewer/tests/browser/readout.mjs",
        gate="viewer-browser",
        spec="F-208 design, the cross, its readout and the magnifier are "
             "positioned from the cell under the pointer, and the lead's "
             "pass 4 ruling that they are cleared whenever that view "
             "geometry can change",
        refuses="A layout change, a window resize, a zoom with `=` or a tile "
                "toggle, made with the pointer still, that leaves the readout, "
                "the cross or the magnifier showing, a pointer move after it "
                "that does not show them again, a pan or zoom drag that hides "
                "them on most moves, a still-pointer ArrowRight or Play that "
                "leaves the magnifier on the previous image, a tile emptied "
                "under the pointer that leaves the magnifier on its old "
                "image, a throw inside a drag's layout after which a zoom "
                "no longer clears, a pointer over a faulted cell or between "
                "tiles that shows the cross, the readout or the magnifier, "
                "and a run that observed no change.",
        claims=(),
        silent="The file is under examples/, which scripts/guards/discover.py "
               "does not scan, so the census finds no refusal site to claim. "
               "The refusal is `readoutProblems`, which the script prints and "
               "exits 1 on, and the probe below drives its survival branch.",
        probes=(
            Probe(
                "viewer-browser.readout-survives",
                _readout_check_accepts_a_survivor,
                script(
                    "node", "--input-type=module", "-e",
                    "import { readoutProblems } from "
                    "'./examples/folder-viewer/tests/browser/readout.mjs';\n"
                    "const shown = { read: 'C 1  R 1  40 HU', readHidden: "
                    "false, crossHidden: false, magHidden: false };\n"
                    "const problems = readoutProblems([{ name: 'kept', "
                    "before: shown, after: shown, moved: shown, shown: "
                    "['readout', 'magnifier'], again: ['readout', "
                    "'magnifier'] }]);\n"
                    "if (problems.some((line) => line.includes('survived the "
                    "change'))) process.exit(0);\n"
                    "console.error('readout check accepted a readout that "
                    "survived'); process.exit(1);",
                ),
                "readout check accepted a readout that survived",
                level=1,
            ),
        ),
        limit="The probe drives the survival branch with a readout that "
              "stayed. The observation itself needs Chromium and a release "
              "build of the viewer, which a disposable sandbox does not have, "
              "so it is watched by the `viewer-browser` gate and its CI job. "
              "The no-change, no-repaint, drag, image-step, empty-tile, "
              "thrown-layout, faulted-cell and tile-gap branches have no "
              "probe.",
    ),
    Guard(
        id="viewer-browser.link",
        file="examples/folder-viewer/tests/browser/link.mjs",
        gate="viewer-browser",
        spec="F-209 design, a reference line is drawn from the outlined "
             "viewport's image, and review pass 1 D1",
        refuses="A reference line that stays displayed after the outlined "
                "viewport becomes a cell with no image, and a run in which "
                "no line showed before that change.",
        claims=(),
        silent="The file is under examples/, which scripts/guards/discover.py "
               "does not scan, so the census finds no refusal site to claim. "
               "The refusal is `linkProblems`, which the script prints and "
               "exits 1 on, and the probe below drives its stale-line branch.",
        probes=(
            Probe(
                "viewer-browser.link-stale-line",
                _link_check_accepts_a_stale_line,
                script(
                    "node", "--input-type=module", "-e",
                    "import { linkProblems } from "
                    "'./examples/folder-viewer/tests/browser/link.mjs';\n"
                    "const problems = linkProblems({ name: 'kept', before: "
                    "{ active: 1, lines: 2 }, after: { active: 5, lines: 2 } "
                    "});\n"
                    "if (problems.some((line) => line.includes('stayed with no "
                    "source image'))) process.exit(0);\n"
                    "console.error('link check accepted a stale reference "
                    "line'); process.exit(1);",
                ),
                "link check accepted a stale reference line",
                level=1,
            ),
        ),
        limit="The probe drives the stale-line branch with two lines that "
              "stayed. The observation itself needs Chromium and a release "
              "build of the viewer, which a disposable sandbox does not have, "
              "so it is watched by the `viewer-browser` gate and its CI job. "
              "The nothing-shown branch has no probe.",
    ),
    Guard(
        id="viewer-browser.forget",
        file="examples/folder-viewer/tests/browser/forget.mjs",
        gate="viewer-browser",
        spec="F-226 design AC13 to AC15, the folder viewer forgets the "
             "folder the page left",
        refuses="A second open after which `GET /held` still counts files or "
                "frames of the folder left, an id of that folder that does not "
                "answer 410, a late preview of it that is not 410 or that is "
                "followed by a post of its file, a `pagehide` that sends "
                "other than one forget request or one of 1 KiB or more, a "
                "`GET /held` after it that does not count exactly the second "
                "page's files and frames, files or frames still held after "
                "the page navigates away, and a run in which a case was not "
                "observed.",
        claims=(),
        silent="The file is under examples/, which scripts/guards/discover.py "
               "does not scan, so the census finds no refusal site to claim. "
               "The refusal is `forgetProblems`, which the script prints and "
               "exits 1 on, and the probes below drive two of its branches.",
        probes=(
            Probe(
                "viewer-browser.forget-left-folder",
                _forget_check_accepts_the_left_folder,
                script(
                    "node", "--input-type=module", "-e",
                    "import { forgetProblems } from "
                    "'./examples/folder-viewer/tests/browser/forget.mjs';\n"
                    "const problems = forgetProblems({ left: { bFiles: 3, "
                    "held: { files: 1, frames: 6 }, aStatuses: [410] } });\n"
                    "if (problems.some((line) => line.includes(\"not B's "
                    "3\"))) process.exit(0);\n"
                    "console.error('forget check accepted a folder the page "
                    "left'); process.exit(1);",
                ),
                "forget check accepted a folder the page left",
                level=1,
            ),
            Probe(
                "viewer-browser.forget-late-post",
                _forget_check_accepts_a_late_post,
                script(
                    "node", "--input-type=module", "-e",
                    "import { forgetProblems } from "
                    "'./examples/folder-viewer/tests/browser/forget.mjs';\n"
                    "const problems = forgetProblems({ late: { caught: true, "
                    "lateStatus: 410, reposts: 1 } });\n"
                    "if (problems.some((line) => line.includes('posted again "
                    "1 times'))) process.exit(0);\n"
                    "console.error('forget check accepted a late post of a "
                    "file the page left'); process.exit(1);",
                ),
                "forget check accepted a late post of a file the page left",
                level=1,
            ),
        ),
        limit="The probes drive the left-folder count with the census F-216's "
              "page gave and the late-post branch with one post. The "
              "observation itself needs Chromium and a release build of the "
              "viewer, which a disposable sandbox does not have, so it is "
              "watched by the `viewer-browser` gate and its CI job. The 410, "
              "beacon count, beacon size, held-after and not-observed "
              "branches have no probe.",
    ),
    Guard(
        id="viewer-browser.window",
        file="examples/folder-viewer/tests/browser/window.mjs",
        gate="viewer-browser",
        spec="F-213 design AC13 and lead amendment 2, the window rows on "
             "the number keys draw what they name and the file window "
             "index is part of every viewport's cache key",
        refuses="A number key whose corner word or grey is not its row's, "
                "key 5 on the CT drawing key 4's grey, a shorter next list "
                "that shows a fault or another window than its first, an MR "
                "that lists a preset row or a key that reaches past its one "
                "window, a region window that does not read WW 840 WL -380 "
                "region, a missing library build that does not say so, a "
                "per-frame multiframe frame that shows a fault before its "
                "own window list arrives or is not drawn at its own first "
                "window, a frame change on a fully held multiframe that "
                "posts the file again, a Four images tile that is not drawn "
                "at the chosen file window once its frame's list is known or "
                "whose label does not name that window, a later frame of a "
                "file whose frame 0 takes the top-level window that is named "
                "with frame 0's label or shows a fault, a tile whose frame "
                "list is held back and whose label does not give the WW and "
                "WL it is drawn at, a multiframe step "
                "whose process never holds every frame without the posted "
                "bytes, and a run in which a step was not observed.",
        claims=(),
        silent="The file is under examples/, which scripts/guards/discover.py "
               "does not scan, so the census finds no refusal site to claim. "
               "The refusal is `windowProblems`, which the script prints and "
               "exits 1 on, and the probe below drives its grey branch.",
        probes=(
            Probe(
                "viewer-browser.window-stale-grey",
                _window_check_accepts_a_stale_grey,
                script(
                    "node", "--input-type=module", "-e",
                    "import { EXPECTED, windowProblems } from "
                    "'./examples/folder-viewer/tests/browser/window.mjs';\n"
                    "const steps = EXPECTED.map((want) => ({ name: want.name, "
                    "corner: 'WW 1  WL 1  ' + want.word, soft: want.soft, "
                    "lung: want.lung, fault: '' }));\n"
                    "steps[4].soft = 128; steps[4].lung = 0;\n"
                    "const problems = windowProblems({ steps, mrRows: 1, "
                    "region: { served: true, corner: 'WW 840  WL -380  "
                    "region' } });\n"
                    "if (problems.length === 1 && problems[0].includes('grey "
                    "128 and 0, wanted 236 and 94')) process.exit(0);\n"
                    "console.error('window check accepted a stale grey'); "
                    "process.exit(1);",
                ),
                "window check accepted a stale grey",
                level=1,
            ),
        ),
        limit="The probe drives the grey branch with key 5 showing key 4's "
              "grey, which is what a cache key without the file window "
              "index serves. The observation itself needs Chromium and a "
              "release build of the viewer, which a disposable sandbox does "
              "not have, so it is watched by the `viewer-browser` gate and "
              "its CI job. Which region leg runs depends on whether "
              "`packages/core/dist` is built, and CI does not build it, so "
              "CI observes the library sentence. The corner, fault, MR row, "
              "region, `multiframeProblems` and `tileProblems` branches have "
              "no probe.",
    ),
    Guard(
        id="viewer-browser.changed",
        file="examples/folder-viewer/tests/browser/changed.mjs",
        gate="viewer-browser",
        spec="F-224 design AC13 to AC17, the folder viewer refuses to show "
             "a file that changed on disk",
        refuses="A file rewritten with a later modification time whose image "
                "the viewport still shows after a focus, a status line that "
                "does not count it, a process that still holds it or "
                "answers other than 410 for its id, another image of the "
                "series that does not draw, a folder chosen again whose "
                "canvas is not the process grey of the new bytes, a rewrite "
                "with its modification time restored that the page marks or "
                "whose held image it drops before a new open, a held reply of "
                "the old bytes that is painted or kept after the change, a "
                "thumbnail still drawn from a changed file, a four-image view "
                "where a changed tile lacks the sentence or an unchanged tile "
                "does not draw, a status that counts another series after a "
                "viewport becomes active or an activation that does not find "
                "a change, a series selection that does not read one byte of "
                "each file at most four at a time in under 1 s, and a run in "
                "which a case was not observed.",
        claims=(),
        silent="The file is under examples/, which scripts/guards/discover.py "
               "does not scan, so the census finds no refusal site to claim. "
               "The refusal is `changedProblems`, which the script prints and "
               "exits 1 on, and the probes below drive three of its branches.",
        probes=(
            Probe(
                "viewer-browser.changed-old-image",
                _changed_check_accepts_the_old_image,
                script(
                    "node", "--input-type=module", "-e",
                    "import { changedProblems } from "
                    "'./examples/folder-viewer/tests/browser/changed.mjs';\n"
                    "const problems = changedProblems({ changed: { fault: '' "
                    "} });\n"
                    "if (problems.some((line) => line.includes('not the "
                    "changed-file sentence'))) process.exit(0);\n"
                    "console.error('changed check accepted the old image of a "
                    "changed file'); process.exit(1);",
                ),
                "changed check accepted the old image of a changed file",
                level=1,
            ),
            Probe(
                "viewer-browser.changed-claimed-detection",
                _changed_check_accepts_claimed_detection,
                script(
                    "node", "--input-type=module", "-e",
                    "import { changedProblems } from "
                    "'./examples/folder-viewer/tests/browser/changed.mjs';\n"
                    "const problems = changedProblems({ restored: { fault: "
                    "'marked' } });\n"
                    "if (problems.some((line) => line.includes('detection the "
                    "page does not claim'))) process.exit(0);\n"
                    "console.error('changed check accepted detection of a "
                    "restored modification time'); process.exit(1);",
                ),
                "changed check accepted detection of a restored modification "
                "time",
                level=1,
            ),
            Probe(
                "viewer-browser.changed-whole-file",
                _changed_check_accepts_a_whole_file_read,
                script(
                    "node", "--input-type=module", "-e",
                    "import { changedProblems } from "
                    "'./examples/folder-viewer/tests/browser/changed.mjs';\n"
                    "const problems = changedProblems({ probe: { files: 3, "
                    "reads: 3, bytes: 1200, peak: 4, ms: 5 } });\n"
                    "if (problems.some((line) => line.includes('not one "
                    "each'))) process.exit(0);\n"
                    "console.error('changed check accepted a probe that reads "
                    "whole files'); process.exit(1);",
                ),
                "changed check accepted a probe that reads whole files",
                level=1,
            ),
        ),
        limit="The probes drive the old-image, restored-detection and "
              "whole-file branches. The observation itself needs Chromium "
              "and a release build of the viewer, which a disposable sandbox "
              "does not have, so it is watched by the `viewer-browser` gate "
              "and its CI job. The status, held count, 410, other-image, "
              "chosen-again, restored-grey, held-reply, thumbnail, tile, "
              "two-cell, read count, width, time and not-observed branches "
              "have no probe.",
    ),
    Guard(
        id="viewer-browser.auto",
        file="examples/folder-viewer/tests/browser/auto.mjs",
        gate="viewer-browser",
        spec="F-227 design AC15, a series that stores no window is drawn at "
             "one automatic window that the corner names as the reply does",
        refuses="A series window reply that is not the nearest-rank window "
                "of the sampled slices, a PT slice whose corner is not the "
                "series window with Auto window, a disc-centre grey that is "
                "not that window's on the first or last slice, more than one "
                "series window request for a series or any for a scroll, a "
                "drag, Reset or the row, a drag that keeps the words, a Reset "
                "or Auto window row that does not restore them, a windowed CT "
                "labelled Auto window, a refused series window not labelled "
                "Auto window, this image, a linked Reset that leaves the "
                "other cell anywhere but its own series window, and a series "
                "that loses its window after a process restart, under a 4 MiB "
                "cache that evicts the files posted at open or there answers "
                "anything but one 410 then 200, or with a file "
                "changed on disk outside or inside its sample, and a page that "
                "sends more than 17 series window requests under a 1 MiB "
                "cache or then shows anything but Auto window, this image, "
                "and a run that leaves a viewer it started still running.",
        claims=(),
        silent="The file is under examples/, which scripts/guards/discover.py "
               "does not scan, so the census finds no refusal site to claim. "
               "The refusal is `seriesProblems`, `refusedProblems` and "
               "`linkedProblems`, `restartProblems`, `evictedProblems`, "
               "`changedProblems` and `starvedProblems`, which the script "
               "prints and exits 1 on, and "
               "the probe below drives the per-slice branch.",
        probes=(
            Probe(
                "viewer-browser.auto-per-slice",
                _auto_check_accepts_a_per_slice_window,
                script(
                    "node", "--input-type=module", "-e",
                    "import { PT_SLICES, ptSlope, expectedWindow, "
                    "seriesProblems } from "
                    "'./examples/folder-viewer/tests/browser/auto.mjs';\n"
                    "const pt = expectedWindow(PT_SLICES, ptSlope, 1);\n"
                    "const reply = { center: String(pt.center), width: "
                    "String(pt.width), sampled: 16, skipped: 0 };\n"
                    "const line = 'WW ' + reply.width + '  WL ' + "
                    "reply.center + '  Auto window';\n"
                    "const slices = Array.from({ length: PT_SLICES }, () => "
                    "({ line, fault: '', grey: 0 }));\n"
                    "slices[1].line = 'WW 9  WL 9  Auto window, this image';\n"
                    "const blank = { line: '', fault: '', grey: 0 };\n"
                    "const problems = seriesProblems({ slices, replies: "
                    "[reply], afterScroll: 1, beforeOthers: 1, total: 2, "
                    "dragged: blank, reset: blank, row: blank, rowLabel: '', "
                    "mr: blank, ct: blank, back: blank });\n"
                    "if (problems.some((text) => text.startsWith('PT slice 2 "
                    "reads'))) process.exit(0);\n"
                    "console.error('auto check accepted a per-slice window'); "
                    "process.exit(1);",
                ),
                "auto check accepted a per-slice window",
                level=1,
            ),
        ),
        limit="The probe drives the per-slice corner branch with slice 2 "
              "showing its own window. The observation itself needs Chromium "
              "and a release build of the viewer, which a disposable sandbox "
              "does not have, so it is watched by the `viewer-browser` gate "
              "and its CI job. The reply, grey, request count, drag, Reset, "
              "row, MR, CT, shown-again, refused, linked, restart, eviction, "
              "changed-file and stopping-rule branches have no probe.",
    ),
    Guard(
        id="bench.cold-start",
        file="tools/bench/src/runners/wasm_cold_start.mjs",
        gate="bench",
        spec="HLD section 26, Appendix A gate A4's cold-start half",
        refuses="A cold-start measurement taken against a stub, an incomplete "
                "artefact copy, and a page that never reported.",
        claims=("*",),
        covered_by=("tools/bench/tests/cold_start_test.mjs",),
        limit="The test that reaches a measurement against a stub, an "
              "incomplete artefact copy and a page that never reports launches "
              "Chromium. It is opted into with OCELLI_BENCH_BROWSER=1 and "
              "cannot run in the floor or a disposable sandbox that has no "
              "browser install. The developer browser suite watches it.",
    ),
    Guard(
        id="bench.page",
        file="tools/bench/page/app.mjs",
        gate="bench",
        spec="HLD section 26",
        refuses="A page serving an incomplete copy of the wasm artefact, and "
                "a mark count that does not match the phase list.",
        claims=("*",),
        covered_by=("tools/bench/tests/cold_start_test.mjs",),
        limit="The incomplete-artefact refusal executes in the benchmark page "
              "and requires the Chromium path, which the floor and disposable "
              "sandbox do not carry. The mark-count refusal does not share "
              "that limit and is watched in the floor by the phase-table unit "
              "test.",
    ),
    Guard(
        id="bench.comparison",
        file="tools/bench/src/comparison.mjs",
        gate="bench",
        spec="`.claude/plans/F-223-design.md`, the comparison mode's pure "
             "functions, and HLD section 26",
        refuses="A comparison.json that disagrees with the code's vocabulary, "
                "a statistic summarised over a partial sample, a process "
                "inventory that changed between snapshots, a workload "
                "selected by path or by first found, a footprint text with "
                "no parsable process, and a published record carrying a key "
                "the closed schema does not define or a value of the wrong "
                "type.",
        claims=("*",),
        covered_by=("tools/bench/tests/comparison_test.mjs",),
        limit="The runtime composition adds seven refusal sites: closed "
              "condition insertion, duplicate-condition rejection, paired "
              "cold/warm labels and the typed memory upper-bound child. "
              "Permanent literal fixtures cover missing, unknown, duplicate "
              "and wrong-sample cases, with unchanged statistic thresholds.",
    ),
    Guard(
        id="bench.colour-frame",
        file="tools/bench/src/runners/viewer_colour_frame.mjs",
        gate="bench",
        spec="F-239 AC31, release-only measured replies, ICC held identity and RSS samples",
        refuses="A non-release viewer, no valid RSS reading, a passed, corrupt "
                "or absent checked byte, an unsuccessful preview, wrong source, "
                "channels, body length or dimensions/window headers, incomplete "
                "sample validation, ICC application metadata, the requested child budget, charged TRC "
                "heap or frame stability, and a file post that fails, is not held, "
                "names no id or returns a non-object report.",
        claims=("*",),
        covered_by=("tools/bench/tests/viewer_colour_frame_test.mjs",),
        limit="All twenty-four refusal sites have permanent controls. The release "
              "guard and empty-RSS tests cover build and measurement identity. "
              "SampleWindow's corrupt, missing and passed-sample tests cover "
              "stream offsets. Wrong channels, length and status each have "
              "HTTP controls. validatePreview's source/header/check-count test "
              "covers every numeric header both missing and wrong. holdFile's "
              "held/id and HTTP/non-object tests cover all four post refusals. "
              "ICC metadata, budget and census controls cover all eight added "
              "sites, with real fake-child byte, budget and heap-growth failures. "
              "The tests use tiny local HTTP fixtures and serialized fake RSS "
              "readings, with no browser, viewer binary or timing claim.",
    ),
    Guard(
        id="bench.colour-frame-fixture",
        file="tools/bench/src/viewer_colour_frame_fixture.mjs",
        gate="bench",
        spec="F-239 AC31 synthetic inputs and PS3.5 7.1.2 even Value Length",
        refuses="An unknown workload name, an odd long-form Value Length, "
                "and a FileHandle write that makes no progress.",
        claims=("*",),
        covered_by=("tools/bench/tests/viewer_colour_frame_test.mjs",),
        limit="The fixture-controls test covers all three refusal sites with "
              "a supported-workload/even-length/partial-write control. The "
              "public builder always supplies even lengths and real file "
              "handles, so the two otherwise unreachable defensive leaf "
              "guards are exported only from a test-owned module copy. "
              "Production source and its public exports are unchanged.",
    ),
    Guard(
        id="bench.icc-frame-fixture",
        file="tools/bench/src/viewer_icc_frame_fixture.mjs",
        gate="bench",
        spec="F-240 AC15, bound synthetic ICC profiles and sample validation",
        refuses="Missing or mismatched asset provenance, a non-curv or non-gamma "
                "source, insufficient aligned table space or missing TRCs, an "
                "incomplete hand-vector or marker set, unknown workload, row, "
                "window or reply variant, an 8-bit indexing mutant requested "
                "for the 8-bit fixture, odd Value Length and a stalled write.",
        claims=("*",),
        covered_by=("tools/bench/tests/viewer_colour_frame_test.mjs",
                    "tools/bench/tests/viewer_icc_frame_guard_test.mjs"),
        limit="All fifteen refusal sites have permanent controls. The ICC guard "
              "suite makes tiny disposable copies of the owned assets and "
              "changes each intrinsic profile, provenance or vector condition "
              "while preserving unrelated bytes. A test-owned module copy "
              "redirects only its asset root and exports the otherwise "
              "unreachable longHeader and writeAll leaves. Production source "
              "and exports are unchanged. Named main tests also reject wrong "
              "profile bytes and wrong 16-bit indexing through the real runner "
              "with applied metadata and correct transport headers. No browser, "
              "viewer binary, full-size fixture or timing observation is claimed.",
    ),
    Guard(
        id="bench.comparison-runtime",
        file="tools/bench/src/comparison_run.mjs",
        gate="bench",
        spec="F-223 equipped comparison lifecycle, clocks and privacy",
        refuses="Missing inputs or pinned tools, invalid observed clocks, "
                "unobserved pixels or process inventories, malformed comparator "
                "verdicts or incoherent process exit/output channels, different browser "
                "identities, failed trials, source changes, private output, "
                "invalid publication and incomplete resource cleanup.",
        claims=("*",),
        covered_by=("tools/bench/tests/comparison_run_test.mjs",
                    "tools/bench/tests/comparison_page_test.mjs"),
        limit="Permanent Node controls exercise clock origins, per-side trial "
              "counts, privacy, failed CT preconditions, signal cleanup, "
              "retained environment and invalid-publication refusals, and "
              "setup-only CPU coherence retries through actual orchestration. "
              "Three permanent pair-process controls reject malformed, unknown "
              "or duplicate verdict fields, invalid scalar domains, contradictory "
              "exit/passes/low-information status and foreign stdout, stderr or "
              "signal channels. The actual precheck/controller retains a valid "
              "exit-1 refusal report with zero timing trials and completed cleanup "
              "using controlled synthetic process fixtures. Tiny RGBA observations "
              "through the real release comparator are separately recorded "
              "explicit checks outside the floor, not default fixture execution. "
              "The opted-in browser control exercises the real metadata "
              "provider and retained refusal after both browsers close. "
              "Installed Chromium and macOS footprint "
              "paths are exercised by equipped functional receipts and remain "
              "outside the floor. The tests do not claim every native I/O "
              "refusal fired, and no equipped timing acceptance follows.",
    ),
    Guard(
        id="oracle.comparison-voi-adapter",
        file="tools/oracle/src/bench-series.mjs",
        gate="bench",
        spec="PS3.3 C.11.2 VOI selectors and pinned-loader5.8.2 interoperability",
        refuses="An unknown string being normalized as a recognized VOI "
                "function, or an existing array or absent value being altered.",
        claims=("*",),
        covered_by=("tools/oracle/tests/bench_series_test.mjs",),
        limit="The recognition list is a normalization boundary, not a new "
              "pixel predicate. Literal typed fixtures cover all three valid "
              "selectors, existing arrays, unknown strings and absent values. "
              "The separate browser control observes the real next-frame "
              "commit. No package source or default budget is changed.",
    ),
    Guard(
        id="oracle.comparison-page",
        file="tools/oracle/page/bench.mjs",
        gate="bench",
        spec="F-223 comparator page, actual rendered commits and fixed errors",
        refuses="An unready or superseded open, an absent displayed image, "
                "invalid window parameters, absent renderer identity and an "
                "unwritten or wrongly sized native canvas.",
        claims=("*",),
        covered_by=("tools/oracle/tests/bench_series_test.mjs",
                    "tools/bench/tests/comparison_page_test.mjs (explicit browser opt-in)",),
        limit="The permanent pure suite covers grouping, ordering and the "
              "typed VOI adapter. The opted-in browser suite checks actual "
              "committed indices, changed pixels and visible blank stages. "
              "The page refusals need the equipped browser and synthetic "
              "functional checks, not a floor-only Node test. Positive actual "
              "canvas capture does not demonstrate every defensive refusal.",
    ),
    Guard(
        id="bench.colour-comparison",
        file="tools/bench/src/comparison_colour.mjs",
        gate="bench",
        spec="F239 AC32 and F240 AC16, explicit controlled supplemental mode",
        refuses="An unknown case, malformed or changed dataset identity, "
                "nonstandard measurement dimensions, a path or inventory "
                "mismatch, an absent informative CT pixel precheck, an actual "
                "cache budget differing from the declared case, invalid "
                "trial or process receipts, or differing browser builds.",
        claims=("*",),
        covered_by=("tools/bench/tests/comparison_colour_test.mjs",),
        limit="Fake-tool tests drive calibration, alternating counts, window "
              "parameters, actual budget, measurement validity, memory "
              "receipt presence and cleanup. Tiny identity files challenge "
              "manifest schema, sizes, paths, inventory and digests. They "
              "are not DICOM or performance evidence. The real browser and "
              "all-process collector belong to the separately reviewed "
              "F223 runtime and run only on the equipped host.",
    ),
    Guard(
        id="panic-probe",
        file="scripts/panic_probe.mjs",
        gate="panic",
        spec="HLD section 23, the panic record survives the trap",
        refuses="A run that measured the probe's stub rather than the module.",
        claims=("*",),
        covered_by=("bin/ocelli.sh gate panic, which builds a second module "
                    "carrying the panic-probe feature and runs this file on "
                    "every floor gate",),
        limit="The stub refusal fires only when the wasm module fails to "
              "export what the probe imports. Constructing that state needs a "
              "broken wasm-pack build and its generated artefact, neither of "
              "which exists in the tracked disposable sandbox.",
    ),

    # -- declared out of scope, with the reason -----------------------------
    Guard(
        id="bench.auto-window-reference",
        file="tools/bench/window_reference.py",
        gate="-",
        spec="F-227 AC16 and its approved finite-binary32 reference clarification",
        refuses="A missing or non-finite excluded maximum, invalid percentile "
                "endpoints, an overflowing initial window, or a bounded "
                "candidate search with no verified window.",
        claims=("unverifiable-window", "empty-or-nonfinite-pool",
                "invalid-percentiles", "nonfinite-window"),
        covered_by=("tools/bench/tests/test_auto_window_scalar.py",),
        kind="not-a-guard",
        owner="F-227",
        reason="An offline independent acceptance calculator invoked by the "
               "operator procedure tools/bench/auto_window_reference.md, "
               "not a repository verification gate. Its permanent synthetic "
               "scalar controls run through the explicit local command "
               "`.venv/bin/python -m unittest discover -s tools/bench/tests "
               "-p 'test_auto_window_*.py' -v`. No floor or CI execution of "
               "that NumPy and pydicom dependent command is claimed. All four "
               "closed refusals have exact permanent assertions, including "
               "hand-derived finite search exhaustion. Actual study "
               "comparison and manual browser observations remain separate "
               "operator acceptance, never a census result.",
    ),
    Guard(
        id="bootstrap-importer",
        file="scripts/import_backlog_xlsx.py",
        gate="-",
        spec="none. It is invoked by no gate.",
        refuses="Nothing this repository verifies.",
        claims=("*",),
        kind="not-a-guard",
        reason="A bootstrap importer over a private spreadsheet that is not "
               "in this repository and is not fetched by anything. No gate "
               "and no CI step invokes it. Its OUTPUT is tracked, and that "
               "output is watched by scripts/backlog_check.py and "
               "scripts/gen_sprint_plan.py, both of which are in the floor "
               "and both of which carry probes above.",
    ),
    Guard(
        id="spikes.compare",
        file="tools/spikes/common/compare.mjs",
        gate="-",
        spec="HLD Appendix A gates A1 and A2, `docs/spikes/GATES.md`",
        refuses="Nothing this repository verifies.",
        claims=("*",),
        kind="not-a-guard",
        reason="Shared helper for the same throwaway spike harnesses, invoked "
               "by no gate and by no CI step. The measurement is throwaway "
               "and the ANSWER is not: this file produced every digest in "
               "both Appendix A answer files, and `docs/spikes/GATES.md`'s A1 "
               "verdict and the decision to file F-X013 rest on them. Its own "
               "suite, `tools/spikes/common/tests/compare_test.mjs`, is run "
               "by nothing, which is pass 1's smell S19 and is unfixed. Out "
               "of scope here means no gate runs the file, not that its "
               "refusals did not matter. Owner F-X014.",
    ),
    Guard(
        id="spikes.extract",
        file="tools/spikes/common/extract.py",
        gate="-",
        spec="HLD Appendix A gates A1 and A2, `docs/spikes/GATES.md`",
        refuses="Nothing this repository verifies.",
        claims=("*",),
        kind="not-a-guard",
        reason="The spike harnesses' corpus extractor, invoked by no gate. "
               "Its refusals protect a throwaway measurement rather than the "
               "repository. `content.spike-output` guards the output "
               "DIRECTORY, which is not a backstop for these refusals, so "
               "nothing watches them go red.",
    ),
)


# ---------------------------------------------------------------------------
# The declared-constant ratchet
# ---------------------------------------------------------------------------

@dataclass(frozen=True)
class Constant:
    """One value that decides how strict a guard is.

    `pattern` is a regex over the file's text and is how almost every entry
    below is read, because almost every entry below records a Python literal
    out of a Python file, which is a grammar a regex can pin down between two
    anchors it owns.

    `read` is the alternative, and it exists because one entry is not that.
    A value in a FOREIGN grammar has to be read by that grammar's parser or the
    ratchet is a second regex disagreeing with the guard's first one, which is
    the eleventh review pass's finding: the recorded slice of
    `[workspace.lints.clippy]` and `scripts/lint_policy_check.py`'s row regex
    were two hand-rolled TOML readers that were kept in step with each other
    and neither of which was in step with TOML. A quoted key was outside both.
    When `read` is set it takes the file's text and returns the recorded value,
    or `None` when the value cannot be read at all, which the census refuses.
    Exactly one of `pattern` and `read` is set.
    """

    guard: str
    file: str
    name: str
    pattern: str = ""
    tunable: bool = False
    why: str = ""
    read: Callable[[str], str | None] | None = None


def _workspace_lints_rows(text: str) -> str | None:
    """`Cargo.toml`'s two lints tables, through the GUARD'S OWN parser.

    Imported lazily for the reason `_ci_arm_commands` gives: every caller of
    this catalogue puts `scripts/` on `sys.path`, and a top-level import would
    make the catalogue depend on one particular guard.

    Calling the guard's parser rather than writing a second one is the whole
    repair. The ratchet's job is to notice the table being WIDENED, and it can
    only do that over the rows cargo reads. Reading them a second way was how a
    quoted key ended up outside the recorded value while the guard was blind to
    it as well, so cargo exit 0, guard exit 0 and census exit 0 all held at once
    with four of HLD 27.1's five lints switched off.

    This does not make the ratchet redundant. `lint_policy_check.py` refuses
    the rows it knows are wrong, HLD 27.1's five at too low a level and the nine
    named groups. The ratchet refuses ANY change to either table, including a
    row for a lint no rule here has heard of, and including a `priority` moved
    under a level left alone.
    """
    import lint_policy_check
    return lint_policy_check.workspace_lints_rows(text)


# A probe proves a guard still refuses what it refuses. It cannot notice that
# the guard's own configuration has been WIDENED, because after the widening
# the guard is correct about its new, weaker rule. So the strictness-deciding
# values are recorded, and a change to one fails the census until the recorded
# value is updated in the same change. That puts the widening in the diff and
# in front of a reviewer rather than in a refactor nobody reads.
#
# `unsafe_allowlist_check.py` already says adding a path to ALLOWED "is a
# design-plan decision with a recorded rationale, not an edit to this script
# made to get a build green". Until now nothing enforced that sentence.
#
# `tunable` marks a value somebody may legitimately tune. It is still recorded,
# because the point is that the change appears in a diff, and it still fails
# the census when it changes without its recorded value being updated.
CONSTANTS: tuple[Constant, ...] = (
    Constant("unsafe", "scripts/unsafe_allowlist_check.py", "ALLOWED",
             r"^ALLOWED = \{(.*?)^\}",
             why="HLD 27.2 R5 names exactly two files."),
    Constant("content", "scripts/staged_content_check.py", "DICOM_SUFFIXES",
             r"^DICOM_SUFFIXES = (\{.*?\})"),
    Constant("content", "scripts/staged_content_check.py", "ARTEFACT_PARTS",
             r"^ARTEFACT_PARTS = (\{.*?\})"),
    Constant("content", "scripts/staged_content_check.py", "MAX_BYTES",
             r"^MAX_BYTES = (.*?)$", tunable=True,
             why="A size limit somebody may legitimately raise for a "
                 "particular file, with a reason in the design plan."),
    Constant("content", "scripts/staged_content_check.py",
             "ORACLE_OUTPUT_PREFIXES", r"^ORACLE_OUTPUT_PREFIXES = (.*?)$"),
    Constant("content", "scripts/staged_content_check.py",
             "SPIKE_OUTPUT_PREFIXES", r"^SPIKE_OUTPUT_PREFIXES = (.*?)$"),
    Constant("content", "scripts/staged_content_check.py",
             "COMPARE_OUTPUT_PREFIXES", r"^COMPARE_OUTPUT_PREFIXES = (.*?)$"),
    Constant("content", "scripts/staged_content_check.py",
             "SIZE_EXEMPT_SUFFIXES",
             r"path\.suffix not in (\{[^}]*\})", tunable=True,
             why="The suffixes exempt from the size limit. The script keeps "
                 "them inline rather than as a named constant, so the "
                 "recorded value is the literal set at the comparison."),
    Constant("prose", "scripts/prose_check.py", "INCLUDE_PREFIXES",
             r"^INCLUDE_PREFIXES = (\(.*?\))\n", ),
    Constant("prose", "scripts/prose_check.py", "INCLUDE_EXACT",
             r"^INCLUDE_EXACT = (\{.*?\})\n"),
    Constant("provenance", "scripts/source_provenance_check.py", "BLOCKED",
             r"^BLOCKED = \{(.*?)^\}",
             why="HLD Appendix C.2.1's Read column set to NO."),
    Constant("provenance", "scripts/source_provenance_check.py",
             "BLOCKED_URLS", r"^BLOCKED_URLS = \[(.*?)^\]"),
    Constant("provenance", "scripts/source_provenance_check.py", "MANIFESTS",
             r"^MANIFESTS = \{(.*?)^\}",
             why="The manifests whose dependency names are extracted. "
                 "Narrowing this set reopens the lockfile hole."),
    Constant("provenance", "scripts/source_provenance_check.py",
             "POLICY_FILES", r"^POLICY_FILES = \{(.*?)^\}",
             why="Files permitted to name a read-blocked project. Widening "
                 "this list to make a build green is the exact shape this "
                 "repository distrusts."),
    Constant("pins", "scripts/pin_and_size_check.py", "OPENJPH_LICENCE_SHA256",
             r'^OPENJPH_LICENCE_SHA256 = "(.*?)"$',
             why="The upstream OpenJPH notice. A changed hash is a changed "
                 "grant."),
    Constant("licences", "deny.toml", "allow",
             r"^allow = \[(.*?)^\]",
             why="The one allowlist. Widening it admits a licence in every "
                 "ecosystem at once."),
    Constant("licences", "scripts/licence_check.py", "COPYLEFT_MARKERS",
             r"^COPYLEFT_MARKERS = \((.*?)^\)",
             why="The markers that refuse a bundled licence text."),
    Constant("licences", "scripts/licence_check.py", "EXCEPTION_FIELDS",
             r"^EXCEPTION_FIELDS = (\(.*?\))$",
             why="The fields an exception must carry. Dropping one lets an "
                 "approval through with no reason."),
    Constant("licences", "scripts/licence_check.py", "PLACEHOLDER_LICENCE",
             r'^PLACEHOLDER_LICENCE = "(.*?)"$',
             why="The only licence value an empty file may record. Any other "
                 "value claims a grant the file does not state."),
    Constant("pins", "scripts/pin_and_size_check.py", "EXACT_PINNED",
             r"^EXACT_PINNED = \{(.*?)^\}"),
    Constant("pins", "scripts/pin_and_size_check.py", "PACKAGE_LICENCES",
             r"^PACKAGE_LICENCES = (\(.*?\))$",
             why="Both grants required by `MIT OR Apache-2.0`. Narrowing the "
                 "tuple would make a package with only one grant pass."),
    Constant("pins", "scripts/pin_and_size_check.py", "TOLERANCE",
             r"^TOLERANCE = (.*?)$", tunable=True,
             why="Growth tolerated before the size gate fails. A story that "
                 "grows the module 5% should say why, and raising this is "
                 "one of the things it might say."),
    Constant("pins", "scripts/pin_and_size_check.py", "DECODE_EXPORTS",
             r"^DECODE_EXPORTS = (\(.*?^)\)",
             why="The decode module's panic surface. Dropping a name would "
                 "let a pack that omits it pass."),
    Constant("pins", "scripts/pin_and_size_check.py", "DECODE_ABSENT",
             r"^DECODE_ABSENT = (\(.*?\))",
             why="Names the decode bindings must not carry. Emptying the "
                 "tuple would accept a canvas export."),
    Constant("decode-graph", "scripts/decode_graph_check.py", "WASM_FEATURES",
             r"^WASM_FEATURES = (\{.*?\})",
             why="The wasm32 wgpu feature set D-27 records. A native backend "
                 "added here would no longer be trimmed."),
    Constant("decode-graph", "scripts/decode_graph_check.py",
             "NATIVE_FEATURES",
             r"^NATIVE_FEATURES = (\{.*?^})",
             why="The native backends the host resolve must keep."),
    Constant("decode-graph", "scripts/decode_graph_check.py",
             "SHIPPED_NATIVE_FEATURES",
             r"^SHIPPED_NATIVE_FEATURES = (NATIVE_FEATURES - \{\"metal\"\})$",
             why="D-33. The native backends the shipped table must keep. "
                 "Widening it back toward the full set would ship Metal "
                 "again, and the shipped-native guard beside it would not "
                 "notice a narrowing that the objc2 check still survives."),
    Constant("ci-floor", "scripts/ci_floor_check.py", "NOT_IN_FLOOR",
             r"^NOT_IN_FLOOR = (\{.*?\})$",
             why="Deviation D-04. A gate leaving the floor is a decision."),
    # The ONE declared exception to `runs_command`'s argument-vector equality,
    # and pass 7 closed the substring match, declared exactly one exception
    # and left nothing watching it. MEASURED in the S03 review's eighth pass:
    # adding a second entry for `prose_check.py` with
    # `--only-this-one-file README.md`, plus the matching CI step, left
    # `ci_floor_check.py`, the census, the unit suite and the floor probe
    # profile all at exit 0, which is byte for byte the outcome pass 7
    # measured and fixed. Same shape as `REFUSED_GROUPS` and
    # `OWNED_ACCESSORS`: a probe can only ever exercise the one entry that is
    # already declared, so it cannot see a second one arrive.
    #
    # The whole body is captured, the reason strings included. Each entry's
    # reason is the justification for a step running MORE than its gate's arm,
    # and rewording one has to force a re-read of what the exception is for,
    # which is the same trade `scripts/guards/discover.py` records for a
    # refusal's identity.
    Constant("ci-floor", "scripts/ci_floor_check.py", "PERMITTED_ADDITIONS",
             r"^PERMITTED_ADDITIONS[^=\n]*= \{(.*?)^\}",
             why="Every entry here is a CI step permitted to run more than "
                 "the gate arm it stands for. One is declared today, "
                 "`--require-prerequisites` on corpus_tests.py, and it is "
                 "strictly stronger than the arm. A second entry is how an "
                 "arbitrary argument becomes legal, and it lands in a diff "
                 "nobody reads unless this moves."),
    Constant("ledger.assert", "scripts/verify_ledger.py", "CORPUS_STATES",
             r"^CORPUS_STATES = (\{.*?\})$"),
    Constant("backlog", "scripts/backlog_check.py", "HOOK_EIDS",
             r"^HOOK_EIDS = (\[.*?\])$",
             why="HLD section 38's five Phase 1 hooks."),
    Constant("backlog", "scripts/backlog_check.py", "DECLARED_DEFECTS",
             r"^DECLARED_DEFECTS = (\{.*?\})$"),
    Constant("backlog", "scripts/backlog_check.py", "VALID_STATUS",
             r"^VALID_STATUS = (\{.*?\})$"),
    Constant("device", "ci/check-device-ownership.sh", "CREATORS",
             r"^CREATORS='(.*?)'$"),
    # The accessor shapes exist only in this grep. HLD 31 names none of them,
    # so `device.owned-accessor` has to write one of the four and narrowing
    # the four to that one left the probe green with three shapes unguarded.
    # This is the mechanism that notices, and it is why CREATORS' exposure was
    # always smaller than the accessor list's.
    Constant("device", "ci/check-device-ownership.sh", "OWNED_ACCESSORS",
             r"grep -qE 'pub fn \(([a-z_|]+)\)'",
             why="The accessor shapes that defeat section 31 without any "
                 "crate calling a creator. Four names, and a probe can only "
                 "ever write one of them."),
    # `validate-handoff`'s required fields. The completion command documents
    # the same six-field template, and recording the tuple makes a change to
    # that contract land in a diff even if a branch probe still passes.
    Constant("handoff", "scripts/sprint_workflow.py", "HANDOFF_FIELDS",
             r'^HANDOFF_FIELDS = (\(.*?^\))',
             why="The documented six-field integration handoff contract. A "
                 "field added, removed or renamed here changes what every "
                 "parallel worker must write."),
    # THE WHOLE TABLE, PARSED, and this entry stopped being a regex in the
    # S03 review's ELEVENTH pass. What it recorded before was a text slice of
    # `Cargo.toml` captured by a regex that ran from the
    # `[workspace.lints.clippy]` header to the last line beginning with a bare
    # key. Six passes tuned that capture. Their measurements are kept here
    # because they are the argument for not doing it a seventh time:
    #
    #   pass 6   the capture stopped at the first blank line, so a row after
    #            one was outside it and the digest did not move
    #   pass 9   the backtrack was unanchored, matched `f=` inside an awk
    #            snippet in a COMMENT, and ran twelve lines past the table:
    #            digest `319e61ab2cda36f4` for a prose edit with the table
    #            byte identical, which trains the next author to re-record on
    #            sight
    #   pass 10  the backtrack was anchored to the start of a line, `.` was
    #            put in the key class for the dotted row, and both halves of
    #            the mechanism were made to agree with each other
    #   pass 11  `"pedantic" = { level = "allow", priority = 1 }` appended as
    #            the LAST line of the table. `"` is not in `[\w.-]`, so the
    #            capture ended at the line above it and the row was outside
    #            the recorded value. MEASURED on a minimal workspace under the
    #            pinned 1.97.1 toolchain: cargo clippy 101 to 0, guard exit 0
    #            printing "no group row weaker than deny", census exit 0.
    #
    # Pass 10 made the two hand-rolled TOML readers agree. It did not make
    # either agree with TOML, and pass 11 walked through the gap between them.
    # So this records `lint_policy_check.workspace_lints_rows`, which is the
    # guard's own `tomllib` parse of both tables rendered as sorted
    # `table.name = <json>` rows. Every spelling of a row is the same value
    # here because it is the same value to cargo, the whole ROW is recorded
    # rather than its level so a moved `priority` moves the digest, and the
    # sort means a reordered table records the same digest, which it should:
    # order carries no meaning in TOML and `priority` is where precedence
    # lives.
    #
    # A `Cargo.toml` that does not parse records NOTHING, and the census
    # refuses a constant it cannot read. That is the third mechanism failing
    # closed on the same input as the guard, rather than recording a digest
    # over an empty table.
    Constant("lint-policy", "Cargo.toml", "workspace.lints",
             read=_workspace_lints_rows,
             why="HLD 27.1's denied lint table and every other row of both "
                 "`[workspace.lints.*]` tables, parsed with `tomllib` by the "
                 "guard's own reader. A row added, removed, renamed, "
                 "re-levelled or re-prioritised in either table moves this "
                 "digest, in any TOML spelling, because the spelling is gone "
                 "by the time the value is rendered. Six passes tuned the "
                 "regex this replaced and the seventh input walked past it."),
    # The group names that exist only in this guard. HLD 27.1 names five
    # lints and no groups, so `lint-policy.group-allow` has to write one of
    # the nine and narrowing the nine to that one would leave the probe green
    # with eight groups unguarded. Same shape as OWNED_ACCESSORS above, same
    # answer. The recorded value is the NAMES and not the explanations beside
    # them, so rewording a message does not move the digest.
    # The same shape one field over, and it was not recorded until the S03
    # review's eighth pass. `lint-policy.rustflags-allow` writes
    # `-Aclippy::pedantic`, so it can only ever exercise one of the names, and
    # MEASURED: narrowing the set to `{"-A": 1}` leaves that probe, its accept
    # twin, the census and the guard itself all at exit 0 with `--allow`, `-W`
    # and `--warn` unguarded. `REFUSED_GROUPS` sits four lines below and is
    # recorded for exactly this reason.
    Constant("lint-policy", "scripts/lint_policy_check.py", "ALLOWING_FLAGS",
             r"^ALLOWING_FLAGS = (\{.*?\})\n\n",
             why="The rustflags that lower a lint's level. Five names, and a "
                 "probe can only ever write one of them. `--force-warn` is "
                 "among them and was expected to raise: measured under the "
                 "pinned 1.97.1 toolchain it takes cargo clippy from 101 to 0 "
                 "on a crate denying cast_possible_truncation, because it "
                 "outranks the -D warnings the `clippy` gate passes."),
    Constant("lint-policy", "scripts/lint_policy_check.py", "REFUSED_GROUPS",
             r"^REFUSED_GROUPS = \{(.*?)^\}",
             why="A group allow disables every lint in the group without "
                 "naming one of them. Measured: `#![allow(clippy::pedantic)]` "
                 "takes cargo clippy from 101 to 0 on a crate that denies "
                 "cast_possible_truncation. Dropping a name here is the "
                 "widening no probe can see."),
    # F-X017 replaced two spelling-based view selectors with a type-aware
    # rule. Record both the constructor set and the whole detection path so a
    # narrowed type test, lost computed-property route, or removed constructor
    # lands as a strictness change. The executable node suite proves the
    # positive and negative semantics in the `lint` gate.
    Constant("lint-policy", "eslint.config.js", "TYPED_ARRAY_CONSTRUCTORS",
             r"^const TYPED_ARRAY_CONSTRUCTORS = new Set\(\[(.*?)^\]\);"),
    Constant("lint-policy", "eslint.config.js", "WASM_VIEW_DETECTION",
             r"^function memberName\(node\) \{(.*?)^const ocelliPlugin = \{\n"
             r"  rules: \{ \"no-wasm-memory-view\": noWasmMemoryViewRule \},\n"
             r"\};"),
    Constant("lint-policy", "eslint.config.js", "WASM_VIEW_SELF_CHECK",
             r"^function assertTheBanIsIntact\(config\) \{(.*?)^\}\n\n"
             r"^const config = tseslint\.config\("),
    # The syntax half remains for a buffer alias, whose ArrayBuffer type no
    # longer carries its wasm-memory provenance.
    Constant("lint-policy", "eslint.config.js", "NO_CACHED_WASM_MEMORY_ALIAS",
             r"^const NO_CACHED_WASM_MEMORY_ALIAS = \{\n  selector:\n"
             r"(.*?)\n  message"),
    Constant("lint-policy", "eslint.config.js", "LINEAR_MEMORY_ALLOWANCE",
             r'files: (\["packages/core/src/bulk\.ts".*?\])',
             why="HLD 17.2 says two functions. F-005 widened this from one "
                 "file to two, and a third is not granted."),
    Constant("lint-policy", "bin/ocelli.sh", "WASM_VIEW_TEST_REGISTRATION",
             r"^    lint\)(.*?) ;;$",
             why="The type-aware semantic probes need ignored node_modules "
                 "and therefore run in the lint gate rather than a disposable "
                 "catalogue sandbox. Removing their node command must move a "
                 "recorded strictness value."),
    Constant("nostd", "scripts/no_std_check.py", "EXPECTED_NO_STD_CRATES",
             r"^EXPECTED_NO_STD_CRATES = (frozenset\(\{.*?^\}\))",
             why="Deviation D-09's explicit crate set. Direct comparison "
                 "catches a source attribute entering or leaving it, and this "
                 "digest makes a deliberate posture change visible."),
    # F-218. Widening PROOFS would accept a proof name the packages gate
    # does not run.
    Constant("advisories", "scripts/advisory_check.py", "REFUSED",
             r"^REFUSED = (\(.*?\))$",
             why="High and critical fail. Membership, not alphabetical "
                 "order, because critical sorts before high."),
    Constant("advisories", "scripts/advisory_check.py", "KNOWN",
             r"^KNOWN = (\(.*?\))$",
             why="The five severities npm uses. A severity outside this "
                 "tuple fails closed."),
    Constant("advisories", "scripts/advisory_check.py", "FIELDS",
             r"^FIELDS = (\(.*?\))\n",
             why="The fields an advisory exception must carry. Dropping one "
                 "lets an approval through with no reason."),
    Constant("advisories", "scripts/advisory_check.py", "SCOPES",
             r"^SCOPES = (\(.*?\))$",
             why="The only scope an advisory exception may name. dev-only "
                 "would accept a package the published runtime installs."),
    Constant("advisories", "scripts/advisory_check.py", "PROOFS",
             r"^PROOFS = (\(.*?\))$",
             why="The proof names the packages gate runs. Widening this "
                 "tuple would accept a proof that gate does not run."),
)


DEFECTS = {}
