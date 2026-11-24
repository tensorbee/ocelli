# F-202 review, slice L, pass 5

**Reviewed**: HEAD `bb94b715` on `work/f-202-glm-s49`, worktree
`/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f202`, range
`HEAD~1..HEAD` (fix round 4), with HEAD~5 (`7abbd94d`) and HEAD~6
(`7c458349`) as baselines for the shipped file. `git write-tree` =
`90feb4554b7a426b05db318fecea7097ff504b28` before and after the pass.
`git diff --quiet HEAD -- $(git diff HEAD~1 --name-only)` exit 0 at the end.
`scripts/pin_and_size_check.py`, its test, `scripts/guard_probe.py`,
`scripts/guards/catalogue.py` and `ci/guard-probe-budget.json` were not
touched, by instruction. No commit.
**Author / reviewer**: implementer GLM per the coordinator. Reviewer Claude
Opus 5.5, independent of the implementation.
**Ruling applied**: a tag-sourced pin only on a `[[crate]]` row, an exact URL
from the crate's registry repository with tag `v{version}` or `{version}` and
safe path segments, a recorded published sha1 whose commit object is absent
upstream, and `verify_upstream_problems` calling that check.
**Result**: 0 defects, 1 smell, 1 nitpick

## Commands and exits

| Command | Exit | Observation |
|---|---|---|
| `python3 -B -m unittest discover -s scripts/tests -p test_licence_check.py` | 0 | 100 tests OK |
| `bin/ocelli.sh gate licences` | 0 | ALL GREEN 1 gate |
| `python3 scripts/licence_check.py binaries` | 0 | OK |
| `python3 scripts/prose_check.py` | 0 | 2004 files clean |
| `python3 -B .claude/scratch/f202L4-probe/probe4.py` | 0 | every defect probe refused, table below |
| `python3 -B rev-f202L5/probe5.py` | 0 | gate path probes on a scratch copy of sources.toml |
| `python3 -B rev-f202L5/probe5b.py` | 0 | the same with a stub that serves each row's own bytes |
| `python3 -B rev-f202L5/mutate.py` | 0 | K1 to K10, every restore `cmp` same, final `cmp` same |
| `python3 -B rev-f202L5/k2.py` | 0 | K2 applied in memory, shows what verify-upstream would accept |
| `L.generate_third_party_licenses()` then `cmp` against `THIRD_PARTY_LICENSES` | 0 | byte-equal |

The gate path probes point `licence_check._SOURCES` at a scratch copy, so
the tracked `ci/notices/sources.toml` was never edited. Mutations of
`scripts/licence_check.py` were applied in place after a copy to
`rev-f202L5/bak/`, then copied back and compared.

## Disposition of pass 4

