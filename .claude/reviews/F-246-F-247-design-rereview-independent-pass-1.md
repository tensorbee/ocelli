# F-246 and F-247 design re-review after post-approval edits, independent pass 1

Read-only review on 2026-11-20 by an independent reviewer (Claude, Fable 5.1)
who authored none of the material examined. Nothing was edited, staged, built
or run beyond git plumbing, reads and an exact rational plus binary32 recheck.

## 1. What moved, and where each version lives

Three versions of each plan exist. HEAD (sprint/s48 at 6134e92e) carries the
copy approved at bcb40b67 byte for byte. The run record's
`F-246-design-completion-20261117` and `F-247-design-completion-20261117`
keys hash a second version, and the staged index holds a third.

| Version | F-246 sha256 | F-247 sha256 | Where found |
|---|---|---|---|
| approved, bcb40b67 = HEAD | bb235f6e... | b447059a... | `git show HEAD:...` |
| hashed by run record | d7bc3c0c... | ef815f0c... | composition tree 82d5cfa7, tree 6afd50e2, every `/private/tmp/ocelli-s48-*` worktree |
| staged | 6a937b48... (blob 95fd22ea) | 3f0d0c1b... (blob ef928684) | index, tree 5d0480c2 |

Both `/private/tmp/S48-F24?-next-dispatch-groundwork.md` notes still exist,
read-only inventories against 6134e92e, used here only to locate assumptions.
The composition tree 82d5cfa7 carries the hashed version, not the staged one.

### F-246, approved to hashed (two hunks)

- Lines 302 to 317. The sentence "Add a noninteger LUT output fixture ... with
  its exact inputs/values derived from PS3.3 C.11 before implementation" was
  replaced by the concrete fixture: stored `[[0,1],[2,5]]`, rescale 1/0,
  LINEAR centre 2.25 width 4, output 0..255, Grey, no invert, no mask, with
  display corners `[0,63.75,148.75,255]`, correct blend 4335/32 = 135.46875
  "final grey135", corners-rounded-first 135.625 "final136", stored-first
  159.375 "final159", Nearest 149, and the sentence "Use this row through the
  actual native and remote display consumers."
- Open questions. "Status stays draft for independent review" became "No
  operator choice remains open ... recorded in F-246-design-codex-pass-2.md".

### F-246, hashed to staged (two hunks)

- New section `## Coordinator fixture arithmetic correction, 2026-11-18` after
  the header: LINEAR_EXACT centre 128 width 256 maps stored 128 to 127.5, so
  the AC12 identity fixture becomes centre 127.5 width 255.
- AC12's first clause changes from "LINEAR_EXACT centre128 width256" to
  "centre127.5 width255". Nothing else in the row moves.

### F-247, approved to hashed (seven hunks)

- Write set bullet, approach body, validation paragraph, approach step 4 and
  write-set item 11: the local post-pass moves in wording from
  "`render_held`'s post-pass over the grey buffer" to "`finish_preview` for
  both grey and RGB output, including the early colour return from
  `render_held`", with output validation "for both grey and RGB".
- Dependencies: "F-246 is a draft by another designer in this round" becomes
  "F-246's design is approved".
- Final paragraph: "Status stays draft for the coordinator's round-2 review"
  becomes a pointer to F-247-design-codex-pass-3.md.

### F-247, hashed to staged (two hunks)

- The same `## Coordinator fixture arithmetic correction, 2026-11-18` section,
  inserted after the round-2 lead amendment.
- AC21's parameters change from centre 128 width 256 to centre 127.5 width 255.
  The rest of the row, including 191.5, ramp index 769 and Grey 192, is
  unchanged.

No acceptance row, estimate, tier answer, deviation, tolerance or write-set
file changed in either plan. Only F-247's dependency wording moved.

## 2. Ruling on each moved sentence

Each hop has a staged review. The approved-to-hashed hop is covered by
`F-246-design-codex-pass-3.md` (reviewer review_f265, sha d7bc3c0c) and
`F-247-design-codex-pass-4.md` (reviewer review_f241_identity, sha ef815f0c).
The hashed-to-staged hop is covered by
`F-246-F-247-mask-fixture-arithmetic-codex-pass-1.md`, an author audit against
tree 6afd50e2 (which holds the hashed blobs), and `...-pass-2.md`, an
independent review of tree 5d0480c2, which holds exactly the staged blobs.
So every moved sentence was reviewed against the text that is staged. What
follows is whether the reviews were right.

### Correction of 2026-11-18, AC12 and AC21 (allowed, and correct)

