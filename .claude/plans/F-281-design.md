# F-281, Shipped wasm carries no build-machine path

**Status**: approved
**Epic ref**: E19.9
**Sprint**: S48
**Estimate**: 1w

Dependency F-266 is done (docs/sprints/BACKLOG.md row F-266 at line 390,
status done, verified by grep this session). The estimate is a provisional
lead suggestion, not measured and not capacity-approved, per the allocation
note. This draft claims no implementation, no review cleanliness and no
completion.

## Lead amendment after design round 2

The independent review of round 2 found 4 defects, 5 smells and 7 nitpicks,
applied all eleven round 1 rulings, and reproduced the six build sizes byte
for byte (2,211,825, 2,207,285, 2,208,961, 2,208,349, 16,455, 16,318), the
remap order, the env merge and the RUSTFLAGS replacement, the 126 commits and
the ceiling arithmetic. The rulings are recorded here and applied throughout.
Every number in this section was re-executed on this tree this session (source
identity in Problem and reproducer, unchanged at 0f6e4558). One figure moved
and its cause is named in the Problem and reproducer table note.

1. **D1, the glued control was impossible.** The round 2 glued control
   `/Users/someonex/.cargo/registry/...` contains the generic marker
   `.cargo/registry`, so a CORRECT scan refuses it and the control could only
   pass through the wrong implementation it exists to reject. AC2 is
   rewritten. The glued control now carries no generic marker: HOME is
   stubbed to `/Users/someone` and the planted bytes are
   `/Users/someonex/src/lib.rs` and `/Users/someonex/cargo/git/x.rs`, which a
   correct boundary matcher does not match and a correct generic-marker set
   does not fire on. A separate control plants a bare `.cargo/registry`
   under a different home and requires the refusal, proving the marker fires
   under any home.

2. **D2, LEAD RULING, option (a), the floor contract holds for this story's probe.** The floor
   comment is `bin/ocelli.sh` 342 to 344 and floor probes run with no cargo.
   When rustc is absent the scan omits the sysroot pattern and says so by
   name in its OK line, and the home and `.rustup/toolchains` patterns still
   cover a rustup sysroot under home. The existing `--with-size` floor probes
   (pins.size-ceiling at catalogue.py 9865, pins.package-licence-absent at
   9872, pins.package-licence-symlink at 9881) and the new probe stay floor
   probes, and the new probe's red drive and healthy control need no cargo,
   no rustc and no wasm-pack, on the level 1 precedent of the approved F-266
   amendment (F-266-design.md 320 to 324, catalogue.py `python_snippet` at
   line 77 and the viewer-build probes at 13630). AC11 is added for the
   rustc-absent path. One measured caveat is recorded because rule 3 says
   what cannot be verified rather than guessing: on a host with no cargo at
   all existing pins probes invoking the checker's `main()` cannot pass today,
   because `main()` (pin_and_size_check.py 808) unconditionally calls
   `check_ritk_vendor()`, which runs `cargo tree` (316 to 334) and a missing
   cargo raises FileNotFoundError inside the sandbox invoke. Command and
   observation: with cargo and rustc hidden from PATH,
   `python3 scripts/guard_probe.py --only pins.size-ceiling` prints "control
   `python3 scripts/pin_and_size_check.py --with-size` exited 1 ... on an
   UNMUTATED sandbox". This is pre-existing, is unchanged by F-281, and is a
   non-goal here. With cargo but no rustc, `cargo tree` exits 101 with
   `could not execute process rustc -vV`, before size checks. AC11's
   rustc-absent rule is reachable only through `--scan-wasm-paths` and its
   level-1 probe. The prior review measured 34 such main-invoking probes
   declaring `needs="none"`, including `pins.range`. CI's guards job
   installs the toolchain, which hides that pre-existing contract gap.
   Proposed follow-up: coordinate with F-270's RITK rows, either declare
   `needs="cargo"` and move those probes to deep, or give the vendor check
   a named omission. The coordinator files it separately.

3. **D3, observation 2 scoped to executable and config surfaces.** AC10
   observation 2 is `git grep -l -e remap-path-prefix -- ':!docs'
   ':!.claude'`. On this tree it prints nothing, because the flag exists
   nowhere tracked yet and the three files that quote the row are sprint
   docs, verified by running the unrestricted form which prints
   docs/sprints/BACKLOG.md, docs/sprints/SPRINT_PLAN.md and
   docs/sprints/allocation.json. On the implementation tree it lists exactly
   two files: `bin/ocelli.sh` and `scripts/pin_and_size_check.py`, because
   the scan's refusal text names the flag once in its remediation hint
   (decided in Scope item 6 and stated in AC10).

