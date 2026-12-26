#!/usr/bin/env python3
"""Capture each direct Node command in the unchanged standing viewer-browser gate."""
import argparse
from collections import deque
import hashlib
import importlib.util
import json
import os
import re
import secrets
from pathlib import Path
import shutil
import subprocess
import sys

CHECKER = "examples/folder-viewer/tests/browser/workflow-commands.py"
GATE = "bin/ocelli.sh"
NODE_PREFIX = "examples/folder-viewer/tests/browser/"
PORTABLE = "portable"
EQUIPPED = "equipped-native"
# F-310. The portable commands with every equipped binding, on a host whose
# viewer has no native video backend. The native Scrubber is sealed as
# unavailable by name rather than run.
EQUIPPED_NO_NATIVE = "equipped"
PROFILES = (PORTABLE, EQUIPPED_NO_NATIVE, EQUIPPED)
CAPABILITY = "examples/folder-viewer/tests/browser/native-video-capability.mjs"
CHROME_IDENTITY = "examples/folder-viewer/tests/browser/chrome-identity.mjs"
WORKFLOWS = "examples/folder-viewer/tests/browser/workflows.json"
NATIVE = "video/native-scrubber"
MANIFEST = "corpus/manifest.tsv"
ASSETS_FILE = "asset-expectations.json"
NATIVE_REPORT = "native-video-report.json"
NATIVE_NAMES = ("video_h264_mp4", "video_h264_ts", "video_hevc_main_mp4", "video_hevc_main_ts")
RECIPES = json.loads(Path(__file__).with_name("workflow-recipes.json").read_text())
WAVEFORM_ASSETS = "waveform-assets.json"
MPEG2_ASSETS = "mpeg2-assets.json"
MPEG2_AUTHORITY = "mpeg2-fixture-authority"
NAMED_RUN = "OCELLI_WORKFLOW_RECEIPTS_RUN"
NAMED_BINARY = "OCELLI_WORKFLOW_RECEIPTS_BINARY"
NAMED_ASSETS = "OCELLI_WORKFLOW_RECEIPTS_ASSETS"
NAMED_SCHEMA = "f262-standing-named-capture-v1"
HOSTED_NAMED_SCOPES = {
    "mpr/default": "OCELLI_F262_HOSTED_MPR_CPU",
    "priors/default": "OCELLI_F262_HOSTED_PRIORS_CPU",
    "slab/default": "OCELLI_F262_HOSTED_SLAB_CPU",
    "volume-ray/default": "OCELLI_F262_HOSTED_RAY_CPU",
}
BASH_HOOK = r'''
if [[ $0 != "$F262_CAPTURE_GATE" || $# != 1 || $1 != viewer-browser-capture ]]; then
    exit 98
fi
if [[ $(type -t node) != file || $(command -v node) != "$F262_CAPTURE_LOOKUP" ]]; then
    echo "Standing capture cannot observe this shell's Node resolution." >&2
    exit 98
fi
_f262_python=$F262_CAPTURE_PYTHON
_f262_recorder=$F262_CAPTURE_RECORDER
_f262_output=$F262_CAPTURE_OUTPUT
_f262_node=$F262_CAPTURE_NODE
unset BASH_ENV F262_CAPTURE_GATE F262_CAPTURE_LOOKUP F262_CAPTURE_PYTHON
unset F262_CAPTURE_RECORDER F262_CAPTURE_OUTPUT F262_CAPTURE_NODE
node() {
    case "${1-}" in
        examples/folder-viewer/tests/browser/*.mjs)
            "$_f262_python" -B "$_f262_recorder" _command "$_f262_output" "$_f262_node" \
                "${viewer_browser_binary-}" "${viewer_browser_python-}" "${fusion_browser_tier-}" "$@"
            ;;
        *) command node "$@" ;;
    esac
}
'''


def require(condition, message):
    if not condition:
        raise ValueError(message)


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def json_bytes(value):
    return json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode()


def new_json(path, value):
    with path.open("x") as stream:
        json.dump(value, stream, indent=2)
        stream.write("\n")


def get_json(path):
    return json.loads(path.read_text())


def status_of(code):
    return {"status": code if code >= 0 else None, "signal": -code if code < 0 else None}


def shell_status(direct):
    code = direct["status"]
    signal = direct["signal"]
    if code is not None:
        require(type(code) is int and 0 <= code <= 255 and signal is None, "invalid direct status")
        return code
    require(type(signal) is int and 1 <= signal < 128, "invalid direct signal")
    return 128 + signal


def exact_tree(repo, tree):
    commands = (["git", "cat-file", "-t", tree], ["git", "diff", "--cached", "--quiet", tree, "--"],
                ["git", "diff", "--quiet", "--"])
    require(len(tree) == 40 and all(ch in "0123456789abcdef" for ch in tree), "expected an exact SHA-1 tree")
    for command in commands:
        result = subprocess.run(command, cwd=repo, check=True, capture_output=True)
        if command[1] == "cat-file":
            require(result.stdout == b"tree\n", "expected a Git tree, not a commit")


def standing_checker(repo):
    spec = importlib.util.spec_from_file_location("standing_workflow_commands", repo / CHECKER)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def bind_product(path, expected_sha, tree):
    raw = path.read_bytes()
    require(hashlib.sha256(raw).hexdigest() == expected_sha, "independently acquired product proof digest differs")
    proof = json.loads(raw)
    identity = proof["productIdentity"]
    assets = proof["assets"]
    asset_rows = [[route, digest] for route, digest in assets.items()]
    assets_sha = hashlib.sha256(json_bytes(asset_rows)).hexdigest()
    pin = {"schema": "f262-named-product-v1", "tree": tree, "binarySha256": identity["binarySha256"],
           "servedAssetsSha256": assets_sha}
    require(identity == pin, "tree or served asset set disagrees with product proof")
    artifact = hashlib.sha256(json_bytes(pin)).hexdigest()
    binding = proof["binding"]
    require(binding["artifactDigest"] == artifact and binding["tree"] == tree and
            binding["binarySha256"] == pin["binarySha256"] and binding["servedAssetsSha256"] == assets_sha,
            "product proof bindings disagree")
    return {"productIdentity": pin, "artifactDigest": artifact, "assets": assets, "proofSha256": expected_sha,
            "waveformAssets": proof["waveformAssets"], "mpeg2Assets": proof["mpeg2Assets"]}, raw


