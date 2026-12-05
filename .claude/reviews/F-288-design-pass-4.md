# F-288 design review, pass 4

- File: `.claude/plans/F-288-design.md` (571 lines)
- sha256: `3def5cd2f77cb285229650825ce146d836d45a0ce479f75089bfc17b060c57d4` (shasum -a 256)
- Prior pass: `.claude/reviews/F-288-design-pass-3.md` (1 defect P1, 1 nitpick P2)
- Fix round text: `git diff HEAD -- .claude/plans/F-288-design.md`
- Branch: sprint/s49, read only. No repository file was edited and nothing was built.
- Reference: `tools/oracle/node_modules/@cornerstonejs/metadata` 5.8.2

## How the changed sentences were checked

`builders.mjs` and `run.mjs` were copied from `rev-d288c`. The `waveform` body in `builders.mjs` was diffed against `waveform-refusals.mjs` lines 15 to 57 at HEAD and is identical, and the composer differs only by the `timeSkew` option. `run.mjs` was extended with a deep diff of the two NATURALIZED datasets and a re-read of R0 after R11 was added under a second id. It ran under Node against the pinned metadata package after `registerDefaultProviders()`.

| Check | Observed |
|-------|----------|
| Composer with no variation against `waveform(0, 'Base', {})` | `Buffer.equals` true, 3854 bytes |
| R11 bytes | 3890, 36 more, three inserted 12-byte (003A,0214) elements plus six grown length fields (390, 398, 444, 452, 574, 696) |
| NATURALIZED R0 to R11 deep diff | exactly three paths, `ChannelDefinitionSequence` items 0, 1 and 2 `ChannelTimeSkew: undefined -> 0.1`. Nothing else differs, bulk included |
| ECG module, bulk, CALIBRATION | R11 equal to R0, `isEcgInstance` true for both |
| Store keying | `metaData.js` lines 100 to 102 route the add to the typed provider, `cacheData.js` lines 5 to 11 and 42 to 43 hold a `Map` per type keyed by `query`, the image id. R0 and R11 both carry SOP Instance UID `2.25.2656000` and R0 still reads no skew after R11 is added under its own id |
| Line 229 citation | `waveform-refusals.mjs` line 33 is `const uid = '2.25.265600' + index`, the SOP Instance UID, so index 0 gives R0, R3b and R11 the same UID |
| Lines 159 to 161 citations | `longEl` exported at `viewer_work.mjs` line 198, used at `waveform-refusals.mjs` lines 34 and 52 |

## Pass 3 disposition

| Pass 3 | Severity | Disposition | Evidence |
|--------|----------|-------------|----------|
| P1 R11 isolation assertion | Defect | Closed | Step 3 (lines 341 to 345) now asserts the composer equality and that R11 naturalises to R0's dataset except `ChannelTimeSkew` 0.1 on the three channel items, which the deep diff confirms exactly. Lines 162 to 165, 215, 276 to 278 and 569 to 571 now say "built by the composer that reproduces R0 byte for byte, with only the time skew option added" (or each record's own option) |
| P2 distinct UIDs | Nitpick | Closed | Line 229 now says the driver gives distinct image ids, the store keys by image id, and R3b and R11 share R0's SOP Instance UID. All three true by source and execution |

## New findings

### Q1 Nitpick. AC10 still calls R11 "R0's bytes plus" the skew

Plan line 303, AC10: "R11 (R0's bytes plus a nonzero Channel Time Skew, (003A,0214) = `'0.1'` seconds ... on every channel item)". This is the last sentence that describes R11 as R0's bytes with the skew added. At the byte level it is false: R11 is R0 plus three inserted elements and six enclosing length fields each grown, so a reader taking AC10 literally could build R11 by splicing R0 and keep stale lengths, which pass 3 P1 named as a malformed record. The expectation AC10 depends on is right and step 3 states the check correctly, so this is wording only.

Fix: replace "R0's bytes plus a nonzero Channel Time Skew" with "built by the composer that reproduces R0 byte for byte, with only a nonzero Channel Time Skew added".

## Verified as stated

- The composer equality and R11's naturalised difference, by execution.
- The metadata store keys by image id, by source and execution.
- R3b and R11 share R0's SOP Instance UID, by line 33 and execution.
- The `longEl` re-export citations at lines 159 to 161.
- Lines 318 to 320 and 421 say R3b and R11 are composed from the exported helpers and make no byte claim.

## Counts

Defects 0, Smells 0, Nitpicks 1. Pass 3: 2 closed, 0 reopened.

## Verdict

Ready. Both pass 3 findings are closed and every new sentence about how R3b and R11 are built, and the metadata registry row, is true against the pinned package. Q1 is a one-phrase wording fix in AC10 that the lead may apply without another pass.