PS3.3 C.11.2.1.3.2, LINEAR_EXACT, y = ((x - c) / w + 0.5) * 255 over output
0..255. With c = 128, w = 256, stored 128 gives 127.5, not the 128 the approved
text called "exactly 128". With c = 127.5, w = 255, stored 0 is the lower
boundary and gives 0, stored 128 gives exactly 128. Half blend with mask 255:
191.5. Through the Grey ramp (`reference_ramp_index`, 1024 bins, `i / 1023`,
half to even) 191.5 / 255 * 1024 = 769.004, bin 769, 191.686, byte 192. The
old 191.25 lands on bin 768 exactly and byte 191, and rounding 127.5 early
would have given 192, so the approved fixture rewarded the order it meant to
reject. The correction is dated, names its section, changes no tolerance,
and makes AC12 consistent with AC1, which already said 127.5 / 255 at HEAD.
Ruling: a lead amendment the process allows. The unchanged LINEAR 40/400
(127.819548, blend 191.409774, byte 191) and invert controls (63.5, 191.5 to
192, 159.75 to 160, 159.25 to 159) recompute as stated under both quantizers.

### F-246 noninteger LUT-order fixture (moved text, defect)

The formula arithmetic is right: LINEAR bounds 0.25 and 3.25, corners
`[0,63.75,148.75,255]`, AC2 weights (.1875,.0625,.5625,.1875) at (x .25,
y .75), target 4x4 pixel (1,2) maps to that point under the centre-origin
rule, 4335/32, 1085/8, 17/8 then 1275/8, Nearest 148.75. All reproduced.

The final bytes are not right for both consumers the sentence names. The
plan's own provider table (line 217) says Grey output goes through "the
existing display ramp, ramp/round once after blending", and the tree has two
different Grey quantizers:

- The native preview quantizes with `display_index(display, 255)`
  (`examples/folder-viewer/src/preview.rs:1709` on 82d5cfa7), which is
  floor(display + 0.5) through an exact-comparison search. It gives 135, 136
  and 159, the plan's numbers.
- The remote `CpuRaster` with the Grey preset and a LINEAR or LINEAR_EXACT
  window over output 0..255 takes `linear_byte_ramp` (`colour.rs:433`) and
  quantizes with `reference_ramp_index` (`colour.rs:449`, cpu.rs:763 and 796
  select it). 135.46875 / 255 is exactly 0.53125, times 1024 is exactly 544,
  544 / 1023 * 255 = 135.60, byte 136. The corners-rounded-first 135.625 is
  bin 544 too, byte 136. Stored-first 159.375 is bin 640 exactly, byte 160.

So on the remote consumer the fixture's expected byte is 136, not 135, and the
correct order and the corners-first wrong order produce the same byte. The
row then cannot "reject blending pre-rounded bytes" on exactly the consumer
where the ramp applies, and a test asserting 135 there would fail against a
correct implementation. Pass 3 states that root and reviewer "independently
recomputed exact fractions and elementary binary32 operations", which is the
formula and the blend. Neither pass 3 nor the two arithmetic passes ran the
value through the ramp, although pass 1 and pass 2 used that very ramp for
AC21. F-247 lines 452 to 463 already describe both quantizers, so the
information was in the sibling plan.

This is not a tolerance or policy question and I propose no replacement
number. The rule for the amendment: a LUT-order fixture must state, for each
named consumer, the quantizer that consumer applies, and its correct and
wrong-order values must land on distinct bytes under that quantizer. Whoever
amends it picks inputs and shows the bins and bytes for both consumers, or
states per-consumer expected bytes with the reason they differ.

### F-247 `finish_preview` rewording (allowed)

The round-2 lead amendment at F-247 lines 142 to 150 already said "the local
post-pass belongs in finish_preview for both channel counts, including
render_held's early colour return". The seven hunks bring the body, write set
and approach into line with it. On 82d5cfa7 `render_held` (preview.rs:1458)
returns early for `Recipe::Colour` through `finish_preview` (preview.rs:1550),
so the wording describes the tree. No algorithm, wire form, API or acceptance
row changed. Ruling: consistency amendment, allowed.

### Status and dependency wording (allowed)

Both "status stays draft" sentences were stale beside `**Status**: approved`
and their replacements point at existing review records. Allowed.

## 3. Do the plans still describe the composition tree 82d5cfa7

F-202 is composed on 82d5cfa7 and in progress, not complete. The files both
plans cite moved by F-202, F-241 and F-281: preview.rs +1145 lines, page.html
+4932, serve.rs +2637, session.rs +1371, cpu.rs +202, bin/ocelli.sh +87.

F-246 cites no line numbers. Its provider assumptions hold: `blend_points` is
`pub(crate)` at interpolation.rs:214, `set_interpolation` at cpu.rs:250,
`reserve_source` at 310, `write_mono_linear` now 786, `Session` has no
`set_interpolation` and render-worker.js has no interpolation handling, so
both remain new work. The render worker's `commands` envelope exists
(render-worker.js:1034). Two F-246 assumptions do not hold as written:

- The write set (line 382), AC9 and the test taxonomy name a browser suite
  `worker.mjs`. No such file exists on 82d5cfa7. F-202 landed
  `tests/browser/remote-display.mjs`, `src/render-worker.test.ts`,
  `src/decode-worker.test.ts` and `src/page-remote.test.ts`. The F-246
  groundwork note said the script path "must be taken from the subsequently
  accepted F-202 landing, not invented now", and that landing is now visible.
- The "eleven packed discriminants" sentence was not verified in this pass.

