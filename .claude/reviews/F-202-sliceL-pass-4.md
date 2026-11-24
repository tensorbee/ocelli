# F-202 review, slice L, pass 4

**Reviewed**: HEAD `6c09ea46` on `work/f-202-glm-s49`, worktree
`/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f202`, range
`HEAD~1..HEAD` (fix round 3), with HEAD~4 (`7c458349`) as the baseline for
the shipped file. `git write-tree` = `27570ff0705774d9d3e182c84789ba1f202f8758`
before and after the pass. `git diff --quiet HEAD -- $(git diff HEAD~1
--name-only)` exit 0 at the end. `scripts/pin_and_size_check.py` and its test
were not touched or run, by instruction.
**Author / reviewer**: implementer GLM per the coordinator. Reviewer Claude
Opus 5.5, independent of the implementation.
**Ruling applied**: a tag-sourced pin is accepted only when (1) it is a
`[[crate]]` row, never `[[earlier]]`, (2) the URL is exactly
`https://raw.githubusercontent.com/{owner}/{repo}/{tag}/{path}` with
`{owner}/{repo}` from the crate's registry repository field, `{tag}` exactly
`v{version}` or `{version}`, and `{path}` with no empty, `.` or `..` segment,
(3) the published commit sha1 is recorded and verify-upstream checks the
commit object is absent upstream, (4) `verify_upstream_problems` calls the
unreachable-commit check, proven by a test.
**Result**: 1 defect, 0 smells, 1 nitpick

## Commands and exits

| Command | Exit | Observation |
|---|---|---|
| `python3 -B -m unittest discover -s scripts/tests -p test_licence_check.py` | 0 | 94 tests OK |
| `bin/ocelli.sh gate licences` | 0 | ALL GREEN 1 gate |
| `python3 scripts/licence_check.py binaries` | 0 | OK |
| `python3 scripts/prose_check.py` | 0 | 2002 files clean |
| `python3 -B .claude/scratch/f202L3-probe/probe.py` | 0 | ALL DEFECT PROBES REFUSED, both controls accepted |
| `python3 -B rev-f202L4/probe4.py` | 0 | table below |
| `python3 -B rev-f202L4/mutate.py` | 0 | table below, every file restored and `cmp` same |
| `L.generate_third_party_licenses()` then `cmp` against `THIRD_PARTY_LICENSES` | 0 | byte-equal |
| `gh api repos/Enet4/dicom-rs/commits/56d71387...` | 1 | HTTP 422 "No commit found", dicom-core published commit absent |
| `gh api repos/dropbox/rust-alloc-no-stdlib/commits/ae42d220...` | 0 | HTTP 200, alloc-stdlib published commit present |
| `L.fetch_raw_pin` on the api.github.com URL, unauthenticated | n/a | BinariesError HTTP 403, rate limit 0 of 60 remaining, fails closed |

## Disposition of pass 3

| Pass 3 | Status | Evidence |
|---|---|---|
| D1 substring version | closed | N1, N2, N3, N4, N5, N8 refused with "does not name the crate version". K8 (back to substring) red on `test_a_tag_must_name_the_version_exactly`. MN1 on the real row, `binaries` exit 1 |
| D2 repository unbound | closed | N7 refused offline with "in someone/elsewhere but the crate repository is Enet4/dicom-rs". N7+P1 refused offline and in the network half. K6 and K13 red. MN7 on the real row, `binaries` exit 1 |
| D3 `[[earlier]]` takes the exception | closed for E2, E3, E4, residual filed as D1 | E2, E3, E4 refused. ME2 `binaries` exit 1. K9 red. The marker that grants the exception can be written in the table itself (D1) |
| D4 network half unwired | closed | K3 (call replaced with `pass`) red on `test_verify_upstream_refuses_a_reachable_published_commit` |
| D5 `..` path | closed | N6 refused, MN6 `binaries` exit 1, K7 and K11 red. Empty segment, trailing slash and `%2e%2e` refused (A15, A16, A17) |
| S1 network half probes a path | closed | The check now asks `api.github.com/repos/{owner}/{repo}/commits/{sha}`. Live, the dicom-core commit answers 422 and the alloc-stdlib commit answers 200. N9 refused. K10 red |

## THIRD_PARTY_LICENSES

- Generator output equals the tracked file byte for byte. The file is
  unchanged between HEAD~1 and HEAD.
