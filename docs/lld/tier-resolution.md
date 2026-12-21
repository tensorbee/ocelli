# Tier resolution

**F-IDs that contributed:** F-004, F-037, F-039, F-042, F-050, F-X001, F-X002, F-X016, F-110, F-238, F-131
**Last updated:** 2026-12-21

How a session decides whether it is tier A, tier B or tier C, and how it
records why. This describes what the code does today.

HLD section 7 gives one sentence of policy, "the tier resolves once at
startup", and section 22 gives the struct the answer lands in. Deviation D-07
says that resolving from what the platform reports is precisely the defect:

> **Tier resolution must tell a hardware adapter from a software one.** On a
> host with no GPU, a software rasteriser presents a conforming WebGL2
> context, so `Caps` as section 7 specifies it resolves tier B and runs GPU
> paths on a rasteriser that is slower than our own CPU path and burns more
> CPU. Worse, it is invisible, and presents as "the viewer is slow" rather
> than as a misdetection.

Everything below exists to make that one misdetection impossible to make
quietly.

Tier resolution answers what the session can construct. Each feature then
turns that answer into `Available`, `Degraded` or `Unavailable` under the
single contract in [feature-availability.md](feature-availability.md). It does
not probe again or reinterpret the adapter evidence.

## The two halves, and why they are two files

| File | What it holds | Needs a GPU |
|------|---------------|-------------|
| `crates/ocelli-render/src/caps.rs` | The types and the whole decision procedure. No I/O | no |
| `crates/ocelli-render/src/probe.rs` | The wgpu calls and the fill-rate workload. No decisions | yes |

**Everything that can be wrong is in the half that needs no adapter.** That is
what makes the dangerous decision exhaustively testable in the CI floor, which
deviation D-04 leaves without a GPU. `caps.rs` carries a table of signal
combinations, and `crates/ocelli-render/tests/classify_is_total.rs` carries a
proptest over generated ones. Neither touches hardware.

`probe.rs` has no test row of its own beyond the shape of its constants, and
that is deliberate rather than an omission. `docs/spikes/A7-tier-c.md` section
A7.2 is explicit that no software adapter is an oracle, and the one open
acceptance question it hands F-X002 is whether lavapipe resolves as a fallback
adapter under the pinned wgpu on `ubuntu-latest`, which is its layer 2. F-X002
builds the browser layer too, headless Chrome on SwiftShader, which A7.2 runs
nightly or by hand. What this story can prove without a GPU is the decision,
and the decision is where the defect is.

## The three signals

`docs/spikes/A7-tier-c.md` lists them in order of reliability and says none is
sufficient alone.

| Signal | Source | Says `Software` when | Says `Hardware` when |
|--------|--------|----------------------|----------------------|
| Fill-rate benchmark | `probe.rs`, one startup measurement | at or below the recorded software ceiling | at or above the recorded hardware floor |
| Adapter type | `AdapterInfo::device_type` | `DeviceType::Cpu` | `DiscreteGpu` or `IntegratedGpu` |
| Renderer string | `AdapterInfo`'s `name`, `driver` and `driver_info` | it matches A7's list | never |

Every other case is `Unknown`, which is a first-class answer and not a
failure.

**A renderer string never says `Hardware`.** The absence of a known software
string proves nothing, and browsers increasingly mask the string entirely, so
a non-match abstains.

### The renderer string arrives through wgpu and needs no browser binding

On `wasm32`, wgpu's GLES backend reads `GL_UNMASKED_RENDERER_WEBGL` when the
`WEBGL_debug_renderer_info` extension is available, and glow enables that
extension by default. So `AdapterInfo.name` is already the unmasked string A7
asks for. `ocelli-render` imports no web-sys of its own, and decision D2 and
deviation D-12 are untouched by this story.

### `Gallium` is a known false positive, and the combination rule contains it

A7's list includes `Gallium`. Mesa's Gallium framework backs the `radeonsi`
and `iris` drivers on genuine AMD and Intel GPUs, whose renderer strings have
historically read "Gallium 0.4 on AMD ...", so matching it would classify real
hardware as software and drop a working GPU session to tier C.

**The list is kept verbatim and the narrowing is in how it is used.** A string
is consulted only where the benchmark AND the adapter type both abstained, so
a real GPU that measures `Hardware`, or that reports `DiscreteGpu` or
`IntegratedGpu`, is never dropped by this entry.

**The narrowing is partial, and the residue is a real population rather than a
corner.** Where both abstain the string still decides, and both abstaining is
what a Mesa GPU on wgpu's GLES backend presents. `FillRateBands::RECORDED` has
no software ceiling and a hardware floor of 400 Mpps derived from one Apple
figure, so a genuine but slower GPU measures `Unknown`, and that backend
commonly reports `DeviceType::Other` or `VirtualGpu`, which is `Unknown` too.
`"Gallium 0.4 on AMD RADV POLARIS10"` then resolves tier C, which renders
nothing until F-X001 to F-X004.
`a_real_mesa_gpu_that_both_hints_abstain_on_is_demoted` in `caps.rs` asserts
that outcome in the direction that matters, beside the containment the
combination rule does provide. The decision to keep A7's list verbatim was
reviewed and stands, and what changed here is the claim made for it.

Amending `docs/spikes/A7-tier-c.md` itself is a reviewed change to a resolved
spike and is deliberately not part of F-004.

## The combination rule

`classify(&TierSignals, TierRequest) -> Resolution`, written out because an
`if` chain is not a specification.

1. **An override of tier C short-circuits everything.** No instance, no
   adapter, no device, no benchmark. `decided_by` records `Override`, and
   `measured_tier` is `None` because nothing was measured.
