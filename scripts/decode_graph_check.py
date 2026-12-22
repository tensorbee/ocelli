#!/usr/bin/env python3
"""F-110. The decode build does not link wgpu or Naga.

F-202 gives it the Part 10 parser and the image codecs, pinned by name.

The render build still does. F-241's video worker links the renderer beside
the demuxer and is measured by its own budget. F-203's volume worker links
the renderer beside the parser, the image codecs and `ocelli-volume` and is
measured by its own budget. wasm-opt stays a flag list.
On wasm32 the wgpu feature set is the one D-27 records.
"""

from __future__ import annotations

import re
import subprocess
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
WASM_CRATE = ROOT / "crates" / "ocelli-wasm" / "Cargo.toml"
RENDER_CRATE = ROOT / "crates" / "ocelli-render" / "Cargo.toml"
COMPUTE_CRATE = ROOT / "crates" / "ocelli-compute" / "Cargo.toml"

WASM_FEATURES = {"std", "parking_lot", "wgsl", "webgpu", "webgl"}
NATIVE_FEATURES = {
    "std", "parking_lot", "dx12", "metal", "gles", "vulkan", "wgsl", "webgpu",
}
# D-33, F-238. What the SHIPPED native table must keep: the D-27 native set
# minus `metal`, which moves to a forwarding feature so the shipped archive
# can build without it. `gles` stays, measured: on Apple the `gles` chain
# never reaches wgpu-hal's own `gles`, so no objc2 crate follows it.
SHIPPED_NATIVE_FEATURES = NATIVE_FEATURES - {"metal"}
NATIVE_CFG = 'cfg(not(target_arch = "wasm32"))'
WASM_CFG = 'cfg(target_arch = "wasm32")'
# D-27, F-110. The decode graph names none of these, which covers every
# wgpu crate as well as the renderer and its viewport. F-241's video bridge
# lives in its own `video-worker` module, which the video graph check below
# pins to the demuxer and the conversion. F-202 gives the decode module the
# codec crate for its image decoders, and the pinned set below bounds it.
DECODE_PACKAGE = re.compile(
    r"(?:^|\s)(wgpu(?:-[a-z]+)*|naga|ocelli-render|ocelli-viewport) v")
# F-202. The decode worker is the remote route's decoder: it parses the
# Part 10 instance and decodes its frame, so it carries the parser and the
# image codecs, and still no wgpu, Naga or renderer. The feature is pinned
# to the approved exact set, the four entries F-202's plan names.
DECODE_FEATURES = {
    "dep:ocelli-dicom", "dep:ocelli-codec", "dep:ocelli-pixel",
    "ocelli-codec/image",
}
# F-203. The volume worker is the render surface beside the decoder, so it
# implies `render-worker` and names the decode route's exact codec and
# parser edges plus volume assembly and F-251's categorical labelmap
# provider. F-129 also admits the volume worker's direct compute edge.
# The exact feature set names the direct worker edges.
VOLUME_FEATURES = {
    "render-worker", "dep:ocelli-volume", "dep:ocelli-seg", "dep:ocelli-dicom",
    "dep:ocelli-codec", "dep:ocelli-pixel", "ocelli-codec/image",
    "dep:ocelli-compute", "web-sys/WebGl2RenderingContext", "web-sys/WebGlSync",
}
# F-203. The volume graph is the render graph plus the decode route's
# pinned packages. `DECODE_ALLOWED` bounds the decode half and the render
# walk bounds the renderer's half. `ocelli-volume` is already in the
# render graph, through `ocelli-render` and `ocelli-viewport`, so this
# set subtracts nothing on the tree as it stands and the package-set
# subtraction cannot see the route's edge at all: what the volume-worker
# feature adds is the direct edge from `ocelli-wasm`, which the depth-1
# walk beside the graph check asserts.
VOLUME_ALLOWED = {"ocelli-volume", "ocelli-seg", "ocelli-compute"}
# F-259. The lazy module graphs resolve this parser and boundary set.
# F-330 adds the document worker, which is the parser plus the JSON and
# content-tree types and nothing else. Its exact feature set is checked
# below, and its resolved graph is bounded by the same allowed set.
DICOM_READER_FEATURES = ("conformance-worker", "waveform-worker",
                         "document-worker")
