# F-246 slice A, independent review pass 1

Diff: `git diff 847fb56a..b533ddfe`, commit b533ddfe on base 847fb56a.
Plan: `.claude/plans/F-246-design.md`, read whole, the 2026-11-20 lead
amendment and the 2026-11-18 coordinator correction applied over the body.
Slice A is Approach steps 2, 3 and 4. No measured figure appears in the diff,
which is what the operator ruling on measurement order requires.

## Defects

### D1. Provider refusals become opaque black at status 200

`examples/folder-viewer/src/display.rs:272-274`, `:275`, `:299`, `:236`,
`:438`, `:468`, `:524`.

`mono_corner_byte` turns a `stored_at` error into byte 0. `mono_corner_float`
turns it into `None` with `.ok()?`. `colour_corner` turns any
`ColourRows::value` error into `None` with `.ok()`, and that covers
`map_band`'s `ColourUnavailable(Space)` from `transform.map_into`, `Decode`
and `Point`. `blend_points` reports a `None` from a corner with non-zero
weight as `Outside`, and the call sites at `:236` and `:468` draw every `Err`
as black. The Nearest arm at `:438` draws a `None` as `[0, 0, 0]`.

Failure scenario: a frame whose stage-4 mapping or sample read fails. The
source-size `/preview` refuses it by name, through `colour_bytes_into` or
`grey_from_table`. The display request on the same frame and window answers
200 with a black image and an unchanged reply label. The CLAUDE.md tier rule
and HLD section 31 require a feature that cannot run to report unavailable,
never a different result.

The kernel only ever asks for in-range texels (`interpolation.rs:233-249`),
so a `None` from these providers is never a real outside footprint. It is
always a swallowed refusal.

Fix: have each provider write its `PreviewError` into a slot the closure
captures, for example `let mut failed: Option<PreviewError> = None`, and
return `None`. After `blend_points` returns, return that error if the slot is
set, and draw black only for a kernel-originated `Outside`. In the Nearest
arms, propagate with `?` instead of `unwrap_or(0)` or `None => [0, 0, 0]`.
Add one test where the source preview refuses and the display request must
refuse with the same code.

### D2. AC5's palette and ICC rows have no fixture

`examples/folder-viewer/src/display.rs:358-490` (`colour_display`) and its
tests at `:1176-1235`.

Step 3 puts "bounded colour rows for palette/ICC" in slice A, and this commit
writes that path. AC5 names "palette index interpolated before palette
lookup" and "ICC or window twice" as the wrong implementations to reject,
with stage "implementation and integrated". The Tests table's fixture row
names "colour/ICC". CLAUDE.md requires a hand-computed fixture for every
function doing pixel arithmetic.

The only colour fixtures are native RGB. RGB cannot tell lookup-then-blend
from blend-then-lookup, and it cannot tell one ICC pass from two. The
implementer's argument, that RGB covers the shared `map_band` route, does not
reach the order AC5 is about. This is in scope and the omission is a defect.

Failure scenario: a later edit that blends stored palette indices, or that
calls the ICC transform again after `map_band`, passes every slice A test.

Fix: add a PALETTE COLOR fixture whose two blended indices land on a palette
entry differing from the blend of the two looked-up entries. Assert the byte
for lookup-then-blend and name the wrong-order byte in the comment. Add an
ICC fixture inside the F-240 matrix-and-TRC subset, hand-computed from
PS3.3 C.11.15 and ICC.1, whose single-pass and double-pass bytes differ.

## Smells

### S1. The colour display skips the source draw's two colour admission predicates

`examples/folder-viewer/src/display.rs:373-380`, compared with
`colour.rs:524-527` (`RasterColor::supported`) and `crates/ocelli-render/src/cpu.rs:1252-1257`
(`accept_source`, `stored_colour_is_a_display_byte`).

The source-size colour draw refuses a palette whose entries are not exact
display bytes, and stored samples outside 0..255 after the F-239 scale, as
`ColourUnavailable(Space)`. The display path goes straight to `map_band`,
which checks neither, so a frame the preview refuses as unavailable can draw
on the display route. I could not reach it with a synthetic palette: 16-bit
entries `index*100+1` were accepted by both paths. Reachability is therefore
unproven, which is why this is a smell. The structure still lets the two
replies disagree about availability.