def resolved_case(row, binary, python, fusion, env, repo=None):
    fixed = {"$viewer_browser_binary": binary, "$viewer_browser_python": python, "$fusion_browser_tier": fusion,
             "${OCELLI_F258_TIER:-C}": env.get("OCELLI_F258_TIER") or "C"}
    if repo is not None:
        fixed["$ROOT/corpus/manifest.tsv"] = str(Path(repo) / MANIFEST)

    def expand(value):
        if "$" not in value:
            return value
        require(value in fixed and bool(fixed[value]), "unresolved registered variable")
        return fixed[value]
    return [row["script"], *(expand(arg) for arg in row["args"])], {
        key: expand(value) for key, value in row["env"].items()
    }


def registered_commands(repo, checker, profile, hosted_cpu=False):
    if profile == PORTABLE:
        rows = checker.inventory(repo)
        if hosted_cpu:
            pending = set(checker.hosted_device_cases(repo))
            return [row for row in rows if row["invocation"] not in pending]
        return rows
    require(not hosted_cpu, "the hosted CPU scope is separate from the equipped profile")
    if profile == EQUIPPED_NO_NATIVE:
        rows = checker.inventory(repo, profile)
        require(rows == checker.inventory(repo) and all(row["invocation"] != NATIVE for row in rows),
                "the equipped profile must register exactly the portable commands")
        return rows
    rows = checker.inventory(repo, profile)
    portable = checker.inventory(repo)
    require(len(rows) == len(portable) + 1 and len({row["invocation"] for row in rows}) == len(rows) and
            rows[:-1] == portable and rows[-1] == {
        "invocation": NATIVE, "script": NODE_PREFIX + "video.mjs", "args": ["--native-scrubber"],
        "env": {"OCELLI_VIEWER_BINARY": "$viewer_browser_binary", "OCELLI_VIDEO_MANIFEST": "$ROOT/corpus/manifest.tsv"},
        "kind": "browser-candidate", "observation": "unverified",
    }, "equipped profile must append the exact native command to the portable commands")
    return rows


def sidecar(path):
    return {"path": path.name, "sha256": sha(path)}


def check_sidecar(out, descriptor, name):
    path = out / name
    require(not path.is_symlink() and descriptor == sidecar(path), f"native evidence changed: {name}")
    return path


def equipped_environment(out, config):
    return {
        "OCELLI_F262_EQUIPPED": "1",
        "OCELLI_VIDEO_CORPUS": config["corpus"],
        "OCELLI_WORKFLOW_RECEIPTS_ASSETS": str(out / ASSETS_FILE),
        "OCELLI_VIDEO_BROWSER_REPORT": str(out / NATIVE_REPORT),
    }


def resolve_native_video(repo, viewer):
    """Run the viewer's own capability mode, through the one Node decision."""
    node = shutil.which("node")
    require(node is not None, "the standing Node executable cannot be resolved")
    process = subprocess.run([node, str(Path(repo) / CAPABILITY), "--viewer", str(viewer)], cwd=repo,
                             check=True, stdout=subprocess.PIPE)
    return json.loads(process.stdout)


def check_native_video_record(profile, supplied, observed, binary_sha256):
    """The profile follows the observed capability, never the other way round."""
    if profile == EQUIPPED:
        require(observed["state"] == "available",
                "equipped-native requires an available native video capability, "
                f"the viewer reports none on {observed['host']}")
    else:
        require(profile == EQUIPPED_NO_NATIVE, "only the equipped profiles carry a native video record")
        require(observed["state"] == "unavailable",
                "an available native video capability must run the equipped-native profile")
    require(observed["profile"] == profile, "native video record names another profile")
    require(supplied == observed, "supplied native video record differs from the viewer's own report")
    require(observed["binarySha256"] == binary_sha256,
            "native video record was taken from another viewer binary")


def host_preflight(repo, chrome_version, host):
    """Chrome stable's identity, for both equipped profiles."""
    node = shutil.which("node")
    require(node is not None, "the standing Node executable cannot be resolved")
    process = subprocess.run([node, str(Path(repo) / CHROME_IDENTITY), "--repo", str(repo),
                              "--chrome-version", chrome_version], cwd=repo, check=True, stdout=subprocess.PIPE)
    chrome = json.loads(process.stdout)
    require(chrome["chrome"] == chrome_version and bool(chrome["playwright"]) and
            chrome["chromeIdentityPlatform"] == host and
            all(re.fullmatch("[0-9a-f]{64}", chrome[field]) for field in
                ("chromeLauncherSha256", "chromeFrameworkSha256")),
            "host preflight lacks the approved Chrome stable identity for this host")
    return chrome


def native_workflows(repo):
    catalogue = json.loads((Path(repo) / WORKFLOWS).read_text())
    return sorted(row["workflow"] for row in catalogue["workflows"]
                  if any(case.get("invocation") == NATIVE for case in row["cases"]))


