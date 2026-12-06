# F-259 stopped implementation checkpoint

Status: in progress, stopped for the operator's move back to Mac.
This is a WIP checkpoint, not a ready-for-integration handoff and not a
completion or verification receipt. No independent review has run.

- Worker: Codex, task f259_recompression.
- Branch: work/f-259-codex.
- Base and current HEAD: 70d7f4604cddc29319ed2e3fbfea558caa13a037.
- Linux worktree: /tmp/ocelli-s50-workers/f-259.
- Canonical repository: /home/atulsharma/Documents/projects/tensorbee/ocelli.
- Claim and sprint totals remain owned by the coordinating agent.
- No commit or push was performed by this worker.
- No browser/GPU lease was taken. All launched test processes have stopped.
- No DICOM, patient data, compiled output or new binary fixture was added.

## Expanded qualification, 2026-12-05

The operator approved the exact dependency expansion recorded in the design.
This supersedes the narrow patch scope described in the preceding Mac
checkpoint. It is still an unfinished worker checkpoint. The registry
continues to refuse .111.

### Grid slice

- Authenticated the original `jxl-grid` 0.6.2 archive, both notices and its
  14-file inventory. The patched grid keeps 32-byte alignment and checks
  dimension, padding and element-size arithmetic. It charges the full
  reservation before its fallible vector allocation and refunds the charge
  on failure or when the owner drops. The original audited unsafe files are
  byte-identical, accounting for the same 107 dependency constructs.
- Attached JBR's three coefficient grids to the existing frame tracker.
  The tracked synthetic JPEG XL fixture reconstructed identical JPEG bytes
  at the exact observed grid limit. Reducing the limit by one byte reached
  the JBR resource refusal without writing the JPEG sentinel. Successful and
  refused attempts both returned the charged capacity.
- The unpatched vendor failed the added dimension and reservation overflow
  controls through panics, own exit 101. All 40 grid tests passed after repair
  with the workspace lock in scratch. The 76-byte per-grid and 75-byte
  one-short control checks alignment padding, overlap, clone and drop, and a
  Vec capacity overflow control checks backing reservation rollback.
- The exact pin check now binds the grid and JBR inventories, notices,
  provenance texts and altered files from outside those trees. It also
  verifies one graph-wide local identity in the manifest and lock. The three
  new pin tests distinguish authentic bytes from tampered records, notices
  or source, and refuse a second registry identity.
- The named content, prose, unsafe and provenance gates passed. Native
  regression subsets passed 30 JPEG XL cases with the long malformed sweep
  excluded, 13 JPEG and 22 registry cases. The codec wasm32 compile check and
  workspace pin check passed. No actual wasm runtime or browser ran.

### Brotli slice

- Authenticated the original `brotli-decompressor` 5.0.3 archive, its notice
  and 37-file inventory. The exact graph uses its default standard-library
  features. Its 58 published unsafe constructs are unchanged, with the
  optional unsafe and FFI features off on the codec route.
- The vendor patch checks the capacity before using a context map table,
  either block tree or a Huffman tree group's allocation. A selector refuses
  each allocation in the published ordinary compressed input in turn. That
  control panicked with original decoder source, exit 101, then passed with
  the patch. All 32 vendor library tests passed. Each injected refusal
  is an allocator failure on a valid stream. No hostile payload or unapproved fixture was added.
- JBR's complete-payload path uses fallible borrow-scoped allocations
  sharing one budget for header charges, the fixed state, state buffers
  and the exact decompressed output. It releases the decoder state before
  returning the auxiliary bytes and rejects incomplete or trailing data.
  The existing streaming entry stays callable for transitive consumers.
- The private codec fixture accepts its exact workspace cap and 18 bytes
  of decompressed auxiliary data, refuses both bounds one byte short,
  and reconstructs the original JPEG exactly with no shared-route changes.
  The codec also compiled for wasm32. This is not whole-route cap, actual
  peak, abort or built wasm runtime evidence.

### Baseline JPEG sample and parser checkpoint

- Authenticated the pinned `jpeg-decoder` 0.3.2 archive against its original
  lock checksum. Its 41-file inventory, published manifests and both notices
  are retained. The pins check covers all changed and original bytes and a
  single local graph identity. The 16 published unsafe constructs are
  unchanged.
- The baseline sample operation checks its live planes, coefficient rows and
  replacement overlap, conversion rows and output before allocating those
  buffers, then uses the immediate worker. The ordinary decoder retains its
  existing public route and its metadata collection. The bounded operation
  preserves JFIF and Adobe color signalling and skips unused APP metadata.