- Crate index HEAD~4 105, HEAD 160, none dropped.
- Licence bodies by `sha256:` line HEAD~4 71, HEAD 100, none dropped.
- Carriers HEAD~4 204, HEAD 293, none dropped.
- Rust standard library section identical to HEAD~4.

## Defects

### D1, the `_crate_pin` marker is read from the table, so an `[[earlier]]` row can grant itself the tag exception

**Where**: `scripts/licence_check.py:2259` (`earlier_commit_problems`,
`row.get("_crate_pin") is True`), the marker set at `:2316`
(`upstream_pin_rows`), and the comment at `:2312-2315` ("The marker is set
here, never read from the table")
**What**: TOML admits `_crate_pin` as a bare key, and `_table_rows` passes
every key through. The gate calls `earlier_commit_problems()` with rows read
straight from `[[earlier]]`, so a table row that writes `_crate_pin = true`
is indistinguishable from a copied crate row. Once it takes the tag branch
the claimed `commit` is never compared, and the network half never sees the
row, because `_unreachable_commit_problems` iterates `crate_pin_rows()` only.
Conditions (1) and (3) both fail for that row.
**Trigger**: A1, an earlier block2 0.6.2 row at
`madsmtm/objc2/v0.6.2/LICENSE.txt`, tag `v0.6.2`, flag set,
`_crate_pin: True`, no commit, returned `[]`. A1b, the same with `commit =
a*40`, returned `[]`. block2's published commit `b4167b58` is reachable
upstream (A1c returns the reachable refusal when the row is handed to the
network half directly, which verify-upstream never does). Mutation ME5
turned the real block2 `[[earlier]]` row into that shape with `_crate_pin =
true`: `binaries` exit 0. The unit suite went red on one test,
`test_verify_upstream_checks_a_crate_tag_pin_at_its_tag`, only because its
stub repository `acme/widget` mismatches madsmtm/objc2 for the real rows it
reads. No test names the forged marker.
**Expected**: refused. The ruling grants the exception to `[[crate]]` rows
alone, and the code comment claims the marker is never read from the table.
**Smallest regression**: carry crate origin out of band, so the table cannot
supply it. For example `upstream_pin_rows` returns the crate rows and the
earlier rows separately and `earlier_commit_problems` takes a
`crate_rows` argument, or `_table_rows` refuses any key starting with `_`.
Add A1 and A1b as tests, through the gate path with `rows=None` and a
patched sources table, asserting a refusal.

## Smells

None.

## Nitpicks

### N1, the "exact" URL is exact only after strip, and the path admits `?`, `#` and `\`

**Where**: `_tag_pin_problem` (`url.strip()` before `_RAW_TAG`), `_RAW_TAG`
`(?P<path>.+)`, `_raw_path_problem`
**Trigger**: A2 (trailing newline), A2b (leading spaces), A3
(`v0.10.0/..\master/LICENSE-MIT`), A4 (`LICENSE-MIT?ref=master`), A4b
(`LICENSE-MIT#x`) all accepted offline. Live, the raw host ignores the query
and fragment and serves the tag's bytes, and answers 404 for the backslash
form, and urllib strips the whitespace before fetching. So no case serves
bytes other than the tag's, and verify-upstream would refuse A3 as absent.
**Why it is filed**: the ruling says the URL equals the template exactly,
and these URLs are not that string. Refusing `?`, `#`, `\` and surrounding
whitespace in the path makes the code match the sentence in `sources.toml`.

## Probe table

`published_commit_problems` with `sha1_of` returning the dicom-core 0.10.0
published sha and the real `published_repository`, unless stated.

| # | Probe | Result | Verdict |
|---|---|---|---|
| probe.py | every pass 3 probe, P1 to P11, N1 to N9, E1 to E4, N7+P1 | all refused, CTRL and P1 offline accepted per ruling | ok |
| N1 | `v10.10.0` | refused, version | ok |
| N3 | `v0.10.0.1` | refused, version | ok |
| N4 | `v0.10.0-rc.1` | refused, version | ok |
| N5 | `dicom-ul-v0.10.0` | refused, version | ok |
| N2 | `0.10.0-dev` | refused, version | ok |
| N7 | `someone/elsewhere/v0.10.0` | refused, repository | ok |
| N6 | `v0.10.0/../master/LICENSE-MIT` | refused, `..` segment | ok |
| E2 | earlier, tag URL, claimed `a*40` | refused | ok |
| E3 | earlier, no version, tag `master` | refused | ok |
| E4 | earlier, tag URL, no commit | refused | ok |
| K3 | network half call removed | test red | ok |
| N9 | commit object present, every file absent | refused | ok |
| A1 | earlier row with `_crate_pin` from the table, no commit | accepted | D1 |
| A1b | the same, claimed `a*40` | accepted | D1 |
| A1c | that row handed to the network half directly | refused, reachable | shows what verify-upstream skips |
| A2 | trailing newline in URL | accepted, tag bytes | N1 |
| A2b | leading spaces in URL | accepted, tag bytes | N1 |
| A3 | `..\master` in path | accepted offline, live 404 | N1 |
| A4 | `?ref=master` | accepted, live serves tag bytes | N1 |
| A4b | `#x` | accepted, tag bytes | N1 |
| A5 | owner `enet4` lower case | refused | ok |
| A6 | repo `dicom-rs.git` | refused | ok |
| A7 | tag `0.10.0` (bare version form) | accepted | ok per ruling |
| A8 | version `v0.10.0` | refused, no registry repository | ok |
| A9 | version ` 0.10.0 ` | accepted after strip | ok |
| A10 | `http://` scheme | refused | ok |
| A11 | `refs/tags/v0.10.0` ref | refused | ok |
| A12 | tag ` v0.10.0 ` | accepted after strip | ok |
| A13 | flag `1` | refused | ok |
| A14 | dicom-object 0.10.0, same repository and tag | accepted | ok per ruling |
| A15 | empty path segment | refused | ok |
| A16 | trailing slash | refused | ok |
| A17 | `%2e%2e` | refused | ok |
| A18 | network half, HTTP 403 | raises BinariesError, refused | ok |
| CTRL | real dicom-core shape | accepted | ok |

## Mutation table

Each mutation applied in place after copying the file to `rev-f202L4/bak/`,
then copied back, `cmp` same each time.

| # | Mutation | Unit suite | `binaries` | Verdict |
|---|---|---|---|---|
| K3 | `problems.extend(_unreachable_commit_problems(fetch))` to `pass` | red, 1 FAIL | 0 | killed, pass 3 D4 closed |
| K6 | repository equality in `_tag_pin_problem` disabled | red, 2 FAIL | 0 | killed |
| K7 | path check in `_tag_pin_problem` disabled | red, 2 FAIL | 0 | killed |
| K8 | exact version back to substring | red, 2 FAIL | 0 | killed |
| K9 | `_crate_pin` guard removed | red, 3 FAIL | 0 | killed |
| K10 | commit object answer ignored | red, 3 FAIL | 0 | killed |
| K11 | path check in `url_commit` disabled | red, 1 FAIL | 0 | killed |
| K12 | `_crate_pin` never set | red, 2 FAIL | 0 | killed |
| K13 | repository equality in the network half disabled | red, 1 FAIL | 0 | killed |
| MN1 | real dicom-core row to `v10.10.0` | red | 1 | killed |
| MN7 | real dicom-core row to `someone/elsewhere` | red | 1 | killed |
| MN6 | real dicom-core row path `../v0.10.0/LICENSE-MIT` | red | 1 | killed |
| ME2 | real block2 earlier row to a tag URL with flag | red | 1 | killed |
| ME5 | ME2 plus `_crate_pin = true` in the table | red, 1 FAIL, collateral | 0 | survived in substance, D1 |

## Counts

1 defect, 0 smells, 1 nitpick.

## Verdict

FAIL. The shipped file is correct, regenerated byte-equal, and drops nothing
against HEAD~4. Every pass 3 finding is closed and every pass 3 probe is
refused for the rule the ruling names. Conditions (2), (3) and (4) hold for
crate rows, and the commit-object semantics were confirmed live. Condition
(1) is enforced by a marker the table can write, so an `[[earlier]]` row
passes the gate with a tag (D1). Next owner is the implementer, then a fresh
pass.

## Limitations

- `verify-upstream` was not run end to end. The unauthenticated GitHub API
  limit was exhausted (403, which the script reports as a refusal). The
  commits endpoint answers were confirmed with authenticated `gh api`.
- Condition (3) "recorded" was read as present in the package's
  `.cargo_vcs_info.json`, which `published_commit_problems` requires. No row
  in `sources.toml` carries the sha itself.
- A tag name that is also a branch name in the upstream repository resolves
  however the raw host chooses. That is outside the four conditions and was
  not probed.
- `gate packages` and a real `npm pack` were not run.
