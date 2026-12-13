# F-300 review, slices C and D, pass 2

**Reviewed**: staged change set against HEAD `7389ca33`, staged tree `9c28d7df542b7387d75a00ff612ff7554166d197`, against pass 1's tree `e6f83f81`. Everything ran in a private `git worktree` under the reviewer scratch directory. Applying the staged patch there gave the same tree hash. The worktree is removed and the canonical index was not touched.
**Author / reviewer**: author is the F-300 implementer agent. Reviewer is the independent Claude Opus 5.5 subagent that wrote pass 1 and none of the code.
**Result**: 1 defect, 1 smell, 0 nitpicks

## Acceptance challenged

- **Pass 1 S3, under the lead's decision that the session binds a table to its frame.** I traced every route that changes stage 2: commit, resident show, source clear, `enable 0`, snapshot restore. The snapshot restore route breaks the invariant, see D1. The others hold:
  - A commit drops the installed table. My pass 1 case, a new frame drawing `10, 10, 20, 10` through the earlier frame's table, now draws the window, and the implementer's test pins it. Removing the drop at commit turns that test red.
  - A resident show reinstalls the shown frame's own table.
  - `enable 0` clears the kept table.
- **Pass 1 S1 and S2.** The three session mutations and the four store mutations from pass 1 now each turn a test red.
- **The "unreachable backstop" claim**, `show_voi_lut`'s drop when the shown frame has no table (`session.rs:826-835`). With D1's sequence a show does reach that branch with a table installed, but `drop_voi_lut` does nothing because `window_under_lut` is `None` (`:843-846`). The branch is therefore not unreachable, and it is not a backstop on the one route that needs one. With `window_under_lut` set, I found no public sequence that reaches it without a source clear first, because every commit and every selection change drops the table. Removing the drop leaves every test green, as the implementer reports.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| Reviewer probe, snapshot with a table: commit A, accept `[10, 20]`, `snapshot`, `enable 0`, `restore_snapshot`, commit a new frame at index 0, `enable 0`, scroll and commit index 1, scroll back and show | private worktree, tree 9c28d7df | now | snapshot 595 bytes, restore 0, table installed after restore. The new commit draws `10, 10, 20, 10`. `enable 0` answers `Ok(1)` and the table stays. Frame 1 draws `10, 10, 20, 10`. The show of index 0 draws `10, 10, 20, 10` |
| Reviewer probe, charge and release: a 256-entry 8-bit table accepted on a 2 by 2 frame, then each release route | same | now | used 16 before, 2,144 with the table (256 × 8 + 80 overhead). After `release_frame`: 0. After `release_series`: 0. After eviction by a budget of 1: 0. After `enable 0`: 16, so the kept table is uncharged |
| S2 kept window ignored, S5 snapshot keeps `window_under_lut`, S4 clear keeps the table, S9 commit keeps the table, S7 `enable 0` keeps the kept table, S8 accept not kept on the entry | session.rs | now | each red, restored |
| S6 show of a frame with no table does not drop | session.rs:831-832 | now | green, see above |
| R1 and R1b dedupe by entry count, R2 cap removed, R9 wire sized by the first item | remote.rs | now | each red (the new two-table, longer-second and past-the-bound fixtures), restored |
| R12b VOI key built with Pixel Representation instead of the VOI input's signedness | frame_open.rs `voi_lut_item_key` | now | red, `one_shared_voi_item_reads_its_first_value_by_each_frames_signedness`, restored |
| 2,000 comparisons of two 65,536-entry `Vec<u16>` | standalone `rustc -O` | now | 8.7 ms native, all equal |

## Defects

### D1, a restored snapshot installs a table bound to no frame, and nothing can remove it

**Where**: `crates/ocelli-wasm/src/session.rs:1330-1343` (`restore_snapshot`), with `drop_voi_lut` at `:843-846`. The invariant is stated at `:725` ("so one frame's table never draws another frame") and in the plan's decision 6 and state rows.
**What**: `ocelli_viewport` snapshots carry a selected VOI LUT sequence, and `restore_snapshot` puts it back into stage 2. It clears `window_under_lut` only when the restored chain has no table, and never binds a restored table to a frame. Executed sequence, all public session calls:
1. Commit frame A and accept its table `[10, 20]`.
2. Take a snapshot.
3. Send `enable 0`.
4. Restore the snapshot. Stage 2 is A's table again and `window_under_lut` is `None`.

