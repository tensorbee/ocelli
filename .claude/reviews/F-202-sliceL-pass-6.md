# F-202 review, slice L, pass 6

**Reviewed**: HEAD `8495396a`, detached review checkout
`/Users/atulsharma/Documents/projects/tensorbee/ocelli-wt/f202-rev`, the
slice range `7abbd94d^..8495396a` over `scripts/licence_check.py`,
`scripts/tests/test_licence_check.py` and `THIRD_PARTY_LICENSES`, with fix
round 5 (`8495396a`) read line by line. `git write-tree` =
`62579417d00066b8cef8ae5bab602cca467d05b1` before the report was written.
`ocelli-wt/f202` was not touched. No commit.
**Author / reviewer**: implementer GLM per the coordinator. Reviewer Claude
Opus 5.5, independent of the implementation.
**Ruling applied**: the tag rule covers `[[crate]]` rows only, an exact URL
from the crate's registry repository, tag `v{version}`, and a published
commit object present upstream is refused.
**Result**: 0 defects, 0 smells, 2 nitpicks

## Commands and exits

| Command | Exit | Observation |
|---|---|---|
| `python3 -B -m unittest discover -s scripts/tests -p test_licence_check.py` | 0 | 103 tests OK |
| `bin/ocelli.sh gate licences` | 0 | ALL GREEN 1 gate |
| `python3 scripts/licence_check.py binaries` | 0 | OK |
| `python3 scripts/prose_check.py` | 0 | 2005 files clean |
| mutations K2, K2b, K11 to K14, each followed by `git checkout` | 0 | every restore left `git diff --quiet` true |
| K11 with `CARGO_HOME` pointing at an empty scratch folder | 1 | only the hermetic N1 test red, see N1 below |
| gate path probes on a scratch copy of `sources.toml` | 0 | table below |
| `L.generate_third_party_licenses()` then `cmp` against `THIRD_PARTY_LICENSES` | 0 | byte-equal |

The gate path probes point `licence_check._SOURCES` at a scratch copy, so
the tracked `ci/notices/sources.toml` was never edited. verify-upstream was
not run against the network.

## Disposition of pass 5

| Pass 5 | Status | Evidence |
|---|---|---|
| S1 the `[[earlier]]` half of the verify-upstream split untested | closed | `test_verify_upstream_refuses_an_earlier_tag_row` patches `upstream_pin_rows` to `([], [earlier tag row])`, stubs `published_repository` to the URL's repository so the row satisfies every tag check, and asserts `verify_upstream_problems` refuses it. K2 (`crate_origin=True` on the earlier call) turns it red, 1 FAIL. K2b (the two calls folded into one with `crate_origin=True`) turns it red, 1 FAIL |
| N1 a `[[crate]]` tag row bound to no shipped crate through an ambiguous registry folder | closed | `_registry_package` reads the folder's `Cargo.toml` and binds only when `[package]` records that exact name and version. `published_sha1` and `published_repository` both go through it. K11 (the binding removed) turns both new N1 tests red, 2 FAIL. Probe B3 through `published_commit_problems` is now refused offline, "dicom core-0.10.0 pin URL names tag core-0.10.0 but the crate repository is not a GitHub owner and repo" |

## Defects

None.

## Smells

None.

## Nitpicks

### N1, the verify-upstream half of the N1 regression reads the host registry

**Where**: `scripts/tests/test_licence_check.py`
`test_verify_upstream_refuses_a_row_bound_through_another_crate`
**What**: the test does not patch `_registry_roots`, so its power over the
binding depends on `dicom-core-0.10.0` being in the host's cargo registry
cache. With `CARGO_HOME` pointing at an empty folder and K11 applied, the
test stays green, because an absent folder already yields no repository and
no published commit, which are the two refusals it asserts.
**Why only a nitpick**: `test_the_registry_folder_binds_only_an_exact_name_and_version`
builds its own registry root and goes red under K11 in either environment,
so the binding stays covered hermetically. Patching `_registry_roots` to that
test's temporary root would make the second test say what its comment says.

