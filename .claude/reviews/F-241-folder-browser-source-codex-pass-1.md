# F-241 Folder browser harness source review pass 1

Result:3 defects,1 smaller issue,0 nitpicks. Revision required.

Reviewer: Codex root. Author: Codex folder_browser_harness. Initial frozen source df9591f8c523f97c66ccfa0e93527c9402de115b over07ea was inspected during authoring. Final runtime acceptance is separate from this source challenge.

D1: the real copyTo hold discarded its original resolved PlaneLayout array. Releasing with undefined changes the producer result and can fail for a layout error instead of stale ownership. Preserve and return the exact original array after release, with a CPU control executing the actual wrapper source.

D2: the single-pixel ROI used library index-space corners as page image coordinates. ImagePoint.to_index subtracts0.5. Use page corners56,24 to57,25 for native pixel56,24, and preserve the actual page tool-name to native-token translation. The reviewer's suggestion to replace page rect with rectangle was withdrawn after following postMeasure's MEASURE_SHAPE translation. It was not a product finding.

D3: a browser.close rejection skipped the remaining owned server, report and scratch cleanup. Attempt all cleanup independently, retain a prior primary error and fail an otherwise green run when cleanup fails. Inject a failed browser close and prove remaining cleanup/report execution.

S1: releasing the held old copy immediately after a newer page intent did not prove the worker had accepted the successor. Wait for the same owned worker's successful retarget reply, with exact command id and full tuple, before releasing the old copy. Do not wait for a new complete frame that could itself need the held copy released.

The revised source and exact semantic controls remain subject to final independent review.
