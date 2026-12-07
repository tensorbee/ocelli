# jxl-modular 0.11.3 qualification patch provenance

Status is F-259 candidate. JPEG XL JPEG Recompression qualification is open.

- Package `jxl-modular` 0.11.3 under MIT OR Apache-2.0.
- Archive https://crates.io/api/v1/crates/jxl-modular/0.11.3/download
- Repository https://github.com/tirr-c/jxl-oxide
- VCS revision `74c45ba52f6aa6a1eb370cefc41b591fe247ec0c`.
- Published archive SHA-256 `2a2f045b24c738dd91d482be385512b512721ae08a671bd4b27bf1c47f215235`.
- Verified the cached archive against the original lock before extracting
  its eighteen files. Original inventory SHA-256
  `051a4d8136961ed57c9f675e9eb2a411738aba50d91d89fbcc361277f9c46807`.
- Original MIT notice SHA-256
  `23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3`.
- Original Apache notice SHA-256
  `62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a`.

| File | Published SHA-256 | Candidate SHA-256 |
|------|-------------------|------------------|
| `src/image.rs` | `2ac4d25215e6770fe89cbed441114834c4b413406fba20f75a3a3f854a65eb9c` | `a97aa4d0becbd33ece291773192ff663c0e66d6932756c7c6c5b26fe8754367b` |
| `src/ma.rs` | `5ae87219c27d4190cc06b830472e94f83dd908171b4acd32462a00b6bb8976be` | `db4969b585af3886f3bb7121e2c7547a47f63a6684701002d95e7feb11e0a2e5` |
| `src/lib.rs` | `6c32acd81bc2cd48942162f6ec1ba4d223197642842e3f17bedbaa010574703a` | `628700678e5f69fa6ee16550883dd85ac6758c5a0457e463b0d9c1cfb1025846` |
| `src/predictor.rs` | `2d5979b1c06475b02d6f6e1be4b25cd903a3c84722754dde230cacf33d2415f7` | `7a89be39ff1417bad8259edeedcf8ebd0bdcfedd674540f712a945a3c23648c0` |
| `src/transform.rs` | `4e7921797925ba5342bc67eca7c019f2aa0dd68225c6b477d4c75a2d50f9f28e` | `0d81c7f38d02af94d47c393a8f0dcba5449980a0a318be17a5077aa54ef365aa` |
| `src/transform/palette.rs` | `8c8a553547418cc5c569ddd13a1a24e20a9c379b7d74b98b392b37e0825c6b53` | `87c176f3e1bcb834735149362a9e93639315626dd97fdff66c184c13f93646ca` |

Controlled subimage decode charges the temporary list of per-channel
tree descriptors before fallible reservation. The local charge drops
after the list has been consumed or released. The ordinary decoder
retains its existing call signature. Raw VarDCT quantization setup
passes its existing shared workspace to the controlled entry point.
The 52 published unsafe constructs in the two transform files remain
byte-identical.

With a controlled workspace, the decoder uses the charged fallible
entropy clone and drops it before releasing its charge. Ordinary decode
keeps its original clone path. Nested trees, original entropy
decoder state, LZ77 history growth, headers, transform storage, channel
and subimage descriptors and predictor scratch remain subject to full
candidate qualification.

Subimages no longer allocate or populate the private write-only channel
index list. The channel descriptors and grids already supply the data and
ordering used by decode, grouping, recursion and transforms.

Controlled Modular header parsing gives both local entropy readers the
shared workspace. The tree decoder releases its charges before the
sample decoder is constructed. A copied global MA configuration still
shares the immutable tree and owns an independent fallible decoder
clone and its charge. Tree nodes, transforms and other Modular header
storage need separate qualification. Ordinary parsing and group opens
keep their existing behavior.

The MA tree folding list and temporary node queue reserve fallibly.
A controlled caller uses the shared workspace for both buffers.
Growing the folding list holds both capacities through the copy.
The node queue keeps its charge through construction. Nested heap
nodes and the shared tree owner are separate.

The retained MA tree now uses one fallibly reserved node array with
child indices. The shared owner holds the actual array debit. Moving the
tree into the array removes individual infallible node allocations.
Control flow keeps the previous channel pruning and table ordering.
The Arc allocation and per-channel flattened table and predictor paths
remain separate owners.

