# Ocelli

A Rust and WebAssembly medical imaging core for the browser. Rust core in
workers, TypeScript shell on the main thread, a deliberately narrow boundary
between them.

**cornerstone3D is our reference oracle, and we read it and learn from it.** It
is MIT licensed and in bounds. Phase 1 targets feature parity with **5.8.2**
and every frame is diffed against it before merge, which is a debt to
acknowledge rather than a rivalry to advertise. Keep that tone in anything
public. The HLD says v5.8.9 throughout and that version does not exist, which
is deviation **D-11**. A parity claim against a version nobody can install is
not a claim anyone can check, so the number here is the one the oracle pins.

**Read `.claude/WORKFLOW.md` before changing anything.** It wins on process.
`docs/hld/` wins on what to build.

## The thing to hold in mind

**The dangerous defect here is not the crash, it is the pixel that is quietly
wrong.** Quietly wrong code is produced by reasonable people making locally
reasonable choices, which is exactly what a competent agent does at speed.

The HLD's worked example, from `docs/hld/15-lut-chain.md` section 18.3: at the
centre of a soft-tissue CT window, VOI `LINEAR` and `LINEAR_EXACT` differ by
0.32 of 255. Invisible in a screenshot. Immediately visible in a pixel diff.
That single number is why the oracle is built before the code it validates.

## Architecture, in five sentences

The **shell** is TypeScript on the main thread: DOM, pointer events, the SVG
annotation layer, tool interaction state, framework bindings, DICOMweb fetch.
The **core** is Rust in workers: parsing, decode, the LUT chain, geometry,
rendering. **Three channels cross the boundary and nothing else**: typed
commands down, raw bytes into linear memory down, events up through a ring
buffer drained once per frame. **Pixels never cross it**, which is the main
architectural gain. **`wasm-bindgen` appears in exactly one crate**, which is
what makes the desktop and server targets new entry points rather than
rewrites.

## Standing decisions you must not relitigate

From `docs/hld/11-decision-log.md`. Raise a deviation in
`docs/hld/DEVIATIONS.md` rather than improvising around one.

| # | Decision |
|---|----------|
| D1 | Feature parity with a NEW API. Not a drop-in shim. |
| D2 | wasm-bindgen in one crate only. |
| D3 | Pixels never cross the boundary. |
| D4 | Events polled from a ring per frame, never a JS callback per event. |
| D5 | Single-threaded, one wasm instance per worker. Stable Rust, no SharedArrayBuffer. |
| D6 | WebGPU primary, WebGL2 a declared tier. Compute degrades, never fails. |
| D7 | The validation oracle exists before port code. |
| D11 | Chunked residency is the default path, not a fallback above a threshold. |
| D13 | The annotation type IS a DICOM SR content tree. |
| D14 | Claim MEASURED divergence, never bit-exact reproducibility. |

**Two numbering namespaces, and they nearly collide.** `D1` to `D14` above are
the HLD's own decisions. The hyphenated `D-NN` rows in
`docs/hld/DEVIATIONS.md` are places this repository departs from the HLD, and
that register is the count rather than any number written here, because a range
written here goes stale the first time a deviation lands. `python3
scripts/deviation_check.py` prints how many there are. **The two namespaces now
overlap in full**, since the register has passed `D-14`, so the hyphen is the
only thing telling `D-14` from decision `D14` and it is load-bearing rather than
a convention. **`D7` and `D-07` are different
things**: D7 is the oracle-before-port-code decision, D-07 is the CPU tier.
Always write the hyphen for a deviation.

## Tiers, and the one the HLD does not have

HLD §7 gives two, both GPU: **A** is WebGPU, **B** is WebGL2 through wgpu's
downlevel profile. Deviation **D-07** adds **C, CPU**, because §7 leaves a
machine with neither rendering nothing at all.

Every rendering or compute feature declares an answer for **all three**, and
"not applicable" is a legitimate answer that an omitted row is not. A feature
that cannot run on the resolved tier **reports unavailable**. It never quietly
produces a different result, which is §31's rule generalised.

Tier C reuses `ocelli-pixel` rather than reimplementing the LUT chain. §18
requires that arithmetic to exist exactly once, and a second copy behind a tier
check is the same defect as a second copy anywhere else, except that it only
runs on hardware nobody develops on. Spike gate **A7** (`docs/spikes/GATES.md`)
asked whether tier C is worth building at all and is resolved, outcome `Pass`,
so it is built. F-X001 to F-X005 are the stories, and
`grep -n '| X1\.' docs/sprints/BACKLOG.md` lists exactly those five, because X1
is the epic and the epic column is what identifies them. **Do not
grep the F-IDs.** `grep -c 'F-X00[0-9]' docs/sprints/BACKLOG.md` returns more
than five and the number RISES every time a story is filed: F-X006 to F-X009
are Y1 stories matching the same pattern, and further rows match through their
`Depends on` cell. Run both commands rather than trusting a number written
here. **This paragraph carried the number until the S03 review's fifteenth
pass**, and it went stale twice inside the single pass that rewrote the lines
around it, once for F-X019 and again for F-X020. A count in prose beside the
command that prints it is the shape this file keeps having to correct. This said F-X004 while `docs/spikes/A7-tier-c.md` said "see F-X004 and
F-X005", so the range here excluded the story that decides CPU volume
rendering.