def native_preflight(plan, node):
    config = plan["nativeCapture"]
    launcher = Path(config["preflight"])
    require(sha(launcher) == config["preflightSha256"], "native preflight launcher drifted")
    request = {
        "repo": plan["repo"], "tree": plan["tree"], "viewer": plan["viewer"], "corpus": config["corpus"],
        "product": plan["productBefore"], "nodeSha256": plan["nodeSha256"], "scriptSha256": plan["scriptSha256"][NATIVE],
    }
    process = subprocess.run([str(node), str(launcher), "--verify-only", "--chrome-version", config["chromeVersion"]],
                             input=json_bytes(request), check=True, cwd=plan["repo"], stdout=subprocess.PIPE)
    require(sha(launcher) == config["preflightSha256"], "native preflight launcher drifted")
    proof = json.loads(process.stdout)
    product = plan["productBefore"]
    for field in ("productIdentity", "artifactDigest", "assets"):
        require(proof[field] == product[field], "native preflight and common product proof disagree")
    require(len(proof["assets"]) == 48 and all(route in proof["assets"] for route in (
        "/annotation-correlation.js",
        "/study-sources.js",
        "/lib/ocelli-core/document-codec.js", "/lib/ocelli-core/generated/document-wasm.js",
        "/lib/ocelli-core/video.worker.js", "/lib/ocelli-video/ocelli_wasm.js",
        "/lib/ocelli-video/ocelli_wasm_bg.wasm",
        "/lib/ocelli-presentation/ocelli_wasm.js", "/lib/ocelli-presentation/ocelli_wasm_bg.wasm",
        "/lib/display-window.js", "/lib/gpu-inference.js", "/lib/onnxruntime-web/LICENSE",
        "/lib/onnxruntime-web/ort.webgpu.min.mjs",
        "/lib/onnxruntime-web/ort-wasm-simd-threaded.asyncify.mjs",
        "/lib/onnxruntime-web/ort-wasm-simd-threaded.asyncify.wasm",
    )), "equipped capture requires the full 48-route common product")
    acquisition = proof["acquisition"]
    native = plan["commands"][-1]
    manifest = Path(plan["repo"]) / MANIFEST
    require(acquisition["harnessTree"] == plan["tree"] and acquisition["script"] == native["script"] and
            acquisition["args"] == native["args"] and acquisition["scriptSha256"] == plan["scriptSha256"][NATIVE] and
            acquisition["node"] == plan["nodeSha256"] and acquisition["corpusManifest"] == sha(manifest),
            "native preflight did not bind the exact tree, script, Node and corpus manifest")
    for field in ("chromeLauncherSha256", "chromeFrameworkSha256"):
        require(len(acquisition[field]) == 64 and all(c in "0123456789abcdef" for c in acquisition[field]),
                "native preflight lacks an exact Chrome executable identity")
    require(acquisition["chrome"] == config["chromeVersion"] and bool(acquisition["playwright"]),
            "native preflight lacks the approved browser or locked Playwright version")
    inputs = proof["inputs"]
    require([item["name"] for item in inputs] == list(NATIVE_NAMES), "native preflight has a different fixture list")
    for item in inputs:
        fixture = Path(config["corpus"]) / "synthetic" / (item["name"] + ".dcm")
        require(sha(fixture) == item["sha256"], "equipped corpus path has different native fixture bytes")
    return proof


def check_native_report(report_path, assets_path, proof):
    report = get_json(report_path)
    identity = proof["productIdentity"]
    acquisition = proof["acquisition"]
    require(report["scope"] == "equipped native Folder Scrubber" and report["controlsPassed"] is True and
            report["tree"] == identity["tree"] and report["binarySha256"] == identity["binarySha256"] and
            report["servedAssetsSha256"] == identity["servedAssetsSha256"] and
            report["workerSha"] == proof["assets"]["/lib/ocelli-core/video.worker.js"] and
            report["browserVersion"] == acquisition["chrome"] and report["manifestSha256"] == acquisition["corpusManifest"] and
            report["assetManifestSha256"] == sha(assets_path) and report["inputHashes"] == proof["inputs"],
            "native report does not bind its executable, assets, browser and approved inputs")
    cases = report["cases"]
    require([item["name"] for item in cases] == list(NATIVE_NAMES) and
            all(row["sha256"] == src["sha256"] and row["transferSyntax"] == src["transferSyntax"] and
                row["disposition"] == "scrubber-painted" and row["route"] == "native-platform" and
                row["source"]["producer"] == "native" and row["source"]["bitsStored"] == 8
                for row, src in zip(cases, proof["inputs"], strict=True)),
            "native report lacks the four exact ordered native results")


def bind_native_completion(out, plan, before, after, prefix):
    require(before == after == get_json(out / "native-preflight-gate.json"), "native preflight drifted across the direct command")
    report = out / NATIVE_REPORT
    assets = out / ASSETS_FILE
    require(not report.is_symlink() and get_json(assets) == before["assets"] and
            sha(assets) == plan["nativeCapture"]["assetManifestSha256"], "native output or asset manifest drifted")
    check_native_report(report, assets, before)
    return {
        "report": sidecar(report), "assetManifest": sidecar(assets),
        "preflightBefore": sidecar(out / "native-preflight-before.json"),
        "preflightAfter": sidecar(out / "native-preflight-after.json"),
        "directReceipt": sidecar(out / (prefix + ".direct.json")),
        "startedReceipt": sidecar(out / (prefix + ".started.json")),
        "scriptSha256": plan["scriptSha256"][NATIVE],
    }


def copy_output(stream, archive, forwarded=None):
    while chunk := stream.read1(65536):
        archive.write(chunk)
        archive.flush()
        if forwarded is not None:
            forwarded.write(chunk)
            forwarded.flush()


def verified_mpeg2_authority(repo, fixtures, portable_manifest, profile):
    fixtures = fixtures.resolve()
    require(fixtures.is_dir(), "named Scrubber needs an existing fixture directory")
    if portable_manifest is None:
        authority = repo / MANIFEST
        mode = "approved-corpus"
    else:
        require(profile == PORTABLE, "equipped Scrubber requires the approved corpus")
        generated = subprocess.run([sys.executable, "-B", str(repo / "scripts/mpeg2_scrubber_fixtures.py"),
                                    "--verify", str(fixtures)], cwd=repo, capture_output=True, check=True)
        result = json.loads(generated.stdout)
        authority = portable_manifest.resolve()
        require(Path(result["manifest"]).resolve() == authority and result["sha256"] == sha(authority),
                "portable fixture manifest differs from the checked generated directory")
        mode = "portable-generated"
    return {"mode": mode, "sha256": sha(authority), "profile": profile}, authority