4. **D4, OQ2 states its consequence for F-241.** `work/f-241-glm`'s
   `ci/wasm-video-size.json`, read this session at the branch tip, records
   the video-in-render variant at 2,310,914 bytes over a real base of
   2,206,200, inside that base's 5 per cent tolerance but over the render
   gate's then-recorded ceiling 2,258,755, which is why F-241 built a third
   module. After the re-baseline the ceiling is about 2,317,649 and video in
   the render module on this base is projected at 2,311,784 to 2,311,999,
   using 2,207,285 plus the separately measured video increment 104,499 to
   104,714, so AC21's rule would keep video in the render
   module. The real gate room, meaning the ceiling minus the module actually
   built, moves from 46,930 (2,258,755 minus today's unremapped 2,211,825)
   to 110,364 (2,317,649 minus the remapped 2,207,285). The tolerance
   figure, meaning 5 per cent of the record, is about 107,560 of 2,151,196
   and about 110,364 of 2,207,285. The new gate room coincides with the new tolerance
   figure only because the new record IS the remapped module. Round 2's
   sentence "the mechanism is unchanged and only the numbers it prints
   move" is removed, because the numbers decide F-241's AC21 branch rather
   than printing decoratively. OQ2 carries an explicit sub-question for the
   operator with a recommendation and its cost.

5. **S1, LEAD RULING, fail closed.** The shell function refuses, naming the
   variable, when `RUSTFLAGS` or `CARGO_ENCODED_RUSTFLAGS` is set. Compatibility states that an untracked
   `build.rustflags` is overridden on wasm32, measured this session on a toy
   crate: the wasm32 rustc argv carried the `--config` remap and not the
   config's `build.rustflags` value, and the native argv carried the
   `build.rustflags` value, so the builder's own flags survive on native and
   lose on wasm32. The publish path also runs the module scan. Today
   `.claude/commands/release.md` preflight item 5 (line 30) calls
   `pin_and_size_check.py --require-redistribution` with no module scan,
   and `packages/wasm/scripts/stage.mjs` (lines 37 to 42) and
   `scripts/release_wasm.py` (`cold_digests` at 150, the build calls at 173)
   call no checker at all, verified by grep this session. A scan-only flag
   `--scan-wasm-paths` is added to the checker and called from all three
   surfaces, chosen over `--with-size` and justified in Approach step 5, so
   a pack cannot ship leaking bytes. AC12 covers the env refusal and AC13,
   AC14 and AC15 cover the three publish surfaces.

6. **S2, concurrent writers named.** F-270 appends hash rows to the pin
   script's `RITK_*` constants: its plan names `scripts/pin_and_size_check.py`
   with "(hash rows only)" at line 451 and the three-way merge order at 455.
   F-279 edits `scripts/guards/catalogue.py` at its plan lines 712 and 785.
   The ruling's cited line numbers (F-270 plan 241, F-279 plan 435 and 495)
   belonged to earlier revisions of those plans and were re-verified at the
   lines named here. F-281's own `bin/ocelli.sh` edits are three disjoint
   arms (165 to 166, 666, 676 to 677) plus one new function, which merge
   additively alongside the sibling stories' edits: F-248's `--list`
   description and browser run list (its plan 935 and 1001), F-250's suite
   registration and description line (512 and 576), F-274's suite
   registration (997), F-275, whose plan states at line 277 that no
   `bin/ocelli.sh` edit is needed, F-277's bench list (304 to 307) and
   F-282, whose write set at 972 to 979 names no `bin/ocelli.sh` path. None
   of them touches the three wasm-pack arms. `F-273-design.md` is never
   opened and is excluded from every grep, this session and during
   implementation.

7. **S3, the two `--config` sentences corrected.** `scripts/lint_policy_check.py`
   803 to 806 and `docs/runbooks/guard-verification.md` 903 both say that
   `--config` on the command line is not in this repository. After this
   story the three wasm-pack arms pass `--config` on the command line, so
   the lint-policy source sentence and catalogue.py 15231 to 15235's `limit`
   string are corrected, then the runbook is regenerated with
   `--render-runbook`: `--config` is
   in the repository on the wasm build command lines, carrying path remaps
   and no lint level, so the lint scan's refusal set is untouched. Both
   files join the write set.

8. **S4, observation 3 made non-vacuous.** AC10 observation 3 runs against a
   fresh `CARGO_TARGET_DIR` and requires the count of "Running `rustc"
   lines above zero, so a fully cached no-op build cannot pass the
   observation.

9. **S5, the attribution range.** AC7's tree-growth range is
   `c7326940..<implementation base>`, recorded by the implementer at
   implementation time. Round 2's `c7326940..0f6e4558` was this design
   session's range and remains the expected neighbourhood.

10. **Nitpicks N1 to N7 applied.** N1, the arms are named "the three
    wasm-pack arms" throughout, and the native codec examples
    (`crates/ocelli-codec/examples/`, six files, verified this session) stay
    unremapped because they do not ship. N2, the toolchain marker is spelled
    `.rustup/toolchains` in every pattern list and control. N3, observation 1
    is `git ls-files -- ':(glob)**/.cargo/config*'`. N4, the record
    procedure runs `bin/ocelli.sh wasm-decode` before `--accept-size`, and
    the plan states the measured fact that an absent pkg-decode is not
    refused in accept mode, because `check_size` returns at lines 657 to 658
    before `check_decode_size()` is ever called. N5, the unresolved `$PWD`
    spelling of the checkout root joins the scan's checkout patterns beside
    the resolved ones, and the shell's own `ROOT` at `bin/ocelli.sh` line 14
    is already the logical spelling after the cd at line 13. N6, the F-241
    branch citation is updated: the wasm-video arm was read at 18ea821c in
    round 1 and the tip was 456d3fde when round 2 read it, and this session
    the tip is ae2348a3 with 18ea821c twelve commits behind it, the arm
    still at line 656 with its env line at 674. N7, the shell function
    refuses when a source path equals a replacement value, so a checkout at
    `/checkout` or a cargo home at `/cargo` cannot produce a no-op or
    self-cancelling remap.

## Lead amendment after design round 1

The independent review of round 1 found 4 defects, 7 smells and 8 nitpicks
and confirmed 26 facts. The coordinator's rulings are recorded here and
applied throughout. Where a ruling carried a measurement, the measurement is
the lead's, taken on a toy crate under rustc 1.97.1, and is labelled as such.
Everything else in this section that cites numbers was re-measured on the
real crate this session (source identity in Problem and reproducer).

1. **D1, AC9 replaced.** The old AC9 observed `bin/ocelli.sh native` green,
   which cannot fail on this change. The new AC10 is an observation that can
   fail: no tracked `.cargo/config*` sets rustflags, the remap appears only
   in `bin/ocelli.sh`'s wasm32 arms, and `cargo build -v -p ocelli-oracle`
   carries no `--remap-path-prefix`. Applied as AC10.
2. **D2, the viewer extension dropped.** `viewer_build_check.py` scans only
   the stand-in stub, never the real wasm: its own docstring says the
   stand-in pkg is two stub files and that the gate builds only with the
   stub, so the real wasm is never scanned there
   (scripts/viewer_build_check.py lines 36 to 41 and lines 363 to 365, read
   this session). Extending `_known_roots` would scan stub bytes and prove
   nothing about the shipped module. The viewer extension, its two test
   files in the write set and the cross-consumer invariant are removed.
3. **D3, the accept gate.** A new AC4 plants a leaking pkg, runs
   `--accept-size`, and requires exit 1 with `ci/wasm-size-budget.json`
   byte-identical. This rejects a scan ordered first that does not gate
   `check_size`'s accept path. Outside accept mode the scan's problems are
   appended, never short-circuited, so the existing `pins.size-ceiling` and
   `pins.package-licence-*` probes keep their refusals. Applied as AC4 and
   AC5.
4. **D4, the decode record untouched.** `ci/wasm-decode-size.json` is left
   byte-identical to base. No hand edit and no invented history shape: the
   file carries no `rebaselined` object and inventing one is unrecorded
   shape. AC7 of round 1 is dropped. The render record alone is re-recorded
   through `--accept-size` followed by a hand-written history object in the
   same change, the F-039 and F-050 precedent visible in the record's own
   chain. The decode module still gets the remap and measures 16,318 bytes,
   under the untouched 16,455 record.
5. **S1, the remap values.** The remap is
   `$(rustc --print sysroot)/lib/rustlib/src/rust` to
   `/rustc/$(rustc -vV commit-hash)`, and the whole
   `${CARGO_HOME:-$HOME/.cargo}` to `/cargo`, alongside the checkout to
   `/checkout`. The lead measured the sysroot form leaving no host triple in
   the module and building 40 bytes smaller than the toolchains-directory
   form on a toy crate. On this crate the sysroot form measures 2,207,285
   bytes. Both FROM values derive from rustc itself, so no `RUSTUP_HOME`
   guess exists and the cold build in `release_wasm.py`'s temporary checkout
   remaps to the same values.
6. **S2, the remap order.** The order is checkout first, then
   `CARGO_HOME`, then sysroot, because rustc applies the last matching
   remap. Measured this session with two overlapping remaps and a panic
   location: the later rule wins in both orders, so the narrowest rule must
   be last. The order is load-bearing for a toolchain under `.cargo` and
   for a vendored `.cargo` inside the checkout.
7. **S3, discovery over a tuple.** The scan discovers
   `crates/ocelli-wasm/pkg*` directories holding a `.wasm` instead of a
   fixed `PKG`, `DECODE_PKG`, `pkg-video` tuple. Applied in AC3.
8. **S4, AC1's wrong implementation made derivable.** The rejected
   implementation is now "registry remap only", measured this session leaving 34 `.rustup` occurrences and 34 home hits in the render module.
9. **S5, OQ1 recommendation.** The plan recommends the operator narrow the
   row to drop "oracle candidate re-recorded", citing
   tools/oracle/Cargo.toml lines 18 to 25: the oracle's ocelli edges are
   codec, cache, core, dicom, pixel, render, viewport and volume, no
   ocelli-wasm, so the candidate is native and no wasm remap can reach it.
10. **S6, OQ2 disclosure.** The +60,629 tree growth since F-050 is
    attributed by naming the commit range, or via `twiggy diff` when the
    implementer runs it, or recorded as unattributed with the range. The
    re-baseline lifts the ceiling from 2,258,755 to about 2,317,649. Round 1's
    ceiling figure of about 2,318,766 belonged to the toolchains
    remap and moves with the S1 change.
11. **S7, lead order.** F-281 lands before F-241. F-241's worker branch
    work/f-241-glm already has a wasm-video arm using the
    `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS` env form, a wasm32
    clippy line and `check_video_size` refusing an absent pkg-video. When
    F-241 lands it adds the `--config` remap to its wasm-video arm, because
    the env form merges with the config array rather than replacing it. The
    measured replacement fact is in Compatibility item 3. F-202 still lands
    after F-241. The consumer map row for F-241 says the third module is
    held clean by refusal, not by construction.

Lead-measured facts, on a toy crate under 1.97.1, recorded here because
this plan relies on them: `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS`
merges with a `--config` rustflags array, plain `RUSTFLAGS` replaces it, a
spaced checkout works with the `--config` array, `profile.release.rustflags`
is refused on stable, and the sysroot remap leaves no host triple. The
merge and replace facts were re-measured on the real crate in round 2
(Compatibility item 3). One further observation, no AC: the merge probe
used a cfg nothing reads because `--cfg web_sys_unstable_apis` does not
compile `ocelli-wasm` at this tree, an E0308 in the crate itself, which is
F-241's own business on its branch.

Nitpicks applied: the A4 quote's en-dash substitution is noted in Normative
source, the arm snippets keep `"$@"` before `--`, computed paths carrying a
quote or a backslash are refused, the reproducer uses `$TMPD` and no host
temp path, `Path.home()` being `/` or `HOME` unset is guarded in both the
shell and the scan, and the release profile citation is Cargo.toml
lines 222 to 227.

## Lead amendment after design round 3

The coordinator applied the recovered round-4 review rulings. Historical
measurement figures remain labelled as prior observations. Acceptance still
requires actual builds and publish-surface refusal controls. The release
command change must regenerate its adapters, not just edit a sentence.

## Operator decision, 2026-11-14

The operator chose to drop oracle candidate re-recorded from the story row, authorize the measured render-module re-baseline with both growth components attributed, and keep F-241's separate lazy video module. Its old video-in-render size rule is not reopened by the new render baseline. Exact landing sizes must still be measured, no guessed budget is accepted.

## Normative source, transcribed

The story row, docs/sprints/BACKLOG.md line 404, transcribed in full:

> | F-281 | E19.9 | S48 | Shipped wasm carries no build-machine path: the wasm
> package is built with --remap-path-prefix for the cargo registry, the
> toolchain and the checkout, so ocelli_wasm_bg.wasm holds no absolute path
> under the builder's home directory, proven by a scan of the built module
> for the home and registry prefixes, with the wasm size budget and the
> oracle candidate re-recorded | Build | 1w | F-266 | pending |

The allocation row (docs/sprints/allocation.json, read this session) adds:
"Filed by the S47 design rounds on 2026-11-11 when the operator narrowed
F-266 to no checkout-root or /@fs reach." The epic is E19 Hardening and
release, the milestone M20, the layer Build.

`docs/hld/12-workspace-and-build.md` section 15.2, the release profile,
verbatim:

```toml
[profile.release]
opt-level = "z"
lto = "fat"
codegen-units = 1
panic = "abort"
strip = true
```

The workspace root Cargo.toml carries this block verbatim at its lines 222
to 227 (read this session). The HLD says nothing about source paths in the
built module. Section 15.3 is the bindgen isolation check and names no path
property. The nearest HLD text on what may ship is section 23's first
bullet, `docs/hld/20-errors-and-panics.md` line 26, which names the
development-only console error hook as the thing that costs binary size and
leaks symbol names. The release build already honours that bullet,
re-measured this session: the built release module holds zero occurrences of
the byte string `console`, so the development-only import is absent, while
its wasm-bindgen imports are present as designed (seven `wasm_bindgen`
occurrences, counted this session). What the module does
carry is the panic LOCATION strings, and that is the mechanism this story
closes. The panic record writes the location file into linear memory,
`crates/ocelli-wasm/src/panic.rs` lines 236 to 243 (read this session):

```rust
    if let Some(location) = info.location() {
        let _ = write!(
            message,
            " at {}:{}:{}",
            location.file(),
            location.line(),
            location.column()
        );
    }
```

`location.file()` is the path rustc was given for the file the panic sits
in. For dependency and toolchain sources that path is absolute under the
builder home. Appendix A gate A4, `docs/hld/A-spike-gates.md` line 27:

> | A4 | Do binary size and cold start land within budget? | Estimated 3-8 MB
> uncompressed before tuning, Naga dominating. Unmeasured today |

Note on this quote: the original row spells the range 3 to 8 with an
en-dash. The quote here substitutes a hyphen because this plan's prose
rules ban the en-dash. No other character is substituted.

The size budget's own recorded note, `ci/wasm-size-budget.json` line 4:
"Re-baseline deliberately with --accept-size and say why in the design
plan." This plan is that place. The same file's history shape is the
rebaseline object F-050 wrote at lines 5 to 13 with F-039's object moved
into `previous` at lines 14 to 24, read this session: story, from, to,
delta, delta_fraction, cause, and the F-039 entry inside it, which is the
precedent the render record's next entry follows.

The tree's own accept flow, `scripts/pin_and_size_check.py` read this
session: `check_size(accept)` at line 637, the unconditional record rewrite
at lines 643 to 653 with the default note, the early return at lines 657
to 658, the ceiling arithmetic at lines 661 to 674, `TOLERANCE = 0.05` at
line 241, `PKG` at line 89 and `DECODE_PKG` at line 91, and `main()`'s
append-then-fail flow at lines 807 to 821. The rewrite is what round 1 D3
gates. Two facts of the accept flow matter to this story's procedure and
are read from the same file: in accept mode `check_decode_size()` is never
called, so an absent pkg-decode is not refused there, and the rewrite
prints the measured size in MiB as printed by `--accept-size`.

The floor contract, `bin/ocelli.sh` lines 342 to 344, read this session:
"Every probe here runs with no cargo, no npm, no wasm-pack, no browser, no
corpus and no GPU, which is what puts it in the floor. The census REFUSES
an entry that declares otherwise and sits in the floor anyway." The census
mechanism for that refusal is `scripts/guards/census.py` lines 255 to 268,
which refuses a floor probe whose DECLARED needs are not `none`. The
publish preflight, `.claude/commands/release.md` line 30, is preflight
item 5: `python3 scripts/pin_and_size_check.py --require-redistribution`
passes, and the same item says "No development profile runs this flag,
deliberately."

The dependency's outcome, `docs/lld/build-targets.md` line 68, transcribed
in part: "The check builds with the stand-in pkg and never scans the real
`ocelli_wasm_bg.wasm`, which carries Rust panic location strings with
absolute cargo registry paths under the builder home directory. F-281
removes those registry paths."

Cornerstone3D 5.8.2 contributes nothing here. The story is a build property
of our own artefact and no cornerstone behavior, page or API is involved.
Nothing was read from tools/oracle/node_modules for this plan.

## What the specification does not cover

The row names the three prefixes, the proof shape and the two records. It
does not name, and this plan decides, the following. Every item is a
decision of this design and none is in any HLD section.

1. How the flag reaches rustc. A per-target mechanism is required, because
   a workspace-wide remap would also touch native builds, including the
   oracle comparator build. Two per-target mechanisms exist. The env form
   `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS` splits its value on
   whitespace, measured in round 2 on a spaced toy crate: a remap whose
   FROM contains a space reaches rustc as two broken arguments and cargo
   refuses with "must contain '=' between FROM and TO". The `--config`
   form passes a TOML array, each element one argv, so a spaced path
   survives. This plan takes the `--config` form. The env form still
   matters once: F-241's wasm-video arm sets it, and it MERGES with a
   `--config` array rather than replacing it, measured on this crate in
   round 2, which is why F-241 can add the remap to its arm without
   touching its env line.
2. The replacement values, per round 1 S1. The whole
   `${CARGO_HOME:-$HOME/.cargo}` maps to `/cargo`, the toolchain's std
   source tree `$(rustc --print sysroot)/lib/rustlib/src/rust` maps to
   `/rustc/$(rustc -vV commit-hash)`, and the checkout maps to
   `/checkout`. The chosen spellings contain neither the banned byte
   pattern `.cargo/registry`, nor `.rustup/toolchains`, nor the builder
   home, nor the host triple: the remapped render module holds 159
   occurrences of `/cargo/registry`, zero of `.cargo/registry`, zero of
   `.rustup` and zero of the host triple, re-measured this session. The
   `/rustc/<hash>` spelling is the form rustc itself already emits for
   std paths, so the remapped std strings agree with what the module
   already carries.
3. Where the scan lives and what it reuses. This plan puts the built-module
   scan in `scripts/pin_and_size_check.py`, which already reads both pkg
   out-dirs in the `wasm` gate. The scan set is discovered: every
   `crates/ocelli-wasm/pkg*` directory holding at least one `.wasm`
   (round 1 S3). For text files, matching reuses F-266's boundary matcher `_spells_root`
   from `scripts/viewer_build_check.py` by import, the pattern
   `scripts/package_check.py` already uses to import `advisory_check`
   (line 49, read this session). A glued planted control proves the
   boundary discipline on home-side patterns, per round 2 D1's corrected
   controls.
4. Why the viewer build check is NOT extended. It builds a temporary tree
   whose pkg is two stub files and never scans the real module
   (viewer_build_check.py lines 36 to 41, 155 to 162 and 363 to 365), so
   an extension there could only ever police stub bytes. The real module
   is policed by the new scan on the same bytes that ship.
5. The exact budget accept path and the history shape for the render
   record, and the decision to leave the decode record untouched (round 1
   D4), including the measured fact that accept mode never calls
   `check_decode_size()`, which is why the procedure runs the decode
   build first and re-proves the decode record outside accept mode.
6. The treatment of the panic-probe build, of `pkg-video` before F-241
   lands, and of computed paths carrying a quote or a backslash.
7. What the row's phrase "the oracle candidate re-recorded" names. The
   tree offers no wasm-linked candidate record. This is open question OQ1,
   not a decision this plan makes silently.
8. The fail-closed environment refusal and the publish-path scan (round 2
   S1): the shell function refuses when a generic rustflags variable is
   set, and a scan-only flag runs the module scan from the three publish
   surfaces. Neither is in any HLD section.
9. The rustc-absent behaviour of the scan (round 2 D2): the sysroot
   pattern is omitted and the omission named, because the floor contract
   and the publish surfaces must not hard-require a toolchain the scan
   itself does not need.

## Problem and reproducer

Source identity for every measurement in this section: this worktree,
branch work/s48-design at 0f6e4558, unchanged since round 2, rustc and
cargo 1.97.1 (commit hash 8bab26f4f68e0e26f0bb7960be334d5b520ea452),
wasm-pack 0.15.0, twiggy-opt 0.8.0 and wasm-opt version 125 present. All
builds ran with out-dirs under the approved temp directory outside the
repository, and the target directory is the repository's gitignored
`crates/ocelli-wasm/target` path that `CARGO_TARGET_DIR` names in this
environment. `git status --porcelain` printed only the pre-existing plan
edits after every build (run this session, 15 entries, all under
.claude/plans and .claude/scratch).

The mechanism. `panic.rs` records `location.file()`. rustc receives
absolute paths for registry and toolchain sources and workspace-relative
paths for our own crates, so the shipped module embeds the builder's home
directory inside every panic location a dependency or the standard library
can produce.

The reproducer. Build the shipping module and scan its bytes.

```bash
TMPD=$(mktemp -d)   # or the session's approved temp dir, outside the repo
wasm-pack build crates/ocelli-wasm --target web --out-dir "$TMPD/pkg"
```

The scan, run this session over the built bytes. The flags for each remap
row are stated in Approach step 1, so every row is re-executable from this
plan alone. The builder home in this session's measurements is the
operator's own home directory, which appears in the samples below.

| Module and flags | Bytes | builder home | `.cargo/registry` | `.rustup` | absolute checkout | host triple |
|---|---|---|---|---|---|---|
| pkg, unremapped | 2,211,825 | 193 | 159 | 34 | 0 | 34 |
| pkg-decode, unremapped | 16,455 | 2 | 1 | 1 | 0 | 1 |
| pkg, registry remap only | 2,208,961 | 34 | 0 | 34 | 0 | 34 |
| pkg, checkout, whole CARGO_HOME and sysroot src remapped | 2,207,285 | 0 | 0 | 0 | 0 | 0 |
| pkg, checkout, CARGO_HOME and toolchains dir remapped to /toolchains | 2,208,113 | 0 | 0 | 0 | 0 | 34 |
| pkg-decode, checkout, whole CARGO_HOME and sysroot src remapped | 16,318 | 0 | 0 | 0 | 0 | 0 |

Counted with a Python byte scan over the module files, run this session.
Five of the six rows reproduce round 2's recorded figures byte for byte
(2,211,825, 2,208,961, 2,207,285, 16,455 and 16,318). The toolchains row moved from round 2's 2,208,349 to 2,208,113
because its bytes depend on the replacement spelling: this session's row
remaps `$HOME/.rustup/toolchains` to `/toolchains`, round 2's recording
used a different replacement it did not write down. Both spellings agree
on the two facts the rejected-alternative decision turns on, that the
form is larger than the sysroot form and that it leaves 34 host-triple
occurrences. The sysroot form is the decision and is unchanged.

All 34 `.rustup` occurrences in the unremapped module sit under the sysroot
source prefix `$(rustc --print sysroot)/lib/rustlib/src/rust`, measured,
so the sysroot remap covers every one of them. The registry-only row is
AC1's named wrong implementation, measured: the 34 toolchain hits remain.

Samples found in the unremapped pkg module, byte-verified this session:

- `/Users/atulsharma/.cargo/registry/src/index.crates.io-1949cf8c6b5b557f/wgpu-core-30.0.1/src/identity.rs`
- `/Users/atulsharma/.rustup/toolchains/1.97.1-aarch64-apple-darwin/lib/rustlib/src/rust/library/alloc/src/collections/btree/map/entry.rs`

Our own crates are spelled workspace-relative and appear 8 times as
`crates/<crate>/src/<file>.rs`, 8 distinct paths, counted with the regex
`crates/[a-z0-9_-]+/src/[a-z0-9_-]+\.rs` this session. The absolute
checkout path appears zero times in the unremapped module, measured. The
159 registry strings cover 28 distinct packages, naga 55 and wgpu-core 44
the largest, counted with the hyphen-inclusive regex
`registry/src/index\.crates\.io-1949cf8c6b5b557f/([a-zA-Z0-9_-]+?)-\d+\.\d+\.\d+`
this session, so the flag must reach dependencies and not the final crate.
Two non-home absolute spellings exist both before and after the remap,
`/rustc/<commit-hash>/library/...` and `/rust/deps/hashbrown-0.17.1/src/raw.rs` (its neighbour `/rust/deps/dlmalloc-0.2.13/src/dlmalloc.rs` beside
it), both verified present this session. Neither is under the builder
home and the scan this plan adds does not ban them, because the row bans
paths under the builder home and the row's third prefix is the checkout,
which neither spelling is.

The remap proof, run this session with the flags from the Approach
section, in the round 1 S2 order:

```bash
wasm-pack build crates/ocelli-wasm --target web --out-dir "$TMPD/pkg" -- \
  --config 'target.wasm32-unknown-unknown.rustflags=[...three remaps...]'
```

This build holds zero occurrences of every banned pattern, no host triple,
and is 4,540 bytes smaller than the unremapped build of the same tree, a
0.21 per cent shrink. The decode module shrinks by 137 bytes. The flag
reaches the dependencies, not only the final crate: the 159 remapped
registry strings belong to 28 packages across the dependency graph, naga
and wgpu-core the largest. The remapped module hashes to
a2d8329f6be0c5d5faf11152e0736d6c803a4d3f94e4302588649a987ff3b0ff,
re-measured this session, the same digest round 2 recorded for the
`--config`-array build.

Current behaviour is the first two rows of the table. Why this is a story:
the module ships to browsers, the panic record is read by
`packages/core/src/panic.ts` after a trap, and a build-machine path inside
it discloses the builder's home directory layout and user name to every
consumer, which is the S1 finding F-266's review pass 5 recorded against
the built dist.

## Scope, API and compatibility

In scope.

1. The three wasm-pack arms of `bin/ocelli.sh` gain the remap, passed as
   one `--config` argument each. The arms are `panic` (lines 165 to 166),
   `wasm` (line 666) and `wasm-decode` (lines 676 to 677), read this
   session, and they are disjoint from every sibling story's edit (round 2
   S2). The panic arm is included so all three builds of the crate share
   one flag story and no fingerprint alternates. The native codec examples
   at `crates/ocelli-codec/examples/` and every other native build stay
   unremapped, because they do not ship.