F-247 cites line numbers heavily. All fifteen `overlay.rs` citations, the
`interpolation.rs:214`, `cpu.rs:232/250/337/367/414`, `colour.rs:316/448/518`,
`lut.rs:456/636`, `more.html:159/244` and `frame_open.rs:1194` citations
still point at the named symbols. The following moved and now point at
unrelated lines: `preview.rs:724` (charged_bytes, now 836), `:804`
(decode_held, 923), `:992` (finish_decode, 1113), `:1340` (render_held, 1458),
`:1486` (grey_from_table, 1605), `:1533` (grey_from_samples, 1653), `:145`
(Preview, 143), `serve.rs:2460` (from_preview, 2898) and `:2699`,
`page.html:766` (#remote-state, 805), `:3188` (applyGrey, 6021), `:3220`
(cacheKey, 6117), `:3865` (drawGrey, 6866), `:4423` (windowLine, about 7475),
`session.rs:851` (draw_cpu_mono, 1007) and `:907` (draw_cpu_rgb, 1063),
`cpu.rs:653/695/758/776/827/994` (write_mono_linear 786, write_color_linear
828, fill_display 891, fill_rgb_planes 909, shade 960, index_map 1196), and
`bin/ocelli.sh:236`, which is now F-281's `wasm_remap_config` rather than the
viewer-browser arm (lines 70 and 308). In every case the described role is
unchanged, so the text still describes what the tree does and the numbers do
not. F-247's remote assumptions hold against the composed F-202: the 76-byte
facts record (decode-worker.js:141), per-kind own-key allowlists
(decode-worker.js:188), the `frame { kind, frameId, buffer, meta }` message
with a transfer list, `stage_body` (remote.rs:604) and `decode_staged`
(remote.rs:851) all exist as the plan describes them. The sentence "F-202 is
approved and not built, and the remote half of this plan waits for it" (line
1138) is now false in its first clause. AC19 says "all six viewer subjects".
`tools/bench/subjects.json` now carries seven `viewer.*` subjects, the six
named remain present, so the wording is loose rather than wrong.

Also noted on both: the correction section cites its evidence at
`/private/tmp/F246-F247-independent-mask-fixture`, a path that will not
survive the host, while the two staged arithmetic reviews hold the same
numbers. The pass-2 arithmetic review names no reviewer identity, which
WORKFLOW's "review identities name actual participants" requires. The run
record's two completion keys still carry the hashed digests and the pass-3
and pass-4 reviews, so no record names the staged digests or the pass-2
approval as the current one. I found no written rule in WORKFLOW.md or
`.claude/commands/` that a moved approved plan is re-reviewed, only the run
record's `pending_composition` note that it is owed. If the rule is meant to
bind, it belongs in `/design` or WORKFLOW.md per "use audit findings to
refine the canonical instructions".

## 4. Readiness

**F-246: not implementation-ready as staged.** Amend first: (a) the
noninteger LUT-order fixture, per the rule in section 2, with a named
quantizer per consumer and distinct bytes for correct and wrong order under
each, (b) replace `worker.mjs` with the F-202 suites that exist. Open
questions: none declared. Deferred rows the plan itself keeps open: the
before-change observation prerequisite (viewer.first_image, window_step,
scroll_rate, resident_memory, colour_frame, render.first_frame) remains
unmet and the plan says CPU sampling does not change before it is measured,
AC10's measured row, and every integrated row that needs the exclusive
browser slot. F-202 is composed but not complete, so the AC9 remote row still
waits on F-202's acceptance.

**F-247: implementation-ready for the reader repair, mask type, colour
conversion, render consumer and local route slices after a mechanical
amendment**, and the remote half may now be designed against the composed
F-202 rather than waiting for a landing that has not been accepted. Amend
first: re-pin or drop the moved line citations listed in section 3 against
82d5cfa7, replace "F-202 is approved and not built" with its composed state,
and fix "all six viewer subjects". The AC21 correction is correct and needs
no further change. Open questions: none declared. Deferred rows: AC19 idle
host measurements, the two wasm budgets measured at implementation, and the
"after F-202" rows (AC14, AC15, AC22 remote, AC23 remote, AC24) until F-202
completes. The two-quantizer point in section 2 also touches F-247's AC12
byte-for-byte route comparison, which holds only at values where
`display_index` and the ramp agree, as 191.5 does. Pin that row's values
with both quantizers shown when the fixture is written.

F-246: D1 S2 N1 (D: noninteger fixture bytes and discrimination on the ramp
consumer. S: `worker.mjs` names a suite that does not exist, evidence path in
`/private/tmp`. N: "eleven discriminants" unverified here.)
F-247: D0 S3 N1 (S: twenty-odd line citations moved, "F-202 not built" stale,
evidence path in `/private/tmp`. N: "all six viewer subjects".)
Combined: D1 S6 N2, plus one process smell shared by both, the pass-2
arithmetic review without a named identity and run-record digests that
predate the staged text. Not ready to dispatch until F-246's D1 and the
F-247 citation re-pin are amended and the amendments are reviewed.
