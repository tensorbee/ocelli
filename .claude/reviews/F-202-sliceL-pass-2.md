# F-202 review, slice L, pass 2

**Reviewed**: HEAD `e1a1963f` on `work/f-202-glm-s49`, worktree
`/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f202`, range
`HEAD~1..HEAD` (fix round 1), with HEAD~2 as the baseline for the shipped
file. `git write-tree` = `ff4664c98892953369f436792166f689050f2e62` before and
after the pass. `git diff --quiet HEAD -- $(git diff HEAD~1 --name-only)`
exit 0 at the end. `scripts/pin_and_size_check.py` and its test were not
touched or run, by instruction.
**Author / reviewer**: implementer GLM per the coordinator. Reviewer Claude
Opus 5.5, independent of the implementation.
**Result**: 4 defects, 1 smell, 2 nitpicks

## Commands and exits

| Command | Exit | Observation |
|---|---|---|
| `python3 -B -m unittest discover -s scripts/tests -p test_licence_check.py` | 0 | 79 tests OK |
| `bin/ocelli.sh gate licences` | 0 | ALL GREEN 1 gate |
| `python3 scripts/licence_check.py binaries` | 0 | OK |
| `python3 scripts/prose_check.py` | 0 | 2000 files clean |
| `python3 scripts/licence_check.py verify-upstream` (network, not a gate) | 0 | OK, the five tag rows re-fetched |
| `L.generate_third_party_licenses()` then `cmp` against `THIRD_PARTY_LICENSES` | 0 | byte-equal |
| `git ls-remote https://github.com/Enet4/dicom-rs 'refs/tags/v0.10.0*'` | 0 | `2941c54cae434dd63a54d0a5546b3b0df42e9f6c refs/tags/v0.10.0`, lightweight tag |
| `curl` raw `Enet4/dicom-rs/v0.10.0/LICENSE-MIT` and at `2941c54c`, `shasum -a 256`, `cmp` | 0 | both `77fbf925...5661f`, cmp 0 against `ci/notices/crates/dicom-rs-v0.10.0/LICENSE-MIT` and equal to `vendor/dicom-object-0.10.0/LICENSE-MIT` |
| blobless clone, `git log v0.10.0 -- LICENSE-MIT` | 0 | one commit, `d9be84c 2016-10-24 First commit`. The text never changed in the tag's history |
| `git cat-file -t 56d71387` and `39603cef` in that clone | 128 | not valid objects, the published commits are absent from upstream |
| registry `Cargo.toml` and `.cargo_vcs_info.json` of the five dicom-* 0.10.0 | 0 | all five `license = "MIT OR Apache-2.0"`, sha1 `56d71387` (core, dictionary-std) and `39603cef` (encoding, parser, transfer-syntax-registry), no licence file in any |
| `Enet4/dicom-rs/v0.10.0/<crate>/Cargo.toml` | 0 | all five `version = "0.10.0"` at the tag |

## Disposition of pass 1

| Pass 1 | Status | Evidence |
|---|---|---|
| D1 substring test | closed for its stated trigger, residual filed as D3 | M4 (`decode-worker,video-worker`) now red. M4e (`--features=`) and M10 (`--target`) red. M4b, M4c, M4d survive, see D3 |
| D2 SOURCE-POLICY | closed | row 173 `alloc-stdlib 0.2.4, notice obtained` in the row 156/157 openjph pattern, the three-question list names creativecommons.org, dropbox/rust-alloc-no-stdlib at `ae42d220`, Enet4/dicom-rs at `v0.10.0`, and the encoding-index fallbacks |
| S1 build-edge kind | closed | M5 (`-e normal`) red, the test now binds `-e` to `NATIVE_TREE_COMMAND`'s |
| S2 stale comments | closed | `bin/ocelli.sh:820-823` and `crates/ocelli-wasm/Cargo.toml:89-90` now say the decode module ships. Verified against `packages/wasm/scripts/stage.mjs:38,58-61` and the `./decode` export in `packages/wasm/package.json:14-17`. No other "not the shipping" text found |
| S3 synthesised notice | closed per the coordinator ruling | the five rows pin the tag `LICENSE-MIT`, bytes reproduced above, `Copyright (c) 2016 Eduardo Pinho` is the author's notice at the repository's first commit and is unchanged through the tag. MIT is one alternative of `MIT OR Apache-2.0` in all five, so electing it is valid. The synthesised body `f19681f6` had only dicom-* carriers and is gone |
| N1 | closed | `sources.toml:5-7` lists CC0-1.0 |
| N2 | closed | `release-policy.md:29` says "the wasm modules" |

