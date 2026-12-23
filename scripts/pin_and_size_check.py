#!/usr/bin/env python3
"""The exact dependency pins and the wasm size budget. HLD 27.2 R4 and E1.2.

Two checks that share a file because they share a failure mode: both are
about a number nobody looks at until it is wrong.

**The wgpu pin.** HLD section 15.2 pins `wgpu = "=30.0.1"` and says why:

    "The exact wgpu pin is not fussiness. Agents reliably emit wgpu 0.19-era
     pipeline code; a caret range lets that compile against something subtly
     different from what the shader expects."

R4 adds: "treat GPU code that compiles first try with suspicion". A caret or
tilde range on wgpu re-opens exactly the gap the pin closes, so the range form
is refused, not just a wrong version.

**`=` is not the pin. `=` and a full version is.** The S03 sprint review's
third pass measured the residue: this check tested only that the spec starts
with `=`, and `wgpu = "=30"` passed. Cargo reads a partial version after `=`
as a whole band, which is demonstrable rather than a reading of the
documentation:

    wgpu = "=30.0.0"   cargo metadata  -> Downgrading wgpu v30.0.1 -> v30.0.0
    wgpu = "=30"       cargo metadata  -> resolves against 30.0.1, no change
    wgpu = "=30"       cargo update -p wgpu --precise 30.0.0  -> exit 0
    wgpu = "=30.0.1"   cargo update -p wgpu --precise 30.0.0  -> exit 101,
                       "failed to select a version for the requirement"

A spec that both resolves 30.0.1 and permits 30.0.0 is `=30.*`, and two
versions is a range. So an exact pin is `=` followed by a major, a minor and a
patch, and `=30` and `=30.0` are refused with the rest.

**The wasm-bindgen pin.** Added by F-002 and not in section 15.2's list, which
predates the build pipeline story. `wasm-pack` runs a wasm-bindgen CLI whose
version must match the crate version, so a range lets the two drift and the
mismatch reads as a build break rather than as a resolution change.

**How the entry is read, and why it is not a regex.** Cargo accepts two forms,
`wgpu = "=30.0.1"` and `wgpu = { version = "=30.0.1", features = [...] }`.
The first version of this script took the FIRST quoted string in the entry as
the version, which is positional rather than structural, and the S03 sprint
review measured what that costs:

    wgpu = { default-features = false, features = ["=noop"], version = "30" }

printed `OK: wgpu pinned exactly`. The version read was `=noop`, which starts
with `=`, and the real version was a caret range nobody looked at. A hard rule
in CLAUDE.md, "wgpu is pinned exactly", was defeated by the ORDER of the keys.
So the file is parsed with `tomllib` and the version is taken from the
`version` key. A table that declares no version at all is refused rather than
guessed at.

**The published package licences.** The workspace declares `MIT OR
Apache-2.0`, so the generated wasm package must carry both grants. The crate
uses relative symlinks to the repository originals, and this check compares
the generated package bytes with those originals. A copied or stale legal text
is refused rather than treated as equivalent.

**The size budget.** Story E1.2 is "wasm-pack build pipeline with a hard size
budget gate", and Appendix A gate A4 asks whether binary size and cold start
land within budget at all, estimating 3 to 8 MB uncompressed before tuning with
Naga dominating. Unmeasured today, by the HLD's own admission.

So the budget starts as a RECORDED MEASUREMENT rather than a guess. The first
run writes the observed size to `ci/wasm-size-budget.json` and passes. After
that a regression beyond the tolerance fails. A budget invented before the
first measurement would be either meaningless or immediately wrong.

Usage:
  python3 scripts/pin_and_size_check.py                 # pin only
  python3 scripts/pin_and_size_check.py --with-size     # pin + size
  python3 scripts/pin_and_size_check.py --accept-size   # re-baseline render
  python3 scripts/pin_and_size_check.py --accept-decode-size --cause "..."
                                                        # re-baseline decode
"""

from __future__ import annotations

import argparse
import gzip
import hashlib
import json
import os
import re
import subprocess
import sys
import tomllib
from pathlib import Path

import viewer_build_check

ROOT = Path(__file__).resolve().parent.parent
CARGO = ROOT / "Cargo.toml"
BUDGET = ROOT / "ci" / "wasm-size-budget.json"
PKG = ROOT / "crates" / "ocelli-wasm" / "pkg"
DECODE_BUDGET = ROOT / "ci" / "wasm-decode-size.json"
DECODE_PKG = ROOT / "crates" / "ocelli-wasm" / "pkg-decode"
# F-330. The document module is embedded in @ocelli/core, not shipped as a
# separate asset, so its size record is separate from the render and decode
# budgets. It is measured raw and gzip at the same level and tolerance, and
# the package gate also proves the packed Core embeds exactly these bytes.
DOCUMENT_BUDGET = ROOT / "ci" / "wasm-document-size.json"
DOCUMENT_PKG = ROOT / "crates" / "ocelli-wasm" / "pkg-document"
# F-203. The volume worker's pack and its record, beside the decode ones.
# The record is written only by --accept-volume after
# `bin/ocelli.sh wasm-volume` has built pkg-volume, and is never edited
# by hand.
VOLUME_BUDGET = ROOT / "ci" / "wasm-volume-size.json"
VOLUME_PKG = ROOT / "crates" / "ocelli-wasm" / "pkg-volume"
# The decode bindings. Canvas exports belong to the render worker. F-249
# adds the Headers sheet's three: the walk over the staged instance, the row
# JSON's address and its release after the worker's copy out. F-247 adds the
# presentation mask's two: the wire buffer's address, reserved at the
# first masked decode of the staged instance, and the last decode's wire
# length, 0 for an unmasked frame. F-299 adds Part 10 by URL's two: the
# stage of one whole Part 10 object and the staged identity triple the
# worker reads back when the file supplied it. F-300 adds four: the window
# rules with their final five-parameter shape, the staged instance's
# Modality as text, and the VOI LUT item wire's address and length, the
# length 0 for a frame that carries no item.
DECODE_EXPORTS = (
    "install_panic_hook",
    "ocelli_version",
    "panic_record_len",
    "panic_record_ptr",
    "metadata",
    "metadata_ptr",
    "release_metadata",
    "mask_ptr",
    "mask_len",
    "stage_part10",
    "staged_identity",
    "set_window_rules",
    "stage_modality",
    "voi_lut_ptr",
    "voi_lut_len",
)
DECODE_ABSENT = ("attachOffscreenCanvas",)
RITK_VENDOR = ROOT / "vendor" / "ritk-codecs-0.6.0"

RITK_ARCHIVE_SHA256 = "5fb65755a819c6ba38bf8aaf146f4ccc23d2fe217c8161a61bf00517c9d1cce5"
RITK_VCS = "33497ccd55b44e004c0b8314a1bcc2e0fc9cb3ed"
RITK_ADDITIONS = {
    "LICENSE-MIT",
    "LICENSE-APACHE",
    "PACKAGE-INVENTORY.sha256",
    "PATCH-PROVENANCE.md",
}
RITK_INVENTORY_SHA256 = "066d80ffd6b74bd9410df63f1d694c209431be8e3efde37b7c427f71da0cb351"
# The reviewed patch record, rewritten when a patch changes. F-239 added the
# three-component colour decode to the published decoder, F-243 the
# JPEG-LS run-mode, end-of-scan and default-threshold patch, and F-269 a
# comment-only audit whose corrections landed in four jpeg_ls files. On
# 2026-11-24 the F-270 patch's hunks were rustfmt-formatted, which moved the
# digests of eight jpeg_2000 files and of this record beside them.
RITK_PROVENANCE_SHA256 = "e60085c60964f7b87f4c1877ac2f8a594bcd0c2e75e97766cc2308b5d644ace7"
# Every published file this repository has patched, with the exact
# bytes of the reviewed patch. Anything else must stay byte-identical to the
# archive.
RITK_PATCHED_HASHES = {
    # F-329. The separately locked library test graph.
    "Cargo.lock": "23580746df7e9da90b3ac83a6f6dd6088d34574881077a947401a57b195f9be9",
    # F-239 and D-31. The colour decode: three-component LRCP packet walking,
    # the inverse component transform before the level shift, and the exports.
    "src/jpeg_2000/image.rs": "56a1d7c05e2a26ea94e3aa80061e8bf722df1fe7733624c00f7cfc144c1577b6",
    "src/jpeg_2000/mod.rs": "a3e14bca44ec66090df7a1d3a69da08e74f01f2b8cbcd769c9073c300bf7d52a",
    "src/jpeg_2000/packet/reader.rs": "f95bea0f5d64ab501896d1a3f92ddd8d34be920560ac7dfea808b4f5c02e9d54",
    "src/lib.rs": "accfac2f2cfe750a0b8df2f3409e00a46c98ed2eeeef338469a84ad997ed7def",
    # F-270 and D-31. The dequantisation and geometry patch: per-coefficient
    # reconstruction bit-planes, the reversible E-8 midpoint, the E-5 pair
    # expansion, the stored-range clamp for both signednesses, the F.3.3,
    # F.3.6, B-14, B-15 and B.7 origin parity, the origin-aware code-block
    # partition, the named default-precinct boundary refusal, and the
    # synthesized-marker heuristic's removal with its counter, under the
    # operator's option (a) of 2026-11-14. The three published
    # TileCodingParams constructors, the rewritten marker-count test and the
    # restore_clamped_sample rename in image.rs's test are edits to published
    # tests under D-20, recorded in PATCH-PROVENANCE.md.
    "src/jpeg_2000/codestream.rs": "f514a13d20f9bc6c2d6d8cdb07e0f755fc7acccc7c518c0c5d9900150839be62",
    "src/jpeg_2000/ebcot/decoder.rs": "05ab735cecc8c47b7132c197ae88a087797925cf5cf2f08e87254e9857aceb41",
    "src/jpeg_2000/ebcot/tests.rs": "6ec77773fe7a2aae92caad202dd345ab62b1ec6a64f393bb9131f115c7f9a644",
    "src/jpeg_2000/mq_coder/decoder.rs": "da7d6a2d3c97d2812e1d017b5fab498fef2be0adf3a143624b879cac4d941c8f",
    "src/jpeg_2000/packet/mod.rs": "3bc397cd35755295ee916f595e2a46cae848c9890bf36e04556d8638f0b71e21",
    "src/jpeg_2000/packet/tests.rs": "73301a9add2bf7b56f3190cd8ba68af48cf014fabc1097adc2e8b89a17879a9c",
    "src/jpeg_2000/quantization.rs": "5055ba9957ec31cb0928f604d64e7dacefddae275311fa7f0865e5caf1d01e46",
    "src/jpeg_2000/subband.rs": "bd73ae46c1739a404138c8d0e788442ad629642b2700a15eee356c16feffb527",
    "src/jpeg_2000/tests_codestream.rs": "a6031ae4dd03b507761e7e146cc0b4cf278411aae9057800d1cad1d1dd954d1d",
    "src/jpeg_2000/wavelet.rs": "7d16e6f4dae6c64cc01571fd681b25e393e3e3dbd6901513c1282d580161f226",
    "src/jpeg_2000/wavelet_9_7.rs": "55eef664b82c76bfb17345383bce39a84d9e789315ff0078997f2c75a5690978",
    # F-243 and D-20. ITU-T T.87 A.7.1 run mode, the context RESET, the end of
    # scan held to CharLS 2.4.4 and C.2.4.1.1.1 default thresholds, with the
    # encoder's code segment A.16 mirror and one published test edited by the
    # lead's ruling. F-269's comment audit also binds context/mod.rs,
    # encoder.rs and scan.rs, so those three digests carry F-269 comment
    # bytes too.
    "src/jpeg_ls/bitstream.rs": "49367ccb7467dd91b267a2dfe5a1f70f70d872bf28243fdbbf817e9a34a68cbb",
    "src/jpeg_ls/context/mod.rs": "24af96f8abb4e5aae0b94428426c949f41ad85438daae0ff1cfa7a3289986421",
    # F-269. The comment-only audit against ITU-T T.87. First patched under
    # F-269, which edited only this file's test annotations.
    "src/jpeg_ls/context/tests.rs": "b62259de352e6353fc4decc2e9a2e05700246a7d8b87dcfa46935bde66f57f95",
    "src/jpeg_ls/decoder.rs": "d898917107a8d2575a04cc47ba53748785f04c1b661235f283ede6744f8a4b11",
    "src/jpeg_ls/encoder.rs": "8ad43406e62dc7c01ced6744f838b68121ba8f74c99fb96e24c842155abaad75",
    "src/jpeg_ls/scan.rs": "29b9eac0579b3279d883304a2ac739d8034e7e68bd0a6c60289d6e627dbb659f",
    "src/jpeg_ls/tests/conformance.rs": "aee89d4a0a49b21d8f6ebc4229e4458cc4c037300dad36babcb17f08f4acc512",
}
# The manifest-only patch D-20 records, checked as TOML as well as by hash.
RITK_MANIFEST_PATCHED_HASHES = {
    "Cargo.toml": "a4832241153ecc35ddb1de5b246f0a244e2d4d301852944aa09952aba7b306d2",
    "Cargo.toml.orig": "527ba797ed392fed09da5f771c84c6462b59100741ac2177c3223f43c6c176ae",
}
RITK_PATCHED = set(RITK_PATCHED_HASHES) | set(RITK_MANIFEST_PATCHED_HASHES)
RITK_LICENCE_HASHES = {
    "LICENSE-MIT": "8ff8d4621b3a1aa9df7006e0eaeacd5dfb686dcaa328e86c692374fbf2c4874f",
    "LICENSE-APACHE": "b40930bbcf80744c86c46a12bc9da056641d722716c378f5659b9e555ef833e1",
}