def named_selection(rows, selected):
    require(len(selected) == len(set(selected)) and all(name in RECIPES for name in selected),
            "named standing capture needs distinct supported invocations")
    expected = [row for row in rows if row["invocation"] in selected]
    require(len(expected) == len(selected), "named observation is absent from the exact registration")
    for row in expected:
        name = row["invocation"]
        require(row["script"] == NODE_PREFIX + name.split("/")[0] + ".mjs" and
                row["kind"] == "browser-candidate", "named observation has a different standing script")
    return [row["invocation"] for row in expected]


def named_environment(out, plan, name, run_id):
    waveform = plan["productBefore"]["waveformAssets"]
    settings = {NAMED_RUN: run_id, NAMED_BINARY: plan["viewer"], NAMED_ASSETS: str(out / ASSETS_FILE)}
    values = {"run": run_id, "binary": plan["viewer"], "enabled": "1",
              "waveform-assets": str(out / WAVEFORM_ASSETS),
              "waveform-hash": waveform["/lib/ocelli-core/waveform.js"],
              "mpeg2-assets": str(out / MPEG2_ASSETS), "mpeg2-fixtures": plan.get("mpeg2Fixtures"),
              "mpeg2-authority": plan.get("mpeg2Authority", {}).get("mode"),
              "mpeg2-authority-hash": plan.get("mpeg2Authority", {}).get("sha256"),
              "mpeg2-authority-profile": plan.get("mpeg2Authority", {}).get("profile"),
              "mpeg2-authority-manifest": str(out / MPEG2_AUTHORITY)}
    for variable, source in RECIPES[name]["bindings"].items():
        require(values[source] is not None, f"named observation requires {source}")
        settings[variable] = values[source]
    if plan.get("executionScope") == "hosted-cpu" and name in HOSTED_NAMED_SCOPES:
        settings[HOSTED_NAMED_SCOPES[name]] = "1"
    return settings

def named_operands(out, plan):
    asset_manifest = out / ASSETS_FILE
    require(not asset_manifest.is_symlink() and get_json(asset_manifest) == plan["productBefore"]["assets"] and
            sidecar(asset_manifest) == plan["namedCapture"]["assetManifest"], "named asset manifest changed")
    for field, filename in [("waveformAssets", WAVEFORM_ASSETS), ("mpeg2Assets", MPEG2_ASSETS)]:
        manifest = out / filename
        require(not manifest.is_symlink() and get_json(manifest) == plan["productBefore"][field],
                f"named asset manifest changed: {filename}")
    if "mpeg2Authority" in plan:
        pathname = out / MPEG2_AUTHORITY
        require(not pathname.is_symlink() and sha(pathname) == plan["mpeg2Authority"]["sha256"],
                "Scrubber fixture authority changed during the standing run")
    require(sha(Path(plan["viewer"])) == plan["productBefore"]["productIdentity"]["binarySha256"],
            "named viewer binding changed")


def seal_named(out, plan, rows):
    config = plan["namedCapture"]
    selected = named_selection(plan["commands"], config["invocations"])
    require(selected == config["invocations"], "named capture invocation order changed")
    named_operands(out, plan)
    identity = plan["productBefore"]["productIdentity"]
    observed = []
    run_ids = set()
    for index, row in enumerate(rows, 1):
        name = row["invocation"]
        if name not in selected:
            continue
        if row["status"] != "completed":
            observed.append({"invocation": name, "status": "unverified", "reason": "standing command did not pass directly"})
            continue

        prefix = f"{index:02}"
        started = out / (prefix + ".started.json")
        direct = out / (prefix + ".direct.json")
        event = get_json(started)
        settings = event["namedBindings"]
        run_id = settings[NAMED_RUN]
        require(re.fullmatch("[0-9a-f]{32}", run_id) is not None and run_id not in run_ids and
                settings == named_environment(out, plan, name, run_id), "named invocation environment or run identity changed")
        run_ids.add(run_id)
        post = out / (prefix + ".named.post.json")
        expected_post = {"runId": run_id, "scriptSha256": plan["scriptSha256"][name],
                         "binarySha256": identity["binarySha256"], "assetManifest": config["assetManifest"]}
        if get_json(post) != expected_post:
            observed.append({"invocation": name, "status": "unverified",
                             "reason": "post-command named operand binding did not match"})
            continue
        families = {head.encode(): count for head, count in RECIPES[name]["prefixes"].items()}
        counts = {head: 0 for head in families}
        packets = []
        valid = True
        with (out / row["log"]).open("rb") as stream:
            for line in stream:
                for head in families:
                    if not line.startswith(head):
                        continue
                    packets.append(line)
                    counts[head] += 1
                    try:
                        packet = json.loads(line[len(head):])
                        valid = valid and isinstance(packet, dict) and packet.get("runId") == run_id and (
                            packet.get("binarySha256") == identity["binarySha256"] and
                            packet.get("servedAssetsSha256") == identity["servedAssetsSha256"])
                    except (UnicodeDecodeError, ValueError):
                        valid = False
        if any(counts[head] == 0 or (limit is not None and counts[head] != limit)
               for head, limit in families.items()) or not valid:
            observed.append({"invocation": name, "status": "unverified",
                             "reason": "required raw packet counts or product bindings did not match"})
            continue

        raw = out / (prefix + ".named.raw.log")
        with raw.open("xb") as output:
            output.writelines(packets)
        acquisition = {
            "schema": NAMED_SCHEMA, "harnessTree": plan["tree"], "argv": event["argv"], "runId": run_id,
            "registrationSha256": sha(out / "registration.json"), "startedReceipt": sidecar(started),
            "directReceipt": sidecar(direct), "directLog": sidecar(out / row["log"]),
            "rawPackets": sidecar(raw), "postBinding": sidecar(post), "assetManifest": config["assetManifest"],
        }
        binding = {
            "tree": plan["tree"], "runId": run_id, "invocation": name, "script": event["argv"][0],
            "scriptSha256": plan["scriptSha256"][name], "artifactDigest": plan["productBefore"]["artifactDigest"],
            "acquisitionDigest": hashlib.sha256(json_bytes(acquisition)).hexdigest(),
            "binarySha256": identity["binarySha256"], "servedAssetsSha256": identity["servedAssetsSha256"],
        }
        observed.append({"invocation": name, "status": "packets-bound", "binding": binding, "acquisition": acquisition})
    return {"schema": NAMED_SCHEMA, "runs": observed}