- The synthetic 96 by 64 color fixture accepts the hand-computed
  31,296-byte sample cap and refuses 31,295. It produces the same bytes
  as the existing baseline decoder. The existing valid-input baseline
  selection passed both controls at the final source, including the
  independent corpus-truth comparison and metadata behavior. The
  wasm32 all-target compile check and exact pin check passed.
- This is a sample-scratch and parser allocation checkpoint. It does not
  qualify the combined 64 MiB baseline phase, measure whole-route peaks,
  clear independent review or prove runtime behavior in the built worker.
  Registry admission remains unavailable.

### Combined baseline workspace

The synchronous baseline API reserves the parser's owned buffers before
passing the remaining bytes to sample preflight. The caller can lower the
64 MiB combined limit. The parser reservation includes active and staged
Huffman tables, fixed skip scratch, frame and scan storage, and the
worker and upsampler bookkeeping. The sample bound counts the live planes
plus the larger of the coefficient-row or color-conversion ownership group.
The ordinary decoder entry point is unchanged.

On this Mac, the existing valid synthetic 96 by 64 4:2:2 fixture requested
48,616 parser bytes and 31,296 sample bytes, totaling 79,912. It accepted
79,912 bytes and 64 MiB, refused a 79,911-byte budget and matched the
existing baseline decoder's pixels. The ordinary baseline corpus
comparison passed. These are requested buffer bounds, not allocator,
stack high-water or process footprint measurements.

### Reconstruction group workspace

The complete-payload path carries its unspent workspace from the charged
header and retained decompressed bytes. JBR reserves the maximum of the
LF transfer's two live containers and the group decode's retained LF and HF
descriptors, borrowed views and one pass parameter batch. These vectors
reserve fallibly. The HF pass shares the frame grid tracker with the
retained coefficient grids. Fixed sampling, prediction and quantization
buffers replace their heap storage.

On the existing valid 96 by 64 RGB8 synthetic JPEG XL fixture, the JBR
group descriptors requested 1,344 bytes on this Mac, with the existing
479,232-byte cap on separate grids. The 24 MiB workspace and 18-byte
auxiliary limit admitted the fixture. Restored bytes exactly matched the
original synthetic JPEG. These figures cover only the named reservations.

### Huffman and scan workspace

The reconstruction context now owns fixed Huffman table slots. Table
construction reserves its temporary capacity against the original
workspace. An entropy scan writes through a 4 KiB staging buffer.
Progressive refinement reserves one event buffer from the scan block
count and the existing EOB run limit, and clearing the run reuses that
reservation. The scan and marker checks apply after charging the
retained context and group containers.

The unchanged valid synthetic JPEG XL fixture reconstructed the exact
original JPEG through a sink capped at the original size. Its largest
write was 637 bytes. The fixture is baseline JPEG, so it covers the
ordinary scan and Huffman output. It supplies no progressive
reconstruction runtime result.

### Pinned upstream allocation owners

- `jxl-oxide` 0.12.6 keeps its input and frame-offset vectors.
- `jxl-frame` 0.13.3 builds the TOC and retained `GroupData` descriptors.
  The TOC owns both initial and reordered size, offset and order arrays.
  These allocations are upstream of the reconstruction context's budget.
  Group payload buffers are separately fallible and charged to the
  frame tracker through `GroupData::ensure_allocated` when the tracker
  is supplied.
- VarDCT dequantization matrices, pass-code vectors and JPEG XL header
  extension metadata remain distinct owners. The existing tracker does
  not account for their non-grid storage as a combined phase.

### Remaining scope

The complete .111 path still needs a budget for upstream JPEG XL parser
and VarDCT non-grid storage, plus evidence for the full carried limits.
Whole-route actual peaks, native abort and built wasm controls, consumer
observations and independent audit remain open.
No numerical limit or registry entry has changed.

The following sections preserve the earlier checkpoint on the original scope.

## Mac continuation

Status: in progress. The Mac worker resumed Linux checkpoint
`1f25c16a01b815851f03d7b1207a53a20fb14d0a` in its own worktree. The source
changes below are qualification work. There is no ready handoff, review
clearance, verification receipt or candidate registration.

- Replaced the estimated hash-table storage for monotonically encoded scan
  entries with fallible, precharged vectors. The checked increasing block
  indexes supply the binary-search ordering on both targets.
- Added an exact 24-byte header vector reservation and a 23-byte refusal,
  plus a scan lookup control. The APP0 type byte and fill byte in the
  companion JPEG independently account for an exact 18-byte decompressed
  metadata limit in the container test. A 17-byte limit refuses.