# F-244 and D-18. The published dicom-object 0.10.0 package with ONE source
# patch, the `first = false;` line in collector.rs that PS3.5 A.4's empty
# Basic Offset Table needs. The patched file is pinned by its whole digest, so
# a second change beside the first is an undeclared change.
DICOM_OBJECT_VENDOR = ROOT / "vendor" / "dicom-object-0.10.0"
DICOM_OBJECT_ARCHIVE_SHA256 = (
    "0504b87987f0e7624cf7ee063fe7ffdb438c66c092620817fb9bb0f130686b85"
)
DICOM_OBJECT_VCS = "39603cef65da125e47daffbb32310c6826f2f62b"
DICOM_OBJECT_TAG_COMMIT = "2941c54cae434dd63a54d0a5546b3b0df42e9f6c"
DICOM_OBJECT_PUBLISHED_FILES = 13
DICOM_OBJECT_ADDITIONS = {
    "LICENSE-MIT",
    "LICENSE-APACHE",
    "PACKAGE-INVENTORY.sha256",
    "PATCH-PROVENANCE.md",
}
DICOM_OBJECT_INVENTORY_SHA256 = (
    "9097f089c5ad85896529eec52cf5a8edcb45fc57b85ed6bf019894c25c7d9c1d"
)
DICOM_OBJECT_PROVENANCE_SHA256 = (
    "51532f1ee265afc5ae20ef0d4ad61eefca5696c63a1a33c551507c2cbdadf508"
)
DICOM_OBJECT_PATCHED_HASHES = {
    "src/collector.rs":
        "69f08d0ebf59e3d4fe377912d8e0729d79f980d266500d378d49558413620656",
}
DICOM_OBJECT_LICENCE_HASHES = {
    "LICENSE-MIT": "77fbf925c55b05c210868fa639de038b4f01d9a19b9309f7db46f32ce0d5661f",
    "LICENSE-APACHE": "ae8a8e2f408f02b92bbaa5a4b482209288ec1d9dac85b5722b001040f1f13a9d",
}

# F-259. Anchor the original inventories, exact modified bytes and patch
# records outside the vendor tree so a coordinated local rewrite still fails.
RECONSTRUCTION_VENDORS = {
    ("brotli-decompressor", "5.0.3"): (
        "1a0fe9e7c4d39b4e9de68b852907c287936c16722ae40d9c8226f9e76b7be7d9",
        "7f7c5a9ea1b24f340e54d4d7b829aaa87977114fd038f66428a1eedbd6673266",
        {
            "src/decode.rs":
                "3ed6fa81b2303191725c1a216cc9e2cd744a38faf1b66616b84dcd0adc26ca45",
            "src/shared_stream.rs":
                "b3db3feef90820443ff4a44ed793044fe4fd34b72cb85f1165a809dc6aa73db5",
            "src/lib.rs":
                "a7c3d99d68ff1f67fd4a6257f92a8801aa4d27cd75e104d36d44a909d72e096b",
            "src/test.rs":
                "03090201d77daa5be8872bc4a781cd263a73a5b67d8cb466df7743dd1a98466b",
            "src/writer.rs":
                "caff4ebeaf48e927764741ba4d81a6ad0a6de42a005bf2103a4a2b56f5309271",
        },
    ),
    ("jxl-coding", "1.0.1"): (
        "539cf9fbbab38a6972728b2d36026dee96cd4e26b4a88799e58d9aacc7cb3360",
        "82d04549622cd97499eb42c7abd73b98f7705369a57d1a1e98a7f235aed8b5c9",
        {
            "Cargo.toml":
                "8dd5e1785deb3f27e2c2413f01dbbecf949adcfe85c2688dbb4c2b7035bafb03",
            "src/error.rs":
                "41dfa6aed5f0c2e000ff943f088d85c06764a37239f5f03abd4b5b475c65d004",
            "src/lib.rs":
                "8f7167ad477834ce11935da36491cb041b220edda6f0b6d2667f58dfac37d1af",
            "src/permutation.rs":
                "395d66d85881873172007d36fa7196c2a7d652473ce4102ee8a399d76bfdccb5",
            "src/prefix.rs":
                "1335a6a88d31fba0fb964c2e883aba6d4c076e4db4f0b6c750f3ec21fa1c4dfa",
            "src/ans.rs":
                "9f451b1b6dbab234ea87440e7140771564352b3ea2fbc2bb7640f14924c25999",
        },
    ),
    ("jxl-frame", "0.13.3"): (
        "788fd4115e27988a6c955d7b63e3affcbab850b31f72c75fb9fe3acb73dc2955",
        "63309ddcfc02e56b2048734a200cac20a4c17b3c76e572a6385bd8528d785018",
        {
            "src/data/hf_global.rs":
                "e8f4bba871f54a3909b23ab1f0a8c945226d1e22448604b25338dd3ae2050310",
            "src/data/toc.rs":
                "0db8560c811bdba5950890645db72e3a9107695187160837e8ae06ab47c3d10a",
            "src/lib.rs":
                "e0e81043b3ef0bc8daea64eff2c8cc9c3ff8c59052f4117066b35c5b890e25a7",
            "src/data/lf_global.rs":
                "4513ff466420b5959db42615b77728223460c2c6ca2a736dee8f05e1862a6c2f",
            "src/data/lf_group.rs":
                "a9ab06858ca2254ff993bc505f60a03fed024ae5d0943cc6042656f14f36d4a7",
            "src/data/pass_group.rs":
                "2ea6fb49188a800197240344a0bcfdec88e3b743fc6c1da11519c5c6594efab3",
            "src/data/patch.rs":
                "0f8a32c0a1a686dbf29c534b324c115d5f76dd7fdfbea78be1a29a761dd22bbb",
            "src/data/spline.rs":
                "83c1972da737993689d7421e44a8c63931b3b4c72abbf696e24ee722f27e6a53",
            "src/header.rs":
                "9e42712f3bb11cc28a96212adb18072e11d1c61681f2b546208bbf4aa682ad96",
        },
    ),
    ("jxl-grid", "0.6.2"): (
        "b11901b7ad20731942fd2c04412321fe1dbad83c14c0490d4a17c75c9e293bfb",
        "d23586dcaa154daed0d2d051b9a213892f60c68ef7f37f6a0e252d81cac6989a",
        {
            "src/alloc_tracker.rs":
                "16089eacc634204a5ce4309466ad104baed5d1fd349ac561da8657461fde7c3a",
            "src/lib.rs":
                "3ed492a3d1fe03d1b73db8e5e029a1845510242450e5cb3f64da01e5b2a2541c",
            "src/test/mod.rs":
                "6c20d0f744adaf451d9524160a1c65df895ce517485d77c088e5572760e6467e",
            "src/test/subgrids.rs":
                "69c89287f0938c81ad7e105a9426f84f81e126683c7890dc4f2e1c4b2e270c57",
        },
    ),
    ("jxl-image", "0.13.0"): (
        "9d4d5a24336d8d7a6834c8f45bde80fcc292f26bee19b3ff3a4d687acbd6700a",
        "bcc44906c453ad9f6991aadc36383f655d827f7e72e42f29a8a4dfc1b9d9518b",
        {
            "src/lib.rs":
                "a4764708a5abc5c66cdff340bc4a293e62654cfefb1bab90b2ac9c6fea3f3c9d",
        },
    ),
    ("jxl-jbr", "0.2.1"): (
        "2491419148720607228c2795054d0d40435c9f6c8e434e9ef579b179c5efc6fe",
        "5c949ae91e608e2feed9e3e1c43db784f5a2fa2f0bb47a6358e86bf9fe321914",
        {
            "src/bit_writer.rs":
                "acf1939e56802d7872d9652b269153df8434128028964d299005d0b6250f5437",
            "src/bounded_brotli.rs":
                "67d6af8a788fcddf5eba713455ead96f3c2fd5d744a6b2806e815cd0b40b8748",
            "src/error.rs":
                "d9b3040a22f2ea8dc52937a3c347f8356d1c604fbe574eedac96301db6c3e7d4",
            "src/huffman.rs":
                "9f3faccd2f93008c939df93710eeb0fafdc1763e388fda4012424d48df3f5c61",
            "src/lib.rs":
                "ceaa23f75755cfca3fad51355ed1246612831ca1a285af1c5edabf75a8f170de",
            "src/reconstruct/scan.rs":
                "4022a463cf4cdc87b25bdd088c77c1cfff184744c8b112e032f2234662567f71",
            "src/reconstruct.rs":
                "a2d0d169a1a11641f26a8ae01bfc22d5d2a66679c7c9cb569d180667493b01ee",
        },
    ),
    ("jxl-modular", "0.11.3"): (
        "051a4d8136961ed57c9f675e9eb2a411738aba50d91d89fbcc361277f9c46807",
        "e7d91e979d7a7bf04ae46437dcfb0bb392c171058e208ae48500982b17e955e7",
        {
            "src/image.rs":
                "a97aa4d0becbd33ece291773192ff663c0e66d6932756c7c6c5b26fe8754367b",
            "src/lib.rs":
                "628700678e5f69fa6ee16550883dd85ac6758c5a0457e463b0d9c1cfb1025846",
            "src/ma.rs":
                "db4969b585af3886f3bb7121e2c7547a47f63a6684701002d95e7feb11e0a2e5",
            "src/predictor.rs":
                "7a89be39ff1417bad8259edeedcf8ebd0bdcfedd674540f712a945a3c23648c0",
            "src/transform.rs":
                "0d81c7f38d02af94d47c393a8f0dcba5449980a0a318be17a5077aa54ef365aa",
            "src/transform/palette.rs":
                "87c176f3e1bcb834735149362a9e93639315626dd97fdff66c184c13f93646ca",
        },
    ),
    ("jxl-vardct", "0.11.1"): (
        "ecbeabea36d806bb82059b30a3c7636a2759fe9661ecc0793fa6566759487377",
        "865de0cf21321fec077fdb4200ffe63af95c15474419478da0fdde5228865596",
        {
            "src/dequant.rs":
                "6752df0a7beb6b501a786c763a4c2b27613cb054a6419d9cf7e6f904639e824d",
            "src/hf_pass.rs":
                "78f2b9a3c94a4046d78d4175f72d01cb3d8ad1c682d043822c3454bdea5376fe",
            "src/lf.rs":
                "3297942672bd2ab7f892517871b6fdd70ffda1a08fca5920d6205b6f55f8b590",
            "src/hf_metadata.rs":
                "4bdd861897ede3fffe27f991ac589a45df9c6f2ba8de5b5e3837894710bfe02d",
            "src/hf_coeff.rs":
                "666b78fb9a86d7a5cd4ce79778ad71d65f6090df3841943a5a23a870ef96c238",
        },
    ),
    ("jpeg-decoder", "0.3.2"): (
        "67b76f509b7a23fbfa3d8eaf2116620404fb6d08038282f263a404075fb85bf2",
        "e14f5caa68025dd5924d4a95a3743d5a54a8272a8b7a78b15a0a3405037f3da9",
        {
            "src/decoder.rs":
                "d5f19f1f89cc79fc587ddc83107b9d8261e00647b842de455fa30332bac9c91a",
            "src/huffman.rs":
                "cb2425cd83765f3216012ce1d1e6a6da457929249ad09e6fe758c53496123046",
            "src/lib.rs":
                "827bbcfa47e09155899a4daaaa3433d43a6605c174b52bfb34ce14dbfb7976f3",
            "src/parser.rs":
                "39d7a7c605ca4d4954c64947d569b092c0d2877d464471afce920e232efb5ea1",
            "src/upsampler.rs":
                "2442dd037cce3ce48d82af82e9137f62a08448b81b4c71bf6057313b21abd01d",
            "src/worker/immediate.rs":
                "79a1695b8e1cbcebe014545b82647f16c2bb131aef6f915c721b33869e6a7839",
            "src/worker/mod.rs":
                "dda2ae14bdcab071d6be37399b35a52985068fbe39fbc09f1314dd9889d15e73",
            "src/worker/multithreaded.rs":
                "39d2a534390f13420f5bf38713533a40d728973a6d968346323074781c823911",
            "src/worker/rayon.rs":
                "e45a70285eece580ca83cbfcac4416c50fca2d139ce8a84738a5d79fb7cd14d5",
            "src/scratch.rs":
                "2355db720ac7825bfec07069ec1fd25c4c3af9dc76af699f42ae8561f8b57026",
        },
    ),
}


