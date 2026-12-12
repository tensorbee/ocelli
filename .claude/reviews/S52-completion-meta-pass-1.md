# S52 completion metadata, review pass 1

Reviewer: independent, non-author. Change: the staged completion metadata
against HEAD 6fdd31b3 (`git diff --cached`), 23 files. Nothing in the
canonical worktree was written, built or run in a browser.

**S52 completion metadata pass 1: 1 defect, 4 smells, 5 nitpicks**

## Defects

**D1. The new feature availability row says a colour frame is refused by name on the packaged stack workers, but the packaged fetch path reports `decode`.**
- Where: `docs/lld/feature-availability.md:36`, the last sentence of the
  "Modality and VOI LUT Sequence on the DICOMweb decode route and the
  packaged stack workers" row: "A colour frame carrying either sequence is
  refused by name".
- Trigger: a colour Part 10 file that carries a VOI LUT Sequence or a
  Modality LUT Sequence, loaded through `createStackView` or
  `postStackFetch`.
- Expected per the prose: a refusal named `voi-lut` or `modality-lut`.
- Actual: `RemoteStaging::decode_staged` (`crates/ocelli-wasm/src/remote.rs:1463-1471`)
  throws the string `"voi-lut"` or `"modality-lut"` through the wasm wrapper
  (`remote.rs:2974`). Then `fetchRefusal` (`packages/core/src/stack-decode.worker.ts:563-569`)
  forwards only `FETCH_CODES` (`stack-decode.worker.ts:135-144`), which holds
  neither code. Both collapse to `{ code: "decode" }`, and the public
  `FetchRefusal` type (`stack-workers.ts:120-142`) has no member for either.
  The by-name refusal is true only on the folder viewer's decode route
  (`stage`/`decode` messages go through `nativeCode`, whose `REMOTE_CODES`
  does hold them).
- Contract: the brief's rule that prose stating a name the code does not
  have is a defect, and CLAUDE.md's "reports unavailable ... never quietly"
  rule, since a caller of the packaged route cannot tell a colour LUT
  refusal from a corrupt codestream.
- Fix: scope the sentence to the route that names it, for example "On the
  decode route a colour frame carrying either sequence is refused by name.
  The packaged stack workers report it as `decode`." Adding the two codes to
  `FetchRefusal` is a code change and belongs to a story, not to completion
  metadata.
- Smallest regression: a `stack-decode.worker.test.ts` row whose glue
  `decode_staged` throws `"voi-lut"` and asserts the `fetched` refusal code.
  Today it would read `decode`.

## Smells

**S1. The range window prose states the width as `max - min` without exception, and the code narrows it.**
- Where: `docs/lld/pixel-pipeline.md:335-338`.
- `range_window` (`crates/ocelli-pixel/src/range_window.rs:113-153`) starts
  at `max - min` and the midpoint, checks in `f32` that the minimum draws
  exactly 0.0 and the maximum exactly 255.0, and when that fails narrows the
  width with the centre kept through `search_window`. The source doc says
  "Most frames pass at `max - min` unchanged", so some do not. The LLD keeps
  the "checked in `f32`" clause but drops the narrowing it causes. A reader
  computing an expected `windowWidth` from the LLD gets the wrong number for
  those frames.
- `Constant` is also returned when the maximum is exactly one `f32` above
  the minimum, and when the search finds no width, not only for an all-equal
  frame (`pixel-pipeline.md:339`).
- Fix: "Its centre is the midpoint and its width starts at `max - min`. When
  `f32` rounding would draw an extreme just inside 0 or 255, the width is
  narrowed with the centre kept until the minimum draws exactly 0 and the
  maximum exactly 255." Then "an all-equal frame, or one whose maximum is the
  next `f32` above its minimum, `Constant`."

