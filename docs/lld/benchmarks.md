# The benchmark harness

**F-IDs that contributed:** F-006, F-023, F-024, F-026, F-038, F-039, F-050, F-101, F-X003, F-X014, F-111, F-216, F-223, F-224, F-225, F-227, F-239, F-240, F-243, F-245, F-241, F-203, F-252, F-253, F-270, F-277, F-247, F-246, F-295, F-254, F-259, F-261, F-273, F-278, F-242, F-301, F-322, F-325
**Last updated:** 2026-12-16

HLD `docs/hld/23-performance-rules.md` section 26 ends with a rule that names an
instrument:

> Measure with the benchmark harness before optimising anything. The intuitions
> that work in JavaScript do not transfer.

Until the harness existed the rule was unenforceable, because there was nothing
to measure with, and a rule with no instrument is satisfied by whoever is
confident. `tools/bench` is the instrument. This file is the design behind it.

**It is an instrument and not a report.** `bin/ocelli.sh bench --list` is the
authority on each subject's blocking story and that story's backlog status.
It moves when the backlog moves. A count of runners or recorded numbers written
here goes stale the first time a story lands.

## Synthetic-only memory investigation

F-295 adds a private marker-bearing selection of the generated CT stack:

```bash
bin/ocelli.sh bench --compare-cornerstone --synthetic-memory \
  --out tools/bench/out/synthetic-memory
```

The selection refuses equipped input paths, including `OCELLI_PSEUDO_DIR`,
and cannot publish or update a baseline. It writes only
`synthetic-memory.json` and `synthetic-memory.md` under its output directory.
The equipped comparison uses its own input selection and reporting path.

The production path uses the pinned reference, release viewer and comparator.
The two viewers must pass the existing pixel precheck before three alternating
pairs of fresh process cohorts run. Each cohort must use the browser version
and renderer qualified by that precheck. Each session opens the generated stack,
scrolls using the standing protocol, applies nine window changes and releases
the study while the browser remains alive. Required sample phases are baseline,
settled first paint, scroll, window sequence and confirmed release. Each phase
needs a complete product-process collection, from inventory start through
validated footprint response, inside its recorded host-clock interval. Samples
that began before the phase remain in raw evidence and cannot qualify it.

The standing CT generator remains unchanged by default. The private selection
adds eleven binary identity cells and high/low guards to each slice. The first
paint, final scroll frame and final window frame each have a separate canvas
witness. The witnesses compare actual canvas samples with hand-derived LINEAR
values, requested and presented indices, and selected-file identity. The
scroll witness is taken before the window changes can redraw the canvas.

The macOS footprint collector includes the native viewer on the Ocelli side
and the browser process tree on both sides. Its minimum pause between sampling
rounds is 250 ms, in addition to collection cost. Other platforms report the
collector unavailable. Owner counters such as the page's grey cache, native
held bytes, reference image cache and dataset cache remain separate attribution.
They are not added to process footprint. Sampled concurrent footprint and the
sum of per-process peaks remain distinct figures.

The post-release phase waits for the native held-file and frame counts to
clear, or for the reference's dataset and image caches to purge. It retains
the resulting counters alongside the process samples. Reference file-manager
purge is confined to this terminal synthetic session, preserving the ordinary
open path's cache-key policy.

### Mac observation, 2026-12-05

Three alternating pairs ran on a 16-core Apple M4 Max with 48 GiB RAM,
Darwin 27.0.0, Chromium 151.0.7922.34, Playwright 1.62.1 and the Apple Metal
renderer. The reference packages were both 5.8.2. The generated stack held
1,693 CT slices. The initial rendered pixels matched exactly and all six
sessions settled at physical frame 150 before and after the nine window
changes. Sampling used a 250 ms minimum pause between collections. Other
build work was active. Load averages after pixel precheck were 23.50, 22.70
and 26.49, with 3.37 GB free. All six sessions dispatched 150 scroll key
presses. Ocelli recorded 148 to 149 presentation changes and the reference
recorded 60 to 75. The scroll rows describe matched input and final frames
with different redraw delivery.

| Median sampled footprint, decimal GB | Ocelli | Cornerstone3D |
|--------------------------------------|-------:|--------------:|
| Baseline | 0.653 | 0.646 |
| First paint | 1.148 | 1.871 |
| Scroll | 1.265 | 2.247 |
| Window sequence | 1.276 | 2.262 |
| After release | 1.294 | 2.256 |
| Peak across the session | 1.294 | 2.262 |

The reference's dataset cache reported 888.5 MB at first paint and after
windowing. Its image cache reached 40.1 MB under the default 3 GiB cap,
with eight decode workers. Ocelli's native cache reported 267.7 MB after
windowing, under its 256 MiB cap with two decode permits. The browser's
64 MiB grey cache held 49.3 to 49.8 MB over 188 to 190 entries. These are
owner counters with different charge rules and lifetimes. Compare process
footprint using the cohort samples above.

The observed owners suggest three follow-up measurements, in this order:

1. Isolate how long the local browser's selected files and the native encoded
   bodies coexist before first paint. `readFolder` posts the whole selection
   through `/file`, and the native held cache initially carries about 508
   encoded entries. Test whether a metadata-first admission path could retain
   the existing local reopen and identity behavior with fewer encoded bodies
   held at once.
2. Measure browser grey-cache entries by frame and display parameters. The
   cache key includes display and window state. Measure reuse across the nine
   window changes before deciding whether to retire settled variants earlier.
3. Measure idle process footprint after release separately from the immediate
   release phase, which had one qualifying sample per session. The reported
   study owners cleared on both sides, while sampled footprint stayed close
   to the window phase. Ocelli's native PID accounted for 300.0 to 301.8 MB
   in those three immediate release samples.
   Its reusable native frame pool retained 25.2 to 26.2 MB. The remaining
   process footprint has no owner-level attribution in this receipt.

The private report SHA-256 is
`2d30360ac9387bfb77cfb2d1198bbb0cf661487cf626295465749355faf45c46`.
It records the full sample cohorts, phase clocks, input identity, witness
pixels, and exact source and build identities.

A second set of three pairs used the same CT input, release binaries and
reference bundle. Load averages after pixel precheck were 10.93, 14.29 and
20.29. The pre-run macOS memory pressure query reported 45% system-wide
memory free. Median sampled peaks were 1.291 GB for Ocelli and 2.149 GB for
the reference. Both rendered the same initial pixels and settled at the
same physical scroll and window frames. The reference dataset cache again
reported 888.5 MB. Ocelli's active study owners again cleared, and the
native buffer pool retained 25.2 to 27.3 MB at the immediate release check.
The repeat's private report SHA-256 is
`11ee94655ac7fd4957a87db3594d29e182317adba4bde2ca065f118465dfdc8b`.
Both acquisitions support measuring the cache lifetimes above before a
product change.

## The defect it exists to prevent

A benchmark harness under time pressure invents a workload, produces a plausible
number, and that number then sits in a tracked file describing nothing. That is
this project's "quietly wrong" shape moved from pixels onto cost, and it is
worse in one respect: a wrong pixel can be diffed against an oracle, and a wrong
duration cannot be diffed against anything.

Discipline is not a mechanism against it, so `scripts/bench_check.py`, which
is the `bench` gate, refuses:

1. a runner file for a subject whose story is pending, archived or superseded,
   because a runner for a subject that does not exist can only be timing a stub,
2. an entry in `ci/bench-baseline.json` for a subject in one of those three
   statuses, which is where an invented number would come to rest, and
3. a missing runner on a done story, and on a row that names no story. A done
   story requires the permanent instrument. A row that names no story exists
   today and must have one.

## The HLD states no performance target, and this harness invents none

Searched rather than assumed. Every file under `docs/hld/` was read for `ms`,
`fps`, `latency`, `budget`, `cold start`, `throughput`, `frame rate`,
`benchmark` and the rest. The complete set of numeric figures the HLD states
that bear on cost at all is five, and not one is a target this harness can pass
or fail against: an explicitly unmeasured binary-size estimate in gate A4, a GPU
buffer limit and a series size in section 7 which are two figures rather than
one, a memory budget in section 8 that belongs to the caller, and a uniform
block size in section 26 that is an argument for a technique.

The only budget-setting method written down in this repository is spike gate
A7.3's, and it is relative to the incumbent viewer:

> Do not invent a number. Ask the platform team for the density target, sessions
> per physical core, and derive from it.

So this harness compares a figure against a figure **it recorded**, on the
machine that recorded it, and against nothing else.

## Layout

| Path | What it is |
|------|-----------|
| `tools/bench/subjects.json` | tracked, the subject registry. One row per baseline subject |
| `tools/bench/run.mjs` | the driver, and `--help` says what each flag does |
| `tools/bench/src/paths.mjs` | every path the harness resolves, and whether it is the script node was asked to run |
| `tools/bench/src/registry.mjs` | parse, and resolve each row's blocking story |
| `tools/bench/src/state.mjs` | the four states, and the one that throws |
| `tools/bench/src/hostclass.mjs` | the fingerprint and the comparability rule |
| `tools/bench/src/record.mjs` | the run record, the comparison, the re-baseline |
| `tools/bench/src/runners/` | one file per subject that has a runner. A row whose `subject_story` is `null` must have one. A done story must have one. An in-progress story may lack one, which the harness reports as `no_runner` |
| `tools/bench/page/` | the page that times a cold start, `window.__bench` |
| `tools/bench/tests/` | node suites named exactly by both `npm test` in `tools/bench` and the `bench` arm of `bin/ocelli.sh gate`. The already-running path suite compares both lists with the files on disk, so adding an unregistered suite fails. The browser test inside `cold_start_test.mjs` is opted into with `OCELLI_BENCH_BROWSER=1` |
| `ci/bench-baseline.json` | tracked, the recorded measurement per subject per host class |
| `scripts/bench_check.py` | the `bench` gate |
| `tools/bench/out/` | ignored. One run's record and the page it served |

## Fusion timing

F-254 specifies `viewer.fusion_first_frame` and
`viewer.fusion_opacity_step` for a fixed synthetic paired volume on
independently observed release WebGPU and WebGL2 configurations. The
registered runners start at a fusion worker post after both local
16-bit residencies are prepared. The matching page-applied reply ends the
span. The first-frame median uses five fresh pages. Opacity timing uses
twelve serial changes on each of five fresh pages after warming the
plane. Run each GPU tier independently with `OCELLI_F254_TIER=A` or
`OCELLI_F254_TIER=B`. Refused and wrong-tier attempts stay visible and
produce no qualified median. Equipped measurements remain open. The
functional browser gate defaults to the forced CPU refusal fixture and
uses the same tier option for an equipped local run.

## The subject registry, and why the rows exist before the subjects do

`tools/bench/subjects.json` carries one row per baseline subject. The explicit
two-viewer mode beside it is defined by `tools/bench/comparison.json`. Each names the story that gives it a subject, the specification
sections that define it, and **where the measurement starts and stops, in
words**.

The definition is fixed now, from the specification, for every row including the
ones with no subject. That is the part that stops a rewrite later.
`interaction.window_level_drag` is defined against sections 5.1 and 5.3 as
pointer event to ring drain, so the story that lands the runner has no latitude
to redefine it as something easier to measure. `render.first_frame` is defined
against section 7 as command to first presented-frame ring event, which is not a
pixel read-back, because decision D3 forbids one and a read-back would also
measure something no user experiences.

Adding a measurement when its story lands is a data edit plus one runner file.
A new unit is also an edit to `INCREASE_MEANS`, because a unit the table does
not name fails the record test. F-216 added `frames_per_second`, which is
better when it rises, and `bytes`, which is worse when it rises. The driver
accepts subject ids as positional arguments so one command can measure a
named subset. `--subject` still limits only the entries `--accept` writes.

The driver is also guarded directly. `run_test.mjs` reaches every argument
refusal in `parseArgs` and the refusal of one pending runner. The message
requires that story to be in progress or done. `runSubjects` is the exported
production seam used by that test, with no
test wrapper or duplicate decision path. The exact-list assertion above makes
the new suite part of both executable definitions of the bench tests.

**Every `subject_story` is resolved against `docs/sprints/allocation.json`
rather than copied from a comment**, and the gate enforces that. The reason is a
mistake this repository has already made once. Comments across the tree named
**F-096** as the story that builds the boundary, and F-096 is E15.3,
"Measurement persistence and serialisation format", in S36. E16.2 is **F-101**,
in S16. The cluster is off by five, which is the signature of an F-numbering
carried over from before five stories were inserted.

**Those comments were corrected in S03, by commit `d74ad3a`, and every live one
of them now names F-101.** Six occurrences of the old number survive in the
code tree, in `bin/ocelli.sh`, `crates/ocelli-wasm/Cargo.toml`,
`scripts/bench_check.py`, `tools/bench/src/registry.mjs` and two blocks of
`tools/bench/subjects.json`. Every one of them is an account of the past error
rather than a live attribution, so correcting the number there would falsify an
accurate record. Count them rather than trusting this sentence:

```bash
grep -rn F-096 bin/ ci/ crates/ scripts/ tools/ .githooks/
```

`docs/sprints/AS_BUILT.md` keeps its own instances for the same reason, since
it is append-only history and no story edits it. What this
story does instead is make the class of mistake unrepeatable in the registry: a
`subject_story` that names no real F-ID fails the gate, and one that names the
wrong real F-ID is why the rows carry a definition and a specification citation
beside the story number rather than the number alone.

## The four states, and the one that throws

| State | Meaning |
|-------|---------|
| `measured` | a runner exists, it ran, and the record carries a number and a host class |
| `unavailable` | there is no number, and the record says why. When a story blocks the subject the record names that F-ID |
| `incomparable` | a number exists and the recorded baseline was taken on a different host class or with a different instrument, so no comparison is made |
| refused | a number for a pending, archived or superseded subject. Not a state, an exception, and the gate refuses the tracked half of the same mistake |

`unavailable` carries a reason as well as a state. `no_subject` names the
blocking story. `no_runner` means the subject exists and the runner file is
absent. `runner_failed` carries the failure rather than swallowing it.

**A missing runner fails the gate when the row names no story, and when the
story is done.** An in-progress story may still lack a runner. A pending,
archived or superseded story must not have one. The refusing branch is
`check_runners` in `scripts/bench_check.py`.

`docs/sprints/allocation.json`'s note on F-006 is "Numbers feed the P0 kill
criteria". Exactly two stories carry that marker, F-027 and F-028. Both are
codec questions and both are about decode. First frame and interaction latency
feed no kill criterion this repository has written down.

## The cold-start measurement

**`wasm.cold_start`, 2.3 ms**, recorded on 2026-09-05 with a 25 per cent
tolerance. `ci/bench-baseline.json` carries the figure, the host class, the
instrument versions, the artefact's digest and the reasoning for both the value
and the tolerance.

Appendix A gate A4 has two halves. The size half is recorded in
`ci/wasm-size-budget.json` at 2,151,196 bytes, the F-050 measurement of the
release module. F-039 measured 1,999,061 bytes when the module first reached
wgpu and Naga. **The cold-start half is the 2.3 ms
figure above, and that figure is the F-006 measurement.** Cold start was not
remeasured after F-039 or F-050. 2.3 ms is not a measurement of the current module.

**It is not an answer to gate A4 and must not be read as one.** A4 estimates
3 to 8 MB uncompressed with Naga dominating, and it also names cold start.
The F-039 release module that this measurement names exported six functions
and contains Naga. The functions the release module exports are listed in `docs/lld/build-targets.md`.
**A4 stays open.** The 2.3 ms figure remains the F-006 regression baseline
until a later story measures cold start on this module.

F-111 is not that measurement. `startupArtifact` names
`pkg/ocelli_wasm_bg.wasm` for a render load and
`pkg-decode/ocelli_wasm_bg.wasm` for a decode load. `summariseColdStart`
adds the five phases only when the profile is `release`.
`summariseFirstFrame` returns the caller interval only for that same
profile. Neither function reads this baseline. Gate A4 stays open.

### How it is taken

Release profile only. HLD section 15.2's `opt-level = "z"`, fat LTO,
`codegen-units = 1`, `panic = "abort"` and `strip = true` apply to release, so a
dev-profile cold start is a different number rather than a smaller one. The
runner builds the artefact through `bin/ocelli.sh wasm`, which is the same
command the size gate uses, and `--accept` refuses `--no-build` so a baseline
can never be recorded against whatever happened to be lying in `pkg/`.

Five phases are timed separately, because a total on its own hides which half
moved: the wasm-pack glue's module script, the fetch of `ocelli_wasm_bg.wasm`,
`WebAssembly.compile`, `initSync`, and the first `ocelli_version()` call. A
module that grew would move `compile`. A module that gained an import would move
`instantiate`.

Sixteen iterations, each in a **freshly launched Chromium**, with the first
discarded. A fresh browser and not a fresh page: a compiled WebAssembly module
is cached by the browser process, so a second page would report a compile phase
that measured a cache lookup. Sixteen is measured rather than chosen: at six,
the median swung between 2.2 and 2.9 ms across ten consecutive runs, and at
sixteen it sat between 2.3 and 2.5 ms across eleven, on a machine carrying a load
average near six. The whole subject costs about two seconds either way.

**That calibration is recorded in two places and they disagree**, which the S03
review's fourth pass found. The paragraph above and the comment beside
`ITERATIONS` in `tools/bench/src/runners/wasm_cold_start.mjs` both say eleven
runs between 2.3 and 2.5 ms. `ci/bench-baseline.json`'s
`tolerance_provenance` said fifteen runs between 2.2 and 2.5 ms. Neither can be
recovered after the fact, so the disagreement is recorded in that field rather
than resolved by preference, and the recorded 25 per cent tolerance covers
either. The next story to re-baseline this subject takes its own calibration
and replaces both accounts with one.

### What it does not measure, stated plainly

A user's real cold start. The artefact is served from loopback, so the fetch
phase is a lower bound and nothing else, and the discarded warm-up means the
figure is taken with the artefact already in the operating system's page cache.
The record says both, in `detail.not_measured`.

## The first frame-decode measurement

**`decode.frame`, 0.0849 ms**, recorded on 2026-09-10 with a 30 per cent
tolerance. The runner measures one release `Decoder::decode` call through the
twelve-bit JPEG Extended `.51` adapter over the deterministic 96 by 64
synthetic corpus frame. It excludes process startup, fixture setup, decoder
construction, and caller output allocation. Dependency allocations that occur
inside `decode` remain inside the measurement boundary.

