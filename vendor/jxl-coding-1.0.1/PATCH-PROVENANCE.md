# jxl-coding 1.0.1 qualification patch provenance

Status is F-259 candidate. JPEG XL JPEG Recompression qualification is open.

- Package `jxl-coding` 1.0.1 under MIT OR Apache-2.0.
- Archive https://crates.io/api/v1/crates/jxl-coding/1.0.1/download
- Repository https://github.com/tirr-c/jxl-oxide
- VCS revision `f37ac036ef3b6b74be3c76e88fb5f371efeb5b07`.
- Published archive SHA-256 `cd972bcd125e776f1eb241ac50e39f956095a1c2770c64736c968f8946bd9a3c`.
- Verified the cached archive against the original lock before extracting
  its twelve files. Original inventory SHA-256
  `539cf9fbbab38a6972728b2d36026dee96cd4e26b4a88799e58d9aacc7cb3360`.
- Original MIT notice SHA-256
  `23f18e03dc49df91622fe2a76176497404e46ced8a715d9d2b67a7446571cca3`.
- Original Apache notice SHA-256
  `62c7a1e35f56406896d7aa7ca52d0cc0d272ac022b5d2796e7d6905db8a3636a`.

| File | Published SHA-256 | Candidate SHA-256 |
|------|-------------------|------------------|
| `Cargo.toml` | `bd8f0467eb6437165c87301316ebb0edcc0b0380abac080d33b1c1548486200f` | `8dd5e1785deb3f27e2c2413f01dbbecf949adcfe85c2688dbb4c2b7035bafb03` |
| `src/error.rs` | `a99a57fe35058e23e54d74848bedfb0d94f73c55a0fdb96abf97746155047d69` | `41dfa6aed5f0c2e000ff943f088d85c06764a37239f5f03abd4b5b475c65d004` |
| `src/ans.rs` | `3425949c47aebc5509303745ca96a0b4fcdeb9bcae05e9a277444748d5aaf50e` | `9f451b1b6dbab234ea87440e7140771564352b3ea2fbc2bb7640f14924c25999` |
| `src/lib.rs` | `618408aa6e66fe293be5607465d10db741359ce79be1493fa1fb53bf66045e0a` | `8f7167ad477834ce11935da36491cb041b220edda6f0b6d2667f58dfac37d1af` |
| `src/permutation.rs` | `f8f0a268ae812e9522c6aab0167c8ba8d328c633cd7c8023602752ecd3c61577` | `395d66d85881873172007d36fa7196c2a7d652473ce4102ee8a399d76bfdccb5` |
| `src/prefix.rs` | `4da5cbe11a232defa27a66a43c49e66cf0e2bbf516b773bfb18c8f35ec4ff00d` | `1335a6a88d31fba0fb964c2e883aba6d4c076e4db4f0b6c750f3ec21fa1c4dfa` |

Cluster membership uses a fixed 256-entry stack table. An optional
workspace tracker covers the temporary digits, the working order and the
retained permutation. The caller holds the returned charge alongside the
permutation. Reservation is fallible and the existing permutation sequence
is preserved. The new dependency selects the already pinned and patched
`jxl-grid` 0.6.2 tracker. The two published unsafe constructs in
`src/ans.rs` remain byte-identical.

The Frame TOC uses the tracked function. Qualification on an actual
permuted TOC remains open. Controlled entropy construction also reserves
the temporary prefix alphabet count table fallibly and holds its charge
until the table is consumed. The regular constructor keeps its signature.
The controlled clone path reserves copied cluster maps, integer
configuration and LZ77 history fallibly after a single checked debit.
It returns the charge to the caller to hold through the clone's life.
Immutable histogram reference counts share the existing storage. The
regular clone keeps its original behavior. Original context maps and
histograms, nested entropy, later LZ77 history growth and clone callers
that lack a controlled workspace remain separate owners.

The original decoder reserves its integer configuration table fallibly.
A controlled parser debits one descriptor per cluster before allocating.
The original decoder owns the debit through the configuration lifetime.
Its ordinary clone retains the upstream copy behavior. The controlled
clone continues to account for the copy with its separate debit. Context
maps and histogram storage remain separate owners.

Original decoder context maps reserve one byte per distribution before
construction. Their workspace debit follows the retained map through
the decoder lifetime. The single-distribution, direct and entropy-coded
forms write into the same fallibly reserved backing, with the original
move-to-front and membership interpretation. The decoder used for entropy-coded maps receives the same workspace.
Its map, integer configuration and temporary prefix counts use the
existing reservations and release before the parent builds its integer
configuration. Histogram backing and mutable decoder history remain
separate. Map copies use the existing controlled clone debit.

