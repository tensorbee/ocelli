# F-263 design review, pass 1

**Reviewed**: reduced phase 1 draft in `/private/tmp/ocelli-s48-design`,
plan SHA-256 `09f5b99e2a54106a67ce4a8e122ee063a976f0bd372ad22f7ea575ce1af33675`.
**Author / reviewer**: GLM drafted the plan, the Codex coordinator applied
the recovered round 4 rulings and operator split, and a separate Codex agent
reviewed the resulting material independently.
**Result**: 1 defect, 1 smell, 0 nitpicks. Keep draft pending repair.

## Acceptance challenged

Reviewed the phase 1 livewire normalization and search policy, the recovered
round 4 brief, changed cap arithmetic and the split's scope boundary.
Challenged P1-AC15 at the valid LINEAR width-one boundary and followed the
phase 1 mark's commit owner into the unchanged page rather than treating
phase 3's future store as already integrated.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| Read phase 1 scope, ownership, acceptance, approach and write sets, plus operator decision and recovered round 4 brief | Plan hash above, actual repository contracts | Now | Read. Split and the corrected livewire policies are represented |
| Node import of installed `toLowHighRange` and evaluation of proposed normalization | cornerstone3D 5.8.2, LINEAR centre 40, width 1, value 39.5 | Now | 0. Bounds both 39.5 and proposed division gives NaN |
| Python cap calculation | Literal 1470 and 1471 squares | Now | 0. Reservations 134070008 and 134252414 bytes respectively |
| Read `measure.rs`, current page/store ownership and pinned LivewireScissors | Existing provider and consuming contracts | Now | Read. The future undo store is distinct from phase 1's existing notes commit path |

No product test, browser observation, mutation or verification profile ran.

## Defects

### D1, valid LINEAR width one creates NaN in the livewire grey input

**Where**: Approach phase 1 item 1, normalization expression
`clamp((v - lower) / (upper - lower), 0, 1)`, and P1-AC15.

**Trigger**: LINEAR centre 40 and width 1, modality sample 39.5, which can
come from a fractional rescale. The installed `toLowHighRange(1,40)` gives
lower and upper both 39.5. The proposed formula divides zero by zero and
produces NaN, poisoning the cost input instead of producing the threshold
value. HLD 18.2's LINEAR rule permits width one and maps this lower boundary
to zero.

**Repair**: state the width-one threshold branch before division, with the
specified lower-bound comparison. Add values below, at and above 39.5 to a
fixture and a successful livewire request at width one. Keep the named
SIGMOID refusal and subsequent valid retry separate. The fixture should
reject substituting LINEAR_EXACT or permitting a NaN grey.

## Smells

### S1, historical union sections still assign phase 3 ownership to phase 1

The operator decision and numbered-inventory preamble correctly restrict
F-263 to phase 1 and applicable shared rows. However, Ownership still says
every mark commits through `putAnnotation`, and the section named "The
exact write set" still assigns all three phases' page changes, multi-source
link work and annotation-state migration to one union. Phase 1's own file
list and the later standalone-write-set paragraph differ from that union.
An implementer following the purported exact list can start future F-283 or
F-284 work during the reduced story, or make the notes commit depend on an
undo migration explicitly deferred to F-284.

**Repair**: mark the union and future ownership rows as historical planning
for the named future stories, and give F-263 one authoritative phase 1 write
set and current notes/revision commit owner. Include `crates/ocelli-geom/src/lib.rs`
and the core marks tests consistently. Do not require phase 2 or 3 acceptance
or store implementation to complete F-263. Reconcile the old Open questions
with their recorded decisions so the earlier recommendation to supply a
plain-angle code cannot supersede the selected named refusal.

## Nitpicks

None recorded.

## Verified clean

The operator split is explicit: F-263 is six weeks in S48, F-283 five weeks
and F-284 three weeks in S49, and F-264 waits on F-284. The new phase 1
policy distinguishes whole-window f64 snapping from the reference's lazy
Float32 search, keeps move preview unsnapped, closes with a straight chord
and names SIGMOID refusal. The 1470-square reservation fits 128 MiB and the
next square exceeds it. The chosen 1474-side source covers the apron.
The exact-search/reference point-set comparison is required as a measured
divergence. No fixed undo-memory claim is imported into reduced F-263.

## Limitations and handoff

This pass covers the reduced phase 1 and the coordinator's recovered
repairs. It does not approve future phase 2 or 3 arithmetic or certify every
historical dcmjs citation. Their full plans and independent reviews remain
future-story work. Performance and actual browser acceptance remain
implementation evidence, not results established by this draft.

No material operator decision is requested by these findings. Repair D1 and
the scope ambiguity, then review the changed material independently. No
patient data or F-273 plan was opened. No plan/product edits, staging or
commits were performed by this reviewer.