The Rust executable performs one warm-up decode, then times 31 individual
calls with `std::time::Instant` and reports their median. It rounds durations
to 0.0001 ms, which is below the observed run-to-run spread. `black_box` keeps
the source, frame description, and output observable. The record includes an
output checksum and the transfer syntax, rows, columns, bits stored, release
profile, and observed range.

The tolerance is derived from fifteen consecutive calibration runs on the
recording host. Their medians ranged from 0.0698 to 0.0891 ms, about 24 per
cent across the range. Thirty per cent covers that measured spread with
headroom. It is a regression baseline rather than a performance target.

## JPEG XL reconstruction release workload

F-259's supplemental native example measures the same pinned 64 by 96 RGB
and 288 by 512 monochrome JPEG Baseline and JPEG XL JPEG Recompression
pairs used in the browser controls. It verifies each encoded fixture digest
and compares the complete decoded bytes of each pair before reporting.

```sh
bin/ocelli.sh cargo run --locked --release -p ocelli-codec --example decode_jpegxl_recompression
```

The command emits JSON with 31 individual decode durations, median duration
and the input and output digests for each case. There is one unmeasured
warm-up per case. The clock covers one call to the production registry
decoder. Fixture validation, decoder lookup, output allocation and sample
comparison stay outside it. The example adds no standing subject or
threshold. Use separate native and built WASM resource controls to record
peak live allocations.

## Stack view cine and memory, F-301

Two subjects, `stack_view.cine_rate` and `stack_view.worker_memory`, carry
F-301's AC24 and AC25. Their driver is `node packages/core/browser/stack.mjs
--cine` and `--memory`. `--cine` runs two 512 by 512 CSS views at ratio 2
on one pool of 2 decode workers, 100 synthetic 512 by 512 CT frames and 100
synthetic 128 by 128 PT frames, in four runs: both views on the CT series
and one on each, each resident and cold with `prefetch` of the next four
indices. It paces `show` on a 1000/30 ms due time at each animation frame,
and prints per view the shows resolved in a 10 s window after a 1 s
warm-up, the 50th and 95th percentile show-to-resolution latency and the
long tasks over 50 ms. `--memory` reads every `cache.pressure` event on the
host and checks `used` against a 131,072-byte budget, eight 64 by 64
frames. For the memory half of AC25 the page starts the render worker
through the view's `renderWorker` option and posts it `status`. The reply's
`memoryBytes` is the render module's `memory.buffer.byteLength`, read after
show 100 and after show 200, and the growth must be at most one frame's
16,384 bytes.

Record these subjects on equipped macOS or Linux with approved Chrome stable
and a foreground window. Leave the existing baseline on its recorded host
class and record Linux figures against the Linux host class. Headless
diagnostics carry no figure.

With the [equipped settings](../../.claude/WORKFLOW.md#equipped-viewer-verification)
exported, run the three measurements from the repository root.

```bash
bin/ocelli.sh bench --compare stack_view.cine_rate stack_view.worker_memory stack_view.overlay_skew
```

A Linux run without a matching baseline reports `incomparable`. Keep its
raw observation for review before accepting the first Linux baseline.

The runners `stack_view_cine_rate.mjs`, `stack_view_worker_memory.mjs` and
`stack_view_overlay_skew.mjs`, the last for F-305 AC6's
`stack_view.overlay_skew`, share `tools/bench/src/stack_view_driver.mjs` and
wrap the driver rather than copying it. With `OCELLI_STACK_JSON=1` the driver
adds one `OCELLI_STACK_JSON` line per mode, and with `OCELLI_STACK_HEADED=1`
it launches a headed browser. Unset, it prints and does what it did before.
`run` refuses with `REFUSED` on an unqualified host, on a row whose tiers
are not exactly C, and on a served module carrying a `name` section,
which a debug build keeps and the release strip removes. Linux requires
`OCELLI_F262_EQUIPPED=1` and the approved `OCELLI_F262_CHROME_VERSION`.
The runner checks the host and tier before building the two modules and
`@ocelli/core`. It checks the modules before launching Chrome stable in a
headed window, then checks that Chrome reports the approved version. The
cine figure is the lowest per-view median of three driver runs. A loss of visibility or focus,
a non-resident timed show in a resident run, or a cold run that starts with
cached frames or fails to fetch each index exactly once per view refuses
the observation. The memory figure is the largest cache `used`, with the render worker's
growth in the detail, since a growth of zero cannot carry a fractional
tolerance. The overlay figure is the largest absolute offset during the
drag, the larger of the largest lead and the largest lag, since the settled
offset is usually 0 and so cannot be a baseline. The settled offset is in
the detail. The driver requests the settled screenshot at 100 ms after
the last `onView` and confirms that callback remained the last over 300 ms.
A request outside the first 60 Hz frame at the 100 ms deadline invalidates
the sample. A settled offset over one device pixel fails F-305 AC6.
`node tools/bench/src/runners/<runner>.mjs
--diagnostic` runs the driver once headless on any host and returns
`figure: null`.

### Profiling and the application comparison, F-322

Use the same equipped variables as above with release modules. Run the
following commands separately and keep the browser in front. Choose a
fresh output directory for each trial batch.

```bash
OCELLI_STACK_HEADED=1 OCELLI_STACK_PROFILE=1 node packages/core/browser/stack.mjs --cine
node tools/bench/src/stack_trial.mjs --app ../dicom-tools-s53-trial --out target/f322/before
node tools/bench/src/build_stack_trial.mjs ../dicom-tools-s53-trial target/f322/build
node tools/bench/src/stack_trial.mjs --app ../dicom-tools-s53-trial --out target/f322/single --candidate target/f322/build/app_dist --single --matched
node tools/bench/src/stack_trial.mjs --app ../dicom-tools-s53-trial --out target/f322/single-native --candidate target/f322/build/app_dist --single
node tools/bench/src/stack_trial.mjs --app ../dicom-tools-s53-trial --out target/f322/after --candidate target/f322/build/app_dist --baseline target/f322/before
node tools/bench/src/stack_trial.mjs --app ../dicom-tools-s53-trial --out target/f322/matched --candidate target/f322/build/app_dist --baseline target/f322/before --matched
```

For a repeatable cycle, run from the checkout root with the same equipped
settings. The short cycle tests the raster, session, workers and instrument,
builds the trial and measures single images at equal resolution. The full
cycle also tests the native resolution, paired playback and packaged viewer.
Pass the two original playback directories in DPR 1 then DPR 2 order.
Choose a new output directory for each run.

```bash
bash tools/bench/stack-cycle.sh ../dicom-tools-s53-trial target/step single
bash tools/bench/stack-cycle.sh ../dicom-tools-s53-trial target/repeat full target/original1 target/original2
```

Each cycle writes command lines, exit codes, logs, raw observations and
`summary.csv`. The CSV reports medians of three runs, available CPU sample
counts and totals for indicators and skips. The playback cost covers both
panels and both windows together. Rows with a false
census are diagnostic. The short cycle cannot qualify playback.

For an original DPR 1 playback batch, use the first trial command
with --matched and another output directory. The --single runs rotate
the three builds through first, second and third position. Each begins
in a fresh browser context. Only the opening slice may load before Next.
Next must fetch one more file and Previous none. No cine timer is active.
Measure navigation and button clicks through presentation in the page,
then allow 250 ms for follow-up work before sampling Chrome processes.
The CPU and RSS samples include these intervals. The opening sample
starts on a blank tab. CPU time has coarse resolution on short actions.

The diagnostic profile times the generated release glue in memory.
Each F322 line reports milliseconds for the draw, for building the transient
`Uint8ClampedArray` view and `ImageData` over the presented bytes, and for
putImageData.
The first includes draw setup. F322-resident lines time show_resident
separately. Profiling refuses the scored JSON mode.

The Linux trial serves the checked-in Study page at dicom-tools revision
966ff9d8 on loopback. It uses the synthetic CT and PT generators shared
with the packaged driver. The original Ocelli app can fail the cold
census and rate checks. Keep its raw records for comparison even when
the command exits 1. Build the candidate from a fresh archive
of the same frontend. Replace just the three local Ocelli tarball digests
in that copy before npm ci. The reference always uses the checked-in
app and its vendored Cornerstone 2.6.1, including in candidate runs.
Split runs at 30 fps with four-frame prefetch. The two 512 CSS
pixel square panels at DPR 2 have 1024 square device buffers on Ocelli
and 512 square buffers on the incumbent. Use --matched for direct speed
comparisons at DPR 1 with both device buffers exactly 512 square. Both
modes check window, inversion and exact forward and inverse CSS positions
at five image landmarks per panel, including the first pixel centre.
Stop returns each view to slice zero before sampling. The baseline option
checks the source digest, pinned app, browser and vendor. It requires
identical RGBA hashes at the original backing size for each engine.
Matched runs also count pixels differing from Cornerstone in any RGBA
channel and record the maximum absolute channel difference. This is a
measurement only. The oracle keeps its existing pixel rules.

For Ocelli the page timestamps the worker show or request and the matching
successful resident or new presentation. For the incumbent it observes
loadAndCacheImage and the rendered event for that image on that viewport.
A second interval starts at the shared index advance in cine.tsx, observed
when it arms the next 30 Hz timeout. This includes joining any in-flight
prefetch. Require the index to match the step on both renderers. Both
the worker and shared step p95 medians must meet the 33.4 ms bound.
The trial counts completions in each ten-second window after one second of
warmup. The first window starts from a new context. Keep its fetch counts
separate even if completing the first traversal takes longer. The second
window follows a complete traversal and requires no further fetches.
A DOM observer counts additions of image-loading and slice-loading
during playback, including warmup. These are element insertions, not
composited screen frames. The p95 completion gap measures smoothness
separately from latency.

Raw observations include both panels, CPU seconds from Chrome process
counters and endpoint Linux RSS in KiB. CPU covers the full playback
interval including warmup and any extra traversal. A changed process
inventory leaves CPU unavailable. RSS can count shared mappings twice.
Neither replaces the worker memory test.

### S53.1 measurements

The equipped host ran Pop!_OS 24.04, Intel Core i7-4770, Quadro P400
and foreground Chrome 159.0.8154.58. Synthetic CT uses 512 square frames
and PT uses 128 square frames. Each series has 100 frames. The original
packaged build at 82081338 spent 127.55 to 132.65 ms before the retained
copy across the four workload medians, 0.5 ms in the copy and 0.5 to
0.6 ms in the blit. The trial used dicom-tools 966ff9d8 with checked-in
frontend tree 8f913a07 and Cornerstone 2.6.1 SHA-256
`a694f5b35b8ddddc5e8e535f45fdf7b752eefb3f10b5b8069605073302c582b2`.

The packaged viewer at DPR 2 measured the following medians of three
runs. Each cell gives **count / p50 ms / p95 ms** per ten seconds.
Original cold counts failed the full fetch census and are diagnostic.

| Package | Series | Cache | Left | Right |
|---|---|---|---|---|
| Original | CT/CT | resident | 66 / 132.8 / 154.1 | 67 / 132.2 / 154.5 |
| Original | CT/CT | cold | 63 / 139.3 / 162.8 | 63 / 142.0 / 160.8 |
| Original | CT/PT | resident | 64 / 134.1 / 153.4 | 69 / 125.1 / 147.9 |
| Original | CT/PT | cold | 63 / 136.6 / 156.8 | 66 / 133.7 / 146.8 |
| Candidate | CT/CT | resident | 300 / 11.5 / 19.5 | 299 / 11.5 / 19.2 |
| Candidate | CT/CT | cold | 300 / 10.4 / 18.2 | 300 / 10.2 / 18.9 |
| Candidate | CT/PT | resident | 299 / 12.3 / 19.0 | 300 / 4.1 / 5.8 |
| Candidate | CT/PT | cold | 300 / 11.0 / 17.7 | 300 / 3.9 / 5.6 |

The separate pressure workload peaked at its 131072 byte cache budget.
Worker linear memory was 2031616 bytes at both 100 and 200 shows.
Overlay skew reached 6.32 device pixels during drag and zero after settle.

Each app cell gives **count / p50 / p95 / shared step p95 / gap p95**.
All times are milliseconds. Each number is the median of three runs.
Divide the ten-second count by ten for fps. Original Ocelli cold rows are diagnostic only.
At DPR 2 they missed 51 to 57 of 200 files in the first window. At
DPR 1 two repetitions per pairing fetched some files more than once. The candidate fetched every file exactly once.
Each legacy row uses the original checked-in app.

| App and setting | Engine | Series | Cache | Left | Right |
|---|---|---|---|---|---|
| original at DPR 1 | legacy | CT/CT | cold | 301 / 11.1 / 16.3 / 18.8 / 35.9 | 301 / 12.4 / 18.6 / 21.2 / 37.6 |
| original at DPR 1 | legacy | CT/CT | resident | 300 / 14.0 / 16.8 / 19.4 / 35.5 | 300 / 15.6 / 19.5 / 22.4 / 36.9 |
| original at DPR 1 | legacy | CT/PT | cold | 301 / 10.9 / 16.6 / 19.3 / 37.3 | 301 / 11.1 / 16.7 / 19.7 / 37.4 |
| original at DPR 1 | legacy | CT/PT | resident | 300 / 13.1 / 16.6 / 19.2 / 36.9 | 300 / 13.4 / 16.9 / 19.6 / 36.9 |
| original at DPR 1 | ocelli | CT/CT | cold refused | 205 / 42.4 / 62.9 / 64.9 / 65.5 | 204 / 37.8 / 52.0 / 54.6 / 66.8 |
| original at DPR 1 | ocelli | CT/CT | resident | 242 / 36.3 / 48.1 / 49.6 / 52.6 | 242 / 36.7 / 49.5 / 51.0 / 51.8 |
| original at DPR 1 | ocelli | CT/PT | cold refused | 222 / 40.1 / 55.7 / 57.9 / 57.9 | 221 / 13.6 / 21.7 / 23.4 / 58.4 |
| original at DPR 1 | ocelli | CT/PT | resident | 252 / 36.5 / 45.1 / 46.9 / 47.1 | 251 / 13.3 / 22.0 / 23.6 / 47.0 |
| candidate at DPR 1 | legacy | CT/CT | cold | 301 / 11.7 / 16.6 / 19.2 / 36.5 | 301 / 13.4 / 18.8 / 21.8 / 37.2 |
| candidate at DPR 1 | legacy | CT/CT | resident | 301 / 10.4 / 16.5 / 19.2 / 36.0 | 301 / 12.9 / 18.7 / 22.0 / 37.3 |
| candidate at DPR 1 | legacy | CT/PT | cold | 301 / 14.1 / 16.6 / 19.2 / 36.2 | 301 / 14.0 / 16.9 / 19.6 / 36.3 |
| candidate at DPR 1 | legacy | CT/PT | resident | 301 / 10.3 / 16.3 / 18.7 / 37.0 | 301 / 10.6 / 16.5 / 18.9 / 37.1 |
| candidate at DPR 1 | ocelli | CT/CT | cold | 300 / 8.1 / 14.6 / 17.4 / 39.9 | 300 / 8.4 / 14.3 / 17.1 / 40.0 |
| candidate at DPR 1 | ocelli | CT/CT | resident | 300 / 9.2 / 15.4 / 18.5 / 39.8 | 300 / 9.2 / 15.0 / 18.0 / 40.1 |
| candidate at DPR 1 | ocelli | CT/PT | cold | 301 / 8.5 / 13.6 / 16.9 / 38.5 | 301 / 2.5 / 4.1 / 7.6 / 36.1 |
| candidate at DPR 1 | ocelli | CT/PT | resident | 301 / 9.2 / 13.9 / 16.9 / 38.7 | 300 / 2.7 / 4.3 / 7.5 / 36.0 |
| original app at DPR 2 | legacy | CT/CT | cold | 300 / 13.9 / 17.1 / 19.7 / 36.4 | 300 / 15.2 / 18.8 / 21.6 / 37.3 |
| original app at DPR 2 | legacy | CT/CT | resident | 300 / 11.6 / 17.1 / 19.5 / 36.3 | 300 / 13.2 / 19.7 / 22.4 / 37.4 |
| original app at DPR 2 | legacy | CT/PT | cold | 300 / 13.1 / 16.5 / 19.3 / 37.0 | 300 / 13.2 / 16.7 / 19.6 / 37.1 |
| original app at DPR 2 | legacy | CT/PT | resident | 300 / 14.7 / 17.0 / 19.6 / 36.1 | 300 / 15.0 / 17.4 / 20.0 / 36.0 |
| original app at DPR 2 | ocelli | CT/CT | cold refused | 65 / 147.5 / 164.2 / 167.2 / 180.6 | 65 / 141.2 / 164.8 / 167.6 / 180.5 |
| original app at DPR 2 | ocelli | CT/CT | resident | 69 / 137.1 / 154.6 / 156.3 / 164.4 | 69 / 136.3 / 155.1 / 157.7 / 165.9 |
| original app at DPR 2 | ocelli | CT/PT | cold refused | 65 / 150.3 / 169.0 / 171.2 / 171.4 | 64 / 54.2 / 68.2 / 70.7 / 172.9 |
| original app at DPR 2 | ocelli | CT/PT | resident | 71 / 134.4 / 158.0 / 159.6 / 160.4 | 72 / 51.1 / 74.0 / 75.8 / 160.3 |
| candidate at DPR 2 | legacy | CT/CT | cold | 301 / 9.0 / 16.4 / 18.6 / 35.9 | 301 / 11.0 / 18.5 / 21.2 / 36.8 |
| candidate at DPR 2 | legacy | CT/CT | resident | 300 / 14.7 / 17.2 / 19.6 / 35.5 | 300 / 16.3 / 20.0 / 22.9 / 36.7 |
| candidate at DPR 2 | legacy | CT/PT | cold | 301 / 13.5 / 16.7 / 19.5 / 36.6 | 301 / 13.7 / 17.0 / 19.9 / 36.6 |
| candidate at DPR 2 | legacy | CT/PT | resident | 300 / 14.8 / 17.0 / 19.5 / 36.5 | 300 / 15.0 / 17.3 / 20.0 / 36.8 |
| candidate at DPR 2 | ocelli | CT/CT | cold | 301 / 9.6 / 16.4 / 18.8 / 39.8 | 301 / 9.6 / 16.2 / 18.6 / 39.4 |
| candidate at DPR 2 | ocelli | CT/CT | resident | 301 / 10.6 / 17.0 / 19.9 / 40.1 | 301 / 10.5 / 16.5 / 19.0 / 40.2 |
| candidate at DPR 2 | ocelli | CT/PT | cold | 301 / 9.6 / 15.0 / 18.2 / 38.4 | 301 / 3.9 / 6.4 / 9.7 / 36.1 |
| candidate at DPR 2 | ocelli | CT/PT | resident | 300 / 10.4 / 16.1 / 18.6 / 38.9 | 300 / 4.2 / 6.3 / 9.4 / 36.2 |

At equal resolution Ocelli reduced median and p95 latency in every view
and case. Cornerstone had more regular CT frame spacing. Neither skipped
a slice in the scored candidate batches. Neither engine inserted a loading indicator in the
24 candidate-batch trials across both resolutions. One separate replay of the original Ocelli app inserted the
image overlay 352 times across the CT pair and 179 times across CT/PT.
The 120 ms loading delay was unchanged.

All ten opening-image landmarks per pair matched Cornerstone in both
directions. Window and inversion also matched on both panels.
At DPR 1 the opening images differed from legacy at 25920 CT pixels
and 1600 PT pixels with maximum channel difference 1 of 255. At DPR 2
both Ocelli opening images matched their pre-change RGBA hashes on
every repetition, as they also did at DPR 1.

CPU time includes all Chrome processes and divides the total by completed
presentations on both panels combined during playback. The tables use
medians of available samples. One original legacy CT/PT run had a changed
process inventory. Final RSS sums the process snapshots after playback.
Both metrics fell short of Cornerstone at equal resolution.

| App and setting | Engine | Series | CPU ms per presentation | CPU samples | Final RSS MiB |
|---|---|---|---|---|---|
| original at DPR 1 | legacy | CT/CT | 14.7 | 3 | 1463 |
| original at DPR 1 | legacy | CT/PT | 15.4 | 3 | 1328 |
| original at DPR 1 | ocelli | CT/CT | 51.8 | 3 | 1564 |
| original at DPR 1 | ocelli | CT/PT | 37.4 | 3 | 1474 |
| candidate at DPR 1 | legacy | CT/CT | 15.0 | 3 | 1461 |
| candidate at DPR 1 | legacy | CT/PT | 15.4 | 3 | 1326 |
| candidate at DPR 1 | ocelli | CT/CT | 24.1 | 3 | 1592 |
| candidate at DPR 1 | ocelli | CT/PT | 21.2 | 3 | 1485 |
| original app at DPR 2 | legacy | CT/CT | 14.6 | 3 | 1467 |
| original app at DPR 2 | legacy | CT/PT | 15.2 | 2 | 1332 |
| original app at DPR 2 | ocelli | CT/CT | 174.3 | 3 | 1619 |
| original app at DPR 2 | ocelli | CT/PT | 121.6 | 3 | 1497 |
| candidate at DPR 2 | legacy | CT/CT | 15.0 | 3 | 1467 |
| candidate at DPR 2 | legacy | CT/PT | 15.6 | 3 | 1331 |
| candidate at DPR 2 | ocelli | CT/CT | 25.5 | 3 | 1628 |
| candidate at DPR 2 | ocelli | CT/PT | 22.6 | 3 | 1532 |

#### Loading one image

For a single panel each cell gives **elapsed ms / renderer request ms /
CPU ms / RSS MiB / RSS change MiB**. The opening elapsed time includes
Study startup from navigation. Next and Previous start at the click.
Each CPU value is total Chrome process time for the action and its
settling interval. The change in RSS is relative to the preceding sample.
Values in parentheses give the available CPU sample count if fewer than
three. These are medians of three trials, without a p95 claim.

| DPR | Series | Build | Opening slice | Next, uncached | Previous, cached |
|---|---|---|---|---|---|
| 1 | CT | before | 450.9 / 117.4 / 1170 / 1064 / 135 | 99.3 / 90.6 / 180 / 1078 / 14 | 53.3 / 45.7 / 90 / 1078 / 0 |
| 1 | CT | after | 417.4 / 76.9 / 1100 / 1061 / 134 | 27.4 / 21.1 / 80 / 1067 / 5 | 25.5 / 20.9 / 90 / 1068 / 1 |
| 1 | CT | legacy | 368.4 / 60.8 / 850 / 1028 / 100 | 32.8 / 21.4 / 130 / 1032 / 5 | 12.9 / 5.4 / 100 / 1032 / 0 |
| 1 | PT | before | 439.0 / 94.6 / 1120 / 1054 / 125 | 88.1 / 82.5 / 160 / 1062 / 8 | 54.0 / 49.1 / 100 / 1060 / 0 |
| 1 | PT | after | 383.9 / 44.3 / 1010 / 1052 / 125 | 17.5 / 8.8 / 70 / 1053 / 1 | 13.6 / 7.0 / 80 / 1054 / 1 |
| 1 | PT | legacy | 355.0 / 58.4 / 840 / 1020 / 90 | 35.6 / 21.3 / 140 / 1022 / 2 | 22.2 / 12.1 / 90 / 1023 / 2 |
| 2 | CT | before | 569.0 / 238.2 / 1380 / 1075 / 150 | 201.4 / 195.0 / 280 / 1091 / 16 | 160.0 / 153.9 / 200 / 1089 / -2 |
| 2 | CT | after | 422.5 / 87.6 / 1140 / 1075 / 147 | 30.7 / 23.4 / 80 / 1081 / 6 | 33.5 / 26.6 / 120 / 1081 / 1 |
| 2 | CT | legacy | 344.8 / 60.8 / 820 / 1026 / 100 | 39.7 / 24.0 / 120 / 1030 / 4 | 22.5 / 13.5 / 110 / 1031 / 1 |
| 2 | PT | before | 551.4 / 209.6 / 1350 / 1067 / 138 | 173.0 / 164.7 / 270 / 1076 / 9 | 148.7 / 142.9 / 200 / 1075 / -1 |
| 2 | PT | after | 390.3 / 49.2 / 1070 / 1066 / 139 | 14.9 / 8.7 / 60 / 1067 / 1 | 14.9 / 8.4 / 70 / 1068 / 0 |
| 2 | PT | legacy | 344.6 / 54.5 / 850 / 1020 / 92 | 34.4 / 20.6 / 110 / 1021 / 2 | 23.2 / 15.2 / 120 / 1023 / 2 |

Four short cycles isolated a change to reading committed samples in
four-byte words. Narrowing the lookup index separately gave inconsistent
results and was removed. With just the word reader, uncached CT Next took
25.5 and 24.9 ms in the two short reruns and 27.4 ms in the full run,
against 30.7 ms before the follow-up. These are separate batches.

The earlier candidate started a second decoder on the first step to a
new URL. At DPR 1 Next took 74.6 ms on CT and 59.8 ms on PT in that
batch. Serial steps now prefer the decoder of the displayed frame when
idle for this view. The two workers can still prefetch in parallel.
The single-view test checks backing and CSS size at each presentation,
then compares the settled window, inversion and five landmarks with
the same Cornerstone build for each action.

### F-325 matched batch, 2026-12-16

The equipped host ran the 2026-12-16 matched batch at load threshold 0.9. The
three Ocelli trees were the pre-promotion startup build, the promoted `final-a`
tree and the onepost `final-b` tree, with the legacy trial, Cornerstone 2.6.1
at dicom-tools 966ff9d8, as the reference. The batch ran both DPRs, `--matched`
for DPR 1 and without it for DPR 2. These rows are the batch record in
`/data/projects/ocelli/.claude/scratch/F-322-progress.md` section "2026-12-16
13:46".

CPU ms per image, playback:

| DPR | Series | Startup | final-a | Legacy |
|---|---:|---:|---:|---:|
| 1 | CT/CT | 32.72 | 27.77 | 19.6 to 20.1 |
| 1 | CT/PT | 32.16 | 27.21 | 20.1 |
| 2 | CT/CT | 36.64 | 34.14 | 19.7 |
| 2 | CT/PT | 35.46 | 33.26 | 20.0 to 20.8 |

RSS at DPR 1 fell from 1617 to 1562 MiB on CT/CT and from 1511 to 1395 MiB on
CT/PT, against 1483 and 1348 MiB for the legacy trial. `final-a`'s DPR 1 p95 was
6.5 ms against 18.6 ms for the legacy trial, its step p95 was 12.1 to 13.1 ms
against 21.2 to 22.4 ms, and its next-image CT time was 17.1 ms against 30.8 ms.
Every run held 30 fps with zero skipped and the full fetch census true.

The onepost candidate `final-b` measured 28.00 against 27.77 ms per image at
DPR 1 CT/CT and 34.05 against 34.14 at DPR 2, within noise, so it was dropped
and F-325 takes `final-a`. The runner keeps the rows a failed cine check judged
(`7b891e61`) in the `--out` directory, which the batch points at an ignored
directory, and still fails the run, so a failure can be read afterwards without
becoming a passed row.

## Timing is taken outside production code

The obvious wasm implementation is a `#[wasm_bindgen] pub fn bench_mark()` in
`ocelli-wasm`. It is refused.