**S2. "A bad value `InvalidValue`" is not what the pool throws for every bad value.**
- Where: `docs/lld/public-api.md:717-719`.
- `resolveFetchOptions` throws `InvalidOptions`, not `InvalidValue`, when
  `fetch.headers` is not a record (`stack-workers.ts:287-289`).
  `refuseUnknownOptions` throws `InvalidOptions` when `options`, `modules`,
  `fetch` or `ptWindow` is not an object (`options.ts:426-428`). A second
  pool for the same owner also throws `InvalidOptions` (`stack-workers.ts:423-425`).
  A caller who switches on the documented code misses these cases.
- Fix: "an unknown key throws `UnknownOption`, an option group that is not
  an object, or `fetch.headers` that is not a record, `InvalidOptions`, and
  any other bad value `InvalidValue`, all before any worker starts. A second
  pool for the same owner throws `InvalidOptions`."

**S3. Two CHANGELOG lines claim more than the code and its own LLD.**
- `CHANGELOG.md:768`: "a frame with no usable window draws at its range
  window". On the default `auto` rule, a pair-less frame draws at the
  automatic window and falls to the range window only when that refuses
  (`remote.rs:1653-1691`). Fix: "a frame without a window pair whose
  automatic window refuses draws at its range window, and
  `defaultWindow: "range"` makes the range window the default".
- `CHANGELOG.md:815`: "so the stored value no longer depends on the graphics
  driver". The staged `render-graph.md:617-620` now says the fusion
  `Rgba16Float` window target "moves the driver dependence rather than
  removing it", and an adapter that rounds to nearest even can store one code
  high. That residue reaches the 8-bit fused pixel for a front without a
  colour table. Fix: "so a tie stored to an 8-bit target no longer depends
  on the graphics driver", or add the fusion window exception.

**S4. Two BACKLOG rows flip to `done` while a deliverable their title names is owed or open.**
- `docs/sprints/BACKLOG.md:481`, F-301, title ends "and cine at 30 fps
  measured". AS_BUILT records AC24, the cine rate, and AC25 as owed by the
  operator, and Linux runs "record no figure".
- `docs/sprints/BACKLOG.md:484`, F-304, title names "a real CT and a real RGB
  frame". AS_BUILT records AC17 as open because the RGB frame is the
  synthetic `sc_rgb_interleaved.dcm`. AC16, the equipped run, is owed.
- The AS_BUILT entries are honest about both. The ledger row is not: `done`
  beside a title that says "measured" reads as a measurement that does not
  exist. Fix: either keep the scope words and add a follow-up row, or append
  the owed items to the title cell, for example "(AC24 and AC25 owed to the
  equipped batch)" and "(AC16 owed, AC17 open, no licensed real RGB row)".

## Nitpicks

**N1. `docs/lld/pixel-pipeline.md:346-347`.** "a 16-bit item's 1024 draws 4
rather than the incumbent's shifted 64". The incumbent's shift is by
`bitlength(max entry) - 8`, 4 only for F-300 AC7's table whose largest entry
is 4095. Without that, the sentence implies a 16-bit value shifted by 4. Add
"in a table whose largest entry is 4095".

**N2. `docs/lld/viewport.md:328-329`.** "drops any installed table at a
commit or show of a frame without one". `accept_voi_lut`'s contract
(`session.rs:843-845`) is that every frame commit drops the installed item,
and the render worker reinstalls the frame's own item afterwards. Say "drops
the installed table at every commit, and at a show of a frame without one".

**N3. `docs/lld/public-api.md:757-759`.** The null list for
`readFrameFacts` reads as exhaustive but omits zero columns, rows or frames,
an out-of-range window function, invert, ICC, presentation code or zero parse
count, a non-positive width on a windowed source, and a non-zero window on
`none` or `voi-lut` (`frame-facts.ts:150-180`). Prefix "among others", or say
"or null for any record that fails validation, among them ...".

