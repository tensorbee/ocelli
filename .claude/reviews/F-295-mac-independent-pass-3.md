# F-295 independent Mac review, pass 3

**Author / reviewer**: Root integrator / independent `/root/mac259`.
**Review scope**: The controller, sampler, receipt, and staged physical
scroll repair. The reviewer authored none of the F-295 source.
**Reviewed source**: HEAD `304901e99fc55b551a8099cdde7cf4b5a8aef764` and
the exact staged diff captured at the start of the review, patch SHA-256
`8b133a41c56594209d5e8b3c025805fcf91b25527119eb765f3dfde6eddb1736`.
**Result**: 1 defect, 0 smells, 0 nitpicks in this bounded pass.

## D3, measurements can use a different environment from pixel qualification

The successful pixel precheck in `executeComparison` supplies a version and
renderer that appear in the top-level memory report. At this snapshot,
`collectMemoryPairs` initializes its expected identity from the first measured
session. It compares the next five to that session. It never receives the
precheck identity.

An independent run through the actual synthetic comparison controller
returned `measured` after a successful verdict for `precheck-browser` and
`precheck-GPU`, with six complete receipts from `different-browser` and
`different-GPU`. The published session report would attribute the observation
to the precheck renderer, while the nested receipts expose a different one.
A renderer fallback between the precheck and the fresh measured browser
processes can therefore escape pixel qualification.

The regression should send the accepted precheck identity to the collector,
reject either a browser or a renderer mismatch at each ordinal and leave no
measured report after a refusal. The transport substitution supports this
failure hypothesis without running a browser.

## Verified evidence

- The eight standing memory cases passed. The ninth isolated case reproduced
  D3 through `runComparison` and `collectMemoryPairs`, both from the frozen
  source. Own exit 0.
- The two independent extracted-controller controls passed, own exit 0.
  A fake browser reports valid scroll transitions [0, 40, 101, 150] and
  the settled frame150 identity but keeps frame0 pixels. The actual session
  controller refused before its first window operation and closed the actor.
  A one-line mutation removing only the post-scroll witness let the same
  faulty phase reach a correct frame150, center48 redraw. The unmodified
  controller accepted a valid frame150 bitmap and completed nine window steps.
- All 20 standing sampler transport tests passed, own exit 0. A collection
  begun before the phase cannot satisfy its barrier. The receipt bound checks
  complete start and end times within each phase. The unchanged colour
  consumer closes its actor and propagates safe sampler failure details.
- The five browser controls loaded with their explicit browser requirement and
  were skipped without leasing the browser. No actual canvas, process
  footprint, or release build is certified here.