- A timing export in `ocelli-wasm` adds a boundary function that exists for the
  harness and ships to every user, and F-101 (E16.2) owns what the boundary
  exports.
- A timestamp inside `Decoder::decode` would alter every production call and
  make the subject measure an instrumented implementation.

The browser half times with `performance.now()` from the page, outside the
module. The native decode half uses `Instant` in a release-only Cargo example,
outside the library. Neither timer changes production code or crosses a
product boundary.

### The rounding decision

`performance.now()` in this Chromium is quantised to 0.1 ms, so every reading is
a multiple of 0.1. Subtracting two of them in binary floating point turns 2.2
into 2.2000000029802322, and recording that would claim thirteen digits of
precision the clock does not have. Every duration is rounded to four decimal
places, which is a thousand times finer than the quantum and therefore cannot
move a figure across a tolerance boundary. It removes the arithmetic's artefact
and nothing else.

The native decode runner also records four decimal places in milliseconds.
Its calibration ranged over 0.0193 ms between run medians, much larger than
the 0.0001 ms recorded quantum. This avoids claiming irrelevant binary
floating-point digits without affecting its tolerance boundary.

## The host class, and why a duration needs one

A byte count is deterministic and any machine can check it. A duration belongs
to a CPU, an operating system build and a browser build. Comparing one machine's
milliseconds against another's is the numeric equivalent of the bit-exactness
claim decision D14 already refuses for pixels.

So every recorded figure carries a host class, and a comparison against a
baseline recorded under a different one is **refused** rather than made. A
harness that quietly compared across machines would report a regression on a
slower laptop and an improvement on a faster one, and both would be noise
wearing a verdict's clothes.

| Field | Why |
|-------|-----|
| `platform`, `release`, `arch` | the oracle's `run.json` already carries these three |
| `cpu_model`, `cpu_count`, `memory_bytes` | it carries none of these, and they are what a duration needs |

That is the one place this harness extends rather than reuses what F-010 built.
F-011 may read the fingerprint. It shares nothing else with F-006: a correctness
verdict and a cost verdict answer different questions and fail for different
reasons, and coupling them would let a slow machine make a pixel diff look like
a regression.

**Load average is recorded and is not part of the class.** It changes between
two runs on one machine, so putting it in the class would make every run
incomparable with every other, which is a comparison mechanism that never
compares. It is recorded because a figure taken on a loaded machine is worth less
than the same figure taken on an idle one, and a reader can only know that if the
number is there.

**The instrument is compared separately.** Node, playwright and the Chromium
build. The same machine running a different Chromium produces a different cold
start for a reason that has nothing to do with the artefact, so a mismatch there
is `incomparable` exactly as a host-class mismatch is.

## The baseline, and the tolerance

`ci/bench-baseline.json` is **a map keyed on host class from the start**, and
not a scalar. Migrating a scalar to a map later rewrites every recorded entry,
and a recorded measurement that gets rewritten stops being a measurement.

Spike gate A7.3 names the mechanism to copy: gate on regression beyond a
tolerance, "the same mechanism `ci/wasm-size-budget.json` already uses for binary
size". So the tolerance is applied **on both sides**. An unexplained improvement
fails as loudly as an unexplained regression, because during build-out the check
does not mean "you exceeded a budget", it means **"the figure moved and the move
was not declared"**, and a runner that started timing less work reads as an
improvement.

`--accept` re-baselines, and it requires `--story` and `--why`. A new tolerance
requires `--tolerance-why` of its own, because `ci/tier-thresholds.json` states
the provenance of each figure separately, saying which is measured, which is
derived and which is absent rather than guessed, and a tolerance is a derived
figure like any other.

## Where it runs, and the two mechanisms that are deliberately separate

This is deviation D-04's problem restated for durations, and it is worse than
D-04's, because a shared CI runner can execute a benchmark and produce a number
that means nothing.

**A floor gate, `bench`, that asserts the instrument and never a duration.** It
costs no GPU and no browser, it is deterministic, and it cannot be satisfied by
intention. `scripts/bench_check.py` asserts that every registry row parses, that
every `subject_story` resolves to a real F-ID, that a row naming no story has
a runner, that a done story has a runner, that a story which is not in progress
or done has neither a runner nor a baseline entry, that no runner file
exists without a registry row, that every baseline entry names a host class and a tolerance
with its provenance, and that the two harnesses' playwright pins are equal.

**The node suites carry one assertion the Python gate does not.** `INCREASE_MEANS`
in `tools/bench/src/record.mjs` and the units declared in
`tools/bench/subjects.json` are asserted to be the same set, in both directions.
Before that binding, changing a subject's unit to a word `INCREASE_MEANS` does
not know left `bin/ocelli.sh gate bench` at exit 0, because the throw fires
inside `--compare` and only on a machine that already owns a baseline for that
subject. It is the same shape as `the_recorded_bands_match_the_checked_in_file`,
a constant in source asserted equal to the checked-in file it claims to follow.

That gate then runs the guard's own negative cases and the node suites, all of them since `828037e` added `paths_test.mjs` to the arm. This sentence said five while the arm named six, which is the third stale count this file has carried about the same list, so the arm is named rather than counted here too.

**Three decisions the node suites state in prose were held by nothing until the
seventh review pass**, and all three were found by mutating the source rather
than by reading it.

- **A named story is measurable only at `in-progress` or `done`.** A row that
  names no story is measurable too. Pending, archived and superseded rows
  remain unavailable. In-progress permits a real runner and baseline during
  independent review. A done story must have a runner, and so must a row that
  names no story, so status cannot substitute for permanent evidence. Python
  and JavaScript carry the same explicit five-status table and tests.

F-026 adds `decode.transfer_syntax.jpeg2000` without replacing the standing
JPEG `decode.frame` subject. Its release runner measures one `.91` decode of
the 64 by 96 manifest-backed mono16 synthetic frame. Each timing sample covers
four consecutive production decodes and divides elapsed time by four. This
keeps the one-call unit and the same setup and allocation exclusions while
reducing scheduling noise. A temp-only interleaved experiment found that extra
warm-ups through 32 did not remove the correlated slow mode. Raising kept
samples from 31 to 63 or 127 left upper deviations of 6.94 and 7.41 per cent
over 30 repeats. Four-decode samples reduced the observed upper deviation from
8.17 to 5.71 per cent. Batches of eight and sixteen reached 5.70 and 4.67 per
cent, so four was the smallest measured batch that materially improved the
instrument.

After one unrecorded warm-cache run, the controlled calibration series of 15
consecutive production runner medians, in run order, was
`0.6808, 0.7031, 0.6732, 0.7426, 0.7361, 0.7350, 0.6962, 0.6912, 0.6860, 0.6883, 0.6878, 0.6851, 0.6819, 0.6743, 0.6876`
ms. Its median is 0.6878 ms and its range is 0.6732 to 0.7426 ms on host class
`darwin|25.5.0|arm64|Apple_M4_Max|16|51539607552`. The extremes are 2.12 per
cent below and 7.97 per cent above the median. The retained 10 per cent is the
smallest declared symmetric band that covers both extremes, with 7.88 and 2.03
percentage points of lower and upper headroom. The checked baseline retains
exactly 15 values, and its standing test proves the recorded value is their
median, the structured and documented series agree, every point is inside the
band, and the tolerance remains exactly 10 per cent.

F-270 observed 0.7986 ms on the S49 base `410a747f` and 0.7298 ms on the
integrated tip `60854fe5` on host class
`darwin|27.0.0|arm64|Apple_M4_Max|16|51539607552`. Both are release
medians over 31 samples with four decodes per sample and checksum 1563934.
The tip was measured with FSEvents and other system activity recorded and
memory pressure 1 before and after. These are AC12 observations with no
threshold.

The controlled 2026-12-04 repeat measured 0.8092 ms at `410a747f` and
0.7115 ms with the release codec from `60854fe5`, whose codec sources and
lockfile match the shipping revision `df3940be`. Both runs exited 0 and
retained 31 samples with four decodes each and checksum 1563934. The two
host samples around each run recorded memory pressure 1 and detected no
competing browser, viewer, compiler or development listener.

F-027 adds `decode.transfer_syntax.htj2k`, the P0 kill criterion's number and
the subject Appendix A gate A1 has been pointing at since F-006. Its release
runner measures one `.203` decode of the same 64 by 96 manifest-backed mono16
synthetic frame on the same four-decode normalized instrument. The irreversible
row is the one measured, because the subject's definition says the three HTJ2K
syntaxes are reported per syntax and never as one average, and a lossless and a
lossy codestream are different work.

After one unrecorded warm-cache run, the controlled calibration series of 15
consecutive production runner medians, in run order, was
`0.1697, 0.1726, 0.1715, 0.1696, 0.1622, 0.1631, 0.1685, 0.1663, 0.1697, 0.1646, 0.1692, 0.1683, 0.1677, 0.1630, 0.1726`
ms. Its median is 0.1685 ms and its range is 0.1622 to 0.1726 ms on host class
`darwin|25.5.0|arm64|Apple_M4_Max|16|51539607552`. The extremes are 3.74 per
cent below and 2.43 per cent above the median. The retained 5 per cent is the
smallest declared symmetric band that covers both extremes, with 1.26 and 2.57
percentage points of lower and upper headroom.

