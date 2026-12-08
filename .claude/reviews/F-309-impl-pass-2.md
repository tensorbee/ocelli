# F-309 review, impl pass 2

**Reviewed**: staged tree `9e9966dc4926d81fcec76db69d33680b092e5619` from `git write-tree`, HEAD `2634438a` plus the staged change set. No unstaged tracked changes. Every execution ran in a `git worktree add` of HEAD under the review scratchpad with the staged patch applied and `corpus/data` and `.venv` linked from the canonical worktree. This report is the only file the pass wrote in the canonical worktree.
**Author / reviewer**: the author is the F-309 implementer. The reviewer is an independent Claude Opus 5.5 subagent that wrote none of the story's plan, code or documents, and also wrote pass 1.
**Result**: 0 defects, 0 smells, 2 nitpicks

## Pass 1 findings, re-checked by execution

- **D1, closed.** The pass 1 setup was a scratch venv that imports numpy and pydicom but blocks imagecodecs, entered from bare `python3`. Before, it looped 137 times in 20 seconds. Now every variant exits 1 after one hop at most: the symlink venv spelled with `..`, the copies venv with and without `..`, and `python3` that is the venv itself. Each prints `the resolved interpreter cannot import`. I also used a shell shim that execs the blocked venv, the pyenv shape where the child's `sys.executable` can never equal the configured path, and which looped on HEAD too. It now stops at `already re-executed once`, exit 1. A shim to the real venv and the plain unset case both reach `OK: 47 syntax decode digests match on linux-x86_64`. Mutants: removing the marker check turns `test_a_second_hop_is_refused` red. Restoring pass 1's `Path.absolute()` comparison turns the dotted test red. Restoring `realpath` turns the symlink test red. Dropping the `normpath` call alone stays green, because `os.path.abspath` already normalises, so that mutant is equivalent and not a gap.
- **D2, closed.** All seven pass 1 survivors are now red, and the seven earlier killed mutants stay red. The 14 mutants were run with bytecode caching off:
  - the second-decoder bound read as bound plus 100
  - the second-decoder shape check removed
  - the host key check removed
  - a missing reference counted as checked
  - the record command ignoring a missing reference
  - the record `any` refusal removed
  - the record manifest comparison removed

  The runbook and catalogue now name the reference, host-key and second-decoder refusals among the driven ones, and they say 65.
- **D3, closed.** The README now says the gate "applies the reference bound again, so a hand-typed row cannot bypass it", and "The twin and second-decoder reviews run only when rows are recorded". Both are true. `verify_decode_digests` calls `review_lossy` on every matching lossy row and calls neither the twin comparison nor `second_decoder_review`, and only `record_platform_digests` calls those.
- **N1 to N3.** The stale-row sentence is accurate: an existing row is refused, never rewritten, as pass 1 measured. The write now goes through `mkstemp`, `fsync`, `os.replace`, with the temporary file removed on failure. After a record run no `.tmp` file remained in `corpus/`. The LLD wording reads correctly.

## The lead's two leak questions

- **Can the marker falsely refuse a legitimate first hop?** Only if `OCELLI_CORPUS_DECODER_REEXEC` is already in the environment. `os.environ` is set only in the process that is about to exec, so it never reaches the calling shell and does not leak between the `&&` steps of `gate corpus`. `corpus_tests.py --metadata-check` spawns `corpus_check.py --metadata`, which never calls `_reexec_for_decoders` and is not a child of a re-executed process. The re-executed process's own children come from `audit_video_rows` (cargo and the native producers), and none of them runs the check. No current route reaches a false refusal. The marker is never cleared after the imports succeed, see N1. The tests patch `os.environ` with `clear=True`, so no test leaves it set.
- **Can the imagecodecs stub leak?** No. `second_review` replaces `sys.modules["imagecodecs"]` inside `mock.patch.dict`, which restores the dict on exit, and `second_decoder_review` imports imagecodecs locally, so nothing keeps a binding to the stub. I ran the two stubbed tests in one process with imagecodecs already imported and with it absent. In the first case the same module object came back. In the second the stub was gone, and a later `import imagecodecs` returned the real module with `jpeg8_decode`. A missing imagecodecs is still caught by tests that import it unpatched, for example the `ReaderRoutes` version assertion at `scripts/tests/test_corpus_synth.py:884`.

## Evidence

| Command / selected cases | Input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `python3 scripts/corpus_tests.py` | scratch copy, bytecode cleared | now | 0, 57, 58, 25 and 105 run, 0 failures |
| `python3 scripts/corpus_check.py --decode-digests`, real venv | scratch copy | now | 0, `OK: 47 ... on linux-x86_64` |
| `.venv/bin/python scripts/guard_census.py` | scratch copy | now | 0 |
| `python3 scripts/prose_check.py` | scratch copy | now | 0 |
| Loop setups, five interpreter layouts plus two shims | scratch venvs | now | each terminates, exit 1 or 0 as listed above |
| Exported marker, bare `python3`, real venv | scratch copy | now | 1, `already re-executed once under /usr/bin/python3`, the designed refusal for an inherited marker |
| 14 corpus mutants, 4 re-exec mutants | scratch copy | now | all red except the equivalent `normpath` drop |
| `--record-platform-digests` with one Linux row removed | scratch table | now | 0, `1 rows recorded`, row set equal to the staged table, no temporary file left |

## Defects

None.

## Smells

None.

## Nitpicks

- N1, `scripts/corpus_check.py:559` sets the marker and nothing clears it once the decoders import, so every descendant of the re-executed check inherits it. No descendant runs the check today. A future one that did, under a bare interpreter, would be refused with "already re-executed once", which would not describe what happened. Popping the marker after the imports succeed would keep the one-hop guarantee and drop the inheritance.
- N2, `mkstemp` creates the file 0600, so after a record run `corpus/decode-digests.tsv` changes from `-rw-rw-r--` to `-rw-------`, measured. Git does not record the change, and on a shared checkout other users lose read access. Copying the old mode onto the temporary file before `os.replace` would keep it.

## Not exercised

`gate corpus` and `gate guards` in the canonical worktree, per the brief. AC13 on the Mac. Homebrew on macOS was reasoned about, not run.