DOCUMENT_WORKER_FEATURES = {
    "dep:ocelli-dicom", "dep:serde", "dep:serde_json",
}
WORKER_FEATURES = (
    "video-worker", "decode-worker", "mpeg2-worker", "volume-worker",
    *DICOM_READER_FEATURES,
)
DICOM_READER_ALLOWED = {
    "adler2", "bumpalo", "bytemuck", "bytemuck_derive", "byteorder",
    "byteordered", "cfg-if", "chrono", "crc32fast", "dicom-core",
    "dicom-dictionary-std", "dicom-encoding", "dicom-object", "dicom-parser",
    "dicom-transfer-syntax-registry", "either", "encoding",
    "encoding-index-japanese", "encoding-index-korean",
    "encoding-index-simpchinese", "encoding-index-singlebyte",
    "encoding-index-tradchinese", "encoding_index_tests", "flate2", "fnv",
    "futures-core", "futures-task", "futures-util", "glam", "heck", "itertools",
    "itoa", "js-sys", "lazy_static", "libm", "memchr", "miniz_oxide",
    "num-traits", "ocelli-cache", "ocelli-core", "ocelli-dicom", "ocelli-pixel",
    "ocelli-wasm", "once_cell", "pin-project-lite", "proc-macro2", "quote",
    "safe-transmute", "serde", "serde_core", "serde_derive", "serde_json",
    "simd-adler32", "slab", "smallvec", "snafu", "snafu-derive", "syn",
    "thiserror", "thiserror-impl", "tracing", "tracing-attributes",
    "tracing-core", "unicode-ident", "uriparse", "wasm-bindgen",
    "wasm-bindgen-futures", "wasm-bindgen-macro",
    "wasm-bindgen-macro-support", "wasm-bindgen-shared", "web-sys", "zmij",
}
# F-202, operator ruling of 2026-11-20. Every package the decode graph
# names, measured with `cargo tree -p ocelli-wasm --target
# wasm32-unknown-unknown --no-default-features --features decode-worker -e
# normal` on 2026-11-20. The whole set is pinned by name rather than its
# difference from the render graph, so a crate the render graph later gains
# does not widen what the decode module may link, and a later codec or
# parser dependency names a package outside this list and turns the guard
# red.
DECODE_ALLOWED = {
    "adler2", "alloc-no-stdlib", "alloc-stdlib", "anyhow",
    "brotli-decompressor", "bumpalo", "bytemuck", "bytemuck_derive",
    "byteorder", "byteordered", "cfg-if", "chrono", "crc32fast",
    "dicom-core", "dicom-dictionary-std", "dicom-encoding", "dicom-object",
    "dicom-parser", "dicom-transfer-syntax-registry", "either", "encoding",
    "encoding-index-japanese", "encoding-index-korean",
    "encoding-index-simpchinese", "encoding-index-singlebyte",
    "encoding-index-tradchinese", "encoding_index_tests", "flate2", "fnv",
    "futures-core", "futures-task", "futures-util", "glam", "heck",
    "itertools", "itoa", "jpeg-decoder", "js-sys", "jxl-bitstream",
    "jxl-coding", "jxl-color", "jxl-frame", "jxl-grid", "jxl-image",
    "jxl-jbr", "jxl-modular", "jxl-oxide", "jxl-oxide-common", "jxl-render",
    "jxl-threadpool", "jxl-vardct", "lazy_static", "libm", "memchr",
    "miniz_oxide", "num-traits", "ocelli-cache", "ocelli-codec",
    "ocelli-core", "ocelli-dicom", "ocelli-pixel", "ocelli-wasm",
    "once_cell", "openjph-core", "oxideav-core", "oxideav-mjpeg",
    "pin-project-lite", "proc-macro2", "quote", "ritk-codecs",
    "safe-transmute", "serde", "serde_core", "serde_derive", "serde_json",
    "simd-adler32", "slab", "smallvec", "snafu", "snafu-derive", "syn",
    "thiserror", "thiserror-impl", "tracing", "tracing-attributes",
    "tracing-core", "unicode-ident", "uriparse", "wasm-bindgen",
    "wasm-bindgen-futures", "wasm-bindgen-macro",
    "wasm-bindgen-macro-support", "wasm-bindgen-shared", "web-sys", "zmij",
}
# F-241's R5. The packages the video graph may name beyond the render
# graph's own: the demuxer, the conversion, the local Part 10 input
# seam's parser provider, and the query engine's own local geometry
# provider. The parser set is PINNED by name, not exempted as a whole
# edge: these 34 packages are the actual additions the reviewed
# `dep:ocelli-dicom` edge carries into the wasm32 normal video graph
# (`cargo tree -p ocelli-wasm --target wasm32-unknown-unknown --features
# video-worker --no-default-features -e normal`), measured 2026-11-16
# against the render graph and the demuxer's own `video`-feature graph. A
# later parser dependency growth names a package outside this list and
# turns the guard red, which is the same ratchet the image decoders sit
# behind: `jxl-oxide`, `jpeg-decoder`, `openjph-core`, `ritk-codecs` and
# their carriers are none of these names and stay refused. `ocelli-geom`
# is not part of that parser set: it is this workspace's own local
# geometry provider, added by the approved graph change (root
# root-geom-graph-approved, video normal graph 112 to 113, only
# `ocelli-geom 0.1.0` added, no external package or version growth,
# Cargo.lock unchanged) so the promoted query engine can compile, and it
# is pinned here as that exact architecture, not as an exemption.
VIDEO_ALLOWED = {
    "ocelli-codec", "ocelli-pixel",
    "adler2", "byteorder", "byteordered", "chrono", "crc32fast",
    "dicom-core", "dicom-dictionary-std", "dicom-encoding", "dicom-object",
    "dicom-parser", "dicom-transfer-syntax-registry", "either", "encoding",
    "encoding-index-japanese", "encoding-index-korean",
    "encoding-index-simpchinese", "encoding-index-singlebyte",
    "encoding-index-tradchinese", "encoding_index_tests", "flate2", "fnv",
    "heck", "itertools", "lazy_static", "miniz_oxide", "ocelli-dicom",
    "ocelli-geom",
    "safe-transmute", "simd-adler32", "snafu", "snafu-derive", "tracing",
    "tracing-attributes", "tracing-core", "uriparse",
}


