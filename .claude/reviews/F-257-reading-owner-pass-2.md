# F-257 reading cell ownership, independent review pass 2

**Reviewer** Codex, independent of the implementation.
**Reviewed tree** `272d5b22791edcd09e67348751c6c1059aaf991c`.
**Viewer page blob** `de60df1502811215c167889a6e01aefca3ae9cae`.
**Result** Pass. Zero open defects or maintainability findings in the reviewed
reading-cell ownership and F-260 composition.

The exact index matched the named tree. I reviewed the public MPR preset,
layout and Show local handlers alongside WADO receipt retirement, the
remote waveform fault path, and Checks job and report ownership. The LLD
describes the live-pair bound, scoped late-body retirement and per-owner
Checks cache. The earlier search behavior remains intact.

Six source probes first failed on the original tree
`bcf2aa863472fb7f710eb3e373360ed75dc88b5f` and passed on the reviewed
tree. They exercised Show local in the pending role and an unrelated
third cell, scoped WADO retirement, MPR isolation of another study and a
pending Display, same-cell waveform replacement faults, hidden Current
role reacquisition, and Checks reuse across Current, Prior, Current. The
Checks probe also confirmed cancellation on focus change and refusal to
reuse a report after its owner's decode generation changes.

Three further probes failed on the intermediate repair
`c91f20ab084ff86506ec968ad7bbf0fb920e5411` and passed on the reviewed
tree. The real layout handler retired a hidden Prior's pending WADO and
consumed its late validated receipt instead of restaging it after the
viewport reopened. The preset skipped both WADO-in-flight and
staged-but-untaken targets. With Current in the fourth cell and Prior in
the first, the preset issued its named refusal before changing layout or
painting either role. The permanent layout regression drives the real
page caller and checks that the late body is consumed, no new stage or
status is published, the provider is not globally cancelled, and the
unrelated Current keeps its owner and display.

The nine probes use functions and click handlers extracted from the
named trees, with synthetic viewports, workers and fetch replies. This
review did not launch a browser or GPU. The integrator's separate
Chromium run on the intermediate tree observed that Prior retained its
pixels and Headers under Current's MPR preset and that Current retained
its Checks report across the focus cycle.

Probe SHA-256
`2ab06547a80b9e6ef7e0c93047f42a5a2d104049cdf7a03b43aed249a941f8e8`.
Replay log SHA-256
`17bcff18a77fc56012d698dff8abe6ed4dbd9934e62d0a864dfaa8d1801ebdac`.
