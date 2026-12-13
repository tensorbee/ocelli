# Release policy and cadence

Ocelli publishes the `@ocelli/*` packages to npm from one repository. The
`ocelli-*` crates and the packages share one version, and a version skew
between the shell and its module is not a supported configuration.
crates.io publication, the reservation of the `ocelli` name included, is
deferred under deviation D-37 until a release story lifts it. The crate list
and the condition that lifts the deferral are in "crates.io, deferred" below.

## Cadence, tied to milestones

**A release is a milestone boundary, never a sprint boundary.** A sprint closes
with an `sNN` tag created by `/close-sprint`. That tag is history, it is not a
release, and it publishes nothing.

No version was published before M22.

| Milestone | Version | What it claims |
|-----------|---------|----------------|
| M22 | 0.1.0 | First publish, npm only. A 2D stack viewer that draws into the caller's element on the CPU route, for an app moving off cornerstone-core 2.6.1. No crate is published. |

**0.x carries no stability promise and says so.** The first publish at M22
claims `@ocelli` on npm, which HLD section 1 records as free and worth
claiming. It does not reserve `ocelli` on crates.io. That reservation is
deferred with the rest of crates.io publication under D-37, and the risk it
carries is stated in "crates.io, deferred" below.

**1.0.0 is gated on M13, not on a date.** M13 is where the browser matrix is
certified, binary size lands inside budget, and story F-117 (E19.4) sets the
semver, changelog and deprecation policy. Calling something 1.0 before that
story lands would be claiming a stability guarantee no policy exists to honour.

A patch release happens whenever a defect warrants one and does not wait for a
milestone.

## What is published, and what is not

**npm, in publish order:**

<!-- ocelli:npm-publish-order -->
1. `@ocelli/wasm`
2. `@ocelli/core`
3. `@ocelli/react`
<!-- /ocelli:npm-publish-order -->

`scripts/package_check.py` refuses this list unless it names exactly the
packages that gate packs, once each, in this order.

**Never published:** `ocelli-wasm` is `publish = false`. It is a `cdylib`
whose artefact ships as `@ocelli/wasm` on npm, so publishing it to crates.io
would offer a crate nobody can use from Rust. `ocelli-native` is
`publish = false` for as long as it stays stubbed, because publishing it would
claim Phase 2 and Phase 3 entry points that do not exist yet. The milestone
that ships them lifts the flag and adds it to the deferred crates.io list
below. That milestone also ships a native archive carrying `LICENSE`, `LICENSE-MIT`,
`LICENSE-APACHE`, `NOTICE`, `THIRD_PARTY_NOTICES` and `THIRD_PARTY_LICENSES`.
`ocelli-oracle` is `publish = false` too, being test infrastructure, and
`@ocelli/example-viewer` is private. `grep -rn '^publish'
crates/*/Cargo.toml tools/oracle/Cargo.toml` prints the whole set.