**That band is tighter than either other codec subject's and no protocol
changed to achieve it.** Same instrument, same fifteen-sample series, same
single discarded warm-cache run. JPEG 2000 needed 10 per cent and JPEG-LS 15,
and the three spreads together say the band is a property of the subject rather
than of the method, which is the reading a single number could not support.

F-028 adds `decode.transfer_syntax.jpegls`, the runner the subject registry had
declared and been waiting for since F-006. Its release runner measures one `.80`
decode of the same 64 by 96 manifest-backed mono16 synthetic frame, on the same
four-decode normalized instrument, so the two codec subjects differ only in the
transfer syntax. The lossless row is measured rather than the near-lossless one,
because it is the row with an encoder-independent anchor, and the two are not
averaged because they are different work.

After one unrecorded warm-cache run, the controlled calibration series of 15
consecutive production runner medians, in run order, was
`0.1297, 0.1199, 0.1152, 0.1180, 0.1178, 0.1162, 0.1114, 0.1140, 0.1132, 0.1156, 0.1156, 0.1179, 0.1188, 0.1145, 0.1124`
ms. Its median is 0.1156 ms and its range is 0.1114 to 0.1297 ms on host class
`darwin|25.5.0|arm64|Apple_M4_Max|16|51539607552`. The extremes are 3.63 per
cent below and 12.20 per cent above the median. The retained 15 per cent is the
smallest declared symmetric band that covers both extremes, with 11.37 and 2.80
percentage points of lower and upper headroom.

**That band is wider than JPEG 2000's 10 per cent and the reason is measured
rather than assumed.** This decode is about six times faster, so one discarded
warm-cache run leaves proportionally more process warm-up in the first retained
sample. Two confirmation series taken immediately afterwards under the same
protocol had first samples of 0.1323 and 0.1181 ms, each the highest value in
its own series, which is the same effect reproducing. **The protocol was not
changed to produce a tighter number**, and the recorded series is the first
controlled one taken rather than the best of the three.

**F-243 measured the patched decoder against its base**, with the same release
runner, 31 samples of four decodes after one warm-up, on one Apple M4 Max with
16 cores and 48 GiB under Darwin 27.0.0. That is not the host class the
baseline was recorded on, whose Darwin release is 25.5.0, so these figures are
compared base against tip and never against the baseline. The runner gained an
optional argument naming the corpus row, and with none it decodes the same row
and prints the same record as before, so the subject's invocation is
unchanged. Base is `aba1cb09` built from an archive of that commit with the
new runner and the two banded codestreams copied in. Three runs each,
interleaved, runner medians in ms:

| Row | Base `aba1cb09` | Tip `55cab08d` |
|-----|------|-----|
| `jpegls_lossless` | 0.1161, 0.1226, 0.1176 | 0.1219, 0.1223, 0.1222 |
| `jpegls_near_lossless` | 0.1226, 0.1184, 0.1182 | 0.1166, 0.1170, 0.1168 |
| `jpegls_banded_lossless` | 0.1163, 0.1171, 0.1155 | 0.0104, 0.0103, 0.0104 |
| `jpegls_banded_near_lossless` | 0.1253, 0.1237, 0.1235 | 0.0104, 0.0103, 0.0103 |

The middle values put the subject's own row 3.9 per cent above base on the same
host. The banded rows are about eleven times faster on the tip
because the base decoder lost synchronisation on them and decoded the rest of
the frame in regular mode, which is the defect rather than a speed-up.
`bin/ocelli.sh bench --compare` did not run, because the worktree it was tried
in has no benchmark browser installed, and on this host class it would report
incomparable. `ci/bench-baseline.json` is unedited and the comparison is owed.

A later serial four-row observation on the same Darwin 27 host is retained separately. Each base and tip command used the release runner with one warm-up followed by 31 samples of four decodes. All eight commands exited 0. The base lossless range, 0.1532 to 0.6489 ms, was broad, so these observations do not establish a stable speedup. Independent CharLS pixel checks qualify each row.

| Synthetic row | Later base ms | Later tip ms | Pixel qualification |
| --- | ---: | ---: | --- |
| lossless | 0.2581 | 0.1188 | Both exact CharLS |
| near lossless | 0.1092 | 0.1020 | Both exact CharLS, within NEAR |
| banded lossless | 0.1014 | 0.0091 | Base invalid, tip exact CharLS |
| banded near lossless | 0.1098 | 0.0089 | Base invalid, tip exact CharLS |

The two banded base times measure incorrect work. Those pixel checks do not show that the separate ramp cases or the immutable historical baseline decoded incorrectly. Eleven named current adapter, provider, runner and fixture payloads match the measured `0c327dd72326758516ec8bda41687554486311be` source byte-for-byte at current tree `0fad23dfbd206135c1dfd51d1123e04df2b79bf4`. This source binding does not prove an identical full dependency graph, compiler output, binary or current timing.

The registered comparison subsequently ran and recorded 0.1215 ms, with verdict `incomparable`. Darwin 27 differs from recorded Darwin 25.5.0, and observed Node 26.6 with null Chromium also differs from recorded Node 24.13.0 with Chromium 151. Numerical inclusion within 0.1156 plus or minus 15 percent is context, not an AC13 pass. Host labels, baseline and band are unchanged. On 2026-11-09 the operator approved a disposition permitting F-243 formal completion with this named external host and instrument gap, without reclassifying the verdict as a pass and without changing any recorded number. A matching host and instrument observation and the idle-host qualification remain owed after completion. Primary receipts and raw identities are retained under the local F-243 acceptance handoff.

Paired spike release wasm modules were 222,226 bytes with upstream defaults
and 222,166 bytes with the no-Rayon manifest patch, a 60-byte reduction.
Dependency graph absence and linked binary size are separate evidence.
The runner contract records exactly 31 kept timing samples of four decodes each
after one warm-up call. Its parser requires integer counts matching that
contract, a finite positive duration and checksum, and a finite positive
nondecreasing observed range that encloses the normalized median.
- **The comparison reads the RECORDED unit and not the run's.** Nothing built a
  run whose unit differed from its baseline's, so the two were the same value.
  The two units in the test now have opposite polarity in `INCREASE_MEANS`, so
  taking the wrong one prints a duration that rose as an improvement.
- **A figure exactly on the tolerance is inside it.** The existing case stepped
  to either side of a 0.1 tolerance and never onto it. The boundary follows the
  mechanism A7.3 names: `scripts/pin_and_size_check.py` refuses on
  `size > ceiling`, so a figure at the ceiling passes there, and a tolerance
  stated as a fraction that excluded its own value would mean a 10 per cent
  tolerance admits less than 10 per cent.

`sameInstrument` gained the fourth. It compares the UNION of both sides' keys,
and only one direction was covered: a key the run carries and the baseline does
not. The other direction is the one that happens, because the baseline is the
older record, so a baseline naming a tool this run never captured would have
compared as identical and been given a verdict. The parallel guard on
`sameHostClass` was already covered both ways.

**The fifth arrived in the ninth pass, in `backlogStatuses`.** The status-table
heading rule is `/^M\d+,/` OR a heading starting `Roadmap`, and every fixture in
`registry_test.mjs` used an `M<n>` heading, so dropping the `Roadmap` clause
left every test in the harness green while `docs/sprints/BACKLOG.md` carries
`### Roadmap, Phase 2 and Phase 3` with F-158 and F-159 under it. The rule is
duplicated in `scripts/bench_check.py` and `scripts/backlog_check.py`, and this
module's header says a rule that exists on one side only is a defect, so a
Roadmap-blocked subject would have been refused by the driver and accepted by
the gate. **The failure is loud rather than quiet**, because the driver throws
on a story it cannot resolve instead of labelling one wrongly, and that is what
caps the severity rather than what makes the clause optional. Two tests now hold
it, one asserting a Roadmap row IS read and one asserting a heading that is
neither shape is not, because a clause satisfied by reading every `### ` heading
would be no clause.

**The path rules decide whether the harness measures anything, and nothing
executed them until the S03 review's eighth pass.** `run.mjs` asks
`existsSync(runnerPath(id))` for every subject, so a `runnerBasename` that
stopped replacing dots with underscores makes that false for every subject
whose id contains a dot. A subject that exists and whose runner file is then
missed reports `unavailable / no_runner`, `failedRunners` is empty, `main`
returns 0, and `bin/ocelli.sh bench` reports success having measured nothing. `isEntryPoint` produces the same outcome one
level up, which is what its own comment describes. Both rules, and the two
shapes that break the obvious `import.meta.url === argv[1]` idiom, a path
needing percent-encoding and a path reached through a symlink, are asserted in
`tools/bench/tests/paths_test.mjs`.

The convention itself is the registry's. `subjects.json` states it in the `id`
field's documentation and `scripts/bench_check.py` applies the same rule from
Python, so it must be spelled once on the JavaScript side: `state.mjs` builds
its `no_runner` note from `runnerBasename` rather than from a second
`replaceAll(".", "_")`, because a note naming a path the gate does not look at
is the unseen runner the anti-fabrication rule is about.

**The count of bench test files is not written here, because it has moved.**
It reached five in the S03 review's fourth pass and six in the eighth, when
`paths_test.mjs` joined the arm in the same commit that added the paragraph
above. A count in prose beside a list in a shell script goes stale the next
time the list changes, and it did. The pattern `[a-z_]` cannot match a digit,
so it drops `decode_htj2k_test.mjs` and `decode_jpeg2000_test.mjs`.
`grep -o 'tools/bench/tests/[A-Za-z0-9_]*\.mjs' bin/ocelli.sh | sort -u` is
what the `bench` arm names, and `ls tools/bench/tests/*.mjs` is what exists.
Compare the two lists rather than trusting a number.

The fourth pass was `cold_start_test.mjs`.
It holds seven tests and only the last
needs a browser, but `wasm_cold_start.mjs` imported `playwright` at module
scope, so the file could not be loaded at all without a playwright install and
the whole suite sat outside the gate. `workspaceVersion`, `median`,
`atClockPrecision`, which is this story's one stated rounding decision, and
`resolveServedPath`, which refuses `/..`, `/%2e%2e/`, a malformed percent
escape and a sibling directory sharing a prefix, were watched by nothing. The
runner now takes playwright with `await import` inside `run()`, and the browser
test is opted into with `OCELLI_BENCH_BROWSER=1`, which
`npm run test:browser` in `tools/bench` sets. The gate still needs no browser.

**The page's own arithmetic joined the floor the same way, in the seventh
pass.** `tools/bench/page/app.mjs` computes the five phase durations from six
marks, and that loop was reachable only through the browser test the floor
skips, so nothing observed it. The relationship it depends on,
`PHASES.length === marks.length - 1`, was stated nowhere and asserted nowhere,
and a mark added without a phase name beside it leaves the TOTAL correct while
shifting every label onto a neighbour's duration. That defeats the reason the
five phases exist at all: a module that grew is supposed to move `compile` and
nothing else, so a misaligned label sends a reader chasing the wrong half. The
arithmetic is now `phaseTable`, exported and pure, it refuses a mark count that
does not match the phase list, and the one line needing a DOM is guarded on
`typeof document` so the module imports outside a browser. That is the same
one-line trade the runner already makes with `await import`, and the page
behaves identically because `document` is always defined in a browser.

**A comparison that is not a gate.** `bin/ocelli.sh bench` runs what it can and
writes the record. `bin/ocelli.sh bench --compare` compares against the baseline
for the matching host class and reports `incomparable` on any other machine.

The comparison is deliberately not in `--floor`, not in `--sprint` and not
required by `/verify --profile release`. A duration comparison on a machine that
did not record the baseline is either noise or a skip, and this project's rule is
that a skip is not a pass. Putting it in the floor would produce a permanently
amber gate, an amber gate is a gate that gets disabled, and disabling a gate is a
change to `.claude/WORKFLOW.md`. It would also be a named exception to the
skip rule, which would need a new deviation row for no gain.

## Two playwright installs, held equal

`tools/bench` has its own `package.json` and its own `node_modules`, pinned at
exactly the version `tools/oracle` pins, and `scripts/bench_check.py` asserts the
two are equal.

Sharing one install would couple the benchmark's story to the comparator's. Two
installs cost two pins that can drift, and a drifting browser build between them
would silently make the two harnesses report different environments, which is
exactly the kind of difference a host class exists to catch. The equality is
therefore a mechanism rather than something to remember.

## Tiers

The harness resolves no tier and requires none, **and nothing in it records
one, so no comparison is scoped by tier today.** An earlier sentence here
claimed that a tier-A baseline is never compared against a tier-B or tier-C
run, and the harness has no mechanism that could make that true.
`hostClass()` returns `platform`, `release`, `arch`, `cpu_model`, `cpu_count`
and `memory_bytes`, `sameHostClass` and `sameInstrument` compare only those,
and `acceptRecord` stores `host_class`, `instrument`, `conditions` and
`detail`. The only `tiers` field anywhere is the registry's declared
applicability list, copied into the run entry by `state.mjs` and never
compared. Check rather than trusting this paragraph:

```bash
grep -n tier ci/bench-baseline.json
```

**So this is a requirement on the story that lands the first tier-bearing
runner, and not a property of the instrument.** Adding the resolved tier to the
host class, or to a comparison key beside it, is that story's design decision,
because the runner that reports a tier is the first thing that can put one in
the record. Until then a subject measured on two tiers on one machine would be
compared as if it were one population.

`session.cpu_interactive`, `session.cpu_idle` and `cine.frame_change_rate` are
tier-C rows. `docs/spikes/A7-tier-c.md` says F-006 must measure tier C from the
start, including CPU cost per session. Idle is a separate row from interactive
because A7.3 says they answer to different people and only one is negotiable.
`docs/spikes/GATES.md` makes the two remaining A7 figures acceptance criteria
on F-X002 and F-X003. The permanent runners now use a dedicated Chromium
instance, release wasm, and a worker-owned 128 by 128 OffscreenCanvas at DPR 1.
The CPU collector sums `SystemInfo.getProcessInfo.cpuTime` deltas over every
process in that instance, divided by wall seconds. Counter rollback, invalid
values and a changed process inventory refuse the observation. Snapshot-call
midpoints define the wall interval. The result records boundary uncertainty
and workload wall time separately. This includes browser overhead, rather
than pretending to isolate Rust CPU time.

Interactive CPU dispatches DOM pointer events, batches commands on RAF and
settles after the workload. Idle schedules no drawing and checks zero changed
frames. Cine alternates two predecoded synthetic frames and verifies actual
black and white canvas pixels inside the owning worker before measurement.
The published rate divides changed frames by the duration of that cine call.
Snapshot midpoints stay the denominator of the CPU fraction only.
Pixels do not reach the shell. These fixtures do not model an incumbent
workload or establish its noise floor.

`render.first_frame`, `interaction.window_level_drag` and `interaction.scroll`
name F-101. The first starts before dispatching a fresh typed Fit and ends at
its presented event drained on a later RAF. Drag starts at an actual Playwright
pointer event. Scroll starts at a wheel event, applies Scroll to a configured
two-key stack, commits the newly selected resident frame and observes a later
ring drain. Latency reports the median after one warm-up. Tier A and B are
not measured by these runners. The instrument identity explicitly names C.
The native `presented_frame` example remains a separate diagnostic.

Release artifact reuse requires matching wasm, served-byte and source digests in ignored
`tools/bench/out/session-artifact.json`. Source identity includes transitive
workspace and vendor sources. Served identity includes wasm glue and compiled
core bytes. A default run rebuilds. Shared instrument code is under
`tools/bench/src/browser_session.mjs`, outside the registry-only runner directory. Neither a
source digest nor a local timing is a verification receipt.

CPU acceptance runners require `OCELLI_CPU_BASELINE_HOST` to name a JSON file
with `representativeGpuLess: true`, a nonempty `incumbent` description and
`host` matching every `HOST_CLASS_FIELDS` field from `hostClass(os)`. This is
operator attestation of physical-host suitability. Disabling the browser GPU
alone does not establish it. The operator has no such host available. Normal
CPU subjects therefore refuse without a number. Programmatic
`runBrowserSession(subject, { diagnostic: true })` permits local instrument
checks and explicitly sets `representativeHostAcceptance: false`. It does not
write a baseline. Collect the incumbent under the same workload and include
its noise floor before accepting any CPU budget.

Run the actual release browser controls with:

```sh
OCELLI_BENCH_BROWSER=1 node --test tools/bench/tests/run_test.mjs
```

`tier.startup_microbenchmark` is F-004's, recorded here and not reimplemented.
They are two artefacts sharing a word: F-004's runs on every production session
and returns a tier, this one is a development instrument that returns a recorded
number. Its runner invokes F-004's fill-rate instrument,
`measures_a_fill_rate_on_this_machine`, and reads the pixel rate that test
prints.

## Folder viewer measurements

F-216 measures the local series viewer. The five subjects are `viewer.open`,
`viewer.first_image`, `viewer.scroll_rate`, `viewer.window_step` and
`viewer.resident_memory`. Their definitions are in `tools/bench/subjects.json`.
F-277 adds one subject beside them, `viewer.auto_window_peak`, whose runner
measures the kernel peak resident set size difference between a no-window
decode and its windowed control at the largest admitted frame, one fresh
release process per case. The S49 release acquisition on host class
`darwin|27.0.0|arm64|Apple_M4_Max|16|51539607552` recorded these differences.

| Tree | Pair 1 | Pair 2 | Pair 3 |
| --- | ---: | ---: | ---: |
| Base `69f318b7` | 272,613,376 B | 272,629,760 B | 272,646,144 B |
| Changed `e2c0c086` | 4,177,920 B | 4,177,920 B | 4,177,920 B |

Memory pressure was 1 before and after all six changed-tree cases. With
`s = 16,384 B` and `sigma = 32,768 B`, the fixed AC2 bound is 4,243,456 B.
All changed pairs pass. The named mutant measured 71,270,400 B and is
rejected. The resolution check is 98,304 B.

For F-277 AC9, fresh release viewers at `524534a9` before the change and
`df3940be` on the shipping revision each opened with an empty cache. A
`POST /preview` of the same synthetic `pet_no_window` image produced
identical 16,384-byte grey payloads and `X-Ocelli-Auto-Window: image`.

