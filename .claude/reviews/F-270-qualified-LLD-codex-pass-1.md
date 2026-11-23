# F-270 qualified LLD publication review, Codex pass 1

Date: 2026-11-16
Author: GLM through OpenCode
Reviewer: Codex root
Reviewed staged tree: d0b0054d6837ee6f69f4c998404b8027c6b11f9d

## Counts

2 defects, 1 smell, 1 nitpick. Source arithmetic and the independently verified numerical replay remain unchanged. Publication needs bounded corrections before final verification.

## D1: bracket observations are not continuous coverage

benchmarks.md says the bracketing before and after rows are the full-duration conditions. Each run was shorter than the two-second interval and produced no during row. State that the retained snapshots bracket the run and do not establish continuous host coverage. Keep external scanner activity, idle-not-established and quiet AC12 still owed explicit. Do not promote these observations to acceptance.

## D2: distinguish measured decoder checkpoint from publication tree

codecs.md calls89b5e950 the current staged tree, but the publication candidate is d0b0054d. Call89b5e950 the measured postformat decoder checkpoint. Explain that subsequent publication changes only the three LLD files and retains the measured source blobs. The path from a978 also includes provenance hash records and the earlier LLD publication, so do not imply the complete tree differs only in eight Rust files. Keep both executed bridges and all historical measurement identities truthful.

## S1: subsection placement changes the ownership of existing prose

The new F-270 heading precedes the existing paired spike wasm-size paragraph and the subsequent comparator discussion. Those unchanged paragraphs now fall under F-270. Move the self-contained F-270 block to a clear boundary, such as immediately before the next existing second-level heading, without moving the older paragraphs under its heading.

## N1: checksum scope

The matching aggregate checksum does not establish output pixel equivalence. Describe the identical input and iteration contract and the matching checksum without inferring pixel identity from it. The separate42-case numerical replay supplies its own actual output-byte proof. Chromium was not used by this native benchmark and its instrument field is null, rather than a claim that Chromium is absent from the host.

## Retained checks

The medians0.7519 and0.7596ms, ranges, source and binary identities match the retained raw records. No timing threshold is added. All41 decoded outputs and42 dispositions were independently checked in the source review, and no new arithmetic or size change is present in this three-document delta. This review does not supply the outstanding quiet-host observation or a full feature profile.
