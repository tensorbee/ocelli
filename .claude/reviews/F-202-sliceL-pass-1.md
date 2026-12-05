# F-202 review, slice L, pass 1

**Reviewed**: HEAD `7abbd94d` on `work/f-202-glm-s49`, worktree
`/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f202`, range
`HEAD~1..HEAD`. `git write-tree` = `50c8277cc360e03d2b714485163153dedda4ec39`
before and after the pass. No unstaged paths. `git diff --quiet HEAD` exit 0
at the end.
**Author / reviewer**: implementer another model (GLM per the coordinator).
Reviewer Claude Opus 5.5, independent of the implementation.
**Result**: 2 defects, 3 smells, 2 nitpicks

## Acceptance challenged

The design's coordinator finding asks for four things: the closure includes
every shipped wasm module's resolve, `alloc-stdlib` gains its pinned text,
the notices file is regenerated, and a regression test removes the decode
resolve and sees the gate go red.

- Closure. Derived independently with `cargo tree` at the exact
  `wasm-decode` flags, the default render module on wasm32, and the five
  native archive targets. Union diffed against the THIRD_PARTY_LICENSES
  crate index. Equal except `termcolor 1.4.1`, which only the pre-existing
  metadata render walk names (over-inclusion, pre-existing, not this slice).
  The three vendored path packages `dicom-object`, `openjph-core` and
  `ritk-codecs` are correctly in the decode graph.
- `stage.mjs:38` runs exactly `wasm` and `wasm-decode`, `:59-62` copies
  exactly `pkg` and `pkg-decode`. Video and mpeg2 modules are not shipped.
  Their graphs at `--no-default-features --features video-worker` and
  `mpeg2-worker` add no package missing from the file today.
- `DECODE_TREE_COMMAND` (`scripts/licence_check.py:1317-1322`) matches
  `bin/ocelli.sh:823-824` flags and target. wasm-pack's `--config
  $WASM_REMAP` only carries rustflags remaps, no feature or patch change.
- Regression: removing the decode walk turns four tests and `binaries` red.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `cargo tree --locked --offline -p ocelli-wasm --no-default-features --features decode-worker -e normal,build --prefix none --format '{p}' --target wasm32-unknown-unknown` | tree 50c8277c | now | 0, 89 non-path packages plus 3 vendored, 52 not in the render graph |
| same for default render and 5 native targets, union vs crate index | tree 50c8277c | now | union is a subset of the file, file minus union is `termcolor` only |
| crate index HEAD~1 vs HEAD | `git show HEAD~1:THIRD_PARTY_LICENSES` | now | 105 to 160, zero dropped, 55 added, all 55 in the decode graph |
| carrier lines (sha256, crate, version, file) HEAD~1 vs HEAD | both files | now | 204 to 293, zero lost, zero with a changed sha256 |
| licence text bodies per sha256 HEAD~1 vs HEAD | both files | now | 71 to 101 bodies, every HEAD~1 body byte-identical at HEAD |
| Rust standard library section | both files | now | identical shasum |
| `L.generate_third_party_licenses()` then `cmp` | tree 50c8277c | now | cmp 0, byte-equal, not hand-edited |
| `python3 -B -m unittest discover -s scripts/tests -p test_licence_check.py` | tree 50c8277c | now | 0, 75 tests OK |
| `bin/ocelli.sh gate licences` | tree 50c8277c | now | 0, ALL GREEN 1 gate |
| `python3 scripts/prose_check.py` | tree 50c8277c | now | 0, 1999 files clean |
| `python3 scripts/licence_check.py binaries` | tree 50c8277c | now | 0 |
| alloc-stdlib `.cargo_vcs_info.json` | `~/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/alloc-stdlib-0.2.4` | now | sha1 `ae42d22078b98549e987d2f03d12df7b984fde47`, equals the pin URL commit |
| `curl` pin URL, `shasum -a 256` | raw.githubusercontent.com at ae42d220 | now | `c0c56f26...e518ae`, equals the pinned file and sources.toml, and equals alloc-no-stdlib 2.0.4's packaged LICENSE |
| alloc-stdlib Cargo.toml `license` | registry and upstream at ae42d220 | now | `BSD-3-Clause` both. Pinned text is the 3-clause BSD text, Copyright (c) 2016 Dropbox, Inc. |
| `curl` CC0 legalcode.txt, `shasum -a 256` | creativecommons.org | now | `a2010f34...cf0499`, equals the pin |
| dicom-* `.cargo_vcs_info.json` | registry | now | core and dictionary-std at `56d71387`, encoding, parser and transfer-syntax-registry at `39603cef`. No licence file in any of the five. `license = "MIT OR Apache-2.0"` in all five |
| `git fetch --depth 1 https://github.com/Enet4/dicom-rs <sha>` | both commits | now | 128, `upload-pack: not our ref` for both |
| raw.githubusercontent.com LICENSE-MIT, GitHub commits API, Software Heritage revision API | both commits, and tag commit `2941c54c` as control | now | 404, 422, 404 for both. Control 200, 200, 200 |
| `git ls-remote` | Enet4/dicom-rs | now | `v0.10.0` is `2941c54c`, neither published commit is a ref |
| encoding-index-* and encoding_index_tests Cargo.toml | registry | now | `license = "CC0-1.0"` in all six, no `.cargo_vcs_info.json`, no licence file |