- Replaced the heap allocation for each block's AC scratch with one
  63-element array per scan. Added checked spectral and component indexes,
  group lookup and coefficient conversion on that path. The existing
  positive JPEG still reconstructs byte for byte.
- Ran the vendor tests in a scratch copy resolved against the workspace lock.
  The published lock could not be used in place because its older dependency
  required an unpack in the read-only Cargo cache. The tracked published
  manifests, lockfile and notices retain the archive bytes.

### Mac checks

| Selection | Exit and observation |
|-----------|----------------------|
| Workspace-lock vendor unit selection in a scratch copy | 0, five tests passed |
| Header allocation mutation in a separate scratch copy | 101, omitting the charge left 24 bytes unaccounted in the exact-limit assertion |
| Same header test after restoring the original source in that scratch copy | 0, one test passed |
| `bin/ocelli.sh test ocelli-codec --lib jpegxl_icc::tests` | 0, five tests passed |
| Unmodified Mac checkpoint, full JPEG XL integration suite | 130, interrupted at the coordinator handoff after 29 passing tests. The long .110/.112 malformed sweep was still running and has no result |
| JPEG XL integration tests excluding the long malformed sweep | 0, 29 passed, including exact reconstruction and .111 unavailability |
| JPEG and registry integration tests | 0, 13 JPEG and 22 registry tests passed |
| `bin/ocelli.sh clippy ocelli-codec` | 0 |
| `cargo check --locked -p ocelli-codec --target wasm32-unknown-unknown --all-targets` | 0, compile check only |

### Mac qualification blockers

- The pinned `jxl-grid` 0.6.2 `AlignedGrid::with_alloc_tracker` at
  `src/lib.rs:80` accounts for bytes and then uses an infallible vector
  allocation at line 94. Adding the tracker to the reconstruction grids
  would cap requested bytes and would still leave allocation failure able to
  abort. The same dependency also owns grids reached by the existing frame
  parser. The approved change only patches `jxl-jbr`.
- The pinned `brotli-decompressor` 5.0.3 initializes its context-map table
  without a fallible allocation check in `src/state.rs:387-419`. It also
  leaves the second block tree's allocation unchecked near
  `src/decode.rs:2847`, then passes the buffer to a Huffman reader and slices
  it in the next states. A capped allocator that returns empty storage
  on exhaustion cannot qualify this path by itself. A per-type, bounded
  pre-reservation approach needs a complete allocation schedule and its
  own exact-cap, malformed-input and peak controls.
- The pinned `jpeg-decoder` 0.3.2 bounds the final output in its existing
  API. `decode_scan` still allocates MCU-row coefficient vectors with
  infallible allocation at `src/decoder.rs:878` and
  `src/decoder.rs:1052`, outside the output cap and the approved vendor
  patch scope. A larger design must establish the baseline phase's
  fallible allocation contract too.

The limits are requirements of the approved design. A wider provider change
or a different version-qualified provider needs a design decision before
registration. Preserve the current .111 refusal. No browser/GPU, wasm runtime,
actual peak or codec abort evidence was acquired from the candidate.

The rest of this record describes the Linux handoff.

## Capability and boundary

JPEG XL JPEG Recompression UID 1.2.840.10008.1.2.4.111 remains known
unavailable. register_jpegxl_decoders still registers only .110 and .112.
No production code calls the reconstruction provider. The new strict
container preparation is qualification-only under cfg(test).
No wasm boundary or public pixel buffer contract changed. A/B/C still share
the existing image provider. No new unsafe code or pixel arithmetic was added.

## Owned changes

- Cargo.toml and Cargo.lock: exact direct jxl-jbr 0.2.1 and jxl-threadpool
  1.0.0 dependencies with default features off, vendor exclusion and one
  graph-wide patch for jxl-jbr.
- crates/ocelli-codec/Cargo.toml: direct dependencies behind the existing
  image feature.
- crates/ocelli-codec/src/jpegxl_icc.rs: shared checked container walker
  gains a box inspection callback. Existing raster preparation skips boxes
  as before. Separate test-only preparation admits exactly one nonempty
  jbrd, rejects unsupported metadata before copying and enforces an input cap.
- crates/ocelli-codec/tests/jpegxl.rs: exact original-JPEG reconstruction
  qualification control through the existing dependency entry.
- vendor/jxl-jbr-0.2.1: original published package plus the four-file WIP
  source patch, original-file inventory and PATCH-PROVENANCE.md.
- This checkpoint. Ignored local progress mirrors it.