The prefix histogram descriptor Vec reserves exactly one slot per
parsed cluster. The controlled workspace debits that buffer before
reservation and holds the debit inside the existing shared Arc owner.
Clones retain the backing without copying or charging its descriptors.
The Arc header, symbol tables inside each histogram, prefix construction
scratch and ANS backing remain separate allocations.

Each prefix histogram reserves its retained top-level lookup table
fallibly after the typed workspace debit. This includes a one-entry
constant table and the final bit-reversed table built from code
lengths. Complex-code temporary histograms use the same owner. The
lookup charge stays with its histogram and is shared with the existing
descriptor backing. Construction scratch, secondary lookup tables and
the standard Arc header remain separate allocations.

The temporary ordered top-level entry vector reserves its exact table
size fallibly. Its workspace debit overlaps the bit-reversed lookup
while the copy is constructed and releases with the temporary vector.
Symbol grouping, source code lengths, secondary tables and their chunk
scratch remain separate owners.

The prefix source code length vector reserves one byte per symbol in
the validated alphabet. The controlled workspace debits the allocation
before reservation and refunds it after symbol grouping, before ordered
entry construction. The fixed 18-entry code length alphabet feeds its
constructor directly from the existing array without a heap copy.
Symbol grouping and secondary backing remain separate owners.

Prefix symbol grouping uses fixed canonical-length offset arrays and
one fallible contiguous u16 vector. The workspace debits one entry per
nonzero symbol before reservation. Symbols retain their original order
within each length. The symbol vector overlaps the source lengths during
grouping and the lookup allocations during construction, then releases
with the grouping workspace. Secondary lookup storage remains separate.

ANS histogram descriptor backing reserves exactly one slot per decoded
cluster. A typed workspace debit precedes the fallible reservation
and lives in the shared histogram table. The prefix table uses the
same backing type with its existing reservation. Decoder clones share
each descriptor table and its original debit. The Arc header and the
ANS bucket values and construction scratch remain separate owners.

The ANS probability distribution reserves exactly one u16 per table
entry from the existing alphabet width. The controlled workspace debits
its scratch before reservation. The scratch releases after conversion
into the working alias buckets or the single-symbol bucket table.
Histograms build their distributions sequentially with independent
scratch lifetimes. Bucket values, alias construction and repeat ranges
remain separate allocations.

The retained ANS bucket table reserves exactly one eight-byte Bucket
per decoded table entry after a typed workspace debit. Both single-symbol
and general histograms use the same fallible reservation and fill the
original bucket sequence. The charge stays with the Histogram inside
its shared descriptor table. A single-symbol bucket reservation overlaps
its temporary distribution. Working alias buckets, queue backing, repeat
ranges and the Arc header remain separate owners.

General ANS histograms reserve their temporary working alias table
fallibly at the existing table size. Its separate workspace debit
begins before converting the distribution and spans retained bucket
construction. Both live overlaps are accounted before reservation.
The single-symbol path bypasses the working table. Fullness queues
and repeat ranges remain separate allocations.

A controlled LZ77 decoder debits mutable history before reserving it.
History grows geometrically within the existing ring length. Replacement
retains the old history and its debit through the new reservation and
copy. A controlled clone reserves its own exact history and keeps it
separate from the map and integer-configuration debit. Ordinary decoder
entry points and clone behavior are preserved. The shared Arc header and
remaining histogram owners still need qualification.

Compressed ANS repeat ranges fit in a stack array of 64 pairs, as
each range covers at least four symbols of a 256-symbol alphabet.
The underfull and overfull stacks share a 256-byte array with the
same last-in-first-out order. Indices cannot overlap because each
iteration takes two entries and returns at most one. These paths now
allocate no heap storage for ranges or queue membership.

The secondary prefix chunk uses at most 32 stack entries. Expanding a
partial chunk preserves its prior ordering. The retained secondary
lookups reserve fallibly within the maximum prefix alphabet size and
hold the workspace debit with the histogram. Growth keeps the old
table charged through replacement. The established shared histogram
owner retains the charges for both lookup levels.

The already bounded clustering routine is exposed to the pinned VarDCT
context parser. Returned maps keep their charge with the caller's owner.

The controlled entropy decoder holds the histogram table descriptor
inline. Its fallible decoder copy reserves independent descriptors,
ANS buckets and both levels of prefix tables under the same workspace.
Each charge follows its owning allocation. Ordinary decoders retain
reference-counted immutable tables. The sample and symbol algorithms
are unchanged.
