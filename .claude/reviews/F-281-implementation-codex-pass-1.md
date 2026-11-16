# F-281 implementation independent review pass 1

Date: 2026-11-15. Implementation author: Codex /root/review_f279.
Reviewer: Codex /root/review_f241_identity.
**2 defects, 0 smells, 0 nitpicks. Changes required.** The defects concern
configured path identities and input validation. Existing frozen artifacts
pass the approved scan, and the recorded build/size evidence is valid within
its stated source scope. This review does not approve full-story completion.

## Exact scope

Worker `/private/tmp/ocelli-s48-f281`, base
`c2a3f2d1d08d761e44134c2e01eee22fa878b7c0`, staged 14-path tree
`170790a77060ccac9714f727f68f4c0f3d5cf778`.
Full approved plan SHA-256:
`b2c5590637a72cc9a4d5aa0de6fde42001665310e21bf00c4a73389e19d7bfa3`.
The full plan/amendments and AC1 through AC15 inventory, complete frozen
implementation, final progress/handback and relevant author proofs were read.
The reviewer waited for author release before reading generated artifacts.

Independent source hashes for all 14 owned paths are retained in
`/private/tmp/S48-F281-independent-evidence/artifact-proof.json`.
Cached diff against the supplied tree and unstaged tracked diff each exit 0.
All source hashes remain unchanged through the review. No author source,
index, current package artifact or record was mutated.

## D1: resolving HOME discards the configured literal home spelling

`check_wasm_paths` assigns `home = home.resolve()` before constructing its
patterns. It retains the resolved home only. With HOME pointing through a
symlink, a built file containing the configured logical HOME prefix can pass
with zero reported path hits. The generic cargo/toolchain markers do not
cover an ordinary source path elsewhere beneath that home.

A direct isolated fixture creates a real physical-home directory and a
configured-home symlink, sets HOME to that symlink, and plants the literal
configured-home/private-source/lib.rs spelling in a dummy module. The scan
accepts it. This is the actual configured builder namespace, not an arbitrary
unknown path or encoded-text expansion.

The effect reaches the real public build surfaces in reviewer-owned scratch
repositories:

- Actual stage.mjs, with its build commands stubbed as the existing approved
  fixture does, exits 0, removes the prior dist marker and copies the planted
  logical-home bytes into dist. The scanner prints zero path hits.
- Actual main accept orchestration returns 0 and rewrites the copied budget
  to 111 bytes for that same planted module instead of refusing it. Unrelated
  vendor/pin/licence checks and fixture locations are isolated. Raw data and
  records in the author checkout are untouched.

Preserve and inspect both the configured logical/absolute home spelling and
its resolved identity, with the existing literal boundary rules. Keep the
ROOT/CARGO_HOME/sysroot identities consistent with actual build inputs. Add
permanent raw-alias negative controls through the scanner and stage/accept
surfaces, plus physical spelling, clean and longer-name positive controls.
This does not authorize a new text decoder or change F-266's matcher.

## D2: required resolved-root/no-op guards compare unnormalized strings

The shell function rejects literal `/` and literal replacement strings, but
never resolves computed HOME/CARGO_HOME spellings before those comparisons.
The approved Approach requires refusal when resolved cargo home is root,
and source-equals-replacement rejection prevents a no-op remap.

Actual shell invocations with the permanent suite's inert tools demonstrate:

| Input | Independently resolved identity | Shell exit | Build tool called |
|---|---|---:|---|
| CARGO_HOME=/ | / | 1 | no |
| CARGO_HOME=/private/tmp/../.. | / | 0 | yes |
| CARGO_HOME=/private/tmp/../../cargo | /cargo | 0 | yes |
| HOME=/private/tmp/../.. | / | 0 | yes |

These are correct Darwin inputs. The resolution values are recorded using
Path.resolve in the evidence. Validate normalized physical identities before
the wasm-pack invocation, retain the configured spellings needed for remaps,
and apply root/replacement checks to every relevant spelling. Keep the
positive control for a new nonexistent CARGO_HOME: validation must not require
that cargo create it before the build. No flag precedence, native-build,
tolerance, replacement-value or public-command change is requested.

The initial reviewer normalization examples used /tmp/.., which resolves to
/private on this Darwin host because /tmp is a symlink. Those are preserved
as setup history and are not evidence for a resolved-root failure. The table
above uses corrected paths whose resolved identities were explicitly checked.

## Approved literal-text limit, not an additional implementation defect

Ordinary text fixtures spell a home containing a space as either
`/Users/builder%20name/src/a.rs` or JSON escaped slashes
`\/Users\/builder name\/src\/a.rs`. Both pass, while the raw literal spelling
refuses. These observations are retained in control-results.json.