No shared sprint ledger, catalogue.py, docs/lld/README.md, benchmark,
viewer UI, Use, More, source-policy or capability documentation was changed.
Those documents still correctly describe .111 as unavailable.

## Partial primitives and limits

The vendor patch adds try_parse_with_data_limit and try_parse_with_limits.
They cap declared aggregate APP/COM/intermarker/tail bytes before Brotli
creation and cap actual cumulative output before copying into a fallibly
growing Vec. Brotli close validates completion. LimitExceeded is distinct
from malformed input at the provider boundary.

The latest draft also charges reconstruction-header vector/hash allocation
requests conservatively before fallible reservation. Temporary buffers remain
charged. The original streaming API remains callable. Header-budget limits
have not been independently boundary-tested or measured. Standard HashMap
storage assumptions need audit on native and wasm. These primitives do not
supply the full working-set bound required by the approved plan.

DHT and DQT missing terminators now refuse rather than expect. Empty DHT
encoded length and skipped table handling are patched. Huffman counts and
oversubscription are validated before value allocation. Remaining marker,
component, quantisation, coefficient and scan indexing/arithmetic still need
full reachable-graph audit. Existing reconstruction grid allocations still
use tracker=None. Native panic interception cannot qualify those abort paths.

## Source and legal provenance

The existing Cargo cache archive was verified before extraction:

- jxl-jbr 0.2.1 archive SHA-256:
  e35d032bcec660647828527ff42c6f5776d2fd44b8357f9f6d9ac6dc07218e46.
- VCS revision: f37ac036ef3b6b74be3c76e88fb5f371efeb5b07.
- Licence: MIT OR Apache-2.0. Both original notice files are retained.
- All 13 original files and exact changed-file hashes are recorded in
  vendor/jxl-jbr-0.2.1/PACKAGE-INVENTORY.sha256 and PATCH-PROVENANCE.md.
- Original manifests and published lockfile remain unchanged.
- The workspace lock now selects one patched jxl-jbr identity.
- The standing pin checker has NOT yet been extended for this package.
- Upstream PR 511 patch at b68f8d6af07503803a34bba353aca34f024b27f6 was
  read. It addresses empty-DHT underflow, distinct from the documented
  missing-is_last assertion. No upstream fixture was imported.
- Current DICOM PS3.5 2026e 8.2.15 table was checked against the plan.

The small existing tracked fixture does not reproduce the documented panic.
Unpatched jxl-oxide 0.12.6 and jxl-jbr 0.2.1 already restore it byte exactly
on this native host. This observed fact must stay separate from successful
adversarial and bounded-route qualification.

Synthetic input identities:

| Input | SHA-256 |
|-------|---------|
| jpegxl_recompression.jxl, 674 bytes | cc6fd453a1cb46e20b7720e530aa0a3d27942dcc768787f61562607b2d32ea9a |
| jpeg_baseline_rgb.jpg | 4627a183b3a1de1f862fd599f7a7f6445cd47b13115e6a4fe15c26c1d505c946 |

## Executed checks and own exits

Commands used PATH=/tmp/ocelli-s50-tools/bin:$PATH and
CARGO_TARGET_DIR=/tmp/ocelli-s50-targets/f-259. Rust is 1.97.1.
The final source was rustfmt-formatted only on the owned changed Rust files,
with skip_children=true to preserve unchanged published vendor sources.

| Command or selection | Source scope | Own exit and observation |
|----------------------|--------------|--------------------------|
| bin/ocelli.sh check ocelli-codec | latest header-budget draft, before formatting | 0, all targets checked |
| bin/ocelli.sh test ocelli-codec --lib jpegxl_icc::tests | latest formatted source | 0, five tests passed, including declared data-cap refusal and strict container controls |
| bin/ocelli.sh test ocelli-codec --test jpegxl recompression_dependency_restores_exact_original_jpeg | latest formatted source | 0, exact original JPEG bytes restored |
| Same exact-reconstruction selection | unpatched published dependency, earlier in this session | 0, same fixture already restores exactly |
| bin/ocelli.sh test ocelli-codec --test jpegxl | earlier vendor output/DHT patch before header-budget draft | 101, explicitly SIGTERM-stopped for Mac handoff, 29 tests had reported passing, malformed_jpegxl_never_panics was still running |
| cargo test --manifest-path vendor/jxl-jbr-0.2.1/Cargo.toml --offline --locked | vendor-only unit tests | 101, missing cached alloc-stdlib 0.2.2 from the original published lock, no unit test ran |
| Initial new API scaffolds | pre-implementation source | 101 compiler absence only, NOT semantic RED evidence |
| rustfmt --edition 2024 --config skip_children=true on six owned Rust files | final source | 0 |