2. **Rank every candidate.** An adapter on `BrowserWebGpu`, `Vulkan`, `Metal`
   or `Dx12` with `DownlevelFlags::COMPUTE_SHADERS` present is an
   **A-candidate**. An adapter on `Gl`, or one without compute shaders, is a
   **B-candidate**. `Backend::Noop` is never a candidate. All A candidates
   precede all B candidates, with the adapter's own device type breaking ties
   within a class and an earlier adapter winning an exact tie.
3. **No candidate resolves tier C**, `decided_by = NoAdapter`.
4. **Try candidates in that order until one device opens.** Each failed
   request is retained as `FailedAdapter`, with adapter facts and wgpu's
   unstable diagnostic text. A broken Vulkan ICD therefore does not hide a
   working GL path. `NoDevice` means every candidate was attempted and every
   request failed. It is distinct from `NoAdapter`.
5. **If the benchmark decided, it decides.** A7: "The micro-benchmark is the
   one to trust, and the strings are the hint. A renderer string is a claim. A
   measured fill rate is a fact." The other two verdicts are still computed
   and still recorded, and they are not consulted.
6. **Otherwise the adapter type, then the renderer string.** If both abstain
   the GPU candidate is kept, because a figure that landed between two bands
   set an order of magnitude apart is itself evidence that something real
   executed.
7. **Hardware resolves the candidate's tier, A or B. Software resolves tier
   C.** That single line is the whole defect this exists to prevent.
8. **The override applies last**, clamped to what is constructible.

## The fill-rate measurement

### What the workload is

`crates/ocelli-render/src/fill_rate.wgsl`. One oversized triangle covering the
whole viewport, into an offscreen `Rgba8Unorm` texture, with a fixed 64 ALU
steps per fragment, repeated a fixed number of passes, one `queue.submit`.

Fragment throughput is what separates a software rasteriser from a real
adapter by orders of magnitude, and it is also what a stack viewport actually
spends its frame on.

**Nothing is read back.** No `map_async`, no readback buffer, and the target
carries `RENDER_ATTACHMENT` and no `COPY_SRC`. Decision D3 says pixels never
cross the boundary, and a readback would also measure transfer rather than
shading.

### Three stages, and the warm-up is load bearing

| Stage | Size | Timed |
|-------|------|-------|
| Warm-up | 65,536 fragments | no, the figure is discarded |
| Calibration | 65,536 fragments | yes |
| Full | 16,777,216 fragments | yes, and only if the calibration did not EXCEED 2 ms |

**The three stages are a value, `probe::RUN_PLAN`, and not three call sites.**
`measure` builds the pipeline and hands `measure_with` a way to issue one run,
and `measure_with` walks the plan. That split is what makes the stages
assertable on a machine with no adapter, which deviation D-04 leaves the CI
floor as. The same figures are `ci/tier-thresholds.json`'s `warm_up_pixels`,
`calibration_pixels` and `full_pixels`, and
`the_recorded_workload_matches_the_checked_in_file` reads the file against the
plan so neither can move alone.

**The warm-up is not tidiness.** The first submission on a fresh device pays
for lazy pipeline compilation, driver initialisation and command-buffer setup.
Measured on an Apple M5 Max, twenty release runs in fresh processes: 5.4 to
9.3 ms for the first 65,536 fragments, median 6.1, and 0.32 to 0.70 ms, median
0.36, for exactly the same work immediately afterwards. That is a factor of
between 8.8 and 20.7, and the spread is this machine's noise rather than a
bound.

**What the warm-up prevents is a lost measurement, not a flipped verdict.**
There is no software band to fall into: `software_ceiling_pps` is `None`,
`ci/tier-thresholds.json` records it as `null`, and `FillRate::verdict` returns
`Unknown` rather than `Software` whenever the ceiling is absent, which the
section below states as well. Without the discard, the first submission's 5.4
to 9.3 ms for 65,536 fragments exceeds `CALIBRATION_BUDGET_NANOS` on every one
of those twenty runs, so `probe.rs` returns the calibration figure and the full
pass never runs. The recorded fill rate is then this machine's startup latency,
the benchmark abstains, and the resolver falls through to the adapter type and
the renderer string with a figure in the record that describes something else.

The two-stage split after that exists so a genuine rasteriser does not hang
startup. If the calibration exceeds its budget the full pass is never
attempted and the calibration figure is itself the answer. The comparison in
`probe.rs`'s `measure` is
`calibration.elapsed_nanos > CALIBRATION_BUDGET_NANOS`, so a calibration of
exactly 2 ms still runs the full pass.

### Completion, which is the awkward part

`Device::poll` blocks on wgpu-core backends and its own documentation says
"When running on WebGPU, this is a no-op." So the portable completion signal
is `Queue::on_submitted_work_done`, which sets an atomic flag, with
`Device::poll(PollType::Poll)` driving it natively.

The wait is bounded by the caller's clock at five seconds. In a browser the
callback arrives from the event loop and the poll does nothing, so an
unbounded loop would hang startup. On the timeout the probe reports **no
measurement**, the benchmark verdict is `Unknown`, and the combination rule
falls through to the two hints, which is exactly what it is for.

### The clock is the caller's

`resolve` takes `clock: &mut dyn FnMut() -> u64`, monotonic nanoseconds from
any fixed origin. `std::time::Instant` panics on `wasm32-unknown-unknown`, and
the alternative is a dependency reaching `performance.now()` inside
`ocelli-render`, which is the browser binding deviation D-12 says this crate
must not grow. Natively the caller uses `Instant`. In a browser it is the
shell's `performance.now()` delta coming across the boundary.

