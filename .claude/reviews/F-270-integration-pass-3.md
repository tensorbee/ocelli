# F-270 review, integration pass 3

**Reviewed**: commit `e917cf3c5779137ca9c5ed52610a6ac90bab07e1` on `work/f-270-s49`, parent `18fb215a` (the pass 2 subject). Worktree `/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f270`, tracked tree clean, untracked paths `.claude/reviews/F-270-integration-pass-1.md` and `.claude/reviews/F-270-integration-pass-2.md` only. `git write-tree` = `77b28284be1d2ff1d40d36105235c3acddc3399e`.
**Author / reviewer**: fix by the coordinator. Reviewer is an independent Claude subagent that authored neither the fix, the merge nor passes 1 and 2.
**Result**: 0 defects, 0 smells, 0 nitpicks

## Acceptance challenged

- Pass 2 S1: whether the restored licence obligation sentence at `docs/lld/codecs.md:889` to `:892` is present, present-tense and true, and whether its owner clause matches a real routing record.
- Pass 2 S2: whether AC11 at `.claude/plans/F-270-design.md:439` now names a procedure that exits 0 on a good tree and prints the decode size line.
- Every sentence e917cf3c adds.
- The integration-introduced content of `git diff 7c458349 e917cf3c -- .claude/plans/F-270-design.md docs/lld/codecs.md`, separated from the reviewed S48 candidate through the merge's combined diff and a diff against the candidate parent `9abe766f`.

## Evidence

All commands ran now in the worktree with `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f270-review`. Logs are in this directory.

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `git show e917cf3c` | fix commit | now | 2 files. AC11's re-check clause now names `bin/ocelli.sh gate wasm`. The LLD paragraph gains two sentences on `alloc-stdlib` and the licence closure |
| `bin/ocelli.sh gate wasm`, log `gate-wasm.log` | 77b28284 | now | exit 0. `decode_graph_check.py` OK, four module builds, both clippy arms, then `decode wasm size 2,415,061 bytes, baseline 2,410,896, ceiling 2,531,440` and `OK: wasm-bindgen, wgpu pinned exactly, wasm size within budget, package licences match` |
| `sed -n 440,460p bin/ocelli.sh` | 77b28284 | now | the `wasm)` arm runs `decode_graph_check.py`, `wasm`, `wasm-decode`, `wasm-video`, `wasm-mpeg2`, two clippy lines, then `pin_and_size_check.py --with-size`. "builds all four modules before its size check" holds |
| `grep -n alloc ci/notices/sources.toml` | 77b28284 | now | exit 1, no match. "has no pinned text" holds |
| `ls -a` of the registry copy of `alloc-stdlib-0.2.4` | registry cache | now | `Cargo.toml`, `README.md`, `src`, `tests` and cargo metadata only. No LICENSE, LICENCE, COPYING or NOTICE file. "ships no licence file" holds |
| Pass 2 E1 evidence (`_rust_shipped` against the decode `cargo tree`, 55 absent) | e586c108, same code as 77b28284 since e917cf3c is prose only | prior receipt, pass 2 | "the licence closure does not yet include the decode module" holds |
| `sed -n 3300,3325p` of the canonical tree's `.claude/plans/F-202-design.md` | `/Users/atulsharma/Documents/projects/tensorbee/ocelli`, sprint/s49, unstaged edit of 18 lines | now | section "Coordinator finding, decode module licence notices, 2026-11-24" makes it an open F-202 row in S49 blocking completion. "which F-202 owns in S49" holds. See Observation O1 |
| `git show --cc b2a9a3e4 -- .claude/plans/F-270-design.md docs/lld/codecs.md` | merge | now | plan: the candidate's amendments kept beside the base's S49 carry and measurement-order sections, one blank line dropped. LLD: only the header line resolved, to the union of contributors and date 2026-11-24 |
| `git diff 9abe766f e917cf3c -- the two files` | candidate against tip | now | besides AC11, the boundary line and the LLD paragraph, the only differences are base-side content from 7c458349 (F-241 and F-242 LLD sections, the thirty-five-UID registry text, the S49 carry and ruling sections) |
| `git log --oneline -3 410a747f` context | 77b28284 | now | `410a747f` is "S49, open the sprint", so the ruling's "S49 base commit `410a747f`" holds |
| `grep` of `AC29`, `decode-worker`, `decode module`, `budget` in the plan, and `ritk-codecs`, `decode module`, `wasm` in the LLD | 77b28284 | now | no remaining sentence in F-270's text says the decode module lacks the `ritk-codecs` edge or that no budget moves. See E2 for one pre-existing sentence outside F-270 |
| `python3 scripts/prose_check.py`, and a grep of e917cf3c's added lines for `;` and the em-dash | 77b28284 | now | exit 0, 1999 files clean. Zero hits |

## Pass 2 disposition

- **S1, closed.** The paragraph again records the obligation, now in present tense: `alloc-stdlib` ships no licence file, has no pinned text in `ci/notices/sources.toml`, and the licence closure does not include the decode module. Each clause is true by the evidence above, and the owner clause matches the coordinator's routing of E1 to F-202.
- **S2, closed.** AC11 names `bin/ocelli.sh gate wasm`, which exits 0 on this tree and prints the decode line at 2,415,061 bytes against baseline 2,410,896 and ceiling 2,531,440, matching AC11's figures. Its gloss of the gate is true by the `wasm)` arm.

## Defects

None.

## Smells

None.

## Nitpicks

None.

## External, not counted against F-270

### O1, observation, the owner clause rests on an uncommitted record

The F-202 routing section that makes "which F-202 owns in S49" true exists only as an unstaged edit to `.claude/plans/F-202-design.md` in the canonical sprint tree, not in any commit and not in this worktree. If that edit is lost, the LLD sentence names an owner with no record. Coordinator should commit it before or with F-270's integration into sprint/s49.

### E2, pre-existing stale sentence, low

`docs/lld/codecs.md:18` to `:19`, blamed to `40f55b661` (2026-09-10, F-024): "`bin/ocelli.sh wasm` builds `ocelli-wasm`, which does not depend on `ocelli-codec`". `crates/ocelli-wasm/Cargo.toml:209` declares `ocelli-codec` as an optional dependency and the `decode-worker`, `video-worker` and `mpeg2-worker` features enable it. The sentence is true only of the default render build. Not introduced by F-270 and not in F-270's text. Owner is the coordinator, for whichever story next touches that section or F-202.

### E1 carried

Pass 2's E1 remains open against F-202. The new LLD sentence describes it truthfully.

## Verified clean

- Every sentence e917cf3c adds, see Evidence.
- The integration's own content in both files: the merge resolution, 18fb215a's AC11, boundary line and LLD paragraph (verified in pass 2 and unchanged here except the restored sentence), and e917cf3c. No other false claim was introduced by the integration.

## Limitations and handoff

- Not run: the npm pack of `@ocelli/wasm`, `licence_check.py binaries`, any browser path, AC12's bench, which the operator ruled to the end-of-sprint batch.
- The video module measured 3,087,206 against ceiling 3,090,962 again, as pass 2 observed. Not F-270's.
- Next owner: F-270 integration is clean at this pass. Coordinator commits the F-202 routing record (O1) and tracks E1 and E2.

**Counts**: 0 defects, 0 smells, 0 nitpicks. **Verdict**: clean, integration review loop may close.
