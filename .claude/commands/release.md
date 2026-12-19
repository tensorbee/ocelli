---
description: Publish a prepared and reviewed version to npm. crates.io publication is deferred, see docs/RELEASE.md. The only command that creates a v* tag or publishes anything.
---

# /release vX.Y.Z

Release the exact reviewed HEAD. **This is the only command allowed to create
or push a `v*` tag, run `cargo publish`, or run `npm publish`.** It never merges
to `main` and never creates an `sNN` sprint tag.

The version bump lands earlier, through its own F-ID. **This command does not
edit a version, create a release commit, or repair a red gate.**

Cadence and the published package set are in `docs/RELEASE.md`. It publishes
`@ocelli/wasm`, `@ocelli/core` and `@ocelli/react` to npm, in that order.
crates.io publication, the reservation of the `ocelli` name included, is
deferred under D-37, and nothing in this command runs cargo against a
registry until a release story lifts it. The deferred steps are at the end,
under "crates.io, deferred".

## Preconditions

Refuse before any tag or push if one fails:

1. The argument is exactly `vX.Y.Z`, and `[workspace.package].version` is
   exactly `X.Y.Z`, and every published package inherits it.
2. The branch is the active `sprint/sNN` and the tree is clean.
3. **`bin/ocelli.sh gate --all` is green at this exact HEAD, including
   `corpus` and `oracle`.** CI runs neither (`DEVIATIONS.md` D-04), and that
   deviation is recorded on the understanding that this gate still runs here.
   Set up [equipped viewer verification](../WORKFLOW.md#equipped-viewer-verification).
4. `python3 scripts/verify_ledger.py check-commit HEAD --require-corpus`
   passes. `corpus=absent` is permitted during early development and is **not**
   permitted here.
5. **`python3 scripts/pin_and_size_check.py --require-redistribution` passes.**
   Then **`python3 scripts/pin_and_size_check.py --scan-wasm-paths` passes**
   on the built package outputs. The scan also runs during development packaging.
   No development profile runs `--require-redistribution`, deliberately. `--floor`, `--sprint`
   and `--all` gate development and this gates publication, which is the
   difference between depending on a package and shipping it. F-217 placed the
   upstream OpenJPH notice at `vendor/openjph-core-0.1.0/LICENSE`. The check
   passes while that file matches the recorded hash. See D-22 in
   `docs/hld/DEVIATIONS.md`.
6. `npm pack` for each published package, contents listed. **The wasm module
   ships as `@ocelli/wasm`**, which `@ocelli/core` peer-depends on at the
   same version. Its tarball carries both modules and their
   glue, `THIRD_PARTY_LICENSES`, `THIRD_PARTY_NOTICES`, and
   `dist/build-id.json`. `python3 scripts/release_wasm.py HEAD` runs HERE,
   before any tag, push or publish: HEAD is the commit step 2 tags, and the
   script does not need the tag. It builds HEAD cold in a temporary checkout
   with an empty cargo target directory, refuses unless the packed build id
   names that SHA and its tree, records no unstaged tracked changes, and
   carries digests equal to that build's and to the tarball's own bytes, and
   copies the verified `.tgz` to `target/release-wasm`. Keep that exact file
   for publish step 4 below.
7. `python3 scripts/sprint_workflow.py release-notes vX.Y.Z --check` passes,
   and the rendered body is inspected. Its source is the `CHANGELOG.md`
   section headed by the exact tag at this HEAD.
8. `ocelli-wasm` is `publish = false`, and no test-only or private package is
   in the npm publish order in `docs/RELEASE.md`.
9. Nothing is already published at this version, and the account can publish
   to the scope. For each package, `npm view @ocelli/<pkg>@X.Y.Z version`
   reports E404. **A version already on the registry is refused, never
   treated as success.** `npm whoami` names the publishing account, and
   `npm access list packages @ocelli` or `npm org ls ocelli <user>` shows it
   may publish under `@ocelli`.
10. `docs/hld/DEVIATIONS.md` carries no row whose reason has expired. **A
   deviation shipped in a 1.x release becomes supported behaviour whether or
   not anyone intended it.**
11. Fetch remote tags. The exact tag must be absent locally and on `origin`.
    Refuse an already-published version rather than treating it as success.
12. **`python3 scripts/guide_census.py` passes with no flag.** The
    `packages` gate runs it with `--allow-pending`, so a migration guide
    still carrying a `pending` placeholder passes every development profile.
    This run refuses one, so an unfilled guide cannot ship (F-306).
13. Run the [full dependency audit](../../docs/lld/guards.md#full-dependency-audit-evidence)
    from this HEAD with a retained package-check receipt. Keep the
    completed report and the disposition of any findings for final
    approval. An incomplete collection fails preflight. Record active
    graph vulnerabilities, maintenance notices and archived findings
    with their consuming paths. Apply the existing published-runtime
    advisory policy before requesting approval.

## Final approval

Report the HEAD SHA, the tag, the three npm packages in publish order, the
version, the remote, and the rendered release notes. Say that crates.io is
deferred under D-37 and that no crate is published.

**Ask for a separate, explicit go or no-go immediately before the first
external mutation.** Approval given earlier in the feature or the sprint does
not carry to this boundary. npm permanently reserves each published package
and version pair, even if you later unpublish it.
[npm Unpublish Policy](https://docs.npmjs.com/policies/unpublish/)

## Publish, in this order

The order runs from most recoverable to least, and reverses nothing.

1. Push the sprint branch at the reviewed HEAD.
2. Create one annotated tag `vX.Y.Z` at that exact HEAD, message
   `Release vX.Y.Z`.
3. Push only that tag.
4. **`@ocelli/wasm`**. Publish the exact `.tgz` that preflight 6 verified
   and its script printed, with `npm publish <file>`, which runs no prepack,
   so the published bytes are the compared bytes. Re-running
   `release_wasm.py` against the tag is optional, since step 2 tags that
   exact HEAD.
5. **`@ocelli/core`**, which peer-depends on `@ocelli/wasm` at the same
   version. A failed module publish stops the release before it.
6. **`@ocelli/react`**, which depends on `@ocelli/core` at the same version.
   A failed shell publish stops the release before it.
7. Create the GitHub release from the rendered notes, and compare the published
   body byte for byte against a fresh render from the released SHA.

## After

Verify, do not assume:

- `npm view @ocelli/<pkg>@X.Y.Z`, for each of the three packages.
- The GitHub release tag and its target SHA.

**A failed job is a failed release.** Do not re-run blindly. Do not convert an
authentication, network, compilation, duplicate-version or registry failure
into success.

If the branch push succeeds and the tag push fails, report that exact state,
and publish nothing. If `@ocelli/wasm` publishes and `@ocelli/core` fails, or
`@ocelli/core` publishes and `@ocelli/react` fails, **retain the tag**, report
the exact package and error, and fix forward with a patch version. Never
delete or move a published tag.

## Finalise

Only after every registry version and the GitHub release are verified: write
the AS_BUILT entry with the release evidence, complete the release story's
ledger rows, and record it in sprint state.

## Refused situations

- A version bump or an uncommitted change is still required.
- Verification or the sprint review covers a different SHA.
- The corpus or the oracle did not run, or ran red.
- The CHANGELOG section for the tag is missing or differs from the published
  body.
- A local dry run is offered as a substitute for successful publication.
- The command would merge to `main` or create an `sNN` tag.
- The operator has not given the separate final approval.
- A step would publish a crate while `docs/RELEASE.md` defers crates.io.

## crates.io, deferred

<!-- ocelli:crates-deferred -->
Not run while D-37 stands. `docs/RELEASE.md` keeps the crate list and the
condition that lifts the deferral. The story that lifts it restores each of
these at the position named, renumbering the rest:

- Preflight, before the `npm pack` item:
  `cargo publish --workspace --dry-run` succeeds with path patches, so
  internal dependencies resolve against this reviewed source graph rather
  than registry placeholders. A dry run uploads nothing.
- Publish, after the tag push and before `@ocelli/wasm`: crates.io in
  dependency order, one at a time, with a wait between layers for the index
  to propagate. A publish that races the index fails on a dependency that
  exists but is not yet visible. npm then follows, so a failed crate publish
  stops the release before anything reaches npm. crates.io has no unpublish.
- After: `cargo info <crate>@X.Y.Z` and the owner, for every crate in the set.
- Failure: if crates.io succeeds and npm fails, retain the tag, report the
  exact package and error, and fix forward with a patch version.
<!-- /ocelli:crates-deferred -->