### The arithmetic is integer, and there is no cast in it

The comparison is not `pixels / seconds >= threshold`. It is

```text
pixels_shaded * 1_000_000_000  >=  threshold_pps * elapsed_nanos
```

widened to `u128` on both sides with `u128::from`. No float, so `float_cmp`
has nothing to say. No `as`, so HLD 27.3's cast review has nothing to find. No
rounding, so there is no rounding decision to get wrong. The widest inputs the
types allow are `u64::MAX` on both operands, and `(2^64 - 1)^2` is about
3.4028e38, inside `u128`. There is a test at that extreme.

A zero elapsed time is a clock with no resolution rather than an infinitely
fast adapter, and zero pixels measured nothing. Both are `Unknown`, because
the comparison alone would read both as `Hardware`.

## The recorded bands

`ci/tier-thresholds.json`, in the shape `ci/wasm-size-budget.json` set: a
recorded measurement with its provenance, never a constant invented in source.
`FillRateBands::RECORDED` in `caps.rs` carries the same two numbers, and the
test `the_recorded_bands_match_the_checked_in_file` is what stops them
drifting apart.

**The file states its provenance per figure**, because spike gate A7.3's rule
is "do not invent a number" and a recorded-but-not-consulted number must not
read as a trusted one.

| Figure | Value | Provenance |
|--------|-------|-----------|
| Hardware floor | 400,000,000 pixels per second | **Derived**, not measured. Roughly a quarter of the one measured figure |
| Software ceiling | absent | **Not measured.** No software-rasteriser figure can be taken on the machine this was recorded on |
| The measurement it was derived from | 1,671,627,015 pixels per second | **Measured**, Apple M5 Max on Metal, five runs within 17 percent |

**While the software ceiling is absent the benchmark never says `Software`.** A
low rate is `Unknown`, and the combination rule falls through to the adapter
type and then the renderer string. That is the same path a benchmark that did
not run takes, and it is stated here out loud because a benchmark that is
recorded and not consulted otherwise looks identical to one that is trusted.

Erring high on the floor is the safe direction. The defect D-07 exists to
prevent is a rasteriser being called hardware, never the reverse: a genuine
but slower GPU lands in `Unknown` and is then decided by its reported adapter
type, which is the designed fall-through.

Whether lavapipe even resolves as a fallback adapter under the pinned wgpu is
itself unproven and is F-X002's acceptance criterion, per A7.2.

## The operator override

A7 says "always allow an operator override" and nothing else. This is what it
is.

`Tier::from_override_str` parses `a`, `b`, `cpu` and `auto`, case
insensitively and with surrounding whitespace trimmed. An empty value and
`auto` both mean no override, so a deployment can set the variable
unconditionally.

```rust
pub enum TierRequest { Auto, Requested(Tier), Unrecognised }
```

**Three variants and not `Option<Tier>`**, because `auto` and a typo are
different answers. Folding them together would make a mistyped deployment
variable indistinguishable from a deliberate `auto`, which is the silent
ignore the override exists to prevent.

### What it may not do

| Requested | Constructible when | Otherwise |
|-----------|--------------------|-----------|
| `cpu` | always | n/a |
| `b` | the adapter whose device opened is an A or B candidate | refused, recorded, the measured tier stands |
| `a` | the adapter whose device opened is an A candidate | refused, recorded, the measured tier stands |

**Enumeration is not construction.** `ProbeOutcome::Opened` carries the one
adapter whose request succeeded. A failed A candidate remains diagnostic
evidence and cannot make tier A constructible after a B adapter opens.
`tests/classify_is_total.rs` asserts that every GPU result has an opened
adapter and that tier A has an opened A candidate.

**Forcing tier B onto a rasteriser the evidence called software is
deliberately allowed.** That is how the misdetection gets diagnosed on the
estate it happens on. It is recorded in `TierEvidence`, so it is never silent,
and `measured_tier` still says what the evidence found.

### A refused override is an outcome, not an error

`resolve` is infallible and this story introduces **no error type**. Giving a
refusal a code would put a successful resolution into the error space. That is
deviation D-07's own honesty rule applied to the resolver itself, and F-005's
`ErrorCode::Unavailable` keeps its distinct meaning, which is a feature saying
it cannot run on the resolved tier.

### The override's named user

`crates/ocelli-native`, both entry points. They read `OCELLI_TIER`, resolve,
and print the tier with its evidence. A value that is not valid Unicode is
an unrecognised override.

```text
$ OCELLI_TIER=b cargo run -p ocelli-native --bin ocelli-desktop
Tier B, decided by Override. OCELLI_TIER override: Applied(B).
  caps      compute false, max_tex_3d 2048, max_buffer 4294967295
  adapters  1 seen, device created true, measured tier Some(A)
  candidate "Apple M5 Max" on Metal, reported IntegratedGpu
  signals   benchmark Hardware, adapter type Hardware, renderer string Unknown
  fill rate 16777216 pixels in 10594500 ns
```

`AGENTS.md` forbids a feature flag with no named user, and an override no
caller passes is exactly that. The cost is that `bin/ocelli.sh native` step 1
starts linking wgpu, which is a real build-time change to a gate in the floor,
and it is accepted because the alternative is shipping an override nobody can
observe.

In a browser the value comes from the shell instead, because reading a query
parameter, a config endpoint or `localStorage` is DOM work and HLD section 10
puts DOM work in TypeScript. `ocelli-render` receives a parsed `TierRequest`
and reads no environment of its own.

## A build with no backend compiled resolves tier C and says so