def load(path: Path) -> dict:
    return tomllib.loads(path.read_text())


def target_wgpu(manifest: dict, cfg: str) -> object:
    try:
        return manifest["target"][cfg]["dependencies"]["wgpu"]
    except (KeyError, TypeError):
        return None


def check_wasm_opt(manifest: dict) -> list[str]:
    try:
        flags = manifest["package"]["metadata"]["wasm-pack"]["profile"]["release"]["wasm-opt"]
    except (KeyError, TypeError):
        return ["wasm-opt is absent from the ocelli-wasm release profile"]
    if flags is False or not isinstance(flags, list) or not flags:
        return ["wasm-opt must stay a non-empty flag list"]
    if any(not isinstance(flag, str) for flag in flags):
        return ["wasm-opt flags must be strings"]
    return []


def check_features(manifest: dict) -> list[str]:
    features = manifest.get("features")
    if not isinstance(features, dict):
        return ["ocelli-wasm declares no features"]
    problems = []
    default = features.get("default")
    if default != ["render-worker"]:
        problems.append("the default feature must be render-worker only")
    if "decode-worker" not in features:
        problems.append("decode-worker is not a feature")
    elif set(features["decode-worker"] or []) != DECODE_FEATURES:
        problems.append(
            "decode-worker must enable exactly the F-202 decode edges "
            "ocelli-dicom, ocelli-codec, ocelli-pixel and ocelli-codec/image, "
            "and nothing else")
    if "volume-worker" not in features:
        problems.append("volume-worker is not a feature")
    elif set(features["volume-worker"] or []) != VOLUME_FEATURES:
        problems.append(
            "volume-worker must enable exactly the reviewed volume worker edges "
            "render-worker, ocelli-volume, ocelli-seg, ocelli-dicom, ocelli-codec, "
            "ocelli-compute, ocelli-pixel, ocelli-codec/image, web-sys/WebGl2RenderingContext "
            "and web-sys/WebGlSync, and nothing else")
    render = features.get("render-worker")
    if not isinstance(render, list):
        problems.append("render-worker is not a feature list")
    else:
        # F-241. AC21's measure-first verdict moved the video bridge to the
        # third `video-worker` module, so the render set is exactly what
        # F-110 recorded again. Any dependency outside it is refused.
        needed = {"dep:ocelli-render", "dep:ocelli-viewport", "dep:wgpu"}
        if set(render) != needed:
            problems.append(
                "render-worker must enable ocelli-render, ocelli-viewport "
                "and wgpu, and nothing else")
    video = features.get("video-worker")
    if not isinstance(video, list):
        problems.append("video-worker is not a feature list")
    else:
        # F-241. The video worker is the render surface beside the decoder
        # and the 4:2:0 conversion's wasm entry, and nothing else. The
        # web-sys entries are the bridge's own WebCodecs bindings, which
        # ride this feature so the render and decode modules enable none of
        # them. The local Part 10 input seam adds the parser provider
        # ocelli-dicom, the reviewed third edge: the render worker enables
        # none of it, the decode worker reaches it only through F-202's
        # exact set above, and the loop below still refuses the
        # demuxer named from any feature outside this route. The approved
        # graph change adds the workspace's own local geometry provider
        # ocelli-geom as the fourth edge, which the promoted query engine
        # compiles against: again video-worker only, render and decode
        # enable none of it, and it is the named architecture pin above,
        # not a widened route.
        needed = {
            "render-worker", "dep:ocelli-codec", "dep:ocelli-pixel",
            "dep:ocelli-dicom",
            # F-241's owned kind2 DICOMweb context codec. Both are already
            # resolved in the video and render graphs at the lock's own
            # versions, so the resolved package set does not move. The edge
            # names them here so only this feature links them from
            # ocelli-wasm itself.
            "dep:serde", "dep:serde_json",
            "dep:ocelli-geom",
            "web-sys/VideoDecoder",
            "web-sys/VideoDecoderConfig",
            "web-sys/VideoDecoderInit",
            "web-sys/VideoDecoderSupport",
            "web-sys/EncodedVideoChunk",
            "web-sys/EncodedVideoChunkInit",
            "web-sys/EncodedVideoChunkType",
            "web-sys/VideoFrame",
            "web-sys/VideoPixelFormat",
            "web-sys/PlaneLayout",
            "web-sys/DomRectReadOnly",
        }
        if set(video) != needed:
            problems.append(
                "video-worker must enable render-worker, the F-241 video "
                "edges ocelli-codec, ocelli-pixel and ocelli-dicom, the "
                "approved local geometry edge ocelli-geom and the bridge's "
                "web-sys bindings, and nothing else")
    # F-242. The MPEG-2 module is the video build plus the decoder, so the
    # feature implies video-worker and enables nothing of its own: no
    # dependency edge moves, and the demuxer-naming loop below counts the
    # video route as exactly two names.
    mpeg2 = features.get("mpeg2-worker")
    if mpeg2 is None:
        problems.append("mpeg2-worker is not a feature")
    elif mpeg2 != ["video-worker"]:
        problems.append(
            "mpeg2-worker must enable video-worker and nothing else")
    for name in DICOM_READER_FEATURES:
        if name == "document-worker":
            if set(features.get(name) or []) != DOCUMENT_WORKER_FEATURES:
                problems.append(
                    "document-worker must enable exactly the document "
                    "codec edges ocelli-dicom, serde and serde_json, and "
                    "nothing else")
        elif features.get(name) != ["dep:ocelli-dicom"]:
            problems.append(f"{name} must enable only ocelli-dicom")
    # Owned worker features have exact sets above. Other features cannot
    # activate them or their codec and parser directly. This includes weak
    # dependency edges whose effects only appear in combined features.
    for name, enabled in features.items():
        if name in WORKER_FEATURES:
            continue
        for entry in enabled or []:
            if entry in WORKER_FEATURES:
                problems.append(
                    f"feature {name} enables {entry} from outside its route")
            if entry == "dep:ocelli-codec" or entry.startswith(
                ("ocelli-codec/", "ocelli-codec?/")
            ):
                problems.append(
                    f"feature {name} names ocelli-codec outside the video route")
            if entry == "dep:ocelli-dicom" or entry.startswith(
                ("ocelli-dicom/", "ocelli-dicom?/")
            ):
                problems.append(
                    f"feature {name} names ocelli-dicom outside the video route")
    return problems


