# S48 guard message label review, pass 1

**Reviewed**: canonical tree `/Users/atulsharma/Documents/projects/tensorbee/ocelli`, branch `sprint/s48` at HEAD `57008d7d`, the staged diff `git diff --cached HEAD -- scripts/pin_and_size_check.py`, `shasum -a 256` `02e46dba73c069967e2b6c8f0250f6461ba02c85247916869cff370d06278470`. Plus the environmental move of `.claude/scratch/S48-durable-handoff-20261116`.
**Author / reviewer**: the change was written by GLM in a coordinator-briefed run. This pass is by a Claude microscope subagent that wrote none of it. Read-only on the tree, and no cargo, npm or gate was run because a feature-profile gate run was in progress.
**Result**: 0 defects, 0 smells, 1 nitpick

## Scope

1. `_pkg_label` in `scripts/pin_and_size_check.py` and its two call sites in `check_wasm_paths`.
2. That the 780M ignored directory moved to `/Users/atulsharma/Documents/projects/tensorbee/ocelli-durable/` is not needed by any tracked file or by `eslint.config.js`.

## Refusal conditions

| Check | Result |
|---|---|
| Lines changed | the new helper and the two f-strings at 705 and 715. The guards `required not in packages` and `required.is_dir() and required not in packages`, the package discovery and the byte scan are untouched |
| `_pkg_label` failure mode | `Path.relative_to` raises only `ValueError` for a path outside ROOT, which falls back to `str(path)`. It cannot drop or add a problem, only change its text |

## Callers of `check_wasm_paths`

| Caller | wasm_dir | Label |
|---|---|---|
| `main()` `--scan-wasm-paths` (1122) and the size and accept paths (1145) | default `ROOT / "crates/ocelli-wasm"`, ROOT already `resolve()`d at line 89 | always relative, `crates/ocelli-wasm/pkg...`, the same spelling as the `.relative_to(ROOT)` messages at 592, 760, 846, 883, 913 and 955 |
| `scripts/guards/catalogue.py:98` `_wasm_paths_input` | default, run inside the sandbox | relative. Plants pkg and pkg-decode, so no "no .wasm" line arises; its needles are the leak lines, unchanged |
| `scripts/tests/test_pin_and_size_check.py:514, 723, 736` | `self.wasm` under an unresolved `/var/folders` temp, ROOT unpatched | falls back to absolute. Assertions there test `"pkg-video" in p and "wasm-video" in p` and similar substrings, which hold in either form |
| `main()` in the same test class | ROOT patched to the fixture root, scan uses the default under it | relative |

`python3 -m unittest scripts.tests.test_pin_and_size_check scripts.tests.test_guard_catalogue`: 128 tests, OK.

## The probe the change serves

`pins.mpeg2-accept-module-absent` (catalogue 10964 to 10971) runs `--accept-mpeg2` after `_drop_mpeg2_wasm` (1117), which deletes only the `.wasm` and leaves `pkg-mpeg2/` present. `main()` runs the path scan first, and a non-empty `path_problems` skips `accept_mpeg2_budget()`, so the scan's line is the only "no .wasm" line in the output. Before the change it was `no .wasm found under /<sandbox>/crates/ocelli-wasm/pkg-mpeg2`, which does not contain the needle because the needle starts `under crates/`. The sibling `pins.mpeg2-module-absent` uses `--with-size`, where `check_size` still runs and `check_mpeg2_size` prints the relative form, which is why only the accept probe failed. The account is consistent with the code.

Mutation, in a copy under this reviewer's scratch directory (`guard-msg-review/mut`), never in the tree: `_pkg_label` changed to `return str(path)`. A driver with ROOT patched to a resolved temp root, pkg and pkg-decode planted, and an empty `pkg-mpeg2/`:

| Variant | Output | Needle `no .wasm found under crates/ocelli-wasm/pkg-mpeg2` |
|---|---|---|
| staged code | `no .wasm found under crates/ocelli-wasm/pkg-mpeg2. Run ...` | present |
| mutant | `no .wasm found under /private/var/folders/.../crates/ocelli-wasm/pkg-mpeg2. Run ...` | absent |
| staged code, `wasm_dir=/elsewhere/w` | `no .wasm found under /elsewhere/w/pkg` | absolute fallback as intended |

So the probe goes red on the mutant, which is the failure the coordinator saw.

## Other quotations of the old form

`git grep "no .wasm found"` outside review records: catalogue 10961 and 10968 (relative needle), 11006 (`no .wasm found`, form-neutral), runbook `docs/runbooks/guard-verification.md` rows 111, 112 and 118 (same three needles). No tracked file quotes an absolute form. The F-281 plan mentions `check_wasm_paths` but quotes no message text.

## Durable directory move

| Check | Result |
|---|---|
| Old path | absent under `.claude/scratch/` |
| New path | `/Users/atulsharma/Documents/projects/tensorbee/ocelli-durable/S48-durable-handoff-20261116`, `du` 780M |
| `eslint.config.js` | its `ignores` list (207 to 232) names no `.claude` or scratch path, so no config expected the directory. The move, not an ignore entry, is what removed it from the walk |
| Tracked references (`git grep S48-durable-handoff`) | only `.claude/reviews/F-241-corpus-runtime-codex-pass-1.md:33` and `.claude/reviews/S48-final-round3-pass-4.md`, both historical records |
| Ignored references | `.claude/scratch/S48-run.json` (58 values, all under backup or handoff keys) and several `F-*-progress.md` notes. `scripts/sprint_workflow.py` and `scripts/` generally read none of those keys, and the run state already records the move under `durable_backup_moved_20261123` with from, to and why |

## Findings

### N1, nitpick: `.claude/scratch/` is still walked by ESLint

`.claude/scratch/` is gitignored but not in `eslint.config.js` `ignores`, and flat-config ESLint does not read `.gitignore`. The next large ignored scratch tree holding JS or TS will reproduce the 3653-error lint failure the run state records. An `ignores` entry would close it. Environmental and outside this diff, so it does not block.