Deviation D-33. The shipped native archive has no Metal compiled on Apple,
and on macOS it has no GL either, because reaching GL there needs the
`angle` feature. wgpu 30.0.1's `Instance::new` panics when the
platform-filtered set of compiled backends is empty, which that build is, so
`probe.rs` consults `wgpu::Instance::enabled_backend_features()` before it
creates any instance. An empty set resolves the same unprobed answer the
tier C override path resolves, with `NoAdapter` as the recorded reason and
no device, because there is nothing for a device to be. The same guard sits
in front of `resolve_webgl` and `resolve_native_gl`, where it returns the
no-adapter result rather than reaching the panic.

Measured on an Apple M4 Max on 2026-11-07, the binary `bin/ocelli.sh native`
step 6 links and runs:

```text
$ target/release/ocelli-desktop
Tier Cpu, decided by NoAdapter. OCELLI_TIER override: NotRequested.
  caps      compute false, max_tex_3d 0, max_buffer 0
  adapters  0 seen, device created false, measured tier Some(Cpu)
  backends  none compiled for this target
  signals   benchmark Unknown, adapter type Unknown, renderer string Unknown
```

The `backends` line is the cause of the `NoAdapter` above it: a machine with
backends compiled and no GPU attached prints the same `NoAdapter` and the
same zero adapters, and only this line tells the macOS user of the shipped
build that their hardware is not the problem. `probe.rs`'s guard records it
on the evidence, because the resolver never reaches an instance to observe
it.

Development is unchanged. The same crate built with its default features
resolves `Tier A, decided by Benchmark` on the Apple M4 Max through Metal,
because that build carries `ocelli-native`'s `default = ["metal"]`, which
forwards to `ocelli-render/metal` and so to wgpu. `ocelli-render`'s native
dev-dependency table is the test suite's restore, because
`cargo test -p ocelli-render` builds that crate without its dependents, and
`probe::tests::a_development_build_compiles_at_least_one_backend` is the test
that turns the removal of that restore red.

The three shipped compute families are region growth, display filtering
and modality frequencies. `KernelFamily::route` uses the resolved tier
and the compute capability together. Tier B and C select CPU before
building a compute pipeline. The viewer's display provider is independent
of that compute choice. A Tier B Fusion view uses WebGL2, while native local
statistics and stack tools can still use Rust CPU arithmetic.


## Filling `Caps`

Section 22's four fields, from the chosen adapter and **not** from section 7's
tier figures. The fourth field is `tier` itself, which the combination rule
above produces, so the table below has three rows rather than four.

| Field | Tier A or B | Tier C |
|-------|-------------|--------|
| `compute` | tier A with `COMPUTE_SHADERS` present | `false` |
| `max_tex_3d` | `Limits::max_texture_dimension_3d`, unclamped | `0` |
| `max_buffer` | `Limits::max_buffer_size`, unclamped | `0` |

Section 7's 2048, 256 and 256 MiB are **floors a feature may assume for its
tier**, not a ceiling to clamp the reported truth down to. Clamping would make
`Caps` lie in the direction of "we have less than we do", which is a different
lie but still a lie.

Tier C's three zeros are not a default. A tier C session has no device, so any
other value would be invented.

## The device is transient

The first probe device that opens is measured and dropped before `resolve` returns.
It never becomes a `GpuContext`, so **on the resolution path** there is never a
moment when two devices exist. The call sits inside `ocelli-render`, which is
the only crate permitted to make one, and `ci/check-device-ownership.sh` passes
unchanged.

**Recovery is the one path where two handles briefly coexist**, and this
paragraph made the claim without that qualification until the F-037 review's
third pass found it as the fifth copy. `GpuContext::recover` opens the
replacement before it replaces the context, so a refused rebuild leaves the
caller where it started rather than with no device at all. HLD section 31's
invariant is about two devices SHARING textures and is untouched. See
[gpu-ownership.md](gpu-ownership.md), which is where that reasoning lives.

`request_device` is asked for `Features::empty()` and the **adapter's own**
limits, never `Limits::default()`. A downlevel GL adapter does not meet the
WebGPU defaults, which is the whole reason tier B exists.

**The pinned wgpu documents two different answers to asking for more than the
adapter has, and this code depends on the one the implementation gives.** The
doc comment on `Adapter::request_device`, in wgpu 30.0.1's own source at
`src/api/adapter.rs:49` to `:56`, lists "Limits requested exceed the values
provided by the adapter" under `# Panics`. The same function's signature
returns `Result<(Device, Queue), RequestDeviceError>`, and the wgpu-core
backend converts the core error into `Err` rather than panicking, at
`src/backend/wgpu_core.rs:943` to `:948`, over the
`RequestDeviceError::LimitsExceeded` raised in
`wgpu-core-30.0.1/src/instance.rs:941`. The browser backend maps a rejected
promise the same way. The `Err` arm records the adapter and
`error.to_string()`, then tries the next
candidate. The text is explicitly unstable diagnostic evidence. Tests assert
the failed outcome and adapter identity rather than matching wgpu's wording.
Asking for the adapter's own limits means neither documented limit failure is
exercised here.

`probe.rs` puts candidate ordering, continuation after failure, successful
termination and exhausted termination in the production-used
`attempt_candidates` function. Its asynchronous operation is a generic
parameter with concrete wgpu and deterministic test instantiations today. This
keeps the device boundary direct and adds no mock trait. The deterministic
instantiation proves that a failed first candidate reaches the second and that
an all-failed run retains every attempt.

## SIMD, and the threads field that deliberately does not exist

### SIMD