## THIRD_PARTY_LICENSES

- Generator output equals the tracked file byte for byte.
- Crate index HEAD~2 105, HEAD~1 160, HEAD 160. Nothing in HEAD~2 dropped.
- Carriers HEAD~2 204, HEAD 293, zero dropped. HEAD~1 to HEAD swaps exactly
  five carriers, `dicom-* 0.10.0 MIT` to `dicom-* 0.10.0 LICENSE-MIT`.
- Licence bodies by sha256: all 71 HEAD~2 bodies present at HEAD. HEAD~1 had
  101, HEAD 100, the one removed is `f19681f6`, the template body whose only
  carriers were the five dicom crates, which now ride `77fbf925` beside
  `dicom-object`.
- Rust standard library section identical to HEAD~2.

## Defects

### D1, "the URL names the tag" is a substring test, so a row naming no tag, a branch, or another host is accepted

**Where**: `scripts/licence_check.py:1917-1921` (`_tag_pin`), used by
`_tag_pin_problem` at `:1924-1942`
**What**: `names = f"/{tag}/" in url`. Nothing binds the tag to the ref
position of a raw.githubusercontent.com URL, to a tag rather than a branch,
to the crate's version, or to the GitHub host the commit rule requires
through `_RAW_COMMIT`.
**Trigger**: direct calls of `published_commit_problems` with a reachable
`sha1_of`, every row with `published_commit_unreachable = true`. All
returned `[]`:
- P2 `tag = "Enet4"`, url `.../Enet4/dicom-rs/master/LICENSE-MIT` (the tag is the owner, the ref is a branch)
- P3 `tag = "dicom-rs"`, same URL
- P4 `tag = "master"`, same URL
- P5 `tag = "v0.10.0"`, url `.../Enet4/dicom-rs/master/v0.10.0/LICENSE-MIT`
- P6 `tag = "v0.10.0"`, url `https://example.com/v0.10.0/LICENSE-MIT`
- P11 `tag = "v0.9.0"` for crate version 0.10.0
**Expected**: the coordinator's rule accepts a release tag only when the row
names the tag. P2 to P6 name no tag in the ref position, and P4 names a
mutable branch, so the pinned bytes are no longer fixed by the URL.
**Actual**: accepted. The gate stays green. verify-upstream would fetch
whatever the branch or host serves.
**Smallest regression**: parse the URL with an `_RAW_TAG` pattern
`^https://raw\.githubusercontent\.com/(owner)/(repo)/(ref)/(path)$` and
require `ref == tag`, and refuse a tag that is not shaped like the crate's
release (for example require the crate version inside the tag). Add tests for
P2, P4 and P6 that expect a refusal.

### D2, on an `[[earlier]]` row a tag bypasses the claimed-commit comparison even when the URL names a commit

