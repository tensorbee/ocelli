# F-254 AC11 review, pass 2 companion

**Reviewed**: `04ea7725c559d21e6e7ee3a236a1e630d71354df`
**Author / reviewer**: Codex workers mac203 and mac259, independent reviewer Codex sprint coordinator
**Result**: 0 defects, 0 smells, 0 nitpicks in the AC11 changed-file scope

Reviewed the AC11 source at 04ea7725 and confirmed its page and browser
fixture are byte-identical on combined worker b3efabde. The actual
markChanged path retires the native file id, then removes the exact
fusion ownership using the captured series records. A still-current
base or linked front gets its own worker cell release. A detached front
cancels its independent claim. The matching pair release runs before
bumping the cell generation. A replaced owner does not get a stale
release, and subsequent replies lose the page's pair identity.

Hidden-layout transitions already release the affected fusion pair.
Trap and disposal remove held pairs, and a published remote owner has
no local file membership. Prior unrelated peers remain outside the
matching source path. Changed local members cannot re-enter a new pair.

Both direct actual Chromium device arms exited 0. Each detected a
changed generated file, observed the exact native forget and fusion
release, restored the acquired source and kept the unrelated peer
bitmap. The source controls cover pending detached claims and replaced
local generations. This clears the prior per-file ownership finding
for the scoped product delta. The combined feature profile, entire
registered browser chain and sprint union remain separate evidence.