`SimdSupport` is `Simd128`, `None` or `NotApplicable`, derived from
`cfg!(target_arch = "wasm32")` and `cfg!(target_feature = "simd128")`. It is
**a build fact reported honestly, not a runtime probe**, and the reason is
worth writing down: a module compiled with `simd128` will not instantiate on a
runtime without it, so by the time our Rust is running the answer is always
yes. There is no version of this that a Rust function can usefully ask.

The real runtime probe belongs in the shell, before the artefact is fetched.
`packages/core/src/capabilities.ts` exports `wasmSimd128Supported()`, which
runs `WebAssembly.validate` over a committed 29-byte module containing one
SIMD instruction. The bytes came from `wat2wasm` over a two-line `.wat`
reproduced in a comment beside them, never hand-typed.

`SimdSupport` is carried in `TierEvidence` and **not** in `Caps`. Section 22's
four fields are the four fields.

### Threads

`packages/core/src/capabilities.ts` also exports `sharedMemoryAvailable()`,
which is both of `typeof SharedArrayBuffer !== "undefined"` and
`globalThis.crossOriginIsolated === true`. It is a diagnostic for the support
surface and for F-006's harness, and it is the last place threads appear.

**Nothing on the Rust side has a threads field.** Not `Caps`, not
`TierSignals`, not `TierEvidence`. Decision D5 fixes the answer, deviation
D-07 restates it for a second reason, and the strongest way to hold a decision
is to leave nowhere to branch on it. A field would be a place for a future
story to write `if signals.threads` and mean it. There is no such field, so
there is no such line, and that is a stronger guarantee than a comment.

## Deviation D-14 and D-27, wgpu features

`ocelli-render` names `webgl` on both targets. wgpu 30.0.1's default set is
`std`, `parking_lot`, `dx12`, `metal`, `gles`, `vulkan`, `wgsl` and `webgpu`,
read from the pinned crate's own manifest, and `webgl` is not among them.
`gles` is the native GL backend rather than the browser one. Without `webgl`
the crate reaches WebGPU on wasm32 and cannot reach WebGL2 at all, and HLD
section 7's tier B could never resolve in a browser. A tier the resolver can
never return is not a tier.

D-27 sets the workspace entry to
`{ version = "=30.0.1", default-features = false }` because Cargo rejects a
member `default-features = false` while the workspace entry leaves the
defaults on. The version pin is still `=30.0.1`. Native `ocelli-render` names
the default backends plus `webgl`. wasm32 names `std`, `parking_lot`, `wgsl`,
`webgpu` and `webgl`, and drops `dx12`, `metal`, `gles` and `vulkan`. `glsl`
and `spirv` stay off.

The default `ocelli-wasm` build still depends on `ocelli-render` and on
`wgpu`. The decode-worker build does not. The attach export calls
`resolve_adapter` and is absent from that decode build. The F-039 release
module exported six functions and contains Naga. F-039 recorded that module
at 1,999,061 bytes. `ci/wasm-size-budget.json` records 2,151,196 bytes,
measured by F-050 on 2026-10-27. F-110 measured the render module at
2,171,133 bytes on 2026-11-03, inside the 5 percent ceiling, and did not edit
that file. The functions the render module exports are listed in `docs/lld/build-targets.md`. Cold
start was not remeasured. The 2.3 ms figure is still the F-006 measurement of
the earlier module.

## What this story deliberately does not do

- **It does not wire tier resolution into `ocelli-wasm`.** That is F-004's
  limit. F-039 later added that edge, described above.
- **It does not create a long-lived device.** The probe device is transient
  and `GpuContext` is still built by whoever owns one. **F-037 has since built
  the long-lived one**, as `probe::resolve_adapter` plus
  `ResolvedAdapter::open`, and the probe device is still transient: F-004's
  `resolve` is now a one-line call into a shared `detect`, and the probe's
  device and queue are dropped inside it before anything opens the second one.
  See [gpu-ownership.md](gpu-ownership.md) for the lifecycle. F-039 is E6.3 in
  S13 and is OffscreenCanvas.
- **It does not render on tier C.** This story resolves the tier. Rendering on
  it is F-X001 to F-X004.
- **It does not amend `docs/spikes/A7-tier-c.md`.** The `Gallium` narrowing is
  recorded above and the amendment to a resolved spike is a separate reviewed
  change.

## The guards this adds

**Not for F-X009, and this line used to say they were.** F-X009's census scans
`scripts/`, `ci/`, `.githooks/`, `bin/` and `tools/`, and `docs/lld/guards.md`
says `crates/` is deliberately absent, because a runtime refusal inside a crate
is that crate's story's test rather than that harness's. The census prints that
boundary on every green run. **Every row below names a file under `crates/`
except one, which names `packages/core/src/capabilities.test.ts`, so F-X009
watches none of them.** The claim is written that way rather than as two
counts because it was written as two counts, seventeen and eighteen, and the
table has grown four times since without either number moving. The `Where`
column is what a reader checks it against, and it needs no arithmetic.

That was worse than the stale cross-references already corrected elsewhere in
this directory, because it did not merely point at the wrong harness. It named
as the covering harness the one thing that prints, every time it runs, the
bucket it does not scan.

What actually runs these is `bin/ocelli.sh gate test` for every row whose
`Where` is under `crates/`, and `gate packages`, which is where `npm run test`
lives, for the one under `packages/`. Both are in the CI floor. What tests THEM
is a review pass mutating the code each row covers and confirming the row goes
red, which is HLD 27.3's third bullet and is recorded per row in
`.claude/reviews/`.