def capture_invocation(out, node, binary, python, fusion, argv):
    started = sorted(out.glob("*.started.json"))
    plan = get_json(out / "registration.json")
    index = len(started)
    require(index < len(plan["commands"]), "registered sequence ended before the actual invocation")
    row = plan["commands"][index]
    expected, assignments = resolved_case(row, binary, python, fusion, os.environ, plan["repo"])
    require(expected == argv and all(os.environ.get(k) == v for k, v in assignments.items()),
            "actual standing argv, order or registered environment disagrees")
    require(sha(Path(node)) == plan["nodeSha256"], "the Node executable drifted during acquisition")
    require(sha(Path(str(row["script"]))) == plan["scriptSha256"][row["invocation"]],
            "the registered browser script drifted during acquisition")
    prefix = f"{index + 1:02}"
    log = out / (prefix + ".log")
    started_path = out / (prefix + ".started.json")
    if index:
        prior = get_json(out / (f"{index:02}" + ".direct.json"))
        require(prior["direct"] == {"status": 0, "signal": None}, "gate attempted a command after nonzero exit")
    if binary:
        require(Path(binary).resolve() == Path(plan["viewer"]), "gate selected a different native viewer path")
    started_record = {"invocation": row["invocation"], "argv": argv, "environment": assignments,
                      "resolved": {"binary": binary, "python": python, "fusion": fusion}}
    native = row["invocation"] == NATIVE
    named_settings = {}
    if row["invocation"] in plan.get("namedCapture", {}).get("invocations", []):
        named_operands(out, plan)
        named_settings = named_environment(out, plan, row["invocation"], secrets.token_hex(16))
        require(all(os.environ.get(key) in (None, value) for key, value in named_settings.items()),
                "inherited observer environment changed before the direct command")
        started_record["namedBindings"] = named_settings
    if native:
        settings = equipped_environment(out, plan["nativeCapture"])
        require(all(os.environ.get(key) == value for key, value in settings.items()),
                "native command did not inherit the pinned output, corpus and common asset manifest")
        require(not (out / NATIVE_REPORT).exists() and not (out / NATIVE_REPORT).is_symlink(),
                "native report existed before the direct command")
        started_record["nativeBindings"] = {key: os.environ[key] for key in settings}
    new_json(started_path, started_record)
    if native:
        before_native = native_preflight(plan, node)
        require(before_native == get_json(out / "native-preflight-gate.json"), "native preflight changed before direct command")
        new_json(out / "native-preflight-before.json", before_native)
    with log.open("xb") as output:
        environment = {**os.environ, **named_settings, "_": plan["nodeLookup"]}
        with subprocess.Popen([node, *argv], env=environment, stdout=subprocess.PIPE, stderr=subprocess.STDOUT) as child:
            copy_output(child.stdout, output, sys.stdout.buffer)
            direct = status_of(child.wait())
    new_json(out / (prefix + ".direct.json"), {
        "invocation": row["invocation"], "direct": direct, "log": log.name, "sha256": sha(log),
    })
    if native and direct == {"status": 0, "signal": None}:
        after_native = native_preflight(plan, node)
        new_json(out / "native-preflight-after.json", after_native)
        new_json(out / (prefix + ".native.json"), bind_native_completion(out, plan, before_native, after_native, prefix))
    if named_settings and direct == {"status": 0, "signal": None}:
        post = {"runId": named_settings[NAMED_RUN]}
        try:
            named_operands(out, plan)
            post.update({
                "scriptSha256": sha(Path(str(row["script"]))),
                "binarySha256": sha(Path(plan["viewer"])),
                "assetManifest": sidecar(out / ASSETS_FILE),
            })
        except (OSError, ValueError):
            post["status"] = "unverified"
        new_json(out / (prefix + ".named.post.json"), post)
    return shell_status(direct)


