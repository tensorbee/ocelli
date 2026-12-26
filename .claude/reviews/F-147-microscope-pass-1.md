# F-147 review, pass 1

**Reviewed**: Working implementation based on design commit `0266b920`.
**Author and reviewer**: Codex primary and independent reviewer `s70_review`.
**Result**: 7 defects, 1 smell, 0 nitpicks.

The review challenged AC1 through AC6 at the native route, live source
providers, browser layout, and standing case registration.

1. Local stack and volume placement claims could enter without binding to the browser's live series.
2. Same-size slide moves could retain an old job from the preceding placement.
3. The generic Pyramid source could not represent an unknown frame.
4. The browser committed the layout before the first volume draw succeeded.
5. A delayed layout response could restore an older focus.
6. Extracted page test contexts lacked the new scene dependencies.
7. The standing mixed-browser case had no separate registered witness.

The initial delayed test held the structural reply. It needed separate
delayed or refused work from both image providers. The review was
read-only and used the primary runner's observations for browser results.
