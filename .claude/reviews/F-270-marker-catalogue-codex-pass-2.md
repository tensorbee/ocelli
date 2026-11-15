# F-270 marker catalogue review pass 2

Date: 2026-11-15. Reviewer: independent Codex worker
`/root/review_f241_identity`. Measurement and repairs: GLM. Coordinator:
root Codex. **2 defects, 0 smells, 0 nitpicks. Changes required to the
measurement publication.** The actual public-caller repair passes this review.
No product implementation defect or whole-story completion is asserted.

## Exact reviewed material

Product worker `/private/tmp/ocelli-s48-f270` remains equal to frozen tree
`a9787d5411018fd15e029174aa01444bd9d3be71`, base `bcb40b67`.
Deliverable `/private/tmp/S48-F270-marker-only-final`, author log
`/private/tmp/S48-glm-F270-marker-review1-repairs.log`.

| Current file | SHA-256 |
|---|---|
| README.md | `2167496b53338914d48ded65627d979789606c5c4549fe063d42b1230bd6cf92` |
| summary.json | `90535ee7071bf36d35fa65c8848340db19550587d89f2f1e1d2f506f1e7c5655` |
| catalogue.py | `e954c3a9a7c4c74b4277d763015a6869a67ca4b3c970ca05dc65dc1eb24b4148` |
| adapter_probe.rs | `64cbf6fdf5c4a765f56937f207c90dda895dbe3770e6df1f432b3b635650ec29` |
| reconcile.py | `c7b567740df2d0045106b645df313158d6d260eb74786c7d5c2e82f5d7e57de3` |
| reconciliation.json | `f324ad749705b72d1fd0295c49037eba69a44b12539ae04ad9d4dbbe844165f8` |

`make_copies.py` remains `561b1cb6ffd0692b5d48f40b10b9d466e0666d5773faa82842a71ce484527294`.
`deploy_adapter_probe.py` remains
`6bfe5867de40c64f1703a3e8caa5a139615f72cf5da65613ad2ca0e6b1f021a0`.
All six archived pass-1 source/summary identities match the prior report.
All ten current XOR files are byte-identical to their archived versions.

The reviewer read the complete repaired caller, driver and reconciliation
script, current README/progress and relevant author handback, and compared
source closure against the frozen product. The reviewer authored the earlier
42-case measurement supplying nine pristine pins. This review independently
checks GLM's use of those pins and its catalogue, rather than independently
approving that earlier measurement.

## Closed caller defect and verified results

Pass-1 D1 is closed. The driver derives photometric interpretation once from
the pristine fixture and passes it with the complete descriptor to every
call. The probe does not parse damaged COD or take an input-dependent shortcut.
For each valid descriptor it constructs the actual FrameDesc, allocates the
0xA5 sentinel and calls the actual public decoder, including at length zero.
Decoder refusal checks every output byte before printing REFUSED.

Constructor refusal is honestly separate in the probe and driver. All ten
valid fixture descriptors construct successfully. Wrong component count,
signedness and precision refuse through the decoder. Zero components refuse
in the constructor. Harness, panic and contract outcomes cause driver failure.
The parser still distinguishes a syntactically valid digest from its semantic
pristine pin check.

Fresh own probes exercised every one of the 596 formerly bypassed truncation
lengths through both variants: **1,192 actual decoder calls**, all
`REFUSED InvalidCodestream`, with the real sentinel assertion executed.
Twenty additional constructor controls produce CONSTRUCTOR-REFUSED. This is
direct dynamic evidence, not inference from summary status labels.

Complete independent recomputation verifies all 9,706 XOR positions and
seed-270 masks, output classifications, aggregates, and all 11,036 physical
truncation lengths. Current counts reproduce:

| Population | XOR | Marker | ON refused | OFF marker decodes | Changed | Identical | OFF structural |
|---|---:|---:|---:|---:|---:|---:|---:|
| All ten | 9706 | 4857 | 4897 | 4855 | 4841 | 14 | 2 |
| Six legal | 6251 | 2671 | 2695 | 2669 | 2667 | 2 | 2 |

The six fixtures are ct16_n4_r30, ct12_n4_r30, ct12_n1_r8, m16_n2_r8,
m8_n1_r8 and ct16c32_n4_full. Exactly three pristine fixtures refuse under
the restored check, the three rate-truncated reproducers. The parent accepts.
OpenJPEG current all-ten counts are 9,679 decoded, 9,650 changed and 29
identical. Six-fixture counts are 6,239 decoded, 6,225 changed and 14 identical.
These compare each decoder with its own pristine output, not correctness.

The two OFF structural refusals and their earlier marker traces reproduce
at parent position/mask 695/14 and 1830/33. Pass-1 diagnostic attribution to
the retained 3P-2 guard remains prior evidence on unchanged instrumented vendor
source. Trace presence alone does not mean OFF succeeds.

