# F-306 review, implementation, pass 2

**Reviewed**: the staged change set in `/data/projects/ocelli-f306` (branch `work/f-306-claude`) against HEAD `e087b1ab`, staged tree `9b34533cde82d6260c779af1112ab75698ff50ee`, 14 files. The migration target was read at `/data/projects/dicom-tools/frontend`, HEAD `a885d19a`, and its vendored bundles at `/data/projects/dicom-tools/src/dicom_tools/viewer/static/vendor/`. Every mutation ran on copies under the reviewer scratch directory `review-F-306-p2/`. No tracked file and no index entry was written apart from this record.
**Author / reviewer**: author is the F-306 implementer agent. Reviewer is an independent Claude Opus 5.5 subagent that wrote none of the code, the plan or the guide, and did not write pass 1.
**Result**: 1 defect, 2 smells, 0 nitpicks

Known and accepted, not counted: the five `<!-- pending:` placeholders (four for F-304, one for F-301 AC24), the census's exit 1 on them without `--allow-pending`, and the `packages` arm passing `--allow-pending` until they are filled.

## Commands run

| Command | Result |
|---------|--------|
| `python3 scripts/guide_census.py` | exit 1, the five placeholders and nothing else |
| `python3 scripts/guide_census.py --allow-pending` | exit 0, 31 names, 31 rows, 59 checked names, 5 placeholders allowed |
| same with `--target /data/projects/dicom-tools/frontend` | exit 0, target at the recorded HEAD, 146 non-test sources |
| `python3 -B -m unittest scripts/tests/test_guide_census.py` | 33 OK |
| `python3 scripts/prose_check.py` | exit 0 |
| `npx eslint scripts/guide_census_ts.mjs` | exit 0 |
| `guard_census.py` and `--check-runbook`, `.venv/bin` on PATH | exit 0 both |
| `guard_probe.py --only guide-census.<id>` for each of the four probes | each red for its declared reason, each control green |
| `bin/ocelli.sh gate packages` | exit 0, ALL GREEN, the census line printed with 5 placeholders allowed |

## Pass 1 findings

| Pass 1 | Status |
|--------|--------|
| D1, LUT differences | Closed. Five-row table, checked row by row below. The default-window section now qualifies "equals the legacy loader's window" by "without a Modality LUT Sequence" and cites the AC2 fixture |
| D2, `_cb` token | Closed. C12, "Multi-frame files by URL" and the purge section all say the token is dropped, `entryFor` drops it, and the replacement is named: `release()`, `releaseBodies()` and `fetch: { cache: "no-store" }`, which is `StackWorkerOptions.fetch` of type `StackFetchOptions` with `cache?: RequestCache` in `dist/stack-workers.d.ts:88,133` |
| S1, placeholders | Partly closed. The census refuses them, but nothing on the release path runs it without the flag (D1 below), and the match is bypassed by case and spacing (S1 below) |
| S2, Ocelli cells | Partly closed. Receiver members and bare capitalised spans are checked, other forms are not (S2 below) |
| N1 | Closed. "The incumbent" no longer appears in the guide's prose, and `:18-22` names cornerstone-core 2.6.1's output as the port's reference |
| N2 | Closed. `:39-42` qualifies the `--target` claim for `any` and globals outside the five types |
| N3 | Closed in the plan's Implementation notes |

## The LUT table against both codebases

Legacy expressions read in the vendored `cornerstone-2.6.1.min.js` (core) and `cornerstoneWADOImageLoader-4.1.5/cornerstoneWADOImageLoader.min.js` (loader). Ocelli read in `crates/ocelli-pixel/src/lut.rs`, `crates/ocelli-render/src/colour.rs` and `crates/ocelli-wasm/tests/remote_display.rs`.