F-203 defines two subjects beside them, `viewer.mpr_first_plane` and
`viewer.mpr_plane_step`. `viewer.mpr_first_plane` starts when the page enters
an MPR mode on a cell, the moment it posts the volume worker's first `stage`
message, so the lazy module load is inside the measured span, and ends when
the page consumes the first `facts` reply for that cell's plane.
`viewer.mpr_plane_step` starts when the page posts one `plane` message for a
one-index step and ends when the page consumes that step's matching `facts`
reply, one step per sample, the step issued only after the previous reply, so
animation-frame coalescing never folds two steps into one sample. Both are
timed with `performance.now()` in the page, the clock the page-timed rows
state, against the release wasm module, with no threshold, and the timings
are the sprint's end-of-sprint batch. Each runner generates its own
synthetic CT series with full geometry, Image Position, Image Orientation,
Pixel Spacing and one Frame of Reference UID, 128 axial slices of 256 by 256
16-bit pixels, 16,777,216 bytes assembled, well inside
`VOLUME_RESIDENCY_BYTES`, written to a temporary directory and removed, so no
corpus data lands in git. A sample is valid only when its end is the matching
`facts` reply on the tier the run resolves, the tier of the run's first
sample: a refusal status, a reply the page discards as stale and a page whose
tier differs from the run's first sample each invalidate the sample, and the
runner counts them. A headless run resolves tier C and fills only that tier's
row, and the A and B rows are filled only by a run on a host that resolves
them.

F-261 adds the opt-in paired measurement to `viewer.mpr_plane_step`.
The standing registered subject still takes one-index steps. Run the
release pair with:

```sh
node tools/bench/src/runners/viewer_mpr_plane_step.mjs --between-slices
```

The pair uses the same synthetic CT and release artefacts for both
modes. It alternates which mode goes first over five fresh page pairs.
Each page settles an initial draw and then issues 12 serial steps.
Mode 0 steps by one acquired image and mode 5 steps by half a spatial
slice. Each sample runs from the worker post to the page's consumption
of matching presented facts. Each reply must retain the warm worker,
viewport, generation, series and residency. Capture raw samples and
separate medians on an idle host, recording the resolved tier and
artefact identities. The procedure sets no elapsed-time threshold.

F-253 adds `viewer.slab_step` using the same synthetic MPR series. It holds
a 5 mm axial slab and times a one-index step from its `slab` message to the
matching `slabFacts` reply. It issues 12 serial steps on each of five fresh
pages and reports their median without a threshold. A refusal, stale reply
or tier mismatch invalidates the run and produces no figure. The functional
self-test uses three steps on one page. On tier C it reports that the
measurement does not apply.

The 2026-12-03 release batch on integrated code `60854fe5` used Chromium
151.0.7922.34 and Apple M4 Max Metal for its headed runs. The operator
authorized acquisition with the macOS FSEvents daemon active. Memory
pressure was 1 before and after the headed run.

| Subject | Tier | Median | Valid samples |
| --- | --- | ---: | ---: |
| `viewer.mpr_first_plane` | A | 10,232.1 ms | 5 |
| `viewer.mpr_plane_step` | A | 4.0 ms | 60 |
| `viewer.slab_step` | A | 13.3 ms | 60 |
| `viewer.cursor_stack_pair` | C | 3.4 ms | 40 |
| `viewer.cursor_mpr_preset` | A | 21.7 ms | 40 |

The 2026-12-04 controlled release batch on `44e8a77d` used Apple M4 Max
and Chromium 151.0.7922.34. Every host sample reported memory pressure 1
with no competing browser, viewer or build process. The headed MPR runs
resolved tier A. The stack cursor used the tier C raster in the headed
browser. Scroll and resident memory used headless Chromium.

| Subject | Result | Valid samples |
| --- | ---: | ---: |
| `viewer.mpr_first_plane` | 10,232.4 ms | 5 pages |
| `viewer.mpr_plane_step` | 4.10 ms | 60 steps |
| `viewer.slab_step` | 13.35 ms | 60 steps |
| `viewer.cursor_stack_pair` | 3.35 ms | 40 exchanges |
| `viewer.cursor_mpr_preset` | 21.45 ms | 40 exchanges |
| `viewer.scroll_rate` | 109.11 frames per second | 5 runs |
| `viewer.resident_memory` | 442,449,920 B peak RSS | 2,040 readings |

Both cursor configurations recorded zero refused, dropped or unclosed
exchanges and zero worker refusals.

On the same host, the release volume worker held a 16 MiB benchmark volume
on tier A. Its Wasm linear memory capacity was 36,896,768 B after the first
plane and 40,632,320 B at its peak across the 5, 7 and 5 mm thickness
sequence and 12 slab slice steps. The worker's memory cannot shrink during
these operations, so the last read captures its peak reserved capacity.
This figure includes all Wasm linear memory. The diagnostic did not sample
live allocations or the worker's JavaScript heap.

The F-253 follow-up ran the same subjects on release tree `bb7ad286` on
2026-12-04. Chromium 151.0.7922.34 used the Apple M4 Max Metal adapter
for the headed runs. All 77 host snapshots, including the separate
heap diagnostic, qualified at memory pressure 1.

| Subject | Result | Valid samples |
| --- | ---: | ---: |
| `viewer.mpr_first_plane` (tier A) | 10,230.1 ms | 5 pages |
| `viewer.mpr_plane_step` (tier A) | 3.90 ms | 60 steps |
| `viewer.slab_step` (tier A) | 13.40 ms | 60 steps |
| `viewer.resident_memory` | 451,788,800 B peak RSS | 2,060 readings |

The 16 MiB synthetic series produced zero plane or slab refusals or
stale replies. Peak reserved worker Wasm linear memory was 40,632,320 B
across the same thickness and slice sequence. The last sample reads the
capacity of the Wasm linear memory buffer. The reported timings are
observations.

The shared browser work lives in `tools/bench/src/viewer_work.mjs` and
`tools/bench/src/viewer_mpr_work.mjs`. Each registered runner calls one
measurement.

`viewer.scroll_rate` dispatches one ArrowDown inside each
`requestAnimationFrame` callback and counts a presented frame when the
image index the page drew changed since the previous callback. An empty
`setTimeout(16)` loop in the pinned headless Chromium stays below the 55
frame budget, so the run also reports that plain timer ceiling.

F-216 delivers `viewer.open`, `viewer.first_image`, `viewer.scroll_rate`,
`viewer.window_step` and `viewer.resident_memory`. `subject_story` on each
of those rows names F-216.

F-245 adds no subject and no timing axis. The five registered subjects keep
their definitions, runners, thresholds and bands. The F-245 plan appends a
performance acquisition procedure, and both its runs are
`bin/ocelli.sh bench viewer.open viewer.first_image viewer.window_step
viewer.scroll_rate viewer.resident_memory --compare --out` into a fresh
private directory, on the same host class and instrument, with no
`--accept` and no baseline or tolerance edit. The measured path is the
existing canonical local path only. Remote search and staging are not
measured, and no remote memory or timing claim exists. The DICOMweb workflow
is proved by `examples/folder-viewer/tests/browser/dicomweb.mjs`, which is a
correctness suite and measures nothing.

#### Controlled S49 viewer comparisons

The 2026-12-04 release acquisitions used Node 24.13.0, Playwright 1.62.1 and
Chromium 151.0.7922.34 on host class
`darwin|27.0.0|arm64|Apple_M4_Max|16|51539607552`. Each revision was built
in a separate worktree and Cargo target. The F-245 pair used identical
viewer timing source and entry point. The F-247 pair used the instrument
from its before tree on both revisions. The captured CT, DX and
`pet_no_window` fixture hashes matched within each pair. All 184 host
samples recorded normal memory pressure and detected no competing
browser, viewer or development listener. Raw runs and host captures
are retained separately.

| Subject | F-245 AC8 before `1f2809c0` | F-245 AC8 after `ac962c64` | F-247 AC19 before `6134e92e` | F-247 AC19 after `df3940be` |
| --- | ---: | ---: | ---: | ---: |
| `viewer.open` | 990 ms | 1,013 ms | 1,012 ms | 1,057 ms |
| `viewer.first_image` | 10.7 ms | 10.1 ms | 11.4 ms | 9.8 ms |
| `viewer.scroll_rate` | 108.89 fps | 109.06 fps | 109.09 fps | 109.08 fps |
| `viewer.window_step` | 2.00 ms | 2.80 ms | 2.90 ms | 0.70 ms |
| `viewer.resident_memory` | 468,910,080 B | 476,446,720 B | 449,642,496 B | 473,415,680 B |
| `viewer.colour_frame` |  |  | 2,714.14 ms | 2,935.86 ms |

All five F-245 subjects were within their existing bands on both revisions.
The F-247 comparison at `df3940be` exited 1 because window step was
70.8 percent below its existing baseline. The other four banded subjects
were within their bands. Colour increased by 8.2 percent and has no
registered baseline band. The F-247 pair spans the integrated changes
between the two revisions. It also supplies the controlled local before
and after observations for F-241 AC22.

F-246 used the same historical instrument on the required S49 base
`410a747f` and the shipping product at `df3940be`. The CT, DX and
no-window PET fixture hashes matched. Memory pressure stayed at 1 across
107 before-run host samples and 103 after-run samples. The five local
viewer subjects from the design and the additional viewer open observation
measured the following release values.

| Subject | F-246 before `410a747f` | F-246 after `df3940be` |
| --- | ---: | ---: |
| `viewer.first_image` | 11.0 ms | 9.9 ms |
| `viewer.window_step` | 2.80 ms | 0.70 ms |
| `viewer.scroll_rate` | 109.07 fps | 109.09 fps |
| `viewer.resident_memory` | 452,722,688 B | 479,281,152 B |
| `viewer.colour_frame` | 2,829.74 ms | 2,957.44 ms |
| `viewer.open`, additional | 982 ms | 1,034 ms |

The base command exited 0. The after command exited 1 because window step
moved below its existing band. The other banded subjects stayed within
their bands. Colour has no comparison band. These values reflect the
changes between the two revisions. The separate `render.first_frame`
worker session benchmark measured 7.5 ms before and 7.6 ms after on tier C.
Each controlled run used the same 128 by 128 monochrome canvas at DPR 1,
verified its release artifact receipt, kept 11 samples and exited 0.

#### F-241 AC22 release comparison

The 2026-12-04 comparison used pre-video `bcb40b67` and sprint tip
`85cfb7a5` on the F-216 host. Both revisions used identical benchmark
source, the same registered subjects, Node 24.13.0 and Playwright 1.62.1.
The five standard viewer subjects used Chromium 151.0.7922.34. The native
colour subject used four synthetic files with matching SHA-256 digests
across builds.

The approved comparison froze 1.013% before any tip timing, the maximum of
three base-only paired differences (0.604%, 0.258%, 1.013%). The separate
held-out base pair measured 0.436%. Signed differences divide tip minus base
by the mean of the two observations. The registered colour scalar is the
median held-window time for untagged RGB8.

| Pair order | Base RGB8 | Tip RGB8 | Paired difference |
| --- | ---: | ---: | ---: |
| base then tip | 2,642.86 ms | 2,909.67 ms | +9.61% |
| tip then base | 2,657.89 ms | 2,880.60 ms | +8.04% |
| base then tip | 2,699.14 ms | 2,853.34 ms | +5.55% |
| tip then base | 2,675.46 ms | 2,886.47 ms | +7.59% |
| Median | 2,666.67 ms | 2,883.54 ms | +7.82% |

The tip exceeded the frozen colour reference in all four pairs. AC22
remains open.

| Standard viewer subject | Base | Tip | Existing band at base / tip |
| --- | ---: | ---: | --- |
| `viewer.open` | 1,005 ms | 1,067 ms | within / within |
| `viewer.first_image` | 10.8 ms | 9.7 ms | within / within |
| `viewer.window_step` | 2.70 ms | 0.70 ms | within / moved |
| `viewer.scroll_rate` | 109.08 fps | 109.10 fps | within / within |
| `viewer.resident_memory` | 449,396,736 B | 457,834,496 B | within / within |

Both revisions met all five functional benchmark thresholds. Window step
improved from 2.70 ms to 0.70 ms and was below its existing range. The
1,112 qualified host samples reported normal memory pressure and no competing
browser, viewer or development listener. Both runs used the standing baseline.

The rerun on sprint revision `81a797b0` used the original pre-video build
and the same benchmark source. The held-out base pair measured 2,536.92 ms
and 2,619.90 ms, a 3.218% difference. This exceeded the frozen 1.013% band,
so the approved method stopped before comparing candidate colour timings.
The colour result remains inconclusive.

| Standard viewer subject | Base | Tip | Existing band at base / tip |
| --- | ---: | ---: | --- |
| `viewer.open` | 1,000 ms | 1,042 ms | within / within |
| `viewer.first_image` | 10.6 ms | 9.6 ms | within / within |
| `viewer.window_step` | 2.10 ms | 0.70 ms | within / moved |
| `viewer.scroll_rate` | 109.10 fps | 108.84 fps | within / within |
| `viewer.resident_memory` | 462,782,464 B | 432,668,672 B | within / within |

The tip met all five functional thresholds and again improved window step
beyond its existing band. The retained comparison used a candidate build
from the sprint checkout and the same reference benchmark source.

A separate RGB8 diagnostic used the same synthetic input and held-window
readout to bracket the opening S49 revision. The pre-video build took
2,687.18 ms. At `410a747f`, the two observations were 2,917.49 and
2,869.28 ms. The measured tip took 2,955.54 ms. The opening build already
showed most of the slowdown. These single-workload observations narrow
the history under investigation. The four paired AC22 observations
supply the acceptance result.

The synthetic Part 10 files are written under `tools/bench/out/`, which is
ignored. They are not staged.

F-227 adds one informational workload, `pet_no_window`, under
`tools/bench/out/viewer-pet-no-window/`: 267 files of 128 by 128, signed
16-bit, no window, a Rescale Slope of `0.5 + 0.125 (i mod 7)` for file `i`, and
stored 0 outside a disc of radius 50. Its first image waits for the series'
`/series-window` reply, so `viewer.first_image` reports it as
`pet_no_window_ms` and `pet_no_window_median_ms` in its detail, and
`viewer.open` reports the open of that folder the same way. Neither has a
threshold, because the operator accepted the cost of the extra decodes, and
neither moves the recorded value, which stays the CT median. F-216's CT and DX
workloads store Window Center 40, so they never ask for a series window.
`viewer.resident_memory` opens the `pet_no_window` folder three times, so the
run includes three series window rounds, and its bound carries F-277's named
term `2 * P * 4 MiB` for the series rounds' and per-image decodes' pools,
`serverRssBound`'s `SERIES_POOL_BYTES`, with the fixed constant at 16 MiB so
the total stays F-216's 528,194,192 bytes. The implementer's runs during the
story are informational only, taken on a loaded host.

The S49 release resident run on integrated code `60854fe5` and the same
host class exercised all three `pet_no_window` rounds and observed a peak
of 450,052,096 B. It reported the 528,194,192 B bound met and measured
0.92 percent above the existing F-216 baseline, within the recorded band.

F-277 AC10 uses the F-247 controlled after run at `df3940be`. It observed
a peak of 473,415,680 B and included three `pet_no_window` opens. The current
`serverRssBound` computes 528,194,192 B for the recorded 256 MiB budget,
two permits, 17,400,538-byte DX input and 8,700,000 source pixels. The
historical runner used for the controlled comparison computes the same
total for this workload. The peak was 6.16 percent above the existing
445,956,096 B resident-memory baseline, within its 12 percent band.

The figures of record for F-227 are one run of `bin/ocelli.sh bench
viewer.open viewer.first_image` on 2026-11-11, release build, nine samples
each, on host class `darwin|27.0.0|arm64|Apple_M4_Max|16|51539607552`, the key
F-216's viewer baselines are recorded under. That names the host class and not
the physical machine. The run record is private evidence kept outside the
checkout.

| Row | Median | F-216 threshold |
| --- | ---: | ---: |
| `viewer.open` | 940 ms | 1,100 ms |
| `viewer.first_image`, CT | 10.1 ms | 20 ms |
| `viewer.first_image`, DX | 28.2 ms | 250 ms |
| `pet_no_window` first image, informational | 14 ms | none |
| `pet_no_window` open, informational | 106 ms | none |

`thresholds_met` was true and `restart_recovered` was true. The expectation
stated before measurement for the `pet_no_window` first image was under 30 ms.
The host was not otherwise idle: other agent work was paused, the operator's
foreground applications were open, and the load average was 3.20 before and
4.20 after. The thresholds were met under that load.

F-227's sampled-frame preview cost was observed separately on 2026-11-09. Three fresh release servers each received the existing 267-file synthetic no-window PET workload. The default cache was 256 MiB. `/held` reported zero decoded frames before and after `/series-window`. The first preview of sampled frame 0 reported `decoded`, and the identical next request reported `held`. Bodies and frame, dimensions and window headers matched, including the exact series-window strings sent.

| Pair | Second-decode-inclusive preview ms | Held preview ms | Difference ms |
| --- | ---: | ---: | ---: |
| 1 | 1.055917 | 0.645625 | 0.410292 |
| 2 | 1.094375 | 0.670916 | 0.423459 |
| 3 | 1.006416 | 0.645083 | 0.361333 |

These are informational monotonic HTTP request-to-complete-body durations, including scheduling, cache, rendering and transport. Fixed decoded-then-held order conditions the observations. They do not isolate decoder CPU cost, establish idle-host timing or replace the registered PET first-image observation. No threshold was introduced. The single invocation exited 0. All three owned servers stopped, and the observation procedure, binary and all 267 copied input hashes remained unchanged. The release binary matches root's source-0fad producer receipt. Historical progress-only 1.25/0.88 ms remains a separate observation with unrecovered primary evidence.

F-227's independent AC16 acceptance instrument is now [the pydicom calculator](../../tools/bench/auto_window_reference.md), paired with [the private viewer-order export helper](../../tools/bench/export_active_window_check.md). It compares exact binary32 window strings from an independently sampled pool. The standalone helper downloads local caller input and adds no product control or endpoint. Its one cached route observation is separate from manual first/middle/last, scrolling and labels. The explicit Python suite contains 42 synthetic controls. The 11 VM controls run in the benchmark gate through both registered runner lists. Actual native and Chromium download/CLI composition checks remain separate. They establish instrument readiness. The actual-study observation is the operator's, recorded as passed on 2026-11-10 in the F-227 AS_BUILT entry with no study detail, and the timing of record is the run above.

