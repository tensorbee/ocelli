# F-280 design review, Codex pass 1

**Reviewed**: the coordinator's inline round 4 revision in
`/private/tmp/ocelli-s48-design/.claude/plans/F-280-design.md`, SHA-256
`98ebf94229fffa7b3eca4170068df670f39ebb051756cac5c3d7a6f061c92d17`.
Product source HEAD is `0f6e455843abd6e35ed82b0da1fd1242adba009a`.
**Author / reviewer**: GLM authored round 3, the parent Codex coordinator
applied round 4 repairs, and a separate Codex review agent authored this
review. The reviewer authored none of the plan changes.
**Result**: 3 defects, 0 smells, 3 nitpicks. Keep draft pending repair.

## Acceptance challenged

S1 was challenged through a composition absent from the current rows: a
colour viewport's chosen window, an undrawable image, then a colour image
again. F-279 already specifies a suitable synthetic undrawable fixture,
RGB with Samples per Pixel 1, whose scan flags are both false. The earlier
colour-kind reset executes before the newly amended undrawable branch and
clears the choice anyway. Testing only monochrome to undrawable to
monochrome would miss the defect.

Every item in the original round 4 brief was matched against the revised
plan. Source inspection checked the reset census, F-205 propagation pin,
series-window abort path, forward-only tile selection, per-frame inspect
trigger, prefetch ordering, and entry-point epoch and copy behavior. This
is a design review, not a claim that browser controls have been run.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `shasum -a 256` before and after review | Plan identity above | Executed now | 0, unchanged hash |
| `sed` over page.html showIndex, resetViewports, chooseWindow, refreshFrameWindows, copyWindow, tileImages and askSeriesWindow | Product HEAD above | Executed now | 0, control flow and pin locations read |
| `sed` over auto.mjs 494 onward | Existing failure control | Executed now | 0, fail arm calls route.abort, not a fulfilled 400 |
| `sed` over preview.rs 1090 to 1105 | Existing F-205 source pin | Executed now | 0, requires `if (propagate) copyWindow(vp);` |
| `sed` over window.mjs enhanced writer and auto.mjs slice writer | Synthetic fixture constructors only | Executed now | 0, enhanced has instance number 1 by default, plain writer accepts a supplied instance number |
| `rg` over F-202's named plan, F-274's named plan and F-279's AC8 | Sibling design contracts | Executed now | 0, no remote per-command receipt, distinct Reset control shapes and undrawable scan flags confirmed |
| Python checks of literal plan claims and colour flag transition | Synthetic boolean state, no image data | Executed now | 0, stale request-count and AC7 RED text remain, both colour-kind transitions execute the reset |

No browser, GPU, corpus or product mutation was executed. Prior review
counts were read as historical evidence, not relabelled as this pass's work.

## Round 4 brief audit

| Item | Disposition on reviewed revision |
|------|----------------------------------|
| D1, dispatch commit and stale batch flush | Landed in round 2 D1 replacement, Scope 7, consumer map, Ownership, Approach 11 and AC19. No acknowledgement added. Remote invert remains independent |
| D2, abort / 400 / 500 arms | Landed in AC9, exact counts 2 / 1 / 2 and old-source disposition 1 / 1 / 1. Reproducer describes a failed request without incorrectly calling it a 400. Naming abort there would make it more explicit |
| D3, resetViewports census | Landed in D9 and AC18, Object.assign beside loadToken bump. Source confirms both |
| D4, F-205 propagation pin | Landed in AC18, but omitted from the original D4 pin list and Scope 9. N2 below |
| D5, file plus frame hold matching | Landed in the shared paragraph after the inventory for AC4, AC5, AC12, AC16 and AC20, counting all matches. AC5 now names the swallowed neighbour-prefetch error as invalid RED evidence |
| D6, replacement cache drop and distinct slices | Cache drop and distinct pair/function requirements landed in D9 and Verification. The exact fixture is not named. N3 below |
| S1, preserve window through undrawable scroll | Later undrawable branch and Reset clear are corrected, but the earlier colour-kind reset still violates this for colour. D1 below |
| S3, inverted Reset extra preview | Compatibility and Performance acknowledge it, but HLD 26 paragraph retains the opposite claim. D2 below |
| S4, forward-only tiles | Instance ordering and held route sequence landed in D7 and AC11. Implementation must navigate to multiframe frame 1, not merely its frame 0, because refreshFrameWindows returns for frame 0 |
| S5, GREEN on both sources | AC4 and AC3 colour are covered by the shared paragraph. AC7's own row still contradicts it. D3 below |
| S6, region guard retains image identity | Landed as first paragraph under What the specification does not cover |
| N1, double-backtick spans | Partially repaired, malformed spans remain in round 2 D1. N1 below |
| N2, newer choice on same viewport | Landed in AC19 |
| N3, round 2 finding counts | Reconciled to 10 defects, 9 smells and 7 nitpicks in both amendment and Open questions |
| Requested round 3 amendment heading | Missing. N1 below |

