# F-300 review, slices C and D, pass 1

**Reviewed**: staged change set against HEAD `7389ca33`, staged tree `e6f83f818ad26d34ae553092c53a8a7ccc7c5b8a`. Scope is slice C (the decode route's LUT items, the VOI LUT wire, window source codes 3 and 5, `set_window_rules`, `stage_modality`, AC3 to AC5, AC9, AC13) and slice D (`Presentation::install_voi_lut` and `remove_voi_lut`, `accept_voi_lut`, the declared-range byte scaling in `colour.rs`, AC6 to AC8) of `.claude/plans/F-300-design.md`, read with `.claude/scratch/F-300-progress.md`. Everything ran in a private `git worktree` under the reviewer scratch directory. Applying the staged patch there gave the same tree hash, and the tree was confirmed restored after every mutation. The canonical index was not touched.
**Author / reviewer**: author is the F-300 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that reviewed slices A and B and wrote none of slices C and D or the plan.
**Result**: 0 defects, 3 smells, 3 nitpicks

## Acceptance challenged

- **AC5, Modality LUT on the decode route, C.11.1.1.1.** First mapped 0, data `[0, 100, 200, 300]`, stored `[0, 1, 2, 3, 5]`: inputs 0 to 3 map to the entries, and 5 is above the last mapped value 3, so `[0, 100, 200, 300, 300]`. First mapped 2, data `[10, 20, 30, 40]`, stored `[0, 2, 3, 5, 7]` gives `[10, 10, 20, 40, 40]`. Slope 2 and intercept 7 beside the item are ignored. Recomputed and agrees. Dropping the item at resolution turns the fixture red.
- **AC6, 8-bit VOI LUT, C.11.2.1.1.** Raw `0xFFFE` is SS -2 for a signed VOI input, and data `[0, 85, 170, 255]` covers inputs -2 to 1. -3 clamps to the first entry and 2 to the last, giving bytes `0, 0, 85, 170, 255, 255`, and `round(v * 255 / 255) = v`. The wire is 16 + 16 bytes. Writing the first mapped value unsigned turns the decode fixture red. Dividing by `2^bits` instead of `2^bits - 1` turns this fixture red (255 becomes 254).
- **AC7, 16-bit by the declared range.** `round(v * 255 / 65535)`: 1024 gives 3.984, so 4. 2048 gives 7.969, so 8. 4095 gives 15.934, so 16. Agrees. Removing the scaling turns both the session fixture and the `colour.rs` unit red.
- **MONOCHROME1 under a 16-bit item, C.11.6.** The reflection is within the declared range before scaling: `65535 - 1024 = 64511`, and `64511 * 255 / 65535 = 251.016`, so 251. Agrees.
- **The exactness argument in `colour.rs`.** Entries are integers no larger than 65,535, so `v * 255` is at most 16,711,425 < 2^24 and exact. A 16-bit quotient is `v / 257`, which cannot be k + 0.5 because `2v = 257(2k + 1)` would make an even number odd. Its distance from a half is at least 1/514, far above one `f32` unit below 256. Sound.
- **AC8 and the lead's identity rule.** A stale epoch refuses and consumes the slot. A window batch under the table is refused whole. `enable 0` naming another frame refuses, and naming the displayed frame restores the window. Moving `enable 0` ahead of the identity check turns the session test red.
- **AC9.** Swapping the branch order so the pair wins over the item turns the fixture red.
- **AC4.** Making the range rule use auto, or storing the rule before the `pt_enabled` check (half-apply), each turns the fixture red.
- **Challenge, a second frame with its own item (plan state row "LUT for A, frame B with its own LUT").** No test covered it, see S1. A reviewer test confirmed today's code is right: B's table replaces A's and `enable 0` then restores the original window. It also showed that without `enable 0` a committed frame B is drawn through A's table, bytes `10, 10, 20, 10`, see S3.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `cargo test -p ocelli-wasm --features decode-worker --test remote_independent` | private worktree, tree e6f83f81 | now | 0, 40 passed |
| `cargo test -p ocelli-wasm --test remote_display` | same | now | 0, 7 passed |
| `cargo test -p ocelli-wasm --lib session::` | same | now | 0, 69 passed |
| `cargo test -p ocelli-render --lib colour`, `cargo test -p ocelli-viewport` | same | now | 0, 12 passed and the viewport suites green |
| `cargo clippy --all-targets -D warnings` for `ocelli-wasm`, `ocelli-render` and `ocelli-viewport`, and `ocelli-wasm --features decode-worker` | same | now | 0 and 0 |
| C1 scaling removed in `voi_lut_display_byte_value` | colour.rs | now | red, AC7 session and unit, restored |
| C3 divide by `declared_max + 1` | same | now | red, AC6, restored |
| S1 `enable 0` before the identity check | session.rs | now | red, AC8 session test, restored |
| S2 kept window ignored when a second item installs (`Some(kept) => kept`) | session.rs:773 | now | **green**. Red with the reviewer's challenge test added |
| S4 source clear keeps the item (`:407` removed) | session.rs | now | **green** |
| S5 snapshot restore keeps `window_under_lut` (`:1281-1283` removed) | session.rs | now | **green** |
| R1 and R1b VOI and Modality dedupe compared by entry count only | remote.rs:469-498 | now | **green** |
| R2 64 MiB cap check removed | remote.rs:462 | now | **green** |
| R9 VOI wire reserved at the first decoded item's length instead of `voi_wire_max` | remote.rs:1759 | now | **green** |
| R3 colour VOI refusal removed, R4b pair wins over the item, R6 first mapped unsigned on the wire, R7 range rule uses auto, R8 half-applied rule, R10b Modality LUT dropped at resolution | remote.rs | now | each red, restored |
| V2 refuse every batch under a VOI LUT | commands.rs | now | red, two fixtures, restored |
| V3 the aspect-route VOI LUT guard removed entirely | commands.rs:448-462 | now | **green**, see N1 |
| `git diff --cached` scan for `as` casts and cast-lint `allow` | canonical index | now | none. One `expect(clippy::too_many_arguments)` with a reason on the wasm export, the `accept_presentation_mask` precedent |
| Folder viewer facts validation | `decode-worker.js:655`, `render-worker.js:1311` | now, read | `windowSource > 2` throws `attribute` before the frame is posted |

## Defects

None.

## Smells

### S1, three session transitions that decide which table draws are unpinned

**Where**: `crates/ocelli-wasm/src/session.rs:773` (an item replacing an item keeps the original window), `:407` (a source clear drops the item), `:1281-1283` (a snapshot restore without an item forgets the kept window).
**What**: Each mutation above leaves every test green. With the first one, installing frame B's own item while A's is installed answers `2` (`voi-lut`) and A's table stays. If the worker then publishes, B is drawn through A's table, which is a quietly wrong pixel. The plan names this transition in its state table ("LUT for A, frame B with its own LUT, B's LUT replaces A's, `window_under_lut` keeps W").
**Smallest regression**: the reviewer test, which commits A, accepts table `[10, 20]`, commits B, accepts `[30, 60]`, draws `30, 30, 60, 30`, sends `enable 0` naming B and checks the original window comes back. It kills the mutation. Add one row each for a source clear with an item installed and for a snapshot restore.

### S2, the stage-time LUT store's dedupe key, cap and wire sizing are unpinned

**Where**: `crates/ocelli-wasm/src/remote.rs:469-498` (dedupe), `:455-466` (64 MiB charge), `:595-599` and `:1759` (wire reserved at the largest item).
**What**: The code is right today. `LutDescriptor`'s `PartialEq` is derived over inputs, values, bits, declared count, range and first mapped value, so two different tables never compare equal. The charge uses `checked_mul` and `checked_add`, and the wire is sized from the largest item. But weakening the key to entry count, removing the cap, or sizing the wire from the first item all leave every test green. A weakened key draws one frame through another frame's table. A missing cap lets per-frame tables reach about four times the body, because table data is 2 bytes per entry in the body and 8 in the store.
**Smallest regression**: a two-frame instance whose per-frame groups carry two different VOI items of the same length, decoded in order, each frame's wire matching its own item. A second instance whose second frame's item is longer than the first's, whose second decode must succeed. A cap row, whose stage must refuse `too-large`, can use 129 distinct 65,536-entry tables.

### S3, no AC covers a resident show, and the session does not bind an item to its frame

**Where**: the session holds one item with no frame identity (`session.rs:735-790`). The plan's AC10 covers a commit only. `runShow` (`show_resident`) is lifted into the packaged render worker by scope item 1.
**What**: Per the lead's decision, commit and resident show no longer drop the item, so "A's LUT never draws B" rests on the worker. Executed: committing B without `enable 0` draws B through A's table. On the show path there are two gaps:
- Showing a resident frame without an item after A needs `enable 0` naming A before the show, or naming the shown frame after it. `show_resident` sets the identity, so both work.
- Showing a resident frame A that has an item draws A through the window, because no decode runs, the decode module sends no wire, and the session keeps the item per session, not per cached frame the way it keeps the F-247 mask (`frame.mask_shared()`). Unless the render worker keeps each frame's wire and re-accepts it after the show, that frame is quietly wrong.
**Smallest regression**: in slice E, an AC10 sibling for `runShow` in both directions, A with an item to resident B without, and B back to resident A, with bytes checked. Alternatively the lead could store the item in the frame cache entry as the mask is stored.

## Nitpicks

- **N1**, `crates/ocelli-viewport/src/commands.rs:448-462`. The early `Sequence` refusal cannot be observed: `Presentation::replace_window` already refuses `Sequence` under an item, and the candidate is discarded, so removing the guard leaves the same answer and state. It only saves the candidate clone, and the comment should say that rather than imply the refusal depends on it.
- **N2**, plan row "LUT installed, `accept_voi_lut(enable 0)`, refusal none". The code refuses a non-displayed identity per the lead's decision. Amend the plan row so the contract matches.
- **N3**, folder viewer, mid-story. A monochrome VOI LUT frame was refused `voi-lut` by name at decode. It now decodes, and the page refuses it `attribute` at facts validation until slice G. The refusal happens before posting, so nothing draws. `use.html` says this accurately.

## Question 3, `enable 0` with or without the identity check

The identity check is correct. A stale `enable 0` is one meant for a frame that is no longer displayed:
- **Without the check**, it drops whatever item is installed. If a newer frame C's item is installed, C is then drawn through the window, a quietly wrong pixel, and nothing reports it.
- **With the check**, it refuses only when the named frame is not displayed. In that case the installed item belongs to the displayed frame, as long as the worker keeps the S3 invariant, so keeping it is right.

The legitimate flows still work: `enable 0` naming the outgoing frame before the commit, or naming the new frame after it, because both commit and `show_resident` set the identity (executed). A commit that the session refuses leaves the old frame and its item displayed together, which is also correct. Neither form removes the dependency on the worker that S3 describes.

## Verified clean

- **Stage order.** The decode side applies stage 1 only, the Modality LUT item or the rescale, never both (C.11.1). The VOI item is never applied there: the AC9 fixture checks the samples are the modality values and the record is code 5 with no window. Stage 2 is the session's item. Stage 3 reflects about the item's declared range, and the byte scaling follows it. Inversion is the record's `invert` flag consumed once by the chain.
- **Signedness.** Modality first mapped by Pixel Representation and VOI first mapped by the VOI input both come from slice B's resolvers. A colour frame carrying either item is refused by name, mutation-killed.
- **The wire.** It is little-endian. The decoder checks the declared count fits `u16`, bits fits `u8`, and `16 + 4n` equals the length exactly, then `LutDescriptor::new` validates 0 as 65,536, bits 8 or 16, and the entry range. Refusals consume the slot, tested for declared 0 with four entries and for bits 12.
- **Overflow.** `voi_wire_len`, `charge` and `count.checked_mul(4)` are all checked. `wire.get(at..at + 4)` uses constant offsets.
- **Casts.** None in the diff.
- **`set_window_rules`.** It refuses without half-applying, mutation-killed. `stage_modality` drops trailing padding and answers empty when absent (AC13).
- **Folder viewer.** Codes 3 and 5 throw `attribute` in `parseFactsRecord` before any post. A Modality LUT frame decodes through its table and draws under code 0 or 1. No path draws a wrong pixel.

## Limitations and handoff

- I did not run `viewer-browser`, `remote-display.mjs`, the wasm builds, size or any gate. The known decode gzip overage and the `DECODE_EXPORTS` guard line were not re-examined.
- `docs/lld/frame-open.md:76-78` still says the remote route refuses on both LUT sequences. That falls to the story's documentation step and is not judged here.
- Unmeasured concern: `cache_frame_metadata` re-parses each frame's item through `frame_modality_lut` and `frame_voi_lut` before deduping. A 2,000-frame instance with one shared 65,536-entry item therefore builds and compares about 2,000 tables of 512 KiB transiently at stage time. I did not measure it.
- Next: the implementer for S1 and S2, the lead for S3 and N2, then pass 2.
