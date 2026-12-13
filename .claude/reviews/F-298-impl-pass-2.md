# F-298 review, impl pass 2

**Reviewed**: staged tree `5e3da53119eaa08ffc8e29981b10225cd5cbf6ac` from `git write-tree`, HEAD `ac11cf4f` plus the staged change set. No unstaged tracked changes. This report is the only file the pass wrote.
**Author / reviewer**: the author is the F-298 implementer and its pass 1 remediator. The reviewer is the independent Claude Opus 5.5 subagent that wrote pass 1 and none of the story's plan, code or documents.
**Result**: 0 defects, 0 smells, 2 nitpicks

## Pass 1 findings, verified by execution

- **D1, milestone table. Closed.** `docs/RELEASE.md:16-20` is now the sentence "No version was published before M22" and the M22 row only. The 1.0.0 paragraph at `:28-31` is unchanged from HEAD, as AC2 requires.
- **D2, unprobed marker branches. Closed.** Pass 1's surviving mutants were re-run against the new code. M7 (missing npm block answered with `[]`) turns `release-npm-markers-absent` red with exit 0 and no output. M5b (duplicate markers accepted) turns `release-marker-duplicated` red.
- **D3, two comments lifting the deferral. Closed.** The pass 1 scenario (both `ocelli:crates-deferred` lines deleted from `docs/RELEASE.md`, D-37 prose kept, cargo dry run restored to `/release`) is now `packages.release-crates-marker-absent`. It refuses with `docs/RELEASE.md: the ocelli:crates-deferred marker is missing`. M9, which drops that refusal, turns the probe red. The overwrite fix holds too. M10 restores `problems = command_problems`, the RELEASE.md problem is lost, and the same probe goes red. A duplicated RELEASE.md deferred marker is still reported while the command file is healthy.
- **D4, the LLD exemption sentence. Closed.** It was deleted. The LLD sentence about a missing or duplicated marker in either file is now true for all four markers, and so is the docstring's "Every marker missing or duplicated in either file is refused".
- **N1. Closed.** `cargo +stable publish -p ocelli-core`, `cargo --locked publish` and `cargo -vv info ocelli-core` are refused. M11 restores the old regex and turns `release-cargo-toolchain` red.
- **N2. Closed.** The exemption is anchored on "push a `v*` tag, run `cargo publish`,". `release-cargo-scope-moved` refuses the phrase moved to a later step. M12 unanchors the check, and that probe fails. The scope sentence rewrapped across three lines, with the anchor split at `` `v*` `` and inside `` `cargo publish` ``, still returns `[]` because the paragraph is joined with single spaces.
- **N3. Closed.** `release-npm-order` now expects `and must be`, which only the order refusal prints.

## Acceptance challenged

- **Legitimate prose near `cargo` and `info`, against the new regex.** "The cargo target directory holds build information." and "Record `cargo --version` publish metadata." are accepted. "Ask cargo - info is not run here." and "cargo -- info" are refused, because a spaced hyphen reads as an option token. See N1.
- **Option values.** `cargo --config net.retry=2 publish` and `cargo -Z unstable-options publish` are not refused, because a token that does not start with `-` or `+` ends the option run. Also N1.

## Evidence

| Command / selected cases | Input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| All eleven `packages.release-*` probes and controls, run through the catalogue's own `Invoke` objects in a scratch copy | staged files copied to the scratchpad | now | every probe refuses with its expected text, every control exits 0 |
| M5b, M7, M8, M9, M10, M11, M12 | scratch copy of `package_check.py` | now | each turns exactly its target probe red: `release-marker-duplicated`, `release-npm-markers-absent`, `release-command-marker-absent`, `release-crates-marker-absent` (both M9 and M10), `release-cargo-toolchain`, `release-cargo-scope-moved` |
| `python3 scripts/guard_census.py` | staged tree | now | 0. The `packages` budget of 63 is the refusal-site count, and census compares it for equality |
| `python3 scripts/sync_agent_skills.py --check` | staged tree | now | 0, 42 Codex and 19 OpenCode files match |
| `python3 scripts/prose_check.py --staged` | staged tree | now | 0, 5 files |
| `python3 scripts/deviation_check.py` | staged tree | now | 0, 37 deviations |
| `gate guards`, `gate packages` | | not run, per the brief | |

## Defects

None.

## Smells

None.

## Nitpicks

- N1, `scripts/package_check.py` `_CARGO_REGISTRY`: the option-token run refuses "cargo - info" as prose, and it lets `cargo --config k=v publish` and `cargo -Z x publish` through. Neither text is in either document today. Limiting the match to one code span (`` `cargo[^`]*\b(?:publish|info)\b `` and the bare form only when unspaced) would avoid both.
- N2, the lifting instructions in both deferred blocks (`docs/RELEASE.md:87`, `.claude/commands/release.md:142`) list what the lifting story restores to `/release` and do not say that it must also remove the D-37 marker refusals in `package_check.py`. Since D3's fix, removing the blocks alone turns `gate packages` red. The comment at `_cargo_problems` says this, and the gate's message points at D-37, so a lifting story would find out at once.

## Not exercised

`gate guards` and `gate packages`, the build half of `package_check.py`, and any real npm call. The probes ran through the catalogue's `Invoke` objects in a scratch copy, not through the guard harness sandbox.
