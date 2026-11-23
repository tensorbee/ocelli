# F-241 native HTTP C3 review pass 1

Result: 1 defect, 0 smaller issues, 0 nitpicks.

Reviewer: Codex root. Author: Codex review_folder_route. Reviewed immutable tree0a7f8ad8d8d485d4bb221e988ddf0e0debf263cb against accepted C2 tree80c74550f66946dbba0c237cb43b9633d1fa17cf. Read the complete native upload, held owner, route/read/reply changes and adjacent source/permit/cache owners.

D1: commit_video_frame takes frame before its inflight charge. On the initial invalid-frame return, reverse parameter drop order releases the charge before dropping the still-owned frame. Reorder charge before frame or move them in a concrete owner with the frame field dropping first. Success already moves the frame into a local cache owner before the charge drops, but that does not establish the initial refusal path.

The author separately caught an ordinary-image census regression during pinned checks on this candidate. Those failed checks are retained as failed evidence and this tree is not accepted. The revised native-only read-ahead accounting and exact final tree require review and successful regression checks. No browser, GPU, full profile, benchmark, timing or process-memory acquisition was performed in this static review.