1. **Modality LUT index.** Core `wt`: `e<n.firstValueMapped?a:o<=e?i:n.lut[e]`, no subtraction. Ocelli `LutDescriptor::lookup_index` (`lut.rs:185-188`) is a partition point over inputs counted from the first mapped value, at or below. PS3.3 C.11.1.1.1 is the descriptor's first-mapped value, as the repository's own fixtures cite it. Accurate.
2. **Rounding before a VOI LUT.** Core `Et`: `m=Boolean(e.slope%1)||Boolean(e.intercept%1)` passed to `xt`, which reads `a.lut[Math.round(e)-a.firstValueMapped]` when set. Ocelli has no rounding, the same `lookup_index`. Accurate.
3. **Default window with a Modality LUT.** Loader: `A.modalityLUT=...` is set, then `C=A.maxPixelValue*A.slope+A.intercept`, with `slope:y.rescaleSlope?y.rescaleSlope:1` and `intercept:...:0`, so with the sequence and no rescale (PS3.3 C.11.1 makes them exclusive) the window spans the stored extremes. Accurate.
4. **XA and Enhanced XRF.** Loader: `y.modalityLUTSequence&&...&&me(b.sopClassUID)&&(A.modalityLUT=...)` with `function me(e){return"1.2.840.10008.5.1.4.1.1.12.1"!==e&&"1.2.840.10008.5.1.4.1.1.12.2.1"!==e}`. The two UIDs are X-Ray Angiographic and Enhanced XRF Image Storage. No SOP class test exists in `crates/` for either UID. The guide states it accurately. Pixel correctness is out of this pass's scope by the lead's instruction.
5. **VOI LUT output.** Core `xt`: `o=Math.max.apply(Math,bt(a.lut)).toString(2).length-8` then `>>o`, the bit length of the largest entry less 8. Ocelli `voi_lut_display_byte_value` (`colour.rs:488-497`) scales by `255 / declared_max`, and the AC7 fixture (`remote_display.rs:493-507`) asserts `0, 4, 8, 16` for `[0, 1024, 2048, 4095]`, with the legacy `0, 64, 128, 255` in its comment. Accurate.

## Findings

### D1. Defect. The plan says release and sprint close run the census without `--allow-pending`, and nothing does

**Where**: `.claude/plans/F-306-design.md:264`, and the `--allow-pending` help text at `scripts/guide_census.py:317-319`.
**Trigger**: F-304 lands, the placeholders are left unfilled, and `/close-sprint` or `/release` runs.
**Expected**: per the note, "Release (`/release`) and sprint close (`/close-sprint`) run `python3 scripts/guide_census.py` without the flag, so a guide that still carries a placeholder cannot ship".
**Actual**: the only invocation in the tree is `bin/ocelli.sh:733`, which passes `--allow-pending`. `.claude/commands/release.md:28` runs `gate --all` and `.claude/commands/close-sprint.md:27` runs `gate --sprint`, and both reach the census only through that arm. A grep of `.claude/commands`, `.agents/skills`, `docs/RELEASE.md`, `scripts/` and `bin/` finds no flagless call. So the placeholder refusal never runs on any path, and the plan records a gate that does not exist, which is the condition the lead set for accepting the placeholders.
**Contract violated**: the stated condition for accepting the placeholders, pass 1's S1, and the microscope rule that prose claiming a check must match the check.
**Smallest regression**: add the flagless run to the release and close-sprint steps (or a `--release` arm they invoke), or correct the note and the help text to say no path refuses yet and name the step that will. A check: `grep -n 'guide_census.py' .claude/commands/release.md` returns a line without `--allow-pending`.

### S1. Smell. The placeholder refusal is bypassed by case, spacing, or by keeping only the visible paragraph

