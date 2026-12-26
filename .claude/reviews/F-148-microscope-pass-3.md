# F-148 review, pass 3

**Reviewed**: Staged tree `4896889b87ead17358bea19acc1f838c167a2736`.
**Author and reviewer**: Codex primary and independent reviewer `s70_review`.
**Result**: 1 defect, 0 smells, 0 nitpicks.

Rotation moved the marker with its acquired image, and an established
locator could rebind to a new volume generation. A saved point selected
while the volume renderer was unavailable could wait indefinitely for a
manual reselection because its first lookup returned before keeping a
selected destination binding.

The main Chromium run separately reproduced a pointer press reaching
window state retired during the worker reset. The next repair retains
the selected binding through its first draw and guards that pointer
entry while draw facts are unavailable.