| Guard | Where | What it refuses |
|-------|-------|-----------------|
| `the_recorded_bands_match_the_checked_in_file` | `caps.rs` | `FillRateBands::RECORDED` drifting away from `ci/tier-thresholds.json` |
| `classify_is_total_and_never_invents_a_tier` | `crates/ocelli-render/tests/classify_is_total.rs` | Tier A without an opened A adapter, tier B without any opened candidate, tier C with a non-zero `Caps`, an empty `NoDevice` failure list, or a panic on any generated probe outcome |
| `candidate_indices_are_ordered_for_fallback` | `caps.rs` | Reversing the attempt order, putting B before A, changing the device-type preference, losing enumeration-order tie breaking, or attempting `Backend::Noop` |
| `all_failed_candidates_resolve_no_device_with_every_attempt_recorded` | `caps.rs` | Discarding a failed adapter, collapsing all-failed into `NoAdapter`, or losing unstable diagnostic text from the evidence record |
| `a_failed_a_followed_by_an_opened_b_clamps_overrides_to_the_opened_adapter` | `caps.rs` | Letting a failed A candidate make tier A constructible after a B device opened, or refusing the working B fallback |
| `a_successful_adapter_classified_as_software_resolves_cpu` | `caps.rs` | Continuing adapter selection after a device opens instead of applying the existing software-evidence rule to that opened adapter |
| `a_failed_first_attempt_continues_to_the_successful_second_candidate` | `probe.rs` | Stopping the production-used attempt loop after the preferred candidate fails |
| `exhausting_the_attempt_loop_retains_every_failure` | `probe.rs` | Ending an all-failed production-used attempt loop before every ranked candidate has been attempted and recorded |
| `each_a7_software_renderer_string_resolves_cpu` | `caps.rs` | **Any single** A7 renderer string being dropped from the list, and an entry added to it with no case of its own. Each row is a whole renderer string paired with the one entry it stands for, the rows are asserted equal to the constant in order, and each row is asserted to match its own entry and no other. Until the fifth review pass the `gallium` row read `"Gallium 0.4 on llvmpipe"`, which matches `llvmpipe` on its own, so the entry-by-entry claim this row makes was not true of `gallium` |
| `the_a7_list_is_seven_lowercase_entries` | `caps.rs` | An entry added in mixed case, which the lowercase match would never find |
| `the_renderer_string_match_is_case_insensitive_and_covers_every_field` | `caps.rs` | Any one of `name`, `driver` and `driver_info` leaving the haystack. Each field carries an A7 string on its own with the other two clean. Until the seventh review pass only `driver_info` did, and `driver` is `String::new()` in every fixture, so dropping it was invisible while this row's own name claimed three fields |
| `the_evidence_records_the_signals_it_was_given` | `caps.rs` | `adapters_seen`, `fill_rate` or `simd` dropping out of `TierEvidence`. Three adapters rather than one, a measurement rather than none, and a `simd` a native build cannot produce, so no field can be satisfied by the value a fixture would have given it anyway |
| `an_override_of_cpu_short_circuits_every_other_signal` | `caps.rs` | The tier C short circuit measuring anything, and separately the record simply never carrying a measurement. It classifies the SAME signals under `Auto` as well, so `fill_rate == None` here means short-circuited rather than never recorded |
| `the_fragment_count_is_every_texel_once_per_pass` | `probe.rs` | The `passes` factor leaving `pixels_shaded`. Asserted against figures computed by hand from what the workload draws, through the production `fragments`, and three of the rows have a `passes` above one. Dropping the factor divides a real adapter's measured rate by sixteen, which pushes hardware under `hardware_floor_pps` into a silent tier C demotion |
| `the_full_pass_runs_at_the_budget_and_not_past_it` | `probe.rs` | The calibration budget's comparison moving off the boundary. The rule is "took longer than this", so a calibration exactly at the budget still affords the full pass. Driven through `full_pass_is_affordable`, because `measure` needs an adapter that deviation D-04 leaves the floor without |
| `a_slow_first_submission_does_not_stop_the_full_pass` | `probe.rs` | The warm-up run being removed. It issues `RUN_PLAN` against a stand-in that reports 6.1 ms for the first submission and 0.36 ms afterwards, which are the two medians of the twenty recorded runs, so without the discard the calibration inherits a figure over the budget, the full pass never runs, and the recorded rate is startup latency about seventeen times too low. That demotes a hardware adapter to tier C, which renders nothing and presents as a slow viewer. Three statements said the warm-up was load bearing and none of them was an assertion |
| `a_measurement_issues_the_warm_up_the_calibration_and_the_full_pass` | `probe.rs` | The full pass running at the calibration's size, and any stage leaving the sequence. The three fragment counts are asserted as `ci/tier-thresholds.json`'s literals rather than rebuilt from the constants |
| `an_unaffordable_calibration_stops_before_the_full_pass` | `probe.rs` | The budget ceasing to gate the full pass, and the warm-up being gated by it. The warm-up is a discard rather than a stage the budget decides |
| `a_calibration_that_reports_nothing_yields_no_measurement` | `probe.rs` | A calibration that could not be taken being papered over. Two runs are issued and no figure comes out, so the combination rule falls through to the two hints |
| `a_full_pass_that_reports_nothing_keeps_the_calibration` | `probe.rs` | `.or(Some(calibration))` leaving the end of `measure_with`. The full pass is 256 times the work and the one that can reach `COMPLETION_TIMEOUT_NANOS`, so its failure is the likely one on a slow adapter, and dropping the fallback throws away a calibration already taken and affordable. `classify` then falls through to the two hints with one signal fewer than the probe actually produced |
| `the_two_failure_points_do_not_give_the_same_answer` | `probe.rs` | The two failure paths collapsing into one. A calibration that fails is no measurement and yields `None`, a full pass that fails yields the calibration, and an implementation returning either answer for both satisfies exactly one of the two rows and not this one |
| `the_recorded_workload_matches_the_checked_in_file` | `caps.rs` | `RUN_PLAN` and `ci/tier-thresholds.json`'s `warm_up_pixels`, `calibration_pixels` and `full_pixels` drifting apart. That file says a figure taken with a different workload is a different measurement, so the workload is part of the 400,000,000 floor's provenance |
| `the_recorded_workload_names_the_shader_the_probe_compiles` | `caps.rs` | The OTHER three `workload` fields drifting, which were guarded by nothing until the S03 review's ninth pass: `alu_steps_per_fragment` against `probe::FILL_RATE_ALU_STEPS`, `target_format` against the `Debug` spelling of `probe::TARGET_FORMAT`, and `shader` against the CONTENT of `probe::WORKLOAD_WGSL` rather than against the path merely resolving. All five fields are the 400,000,000 floor's provenance by that file's own note, not three of them |
| `compute_is_available_on_tier_a_with_adapter_support_and_nowhere_else` | `caps.rs` | `compute_available`'s `&&` becoming `||`, or either term being dropped. All six combinations of `caps.compute` and the three tiers, so the row that breaks in each direction is named rather than implied |
| `exactly_one_of_the_six_combinations_permits_compute` | `caps.rs` | The same predicate, counted rather than enumerated. An `||` permits FOUR of six, not five: three rows carry `caps.compute`, two carry `Tier::A`, and the union of `3 + 2 - 1` is four, measured by running the test against the `||` and reading `left: 4` from the assertion. Ignoring the tier permits three, ignoring `caps.compute` permits two, and exactly one is correct, so 1, 2, 3 and 4 still separate all four implementations |
| `a_real_mesa_gpu_that_both_hints_abstain_on_is_demoted` | `caps.rs` | The `gallium` narrowing being restated as complete. It asserts the demotion that survives it as well as the containment it provides |
| `a_gl_adapter_reporting_compute_shaders_is_still_a_b_candidate` | `caps.rs` | The boundary between the two GPU tiers being read off the downlevel flags rather than off the backend. HLD section 7 names tier B by its API, so a native GLES adapter reporting `COMPUTE_SHADERS` is still tier B. The proptest cannot cover this and must not be asked to: its `a_candidates` count calls `candidate_tier`, so on that branch the property is a tautology |
| `the_adapter_type_signal_speaks_only_where_a7_licenses_it` | `caps.rs` | `VirtualGpu` or `Other` being read as a claim in either direction. A7 licenses the signal "where a fallback adapter identifies itself as one", and `SOFTWARE_RENDERER_STRINGS`'s stated residue leans on `VirtualGpu` abstaining |
| `a_virtual_gpu_does_not_out_rank_a_software_renderer_string` | `caps.rs` | A virtualised adapter keeping a GPU tier on a device-type claim, ahead of a renderer string that named a rasteriser |
| `the_device_type_preference_is_strict_at_every_step` | `caps.rs` | Any step of the device-type order being reordered, in either list position. The rank decides which adapter's limits and renderer string reach `Caps` and `TierEvidence`, so a wrong order is a wrong record and not only a wrong preference. `the_ranked_adapters_own_limits_are_the_ones_recorded` is the record half |
| `an_exact_tie_is_won_by_the_earlier_adapter` | `caps.rs` | Two adapters of equal class and equal device type resolving by enumeration order, which moves with a driver update or a hotplugged display |
| `the_override_parser_accepts_exactly_its_four_words` | `caps.rs` | An alias being ADDED to `from_override_str`. Every string of at most three characters over `[a-z0-9-_]` is refused except `a`, `b`, `cpu` and the empty string, so `OCELLI_TIER=c` cannot come to mean tier C on one deployment and be refused on the next |
| `rejects the same module with one byte of its SIMD opcode broken` | `packages/core/src/capabilities.test.ts` | The committed probe module being replaced by a valid non-SIMD one that validates for the wrong reason |
| `the_override_variable_is_named_once` | `crates/ocelli-native/src/lib.rs` | `OCELLI_TIER` being spelled two ways |
| `workload_dimensions_are_not_interchangeable.rs` | `crates/ocelli-render/tests/ui/` | `Edge` and `Passes` collapsing back into a pair of `u32`s, which is what made `run(device, queue, &pipeline, passes, edge, clock)` compile. F-037. It compiled because no test reaches `measure`'s closure, **not** because the numbers agree: `fragments` is `edge * edge * passes` and is not symmetric, so the calibration drops from 65,536 fragments to 256 and the full pass from 16,777,216 to 262,144. `fragments` and `run` take the same transposed pair, so the reported numerator matches the trivial workload shaded and nothing internal disagrees, and only a real adapter's measured rate collapses. `probe::measure_with` carried this as a declared open residue for nine review passes and it is now a compile error. Measured: transposing the call site is `E0308` |
| `tiers_a_and_b_open_a_device_and_tier_c_does_not` | `caps.rs` | `opens_a_device` ignoring the tier. All three named, because a predicate returning `true` unconditionally satisfies the first two rows. A tier C session that held a device would hold one nothing renders through |
| `an_unknown_loss_recovers_and_a_destroy_does_not` | `caps.rs` | `recovers_from` ignoring the reason, in either direction. Both rows named for the same reason. Getting `Destroyed` wrong makes a shutdown path rebuild behind itself |
| `exactly_one_loss_reason_recovers` | `caps.rs` | The same decision, counted, so an implementation answering the same for both reasons fails here as well as above. It does **not** catch a third `DeviceLostReason`: the array it counts over names two variants, so a third would simply not be tested. What catches a third is `recovers_from`'s match having no wildcard arm, which makes it fail to compile, and no runtime test substitutes for that |
| `the_first_loss_reported_is_the_one_kept` | `gpu.rs` | `record_loss` losing its `is_none` guard. A second report about the same dead device would overwrite the reason `recovers_from` decides on, turning a recoverable session into one that refuses. It drives the production function rather than rebuilding the rule, which is why `record_loss` is a free function at all: reaching it through `GpuContext` needs a device, and this runs in the floor |