## Hard rules

- **No patient data in git, ever.** The corpus lives under ignored
  `corpus/data`
  behind `corpus/manifest.tsv`. The pre-commit hook refuses staged DICOM by
  magic bytes as well as by suffix. No allowlist.
- **dwv, Horos and Grok must not be opened**, by a person or an agent. GPL-3,
  LGPL-3-plus-AGPL-3 and AGPL-3 respectively, and translating source into Rust
  is a translation. Take their ideas from DICOM PS3.3 and PS3.16 instead. Grok
  must not be depended on either, and
  `scripts/source_provenance_check.py` enforces all three.
- **No `unsafe`** outside `ocelli-wasm/src/ring.rs` and
  `ocelli-core/src/cast.rs`. rustc forbids it through `[workspace.lints.rust]`,
  every library root forbids it in doctests, and
  `scripts/unsafe_allowlist_check.py` audits what rustc does not reach. The
  first story that writes one of the two files follows the sequence in that
  script's docstring.
- **wgpu is pinned exactly.** Treat GPU code that compiles first try with
  suspicion. Agents confidently emit APIs that have not existed for two years.
- **Never re-type file content from tool output.** Tool output truncates and
  the truncation is silent. Edit in place.
- **Tests derive from the specification or the oracle, never from reading the
  implementation.** An agent asked to test a function will assert what it does,
  not what it should do.
- **Every function doing pixel arithmetic needs a fixture with hand-computed
  values citing its DICOM section.** This is the defect class that reaches
  patients.
- **No em-dash, no prose semicolon** in tracked prose or commit messages.
  `docs/hld/` is exempt, it is the author's text.

## Commands

```bash
bin/ocelli.sh check <crate>        # inner loop
bin/ocelli.sh gate --list          # what each gate covers
bin/ocelli.sh gate --floor         # what CI runs: no GPU, no corpus
bin/ocelli.sh gate --sprint        # sprint verification, every gate, no exception
bin/ocelli.sh gate --all           # everything, including oracle and corpus
bin/ocelli.sh wasm                 # wasm-pack build + size budget
bin/ocelli.sh oracle               # the differential harness (needs a GPU)
npm run dev                        # the folder viewer, the showcase
```

Everything runs natively. There is no container path, because a container has
no GPU and no browser and Ocelli needs both.

## What a human must actually check

`docs/hld/24-agent-code-standards.md` section 27.3, and it is not a formality:

- Every `as` cast and every rounding decision.
- LUT and geometry arithmetic against the cited specification section, **not
  against the comment above it**, which was generated by the same process as
  the code.
- That a new test would actually fail if the code were wrong. Mutate one
  constant, re-run, confirm it goes red.
- Any wgpu call against the pinned version's documentation rather than from
  memory.

## Current state

Early. S01 delivered the `ocelli-core` types and the corpus. S02 delivered the
build and packaging paths and the reference half of the oracle. S03 gave the
oracle a verdict, resolved the runtime tier, answered Appendix A gates A1 and
A2, and gave the repository's refusals a standing harness. That last one is
not "every guard": `python3 scripts/guard_census.py` prints the bucket watched
by nothing, and **it is empty today**, which this line said it was not until
S11's sprint review ran the command. The sentence is kept rather than deleted
because the bucket is a ratchet that may only decrease and the census refuses a
non-zero count once the sweep is recorded complete, so "run the command" is
still the instruction and only the answer moved. See
`docs/sprints/CURRENT_SPRINT.md` and `docs/lld/`.

What exists, in the order it matters:

- **The oracle, both halves.** `tools/oracle` renders every applicable corpus
  row through cornerstone3D 5.8.2 under headless Chromium on SwiftShader and
  writes reference pixels plus a metadata sidecar. F-011 added the comparator,
  so it now returns a per-view verdict against section 25.1's tolerances and
  can attribute a divergence to a side. The oracle compares an Ocelli native
  candidate against the cornerstone reference through compare produce and
  compare gate, and the pixel arithmetic is also validated by hand-computed
  fixtures. Detection is still proved by a declared mutation catalogue
  applied to real reference frames. `bin/ocelli.sh gate oracle` runs both
  halves, and the bare `bin/ocelli.sh oracle` is the reference half alone.
