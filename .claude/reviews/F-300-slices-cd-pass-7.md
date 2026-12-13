# F-300 slices C and D, review pass 7

Reviewer: independent agent, not the author. Tree reviewed: staged
`5ce9308ffaacfc58110ffd711e9b005c2d786214`. I read it as a delta against pass
6's tree e445254e. Every probe and mutation ran in a private worktree under the
scratchpad, since removed. The canonical index was not touched.

**Count: 0 defects, 1 smell, 1 nitpick.**

## 1. Body-unbounded work: none found

Two combined shapes were staged end to end through `StagedDecode` with
`decode-worker`, release build.

The adversarial runs use LUT Data built by the FNV pre-image generator to land
in one probe run at k = 21. The plain runs use ordinary distinct tables.

**Shape S1.** Even frames carry a colliding per-frame 4-entry VOI table. Odd
frames carry only a per-frame Pixel Value Transformation whose intercept
alternates between 0 and -10. They fall back to a 65,536-entry top-level VOI
LUT item with first mapped 0xFFFE. That one shared element is therefore read
unsigned on frames 1 mod 4 and signed on frames 3 mod 4.

**Shape S2.** Even frames carry both a colliding per-frame Modality LUT and a
colliding per-frame VOI table. Odd frames carry an empty item and fall back
to two places:
- a 65,536-entry Modality LUT in the Shared Functional Groups item
- a 65,536-entry top-level VOI item

| Shape | Frames | Body | Adversarial | Plain |
|---|---|---|---|---|
| S1 | 64,000 | 4.45 MB | 499 ms | 486 ms |
| S2 | 64,000 | 5.64 MB | 364 ms | 354 ms |
| S1 | 441,504, the record maximum | 29.9 MB | 3.47 s | 3.43 s |
| S2 | 441,504 | 37.3 MB | 2.46 s | 2.45 s |

The adversarial and plain runs take the same time at every size. In S1, frame 1
draws first mapped 65,534 (unsigned) and frame 3 draws -2 (signed), both
against the same shared element. Frame 2's wire is its own per-frame table. In
S2, the odd frames carry the full 65,536-entry wire.

I also checked the other per-frame costs:
- The equality comparison on a probe hit compares against tables of the
  frame's own length. With at most 16 probes, it is bounded by 16 times the
  data the body carries.
- A cap miss stores the key it already computed, and re-indexing reuses the
  stored keys, so nothing is hashed again.

**Out of scope, not counted.** `frame_window_slots` allocates the frame's
Window Center and Width lists on every frame. A long shared list is therefore
copied once per frame. This dates from S48 (11ff810a), not F-300.

## 2. The memo key and lifetime

- **The key** is the element pointer plus the signedness the value is read
  with, and the memo stores the whole `LookupResult`.
- **A signed hit cannot serve an unsigned read.** The S1 shape checks this end
  to end, and mutation M2c, which ignores signedness on a hit, goes red through
  `one_shared_voi_item_reads_its_first_value_by_each_frames_signedness`.
- **The memo cannot outlive the metadata.** `KeptItems<'a>` borrows elements
  for `'a`, the lifetime of the `MultiframeMetadata` borrow, and it is a local
  of `lut_tables_with`. The compiler enforces this.
- **Mutation M4**, which keys a hit on signedness alone and ignores identity,
  stays green, but it is equivalent in practice. `MultiframeMetadata::resolve`
  consults the shared item globally: when the Shared Functional Groups item
  holds the sequence, top-level is never returned. So each of the two
  `KeptItems` sees at most one recurring element.

## Smell

### S1. Nothing pins the memo to recurring elements only

Mutation M5 makes `resolved_recurring` answer `recurs = true` for every source,
per-frame included. Every test stays green under it.

Under M5, every per-frame element enters `recurring`, which is a `Vec` searched
linearly. That brings back a frames-squared scan, the cost class this pass and
the last two removed. The code's own comment says the memo "holds at most
four". No test checks that limit.

The classification itself is correct today, `!matches!(source, PerFrame(_))`.
This finding is that a regression there would be silent.

Fix: count memo entries in `IndexStats`, and assert in the alternating test,
and in a test with distinct per-frame items, that the count stays at most 2
per sequence.

## Nitpick

### N1. The bytes-hashed sentence is off by up to a factor of 2

`docs/lld/frame-open.md` says "The bytes hashed are therefore at most the LUT
Data the body carries". The doc comment on `frame_lut_tables` says the same.

The memo is keyed by signedness, so one shared VOI element read both signed and
unsigned is hashed twice. I measured this with `IndexStats::hashed`: 2,000
frames with alternating intercepts over one 65,536-entry top-level item gave
`hashed = 262,144`. The item carries 131,072 bytes, and two tables were kept,
first mapped 65,534 and -2. This is correct behaviour and bounded, since
Modality signedness is fixed per instance.

Fix, either:
- reword to "at most twice the LUT Data the body carries", or
- key the hash memo by element alone and the answer by element plus
  signedness.

The cap-miss path is accurate. The key is computed once, before the probe, and
re-indexing reuses stored keys.

## 3. Mutations

Every file was restored afterwards.

**New, red:**
- M1 memo off, red through `a_recurring_table_is_hashed_once_however_the_frames_interleave`.
- M3 memo not stored, red through the same test.
- M2c memo hit ignores signedness, red through
  `one_shared_voi_item_reads_its_first_value_by_each_frames_signedness`.
- `PROBE_CAP` raised to 17, to `1 << 20` and to `usize::MAX`, each red through
  `a_colliding_hash_probes_at_most_the_cap_per_frame`. Pass 6 S1 is resolved.

**New, green:**
- M4 memo ignores identity, equivalent as described in section 2.
- M5 everything recurs, see S1.

**Earlier mutations, all red:**
- C1, C3
- S1, S2, S4, S7, S8, S9
- R1c, R1d, R1e, R2, R3, R4b, R6, R7, R8, R9, R10c, R12b, R14, R15, R17, R18, R20
- V2
- B1, B2, B3, B4, B6, B7, B8, B10
- W1, N1

**Expected green:**
- S6, unreachable.
- V3, equivalent.

## 4. `docs/lld/frame-open.md`

These statements are true by execution:
- Each distinct table is kept once unless a lookup passes the cap.
- A shared or top-level element is hashed once per signedness.
- Every per-frame item is hashed once, by its own frame, including on the
  cap-miss path.
- The amount hashed is never the frame count times a table.
- Each probe makes at most one comparison of equal-length tables.
- The index growth and the charges behave as described in pass 6.

One sentence is not true: "at most the LUT Data the body carries" (N1).
