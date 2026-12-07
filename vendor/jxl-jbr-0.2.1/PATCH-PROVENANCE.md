# jxl-jbr 0.2.1 qualification patch provenance

Status: unreviewed WIP for F-259. JPEG XL JPEG Recompression remains unavailable.
This record establishes package origin and candidate bytes. It supplies no
independent approval, total-memory qualification or completion receipt.

## Published package

- Package: jxl-jbr 0.2.1, MIT OR Apache-2.0.
- Package URL: https://crates.io/api/v1/crates/jxl-jbr/0.2.1/download
- Repository: https://github.com/tirr-c/jxl-oxide
- VCS revision: f37ac036ef3b6b74be3c76e88fb5f371efeb5b07
- Published archive SHA-256: e35d032bcec660647828527ff42c6f5776d2fd44b8357f9f6d9ac6dc07218e46
- Source was extracted from the existing Cargo cache after verifying that hash.
- PACKAGE-INVENTORY.sha256 covers all 13 original archive files, including the
  VCS metadata, both manifests, published lockfile and both licence files.
- Inventory SHA-256: 2491419148720607228c2795054d0d40435c9f6c8e434e9ef579b179c5efc6fe
- LICENSE-MIT SHA-256: 23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3
- LICENSE-APACHE SHA-256: 62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a

All original package files outside the six source files below match the
archive. The additions are this record, PACKAGE-INVENTORY.sha256 and
the bounded Brotli module.
The workspace patch selects one graph-wide jxl-jbr identity. The published
manifests, lockfile and licence bytes are unchanged.

## Candidate source changes

| File | Published SHA-256 | Candidate SHA-256 |
|------|------------------|------------------|
| `src/bit_writer.rs` | `e8b24eb929ebe2386ded32b930615d2797ad844b5f978ada5aeef2dbe63c85be` | `acf1939e56802d7872d9652b269153df8434128028964d299005d0b6250f5437` |
| `src/error.rs` | `53941c468b42fc754804d0d4500edd8286937c0116d4d4274d305d6b114def00` | `d9b3040a22f2ea8dc52937a3c347f8356d1c604fbe574eedac96301db6c3e7d4` |
| `src/huffman.rs` | `d88f2c574aaa593aee8fb8e3c704832e440b6e0383c6ee4190ef8440cd5e50a4` | `9f3faccd2f93008c939df93710eeb0fafdc1763e388fda4012424d48df3f5c61` |
| `src/lib.rs` | `0fc2b45633e7fdf01c0e6f431fe1a51cac381cd2b84eac1d036dc718c531ce90` | `ceaa23f75755cfca3fad51355ed1246612831ca1a285af1c5edabf75a8f170de` |
| `src/bounded_brotli.rs` | New file | `67d6af8a788fcddf5eba713455ead96f3c2fd5d744a6b2806e815cd0b40b8748` |
| `src/reconstruct.rs` | `d6903ae56ffbe93a4419923a9c29099258f94150021770014b3c88dbd5a2e0d3` | `a2d0d169a1a11641f26a8ae01bfc22d5d2a66679c7c9cb569d180667493b01ee` |
| `src/reconstruct/scan.rs` | `29bdd73486a7bc59f22e42fba4bf43bb49d09e2db39f52dcffaf6653ea9c2f90` | `4022a463cf4cdc87b25bdd088c77c1cfff184744c8b112e032f2234662567f71` |

`src/lib.rs` introduces a declared and cumulative decompressed-data cap,
a fallible writer, Brotli completion validation and conservative header
allocation accounting with fallible vector reservations. The original
public streaming entry remains callable. A separate complete-payload
entry bounds the header, Brotli state and exact auxiliary output. It still
requires image parser, coefficient and scan accounting in the whole route.
Monotone scan records now use pre-reserved sorted vectors and exact element
charges in place of estimated target-specific hash-table storage. Focused
controls distinguish an exact charge from a one-byte-short budget. Actual
peak qualification remains open.

`src/bounded_brotli.rs` supplies a shared local allocation budget for the
complete-payload path and refunds each reservation on drop. It validates
full input consumption and exact output before returning the auxiliary
bytes. The decoder state is dropped before those bytes are handed off.

`src/error.rs` adds an observable resource-limit refusal.
Reconstruction converts a frame-level or nested allocation refusal
into the same resource-limit result. Other frame parse errors retain
their original cause.

`src/huffman.rs` checks symbol counts and tree oversubscription before value
allocation, uses fallible value allocation and handles empty DHT encoded size.

