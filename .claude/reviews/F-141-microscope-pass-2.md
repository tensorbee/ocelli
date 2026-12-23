# F-141 microscope review, pass 2

**Reviewed:** Base commit `72570ae1fc63c54df7634034c9b2ff5fcf8d6b23` and repaired working changes. The reviewed blobs for the bulk codec, bulk tests and shared SR module were `63ba17ab4f95d7c7236955a1b344215919c59816`, `d7111cb62eb3ea9b5283ea6c50f497eab03d95b7` and `ba6a631c23feb0d69a021e6f4a24fdf965e4260d`. The plan and More disclosure were `439198eacd4ae91400cacc42d5354aef1e0d9327` and `48d7fa3a5a46f3e34f3d44a772010a42a4bd3ec6`.

**Author and reviewer:** Codex implementation agent `f141_impl` and independent Codex reviewer `f134_groundwork`.

**Result:** 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

- AC1 and AC2 replayed the literal and mixed nested cases, including 3,999 and 4,000 nodes, repeated tracking identity and ordered output. An independent probe used the public Part 10 group writer and reader, and the same group shape through bulk storage.
- AC3 replayed the impossible child claim alongside the later nonfinite value. A control with just the later numeric error returned `Item`, and the original document still decoded successfully.
- AC4 replayed both existing TypeScript consumer suites and contrasted the public Rust storage paths. The Part 10 group writer admitted a normal SCOORD3D point that reopened in the reader, and rejected an extreme finite point. Bulk preserved the exact f64 bits of the extreme value, negative zero and a subnormal.

## Evidence

Executed on macOS 27.0.1 arm64 with Rust 1.97.1 and Node 24.13.0.

| Command or control | Source and input | Evidence stage | Exit and observation |
|--------------------|------------------|----------------|----------------------|
| `bin/ocelli.sh test ocelli-dicom --test bulk_annotations` | Repaired DICOM crate and seven synthetic native cases | Executed | 0. Seven passed. |
| `npx vitest run packages/core/src/measurement-persist.test.ts examples/folder-viewer/src/mark-documents.test.ts` | Existing JSON persistence and viewer mark document consumers | Executed | 0. Seventy-seven passed. |
| Standalone Rust probe linked to the repaired crate | Synthetic count mutation, numeric-only mutation, valid recovery and ordered SCOORD3D group | Executed | 0. Both errors kept distinct, the valid document reopened, and the two storage tiers retained their coordinate range. |
| `node --test examples/folder-viewer/tests/browser/workflow-coverage.test.mjs` | Workflow catalogue and evidence binding validator | Executed | 0. Thirty-seven passed. |
| `git diff --check` | Working product diff | Executed | 0. |
| Malformed child count and extreme coordinate controls with the earlier implementation | Prior defects in pass 1 | Prior independent receipt | Both returned `Item`, exposing the late child check and inherited FL range. |

## Defects

None open.

- Pass 1 D1 closed. The reader now checks the claimed child count against the remaining node budget and minimum available bytes before materializing fields. It still checks the exact remaining span after reading the fields.
- Pass 1 D2 closed. Both bulk paths validate finite f64 coordinates. Existing Part 10 paths retain representability in FL. The independent group probe observed acceptance, refusal and exact recovery across both public entry points.
- Pass 1 D3 closed. More now names coded SR and Rust bulk storage at the 4,000-node boundary. The row retains its established GSPS workflow leaves and labels viewer annotation provenance as planned. The plan now includes More in the documentation impact, matching the reviewed README and LLD text.

## Smells

None found.

## Nitpicks

None found.

## Verified clean

The reader and writer preserve the ordered tree and v1 byte layout. Record and count refusals, depth 64 and 65, repeated tracking IDs, code tuples, references and coordinate encoding were covered. The coordinate policy differs only by the storage representation, and existing JSON and Part 10 admission still follow their own caps. The plan, README, DICOM ingest LLD, public API LLD and More now describe the same Rust storage scope.

## Limitations and handoff

The review did not exhaust the maximum encoded size or node count, simulate allocation failure, run the full browser evidence acquisition or perform staged feature verification. This review covers the repaired product. The lead owns the later append-only AS_BUILT entry and other completion records.