OPENJPH_VENDOR = ROOT / "vendor" / "openjph-core-0.1.0"
OPENJPH_ARCHIVE_SHA256 = "c8b96ed12b3d41623a771af4af8131abf353bc822b7a567c6ef3b35ab967a36d"
OPENJPH_VCS = "7ed6d6d110d994ec740aacaa90a78b2e807c4c24"
OPENJPH_INVENTORY_SHA256 = (
    "f6aef8e7211a9ab5b562414d673f5df5db01f99a3cf926ee90d01d0e65a14772"
)
OPENJPH_PUBLISHED_FILES = 50
# Upstream OpenJPH LICENSE at tag 0.26.3. The redistribution check pins these
# bytes. crates.io still reports no repository URL, so the file is fetched
# from the OpenJPH tag the port names.
OPENJPH_LICENCE_SHA256 = "5ddf5177863dfc9ab65fa129d587db651241f00e21ed2427b218bea997591f98"
OPENJPH_NOTICE_FILES = ("LICENSE", "LICENCE", "COPYING", "NOTICE")
# What this repository may add beside the published archive. The notice
# filenames stay permitted so a later notice is not an unrecorded file, and
# F-239's D-31 patch adds its own provenance record.
OPENJPH_ADDITIONS = {
    "PACKAGE-INVENTORY.sha256",
    "PATCH-PROVENANCE.md",
    *OPENJPH_NOTICE_FILES,
}
# The reviewed patch record, hashed like its ritk counterpart.
OPENJPH_PROVENANCE_SHA256 = "2cb9fdee8f10c87d3941cdf18a439088381244b2ec535f4d7f903e14b49b67bd"
# The published files changed by reviewed patches, held to their exact bytes.
# The decode path runs the codestream's own inverse colour transform before
# the DC level shift and its clamp, which the published
# package never does, and the inverse coefficients are pinned to Annex G
# equation G-6's literals. Every other published file must stay
# byte-identical.
OPENJPH_PATCHED_HASHES = {
    # F-329. The separately locked library test graph.
    "Cargo.lock": "24d6b7c843b7bada4880f94e6977475b5a724c2e356185c2282f83f7642a4e7b",
    "src/transform/colour.rs": "8d13e0db444ac9b9049b70dc5a65fe42b69568a3aeb717156fe12f7234cda829",
    "src/codestream/tile.rs": "551f0f6f174c38e663bbff2f68573e602e7a7eff64b8195d64290e9853b59b0a",
    "src/codestream/tile_comp.rs": "0585e14229f26b83c16fb8e1c7ab1aefb1edef42bdea0f31299cd01cd98c469c",
}

PACKAGE_LICENCES = ("LICENSE-MIT", "LICENSE-APACHE")

# Crates whose version must be an EXACT `=` pin, with the reason a range is
# refused. The reason is printed on failure, because "pin it exactly" without
# the reason is the kind of rule that gets relaxed by the next person in a
# hurry.
EXACT_PINNED = {
    "wgpu":
        "HLD section 15.2 requires `=`. Agents reliably emit wgpu 0.19-era "
        "pipeline code and a range lets that compile against something "
        "subtly different from what the shader expects.",
    # F-002 (E1.2). Not in HLD section 15.2's list, which predates the build
    # pipeline story.
    "wasm-bindgen":
        "`wasm-pack` runs a wasm-bindgen CLI whose version must match the "
        "crate version. A range lets the two drift, and the resulting "
        "version-mismatch reads as a build break rather than as a resolution "
        "change.",
}

# Growth tolerated before the gate fails, as a fraction of the baseline.
# A binary that grows 5% in one story is a story that should say why.
TOLERANCE = 0.05

# AC11, D9. The decode record's gzip figure is measured at this
# compression level, and its ceiling is the recorded gzip times
# 1 + TOLERANCE, the same rule as the raw bytes. A figure measured at a
# lower level is larger, so a ceiling computed from it would license
# growth the level 9 figure never measured: the level is part of the
# measurement, not a detail.
GZIP_LEVEL = 9

# An exact pin: `=`, optional whitespace Cargo allows after the operator, then
# all three of major, minor and patch, then the optional pre-release and build
# metadata semver permits. One version and no band. `=30` and `=30.0` are
# comparators over a whole minor or patch band and are refused here.
EXACT_PIN = re.compile(
    r"^=\s*\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$")


def declared_version(entry: object) -> str | None:
    """The version a `[workspace.dependencies]` entry declares.

    A bare string IS the version. A table declares it under the `version`
    key, and the rest of the table is features, a path or a
    `default-features` flag, any of which may hold a string that starts with
    `=`. `None` means the entry declares no version this check can read, and
    that is refused rather than assumed to be exact.
    """
    if isinstance(entry, str):
        return entry
    if isinstance(entry, dict):
        version = entry.get("version")
        return version if isinstance(version, str) else None
    return None


def check_pins() -> list[str]:
    try:
        cargo = tomllib.loads(CARGO.read_text())
    except tomllib.TOMLDecodeError as error:
        return [f"Cargo.toml does not parse as TOML: {error}"]
    declared = cargo.get("workspace", {}).get("dependencies")
    if not isinstance(declared, dict):
        return ["Cargo.toml has no [workspace.dependencies] section"]

    problems = []
    for crate, reason in sorted(EXACT_PINNED.items()):
        if crate not in declared:
            problems.append(
                f"{crate} is not declared in [workspace.dependencies], "
                f"and it must be, pinned exactly. {reason}")
            continue
        spec = declared_version(declared[crate])
        if spec is None:
            problems.append(
                f"{crate}: cannot read a version from "
                f"{declared[crate]!r}. An entry with no `version` key is "
                f"not an exact pin, whatever else the table holds. {reason}")
            continue
        if not spec.strip().startswith("="):
            problems.append(
                f"{crate} = \"{spec}\" is a RANGE, not an exact pin. {reason}")
            continue
        if "," in spec:
            problems.append(
                f"{crate} = \"{spec}\" declares MORE THAN ONE comparator, "
                f"which is a range whatever the first one says. An exact pin "
                f"is one `=` and one full major.minor.patch. {reason}")
            continue
        if not EXACT_PIN.match(spec.strip()):
            problems.append(
                f"{crate} = \"{spec}\" pins with `=` and a PARTIAL version, "
                f"which Cargo reads as a whole band. Measured on wgpu: `=30` "
                f"resolves against 30.0.1, and under it "
                f"`cargo update -p wgpu --precise 30.0.0` exits 0 where "
                f"`=30.0.1` refuses that version. Two versions is a range. "
                f"Write `=` and a full major.minor.patch. {reason}")
    return problems


def file_sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def dependency_tree_outputs() -> tuple[list[str], list[str]]:
    outputs = []
    problems = []
    for target in (None, "wasm32-unknown-unknown"):
        command = ["cargo", "tree", "-p", "ocelli-codec", "--edges",
                   "normal,build", "--prefix", "none"]
        label = "native"
        if target is not None:
            command.extend(["--target", target])
            label = target
        result = subprocess.run(command, cwd=ROOT, text=True,
                                capture_output=True, check=False)
        if result.returncode != 0:
            problems.append(
                f"cannot prove the {label} dependency graph: cargo tree "
                f"exited {result.returncode}: {result.stderr.strip()}")
        else:
            outputs.append(result.stdout)
    return outputs, problems


def check_ritk_vendor(
    vendor: Path = RITK_VENDOR,
    workspace: Path = CARGO,
    dependency_trees: tuple[str, ...] | None = None,
) -> list[str]:
    """Prove the exact published package, local patch, licences and graphs."""
    problems = []
    inventory_path = vendor / "PACKAGE-INVENTORY.sha256"
    if not inventory_path.is_file():
        return ["ritk-codecs vendor has no PACKAGE-INVENTORY.sha256"]
    if file_sha256(inventory_path) != RITK_INVENTORY_SHA256:
        problems.append(
            "ritk-codecs published-package inventory digest does not match "
            "the immutable crates.io archive inventory")
    inventory = {}
    for line in inventory_path.read_text().splitlines():
        digest, separator, name = line.partition("  ./")
        if not separator or not re.fullmatch(r"[0-9a-f]{64}", digest):
            problems.append(f"ritk-codecs inventory row is invalid: {line!r}")
            continue
        if name in inventory:
            problems.append(f"ritk-codecs inventory repeats {name}")
        inventory[name] = digest
    if len(inventory) != 74:
        problems.append(
            f"ritk-codecs inventory has {len(inventory)} published files, "
            f"expected the archive's exact 74")

    actual = {
        str(path.relative_to(vendor)) for path in vendor.rglob("*")
        if path.is_file()
    }
    expected = set(inventory) | RITK_ADDITIONS
    for name in sorted(set(inventory) - actual):
        problems.append(f"ritk-codecs published file is absent: {name}")
    for name in sorted(actual - expected):
        problems.append(f"ritk-codecs carries an unrecorded file: {name}")
    for name, digest in sorted(inventory.items()):
        path = vendor / name
        if path.is_file() and name not in RITK_PATCHED and file_sha256(path) != digest:
            problems.append(f"ritk-codecs published file changed: {name}")

    try:
        vcs = json.loads((vendor / ".cargo_vcs_info.json").read_text())["git"]["sha1"]
    except (FileNotFoundError, KeyError, json.JSONDecodeError):
        vcs = None
    if vcs != RITK_VCS:
        problems.append(f"ritk-codecs VCS revision is {vcs!r}, expected {RITK_VCS}")

    for name, digest in RITK_LICENCE_HASHES.items():
        path = vendor / name
        if not path.is_file() or file_sha256(path) != digest:
            problems.append(f"ritk-codecs {name} is absent or not the exact upstream text")
    provenance = (vendor / "PATCH-PROVENANCE.md")
    if not provenance.is_file() or file_sha256(provenance) != RITK_PROVENANCE_SHA256:
        problems.append(
            "ritk-codecs PATCH-PROVENANCE.md has undeclared changes from "
            "the exact reviewed patch record")
    provenance_text = provenance.read_text() if provenance.is_file() else ""
    for fact in (RITK_ARCHIVE_SHA256, RITK_VCS, "MIT alternative"):
        if fact not in provenance_text:
            problems.append(f"ritk-codecs provenance does not record {fact}")

    for name, digest in sorted(RITK_PATCHED_HASHES.items()):
        path = vendor / name
        if path.is_file() and file_sha256(path) != digest:
            problems.append(
                f"ritk-codecs {name} has undeclared changes beyond its "
                "recorded patch")
    for manifest_name in sorted(RITK_MANIFEST_PATCHED_HASHES):
        path = vendor / manifest_name
        if path.is_file() and file_sha256(path) != RITK_MANIFEST_PATCHED_HASHES[manifest_name]:
            problems.append(
                f"ritk-codecs {manifest_name} has undeclared changes beyond "
                "the exact jpeg-decoder default-features patch")
        try:
            manifest = tomllib.loads(path.read_text())
            jpeg = manifest["dependencies"]["jpeg-decoder"]
        except (FileNotFoundError, KeyError, tomllib.TOMLDecodeError):
            jpeg = None
        if not isinstance(jpeg, dict) or jpeg.get("default-features") is not False:
            problems.append(
                f"ritk-codecs {manifest_name} does not set jpeg-decoder "
                f"default-features = false")

    try:
        root = tomllib.loads(workspace.read_text())
        exclude = root["workspace"]["exclude"]
        dependency = root["workspace"]["dependencies"]["ritk-codecs"]
    except (FileNotFoundError, KeyError, tomllib.TOMLDecodeError):
        exclude, dependency = [], None
    if "vendor/ritk-codecs-0.6.0" not in exclude:
        problems.append("workspace does not exclude vendor/ritk-codecs-0.6.0")
    if not isinstance(dependency, dict) or dependency.get("version") != "=0.6.0" \
            or dependency.get("path") != "vendor/ritk-codecs-0.6.0":
        problems.append("workspace ritk-codecs dependency is not the exact path and version")

    trees = dependency_trees
    if trees is None:
        generated, tree_problems = dependency_tree_outputs()
        trees = tuple(generated)
        problems.extend(tree_problems)
    for index, tree in enumerate(trees):
        rayon = sorted({line.split()[0] for line in tree.splitlines()
                        if line.split() and line.split()[0] in {"rayon", "rayon-core"}})
        if rayon:
            problems.append(
                f"Rayon is present in dependency graph {index + 1}: "
                f"{', '.join(rayon)}")
    return problems