- **The corpus**, behind `corpus/manifest.tsv`, covering all nineteen image
  transfer syntaxes the codec registry knows and some of its sixteen video
  ones, both registry counts asserted in
  `crates/ocelli-codec/tests/registry.rs`. **No row count is written here**,
  because this line said 91 while the file held 92 and a number in prose
  beside the file that holds it is stale the next time a row lands.
  `tail -n +2 corpus/manifest.tsv | grep -c .` prints it.
- **`ocelli-core`**, the coordinate and value spaces, entries 1 and 2 of the
  first-ten-files list.
- **The codec registry and six decoder families.** Raw, RLE, JPEG, JPEG 2000,
  JPEG-LS, HTJ2K and JPEG XL. **Seven names, six families**, because Raw and
  RLE register together through `register_native_and_rle_decoders` and
  `crates/ocelli-codec/tests/registry.rs` says so. S11's sprint review changed
  the then-current five families to six and its next pass changed that count
  back, which is what counting names instead of `register_*` functions costs.
  **Seventeen of the nineteen known image transfer syntaxes are available**,
  and two are known and unregistered. Deflated Explicit VR Little Endian is
  unavailable by design: PS3.5 A.5 deflates the whole data set rather than a
  frame, so it is `ocelli-dicom`'s route under D-18. JPEG XL JPEG Recompression
  is unavailable until upstream fixes it: `jxl-jbr` 0.2.1
  `src/reconstruct.rs:457` panics in its DHT branch on a malformed codestream,
  which is jxl-oxide issue 512. `crates/ocelli-codec/tests/registry.rs` asserts
  the counts and both names.
- **The pixel pipeline**, all four stages of DICOM PS3.3 C.11 in `ocelli-pixel`,
  with the section 18.3 fixtures behind them, inversion resolved exactly once,
  and the colour transform applied exactly once against the decoder's own
  reported output space. F-240 applies the matrix and tone-curve ICC subset
  in `ocelli-pixel` and the native folder viewer: RGB display or input profiles
  with XYZ PCS and matrix colourants, using `curv` tone curves or `para`
  function types 0 to 4, convert to sRGB. The folder viewer keeps device RGB
  with a named notice for profiles outside the subset. GPU ICC remains
  explicitly unavailable.
- **Derived DICOM geometry**, per-frame plane, stack shear measured from the
  geometry rather than read from the gantry tilt tag, and calibrated against
  uncalibrated spacing kept distinct.
- **Every build target.** wasm through `wasm-pack` with a recorded size
  budget, the two native entry points, and a cross-target proof that the same
  eleven shared crates build for both. Eleven is `ls crates | wc -l` minus
  `ocelli-native`, which is native-only, and minus `ocelli-wasm`, which
  `bin/ocelli.sh` step 2 names separately.
- **The GPU device-sharing contract**, `GpuContext` in `ocelli-render` and
  `ComputeCtx` in `ocelli-compute`, section 38's Phase 1 hook.
- **The session's one long-lived `wgpu::Device`**, opened from the adapter the
  tier resolved on, with device loss an observable state and a recovery policy
  that rebuilds an `Unknown` loss and refuses a deliberate `destroy`. S11's
  F-037. `ocelli-render` is still the only crate that may create a device.
- **A budgeted LRU**, HLD section 20's `Budgeted` and `Lru<K, V>` with the
  three tiers of section 8 as a discriminant and a pressure signal. S11's F-031.
  The public value types are `DecodedFrame`, `CommittedFrame` and `Brick` in
  `ocelli-cache`, and `Volume` in `ocelli-volume`. An encoded byte run and a
  GPU texture are not among them.
- **The LUT chain's shader.** `crates/ocelli-render/shaders/voi.wgsl`, HLD
  section 18.4's uniform and the three window functions, agreeing with
  `LutChain::map_into` on a real adapter to two `f32` ULP at 255. S11's F-041.
  F-038 renders into a caller-supplied texture view and acquires no surface.
  Decision D7 still holds. The oracle compares an Ocelli native candidate
  against the cornerstone reference through compare produce and compare gate.
- **The npm packaging pipeline**, proven against a consumer outside the
  workspace.

Most of `docs/hld/` Part II is still unimplemented, so where this file and that
directory disagree about what exists, that directory is describing the target
and this one is describing today.

**This paragraph used to say "No pixel, LUT or geometry port code has been
written", and by S09 every word of that was false.** It was written when it was
true, qualified once in S03 when it stopped being true in the unqualified form,
and then left standing through S08's F-018, which wrote the modality and VOI
stages and the image plane, and S09's F-029 and F-020, which wrote the
presentation stage and derived geometry. **The S09 sprint review found it**, and
it survived four clean per-story reviews because no story in either sprint
touched this file and each review looked at its own diff.

What is true is narrower and is what D7 actually asks: **the oracle existed
before any of that code, and it compares an Ocelli native candidate against
the cornerstone reference through compare produce and compare gate.** The
pixel arithmetic is validated by hand-computed fixtures citing their PS3.3
section, which is the other half of section 27.2.