def check_trimmed(name: str, manifest: dict, native_webgl: bool,
                  shipped: bool = False,
                  forward_metal: bool | None = None) -> list[str]:
    problems = []
    # `forward_metal` defaults to `shipped`: the crate judged against the
    # shipped table is the one whose `metal` forwarding is required. A crate
    # outside the shipped graph can pass `forward_metal=False` to be judged
    # against the same table without the forwarding.
    if forward_metal is None:
        forward_metal = shipped
    wasm = target_wgpu(manifest, WASM_CFG)
    native = target_wgpu(manifest, NATIVE_CFG)
    if not isinstance(wasm, dict):
        problems.append(f"{name} has no wasm32 wgpu dependency")
    else:
        if wasm.get("default-features") is not False:
            problems.append(f"{name} wasm32 wgpu still uses default features")
        if set(wasm.get("features") or []) != WASM_FEATURES:
            problems.append(f"{name} wasm32 wgpu features are not the D-27 set")
    if not isinstance(native, dict):
        problems.append(f"{name} has no native wgpu dependency")
    else:
        native_features = set(native.get("features") or [])
        # D-27 keeps `metal` in the table for the crates whose native graph is
        # development-only. D-33 moves it to a forwarding feature on the
        # renderer, which the shipped archive is built from, and this half
        # asserts both halves of that: the table keeps every shipped backend,
        # and the manifest still forwards `metal` to wgpu so development can
        # restore the D-27 set. The shipped set is a floor, not the exact
        # table: a table that drops one of its backends is refused, and one
        # that names more is not. `ocelli-compute` is judged against that
        # floor without being in the shipped graph, and names no forwarding
        # feature, because nothing depends on it there and a flag with no
        # named user is forbidden.
        required = SHIPPED_NATIVE_FEATURES if shipped else NATIVE_FEATURES
        if not required <= native_features:
            problems.append(f"{name} native wgpu drops a default backend")
        if native_webgl and "webgl" not in native_features:
            problems.append(f"{name} native wgpu does not enable webgl")
    if forward_metal:
        forwarded = (manifest.get("features") or {}).get("metal")
        if forwarded != ["wgpu/metal"]:
            problems.append(
                f"{name} does not forward metal to wgpu, so the D-27 native "
                f"set is unreachable in development")
    return problems