def check_dicom_object_vendor(
    vendor: Path = DICOM_OBJECT_VENDOR,
    workspace: Path = CARGO,
) -> list[str]:
    """Prove the exact published package, its one patch and its licences.

    F-244 and deviation D-18. Every published file but the patched one must
    match the archive inventory byte for byte, the patched one must match its
    recorded digest, and the inventory and provenance digests are rooted here,
    outside the vendor tree, so a coordinated edit of a file and its record
    still fails.
    """
    label = "dicom-object"
    problems = []
    inventory_path = vendor / "PACKAGE-INVENTORY.sha256"
    if not inventory_path.is_file():
        return [f"{label} vendor has no PACKAGE-INVENTORY.sha256"]
    if file_sha256(inventory_path) != DICOM_OBJECT_INVENTORY_SHA256:
        problems.append(
            f"{label} published-package inventory digest does not match "
            "the immutable crates.io archive inventory")
    inventory = {}
    for line in inventory_path.read_text().splitlines():
        digest, separator, name = line.partition("  ./")
        if not separator or not re.fullmatch(r"[0-9a-f]{64}", digest):
            problems.append(f"{label} inventory row is invalid: {line!r}")
            continue
        if name in inventory:
            problems.append(f"{label} inventory repeats {name}")
        inventory[name] = digest
    if len(inventory) != DICOM_OBJECT_PUBLISHED_FILES:
        problems.append(
            f"{label} inventory has {len(inventory)} published files, "
            f"expected the archive's exact {DICOM_OBJECT_PUBLISHED_FILES}")

    actual = {
        str(path.relative_to(vendor)) for path in vendor.rglob("*")
        if path.is_file()
    }
    expected = set(inventory) | DICOM_OBJECT_ADDITIONS
    for name in sorted(set(inventory) - actual):
        problems.append(f"{label} published file is absent: {name}")
    for name in sorted(actual - expected):
        problems.append(f"{label} carries an unrecorded file: {name}")
    for name, digest in sorted(inventory.items()):
        path = vendor / name
        if path.is_file() and name not in DICOM_OBJECT_PATCHED_HASHES \
                and file_sha256(path) != digest:
            problems.append(f"{label} published file changed: {name}")
    for name, digest in sorted(DICOM_OBJECT_PATCHED_HASHES.items()):
        path = vendor / name
        if path.is_file() and file_sha256(path) != digest:
            problems.append(
                f"{label} {name} has undeclared changes beyond the exact "
                "empty Basic Offset Table patch")

    try:
        vcs = json.loads((vendor / ".cargo_vcs_info.json").read_text())["git"]["sha1"]
    except (FileNotFoundError, KeyError, json.JSONDecodeError):
        vcs = None
    if vcs != DICOM_OBJECT_VCS:
        problems.append(
            f"{label} VCS revision is {vcs!r}, expected {DICOM_OBJECT_VCS}")

    for name, digest in DICOM_OBJECT_LICENCE_HASHES.items():
        path = vendor / name
        if not path.is_file() or file_sha256(path) != digest:
            problems.append(
                f"{label} {name} is absent or not the exact upstream text")
    provenance = vendor / "PATCH-PROVENANCE.md"
    if not provenance.is_file() \
            or file_sha256(provenance) != DICOM_OBJECT_PROVENANCE_SHA256:
        problems.append(
            f"{label} PATCH-PROVENANCE.md has undeclared changes from "
            "the exact reviewed patch record")
    provenance_text = provenance.read_text() if provenance.is_file() else ""
    for fact in (DICOM_OBJECT_ARCHIVE_SHA256, DICOM_OBJECT_VCS,
                 DICOM_OBJECT_TAG_COMMIT, "PS3.5 A.4", "MIT alternative",
                 *DICOM_OBJECT_PATCHED_HASHES.values()):
        if fact not in provenance_text:
            problems.append(f"{label} provenance does not record {fact}")

    try:
        root = tomllib.loads(workspace.read_text())
        exclude = root["workspace"]["exclude"]
        dependency = root["workspace"]["dependencies"]["dicom-object"]
    except (FileNotFoundError, KeyError, tomllib.TOMLDecodeError):
        exclude, dependency = [], None
    if "vendor/dicom-object-0.10.0" not in exclude:
        problems.append("workspace does not exclude vendor/dicom-object-0.10.0")
    if not isinstance(dependency, dict) or dependency.get("version") != "=0.10.0" \
            or dependency.get("path") != "vendor/dicom-object-0.10.0":
        problems.append(
            "workspace dicom-object dependency is not the exact path and version")
    elif dependency.get("default-features") is not False:
        # D-18 keeps every dicom-rs component's defaults off.
        problems.append("workspace dicom-object dependency enables default features")
    return problems


def wasm_module(pkg: Path = PKG) -> Path | None:
    """The largest .wasm in a built package, or None without a build.

    Raw bytes and gzip are both measured from this one module, so a stray
    second module cannot make a record's byte count and its gzip figure
    describe different artefacts.
    """
    if not pkg.is_dir():
        return None
    modules = sorted(pkg.glob("*.wasm"))
    if not modules:
        return None
    return max(modules, key=lambda m: m.stat().st_size)


def wasm_bytes(pkg: Path = PKG) -> int | None:
    module = wasm_module(pkg)
    if module is None:
        return None
    return module.stat().st_size


def gzip_size(module: Path) -> int:
    """The module's gzip size at GZIP_LEVEL. AC11's D9 measurement."""
    return len(gzip.compress(module.read_bytes(), GZIP_LEVEL))


def check_decode_exports(pkg: Path) -> list[str]:
    """The decode bindings export the panic surface and not the canvas."""
    dts = pkg / "ocelli_wasm.d.ts"
    if not dts.is_file():
        return [f"{dts} is absent. The decode pack did not emit bindings."]
    text = dts.read_text()
    problems = []
    for name in DECODE_EXPORTS:
        # The opening parenthesis ends the name, so `metadata` is not found
        # inside `metadata_ptr`.
        if f"export function {name}(" not in text:
            problems.append(f"decode bindings do not export {name}")
    for name in DECODE_ABSENT:
        if name in text:
            problems.append(f"decode bindings still name {name}")
    return problems


def check_document_size() -> list[str]:
    """The F-330 document module, measured raw and gzip.

    The module is embedded in the packed Core, so this record is separate
    from the render and decode budgets. A missing record is a failure, not
    an invitation to write one. The ceilings are the recorded figures times
    1 + TOLERANCE, the same rule the other module records use.
    """
    module = wasm_module(DOCUMENT_PKG)
    if module is None:
        return [f"no .wasm found under {DOCUMENT_PKG.relative_to(ROOT)}. "
                f"Run `bin/ocelli.sh wasm-document` first."]
    if not DOCUMENT_BUDGET.exists():
        return ["ci/wasm-document-size.json is absent. Record the measured "
                "document module. Do not invent the byte count."]
    recorded = json.loads(DOCUMENT_BUDGET.read_text())
    baseline = recorded["bytes"]
    tolerance = recorded["tolerance"]
    if tolerance != TOLERANCE:
        return [f"document size tolerance is {tolerance}, not {TOLERANCE}."]
    size = module.stat().st_size
    ceiling = int(baseline * (1 + tolerance))
    print(f"  document wasm size {size:,} bytes, baseline {baseline:,}, "
          f"ceiling {ceiling:,}")
    problems: list[str] = []
    if size > ceiling:
        problems.append(
            f"document wasm module is {size:,} bytes, over the "
            f"{ceiling:,} byte ceiling ({tolerance:.0%} above the "
            f"{baseline:,} byte baseline). Either reduce it or "
            f"re-baseline the document module with --accept-document-size "
            f"and record why in the design plan. The render and decode "
            f"budgets are different records.")
    gzip_recorded = recorded.get("gzip_bytes")
    gzip_recorded_level = recorded.get("gzip_level")
    if gzip_recorded is None:
        problems.append(
            "document size record carries no gzip figure. The gate applies "
            "a gzip ceiling beside the raw one, and an unmeasured figure "
            "is never invented. Re-record the measured document module "
            "with --accept-document-size.")
    elif gzip_recorded_level != GZIP_LEVEL:
        problems.append(
            f"document size record's gzip level is {gzip_recorded_level}, "
            f"not {GZIP_LEVEL}. A figure measured below level "
            f"{GZIP_LEVEL} overstates the ceiling it licenses. Re-record "
            f"the measured document module with --accept-document-size.")
    else:
        built_gzip = gzip_size(module)
        gzip_ceiling = int(gzip_recorded * (1 + tolerance))
        print(f"  document wasm gzip {built_gzip:,} bytes at level "
              f"{GZIP_LEVEL}, recorded {gzip_recorded:,}, ceiling "
              f"{gzip_ceiling:,}")
        if built_gzip > gzip_ceiling:
            problems.append(
                f"document wasm module is {built_gzip:,} bytes gzip at "
                f"level {GZIP_LEVEL}, over the {gzip_ceiling:,} byte "
                f"gzip ceiling ({tolerance:.0%} above the "
                f"{gzip_recorded:,} byte recorded figure). Either reduce "
                f"it or re-baseline the document module with "
                f"--accept-document-size and record why.")
    return problems


def accept_document_size(cause: str) -> list[str]:
    """Write ci/wasm-document-size.json from the built document module.

    The only writer of the record. It measures raw and gzip at the gate's
    compression level, records the cause, and leaves every other budget
    untouched. The package gate separately proves the packed Core embeds
    these exact bytes.
    """
    module = wasm_module(DOCUMENT_PKG)
    if module is None:
        return [f"no .wasm found under {DOCUMENT_PKG.relative_to(ROOT)}. "
                f"Run `bin/ocelli.sh wasm-document` first."]
    data = module.read_bytes()
    record = {
        "bytes": len(data),
        "gzip_bytes": len(gzip.compress(data, GZIP_LEVEL)),
        "gzip_level": GZIP_LEVEL,
        "tolerance": TOLERANCE,
        "artifact_sha256": hashlib.sha256(data).hexdigest(),
        "note": (
            "Recorded measurement, not a guess. Re-baselined with "
            "--accept-document-size and --cause. The document module is "
            "embedded in @ocelli/core, so this record is separate from the "
            "render, decode, video, mpeg2 and volume budgets. Measured on "
            "Linux x86_64 at the tree this record was written from, "
            "wasm-pack 0.15.0, rustc 1.97.1, wasm-opt 125, with "
            "--no-default-features --features document-worker."),
        "cause": cause,
    }
    DOCUMENT_BUDGET.parent.mkdir(parents=True, exist_ok=True)
    DOCUMENT_BUDGET.write_text(json.dumps(record, indent=2) + "\n")
    print(f"  document size recorded at {record['bytes']:,} bytes raw, "
          f"{record['gzip_bytes']:,} bytes gzip at level {GZIP_LEVEL}")
    return []


def check_decode_size() -> list[str]:
    """The F-110 decode module, measured, not guessed.

    The render budget stays the shipping module. This file is the other
    artefact. A missing record is a failure, not an invitation to write one.

    AC11: the gate applies two ceilings and nothing else, raw and gzip,
    each the recorded figure times 1 + TOLERANCE (D9). A stale record, the
    recorded raw bytes no longer equal to the built module's size, is
    refused only at accept time, never here.
    """
    module = wasm_module(DECODE_PKG)
    if module is None:
        return [f"no .wasm found under {DECODE_PKG.relative_to(ROOT)}. "
                f"Run `bin/ocelli.sh wasm-decode` first."]
    if not DECODE_BUDGET.exists():
        return ["ci/wasm-decode-size.json is absent. Record the measured "
                "decode module. Do not invent the byte count."]
    recorded = json.loads(DECODE_BUDGET.read_text())
    baseline = recorded["bytes"]
    tolerance = recorded["tolerance"]
    if tolerance != TOLERANCE:
        return [f"decode size tolerance is {tolerance}, not {TOLERANCE}."]
    size = module.stat().st_size
    ceiling = int(baseline * (1 + tolerance))
    print(f"  decode wasm size {size:,} bytes, baseline {baseline:,}, "
          f"ceiling {ceiling:,}")
    problems = []
    if size > ceiling:
        problems.append(
            f"decode wasm module is {size:,} bytes, over the "
            f"{ceiling:,} byte ceiling ({tolerance:.0%} above the "
            f"{baseline:,} byte baseline). Either reduce it or "
            f"re-baseline the decode module with --accept-decode-size "
            f"and record why in the design plan. The render budget is a "
            f"different record and a decode overrun never writes it.")
    # D9. The gzip ceiling is the recorded gzip times 1 + TOLERANCE, the
    # same rule as the raw bytes, so a rebuild whose gzip exceeds that
    # ceiling fails and a smaller one passes. A record without a gzip
    # figure, or with one not measured at GZIP_LEVEL, is refused rather
    # than judged against a figure that was never taken.
    gzip_recorded = recorded.get("gzip_bytes")
    gzip_recorded_level = recorded.get("gzip_level")
    if gzip_recorded is None:
        problems.append(
            "decode size record carries no gzip figure. The gate applies "
            "a gzip ceiling beside the raw one, and an unmeasured figure "
            "is never invented. Re-record the measured decode module "
            "with --accept-decode-size.")
    elif gzip_recorded_level != GZIP_LEVEL:
        problems.append(
            f"decode size record's gzip level is {gzip_recorded_level}, "
            f"not {GZIP_LEVEL}. A figure measured below level "
            f"{GZIP_LEVEL} overstates the ceiling it licenses. Re-record "
            f"the measured decode module with --accept-decode-size.")
    else:
        built_gzip = gzip_size(module)
        gzip_ceiling = int(gzip_recorded * (1 + tolerance))
        print(f"  decode wasm gzip {built_gzip:,} bytes at level "
              f"{GZIP_LEVEL}, recorded {gzip_recorded:,}, ceiling "
              f"{gzip_ceiling:,}")
        if built_gzip > gzip_ceiling:
            problems.append(
                f"decode wasm module is {built_gzip:,} bytes gzip at "
                f"level {GZIP_LEVEL}, over the {gzip_ceiling:,} byte "
                f"gzip ceiling ({tolerance:.0%} above the "
                f"{gzip_recorded:,} byte recorded figure). Either reduce "
                f"it or re-baseline the decode module with "
                f"--accept-decode-size and record why.")
    problems.extend(check_decode_exports(DECODE_PKG))
    return problems