Fix: resolve `RasterColor::supported(&packed.transform)` once before the
pixel loop. Run the display-byte predicate on each mapped row in
`ensure_row`, either by exposing it from `ocelli-render` beside
`byte_from_channel` or by routing the row through an accept function that
already applies it.

### S2. The bounded-row test cannot see a row mix-up

`examples/folder-viewer/src/display.rs:1214` (`the_colour_display_slides_its_bounded_rows`).

Every texel of the source is `[100, 30, 200]`, so any row the cache returns
gives the same blend. Mutation M8 disables the previous-row read
(`if false && row == self.previous_row`), so every previous-row texel reads
the current band instead. The whole suite stays green.

Fix: give the three rows distinct values, for example red 100, 120 and 140.
Pin a target pixel whose footprint straddles rows 1 and 2, and hand-compute
its blend after the D-29 window.

### S3. The source headers are unpinned on the cached-frame path

`examples/folder-viewer/src/serve.rs` `pooled_preview`, `PreviewSource::Hit`
arm. Tests at `examples/folder-viewer/tests/preview.rs:10331` and `:10385`.

The route tests assert `X-Ocelli-Source-Width` and `X-Ocelli-Source-Height`
only on each file's first display request, which decodes. Mutation M5 sets
`source` to `None` in the pooled `Hit` arm, and every test passes. A cached
frame is the common case. When the shell slice lands, a missing source
header there would let the page take the target extent for the stored
dimensions, which is the exact confusion the plan's display geometry
contract forbids.

Fix: in the scheduled viewer, assert both source headers and the target
headers on the second request for the same id. Do the same on the direct
held path.

### S4. Display headers are resolved globally and before route validation

`examples/folder-viewer/src/serve.rs:4857-4899`.

The plan's Scope says to add the optional display request "on that route,
resolved after the same held-file, frame, window and changed-file
validation". The code resolves the three headers inside `parse_header`, which
every route shares, and the code accepts this. Two effects follow:

- A malformed or overlarge set refuses `/value`, `/measure`, `/file` and
  every other route that parses headers.
- On `/preview`, display refusals now come before the held-file and window
  checks. A gone file with an overlarge target answers 400 `too-large`
  instead of 410 `file-gone`, so the page's re-post recovery never runs.

No current caller sends these headers, so there is no regression today. It
is still a contract departure, and it will bite once the page attaches the
headers through a shared builder.

Fix: keep only the raw values in `HeaderParts`. Build the `DisplayRequest`
in `preview_route` and `preview_held` after `validate_frame_request` and the
held lookup. Decide, and write in the plan, whether other routes ignore the
headers or refuse them.

### S5. AC12's invert-control value is corrected only in a test comment

`examples/folder-viewer/src/display.rs:955-998` and `:1000`.

AC12 says that at LINEAR_EXACT 64/255 Linear rounds to 192 while legacy
Nearest rounds 64 and then inverts to 191. My stepped binary32 recomputation
of `apply_window`'s operation order agrees with the implementer:
(0 - 64) / 255 + 0.5, times 255, is 63.499996185302734, not 63.5. The legacy
`stored_sample_table` and `grey_from_table` path evaluates the same
`LutChain::apply`, so legacy Nearest also draws floor(63.999996) = 63,
inverted to 192. The row does not discriminate.

The implementer swapped in a real discriminator: stored 100 at centre 100
gives the exact tie 127.5, so Nearest draws 127 and Linear draws 128. That
change to an acceptance value lives only in a doc comment. F-247's AC21 is
defined against the same fixture.

Fix: have the coordinator record a fixture correction in the plan, in the
same form as the 2026-11-18 correction, and carry it to F-247's AC21.

### S6. The plan's scratch-sequence capacity test is missing

`examples/folder-viewer/src/display.rs:394-403` and the plan's Ownership
section.