**Where**: `scripts/guide_census.py:52`, `PENDING = re.compile(r"<!-- pending: ([^.\n]*)")`.
**Trigger**: each on a scratch copy of the guide, run through `--guide` without `--allow-pending`: `<!-- Pending:`, `<!--  pending:` (two spaces), `<!--pending:`, `<!-- pending:F-304` (no space after the colon), and the comment removed or retitled while the bold `**Pending F-304 AC10.**` paragraph stays.
**Expected**: exit 1 for each. The rendered page shows the bold "Pending" paragraph, so that is what must not ship.
**Actual**: exit 0 for all five.
**Contract violated**: the S1 closure the plan records, AC4.
**Smallest regression**: `re.compile(r"<!--\s*pending\s*:\s*([^.\n]*)", re.I)` and a second refusal of a line starting `**Pending`, each with a unit test using the variants above.

### S2. Smell. The Ocelli-cell check misses several forms the call map uses, so an invented name passes

**Where**: `scripts/guide_census.py:168-184` (`cell_names`), against the claim at `docs/guides/legacy-cornerstone.md:31-33` and the plan's note at `:266`, "checks every API name an Ocelli cell cites".
**Trigger**: on scratch copies, each run with `--allow-pending`:

| Mutation | Result |
|----------|--------|
| C15 `view.show`/`view.setDisplay` to `view.display`/`view.setViewport` | exit 1, refused |
| C5 `frameBudgetBytes` to `frameBudgetByte` | exit 1, refused |
| C5 `frameBudgetBytes` to `decodeWorkers`, a field of a type the row does not cite | exit 1, refused |
| F1 `ptWindow: INCUMBENT_PET_WINDOW` to `petWindow: INCUMBENT_PT_WINDOW` | exit 0 |
| C18 `view.defaultWindow()` to `StackView.defaultWin()`, `view.facts.window` to `view.facts.windw` | exit 0 |
| C6 `{ modules, decodeWorkers }` to `{ modules, decodeThreads }` | exit 0 |
| C5 `frameBudgetBytes` to lower-case `framebudget` | exit 0 |
| F4 `view.facts.kind` to `view.facts.colour` | exit 0 |
| F5 `facts.window.source` to `facts.window.origin` | exit 0 |
| C12 `fetch: { cache: "no-store" }` to `fetchOptions: { cacheMode: ... }` | exit 0 |

**Expected**: refused, as the guide says.
**Actual**: only `view|pool|display|map.member` (first member only) and a span that is wholly one capitalised identifier are checked. A `Type.member` span, a second member in a chain, another receiver such as `facts`, an object-literal key, and a lower-case identifier are not. The option-field allowance itself is sound: it admits only a member of a type the same row's checked column cites, and `decodeWorkers` in C5 was refused. Every name the current cells use is real (checked against `dist`), so this is a latent hole and not a wrong guide today.
**Contract violated**: AC2 and the guide's own description of the census.
**Smallest regression**: check `Type.member` spans against `exports`, follow chains through the declared member types or refuse a chain the receivers do not cover, and check object-literal keys and lower-case identifiers through the same owner allowance. Or narrow `:31-33` and the plan note to the forms checked. Each row of the table above is the test.

## The new guard probes go red for their declared reason

`guard_probe.py --only` on each of the four probes reports red, control green. Each was also run against a mutated copy of `guide_census.py` in scratch, with the snippet's own `scripts/` path:

| Mutation of the copy | Probe that went green, so would be caught |
|----------------------|-------------------------------------------|
| `PENDING` pattern changed to `pendingX:` | `pending-placeholder`, the others stay red |
| the `RECEIVED.findall` loop emptied | `ocelli-cell-rename`, the others stay red |
| the "no row in the call map" append removed | `missing-row`, the others stay red |

The `unexported-name` probe was not separately mutated, pass 1 covered it.

## Not exercised

- The pixel correctness of row 4, investigated separately by the lead's instruction.
- AC4, AC7 and AC8's F-304 halves and AC9's cine figure, pending by agreement.
- The `--target` run at any HEAD other than `a885d19a`.
- A visual draw of any mapping. The guide implements no arithmetic of its own.
