# F-279 adjacent corners investigation, pass1

Investigated immutable tree `96033a47eb7f4ae08b9cff079378b0e458a64a52`, root's actual corners.log, unchanged corners.mjs and the page's accepted-publication callgraph. Source-only investigation, not an acceptance pass.

## Result

No F279 corner-metadata regression is established. The reported held reading is coherent with the last actually painted frame2: Image3/4, Frame3/4 and Thickness4mm all name the same old frame. After release, Image4/4, Frame4/4 and Thickness5mm all name the new frame3. This is not the dangerous combination of new frame identity with old frame thickness.

paintOverlays obtains its image through displayedImage, which selects paintedImage before currentImage. Its index/frame text is derived from that same image. The freshness check compares shownFacts against the painted image's file serial and frame. showIndex advances navigation intent, while adoptGrey assigns paintedImage and shownFacts together only after drawGrey succeeds and currentImage still matches the response. Therefore pending intent3 plus paintedImage2 legitimately produces all three old identity/fact lines seen in this receipt. Repainting the corner toggle does not adopt the pending identity.

This source behavior already exists in reviewed F274 tree `ff096c45705156d693d273b22367727398ec9db3`. corners.mjs is byte-identical between that tree and96033. The source page delta from F274 bca to96033 contains only the reviewed F279 region guard, shared sentence/comment and copy provenance changes, none of this publication behavior. The failure is adjacent pre-existing acceptance drift rather than a source change introduced by F279.

## Two distinct issues to resolve

First, the contracts disagree. F267 AC11 explicitly requires a pending ordinary image to display that new image's scan info and not the old facts. corners.mjs encodes this as no thickness while enhanced frame3 waits, because its baseline scan info omits per-frame thickness. F241's newer publication appendix stores one accepted painted identity and explicitly requires retaining bitmap, labels and facts during pending or refused VIDEO work. It says a later successful ordinary or video paint replaces that accepted identity, but does not explicitly amend F267's ordinary-pending rule. The implementation applies accepted-identity selection to ordinary images as well. Calling this merely host noise or silently weakening the old test would miss that genuine acceptance-record mismatch.

Preferred resolution is an explicit coordinator ruling/amendment extending coherent accepted-image labels to ordinary pending/refused previews, if that is the intended common publication policy. Then the updated test should require the previous painted identity and its own thickness while a different intended frame is held, and require the new identity and its own facts only after qualified publication. If F267's pending-scan behavior must instead remain normative for ordinary images, product selection needs a deliberate ordinary/video split. This review does not authorize that policy choice or count a future test rewrite as already accepted.

Second, the existing harness does not prove what it holds. It sleeps500ms to assume neighbors1/2 are prefetched, installs a route over every /preview, presses three arrows and sleeps400ms. It neither captures exact target file/frame admission nor observes currentImage versus paintedImage. The route gate may hold neighbor work and its observer cannot identify which actual target request is blocked. The current log is compatible with intended frame3 being held, but does not itself certify that scenario. settle additionally swallows timeout, and route waits are released only on the happy path. A failure before release reaches browser close with suspended route work. These are concrete harness shortcomings, not additional evidence that the product adopted stale facts.

## Contract-preserving repair after the ruling

Use the already reviewed held-request helper to capture the actual enhanced file id/frame3 POST /preview tuple, with admission before reading the held state and explicit completed200 or observed-abort terminals as appropriate. Qualify a real initial paint, let old work settle and ensure the target cannot be supplied by an already completed cache entry before holding it. A cache miss should be deliberate rather than inferred from a sleep and a prefetch radius.

After real ArrowDown intent, assert currentImage.frame3 while the accepted painted identity is still the captured previous frame. Record the whole identity/facts tuple and physical backing witness before and after corner toggle/resize. Under the preferred coherent-publication ruling, require unchanged old identity+old facts during the hold, then release the exact request and require actual new painted identity, own serial/frame facts, new Thickness5mm and absence of the old value. Repeat the series change with explicit prior/new identities rather than only searching for scan text. Do not permit a new identity with old facts, or arbitrary old text, to pass.

Remove swallowed waits in the repaired observations. Own held admissions/terminals and route disposal in primary-preserving cleanup, including failures. Preserve positive classic formatting and MR header checks. Actual browser proof should follow the amended source contract against an identity-checked binary, with old failure retained.

No source or canonical records were edited. No Cargo/native/browser/npm/security/probe, encoding, memory or performance command was run. The actual root log remains a failure, and this investigation does not convert it into a passing gate.