The plan says: "Test a largest mono scratch -> widest colour -> mono
sequence and actual capacities." Slice A writes the borrow of
`Workspace.scratch` as three `Stored` slots per pixel, which is the thing
that sequence exists to bound, and step 4 names "counted Workspace
capacities". No test exercises the sequence or reads `workspace_bytes`
afterwards.

Fix: add the sequence test in `held.rs` or `display.rs`. Assert that the
widest-colour previous row fits the existing `N_MAX_PIXELS` scratch
allowance and that the capacity after the sequence is no larger than the
existing terms allow.

## Nitpicks

- **N1.** `serve.rs` `parse_display_number` uses `str::parse::<u32>`, which
  accepts a leading `+`, so `X-Ocelli-Display-Width: +4` is admitted. The
  plan's wording is "positive u32". Fix: refuse any byte that is not an
  ASCII digit before parsing.
- **N2.** `display.rs:81-84`: `DisplayRequest::validate` reports an empty
  target as `PreviewError::Window`, so the reply would say `window`. The
  path is unreachable through `DisplayRequest::new`, but the code name is
  wrong. Fix: use `TooLarge`, or a dedicated code that maps to
  `interpolation`.
- **N3.** The "full display cache keys" deferral is recorded nowhere. The
  commit message has no body and there is no handoff note.
- **N4.** AC3's route test covers a duplicate mode header but not a
  duplicate `X-Ocelli-Display-Width` or `X-Ocelli-Display-Height`. Fix: add
  one duplicate-extent row.

## Judgement of the three declared omissions

1. **Full display cache keys.** Not a defect for this slice. The native
   process has no reply cache: `held.rs` caches decoded `HeldFrame`s, and the
   only key over preview replies is the page's `cacheKey`
   (`examples/folder-viewer/src/page.html:6546`). Adding mode and target to
   it before the page sends a display request would key nothing. The plan
   lists the keys under step 4, but the identity it describes ("source/file/
   frame, window/preset/invert/mask, mode and unrotated target extent",
   Display geometry contract) is the page's, and it lands with step 6.
   Native charging by target byte length is done (`render_capped`), and
   mutation M5b proves it is tested. The deferral should be recorded, which
   is N3.
2. **No ICC or palette fixture.** In scope, and the omission is a defect.
   See D2.
3. **A malformed display set refuses any route.** It departs from the plan's
   "on that route, resolved after ... validation". It is not a present
   regression. See S4.

## Verified clean

- **Fixture arithmetic, recomputed by hand and by stepped binary32**,
  following `apply_window` (`lut.rs:798`) and `blend_points`' order, not the
  code under review:
  - Amendment fixture: stored [[0,3],[2,4]] at LINEAR 2.75/4 gives c' 2.25
    and w' 3, with corners 0, 191.25, 106.25 and 255.
  - Correct order: 3825/32 = 119.53125, byte 120.
  - Corners rounded first: 119.375, byte 119.
  - Stored values blended first: 33/16 windowed to 111.5625, byte 112.
  - Nearest: 106.25, byte 106.
  - The ramp column: 0.46875 times 1024 is exactly 480, which gives byte
    120. 119.375 falls in bin 479, byte 119. 0.4375 gives bin 448, byte 112.
    106.25 falls in bin 426, byte 106.
  - Every binary32 value equals the exact rational.
- **AC1 and AC2.** 138.75 gives 139 and Nearest gives 255. 166.5625 gives
  167. The transposed source gives 116.5625, byte 117. The weights at
  (.25, .75) are .1875, .0625, .5625 and .1875 on (0,0), (1,0), (0,1) and
  (1,1).
- **Coordinator correction.** LINEAR_EXACT 127.5/255 maps 128 to 128.0
  exactly. Half of 255 plus half of 128 is 191.5, which quantizes to 192.
- **AC12 mask rows.** Visible 191.5 (binary32 255 - 63.499996 = 191.5) with
  mask 128 blends to 159.75, byte 160. An inverted mask gives 159.25, byte
  159. The shutter 0x8000 gives 127.50195, which rounds to 128.
- **Colour RGB row.** D-29 LINEAR 128/100 gives c' 127.5 and w' 99.
  f(100) = 56.667, and the blend 28.333 gives 28. Blue 127.5 under
  round-ties-even gives 128.
