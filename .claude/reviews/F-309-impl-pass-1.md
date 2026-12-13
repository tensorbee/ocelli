# F-309 review, impl pass 1

**Reviewed**: staged tree `51381b27d6f08965be51a96bb695f9fab3589a40` from `git write-tree`, HEAD `2634438a` plus the staged change set. No unstaged tracked changes. Every execution below ran in a `git worktree add` of HEAD under the review scratchpad with the staged patch applied and `corpus/data` and `.venv` linked from the canonical worktree. This report is the only file the pass wrote in the canonical worktree.
**Author / reviewer**: the author is the F-309 implementer. The reviewer is an independent Claude Opus 5.5 subagent that wrote none of the story's plan, code or documents.
**Result**: 3 defects, 0 smells, 3 nitpicks

## The six points the lead asked about

1. **Bounds typed from their sources.** Accepted. HEAD's `test_corpus_synth.py:409-410` records 0.00003 and 0.00063 as worst pixel over `(1 << BitsStored) - 1`, and `j2k_lossy.dcm` and `htj2k_lossy.dcm` both carry BitsStored 16. Recomputed independently: over k from 0 to 44, only k = 2 rounds to 0.00003 and only k = 41 rounds to 0.00063 at five places, and no integer truncates to 0.00063, so rounding is the only reading and the bounds are 2 and 41. `IMAGECODECS_LOSSY_ERROR` is 18 at `crates/ocelli-codec/tests/jpegxl.rs:21`, and `jpegxl_lossy_12.jxl` is the same codestream as the `jpegxl_lossy.dcm` fragment (291 bytes against 292 with the pad byte, equal after stripping it). `JPEGXL_XYB_MAX_ABS = 21` is unchanged from HEAD. The six equal-digest bounds come from this host's arrays, which are the Mac's arrays byte for byte because the digests match, and three of them agree with HEAD's own text (4 of 255, 2 of 4095, `JPEG_LS_NEAR = 3`). The second-decoder bounds 0 and 1 are this host's measurement, which the approved plan says openly. `PlatformDigestReview.BOUNDS` is a literal, not a read of the constant.
2. **AC1.** Accepted. `git show HEAD:corpus/decode-digests.tsv` (blob `65b7459c`, equal to the blob at `58c9722f`) has SHA-256 `f67dbd2e...687c`. Projecting the staged table's `any` and `darwin-arm64` rows onto three columns under the old header with awk, not through the test, gives a file that `diff` reports identical to it. 31 `any` rows, 16 `darwin-arm64`, 16 `linux-x86_64` appended after them, 9 of the 16 Linux digests equal to the Mac's and 7 different, exactly the seven rows the plan names.
3. **`_reexec_for_decoders`.** The change belongs in this story, because without it AC2 cannot pass on this host: `.venv/bin/python` resolves to `/usr/bin/python3`, the bare interpreter, so HEAD refuses before any digest is compared. A symlink venv entered from bare python3, the Mac with Homebrew, a copies venv and python3 that is the venv each terminate. But comparing unresolved and un-normalised paths introduces an unbounded exec loop, see D1.
4. **The refusals beyond the plan.** The lossless row naming a decoder is driven red by `test_a_lossless_row_naming_a_decoder_fails`. The invalid host key, the absent or mismatched reference (both in the check and in the record command) and the record command's own `any` and manifest refusals have no test, and neither do `second_decoder_review`'s two refusals, although the catalogue says every one is driven red by its named test. See D2.
5. **The record command.** Accepted. On the real corpus in the scratch copy: with two Linux rows removed it appended exactly those two, the row set then matched the staged table, and a repeat printed `0 rows recorded` with the file unchanged by `cmp`. With `j2k_lossy` (good) and `htj2k_lossy` (bound set to 40) both missing, it printed both `htj2k` failures, `nothing was written`, exit 1, and the file was byte-identical, so the good row was not appended. With an existing `linux-x86_64` row's digest edited, it refused naming both digests and wrote nothing. The write is a sibling `.tmp` then `os.replace`, after every review.
6. **A host whose key has no rows.** Accepted. With `platform_key` patched to `darwin-x86_64`, `verify_decode_digests` exits 1 with sixteen lines `has no decode digest for platform darwin-x86_64, platforms recorded: darwin-arm64, linux-x86_64`, and no OK line. Patched to `darwin-arm64` on this host, it selects the Mac rows, the identity matches, and it fails on exactly the seven differing digests, which is the no-fallback behaviour AC13 relies on.

