# F-270 marker catalogue review pass 1

Date: 2026-11-15. Reviewer: independent Codex worker
`/root/review_f241_identity`. Measurement author: GLM. Root Codex coordinated
the measurement and authored the earlier three-column groundwork.

Disposition: changes required. **2 defects, 0 smells, 0 nitpicks.** This is a
review of scratch measurement evidence, not a product implementation rejection
or whole-story acceptance. Product repairs approved in decoder checkpoint
pass 4 remain unchanged.

## Pinned scope

Product worker: `/private/tmp/ocelli-s48-f270`, frozen staged tree
`a9787d5411018fd15e029174aa01444bd9d3be71`, base `bcb40b67`.
Measurement: `/private/tmp/S48-F270-marker-only-final`.
Author execution log: `/private/tmp/S48-glm-F270-marker-only.log`.

Reviewed measurement SHA-256 identities:

| File | SHA-256 |
|---|---|
| README.md | `3fa9971d64623734cf37a76942db81823f79af4a05ad551980e0e52e803f1674` |
| summary.json | `75d4bfdde347860fe94b5873c1386aecd8f894693f1257a67aac74cd1040ee52` |
| catalogue.py | `3343ebc9bce2685d48c86d44b910c5a6ed3fac51cfdacf2fed5b202e86edda44` |
| adapter_probe.rs | `800d7b003a66b2f60e1064992056a7c578ba8fbc1c0f1ab139443c510a2ed251` |
| make_copies.py | `561b1cb6ffd0692b5d48f40b10b9d466e0666d5773faa82842a71ce484527294` |
| deploy_adapter_probe.py | `6bfe5867de40c64f1703a3e8caa5a139615f72cf5da65613ad2ca0e6b1f021a0` |

The reviewer read the complete current consumer, catalogue and construction
scripts, toggle proofs, copied-source differences, manifests, current records
and relevant author log history. The reviewer authored the prior 42-case
three-column measurement used for nine pristine pins. This review independently
checks GLM's catalogue and its use of those pins, rather than independently
approving the reviewer's earlier measurement.

## D1: 596 truncations bypass the public decoder

`adapter_probe.rs:54` through line 61 return a normal `REFUSED` result when
COD or its fields are absent. This occurs before `FrameDesc` construction,
the sentinel allocation at line 90 and the public decoder call at line 91.
The driver accepts those harness refusals as codec refusals. Consequently the
README's claim that all 11,036 physical truncations exercise the adapter,
preserve its caller buffer and refuse through structural packet-length checks
is unsupported.

Exactly 596 truncation lengths take these early branches: lengths 0 through
58 for each of nine monochrome fixtures, and 0 through 64 for the
three-component sc16 fixture. The remaining 10,440 lengths reach the actual
adapter. The empty-input representative visibly prints `REFUSED no COD marker
in the codestream` from the harness. No decoder or sentinel assertion occurs
for that observation.

Carry the complete audited descriptor, including photometric interpretation,
from the pristine fixture or an explicit argument. Invoke the actual public
decoder and sentinel check for every truncated byte string, including empty
input. Keep harness setup failures separate from decoder outcomes and rerun
this truncation population. The XOR population is not invalidated by this
header-dependent branch because those mutations retain the audited header.

As a diagnostic, an isolated explicit-photometric caller against the actual
frozen product decoded empty input through the public boundary and returned
`REFUSED InvalidCodestream`, with the sentinel assertion satisfied, exit 0.
That one observation confirms the bypass can be avoided. It does not replace
the missing full-population calls or establish the refusal cause of every
truncation.

## D2: README population reconciliation is factually wrong

README lines 131 through 137 say the six-legal 6,251 XOR and 2,671 marker
population cannot be a fixture subset. It is exactly this subset:

`ct16_n4_r30`, `ct12_n4_r30`, `ct12_n1_r8`, `m16_n2_r8`,
`m8_n1_r8`, `ct16c32_n4_full`.

Exclude sc16 and the three rate-truncated reproducers. Those three contribute
534 XOR positions and 499 marker cases. The latter happens to equal the
marker count of m16_n2_r8, which the README incorrectly subtracts instead.
The current six-fixture results are:

| Population | XOR | Marker refused | OFF decodes | Changed | Identical | OFF still refuses |
|---|---:|---:|---:|---:|---:|---:|
| Six fixtures | 6251 | 2671 | 2669 | 2667 | 2 | 2 |
| All ten | 9706 | 4857 | 4855 | 4841 | 14 | 2 |

For the six fixtures, OpenJPEG decodes 6,239 cases, with 6,225 changed and
14 identical to its own pristine output. These current counts must stay
separate from historical claims of 2,669 pixel-changing cases. They establish
2,669 OFF successes, of which 2 are identical. Preserve earlier records as
prior evidence without forcing current pixel classifications to match them.

README line 63 also says four pristine fixtures refuse, then names three.
There are exactly three, the listed reproducers. The full parent accepts.
Correct the numerical prose and the copied reconciliation in the worker
progress record. The README's current per-fixture numeric table itself matches
all current JSON records.