## F-042, the WebGL2 run

Production `detect` is unchanged. It still short-circuits CPU before any
instance, then asks for an adapter with no surface. `request_device` still
passes `adapter.limits()`.

`resolve_webgl` is the tier B probe. It builds a GL-only instance, so
`BROWSER_WEBGPU` is absent and the browser path cannot collapse onto WebGPU.
WebGL2 `request_adapter` needs a compatible surface, so the surface is created
before the adapter request. `GpuContext::attach_target` cannot do that,
because it needs a device that does not exist yet. The probe device is still
dropped before the long-lived `open`.

On wasm that instance sets `GlFenceBehavior::AutoFinish` and passes that
value into detection. wgpu-types 30.0.1 documents it for WebGL `device.poll`.
Chromium clamps `clientWaitSync` to 0, so a normal fence makes
`PollType::Wait` return Timeout before the map callback runs. `AutoFinish`
marks the submission complete at submit. The readback still copies with
`getBufferSubData`. `fill_rate_after_wait` records a completion on the
default fence, including one the first poll already observes. It records
nothing when the fence value is `AutoFinish`, so this probe is not a fill
rate and `classify` does not record `DecidedBy::Benchmark` for it. The
benchmark stays unknown. The existing classifier then uses adapter type,
then the renderer string, then keeps the candidate. Production `detect`
passes the default fence.