# Slice C1 review S3, coordinator ruling. The cpu_resize module is compiled
# out of the volume build by the `not(feature = "volume-worker")` cfg arm in
# crates/ocelli-wasm/src/lib.rs, so the volume pack must never carry its
# render-only binding. The full export list is the VOLUME_EXPORTS check
# below.
VOLUME_RENDER_ONLY_EXPORT = "previewCpuCanvasResize"

# The volume bindings' declared surface, AC14: the volume surface of slice
# C2b, the canvas binds the volume submodule adds, the canvas and CPU
# canvas exports render-worker implies, the session surface render-worker
# compiles, and the panic surface every worker carries. The check refuses
# any `export function` name outside this tuple, so a pixel-getter export
# or any other readback cannot enter unnoticed.
VOLUME_EXPORTS = (
    # The volume surface. volume_plane, volume_window and volume_probe are
    # slice C2b's plane path; volume_facts is the facts reply's record,
    # which the message layer copies out beside the probe's. F-253 adds
    # volume_slab, the thick-slab request's admission and linear-memory
    # grid, and volume_slab_facts, the slabFacts reply's record.
    "volume_alloc",
    "volume_alloc_time",
    # F-132 and F-133 prepare renderer-owned GPU tensor handles inside
    # the worker and bind them for inference.
    "prepareVolumeGpuTensor",
    "packVolumeGpuTensor",
    "volumeGpuInferenceDevice",
    "preparePromptVolume",
    "preparePromptLabelmap",
    "publishPromptLabelmap",
    "volume_bulk_ticket",
    "volume_release_bulk",
    "volume_stage",
    "volume_stage_time",
    "volume_stage_remote",
    "volume_discard_remote_stage",
    "volume_construct",
    "volume_construct_time",
    "volume_time_usage",
    "volume_discard_time_stage",
    "volume_cancel_time",
    # F-251 opts into held source witnesses and uses the existing
    # ticketed channel to change a plane overlay. Neither replies pixels.
    "volume_construct_seg_sources",
    "volume_alloc_segmentation",
    "volume_change_segmentation",
    "volume_change_remote_segmentation",
    "volume_move_solid_surface",
    "volume_resize_solid_surface",
    "volume_solid_surface_scale",
    "volume_plane",
    "volume_slab",
    # F-255 submits camera controls and applied frame facts in fixed
    # buffers owned by the volume worker. It exports no pixel readback.
    "volume_draw_rays",
    "volume_ray_cost",
    "volume_ray_appearance",
    "volume_window",
    "volume_probe",
    "volume_facts",
    "volume_acquired_facts",
    "volume_slab_facts",
    "volume_fusion_prepare",
    "volume_fusion_draw",
    "volume_fusion_probe",
    "volume_fusion_release",
    "volume_fusion_claim_local",
    "volume_fusion_stage_local",
    "volume_fusion_cancel_local",
    "volume_release",
    "volume_drain_events",
    # F-252 slice D's cursor exports: the MPR cell source and the stack
    # point source, the fixed per-target record's two halves. No record
    # carries a pixel.
    "volume_cursor_cell",
    "volume_cursor_point",
    # F-203 slice D's own exports on the volume surface: the staged set's
    # extents record, the residency id a reply echoes, and the last
    # refusal's vocabulary code.
    "volume_extents",
    "volume_residency",
    "volume_refusal_code",
    "volume_capture_provenance",
    # D1 and S1's lead ruling after slice 3b review pass 6: the last slab
    # refusal's own maximum, the value the refusal reply carries in its
    # own field, never written into the cell.
    "volume_refusal_max",
    # The canvas binds the volume submodule adds: the one canvas bind per
    # cell, resolved per tier, and the recovery driver's entry.
    "attachVolumeCanvas",
    "resizeVolumeCanvas",
    "volumeRecover",
    # The canvas exports render-worker implies.
    "attachOffscreenCanvas",
    "resizeOffscreenCanvas",
    "resolvedTier",
    "bindCpuCanvas",
    "resizeCpuCanvas",
    "publishCpuCanvas",
    # F-301's canvas clear, which the volume build compiles with every
    # canvas export render-worker implies. It returns no pixel.
    "clearCpuCanvas",
    "publishCpuColor",
    "publishCpuInteraction",
    "publishCpuStamped",
    # F-246's interpolation setter, which the volume worker never calls,
    # because tier C refuses a linear raster as SecondInterpolant.
    "setCpuInterpolation",
    # The session surface render-worker implies.
    "alloc",
    "bulk_ticket",
    "apply_commands",
    "apply_frame_commands_with_aspect",
    "commit_frame",
    "release_bulk",
    "copy_state",
    "configure_stack",
    "commit_selected_frame",
    "set_frame_budget",
    "commit_cached_frame",
    # F-301's cache-only accept for a prefetched frame. It stores samples
    # in the session cache and returns a code, never a pixel.
    "cache_frame",
    # F-325's u16 wire accepts. The volume build compiles the session
    # surface render-worker implies, so the two exports exist there even
    # though no volume route sends a u16 frame. Both store words in the
    # session cache and return a code, never a pixel.
    "commit_cached_frame_u16",
    "cache_frame_u16",
    # F-301's opt-in that lets the explicit invert reach colour frames. The
    # session's default draws colour as stored.
    "set_colour_invert",
    "frame_resident",
    "show_resident",
    "release_series",
    # F-302's one-frame release, beside the series release.
    "release_frame",
    "request_frame_pressure",
    "content_id",
    "drain_events",
    "ring_capacity",
    "snapshot",
    "snapshot_error",
    "restore_snapshot",
    # F-247's presentation-mask accept, which the volume build compiles
    # because the session surface is render-worker implies and the volume
    # feature does not name video-worker.
    "accept_presentation_mask",
    # F-300's VOI LUT item accept, compiled into the volume build for the
    # same reason as the mask accept beside it.
    "accept_voi_lut",
    # The panic surface every worker carries.
    "install_panic_hook",
    "ocelli_version",
    "panic_record_len",
    "panic_record_ptr",
    # wasm-bindgen's own initialiser, emitted beside the exports in the
    # web target's bindings.
    "initSync",
)

# The two web readback APIs a pixel getter would mirror, AC14. The
# exact-set check above already refuses any undeclared export; this list
# names the refusal so a readback export is reported for what it is.
VOLUME_PIXEL_GETTERS = ("getImageData", "readPixels")


def check_volume_exports(pkg: Path = VOLUME_PKG) -> list[str]:
    """The volume bindings export exactly the declared surface, AC14.

    The d.ts must name every export VOLUME_EXPORTS declares, nothing else,
    and no pixel getter: the volume module's bindings expose no pixel
    readback, so a `getImageData`- or `readPixels`-shaped export, or any
    function outside the declared tuple, is refused by name. The glue is
    scanned beside the d.ts for the render-only cpu_resize export the
    `not(feature = "volume-worker")` cfg arm keeps out of the build.
    """
    dts = pkg / "ocelli_wasm.d.ts"
    if not dts.is_file():
        return [f"{dts} is absent. The volume pack did not emit bindings."]
    text = dts.read_text()
    problems = []
    for name in VOLUME_EXPORTS:
        # The opening parenthesis ends the name, so `volume_alloc` is not
        # found inside `volume_alloc`'s neighbours.
        if f"export function {name}(" not in text:
            problems.append(f"volume bindings do not export {name}")
    declared = {f"export function {name}(" for name in VOLUME_EXPORTS}
    for match in re.finditer(r"export function ([A-Za-z_0-9]+)\(", text):
        name = match.group(1)
        if f"export function {name}(" not in declared:
            problems.append(
                f"volume bindings export {name}, which the volume module "
                f"does not declare")
    for name in VOLUME_PIXEL_GETTERS:
        if f"export function {name}(" in text:
            problems.append(
                f"volume bindings export the pixel getter {name}. The "
                f"volume module's bindings expose no pixel readback: "
                f"bytes go in through the bulk channel and planes go out "
                f"onto canvases.")
    problems.extend(_volume_render_only_in(pkg))
    return problems


def _volume_render_only_in(pkg: Path) -> list[str]:
    """The render-only cpu_resize binding the volume pack must never carry.

    The cfg arm on the cpu_resize module is the only thing keeping
    `previewCpuCanvasResize` out of the volume build. A binding in either
    emitted file means the cfg arm was edited away and the volume module
    silently acquired the render surface's resize path.
    """
    problems = []
    for name in ("ocelli_wasm.d.ts", "ocelli_wasm.js"):
        emitted = pkg / name
        if not emitted.is_file():
            problems.append(
                f"{emitted.relative_to(ROOT)} is absent. The volume pack "
                f"did not emit bindings.")
            continue
        if VOLUME_RENDER_ONLY_EXPORT in emitted.read_text():
            problems.append(
                f"volume bindings export the render-only "
                f"{VOLUME_RENDER_ONLY_EXPORT} in {name}. The cpu_resize "
                f"module is compiled out of the volume build and its "
                f"binding must not reappear.")
    return problems


def check_volume_size(pkg: Path | None = None) -> list[str]:
    """F-203's fifth module, the volume worker, measured, not guessed.

    The render budget stays the shipping module. This record is the
    volume artefact's own. A missing record is a failure, not an
    invitation to write one: the coordinator runs --accept-volume once
    at integration, after `bin/ocelli.sh wasm-volume`.
    """
    # Slice C1 review pass 4 N1. The bindings refusal runs before the
    # no-.wasm return too, so a pack that never built still names its
    # leaking bindings instead of answering with the build sentence alone.
    # The bindings refusal runs before every record check and joins each
    # early return in one expression, so a missing, unmeasured or
    # mistoleranced record cannot hide a leaking module.
    # Slice C1 review D2: main() runs this same bindings check before an
    # --accept-volume write, so the accept path is never the only answer a
    # leaking pack gets either.
    pkg = VOLUME_PKG if pkg is None else pkg
    bindings = check_volume_exports(pkg)
    size = wasm_bytes(pkg)
    if size is None:
        return [f"no .wasm found under {pkg.relative_to(ROOT)}. "
                f"Run `bin/ocelli.sh wasm-volume` first."] + bindings
    if not VOLUME_BUDGET.exists():
        return ["ci/wasm-volume-size.json is absent. Record the measured "
                "volume module with `python3 scripts/pin_and_size_check.py "
                "--accept-volume` after `bin/ocelli.sh wasm-volume`. "
                "Do not invent the byte count."] + bindings
    # Slice C1 review N1, the mpeg2 guard. A record that lost its bytes
    # key is unmeasured state, refused by name, not a KeyError traceback
    # out of the checker.
    recorded = json.loads(VOLUME_BUDGET.read_text())
    if recorded.get("unmeasured") or "bytes" not in recorded:
        return ["ci/wasm-volume-size.json is unmeasured. Record the "
                "measured volume module with `python3 "
                "scripts/pin_and_size_check.py --accept-volume` after "
                "`bin/ocelli.sh wasm-volume`. Do not invent the byte "
                "count."] + bindings
    baseline = recorded["bytes"]
    tolerance = recorded["tolerance"]
    if tolerance != TOLERANCE:
        return [f"volume size tolerance is {tolerance}, not {TOLERANCE}."] \
            + bindings
    ceiling = int(baseline * (1 + tolerance))
    print(f"  volume wasm size {size:,} bytes, baseline {baseline:,}, "
          f"ceiling {ceiling:,}")
    problems = []
    if size > ceiling:
        problems.append(
            f"volume wasm module is {size:,} bytes, over the "
            f"{ceiling:,} byte ceiling ({tolerance:.0%} above the "
            f"{baseline:,} byte baseline). Either reduce it or "
            f"re-baseline the volume module with --accept-volume and "
            f"record why in the design plan. The render budget is a "
            f"different record and is never re-baselined for a volume "
            f"overrun.")
    # Slice C1 review S4, the video check's S48 review S1 refusal carried
    # to the volume record. ceiling_bytes is a derived copy of this same
    # computation, not an authority, so a record whose stored copy
    # disagrees is refused instead of drifting silently beside the
    # ceiling this function computes.
    recorded_ceiling = recorded.get("ceiling_bytes")
    if recorded_ceiling is not None and recorded_ceiling != ceiling:
        problems.append(
            f"volume size record's ceiling_bytes is {recorded_ceiling:,}, "
            f"not the computed ceiling {ceiling:,} ({tolerance:.0%} above "
            f"the {baseline:,} byte baseline). Re-record with "
            f"--accept-volume.")
    problems.extend(bindings)
    return problems


