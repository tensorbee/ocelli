# F-241 frame and geometry clarification, independent design pass 1

Reviewed 2026-11-15. Author: root Codex coordinator. Reviewer: independent Codex agent review_f265.

Disposition: one factual/request-outcome correction is required before implementation. Counts: **1 defect, 0 smells, 0 nitpicks**. The orthogonal identity repair is otherwise sound. No new operator question is needed. This is a design clarification review, not a new product review or acceptance run.

## Exact reviewed identity

Worker plan `/private/tmp/ocelli-s48-f241/.claude/plans/F-241-design.md`, full SHA-256 `909f02135d5a31edfbbeceeb1dab4b3e55c35434ab4f0c4b8f8bc82408fc78ea`.

The complete prior approved prefix hashes to `489c99a089b42933b25ace09776893d897a79a2efc73aebb3700878d3622fd76` and is preserved byte-for-byte, checked against tree `eef12396ab7aa67873f4ab04b269995d85f27bb5`. The56-line append headed “Lead clarification after consumer checkpoint pass13” hashes to `39d78821a78c9fded2a35476afe7e11b9523f1897f1eacdd4646d7e70ac09d50`. Reviewed the complete append with the preceding presentation amendment, pass13 observations and relevant actual request-result handlers.

## D1: changed-extent paragraph conflates resize refusal with the later show's own outcome

The new paragraph says the changed-extent observation “establishes the false success settlement”. That assertion is stronger than the retained evidence and does not distinguish the two operations.

In pass13, the named raster-size refusal was the private resize acknowledgement: type presented, ok false, changed true. The separately pending setFrame5 Promise later resolved. Its image did not qualify as the expected frame5 under the retained reader, but the reader/geometry discrepancy was explicitly left unqualified as to cause. No actual show-refusal response was observed being turned into a successful Promise.

The frozen source independently distinguishes these outcomes:

- video.worker.ts resize handler around lines309 to341 catches its publication error and posts the private presented result. Public resize remains void and has no setFrame request Promise to reject.
- The show handler around lines249 to270 separately calls publishCpuConvertedRgb. If that call throws, it posts shown with ok false. Only if that own publication returns does it post shown with ok true.
- video.ts shown-result handling at lines861 to874 rejects an obsolete request when its actual response has ok false. A counter mismatch does not change false to true. It resolves only the successful response, while incorrectly dropping its current-source bookkeeping, the confirmed pass13 defect.

A resize publication can therefore fail while the later pending frame completes its own successful publication. Those outcomes are not intrinsically contradictory. The canvas/index/callback mismatch remains essential evidence, but it does not by itself prove that this show's own publication returned a named refusal or justify rejecting a valid show because a preceding resize refused.

Required correction: describe the retained changed-extent sequence as a resize-publication refusal followed by a separately successful show response whose final presentation needs qualification. Trace the actual descriptor, target extent, separate acknowledgements and actual pixels. If the show's own publication succeeds coherently, resolve it and update its frame state/callbacks. If that show's own publication fails, reject its Promise by its named refusal and preserve retry. A prior resize failure must neither manufacture show success nor force show failure. Keep geometry discrepancy investigation separate from any assumed renderer diagnosis or size-check change.

The general rule that filtering side effects must preserve the actual request outcome is correct and should stay. The inaccurate claim that this sequence already proved a refusal-to-success transformation should be removed or precisely qualified. No new operator decision, public Promise or tolerance is required.

## Sound constraints and challenged combinations

The separation of frame-choice ownership from geometry acknowledgement identity directly repairs the confirmed real-provider unchanged-resize defect. An unchanged resize does not choose a different sample, so it cannot retire a current-source frame5 choice. The mandated real held-copy control requires canvas5, shownIndex5 and callbacks exactly0 then5, and the shared-counter mutation must fail. This is a discriminating acceptance rule rather than a prescribed internal type structure.

Stale geometry acknowledgements still require source and geometry/presentation qualification. An earlier acknowledgement must not restore or invalidate presentation after a newer accepted show, resize, replacement or terminal state. The earlier accepted-source callback guard and named supersession/release outcomes remain intact.

The combined constraints cover:

- A pending frame surviving unchanged resize and completing normally.
- A real newer frame choice superseding the old choice even when a resize also intervenes.
- A resize refusal followed by either a successful own show publication or a separately refused own show publication, with distinct outcomes as corrected above.
- A successful resize acknowledgement arriving after a newer accepted frame or geometry effect, which must not restore older state.
- A failed resize acknowledgement after replacement, close or worker death, which cannot revive the obsolete source or create a new reachable wait.
- Failed changed-resize publication followed by identical-frame retry, retaining the passing public recovery control and terminal/stale-ack cases.

The existing old-cine replacement, range reset, callback isolation, static caught invocation and worker-policy controls remain required. None needs a new public API, policy permission, numeric threshold or budget. Provider changes are appropriately conditional on a qualified public reproduction showing they are necessary. The changed-extent anomaly must not silently authorize weakening its existing size guard.

After the factual correction, GLM can implement within the existing shell/private protocol/worker/test scope, followed by independent implementation review and actual functional evidence. Pass13's confirmed defect and qualified anomaly remain open. Full F-241 Part10, library controls, folder consumer, benchmark, corpus and integration acceptance remain outstanding.

Only read-only source, prefix/delta and hash inspection ran, exit0. No tests, browser, GPU, build, security probe, source edit, index edit or delegation occurred. Only this unstaged canonical report was written. The browser slot remains released. No patient data, corpus/data, F-273 plan or prohibited source was accessed.
