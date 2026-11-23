# F265 native resize preview provider independent review, pass 1

Result: **0 defects, 0 smells, 0 nitpicks. Bounded source component approved, built-target acceptance pending.**

Reviewed frozen tree `178534d71d0cb7ccdd7b4bf5dd8364d2e9724304` over `a1bc41f3503ac0741fd7ce45f364fd7fb80ff367`. Exactly seven authorized paths differ: cpu_resize.rs, lib.rs, session.rs, build-targets.md, boundary.wasm.test.ts, bulk.test.ts and bulk.ts. Read `/private/tmp/F265-resize-native-provider-handoff.md` and its source/check receipt census. Native preview blob `3f0875a6db1f39f27a4788f2d38e206b1cfdd2d2`, bulk adapter blob `cb52a548fddeed64af94b3188077252e9d7b6884`.

## Provider and memory authority

The preview uses existing native device_extent, then the exact existing rgba_len checked usize conversions/product. The helper replaces identical Session bind and sync calculations without changing their refusal semantics. Preview performs no Session, canvas, settlement or image-buffer access/allocation. Its fixed thread-local eight-byte RefCell record is updated only after valid arithmetic, successful non-panicking borrow and checked nonzero u32 pointer conversion. Errors return no pointer and cannot publish an old successful record. The slot's stable linear address is compatible with memory growth, while JavaScript buffer views must be recreated.

The module guard requires render-worker, excludes video-worker even though video implies render, and is absent from decode-only builds. No new unsafe, native bitmap resource, budget threshold, rounding formula or dependency appears. Raw native zero-axis behavior is deliberately retained. A valid preview may report zero for nonpositive CSS axes and therefore is not positive-geometry admission or allocation success. The future resize request validator/shared preflight must enforce the approved positive visible geometry before any mutation.

The bulk leaf adapter calls the generated native Result wrapper before inspecting memory, validates a nonzero integral wasm32 pointer and the entire eight-byte current range, copies exactly eight through the existing owned-copy helper, reads little-endian scalars and returns only two numbers. It retains no WASM view or fixed-record alias across a later native call or await. An actual native throw exits before memory access, preventing a valid-old-slot value from becoming a failed call's result. Memory growth during the native export precedes the new memory-buffer lookup and copy.

Important lifecycle boundary: this pointer is fixed scratch, not a source acquisition, allocation ticket or accepted resize. A consumer must copy synchronously before another export/await and independently qualify source/choice and actual native resize outcome. The adapter provides that safe scalar-copy boundary without claiming worker/page resize or physical pair-ledger authority. It must be imported from the already served `/lib/ocelli-core/bulk.js` leaf. The handoff's `/lib/ocelli/bulk.js` wording is an artifact typo, not a product route or required new route.

## Controls and limits

Host controls derive literal native rounding/endian extents and exercise refusal/valid retry, unchecked-bitmap-budget avoidance and a busy actual slot borrow. They honestly avoid claiming valid wasm pointer identity from a64-bit host. The adapter controls discriminate post-export growth, exact endpoint range, stale-slot nonconsumption after throw and preservation of an earlier returned scalar result after later overwrite. Existing numeric golds and unrelated exports are unchanged.

The new built-boundary control deliberately uses the generated glue Result wrapper, checks the generated declaration and actual export inventory, performs valid/refused/overflow/refused/valid calls across memory growth, and compares Session state plus actual canvas dimension assignments/blits. These are meaningful target controls but their runtime result is coordinator-owned and not inferred from host success. The test does not establish future resize rollback, canvas allocation success or actual geometry publication.

Author receipts report four native preview tests, one existing Session CPU regression and40 bulk controls, plus native/wasm32 checks, scoped clippy/lint, types, formatting and diff checks passing. The prior test-only readFile declaration mismatch remains separately recorded. No release size or actual built-target result was claimed in the handoff. Root's ongoing built proof must finish before recording acceptance.

Read-only frozen-source and receipt review only. No compiler, runtime/tests, browser/native/GLM execution, source/index changes, measurements, security work or nested agents. This approval does not close AC28 or certify unimplemented worker/page consumers.