**N4. F-299 header lists.** The new public-api section is titled "F-300 and
F-299" (`public-api.md:707`), the typescript-packaging rows name F-299, and
the dicom-ingest correction (`dicom-ingest.md:155-158`) documents F-299's
`WadoUriPart10` arm (commit 0df8ccab). F-299 is still `reviewed`, so none of
the three headers lists it. That is defensible, but F-299's completion should
add it to the `public-api.md`, `typescript-packaging.md` and
`dicom-ingest.md` headers and their `docs/lld/README.md` rows. Its plan's
LLD impact (`.claude/plans/F-299-design.md`) names dicom-ingest but not
typescript-packaging.

**N5. Circular pointer for the worker protocol.** `stack-workers.ts:42-44`
says the message protocol is "documented in `docs/lld/public-api.md` for
reviewers", and the new LLD section (`public-api.md:732-733`) says "The
message table is at the top of `stack-decode.worker.ts`". Neither holds the
whole table in the other's place. One of the two should be the single home,
and the other should point to it.

## Out of scope, noted for the lead

The same `fetchRefusal` collapse turns `reconstruction-busy`, which
`RemoteError` documents as "Retry this frame", into `decode` on the packaged
route, so a caller cannot retry a JPEG XL recompression frame that would
succeed. This is a code finding, not metadata, and is not counted above. It
is a candidate for a filed story.

## What was checked and held

- **public-api "Stack decode pool"**: `openStackDecodePool(owner, options)`,
  `StackDecodePool` fields `modules`, `size`, `close`, `releaseBodies`.
  `StackWorkerOptions` keys against `STACK_WORKER_OPTION_KEYS`, the `{ render,
  decode }` URLs, `decodeWorkers` 1 to 4 with `min(hardwareConcurrency || 1, 4)`,
  `defaultWindow` `auto` or `range`. `OPTION_KEY_LISTS` holds every stack
  type. The `new URL("./stack-decode.worker.js", import.meta.url)` default.
  Port ids never reused, same-port abort, other-port wait, tagged and
  untagged release (`releaseFor`), growing generations, the trap path
  (`replaceTrapped`: fail the named request, respawn, reconnect live views,
  re-post the rest). `FrameSource` resolution and http/https only. Fetch
  defaults `same-origin` and `default`. A non-2xx refuses `http` with the
  status after cancelling the body. `Content-Length` and streaming are cut at
  `MAX_FETCH_BYTES` = 64 MiB. Release only after a complete body. Staging
  through `stage_part10(ticket, len, "", "", "")`. Same-URL reuse. The
  `FetchRefusal` member list matches the type exactly. 76 bytes,
  `facts.generated.ts` offsets, the `FrameFacts` field list, source codes 0
  to 5, and `window` null for `none` and `voi-lut`. `index.ts` exports
  `openStackDecodePool`, `readFrameFacts` and `FRAME_FACTS_BYTES`.
- **pixel-pipeline range window**: the enum names `Empty`, `NonFinite` and
  `Constant`. The extremes come from `ModalityTransform::apply`. The midpoint
  is `f32::midpoint`. LINEAR_EXACT is checked against PS3.3 C.11.2.1.3.2 (`x <=
  c - w/2` gives ymin, `x > c + w/2` gives ymax, otherwise the ramp): at
  `c = (min+max)/2` and `w = max-min`, min clamps to 0 and max takes the ramp
  arm at exactly 255. `window_source` 3 on an auto refusal or under the range
  rule. Code 5 with no window whenever an item is present: the pair is not
  read (`remote.rs:1510-1514`), so "whatever pair stands beside it" holds.
  The PET rule wins over range. `colour.rs:469-497` computes `v * 255 /
  declared_max`, and `round(1024 * 255 / 65535) = round(3.984) = 4` against
  PS3.3 C.11.2.1.1's `0 ..= 2^n - 1` output range. `LutChain` is not normalised.
