F-246 integration pass 2: 0 defects, 0 smells, 0 nitpicks.

Confirming pass on 148dee35, which answers the S1 and S2 findings in
.claude/reviews/F-246-integration-pass-1.md.

## S1, the mpr.mjs row

`observeInterpHide` in examples/folder-viewer/tests/browser/mpr.mjs commits
Linear on a stack cell and waits until the selector is visible. It then
enters Axial and asserts the selector is hidden, the select and the committed
mode are still Linear and no trial is standing. It returns to Stack and
asserts the selector is visible again with the committed Linear. Between the
mark taken after the commit and the Stack return, it asserts that no request
went to the `/preview` pathname. That is the path page.html:5411 and :5413
fetch.

Mutation: I removed `!mprCell(vp) &&` from `updateInterpControl` in
page.html:7415, rebuilt the release viewer and ran mpr.mjs. It went red with
`AssertionError: the interpolation selector hides on the MPR cell`, and
exited 1. Then I restored page.html with git checkout and rebuilt. The
unmutated run was green, and the row printed its F-246 line.

## S2, the docs

Each sentence below says the selector hides in an MPR mode because the volume
worker draws the plane, and that Stack shows it again with the committed
mode. updateInterpControl and the mutation run above show this is true.

- The three selector paragraphs: README.md near line 194, use.html:743 and
  the F-246 row at more.html:157.
- The MPR paragraphs: README.md near line 533 and more.html:361.

use.html has no MPR section, so its selector paragraph is the only place
there that can carry the sentence.

## Runs

- `npx vitest run examples/folder-viewer`: 11 files and 684 tests passed.
- `npm run lint`: clean.
- mpr.mjs on its own, bounded at 1500 s: exit 0 unmutated, and exit 1
  mutated as described above.
- `bin/ocelli.sh gate docs`: ALL GREEN.
- `python3 scripts/prose_check.py`: clean over 2194 files.

Every viewer I started was stopped by the suite's own PID stop. There is no
`target/` at the worktree root.