**Where**: `scripts/licence_check.py:2107-2117`, and the docstring claim at
`:1930-1931` ("a URL that names a commit never reaches this check")
**What**: `earlier_commit_problems` takes the tag branch whenever the row has
a tag and skips `_same_commit(found, claimed)`. The crate path only reaches
the tag check when `url_commit(url)` is None.
**Trigger**: E1, an earlier row with url `.../o/r/<c*40>/v1/LICENSE`,
`commit = <a*40>`, `tag = "v1"`, `published_commit_unreachable = true`, and a
correct local sha256. `earlier_commit_problems([E1])` returns `[]`. The same
row without the two tag keys is refused ("differs from the commit the row
claims"). `pin_repository_and_commit` then names the claimed commit `a*40` in
the shipped sentence while the bytes came from `c*40`.
**Expected**: the narrow rule applies to crate pins whose published commit is
unreachable. An `[[earlier]]` row has a claimed commit and no published
commit, so the exception should not reach it, and the docstring says a
commit URL never reaches the tag check.
**Actual**: accepted, and the docstring is false for this path.
**Smallest regression**: guard the branch with `if tag and found is None:` so
a commit URL always takes the comparison (M14 shows the branch itself is
needed, because verify-upstream routes crate rows through this function).
Better, only take the tag branch for rows that came from `[[crate]]`. Add E1
as a test.

### D3, the build-command test still passes when the decode build gains a feature through a second flag

**Where**: `scripts/tests/test_licence_check.py:888-889`, helper `_flag_value`
at `:65-69`, and the claim in the comment at `:871-875` ("a feature or a
target the shipped build gains that the walk does not resolve goes red
here")
**What**: `_flag_value` returns the first value after the first
`--features`. A second `--features`, the `-F` short form, or
`--all-features` are not read.
**Trigger**: `bin/ocelli.sh:826` mutated on a copy, restored, `cmp` 0:
- M4b `--features decode-worker --features video-worker`
- M4c `--features decode-worker -F video-worker`
- M4d `--features decode-worker --all-features`
**Expected**: red, the comment says so.
**Actual**: 79 OK, `binaries` 0, for all three.
**Why it is a defect**: the comment is a false claim, and the test passes
both ways for spellings cargo accepts. Today the gap is latent, since
video-worker adds no package outside the file.
**Smallest regression**: collect the feature set from every `--features`,
`--features=`, `-F` token of the tail into a set, refuse `--all-features`,
and compare sets with `DECODE_TREE_COMMAND`'s. Or compare the whole tail with
`--config <value>` removed against the command's feature and default flags.

### D4, two provenance records say the crates were published from the v0.10.0 tag

**Where**: `ci/notices/sources.toml:230-231` ("The five 0.10.0 crates were
published from the upstream v0.10.0 release tag") and
`docs/SOURCE-POLICY.md:269-270` ("the release tag the five crates were
published from")
**Trigger**: the registry `.cargo_vcs_info.json` records `56d71387` and
`39603cef`, two different commits, and the tag is `2941c54c`. Neither
published commit exists in upstream.
**Expected**: the record the coordinator ruled on, that the published commits
are unreachable and the text is taken from the v0.10.0 release tag, whose
crate manifests are all version 0.10.0 and whose `LICENSE-MIT` has not
changed since 2016. `vendor/dicom-object-0.10.0/PATCH-PROVENANCE.md:44-46`
words it that way.
**Actual**: a claim that the packages came from the tag, which their own
metadata contradicts.
**Smallest fix**: prose only, for example "The five 0.10.0 crates correspond
to the upstream v0.10.0 release tag, whose crate manifests are version
0.10.0 and whose LICENSE-MIT is unchanged since the repository's first
commit".

## Smells

### S1, the unreachability record is a bare assertion that nothing ever checks, and it is accepted for crates that have no published commit at all

**Where**: `scripts/licence_check.py:1966-1972` and `verify_upstream_problems`
at `:2164-2176`
**Mechanism**: P1, alloc-stdlib (published commit `ae42d220`, reachable)
moved to a tag URL with the flag set is accepted. P8, an encoding-index
crate with no `.cargo_vcs_info.json` at all, pinned at a tag with the flag,
is accepted, so "the published commit is unreachable" is recorded for a crate
that has no published commit. The offline gate cannot test reachability,
which the ruling accepts as "recorded". verify-upstream is the network check
and does not test it either. The first maintainer who copies a dicom row for a
reachable crate silently downgrades it from a commit pin to a tag pin with
every check green. Regression: in `published_commit_problems` require
`lookup(name, version)` to return a sha1 for a tag row, and in
verify-upstream fetch the pinned path at that published commit and refuse
unless the result is absent.

## Nitpicks

- N1. `scripts/licence_check.py:2126` and `:2131` print "at commit " with an
  empty commit for a tag row (V1 and V2 below). Name the tag instead.
- N2. `ci/notices/sources.toml:4-5` still says verify-upstream re-fetches every
  crate pin "at its recorded commit". The five tag rows have no recorded
  commit and are fetched at the tag.

## Mutation table

All mutations applied in place after copying the file to `rev-f202L2/bak/`,
then copied back. `cmp` printed nothing and "restored" each time.

| # | Mutation | Unit suite | `binaries` | Verdict |
|---|---|---|---|---|
| M4 | `bin/ocelli.sh:826` `--features decode-worker,video-worker` | red, 1 FAIL (command test) | 0 | killed, pass 1 D1 closed |
| M4b | `--features decode-worker --features video-worker` | green | 0 | survived, D3 |
| M4c | `--features decode-worker -F video-worker` | green | 0 | survived, D3 |
| M4d | `--features decode-worker --all-features` | green | 0 | survived, D3 |
| M4e | `--features=decode-worker,video-worker` | red, 1 FAIL | 0 | killed |
| M6 | drop `--no-default-features` from the arm | red, 1 FAIL | 0 | killed |
| M10 | add `--target wasm32-wasip1` to the arm | red, 1 FAIL | 0 | killed |
| M5 | `DECODE_TREE_COMMAND` `-e normal` | red, 1 FAIL | 0 | killed, pass 1 S1 closed |
| M11 | `unreachable = True` in `_tag_pin_problem` | red, 2 FAIL | 0 | killed |
| M12 | drop the "does not name the recorded tag" refusal | red, 1 FAIL | 0 | killed |
| M13 | crate path never takes the tag branch | red, 8 FAIL 2 ERROR | 1 | killed |
| M14 | remove the tag branch from `earlier_commit_problems` | red, 2 FAIL | 0 | killed |
| M15 | append a byte to `ci/notices/crates/dicom-rs-v0.10.0/LICENSE-MIT` | not run | 1, sha256 mismatch | killed |
| M16 | delete `published_commit_unreachable` from the dicom-parser row | not run | 1, pin URL commit differs | killed |

Direct probes of the rule (no file changed): P1 to P8 and P11 accepted
(D1, S1), P9 (flag without tag) refused, P10 (flag as string "true")
refused, P12 (commit URL plus tag, wrong commit) refused on the crate path.
E1 accepted on the earlier path (D2). V1 (bytes at the tag differ) and V2
(absent at the tag) refused by `earlier_commit_problems` with `blob_at`, so a
tag whose content differs from the pinned bytes is caught by verify-upstream,
and locally by `pinned_digest_problems` (M15).

## Counts

4 defects, 1 smell, 2 nitpicks.

## Verdict

FAIL. The shipped file is correct and complete, the pinned dicom text is the
tag's bytes and the author's real notice, and every pass 1 finding is closed.
The new tag rule is not yet the narrowest rule the ruling asked for (D1, D2,
S1), the D1 fix leaves three cargo spellings uncovered (D3), and the
provenance prose overstates where the packages came from (D4). Next owner is
the implementer, then a fresh pass.

## Limitations

- `gate packages` and a real `npm pack` were not run.
- The GitHub REST API was rate limited (403), so commit history came from a
  blobless clone instead.
- Unreachability of the published commits rests on `git cat-file` in a fresh
  clone of all refs and on pass 1's raw, API and Software Heritage checks.
