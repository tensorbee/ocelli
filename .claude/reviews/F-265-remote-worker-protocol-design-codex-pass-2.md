# F-265 remote worker protocol design review, pass 2

Result: 0 defects, 0 smells, 0 nitpicks. Corrected protocol is approvable as a bounded source/view path design. It is not implemented behavior or complete remote ECG acceptance.

Reviewed corrected `/private/tmp/F265-remote-worker-protocol-draft.md`, SHA-256 `68548522d3cd40863a8e063b7ac281329956e67c3e2a28b760b6d99229781a8e`, against frozen `3da57e5ab7e6085cfbbb2d9eff0321cbdfe9cf29` and canonical F-265 Scope6/AC22/AC23 plus the shared draw-result clarification. Pass 1 preserves the original generation-budget defect.

D1 is closed explicitly. Body-bearing stage checks generation exhaustion before source/catalogue/port/native mutations or exports, preserves addressable old ownership at0xffffffff, never wraps, and requires a fresh cohort for another source. Port-only bootstrap does not consume a source generation. The proposed seeded boundary control distinguishes this from refusing after native acquisition. Render's existing bumpIntent-before-drop already bounds its publication lifetime and must remain unchanged.

## Source and request ownership

Uniform required decode generation closes same-UID old-source requests for both image and waveform paths before native work. Native-derived sourceKind is returned only on fully ready stages, with exactly one waveform record and empty presets. It remains distinct from image sample kind and facts ABI.

nativeOwned is necessary in addition to staged-ready and body ticket. It records successful native acquisition before kind/catalogue bridges. A borrow/readiness failure plus release_body0 must retain this authority even when waveform has no body ticket. Subsequent owned release/replacement can then recover it. Confirmed native waveform reader refusal clears JS ownership because native already retired the slot, while image failed slots and native borrow refusals keep their existing ownership. Closed static waveform codes avoid accepting arbitrary error prefixes or reflecting source text. Poison precedes cleanup and forbids further exports.

The one-record transfer flag changes only after successful port post. Native UID requalification still runs for repeated valid requests, but those requests return plain status rather than copy/transfer again. Post/copy failure does not consume the delivery. A successful decoder status is explicitly not renderer acceptance. Pointer/length/current-memory checks use the actual held native vector and the existing copy helper with a fresh view, without image handoff metadata or page buffers.

## Late record and show lifetimes

The existing bound decode generation authorizes immutable source acquisition. It does not authorize publication under an old odd ID. A valid late record can be retained and satisfy the latest actual outstanding renderer-issued frame0 show, or remain resident until the next show. This avoids an unbounded ID history and avoids deadlock when the only transfer arrives after its initiating show was superseded. Actual render intent still comes from stage/show bumpIntent and the current outstanding miss, never from numeric ID age or an invented page counter.

Current-generation malformed sole delivery before any valid record is terminal because successful sender transfer cannot be silently retried. Its source-refused envelope carries both generations without borrowing a show intent, and page action requires the current owner/spawn/kind and both captured generations. Older generations are dropped before parsing. Once a valid record exists, a bad duplicate cannot replace it or terminally fail its source. This distinguishes acquisition failure from a failed view draw.

## Metadata, view and publication

Plain metadata exposes only bounded channel labels/units/status and actual positive parseCount. Header order and the existing UTF8 header bound provide a finite transport schema without introducing a new label cutoff or source ceiling. View uses the shared default and exact finite/positive scalar/boolean schema. No time-offset, group-range, calibration or DICOM transform arithmetic is copied into the page. Shared readout/caliper results stay in the render worker, with finite results and source channel bounds checked at the plain reply boundary.

The page consumes a live show/frame operation once, qualifying source/load/ID/frame/both generations and actual intent. Source kind alone does not masquerade as fake image facts. Metadata may prepare first view input, but neither it nor decoder transfer status reveals controls or commits Display. The first successful ecg-view draw ACK, still owning the captured choice and tuple, is the publication gate. New choices use the same pair RAF and existing page choice retirement. There is no extra scheduler, per-event readout channel or transfer list to the page.

The renderer can retain its actual OffscreenCanvas from the single native bind and obtain the same2D context. The source/view path must suppress all native image publish arms and refuse image commands/Settle while waveform-owned. Frame0 show continues using the existing source intent path but bypasses image Scroll/Fit/Window/Settle. Shared preparation is tied to record/context/font changes, with view mutation outside drawing and boolean shared draw success authoritative. False/throw follows the approved retirement rule, which includes removing failed record/input/publication eligibility rather than leaving it runnable on a later control RAF. Replacement/release/poison retire these source-owned references.

## Scope and evidence

Reserved resize fields are explicitly not accepted by this first implementation. AC28 remains open without a refusal exception. A later reviewed slice must establish shared preflight/future native extent, view/resize ordering and point retirement before clearing the bitmap. The current native resize followed by a possibly false draw cannot be represented as rollback or never-blanks evidence.

Required controls cover old-generation same-UID requests, sole old-show transfer satisfying latest show, duplicate no-retransfer with native UID check, nativeOwned bridge cleanup, failed post retry, malformed terminal refusal versus valid duplicate retention, no exports after poison, exact plain metadata/no page buffer, false first draw and late readout/view ACKs. Decoder-only code must remain unintegrated until compatible render/page consumers exist. No tests or runtime results accompany this design review.

Read-only source/design review. No product/worktree/index edits, builds, tests, native/browser/security/performance/measurement/GLM execution or nested agents. Only the requested reports were written.