The approved Approach explicitly requires reusing the literal
viewer_build_check._spells_root matcher. The implementation does so. As root
confirmed during review, encoded/escaped text support is a named limit of
that selected policy, not a third implementation defect or permission to
add a general decoder. No encoded-form coverage is claimed here. Binary
packed strings correctly omit a left delimiter requirement while retaining
the right-side longer-name boundary. An independent short-home /c control
accepts /cargo and /core, and refuses /c/source, as required. Its results
are in short-home-results.json. The existing left-glued, short-name,
longer-home and generic-marker distinctions must survive the two repairs.

## Verified implementation and evidence

All 18 current files under the two actual discovered built package outputs
have zero raw HOME/registry/toolchain/checkout prefix hits. The current scanner
also returns no problems. Actual binary identities reproduce:

| Artifact | Bytes | SHA-256 |
|---|---:|---|
| Render | 2207285 | `a2d8329f6be0c5d5faf11152e0736d6c803a4d3f94e4302588649a987ff3b0ff` |
| Decode | 16318 | `7bc0da3a80151ba92e162f0bca1572e21bf9f74e775b0addc7b084fb748e2df3` |

The retained unremapped actual render is 2211825 bytes with 193 raw home hits.
The history arithmetic is exact: 60629 accumulated growth from the 2151196
record, minus 4540 same-base remap bytes, equals 56089 total delta. The
fraction rounds to 0.0261, tolerance stays 0.05 and the new ceiling is 2317649.
The whole prior F-050 history object, including F-039, is preserved exactly
under previous. The decode budget is byte-identical to base. The stated
c7326940..c2a3f2d1 range has 128 commits touching crates or Cargo.lock.

The three target-specific shell arms preserve existing feature arguments and
use the ordered TOML array. Generic rustflags refuse even when empty. Native
configuration is unchanged. The author cold-native log contains 165 actual
rustc invocations and no remap flag, matching its exit-0 observation. That
compilation was not repeated by the reviewer.

The accept guard correctly skips writes when the scanner actually reports a
problem, while normal size mode retains ceiling/licence diagnostics. The
published leak identity in D1 is missed by pattern construction rather than
by the ordering of the accept guard. Package discovery, optional pkg-video,
future outputs, missing required outputs, rustc omission and scan-only flow
are covered by the implementation and current fixtures.

Stage scans after both builds and before deleting/copying dist. Cold release
scans the cold checkout before hashing and supplies its actual PWD. Release
preflight retains redistribution first and scan-only separately. Generated
release adapters are updated. Catalogue probes and counts are additive, and
lint-policy wording changes do not change its refusal set. Author wasm, panic,
guards, actual accept/mutation/restore and final gate logs were read and
retained by hash in author-log-identities.json. The panic log preserves its
required source suffix, line and column. These remain author build/runtime
evidence, not new reviewer builds.

## Own commands and limitations

All review scripts/results are under
`/private/tmp/S48-F281-independent-evidence`.

| Own operation | Actual result |
|---|---|
| Scanner/shell targeted permanent classes | exit 0, 13 tests |
| Complete release_wasm scratch suite | exit 0, 14 tests |
| New scanner and two shell catalogue probes | exit 0, 3 named refusal probes, 2 healthy controls |
| controls.py, isolated literal/alias/normalized-input fixtures | exit 0, observations above reproduced |
| publish-alias-control.py, actual scratch stage/main accept paths | exit 0, unexpected accepts captured |
| artifact-audit.py, frozen artifact/source/history checks | exit 0 |

Exact test commands were
`PYTHONDONTWRITEBYTECODE=1 python3 scripts/tests/test_pin_and_size_check.py WasmPaths WasmRemapShell`
and the corresponding `python3 scripts/tests/test_release_wasm.py` in the worker.
The probe command used repeated --only for pins.wasm-home-path,
runner.wasm-rustflags-precedence and runner.wasm-encoded-flags-precedence.
No new security suite, external probe, CSP check or browser operation occurred.
Scratch release tests use their existing inert build tools and isolated git
fixtures, not actual builds or commits in the author repository.

An initial accept fixture patched PKG but not wasm_bytes' definition-bound
default, so it measured the current real render while writing only the copied
budget. That setup is retained separately. The corrected fixture binds size
measurement to the same scratch package and produces the 111-byte result
reported above. No author budget was written in either attempt.

No compiler/cargo/wasm build, GPU, browser, timing, GLM, nested agent, commit,
push or canonical edit was performed. Pure tests, metadata derivation and
artifact-byte reads are not a new wasm execution. The two findings were not
repaired by the reviewer.

F-241's actual video build arm and release-artifact proof remain explicitly
pending cross-consumer integration. Its foreign code was not copied or
reviewed here. F-202's decode workflow and F-277's additive registration remain
separate integration obligations. Root retains full-story readiness, completion
LLD/records and final verification ownership. Any landing source that moves
artifacts requires its own identity/measurement under the approved stale-record
rule. The current clean artifact observation does not waive the two defects.
