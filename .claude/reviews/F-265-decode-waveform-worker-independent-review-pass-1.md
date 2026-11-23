# F-265 decode waveform worker independent review

Result: 0 defects, 0 smells, 0 nitpicks. Approvable as the bounded decoder component, with renderer/page ECG integration and actual matched transport acceptance still open.

Reviewed frozen tree `8b7ec1a7380b45e290f64d83e808ab64f70d77b0` over `3da57e5ab7e6085cfbbb2d9eff0321cbdfe9cf29`. Owned component paths and blobs:

| Path | Blob |
| --- | --- |
| decode-worker.js | `083afc7174bf1759c663c8d4396b52f6e4cd8967` |
| decode-worker.test.ts | `c6a0c851c64faa7e6529e004ab0d96caa887b12c` |
| page.html | `c732f8e1e6dfcc827945cedbf8b736512592e763` |
| page-remote.test.ts | `e305c93f26dd029b7fb5ad01390d824fd84dc115` |

All paths are under examples/folder-viewer/src. The separately staged browser delta is outside component review. Read the handoff and existing native/shared bulk helpers. Authority is the approved protocol SHA-256 `68548522d3cd40863a8e063b7ac281329956e67c3e2a28b760b6d99229781a8e` plus the coordinator's explicit replacement cleanup compatibility ruling.

## Generation and classification

Every decode validates a required u32 generation before lazy loading and compares it with the successful current source before exports, copies or transfer state. The page change only forwards owner.decodeGeneration on the existing decode request. Two exact expectations pin initial and stepped requests. No page ECG routing or image presentation changes are hidden in this bridge.

Body-bearing stage checks the u32 ceiling before port binding, catalogue retirement, instance load or native cleanup/allocation. It does not wrap, and a port-only bootstrap does not increment. The seeded full-source boundary test verifies final valid generation0xffffffff, a further zero-native-call refusal preserving old metadata/port and an addressable final release. This implements the reviewed exhaustion rule rather than merely rejecting an oversized decode later.

Stage success acquires native ownership before kind/catalogue readiness. Native kind must be exactly0 or1. Waveform requires one record and empty presets. Only fully staged status includes sourceKind/frames/presets. Failed readiness returns staged false with metadata cleared, but cleanup0 does not erase the provisional native owner. Release and replacement can still reach it. Trap handling clears bookkeeping first and makes no later export.

## Slot and native acquisition cleanup

The adapter captures nonzero allocation as provisional nativeOwned. A valid current u32 ticket is recorded before holdSessionBytes copies and converts that ownership to the ordinary known-slot policy. A zero or throwing ticket getter leaves provisional ownership reachable. This closes the alloc-before-ticket/copy interval.

Known-ticket release_bulk must return1 before the adapter clears that ticket or permits another allocation. A false result throws while retaining the current ticket. During failed new copy, the helper's cleanup therefore preserves the new ticket if native cleanup refuses, instead of reverting to an already retired old ticket. A successful cleanup clears it. Confirmed release_body1 remains required for ready/provisional native acquisition and explicit release. Ordinary failed-image slots retain the prior release_bulk replacement path. No core helper or extra wasm memory-view site is added.

The exact shared waveform-stage code set is handled only around stage_body, where the reviewed native contract guarantees body/source retirement. Getter-only waveform-none and arbitrary waveform prefixes do not authorize discarding acquisition. Readiness-probe failures instead use confirmed release_body cleanup. A native borrow/refCell refusal or cleanup0 remains owned. This distinction matches the native lifecycle rather than assuming every waveform-looking error frees the slot.

## Transfer and repeat requests

Waveform frame0 is required before UID export. Every valid current request calls native waveform_staged, including repeats after successful transfer. Length is positive integral and bounded to the same64MiB native ceiling. Pointer is nonzero u32, checked addition stays safe and inside current memory after the getter exports, and the existing exportDecodedFrame obtains a fresh view/copy. No image sample/facts/aspect getter runs for this branch.

The port envelope has exactly kind/id/frame0/decodeGeneration/buffer with the buffer as its sole transfer. The page receives no buffer. Only a successful post sets waveformTransferred. A throwing post leaves a valid retry able to copy and send again. After successful transfer, further requests requalify native identity and return plain staged status without pointer access or recopy. Confirmed release, replacement and poison clear kind/transfer metadata. A same-UID stale generation cannot consume the new source's delivery flag.

## Controls and limits

New controls exercise old-generation zero-export refusal, exact port envelope/copy ownership, repeat UID checks, post throw, frame0, exact native-stage error cleanup, provisional release0/release1, unknown/getter-only error distinction, required generation shape, seeded ceiling, fresh memory, invalid pointer/length with later valid retry, readiness, old failed-image release_bulk0/1 and new-slot failed-copy cleanup reachability. The coordinator's supplied failed-new-slot body is preserved as an actual permanent worker control. Mock transfer bytes need not be a complete WFM1 for these copy-only tests, and they are not presented as parser/renderer proof. The separate native-to-shared-JS composition covers actual record content.

Existing image facts/aspect/numeric golds remain, with schema updates explicitly supplying captured generations and native sourceKind. The author reports303 units across five files and scoped static checks with exact before/after identities. Prior schema-fixture failures and the independent acquisition RED are retained. These are attributed receipts, not executions by this reviewer. RuntimeError cases are JS mocks, not actual probe/security execution.

Current renderer accepts image frame/facts only and current page retains image publication routing. This decoder slice is explicitly unintegrated for remote ECG. Render source acquisition/plain metadata, source-refused handling, true-draw page publication, controls and separately reviewed resize with AC28 open must follow before feature acceptance. The changed required generation is compatible with the one-line page bridge, but no actual matched WASM transport or remote canvas is claimed here.

Read-only exact Git source review. No product/worktree/index edits, builds, tests, native/browser/security/performance/measurement/GLM execution or nested agents. Only this report was written.
