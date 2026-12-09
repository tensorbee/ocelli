# F-300 slices C and D, review pass 3

Reviewer: independent agent, not the author. Tree reviewed: staged
`11842b325d12aca761825a5f60e385c3e1b038e8` against HEAD 7672a206, delta read
against pass 2's tree 9c28d7df. Every probe and mutation ran in a private
worktree under the scratchpad, since removed. The canonical index was not
touched.

**Count: 1 defect, 2 smells, 1 nitpick.**

## Lead decisions

- **A snapshot's table belongs to the frame it was captured on.** Met by
  execution, see the restore matrix. The one gap is test coverage, S2.
- **No pointer-identity key is exported.** Met. `LutItemKey` and both key
  functions are gone. `frame_lut_tables` compares with `ptr::eq` or value
  equality internally and exports only indexes.

## Restore matrix, by execution

2x2 frame `[40, 40, 240, -160]`. Grey window bytes `[128, 128, 255, 0]`.
Table A `[10, 20]` first mapped 40 draws `[10, 10, 20, 10]`. Table B
`[30, 60]` draws `[30, 30, 60, 30]`.

| Variant | Result |
|---|---|
| Right frame, after `enable 0` (pass 2 D1 sequence) | Reinstalls A, bound to A. Scroll away and back brings it back, a new commit at index 0 drops it, and `enable 0` is then truthful. Pinned by the implementer's test |
| Right frame, table still installed | Installs A. `enable 0` drops it, window bytes back |
| Wrong frame, B displayed with its own table | A stripped, window 40/400 restored, window bytes. Re-showing B gives B's bytes |
| Same index and epoch, new content | Stripped, window bytes |
| Restack, new epoch, same key and content | Stripped. A restack also clears the installed table, so no unbound snapshot is taken there |
| `release_frame` of displayed A, then restore | A still displayed, so A installs, `[10, 10, 20, 10]`. The keep is a no-op because the entry is gone. Scroll away drops it, the next show refuses because the frame is not resident, and a re-commit draws the window. Same as `accept` after a release, see N1 |
| `release_series`, then restore | As above, and `enable 0` drops it |
| Snapshot with no table, restored onto A with a table | Table removed, window bytes. A's entry still holds A's table, so a re-show brings A's bytes back, which follows "the table belongs to the frame". `enable 0` then clears it |

No restore left a table that a later commit, show or `enable 0` treats as
another frame's.

## Defect

### D1. The public TS reader refuses every snapshot taken over a VOI LUT

`crates/ocelli-viewport/src/snapshot.rs:458-475` adds `voiBinding` to the
version-1 record. `packages/core/src/snapshot.ts:118-125` `RECORD_KEYS` does
not list the field, and `parseSnapshot` refuses any unlisted key. This was
run against the built `packages/core/dist/snapshot.js` with the exact bytes
`session.snapshot()` produced over table A:

- with `voiBinding`: `{"ok":false,"code":3}`, `SNAPSHOT_ERROR.Json`
- the same record with the key deleted: `{"ok":true,...}`

So `parseSnapshot`, exported from `@ocelli/core` (`index.ts:378`), refuses
every snapshot the session takes while a VOI LUT Sequence item is shown.
Snapshots without a table are not affected.

`docs/lld/viewport.md` section Snapshot also says "A reader refuses every other
version and every field that version does not name". This change adds a field
to version 1, so the following are now true:

- 0.1 is on npm (F-298). Its Rust reader refuses a new bound record as `Json`
  rather than `UnknownVersion`, so the version number no longer tells a reader
  what it can read.
- `content` is a full-range `u64` hash in JSON. JS `JSON.parse` reads it as an
  `f64`, which is exact only to 2^53. If a TS reader re-serialises the record,
  the content changes, the binding no longer matches, and the table is
  stripped. That is the safe direction, but the round trip still loses data.
- No LLD line describes `voiBinding` or the restore rule.

The fix needs the lead to decide whether this is version 2 or an additive
field in version 1, which the LLD rules out today. Then:

1. Add `voiBinding` to the TS reader: the key list, a reader with
   `deny`-style checks, the `ViewportSnapshot` field, and a test fed with bytes
   the Rust writer produced.
2. Carry `content` as a decimal string or as two `u32` values.
3. Add the binding and restore rule to the LLD Snapshot paragraph.

## Smells

### S1. Last-kept dedupe gives a spurious `too-large` for alternating tables, and the LLD says "distinct"

`frame_lut_tables` (`frame_presentation.rs:444-506`) compares each frame's
element only with the last kept one. Measured through `StagedDecode` with two
65,536-entry tables:

