# F-283 slice A2, review pass 5

Fix round 19fdcb1b on f5b454e1, on 9275844b, on 6fad1947, on a6142e81, on
bdc33f60, worktree `ocelli-wt/f283b`. I reviewed `git show HEAD`, 6 files,
against pass 4 in full. I then looked for every other place a cell's remote
ownership changes, and read the whole slice, `git diff bdc33f60..HEAD`, 18
files, for anything new. I read page.html by grep and bounded ranges only.

## Pass 4 findings

| Pass 4 | State | Evidence |
|--------|-------|----------|
| D1, a cell going remote through the real UI leaves its cut and grid drawn | Closed | `showRemoteFrame` now calls `scheduleLink()` when `activating`, after `vp.remoteDisplayed = true` (page.html 3979-3986), so `linkRequest` records the `remote` exclusion and its sweep runs. `remoteRelease` calls `scheduleLink()` once after its loop over released cells (2263-2268). The new `remoteToggleReschedules` row drives the real UI only: it clicks `#toggle-sliceinter`, `#toggle-overlaygrid`, cell 1, `#source-dicomweb`, the study, series and instance rows, `#remote-display` and `#remote-local`, and it never sets `remoteDisplayed` or calls `scheduleLink` itself. Its waits are soft, so a stale line is reported by `problems()` and not hidden behind a timeout. |
| S1, the one-cell row cannot fail on the settle half | Closed | The row now opens three cells with the parallel series 3 in cell 2 and asserts that cell 0's note names "Cell 2" and "parallel" before the 1 by 1 layout. |
| N1, an unmapped token loses its reason, and the token list is hand written | Closed | `linkReasonWords` now returns `"Cell N draws no line: " + (words \|\| reason) + "."` (page.html 13872-13875). The vitest row is retitled "names an unmapped token in the note" and asserts `Cell 3 draws no line: some-future-reason.` The new Rust pin `the_page_sentences_every_reason_token_the_link_process_emits` (tests/preview.rs) reads the keys from the served page and the tokens from `include_str!("../src/link.rs")`, from every `refused("...")` literal and every `=> "..."` arm of `reason_of`. It checks both directions and the page's own `remote` and `mpr`. |

## Mutations

Each was applied alone and restored with `git checkout`.

| Mutation | Result |
|----------|--------|
| `if (activating) scheduleLink();` removed from `showRemoteFrame` | Red. view-tools.mjs exit 1: "D1: after cell 1 went remote-displayed cell 0 keeps cut 1 and grid 4 drawn from cell 1's local image, not none", and the notice row does not name cell 1. |
| `scheduleLink();` removed from `remoteRelease` | Red. exit 1: "D1: after Show local cell 0 holds cut 0 and grid 0, not cell 1's cut and grid drawn again", and the note still reads the remote sentence. The released cell 1 is the outlined one, so `showIndex` ran on it, and it still did not reschedule. |
| Only `settleLinkNotes([])` removed from the `!linkWanted()` branch | Red. exit 1: "D1: after the one-cell layout cell 0's notice does not settle to nothing stale: {"hidden":false,"words":"Cell 2 draws no line: the planes are parallel."}" |
| `refused("degenerate")` in link.rs `answer` changed to `refused("off-plane")` | Red. The pin fails with "the link process can emit off-plane, and the page writes it no sentence". |
| `reason_of`'s `=> "parallel"` changed to `=> "parallel-planes"` | Red. The pin fails with "the link process can emit parallel-planes, and the page writes it no sentence". |
| The `linkReasonWords` fallback reverted to `"Cell N draws no line."` | Red. The vitest row fails with "expected 'Cell 3 draws no line.' to be 'Cell 3 draws no line: some-future-rea…'". |

## Verified clean