## Acceptance challenged

- **AC10's "writes nothing" on a mixed batch**, real decoders rather than stubs: one reviewable missing row beside one over its bound. Nothing written, see point 5.
- **AC6 with a route package bump** on the real table: editing one Linux row's identity to `pylibjpeg-openjpeg=2.4.0` makes the check name both identities and fail.
- **The re-exec fix on a path spelling the author did not test.** It loops, see D1.

## Evidence

| Command / selected cases | Input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `python3 scripts/corpus_check.py --decode-digests` | scratch copy of staged tree | now | 0, `OK: 47 syntax decode digests match on linux-x86_64`, then 12 stream cases |
| `python3 scripts/corpus_tests.py` | scratch copy, bytecode cleared | now | 0, 48, 58, 25 and 103 run, 0 failures |
| `.venv/bin/python scripts/guard_census.py` | scratch copy | now | 0. Bare `python3` stops earlier on the PyYAML import, an environment matter |
| `python3 scripts/prose_check.py` | scratch copy | now | 0 |
| `--record-platform-digests`, two rows removed, then repeated | scratch table | now | 0, `2 rows recorded`, then `0 rows recorded` and `cmp` equal |
| the same, one row over a bound of 40 | scratch table and constant | now | 1, nothing written, `cmp` equal |
| the same, one existing Linux digest edited | scratch table | now | 1, refuses naming both digests, `cmp` equal |
| `platform_key` faked as `darwin-x86_64` | scratch copy | now | 1, sixteen named rows, keys listed |
| Mutants that went red: review not applied by record, fallback to another key, identity check removed, `>` read as bound plus one, lossless decoder check removed, duplicate keyed on path, check review dropped | scratch copy, `PYTHONDONTWRITEBYTECODE=1` | now | each red |
| Mutants that stayed green: `second_decoder_review` bound read as bound plus 100, its shape check removed, host key check removed, missing reference counted as checked, record ignoring a missing reference, record `any` refusal removed, record manifest digest comparison removed | the same | now | **all green** |
| Implementer's M1 to M17 and D1 to D5 | progress note | prior receipt | not re-run individually |

## Defects

### D1, the re-exec loops forever on an interpreter path containing `..`

**Where**: `scripts/corpus_check.py:544`.
**Trigger**: an interpreter that imports numpy and pydicom but not imagecodecs, which `corpus_tests.resolve` accepts because `REQUIRED_MODULES` at `scripts/corpus_tests.py:71` names only those two, configured by a spelling with `..`, for example `OCELLI_PYTHON=<venv>/bin/../bin/python` or a worktree's `../ocelli/.venv/bin/python`. Then `python3 scripts/corpus_check.py --decode-digests`.
**Expected**: one hop at most, then `FAIL: the resolved interpreter cannot import numpy, pydicom and imagecodecs`, exit 1, as HEAD does.
**Actual**: CPython normalises `..` out of `sys.executable` in the child, `Path.absolute()` does not normalise the configured path, so the two never compare equal and the child exec's itself again. Measured with a scratch venv that blocks imagecodecs: 137 exec's in 20 seconds, killed by `timeout` with exit 124. The same holds for a `--copies` venv, where HEAD's resolved comparison terminated after one hop. The gate hangs rather than failing.
**Contract**: the function's own contract, one re-entry under the decoder interpreter, and microscope section 4.
**Smallest regression**: in `DecoderReexec`, stub `resolve` to return `Path(tmp) / "bin" / ".." / "bin" / "python"` with `sys.executable` set to the normalised spelling, and expect `(1, [])`. The smallest fix compares `os.path.normpath(os.path.abspath(...))` on both sides, which still does not follow the symlink, or marks the re-entered process with an environment variable and refuses a second hop.

