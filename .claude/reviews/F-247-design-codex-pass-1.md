# F-247 design review, Codex pass 1

**Reviewed**: coordinator's recovered round 3 repair and F-246 pairing,
SHA-256 `7e980b477bd717d85bab382d56372eab2ac366d044c30dd05f22eae9f21eba34`.
Product HEAD is `0f6e455843abd6e35ed82b0da1fd1242adba009a`.
**Author / reviewer**: GLM authored earlier drafts, coordinator repaired them,
this separate Codex agent independently reviewed the repaired contract.
**Result**: 6 defects, 1 smell, 1 nitpick. Keep draft pending repair.

## Acceptance challenged and evidence

The requested-frame probe was compared with overlay.rs's recursive
set_has_overlay_group predicate. The bitmap shutter mutation was followed
through the mask's own shutter-first precedence. Remote cache admission was
followed through commit_cached_frame before the later mask accept.

Read now: the exact recovered brief, plan's raw type/wire/builder/probe,
local and remote routes, AC1/5/6/8/11/14/21/22/23, write sets and source
session.rs commit_cached_frame/cache_committed_frame/show_resident, overlay.rs
set_has_overlay_group, and docs/lld/overlays.md. Python arithmetic recomputed
the maximum wire as 16777260 bytes, P-value scaling and identity edge 191.5.
Commands exited zero. Hash was checked before and after the review.

No product test, browser, build, GPU comparison or acceptance mutation ran.
Prior overlay suite results and standard-fetch claims remain historical.

## Defects

### D1, probe body still triggers on every per-frame sequence

Presence probe around lines 773 to 781 still lists any (5200,9230) sequence
as a positive condition. S1 requires an overlay-group element in the requested
frame item, using the same recursive predicate as set_has_overlay_group.
AC11 has the correct condition, but the proposed provider body does not.
Replace the sequence-presence condition, retain the requested-frame scope,
and name the per-frame recursive-walk cost rather than promising a walk-free
probe on all unmasked enhanced objects.

### D2, builder still quantizes the raw P-value

The builder paragraph around line 752 still scales presentation_value by
decision 3 before storing it and describes colour fallback as replicated
channels. DF1's new MaskDisplay stores PValue(u16) or linear RGB, so its
P-value must remain the raw attribute until the consumer performs display
scaling and quantization. State PValue(raw) in both monochrome and colour
fallback. CIELab remains the linear triple. Remove remaining builder-stage
byte/scale language that conflicts with that API, including the local route's
claim that display_value returns bytes.

### D3, old scalar linear-mask path conflicts with post-colormap Stops

Scope and remote draw-hook paragraphs still place monochrome Linear
substitution inside fill_display followed by normal scalar colormapping.
Under Stops this colors the mask instead of preserving its own grey or
CIELab colour. DF2's correct rule appears in the new amendment and AC22,
but the concrete hook descriptions still prescribe the old path.

Specify the post-colormap RGB provider for monochrome Stops before blending,
and update the actual hook inventory. Reconcile it with F-246's per-corner
sampling that removes active fill_display/fill_rgb_planes use. The second
lander must preserve mask substitution in those active providers. Retain
both Nearest and Linear Stops controls in AC22.

### D4, decode-export allowlist file is both included and excluded

The remote route around line 855 says pin_and_size_check.py is not in this
story's direct write set. The repaired exact write-set addition correctly
includes DECODE_EXPORTS and its test. DF6 requires the actual allowlist
change with the two exports. Delete the old exclusion and name the test
path, keeping the two-source export inventory aligned.

### D5, AC1 still specifies an odd-length OB value

AC1 describes one data byte 0x01. The recovered N2 instruction requires
0x01,0x00 as the actual even-length Overlay Data value. The first byte has
the meaningful bit and the second is the encoded pad. Fix the fixture row,
so the browser input tests drawing rather than malformed value encoding.

### D6, AC5 attributes a pixel failure to a mutation only its count catches

AC5 says leaving the bitmap shutter group in the graphic plane list makes
pixel (1,1) draw overlay255. Shutter-first precedence keeps that pixel0
even when its overlay bit is redundantly set. The discriminating observation
is overlay count2 instead of1. The brief explicitly requested that correction.
State which count assertion kills that mutation and keep a separate wrong
shutter-value mutation for the pixel assertion.

## Smells

### S1, accepted mask has no concrete transition into the already cached frame

commit_cached_frame currently commits samples and immediately inserts a
CommittedFrame before the proposed accept_presentation_mask call. Storing
a mask only on current session/raster state cannot make the existing cache
entry retain it. The plan states charged resident restore but does not name
how admission is deferred or how the entry is replaced and recharged after
mask acceptance.

Define that transition, including repeated accept, an absent mask, mask
refusal, budget refusal/eviction after adding mask capacity, and source
selection changing before accept. Add the capacity/budget assertions to
AC14's permanent Rust case. Restore samples and mask under one frame identity
on a hit. This needs no new abstraction, but the real cache insertion owner
must be named.

## Nitpicks

N1, the inclusive-edge policy is docs/lld/overlays.md line16 as N1 requested.
Keep the citation current or cite its paragraph without a fragile line.

## Recovered brief disposition

DF1's type and 44-byte wire slots are present, with the builder contradiction
in D2. DF2's desired Stops behavior is present in AC22 but its old provider
hooks remain, D3. DF3 names the three clears and cached-mask charge/restore,
with the missing admission transition in S1. DF4's wire maximum is correct
and decode allocation is separated from no render-loop allocation. DF5's
centre-only wrong value64 is repaired. DF6's additional shared files are
listed, with the old explicit exclusion in D4. S1 remains in the probe body.
S2's raw0x8000, MONOCHROME1 bytes128/191/127/0 and toggle controls are present.
S3's PCS white and kept/adopted-matrix limitation are present. S4 correctly
names finish_preview in the new amendment, including the early colour return,
but old route prose should be aligned when fixing D2. N2 and N3 remain as
D5/D6. N4's record-versus-module distinction is preserved by remeasuring the
render/decode modules without editing their budget files.

## Verified clean

The raw wire maximum is 44 plus two packed planes, 16777260 bytes at the
source cap. The amended exact identity AC21 legitimately blends255 and128
to191.5 and rounds192. Raw P-value0x8000 scales to127.5019455 and rounds128,
while0x01FF scales to1.9883268 and rounds2, distinguishing the shift rule.
The render-only quantization boundary avoids a dicom-to-render dependency.
The new cache and clear requirements address the old resident-hit mask loss
at the level of intended behavior. No mask bytes are relayed to the page.

## Limitations and handoff

No patient data, prohibited source or F-273 plan was opened or searched.
No product/plan edits, staging or commits were performed. The coordinator
should replace the conflicting bodies and fixture explanations, define the
cache attachment transition, then independently review the repaired source
identity. Runtime evidence remains implementation-stage work.
