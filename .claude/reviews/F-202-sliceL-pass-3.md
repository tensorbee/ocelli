# F-202 review, slice L, pass 3

**Reviewed**: HEAD `379e48cd` on `work/f-202-glm-s49`, worktree
`/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f202`, range
`HEAD~1..HEAD` (fix round 2), with HEAD~3 as the baseline for the shipped
file. `git write-tree` = `d615115b4e364d85ab8241dbf78b55ca8ddec49c` before and
after the pass. `git diff --quiet HEAD -- $(git diff HEAD~1 --name-only)
bin/ocelli.sh` exit 0 at the end. `scripts/pin_and_size_check.py` and its
test were not touched or run, by instruction.
**Author / reviewer**: implementer GLM per the coordinator. Reviewer Claude
Opus 5.5, independent of the implementation.
**Ruling applied**: a release tag is accepted only when the crate's published
commit is recorded as unreachable upstream and the row names the tag, by the
narrowest rule.
**Result**: 5 defects, 1 smell, 0 nitpicks

## Commands and exits

| Command | Exit | Observation |
|---|---|---|
| `python3 -B -m unittest discover -s scripts/tests -p test_licence_check.py` | 0 | 86 tests OK |
| `bin/ocelli.sh gate licences` | 0 | ALL GREEN 1 gate |
| `python3 scripts/licence_check.py binaries` | 0 | OK |
| `python3 scripts/prose_check.py` | 0 | 2001 files clean |
| `L.generate_third_party_licenses()` then `cmp` against `THIRD_PARTY_LICENSES` | 0 | byte-equal |
| urllib GET `raw.githubusercontent.com/Enet4/dicom-rs/v0.10.0/LICENSE-MIT` | 0 | 200, sha256 `77fbf925c55b...` |
| urllib GET `raw.githubusercontent.com/Enet4/dicom-rs/v0.10.0/../master/LICENSE-MIT` | 0 | 200, served, see D5 |

## Disposition of pass 2

| Pass 2 | Status | Evidence |
|---|---|---|
| D1 substring tag test | closed for its triggers, residual filed as D1 and D5 | P2, P3, P4, P5, P6, P6b, P11 all refused. `_RAW_TAG` binds the ref segment. The new version check is itself a substring test (D1) and the path group admits `..` (D5) |
| D2 `[[earlier]]` bypass | closed for E1, residual filed as D3 | E1 refused with "differs from the commit the row claims". An earlier row whose URL names a tag still takes the exception (E2, E3, E4, ME2) |
| D3 feature flags read once | closed | M4b, M4c, M4d, M4f (`-Fvideo-worker`), M4g (two `--features=`) all red on the command test |
| D4 "published from" prose | closed | `sources.toml:232-236` and `SOURCE-POLICY.md:269-272` now say "correspond to". `git grep -i "published from"` over the notices, policy, script, tests and vendor provenance returns nothing |
| S1 unchecked unreachable flag | closed for P8, partly for P1, residual filed as D2 and D4 and S1 | P8 refused offline and in `_unreachable_commit_problems`. P1 refused by the network half. Removing the network half from `verify_upstream_problems` survives (D4). A fork URL defeats the network half (D2) |
| N1 empty "at commit" | closed | `where` names the tag when no commit is claimed |
| N2 header "at its recorded commit" | closed | `sources.toml:5-7` names both cases |

## THIRD_PARTY_LICENSES

- Generator output equals the tracked file byte for byte. The file is
  unchanged between HEAD~1 and HEAD.
- Crate index HEAD~3 105, HEAD 160, none dropped.
- Licence bodies by `sha256:` line HEAD~3 71, HEAD 100, none dropped.
- Carriers HEAD~3 204, HEAD 293, none dropped.
- Rust standard library section identical to HEAD~3.

## Defects

### D1, the version check is a substring test, so a tag for another version is accepted