## Verified bounded evidence

Both ritk copies match the final product except the same two intended
instrumentation files. MQ arithmetic and fill behavior remain unchanged.
The base counter and saturating increment are restored identically. EBCOT
emits the same trace in both copies, then conditionally applies the original
marker refusal. The two copies differ only in the one boolean constant.
All manifest hashes match current files. Both copied Ocelli source trees match
the product exactly. Production tolerances, fixture bytes and pin records
remain unchanged.

The consumer uses the actual public `Jpeg2000Decoder::general()` with a full
`FrameDesc`, the adapter's actual output and the pinned sha2 crate. Successful
output has no custom rounding or clamp. sc16 is correctly three-component,
signed 16-bit. The OpenJPEG reader handles 8-bit samples and signed 12/16-bit
containers, and interleaves all three colour planes. Nine fixture inputs and
both pristine output pins match the final three-column records. The tenth
parent hash is
`bf5decfd34efbff5a1485a3f21f59ddc67d1602d1c12c7db9bab868f0069ee8b`.
It remains explicitly outside the 42-case matrix.

Independent record recomputation checked every XOR position, seed-270 mask,
classification, per-fixture aggregate and truncation length. All 9,706 XOR
and 11,036 physical truncation records are enumerated correctly. All-ten
OpenJPEG counts reproduce: 9,679 decodes, 9,650 changed and 29 identical
against its own pristine output. There are 27 nonzero OpenJPEG exits. No
observed timeout or successful-with-warning case is hidden by these totals.
A successful decode or a changed digest is not a correctness assertion.

The two OFF refusals are parent positions 695/mask 14 and 1830/mask 33.
Fresh public-adapter replays reproduce both. Both variants have earlier marker
traces, so the trace alone cannot establish that disabling the heuristic
permits a decode. A separate vendored diagnostic attributes the later OFF
refusals to the retained structural 3P-2 check: 47 and 104 coding passes for
16 bit planes, maximum 46, in code blocks 6 and 8 respectively. This diagnostic
explains masking. The primary outcomes are still the actual public-adapter
refusals.

## Own commands and evidence bounds

Own scratch evidence is in `/private/tmp/S48-F270-marker-review`.

| Own operation | Actual exit or result |
|---|---|
| Offline locked release cargo build of each current clone, fresh separate `check-on-target` and `check-off-target` | 0 each |
| `python3 /private/tmp/S48-F270-marker-review/replay.py` | 0, 263 recorded observations |
| Independent complete record and mask recomputation | 0, `recomputed.json` |
| Driver stdout, exit, descriptor and pin failure controls | 0, `parser-controls.json` |
| Isolated vendored cause-attribution build and execution | 0, `masked-refusal-attribution.log` |
| Isolated actual-product explicit-descriptor caller build and empty-input execution | 0 each, `true-caller-empty.json` |
| `python3 /private/tmp/S48-F270-marker-review/final-pin-audit.py` | 0 |
| Read-only cached diff against frozen tree and unstaged diff | 0 each |

The fresh build command for each variant was `cargo build --offline --locked
--release --manifest-path <measurement>/check-<variant>/ws/probe/Cargo.toml`,
with `CARGO_TARGET_DIR` set to its separate review target. `build-proof.json`
records actual command arguments, exits and new binary hashes. Author binary
hashes match the author's digest records. Fresh executable hashes differ, but
Mach-O section comparison finds identical executable code, constants and data.
Only the C-string section differs, by four standard-library source paths using
the stable versus versioned toolchain alias. This is not evidence of stale
compiled decoder code. `binary-section-proof.json` preserves the comparison.

The representative replay includes all ten pristine cases, all 60 wrong
component/signedness/precision refusals, 41 selected XOR cases through both
fresh adapters and OpenJPEG, and 60 truncation observations. It checks hashes,
trace flags and status against the records. It is not a fresh complete
9,706-case decoder rerun. Complete recomputation means arithmetic and
population verification over the author's per-case records.

The driver controls reject empty or extra stdout, malformed hashes, unknown
status, a panic printed with exit 0, and a valid-looking digest with exit 7.
A wrong SIZ component count and deliberately wrong pristine digest stop the
catalogue. A well-formed hash string alone passes syntax, as expected, and
pristine pin comparison supplies the semantic control.

Earlier vendored-only conversion, handwritten SHA, reversed photometric,
8-bit PGX, presumed OpenJPEG equality and wrong descriptor attempts are
rejected setup history. Their failures are not final catalogue results.
No source or index edit, GPU/browser operation or timing run was performed.
A `git write-tree` attempt exited 128 because this worker cannot create the
worktree index lock. The subsequent read-only cached diff proves equality to
the supplied frozen tree without changing the index.

Repair D1 and D2 before publishing the complete measurement. This report does
not change decoder checkpoint pass 4, establish malformed-stream safety or
close F-270. Quiet AC12 timing, final LLD publication, profile and integration
remain open. The provisional root LLD draft was not published.