def accept_decode_size(cause: str) -> list[str]:
    """AC11's explicit decode accept path, in the shape of --accept-video.

    The only writer of ci/wasm-decode-size.json. It measures the built
    pkg-decode module raw and gzip at compression level 9 (D9), records
    the cause the operator passes with --cause, and keeps the
    rebaselined-history chain: the newest re-baseline sits under
    `rebaselined` with from, to, delta, delta_fraction and cause. On the
    first accept over an existing record the whole outgoing record nests
    under the entry's `previous`. On a later accept only the outgoing
    record's own `rebaselined` entry nests, so the chain keeps entries
    rather than whole records. That is close to the chain
    ci/wasm-size-budget.json keeps but not the same shape: the render
    entries also carry a `story` name, and this path has no flag a story
    name could arrive on.

    The path refuses a missing build, refuses a module whose bindings do
    not declare the decode surface, because a decode module built with
    the render feature set exports the canvas name, and refuses the
    no-op where the built raw bytes still equal the recorded ones and
    the record already carries its gzip figure measured at GZIP_LEVEL.
    A record without that figure is incomplete rather than unmoved, so
    an accept whose raw bytes equal the recorded ones completes it: the
    raw bytes are kept, the measured figure and its level are written,
    and the history entry names the completion beside the operator's
    cause. Staleness is what makes an accept legitimate, so it is never
    refused here, and the gate never refuses it either.

    Nothing else is written. The render, video and mpeg2 budgets are
    different records and are never touched.
    """
    module = wasm_module(DECODE_PKG)
    if module is None:
        return [f"no .wasm found under {DECODE_PKG.relative_to(ROOT)}. "
                f"Run `bin/ocelli.sh wasm-decode` first."]
    export_problems = check_decode_exports(DECODE_PKG)
    if export_problems:
        return export_problems
    size = module.stat().st_size
    previous = None
    incomplete = False
    if DECODE_BUDGET.exists():
        previous = json.loads(DECODE_BUDGET.read_text())
        # The coordinator ruling on H1. A record that carries no gzip
        # figure measured at GZIP_LEVEL is incomplete, not unmoved: the
        # gate refuses it for the missing figure, so the accept that
        # should clear it completes it rather than refusing a no-op. The
        # no-op refusal is for a record that is complete and unmoved.
        incomplete = (previous.get("gzip_bytes") is None
                      or previous.get("gzip_level") != GZIP_LEVEL)
        if previous.get("bytes") == size and not incomplete:
            return [f"decode wasm module is {size:,} bytes, the recorded "
                    f"bytes. Nothing moved to re-baseline, so the accept "
                    f"refuses the no-op. Rebuild with `bin/ocelli.sh "
                    f"wasm-decode` and measure the module the record is "
                    f"for."]
    measured_gzip = gzip_size(module)
    # The cause is recorded verbatim, so a cause that already ends in a
    # full stop is not given a second one beside it.
    cause_text = cause.rstrip()
    cause_stop = "" if cause_text.endswith((".", "!", "?")) else "."
    record = {
        "bytes": size,
        "gzip_bytes": measured_gzip,
        "gzip_level": GZIP_LEVEL,
        "tolerance": TOLERANCE,
        "note": "Recorded measurement, not a guess. Re-baselined with "
                "--accept-decode-size, which writes this file and nothing "
                "else. Cause: " + cause_text + cause_stop + " The gzip "
                "figure is measured "
                f"at compression level {GZIP_LEVEL} and both ceilings are "
                "the recorded figure times 1 + tolerance. The record is "
                "stale when a rebuilt pkg-decode module's raw bytes no "
                "longer equal the recorded bytes. The gate never refuses "
                "a stale record, and this accept path is the record's "
                "only writer.",
        "artifact_sha256": file_sha256(module),
    }
    if previous is not None and "bytes" in previous:
        old = previous["bytes"]
        delta = size - old
        entry = {
            "from": old,
            "to": size,
            "delta": delta,
            "delta_fraction": round(delta / old, 4) if old else 0.0,
            "cause": cause,
        }
        if incomplete:
            entry["completion"] = (
                "the outgoing record carried no gzip figure measured at "
                f"compression level {GZIP_LEVEL}, so this accept completed "
                "it: the measured figure and its level are recorded beside "
                "the raw bytes")
        if "rebaselined" in previous:
            entry["previous"] = previous["rebaselined"]
        else:
            entry["previous"] = previous
        record["rebaselined"] = entry
    DECODE_BUDGET.parent.mkdir(parents=True, exist_ok=True)
    DECODE_BUDGET.write_text(json.dumps(record, indent=2) + "\n")
    print(f"  decode wasm re-baselined at {size:,} bytes (gzip "
          f"{measured_gzip:,} at compression level {GZIP_LEVEL})")
    return []


def check_package_licences(pkg: Path = PKG,
                           source_root: Path = ROOT) -> list[str]:
    """Require both generated grants to match the repository originals."""
    problems = []
    for name in PACKAGE_LICENCES:
        source = source_root / name
        packaged = pkg / name
        if not source.is_file():
            problems.append(
                f"repository licence {name} is absent, so the generated "
                f"package cannot be checked against its legal source")
            continue
        if packaged.is_symlink():
            problems.append(
                f"generated package licence {name} is a symlink, not a "
                f"regular file under {pkg}. A published package must contain "
                f"both grants rather than links to bytes outside it.")
            continue
        if not packaged.is_file():
            problems.append(
                f"generated package licence {name} is absent under "
                f"{pkg}. The package declares MIT OR Apache-2.0 and must "
                f"ship both grants.")
            continue
        if packaged.read_bytes() != source.read_bytes():
            problems.append(
                f"generated package licence {name} is not byte-identical to "
                f"the repository original. Rebuild from the package-local "
                f"relative symlink rather than copying legal text.")
    return problems


def _wasm_sysroot_src() -> Path | None:
    """An optional scan pattern, never a toolchain requirement for a scan."""
    try:
        result = subprocess.run(["rustc", "--print", "sysroot"],
                                capture_output=True, text=True)
    except OSError:
        return None
    if result.returncode or not result.stdout.strip():
        return None
    return Path(result.stdout.strip()) / "lib/rustlib/src/rust"


def _pkg_label(path: Path) -> str:
    """Show a package path relative to ROOT when it lives under ROOT."""
    try:
        return str(path.relative_to(ROOT))
    except ValueError:
        return str(path)


def check_wasm_paths(*, wasm_dir: Path | None = None,
                     home: Path | None = None,
                     cargo_home: Path | None = None,
                     sysroot_src: Path | None = None,
                     checkout_roots: list[Path] | None = None) -> list[str]:
    """F-281: scan the actual files of every built wasm package output."""
    if home is None:
        if not os.environ.get("HOME"):
            return ["wasm path scan requires HOME to identify the builder home"]
        try:
            home = Path.home()
        except RuntimeError as error:
            return [f"wasm path scan cannot derive the builder home: {error}"]
    configured_home = home.absolute()
    home = home.resolve()
    if home == Path("/"):
        return ["wasm path scan refuses the root directory as builder home"]
    cargo_home = cargo_home or Path(os.environ.get("CARGO_HOME")
                                    or configured_home / ".cargo")
    resolved_cargo_home = cargo_home.resolve()
    if resolved_cargo_home == Path("/"):
        return ["wasm path scan refuses the root directory as cargo home"]
    sysroot_src = sysroot_src or _wasm_sysroot_src()
    if checkout_roots is None:
        checkout_roots = [ROOT.resolve(), Path.cwd().resolve()]
        if os.environ.get("PWD"):
            checkout_roots.append(Path(os.environ["PWD"]))
    roots = [configured_home, home, cargo_home.absolute(), resolved_cargo_home, *checkout_roots]
    if sysroot_src is not None:
        roots.append(sysroot_src)
    patterns = list(dict.fromkeys(os.fsencode(str(root)) for root in roots))
    wasm_dir = wasm_dir or ROOT / "crates/ocelli-wasm"
    packages = [path for path in sorted(wasm_dir.glob("pkg*"))
                if path.is_dir() and any(path.rglob("*.wasm"))]
    problems = []
    for name, command in (("pkg", "wasm"), ("pkg-decode", "wasm-decode")):
        required = wasm_dir / name
        if required not in packages:
            problems.append(f"no .wasm found under {_pkg_label(required)}. "
                            f"Run `bin/ocelli.sh {command}` first.")
    # S48 review S4. pkg-video and pkg-mpeg2 are shipped modules, so a
    # present directory must carry its module. The release stage builds
    # only the render and decode packs and the size jobs build what their
    # step names, so the requirement rides presence rather than the tree.
    # F-203's pkg-volume joins the same rule: the showcase serves it, so
    # a present directory that carries no .wasm is refused by name.
    for name, command in (("pkg-video", "wasm-video"),
                          ("pkg-mpeg2", "wasm-mpeg2"),
                          ("pkg-volume", "wasm-volume")):
        required = wasm_dir / name
        if required.is_dir() and required not in packages:
            problems.append(f"no .wasm found under {_pkg_label(required)}. "
                            f"Run `bin/ocelli.sh {command}` first.")
    for package in packages:
        for path in sorted(package.rglob("*")):
            if not path.is_file():
                continue
            try:
                blob = path.read_bytes()
            except OSError as error:
                problems.append(f"wasm path scan cannot read {path}: {error}")
                continue
            found = [marker for marker in
                     (b".cargo/registry", b".rustup/toolchains")
                     if marker in blob]
            for pattern in patterns:
                if path.suffix != ".wasm":
                    matched = viewer_build_check._spells_root(blob, pattern)
                else:
                    # Packed wasm strings need no left delimiter. Keep the
                    # matcher's right-side name boundary for longer homes.
                    start = blob.find(pattern)
                    matched = False
                    while start != -1:
                        end = start + len(pattern)
                        if end == len(blob) or not viewer_build_check._is_name_byte(blob[end]):
                            matched = True
                            break
                        start = blob.find(pattern, start + 1)
                if matched:
                    found.append(pattern)
            for pattern in dict.fromkeys(found):
                problems.append(f"wasm path leak in {path}: {os.fsdecode(pattern)!r}")
    if problems:
        problems.append("the wasm32 --remap-path-prefix configuration did not reach this build")
    else:
        modules = [str(path) for package in packages
                   for path in sorted(package.rglob("*.wasm"))]
        omission = " (sysroot pattern omitted: rustc unavailable)" if sysroot_src is None else ""
        print(f"OK: wasm path scan: {', '.join(modules)}, zero path hits{omission}")
    return problems


def check_size(accept: bool) -> list[str]:
    size = wasm_bytes()
    if size is None:
        return [f"no .wasm found under {PKG.relative_to(ROOT)}. "
                f"Run `bin/ocelli.sh wasm` first."]

    if not BUDGET.exists() or accept:
        BUDGET.parent.mkdir(parents=True, exist_ok=True)
        BUDGET.write_text(json.dumps({
            "bytes": size,
            "tolerance": TOLERANCE,
            "note": "Recorded measurement, not a guess. HLD Appendix A gate "
                    "A4 estimates 3-8 MB uncompressed before tuning, with "
                    "Naga dominating, and says it is unmeasured. Re-baseline "
                    "deliberately with --accept-size and say why in the "
                    "design plan.",
        }, indent=2) + "\n")
        verb = "re-baselined" if accept else "baselined"
        print(f"  wasm size {verb} at {size:,} bytes "
              f"({size / 1_048_576:.2f} MiB)")
        # The first baseline and the render re-baseline both still judge the
        # decode, video, mpeg2 and volume modules against their own
        # unedited records, N4.
        return (check_decode_size() + check_document_size()
                + check_video_size() + check_mpeg2_size()
                + check_volume_size())

    baseline = json.loads(BUDGET.read_text())["bytes"]
    ceiling = int(baseline * (1 + TOLERANCE))
    print(f"  wasm size {size:,} bytes, baseline {baseline:,}, "
          f"ceiling {ceiling:,}")
    problems = []
    if size > ceiling:
        problems.append(
            f"wasm module is {size:,} bytes, over the "
            f"{ceiling:,} byte ceiling ({TOLERANCE:.0%} above the "
            f"{baseline:,} byte baseline). Either reduce it or "
            f"re-baseline with --accept-size and record why.")
    if not accept:
        problems.extend(check_decode_size())
        problems.extend(check_document_size())
        problems.extend(check_video_size())
        problems.extend(check_mpeg2_size())
        problems.extend(check_volume_size())
    return problems


VIDEO_BUDGET = ROOT / "ci" / "wasm-video-size.json"
VIDEO_PKG = ROOT / "crates" / "ocelli-wasm" / "pkg-video"
# The video exports, from the bridge in crates/ocelli-wasm/src/video. The
# video worker also carries the session surface, which the render exports
# already name.
VIDEO_EXPORTS = (
    "video_open",
    "video_show",
    "video_metadata",
    "video_error",
    "video_error_code",
    "video_release",
)


def check_video_exports(pkg: Path, label: str = "video",
                        exports: tuple[str, ...] | None = None) -> list[str]:
    """The video bindings export the bridge and the session surface.

    F-242's mpeg2 module shares the surface, the feature implies
    video-worker, so the same binding text is checked under its own label
    and against its own declared list: the mpeg2 call passes
    `MPEG2_EXPORTS`, the place an mpeg2-only export lands tomorrow.
    """
    names = VIDEO_EXPORTS if exports is None else exports
    dts = pkg / "ocelli_wasm.d.ts"
    if not dts.is_file():
        return [f"{dts} is absent. The {label} pack did not emit bindings."]
    text = dts.read_text()
    problems = []
    for name in names:
        # The opening parenthesis ends the name, so `video_error` is not
        # found inside `video_error_code`.
        if f"export function {name}(" not in text:
            problems.append(f"{label} bindings do not export {name}")
    return problems