## Defects

### D1, colour-kind reset clears the window before the undrawable guard

**Where**: plan D1/D9, Approach 10 and State transitions. Product source
`examples/folder-viewer/src/page.html:3059` to 3066, before the undrawable
branch at 3092.

**Trigger**: choose a numeric colour window, scroll to F-279 AC8's synthetic
RGB/Spp1 undrawable image, then scroll to a drawable colour image.

**Expected**: S1's explicit lead ruling says an undrawable scroll preserves
the viewport's chosen window. Reset alone clears it on that frame.

**Actual prescribed behavior**: the existing Boolean colour-kind comparison
sees true to false before the undrawable check. It directly clears override,
draft, preset and index and resets invert. The round 4 plan retains that
block and adds an epoch bump. Returning to a colour image executes it again
on false to true. Changing only the later branch cannot preserve the window.

**Scope and regression**: distinguish a genuine drawable kind transition
from an undrawable intermediate image, including the retained drawable kind
needed on recovery. Add colour to undrawable to colour and monochrome to
undrawable to monochrome controls, plus an undrawable Reset control. Preserve
the intended clear when the eventual drawable kind actually changes. The
census must declare any state needed for that distinction. This is a
source-traced design defect, not an executed browser failure.

### D2, request-count claim still contradicts the Reset compatibility rule

**Where**: HLD section 26 discussion, plan line 185.

The paragraph still says the entry point changes no request count on the
happy path. Compatibility and Performance correctly say inverted Reset adds
one preview on a miss, showing the old window uninverted before the reset
window commits. S3 explicitly required correcting the old claim. Delete or
narrow it to the actual unchanged path. This is a false prose claim and
therefore a defect under microscope severity rules.

### D3, AC7 retains a false old-source RED claim

**Where**: AC7, plan line 337, versus the shared disposition after AC20.

AC7's rejection column still says RED on the old source if the stored default
is applied after the reader choice. The round 4 ruling explicitly classifies
this control GREEN on both sources, which the shared paragraph now says.
Today's entry-point choice counter already rejects the older default trial
after the reader's key. The implementation needs one consistent disposition.
Replace the row's old-source RED claim with its regression-pin status.

## Smells

None.

## Nitpicks

N1, Markdown and amendment identification remain incomplete. Round 2 D1
opens a double-backtick span around the first F-202 grep but closes it with
one backtick. Its worker registration grep later has the reverse mismatch.
The requested `Lead amendment after design round 3` section is absent, so the
round 4 changes have no concise identity in the plan. Repair the spans and
add a short amendment record without duplicating the design.

N2, AC18 correctly includes the F-205 pin at preview.rs 1097, but the earlier
D4 pin list and Scope item 9 do not. Align these inventories or have the
shorter lists point to AC18, so the implementer has one complete list.

N3, D6 says the replacement uses two slices with distinct pairs/functions but
never names the fixture or its two concrete records. The brief requested a
named fixture. Select the existing F-274 fixture or name a new one and state
its two pairs/functions, so the mutation's discriminating observation can be
recomputed without an implementer's unstated fixture choice.

## Verified clean

The remote receipt assumption is removed throughout the substantive design.
AC19 now holds a batch across a newer choice on the same viewport. Invert
is separate on that route. AC9 distinguishes actual transport abort from
fulfilled HTTP refusals and has correct counts. The two resets newly named
by the brief are present in the census. File and frame matching and the
current-frame refusal explanation correct the prefetch confusion. The
mixed-tile control now orders plain images before the multiframe and holds
the series route before page load. The region extent retains image identity
and index checks. The plan's captured-active-cell copy pin is explicit.

## Limitations and handoff

No implementation is approved by this review. No browser controls, full
Cornerstone viewport or remote worker lifecycle were executed. F-202's
concrete future flush instrumentation remains to be read on its landing base.
No patient data or F-273 plan was opened or searched. The reviewer changed
only this canonical review file and performed no staging or commits.

The coordinator can repair the three defects and nitpicks inline, then assign
an independent pass over that repair. D1 needs a concrete recovery rule and
acceptance controls before approval, not just a prose exception in the later
undrawable branch.
