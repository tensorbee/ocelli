# F-300 slices C and D, review pass 6

**Count: 1 defect, 1 smell, 1 nitpick.**

Reviewer: an independent agent, not the author.

Tree reviewed: staged `e445254e649a99522d4f2cc5a486fc4f83af1b36`, read as a
delta against pass 5's tree 4ec5c1d6.

Every probe and mutation ran in a private worktree under the scratchpad. That
worktree has been removed. The canonical index was not touched.

## Pass 5 findings: both fixed by execution

**Pass 5 D1, the hash-collision attack, is fixed.** I staged bodies end to end
through `StagedDecode` with `decode-worker`, release build. I used the pass 5
generator, set to collide at k = 21, which also collides at every smaller mask
the growth passes through. For each run I checked the wire of frames 0, 1, 17,
n/2 and n-1.

| Frames | Body | Colliding tables | Plain distinct tables (control) |
|---|---|---|---|
| 64,000 | 5.4 MB | 546 ms | 546 ms |
| 200,000 | 16.8 MB | 1.61 s | 1.59 s |
| 441,504, the record bound's maximum (64 MiB / 152 - 1) | 37 MB | 3.19 s | 3.22 s |

Colliding and plain bodies now cost the same. The remaining time is parsing
and records, not the index.

**Pass 5 S1, index sizing, is fixed.** The index grows from the kept count.
Each doubling re-indexes every kept item with at most 16 probes, so the
amortised cost is linear. `a_frame_count_past_the_bound_refuses_without_allocating`
covers 2^26 and `usize::MAX`.

## Defect

### D1. An alternating shared table is re-hashed on every frame, so work is not bounded by the body

`kept_or_read` skips hashing only when the element is the same one the
**previous** frame read. Take an instance whose frames alternate between two
kinds:

- a per-frame item carrying a small table
- an empty per-frame item that falls back to a 65,536-entry top-level (or
  shared) VOI LUT item

The large item is then re-hashed by FNV-1a, byte by byte, on every other frame.
That is 128 KiB of hashing per fallback frame, carried by about 35 bytes of
body. The equality check that follows is cheap, because `ptr::eq` decides it.

Timed through `StagedDecode`, release, native:

| Frames | All frames fall back | Alternating | Alternating body |
|---|---|---|---|
| 2,000 | 2.6 ms | 399 ms | 0.22 MB |
| 8,000 | 5.8 ms | 1.60 s | 0.49 MB |
| 32,000 | 19 ms | **6.42 s** | 1.57 MB |

The cost is frames × table size. A body of about 15 MB holds the record
bound's roughly 441,000 frames, which extrapolates to about 90 s natively, and
more in wasm.

Pass 4's tree compared by `ptr::eq` before reading any data and had no hash, so
this path came in with pass 5's index. I did not try this shape in pass 5.

Fix: make hashing cost at most once per distinct element. Either of these works:

- Check `ptr::eq` against every kept item before hashing. This is cheap,
  because a resolved element is a per-frame item, the shared item or the
  top-level item, and at most two of those are not per-frame.
- Keep a small pointer-keyed memo, for example the last two elements read, or
  the shared and top-level elements resolved once for the instance.

Pin the fix with an alternating fixture that counts bytes hashed, or with a
stats counter, so the test does not depend on timing.

## Smell

### S1. The probe-cap test does not pin the cap

`a_colliding_hash_probes_at_most_the_cap_per_frame` asserts two things:

```
stats.longest <= PROBE_CAP
stats.compared <= PROBE_CAP * 16_000
```

Both compare against the constant being tested. I changed `PROBE_CAP` from 16
to `1 << 20` and then to `64`. Every `lut_table_tests` test stays green under
both. With the cap at `1 << 20`, the `|_| 0` hash makes that run fully
quadratic again, which is pass 5's D1.

Setting the cap to `usize::MAX` fails to compile, because of the
`PROBE_CAP * 16_000` multiplication, so it is not useful as a check either.

Fix: assert against literals that encode the intended bound, for example
`stats.longest <= 16` and `stats.probes <= 16 * 16_000 + growth`. The test
should go red when the constant is removed or raised.

## Nitpick

### N1. Two texts state stale numbers

- `docs/lld/frame-open.md:82-83` still opens with "keeping each distinct table
  once". Lines 91-92 now say that a table not found within the cap is "read and
  kept again". The opening should say each distinct table is kept once unless
  a lookup passes the cap.
- `distinct_voi_tables_past_the_staged_bound_refuse_the_stage` says "128 would
  be exactly the bound". The per-frame index charge and the slot charge now
  share that bound, so 128 distinct 65,536-entry tables also refuse.

## The checks asked for

### 1. Superlinear paths

- **Rehash:** amortised linear, at most 16 probes per re-indexed item.
- **Per-frame index:** charged first and reserved once.
- **Byte-equality scan inside the cap:** reached only on an exact
  `(signedness, entries, 64-bit hash)` key match. It is bounded by 16
  comparisons per frame, and by a body that has to carry the data being
  compared.
- **The one remaining path is D1**, which is hashing rather than probing.

### 2. Doubling, the cap, and wrong tables

- **The rehash cannot loop.** `index()` stops at the cap or at the first free
  slot.
- **Past the cap, an item is left out of the index but stays in `kept`.** The
  only consequence is a later dedupe miss.
- **A lookup returns a table only on key equality plus element equality, by
  `ptr::eq` or by value.** The mutations R1d and R1e, which drop the element
  check or the key check, go red. Under `|_| 0`, each of the 16,000 frames
  maps to its own values, which the existing test checks frame by frame.
- **No two frames can share a wrong table.**

### 3. Charging

- **No overflow.** Every addition goes through `checked_mul` and
  `checked_add`. The frame charge uses `checked_mul(size_of::<FrameLutIndex>())`,
  and the slot charge is computed as `size - len`, where `size` is at least
  `2 * len`.
- **A refusal returns `Err` before the tables are returned.** All partial state
  is local and is dropped with them.
- **The remote route maps every refusal to `RemoteError::TooLarge`.**
- **The 441,504-frame maximum still stages.**

### 4. Mutations

Every mutation from earlier passes is red:

- C1 and C3
- S1, S2, S4, S7, S8 and S9
- R2 through R10c, and R12b, R12c, R14 and R15
- V2
- B1 to B4, B6 to B8, and B10
- W1 and N1

The new mutations:

| Mutation | Result |
|---|---|
| R17, no per-frame index charge | red |
| R18, no slot charge | red, through `the_index_slots_are_charged` |
| R20, no re-index on doubling | red |
| R1c, ptr-only equality | red |
| R1d, element equality skipped | red |
| R1e, key equality skipped | red |
| R19, probe cap raised | **green**, which is S1 |

Green as expected:

- S6, which is unreachable
- V3, which is equivalent

### 5. `docs/lld/frame-open.md`

**Accurate:**

- The index starts empty.
- It doubles from the kept count at half load. `grow` requires
  `2 * (kept + 1) <= slots`.
- Slots, per-frame indexes and tables are all charged to one bound.
- A lookup probes at most 16 occupied slots.
- A table not found within the cap is kept again, never as a wrong table.

**Inaccurate:**

- "So the cost is linear in the frames" holds for probing, but D1 shows that
  hashing costs frames × table size.
- The opening line, "keeping each distinct table once", contradicts the
  cap-miss sentence. See N1.