2. A new `check_wasm_paths()` in `scripts/pin_and_size_check.py`, wired
   into the `--with-size` and `--accept-size` flow and into a new
   scan-only flag `--scan-wasm-paths`. It discovers every
   `crates/ocelli-wasm/pkg*` directory holding a `.wasm` and scans every
   file under each, binaries included. `PKG` and `DECODE_PKG` keep the
   existing run-the-build-first refusals when absent
   (check_size lines 640 to 641 and check_decode_size lines 582 to 583),
   and the scan-only flag refuses the same way when no discovered
   out-dir holds a module.
3. One budget record re-recorded. The render record alone is re-recorded
   through the named accept path with the F-050 history shape written by
   hand in the same change (round 1 D4). The decode record is left
   byte-identical to base.
4. A guards catalogue probe for the new refusal, the re-recorded
   `entry_sites` count for the pins entry (78 today, read from
   `ci/guard-probe-budget.json` this session), and the regenerated runbook
   table, the same three extension paths the approved F-266 amendment used
   (F-266-design.md lines 320 to 324, read this session). The pins entry
   claims its file with `claims=("*",)` at catalogue.py 9846, so a refusal
   added to `pin_and_size_check.py` moves the recorded count until
   `python3 scripts/guard_census.py --record` re-records it in the same
   change.
