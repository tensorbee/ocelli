# F-202 private implementation-base composition review

Verdict: 0 defects, 0 smells, 0 nitpicks in the reviewed composition. The frozen tree is suitable as the private technical base for the separately authorized F-202 implementation exception. This does not integrate the tree into canonical, accept F-241 or F-202, certify a release artifact, or remove any external acceptance blocker.

## Exact scope and independence

Reviewed immutable Git tree `e07b664052e5fb960880b30bb2861d7b34d966ed`, composed over common base `bcb40b67de72f7682c7499105e0a81e369389726` from canonical tree `0e0a5c6905a1b0acd037427f6461fd7e8f34900e` and independently reviewed F-241 provider `56769be3d05edf96d15ead9413985869153b1275`. All reads used Git objects, including after the GLM implementation writer began. The mutable implementation worktree is not the review subject.

This review independently recomputed entire-tree accounting, inspected all 12 two-sided text merges and their surrounding contracts, and inspected source interoperability introduced by canonical F-271 and F-282 material relative to the F-241 provider. Prior F-241 source closure is reused only where exact bytes are unchanged. Existing canonical feature reviews remain the provenance for unchanged canonical feature material. This review is not a new independent approval of every historical parent test or instrument.

The reviewer authored no composition or production change. Earlier reviewer-authored F-241 regression tests retain their separate peer reviews and are not self-approved here.

## Entire-tree accounting

Compared mode, object type and blob identity for every path in the union of all four trees. There are 2,947 union paths:

| Category | Paths | Result requirement |
|---|---:|---|
| Parents identical | 2,492 | Exact identical-parent entry |
| Canonical-only change | 267 | Exact canonical entry |
| Provider-only change | 176 | Exact provider entry |
| Both parents changed | 12 | Reviewed below |

There are zero unexpected entries among the first three categories, including absence and mode changes. No canonical-only or provider-only production path was lost. No unrelated entry appeared. Receipt: `/private/tmp/F202-independent-tree-accounting.json`.

## The 12 merged paths

| Path | Independent result |
|---|---|
| `.claude/plans/F-241-design.md` | Both parents' independent appended blocks retained. Relative to provider, the sole removed line is the obsolete verification claim that the oracle browser has no H.264 decoder. The replacement distinguishes the pinned stack image loader from actual media capability. Relative to canonical, five replaced original lines align the bridge, AC26 and boundary summaries with the retained provider lifetime amendment. The canonical foundation/source/library/DICOMweb amendments remain. |
| `.github/workflows/ci.yml` | Canonical F-271 workspace test gate retained alongside the provider's separate video-browser job. No replacement with an unqualified workspace Cargo invocation. |
| `bin/ocelli.sh` | Exact provider. Shared F-281 remap construction remains on render, decode, panic and video build arms. The video arm keeps its own feature, output directory and scoped WebCodecs cfg. |
| `ci/guard-probe-budget.json` | Existing provider pins count96 retained, not a new re-record. Canonical release-wasm17 retained. Other one-sided values preserved by composition. No gate executed or baseline recorded here. |
| `crates/ocelli-pixel/tests/icc.rs` | Canonical six committed ICC fixture identity test retained together with the provider video profile-omission test. The tests exercise distinct paths without duplicate naming or replacing ordinary stored-colour expectations. |
| `docs/hld/DEVIATIONS.md` | Canonical D32 lifetime policy retained, including settlement/throw cleanup before synchronous linear-memory copy and no wasm view held across await. Only obsolete pending-observation statements are updated to bounded candidate Chrome evidence. Full feature acceptance remains explicitly pending. |
| `docs/lld/build-targets.md` | Canonical material retained with the provider's video-module branch history and its corrected historical size comparison. Historical module figures are not represented as fresh combined-base measurements. |
| `docs/lld/pixel-pipeline.md` | Canonical ICC/window material retained with the provider's bounded candidate AC16 observation. Neutral-chroma fixture limitation, no scored tolerance, no performance claim and remaining Safari/benchmark separation remain explicit. |
| `docs/runbooks/guard-verification.md` | Exact provider. Independently normalized only row ordinals and compared multisets: all690 canonical numbered semantic rows are present in all706 result rows. No canonical semantic row or duplicate multiplicity lost. |
| `scripts/guards/catalogue.py` | Exact provider, including the canonical additions already present in that provider. No catalogue action executed. |
| `scripts/pin_and_size_check.py` | Exact provider. Canonical F-281 discovery, matching, scan-only and pre-write scan contracts retained. A single shared scan precedes both budget-accept paths. Path refusal prevents either relevant acceptance write. Ordinary size checking still reports size alongside path failure. |
| `scripts/tests/test_pin_and_size_check.py` | Exact provider, containing all53 canonical functions and all59 provider functions. Four modified canonical helpers/tests add video records, stubs or the fourth arm while preserving the previous render/decode/panic coverage. No class-qualified function was dropped or duplicated. All remaining canonical functions are AST-identical. |

