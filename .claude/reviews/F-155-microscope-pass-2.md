# F-155 review, pass 2

**Reviewed**: Staged tree `eba0a420a24c4343cf3fa32a7f05d3f3bf59f232`.
**Author / reviewer**: Codex primary and independent Codex reviewer `s70_review`.
**Result**: 0 defects, 0 smells, 0 nitpicks.

## Acceptance challenged

AC1 through AC6. Separate and conflicting text edits in two windows
in one room, the no-echo count, a delayed put after Remove,
cancellation of the stale text editor, opting out and back in, source
replacement, a private mark edited after opt-in, and Undo after another
window edited the shared mark.

## Evidence

| Command or case | Source and input identity | Executed | Exit and observation |
|-----------------|---------------------------|----------|----------------------|
| `node examples/folder-viewer/tests/browser/displays.mjs` | Chromium 151.0.7922.34 with virtual displays, synthetic local stack, built viewer and presentation Wasm | Author replay checked by independent reviewer | 0, linked work and both former failures exercised |
| Save, Load document and edit | One private text mark alongside three visible shared marks | Same browser run | The report exports one group. The other window imports it, edits it locally and sends no annotation operation. |
| Retire offscreen source and deliver held mark | Same browser run, real file-retirement entry | Same browser run | The receiver stores no replica record for that operation. |
| `bin/ocelli.sh test ocelli-viewport` | Native shared annotation cases | Author executed | 0, independent registers, ordering, removal and malformed records |

## Verified clean

Save's empty check, SR entries, report attribution and study dirty
tracking operate on private edits. Admission checks both open files and
changed files before replica mutation. The review traced these checks
from their public controls and the incoming channel to history and the
shared overlay.

## Limitations

The feature browser evidence is from the local grayscale CPU stack path.
The reducer is independent of the rendering engine. Whole-sprint
verification and review follow the feature commit.