5. The publish surfaces run the scan (round 2 S1): `stage.mjs` before it
   stages dist, `release_wasm.py` over the cold checkout's modules, and
   `.claude/commands/release.md` preflight item 5 gains the flag beside
   `--require-redistribution`.
6. The refusal text names the found file, the found pattern and, once, the
   flag: a hint that the wasm32 `--remap-path-prefix` remap did not reach
   this build. This is what puts the checker on AC10 observation 2's
   expected list beside `bin/ocelli.sh`.

Non-goals.

1. No change to the release profile, the tolerance, or any gate's gate
   set. `TOLERANCE` stays 0.05 (`scripts/pin_and_size_check.py` line 241).
2. No wasm-bindgen code change, no Rust source change, no TypeScript
   change.
3. No change to `scripts/viewer_build_check.py` or its test file (round 1
   D2). The scan it performs covers a stand-in stub and is F-266's
   surface, not this story's.
4. No edit to `ci/wasm-decode-size.json` (round 1 D4). F-202 owns its
   re-baseline through the decode accept path its AC11 adds.
5. No re-record of the bench `wasm.cold_start` baseline. Its recorded
   artefact is the F-006 module of 16,388 bytes, stale against today's
   module by a factor of about 135 for reasons that predate this story,
   and no gate compares durations. Re-baselining it is an operator
   decision on the owning host and is not this story's.
6. No new gate name. The scan rides the `wasm` gate arm, the `pins`
   guard's catalogue entry and the publish surfaces.
7. No ban on `/rustc/<hash>` or `/rust/deps` spellings, measured present
   and legitimate, not under home.
8. No repair of the pre-existing no-cargo failure of the existing
   `--with-size` probes' green controls (round 2 D2's measured caveat).
   That is `check_ritk_vendor`'s cargo-tree dependency and belongs to
   another story.

Compatibility.

CARGO_BUILD_RUSTFLAGS is allowed because it does not replace the --config
target array. Untracked build.rustflags likewise does not override that
array. Empty RUSTFLAGS and CARGO_ENCODED_RUSTFLAGS still refuse. The target
directory prefix is neither remapped nor scanned, with zero target-dir hits
in the historical measurement. Extending that policy is a non-goal.

1. The panic probe's assertions, `scripts/panic_probe.mjs` lines 233 to
   240, require the recorded message to contain
   `crates/ocelli-wasm/src/lib.rs` and a line and column. The remap
   preserves the path suffix, and workspace paths are measured relative
   today, so the assertion holds. The probe module is built with the
   remap under this plan, which also makes the probe a standing check
   that the suffix survives the remap.
2. `packages/wasm/scripts/stage.mjs` and `scripts/release_wasm.py` both
   build through `bin/ocelli.sh` (stage.mjs lines 37 to 42, release_wasm.py
   `cold_digests` at line 150 with the build calls at line 173), so both
   inherit the remap with no edit to their build calls. The release
   comparison compares a cold build against the pack on the same machine
   and both sides remap to the same fixed values. Both additionally run
   the new scan (Scope item 5).
3. A builder who exports plain `RUSTFLAGS` replaces the config rustflags
   by cargo's precedence, measured on this crate in round 2: with
   `RUSTFLAGS` set alongside the `--config` array the module comes out
   2,211,825 bytes with all 193 home-side hits, the remap lost. The new
   shell function refuses this state before cargo runs, naming the
   variable (AC12), and the scan would refuse the module by name if a
   leak reached it anyway. The target-scoped env form behaves
   differently and better: with
   `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS` set alongside the
   array the module is fully remapped, 2,207,285 bytes with zero home
   hits, measured in round 2. That is the form F-241's wasm-video arm
   already sets, so its flags and this remap compose when it lands.
4. A builder's own untracked `build.rustflags` is overridden on wasm32 by
   the target-scoped array and still applies to native builds, measured
   this session on a toy crate with both set: the wasm32 rustc argv
   carried the remap and no `build.rustflags` value, the native argv
   carried the `build.rustflags` value. So a developer's lint flags
   survive on native and lose on wasm32, which is the existing behaviour
   of the target table and not a new refusal.
5. The default `render-worker` feature set and the `decode-worker` split
   are untouched. `scripts/decode_graph_check.py` runs before both builds
   in the `wasm` gate arm (bin/ocelli.sh line 315) and reads the
   dependency graph, not built bytes.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|---|---|---|---|
| `bin/ocelli.sh wasm` and `wasm-decode` and `panic` | the `--config` remap argument from one new shell function, values from `CARGO_HOME`, rustc's own sysroot and commit hash, `$ROOT` and `$(pwd -P)` | release profile, HLD 15.2, the three wasm-pack arms | `crates/ocelli-wasm/pkg/` and `pkg-decode/` modules holding no builder-home path |
| `scripts/pin_and_size_check.py --with-size` and `--accept-size` | `check_wasm_paths()` over every discovered pkg* dir | in accept mode the scan gates `check_size`'s rewrite, in with-size mode its problems are appended, never short-circuited | OK line naming zero path hits and, when rustc is absent, the named sysroot omission, or a refusal naming the file and the pattern |
| `scripts/pin_and_size_check.py --scan-wasm-paths` | the same `check_wasm_paths()`, scan only | publish surfaces, no record rewrite, no cargo, no rustc requirement beyond the named omission | exit 0 with the OK line or exit 1 with the named refusal |
| `packages/wasm/scripts/stage.mjs` | the scan flag after its two builds, before staging | npm pack prepack | dist modules inheriting the remap, unchanged code, a leaking module refuses the pack |
| `scripts/release_wasm.py` `cold_digests` | `bin/ocelli.sh` in a temporary checkout, then the scan over the cold modules | compares the cold build against the pack | digests agree, both sides remapped to fixed values, a leaking cold build refuses the comparison |
| `.claude/commands/release.md` preflight item 5 | `--require-redistribution`, followed by a separate `--scan-wasm-paths` invocation | the publication preflight | the preflight refuses a leaking tree |
| `scripts/panic_probe.mjs` | the panic-probe module | the probe's own assertions | recorded message still contains the crates path suffix, line and column |
| `ci/wasm-size-budget.json` | the accept path in this plan | the F-050 history shape, F-039 precedent | re-recorded baseline with both delta components attributed |
| `ci/wasm-decode-size.json` | nothing in this story | untouched, byte-identical to base | the decode module measures 16,318 under the untouched 16,455 record |
| F-241's `wasm-video` arm on work/f-241-glm | this plan's remap added to that arm when it lands, and the scan's pkg* discovery | pkg-video scanned when present, absent never an error | a third module held clean by refusal if its arm omits the remap |
| F-202's `--accept-decode-size` | the decode record's untouched shape | F-202 re-measures on its own tip | the history chain F-202 writes, unobstructed |