Playwright's `postDataBuffer` is empty for these fetch bodies. The window
subject also records the byte length of the body the page passes to `fetch`.
A preview body that is not empty fails the run. After the timed steps the
same subject asks for one more id-form preview and compares sixteen canvas
pixels with that reply. A listener started after the draw does not see the
reply that already arrived. The restart step clears the page grey cache
before the next key, so the stale id is sent and the file is posted again.

### F-225 conformance-route observation

On 2026-11-09, Node 24.13.0 recorded 27 native HTTP observations on two fresh release servers at the default 256 MiB cache. Producer tree `0fad23dfbd206135c1dfd51d1123e04df2b79bf4`, binary `85b4baaf65f5fe139dc9cc4f8e93a8bc1b5b400607103989f23175fc8fce082a`, and measured index `435a0ad410546550a11ad7f4b501e81be8039e63` are separately bound. Source, sent fixtures, helper, reader and binary identities matched before/after. Both owned servers stopped. Failed or incomplete observations invalidate medians.

| Route | N | Median ms | Range ms |
| --- | ---: | ---: | --- |
| CT encoded-held ID200 control before preview | 9 | 0.382875 | 0.239208 to 0.841167 |
| CT after untimed preview, ID410/body200 | 9 | 0.535041 | 0.476291 to 0.609709 |
| DX after untimed preview, ID410/body200 | 9 | 4.779375 | 4.641583 to 7.369375 |

All 45 legs remain, with no discarded warmup. Each fixture was posted once. The fallback sends its body directly without reposting `/file`. Page report caching normally deduplicates requests, while this instrument repeats each stratum nine times.

The clock spans ID request through complete final JSON. Each leg is fully drained, with artifact I/O and validation outside timing. The keepalive Agent uses maxSockets 1 per fixture, without guaranteeing socket reuse. Browser fetch does not explicitly drain 410 similarly. These are native-route figures, not exact browser latency, isolated checker CPU, idle-host or whole-AC34 evidence. Image benchmarks remain separate. No latency threshold applies.

Table values are rounded. Raw SHA256 `4033f47912aeea582325460e43fa9987eae22597af033b2f4f49c9ff23f312f4`.

### Current colour comparison cost distinctions

These controlled synthetic observations record the F239 AC32 and F240 AC16 target comparisons. They do not establish colour pixel parity, clinical representativeness or isolated causal costs. The informative calibration is CT only. Ocelli applies ICC while cornerstone draws device RGB.

The table gives Ocelli minus cornerstone median milliseconds. N is 9 per cold/warm timing and 9 window steps. A dagger marks overlapping IQRs, including touching endpoints: no demonstrated difference at this N under F223 AC6. It does not erase the numerical comparison or claim the target met. All IQRs, extrema and raw record hashes remain in [the saved comparison summaries](../benchmarks/s46-colour-comparison.json).

| Case | Open cold/warm delta | First cold/warm delta | Window delta |
|---|---:|---:|---:|
| rgb8 | +39.8 / +42.8 | -9.9 / -7.6 | +2.2† |
| ybr422 | +36.5 / +35.6 | -1.8† / +2.4† | +0.3† |
| palette16 | +45.8 / +45.4 | +8.7 / +7.4 | +16.9 |
| icc8-gamma22 | +71.5 / +63.0 | +4911.7 / +4983.7 | +6714.4 |
| icc16-table | +144.5 / +143.5 | +5065.2 / +5011.7 | +6946.6 |

Twenty-two latency medians are numerically above the comparator: 19 have separated IQRs and 3 overlap. Every case has higher open medians. RGB8 first-image medians are below with separated spreads. YBR422 first-cold is below with overlapping spreads.

The source shows different work placement. Ocelli redraws the complete colour frame in native CPU bands, transfers its three-channel byte response over loopback, expands RGB to RGBA and publishes ImageData on a 2D canvas. The comparator updates VOI properties on its retained WebGL viewport and renders. No backend/HTTP/canvas/GPU partition was measured, so quantitative attribution remains unisolated. Internal avoided texture-upload savings are not established by the consumer excerpt.

ICC recipe and device tables are retained per held frame, while channel lookups, matrix arithmetic and sRGB encoding execute per pixel per draw. Changed windows add a VOI pass that the initial identity window skips. That difference does not prove why window medians exceed first-image medians, and does not indicate table rebuilding.

Open ends at the first rAF after header grouping and the series sentence. First-image starts at that sentence, so intervals may overlap. Later draw-path excerpts do not isolate the open excess. Its specific quantitative cause remains unknown.

All 10 memory medians have no observed target miss, with N=3 sessions. Sampled concurrent physical footprint is a lower bound. Summed noncoincident process peaks are a separate upper bound. Neither establishes true simultaneous peak dominance. These target observations and unresolved attribution remain recorded, not converted to a blanket pass.

The saved summaries bind each matrix to its raw SHA-256, measurement index, producer binary, benchmark page and comparator. All five commands exited 0. Product source is tree `0fad23dfbd206135c1dfd51d1123e04df2b79bf4`, measured index is `a601d30620b727abda7225b3b215dea76e31d358`, and the binary is the same release recorded above. The controlled recipes use 200 frames of 512 square for RGB, YBR and palette, and one 8192-square frame for each ICC case, with a 512 MiB server cache for ICC16. These equipped browser comparator observations remain separate from the registered native four-case HTTP workload. No numeric target or baseline was changed.

## What is deliberately absent

**No `criterion` and no new Cargo dev-dependency.** The frame runner is a Rust
example with a named production subject and uses `std::time::Instant` directly.
The JPEG dependencies are production dependencies rather than benchmark-only
scaffolding. `tools/bench/package.json` and its lockfile continue to pin
playwright at exactly the version `tools/oracle` pins, which
`scripts/bench_check.py` asserts.

**No new trait and no new generic.** The runner lookup is a file path derived
from a subject id, and the two implementers a trait would need do not exist.

**No pixel arithmetic in the harness.** HLD 27.2 R3 requires a hand-computed
fixture for every function doing pixel arithmetic. Decode subjects invoke the
production decoder and read no sample value. The decoder's tests own the
hand-computed lossless fixture and independent `.51` reference. The folder
viewer subjects compare 16 canvas samples with the server reply and do not
compute a window of their own.

**No parity surface.** `docs/hld/B-parity-surface.md` enumerates viewport types,
tool classes, blend modes, VOI LUT functions, transfer syntaxes, segmentation
representations, core events and adapters. A benchmark harness is on none of
those axes.


## Local viewer comparison, F-223

The [generated comparison](../benchmarks/cornerstone-comparison.md) shows the published observation. The 2026-11-09 publication was a controlled synthetic instrument observation. Its historical metric labels `pseudo-full`, `pseudo-ct` and `pseudo-dx` contain 201, 200 and 1 controlled files. F-223's acceptance dispositions and publication remain separate. The direct command exited 0 in 232.442 seconds with producer tree `0fad23dfbd206135c1dfd51d1123e04df2b79bf4` and the release binary recorded above. Independent review reconstructed all 44 statistic cells and 31 report rows. Raw SHA-256 is `30121e5b223951c6aeb635376b6373ac1079fdda3a4ed153ed51342fa10a806b`.

`bin/ocelli.sh bench --compare-cornerstone --pseudo <local-root>` runs the two
local viewers with the same pinned full Chromium build and real inputs. It
requires the locked `tools/bench` and `tools/oracle` installs. `OCELLI_PSEUDO_DIR`
may supply the root. Neither this mode nor its supplemental mode changes a
baseline, and neither is an automatic floor or sprint timing gate.

The scalar image comparison accepts `--variant reference` to select the
reviewed reference loader and uses `stock` when the variant is omitted.
The colour, video and synthetic memory modes keep their own routes. For the
equipped scalar run, supply the approved local root through
`OCELLI_PSEUDO_DIR` and choose a private output directory.

```bash
out=$(mktemp -d /private/tmp/ocelli-equipped.XXXXXXXX)
bin/ocelli.sh bench --compare-cornerstone --variant reference --out "$out"
```

The equipped reference run passed the CT precheck and completed all seven
metric groups across the five selected workloads. Its private record
binds the midpoint, build and input identities. The operator owns
publication. A developer `--no-build` run checks the reused variant and
asset bytes and is ineligible for publication. Scalar records use the
`f273-comparison-v1` schema. The
controller checks the selected build manifest and reads the displayed image's
route facts after the existing timing boundaries. A selected reference
refusal stops the run with a private result. Colour, video and synthetic
memory keep their existing record formats.

The scalar reference admits unsigned 12-bit monochrome DX stored in 16-bit
words with High Bit 11. It validates the entire decoded view, clears unused
upper bits when present and applies the existing affine once to the same view.
The existing DX selection rule uses the largest submitted DX image.
The untimed reference CT precheck captures the lower midpoint of the
selected, frame-expanded stack. Both viewers must paint the same source
frame under the fixed calibration window. The existing pixel predicate
must pass before readiness checks and timing. Opening and first-image
timing still use the initial presentation.

The controller builds the release viewer and `ocelli-compare`, then builds the
separate `bench.html` and `bench.js` beside the existing oracle entries. Their
source and binary digests are recorded with the Git HEAD and staged tree. A
tracked or new measurement source that differs from the index refuses the run.
The existing stack and volume bundles are separate entries and were checked
byte-identical after adding the comparison entry.

Before any timed trial, the qualifying pseudo CT subset is opened in both
viewers at center 40, width 400, LINEAR. Their selected file names, file sizes,
native canvas dimensions and actual RGBA readbacks must agree. `ocelli-compare
pair` applies the existing monochrome and systematic-bias predicates. A failed
or low-information frame writes a refusal with no timings. Private frame files
are removed with the temporary input copies. This is one-frame agreement for
cost comparison, with none of the oracle corpus acceptance implied. The
opted-in prepared-subset browser regression calls this actual precheck with
the release comparator, alongside its upload-count and literal-pixel checks.
It therefore covers the controller capture callback as well as the pages.

The default matrix retains its five closed workload selection rules. Pseudo
full submits every file below the original root, including auxiliary files.
The subset directories use neutral regular-file copies in content-selected
order. Copy-on-write is attempted with `COPYFILE_FICLONE`, which falls back to
ordinary copying when the filesystem does not support cloning. Actual
directory uploads skip symbolic links, so selected subsets contain none. The
source files remain unchanged and the full-root workload retains its original
every-file policy.
Both page consumers list at most 65,536 frames per file and retain omitted
counts per series. There is no aggregate series cap. Matching that policy
preserves the largest-series tie and its selected first file. A
preflight read of every original file warms the operating system file cache on
both sides. A cold trial starts a fresh browser and native server. A warm trial
uses a new page in the retained browser and server after a completed priming
trial. Creating a page closes the actor's previous page and its automatically
owned context, including after a failed trial. Only the browser and native
server are retained. Window steps keep one drawn page. Both conditions have qualified labels
such as `pseudo-full/cold` and `pseudo-full/warm`, and neither overwrites the
other. N is per side, with alternation and the starting side recorded. Each
declared metric/workload visit shares one starting side across its cold and
warm conditions, then flips once for the next workload. The sequence continues
across metrics. Unavailable workloads reserve their place without observations,
and unavailable conditions do not cause extra flips. CPU reuses the measured
memory sessions. Missing
workloads and inapplicable conditions remain explicit unavailable cells.

Each duration except page-ready stays inside one page's performance clock.
Page-ready maps the controller spawn clock and browser first-ready rAF clock
through their respective `performance.timeOrigin + performance.now()` values.
Plain subtraction between context-relative timestamps and wall-clock durations
are not used. A new visible canvas commit is required for first-image and
window observations. Pending requests retain the prior presented index until
an actual commit. A retained visible image is not a blank sample. Native-stage
visibility and faults are sampled independently on every scroll rAF and after
the final settle.

The comparator provider adapts recognized valid VOI strings to the array shape
loader5.8.2 createImage expects. Otherwise it would derive `L` from `LINEAR`
and refuse subsequent actor updates. Arrays, unknown strings and absent values
are unchanged. Installed package bytes and shipped cache and worker defaults
remain unchanged. The fixed output caveats disclose this adaptation.

On macOS one serial footprint call samples every browser descendant, every
CDP-reported process and, for Ocelli, the native server. Sampling rounds are at
least 250 ms apart. Each round retains its actual PID inventory and timestamp.
The report names the sampled concurrent footprint as a lower bound and states
the minimum250ms sampling pause. Actual timestamps remain in raw evidence.
The separately reported sum of
per-process peaks is an upper bound because those peaks need not coincide.
Both bounds are summarized over the same three sessions. The Node static
server is infrastructure and recorded separately. Unattributed GPU-driver
memory is included on neither side. CPU is from those same sessions, and a
changed process inventory makes the CPU observation invalid. Before measured
actions, at most three inventory-plus-counter reads establish a coherent CPU
baseline. Only a locally identified missing PID permits another setup read.
Persistent incoherence refuses before navigation or sampling. Final snapshots,
actions and trials are never retried. Other platforms carry an explicit missing
memory collector, with no estimate.

Ignored `comparison.json` and `comparison.txt` carry the raw observations,
conditions, defaults, input digest and source identity. `--publish` also writes
`docs/benchmarks/cornerstone-comparison.json` and its generated Markdown pair.
Declare `--input-class synthetic-controlled` or `--input-class operator-study`
with `--publish`. The operator-study class requires `--variant reference` and
the hardware rendering path. Each publication states the declared input class,
the observation's UTC date, its route and recorded host conditions. Identical
unavailable-cell notes appear once in each measurement section.
Publication refuses pre-existing builds, injected tools, invalid cells, an
undeclared class and an unqualified operator-study route. All
output strings, rendered text and serialized JSON are scanned against private
input headers and path components before writing. Foreign browser or I/O errors
are replaced by fixed refusal sentences. A failed new attempt removes the
previous ignored artifact names, so an older green file cannot describe a red
exit. Owned browsers, servers, input copies and the exclusive output lock are
closed or removed on success, failure and handled signals. Environment
refusals retain both browser and renderer strings in ignored reports, without a
pixel verdict or timing figures, and exit 2 after cleanup. Invalid measurements
keep their ignored raw records even when publication was requested. They never
replace the tracked pair. Privacy, interruption or cleanup failures remove the
attempt's ignored reports. Pre-launch flag refusals do not take ownership of
prior artifacts.

### Controlled colour and ICC supplement

`--colour-case rgb8|ybr422|palette16|icc8-gamma22|icc16-table` selects a separate
controlled mode and refuses `--publish`. Generate an isolated input root with
`.venv/bin/python scripts/corpus_synth.py --comparison-colour <case> --out
<empty-root>`. The exact closed manifest, inventories, file sizes and digests
must validate before use. The default five-workload matrix is unchanged.

The unchanged informative CT calibration runs first from `calibration-ct`.
Only then do the declared `colour` inputs run open, first-image, nine window
steps and three all-process memory sessions. The two fixed directory names are
public generator selectors. Every uncontrolled name below each selected root
and every identifying header remains in the output deny set. No colour pixel
score is inferred. ICC cases state that Ocelli applies the profile and
cornerstone renders device RGB, so their rendered images deliberately differ.
The ICC16 case declares and verifies an actual 512 MiB native budget. All other
cases verify 256 MiB through `/held`, rather than trusting configuration alone.

This mode writes ignored `colour-comparison.json`, `colour-comparison.md` and
`colour-comparison.sha256`. The digest binds the exact JSON bytes. Raw alternating
trials and the complete process receipts remain in the JSON, with separate
memory bounds. No equipped comparison or cost conclusion follows from the
fake-tool contract tests or bounded functional smoke checks.

### Production video seek reference, F-241

The `viewer.video_playback` subject compares each clip's random-seek p95
with its median production cold seek to physical frame 29 on the same
host. Each of five cold trials opens a new page and posts the clip under
a new native file ID. It releases the opening producer before starting
the clock. The fresh worker must feed the 30 pictures in the group and
the next key frame at identity 30 to drain reordered output. It must
close all 30 group outputs and the page must show frame 29 in a new
physical commit. A cached seek cannot supply these events.

The 2026-12-03 release observations used stable Chrome 158.0.8127.107 on
the F-216 host class. All cold trials proved the required inputs,
outputs and physical commit. Both runs completed the seek battery for
each clip without an identity miss.

The AC23 acquisition also recorded five first-frame trials per clip, ten
seconds of cine, the 50-seek battery and the owned browser and native RSS
sampled every 20 ms. Late signals are samples of the player's late-state
indicator. The first-frame, seek and cine figures below are from the same
confirmatory run.

| Clip | First frame median | Presented fps | Stream fps | Late signals | Seek median | Peak RSS |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| HD | 225.4 ms | 5.40 | 30 | 589 | 192.6 ms | 1,901,625,344 B |
| SD | 72.6 ms | 24.28 | 25 | 35 | 50.0 ms | 1,704,198,144 B |

| Run | Clip | Random seek p95 | Cold seek median | Bound |
| --- | --- | ---: | ---: | --- |
| First | HD | 229.2 ms | 219.8 ms | Exceeded |
| First | SD | 50.5 ms | 66.7 ms | Met |
| Confirmatory | HD | 199.6 ms | 216.7 ms | Met |
| Confirmatory | SD | 50.6 ms | 66.2 ms | Met |

Memory pressure was 1 in both runs. The first run ended with endpoint
security scanning active. The confirmatory run recorded lower scanner
activity during its sampled intervals, with activity rising again at the
end. Both observations are retained.

The `81a797b0` rerun used stable Chrome 158.0.8127.108 and a release binary
with SHA-256 `f751756ecd28bd1546d8cc08861557a0f31edb5794c81c3b9be5088be2413cd1`.
All 100 random seeks returned the requested frame. Each cold trial observed
31 inputs through the reorder drain, 30 group outputs and physical frame 29.
Both clips met the AC24 bound.

| Clip | First frame median | Presented fps | Stream fps | Late signals | Seek median | Seek p95 | Cold seek median | Peak RSS |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| HD | 66.2 ms | 29.66 | 30 | 17 | 49.9 ms | 50.8 ms | 67.3 ms | 1,934,999,552 B |
| SD | 45.5 ms | 24.57 | 25 | 0 | 16.6 ms | 17.3 ms | 39.0 ms | 1,745,190,912 B |

### Video comparison mode, F-241