def capture(args):
    profile = args.profile
    repo = args.repo.resolve() if profile != PORTABLE else args.repo.absolute()
    out = args.out.resolve()
    require(not out.is_relative_to(repo.resolve()), "capture must use a fresh external output directory")
    exact_tree(repo, args.tree)
    proof, before_raw = bind_product(args.before_proof, args.before_sha256, args.tree)
    viewer = args.viewer.resolve()
    require(sha(viewer) == proof["productIdentity"]["binarySha256"], "pre-gate viewer bytes differ")
    equipped_host = None
    if profile != PORTABLE:
        require(args.native_video_record and args.native_video_record_sha256 and args.chrome_version and
                re.fullmatch(r"[0-9]+(?:\.[0-9]+){3}", args.chrome_version),
                "equipped capture requires the native video record, its digest and the Chrome version")
        require(sha(args.native_video_record) == args.native_video_record_sha256,
                "independently recorded native video record digest differs")
        record = get_json(args.native_video_record)
        check_native_video_record(profile, record, resolve_native_video(repo, viewer),
                                  proof["productIdentity"]["binarySha256"])
        equipped_host = {"record": record, "chrome": host_preflight(repo, args.chrome_version, record["host"])}
    else:
        require(not (args.native_video_record or args.native_video_record_sha256),
                "a native video record requires an equipped profile")
    checker = standing_checker(repo)
    hosted = args.hosted_cpu
    require(not hosted or profile == PORTABLE, "hosted CPU capture uses the portable product")
    rows = registered_commands(repo, checker, profile, hosted)
    pending = checker.hosted_device_cases(repo) if hosted else []
    selected = named_selection(rows, [name for name in RECIPES if name not in pending] if args.all_named else args.named)
    if "view-tools/default" in selected:
        require(args.mpeg2_fixtures, "view-tools requires an explicit MPEG-2 fixture directory")
        fixture_authority, authority_path = verified_mpeg2_authority(
            repo, args.mpeg2_fixtures, args.mpeg2_fixture_manifest, profile)
    else:
        require(args.mpeg2_fixture_manifest is None, "fixture authority supplied without the named Scrubber")
        fixture_authority, authority_path = None, None
    require(all(name not in selected or variable not in os.environ
                for name, variable in HOSTED_NAMED_SCOPES.items()),
            "named viewer capture requires recorder-owned hosted CPU scope")
    require("volume-ray/default" not in selected or not os.environ.get("OCELLI_F255_TIER"),
            "named volume ray requires ordinary unforced renderer selection")
    if selected:
        require(NAMED_RUN not in os.environ and NAMED_BINARY not in os.environ and
                (profile == EQUIPPED or NAMED_ASSETS not in os.environ),
                "standing named capture requires recorder-owned observer variables")
    node_lookup = shutil.which("node")
    require(node_lookup is not None, "the standing Node executable cannot be resolved")
    node = Path(node_lookup).resolve()
    out.mkdir(mode=0o700)
    with (out / "product-before.json").open("xb") as stream:
        stream.write(before_raw)
    plan = {"tree": args.tree, "gateSha256": sha(repo / GATE), "checkerSha256": sha(repo / CHECKER),
            "commands": rows, "scriptSha256": {row["invocation"]: sha(repo / row["script"]) for row in rows},
            "nodeSha256": sha(node), "nodeLookup": node_lookup, "repo": str(repo), "viewer": str(viewer),
            "productBefore": proof, "executionMode": "raw-case-chain-v1"}
    native_telemetry = {}
    if hosted:
        plan["executionScope"] = "hosted-cpu"
        plan["deviceCasesPending"] = pending
        native_telemetry = {"OCELLI_F262_CAPTURE_PROFILE": "hosted-cpu",
                            "OCELLI_F262_EQUIPPED": "0", "OCELLI_F254_TIER": "C", "OCELLI_F258_TIER": "C"}
        require(all(os.environ.get(key) in (None, value) for key, value in native_telemetry.items()),
                "hosted CPU capture cannot inherit an equipped or forced GPU selection")
        require(fixture_authority and fixture_authority["mode"] == "portable-generated",
                "the hosted CPU scope requires independently verified generated MPEG-2 fixtures")
    else:
        require(not os.environ.get("OCELLI_F262_CAPTURE_PROFILE"),
                "the ordinary capture must execute the full registered profile")
    if profile == EQUIPPED:
        require(args.video_corpus and args.native_preflight and args.native_preflight_sha256 and
                args.chrome_version and re.fullmatch(r"[0-9]+(?:\.[0-9]+){3}", args.chrome_version),
                "equipped capture requires exact native preflight launcher, digest, Chrome version and approved video corpus path")
        require(os.environ.get("OCELLI_F262_EQUIPPED") in (None, "1"),
                "existing equipped setting disagrees with the selected profile")
        plan["profile"] = EQUIPPED
        config = {"corpus": str(args.video_corpus.resolve()), "preflight": str(args.native_preflight.resolve()),
                  "preflightSha256": args.native_preflight_sha256, "chromeVersion": args.chrome_version}
        plan["nativeCapture"] = config
        native_telemetry = equipped_environment(out, config)
        require(all(os.environ.get(key) in (None, value) for key, value in native_telemetry.items()),
                "existing equipped environment would replace a pinned capture operand")
        native_before = native_preflight(plan, node)
        new_json(out / "native-preflight-gate.json", native_before)
        new_json(out / ASSETS_FILE, proof["assets"])
        config["assetManifestSha256"] = sha(out / ASSETS_FILE)
    elif profile == EQUIPPED_NO_NATIVE:
        require(not (args.video_corpus or args.native_preflight or args.native_preflight_sha256),
                "native capture operands require the equipped-native profile")
        require(os.environ.get("OCELLI_F262_EQUIPPED") in (None, "1"),
                "existing equipped setting disagrees with the selected profile")
        plan["profile"] = EQUIPPED_NO_NATIVE
        native_telemetry = {"OCELLI_F262_EQUIPPED": "1"}
    else:
        require(not (args.video_corpus or args.native_preflight or args.native_preflight_sha256 or args.chrome_version),
                "native capture operands require the equipped profile")
        require(os.environ.get("OCELLI_F262_EQUIPPED", "0") in ("", "0"),
                "portable capture cannot inherit an equipped run")
    if equipped_host is not None:
        plan["equippedHost"] = equipped_host
    require(os.environ.get("OCELLI_F262_PROFILE") in (None, profile),
            "existing viewer browser profile disagrees with the selected profile")
    native_telemetry = {**native_telemetry, "OCELLI_F262_PROFILE": profile}
    if selected:
        if fixture_authority:
            plan["mpeg2Fixtures"] = str(args.mpeg2_fixtures.resolve())
            plan["mpeg2Authority"] = fixture_authority
            with (out / MPEG2_AUTHORITY).open("xb") as stream:
                stream.write(authority_path.read_bytes())
            require(sha(out / MPEG2_AUTHORITY) == fixture_authority["sha256"], "fixture authority changed before capture")
        new_json(out / WAVEFORM_ASSETS, proof["waveformAssets"])
        new_json(out / MPEG2_ASSETS, proof["mpeg2Assets"])
        if profile != EQUIPPED:
            new_json(out / ASSETS_FILE, proof["assets"])
        plan["namedCapture"] = {"invocations": selected, "assetManifest": sidecar(out / ASSETS_FILE)}
    new_json(out / "registration.json", plan)
    hook = out / "shell-hook.bash"
    hook.write_text(BASH_HOOK)
    telemetry = {"BASH_ENV": str(hook), "F262_CAPTURE_GATE": str(repo / GATE), "F262_CAPTURE_LOOKUP": node_lookup,
                 "F262_CAPTURE_PYTHON": sys.executable, "F262_CAPTURE_RECORDER": str(Path(__file__).resolve()),
                 "F262_CAPTURE_OUTPUT": str(out), "F262_CAPTURE_NODE": str(node)}
    require(not os.environ.keys() & telemetry.keys(), "existing BASH_ENV or capture variables would change shell startup")
    gate_log = out / "gate.log"
    with gate_log.open("xb") as output:
        result = subprocess.run([str(repo / GATE), "viewer-browser-capture"], cwd=repo,
                                env={**os.environ, **native_telemetry, **telemetry}, stdout=output, stderr=subprocess.STDOUT)
    direct = status_of(result.returncode)
    new_json(out / "gate.direct.json", {"direct": direct, "log": gate_log.name, "sha256": sha(gate_log)})
    return shell_status(direct)