The owner of the scan's pattern set is `pin_and_size_check.py`. The owner
of the boundary matcher stays `viewer_build_check.py`, imported, not
copied. The owner of the flag string is `bin/ocelli.sh`'s one new
function. No second source of truth is created: the scan reads built
bytes and the flags live in one function.

## State transitions and invariants

Not applicable to runtime state. The story changes build inputs and one
record. The two stateful surfaces are the render budget record and the
publish flow.

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|---|---|---|---|
| `pin_and_size_check.py --accept-size` with a clean remapped build | the built module bytes | the render record rewritten to the measured size, the history object written by hand after | a leaking module is refused before any record is written, because the scan gates the rewrite that today runs unconditionally at check_size lines 643 to 653 |
| `pin_and_size_check.py --accept-size` with a leaking build | the built module bytes | exit 1, the path refusal printed, `ci/wasm-size-budget.json` byte-identical to base | the rewrite is skipped, no partial record, the licence check still runs and its problems still report |
| `pin_and_size_check.py --with-size` | built modules under every discovered pkg* dir | the ceilings applied, then the path refusal appended beside them | a leaking module adds its named refusal and never suppresses the size ceiling or licence refusals, which the `pins.size-ceiling` and `pins.package-licence-*` probes keep driving red |
| `pin_and_size_check.py --scan-wasm-paths` with a leaking module | the built module bytes | exit 1 before any staging or packing continues | no dist write, no tarball, no record touched |
| `npm pack` (stage.mjs prepack) with a leaking module | the two built modules | the scan refuses before `rmSync`/`copyFileSync` staging | dist keeps its previous content, the pack fails with the named refusal |
| `gate wasm` after the flag change | the three arms' new fingerprints | the wasm32 cache holds one fingerprint per feature and flag set | no gate is skipped, no ceiling moved |

The only invariant that spans consumers is the one this story owns: a
module the scan accepts is a module with no builder-home path in any file
of any discovered pkg* out-dir. The old cross-consumer invariant with the
viewer dist scan is withdrawn with round 1 D2.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---|---|---|---|---|
| The render budget record | the accept path, then a hand-written history object | the tree hash the verify ledger records, not the file mtime | the `/verify` receipt over the staged tree | a leaking module is refused before any record is written, and today's accept rewrites the record unconditionally so the history object is re-added by hand in the same change, moving the F-050 entry into `previous`, exactly the chain shape the file carries today |
| The wasm32 build cache under the target dir | cargo, keyed on features and flags | fingerprint, not path | n/a, gitignored | a flag change rebuilds the affected units once, about 25 seconds measured in round 2, and no other gate's fingerprint moves |
| The staged dist under `packages/wasm/dist` | stage.mjs, only after the scan passes | the build id's tree field | the tarball's recorded digests | a refusal leaves dist untouched, because the scan runs before `rmSync` |

This story writes no GPU resource, no browser resource and no corpus
state. The `--accept-size` path in `check_size` (lines 643 to 653, read
this session) rewrites the whole render record with the default note, so a
bare accept would lose the F-050 history object. That is why the history
object is part of the accept procedure and not an optional note.

## Numbered acceptance inventory

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|---|---|---|---|---|
| AC1 | After `bin/ocelli.sh wasm` and `bin/ocelli.sh wasm-decode`, both built modules hold zero occurrences of the builder home prefix, the `.cargo/registry` marker, the `.rustup/toolchains` marker and the absolute checkout root, and the scan passes over every file of every discovered out-dir | the new `check_wasm_paths()` exit 0 on the built tree, with its OK line naming the modules and zero hits | a registry remap only, measured this session leaving 34 `.rustup` occurrences and 34 home hits in a 2,208,961 byte render module, which the scan refuses | implementation |
| AC2 | A module whose bytes carry a registry path under a home directory is refused by name. A module whose bytes spell a DIFFERENT home glued into a longer name is not refused: with HOME stubbed to `/Users/someone`, planted bytes `/Users/someonex/src/lib.rs` and `/Users/someonex/cargo/git/x.rs` produce no problem. A bare `.cargo/registry` under any other home IS refused by the generic marker alone. A left-glued `xyz/Users/someone/src/lib.rs` refuses. A module carrying only the remapped spellings passes | the unit controls in `scripts/tests/test_pin_and_size_check.py`, plus the level 1 catalogue probe `pins.wasm-home-path` and its healthy control, which need no cargo, no rustc and no wasm-pack | a check that reads `bin/ocelli.sh`'s flag text or the manifests instead of the built bytes, a bare substring match that fires on the glued control, or a matcher requiring a left boundary, or one that drops the generic markers so the bare `.cargo/registry` control passes | implementation, `scripts/tests/test_pin_and_size_check.py` and the catalogue probe |
| AC3 | Every `crates/ocelli-wasm/pkg*` directory holding a `.wasm` is scanned. A planted `pkg-video` module with a home path is refused. An absent `pkg-video` is never an error. A missing pkg or pkg-decode keeps the existing run-the-build-first refusal | the unit controls for all four states | a hardcoded `PKG`, `DECODE_PKG`, `pkg-video` tuple that silently skips any other out-dir, or that errors when an optional one is absent | implementation, `scripts/tests/test_pin_and_size_check.py` |
| AC4 | A planted leaking pkg plus `--accept-size` exits 1 and leaves `ci/wasm-size-budget.json` byte-identical to base | a unit control writes a leaking module and a copy of the record, runs the accept path, asserts exit 1 and an unchanged file | a scan ordered before `check_size` whose problems do not gate the accept rewrite, so the record is rewritten anyway | implementation, `scripts/tests/test_pin_and_size_check.py` |
| AC5 | Outside accept mode the scan's problems are appended, never short-circuited: a leaking module whose size also exceeds the record yields BOTH the named path refusal and the byte-ceiling refusal in one run | a unit control writes a leaking module and a small recorded baseline, runs `--with-size`, asserts both problems appear | an early return after the path scan that suppresses `check_size`'s ceiling and licence refusals, which would strand the `pins.size-ceiling` and `pins.package-licence-*` probes' red drives | implementation, `scripts/tests/test_pin_and_size_check.py` |
| AC6 | `bin/ocelli.sh gate panic` passes with the remap applied to the probe build, the recorded message still containing `crates/ocelli-wasm/src/lib.rs` and a line and column | the gate's own exit code, read from the command | a remap that drops the path suffix, or flags that break the probe build, leaving the probe's file assertion red | implementation |
| AC7 | The render record is re-recorded with the measured size and the F-050 history shape: story F-281, from the recorded 2,151,196, to the measured value, delta and delta_fraction, a cause naming both components with the tree-growth component attributed over `c7326940..<implementation base>`, the range recorded by the implementer at implementation time, or recorded as unattributed with that range, the F-050 entry moved into `previous`, tolerance unchanged at 0.05 | the recorded file read beside the gate output | a bare `--accept-size` alone, which rewrites the file without the history object and loses the F-050 chain, measured from `check_size` lines 643 to 653 | implementation |
| AC8 | `ci/wasm-decode-size.json` is byte-identical to base through the whole change while the decode module measures under its untouched record. The procedure runs `bin/ocelli.sh wasm-decode` BEFORE `--accept-size`, and because accept mode returns at lines 657 to 658 before `check_decode_size()` runs, an absent pkg-decode is not refused in accept mode, so the decode measurement is re-proven by a `--with-size` run or `gate wasm` after the accept | `git diff --exit-code ci/wasm-decode-size.json` on the implementation tree, beside a decode build measuring 16,318 against the recorded 16,455 | a hand edit, an invented history object the file has never carried, or a tolerance change | implementation |
| AC9 | `bin/ocelli.sh gate wasm` passes end to end on the implementer's tree after the render budget is re-recorded | the gate's exit code | a remap whose replacement value trips one of the scan's own patterns, producing a false refusal | implementation |
| AC10 | No remap outside the three wasm-pack arms: observation 1, `git ls-files -- ':(glob)**/.cargo/config*'` prints nothing. Observation 2, `git grep -l -e remap-path-prefix -- ':!docs' ':!.claude' ':!scripts/tests'` lists exactly `bin/ocelli.sh` and `scripts/pin_and_size_check.py`, the checker because its refusal hint names the flag once. Observation 3, `cargo build -v -p ocelli-oracle` against a fresh `CARGO_TARGET_DIR` prints at least one "Running `rustc" line and no `--remap-path-prefix` in any of them | the three observations run in order on the implementation tree, the first and second by command output, the third with a fresh target dir so the rustc count cannot be zero | a workspace-wide remap through `[profile.release] rustflags`, refused on stable cargo and measured so by the lead, a tracked `.cargo/config` entry, or a native remap that would also reach the oracle comparator and candidate builds the row's re-record question turns on | implementation, once |
| AC11 | With rustc unavailable, `check_wasm_paths()` still runs: the sysroot pattern is omitted, the omission is named in the OK line, and a planted builder-home path and a planted `.rustup/toolchains` path are still refused, because a rustup sysroot under the builder home is covered by the home pattern and the marker covers it under any home | a unit control stubs the sysroot derivation to unavailable and runs the scan over the three planted modules | a scan that hard-fails when rustc is absent, breaking the floor contract of bin/ocelli.sh 342 to 344, or one that silently drops the sysroot pattern without naming the omission | implementation, `scripts/tests/test_pin_and_size_check.py` |
| AC12 | The shell function refuses to build when `RUSTFLAGS` or `CARGO_ENCODED_RUSTFLAGS` is set, including empty strings, naming the variable and the replacement precedence it would lose to | a shell control sets each variable in turn to empty and nonempty values, runs the wasm arm, reads the named refusal and a non-zero exit, and a clean environment builds | a function that proceeds silently, letting plain `RUSTFLAGS` replace the config array, measured in round 2 as a 2,211,825 byte module with all 193 home hits | implementation |
| AC13 | `packages/wasm/scripts/stage.mjs` runs `pin_and_size_check.py --scan-wasm-paths` after its two builds and before staging, and a planted leaking module refuses the prepack with exit 1 and dist untouched | the stage harness in `scripts/tests/test_release_wasm.py` (`StageRecordedIdentity`, which already drives the real stage.mjs under node in a scratch repository with a stub `bin/ocelli.sh` and dummy out-dirs) copies the checker beside it, keeps every existing test green on the dummy modules, and a new test plants a leaking string in the scratch pkg and asserts the non-zero stage and no dist directory | a stage that copies first and scans after, or no scan call, letting an `npm pack` ship leaking bytes | implementation, `scripts/tests/test_release_wasm.py` |
| AC14 | `scripts/release_wasm.py` `cold_digests` runs the scan over the temporary checkout's two built modules before hashing them, and a leaking cold build refuses with a named error | A scratch repository using the StageRecordedIdentity harness has a stub bin/ocelli.sh write a leaking pkg. Drive the real cold_digests and assert RuntimeError names the scan before hashes. In production cold_digests, pass PWD=str(source) in the subprocess environment as well as cwd=source. The scratch test asserts that production environment, not a test-only override. A clean scratch build is the positive control | a cold-build path that hashes without scanning, so a leaking artefact could reach the comparison and a tag | implementation |
| AC15 | Release preflight item 5 runs redistribution verification first, then a separate scan-only command. A leaking module refuses and a missing OpenJPH LICENSE still refuses | Drive both commands on clean and leaking scratch builds and a copy missing the OpenJPH notice | Replacing the redistribution check with only a scan, or letting pack ship leaking bytes | implementation |

