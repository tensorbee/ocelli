# F-241 private Folder page client review pass 1

Result: 1 defect, 0 smaller issues, 0 nitpicks. Revision required.

Reviewer: Codex root. Author: Codex implement_plane_provider. Source review
began at9b8a924976ef88c25edff7026e4c896612a25a9a over accepted99a1.
The subsequent df8b production bridge changes only initialization spelling,
and61a6 strengthens one timeout assertion. Neither closes the finding below.
Source, implementation checks and final browser evidence remain distinct.

## D1, local reservation cancels native revocation before replacement admission

The client starts release2 for the old native want1. Its response may still
be pending. A replacement local reservation3 then aborts release2 before
folderRetarget or the new native want succeeds. If retarget refuses, the
replacement want is never sent, yet the sole native revocation request was
cancelled. Browser cancellation does not establish native revocation. This
contradicts the approved source-replacement ownership contract.

Keep independently owned native revocation alive until a qualified higher
native want or release acknowledgement establishes replacement authority.
Bound pending release work explicitly, and report busy rather than admitting
new native authority beyond that bound. A local queued intent is insufficient
reason to cancel a revoker. Late old acknowledgements must remain harmless to
newer local reservations.

The regression must hold release2, attempt a replacement whose retarget fails
before native want admission, and prove release2 remains live and may complete.
Also exercise repeated release/replacement attempts against the chosen bound.
The author agrees with the defect and is implementing the repair. Final
source checks and semantic negative/restoration evidence are pending.

The review also challenged readout410 during a pending foreground render.
The DOM draft initially allowed generic source repost for that auxiliary
consumer. Its separate author confirmed the path and is limiting explicit
repost to render/trial, with subordinate consumers reporting unavailable.
That is a separate DOM remediation and is not an additional client defect.