### N2, the code admits a bare `{version}` tag where this pass's ruling states `v{version}`

**Where**: `scripts/licence_check.py` `_tag_pin_problem`,
`if tag not in (f"v{version}", version)`, and its docstring
**What**: the ruling given for this pass names `v{version}`. The pass 5
ruling named `v{version}` or `{version}`, and the code still follows that.
Every real tag row in `ci/notices/sources.toml` uses `v0.10.0`.
**Why only a nitpick**: both forms equal the row's own exact version, and
the name and version now bind the registry folder exactly, so neither form
can bind another crate or another version. The lead should confirm which
ruling stands. If it is `v{version}` alone, the bare form is one tuple entry
to drop.

## Probe table

Gate path probes through `binaries_problems` on a scratch copy of the table.

| # | Probe | Result | Verdict |
|---|---|---|---|
| BASE | unchanged table | accepted | ok |
| DROP | the `alloc-stdlib` crate pin removed | refused, no pinned upstream notice and no recorded fallback | ok, a shipped crate cannot lose its text |
| WRONGVER | dicom-core tag row at version `0.9.0` | refused, tag does not name the crate version | ok |
| WRONGTAG | dicom-core row at URL and tag `v0.9.0` | refused, tag does not name the crate version | ok |
| SIBLING | dicom-core row renamed `dicom-core-x` | refused, no repository for that name | ok |
| EARLIERTAG | first dicom-core tag row moved to `[[earlier]]` | refused, no claimed commit | ok |
| B3 | name `dicom`, version `core-0.10.0`, tag `core-0.10.0` | refused, no repository | ok, pass 5 N1 closed |

Every caller of `published_sha1` and `published_repository` treats `None`
or `''` as a refusal, so the stricter binding can only refuse more. The real
table still passes, so no shipped crate's registry `Cargo.toml` disagrees
with its cargo metadata name and version.

## Mutation table

| # | Mutation | Unit suite | Verdict |
|---|---|---|---|
| K2 | verify passes `crate_origin=True` for earlier rows | red, 1 FAIL | killed, S1 closed |
| K2b | the two verify calls folded into one with `crate_origin=True` | red, 1 FAIL | killed |
| K11 | name and version binding in `_registry_package` removed | red, 2 FAIL | killed, N1 closed |
| K12 | only the name half of the binding removed | green | equivalent in effect, see below |
| K13 | only the version half of the binding removed | green | equivalent in effect, see below |
| K14 | `published_sha1` skips `_registry_package` | red, 2 FAIL | killed |

K12 and K13 survive because the folder is `f"{name}-{version}"`: when the
folder string equals the package's own `{name}-{version}`, either half being
equal forces the other. The one gap is a row name holding a path separator,
for example `dicom-core-0.10.0/../dicom-core`, which under K12 resolves to
dicom-core's own folder at its exact version. That binds the right crate and
version and ships nothing, and the unmutated code refuses it.

## THIRD_PARTY_LICENSES

- Generator output equals the tracked file byte for byte.
- The file last changed in `e1a1963f` (fix round 1) and is untouched by fix
  rounds 2 to 5. The pass 5 counts against `7abbd94d^` stand: crate index
  105 to 160, licence bodies 71 to 100, carriers 204 to 293, none dropped.

## Verified clean

S1 and N1 of pass 5 against the code, both mutations named in the brief, the
ruling's four conditions for crate rows through the real gate entry points,
the strict direction of every registry lookup caller, and the regeneration.
No remaining route was found that ships a crate without its licence text in
`THIRD_PARTY_LICENSES` or accepts a tag row bound to the wrong crate or
version.

## Counts

0 defects, 0 smells, 2 nitpicks.

## Verdict

PASS. S1 and N1 of pass 5 are closed, both with tests that go red under the
named mutations, and no defect or smell remains. The two nitpicks do not
block: N1 is a hermeticity gap in a test whose subject is already covered
hermetically, and N2 asks the lead to confirm which tag ruling stands.

## Limitations

- verify-upstream was not run against the network. Its answers were driven
  by stubs, as in pass 5.
- `gate packages` and a real `npm pack` were not run.
