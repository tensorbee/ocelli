#!/usr/bin/env python3
"""The npm packaging and publish pipeline. Story E1.3.

`tsc --build` proves the TypeScript compiles. It proves nothing about what a
consumer receives, and the gap between those two is where packaging defects
live. Every check here is about the second thing.

## The defect this exists for

A package whose `exports` map names a path the tarball does not contain
installs cleanly and fails at the consumer's first import. `npm publish` does
not catch it, `tsc --build` does not catch it, and the repository's own path
mapping hides it, because inside the workspace `@ocelli/core` resolves through
a symlink to `src/` and never consults the tarball at all.

So the tarballs are built, installed OUTSIDE the workspace, and imported.

## Why there is no bundler

`@ocelli/core` emits ESM with declarations through `tsc --build`. Its
document codec is a generated, embedded Wasm module, so the packed tarball
carries no dcmjs runtime dependency and a consumer resolves nothing extra.
A bundler would add a tool in the path and change what the tarball is.
`AGENTS.md` asks whether a construct reduces the cases a reader must
consider or increases the places they must look, and it increases them.

What the story needed from "bundling" is that a consumer's resolver handles the
published tarball. That is a property of the tarball, not of a build step here,
and it is what the consumer proof below actually measures.

Usage:
  python3 scripts/package_check.py
  python3 scripts/package_check.py --no-publish-dry-run   # skip the registry
"""

from __future__ import annotations

import argparse
import base64
from contextlib import nullcontext
import gzip
import hashlib
import json
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib
from pathlib import Path

import advisory_check
import audit_locks

ROOT = Path(__file__).resolve().parent.parent
PACKAGES = ["core", "react", "wasm"]
PUBLIC_NPM = ["--registry=https://registry.npmjs.org/",
              "--@ocelli:registry=https://registry.npmjs.org/"]

# Present in the tarball or the package is not publishable. The two licence
# files matter as much as the code: the manifest says "MIT OR Apache-2.0" and a
# tarball that carries neither text makes that a claim rather than a grant.
REQUIRED = ["package.json", "README.md", "LICENSE-MIT", "LICENSE-APACHE",
            "NOTICE"]

# Never in the tarball. `src` and the build info are noise a consumer pays to
# download, and `.tsbuildinfo` additionally leaks absolute paths from the
# machine that built it.
FORBIDDEN_PREFIXES = ["src/", "node_modules/"]
FORBIDDEN_SUFFIXES = [".tsbuildinfo"]

# F-330. The packed Core carries an embedded document module, so no packed
# runtime file and no runtime dependency field may name the retired dcmjs
# provider or the adm-zip dependency only dcmjs pulled in. dcmjs stays in
# devDependencies for the legacy interoperability tests.
FORBIDDEN_PACKED_DEPENDENCIES = ("dcmjs", "adm-zip")

# The module package, F-237. Its tarball carries both wasm-pack outputs, and
# the identity that says which HEAD they were built from. docs/RELEASE.md
# item 6 refuses a module that is not the one its HEAD builds, so the tarball
# is refused when a module or its glue is missing and when the build id is
# absent, stale, or disagrees with the bytes beside it.
MODULE_PACKAGE = "wasm"
MODULE_REQUIRED = (
    "dist/ocelli_wasm.js",
    "dist/ocelli_wasm_bg.wasm",
    "dist/decode/ocelli_wasm.js",
    "dist/decode/ocelli_wasm_bg.wasm",
)
# F-300 AC14. The core package carries the two stack workers and the two
# modules their callers import, with declarations, so a page that installs
# the tarballs can start them without writing a worker of its own.
CORE_PACKAGE = "core"
CORE_REQUIRED = tuple(
    f"dist/{stem}{suffix}"
    for stem in ("stack-decode.worker", "stack-render.worker",
                 "frame-facts", "stack-workers")
    for suffix in (".js", ".d.ts"))
PACKAGE_REQUIRED = {MODULE_PACKAGE: MODULE_REQUIRED,
                    CORE_PACKAGE: CORE_REQUIRED}
# F-330. Core embeds a release wasm module in a JavaScript file, so it has no
# standalone `.wasm` for `check_tarball` to notice. The compiled dependency
# notices travel with it anyway, exactly as they do for @ocelli/wasm.
CORE_NOTICES = ("THIRD_PARTY_LICENSES", "THIRD_PARTY_NOTICES")
# The generated file names the wasm bytes as one base64 constant. The
# package gate decodes it and compares the bytes to the release build, then
# prints the raw and gzip measurements that the separate size record keeps.
DOCUMENT_MODULE_PATH = "dist/generated/document-wasm.js"
DOCUMENT_WASM_CONST = re.compile(
    r'const DOCUMENT_WASM_BASE64 = "([A-Za-z0-9+/=]+)";')
DOCUMENT_BUILT = (ROOT / "crates" / "ocelli-wasm" / "pkg-document"
                  / "ocelli_wasm_bg.wasm")
BUILD_ID_PATH = "dist/build-id.json"
BUILD_ID_MODULES = ("dist/ocelli_wasm_bg.wasm",
                    "dist/decode/ocelli_wasm_bg.wasm")


def _is_test_artifact(path: str) -> bool:
    """True when a packed path is a compiled test.

    The marker sits in the basename as `.test.` or `.spec.`, so `.js`,
    `.js.map`, `.d.ts` and `.d.ts.map` match alike. A `__tests__` path
    segment matches too. The substring `test` does not, so `latest.js`
    and `contest.d.ts` are library names.
    """
    segments = path.split("/")
    if "__tests__" in segments:
        return True
    base = segments[-1]
    return ".test." in base or ".spec." in base


