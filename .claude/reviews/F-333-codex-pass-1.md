# F-333 independent review, pass 1

**Reviewed**: staged tree `9415e91a92b30aa1ec10f88851a867097cb6eda1` against `72f9c2f6`.
**Reviewer**: Independent Codex reviewer.
**Result**: 3 defects, 1 smell, 0 nitpicks.

D1. An axis input could preserve the other coordinate from an unpainted request.
D2. A failed preview could make a repeated rail selection look like a duplicate.
D3. The remembered series position recorded requests before their first paint.
S1. The browser refusal case changed Time with playback stopped. An awaited
cine step and a cross-axis jump needed real-browser coverage.