| Pass 4 | Status | Evidence |
|---|---|---|
| D1 `_crate_pin` read from the table | closed | The marker no longer exists in the code. Crate origin is the `crate_origin` argument, passed only for the `[[crate]]` half of the split `upstream_pin_rows` returns. `_table_rows` refuses any row key that starts with `_`. A1 and A1b refused directly. ME5, ME5b (no commit) and ME5c (quoted key) refused at `binaries` and at verify-upstream with "earlier rows carry a key that starts with _". ME5d (`crate_origin = true` as a plain key) refused for the missing claimed commit. ME2 still refused. K1 (the `_` refusal removed) and K10 (the `crate_origin` guard removed) both red |
| N1 URL exact only after strip, `?`, `#`, `\` admitted | closed | A2, A2b refused with "carries surrounding whitespace". A3, A4, A4b refused with "character outside A-Za-z0-9._-". `_RAW_TAG` and `_PLAIN_SEGMENT` anchor on `\A` and `\Z`. K4, K5, K6 and K7 all red |

## Defects

None.

## Smells

### S1, the `[[earlier]]` half of the verify-upstream split is untested

**Where**: `scripts/licence_check.py` `verify_upstream_problems`, the call
`earlier_commit_problems(earlier_rows, blob_at=fetch)`
**What**: condition (1) in verify-upstream rests on that call omitting
`crate_origin`. Mutation K2 passes `crate_origin=True` there as well, which
is also what folding the two calls back into one would do. The unit suite
stays green (100 OK). Applied in memory (`k2.py`) with the ME2 table, the
block2 `[[earlier]]` row at `madsmtm/objc2/v0.6.2/LICENSE.txt` with the flag
set: unmutated verify-upstream refuses it, K2 verify-upstream returns `[]`.
The offline `binaries` gate still refuses it, because `render_closure` calls
`earlier_commit_problems()` with no origin, so nothing would ship wrong
today. `test_verify_upstream_checks_a_crate_tag_pin_at_its_tag` calls
`earlier_commit_problems` directly with `crate_origin=True`, and no test
drives `verify_upstream_problems` with an earlier tag row.
**Mechanism**: a later edit that merges the two calls, or copies the
keyword onto both, makes verify-upstream accept an `[[earlier]]` tag pin
with no red test, and the network half is the only place the ruling's
"absent upstream" is checked.
**Smallest regression**: a test that patches `upstream_pin_rows` to return
`([], [earlier_tag_row])` with a stub fetch that serves the pinned bytes and
answers absent for the commit object, and asserts
`verify_upstream_problems` refuses the row. Confirm it goes red under K2.

## Nitpicks

### N1, a `[[crate]]` tag row bound to no shipped crate passes, through an ambiguous registry folder

**Where**: `published_sha1` and `published_repository` (folder
`f"{name}-{version}"`), and no check that a `[[crate]]` row binds a shipped
crate
**Trigger**: B3, a row `name = "dicom"`, `version = "core-0.10.0"`,
`tag = "core-0.10.0"`, URL `Enet4/dicom-rs/core-0.10.0/LICENSE-MIT`, flag
set. The folder resolves to `dicom-core-0.10.0`, so the repository and
published sha are dicom-core's. `binaries` accepts and verify-upstream with
the commit absent accepts. The tag is `{version}` of the row but not the
version of any crate.
**Why only a nitpick**: binding to a shipped crate is an exact match on
cargo metadata name and version, and a shipped crate's folder is never
ambiguous, so the row ships nothing. A refusal for a crate row that binds no
shipped crate would close it.

## Probe table

probe4.py (pass 4 script, unchanged) and the pass 5 gate path probes.

| # | Probe | Result | Verdict |
|---|---|---|---|
| N1 N2 N3 N4 N5 | version not exact | refused, version | ok |
| N6 | `..` segment | refused | ok |
| N7 | fork repository | refused, repository | ok |
| E2 E3 E4 | earlier tag, branch, no commit | refused | ok |
| A1 | earlier row carrying `_crate_pin`, direct call | refused, no claimed commit | ok, D1 closed |
| A1b | the same with `a*40` | refused | ok, D1 closed |
| A1c | that row handed to the network half directly | refused, reachable | ok |
| A2 | trailing newline | refused, whitespace | ok, N1 closed |
| A2b | leading spaces | refused, whitespace | ok, N1 closed |
| A3 | `..\master` | refused, plain characters | ok, N1 closed |
| A4 | `?ref=master` | refused, plain characters | ok, N1 closed |
| A4b | `#x` | refused, plain characters | ok, N1 closed |
| A5 A6 A8 A10 A11 A13 A15 A16 A17 | owner case, `.git`, `v` version, http, `refs/tags`, flag `1`, empty segment, trailing slash, `%2e%2e` | refused | ok |
| A7 A9 A12 A14 | bare tag, padded version, padded tag, sibling crate | accepted | ok per ruling, URL exact |
| A18 | network half HTTP 403 | raises, refused | ok |
| CTRL | real dicom-core | accepted | ok |
| ME2 | real block2 earlier row to a tag URL, `binaries` and verify | refused | ok |
| ME5 | ME2 plus `_crate_pin = true` | refused, `_` key | ok, D1 closed |
| ME5b | ME5 without the commit | refused, `_` key | ok |
| ME5c | ME5 with `"_crate_pin"` quoted | refused, `_` key | ok |
| ME5d | ME2 plus `crate_origin = true` | refused, no matching commit | ok |
| B1 | dicom-core row with `_x = 1` | refused, `_` key | ok |
| B2 | dicom-core tag row with a TOML `commit` key | accepted, the commit is not shipped for an upstream notice | ok |
| B4 | flag as string `"true"` | refused, gate and verify | ok |
| B5 | block2 statement crate row with `commit = a*40` | `binaries` accepts, generator does not name it, verify refuses | ok for the tag ruling |
| B3 | dead row, name `dicom` version `core-0.10.0` | accepted | N1 |
| BASE | unchanged table, commit objects absent | accepted | ok |
| BASE reachable | unchanged table, commit objects present | five dicom rows refused, reachable | ok, condition (3) wired |