`src/reconstruct.rs` replaces missing DHT/DQT terminator assertions with
refusals and skips empty DHT tables. It also validates SOS component and spectral
indices before streaming the scan marker. Reconstruction coefficients use the
frame's existing grid tracker and return a resource refusal when it cannot
cover the aligned reservation. Complete payloads carry forward the budget
after charged header storage and the auxiliary output. The reconstruction
route preflights the overlapping LF group transfer and then the retained
group descriptors, borrowed views and one pass's parameters. Those vectors
reserve fallibly. Pass-local grid requests use the same frame tracker in
addition to the coefficient grids already charged there.

`src/reconstruct/scan.rs` resolves the sorted block records, uses fixed
per-block AC coefficient scratch and refuses invalid group coordinates
or shifted coefficients outside the representation. Scan sampling and DC
predictors have fixed arrays. A progressive refinement scan reserves
one event vector before processing. Its checked bound is the lesser of
the scan block count and the EOB run limit. Flushing the run reuses
its backing capacity.

`src/bit_writer.rs` uses a 4 KiB staging buffer and writes chunks to the
caller, including stuffing and restart marker behavior. Its storage and
the scan's fixed scratch are checked against the carried workspace
after the reconstruction context and retained group containers.
The fixed Huffman table slots are included in that context reservation.
The standalone table-construction scratch has a separate preflight.

The reconstruction route still contains unqualified allocation and panic
paths. The patched candidate does not meet the registration criteria.

## External material consulted

The package's own MIT/Apache source and upstream PR 511 patch were read.
PR 511 concerns empty-DHT underflow. Its empty-DHT behavior informed the
handling here. Its fixture was not imported. The full missing-terminator,
allocation and abort qualification remains this project's responsibility.

- https://github.com/tirr-c/jxl-oxide/pull/511
- https://patch-diff.githubusercontent.com/raw/tirr-c/jxl-oxide/pull/511.patch
- Patch commit: b68f8d6af07503803a34bba353aca34f024b27f6

DICOM PS3.5 2026e 8.2.15 was checked against the current published table.
It distinguishes preserving the original JPEG encoding from rendering the
JPEG XL raster. This checkpoint adds no new pixel arithmetic.

- https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.15.html

## Remaining qualification

The standing vendor pin check covers the exact candidate bytes. The full
reachable reconstruction graph, aggregate peak measurements, native abort
qualification, actual wasm runtime controls, independent review, consumer
canvas evidence and required feature profile remain outstanding.
The stopped execution record is preserved in Git at
`a597e1a7de221d4d61c4af8cdda0f7cfffc5b994:.claude/handoffs/F-259-checkpoint.md`.

The parallel reconstruction stage retains the first specific parse
failure. If a sibling sees only a cached frame failure, that marker
cannot replace the original allocation refusal.

Reconstruction forwards the frame's workspace into each pass group.
Concurrent groups charge their independently live entropy state
before decoding coefficients.

Reconstruction group descriptors share the frame workspace before each
fallible reservation. Pending LF entries, borrowed coefficient views
and each pass batch release their charges after use. The retained LF
and coefficient descriptors and the reconstructor's fixed storage
keep their charges until the reconstructor is released. Grid sample
storage remains on its separate tracker.

The complete-payload path accepts the same workspace as the frame.
Live Brotli state and allocator requests draw from that shared tracker.
The header charge remains with its retained data after Brotli frees
its state. Decompressed auxiliary bytes retain their independent exact
output cap. The original complete entry retains its pre-existing local
workspace behavior when no common tracker is supplied.

DHT and DQT emission and the live scan state hold scratch charges in
both the local reconstruction budget and the shared frame workspace.
The scan charge includes its inline write buffer and lasts until its
writer has flushed.

The reconstructor borrows either the ordinary shared image header or
the header held inline by the controlled frame. Both use the same
JPEG writer and workspace rules. Group closures continue to use the
existing shared read access to the frame.

The controlled baseline writer checks the frame marker and sequential
scan profile before allocating coefficient storage or writing the JPEG.
Its scan loop links only the sequential encoder. The original writer
keeps all supported profiles for existing callers and the progressive
reconstruction control.

The complete Brotli reader delegates to the same pinned stream engine as
the ordinary writer. Its borrowed adapter debits the local ceiling and
shared frame tracker before each allocation. Both balances are restored
when the engine releases the allocation. The auxiliary output ceiling
and exact stream consumption rules remain in force.

The shared-phase caller charges the exact auxiliary backing before
allocating it and holds its handle with the complete retained data.
Brotli state callback debits and refunds the same shared phase through
its workspace owner. The independent auxiliary ceiling and ordinary
complete entry remain unchanged.