The run was `node tools/tier-b/run.mjs` after
`wasm-pack build crates/ocelli-wasm --target web --out-dir target/tier-b-probe -- --features tier-b-probe`.
Playwright 1.62.1 came from `tools/oracle`. Chromium was launched with
`--use-gl=angle --use-angle=metal --ignore-gpu-blocklist --enable-webgl --enable-webgl2`.
SwiftShader was not used. The export is behind the `tier-b-probe` feature.
The named user is `tools/tier-b/run.mjs`. The measured module does not carry
it.

The script exited 0. Status `drew`, tier `B`, format `R32Float`, decided by
`AdapterType`. Renderer
`ANGLE (Apple, ANGLE Metal Renderer: Apple M4 Max, Unspecified Version)`.
LINEAR was `[0.0, 127.819565, 255.0, 63.909782]` against the CPU chain
`[0.0, 127.81955, 255.0, 63.909775]`. LINEAR_EXACT was
`[0.0, 127.5, 255.0, 63.75]` on both sides. Input -160 stayed `0.0`. The
centre-window gap stayed. The colour target was `Rgba32Float` and the
comparison multiplied the unit by 255. That readback is the test, not a
product path.

Native `resolve_native_gl` found no adapter. The ignored test printed
`native Backends::GL found no adapter. This is not a tier B run.` wgpu-hal
30.0.1's `gles` backend is Linux and Android with EGL. That miss is not a
tier B run.

## F-X002, the two GPU-less runs

Layer 1 is the adapter-free cargo test. This story does not rebuild it.

Layer 2 is `fallback_is_lavapipe` in `caps.rs` and
`crates/ocelli-render/examples/lavapipe_probe.rs`. The predicate matches
`lavapipe` and `llvmpipe` in the adapter name, driver or driver info, without
regard to case. `SwiftShader`, `Apple` and an empty string do not match. The
example requests an adapter with `force_fallback_adapter` and does not call
`request_device`. Exit 0 is a match. Exit 1 is some other adapter. Exit 2 is
no adapter. `gate gpu` does not run the example.

`scripts/lavapipe_layer.py` reads `ci/lavapipe-layer.json`. A missing file
means the probe is required. The only other accepted document is a drop with
a non-empty reason. `pass`, `skip` and an empty reason are refused. A drop
prints `layer 2 dropped: <reason>` and does not run the probe. The workflow
is `.github/workflows/lavapipe.yml`. It is not a job in
`.github/workflows/ci.yml`. Deviation D-04 is unchanged.

On this machine `cargo run -p ocelli-render --example lavapipe_probe` exited
2. The probe reported that Metal had no fallback adapter and that Vulkan
support was not compiled in. That exit is not a pass. No
`ci/lavapipe-layer.json` was written. The first `ubuntu-latest` run is the
measurement spike A7 asked for.

Layer 3 is `node tools/swiftshader/run.mjs`. It builds `ocelli-wasm` with the
`tier-b-probe` feature and launches Playwright Chromium from `tools/oracle`
with `--use-gl=angle`, `--use-angle=swiftshader` and
`--enable-unsafe-swiftshader`. It does not import the comparator and it does
not open the corpus. Exit 0 requires the renderer string to contain
`SwiftShader` and the tier to be C. A SwiftShader string with any other tier
is exit 1. Anything else is exit 3. `.github/workflows/swiftshader.yml` runs
nightly and on `workflow_dispatch`. It is not a pull-request job and it is
not a gate in `bin/ocelli.sh`.

The local run exited 0. Status `demoted`, tier `C`, decided by `AdapterType`.
Renderer
`ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device (LLVM 10.0.0) (0x0000C0DE)), SwiftShader driver)`.
The reason was `the WebGL adapter resolved tier C`. No pixels were compared.
The run is not the oracle and not lavapipe.
