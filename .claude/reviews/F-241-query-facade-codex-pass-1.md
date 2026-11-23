# F-241 public query facade C5c review pass 1

Result: 1 defect, 0 smaller issues, 0 nitpicks. Changes required.

Reviewed immutable Git tree `d322f799e1e98463cb55cd61f4895dea2329c24f` against accepted C5b `ad1bb8fe45fdfe44a38e1a36b6d61470bc6d023e`. Read all four changed paths from Git objects: packages/core/src/video.ts, video.test.ts, index.ts and index.test.ts. Authority is the canonical approved converted-video query proposal, especially call-time scalar snapshots, same-kind intent ordering, RQ5, RQ6 and RQ8. No moving-tree content was treated as the reviewed candidate.

## D1: Input getter reentry reverses same-kind call ordering

Location: `packages/core/src/video.ts:1196`, `#queueQuery` at lines 1232 through 1258, particularly unconditional same-kind retirement at lines 1246 through 1250.

A region query captures the current frame before normalization but has no call-order identity until it is queued after normalization. A legal getter can reenter regionStatistics on the same unchanged presentation. That newer valid inner call queues normally. When the older outer call finishes normalizing, its queue step unconditionally deletes and supersedes the newer inner call. No target change triggers the existing epoch/frame/revision guard. The older observation then becomes current, contrary to the rule that a newer valid same-kind intent prevents a delayed older result from being exposed.

Concrete reproduction after one accepted visible frame, with no intervening source/frame/effect change:

```ts
let newer: Promise<VideoRegionStatistics> | undefined;
const older = video.regionStatistics({
  kind: "rectangle",
  get corner() {
    newer = video.regionStatistics({
      kind: "rectangle",
      corner: { column: 10, row: 10 },
      opposite: { column: 11, row: 11 },
    });
    return { column: 0, row: 0 };
  },
  opposite: { column: 1, row: 1 },
});
```

In the frozen implementation, `newer` rejects 16 and only the older 0..1 region survives the RAF. Expected ordering is the reverse: the older call must not retire the later valid 10..11 intent. This is a source-level deterministic trace, not an executed test claim.

Fix direction: give calls an ordering identity before running caller-controlled input getters, but only valid normalization may retire or advance the latest valid intent of that kind. On resuming normalization, an older call must reject 16 if a newer valid same-kind call has already established authority. Keep point and region ordering independent, malformed input non-poisoning, and epoch/frame/revision revalidation. Add a permanent unchanged-target same-kind getter-reentry control, plus malformed outer input after reentrant valid inner input so the fix does not advance ordering on invalid shapes. The existing getter-reentry test changes frames and exercises only the target-change guard, so it cannot detect this reversal.

## Other reviewed composition

The original mixed-batch correlation is retained by every live row through a shared immutable VideoQueryBatch. Retiring the outer-id row still leaves the other row able to identify the original response and decode against every original expected row. Retiring the other row likewise leaves the outer owner intact. The strict accepted codec validates the entire original readback before any surviving public promise resolves, including retired-row corruption. Fully retired batches have no pending owner and late replies have no effect.

Queued queries share the existing pending map, request allocator and RAF scheduler with presentation work. There is at most one pending point and one pending region intent. A source adoption or accepted canvas snapshot retires obsolete epoch/index/revision observations. Pending opens and pending shows do not fabricate a new adopted source or physical presentation. A geometry wait refuses new queries, while native commitment checks remain responsible for visible-old/current-new unavailability. Queries do not issue show, Scroll, recover, metadata adoption or synthetic frame events.

Close and worker death reject queued and issued query entries through the shared map, with 17 and 0 respectively. Startup failure retires queries through the liveness check. Query post failure rejects its own batch locally and leaves future batches recoverable. Row, outer, global and malformed readback refusals settle query promises without invoking playback onError. Public result objects and their nested RGB/statistics values use the immutable owned scalar codec outputs. No decoded-frame cache, plane, RGBA or retained raw readback owner was introduced.

The tests cover both partially retired mixed-batch directions, actual transfer detachment, input mutation after snapshot, getter failure, terminal/close/postthrow, source adoption, show/effect changes, pending geometry, native row failures, retired-row malformed readback and public exports. They do not cover D1. Root's scoped checks and mutation evidence are separate from this read-only review. I ran no build, test, browser/GPU, benchmark, performance or memory acquisition, and edited no product file.