### D2, seven refusals are watched by nothing while the catalogue says each is driven red

**Where**: `scripts/corpus_check.py:617` and `:624` (`second_decoder_review`), `:861` (host key), `:818` and `:906` (reference absent or mismatched), `:890` and `:895` (record manifest and `any` refusals). Claim at `scripts/guards/catalogue.py:15252` and `docs/runbooks/guard-verification.md:1077`, "Each is driven red by its named test".
**Trigger**: each mutant in the green row of the evidence table, under `test_corpus_check` and `test_corpus_synth.PlatformDigestReview`.
**Expected**: each goes red, as the catalogue and runbook say.
**Actual**: all green. `second_decoder_review` is replaced by a stub in every `PlatformDecodeDigests` case and never called by `PlatformDigestReview`, so the comparison against `SECOND_DECODER_MAX_ABS`, a constant the census ratchets, can be widened without touching the constant and nothing fails. Removing the missing-reference refusal in the check counts an unreviewed lossy row as checked, which is the AC9 bypass, and nothing fails. In the gate chain the manifest check would usually stop that case earlier, so the live hazard is the second-decoder comparison.
**Contract**: microscope sections 2 and 4, and section 3 for the catalogue and runbook sentence.
**Smallest regression**: a `PlatformDigestReview` case calling `second_decoder_review` with a stubbed `imagecodecs.jpeg2k_decode` and a one-fragment dataset, at bound and bound plus one, and a shape mismatch. Four `PlatformDecodeDigests` cases: an invalid patched host key, a `SYNTAX_REFERENCE` file whose digest differs from the manifest, in both the check and the record command, and a record run over a lossy `any` row. Or narrow the catalogue and runbook sentence to the refusals that are driven.

### D3, the README says a hand-typed row cannot pass

**Where**: `corpus/README.md:253`, "and reviews every lossy decode again, so a hand-typed row cannot pass."
**Trigger**: read against `verify_decode_digests`, which re-runs `review_lossy` and not the twin rule or the second decoder, both of which the same README at `:162` defines as part of the review.
**Expected**: a true statement of what the gate re-checks.
**Actual**: a hand-typed Linux row whose digest equals this host's decode passes, without the twin or second-decoder review. What the gate guarantees is narrower: a hand-typed row cannot skip the reference bound.
**Contract**: microscope section 3.
**Smallest fix**: "so a hand-typed row cannot bypass the reference bound. The twin and second-decoder reviews run only when rows are recorded."

## Smells

None.

## Nitpicks

- N1, after a codec bump the README says the check fails "until the rows are recorded again", and the record command refuses to rewrite an existing row. Recording again therefore needs the stale rows deleted by hand first, beside "record them, never by hand". One sentence naming the deletion would close it. The plan's no-overwrite decision is not in question.
- N2, the sibling file has a fixed name, `decode-digests.tsv.tmp`, is not fsynced before `os.replace`, and is left behind if `write_bytes` raises. None affects the atomicity the plan asks for.
- N3, `docs/lld/corpus.md` says "the 0.00003 of 65535". The recorded figure is a fraction of full scale, so "0.00003 of full scale, 65535" reads correctly.

## Not exercised

`gate corpus` and `gate guards` in the canonical worktree, per the brief. AC13 on the Mac, which is the operator's. Homebrew Python on macOS was reasoned about, not run: its `sys.executable` keeps the invoked path, so it takes the same route as the Linux symlink venv. The real `second_decoder_review` was executed only through the record runs on this host's corpus, where it reported max 0 and 1 as the plan measured.