## D1: current pixel split is mislabeled as historical evidence

The subset arithmetic and three-versus-four error are repaired, but pass-1
D2 is not fully closed. README reconciliation says the current records
reproduce the historical operator basis "in full". `reconcile.py` goes
further: its docstring calls 2,667 changed plus 2 identical the recorded
round-6 ruling, and `HISTORICAL_SIX` hard-codes that current split.
`reconciliation.json` then publishes it as `historical_operator_basis_six`.
The appended progress repeats this claim.

The frozen approved plan actually records **2,669 changed among 2,671 marker
cases**, including at lines 141, 566 and 570. The current reconstruction
instead establishes 2,669 successful decodes, split into **2,667 changed and
2 identical**, plus 2 structural refusals. Relabeling the current constants
as historical and asserting equality does not reconcile that difference.
The generic sentence that history is retained separately does not correct the
explicit contradictory attribution.

Preserve the historical recorded claim without changing its archived record.
Name the current expected aggregates as current reconstruction controls.
Explicitly distinguish the historical 2,669-changed decision basis from the
new 2,667-changed plus 2-identical result. Update README, script/JSON labels
and current progress consistently. No change to product policy, tolerance or
current classification is requested.

## D2: README claims per-truncation evidence that is not retained

README says each truncation's actual error, sentinel state and trace are
recorded per case. In `catalogue.py`, `trunc()` discards both probe result
objects. Each persisted record contains only `length`, aggregate `class`,
`on` and `off`, with null hashes on refusal. It stores neither the decoder
versus constructor class, reason nor trace. The current summary therefore
does not contain the claimed per-case details.

The actual call and sentinel check work, as independently demonstrated above.
This is an evidence-description defect. Either accurately describe the retained
fields and the sentinel guarantee supplied by the executed probe, or retain
those detailed fields and rerun the changed measurement. Do not describe a
sentinel assertion executed in code as a separately recorded per-case field.
Also correct the all-ten prose that places the two caught refusals "among the
check-off decodes". They are the other two marker cases, outside the 4,855
OFF decodes.

## Own reproducible checks and bounds

Evidence and scripts: `/private/tmp/S48-F270-marker-review-pass2`.

| Own command or check | Actual result |
|---|---|
| Separate fresh-target `cargo build --offline --locked --release --manifest-path <current>/check-on/ws/probe/Cargo.toml`, and corresponding check-off build | exit 0 each |
| `python3 .../recompute.py` | exit 0, all records/masks/counts, source closure and frozen-tree equality |
| `python3 .../replay.py` | exit 0, 263 observations including 41 XOR cases through both fresh adapters and OpenJPEG |
| `python3 .../old-shortcuts.py` | exit 0, all 596 old shortcut lengths on both variants plus 20 constructor controls |
| `python3 .../controls.py` | exit 0, 13 parser controls, 4 actual setup controls, 2 read-only reconciliation aggregates |
| `python3 .../binary-proof.py` | exit 0, executable code/constants/data match author binaries |

The representative replay includes all ten pristine cases, all 60 wrong
component/signedness/precision cases and 60 truncation observations. The first
own replay attempt exited 1 because it unnecessarily expected the old exact
FrameMismatch reason for wrong components. With the correct explicit pristine
photometric, that case returns the actual decoder's UnsupportedPixelFormat.
The corrected review assertion accepts decoder refusal and preserves the
layer distinction. This was review setup, not a codec failure.

Both manifests match all copied files. Ocelli source trees match the product
exactly. Vendor differences against product remain exactly the two previously
reviewed shared counter/trace files, with unchanged exact diffs. ON and OFF
still differ only in the marker boolean. No stale-source difference was found.
Author binary SHA-256 values are
`6c5618fb965c20f2ca37658e41aabe43bbdbd10bf28270a3e93a20724fdebf02` and
`9fdc86a28754a2362fb68255d5327a54fb99635fb856dd4cb1ef6fc975443747`.
Own fresh hashes are recorded in `binary-proof.json`. Their only differing
Mach-O section is C strings, exactly four standard-library source paths using
stable versus versioned toolchain aliases. Executable code, constants and data
are byte-identical.

The complete 11,036-case decoder rerun is GLM's new execution evidence. Own
complete recomputation covers its records, while own dynamic truncation replay
covers all 596 repaired shortcut lengths and additional representatives. It is
not a new full-catalogue execution. Own 41-case XOR replay also does not become
a fresh 9,706-case execution. Earlier rejected setups remain rejected setup.

No product, fixture, tolerance, pin or index edit was made. Read-only cached
diff against a978 and unstaged diff both exit 0. This report is unstaged.
Quiet AC12, final LLD publication, profile and integration remain open.
