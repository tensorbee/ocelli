# S48 completion metadata review, pass 3

**Reviewed**: working tree on branch `sprint/s48` at HEAD `57008d7d`, with
the uncommitted diff. Bounded scope: the fix round for pass 2
(`.claude/reviews/S48-completion-metadata-pass-2.md`), which changed only
`docs/sprints/AS_BUILT.md` lines 6312 (F-248), 6380, 6389 and 6391 (F-265)
and 6447 (F-275). Every pass 2 trigger was replayed against the file it
names, every sentence on the five lines was executed, and the F-248, F-265
and F-275 entries were read once in full for contradictions between
neighbours.
**Author / reviewer**: metadata by the coordinator, fix round by GLM.
Reviewer is an independent Claude microscope agent that wrote none of the
metadata, the fix round, the plans or the code.
**Result**: 0 defects, 0 smells, 1 nitpick

## Acceptance challenged

- Pass 2's D1, D2 and N1 to N3, each replayed against the file it names.
- Each sentence on lines 6312, 6380, 6389, 6391 and 6447, against the tree,
  the plans, the backlog, the oracle's pinned cornerstone package and the
  operator rulings in `.claude/scratch/S48-run.json`.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `python3 scripts/prose_check.py` | working tree | now | 0. clean over 1960 files |
| `python3 scripts/backlog_check.py` | working tree | now | 0. `OK: 311 F-IDs, 206 done` |
| `sed -n 162p more.html` | working tree | now | F-265 row Partial, five admitted classes, named refusals, grid floor 8 device pixels and 4,194,304 sample cap, "Both skews absent is zero skew", "No waveform timing is published", "measured cornerstone comparison for this feature is pending" |
| `git show main:.../more.html`, F-265 row | `main` | now | `Not yet`, so "moves from Not yet" holds |
| `sed -n 161p more.html` | working tree | now | F-248 row names "Remote frames and colour frames unavailable", the gap |
| grep `HISTOGRAM_REMOTE` in `page.html` | working tree | now | `:1169` refusal sentence, used at `:12575` |
| grep `option (a)` in `F-248-design.md` | working tree | now | `:235`, "The refusal sentence stays, More names the gap" |
| grep histogram in `BACKLOG.md` | working tree | now | only F-075, F-128, F-248. No remote histogram follow-up row, as 6312 says |
| `S48-run.json`, `measurement_deferral` and `operator_rulings_20261123` | run state | now | S48 measurement deferral exists. The ruling defers F-248 AC19 to the S49 measurement batch, F-265 AC24 to the first CI viewer-browser run, AC26 to F-288 with More keeping "pending" |
| `ci/bench-baseline.json` host classes | working tree | now | `darwin\|27.0.0\|arm64\|Apple_M4_Max\|...` present. No waveform or ECG entry |
| `sed -n 24p docs/hld/B-parity-surface.md` | working tree | now | Viewport types row, count 12, ECG named |
| `ViewportType.js` in `tools/oracle/node_modules/@cornerstonejs/core` (package 5.8.2) | oracle pin | now | `ECG = "ecg"`, `ECG_NEXT = "ecgNext"`, twelve members |
| `F-265-design.md` lines 4, 600, 704, 1768, 1777, 1786 | working tree | now | epic E38.60, section 24 frame transfer, no `golden` row reason, the ecg and ecgNext pair |
| `README.md:355` to `:358` | working tree | now | one sentence on the drawn ECG locally and from DICOMweb |
| `use.html:1025` | working tree | now | `WAVEFORM_MAX_SAMPLES` and 1747.625 s |
| `BACKLOG.md:455`, `:456` | working tree | now | F-285 "ECG first draw benchmark subject and runner", unscheduled. F-288 S49 pending |
| `ci/wasm-decode-size.json` | working tree | now | 2410896 bytes, note names F-249 |
| `grep -n F-275 page.html` | working tree | now | exactly 6605, 6692, 6739, 6875 |
| `F-280-design.md:87`, `:345` | working tree | now | F-280 lands last, after F-275, and treats F-275's change as landed |

## Pass 2 findings, replayed

| Pass 2 | Trigger replayed | Status |
|---|---|---|
| D1, F-265 More measured comparison | `:6389` now says Partial and that the measured comparison is pending, matching `more.html:162` | closed |
| D2, F-265 missing runner | `:6391` now says the More row states no waveform timing is published, which `more.html:162` does. F-285 is named as the runner follow-up and its backlog title agrees | closed |
| N1, F-248 hand-off to F-202 | the F-202 clause is deleted from `:6312`, which now says only that no row is filed, true by grep | closed |
| N2, B-parity-surface "gains" | `:6380` uses the plan's "establishes" | closed |
| N3, F-275 comment sites | `:6447` lists all four `F-275` lines, matching the grep exactly | closed |

## Defects

None.

## Smells

None.

## Nitpicks

- N1, `docs/sprints/AS_BUILT.md:6391`: the paragraph ends "No waveform timing
  is published." after already saying "the More row states that no waveform
  timing is published" three sentences earlier. True both times
  (`ci/bench-baseline.json` has no waveform or ECG entry), but the closing
  sentence is a duplicate and could be deleted.

## Verified clean

- Every sentence on the five changed lines, by the evidence table.
- F-248 entry in full: the HLD field's AC19 benchmark-rule citation and the
  Notes' "was not run" agree. Tests added lists no AC19 row. No neighbour
  contradicts the remote refusal.
- F-265 entry in full: Tier C's "CI run has not happened ... the same suites
  pass locally" agrees with the Notes' AC24 ruling. The documentation field
  and Notes agree on Partial, pending and no timing.
- F-275 entry in full: Crates field names `page.html` for the guard and
  comments, Notes give the four comment lines, no contradiction.

## Limitations and handoff

- The fix round is unstaged, so only the five named lines were treated as
  changed. Other lines were read for contradictions, not re-adjudicated.
- No test, gate or build was run. The "same suites pass locally" receipt is
  the coordinator's prior one, as in pass 2.
- The F-280 after F-275 landing order rests on F-280's plan, since neither
  story has its own commit on this branch.
- Next owner: the coordinator. No blocking finding remains in this scope.
