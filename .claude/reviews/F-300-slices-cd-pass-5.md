# F-300 slices C and D, review pass 5

Reviewer: independent agent, not the author. Tree reviewed: staged
`4ec5c1d686e8803a51086a7989bf4917ed6712bc`, delta read against pass 4's tree
07bda5f8. Every probe and mutation ran in a private worktree under the
scratchpad, since removed. The canonical index was not touched.

**Count: 1 defect, 1 smell, 0 nitpicks.**

## Defect

### D1. A remote body can make the kept-table index quadratic again

The slot is the low bits of an unkeyed FNV-1a hash of the LUT Data. Each step
of FNV-1a is `s -> (s ^ byte) * P mod 2^64`. That step is a bijection, and its
low `k` bits depend only on the low `k` bits of `s`. So the last bytes of a
table can be solved backwards for any target slot:

1. Fix entries 0 and 1 as a unique counter.
2. Fix the last byte as 0.
3. Search the 65,536 values of entry 2 for one where the state is within one
   low byte of the required pre-image.
4. Set the low byte of entry 3 to close the gap.

That costs about 8,000 hash steps per table. I generated `n` distinct 4-entry
tables (16-bit, so every value is valid) whose hashes all land in one slot
under the index's own `k = log2(next_pow2(2n))`. Each table was checked by
`fnv1a`, and all `n` are distinct.

Timed through `lut_tables_with` with `fnv1a` and the probe counter, native
release:

| n | probes | per frame | time | control, plain distinct tables |
|---|---|---|---|---|
| 4,000 | 7,998,000 | 2,000 | 21 ms | 3,568 probes, 3.5 ms |
| 8,000 | 31,996,000 | 4,000 | 80 ms | 5,953 probes, 7.3 ms |
| 16,000 | 127,992,000 | 8,000 | 303 ms | 2,197 probes, 14 ms |
| 32,000 | 511,984,000 | 16,000 | 2.59 s | 0 probes, 45 ms |

The probe counts are exactly `n(n-1)/2`.

End to end, I staged the same kind of body through `StagedDecode` with
`decode-worker`, release build. The last frame's wire was checked as correct.

| Frames | Body | Staging time |
|---|---|---|
| 16,000 | 1.34 MB | 415 ms |
| 32,000 | 2.69 MB | 1.30 s |
| 64,000 | 5.38 MB | 4.71 s |

The limit comes from the per-frame record bound, not the body bound.
`size_of::<CachedFrameMetadata>()` is 152 bytes, so the 64 MiB record bound
admits about 441,000 per-frame items. That many items is about a 37 MB body,
inside the 64 MiB body bound. Quadratic extrapolation from 64,000 frames is
about 220 s natively before the first frame, and more in wasm.

Fixes I would accept, in order:

1. **A probe-length cap.** After `C` occupied probes, for example 16 or 32,
   stop looking. Read and keep the table without inserting it into the index,
   or insert it at the first free slot past the cap. This is correctness-safe,
   because a dedupe miss only costs memory, and every kept table is still
   charged against `max_bytes`, so the bound still refuses. The cost becomes
   `O(frames * C)` whatever the hash. Pin it with a test that uses a constant
   hash, `|_| 0`, over 16,000 distinct tables and asserts at most `C` probes
   per frame. The existing collision test already injects the hash.
2. **A keyed hash** with a per-stage random key. On `wasm32-unknown-unknown`,
   std's `RandomState` has no entropy source unless `getrandom` is wired in.
   An unkeyed SipHash or a fixed key is collidable in exactly the same way. So
   this is not sufficient on its own unless the key really is random on the
   target, and the cap is simpler.

A tree, or sorting by `(signedness, entries, bytes)` and then binary searching,
would also bound the cost, at `O(n log n)` comparisons of table bytes. That is
more code than the cap.

## Smell

### S1. The index is sized from a caller's frame count, up front and uncharged, and the public function panics on a large count

`KeptItems::new(frames)` allocates `next_pow2(2 * frames)` `u32` slots twice,
once for modality and once for VOI. It uses an infallible `resize`, before any
frame is read and whether or not any frame carries a LUT.

- **The remote route.** `frames` is the parsed item count, bounded at about
  441,000. That gives 2^20 slots per index, 8 MiB in all. The allocation is
  outside the `MAX_STAGED_BYTES` accounting, but it is bounded.
- **The public `ocelli_dicom::frame_lut_tables`.** It takes `frames` from its
  caller. Run on one-frame metadata:
  - `frames = 2^26` succeeds after allocating 2 × 2^27 × 4 bytes, which is
    1 GiB of index.
  - `usize::MAX / 4` panics with capacity overflow in `raw_vec`.
  - `usize::MAX` panics the same way. The `checked_next_power_of_two` fallback
    of `usize::MAX / 2 + 1` slots overflows in `resize`.

In wasm, that panic is a trap rather than `TooLarge`.

Fix: grow the index from the kept count instead of sizing it from the frame
count. Start small and double with a rehash when the load passes one half,
using `try_reserve` that maps to `FrameLutTablesError::TooLarge`. Charge the
slots to `max_bytes`, or bound them by it. This also removes the allocation
for instances that carry no LUT.

## Checks asked for

1. **Adversarial input.** Constructed and timed as D1. This is quadratic within
   the body bound, so it is a defect.
2. **"At most 4 probes per frame" is not a bound.** It is a property of FNV-1a
   on the test's own input, `distinct(at)`. Nothing in the code limits probes,
   and D1 reaches 16,000 per frame.

   The assertion is not flaky. Both the input and the hash are deterministic,
   so it always passes or always fails, and today it passes. Under a probe cap
   the same assertion becomes a real bound, provided the test also runs with
   the colliding hash.
3. **Sizing.**
   - There is no arithmetic overflow, because `saturating_mul` and
     `checked_next_power_of_two` handle it, but the fallback size itself
     panics in `resize`. See S1.
   - Remote frame counts come from parsed items, bounded by the 152-byte record
     bound at about 441,000, so the index is at most 8 MiB.
   - A "huge frame count with tiny frames" body cannot pass the record bound,
     because empty items still cost 152 bytes of record each.
4. **Mutations.** Every file was restored afterwards.
   - **Red:**
     - C1, C3
     - S1, S2, S4, S7, S8, S9
     - R2, R3, R4b, R6, R7, R8, R9, R10c
     - V2
     - B1, B2, B3, B4, B6, B7, B8, B10
     - W1, the writer's field renamed
   - **New mutations on the index, all red:**
     - R1c, equality by pointer only: 2 dicom tests, plus the alternating and
       byte-identical remote tests.
     - R1d, key equality merges tables: `a_hash_collision_never_merges_different_tables`.
     - R12b, key ignores signedness, and R12c, last-item shortcut ignores
       signedness: both red through
       `one_shared_voi_item_reads_its_first_value_by_each_frames_signedness`.
     - R15, slot fixed at 0: `the_kept_index_compares_linearly_in_the_frames`.
     - R14, kept item never inserted: 4 tests.
   - **N1, `null` accepted again:** red through `a_null_voi_binding_is_refused`.
   - **Green, as expected:**
     - S6, unreachable, accepted in pass 3.
     - V3, equivalent, pass 1 N1.
     - R16, which removes the last-item pointer shortcut. It is equivalent,
       because the shortcut only skips hashing.
