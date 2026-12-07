# brotli-decompressor 5.0.3 qualification patch provenance

Status: F-259 candidate. This record identifies the exact pinned package
and shared stream patch. JPEG XL JPEG Recompression remains unavailable.

- Package: brotli-decompressor 5.0.3, BSD-3-Clause/MIT.
- Package URL: https://crates.io/api/v1/crates/brotli-decompressor/5.0.3/download
- Repository: https://github.com/dropbox/rust-brotli-decompressor
- VCS revision: b56177b8eb3d2440536281397e5ffe06eedf1a5c.
- Published archive SHA-256: 3a32acac15fe1967bc3986b2a6347dffc965602354ea6f450ad07e8bfd253583.
- Verified the cached archive against the original workspace lock before
  extracting its 37 files.
- Original file inventory SHA-256: 1a0fe9e7c4d39b4e9de68b852907c287936c16722ae40d9c8226f9e76b7be7d9.
- LICENSE SHA-256: c0c56f26d9c051cac4d200c34c84e7ae9aaa853e01a982a1df08b09931e518ae.

| File | Published SHA-256 | Candidate SHA-256 |
|------|-------------------|------------------|
| `src/decode.rs` | `79896b38285f417f88cfd96082d14006273a7540cec3a0089e8d0ac6e11eb337` | `3ed6fa81b2303191725c1a216cc9e2cd744a38faf1b66616b84dcd0adc26ca45` |
| `src/lib.rs` | `49a92e0e182ae9c6cbdf7abce8b93aa29ce05de91eced28e2a3e53672dffcbc3` | `a7c3d99d68ff1f67fd4a6257f92a8801aa4d27cd75e104d36d44a909d72e096b` |
| `src/shared_stream.rs` | New file | `b3db3feef90820443ff4a44ed793044fe4fd34b72cb85f1165a809dc6aa73db5` |
| `src/test.rs` | `23861d7ccae8784a72b16a4a33dfb41ca03ec40aa3c2d07aa43611e4cb71887b` | `03090201d77daa5be8872bc4a781cd263a73a5b67d8cb466df7743dd1a98466b` |
| `src/writer.rs` | `7f17f7e2dc1f79a64b7398e417a20577a6d8db927c32a9d70df9afd28ac342f6` | `caff4ebeaf48e927764741ba4d81a6ad0a6de42a005bf2103a4a2b56f5309271` |

The workspace selects one exact patched identity. Original manifests,
published lockfile, licence and all other archive files remain intact.
The added stream module uses one allocator shape for the ordinary safe
writer and the strict checked reader. The ordinary mode preserves the
standard allocator and moves the supplied dictionary without copying.
The checked mode reserves its state and backing storage through a
borrowed workspace and releases each charge after its storage is freed.
The published custom dictionary fixture remains unchanged.

The decoder now refuses an absent context-map table before parsing.
It requires both complete block tree reservations and checks both vectors
for each Huffman tree group before any use. The return uses existing
allocator error codes. The already-audited 58 unsafe tokens are unchanged.
The codec graph uses only the existing standard-library features, without
the upstream unsafe or FFI features.