def check_video_size() -> list[str]:
    """F-241's third module, AC21's branch past the render tolerance.

    The budget is the recorded measurement in ci/wasm-video-size.json,
    re-baselined only by --accept-video.
    """
    # Slice C1 review pass 4 N1, the volume check's ordering carried one
    # return further: the bindings refusal runs before the no-.wasm return
    # too, so a pack that never built still names its missing bindings.
    # The bindings refusal runs before every record check and joins each
    # early return, so a missing record cannot hide a pack whose bindings
    # were never emitted.
    bindings = check_video_exports(VIDEO_PKG)
    size = wasm_bytes(VIDEO_PKG)
    if size is None:
        return [f"no .wasm found under {VIDEO_PKG.relative_to(ROOT)}. "
                f"Run `bin/ocelli.sh wasm-video` first."] + bindings
    if not VIDEO_BUDGET.exists():
        return ["ci/wasm-video-size.json is absent. Record the measured "
                "video module with `python3 scripts/pin_and_size_check.py "
                "--accept-video` after `bin/ocelli.sh wasm-video`. "
                "Do not invent the byte count."] + bindings
    recorded = json.loads(VIDEO_BUDGET.read_text())
    baseline = recorded["bytes"]
    tolerance = recorded["tolerance"]
    if tolerance != TOLERANCE:
        return [f"video size tolerance is {tolerance}, not {TOLERANCE}."] \
            + bindings
    ceiling = int(baseline * (1 + tolerance))
    print(f"  video wasm size {size:,} bytes, baseline {baseline:,}, "
          f"ceiling {ceiling:,}")
    problems = []
    if size > ceiling:
        problems.append(
            f"video wasm module is {size:,} bytes, over the "
            f"{ceiling:,} byte ceiling ({tolerance:.0%} above the "
            f"{baseline:,} byte baseline). Either reduce it or "
            f"re-baseline the video module with --accept-video and record "
            f"why in the design plan. The render budget is a different "
            f"record and is never re-baselined for a video overrun.")
    # S48 review S1. ceiling_bytes is a derived copy of this same
    # computation, not an authority, so a record whose stored copy
    # disagrees is refused instead of drifting silently beside the
    # ceiling this function computes.
    recorded_ceiling = recorded.get("ceiling_bytes")
    if recorded_ceiling is not None and recorded_ceiling != ceiling:
        problems.append(
            f"video size record's ceiling_bytes is {recorded_ceiling:,}, "
            f"not the computed ceiling {ceiling:,} ({tolerance:.0%} above "
            f"the {baseline:,} byte baseline). Re-record with "
            f"--accept-video.")
    problems.extend(bindings)
    return problems


def accept_video_budget() -> list[str]:
    """Re-baseline the video module from its own measured artefact.

    D7's accept path: the video record is written from `pkg-video` and
    nothing else is touched. The render and decode budgets are different
    records and are never written here. S48 review S1: the prior record
    is carried into `previous_record` in full. S48 review D1: the accept
    carries only `measured_history` forward and appends the outgoing
    measurement to it, skipping the append when the last history entry
    already holds the outgoing bytes and sha256, and `artifact_sha256`
    is the digest of the new module, so every top-level key describes
    the new artefact and nothing of the old record's provenance is
    copied beside the new bytes.
    `ceiling_bytes` is recomputed from the new measurement so it cannot
    disagree with the ceiling `check_video_size` computes.
    """
    size = wasm_bytes(VIDEO_PKG)
    if size is None:
        return [f"no .wasm found under {VIDEO_PKG.relative_to(ROOT)}. "
                f"Run `bin/ocelli.sh wasm-video` first."]
    # The digest is taken from the same module `wasm_bytes` measured: the
    # largest .wasm in the package, so a stray second module cannot make
    # the record's hash and its byte count disagree.
    modules = sorted(VIDEO_PKG.glob("*.wasm"))
    module = max(modules, key=lambda m: m.stat().st_size)
    # The one record key an accept carries over. S48 review S1: the
    # approved F-241 amendment composed the video record's history by
    # hand, so the accept preserves that chain instead of deleting it,
    # the way accept_mpeg2_budget keeps the record's cause. S48 review
    # D1: measured_history is the only key the new record inherits,
    # because every other top-level key certifies the new measurement
    # alone. The old record as a whole survives under `previous_record`,
    # and the outgoing measurement joins the history as its newest
    # entry, with the hash it certified while it was current.
    history: list = []
    previous = None
    if VIDEO_BUDGET.exists():
        previous = json.loads(VIDEO_BUDGET.read_text())
        history = list(previous.get("measured_history", []))
        if "bytes" in previous:
            outgoing: dict = {"bytes": previous["bytes"]}
            if "artifact_sha256" in previous:
                outgoing["sha256"] = previous["artifact_sha256"]
            # S48 review N1. The hand-composed history may already end
            # with the outgoing measurement, so the append is skipped
            # when the last entry has the same bytes and sha256, and the
            # current measurement is not listed twice.
            last = history[-1] if history else None
            if (last is None
                    or last.get("bytes") != outgoing["bytes"]
                    or last.get("sha256") != outgoing.get("sha256")):
                history.append(outgoing)
    VIDEO_BUDGET.parent.mkdir(parents=True, exist_ok=True)
    record = {
        "bytes": size,
        "tolerance": TOLERANCE,
        "ceiling_bytes": int(size * (1 + TOLERANCE)),
        "note": "Recorded measurement, not a guess. Re-baselined with "
                "--accept-video, which writes this file and nothing else.",
        "artifact_sha256": file_sha256(module),
    }
    if history:
        record["measured_history"] = history
    if previous is not None:
        record["previous_record"] = previous
    VIDEO_BUDGET.write_text(json.dumps(record, indent=2) + "\n")
    print(f"  video wasm re-baselined at {size:,} bytes "
          f"({size / 1_048_576:.2f} MiB)")
    return []


def accept_volume_budget() -> list[str]:
    """Re-baseline the volume module from its own measured artefact.

    D7's accept path, in the video accept's shape: the volume record is
    written from `pkg-volume` and nothing else is touched. The render,
    decode, video and mpeg2 budgets are different records and are never
    written here. The prior record is carried into `previous_record` in
    full, only `measured_history` joins the new record beside the new
    measurement, and `artifact_sha256` is the digest of the new module,
    so every top-level key describes the new artefact.
    `ceiling_bytes` is recomputed from the new measurement so it cannot
    disagree with the ceiling `check_volume_size` computes.
    """
    size = wasm_bytes(VOLUME_PKG)
    if size is None:
        return [f"no .wasm found under {VOLUME_PKG.relative_to(ROOT)}. "
                f"Run `bin/ocelli.sh wasm-volume` first."]
    # The digest is taken from the same module `wasm_bytes` measured: the
    # largest .wasm in the package, so a stray second module cannot make
    # the record's hash and its byte count disagree.
    modules = sorted(VOLUME_PKG.glob("*.wasm"))
    module = max(modules, key=lambda m: m.stat().st_size)
    history: list = []
    previous = None
    if VOLUME_BUDGET.exists():
        previous = json.loads(VOLUME_BUDGET.read_text())
        history = list(previous.get("measured_history", []))
        if "bytes" in previous:
            outgoing: dict = {"bytes": previous["bytes"]}
            if "artifact_sha256" in previous:
                outgoing["sha256"] = previous["artifact_sha256"]
            # The append is skipped when the last entry already holds the
            # outgoing bytes and sha256, so the current measurement is
            # not listed twice.
            last = history[-1] if history else None
            if (last is None
                    or last.get("bytes") != outgoing["bytes"]
                    or last.get("sha256") != outgoing.get("sha256")):
                history.append(outgoing)
    VOLUME_BUDGET.parent.mkdir(parents=True, exist_ok=True)
    record = {
        "bytes": size,
        "tolerance": TOLERANCE,
        "ceiling_bytes": int(size * (1 + TOLERANCE)),
        "note": "Recorded measurement, not a guess. Re-baselined with "
                "--accept-volume, which writes this file and nothing else.",
        "artifact_sha256": file_sha256(module),
    }
    if history:
        record["measured_history"] = history
    if previous is not None:
        record["previous_record"] = previous
    VOLUME_BUDGET.write_text(json.dumps(record, indent=2) + "\n")
    print(f"  volume wasm re-baselined at {size:,} bytes "
          f"({size / 1_048_576:.2f} MiB)")
    return []


MPEG2_BUDGET = ROOT / "ci" / "wasm-mpeg2-size.json"
MPEG2_PKG = ROOT / "crates" / "ocelli-wasm" / "pkg-mpeg2"
# F-242. The export surface is identical because mpeg2-worker implies
# video-worker, so the same six video exports plus the session surface are
# the binding text to check.
MPEG2_EXPORTS = VIDEO_EXPORTS


def check_mpeg2_size() -> list[str]:
    """F-242's fourth module, the operator decision's lazy MPEG-2 split.

    The budget is the first measurement of the mpeg2 worker, recorded when
    the module first built. It is never edited by hand.
    """
    # F-203 slice C1 fix round 4, the review's outside-this-slice finding:
    # the volume and video checks run the bindings refusal before every
    # record check and join it onto each early return, so a missing,
    # unmeasured or mistoleranced record cannot hide a pack whose
    # bindings were never emitted. This check had the pass 3 D1 shape on
    # F-242's module and now joins the same way.
    bindings = check_video_exports(MPEG2_PKG, "mpeg2", MPEG2_EXPORTS)
    size = wasm_bytes(MPEG2_PKG)
    if size is None:
        return [f"no .wasm found under {MPEG2_PKG.relative_to(ROOT)}. "
                f"Run `bin/ocelli.sh wasm-mpeg2` first."] + bindings
    if not MPEG2_BUDGET.exists():
        return ["ci/wasm-mpeg2-size.json is absent. Record the measured "
                "mpeg2 module with `python3 scripts/pin_and_size_check.py "
                "--accept-mpeg2` after `bin/ocelli.sh wasm-mpeg2`. "
                "Do not invent the byte count."] + bindings
    recorded = json.loads(MPEG2_BUDGET.read_text())
    if recorded.get("unmeasured") or "bytes" not in recorded:
        return ["ci/wasm-mpeg2-size.json is unmeasured. Record the "
                "measured mpeg2 module with `python3 "
                "scripts/pin_and_size_check.py --accept-mpeg2` after "
                "`bin/ocelli.sh wasm-mpeg2`. Do not invent the byte count."] \
            + bindings
    baseline = recorded["bytes"]
    tolerance = recorded["tolerance"]
    if tolerance != TOLERANCE:
        return [f"mpeg2 size tolerance is {tolerance}, not {TOLERANCE}."] \
            + bindings
    ceiling = int(baseline * (1 + tolerance))
    print(f"  mpeg2 wasm size {size:,} bytes, baseline {baseline:,}, "
          f"ceiling {ceiling:,}")
    problems = []
    if size > ceiling:
        problems.append(
            f"mpeg2 wasm module is {size:,} bytes, over the "
            f"{ceiling:,} byte ceiling ({tolerance:.0%} above the "
            f"{baseline:,} byte baseline). Either reduce it or "
            f"re-baseline the mpeg2 module with --accept-mpeg2 and record "
            f"why in the design plan. The video budget is a different "
            f"record and is never re-baselined for an mpeg2 overrun.")
    # Slice C1 pass 6 N2. The success path joins the bindings computed at
    # the top, as check_volume_size and check_video_size end, instead of
    # reading the d.ts and js a second time: two copies of one answer could
    # drift if one call's arguments changed.
    problems.extend(bindings)
    return problems


def accept_mpeg2_budget() -> list[str]:
    """Re-baseline the mpeg2 module from its own measured artefact.

    D7's accept path: the mpeg2 record is written from `pkg-mpeg2` and
    nothing else is touched. The render, decode and video budgets are
    different records and are never written here.
    """
    size = wasm_bytes(MPEG2_PKG)
    if size is None:
        return [f"no .wasm found under {MPEG2_PKG.relative_to(ROOT)}. "
                f"Run `bin/ocelli.sh wasm-mpeg2` first."]
    # The record's cause sentence is the operator decision's own provenance,
    # written once when the placeholder was planted. An accept rewrites the
    # measurement, never the reason the module exists, so the cause carries
    # over and only a record with none leaves none.
    cause = None
    if MPEG2_BUDGET.exists():
        cause = json.loads(MPEG2_BUDGET.read_text()).get("cause")
    MPEG2_BUDGET.parent.mkdir(parents=True, exist_ok=True)
    record = {
        "bytes": size,
        "tolerance": TOLERANCE,
        "note": "Recorded measurement, not a guess. Re-baselined with "
                "--accept-mpeg2, which writes this file and nothing else.",
    }
    if cause is not None:
        record["cause"] = cause
    MPEG2_BUDGET.write_text(json.dumps(record, indent=2) + "\n")
    print(f"  mpeg2 wasm re-baselined at {size:,} bytes "
          f"({size / 1_048_576:.2f} MiB)")
    return []