## Defects

### D1, the build-command test passes when the shipped decode build gains a feature

**Where**: `scripts/tests/test_licence_check.py:849-850`
**What**: The test asserts that the string `--no-default-features --features
decode-worker` occurs anywhere in `bin/ocelli.sh`, and separately that
`DECODE_TREE_COMMAND` contains the same tokens. It never binds the
`wasm-decode` arm's feature list to the command's feature list.
**Trigger**: mutation M4. `bin/ocelli.sh:824` changed to `--features
decode-worker,video-worker`. The substring still matches.
**Expected**: the test goes red, because the shipped decode module's graph
and the walk's graph now differ, which is exactly the drift the test's own
comment says it guards ("resolves the feature set the shipped build uses,
read from the two build scripts").
**Actual**: 75 tests OK, `binaries` exit 0.
**Why it is wrong**: microscope section 2, a test that passes both ways is a
defect. The design finding asks that the closure include every shipped
module's resolve, and this is the only guard tying the walk to the build.
**Scope and regression**: no gap today, because video-worker adds no package
outside the file. Smallest regression: extract the `wasm-decode)` arm from
`bin/ocelli.sh`, parse its `--features` value and `--no-default-features`
flag, and assert equality with `DECODE_TREE_COMMAND`'s, rather than a
substring test. The same applies to the `--target` triple.

### D2, SOURCE-POLICY still records alloc-stdlib as not shippable and has no row for the new notice sources

**Where**: `docs/SOURCE-POLICY.md:172`, and the "Shipped binary notice
sources" list at `docs/SOURCE-POLICY.md:178-246`
**What**: Row 172 says alloc-stdlib is "yes, not shippable". This slice ships
it with a pinned notice. The section that enumerates every `ci/notices/`
source (choosealicense, apache.org, zlib, rust-docs, objc2, gl-rs and so on,
"F-220 copies licence texts into `ci/notices/` and names each source")
gains no entry for creativecommons.org (CC0-1.0 pin), dropbox/rust-alloc-no-stdlib
at `ae42d220`, or the two template-only fallbacks (Enet4/dicom-rs and the
encoding-index crates).
**Trigger**: `grep -n 'not shippable\|creativecommons\|CC0\|dropbox' docs/SOURCE-POLICY.md`
returns row 172 and the CC BY 3.0 URI only.
**Expected**: a new dated row in the style of `openjph-core 0.1.0, notice
obtained` (row 157), and the three-question entries for the two new sources.
**Why it is wrong**: a false claim in tracked prose (microscope section 3) on
the provenance record `sources.toml`'s own header defers to
("docs/SOURCE-POLICY.md records that refusal").
**Scope and regression**: present on HEAD. Smallest fix is a prose change.
No checker enforces the table, so nothing will catch the next drift either.

## Smells

### S1, the decode walk's build-edge kind is unguarded

**Where**: `scripts/licence_check.py:1320`
**Trigger**: mutation M5, `-e normal,build` to `-e normal` in
`DECODE_TREE_COMMAND` only. 75 OK, `binaries` 0.
**Mechanism**: no decode-only build dependency exists today, so the closure is
unchanged. The first decode-only crate with a `build.rs` dependency would be
dropped from the notices with every gate green. The test asserts three
tokens of the command and not this one. Regression: assert `-e normal,build`
in `test_the_decode_walk_uses_the_shipped_build_command`, or derive it from
`NATIVE_TREE_COMMAND`'s edge set.

### S2, two comments still say the decode module does not ship

**Where**: `bin/ocelli.sh:820` ("F-110. Not the shipping module.") and
`crates/ocelli-wasm/Cargo.toml:89` ("The shipping module is the render worker.")
**Mechanism**: pre-existing, outside the diff, but directly contradicts the
premise the new `DECODE_TREE_COMMAND` comment and `release-policy.md` now
state. A maintainer trusting the build script comment is the shape that
produced this finding in the first place. Carried, not caused, by slice L.

### S3, five dicom-* crates ship a synthesised MIT notice beside the author's real one (plausible concern, legal judgement for the operator)

**Where**: `THIRD_PARTY_LICENSES:3248-3268` and `ci/notices/sources.toml`
dicom fallback rows
**What**: the template path renders `Copyright (c) Eduardo Pinho
<enet4mikeenet@gmail.com>`. The same file already carries, for vendored
`dicom-object 0.10.0`, the upstream v0.10.0 tag `LICENSE-MIT` (sha256
`77fbf925`, `Copyright (c) 2016 Eduardo Pinho`), which
`vendor/dicom-object-0.10.0/PATCH-PROVENANCE.md:41-50` accepted because the
packaged commit is unreachable. So the project ships two different notices for
one author and one licence, and the synthesised one is not the notice the
author wrote. The fallback reason is truthful (reproduced above), and
`published_commit_problems` does refuse a `[[crate]]` pin at the tag, so the
implementer followed the checker's rule. The concern is that the rule now
forces a weaker notice than one the repository already trusts. Unconfirmed as
a licence breach. Needs an operator ruling, either accept the template or add
a mechanism for a recorded tag-commit text like the `[[earlier]]` precedent.

## Nitpicks

- N1. `ci/notices/sources.toml:5-6` lists the `[[file]]` rows verify-upstream
  does not re-fetch as "MIT, Apache-2.0, Zlib or rust-std". CC0-1.0 is now a
  fifth.
- N2. `docs/lld/release-policy.md:29` still says "compiled into the wasm
  module" in the sentence before the new decode-module sentence. README's
  matching sentence was changed to "the wasm modules".

## Mutation table

| # | Mutation | Unit suite | `licence_check.py binaries` | Verdict |
|---|---|---|---|---|
| M1 | delete `found.update(_decode_shipped(data))` | red, 4 FAIL (count 160, decode names, tracked file, no-fetch) | 1 | killed |
| M2 | drop `--no-default-features` from `DECODE_TREE_COMMAND` | red, 1 FAIL (command test) | 0 | killed by the string test only, closure identical today |
| M3 | rename alloc-stdlib `[[crate]]` row (missing pin) | red, 2 ERROR 3 FAIL | 1 | killed |
| M4 | `bin/ocelli.sh:824` features `decode-worker,video-worker` | green | 0 | survived, D1 |
| M5 | decode walk `-e normal` | green | 0 | survived, S1 |

Every mutation was applied in place after copying the file to
`rev-f202L/bak/`, then copied back and checked with `cmp` (all "restored").

## Verified clean

- Closure equality against an independent cargo tree derivation, all 7
  graphs, vendored path packages included.
- No package, carrier or licence text that shipped at HEAD~1 was dropped or
  altered. The 1,062 deleted lines in the THIRD_PARTY_LICENSES numstat are
  diff alignment from the sha-ordered groups shifting, not removed content.
- THIRD_PARTY_LICENSES is the generator's output byte for byte.
- alloc-stdlib pin: commit, bytes, sha256 check (`pinned_digest_problems`),
  and the published-commit check (`published_commit_problems`) all agree.
- CC0-1.0 pin bytes equal the live Creative Commons legalcode.txt. All six
  encoding-index crates declare CC0-1.0 and carry no licence file and no
  vcs info, so their fallback reason is true.
- dicom-rs: both published commits reproduced unreachable by git fetch, raw,
  the GitHub API and Software Heritage. The five crates declare
  `MIT OR Apache-2.0`, the elected MIT text is the declared licence.
- Template-only fallback path: first use in the shipped file (zero
  `_NO_FILE_SENTENCE` lines at HEAD~1, eleven now). Its rendering carries the
  no-licence-file sentence and the authors line for each carrier.
- THIRD_PARTY_NOTICES is vendor-only and unaffected by the closure change.

## Limitations and handoff

- `gate packages` and a real `npm pack` were not run, so the tarball copy of
  the regenerated file was not observed.
- "its archive" in the dicom fallback reason is unnamed. Reviewer took it as
  Software Heritage and reproduced 404 there. If it meant something else it
  was not checked.
- Pre-existing over-inclusion of `termcolor 1.4.1` by the metadata render walk
  is noted, not filed against this slice.
- Next owner: implementer remediates D1 and D2 and S1, operator rules on S3,
  then a fresh pass.
