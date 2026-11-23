# F-241 native pre-page C4 design review pass 2

Result: 0 defects, 0 smaller issues, 0 nitpicks. The clarified amendment is approvable as a design. No implementation grant or implementation acceptance is issued by this reviewer.

Reviewed the latest canonical F-241 plan SHA-256 `2385c86e873a0bcf3afec1de32e29d5c1371982c3a06cd5a635fa4ac85039078`, final native pre-page integration amendment. This supersedes the pass1 design identity `607ed62a7fa2aea29236ff80cb34598dbf8f91ce8d9afd28adc31caa3513feb2`. The prior actual native53c7146, accepted coref351 and page-callpoint review remains applicable.

The clarification names the existing /inspect endpoint with a FileId header. It creates no new /inspect-by-id route. The metadata reader remains limited to that consumer and /headers.

The added shared-helper restriction is correct. held_or_body_json also serves conformance, whose input must remain original bytes. A prepared video replacing PostedBytes may therefore still return410 for conformance-by-id. The existing page fetchChecks fallback sends the original File as body without another /file post, keeping native FileId and decoder identity intact. Substituting pixel-stripped metadata into conformance would hide absent-pixel and original-object findings, and the amendment now expressly forbids it.

The clarified inspect frame policy also composes correctly. Ordinary inspect frame-range refusals and raw declared frame count are unchanged. File-level video inspection uses its baseline metadata frame. The stream's actual sample table governs video identity separately. A later table-valid sample beyond a smaller DICOM declaration retains the accepted ConvertedFrame behavior, empty facts and explicit calibration refusal, without fabricating DICOM per-frame attributes or widening inspect's range.

Classification, Held0 ordinary body degradation, named genuine-video refusals, charged source metadata reader lifetime, no recreation authority and strict module/artifact serving contracts are unchanged from the clean pass1 review. The clarification closes an implementation ambiguity without expanding metadata-reader scope or altering an operator budget, tolerance or codec policy.

No product files or index were edited. No builds, tests, browser/GPU/runtime or measurement acquisitions were run. The exact canonical SHA was checked immediately before this report.