The standing malformed test was allowed to run until it exceeded 60 seconds,
then was terminated after the operator requested stopping implementation.
No failure attribution or hang diagnosis was established. This interrupted
run is not a full jpegxl-suite pass.

Vendor-internal new unit tests exist for exact/one-byte-over writer behavior,
missing DHT terminators and empty-DHT length. They were not executed because
the published vendor lock references an uncached dependency version. Do not
count their presence as proof. No semantic mutation has run. No clippy,
wasm, release, abort, size, profile, oracle, corpus or independent review
claim was produced by this worker.

## Acceptance inventory and next owners

| AC | Disposition at stop | Next implementation or evidence owner |
|----|---------------------|---------------------------------------|
| AC1 | Exact small original-JPEG bytes observed, bounded registered route and mono/native-folder/worker canvas missing | F-259 author implements candidate then coordinates real consumers |
| AC2 | Partial output/header primitives only, full bounds and abort/wasm proof missing | F-259 author owns full allocation graph and native/wasm controls |
| AC3 | Existing .110/.112 registration unchanged, full jpegxl suite interrupted, focused source checks pass | F-259 author reruns native and portable controls |
| AC4 | Refusal/retry and stale publication browser regression missing | F-259 author implements worker.mjs after registration qualifies |
| AC5 | Integration viewer regression observation unrun | Integrator after shared UI work and final union |
| AC6 | No native-folder or built-worker tier observation acquired | Integrator coordinates exclusive browser/GPU evidence |
| AC7 | No capability prose update justified yet | F-259 author updates docs after admission and shared document ownership release |
| AC8 | No release instrument or allocation measurement acquired | Integrator owns benchmark files, F-259 author supplies qualified workload |

## Exact next implementation sequence on Mac

1. Restore this WIP branch and read the approved plan and this record.
   Preserve .111 non-registration. Reconcile claim state through the
   coordinating agent without changing sprint totals in the worker.
2. Run vendor unit tests using a scratch manifest and the workspace-resolved
   dependency versions, or fetch the exact published-lock dependencies.
   Do not rewrite the original vendor lockfile just to make tests run.
3. Add semantic header-limit exact/one-byte-over controls, actual allocation
   measurement and malformed-header cases. Audit every charged allocation,
   hash storage bound, integer conversion and temporary overlap on both targets.
4. Implement bounded Brotli state ownership with fallible allocation.
   brotli-decompressor 5.0.3 exposes custom allocators, but some initialization
   allocations lack an immediate empty-allocation check. Trace these before
   assuming a capped allocator can safely return empty memory. Default writer
   state remains unbounded and cannot qualify the route.
5. Thread checked reconstruction-grid and workspace accounting through the
   existing frame parser, coefficient grids, pass/scan vectors and scratch.
   Eliminate all reached malformed-input panics and overflowing arithmetic.
   Respect the approved separate 8/24/64/16 MiB and aggregate phase limits.
6. Build a private candidate from bare codestream plus the independent jbrd
   slice, one fully loaded normal VarDCT frame, empty metadata and no thread
   pool. Write to a capped JPEG buffer, drop phase-one owners, then delegate
   validated baseline JPEG to the existing decoder atomically.
7. Add independent synthetic mono/color, missing-terminator, empty-DHT,
   malformed, truncated, budget, dimension and original-process controls.
   Observe semantic RED, GREEN and a restored controlled mutation separately.
   Verify an admitted large frame and actual peaks, native release/abort and
   built wasm controls before enabling .111 registration.
8. Extend the standing vendor pin checker, its tests and catalogue probes.
   Coordinate catalogue.py with the integrator. Pin exact archive, inventory,
   notice, provenance and changed-source hashes. Update SOURCE-POLICY.md.
9. Only after those checks qualify the provider, wire registry and actual
   native folder/DICOMweb worker behavior, F-202 replacement fixture and the
   planned refusal/retry canvas regressions. Coordinate exclusive browser/GPU.
10. Finish planned release benchmark, docs, independent microscope loop and
    final staged feature verification. Only the invoked completion workflow
    may then produce a ready handoff or completion metadata.

## Handoff evidence boundary

This worker supplies unreviewed partial implementation and the bounded
observations above. The latest checks do not validate the final staged union.
There is no verification ledger receipt, completion metadata or ready handoff.
The coordinating agent may create an explicitly WIP checkpoint commit under
the operator's instruction, while keeping the story in progress.