- **Every remote ownership change.** `remoteDisplayed` is set true in one
  place, `showRemoteFrame` (3979), and false in one place, `remoteRelease`
  (2255). Both now schedule. The other paths reach one of the two:
  - A remote frame replaced by another cannot happen. `remoteDisplay`
    refuses while `remoteOwner` holds, with "Show local before displaying
    another remote instance." (2667-2673), and the Display button is
    disabled while an owner holds (`remoteSyncActions`, 2541).
  - The republish paths, the settle reply (3931), the waveform view
    (3233) and the waveform resize (3321), call `showRemoteFrame` with the
    flag already set. `activating` is false there, so they do not
    reschedule, and ownership did not change.
  - A poisoned pair, a folder or synthetic open, Show local, page restore
    and `remoteLocalAction` all go through `remoteRelease`.
    `remoteFailOwner` on a displayed owner keeps `remoteDisplayed` and the
    exclusion with it.
  - The remote cell becoming active or inactive goes through `setActive`,
    which calls `scheduleLink()` (13341). `linkRequest` omits the `ref`
    source while the outlined cell is remote-owned.
  
  I found no ownership change that leaves a stale line. The remote cell's
  own cut and grid nodes, when it holds a toggle, stay under the opaque
  `.remote-wrap` (z-index 4) and are swept or redrawn by the schedule on
  release.
- **The release schedule on non-remote paths.** `remoteRelease` also runs
  on folder, synthetic and pageshow opens when no cell was remote, so it
  now schedules there too. With no toggle and one cell the schedule clears.
  Otherwise the request is built from the state at the microtask. The reply
  is applied only after `applyLink`'s load token, view index and displayed
  image re-checks, and the open's own schedule follows. No stale draw.
- **The Rust pin's reach.** It sees the two ways link.rs writes a reason
  today. A reason written any other way, for example through a named
  constant or a direct `Answer { reason: ... }` literal, would not be read.
  `reason_of` matches `LinkError` exhaustively, so a new error variant
  cannot compile without an arm that the pin does read. The test's comment
  names its scope as "a new refused literal or reason_of arm".
- **Slice read** (`git diff bdc33f60..HEAD`). `linkRequest` records
  `remote` and `mpr` exclusions, sweeps cut nodes by kept source cell and
  grid nodes by kept image, and skips remote targets. `applyLink` draws
  each kind only where its toggle holds, after the re-checks.
  `recordLinkReason` drops an empty reason, so the new fallback never
  writes "draws no line: .". `clearLinkGeometry` and `clearImageLines`
  skip remote cells, as `clearLine` does. I found no new drawn-line defect.
- **README.md, use.html and more.html.** These are true. The remote
  exclusion sentence in README.md and more.html, "a source the page never
  sends: a cell a remote frame owns", now holds on the real-UI path, as the
  new row shows. The use.html waveform refusal list and the more.html
  parity row are unchanged since pass 4 and still true.
- **Duplicate top-level declaration scan.** I ran the parse-based
  `dupscan.mjs` from the canonical checkout. It printed no duplicates
  (exit 0).
- **Runs**, with `CARGO_TARGET_DIR=ocelli-wt/target-f283b`, on the
  restored tree:
  - `cargo test -p ocelli-folder-viewer`: 598 passed, 0 failed.
  - `cargo clippy -p ocelli-folder-viewer --all-targets -- -D warnings`:
    clean.
  - `npm run lint`: 0. `npm run typecheck`: 0.
  - `npx vitest run examples/folder-viewer`: 550 passed, 8 files.
  - `view-tools.mjs`: exit 0. `link.mjs`: exit 0.
  - `bin/ocelli.sh gate viewer-browser`: ALL GREEN.
  - `bin/ocelli.sh gate docs`: ALL GREEN.
  - `python3 scripts/prose_check.py`: OK, 2061 files.
  - git status is as found apart from this report.

F-283 slice A2, pass 5: 0 defects, 0 smells, 0 nitpicks.

Verdict: clean. Pass 4's D1, S1 and N1 are closed, each new pin turns red under its revert, and no other remote ownership change leaves a stale line.