def manifests() -> list[str]:
    wasm = load(WASM_CRATE)
    problems = check_wasm_opt(wasm)
    problems += check_features(wasm)
    problems += check_trimmed("ocelli-wasm", wasm, False)
    # D-33. The renderer is the crate the shipped native archive is built
    # from, so its table is judged against the shipped set and its `metal`
    # forwarding is required. The compute crate is not in the shipped graph,
    # but it shares the renderer's device, so its table is held to the
    # shipped set as a floor for the day it joins one. It names no `metal`
    # feature: nothing depends on it there, and a flag with no named user is
    # forbidden.
    problems += check_trimmed("ocelli-render", load(RENDER_CRATE), True,
                              shipped=True)
    problems += check_trimmed("ocelli-compute", load(COMPUTE_CRATE), False,
                              shipped=True, forward_metal=False)
    return problems


def cargo_tree(extra: list[str]) -> tuple[int, str]:
    command = [
        "cargo", "tree", "--color=never", "-p", "ocelli-wasm",
        "--target", "wasm32-unknown-unknown",
        "-e", "normal", *extra,
    ]
    result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
    # Cargo prints download and index progress on stderr even on success.
    # Keep that stream for errors and only parse stdout for a graph.
    text = result.stdout if result.returncode == 0 else result.stdout + result.stderr
    return result.returncode, text