def gate_reported_skip(gate_log):
    # gates_cmd reports a skip outside run_gate, after every child log.
    expected = [
        b"\x1b[2mSKIPPED\x1b[0m  viewer-browser\n",
        b"\x1b[32mGREEN\x1b[0m  0 passed, 1 skipped. A skipped gate is NOT a pass.\n",
    ]
    with gate_log.open("rb") as stream:
        return list(deque(stream, maxlen=len(expected))) == expected


def sealed_rows(out, plan, aggregate, gate_log):
    registered = plan["commands"]
    started = sorted(out.glob("*.started.json"))
    finished = sorted(out.glob("*.direct.json"))
    finished.remove(out / "gate.direct.json")
    steps = len(finished)
    require(steps <= len(started) <= min(steps + 1, len(registered)), "missing or extra direct command records")
    results = []
    failure = None
    for index, row in enumerate(registered, 1):
        name = row["invocation"]
        prefix = f"{index:02}"
        if index <= steps:
            require(failure is None, "gate short-circuit was violated")
            event = get_json(started[index - 1])
            completed = get_json(finished[index - 1])
            require(started[index - 1].name == prefix + ".started.json" and
                    finished[index - 1].name == prefix + ".direct.json" and
                    event["invocation"] == name and completed["invocation"] == name and
                    event["argv"][0] == row["script"] and completed["log"] == prefix + ".log",
                    "per-command evidence does not bind the exact ordered registration")
            resolved = event["resolved"]
            argv, env = resolved_case(row, resolved["binary"], resolved["python"], resolved["fusion"],
                                      event["environment"], plan["repo"])
            require(argv == event["argv"] and env == event["environment"],
                    "resolved command receipt differs from its exact registered argv or environment")
            if resolved["binary"]:
                require(Path(resolved["binary"]).resolve() == Path(plan["viewer"]),
                        "resolved command names a different native viewer")
            log = out / completed["log"]
            require(sha(log) == completed["sha256"], "the direct command log changed")
            code = shell_status(completed["direct"])
            if code != 0:
                failure = code
            results.append({"invocation": name, "status": "completed" if code == 0 else "failed",
                            "exit": code, "log": log.name, "sha256": completed["sha256"],
                            "direct": completed["direct"]})
        else:
            reason = "standing gate stopped before this invocation"
            if index <= len(started):
                event = get_json(started[index - 1])
                require(failure is None and started[index - 1].name == prefix + ".started.json" and
                        event["invocation"] == name, "interrupted event breaks standing execution order")
                reason = "invocation started but has no direct status"
            results.append({"invocation": name, "status": "unverified", "reason": reason})
    if failure is None and aggregate == 0:
        require(steps == len(registered), "aggregate success cannot fill missing command records")
        require(len(started) == steps, "aggregate success with an unfinished command")
    if failure is not None:
        require(len(started) == steps, "gate attempted a command after a recorded child failure")
        # The outer gates_cmd layer maps a single failed gate to status 1,
        # while a gate result of 3 explicitly skips and exits 0. Neither can
        # change the recorded child status or qualify the remaining commands.
        if plan.get("executionMode") == "raw-case-chain-v1":
            require(aggregate == failure, "child failure and raw aggregate exit disagree")
        elif failure == 3:
            require(aggregate == 0 and gate_reported_skip(gate_log),
                    "child skip lacks the standing gate's matching skip footer")
        else:
            require(aggregate == 1, "child failure and normalized aggregate exit disagree")
    require(aggregate == 0 or steps < len(registered) or failure is not None,
            "aggregate failed after the final registered command reported success")
    return results