## Approach

1. The flag. One new shell function in `bin/ocelli.sh` builds the argument
   from the environment, so the cold build in `release_wasm.py`'s
   temporary checkout remaps to the same fixed values as the pack build:

   ```
   checkout   = "$ROOT" (bin/ocelli.sh line 14, the logical spelling
                after the cd at line 13) and, when different, "$(pwd -P)"
   cargo home = "${CARGO_HOME:-$HOME/.cargo}"
   sysroot src= "$(rustc --print sysroot)/lib/rustlib/src/rust"
   commit hash= "$(rustc -vV | sed -n 's/^commit-hash: //p')"
   replacement values: /checkout, /cargo, /rustc/<commit-hash>
   ```

   The function refuses to run when `HOME` is unset, when the resolved
   cargo home is `/`, when any computed path carries a double quote or a
   backslash, which would break the TOML string quoting, when a source
   path equals a replacement value (`/checkout` or `/cargo`, per round 2
   N7), or when `RUSTFLAGS` or `CARGO_ENCODED_RUSTFLAGS` is set, even to an empty string, using `${VAR+x}` rather than a nonempty check, naming the variable (AC12). It also
   refuses when `rustc --print sysroot` fails, naming the cause, because
   a build without rustc cannot proceed and a half-derived remap must not
   reach cargo. A space in any computed path is fine, the TOML array
   keeps every value one argv, measured by the lead on a spaced checkout.
   The three wasm-pack arms keep their existing arguments and add the
   argument after them:

   ```bash
   wasm-pack build crates/ocelli-wasm --target web --out-dir pkg "$@" -- \
     --config "$WASM_REMAP"
   ```

   The `wasm-decode` arm appends the same `--config` argument to its
   existing `--no-default-features --features decode-worker` line, and
   the `panic` arm appends it to its `--features panic-probe` line. The
   array is written in the round 1 S2 order, checkout first, then
   CARGO_HOME, then sysroot, because rustc applies the last matching
   remap, measured in round 2 with overlapping remaps in both orders. The
   order is load-bearing when a toolchain lives under `.cargo` and when
   `.cargo` is vendored inside the checkout. This session's toolchains
   row of the measured table used the explicit flags
   `--remap-path-prefix=$HOME/.rustup/toolchains=/toolchains` appended in
   the same position, which is how its figure is re-executed.

2. The scan. `check_wasm_paths()` in `scripts/pin_and_size_check.py`,
   taking its inputs as keyword parameters with environment-derived
   defaults, in the style of `check_package_licences(pkg, source_root)`:

   ```python
   def check_wasm_paths(wasm_dir: Path = ..., home: ... = None,
                        cargo_home: ... = None, sysroot_src: ... = None,
                        checkout_roots: ... = None) -> list[str]:
   ```

   It refuses to run when `Path.home()` raises for an unset `HOME` or
   resolves to `/`, with the cause named. It derives `CARGO_HOME` from
   the environment or `Path.home()/.cargo`. The sysroot source prefix
   comes from `rustc --print sysroot`, and when rustc is absent the
   pattern is OMITTED and the omission is named in the function's OK
   line (AC11, round 2 D2), because the floor contract and the publish
   surfaces must not hard-require a toolchain the scan itself does not
   need. The checkout roots are the resolved `ROOT`, the resolved
   current directory, and the unresolved `$PWD` spelling from the
   environment (round 2 N5), each included when it is distinct. The scan
   set is every `crates/ocelli-wasm/pkg*` directory holding at least one
   `.wasm`, discovered, not enumerated, with the existing absent-module
   refusals for `PKG` and `DECODE_PKG` keeping their wording. The three
   checkout spellings cover the shell's two, because every wired caller
   runs the scan with its working directory at the checkout. It scans
   every file under each discovered package recursively, binaries
   included. Patterns: the builder home, the resolved cargo home, the
   sysroot source prefix, the checkout roots, and the generic markers
   `.cargo/registry` and `.rustup/toolchains` (round 2 N2 spelling).
   On text files matching reuses `viewer_build_check._spells_root`.
   On wasm bytes require only the right boundary, since packed string data
   may have no separator before an absolute path. A longer home name such
   as `/Users/someonex` remains a non-match for `/Users/someone`, but
   `xyz/Users/someone/src/lib.rs` must refuse. All 193 home hits in the
   measured unremapped module were preceded by 0x00, historical evidence
   rather than permission to require a left boundary. The
   refusal names the file, the pattern and the flag once (Scope item 6).
   `main()` calls it whenever `--with-size` or `--accept-size` is set,
   before `check_size()`. In accept mode a non-empty problem list skips
   the rewrite, so a leaking module can never write a record. Outside
   accept mode the problems are appended to the collected list and
   nothing returns early, so the ceiling and licence refusals always
   still report.

3. The scan-only flag and the publish surfaces (round 2 S1). A
   `--scan-wasm-paths` argparse flag runs `check_wasm_paths()` and
   nothing else: no pins, no vendor digests, no record rewrite, exit 0
   on a clean scan and exit 1 on the named refusal. It is chosen over
   reusing `--with-size` at the publish sites because `--with-size`
   drags the vendor digest checks and two `cargo tree` runs into an npm
   prepack and a release comparison, and its run-the-build-first
   refusals are about the pins gate's own flow rather than the shipped
   property, while the scan flag names exactly the property a pack must
   satisfy and needs no cargo. The three call sites:

   - `packages/wasm/scripts/stage.mjs`: after the build loop at lines 37
     to 42 and before the staging writes, `execFileSync` the checker
     with the flag, so a leaking module refuses the prepack before
     `rmSync` touches dist (AC13). The stage harness in
     `scripts/tests/test_release_wasm.py` copies the checker and
     `viewer_build_check.py`, both stdlib-only at module scope, into its
     scratch repository so the invocation resolves there, and the
     existing dummy-module tests stay green because zero bytes match
     nothing.
   - `scripts/release_wasm.py` `cold_digests`: after the two build calls
     at line 173, run the checker with the flag and `cwd=source`, so a
     leaking cold checkout refuses before any digest is taken (AC14).
     The temporary checkout is a full `git archive` of the tracked tree,
     so its own `scripts/` carries the checker.
   - `.claude/commands/release.md` preflight item 5 (line 30): the
     command becomes `--require-redistribution`, followed by a separate `--scan-wasm-paths` invocation, and
     the no-development-profile sentence applies only to
     `--require-redistribution`. The packages gate runs package_check.py's
     tarball_paths, packing core, react and wasm through stage.mjs, so
     development profiles do run the scan (AC15).

4. The guards. A level 1 probe `pins.wasm-home-path` in
   `scripts/guards/catalogue.py`, on the F-266 amendment's
   `python_snippet` precedent (catalogue.py line 77, the viewer-build
   probes at 13630): a snippet imports `check_wasm_paths`, plants a
   leaking module under a pkg* directory in the sandbox, and requires
   the named refusal. Its healthy control is a second snippet that
   plants only the remapped spellings and requires no problem. Neither
   invoke needs cargo, rustc, npm or wasm-pack, which is what keeps the
   probe in the floor per round 2 D2. The `pins` guard's `refuses` text
   gains the sentence. `ci/guard-probe-budget.json` takes the actual
   post-change pins `entry_sites` count via
   `python3 scripts/guard_census.py --record` and
   `docs/runbooks/guard-verification.md` is regenerated by
   `guard_census.py --render-runbook`, the three extension paths of the
   approved F-266 amendment. The flag-to-exit-code wiring is a unit
   test in `scripts/tests/test_pin_and_size_check.py`, which runs in
   the `wasm` gate arm's suite (bin/ocelli.sh lines 319 to 320).

5. The record. `bin/ocelli.sh wasm-decode` runs BEFORE the accept, per
   round 2 N4, because accept mode never calls `check_decode_size()`
   (lines 657 to 658) and the procedure must have both modules built.
   Then `bin/ocelli.sh wasm`, then
   `python3 scripts/pin_and_size_check.py --accept-size`, then the
   history object written by hand in the same change: story F-281, from
   2,151,196, to the measured value, both delta components, the F-050
   entry moved into `previous`. The decode measurement is re-proven
   outside accept mode by a `--with-size` run or `bin/ocelli.sh gate
   wasm`, which needs no edit because the decode module measures under
   its recorded ceiling.