def wgpu_features(target: str | None) -> tuple[int, set[str]]:
    """Features Cargo resolved for wgpu on one target.

    This is the workspace resolve, not the `ocelli-wasm` package graph.
    A shared dependency outside a target table shows up here and not in
    `cargo tree -p ocelli-wasm`.
    """
    command = [
        "cargo", "tree", "--color=never", "-e", "normal",
        "--prefix", "none", "--format", "{p}|{f}",
    ]
    if target is not None:
        command.extend(["--target", target])
    result = subprocess.run(command, cwd=ROOT, capture_output=True, text=True)
    features: set[str] = set()
    for raw in result.stdout.splitlines():
        line = raw.strip()
        if line.endswith("(*)"):
            line = line[: -len("(*)")].rstrip()
        if not line.startswith("wgpu "):
            continue
        _package, _, field = line.partition("|")
        features.update(part.strip() for part in field.split(",") if part.strip())
    return result.returncode, features


def classify_workspace(wasm_code: int, wasm: set[str],
                       host_code: int, host: set[str]) -> list[str]:
    """wasm32 must not resolve a native backend. The host must keep them."""
    problems = []
    if wasm_code != 0:
        problems.append("wasm32 workspace resolve did not run")
    else:
        banned = sorted({"dx12", "metal", "gles", "vulkan", "glsl", "spirv"} & wasm)
        if banned:
            problems.append(
                "wasm32 workspace resolve enables " + ", ".join(banned))
        missing = sorted(WASM_FEATURES - wasm)
        if missing:
            problems.append(
                "wasm32 workspace resolve drops " + ", ".join(missing))
    if host_code != 0:
        problems.append("host workspace resolve did not run")
    else:
        missing = sorted((NATIVE_FEATURES | {"webgl"}) - host)
        if missing:
            problems.append(
                "host workspace resolve drops " + ", ".join(missing))
        banned = sorted({"glsl", "spirv"} & host)
        if banned:
            problems.append(
                "host workspace resolve enables " + ", ".join(banned))
    return problems


def workspace() -> list[str]:
    wasm_code, wasm = wgpu_features("wasm32-unknown-unknown")
    host_code, host = wgpu_features(None)
    return classify_workspace(wasm_code, wasm, host_code, host)


def classify_graph(decode_code: int, decode: str,
                   render_code: int, render: str) -> list[str]:
    problems = []
    if decode_code != 0:
        problems.append("decode-worker graph did not resolve")
    else:
        hit = sorted(set(DECODE_PACKAGE.findall(decode)))
        if hit:
            problems.append(
                "decode-worker still links " + ", ".join(hit))
        # F-202. The resolved walk is bounded by the pinned set, so a
        # dependency added anywhere the decode build reaches cannot ride
        # past the manifest scan.
        extra = sorted(_package_names(decode) - DECODE_ALLOWED)
        if extra:
            problems.append(
                "the decode graph links crates outside the reviewed "
                "route: " + ", ".join(extra))
    if render_code != 0:
        problems.append("render-worker graph did not resolve")
    elif "wgpu v" not in render:
        problems.append("the default wasm graph does not link wgpu")
    elif "ocelli-dicom v" in render:
        problems.append("the default wasm graph links ocelli-dicom")
    return problems


def graphs() -> list[str]:
    decode_code, decode = cargo_tree([
        "--no-default-features", "--features", "decode-worker",
    ])
    render_code, render = cargo_tree([])
    video_code, video = cargo_tree([
        "--no-default-features", "--features", "video-worker",
    ])
    volume_code, volume = cargo_tree([
        "--no-default-features", "--features", "volume-worker",
    ])
    # S2 of the slice C1 review, pass 1. `ocelli-volume` is already in
    # the render graph, so the full walk cannot see the feature's own
    # edge. The depth-1 walk is the root's own dependency list, and a
    # dropped `dep:ocelli-volume` disappears from it.
    volume_direct_code, volume_direct = cargo_tree([
        "--no-default-features", "--features", "volume-worker", "--depth", "1",
    ])
    dicom_reader_problems = []
    for worker in DICOM_READER_FEATURES:
        code, tree = cargo_tree(["--no-default-features", "--features", worker])
        dicom_reader_problems.extend(classify_dicom_reader_graph(worker, code, tree))
    return dicom_reader_problems + classify_graph(
        decode_code, decode, render_code, render) + [
        f"video graph: {problem}"
        for problem in classify_video_graph(video_code, video,
                                            render_code, render)
    ] + [
        f"volume graph: {problem}"
        for problem in classify_volume_graph(volume_code, volume,
                                             render_code, render,
                                             volume_direct_code,
                                             volume_direct)
    ]