`bin/ocelli.sh bench --compare-cornerstone --video --video-dir <root>` runs
the same comparison route over the corpus producer's synthetic clips. The
root is what the producer's `--benchmark-video` command wrote, and both
clips must validate against the producer's gold records before anything
launches, so one clip's absence refuses the whole input. The mode runs no
image workload and no pixel precondition, and it is deliberately not a row
in subjects.json.

Both sides run Google Chrome's stable channel through Playwright's
`channel: 'chrome'`, the channel the evidence decision requires because the
bundled Chromium decodes no H.264. Each side's actual browser version is
recorded in the report, and the record claims no hardware decode from any
hint. The Ocelli side is the complete Folder page against the release
native process: the page posts the clip, a page worker demuxes the stream
through its Rust module and decodes it with the browser's WebCodecs
decoder, the decoded planes are uploaded to the native process, which
converts the colour once and returns the preview raster the page draws. The
reference side is a page bundled from the pinned @cornerstonejs/core 5.8.2
install with the oracle's own browser shims, whose VideoViewport plays the
same clip from a fixtures URL the harness serves. Every library name it
uses is grounded in the installed source: `Enums.ViewportType.VIDEO`, the
viewport's own `setVideoURL`, `setProperties`, `setFrameRange` and one-based
`setFrameNumber`, and no invented method names. The actual bundler builds
that page before any run, so an invented export or a missing helper graph
refuses the run instead of the browser.

Frame identity on both sides is the embedded eight-block code of the frame
each side's visible canvas actually shows, read from canvas pixels through
the accepted metric, which refuses a blank or transparent canvas and
requires the neutral witness beside the marker. Neither `currentTime` nor a
reported frame index is trusted on either side. The four metrics are the
four the `viewer.video_playback` subject declares, and N is per side
everywhere. First frame runs five fresh pages per side per clip, from each
side's own declared start to the physical paint of the clip's first frame.
Sustained rate runs three ten-second cines per side per clip over each
side's own play entry, bounded by each side's own pause, and reports
physical frame changes per second, never redraws or commands. Peak memory
runs three sessions per side over the accepted `ps` RSS provider sampled
every 20 ms across the owned browser family plus the native process, each
session one page over both clips, and the reported peak is that session's
own sampled window, never a whole-lifetime figure. Frame identity runs
three fifty-seek batteries per side per clip through each side's own seek
entry, where a wrong physical frame is a miss with its cause and never a
faster success.

An incomplete trial or an unreadable identity invalidates its summary cell.
A legible wrong frame in a complete seek battery counts toward its miss
total and retains its requested and observed identities. The reference
media server honours single byte-range requests so Chrome can seek. A
completed reference seek reads the canvas at the viewport's own post-seek
draw. The summary reports observations for the acceptance decision. The
mode writes
ignored `video-comparison.json` and `video-comparison.txt`, the text
rendered by the video record's own renderer rather than the image report's.
One attempt owns only its own mode's artifact names, so a video attempt
never removes the image and colour reports and a failed image or colour
attempt never removes the video reports. Video actors register in the
comparison context before any resource is acquired, a failed startup rolls
its browser and native process back while preserving the primary error, and
a failing cleanup marks the run so it cannot read green.

#### Controlled AC25 observations

On 2026-12-04, commit `dc32b08e` ran the release comparison on the F-216
host in Chrome 158.0.8127.108 on both sides, with Playwright 1.62.1 and
cornerstone3D 5.8.2. All 112 host-environment checks qualified. The timing and RSS
figures below are medians. Each identity row covers three batteries of
50 requests per side. The RSS row uses three sessions per side over both
clips.

| Observation | Clip | Ocelli | cornerstone3D |
| --- | --- | ---: | ---: |
| First physical frame | HD | 259.4 ms | 56.6 ms |
| First physical frame | SD | 117.4 ms | 55.1 ms |
| Presented frames per second | HD | 5.59 | 29.98 |
| Presented frames per second | SD | 24.77 | 24.99 |
| Identity misses across all requests | HD | 0 / 150 | 63 / 150 |
| Identity misses across all requests | SD | 0 / 150 | 12 / 150 |
| Peak session RSS | Both | 1,945,747,456 B | 839,352,320 B |

Ocelli showed all 300 requested frames in the seek batteries. Each reference
identity miss showed
the previous frame after the viewport's completed seek. Ocelli took
longer to show the first frame on both clips and missed the HD playback
rate target. AC25's measured performance target remains open.

The follow-up at `81a797b0` repeated the balanced comparison after the
upload and preview changes. Both sides used Chrome 158.0.8127.108. All
101 host samples qualified and the instrument exited zero.

| Observation | Clip | Ocelli | cornerstone3D |
| --- | --- | ---: | ---: |
| First physical frame | HD | 116.1 ms | 57.6 ms |
| First physical frame | SD | 94.3 ms | 56.0 ms |
| Presented frames per second | HD | 29.59 | 29.99 |
| Presented frames per second | SD | 24.59 | 25.07 |
| Identity misses across all requests | HD | 0 / 150 | 63 / 150 |
| Identity misses across all requests | SD | 0 / 150 | 12 / 150 |
| Peak session RSS | Both | 1,909,473,280 B | 841,924,608 B |

The HD cine rate rose from 5.59 fps to 29.59 fps. Startup still exceeded
the reference on both clips and both cine rates remained lower. The
reference misses still showed the previous frame. AC25 remains open.

#### Final macOS video and still-image comparison

The integrated release at `777f5d09` had binary SHA-256
`d4b3f2e97d0953c24a74fdf48c8b4270889003d47e723ebca29d16036c2e3cba`. Chrome 158.0.8127.108,
Playwright 1.62.1 and Cornerstone3D
5.8.2 ran on the F-216 host.
Both sides used the registered synthetic video inputs.

The approved AC22 study ran twelve balanced base and tip pairs, with
all twelve below the frozen 1.013469 percent
margin. The base and tip RGB8 window medians were
2,697.20 ms and 1,903.16 ms.
Baseline drift was 0.176 percent and
the paired upper bound was -33.396 percent.

| Still-image subject | Base | Tip |
| --- | ---: | ---: |
| `viewer.open` | 1,025.00 ms | 1,078.00 ms |
| `viewer.first_image` | 10.40 ms | 9.60 ms |
| `viewer.scroll_rate` | 109.10 fps | 109.11 fps |
| `viewer.window_step` | 2.00 ms | 0.60 ms |
| `viewer.resident_memory` | 462,569,472 B | 446,529,536 B |

The standing Open, First Image, Scroll Rate and Resident Memory
comparisons were within band. Window Step moved in the faster direction
with the operator's existing approval to record its improved baseline.
Before the folder-open repair, `610ce05f` measured 1,082 ms and then
1,076 and 1,081 ms in two repeats. The existing upper band is 1,079.08 ms
for a 1,018 ms baseline. The repair starts the annotation imports together
and waits for both before beginning the folder open. The isolated repair
measured 1,071 and 1,070 ms. The recorded final release measured 1,078 ms.

| Clip | First frame median | Cine | Late signals | Seek median | Seek p95 | Cold frame 29 median | Peak RSS |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| HD | 42.40 ms | 30.082 fps | 0 | 39.15 ms | 52.30 ms | 55.00 ms | 1,747,763,200 B |
| SD | 22.30 ms | 24.978 fps | 0 | 16.60 ms | 16.80 ms | 24.10 ms | 1,481,523,200 B |

Each native cold trial prepared a fresh source and suppressed the initial
request for frame zero. The matching trace-on release proved submissions
0 through 28, one timestamp-qualified callback per submission and a new
physical frame 29 commit. It used the independent
prime and no additional sample to drain output. The previously qualified
portable route used the next key frame. The integrated release repeated the
cold timing without trace output.

| Native seek repeat | HD p95 / cold | SD p95 / cold |
| --- | ---: | ---: |
| 1 | 50.70 ms / 53.10 ms | 17.60 ms / 23.80 ms |
| 2 | 50.80 ms / 52.70 ms | 17.50 ms / 27.20 ms |
| 3 | 50.10 ms / 53.40 ms | 17.40 ms / 24.60 ms |

The preceding `fbd5122a` release missed one SD and two HD bounds across
three supplemental attempts. All sample identities were correct. The
final release reuses a healthy AVC session at a stream-verified IDR to
avoid constructing a decoder at each seek. The HEVC seek policy is
unchanged.

| AC25 observation | Clip | Ocelli | Cornerstone3D |
| --- | --- | ---: | ---: |
| First physical frame | HD | 43.70 ms | 57.70 ms |
| First physical frame | SD | 22.70 ms | 56.30 ms |
| Cine | HD | 30.075 fps | 29.990 fps |
| Cine | SD | 25.084 fps | 24.984 fps |
| Identity misses | HD | 0 / 150 | 63 / 150 |
| Identity misses | SD | 0 / 150 | 12 / 150 |
| Peak session RSS | Both | 1,717,403,648 B | 840,957,952 B |

The native producer started sooner on both clips, sustained their nominal
rates and showed all requested frame identities. Its measured peak session
RSS was higher. The reference misses showed the previous frame.

## Measured largest colour frames, F-239 and F-240

The release viewer was measured on the Apple M4 Max, 16 CPUs, 48 GiB,
Darwin 27.0.0. All four inputs are generated 8192 by 8192 single frames.
Each first request decodes, and each following window request uses the held
frame. Nine complete window replies per case were checked against literal
hand markers. These are native HTTP observations, not browser frame rates.

The current observation uses measurement index `a601d30620b727abda7225b3b215dea76e31d358`, with product source from verified tree `0fad23dfbd206135c1dfd51d1123e04df2b79bf4`, HEAD `d34d9baff2477fae9f98e904dae643a4edcbb5f5`. The index differs only by the generated default comparison pair. Node 24.13.0 ran the unchanged registered instrument. Its release binary SHA-256 is `85b4baaf65f5fe139dc9cc4f8e93a8bc1b5b400607103989f23175fc8fce082a`. The direct command ran from 01:51:38 to 01:54:50 UTC on 2026-11-09 and exited zero in 192.331 seconds. The generic run record's `started` field is its record-assembly timestamp, so command times come from the direct receipt. No threshold was introduced.

| Input | First request ms | Median of nine window requests ms | Window range ms | Peak native RSS bytes | RSS samples |
| --- | ---: | ---: | --- | ---: | ---: |
| rgb8 | 2171.469 | 2699.735 | 2641.377 to 2728.456 | 614170624 | 1221 |
| palette16 | 2503.991 | 3087.126 | 3055.817 to 3182.705 | 484605952 | 1391 |
| icc8 | 6080.290 | 6567.662 | 6547.578 to 6579.278 | 614187008 | 3000 |
| icc16 | 6369.414 | 6748.776 | 6737.565 to 6766.356 | 1017839616 | 3088 |

Every RSS series has positive samples and zero collection failures. The
held-cache budget is 256 MiB except for the explicitly declared 512 MiB ICC16
case. That budget bounds retained cache entries, not the whole process RSS.
ICC8 retains 3072 bytes of tone-curve tables and ICC16 retains 786432 bytes.
The held-frame charge remains 201330640 bytes for ICC8 and 403440616 bytes
for ICC16 after the first draw and after all nine windows. Stable retained
charges do not prove that no temporary work occurred.

Palette validation was hoisted out of the draw-band loop after the earlier Node 26.6.0
instrument measured a 19023.172 ms palette window median on source
`0c327dd72326758516ec8bda41687554486311be`. The matching Node 26.6.0 after-hoist median is 5092.812 ms,
an observed 73.228 percent reduction. The descriptor borrows the same immutable
palette once per draw. The pixel mapping and tie rule are unchanged. Initial
and window hand-marker checks pass on both runs. These timings still show
slow updates for the largest admitted images.

The current final-byte store preserves the approved guard and ties-to-even
rule and reduces the conversion work. The current Node 24 and earlier Node 26
runs have different instrument identities, so their difference is not an
isolated byte-store speed measurement.

Other agent build, test and browser jobs were held during these measurements.
External desktop and security processes remained active. Load averages were
recorded in each run on the 16 CPU host, so the observations do not claim a fully idle host.
The records retain every sample and exact build identity. Raw run SHA-256:

- Before hoist: `631c8f5d7cc703494f7c8f4609054832a1dc03cbca65491402a32beb01c6a38e`.
- After hoist, Node 26: `e3886ccbecccaa3987d60ec6e8d005c716b009c9e640e83cdb81996d6326cd64`.
- Earlier assembled byte store, Node 24: `3b5fc0eb00d6173d45792745c91f4c110f64bdc84b351abcce19ea85051f48a9`.
- Current source, Node 24: `6f32db8e4cc0b525a28c95bb973747973ae9bed1a774440300d13bcfaeabd3c4`.

The equipped Cornerstone comparison and the declared monochrome regression
runs remain separate acceptance observations. No relative cost claim follows
from this one-sided largest-frame instrument.

### Same-host monochrome observations

The original source and assembled viewer were run serially with the same
Node 24.13.0, Playwright 1.62.1 and Chromium 151.0.7922.34 on Darwin 27.0.0,
Apple M4 Max, 16 CPUs, 48 GiB. The original 5451cb7d product used only the
reviewed shared-instrument adaptation. CT and DX fixture bytes and default
budgets were checked unchanged. The assembled product includes the conformance
report and automatic-window work, so these are stack observations.

The original measured tree is `68702951938d8d7194e8862739d0a51ffcf60244`,
HEAD `5451cb7d4ca6c9e1304b96e1e95c493acbbbd060`, with only the shared
instrument adaptation staged. The assembled measured tree is
`9b586d477dc5172969253f6a9d8bc44437214a63`. These identities name the
observations, not subsequent byte-store or completion edits.

| Subject | Original source | Assembled source | Unit |
| --- | ---: | ---: | --- |
| viewer.open | 933.000 | 970.000 | ms |
| viewer.first_image | 8.400 | 12.500 | ms |
| viewer.scroll_rate | 108.995 | 109.067 | frames_per_second |
| viewer.window_step | 2.100 | 3.400 | ms |
| viewer.resident_memory | 458555392.000 | 463585280.000 | bytes |

Every subject meets its answered absolute budget. Both sources report zero
release and debug blank scroll samples, successful restart recovery and zero
preview request bodies during held window updates. The assembled DX first
image median is 28.9 ms and its window median is 17.0 ms. Automatic-window PET
first image is 17.2 ms, informational with no added threshold.

The existing baseline comparator was also applied to these saved observations.
It matches the host and instrument exactly. The assembled first-image 12.5 ms
is 28.866 percent above the recorded 9.7 ms, and window 3.4 ms is 41.667 percent
above 2.4 ms. Both are `moved` with sense `worse`, beyond their existing 25 percent
bands, despite meeting the absolute 20 ms and 5 ms budgets. No new baseline,
tolerance change or relative-regression pass is claimed. The original source
open 933 ms is also outside its existing 6 percent band in the improving direction.

Other agent builds and browser jobs were held during these observations.
External processes remained, with load averages about 5.5 to 6 on 16 CPUs. These
records do not claim a fully idle machine. Source digests and all samples
remain in the run records. Earlier Node 26.6 runs are retained as diagnostics,
with correctly incomparable historical results due to their Node mismatch.

Raw `f239-monochrome-base-node24` SHA-256:
`ec83cc798e490c0d016ef97f1b7373e690526ab5d6482cfbd42e55ab7ec505b3`.

Raw `s46-monochrome-tip-node24` SHA-256:
`5f822caa093008d580d28250a545cc83bf0ffe2b4acc404b1cefcfaaede2d5cf`.

### Untagged colour against the pre-ICC product

The pre-ICC source `12797792d47afbd8aba2320cd27951c33645a125` was built
in release mode, binary SHA-256
`943dff2d8b2c61be5fe9ef0cf3c942c2e4a6aaae48ff31fcde53d138db442bdc`.
The assembled release source is `c1fe30375cdd8d8a0767ff7a941fe2fc4d80dd06`,
binary SHA-256
`b32c96cf33a3c719b49150b98040db4ffce8a02f82fe0e8e724be51ddaac2d59`.
Both products used the current registered subject's fixture and measurement
exports on the same M4 Max host with Node 24.13.0. A private driver bound by
its recorded hash selected only the two untagged cases for the old product.
It supplied the explicit binary path and did not overlay product source.
The old product has no ICC implementation and was never sent an ICC fixture.

| Input | Pre-ICC first ms | Assembled first ms | Pre-ICC window median ms | Assembled window median ms |
| --- | ---: | ---: | ---: | ---: |
| rgb8 | 4955.386 | 2231.128 | 4728.307 | 2751.412 |
| palette16 | 19287.031 | 2577.263 | 19257.557 | 3128.093 |

Each first request decoded and all nine following window requests used the
held frame. Complete replies and hand markers passed, with positive RSS
samples and zero collection failures. Both untagged cases used the default
256 MiB held budget. The source fixture module is byte-identical on the old
and assembled products. The driver records each old fixture's content digest,
helper hashes, host, binary hash and every sample.

The assembled product also contains the palette validation hoist and the
exact final byte-store repair. These observations establish the behaviour
and cost of the combined stack on untagged frames. They do not isolate the
cost of adding ICC support. Other agent builds and browser jobs were held,
while external desktop activity remained, so no fully idle host is claimed.
These measured untagged cases improve on the pre-ICC observations. The
earlier monochrome relative-band misses remain preserved. The later remediation
restores all five registered bands, as recorded below.

The current release re-observation above retains the same two untagged fixture and measurement helpers. It records RGB first 2171.469 ms and window median 2699.735 ms, palette first 2503.991 ms and window median 3087.126 ms, against the literal pre-ICC observations above. These are observed reductions, not values called within noise. The independently reviewed lead ruling in F-240 accepts these measured reductions as non-regression, while retaining that the literal noise wording was not met. The supplementary normalized control remains diagnostic and does not replace the story base.

Pre-ICC raw run SHA-256:
`61c638f921c418c6a19dbe3207c2930ec28ad6f7d81e6b7c33d21897c576f4fd`.

Assembled raw run SHA-256:
`3b5fc0eb00d6173d45792745c91f4c110f64bdc84b351abcce19ea85051f48a9`.

#### Supplementary normalized pre-ICC control

