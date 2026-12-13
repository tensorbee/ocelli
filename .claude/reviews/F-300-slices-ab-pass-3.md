# F-300 review, slices A and B, pass 3

**Reviewed**: staged change set against HEAD `7672a206`, staged tree `93fc268165eb69aab4932dd937c3e4e5dcee6a90`, and its difference from pass 2's tree `9b3390d30f401fbc81ce78dc73f80373d5a27027`. I reproduced the tree in a private `git worktree` under the reviewer scratch directory by applying the staged patch. It gave the same tree hash. The worktree is removed and the canonical index was not touched.
**Author / reviewer**: author is the F-300 implementer agent. Reviewer is the independent Claude Opus 5.5 subagent that wrote passes 1 and 2 and none of the code or plan.
**Result**: 0 defects, 0 smells, 1 nitpick

## Acceptance challenged

- **Pass 2 D1, under the lead's decision of adjacent only.** The guard is still `max <= min.next_up()`. Switching it to AutoWindow's `min.next_up().next_up()` now turns `extremes_two_units_apart_form_a_window` red (11 passed, 1 failed). I restored the file and confirmed the guard is back to the single step. **Closed.**
- **The new fixture, by hand.** At exponent 11 one `f32` unit is `2^(11-23) = 2^-12`. `0x45000000` is 2048.0 and `0x45000002` is `2048 + 2 * 2^-12 = 2048.00048828125`. The exact midpoint is `2048 + 2^-12 = 2048.000244140625`, which is the `f32` `0x45000001`, so `midpoint` returns it exactly. The width is `2^-11` and `w/2 = 2^-12`, both exact. `c - w/2 = 2048.0` is the minimum, so `x <= c - w/2` holds and the result is 0. `c + w/2` is the maximum, so `max > c + w/2` is false and the ramp gives `(2^-12 / 2^-11 + 0.5) * 255 = 255`, PS3.3 C.11.2.1.3.2. All three assertions agree.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| `git diff 9b3390d3 93fc2681 --stat` | trees | now | three files, 32 insertions and 8 deletions. `auto_window.rs` changes the `Search::Narrow` doc only. `range_window.rs` changes the `Constant` doc and the comment above the guard only. `tests/range_window.rs` changes the adjacent fixture's doc and adds the new fixture. No code line changed |
| `cargo test -p ocelli-pixel --test range_window` | private worktree, tree 93fc2681 | now | 0, 12 passed |
| Mutation guard to `min.next_up().next_up()` | same | now | red, `extremes_two_units_apart_form_a_window`, restored |
| `bin/ocelli.sh check ocelli-pixel` | same | now | 0 |
| The adjacent-pair sentence, executed: 2M random adjacent pairs, 999,238 with the midpoint landing on the maximum, every width the narrowing search can try | standalone `rustc -O` program | now | `c + w/2 == c` for every tried width in all 999,238. At a width of `4 * (max - min)` it is not, see N1 |
| Pass 2's adversarial fuzz and the 60,000-frame run | tree 9b3390d3 | prior receipt, mine | 0 Constant at a gap of two or more units, which supports "two units apart still forms a window". The guard code has not changed since that tree |

## Defects

None.

## Smells

None.

## Nitpicks

- **N1**, `crates/ocelli-pixel/src/range_window.rs:48-49`. "`c + w/2` rounds back to `c` for every width" holds only for every width up to `max - min`, which covers every width the search tries. That sentence did not change in this pass. The conclusion, that the maximum never draws `ymax`, holds for every positive width because `max == c` and `c > c + w/2` is never true. "for every width the search tries" would be exact.

## Verified clean

- **The three changed sentences are true.**
  - The `Constant` doc says the range window refuses a maximum exactly one `f32` above the minimum and that this is narrower than AutoWindow's fewer-than-three-units rule. That matches the guard and `auto_window.rs:478-487`.
  - The guard comment says two units apart still forms a window, which the new fixture and pass 2's fuzz both confirm.
  - The test doc no longer attributes the rule to AutoWindow.
- **The `Search::Narrow` doc** is now true: `range_window` passes `Search::Narrow` and keeps the centre fixed, so both edges move inward.
- **Scope.** The change since pass 2 touches only the places the remediation names.

## Limitations and handoff

- Pass 2's measurements were not rerun, because no code line changed between the two trees.
- No gate ran. Slices C to H are out of scope.
- Slices A and B have no blocking findings at this tree.