6. Rejected alternatives. The env form
   `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS` alone, measured broken
   on spaced paths in round 2. A workspace
   `[profile.release] rustflags`, which remaps native builds including
   the oracle comparator and which stable cargo refuses outright, a lead
   measurement. A registry remap only, measured this session leaving the
   34 toolchain hits. A toolchains-directory remap instead of the
   sysroot remap, measured 828 bytes larger on this module with the
   `/toolchains` replacement (2,208,113 against 2,207,285) and 1,064
   larger under round 2's replacement spelling (2,208,349), and leaving
   34 host-triple occurrences under both spellings. A standalone scan
   script, a third place to look beside two existing checkers. Hardcoded
   absolute FROM values, which only work on one machine. Skipping the
   checkout remap, which the row names and which costs nothing while
   workspace paths stay relative. Reusing `--with-size` at the publish
   sites, which adds the vendor digest checks and two cargo-tree runs to
   an npm prepack and fails on a no-cargo host (measured, round 2 D2's
   caveat).

## Dependencies, write ownership and resources

Depends on F-266, done. F-266's matcher is the boundary discipline this
story imports, and its S1 finding is the defect this story closes.

Source-level dependencies and coordination, all read this session unless
the ruling names its own source.

1. **F-202, S48, 6w, pending** (BACKLOG line 424). Its AC11 adds
   `--accept-decode-size`, re-baselines `ci/wasm-decode-size.json` with
   raw and gzip figures in the render record's history shape, and
   requires its own diff to leave `ci/wasm-size-budget.json`
   byte-identical to its base. F-281 must land before F-202's
   implementation measures, so F-202's base carries the remapped render
   baseline and its byte-identical check reads the new record. F-281
   does not add gzip and does not add an accept flag, which are F-202's.
2. **F-241, S48, 12w, in progress on work/f-241-glm** (BACKLOG line 386,
   tip ae2348a3 when read this session, twelve commits past 18ea821c
   where round 1 read the arm). Its AC21 may add a `wasm-video` arm and
   `ci/wasm-video-size.json`, and its existing arm at branch line 656
   with the env line at 674 already sets
   `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS`. The lead order is
   F-281 first, then F-241, then F-202. When F-241 lands it adds the
   `--config` remap to its wasm-video arm, because that env form merges
   with a config array rather than replacing it, measured. The scan
   discovers `pkg-video` by the pkg* rule, so F-241's landing needs no
   edit here, and if its arm omits the remap the scan goes red by
   refusal. What the re-baseline does to AC21's own rule is OQ2's
   subject. F-202's plan states `catalogue.py` cannot have F-202 and
   F-241 writers at once, under its own concurrent-writer section, read
   this session. F-281 adds a probe to the `pins` entry, so the same
   rule is extended: F-281, F-202 and F-241 serialise on
   `scripts/guards/catalogue.py`, `scripts/pin_and_size_check.py`, its
   test file and `bin/ocelli.sh`.
3. **F-270, S48, pending** (per round 2 S2). It appends hash rows to the
   pin script's `RITK_*` constants, named "(hash rows only)" at its plan
   line 451 with the three-way additive merge at line 455, which names
   this plan's `check_wasm_paths` rows explicitly. Disjoint lines, any
   order, whichever lands last rebases the two coordination points.
4. **F-279, S48, pending** (per round 2 S2). It edits
   `scripts/guards/catalogue.py` at its plan lines 712 and 785,
   conditional and additive like every catalogue extension. The probe
   registrations of F-279 and F-281 do not overlap.
5. **The sibling `bin/ocelli.sh` writers** (per round 2 S2): F-248 at
   its plan 935 and 1001, F-250 at 512 and 576, F-274 at 997, F-275
   stating no edit needed at 277, F-277 at 304 to 307, F-282's write set
   at 972 to 979 naming no such path. F-281's three arms at 165 to 166,
   666 and 676 to 677 plus one new function are disjoint from all of
   them.
6. **`F-273-design.md` is never opened** and is excluded from every
   grep, this session and in implementation. No fact in this plan comes
   from it.

Files with no concurrent writer once this lands: `bin/ocelli.sh` (the
three arms and the one new function), `scripts/pin_and_size_check.py`,
`scripts/tests/test_pin_and_size_check.py`,
`scripts/guards/catalogue.py`, `ci/guard-probe-budget.json`,
`docs/runbooks/guard-verification.md`, `ci/wasm-size-budget.json`,
`packages/wasm/scripts/stage.mjs`, `scripts/release_wasm.py`,
`scripts/tests/test_release_wasm.py`,
`.claude/commands/release.md`, `scripts/lint_policy_check.py` (its explanatory sentence only, with the
refusal set unchanged). release.md changes executable preflight commands
and requires generated adapter sync. lint_policy_check.py changes its bounded explanatory sentence, and the guard-verification runbook is
regenerated by its renderer, not edited by hand. `test_release_wasm.py`
is F-237's suite and no open S48 story names it, so the stage-harness
extension is additive there.

Resources. No GPU, no browser, no corpus. The wasm builds are the only
exclusive resource and they are serial in every arm today. The
design-time builds for this plan ran under the approved temp directory
outside the repository and `git status --porcelain` showed no new
entries after them.

## Verification and evidence reuse

The production scripts/release_wasm.py cold_digests subprocess.run calls
set env={**os.environ,"PWD":str(source)} along with cwd=source, so the
unresolved PWD scan candidate identifies the actual temporary checkout.
Its scratch cold-build harness asserts that environment value.


Run the new `pins.wasm-home-path` probe with PATH pointing to directories
without cargo or rustc. Expect GREEN and the named sysroot omission. Plant
the generic `.cargo/registry` marker or pass `home=` explicitly so the
probe is independent of the operator's actual home. Its expectation string
must not repeat the remap flag literal excluded by AC10.

The guard census updates entry counts for runner, bin/ocelli.sh's catch-all
(previously 7), and release-wasm (previously 16). AC12's early environment
refusals receive a shell runner probe using stub tools. stage.mjs relies on
execFileSync's throw and adds no separate refusal site. Record actual new
counts with guard_census rather than guessing them.


Focused checks, in order, each exit code read from the command itself.

```bash
bin/ocelli.sh wasm
bin/ocelli.sh wasm-decode
python3 scripts/pin_and_size_check.py --with-size
bin/ocelli.sh gate wasm
bin/ocelli.sh gate guards
bin/ocelli.sh gate panic
bin/ocelli.sh gate prose
git ls-files -- ':(glob)**/.cargo/config*'   # AC10 obs 1, expect empty
git grep -l -e remap-path-prefix -- ':!docs' ':!.claude' ':!scripts/tests'   # AC10 obs 2, expect the two named files
OLOG=$(mktemp -d)/oracle-build.log
CARGO_TARGET_DIR=$(mktemp -d) cargo build -v -p ocelli-oracle > "$OLOG" 2>&1
# Read the cargo command exit above directly. Inspect the saved output only after success.
grep -c 'Running `.*rustc' "$OLOG"   # AC10 obs 3, expect a count above zero
grep -c "remap-path-prefix" "$OLOG"  # AC10 obs 3, expect the count 0, which is grep's exit 1
python3 scripts/guard_probe.py --self-test
python3 scripts/guard_probe.py --only pins.wasm-home-path
```

AC10's third observation was not run at design time, because the
oracle's native graph is a multi-minute cold build and the observation
belongs to the implementation tree. Its pre-change form is proved
instead by the absence of any tracked cargo config and by the flag
living only in `bin/ocelli.sh`, both measured this session. The
implementer runs the real observation once, against a fresh target dir
so the "Running `rustc" count is above zero (round 2 S4).

The design-time measurements in this plan were taken at 0f6e4558 with
rustc 1.97.1 and wasm-pack 0.15.0 on the operator's machine, and
re-measured in the round 3 session at the same commit. They are
expectations, not acceptance. The implementer re-measures on the
implementation tree: the sizes, the scan counts and the panic-probe
message. The budget figure recorded under AC7 is the implementer's
measured value, with this plan's table as the expected neighbourhood.

Evidence invalidates on any later change to the flag string, the scan,
the matcher or the render record, which is what the probe exists to
re-drive. A module rebuild that moves a size requires a new measurement
before accept, the stale-record rule F-202's AC11 words for the decode
record and this plan applies to the render record. The publish-surface
wiring invalidates on any change to `stage.mjs`, `release_wasm.py` or
the preflight item, which is what AC13 to AC15's controls re-drive.

Performance. No workload changes. The remap is a data-section string
replacement and the measured size delta is the only figure, recorded
under AC7. No timing threshold is created.

## Boundary and tier

- wasm-bindgen: not touched. No bindgen API, export or glue change.
- Pixels across the boundary: no
- Render-loop allocation: none. Build time only, nothing ships but the
  module bytes
- unsafe: none
- Tier A (WebGPU): n/a. No runtime behavior changes. The module's exported
  functions and their outputs are unchanged, only panic location strings
  shrink. The oracle's native candidate builds without the flag, observed
  by AC10's verbose build check
- Tier B (WebGL2): n/a, the same reason
- Tier C (CPU): n/a, the same reason. The wasm gate and the scan run on
  the host with no tier resolution at all

All three rows are required. "n/a" is a valid answer and an omitted row
is not, because an omission and a deliberate "no CPU path" read
identically six months later. See docs/hld/DEVIATIONS.md D-07.

## Tests