The literal `12797792` source, binary and historical observations above remain
unchanged. A separate private control starts from that exact source and adds
only the independently reviewed palette-validation hoist and exact final-byte
store. The resulting source is
`c4d6e4b3d17e35c54b4a2240cdb2ff10176cf336`, with release binary SHA-256
`0dc9860fe164d0842dd7a31262ea8ac46df0822a07e58a207d5c71d6ea94c25f`.
The complete delta changes only `cpu.rs` and `colour.rs`. It adds no ICC parser,
transform, profile policy, dependency, cache budget or window rule.

The unchanged two-case measurement body and shared fixture exports ran under
Node 24.13.0 on the same M4 Max host. Input content digests match the untouched
historical run. This private entry is bound by SHA-256
`2e06d1044e2777b76da40c1f98612dbd5733c21b239984e366c3586f222648bf`.

| Input | Normalized first ms | Nine held windows median ms | Window min to max ms | Sampled peak RSS bytes |
| --- | ---: | ---: | ---: | ---: |
| rgb8 | 2172.713 | 2561.928 | 2532.335 to 2655.332 | 614514688 |
| palette16 | 2586.171 | 3000.127 | 2988.722 to 3015.822 | 485064704 |

Both first requests decoded and all nine following requests used the held
frame. Complete-body and 30 hand-marker checks passed on every reply. RSS
collection used the existing requested 20 ms period, with 1175 RGB readings
and 1366 palette readings and zero failures. Both cases used the default
256 MiB held budget. Owned build and browser jobs were held. External desktop
activity remained, so no fully idle host is claimed. Start and end one-minute
load averages were 2.889 and 2.878.

The first attempted command exited one because the process sandbox denied
all RSS reads. It produced no valid result and its receipt remains separate.
After verifying and preserving its empty output directory, the exact unchanged
entry ran with process observation permitted and exited zero in 57.538 seconds.
Source, binary and driver hashes were unchanged before and after that run.

This supplementary control removes two known shared optimization differences.
It does not isolate every remaining product difference as ICC overhead. It
neither replaces the literal story-base observation nor calls the large
historical improvements within noise. No baseline, tolerance, numerical gold
or acceptance criterion changes. Any use as a substitute for AC14's stated
comparison requires its own explicit plan decision. Existing relative-band
movement flags remain separate.

Normalized raw run SHA-256:
`3bd1c59366540291875e78a5f8bb0b3a0cbd6f2cc2573c80677842631b418913`.


## S46 first-image and background file-probe remediation

The operator required the first-image movement fixed before sprint close.
The assembled run measured 12.7 ms against the recorded 9.7 ms baseline and
its unchanged 25 percent band. Deferring the active-series probe until after
the first draw's paint opportunity restored first-image time to 10.3 ms,
but its first full run and a focused repeat measured a 3.2 ms window step,
above the recorded 2.4 ms plus 25 percent band. Those observations are
retained, not accepted as a baseline or removed from the record.

A private four-arm diagnostic used the original registered consumer bodies
with transparent probe observations. Both old and new natural arms measured
3.2 ms, with file reads overlapping window requests. Settled-probe arms
measured 2.5 and 2.4 ms. This supports investigating overlap, not an isolated
claim that the new scheduler caused the movement. Its extra observer work
can affect timing. Its 36 samples are diagnostic only and never substitute
for registered acceptance samples. Input binding used the owned synthetic
file count and stamp, not a full per-file digest.

The measured implementation gives the first draw a paint opportunity before
constructing the probe list, and keeps a requested 100 ms fallback for a
failed or stalled draw or withheld animation callbacks. One pending owner
cancels an abandoned selection. Focus, visibility and viewport activation
consume that owner before their existing immediate probe. The background
sweep uses one read worker. This explicitly amends F-224's original four-worker
choice and exact-four observation policy. The independent ceiling of four,
every-file/one-byte checks and original one-second limit remain. No new
pause timer, pixel rule or cache identity is introduced.

On the F-216 host, Node 24.13.0, Playwright 1.62.1 and Chromium
151.0.7922.34, the complete registered release run on the private remediation
source measured:

| Subject | Fresh pre-ICC base | Prior assembled tip | Remediation | Existing baseline | Existing band |
| --- | ---: | ---: | ---: | ---: | ---: |
| viewer.open, ms | 930 | 972 | 967 | 1018 | 6 percent |
| viewer.first_image, ms | 8.7 | 12.7 | 11.3 | 9.7 | 25 percent |
| viewer.window_step, ms | 2.2 | 2.5 | 2.2 | 2.4 | 25 percent |
| viewer.scroll_rate, frames per second | 108.998 | 109.035 | 108.774 | 109.083 | 25 percent |
| viewer.resident_memory, bytes | 469434368 | 444497920 | 464125952 | 445956096 | 12 percent |

Every remediation row is within its existing recorded band, and all absolute
budgets pass. DX first image is 30.3 ms and DX window step is 18.1 ms, within
the existing 250 and 70 ms budgets. Release and debug scroll each observed
zero blank frames. The process restart recovered. The source remains slower
than the fresh pre-ICC base on first image, so this is a restored recorded
band, not a claim of equal pre-feature performance or an isolated ICC cost.
Host load and free-memory conditions are retained in each raw record, not
described as an otherwise idle desktop.

The full changed-file browser suite passed. It measured all 1693 one-byte
reads with peak one in 284.9 ms. Switching while that sweep was running,
rewriting a picked B file and coalescing selection with focus produced exactly
1693 A and three B reads. The B fault and count were observed, with completion
276.5 ms after selection. Eleven scheduling and lifecycle cases cover fast,
held, refused and animation-starved draws, focus, repeated selection, same-UID
folder replacement and viewport activation. Missing immediate cancellation,
missing fallback and dropped probe.again mutants fail semantically. The
upper-bound validator still rejects five reads in flight. Every accepted
source restoration was checked exactly.

The complete run is retained locally as
`first-image-serial-worker-five-subjects-node24/run.json`, SHA256
`5b7fc8cf2385f32e03059f82e3bed816ae6d949b5f953dd21c9b24c4fe71ba04`.

Its direct command receipt records exit zero and 102.558 seconds. The
implementation tree was `1294d421c041f6bd36fc600dc83cf4cd4baac507`, with
page source SHA256
`8de74678523d68b8ee32671229e34de0c57ad1a689bc9ece4ef03904c69107d7`.
The generic registered record does not self-report a product binary hash.
Build receipts, staged source identity and separate post-run artifact hashes
provide the qualified binding. Subsequent README, Use and evidence text edits
do not change this measured JavaScript. Final composed-tree verification,
colour comparisons and operator click-throughs remain separate obligations.

## MPEG-2 decoder and library playback, F-242

Generate the two benchmark workloads into a single ignored fixture root.
Both contain 300 progressive YUV 4:2:0 pictures with a 30-picture closed GOP
and reordered B pictures. SD is Main Profile at Main Level, 720 by 576 at
25 frames/s. HD is Main Profile at High Level, 1920 by 1080 at 30 frames/s.
Each picture carries an embedded sixteen-bit identity, including frames 256
through 299. The generator validates the actual level, timing, group headers
and every decoded identity using the host tools. Ocelli independently
qualifies the sample table, cadence and decoded luma identities. The stream,
wrapped DICOM and generator digests tie the observations to these exact bytes.

```sh
uv run scripts/corpus_synth.py --benchmark-mpeg2 sd --out tools/bench/out/mpeg2-fixtures
uv run scripts/corpus_synth.py --benchmark-mpeg2 hd --out tools/bench/out/mpeg2-fixtures
bin/ocelli.sh wasm-video
bin/ocelli.sh wasm-mpeg2
npm run build -w @ocelli/core
bin/ocelli.sh bench codec.mpeg2_decode
```

The command uses prepared fixtures in the output directory. Use
`OCELLI_MPEG2_FIXTURES` to point to a separately prepared root. The standing
runner builds the native release example and records the binary digest.
Native sequential timing surrounds the full decode loop after session setup.
A separate session measures 50 seeded seeks and verifies every returned
identity. Report nearest-rank p95, median and the recorded sample window's
peak RSS for the owned native process. The RSS sampler starts at its own
first valid sample while the decoder is waiting for its start signal.

In Chrome stable the built library starts a real MPEG-2 worker on the same
encoded bytes. The 300 shuffled physical identities qualify independently
of a fresh page's ten-second cine. That cine reports the actual presented
sequence, observed rate and scheduler late-frame count. Raster opacity and
the neutral patch distinguish a retained seed or blank from a real picture.
Repeated repaints contribute no new identity. Missing or out-of-order
physical transitions invalidate the rate verdict.

The pinned Cornerstone3D reference opens each original local transport
stream through a browser File input and the existing VideoViewport. The
H.264 control uses the same route. A media error from the viewport's actual
video element and zero physical publications qualify a named refusal.
An unexplained timeout remains incomplete. The native target floors are the
two stream rates, the Chrome floor is 25 frames/s for SD, and Chrome HD is
informative. The subject's scalar is native SD frames/s. No standing
regression baseline is set. Native, browser and reference observations are
recorded separately in the ignored run details.

### F-216 host observations on the worker tree, 2026-12-07

All three runs used tree `1bdf2e606e11d4ffb4fb7acb3f1728bb4ade2d40` and
the same release artifacts and fixtures on the Apple M4 Max, Darwin
27.0.0, Node 24.13.0 and Chrome 158.0.8127.108. Host memory pressure was
1 at both boundaries of each run. Attempt 1's host counters increased
by 54,891 swap-ins and 50,823 swap-outs. The receipts preserve load and
paging for all three runs. Each run independently proved all 300
shuffled physical identities for each clip and exited zero.

| Run and workload | Native frames/s | Chrome changes in 10 s | Chrome frames/s | Cine identity misses | Late increments |
|------------------|----------------:|-----------------------:|----------------:|---------------------:|----------------:|
| 1 SD | 310.770 | 249 | 24.9 | 0 | 249 |
| 1 HD | 62.185 | 196 | 19.6 | 0 | 197 |
| 2 SD | 307.671 | 250 | 25.0 | 0 | 250 |
| 2 HD | 61.825 | 197 | 19.7 | 1 | 198 |
| 3 SD | 311.030 | 250 | 25.0 | 0 | 250 |
| 3 HD | 62.345 | 197 | 19.7 | 1 | 198 |

All three sets of native measurements meet AC16. AC17 uses attempt 2
for the ordered SD floor and attempt 1 for the ordered HD observation
at 19.6 fps. Attempt 3 repeated the SD result. HD has no rate floor.
Attempt 1 missed SD at 24.9 fps. In attempt 2 the HD observer expected
frame 58 and saw 59. In attempt 3 it expected 196 and saw 197. Those
two raw 19.7 fps counts are ineligible as ordered HD observations.

For AC18, the pinned reference returned media error 4 with readyState
0 and zero publications for both originals in all three runs. Its H.264
positive control showed identity 0 through the same input route each time.

| Run | Run receipt SHA-256 | Comparison SHA-256 |
|----:|---------------------|--------------------|
| 1 | `009e1221919990eff365d34cbf2c816ec386d583d006fbb6ebf049f20465d23b` | `fc3e0c440b74e2330a7acc937bc9efd264bf04b1d63b602f930b6c794f8e01f0` |
| 2 | `1565109647dd81d1d8fb9543083d12c1ef06982b5ab69cb88daf5e10840da56e` | `f2647233e7a8df56885dea9edca42baf349516fbf97edc9319034964cd89801b` |
| 3 | `6d628b5fda8d975b72d14da9568394a35dfd8f29b35f8ade168cb5bf7366b16b` | `7cab7ca025a855000843c3e7a509089b28ba4005f00d364779d40bdaf1f7adea` |

The accepted native measurements in attempt 2 used 50 fixed-seed
exact seeks per clip and sampled the owned process every 20 ms.

| Workload | Median seek, ms | p95 seek, ms | RSS samples | Peak bytes |
|-----------|----------------:|-------------:|------------:|-----------:|
| SD | 22.886 | 38.747 | 111 | 9,584,640 |
| HD | 114.463 | 191.688 | 553 | 31,457,280 |

A separate paired SD stage diagnostic matched the full RGBA hashes of
all 300 frames at 1,658,880 bytes per frame. Median raster time fell
from 7.7 to 1.7 ms and p95 from 8.2 to 2.0 ms. Both instrumented
lanes observed 249 ordered changes. The timing result is for the raster
stage of this synthetic workload.

The built Chrome library suite passed all 94 checks. The separate Mac
Folder-video run produced its expected frame identities, then reported
that an unseen sample did not reach the portable cache miss and upload
path. On that host the local producer used the native route. The
Mac invocation exited 1 at that assertion. F-241's browser-library
Main 10 carry remains open.

### F-216 host observations on the integrated delivery tree, 2026-12-07

All three acquisitions used tree `2a425c90293e2b7ad9a9d7132e2e7375131e846f`.
Their source and build inputs matched before and after each run. The
shared artifact and fixture manifest SHA-256 is
`ddb09d9ac4f660f6fea9b015521849cbc42fb91783d3d509b92358b1ec1e463d`.

| Run | SD changes in 10 s | HD changes in 10 s | Run receipt SHA-256 | Comparison SHA-256 |
|----:|-------------------:|-------------------:|---------------------|--------------------|
| 1 | 249 | 197 | `22f309da7576cfb56c8ee79052c351a3226db617cec0c5511ca04ccef8c684c8` | `b07cb98eba4c88e4d76c6b70dd6f5f59dd29ce70012bf9102d2f1f40eb362378` |
| 2 | 249 | 196 | `63fa407870a78c3af95c704fec43c2a53639f73d3d59f07451037667612aaa28` | `30ab3e5fe09ee30a4b5d65131dcad452e47b2910684c47043450080d55f3c7ee` |
| 3 | 250 | 196 | `86e0b1c5be1eea469749547500d6c037b1b24d2841b976881636b06f40487c64` | `b0cfe8b3c546fbe17d06054e6fe771a3c76a630c558ce0a4fbbbce373d6930cb` |

All three instrument commands exited zero. Each matched all 300
shuffled physical identities for both workloads with no cine order
misses. Run 3 met the 25 fps SD floor and recorded 19.6 fps HD, which
has no rate floor. Its native decoder measured 308.745 frames/s SD
and 62.016 frames/s HD, with median and p95 seeks of 23.886 and
38.141 ms SD and 114.515 and 197.284 ms HD. At 20 ms sampling the
owned process peaked at 11,124,736 bytes SD and 31,424,512 bytes HD.
The pinned reference refused both originals in each run and showed
frame zero for the H.264 positive control.

Run 3's memory pressure was 1 at both boundaries. The operator's VM
sampled at 1.8 percent CPU before the run and 124.4 percent after it.
The endpoint samples leave its overlap with the timed windows unknown.
The raw receipts are under `.claude/scratch/F-242-composed-formal-1`,
`F-242-composed-formal-2` and `F-242-composed-formal-3`.

### F-216 host observation, 2026-12-05

The release acquisition used the Apple M4 Max, 16 CPUs, 48 GiB, Darwin
27.0.0, Node 24.13.0, Playwright 1.62.1, Chrome 158.0.8127.108 and
Cornerstone3D 5.8.2. Other assigned build and browser work was held. The
one-minute host load was 6.408 before and 6.227 after the acquisition.
The native release binary SHA-256 was
`6541639728fbd69db1e2dcc39ddf8eab7157df7204677708309722c8f1e58a64`.
The MPEG-2 wasm binary SHA-256 was
`9c0d9d7822ef070cb95f04c463d88cae4b5a0c61fa24e168cb17edd8c9ebd920`.

| Observation | SD | HD |
|-------------|---:|---:|
| Native decoded frames/s | 310.242 | 61.685 |
| Native seek median, ms | 22.963 | 116.791 |
| Native seek p95, ms | 38.393 | 197.524 |
| Native sampled RSS peak, bytes | 11,190,272 | 31,457,280 |
| Native sampled RSS observations | 110 | 558 |
| Chrome shuffled physical identities | 300/300 | 300/300 |
| Chrome presented frames/s over 10 seconds | 12.000 | 4.400 |
| Chrome cine identity misses | 0 | 0 |
| Chrome late-frame increments | 120 | 45 |
| Pinned reference local result | Media error 4, zero publications | Media error 4, zero publications |

AC16 met both native rate floors in this acquisition. Chrome SD missed its
25 frames/s floor. Chrome HD has no rate floor. AC18 observed
the pinned reference media refusal on both files and identity 0 on the
H.264 positive control. The Ocelli comparison retains its own measured
identity and rate. The benchmark exited 0 as an instrument run and
recorded the SD browser acceptance miss in its detail. A prior attempt
recorded both native rates but did not reach the browser because a
relative output directory misplaced the reference bundle. Retain that
failed receipt separately.

The successful run record SHA-256 is
`da0c7d5d2a70c85552acaa4807fa26b6ba7784d08cf0781579bd4342fa3733e7`
and its comparison detail SHA-256 is
`3d774463b69e48dc749066d997594f34780477e4e77ea622eefdb5420c492dcf`.


### S50 playback cadence diagnosis

`profileMpeg2Library` in the benchmark browser instrument is a separate
acquisition through the built production worker. Its optional worker factory
records show issue and reply timestamps, successful, refused and unfinished
requests, and the idle gap after the preceding reply. Worker roundtrip
includes decode, conversion, publication and message delivery. It does not
claim isolated Rust decode cost or replace the uninstrumented AC17 run.

The pre-repair Linux diagnostic used the Intel i7-1165G7, eight logical CPUs,
Chrome 157.0.8103.50 and Node 24.13.0 while other native builds continued.
SD qualified all 300 shuffled physical identities. Its ten-second cine
recorded 42 contiguous physical changes, 4.2 frames/s and 42 late increments.
Median worker roundtrip was 180.7 ms and the following idle gap was 40.3 ms.
These are busy-host diagnostic results. HD qualification was stopped before
completion to release the browser for other stories, with no HD result.
The approved Apple host remains required for the final acceptance run.

The library scheduler now retains accumulated PTS deadlines when the next
interval can absorb worker service. An overdue next sample resumes at the
previous completion, then follows its own PTS intervals without a catch-up
burst or skipped request. Controlled-clock regressions cover 10 ms service
inside a 40 ms period, a 70 ms overrun, and ordered publication after a late
show. Pause, restart, rate, range and loop controls remain in the video suite.
Post-repair physical sequence observation and the approved-host speed verdict
remain separate acceptance requirements.