The simple per-channel MA table checks the node layout before allocating
cluster entries. Its fallible reservation holds a shared charge through
sample decoding. General flattened tables and predictor scratch remain
separate owners.

Controlled sample prediction reserves both working rows, references
to previous channels, and self-correcting error rows fallibly.
A rejected reset retains the held state. Successful replacement
keeps the old charges through allocation and releases them after the
old buffers are dropped.

The fast lossless path retains its first entropy error inline until
the decoder returns it. Keeping the typed error inline avoids an
allocation on the refusal path.

Controlled previous-channel history uses one fallibly reserved
descriptor buffer and one previously sized reference buffer.
It reserves both before sample decoding and keeps their shared charges
until release. Matching keeps newest-first geometry and shift order.
A tree with zero prior-channel depth needs neither buffer. Ordinary
decode keeps the existing grouping map.

The controlled flattened MA node array charges each new capacity
before reservation. The previous capacity remains charged through
replacement and the resulting debit lives with the retained array.
The traversal queue, table construction scratch and table indices
are separate owners. Ordinary flattening retains its allocator path.

The controlled flattened MA traversal queue now also reserves
fallibly with the shared charge. A growth holds the old and new
capacities through the move and preserves queue order. The queue
charge drops before the completed tree is returned.

The table compiler's pending interval stack and completed range
descriptors grow fallibly under the shared workspace. Each replacement
holds both old and new capacities through transfer. These temporary
charges are refunded on success or refusal. The retained index and
child sequence arrays remain separate owners.

The completed range descriptors now directly supply the child queue.
They retain their scratch charge through that copy, avoiding a second
child vector. Each decision index table reserves fallibly and its
charge moves to the flat tree. The tree also charges the capacity
of the container holding the index-tracker handles. A table that
cannot represent a range falls back to the existing tree path.

The initial channel descriptions and the destination grid descriptor
array reserve fallibly. The controlled raw VarDCT caller acquires and
retains the corresponding shared workspace charges.

Workspace-aware subimage preparation uses a fallible, charged clone
of the mutable MA entropy state and keeps sharing the immutable tree.
Borrowed grid descriptors and transforms remain separate owners.

Subimage preparation now reserves its initial channel descriptors,
borrowed meta grids and borrowed image grids fallibly against the
shared workspace. The retained charge follows the descriptors into
a recursive owner if transferred. Transform-driven growth and nested
transform storage require separate accounting.

Modular header parsing reserves the transform descriptor vector
before parsing its entries. A workspace-aware subimage copy keeps
its own fallible descriptor reservation. Internal transform buffers
and transform-driven growth remain separate allocation owners.

Controlled Squeeze transforms reserve the explicit and default parameter
lists fallibly. Each list and its independent header copy retain their
own charge. Per-transform channel and grid growth remains open.

Header validation now shares the fallible descriptor copy used by
controlled subimage preparation. The validation copy holds its initial
descriptor capacity charge through tree selection and parsing.

Squeeze grows the existing channel and borrowed-grid descriptor vectors
before splitting them. Controlled growth reserves replacement capacity
while the old allocation is still charged, then releases the old charge.
Moving the appended residuals into place preserves descriptor and sample
order without separate residual vectors. Palette and inverse scratch
remain open.

Forward Palette transform growth charges outer descriptors and the
temporary input and retained storage of merged grids. A repeated merge
holds its previous, incoming and replacement capacities concurrently.
The current inverse still owns separate temporary storage.

Controlled inverse transforms keep Palette target descriptors, restored
members and delta positions charged. The predictor reuses the shared
workspace. Whole merged member lists transfer their allocation and
charge together. Squeeze moves residual descriptors without a temporary
array and uses the same inverse sample kernels directly in controlled
mode. Ordinary Squeeze retains the grouped execution path.

The frame dependency can now pass its shared workspace into global MA
configuration parsing. No ordinary MA method or tree representation
changes in this step.

Controlled Modular destinations reserve the exact Palette grid
descriptor count and retain the charge until those grids drop.
Sample storage remains charged by the existing aligned-grid tracker.

Controlled MA configurations hold the tree descriptor inline. A group
that needs an independent configuration reserves and copies its nodes
under the same workspace. The exact charge belongs to the copy until
it drops. This removes the controlled tree's infallible shared owner.
Ordinary MA configurations still share the reference-counted tree.
