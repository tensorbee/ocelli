# F-203 remote source review, pass 1

**Reviewed**: working `examples/folder-viewer/src/page.html` snapshot SHA-256
`61aaa18516780040f53ab9cba775f3b4a24ba3fbc09d037efd606e90b7506cc6`,
after checkpoint `5205c8462ef299b31838ae6e29a08e7dba538f86`.
This bounded pass covers the local series-row caller and its source gate.
Other moving worker content is outside this result.
**Author / reviewer**: `/root/f203_remote_mpr` / independent
`/root/f242_mpeg2`. The reviewer made no product edits.
**Result**: 1 defect, 0 smells, 0 nitpicks in this bounded consumer path.

## Acceptance challenged

AC15's source ownership and retained controls after the first remote MPR
plane is shown. A reader clicks a local series row while that remote plane
owns the cell. The row must retain the remote source and name the existing
Show-local refusal. Eligible plane interactions remain separate actions.

The caller was the actual inline `button.addEventListener("click", ...)`
series-row callback, together with actual `remoteOwns`, `remoteLocalAction`
and `loadSeries` function bodies. The settled state has
`remoteDisplayTarget = null`, a displayed remote source and a shown remote
MPR plane. This state follows successful Display and remote MPR entry.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| Node 24.13.0 inline VM execution of the extracted production series-row callback and three provider functions | Page snapshot above, chosen local key, settled target and synthetic cell state | Now | 0, remote stack produced the named Show-local notice and no series lookup. Shown remote MPR produced no notice and no series lookup |
| Source trace of Display lifetime | `remoteDisplay`, owner admission and its `finally` | Now | A second Display is refused while an owner exists. The first Display clears its pending target before ordinary MPR interaction |

## Defects

### D1, local series selection silently stops at the unchanged loader guard

**Where**: `page.html`, the series-row click and double-click callbacks,
`remoteLocalAction`, and `loadSeries`'s initial `remoteOwns` guard.

**What**: the broadened interaction gate accepts a shown remote MPR cell,
but the downstream loader still returns immediately for every remotely
owned cell. A local series click therefore produces no source change and
no refusal. The same callback on a remote stack names the Show-local
requirement.

**Why it is wrong**: the approved F-203 S50 ownership design preserves the
remote source and its controls through MPR admission and return. Its volume
control extension does not replace the local-source refusal policy with a
silent no-op. `.claude/WORKFLOW.md` requires checking unchanged consumers
of shared policy providers, which is this composed caller path.

**Evidence**: the extracted production callback reported
`{ shown: false, localSeriesLookups: 0, notices: [Show-local notice] }` and
`{ shown: true, localSeriesLookups: 0, notices: [] }`. No fabricated pending
Display target was used in this reproduction. The author confirmed the
reachable path and owns the repair.

**Scope and regression**: local series-row click and double-click on a
shown remote MPR cell, with drag/drop reaching the same loader as another
consumer to inspect. The smallest regression executes the real loader
after the real source gate, verifies a named refusal with remote ownership
and the shown plane unchanged, then verifies a valid plane interaction.
The browser should click an actual local row after remote MPR publication
and follow it with a valid plane or window action.

## Smells

None in this bounded path.

## Nitpicks

None.

## Verified clean

The ordinary remote-stack branch still names the existing local-control
refusal. Display's owner admission and `finally` cleanup make the earlier
helper-only combination of shown MPR and a pending Display target
unestablished as a reachable state. That concern was retracted and is not
counted as a defect.

## Limitations and handoff

This is a reproduced caller-composition finding on a moving source, not
a whole-feature review or browser observation. No physical MPR draw,
geometry, source-switch race, cancellation, GPU path, pending budget,
complete acceptance inventory or verification profile was exercised here.
The author repairs D1 and adds its permanent real-loader and browser
controls. A fresh independent pass must inspect that repair and the frozen
final source before claiming a clean feature review. AC15 and AC26 remain
open independently of this bounded result.