def classify_dicom_reader_graph(worker: str, code: int, tree: str) -> list[str]:
    if code != 0:
        return [f"{worker} graph did not resolve"]
    packages = _package_names(tree)
    problems = []
    if "ocelli-dicom" not in packages:
        problems.append(f"{worker} does not link the parser")
    extra = sorted(packages - DICOM_READER_ALLOWED)
    if extra:
        problems.append(f"{worker} links crates outside the reviewed route: "
                        + ", ".join(extra))
    return problems


def classify_video_graph(video_code: int, video: str,
                         render_code: int, render: str) -> list[str]:
    """F-241's third module keeps the renderer and names the demuxer.

    The graph is also bounded: it may name nothing the render graph does
    not, except the reviewed video edges. An image decoder the demuxer's
    default features would drag in links a package the render graph lacks
    and is refused by name.
    """
    problems = []
    if video_code != 0:
        problems.append("video-worker graph did not resolve")
        return problems
    if "wgpu v" not in video:
        problems.append("the video graph does not link wgpu")
    if "ocelli-codec v" not in video:
        problems.append("the video graph does not link the demuxer")
    if render_code == 0:
        render_packages = _package_names(render)
        video_packages = _package_names(video)
        extra = sorted(video_packages - render_packages - VIDEO_ALLOWED)
        if extra:
            problems.append(
                "the video graph links crates outside the reviewed route: "
                + ", ".join(extra))
    return problems


def classify_volume_graph(volume_code: int, volume: str,
                          render_code: int, render: str,
                          direct_code: int, direct: str) -> list[str]:
    """F-203's fifth module links the renderer beside the volume surface.

    The volume build is the render build plus the decode route's pinned
    packages. `DECODE_ALLOWED` bounds the decode half by name and the
    render walk bounds the renderer's half, so a dependency added
    anywhere the volume build reaches names a package outside both and
    is refused by name. The volume crate itself is already in the render
    graph through `ocelli-render` and `ocelli-viewport`, so the
    package-set subtraction sees nothing of this route's edge: the
    direct edge the `volume-worker` feature adds is asserted against the
    depth-1 walk of the volume build, where only the root's own
    dependency list appears.
    """
    problems = []
    if volume_code != 0:
        problems.append("volume-worker graph did not resolve")
        return problems
    if direct_code != 0:
        problems.append("the volume build's direct walk did not resolve")
    else:
        if "ocelli-volume v" not in direct:
            problems.append(
                "the volume build does not name ocelli-volume as a direct "
                "dependency")
        if "ocelli-compute v" not in direct:
            problems.append("the volume build does not directly link its reslice compute provider")
    if "wgpu v" not in volume:
        problems.append("the volume graph does not link wgpu")
    if "ocelli-dicom v" not in volume:
        problems.append("the volume graph does not link the parser")
    if "ocelli-volume v" not in volume:
        problems.append("the volume graph does not link ocelli-volume")
    if render_code == 0:
        extra = sorted(_package_names(volume) - _package_names(render)
                       - DECODE_ALLOWED - VOLUME_ALLOWED)
        if extra:
            problems.append(
                "the volume graph links crates outside the reviewed "
                "route: " + ", ".join(extra))
    return problems


def _package_names(tree: str) -> set[str]:
    """The package names of one `cargo tree --prefix none` output.

    The indentation still carries the tree's graphics characters, so they
    are stripped before the name is taken.
    """
    return {
        line.strip(" │├└─").split(" v")[0]
        for line in tree.splitlines()
        if line.strip(" │├└─")
    }


def main() -> int:
    problems = manifests()
    if not problems:
        problems = graphs()
    if not problems:
        problems = workspace()
    if problems:
        print("FAIL: decode graph")
        for problem in problems:
            print(f"  {problem}")
        return 1
    print("OK: decode build has no wgpu or naga, render build keeps wgpu, wasm-opt stays on")
    return 0


if __name__ == "__main__":
    sys.exit(main())