def run(cmd: list[str], cwd: Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(cmd, cwd=cwd, capture_output=True, text=True)


def workspace_version() -> str:
    """The Rust workspace version. One number across both toolchains."""
    for line in (ROOT / "Cargo.toml").read_text().splitlines():
        stripped = line.strip()
        if stripped.startswith("version =") and '"' in stripped:
            return stripped.split('"')[1]
    raise RuntimeError("Cargo.toml [workspace.package] has no version")


def tarball_paths(directory: Path) -> tuple[Path, list[str]]:
    """Build the real tarball and list what is inside it."""
    result = run(["npm", "pack", "--pack-destination", str(directory)],
                 ROOT / "packages" / directory.name)
    if result.returncode != 0:
        raise RuntimeError(f"npm pack failed:\n{result.stderr.strip()}")
    tarballs = list(directory.glob("*.tgz"))
    if len(tarballs) != 1:
        raise RuntimeError(f"expected one tarball in {directory}, "
                           f"found {len(tarballs)}")
    with tarfile.open(tarballs[0]) as archive:
        # Every path inside an npm tarball is prefixed with "package/".
        names = [n.removeprefix("package/") for n in archive.getnames()
                 if n != "package"]
    return tarballs[0], names


def check_manifest(name: str, manifest: dict, version: str) -> list[str]:
    problems = []
    if manifest.get("version") != version:
        problems.append(
            f"@ocelli/{name} is version {manifest.get('version')!r} and the "
            f"Rust workspace is {version!r}. docs/RELEASE.md says the crates "
            f"and the packages version together and that a skew between them "
            f"is not a supported configuration.")

    dependency = manifest.get("dependencies", {}).get("@ocelli/core")
    if name == "react":
        if dependency != version:
            problems.append(
                f"@ocelli/react depends on @ocelli/core {dependency!r}, which "
                f"is not the version @ocelli/core publishes, {version!r}. "
                f"That resolves to whatever the registry has.")

    # F-237. The shell does not import the module itself, loadCore leaves the
    # initialiser to the caller, so the module is a peer dependency and not a
    # runtime one. The exact version is the same rule the react dependency
    # carries: a range resolves to whatever the registry has.
    peer = manifest.get("peerDependencies", {}).get("@ocelli/wasm")
    if name == "core" and peer != version:
        problems.append(
            f"@ocelli/core peer-depends on @ocelli/wasm {peer!r}, which is "
            f"not the version @ocelli/wasm publishes, {version!r}. A "
            f"released shell and its module are one version or the pairing "
            f"is not a supported configuration.")

    if name == "core":
        for field in ("dependencies", "optionalDependencies", "peerDependencies"):
            declared = manifest.get(field, {})
            if not isinstance(declared, dict):
                continue
            for dependency in FORBIDDEN_PACKED_DEPENDENCIES:
                if dependency in declared:
                    problems.append(
                        f"@ocelli/core declares {dependency!r} under {field}. "
                        f"F-330 embeds the document codec in the packed Core, "
                        f"so the retired provider and its dependency graph "
                        f"must not be a runtime dependency.")
    return problems


def check_tarball(name: str, manifest: dict, names: list[str]) -> list[str]:
    problems = []
    present = set(names)

    for required in REQUIRED:
        if required not in present:
            problems.append(f"@ocelli/{name} tarball has no {required}")

    for required in PACKAGE_REQUIRED.get(name, ()):
        if required not in present:
            problems.append(f"@ocelli/{name} tarball has no {required}")

    for path in names:
        for prefix in FORBIDDEN_PREFIXES:
            if path.startswith(prefix):
                problems.append(
                    f"@ocelli/{name} tarball carries {path}, which a consumer "
                    f"downloads and never uses")
        for suffix in FORBIDDEN_SUFFIXES:
            if path.endswith(suffix):
                problems.append(
                    f"@ocelli/{name} tarball carries {path}. It is build "
                    f"state, and it embeds absolute paths from the machine "
                    f"that produced it")
        if _is_test_artifact(path):
            problems.append(
                f"@ocelli/{name} tarball carries {path}, which is a "
                f"test file")

    # THE CHECK THIS FILE EXISTS FOR. Every path the manifest advertises has to
    # be in the tarball. npm does not verify this and a consumer finds out at
    # their first import.
    advertised: list[tuple[str, str]] = []
    for field in ("main", "types", "module"):
        if field in manifest:
            advertised.append((field, manifest[field]))

    def walk(node, trail: str) -> None:
        if isinstance(node, str):
            advertised.append((trail, node))
        elif isinstance(node, dict):
            for key, value in node.items():
                walk(value, f"{trail}.{key}")

    walk(manifest.get("exports", {}), "exports")

    for field, target in advertised:
        relative = target.removeprefix("./")
        if relative not in present:
            problems.append(
                f"@ocelli/{name} advertises {field} = {target!r} and the "
                f"tarball has no {relative}. This installs cleanly and fails "
                f"at the consumer's first import.")

    # A wasm file is the shipped module, so the notices travel with it.
    # A tarball that carries no wasm file is not asked for them.
    wasm = [path for path in names if path.endswith(".wasm")]
    if wasm:
        for required in ("THIRD_PARTY_LICENSES", "THIRD_PARTY_NOTICES"):
            if required not in present:
                problems.append(
                    f"@ocelli/{name} tarball carries {wasm[0]} and has no "
                    f"{required}")
    # F-330. Core embeds the module in JavaScript, so the file-name test
    # above sees no `.wasm`. The notices still travel with the bytes.
    if name == CORE_PACKAGE and DOCUMENT_MODULE_PATH in present:
        for required in CORE_NOTICES:
            if required not in present:
                problems.append(
                    f"@ocelli/{name} tarball embeds {DOCUMENT_MODULE_PATH} "
                    f"and has no {required}")
    return problems


def embedded_document_problems(tarball: Path) -> list[str]:
    """The packed Core embeds exactly the release document module.

    The generated file is built from `pkg-document`, so a stale dist, a
    hand-edited base64 string or a different build is refused here. The
    decoded bytes are compared to the module the prepack build just wrote,
    and the raw and gzip measurements are printed. The separate
    `ci/wasm-document-size.json` record carries the ceilings.
    """
    if not DOCUMENT_BUILT.is_file():
        return ["the release document module is absent. Run "
                "bin/ocelli.sh wasm-document before packing."]
    try:
        with tarfile.open(tarball) as archive:
            member = archive.extractfile(f"package/{DOCUMENT_MODULE_PATH}")
            text = member.read().decode("utf-8") if member is not None else ""
    except (OSError, tarfile.TarError, UnicodeDecodeError) as error:
        return [f"the packed Core document module could not be read: {error}"]
    match = DOCUMENT_WASM_CONST.search(text)
    if match is None:
        return [f"{DOCUMENT_MODULE_PATH} carries no DOCUMENT_WASM_BASE64 "
                f"constant, so the packed Core has no document module."]
    try:
        embedded = base64.b64decode(match.group(1), validate=True)
    except ValueError as error:
        return [f"{DOCUMENT_MODULE_PATH} carries invalid base64: {error}"]
    built = DOCUMENT_BUILT.read_bytes()
    if embedded != built:
        return [f"{DOCUMENT_MODULE_PATH} embeds {len(embedded):,} bytes "
                f"that are not the {len(built):,} bytes of the release "
                f"document module. Rebuild Core with prepack before packing."]
    raw = len(built)
    compressed = len(gzip.compress(built, compresslevel=9, mtime=0))
    print(f"OK: packed Core embeds the release document module, "
          f"{raw:,} bytes raw, {compressed:,} bytes gzip at level 9")
    return []


def wasm_identity_problems(build_id_bytes: bytes | None,
                           files: dict[str, bytes],
                           head: str, tree: str, version: str) -> list[str]:
    """The build identity of the shipped modules, against this HEAD and index.

    dist/build-id.json records the package version, whether the working tree
    had unstaged tracked changes when the two modules were built, the git SHA
    of that HEAD, the git write-tree of the staged index, and each module's
    SHA-256 digest. docs/RELEASE.md item 6 refuses a module that is not the
    one its HEAD builds: a SHA from another tree is a stale artefact, a build
    over uncommitted changes names a SHA its bytes do not come from, a tree
    that is not the index this pack staged from is an identity written
    elsewhere, and a digest that disagrees with the tarball's own bytes is an
    identity written without a rebuild. `files` maps tarball paths to their
    bytes for the build id and both modules, `head` is the git SHA this check
    runs at, `tree` is the git write-tree of the index it runs at, and
    `build_id_bytes` is the raw build id file, or None when the tarball
    carries none.
    """
    if build_id_bytes is None:
        return [f"@ocelli/wasm tarball carries no {BUILD_ID_PATH}, so nothing "
                f"says which HEAD its modules were built from. docs/"
                f"RELEASE.md item 6 refuses a module without its build "
                f"identity."]
    try:
        build_id = json.loads(build_id_bytes)
    except (json.JSONDecodeError, UnicodeDecodeError) as error:
        return [f"@ocelli/wasm {BUILD_ID_PATH} does not parse to a build id "
                f"object: {error}"]
    if not isinstance(build_id, dict):
        return [f"@ocelli/wasm {BUILD_ID_PATH} does not parse to a build id "
                f"object"]
    problems = []
    recorded_version = build_id.get("version")
    if recorded_version != version:
        problems.append(
            f"@ocelli/wasm build id records version {recorded_version!r}, "
            f"not the workspace version {version!r}")
    if build_id.get("dirty") is not False:
        problems.append(
            f"@ocelli/wasm build id does not record a tree without unstaged "
            f"tracked changes: dirty is {build_id.get('dirty')!r}. The "
            f"modules are built from the working tree, so unstaged changes "
            f"are in the bytes and in neither recorded name. Rebuild from a "
            f"clean tree, then pack again.")
    recorded_sha = build_id.get("git_sha")
    if recorded_sha != head:
        problems.append(
            f"@ocelli/wasm build id records git SHA {recorded_sha!r} and "
            f"this HEAD is {head!r}. The module is a stale artefact from "
            f"another tree. Rebuild with bin/ocelli.sh wasm and "
            f"bin/ocelli.sh wasm-decode, then pack again.")
    recorded_tree = build_id.get("tree")
    if recorded_tree != tree:
        problems.append(
            f"@ocelli/wasm build id records tree {recorded_tree!r} and this "
            f"index's git write-tree is {tree!r}. The build id must name the "
            f"index the pack staged from. Rebuild with bin/ocelli.sh wasm "
            f"and bin/ocelli.sh wasm-decode, then pack again.")
    modules = build_id.get("modules")
    if not isinstance(modules, dict):
        problems.append(
            "@ocelli/wasm build id records no modules object with digests")
        modules = {}
    for name in BUILD_ID_MODULES:
        data = files.get(name)
        if data is None:
            problems.append(
                f"@ocelli/wasm tarball has no {name}, which its build id and "
                f"exports name")
            continue
        digest = hashlib.sha256(data).hexdigest()
        if modules.get(name) != digest:
            problems.append(
                f"@ocelli/wasm build id records digest "
                f"{modules.get(name)!r} for {name} and the tarball's bytes "
                f"hash to {digest}. The identity was written without a "
                f"rebuild.")
    return problems


def wasm_identity_from_tarball(tarball: Path, version: str, *,
                               revision: str | None = None) -> list[str]:
    """Read the build id and the module bytes out of the packed tarball."""
    wanted = {BUILD_ID_PATH, *BUILD_ID_MODULES}
    files: dict[str, bytes] = {}
    build_id_bytes = None
    with tarfile.open(tarball) as archive:
        for member in archive.getmembers():
            name = member.name.removeprefix("package/")
            if name in wanted:
                extracted = archive.extractfile(member)
                if extracted is not None:
                    files[name] = extracted.read()
    if BUILD_ID_PATH in files:
        build_id_bytes = files.pop(BUILD_ID_PATH)
    head = run(["git", "rev-parse", f"{revision}^{{commit}}" if revision else "HEAD"], ROOT)
    if head.returncode != 0:
        return ["cannot read the git HEAD to check the module's build id "
                f"against: {head.stderr.strip()}"]
    tree = run(["git", "rev-parse", f"{revision}^{{tree}}"] if revision
               else ["git", "write-tree"], ROOT)
    if tree.returncode != 0:
        return ["cannot read the git write-tree of the index to check the "
                f"module's build id against: {tree.stderr.strip()}"]
    return wasm_identity_problems(build_id_bytes, files, head.stdout.strip(),
                                  tree.stdout.strip(), version)


def _inside_package(path: str, name: str) -> bool:
    """True when `path` is a file of the named installed package."""
    normalised = path.replace("\\", "/")
    marker = f"node_modules/{name}/"
    return marker in normalised or normalised.endswith(f"node_modules/{name}")


def _unreachable_rows() -> list[dict]:
    path = ROOT / "ci" / "advisories.toml"
    if not path.is_file():
        return []
    data = tomllib.loads(path.read_text(encoding="utf-8"))
    rows = data.get("exception", [])
    if not isinstance(rows, list):
        return []
    return [row for row in rows if isinstance(row, dict)
            and advisory_check.scope_is_unreachable(row.get("scope"))]


def consumer_version_problems(rows: list[dict], consumer_lock: dict) -> list[str]:
    """The consumer lock must resolve each unreachable row's version."""
    problems: list[str] = []
    packages = consumer_lock.get("packages", {})
    if not isinstance(packages, dict):
        packages = {}
    for row in rows:
        if not isinstance(row, dict):
            continue
        if not advisory_check.scope_is_unreachable(row.get("scope")):
            continue
        name = str(row.get("package", "")).strip()
        wanted = str(row.get("version", "")).strip()
        if not name or not wanted:
            continue
        found: set[str] = set()
        for key, entry in packages.items():
            if not isinstance(entry, dict):
                continue
            path_name = ""
            if isinstance(key, str) and "node_modules/" in key:
                path_name = key.rsplit("node_modules/", 1)[1]
            if path_name == name or entry.get("name") == name:
                version = entry.get("version")
                if isinstance(version, str) and version:
                    found.add(version)
        if found != {wanted}:
            got = ", ".join(sorted(found)) if found else "nothing"
            problems.append(f"the consumer resolves {name} at {got} and the exception records {wanted}")
    return problems


def resolved_package_problems(resolved: list[str], names: set[str]) -> list[str]:
    """A resolved URL under an unreachable package means the import loaded it."""
    problems: list[str] = []
    seen: set[tuple[str, str]] = set()
    for url in resolved:
        for name in sorted(names):
            marker = f"/node_modules/{name}/"
            if marker in url or url.endswith(f"/node_modules/{name}"):
                key = (url, name)
                if key in seen:
                    continue
                seen.add(key)
                problems.append(f"{url} loads an unreachable package {name}")
    return problems


def _specifier_pattern(name: str) -> re.Pattern[str]:
    """A module specifier for `name`, in any quote, with or without a subpath.

    The three quote styles are `"`, `'` and backticks. The body is the bare
    package name, that name plus a subpath, a relative path into
    `node_modules/<name>`, or one or more `../` segments followed by the
    package name (`../<name>` and `../../<name>`). A mention that is not a
    specifier does not match.
    """
    escaped = re.escape(name)
    return re.compile(
        r"""(?P<q>["'`])"""
        r"""(?:(?:\./|\.\./)+node_modules/|(?:\.\./)+)?"""
        rf"""{escaped}(?:/[^"'`]*)?"""
        r"""(?P=q)"""
    )


def specifier_problems(files: dict[str, str], names: set[str]) -> list[str]:
    """A module specifier for an unreachable package in another package's script.

    The package's own files are skipped. A bundler reaches a dependency by
    naming it as a specifier, which is the check a resolve hook cannot make
    because the bundler never runs the module.
    """
    problems: list[str] = []
    patterns = {name: _specifier_pattern(name) for name in sorted(names)}
    for path, text in files.items():
        for name, pattern in patterns.items():
            if _inside_package(path, name):
                continue
            if pattern.search(text):
                problems.append(f"{path} names an unreachable package {name}")
    return problems


def _script_texts(consumer: Path, names: set[str]) -> dict[str, str]:
    root = consumer / "node_modules"
    files: dict[str, str] = {}
    if not root.is_dir():
        return files
    for path in root.rglob("*"):
        if not path.is_file() or path.suffix not in {".js", ".mjs", ".cjs"}:
            continue
        relative = path.relative_to(consumer).as_posix()
        if any(_inside_package(relative, name) for name in names):
            continue
        files[relative] = path.read_text(encoding="utf-8", errors="replace")
    return files


# Node 24's `module.registerHooks` records both ESM and CommonJS resolution.
# `module.register` installs an asynchronous ESM loader hook and does not see
# a `require` made through `createRequire`. The root package.json has no
# `engines` field. CI pins node 24.
TRACE_REGISTER = """\
import { registerHooks } from "node:module";
import { appendFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const trace = fileURLToPath(new URL("./trace-urls.txt", import.meta.url));

registerHooks({
  resolve(specifier, context, nextResolve) {
    const resolved = nextResolve(specifier, context);
    appendFileSync(trace, resolved.url + "\\n");
    return resolved;
  },
});
"""


def packed_specifier_problems(tarball: Path, names: set[str]) -> list[str]:
    """No packed runtime file may name a retired dependency.

    The check reads the tarball's own bytes, so a generated file or a
    stale build cannot hide a specifier behind the workspace path mapping.
    `package.json` dependency fields are checked by `check_manifest`.
    """
    files: dict[str, str] = {}
    with tarfile.open(tarball) as archive:
        for member in archive.getmembers():
            path = member.name.removeprefix("package/")
            if not member.isfile() or not path.endswith(
                    (".js", ".mjs", ".cjs", ".d.ts")):
                continue
            extracted = archive.extractfile(member)
            if extracted is not None:
                files[path] = extracted.read().decode("utf-8", errors="replace")
    return specifier_problems(files, names)


def forbidden_trace_problems(resolved: list[str]) -> list[str]:
    """No consumer resolve may reach the retired provider or adm-zip."""
    problems: list[str] = []
    for url in resolved:
        for name in FORBIDDEN_PACKED_DEPENDENCIES:
            marker = f"/node_modules/{name}/"
            if marker in url or url.endswith(f"/node_modules/{name}"):
                problems.append(
                    f"{url} reaches the retired runtime dependency {name}")
    return problems


def smoke_wiring_problems(smoke: str, hook: str) -> list[str]:
    """The smoke must exercise the document API and the hook must register.

    A trace a test writes can name a forbidden package without the smoke
    ever loading it. The document calls are the proof that the embedded
    Wasm codec runs from the packed tarball, not just that it imports.
    """
    problems: list[str] = []
    required = (
        "writeTid1500(",
        "readTid1500(",
        "writeTid1500Groups(",
        "readTid1500Groups(",
        "writeKeyObject(",
        "readKeyObject(",
        "writeKeyObjects(",
        "readKeyObjects(",
        "writeSecondaryCapture(",
        "readSecondaryCapture(",
        "writeRenderedSecondaryCapture(",
    )
    for call in required:
        if call not in smoke:
            problems.append(f"the smoke script does not call {call[:-1]}")
    if 'createRequire(import.meta.url)("dcmjs")' in smoke:
        problems.append("the smoke script still requires dcmjs")
    if "registerHooks(" not in hook:
        problems.append("the resolve hook does not use registerHooks")
    return problems


# F-237, review S3. The gate cannot tell the render module from the decode
# module by the exports both share. Both carry init, ocelli_version and the
# panic surface, and the build id hashes whatever was staged, so a staging
# edit that swaps the two copies passed every check until the consumer proof
# pinned a render-only export. apply_commands is compiled only with the
# render-worker feature, in crates/ocelli-wasm/src/session.rs's bind module,
# which the decode-worker build does not compile.
RENDER_ONLY_EXPORT = "apply_commands"

# The consumer installs the module at the same version as the shell and
# loads it through loadCore, the public path a real consumer takes. The bytes
# come from the installed tarball through import.meta.resolve, never from a
# repository path, because node cannot fetch a file URL and the installed
# module is the thing under test. The decode module is the second artefact in
# the same package and is initialised directly: loadCore latches once per
# realm, and the decode pool builds its own instances. Both modules report
# ocelli_version() and it must equal the VERSION string the shell exports,
# which is the one version a released pairing ships. The namespace imports
# are there so the proof can tell the two modules apart: the root entry must
# export apply_commands, the render-only export, and ./decode must not carry
# it.
#
# F-330. The same smoke run calls every public document operation on the
# packed tarball. That proves the generated document module is in the
# tarball and runs, not just that the package imports. The document codec is
# embedded in Core, so no dcmjs require and no import-map entry remain.
SMOKE_SCRIPT = (
    'import { readFileSync } from "node:fs";\n'
    'import init, * as wasm from "@ocelli/wasm";\n'
    'import initDecode, * as decode from "@ocelli/wasm/decode";\n'
    'const { VERSION, coreAvailable, writeFrame, readEvent, loadCore,\n'
    '  writeTid1500, readTid1500, writeTid1500Groups, readTid1500Groups,\n'
    '  writeKeyObject, readKeyObject, writeKeyObjects, readKeyObjects,\n'
    '  writeSecondaryCapture, readSecondaryCapture,\n'
    '  writeRenderedSecondaryCapture } = await import("@ocelli/core");\n'
    'if (typeof VERSION !== "string") { throw new Error("VERSION"); }\n'
    'if (coreAvailable() !== false) { throw new Error("coreAvailable"); }\n'
    'if (typeof writeFrame !== "function") { throw new Error("writeFrame"); }\n'
    'if (typeof readEvent !== "function") { throw new Error("readEvent"); }\n'
    'const concept = { scheme: "SCT", value: "410668003", meaning: "Length" };\n'
    'const num = { relationship: null, valueType: "NUM", concept, number: 1, unit: "mm", children: [] };\n'
    'const tidSource = { study: "1.2.3.4.5", series: "1.2.3.4.6", sopClass: "1.2.840.10008.5.1.4.1.1.2", sopInstance: "1.2.3.4.7" };\n'
    'const tid = writeTid1500([num], tidSource);\n'
    'if (!(tid instanceof Uint8Array)) { throw new Error("writeTid1500"); }\n'
    'const tidRead = readTid1500(tid);\n'
    'if (!Array.isArray(tidRead) || tidRead.length !== 1) { throw new Error("readTid1500"); }\n'
    'const childNum = { relationship: "CONTAINS", valueType: "NUM", concept, number: 1, unit: "mm", children: [] };\n'
    'const group = { relationship: null, valueType: "CONTAINER", concept: { scheme: "DCM", value: "125007", meaning: "Measurement Group" }, children: [childNum] };\n'
    'const report = { study: "1.2.3.4.5", patientName: "Synthetic^Phantom", patientId: "SYNTH-1", studyDate: "20240102", studyTime: "101500", accession: "ACC1", contentDate: "20261108", contentTime: "093000", evidence: [{ series: "1.2.3.4.6", sopClass: "1.2.840.10008.5.1.4.1.1.2", sopInstance: "1.2.3.4.7" }], predecessors: [] };\n'
    'const groups = writeTid1500Groups([group], report);\n'
    'if (!(groups instanceof Uint8Array)) { throw new Error("writeTid1500Groups"); }\n'
    'const groupsRead = readTid1500Groups(groups);\n'
    'if (!groupsRead || groupsRead.groups.length !== 1) { throw new Error("readTid1500Groups"); }\n'
    'const ko = writeKeyObject({ title: "Key", study: "2.25.1", series: "2.25.2", instance: "2.25.3", referencedClass: "1.2.840.10008.5.1.4.1.1.2", referencedInstance: "1.2.3.4.7" });\n'
    'if (!(ko instanceof Uint8Array)) { throw new Error("writeKeyObject"); }\n'
    'const koRead = readKeyObject(ko);\n'
    'if (!koRead || koRead.title !== "Key") { throw new Error("readKeyObject"); }\n'
    'const kos = writeKeyObjects([{ sopClass: "1.2.840.10008.5.1.4.1.1.2", sopInstance: "1.2.3.4.7" }], report);\n'
    'if (!(kos instanceof Uint8Array)) { throw new Error("writeKeyObjects"); }\n'
    'const kosRead = readKeyObjects(kos);\n'
    'if (!kosRead || kosRead.references.length !== 1) { throw new Error("readKeyObjects"); }\n'
    'const sc = writeSecondaryCapture({ study: "2.25.1", series: "2.25.2", instance: "2.25.3", columns: 2, rows: 2, pixels: new Uint8Array([0, 1, 2, 3]) });\n'
    'if (!(sc instanceof Uint8Array)) { throw new Error("writeSecondaryCapture"); }\n'
    'const scRead = readSecondaryCapture(sc);\n'
    'if (!scRead || scRead.columns !== 2 || scRead.rows !== 2) { throw new Error("readSecondaryCapture"); }\n'
    'const rsc = writeRenderedSecondaryCapture({ sourceStudy: "2.25.10", sources: [{ series: "2.25.11", sopClass: "1.2.840.10008.5.1.4.1.1.2", instance: "2.25.12" }], series: "2.25.13", instance: "2.25.14", columns: 1, rows: 1, format: "RGB", pixels: new Uint8Array([1, 2, 3]), identity: {} });\n'
    'if (!(rsc instanceof Uint8Array)) { throw new Error("writeRenderedSecondaryCapture"); }\n'
    'const glue = import.meta.resolve("@ocelli/wasm");\n'
    'const decodeGlue = import.meta.resolve("@ocelli/wasm/decode");\n'
    'await loadCore(() => init({ module_or_path: readFileSync(new URL("ocelli_wasm_bg.wasm", glue)) }));\n'
    'if (coreAvailable() !== true) { throw new Error("coreAvailable after loadCore"); }\n'
    'if (typeof wasm.apply_commands !== "function") { throw new Error("render module: apply_commands"); }\n'
    'if (wasm.ocelli_version() !== VERSION) { throw new Error("ocelli_version"); }\n'
    'await initDecode({ module_or_path: readFileSync(new URL("ocelli_wasm_bg.wasm", decodeGlue)) });\n'
    'if (typeof decode.apply_commands !== "undefined") { throw new Error("decode module carries the render surface"); }\n'
    'if (decode.ocelli_version() !== VERSION) { throw new Error("decode ocelli_version"); }\n'
    'console.log("ok", VERSION);\n'
)


# The type half of the same proof, under both resolutions. The root entry
# must carry the render-only export as a real member and ./decode must not,
# so a swapped staging fails tsc under bundler and node16 alike. The
# ts-expect-error is load-bearing in both directions: a decode module that
# grew the export leaves the directive unused, which is its own error.
CHECK_TS = (
    'import { VERSION, coreAvailable, writeFrame, readEvent } '
    'from "@ocelli/core";\n'
    'import { writeTid1500, readTid1500, writeTid1500Groups, '
    'readTid1500Groups, writeKeyObject, readKeyObject, writeKeyObjects, '
    'readKeyObjects, writeSecondaryCapture, readSecondaryCapture, '
    'writeRenderedSecondaryCapture } from "@ocelli/core";\n'
    'import type { BulkSink, ContentItem, DocumentReference, '
    'KeyObjectDocument, KeyObjectRequest, KeyObjects, KeyReference, '
    'OcelliEvent, RenderedSecondaryCapture, ReportSource, '
    'SecondaryCaptureImage, SecondaryCaptureRequest, TidGroups, TidSource, '
    'WasmMemory } from "@ocelli/core";\n'
    'import { OcelliViewport } from "@ocelli/react";\n'
    'import init from "@ocelli/wasm";\n'
    'import { ocelli_version } from "@ocelli/wasm";\n'
    'import initDecode from "@ocelli/wasm/decode";\n'
    'import * as wasmSurface from "@ocelli/wasm";\n'
    'import * as decodeSurface from "@ocelli/wasm/decode";\n'
    'export const version: string = VERSION;\n'
    'export const available: boolean = coreAvailable();\n'
    'export const component = OcelliViewport;\n'
    'export const boot = init;\n'
    'export const bootDecode = initDecode;\n'
    'export const moduleVersion: () => string = ocelli_version;\n'
    'export const renderSurface: unknown = wasmSurface.apply_commands;\n'
    '// @ts-expect-error the decode module is built with no renderer and '
    'carries no render surface\n'
    'export const decodeRenderSurface: unknown = '
    'decodeSurface.apply_commands;\n'
    'export const write: (w: WasmMemory, s: BulkSink, b: Uint8Array, '
    'm: unknown) => void = writeFrame;\n'
    'export const read: (v: DataView, o: number) => OcelliEvent '
    '= readEvent;\n'
    'export const tidWrite: (items: readonly ContentItem[], source: '
    'TidSource) => Uint8Array | null = writeTid1500;\n'
    'export const tidRead: (bytes: Uint8Array | ArrayBuffer) => '
    'readonly ContentItem[] | null = readTid1500;\n'
    'export const tidGroupsWrite: (groups: readonly ContentItem[], '
    'source: ReportSource) => Uint8Array | null = writeTid1500Groups;\n'
    'export const tidGroupsRead: (bytes: Uint8Array | ArrayBuffer) => '
    'TidGroups | null = readTid1500Groups;\n'
    'export const koWrite: (request: KeyObjectRequest) => Uint8Array | '
    'null = writeKeyObject;\n'
    'export const koRead: (bytes: Uint8Array | ArrayBuffer) => '
    'KeyObjectDocument | null = readKeyObject;\n'
    'export const kosWrite: (references: readonly KeyReference[], source: '
    'ReportSource) => Uint8Array | null = writeKeyObjects;\n'
    'export const kosRead: (bytes: Uint8Array | ArrayBuffer) => '
    'KeyObjects | null = readKeyObjects;\n'
    'export const scWrite: (request: SecondaryCaptureRequest) => '
    'Uint8Array | null = writeSecondaryCapture;\n'
    'export const scRead: (bytes: Uint8Array | ArrayBuffer) => '
    'SecondaryCaptureImage | null = readSecondaryCapture;\n'
    'export const rscWrite: (capture: RenderedSecondaryCapture) => '
    'Uint8Array | null = writeRenderedSecondaryCapture;\n'
)


def module_surface_problems(smoke: str, check: str) -> list[str]:
    """The consumer proof must tell the render module from the decode module.

    Both modules export init and ocelli_version, so a proof written against
    those alone accepts a tarball whose root entry is the decode module, and
    that is exactly what a staging edit that swaps the two copies ships.
    `smoke` is the runtime proof's text and `check` the type check's. Each
    must read apply_commands on the root entry, and the smoke must also
    assert its absence on ./decode while the type check holds that absence
    with an unused-directive error.
    """
    problems: list[str] = []
    if f'typeof wasm.{RENDER_ONLY_EXPORT} !== "function"' not in smoke:
        problems.append(
            "the consumer smoke does not assert that the root entry exports "
            f"{RENDER_ONLY_EXPORT}, so it cannot tell the render module from "
            "the decode module")
    if f'typeof decode.{RENDER_ONLY_EXPORT} !== "undefined"' not in smoke:
        problems.append(
            "the consumer smoke does not assert that ./decode carries no "
            f"{RENDER_ONLY_EXPORT}, so a staging edit that swaps the two "
            "modules would pass the runtime half of the proof")
    if f"wasmSurface.{RENDER_ONLY_EXPORT}" not in check:
        problems.append(
            "the consumer type check does not read "
            f"{RENDER_ONLY_EXPORT} from the root entry, so a staging edit "
            "that swaps the two modules still type-checks under bundler and "
            "node16")
    if f"decodeSurface.{RENDER_ONLY_EXPORT}" not in check:
        problems.append(
            "the consumer type check does not pin the decode module's lack "
            f"of {RENDER_ONLY_EXPORT}, so a decode module that grew the "
            "render surface would not turn the type check red")
    return problems


def unreachable_problems(consumer: Path, rows: list[dict]) -> list[str]:
    """Lock version, resolve trace and static specifiers for one consumer.

    `check_consumer` calls this once. The three checks and the trace's own
    presence are one function, so a synthetic consumer directory exercises
    the read of the lock, the trace and the installed scripts together.
    """
    lock_path = consumer / "package-lock.json"
    try:
        consumer_lock = json.loads(lock_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        consumer_lock = {}
    trace_path = consumer / "trace-urls.txt"
    resolved: list[str] = []
    if trace_path.is_file():
        resolved = [line for line in
                    trace_path.read_text(encoding="utf-8").splitlines()
                    if line]
    names = {str(row.get("package", "")).strip() for row in rows
             if advisory_check.scope_is_unreachable(row.get("scope"))
             and str(row.get("package", "")).strip()}
    # The static scan keeps the retired runtime dependencies in scope even
    # when no advisory row names them, so a shipped file that still names
    # dcmjs or adm-zip is caught by the same read.
    scan_names = names | set(FORBIDDEN_PACKED_DEPENDENCIES)
    return [
        *consumer_version_problems(rows, consumer_lock),
        *forbidden_trace_problems(resolved),
        *resolved_package_problems(resolved, names),
        *specifier_problems(_script_texts(consumer, names), scan_names),
    ]


def check_consumer(work: Path, tarballs: list[Path]) -> list[str]:
    """Install the real tarballs outside the workspace and import them.

    Outside is the point. An install inside the npm workspace resolves
    @ocelli/core through the workspace link to `src/` and proves nothing about
    the tarball.
    """
    consumer = work / "consumer"
    consumer.mkdir()
    (consumer / "package.json").write_text(json.dumps({
        "name": "ocelli-packaging-consumer",
        "private": True,
        "version": "0.0.0",
        "type": "module",
    }, indent=2) + "\n")

    install = run(["npm", "install", "--no-audit", "--no-fund",
                   *[str(t) for t in tarballs]], consumer)
    if install.returncode != 0:
        return [f"a consumer outside the workspace could not install the "
                f"tarballs:\n{install.stderr.strip()}"]

    problems = []

    # 1. It executes under plain node as ESM.
    # `writeFrame` and `readEvent` are named deliberately. They are HLD 17.2's
    # and 17.3's entry points, `packages/core/src/index.test.ts` asserts the
    # SOURCE tree exports them, and until the S03 review's tenth pass nothing
    # asserted the published tarball does. Deleting either export left eslint,
    # tsc and vitest all at 0 and this consumer green, because it exercised
    # only `VERSION`, `coreAvailable` and the React component.
    # SMOKE_SCRIPT dynamically imports @ocelli/core and calls every public
    # document operation, so the embedded document module is the thing under
    # test. registerHooks records every resolve, so a reintroduced dcmjs or
    # adm-zip edge is caught by the trace.
    (consumer / "smoke.mjs").write_text(SMOKE_SCRIPT)
    (consumer / "trace.mjs").write_text(TRACE_REGISTER)
    smoke = run(
        ["node", "--import", "./trace.mjs", "smoke.mjs"], consumer)
    if smoke.returncode != 0:
        problems.append(
            f"the published @ocelli/core does not import under node:\n"
            f"{smoke.stderr.strip()}")

    # The packed Core's own bytes must not name the retired provider or its
    # dependency, so a generated file or a stale build cannot hide one.
    core_tarball = next((t for t in tarballs if t.parent.name == "core"), None)
    if core_tarball is None:
        problems.append("the core tarball is absent from the consumer proof")
    else:
        problems += packed_specifier_problems(
            core_tarball, set(FORBIDDEN_PACKED_DEPENDENCIES))

    # The unreachable-package check. The smoke run above is the traced run,
    # so a resolve that reaches a forbidden package is caught.
    problems += smoke_wiring_problems(SMOKE_SCRIPT, TRACE_REGISTER)
    problems += module_surface_problems(SMOKE_SCRIPT, CHECK_TS)
    problems += unreachable_problems(consumer, _unreachable_rows())

    # The installation above supplies the README from the actual core tarball.
    # Parse and resolve the examples here without starting a browser.
    readme = run(["node", str(ROOT / "packages/core/browser/readme.mjs"),
                  "--check", str(consumer)], consumer)
    if readme.returncode != 0:
        problems.append("the packed core README JavaScript examples fail:\n"
                        f"{readme.stderr.strip()}")
    else:
        print(readme.stdout.strip())

    # 2. It type-checks under BOTH resolution modes. `bundler` is what a Vite
    #    or webpack consumer uses and `node16` is what a plain tsc consumer
    #    uses, and an exports map can satisfy one and not the other.
    #
    #    The type-only imports are here for the same reason as the two runtime
    #    ones above: nothing proved a TYPE resolves through the published
    #    exports map, under either mode.
    (consumer / "check.ts").write_text(CHECK_TS)
    typescript = ROOT / "node_modules" / "typescript" / "bin" / "tsc"
    if not typescript.exists():
        problems.append("typescript is not installed, run npm ci")
        return problems

    for resolution in ("bundler", "node16"):
        module = "esnext" if resolution == "bundler" else "node16"
        (consumer / f"tsconfig.{resolution}.json").write_text(json.dumps({
            "compilerOptions": {
                "target": "ES2022",
                "lib": ["ES2022", "DOM"],
                "module": module,
                "moduleResolution": resolution,
                "strict": True,
                "noEmit": True,
                "jsx": "react-jsx",
                "skipLibCheck": True,
            },
            "files": ["check.ts"],
        }, indent=2) + "\n")
        checked = run(["node", str(typescript), "-p",
                       f"tsconfig.{resolution}.json"], consumer)
        if checked.returncode != 0:
            problems.append(
                f"the published packages do not type-check under "
                f"moduleResolution {resolution!r}:\n"
                f"{checked.stdout.strip() or checked.stderr.strip()}")
    return problems


# The release policy, F-298. docs/RELEASE.md names the npm publish order in a
# marked block, and /release must not run cargo against a registry while
# docs/RELEASE.md defers crates.io under D-37. Both are read from the two
# documents, so a policy edit that drifts from what this gate packs, or a
# cargo step restored to /release without lifting the deferral, is refused
# before anything is built.
RELEASE_POLICY = Path("docs") / "RELEASE.md"
RELEASE_COMMAND = Path(".claude") / "commands" / "release.md"
NPM_ORDER_MARKER = "ocelli:npm-publish-order"
CRATES_DEFERRED_MARKER = "ocelli:crates-deferred"
# Publish order, not pack order. The module first, then the shell that
# peer-depends on it, then the binding that depends on the shell.
NPM_PUBLISH_ORDER = ("wasm", "core", "react")
_NPM_ORDER_LINE = re.compile(r"\d+\.\s+`?@ocelli/([A-Za-z0-9._-]+)`?")
# Option tokens between `cargo` and the subcommand, `+stable` or `--locked`,
# do not hide it.
_CARGO_REGISTRY = re.compile(
    r"\bcargo(?:\s+[-+][^\s`]*)*\s+(?:publish|info)\b")
# The one paragraph that may name `cargo publish` outside the deferred block,
# and the one phrase in it that may: it forbids every other command to run
# it, which is a prohibition and not a step.
_RELEASE_SCOPE_SENTENCE = "This is the only command allowed to create"
_RELEASE_SCOPE_PHRASE = "run `cargo publish`,"
# The phrase is exempt only in its own position in the scope sentence.
_RELEASE_SCOPE_ANCHOR = "push a `v*` tag, " + _RELEASE_SCOPE_PHRASE


def _marked_block(text: str, marker: str,
                  where: Path) -> tuple[tuple[int, int] | None, list[str]]:
    """The line indices of one marked block's opening and closing comments.

    None and no problem when the marker is entirely absent, so the caller
    decides whether absence is a refusal. A marker that opens or closes more
    than once, or closes before it opens, is a problem.
    """
    lines = text.splitlines()
    opens = [i for i, line in enumerate(lines)
             if line.strip() == f"<!-- {marker} -->"]
    closes = [i for i, line in enumerate(lines)
              if line.strip() == f"<!-- /{marker} -->"]
    if not opens and not closes:
        return None, []
    if len(opens) != 1 or len(closes) != 1 or closes[0] < opens[0]:
        return None, [
            f"{where}: the {marker} marker must open once and close once "
            f"after it, and it opens {len(opens)} time(s) and closes "
            f"{len(closes)} time(s)"]
    return (opens[0], closes[0]), []


def _npm_order_problems(release_md: str) -> list[str]:
    block, problems = _marked_block(release_md, NPM_ORDER_MARKER,
                                    RELEASE_POLICY)
    if problems:
        return problems
    if block is None:
        return [f"{RELEASE_POLICY}: the {NPM_ORDER_MARKER} marker is "
                f"missing, so the npm publish order cannot be read"]
    lines = release_md.splitlines()
    named: list[str] = []
    for index in range(block[0] + 1, block[1]):
        line = lines[index].strip()
        if not line:
            continue
        match = _NPM_ORDER_LINE.fullmatch(line)
        if match is None:
            problems.append(
                f"{RELEASE_POLICY}:{index + 1}: {line!r} inside the npm "
                f"publish order is not a numbered @ocelli package")
            continue
        named.append(match.group(1))
    for name in named:
        if name not in PACKAGES:
            problems.append(
                f"{RELEASE_POLICY}: the npm publish order names "
                f"@ocelli/{name}, a package package_check does not pack, so "
                f"/release would publish what this gate never checked")
    for name in sorted(set(named)):
        if named.count(name) > 1:
            problems.append(
                f"{RELEASE_POLICY}: the npm publish order names "
                f"@ocelli/{name} {named.count(name)} times")
    for name in PACKAGES:
        if name not in named:
            problems.append(
                f"{RELEASE_POLICY}: the npm publish order omits "
                f"@ocelli/{name}, which package_check packs")
    seen = [name for name in dict.fromkeys(named) if name in NPM_PUBLISH_ORDER]
    expected = [name for name in NPM_PUBLISH_ORDER if name in seen]
    if seen != expected:
        problems.append(
            f"{RELEASE_POLICY}: the npm publish order is "
            f"{', '.join('@ocelli/' + n for n in seen)} and must be "
            f"{', '.join('@ocelli/' + n for n in expected)}, the module "
            f"before the shell that peer-depends on it and the shell before "
            f"the binding")
    return problems


def _paragraphs(lines: list[str], skip: tuple[int, int] | None):
    """Blank-separated runs of lines outside `skip`, as (first index, lines)."""
    run: list[str] = []
    start = 0
    for index, line in enumerate(lines + [""]):
        inside = skip is not None and skip[0] <= index <= skip[1]
        if inside or not line.strip():
            if run:
                yield start, run
            run = []
            continue
        if not run:
            start = index
        run.append(line)


def _cargo_problems(release_md: str, command_md: str) -> list[str]:
    deferred, problems = _marked_block(release_md, CRATES_DEFERRED_MARKER,
                                       RELEASE_POLICY)
    if not problems and deferred is None:
        # Two comments must not be the lifting signal. The story that lifts
        # D-37 removes this refusal together with the block.
        problems.append(
            f"{RELEASE_POLICY}: the {CRATES_DEFERRED_MARKER} marker is "
            f"missing while D-37 defers crates.io, so nothing says which "
            f"cargo steps are deferred")
    block, command_problems = _marked_block(
        command_md, CRATES_DEFERRED_MARKER, RELEASE_COMMAND)
    problems += command_problems
    if not command_problems and block is None:
        problems.append(
            f"{RELEASE_COMMAND}: the {CRATES_DEFERRED_MARKER} marker is "
            f"missing while D-37 defers crates.io, so the deferred cargo "
            f"steps have nowhere to live")
    lines = command_md.splitlines()
    for start, run in _paragraphs(lines, block):
        stripped = [line.strip() for line in run]
        # Joined, so a command wrapped across two lines is still seen.
        text = " ".join(stripped)
        if _RELEASE_SCOPE_SENTENCE in text and _RELEASE_SCOPE_ANCHOR in text:
            # Blanked rather than removed, so offsets still map to lines.
            at = text.index(_RELEASE_SCOPE_ANCHOR) + len(
                _RELEASE_SCOPE_ANCHOR) - len(_RELEASE_SCOPE_PHRASE)
            text = (text[:at] + " " * len(_RELEASE_SCOPE_PHRASE)
                    + text[at + len(_RELEASE_SCOPE_PHRASE):])
        for match in _CARGO_REGISTRY.finditer(text):
            offset, row = match.start(), 0
            while offset > len(stripped[row]):
                offset -= len(stripped[row]) + 1
                row += 1
            problems.append(
                f"{RELEASE_COMMAND}:{start + row + 1}: "
                f"{stripped[row]!r} runs cargo while crates.io is deferred "
                f"({match.group(0)!r} outside the {CRATES_DEFERRED_MARKER} "
                f"block). Lift D-37 in {RELEASE_POLICY} first")
    return problems


def release_policy_problems(release_md: str, command_md: str) -> list[str]:
    """docs/RELEASE.md's npm order is the packed set, and /release runs no cargo publish.

    `release_md` is docs/RELEASE.md and `command_md` is
    .claude/commands/release.md. The npm block must name exactly PACKAGES,
    once each, in NPM_PUBLISH_ORDER. While D-37 defers crates.io, both files
    must carry exactly one crates.io deferred block, and the command must
    name no `cargo publish` or `cargo info` outside it, except the one phrase
    in its scope sentence that forbids every other command to run it. Every
    marker missing or duplicated in either file is refused.
    """
    problems = []
    if set(NPM_PUBLISH_ORDER) != set(PACKAGES):
        problems.append(
            f"package_check: NPM_PUBLISH_ORDER {NPM_PUBLISH_ORDER} and "
            f"PACKAGES {PACKAGES} name different packages")
    return (problems + _npm_order_problems(release_md)
            + _cargo_problems(release_md, command_md))


def registry_publish_problems(name: str, version: str, work: Path) -> list[str]:
    """Exercise npm's dry run, including when a tagged version already exists."""
    package = f"@ocelli/{name}"
    dry = run(["npm", "publish", "--dry-run", *PUBLIC_NPM], ROOT / "packages" / name)
    if dry.returncode == 0:
        return []

    duplicate = f"You cannot publish over the previously published versions: {version}."
    if not any(line.removeprefix("npm error ") == duplicate
               for line in dry.stderr.splitlines()):
        return [f"{package} publish dry run failed:\n{dry.stderr.strip()}"]

    # An occupied version is expected only for a recorded release. npm pack
    # downloads that exact public version and verifies its registry integrity.
    revision = f"refs/tags/v{version}"
    tag = run(["git", "cat-file", "-t", revision], ROOT)
    if tag.returncode != 0 or tag.stdout.strip() != "tag":
        return [f"{package}@{version} already exists without annotated release tag {revision}"]

    target = run(["git", "rev-parse", "--verify", f"{revision}^{{commit}}"], ROOT)
    if target.returncode != 0:
        return [f"{package}@{version} release tag does not point to a commit"]
    commit = target.stdout.strip()
    local = run(["git", "show", f"{commit}:packages/{name}/package.json"], ROOT)
    if local.returncode != 0:
        return [f"{package}@{version} release tag has no package manifest"]

    destination = work / f"published-{name}"
    destination.mkdir()
    packed = run(["npm", "pack", f"{package}@{version}", "--ignore-scripts",
                  "--prefer-online", *PUBLIC_NPM,
                  "--pack-destination", str(destination)], destination)
    if packed.returncode != 0:
        return [f"{package}@{version} registry pack failed:\n{packed.stderr.strip()}"]
    tarball = destination / f"ocelli-{name}-{version}.tgz"
    try:
        with tarfile.open(tarball) as archive:
            member = archive.extractfile("package/package.json")
            manifest = json.loads(member.read()) if member is not None else None
        if (manifest != json.loads(local.stdout) or not isinstance(manifest, dict)
                or manifest.get("name") != package or manifest.get("version") != version):
            return [f"{package}@{version} registry manifest disagrees with {revision}"]
        if name == MODULE_PACKAGE:
            problems = wasm_identity_from_tarball(tarball, version, revision=commit)
            if problems:
                return problems
    except (OSError, tarfile.TarError, KeyError, ValueError) as error:
        return [f"{package}@{version} registry tarball could not be verified: {error}"]

    print(f"OK: {package}@{version} is already published and matches {revision}")
    return []


def packaging_tree() -> str:
    """Name the staged tree whose worktree will supply the retained packages."""
    source = run(["git", "diff", "--quiet", "--"], ROOT)
    untracked = run(["git", "ls-files", "--others", "--exclude-standard", "-z"], ROOT)
    if source.returncode or untracked.returncode or untracked.stdout:
        raise ValueError("consumer evidence requires working sources matching the staged tree")
    return audit_locks.staged_tree(ROOT)


def write_consumer_evidence(work: Path, tree: str) -> None:
    if packaging_tree() != tree:
        raise ValueError("staged tree changed during npm packaging proof")
    receipt = audit_locks.consumer_identity(work / "consumer", tree)
    with (work / "consumer-evidence.json").open("x", encoding="utf-8") as output:
        output.write(json.dumps(receipt, indent=2) + "\n")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--no-publish-dry-run", action="store_true")
    parser.add_argument("--consumer-evidence", type=Path,
                        help="retain the verified tarballs and consumer proof in an empty directory")
    args = parser.parse_args()

    # Before the build and before node_modules is needed, so a policy drift
    # fails fast on a fresh clone too.
    policy = release_policy_problems(
        (ROOT / RELEASE_POLICY).read_text(encoding="utf-8"),
        (ROOT / RELEASE_COMMAND).read_text(encoding="utf-8"))
    if policy:
        print("FAIL: release policy")
        for problem in policy:
            print(f"  {problem}")
        return 1

    if not (ROOT / "node_modules").is_dir():
        print("SKIPPED: node_modules is absent, run npm ci")
        return 3

    version = workspace_version()
    problems: list[str] = []
    tree = None
    retained = None
    if args.consumer_evidence is not None:
        try:
            retained = args.consumer_evidence.resolve()
            retained.mkdir(parents=True, exist_ok=True)
            if any(retained.iterdir()):
                raise ValueError("consumer evidence directory must be new or empty")
            tree = packaging_tree()
        except (OSError, ValueError, subprocess.SubprocessError) as error:
            print(f"FAIL: npm consumer evidence: {error}")
            return 1

    build = run(["npm", "run", "build"], ROOT)
    if build.returncode != 0:
        print("FAIL: npm run build")
        print(build.stdout.strip() or build.stderr.strip())
        return 1

    workspace = tempfile.TemporaryDirectory() if retained is None else nullcontext(retained)
    with workspace as temporary:
        work = Path(temporary)
        tarballs = []
        for name in PACKAGES:
            manifest = json.loads(
                (ROOT / "packages" / name / "package.json").read_text())
            problems += check_manifest(name, manifest, version)

            directory = work / name
            directory.mkdir()
            try:
                tarball, names = tarball_paths(directory)
            except RuntimeError as exc:
                problems.append(f"@ocelli/{name}: {exc}")
                continue
            tarballs.append(tarball)
            problems += check_tarball(name, manifest, names)
            if name == CORE_PACKAGE:
                problems += embedded_document_problems(tarball)
            if name == MODULE_PACKAGE:
                problems += wasm_identity_from_tarball(tarball, version)

        if len(tarballs) == len(PACKAGES) and not problems:
            problems += check_consumer(work, tarballs)

        if not args.no_publish_dry_run and not problems:
            for name in PACKAGES:
                problems += registry_publish_problems(name, version, work)

        if tree is not None and not problems:
            try:
                write_consumer_evidence(work, tree)
            except (OSError, ValueError, TypeError, KeyError, EOFError,
                    subprocess.SubprocessError, tarfile.TarError) as error:
                problems.append(f"npm consumer evidence could not be recorded: {error}")

    if problems:
        print("FAIL: npm packaging")
        for problem in problems:
            print(f"  {problem}")
        return 1

    print(f"OK: {len(PACKAGES)} package(s) at {version}, tarball contents and "
          f"exports verified, and a consumer outside the workspace resolves "
          f"them under bundler and node16")
    return 0


if __name__ == "__main__":
    sys.exit(main())
