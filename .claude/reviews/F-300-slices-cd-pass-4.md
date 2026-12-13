# F-300 slices C and D, review pass 4

Reviewer: an independent agent, not the author. The tree reviewed is staged
tree `07bda5f83d800aeec88f4f69d13750d673814a6c`, read as a delta against pass 3's
tree 11842b32. All probes, builds and mutations ran in a private worktree under
the scratchpad, which has since been removed. The canonical index was not
touched.

My pass 3 premise that 0.1 is on npm was wrong, and the lead's decision on D1
stands: version 1 with `voiBinding` as a named optional field.

**Count: 1 defect, 0 smells, 1 nitpick.**

## Checks asked for

### 1. The fixture cannot drift

`the_bound_snapshot_bytes_are_the_typescript_fixture` (`session.rs`) uses
`include_bytes!` to load `packages/core/src/snapshot-voi-binding.fixture.json`.
It compares that file byte for byte with `session.snapshot()`. These writer
mutations went red:

| Mutation | Red |
|---|---|
| W1, rename the record field to `voiBind` | the fixture test and `an_unbound_version_one_table_is_stripped_at_the_session` |
| W3, rename the binding's `index` to `idx` | the fixture test |
| Fixture edited, `width` 400 to 401 | the Rust fixture test and the TS `parses the Rust writer's bytes with the binding named` |

Both sides pin the same file, so this check passes.

### 2. Canonical decimal, executed on both readers

| `content` | Rust `decimal_u64` | TS `parseSnapshot` |
|---|---|---|
| `"0"` | 0 | accepted |
| `"00"`, `"000"` | refused | Json |
| `"1"` | 1 | accepted |
| `"18446744073709551615"` | `u64::MAX` | accepted |
| `"18446744073709551616"` | refused | Json |
| `"99999999999999999999"` | refused | Json |
| `"018446744073709551615"` | refused | Json |
| `"١"`, `" 0"`, `"0 "`, `"0x1"` | refused | Json |

The two readers agree on every value tested. The TS test does not pin `"0"`
or `"00"`. They are correct by execution, so this is not a finding.

### 3. `boundary.wasm.test.ts` on a fresh dev build

I built the default dev module:

```
wasm-pack build crates/ocelli-wasm --dev --target web --out-dir target/boundary-wasm
```

I also built the `volume-worker` module into `pkg-volume`, using the
`bin/ocelli.sh wasm-volume` features. The test file loads that module for its
volume cases. The run:

```
OCELLI_BOUNDARY_MODULE=target/boundary-wasm npx vitest run --config vitest.boundary.config.ts
```

Result: **27 of 27 passed**.

Without `pkg-volume` and the module path, all 27 fail on module load. That is
a setup step, not a code fault.

### 4. Mutations

The same set as pass 3 plus the new ones. Every file was restored afterwards.

- **Red:**
  - C1, C3
  - S1, S2, S4, S7, S8, S9
  - R2, R1c, R1d, R12b, R3, R4b, R6, R7, R8, R9, R10c
  - V2
  - B1, B2, B3, B4, B6, B7, B8, B10
  - R14, last-only dedupe, red through `alternating_voi_tables_are_kept_once_each`

  The three B mutations that pass 3 found green are now red through these
  tests:
  - B1 through `a_snapshot_table_is_stripped_on_new_content_at_the_same_index`
  - B2 through `a_snapshot_table_is_stripped_under_a_new_stack_epoch`
  - B4 through `an_unbound_version_one_table_is_stripped_at_the_session`
- **Green, as expected:**
  - S6, which is unreachable, as accepted in pass 3.
  - V3, equivalent, recorded in pass 1 N1.
  - R13, which drops the entry-count pre-check. It is equivalent because equal
    elements have equal counts.

A B A B with two 65,536-entry tables gives these results. The pixels were
checked on the first two and last two frames.

| Layout | Result |
|---|---|
| A B A B, 129 frames | `Ok`, refused before this pass |
| A B A B, 400 frames | `Ok` |

Pass 3's S1 is resolved.

### 5. Cost of comparing every kept table: the defect

## Defect

### D1. The all-kept scan is quadratic, and a 1.3 MB instance stalls the stage for 14.6 s

`kept_or_read` (`crates/ocelli-dicom/src/frame_presentation.rs`) runs
`kept.iter().find(...)` for every frame. Each frame with a new table scans
every kept item. Small tables all share an entry count, so the
`entries` pre-check never short-circuits. Each comparison then falls through to
`MetadataElement` equality.

I timed `StagedDecode` staging natively, release build. Every frame carries
its own distinct 4-entry VOI table. The baseline is the same tree with
`find` replaced by the previous `last().filter`.

| Frames | Body | All-kept (this tree) | Last-only baseline |
|---|---|---|---|
| 2,000 | small | 113 ms, against 10 ms for 2,000 identical tables | 8 ms |
| 4,000 | 337 KB | 446 ms | 19 ms |
| 8,000 | 673 KB | 2.20 s | 42 ms |
| 16,000 | 1.34 MB | **14.57 s** | 83 ms |

The growth is worse than quadratic.

Nothing bounds this:
- The body bound is 64 MiB.
- The 64 MiB table bound charges 32 bytes per 4-entry table, so it allows
  about two million distinct tables.

A remote instance of a few megabytes therefore holds the decode worker for
minutes before the first frame. Before this pass the stage was linear.

The large-table cost is smaller, measured against a first-entry-differs
baseline:
- 128 distinct 65,536-entry tables that differ only in their last entry take
  287 ms, against 243 ms when they differ in the first entry.

Fix: index the kept items by a key instead of scanning them. Two options:
- Key a `HashMap` by signedness, entry count and a hash of the LUT Data bytes,
  and compare by value only on a hash hit.
- Or keep the scan but cap the number of distinct tables compared.

Then add a fixture that pins linear cost, for example 16,000 distinct small
tables staged under a generous time bound, or a comparison counter.

## Nitpick

### N1. The readers disagree on `"voiBinding": null`

On the Rust side, `Option` with `#[serde(default)]` reads `null` as `None`. I
confirmed by execution that `decode` returns `Ok`, binding `None`. TS
`parseSnapshot` refuses the same record as Json, code 3. The writer never
emits `null`, and an unbound item is stripped, so this has no pixel effect.
But the LLD now says both readers refuse anything version 1 does not name.

Fix either way:
- Refuse `null` in Rust with a `deserialize_with`.
- Or accept it in TS.
