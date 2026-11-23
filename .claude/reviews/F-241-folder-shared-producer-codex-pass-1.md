# F-241 Folder shared producer D1 review pass 1

Result: 1 defect, 0 smaller issues, 0 nitpicks.

Reviewer: Codex root. Author: Codex implement_plane_provider. Reviewed immutable tree8bfba080e54684b86b04662147c50028817b034e against accepted source uniona035acb36b4e5d1f255628a8f9842e2e588c7b53, both changed paths and adjacent existing show/open/copy/wait owners. Author native and wasm compilation evidence is separate from this static review.

D1: The new destination check changes the existing Library video_show refusal when VIDEO is absent. Previously the existing plan lookup returned Decoder9 with the static source-not-open sentence before any decode. The new matches_destination !=Some(true) branch returns Format7 for both a wrong live destination and no source. Preserve Decoder9 for None, Format7 only for a live mismatched destination. This affects direct existing wasm callers before open and after release even when the main-thread facade prevents those calls.

The concrete candidate-bound callback, unchanged support/install transaction, one producer and copy-finally, exact prefixed Folder view and offset0 Library path otherwise follow the approved design. Folder validates source-visible size and depth, uses the shared tight-plane lower provider, fills only the fixed prefix after close, and never converts or commits RGB into wasm. Target/epoch/generation/Waits qualify both sides of the callback await. Existing emitted-index planning already resets, so no duplicate reset algorithm was introduced.

This review does not establish actual WebCodecs close behavior, prefixed copyTo invocation, callback lifecycle or final HTTP/page composition. Those remain final matched-browser controls. Source acceptance requires D1 remediation and scoped verification. No browser, GPU, benchmark, timing or process-memory acquisition was performed by this reviewer.