Within npm, `@ocelli/wasm` publishes first, then `@ocelli/core`, which
peer-depends on it at the same version, then `@ocelli/react`, which depends
on `@ocelli/core`. A failed module publish stops the release before the shell
that peer-depends on it, and a failed shell publish stops it before the
binding. npm permanently reserves each published package and version
pair, even if you later unpublish it. Order the irreversible steps from
most recoverable to least. [npm Unpublish Policy](https://docs.npmjs.com/policies/unpublish/)

### crates.io, deferred

<!-- ocelli:crates-deferred -->
Deviation D-37 defers every crates.io publish, the reservation of the
`ocelli` name included, until a release story lifts it. Lifting it is that
story's decision and its plan's, not a side effect of another release. Until
then `/release` runs no `cargo publish` and no `cargo info`, and no
placeholder crate is published to hold the name.

The list is kept so the first crates.io release does not re-derive it. In
dependency order: `ocelli-core`, `ocelli-geom`, `ocelli-pixel`,
`ocelli-codec`, `ocelli-dicom`, `ocelli-cache`, `ocelli-volume`,
`ocelli-render`, `ocelli-compute`, `ocelli-seg`, `ocelli-viewport`.

The crates and the packages still version together. A version npm used while
crates.io was deferred is never published to crates.io. The first crates.io
release publishes the then-current workspace version, so no crate is ever
published at a version below one npm has already used.

The story that lifts the deferral restores these to `/release`, in this
position relative to npm:

- Preflight, before the `npm pack` item:
  `cargo publish --workspace --dry-run` succeeds with path patches, so
  internal dependencies resolve against this reviewed source graph rather
  than registry placeholders. A dry run uploads nothing.
- Publish, after the tag push and before `@ocelli/wasm`: crates.io in
  dependency order, one at a time, with a wait between layers for the index
  to propagate. npm then follows, so a failed crate publish stops the
  release before anything reaches npm. crates.io has no unpublish at all.
- After: `cargo info <crate>@X.Y.Z` and the owner for every crate.
- Failure: if the crate publish succeeds and npm fails, retain the tag,
  report the exact state, and fix forward with a patch version.

**The risk is named rather than hidden.** On 2026-12-08 crates.io answered
404 for `ocelli` and `ocelli-core`, so both names were free. A free name can
be taken before the lifting story runs, and the loss is not recoverable.
<!-- /ocelli:crates-deferred -->

## `/release` is the only command that may publish

It is the only thing permitted to create or push a `v*` tag or run
`cargo publish` / `npm publish`. While D-37 stands it runs `npm publish`
only. It never merges to `main` and never creates an `sNN` sprint tag. The
version bump itself lands earlier, through its own F-ID, so `/release` never
edits a version.

**It asks for a separate go or no-go immediately before the first external
mutation.** Approval given earlier in the feature or the sprint does not carry
to this boundary. Publication is irreversible and a release tag is not moved
once published.

## Release notes are a reviewed artefact

The notes are the `CHANGELOG.md` section headed by the exact tag, at the
released commit. `/release-notes` renders them and `--check` validates them.
The published GitHub release body is compared byte for byte against a fresh
render from the released SHA, because a release body that drifted from the
changelog means one of the two is lying and there is no way to tell which.

## The preflight, and why each item is there

`/release` refuses before any tag or push if one of these fails:

1. The tag is exactly `vX.Y.Z`, and `[workspace.package].version` is exactly
   `X.Y.Z`, and every published package inherits it.
2. The branch is the active `sprint/sNN`, and the tree is clean.
3. `bin/ocelli.sh gate --all` is green at this exact HEAD, **including the
   corpus and the oracle**, with
   [equipped viewer verification](../.claude/WORKFLOW.md#equipped-viewer-verification).
   Deviation D-04 moves the GPU and corpus verification off CI on the
   understanding that it still runs here.
4. `python3 scripts/verify_ledger.py check-commit HEAD --require-corpus`
   passes, so the evidence is in the commit and not only in someone's memory.
5. `python3 scripts/pin_and_size_check.py --require-redistribution` passes,
   and then `python3 scripts/pin_and_size_check.py --scan-wasm-paths` passes
   on the built package outputs. No development profile runs
   `--require-redistribution`, deliberately, because depending on a package
   and shipping it are different things. See D-22.
6. `npm pack` for each published package, with its contents listed. The wasm
   module ships in `@ocelli/wasm`, not in `@ocelli/core`. The tarball must
   carry both modules and their glue, `THIRD_PARTY_LICENSES` and
   `THIRD_PARTY_NOTICES`, and a `dist/build-id.json` whose git SHA is this
   tag's SHA, whose tree is the tag commit's, and whose recorded digests
   match a cold build of the tagged source. The comparison is
   `python3 scripts/release_wasm.py HEAD`, and it runs HERE, before any tag,
   push or publish: HEAD is the commit the tag is created at, and the script
   does not need the tag. It builds HEAD in a temporary checkout with an
   empty cargo target directory, packs `@ocelli/wasm`, refuses unless the
   packed build id names that SHA and its tree, records no unstaged tracked
   changes and digests equal to the cold build's and to the tarball's own
   bytes, and copies the verified `.tgz` to `target/release-wasm`. The
   publish step gives `npm publish` that exact file, and `npm publish
   <file>` runs no prepack, so publishing it publishes the compared bytes.
   The wasm build is byte-reproducible for a given SHA on one toolchain,
   which is what makes the comparison meaningful. Measured on 2026-11-07:
   two cold builds of one tree and a warm rebuild agree on every byte of
   both modules. `gate packages` refuses a `.wasm` file without both
   notice files, and refuses a build id that is absent, stale against the
   release HEAD, recorded with unstaged tracked changes, or disagreeing
   with its own module bytes.
7. The `CHANGELOG.md` section for the exact tag exists and `--check` passes.
8. `ocelli-wasm` is `publish = false`, and no test-only or private package is
   in the npm publish order above.
9. Nothing is already published at this version, and the account can publish
   to the scope. For each package, `npm view @ocelli/<pkg>@X.Y.Z version`
   reports E404. A version already on the registry is refused, never treated
   as success. `npm whoami` names the publishing account, and
   `npm access list packages @ocelli` or `npm org ls ocelli <user>` shows it
   may publish under `@ocelli`. HLD section 1 says the scope must be claimed, and nothing
   in this repository proves the account holds it.
10. `docs/hld/DEVIATIONS.md` has no row whose "Why" is a temporary measure
    that has since expired. A deviation shipped in a 1.x release is a
    supported behaviour whether or not anyone intended it.
11. Remote tags are fetched, and the tag does not already exist locally or on
    `origin`.
12. `python3 scripts/guide_census.py` passes with no flag. The `packages`
    gate runs it with `--allow-pending`, so the migration guide for
    cornerstone-core 2.6.1 can carry a `pending` placeholder through every
    development profile, and this run is the one that refuses it. The npm
    README links to that guide, so a placeholder would ship to users (F-306).

## After publication

Verify `npm view @ocelli/<pkg>@X.Y.Z` for each of the three packages, and the
GitHub release tag and its target SHA. Do not claim a package was published
without checking the registry.

A failed job is a failed release. Do not re-run blindly, and do not convert an
authentication, network, compilation, duplicate-version or registry failure
into success. If `@ocelli/wasm` publishes and `@ocelli/core` fails, or
`@ocelli/core` publishes and `@ocelli/react` fails, retain the tag, report the
exact package and error, and fix forward with a patch version. Never delete or
move a published tag.