**Where**: `scripts/licence_check.py:1960-1963` (`_tag_pin_problem`), and the
docstring at `:1945-1949` ("a tag recorded for another version, or a name
that is really a branch, is refused")
**What**: `if version and version not in tag`.
**Trigger**: `published_commit_problems` with a published sha1 and the flag
set, all returned `[]`: N1 tag `v10.10.0` on dicom-core 0.10.0, N3
`v0.10.0.1`, N4 `v0.10.0-rc.1`, N5 `dicom-ul-v0.10.0`, N8 `v1.0.1` on a
crate at version 1.0, N2 `0.10.0-dev` (a branch-shaped name). Mutation MN1
moved the real dicom-core row to `v10.10.0`, `binaries` exit 0, the unit
suite went red only on a test that pins the literal `"v0.10.0"` of the real
row, not on the rule.
**Expected**: refused. The docstring says so and the ruling asks for the
narrowest rule.
**Smallest regression**: require `tag in (f"v{version}", version)` exactly,
and add N1 and N3 as refusals. A repository that tags per crate needs its own
recorded form, which is a ruling question, not a widening of the substring.
Optionally verify-upstream fetches through `refs/tags/{tag}` so a branch of
the same name cannot answer.

### D2, the tag URL's repository is never bound to the crate's, so the unreachability check runs in whatever repository the row names

**Where**: `_tag_pin` at `:1924-1937` and `_unreachable_commit_problems` at
`:2212-2248`, via `_published_commit_url`
**What**: owner and repo of a tag URL are free. The commit rule is bound by
the published sha1. The tag rule has no such anchor, and the network half
fetches the published commit in the row's own repository.
**Trigger**: N7, dicom-core at `someone/elsewhere/v0.10.0/LICENSE-MIT`,
accepted by the probe. Mutation MN7 on the real dicom-core row, unit suite 0
and `binaries` 0. Combined with P1: alloc-stdlib, published commit
`ae42d220` reachable in `dropbox/rust-alloc-no-stdlib`, pinned at
`someone/fork/v0.2.4/LICENSE` with the flag. Offline `[]`, and
`_unreachable_commit_problems` with a fetch that serves bytes at the upstream
published commit returned `[]`, because it only asked
`someone/fork/ae42d220.../LICENSE`.
**Expected**: refused. The ruling records the published commit as
unreachable upstream, and upstream is the crate's repository.
**Smallest regression**: require the URL's `owner/repo` to equal the
`repository` field of the registry `Cargo.toml` (dicom-core
`https://github.com/Enet4/dicom-rs`, alloc-stdlib
`https://github.com/dropbox/rust-alloc-no-stdlib`), offline, and test N7.

### D3, an `[[earlier]]` row whose URL names a tag still takes the exception, with no published commit to record

**Where**: `scripts/licence_check.py:2137-2143` (`earlier_commit_problems`)
**What**: the guard is now `if tag and found is None`, which closes E1 but
still admits a tag URL on an earlier row. An earlier row is not a crate pin
and has no published commit, so neither the `lookup` requirement nor the
network half reaches it, and the claimed `commit` is never compared.
**Trigger**: E2, earlier row at `madsmtm/objc2/v0.6.2/LICENSE.txt` with
`commit = a*40`, tag and flag, returned `[]`. E3, the same with no version and
tag `master`, a mutable branch, returned `[]`. E4, no commit at all,
returned `[]`. Mutation ME2 turned the real block2 earlier row into E2's
shape, unit suite 0 and `binaries` 0. The row is an orphan today (block2 is
not in the shipped closure). Once its crate ships, `pin_repository_and_commit`
raises "pin URL names no commit", so the failure moves to the day the crate
lands.
**Expected**: refused at the row. Pass 2 D2 asked for the tag branch to be
taken only for rows from `[[crate]]`.
**Smallest regression**: pass the table of origin into
`earlier_commit_problems` (or mark the copied crate rows in
`upstream_pin_rows`) and refuse any tag on a true `[[earlier]]` row. Add E2
and E3 as tests.

### D4, removing the network half from verify-upstream leaves every test green

**Where**: `scripts/licence_check.py:2261-2262`, tests at
`scripts/tests/test_licence_check.py` `test_verify_upstream_refuses_a_reachable_published_commit`
and `test_verify_upstream_refuses_a_mismatched_pin`
**Trigger**: K3, `problems.extend(_unreachable_commit_problems(fetch))`
replaced with `pass`. Unit suite 86 OK, `binaries` 0.
**Why it is a defect**: the S1 fix's test calls `_unreachable_commit_problems`
directly and never `verify_upstream_problems`, and the mismatched-pin test
tolerates the absent URLs without requiring them to be asked. The test name
claims verify-upstream refuses, and it passes both ways.
**Smallest regression**: in the reachable-commit test, call
`verify_upstream_problems(blob_at=fetch)` with patched rows and assert the
reachable refusal is in the result.

### D5, `_RAW_TAG` admits `..` in the path, so a URL whose ref segment is the tag can serve a branch

**Where**: `_RAW_TAG` at `scripts/licence_check.py:146-149`, `(?P<path>.+)`
**Trigger**: N6, dicom-core at `Enet4/dicom-rs/v0.10.0/../master/LICENSE-MIT`
accepted offline. A live GET of that URL returned 200 from raw.githubusercontent
(it resolves through `master`), so verify-upstream would fetch the branch
and pass while the bytes are unchanged.
**Expected**: refused. The `_tag_pin` docstring says a branch does not name
the tag "because then the pinned bytes are not fixed by the URL".
**Smallest regression**: refuse any `.` or `..` path segment, an empty
segment, and a `%` in owner, repo, ref or path, for tag and commit URLs
alike. Add N6 as a test.

## Smells

### S1, the network half tests a path, not a commit

**Where**: `_unreachable_commit_problems` at `:2212-2248`
**Mechanism**: N9, alloc-stdlib with a fetch returning None for the pinned
path at the published commit, returned `[]`. A reachable published commit
that lacks the pinned path (a licence added or renamed after the release) is
taken as unreachable. The docstring's "Bytes there mean the commit is
reachable" is true, the converse the code relies on is not. Regression: probe
the commit itself, for example the package's own `Cargo.toml` path from
`.cargo_vcs_info.json` `path_in_vcs` at the published commit, which is
present whenever the commit is reachable.

## Probe table

Direct calls, no file changed. `published_commit_problems` with
`sha1_of` returning a 40-hex sha unless stated.

| # | Probe | Result | Verdict |
|---|---|---|---|
| P2 | tag `Enet4`, URL `Enet4/dicom-rs/master/...` | refused, does not name tag | ok |
| P3 | tag `dicom-rs`, same URL | refused | ok |
| P4 | tag `master`, same URL | refused, not the crate version | ok |
| P5 | tag in a path segment under `master` | refused | ok |
| P6 | `https://example.com/v0.10.0/LICENSE-MIT` | refused | ok |
| P6b | `https://gitlab.com/Enet4/dicom-rs/v0.10.0/...` | refused | ok |
| P11 | `v0.9.0` on 0.10.0 | refused | ok |
| P8 | no published commit | refused offline and in the network half | ok |
| P9 | tag without flag | refused | ok |
| P10 | flag as string `"true"` | refused | ok |
| P1 | reachable alloc-stdlib moved to a tag | offline accepted by record, network half refused | ok per ruling |
| E1 | earlier row, commit URL `c*40`, claimed `a*40`, tag | refused | ok |
| CTRL | real dicom-core shape | accepted | ok |
| N1 | `v10.10.0` on 0.10.0 | accepted | D1 |
| N2 | `0.10.0-dev` | accepted | D1 |
| N3 | `v0.10.0.1` | accepted | D1 |
| N4 | `v0.10.0-rc.1` | accepted | D1 |
| N5 | `dicom-ul-v0.10.0` | accepted | D1 |
| N8 | `v1.0.1` on version 1.0 | accepted | D1 |
| N7 | `someone/elsewhere/v0.10.0/...` | accepted | D2 |
| N7+P1 | reachable alloc-stdlib at a fork tag, offline and network half | both accepted | D2 |
| E2 | earlier row, tag URL, claimed `a*40`, flag | accepted | D3 |
| E3 | earlier row, no version, tag `master` | accepted | D3 |
| E4 | earlier row, tag URL, no commit | accepted | D3 |
| N6 | `v0.10.0/../master/LICENSE-MIT` | accepted, live URL served | D5 |
| N9 | network half, path absent at a reachable commit | accepted | S1 |

## Mutation table

Each mutation applied in place after copying the file to `rev-f202L3/bak/`,
then copied back. `cmp` printed nothing and "restored" each time.

| # | Mutation | Unit suite | `binaries` | Verdict |
|---|---|---|---|---|
| M4b | `bin/ocelli.sh` decode arm `--features decode-worker --features video-worker` | red, 1 FAIL | 0 | killed, pass 2 D3 closed |
| M4c | `--features decode-worker -F video-worker` | red, 1 FAIL | 0 | killed |
| M4d | `--features decode-worker --all-features` | red, 1 FAIL | 0 | killed |
| M4f | `--features decode-worker -Fvideo-worker` | red, 1 FAIL | 0 | killed |
| M4g | `--features=decode-worker --features=video-worker` | red, 1 FAIL | 0 | killed |
| K1 | version check disabled | red, 2 FAIL | 0 | killed |
| K2 | "no published commit" refusal disabled | red, 1 FAIL | 0 | killed |
| K3 | network half removed from `verify_upstream_problems` | green | 0 | survived, D4 |
| K4 | earlier guard back to `if tag:` | red, 1 FAIL | 0 | killed |
| K5 | `_tag_pin` drops `ref == tag` | red, 3 FAIL | 0 | killed |
| MN1 | real dicom-core row to `v10.10.0` | red, 1 FAIL on a literal, not the rule | 0 | D1 |
| MN7 | real dicom-core row to `someone/elsewhere` | green | 0 | survived, D2 |
| ME2 | real block2 earlier row to a tag URL with flag | green | 0 | survived, D3 |

## Counts

5 defects, 1 smell, 0 nitpicks.

## Verdict

FAIL. The shipped file is correct, regenerated byte-equal, and drops nothing
against HEAD~3. Pass 2 D3, D4, N1 and N2 are closed, and every pass 2 probe is
refused. The tag rule is still wider than the ruling: the version is a
substring (D1), the repository is unbound so the unreachability check can be
asked of a fork (D2), earlier rows still take the exception (D3), the
verify-upstream wiring is untested (D4), and a `..` path serves a branch under
a tag-shaped ref (D5). Next owner is the implementer, then a fresh pass.

## Limitations

- `verify-upstream` itself was not run against the network this pass. The
  network half was exercised with stubbed fetches, plus two live GETs.
- Whether wasm-pack forwards a `--features` placed before the `--` separator
  to cargo was not tested, because it needs a real build. `_cargo_tail` reads
  only the tokens after the last `--`.
- `gate packages` and a real `npm pack` were not run.
