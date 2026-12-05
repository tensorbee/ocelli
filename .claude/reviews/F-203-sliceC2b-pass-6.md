F-203 slice C2b, pass 6: 0 defects, 0 smells, 0 nitpicks.

Verdict: clean.

Reviewed HEAD bf972dc5 in `ocelli-wt/f203c` against
`.claude/reviews/F-203-sliceC2b-pass-5.md`. HEAD is the coordinator's own
fix round, so it was reviewed as an implementer's. This is a review only
and nothing was fixed. The one mutation was applied in place, run and
restored with `git checkout`. `git status` shows only this file beside the
untracked `.venv`, `node_modules` and `tools/bench/node_modules` that were
already there. `gate docs` created a `target/` inside the worktree and it
was removed.

## Part (a), the pass 5 findings

| Finding | State | Evidence |
|---|---|---|
| S1, `rebind_stored`'s own reset | Closed | The plane-less GPU row now calls `rebind_stored` on a live device after its first draw, with no `install_recovered` before it, and expects `Unavailable` (`volume.rs:8155-8173`). Replacing only `graph.rs:2719`'s `state.stored_uploaded = false;` with a comment turned that row red on "the rebound row was drawn before its upload", left `Submitted { viewports: 1, passes: 1 }`, right `Unavailable { viewport: ViewportId(0) }`. The other 4 ignored rows stayed green. Restored, all 5 pass. |
| N1, the "black clear" wording | Closed | `git grep -n 'black clear'` finds no claim that a clear runs for the plane-less cell. The three graph docs (`graph.rs:1128`, `:5268`, `:6370`) now say the target is left untouched. The remaining hits are the pass 4 and pass 5 reports, the ruling's own marked correction quoting the old words, and `tests/surface.rs:4`, which describes the clear inside an encoded pass and is true. |

### N1, the corrected ruling against the page

- **It reads true.** `.cell` is `background: #000000`
  (`examples/folder-viewer/src/page.html:239`). A plane-less row is never
  scheduled, so its canvas is never acquired or presented and its
  transparent bitmap shows that black. The ruling now says exactly that
  and marks the correction inline (`F-203-design.md:1932-1941`).
- **The ruling's "after `rebind_stored`" clause.** In the shipped worker
  `rebind_stored` is reached only through `rebind_volume_row`, the
  recovery re-attach (`volume.rs:3272-3283`, `canvas.rs:411-414`), so the
  clause is the recovery case and the scheduling decision is what the rows
  pin. Not a finding.

## Part (b), the rest of `git show HEAD`

- **The new assertions.** The rebind uses a fresh view of the same test
  target, and `rebind_stored` sets `dirty` full and the flag false, so a
  missing reset draws, which is what the mutation showed. The row asserts
  the outcome rather than the bytes after the rebind, which is right: the
  target still holds the earlier white, so bytes could not tell the cases
  apart.
- **The graph docs** are comment-only and change no code.
- **The plan edit** touches only the S4 ruling paragraph.
- **No `unsafe`** in the diff, and no new `as` cast or rounding.

## Verified clean

- **Mutations run by this pass.**
  - `rebind_stored`'s reset alone removed (`graph.rs:2719`): red, the
    plane-less row, on "the rebound row was drawn before its upload".
- **Commands**, all with
  `CARGO_TARGET_DIR=/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/target-f203c-rev`.

  | Command | Result |
  |---|---|
  | `cargo test -p ocelli-wasm --no-default-features --features volume-worker` | 130 lib (5 ignored) plus 5 and 4 pass |
  | the same with `-- --ignored --test-threads=1` | 5 pass on a real adapter |
  | `cargo test -p ocelli-render` | 285 pass, 140 ignored |
  | `cargo clippy -p ocelli-wasm --no-default-features --features volume-worker --all-targets -- -D warnings` | exit 0 |
  | `cargo clippy -p ocelli-render --all-targets -- -D warnings` | exit 0 |
  | `cargo fmt --all --check` | clean |
  | `bin/ocelli.sh gate docs` | ALL GREEN |
  | `python3 scripts/prose_check.py` | clean over 2113 files |

F-203 slice C2b, pass 6: 0 defects, 0 smells, 0 nitpicks. Clean.
- **Pass 5's S1** is closed: `rebind_stored`'s own reset is watched on a
  live device, and removing it alone goes red.
- **Pass 5's N1** is closed: no doc or ruling claims a clear runs for the
  plane-less cell, and the corrected ruling matches the page's black
  `.cell`.
