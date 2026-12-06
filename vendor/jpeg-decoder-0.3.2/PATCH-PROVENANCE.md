# jpeg-decoder 0.3.2 qualification patch provenance

Status: F-259 candidate. This identifies the exact package and partial
baseline scratch patch. JPEG XL JPEG Recompression remains unavailable.

- Package: jpeg-decoder 0.3.2, MIT OR Apache-2.0.
- Package URL: https://crates.io/api/v1/crates/jpeg-decoder/0.3.2/download
- Repository: https://github.com/image-rs/jpeg-decoder
- VCS revision: eb2d7c0f6a2d0298aba7a7f8b9ca1440353e8f8c.
- Published archive SHA-256: 00810f1d8b74be64b13dbf3db89ac67740615d6c891f0e7b6179326533011a07.
- Verified the cached archive against the original workspace lock before
  extracting its 41 files.
- Original file inventory SHA-256: 67b76f509b7a23fbfa3d8eaf2116620404fb6d08038282f263a404075fb85bf2.
- LICENSE-MIT SHA-256: 22b83fb92a50418c7df9564b9c179fa2a0e74f293bc58b72dd7e218fc0902143.
- LICENSE-APACHE SHA-256: a60eea817514531668d7e00765731449fe14d059d3249e0bc93b36de45f759f2.

| File | Published SHA-256 | Candidate SHA-256 |
|------|-------------------|------------------|
| `src/decoder.rs` | `07680c94bf754329c00a3ca9f1c3a38c964296cd528ff8954597365e02a864da` | `d5f19f1f89cc79fc587ddc83107b9d8261e00647b842de455fa30332bac9c91a` |
| `src/huffman.rs` | `80df6386478375e99614c4639af004aede2927763645b0a49df6b6d083eef5f0` | `cb2425cd83765f3216012ce1d1e6a6da457929249ad09e6fe758c53496123046` |
| `src/lib.rs` | `f8fc7484fa5e66728f248377eef89477b16ae0891850bdb8640a15566ca82cf1` | `827bbcfa47e09155899a4daaaa3433d43a6605c174b52bfb34ce14dbfb7976f3` |
| `src/parser.rs` | `22beb0cbfb24f9246452441abfa45d908ae099ef39c8728d17579160e2892e1e` | `39d7a7c605ca4d4954c64947d569b092c0d2877d464471afce920e232efb5ea1` |
| `src/upsampler.rs` | `234e6f479cd90166b1db19884ef9ec21c50bf7c838c2bd646e6ee563eafd3f0f` | `2442dd037cce3ce48d82af82e9137f62a08448b81b4c71bf6057313b21abd01d` |
| `src/worker/immediate.rs` | `7677d198b0eab4cda943a0f60f21f42f9c7c9163dcfe32a77fa50d0b47e90be0` | `79a1695b8e1cbcebe014545b82647f16c2bb131aef6f915c721b33869e6a7839` |
| `src/worker/mod.rs` | `98275ba202d4acd3f5c9568f404c9fd1412668240490e0d2f70e9654f7753b44` | `dda2ae14bdcab071d6be37399b35a52985068fbe39fbc09f1314dd9889d15e73` |
| `src/worker/multithreaded.rs` | `6d5bb0d3ed09bf179bee4a0b3c625d497b3b35535545cf780b2497d333c8fdd9` | `39d2a534390f13420f5bf38713533a40d728973a6d968346323074781c823911` |
| `src/worker/rayon.rs` | `7ae36b76d8de63c009f3990e085c46691438a081aeb564fe277cfec68e5bbfe1` | `e45a70285eece580ca83cbfcac4416c50fca2d139ce8a84738a5d79fb7cd14d5` |
| `src/scratch.rs` | New file | `2355db720ac7825bfec07069ec1fd25c4c3af9dc76af699f42ae8561f8b57026` |

The workspace selects one exact local identity with the known disabled
default features. Original manifests, lockfile, notices, packaged upstream
fixtures and other archive files remain intact.

The sample-bound baseline path uses the immediate worker on both targets
and checks simultaneous planes, coefficient rows, conversion lines and
decoded output. The existing decoder's default call retains its worker
and metadata behavior. Checked allocation helpers return resource errors
for rejected reservations. The bounded path retains JFIF and Adobe color
signalling and skips unused auxiliary metadata. The parser uses fallible
vector reservations, and the same upsamplers no longer need boxed method
instances. The existing unsafe constructs are unchanged.

The synchronous baseline API subtracts a conservative parser reservation
from the combined 64 MiB maximum before sample preflight. The parser
reservation accounts for active and staged Huffman storage, frame and scan
metadata, fixed skip scratch and worker and upsampler bookkeeping. The
sample reservation then covers the live planes and the larger of scan
or conversion storage. The records establish requested buffer bounds for
valid input. Whole-route peaks, release abort and built wasm runtime
qualification remain open. The approved candidate route has not been
registered.