Other routes tried and found closed: a `[[file]]` row (template texts, never
a crate pin), a statement crate with a tag URL (`pin_repository_and_commit`
requires a commit URL and raises), duplicate rows (TOML refuses duplicate
keys, two rows for one crate each pass their own check), a tag holding `/`
(the ref group excludes `/`), non-ASCII path letters (the class is explicit
ASCII), a name carrying `..` into the registry lookup (the row then binds no
shipped crate, the same shape as N1), and a fork-network commit (the
commits endpoint answering for it refuses, which is the strict direction).

## Mutation table

| # | Mutation | Unit suite | `binaries` | Verdict |
|---|---|---|---|---|
| K1 | `_` key refusal in `_table_rows` removed | red, 2 FAIL | 0 | killed |
| K2 | verify passes `crate_origin=True` for earlier rows | green | 0 | survived, S1 |
| K3 | verify drops `crate_origin` for crate rows | red, 1 FAIL | 0 | killed |
| K4 | surrounding whitespace check removed | red, 1 FAIL | 0 | killed |
| K5 | plain segment check removed | red, 1 FAIL | 0 | killed |
| K6 | `_PLAIN_SEGMENT` `\Z` to `$` | red, 1 FAIL | 0 | killed |
| K7 | `_RAW_TAG` `\Z` to `$` with K4 | red, 1 FAIL | 0 | killed |
| K8 | `binaries_problems` try removed | red, 1 ERROR | 0 | killed |
| K9 | network half call removed | red, 1 FAIL | 0 | killed |
| K10 | `crate_origin` guard removed | red, 4 FAIL | 0 | killed |

`binaries` stays 0 under every mutation because the real table carries no
row the mutation changes the answer for, which is expected.

## THIRD_PARTY_LICENSES

- Generator output equals the tracked file byte for byte. The file is
  unchanged between HEAD~1 and HEAD.
- Against HEAD~6: crate index 105 to 160, licence bodies 71 to 100,
  carriers 204 to 293, none dropped. Rust standard library identical.
- Against HEAD~5: crate index 160 to 160, none dropped. Carriers 293 to 293.
  The five dicom 0.10.0 carriers changed from the filled MIT template
  (`... MIT`, body `f19681f6...`) to the pinned tag text (`... LICENSE-MIT`,
  body `77fbf925...`, already present). That is a replacement made in fix
  round 1, so every crate still carries a licence text and nothing still
  shipped was dropped. Rust standard library identical.

## Verified clean

D1 and N1 of pass 4 against the code and through the real gate entry
points, the four ruling conditions for crate rows, the new `_` key refusal
for every table `_table_rows` reads, the crash-to-refusal change in
`binaries_problems`, the regeneration, and the test suite's power over each
changed line except the one named in S1.

## Counts

0 defects, 1 smell, 1 nitpick.

## Verdict

FAIL on S1 alone, since a smell blocks completion. D1 and N1 of pass 4 are
closed, every pass 4 probe is refused, and no new route was found that gets
a tag-sourced pin shipped outside the ruling. The shipped file is correct
and regenerated byte-equal. Next owner is the implementer for one test, then
a fresh pass.

## Limitations

- verify-upstream was not run against the network. Its answers were driven
  by stubs. Pass 4 confirmed the commits endpoint semantics live.
- `gate packages` and a real `npm pack` were not run.