- **The new nearest-invert discriminator** (stored 100 at centre 100) is
  exact. Nearest draws 127 and Linear draws 128.
- **Order.** The window runs before the blend. Linear rounds once through
  `display_byte` after the blend. The user invert is applied per unmasked
  float in `mono_corner_float`. Mask substitution returns before the invert.
  Mask values are never inverted, windowed or colormapped (mono at
  `:263-271` and `:296-298`, colour at `:503-523`). Nearest keeps
  byte-then-invert. Colour inverts inside `ColourWindow` per channel before
  the blend, which matches the legacy colour preview.
- **Corner origin.** `(d + 0.5) * source / target`, computed in f64. Nearest
  passes it to `texel_of`. Linear subtracts 0.5 and converts through
  `f32_from_f64`. The axes are not swapped.
- **Casts.** There is no `as` in the diff. Every `try_from` with
  `unwrap_or` sits on a value already bounded by the loop extent, and
  `255 - byte` is on a `u8`. The `u64` product is checked before
  `MAX_PIXELS`.
- **PixelSpacing element order.** Not touched. `finish_preview_with` keeps
  `(mm.row, mm.column)` unchanged.
- **The `blend_points` doc comment is true.** The weights are evaluated
  w00, w10, w01, w11 and summed in that order, a zero-weight corner is never
  read, and each texel is read at most once. The `texel_of` and
  `byte_from_channel` doc comments are true too.
- **Legacy routes.** With no display headers, `render_held` runs unchanged.
  The refactored `apply_mask_post_pass` behaves the same way, since the
  overlay bytes are always `Some` whenever a mask is present. No source-size
  reply writes a source-width header, and a test pins that.
- **Behaviour on other routes, checked against README.md, use.html and
  more.html.** No doc claims a display header or a selector yet. more.html
  still says "No mode selector", which is true at this slice. The docs
  update belongs to step 7.
- **GreyGate.** It admits by target byte length, including on the congested
  wait and retry path. Mutation M5b, charging the source length instead, is
  caught.
- **Tiers.** The native display is CPU on A, B and C with no adapter call,
  and a video recipe refuses `interpolation-source`, as the plan's Boundary
  and tier section states.
- **Mutations.** Each was restored with `git checkout`. A mutation is killed
  when some test goes red, and survives when every test stays green.

  | Mutation | Result |
  |----------|--------|
  | M1, corner origin +0.5 dropped | killed |
  | M1b, the Linear -0.5 shift dropped | killed |
  | M2, Linear invert removed | killed |
  | M2b, mask inverted | killed |
  | M2c, Nearest inverts the float first | killed |
  | M3, corners pre-rounded before the blend | killed, by the display unit tests and the route window-before-blend test |
  | M4, colour window skipped | killed |
  | M5b, GreyGate charges the source length | killed |
  | M6, axes swapped | killed |
  | M7, mask not substituted on Linear | killed |
  | M9, kernel w10 and w01 swapped | killed by the display tests (ocelli-render's `--lib interpolation` filter alone stayed green) |
  | M5, source header dropped on the pooled Hit path | **survived**, see S3 |
  | M8, previous colour row ignored | **survived**, see S2 |

  The "cache key field dropped" mutation has no native target, because no
  native key exists. See the first omission above.
- **Checks.**
  - `cargo test -p ocelli-render`: green.
  - `cargo test -p ocelli-folder-viewer`: green, 312 lib tests and 170 in
    `tests/preview.rs`.
  - `cargo clippy -p ocelli-render -p ocelli-folder-viewer --all-targets -- -D warnings`:
    clean. The only warnings come from the `ritk-codecs` dependency.
  - `cargo check -p ocelli-render --target wasm32-unknown-unknown`: clean.
  - `rustfmt --check --edition 2024` on all nine changed files: clean.
  - `bin/ocelli.sh gate docs`: green.
  - `python3 scripts/prose_check.py`: clean.

F-246 slice A, pass 1: 2 defects, 6 smells, 4 nitpicks.

Verdict: not ready. Fix D1 and D2 and the six smells, then run pass 2.