def seal(args):
    out = args.out.resolve()
    plan = get_json(out / "registration.json")
    repo = Path(plan["repo"])
    exact_tree(repo, plan["tree"])
    checker = standing_checker(repo)
    profile = plan.get("profile", PORTABLE)
    hosted = plan.get("executionScope") == "hosted-cpu"
    if hosted:
        require(plan.get("deviceCasesPending") == checker.hosted_device_cases(repo),
                "the hosted device-only registry changed during capture")
    require(plan["commands"] == registered_commands(repo, checker, profile, hosted) and plan["gateSha256"] == sha(repo / GATE) and
            plan["checkerSha256"] == sha(repo / CHECKER), "standing source changed during acquisition")
    require(plan["scriptSha256"] == {row["invocation"]: sha(repo / row["script"]) for row in plan["commands"]},
            "a registered browser script changed during acquisition")
    after, after_raw = bind_product(args.after_proof, args.after_sha256, plan["tree"])
    before = plan["productBefore"]
    archived, _ = bind_product(out / "product-before.json", before["proofSha256"], plan["tree"])
    require(archived == before, "archived pre-gate proof differs")
    require(sha(Path(plan["viewer"])) == after["productIdentity"]["binarySha256"], "post-gate viewer bytes differ")
    for field in ("productIdentity", "artifactDigest", "assets", "waveformAssets", "mpeg2Assets"):
        require(before[field] == after[field], "product identity changed during the standing gate")
    aggregate = get_json(out / "gate.direct.json")
    gate_log = out / "gate.log"
    require(aggregate["log"] == gate_log.name and sha(gate_log) == aggregate["sha256"], "aggregate output changed")
    rows = sealed_rows(out, plan, shell_status(aggregate["direct"]), gate_log)
    extra = {}
    if hosted:
        extra.update({"executionScope": "hosted-cpu", "deviceCasesPending": plan["deviceCasesPending"]})
    if profile == EQUIPPED:
        require(aggregate["direct"] == {"status": 0, "signal": None} and len(rows) == len(plan["commands"]) and
                all(row["status"] == "completed" and row["direct"] == {"status": 0, "signal": None} for row in rows) and rows[-1]["invocation"] == NATIVE,
                "equipped standing seal requires every registered direct command green")
        last = rows[-1]
        ordinal = f"{len(rows):02d}"
        binding = get_json(out / f"{ordinal}.native.json")
        event = get_json(check_sidecar(out, binding["startedReceipt"], f"{ordinal}.started.json"))
        require(event["nativeBindings"] == equipped_environment(out, plan["nativeCapture"]) and
                event["environment"]["OCELLI_VIEWER_BINARY"] == event["resolved"]["binary"],
                "sealed native command used another execution environment")
        for key, name in {"directReceipt": f"{ordinal}.direct.json", "report": NATIVE_REPORT, "assetManifest": ASSETS_FILE}.items():
            check_sidecar(out, binding[key], name)
        preflight_before = get_json(check_sidecar(out, binding["preflightBefore"], "native-preflight-before.json"))
        preflight_after = get_json(check_sidecar(out, binding["preflightAfter"], "native-preflight-after.json"))
        require(binding == bind_native_completion(out, plan, preflight_before, preflight_after, ordinal),
                "native completion no longer matches the observed direct command")
        last["nativeVideo"] = binding
        extra["profile"] = EQUIPPED
    if profile == EQUIPPED_NO_NATIVE:
        require(aggregate["direct"] == {"status": 0, "signal": None} and len(rows) == len(plan["commands"]) and
                all(row["status"] == "completed" and row["direct"] == {"status": 0, "signal": None} for row in rows) and
                all(row["invocation"] != NATIVE for row in rows),
                "equipped standing seal requires every portable direct command green")
        record = plan["equippedHost"]["record"]
        extra["profile"] = EQUIPPED_NO_NATIVE
        extra["nativeVideo"] = {"state": record["state"], "reason": record["reason"],
                                "invocations": record["invocations"], "cases": record["cases"],
                                "workflows": native_workflows(repo)}
    if profile != PORTABLE:
        host = plan["equippedHost"]
        require(resolve_native_video(repo, Path(plan["viewer"])) == host["record"],
                "native video capability changed during the standing gate")
        require(host_preflight(repo, host["chrome"]["chrome"], host["record"]["host"]) == host["chrome"],
                "Chrome stable identity changed during the standing gate")
        extra["equippedHost"] = host
    if "namedCapture" in plan:
        extra["namedCapture"] = seal_named(out, plan, rows)
    receipt = out / "standing-receipt.json"
    with (out / "product-after.json").open("xb") as stream:
        stream.write(after_raw)
    temporary = out / "standing-receipt.pending.json"
    new_json(temporary, {**extra, "tree": plan["tree"], "artifactDigest": before["artifactDigest"], "runs": rows,
                         "aggregate": aggregate, "registrationSha256": sha(out / "registration.json"),
                         "productProofs": {"beforeSha256": before["proofSha256"], "afterSha256": after["proofSha256"]}})
    if hosted:
        counts = checker.check(plan["commands"], temporary, plan["tree"],
                               hosted_pending=checker.hosted_device_cases(repo))
    else:
        counts = checker.check(plan["commands"], temporary, plan["tree"], profile)
    os.link(temporary, receipt)
    temporary.unlink()
    print(json.dumps(counts, sort_keys=True))
    return 0


def main():
    if len(sys.argv) > 1 and sys.argv[1] == "_command":
        out, node, binary, python, fusion, *argv = sys.argv[2:]
        return capture_invocation(Path(out), node, binary, python, fusion, argv)
    parser = argparse.ArgumentParser(description=__doc__)
    actions = parser.add_subparsers(dest="action", required=True)
    run = actions.add_parser("capture")
    run.add_argument("--repo", type=Path, required=True)
    run.add_argument("--tree", required=True)
    run.add_argument("--out", type=Path, required=True)
    run.add_argument("--viewer", type=Path, required=True)
    run.add_argument("--before-proof", type=Path, required=True)
    run.add_argument("--before-sha256", required=True)
    run.add_argument("--profile", choices=PROFILES, default=PORTABLE)
    run.add_argument("--native-video-record", type=Path)
    run.add_argument("--native-video-record-sha256")
    run.add_argument("--video-corpus", type=Path)
    run.add_argument("--native-preflight", type=Path)
    run.add_argument("--native-preflight-sha256")
    run.add_argument("--chrome-version")
    run.add_argument("--all-named", action="store_true")
    run.add_argument("--hosted-cpu", action="store_true")
    run.add_argument("--mpeg2-fixtures", type=Path)
    run.add_argument("--mpeg2-fixture-manifest", type=Path)
    run.add_argument("--named", action="append", default=[], metavar="INVOCATION",
                     help="collect existing named packets in this registered command")
    finish = actions.add_parser("seal")
    finish.add_argument("--out", type=Path, required=True)
    finish.add_argument("--after-proof", type=Path, required=True)
    finish.add_argument("--after-sha256", required=True)
    args = parser.parse_args()
    return capture(args) if args.action == "capture" else seal(args)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (KeyError, OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f"standing capture: {error}", file=sys.stderr)
        sys.exit(98)