| Category | What it proves | Where |
|---|---|---|
| unit | The scan refuses a planted home, cargo-home and sysroot path, accepts a clean and a glued-control module, and refuses a bare `.cargo/registry` under any home, per AC2 | `scripts/tests/test_pin_and_size_check.py` |
| unit | The pkg* discovery scans a planted third out-dir, stays silent when it is absent and keeps the absent-module refusals, per AC3 | `scripts/tests/test_pin_and_size_check.py` |
| unit | The accept path is gated by the scan and the with-size path appends, per AC4 and AC5 | `scripts/tests/test_pin_and_size_check.py` |
| unit | The rustc-absent path omits the sysroot pattern, names the omission and still refuses the home and `.rustup/toolchains` patterns, per AC11 | `scripts/tests/test_pin_and_size_check.py` |
| unit | The scan-only flag exits 1 on a planted leaking module and 0 on a clean one, per AC13's wiring and AC15 | `scripts/tests/test_pin_and_size_check.py` |
| unit | The catalogue probe drives the refusal red and its control passes, with no cargo, no rustc and no wasm-pack, per the guards contract and round 2 D2 | `scripts/guards/catalogue.py`, run by `bin/ocelli.sh gate guards` |
| unit | The real stage.mjs refuses a planted leaking scratch module with no dist write and stays green on the dummy modules, per AC13 | `scripts/tests/test_release_wasm.py`, the `StageRecordedIdentity` harness |
| unit | The `cold_digests` scan call is pinned between the build loop and the digest loop, per AC14 | `scripts/tests/test_release_wasm.py` |
| build | The three wasm-pack arms build with the flag and the gate, panic and guards checks pass, per AC1, AC6, AC9 | `bin/ocelli.sh gate wasm`, `gate panic`, `gate guards` |
| build | No remap reaches native builds, per AC10 | the AC10 observations |
| build | The publish surfaces refuse a leaking module before staging, hashing or preflight, per AC13, AC14, AC15 | the three surfaces' controls |

No fixture category applies. The story does no pixel or geometry
arithmetic, so HLD 27.2 R3's mandatory fixture rule has nothing to bind
to, and the test derivation rule is satisfied the other way: the expected
scan refusals are derived from the row's property, then planted, never
read off the implementation.

## Parity surface covered

None. `docs/hld/B-parity-surface.md` lists viewport types, tool classes,
blend modes, VOI functions, transfer syntaxes, segmentation
representations, events and adapters. No row names a build property, and
this story establishes no cornerstone observation. The reference pin is
untouched.

## Deviations

None. The HLD says nothing about source paths in built modules, so
nothing here departs from it. The size re-baseline follows the recorded
rule in `ci/wasm-size-budget.json` itself, "Re-baseline deliberately with
--accept-size and say why in the design plan", and this plan is the why.
No `D-NN` row is needed and `scripts/deviation_check.py` stays green.

## LLD impact

`docs/lld/build-targets.md`, the wasm pipeline section: the flag, the
three wasm-pack arms, the discovery scan, the publish-surface scan, and
the corrected sentence about what the module carries after this story,
which today ends "F-281 removes those registry paths" at line 68.
`docs/lld/guards.md`: the new pins probe and its red drive, and the
level 1 form's no-toolchain property. `docs/lld/README.md` contributor
index if the entry set changes.

## User-facing documentation impact

No change. `README.md` documents the build command and the build id, and
neither behaves differently: the module is smaller by a fraction of a per
cent and its exports, wire layout and panic record layout are unchanged.
`examples/folder-viewer/src/use.html` and `more.html` describe the folder
viewer's runtime, which this story does not touch. Per
`.claude/commands/implement-feature.md` section 7 the implementer still
searches all three documents for every name this story adds or changes
and fixes stale sentences found, including any that says the module
carries no absolute paths before this story makes it true.

## Open questions

All operator choices below are historical alternatives, closed by the
2026-11-14 Operator decision section. None is an open permission request.
The plan remains draft only for independent review and factual repair.


**OQ1. What does the row's "the oracle candidate re-recorded" name?**
The tree offers no record that a per-target wasm remap changes. The
candidate side of the comparator is native and builds no wasm module:
tools/oracle/Cargo.toml lines 18 to 25 name the oracle's ocelli edges,
codec, cache, core, dicom, pixel, render, viewport and volume, with no
ocelli-wasm line, so no wasm artefact is in the candidate's graph, and
`tools/oracle/src/produce_current.rs` builds frames with `CpuRaster`
(line 25) while `tools/oracle/src/gpu_candidate.rs` opens a native tier A
stack whose recorded execution names tier, entry, resolution, the wgpu
version and a browser flag, all read this session, and no path. The gpu
gate's candidate proof is `cargo test -p ocelli-oracle --lib
gpu_candidate` (bin/ocelli.sh lines 506 to 508). Options:

- (a) Narrow the row: the operator drops "oracle candidate re-recorded"
  from the story text in a backlog edit, with this plan's citation as the
  reason. Recommendation.
- (b) The comparison report, re-recorded at the next verification.
  `bin/ocelli.sh compare produce` and `compare gate` write it and
  `verify_ledger.py record --require-comparison` pins its digest. The S48
  verification does this anyway because the tree changed, so the row
  phrase would be satisfied by evidence this story does not produce.
- (c) The gpu gate's candidate proof, re-run. Nothing to record, its
  assertions are hand-derived pixel values. No action.

Affected ACs: none in the inventory. Decision owner: the operator, in
the answered2026-11-14 question round, choosing(a). The historical deferral cost was one dated evidence line in the
S48 verification record may name a referent nobody intended. The build
change itself is unaffected by the answer.

**OQ2. Approve the render re-baseline figures, the growth attribution,
and the F-241 consequence.** The story requires the budgets re-recorded,
and round 1 D4 narrowed that to the render record. Measured at 0f6e4558
this session with the round 1 S1 remap: the remapped render module is
2,207,285 bytes, from the recorded 2,151,196, a delta of +56,089 bytes,
+2.61 per cent, inside the 5 per cent ceiling of 2,258,755. The delta has
two components and the record must name both: tree growth since the
F-050 recording commit c7326940 of 2026-10-27, measured at +60,629 bytes
(+2.82 per cent) unremapped and not this story's doing, and the remap
itself, measured at minus 4,540 bytes (minus 0.21 per cent) against an
unremapped build of the same tree. The tree-growth component is
attributed by naming its commit range, `c7326940..<implementation base>`
per round 2 S5, which holds 126 commits touching crates/ or Cargo.lock
as of this session's base, or more precisely with `twiggy diff`, which
is installed on this machine, against a build from a temporary worktree
at c7326940. Failing both, it is recorded as unattributed with the
range. The re-baseline lifts the ceiling from 2,258,755 to about
2,317,649 bytes, five per cent over the new record.

The two headroom figures, named as the row asks. The TOLERANCE FIGURE is
5 per cent of the record: about 107,560 bytes of 2,151,196 today, about
110,364 bytes of 2,207,285 after the re-baseline. The REAL GATE ROOM is the
ceiling minus the module actually built: 46,930 bytes under the old
record against today's unremapped 2,211,825, and 110,364 bytes under the
new record against the remapped 2,207,285. The new real gate room equals
the new tolerance figure only because the new record is the remapped
module itself. Round 2's "headroom" was the tolerance figure, not the
real gate room.

**The consequence for F-241.** `work/f-241-glm`'s
`ci/wasm-video-size.json` note, read this session at the branch tip,
records the video-in-render variant at 2,310,914 bytes over a real base
of 2,206,200, a delta of 104,714, inside that base's 5 per cent
tolerance but over the render gate's then-recorded ceiling 2,258,755,
which is why F-241 built the third module. After the re-baseline the
ceiling is about 2,317,649 and video in the render module remapped lands
at 2,311,784 to 2,311,999 on this tree, from the remapped base
2,207,285 plus a video increment of 104,499 to 104,714. That leaves only
5,650 to 5,865 bytes under 2,317,649. This combines separate measurements,
not a built combined artifact. F-241 must measure the exact figure on its
landing base, and further S48 growth may erase that margin.
So AC21's rule, on either reading, would now keep video in the render
module under the old AC21 rule, but the operator explicitly retained the
separate lazy module on2026-11-14. That historical rule is not reopened.

**Sub-question for the operator, alongside the re-baseline approval.**
When F-241 rebases onto the new record, does it keep its already built
third video module, or re-run AC21's rule and move video back into the
render module? Options, with costs measured where this base allows:

- (a) Keep the third module. Cost: the video code rides in a separate
  file even though it would now fit in the render module, the third
  module's loader line, its `wasm-video` gate arm and its budget file
  stay maintained, and F-241's rebase is the one it already planned.
  Benefit: video bytes stay out of the render module for every consumer
  who never opens a video, because the third module is loaded only when
  a video is opened (the arm's own comment at branch line 661 to 662).
  No F-241 rework beyond adding the remap to its arm. Recommendation.
- (b) Re-run AC21's rule and move video back into the render module.
  Cost: F-241 dissolves the third module, moves the bridge, the demuxer
  and the 4:2:0 conversion's wasm entry back, deletes
  `ci/wasm-video-size.json` and its arm, and rewrites the loader, and
  every render-module consumer's download grows by about 104,500 to
  104,700 projected bytes whether or not a video is ever opened. Benefit:
  one fewer module, arm and record.

Affected ACs: AC7 (the record's cause names the re-baseline), and
F-241's AC21 on its own branch. Decision owner: the operator, in the
answered2026-11-14 question round, choosing keep separate module. Historical cost of deferral: F-241 continues on the third-
module branch it already built, which is option (a) by default, and a
later switch to (b) costs the same rework at a later date.

Options for the re-baseline itself: (a) approve the render re-baseline
with the two-component cause and the range attribution, the
recommendation, (b) require the twiggy diff attribution before accept,
which costs a temporary worktree build at c7326940, (c) refuse the
re-baseline, which leaves the row's re-record demand unmet even though
the gate still passes, because the remapped 2,207,285 sits under the
recorded ceiling of 2,258,755. Decision owner: the operator. Cost of
deferral: AC7 lacked its operator answer. That answer is now recorded above, but actual measurement remains required.
