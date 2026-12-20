# F-332 review, pass 7

**Reviewed**: staged tree `44d3bb51b16c2ecacb54bae9df43947a1733c0c0` after DeepSeek pass 6.
**Author / reviewer**: DeepSeek via OpenCode authored the repair. Codex independently reviewed its behavior and the wider consumer tests.
**Result**: 2 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

AC5 and AC6 with an active timing button, the actual viewer in Chrome Stable 159.0.8154.112, and unchanged waveform and remote harnesses.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|---|---|---|---|
| `node check.mjs` | Same isolated release viewer observer as pass 5 plus ArrowRight with and without focus | Now | 0. Space selected custom without playing. Focused ArrowRight stayed at 0. After blur ArrowRight advanced to 1 |
| `node_modules/.bin/vitest run page-playback.test.ts` | Isolated staged copies | Now | 0, 25 passed. Removing the guard failed one with exit 1. Restored 25 passed |
| `npx vitest run page-remote page-waveform page-playback` | Working tree matching index, Node 24 | Now | 1, 184 failed of 300. See local S55-codex-7.log |

## Defects

### D1, Missing dependencies in adjacent suites

**Where**: page.html showRemoteFrame near 5419 and onKey near 16942, page-remote.test.ts and page-waveform.test.ts.
**What**: The extracted page in the existing harnesses does not supply the new dependencies. The run includes repeated syncCineLine reference errors and false state assertions.
**Why it is wrong**: AC6 and the feature profile require the unchanged consumers to work.
**Evidence**: The three-suite run above. The exact causes of the secondary assertions need confirmation after fixing the missing dependency.
**Scope and regression**: Wire the actual dependencies or meaningful test doubles and run the full TS suite. Do not disable existing assertions.

### D2, Global navigation suppressed on the timing buttons

**Where**: page.html onKey and timingButtonTarget.
**What**: The guard intercepts all keys before Escape or navigation. Selecting a mode leaves focus on the button and prevents the normal next-image shortcut.
**Why it is wrong**: Only native activation keys need isolation. Preserve the existing navigation outside inputs that own those keys.
**Evidence**: Focused and unfocused ArrowRight in the same viewer above.
**Scope and regression**: Restrict the guard to activation keys and test focused ArrowRight stepping once, preserving native Space and Enter.

## Smells

None.

## Nitpicks

None.

## Verified clean

Pass 5 activation and actual scrubber interaction findings are closed. I observed image 6 and image 3 by pointer in Image and Compare respectively, both painted, and End reached image 8 in both.

## Limitations and handoff

DeepSeek owns the repair and broad regression run. The equipped gate is outstanding.