The approved F-202 plan is byte-identical to the current canonical plan. No conflict marker remains in the12 merged paths. The recorded16 conflict regions across7 files are resolved without a lost parent insertion. Independent merge-contract receipt: `/private/tmp/F202-independent-merge-contract-checks.json`.

## Source interoperability and artifact limits

F-271's `IccProfile::parse` still supplies the same private PCS-to-sRGB matrix to the same parse/refusal arithmetic. Its moved parse body preserves the refusal ordering and fields. The extracted linear-light helper preserves the ordinary transform's channel normalization, matrix operations, clip and encode order. Candidate-matrix injection and public linear inspection are behind the `icc-instrument` feature. Its example remains feature-required and product edges do not enable that feature.

F-241's video path retains its explicit `YbrPartial420` exclusion in `with_icc`, stream-selected matrix/range, caller-owned converted RGB and separate display window. The merged ICC tests preserve both the ordinary stored-image route and the named video omission. No new double-profile or double-conversion route is introduced by this composition.

F-282's graph change is the canonical graph blob. Its encodable-dirt predicate uses the same pass/blend/tier key, Fragment pipeline family and binding readiness as the existing frame selection and surface acquisition. Grouping remains by underlying texture identity and excludes bound surfaces. Marking occurs after an encodable frame is established and before acquisition. Shared grouped targets clear on the first actually encoded pass and load thereafter, while the ungrouped route retains its previous behavior. No source-level conflict with the provider's converted CPU video path was found.

The combined base differs from provider5676 in real production inputs, notably ICC code/manifests and shared-target rendering, plus canonical release/staging path validation. The prior F-241 wasm artifact therefore cannot qualify this combined tree. Fresh artifact checks and relevant runtime checks must bind this exact combined base or a later explicitly reviewed descendant. Root reports separately executed combined-base227 video,26 raster and18 ICC tests in `/private/tmp/F202-base-native-checks-e07b/results.json`. Those runs were not executed by this reviewer and do not substitute for a fresh matched release artifact, GPU shared-target execution, browser qualification, deferred measurements or Safari acceptance.

## Executed verification and exclusions

Own read-only verification completed with exit0: entire-tree accounting, parent-row multiset and AST membership comparisons, parsing3 merged Python files without importing or executing them, budget JSON parse, pixel TOML parse, CI YAML safe parse and `bash -n` over frozen CLI bytes. The pin-test class-qualified name census found zero duplicate names. Syntax receipt: `/private/tmp/F202-independent-syntax-checks.json`.

No Cargo, browser, GPU, security check, gate, guard, probe, fixture encoding, timing or memory acquisition was run. No tracked file, canonical record, index, commit or artifact was changed. No measured feature acceptance or permission to merge follows from this source composition verdict. The user-authorized dependent implementation may proceed while the existing external acceptance and final-review requirements remain in force.