After that, the next commit of another frame, a selection change, a show and `enable 0` all call `drop_voi_lut`, which returns `Ok` and changes nothing. Every later frame draws through A's table (`10, 10, 20, 10`), and `enable 0` answers 1 while the table stays. The window cannot be set either, because a window under a table is refused `Sequence`. A restore while another frame's table is installed is the same class: the displayed frame draws through the snapshot's table until the next commit.
**Why it is wrong**: the lead's ruling that a table belongs to its frame and the session enforces it. The pixel is quietly wrong, through a table that belongs to an earlier frame, and the call that should drop it reports success.
**Scope and regression**: any page that restores a snapshot taken while a VOI LUT was installed. The smallest regression is the reviewer probe above as a test asserting the window bytes after the next commit. The lead should choose the fix. One option: on this session, refuse or strip a restored VOI LUT selection and keep the current stage 2. The other: bind it to the displayed frame and set the window under it. Either way, `drop_voi_lut` with a table installed and no kept window should not report success.

## Smells

### S1, `LutItemKey` is a public raw-pointer identity with no lifetime

**Where**: `crates/ocelli-dicom/src/frame_presentation.rs:405` and the two `frame_*_lut_key` functions. The only use is `crates/ocelli-wasm/src/remote.rs:515-545`.
**What**: the use in this diff is sound. Inside `cache_frame_metadata`, `multi` immutably borrows the parsed `MetadataSet` for the whole loop, so no element can be dropped or moved and two live elements cannot share an address. `resolved` returns `&'a MetadataElement` tied to that borrow, so the key never points at a temporary. A per-frame item and a shared item with identical bytes are two elements: they are read twice and charged twice, which is conservative, and each read carries its own signedness, so nothing is mis-signed. But the public type is `Copy`, holds `*const MetadataElement` and carries no lifetime. A key kept past its metadata, for example across two stages, can equal a key from a new parse whose element landed at the same address. The type's only guard is a doc sentence, and the failure is a frame reusing another instance's table.
**Fix**: give the key a lifetime, `LutItemKey<'a>` holding `&'a MetadataElement` and comparing with `core::ptr::eq`. That costs nothing and lets the compiler enforce the doc sentence. Alternatively compare element values: `MetadataElement` derives `PartialEq`, and 2,000 comparisons of a full 65,536-entry table took 8.7 ms natively against the reported 119 ms stage. That would also merge byte-identical per-frame items. The key cannot simply be crate-private, because its consumer is `ocelli-wasm`. A cleaner public shape is one `ocelli-dicom` function that returns the deduplicated tables and a per-frame index, so no key type is exported.

## Nitpicks

None.

## Verified clean

- **Budget charging.** The kept table is charged at its two `f32` tables plus the `Rc` holding. `release_frame`, `release_series`, eviction and `enable 0` each free it, executed above. The installed copy in stage 2 is the session's own and is not charged to the cache, which matches the mask precedent.
- **The address dedupe's signedness.** A key match skips the read only when both the element and the descriptor signedness match, so the read it skips would give an identical table. A key that fails to resolve falls back to the full read and its refusal. Keying VOI on Pixel Representation instead of the VOI input is mutation-killed.
- **Pass 1 N1 and N2, and the LLD.** The `commands.rs` comment now says the guard only saves a clone. The plan rows and decision 6 match the code apart from D1. `docs/lld/frame-open.md` now describes the resolvers and keys.
- **Pass 1 mutations** all go red, apart from the S6 branch discussed above.

## Limitations and handoff

- I did not rerun the 2,000-frame timing. The 2.60 s to 0.119 s figures are the implementer's.
- I did not run any gate, wasm build, size check or browser suite.
- Next: the lead for D1's choice and S1's shape, then the implementer, then pass 3.
