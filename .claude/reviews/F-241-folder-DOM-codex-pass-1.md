# F-241 Folder DOM integration review pass 1

Result: 6 defects, 1 smaller issue, 0 nitpicks. Revision required.

Reviewer: Codex root. Author: Codex review_folder_route. Reviewed frozen
696a2822b9e15947b8febd48262540190fc3b401 over accepted7b8b. The complete
four-path diff includes the page, actual-inline-function CPU controls,
narrow Node declarations and the private client's strict served closure.
Author evidence records38 CPU controls,11 scoped checks and three intended
negative controls, all passing after exact restoration. These establish the
stated CPU/source scope and do not establish actual browser composition.

## D1, stream facts inherit the conformance findings container's hidden state

The new facts paragraph is nested inside checks-wrap. paintChecks hides that
parent for pending, unread or zero-finding reports. openHeaders unhiding the
paragraph cannot override its hidden ancestor. Place source facts outside
that independently hidden container and cover its actual markup relationship.

## D2, the inspector omits the applied default matrix and range

A missing colour description produces no matrix/range sentence. Code2 shows
only the unspecified numeric signal, without naming the selected BT.601
fallback. AC9 requires the applied matrix, range and origins, including absent
and unspecified descriptions. Name the existing provider's BT.601 or BT.709
selection and explicit PS3.3 default, preserving the actual signal facts.
Do not introduce another colour conversion algorithm.

## D3, stale consumers can abandon a response before acquiring its reader

videoConsumer checks its identity after client.request returns headers, then
throws without cancelling the returned body when identity changed. askMeasure
has a corresponding early return. A different cell replacing the FileId or a
deleted mark need not abort this consumer's still-live signal. Explicitly
cancel every response abandoned before reading. Also cancel a deleted or
replaced note's already-reading request through its existing owned controller.
Test cancellation itself with a live signal, not only result non-adoption.

## D4, the named MPEG-2 refusal loses F-242

The Folder sentence reports unavailable but omits the F-242 name required by
AC5. Preserve the specified named unsupported sentence through the page.

## D5, recovery failure can enter the repair branch twice

The author found and the reviewer confirmed that a410 result invokes recovery
inside try. If that recovery itself throws410, catch invokes recovery again
under the same attempt. Bound one repair explicitly and cover failure during
repair, rather than only the successful replacement path.

## D6, live window painting bypasses frame adoption consumers

A pending navigation may retain paintedA while currentImage namesB. A live
window trial can be the first successful B paint. scheduleLive calls drawGrey
directly, setting paintedImage/FileB without applyGrey's changed-image readout,
selection, reference and label updates. A later normal adoption sees B already
painted and cannot perform the missing A-to-B cleanup. Use the shared actual
adoption path while preserving live zoom and draft behavior. Test A ownership
before the draw and B labels/readout ownership only after the successful draw.

## S1, unavailable placeholders are displayed as actual image counts

The selectable placeholder for an unprepared video is presented as one image
by renderSeries/status even though its stream sample count is unknown. Retain
selection if needed, but name unavailable video/count unknown and do not add
that placeholder to the actual sample count. Raw DICOM declarations remain
separate diagnostics.

The author is implementing a new revision. Revised checks and intended
old-source failures remain pending acceptance. No canonical product integration,
actual worker/browser, GPU or performance acquisition is claimed here.
