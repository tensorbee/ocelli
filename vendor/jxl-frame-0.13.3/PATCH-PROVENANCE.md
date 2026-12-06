# jxl-frame 0.13.3 qualification patch provenance

Status is F-259 candidate. JPEG XL JPEG Recompression qualification is open.

- Package `jxl-frame` 0.13.3 under MIT OR Apache-2.0.
- Archive https://crates.io/api/v1/crates/jxl-frame/0.13.3/download
- Repository https://github.com/tirr-c/jxl-oxide
- VCS revision `f37ac036ef3b6b74be3c76e88fb5f371efeb5b07`.
- Published archive SHA-256 `2d967c6fd669c7c01060b5022d8835fa82fd46b06ffc98b549f17600a097c2b3`.
- Verified the cached archive against the original lock before extracting
  its twenty files. Original inventory SHA-256
  `788fd4115e27988a6c955d7b63e3affcbab850b31f72c75fb9fe3acb73dc2955`.
- Original MIT notice SHA-256
  `23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3`.
- Original Apache notice SHA-256
  `62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a`.

| File | Published SHA-256 | Candidate SHA-256 |
|------|-------------------|------------------|
| `src/lib.rs` | `e4072488048c3fa6eb7bcad26813fab380161949890aee36b13090683cc4022f` | `e0e81043b3ef0bc8daea64eff2c8cc9c3ff8c59052f4117066b35c5b890e25a7` |
| `src/data/hf_global.rs` | `d75ede01d06ec85223530d5a4f8d6847c59b6d23b0faeb538467e3c9007a49af` | `e8f4bba871f54a3909b23ab1f0a8c945226d1e22448604b25338dd3ae2050310` |
| `src/data/toc.rs` | `cd658849ec4781fed2dcf3ae1ec453f096f61cd881c97bbabdc14d1750d7ace0` | `0db8560c811bdba5950890645db72e3a9107695187160837e8ae06ab47c3d10a` |
| `src/data/lf_global.rs` | `33e49a67404f033766d5b4d1a935b9f37a2062d7df44a353594ad90c7071b815` | `4513ff466420b5959db42615b77728223460c2c6ca2a736dee8f05e1862a6c2f` |
| `src/data/lf_group.rs` | `bf05599c35b659b421a320ee48d5999b66f8e19e2b7adb13c3efff042f3d9111` | `a9ab06858ca2254ff993bc505f60a03fed024ae5d0943cc6042656f14f36d4a7` |
| `src/data/pass_group.rs` | `4986f9fb5b18cabd19c05322698f136d74121e42ddffa9e818ccd664d9619d9e` | `2ea6fb49188a800197240344a0bcfdec88e3b743fc6c1da11519c5c6594efab3` |
| `src/data/patch.rs` | `eb212cf354f08c829fe59b4d62458ab77bfef03fc43cf4663fdda8037c56dd86` | `0f8a32c0a1a686dbf29c534b324c115d5f76dd7fdfbea78be1a29a761dd22bbb` |
| `src/data/spline.rs` | `3159a936bb0fd847577a4a0d0c30cc51d7eb5366b645c027201dd734d7c3f95d` | `83c1972da737993689d7421e44a8c63931b3b4c72abbf696e24ee722f27e6a53` |
| `src/header.rs` | `19953f6316ec1496caeff1b7d7bee0e3bc2a5c8471a8819eb357497e7e4a71ca` | `9e42712f3bb11cc28a96212adb18072e11d1c61681f2b546208bbf4aa682ad96` |

The new reconstruction entry requires a tracked source, verifies the
declared image shape before the frame header, and checks frame geometry
before building TOC storage. The retained group descriptor vector is
charged and reserved fallibly. Internal iteration borrows the TOC and
does not create an intermediate vector. The original public iterator
and bundle parser remain available. Tracked payload bytes use exact
reservation through their existing tracker.

The TOC stores groups in bitstream order using a fallibly reserved vector
with a retained workspace charge. It assigns each kind through the one
retained original-to-bitstream permutation and eliminates the separate
size, offset, kind and inverse-order vectors. Declared entry counts and
payload offsets use checked arithmetic. The workspace is passed to the
controlled `jxl-coding` permutation construction and the TOC retains
its returned charge. Entropy decoder storage still needs its own
fallible accounting. The frame header and other parser owners remain
part of the open qualification.
There is no unsafe code in the package.

Controlled high-frequency parsing forwards the existing frame workspace
tracker to the VarDCT transpose and pass configuration owners. The TOC
also forwards the workspace to the prefix alphabet count owner in its
entropy decoder. The ordinary parsers and parameter constructors retain
their original inputs and uses.

The high-frequency pass table reserves its exact header pass count
fallibly before parsing its entries. The controlled workspace charges
the outer HfPass descriptors through the table lifetime. Per-pass entropy
allocations remain separate. Ordinary parsing keeps the same pass order.

The reconstruction frame passes the same workspace to low-frequency
global data as it uses for TOC and high-frequency tables. The global
MA tree and global Modular parser use their fallible controlled paths.
Frame feature payloads and the remaining group paths have separate
allocation owners. Ordinary callers still use their original entry.

Single-entry and separate low-frequency groups now pass the same
workspace to coefficient and block metadata parsing. The high-frequency
offset walk clones only the Modular image it consumes, retaining the
original global MA configuration for the subsequent group parse.

The low-frequency global VarDCT bundle reads its ordinary fields in
their original order and forwards the shared workspace to the
high-frequency block context map.

Reconstruction pass groups give each VarDCT entropy decoder clone the
same workspace as the frame. Ordinary pass execution keeps its public
entry point.

Controlled patch parsing uses the frame workspace for its entropy
decoder, patch descriptors, target lists and blend lists. Each list
retains its debit through its enclosing metadata owner. Input counts
and extents are checked before target reservations, and the temporary
alpha index list is replaced by a scan for at most two matches.

Controlled spline parsing uses the same entropy workspace and charges
start points, retained spline descriptors and each control-point list.
The area estimate saturates at its integer bounds before the existing
profile refusal checks. Ordinary spline field order and outputs for
admitted values are preserved.

Controlled frame headers allocate names and pass lists fallibly before
reading their contents. The frame retains name and list charges and
keeps the existing public Name field and bundle entry. The ordinary
retained pass map is unchanged. Reconstruction defers that map because
its admitted image has no extra-channel group partition to build.

The controlled frame keeps the parsed image header inline. It borrows
that header during parsing, with no separate reference-counted header
allocation. The ordinary bundle entry and callers retain the shared
header and its existing clone behavior.

The frame's stored parsing state is shared by both image header owners.
The common parser and group readers borrow the header instead of building
separate code for the ordinary Arc and the controlled inline value. The
frame and group data allocation owners, offset order and public entries
retain their existing behavior.

The generic frame entry delegates incremental group input to FrameState.
The shared parser and group readers retain one implementation across the
ordinary and controlled header owners. Release builds keep those common
paths out of line to reduce duplicate decode module code. The accepted
input, tracking, data order and output bytes retain their existing rules.