def check_openjph_vendor(
    vendor: Path = OPENJPH_VENDOR,
    workspace: Path = CARGO,
) -> list[str]:
    """Prove the exact published package and its workspace wiring.

    Deviation D-22 with the D-31 patch recorded beside it: every published
    file must match the archive byte for byte except the patched source
    files and standalone test lock, which have their own reviewed digests. The additions this
    repository writes are the inventory, the patch provenance and the
    licence notice.
    """
    problems = []
    inventory_path = vendor / "PACKAGE-INVENTORY.sha256"
    if not inventory_path.is_file():
        return ["openjph-core vendor has no PACKAGE-INVENTORY.sha256"]
    if file_sha256(inventory_path) != OPENJPH_INVENTORY_SHA256:
        problems.append(
            "openjph-core published-package inventory digest does not match "
            "the immutable crates.io archive inventory")
    inventory = {}
    for line in inventory_path.read_text().splitlines():
        digest, separator, name = line.partition("  ")
        if not separator or not re.fullmatch(r"[0-9a-f]{64}", digest):
            problems.append(f"openjph-core inventory row is invalid: {line!r}")
            continue
        if name in inventory:
            problems.append(f"openjph-core inventory repeats {name}")
        inventory[name] = digest
    if len(inventory) != OPENJPH_PUBLISHED_FILES:
        problems.append(
            f"openjph-core inventory has {len(inventory)} published files, "
            f"expected the archive's exact {OPENJPH_PUBLISHED_FILES}")

    actual = {
        str(path.relative_to(vendor)) for path in vendor.rglob("*")
        if path.is_file()
    }
    expected = set(inventory) | OPENJPH_ADDITIONS
    for name in sorted(set(inventory) - actual):
        problems.append(f"openjph-core published file is absent: {name}")
    for name in sorted(actual - expected):
        problems.append(f"openjph-core carries an unrecorded file: {name}")
    for name, digest in sorted(inventory.items()):
        path = vendor / name
        if path.is_file() and name not in OPENJPH_PATCHED_HASHES \
                and file_sha256(path) != digest:
            problems.append(
                f"openjph-core published file changed: {name}. The recorded "
                f"patch covers only {sorted(OPENJPH_PATCHED_HASHES)}")

    try:
        vcs = json.loads((vendor / ".cargo_vcs_info.json").read_text())["git"]["sha1"]
    except (FileNotFoundError, KeyError, json.JSONDecodeError):
        vcs = None
    if vcs != OPENJPH_VCS:
        problems.append(f"openjph-core VCS revision is {vcs!r}, expected {OPENJPH_VCS}")

    provenance = vendor / "PATCH-PROVENANCE.md"
    if not provenance.is_file() or file_sha256(provenance) != OPENJPH_PROVENANCE_SHA256:
        problems.append(
            "openjph-core PATCH-PROVENANCE.md is absent or does not match "
            "the exact reviewed patch record")
    for name, digest in sorted(OPENJPH_PATCHED_HASHES.items()):
        path = vendor / name
        if path.is_file() and file_sha256(path) != digest:
            problems.append(
                f"openjph-core {name} has undeclared changes beyond the "
                "exact D-31 colour-transform or F-329 test-lock patch")

    try:
        root = tomllib.loads(workspace.read_text())
        exclude = root["workspace"]["exclude"]
        dependency = root["workspace"]["dependencies"]["openjph-core"]
    except (FileNotFoundError, KeyError, tomllib.TOMLDecodeError):
        exclude, dependency = [], None
    if "vendor/openjph-core-0.1.0" not in exclude:
        problems.append("workspace does not exclude vendor/openjph-core-0.1.0")
    if not isinstance(dependency, dict) or dependency.get("version") != "=0.1.0" \
            or dependency.get("path") != "vendor/openjph-core-0.1.0":
        problems.append(
            "workspace openjph-core dependency is not the exact path and version")
    return problems


def check_reconstruction_vendors(
    vendor_root: Path = ROOT / "vendor",
    workspace: Path = CARGO,
    lockfile: Path = ROOT / "Cargo.lock",
) -> list[str]:
    """Bind the exact vendor packages and each graph-wide patch identity."""
    workspace_config = tomllib.loads(workspace.read_text())
    exclusions = workspace_config["workspace"].get("exclude", [])
    patches = workspace_config.get("patch", {}).get("crates-io", {})
    lock = tomllib.loads(lockfile.read_text())["package"]

    problems = []
    for (crate, version), (inventory_hash, provenance_hash, patched) in RECONSTRUCTION_VENDORS.items():
        name = f"{crate}-{version}"
        path = f"vendor/{name}"
        vendor = vendor_root / name
        locked = [package for package in lock if package["name"] == crate]
        if path not in exclusions or patches.get(crate) != {"path": path}:
            problems.append(f"{name} workspace must select the exact vendor patch")
        if (len(locked) != 1 or locked[0].get("version") != version
                or "source" in locked[0] or "checksum" in locked[0]):
            problems.append(f"{name} lock must select exactly one local package identity")

        inventory = vendor / "PACKAGE-INVENTORY.sha256"
        if not inventory.is_file() or file_sha256(inventory) != inventory_hash:
            problems.append(f"{name} published-package inventory digest does not match")
            continue
        expected = {}
        for row in inventory.read_text().splitlines():
            digest, filename = row.split("  ", 1)
            expected[filename.removeprefix("./")] = digest
        expected.update(patched)
        expected["PACKAGE-INVENTORY.sha256"] = inventory_hash
        expected["PATCH-PROVENANCE.md"] = provenance_hash

        actual = {file.relative_to(vendor).as_posix() for file in vendor.rglob("*")
                  if file.is_file() or file.is_symlink()}
        for filename in sorted(actual - expected.keys()):
            problems.append(f"{name} carries an unrecorded file: {filename}")
        for filename, digest in sorted(expected.items()):
            file = vendor / filename
            if file.is_symlink() or not file.is_file() or file_sha256(file) != digest:
                problems.append(f"{name} {filename} is absent or differs from its pin")
    return problems


def check_openjph_redistribution(vendor: Path = OPENJPH_VENDOR) -> list[str]:
    """Refuse to publish while the BSD notice is absent or its bytes differ.

    `openjph-core` 0.1.0's published archive carries no notice. The file at
    `vendor/openjph-core-0.1.0/LICENSE` is the upstream OpenJPH text at tag
    0.26.3, and `OPENJPH_LICENCE_SHA256` pins those bytes. A missing LICENSE
    keeps the original refusal, including when some other notice name is
    present. A present LICENSE whose bytes differ is refused on the hash.

    It is NOT in the `pins` gate and therefore not in `--floor`, `--sprint` or
    `--all`. `/release` invokes this flag. The probes `pins.openjph-notice`
    and `pins.openjph-notice-hash` prove both refusals.
    """
    licence = vendor / "LICENSE"
    if not licence.is_file():
        return [
            "openjph-core 0.1.0 carries no BSD notice or copyright material, so it "
            "cannot be redistributed. Its crates.io archive has no "
            f"{', '.join(OPENJPH_NOTICE_FILES)} and the registry reports no "
            "repository URL to obtain one from. BSD-2-Clause permits "
            "redistribution only with its notice conditions retained. Obtain the "
            f"complete notice, place it at {vendor.name}/LICENSE, record its hash "
            "beside the other vendored licence hashes, and see D-22 in "
            "docs/hld/DEVIATIONS.md."
        ]
    digest = file_sha256(licence)
    if digest != OPENJPH_LICENCE_SHA256:
        return [
            "openjph-core 0.1.0 LICENSE sha256 is "
            f"{digest}, expected {OPENJPH_LICENCE_SHA256}"
        ]
    return []


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--with-size", action="store_true")
    parser.add_argument("--accept-size", action="store_true")
    parser.add_argument("--scan-wasm-paths", action="store_true",
                        help="scan built package bytes only, without pins or record writes")
    parser.add_argument(
        "--accept-video", action="store_true",
        help="re-baseline the video module from pkg-video, writing "
             "ci/wasm-video-size.json and nothing else. The render and "
             "decode budgets are never touched.")
    parser.add_argument(
        "--accept-mpeg2", action="store_true",
        help="re-baseline the mpeg2 module from pkg-mpeg2, writing "
             "ci/wasm-mpeg2-size.json and nothing else. The render, "
             "decode and video budgets are never touched.")
    parser.add_argument(
        "--accept-volume", action="store_true",
        help="re-baseline the volume module from pkg-volume, writing "
             "ci/wasm-volume-size.json and nothing else. The render, "
             "decode, video and mpeg2 budgets are never touched.")
    parser.add_argument(
        "--accept-decode-size", action="store_true",
        help="re-baseline the decode module from pkg-decode, measuring "
             "raw and gzip at compression level 9 and writing "
             "ci/wasm-decode-size.json and nothing else. Requires "
             "--cause. The render budget is never touched.")
    parser.add_argument(
        "--accept-document-size", action="store_true",
        help="re-baseline the document module from pkg-document, measuring "
             "raw and gzip at compression level 9 and writing "
             "ci/wasm-document-size.json and nothing else. Requires "
             "--cause. The render and decode budgets are never touched.")
    parser.add_argument(
        "--cause", action="store",
        help="the recorded cause of a --accept-decode-size or "
             "--accept-document-size re-baseline")
    parser.add_argument(
        "--require-redistribution", action="store_true",
        help="refuse a vendored package whose licence notice is absent. "
             "/release passes this. No development profile does.")
    args = parser.parse_args(argv)

    # AC11. The accept records the cause beside the measurement, so a
    # cause-less accept is refused before anything is scanned or written.
    if (args.accept_decode_size or args.accept_document_size) and not args.cause:
        print("FAIL: pin or size gate")
        print("  --accept-decode-size and --accept-document-size require "
              "--cause: the accept records the cause of the re-baseline "
              "beside the measurement.")
        return 1

    if args.scan_wasm_paths:
        problems = check_wasm_paths()
        if problems:
            print("FAIL: wasm path scan")
            for problem in problems:
                print(f"  {problem}")
        return int(bool(problems))

    problems = check_pins()
    problems.extend(check_ritk_vendor())
    problems.extend(check_dicom_object_vendor())
    problems.extend(check_reconstruction_vendors())
    problems.extend(check_openjph_vendor())
    if args.require_redistribution:
        problems.extend(check_openjph_redistribution())
    # F-281's pre-write refusal guards every budget write, the video,
    # mpeg2, volume and decode accept paths included. One scan runs before
    # any write: an accept flag alone proves the packages clean before it
    # touches its record, and an accept flag combined with --with-size
    # skips the write instead of writing first and failing after.
    # --scan-wasm-paths above stays the read-only early exit and never
    # writes a budget.
    # Slice C1 review D2: the bindings check runs beside that scan and
    # before the video and volume accept writes, so a pack whose bindings
    # leak or were never emitted is refused before its record certifies
    # the leaking module's bytes. Slice C1 review pass 4, the mpeg2
    # accept joins them: it is F-242's module and the pass 3 D2 shape.
    path_problems: list[str] | None = None
    if (args.accept_video or args.accept_mpeg2 or args.accept_volume
            or args.with_size or args.accept_size or args.accept_decode_size
            or args.accept_document_size):
        path_problems = check_wasm_paths()
        problems.extend(path_problems)
    export_problems: list[str] | None = None
    if args.accept_video or args.accept_volume or args.accept_mpeg2:
        export_problems = []
        if args.accept_video:
            export_problems.extend(check_video_exports(VIDEO_PKG))
        if args.accept_volume:
            export_problems.extend(check_volume_exports(VOLUME_PKG))
        if args.accept_mpeg2:
            export_problems.extend(
                check_video_exports(MPEG2_PKG, "mpeg2", MPEG2_EXPORTS))
        problems.extend(export_problems)
    if args.accept_video and not path_problems and not export_problems:
        problems += accept_video_budget()
    if args.accept_mpeg2 and not path_problems and not export_problems:
        problems += accept_mpeg2_budget()
    if (args.accept_volume and not path_problems and not export_problems):
        problems += accept_volume_budget()
    if args.accept_decode_size and not path_problems:
        problems += accept_decode_size(args.cause)
    if args.accept_document_size and not path_problems:
        problems += accept_document_size(args.cause)
    if args.with_size or args.accept_size:
        if not (args.accept_size and path_problems):
            problems += check_size(args.accept_size)
        problems += check_package_licences()

    # Slice C1 review pass 4 N2. --accept-volume --with-size reads the
    # same emitted bindings twice, once for the accept's export check and
    # once for the size check's join, and the same sentence printed twice
    # read as two findings. The gate still fails on any problem, so the
    # de-duplication only stops one finding being counted twice.
    problems = list(dict.fromkeys(problems))

    if problems:
        print("FAIL: pin or size gate")
        for problem in problems:
            print(f"  {problem}")
        return 1

    print(f"OK: {', '.join(sorted(EXACT_PINNED))} pinned exactly" +
          (", wasm size within budget, package licences match"
           if args.with_size else ""))
    return 0


if __name__ == "__main__":
    sys.exit(main())
