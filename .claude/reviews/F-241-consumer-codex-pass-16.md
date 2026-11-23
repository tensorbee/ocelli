# F-241 consumer review, Codex pass 16

Date: 2026-11-15
Implementation author: Codex worker /root/review_f265
Independent reviewer: Codex root
Reviewed checkpoint: 3b3ce80a31f8ab7d79f6b743902c5ff15f6ac166
Approved recovery plan: e8767d0c624b40c82ad4ebe32f87b2e7ba50ecaf17dda40e9d0aff527161fc96

## Counts

0 defects, 0 smells, 0 nits in this bounded recovery checkpoint. Pass15 D1 is closed. Whole-feature acceptance remains open.

## Independent consumer observations

Root used a different accepted sample and refused target from the author's control. Actual production VideoSource and worker show3, refuse7 through an ordinary copyTo rejection, retain a successful direct return3 before resize, then refuse republication at changed128 and restored64 extents with null canvas claims. Root observes the cleared64 bitmap in both the worker and DOM before asking for recovery. setFrame(3) then succeeds, publishes new pixels, emits its own sample3 callback and leaves shownIndex3. The recovered full bitmap hash differs from the observed blank and agrees between worker and DOM. The independent identity reader returns3 rather than default0. Events are[3,3]. No old compositor frame can supply the recovery observation because the matching blank publication was observed first.

Actual command node /private/tmp/S48-F241-root-pass16-recovery3.mjs exits0. Log /private/tmp/S48-F241-root-pass16-recovery3.log. The following permanent node packages/core/browser/video.mjs command exits0 with25 actual ok rows,60 of60 identities and60 byte-exact plane comparisons. Its short functional cine observation is explicitly pending timing acceptance and does not establish AC13 or a performance result.

Root verified the exact staged and unstaged identity, all source and built TypeScript hashes in the author's final identity file, and actual module bytes and hashes. Evidence is /private/tmp/S48-F241-root-pass16-identity.json. Video is2341536 bytes,555 more than the preceding artifact. Render is2214157 bytes with a changed rebuilt hash despite equal length. Decode is16455 bytes and retains its preceding hash. Neither equal size nor cfg qualification is represented as zero shared source cost.

The independent CPU reviewer /root/review_f241_identity separately reports0D0S0N, replayed111 native tests with exit0 and checked both held branches, real Session commitment, epoch and target retirement. Its report is F-241-held-recovery-implementation-codex-pass-1.md. Root's browser executions are separate evidence, not that reviewer's commands.

## Implementation contract and remaining work

The predicate checks accepted source epoch, current selected index, viewport metadata and exact nonempty RGB sample count. Both held shortcuts consult that predicate. A cleared selection falls through the existing normal plan, decode and commit path, whose wait generation retires an older conflicting copy. No new cache, pixel clone, public wasm export, refusal code, tolerance or budget change is introduced.

Both root commands close their browsers and server. The release marker is /private/tmp/S48-F241-ROOT-PASS16-GPU-RELEASED. No timing, benchmark, HWM or separate security suite ran. The public instance and DICOMweb input, interaction and readout controls, folder adapter, broader format controls, instruments, corpus and final feature verification remain separately open. This checkpoint is not full F-241 completion.