- **viewport**: `Presentation::install_voi_lut` and `remove_voi_lut`
  semantics, the declared output range through `output_range`, and
  `Sequence` refusals. `accept_voi_lut`'s identity, ticket and length
  checks, cache entry binding and no-op cases.
- **typescript-packaging**: all six files exist, and `facts.generated.ts` is
  written by `crates/ocelli-wasm/tests/facts_typegen.rs`. The render worker is
  the CPU raster on every tier, per its header and `resolvedTier` unused.
- **feature-availability**: the stage 1 and VOI LUT on the decode route, the
  CPU raster on every tier for both the packaged worker and the folder
  viewer remote route (`render-worker.js:9`), and the `VoiParams::from_chain`
  reference. Only the colour sentence fails, D1.
- **dicom-ingest**: `consume_borrowed` accepts `QidoJson`, `WadoUriPart10`
  and `WadoRsInstances`, uses `parse_part10_with_limits` with
  `limits.decoded_max`, and maps a non-size parse error to `InvalidPart10 {
  part: 0 }` as the multipart arm maps with its index.
- **render-graph and graph.rs**: f16 holds every half up to 1024 (11-bit
  significand). The P400 truncation is measured in
  `.claude/reviews/F-315-impl-pass-1.md` N1 (127.47 to 127.4375), and the
  nearest-even "one code high" is that review's simulation. wgpu-types
  30.0.1 (pinned `=30.0.1`): `Limits::default` has 16 sampled textures and
  64 KiB uniform binding, and the downlevel and WebGL2 defaults have 16 KiB.
  `brick_slot_count` gives `min(16 - 2, 1000 - 1, 512) = 14`. `48 + 512 * 16 =
  8240`. The F-316 plan's 524,286-slot uniform is about 8 MiB.
- **serve.rs**: a rewrap only, with identical words. `BUSY_DRAIN_CAP` 64 KiB and
  `BUSY_DRAIN_WAIT` 200 ms match F-318's AS_BUILT.
- **more.html**: `HISTOGRAM_MPR` exists (`page.html:1629`) and
  `histogramRefuseMpr` clears the panel with it. The matrix row and section agree.
- **AS_BUILT**: one hunk appended after line 7972, no prior line removed or
  edited, 13 entries. Spot-checked numbers: F-300's 15 tracked review files
  (ab 3, cd 8, ef 4), the 6fdd31b3 attribution (+10931 C and D, A and B 0,
  F-303 +2930, F-314 +268), `REFUSED_AUTO_WINDOW_SOURCE` 2, F-306's 31
  names and 55 tests, F-303's eight `f303_*` rows and absent review files,
  F-314's `voi-lut-sequence` code 100, and F-301 pass 7's file. The "No pixel
  arithmetic" claims (F-302, F-306, F-313, F-316, F-317, F-318) and "No new
  pixel arithmetic" (F-305) are consistent with what each story wrote. Owed
  rows (F-301 AC24 and AC25, F-304 AC16 and AC17, F-305 AC6, F-306
  placeholders, F-314 AC12) are stated as owed with an owner. One wording
  point: F-300's tier C line says the LUT arithmetic "exists once in
  `ocelli-pixel`", while the byte scaling it added is in `ocelli-render`'s
  `colour.rs`. The LLD states that placement, so it is not counted.
- **Ledgers**: CURRENT_SPRINT, BACKLOG and SPRINT_TRACKER agree on the 13
  done and on F-299 and F-310 pending. `sprint_workflow.py status` agrees.
  Tracker actuals are "not measured", with no estimate shown as actual.
- **Plans**: the F-299, F-314 and F-316 plan edits are LLD-impact and
  wording corrections consistent with the code.

## Not exercised

No test or build was run, per the brief. D1 was established by reading
`fetchRefusal`, `FETCH_CODES` and the wasm wrapper's `Result<u32, String>`,
not by executing a fetch. README, Use and the other user documents outside
`more.html` were not in the staged diff and were not reviewed.