| Layout | Distinct bytes | Charged | Result |
|---|---|---|---|
| A B A B, 4 frames, 2-entry tables | small | 4 tables | every frame's wire correct, including a revisit of frame 0 |
| A B A B, 128 frames | 1 MiB | 64 MiB | `Ok("128")` |
| A B A B, 129 frames | 1 MiB | 64.5 MiB | `Err("too-large")` |
| A x100 then B x100, 200 frames | 1 MiB | 1 MiB | `Ok("200")` |

The pixels are correct and the cap is enforced, because every push is charged.
This is a dedupe miss, not a wrong pixel. But the whole instance is refused
when only 1 MiB of distinct tables exists.

Both the doc comment ("when the distinct tables would hold more than
`max_bytes`") and `docs/lld/frame-open.md:82-83` ("keeping each distinct table
once") are false for this layout.

Fix, either:

- Compare against every kept table, short-circuiting on entry count and then on
  a cheap hash. The kept set is bounded by the same 64 MiB, so the cost is
  bounded.
- Or reword both texts to "consecutive" and accept the refusal.

### S2. The restore identity check is pinned on the index only

These mutations stay green across `session::`, `remote_display` and
`ocelli-viewport`:

- **B1.** Match on index and epoch, ignoring content.
- **B2.** Match on index and content, ignoring epoch.

Under B1, my same-index-new-content probe installs the old content's table on
the new frame and draws `[10, 10, 20, 10]`, a quietly wrong pixel. The real
code strips it.

Related to this:

- **B4.** An unbound item answering `Ok(None)` is green at the session level.
  The viewport backstop (B5) is red through
  `an_unbound_snapshot_table_is_never_installed`, so the session's fallback
  path for an unbound item has no session test.
- **B9** could not be built, but it is the same path.

Fix: add two session fixtures.

1. Snapshot over A, re-commit index 0 with new content, restore, expect window
   bytes.
2. Snapshot over A, restack, re-commit the same content under the new epoch,
   restore, expect window bytes.

Unbound items are reachable from legacy or hand-made v1 records, so add a
session test for that fallback too.

## Nitpick

### N1. A table installed on a displayed frame whose entry was released is uncharged

After `release_frame` or `release_series` of the displayed frame, both a
restore and an `accept` install the table with `frames.pressure().used == 0`,
since `keep_voi_lut` finds no entry. Behaviour is correct and the next commit or
scroll drops it. The table is at most 512 KiB. This is not new in pass 3, and
it is noted only so the accounting gap is deliberate.

## Unreachable claims

- **`drop_voi_lut` refusing** an installed table with no window kept under it.
  Every route that installs a table also sets `window_under_lut`:
  - `install_voi_lut` (`session.rs:793-809`)
  - restore with a binding (`:1388`)
  - the viewport's `install_voi_lut`, called only from the session

  No command, restack, release or restore sequence I ran reached the refusal.
- **The show-drop branch** in `show_voi_lut` (`:841-843`). The S6 mutation,
  making the drop a no-op, stays green, which is consistent with it being
  unreachable. The selection change, same-index show, re-commit after release
  and restack variants all clear or drop before it.

I accept both claims.

## Mutations re-run

Red unless marked. All files were restored.

| Mutation | Result |
|---|---|
| C1 no scale, C3 divide by 2^bits | red |
| S1 enable 0 before identity | red, 2 tests |
| S2 kept window ignored, S7 enable 0 keeps kept, S8 accept not kept | red |
| S4 clear keeps table | red |
| S9 commit keeps table | red, 2 tests including the new binding test |
| S6 show-none no drop | green, unreachable as above |
| R2 cap removed (now in `charge`) | red |
| R1c VOI reuse by pointer only | red, `byte_identical_per_frame_voi_tables_are_kept_once` |
| R1d VOI reuse of any last item | red, 3 tests |
| R1b modality reuse of any last item | red |
| R12b VOI reuse ignores signedness | red, `one_shared_voi_item_reads_its_first_value_by_each_frames_signedness` |
| R3, R4b, R6, R7, R8, R9, R10c | red |
| V2 refuse every batch | red |
| V3 guard removed | green, equivalent as recorded in pass 1 N1 |
| B3 wrong frame installs | red |
| B5 viewport honours unbound | red |
| B6 restore not re-kept, B7 no redraw, B8 no binding recorded, B10 under not set | red |
| B1 ignore content, B2 ignore epoch, B4 session unbound installs | **green**, S2 |
| B11 encode binding unfiltered | green, equivalent because the session builds a binding only with a table installed |

Pass 1's R1 anchor (count-keyed dedupe) no longer exists. It is replaced by
R1c, R1d and R1b against `frame_lut_tables`.
