# F-295 independent Mac review, pass 5

**Author / reviewer**: Root integrator / independent `/root/mac242`.
**Review scope**: The native owner assertions in the existing real presented-frame and release browser control. Earlier F-295 implementation and browser changes were reviewed separately.
**Reviewed source**: `tools/bench/tests/comparison_page_test.mjs` blob `c3ceeaedd77a00b9be2b1a671aa92f3802d824c6`, matching the index, from HEAD `304901e99fc55b551a8099cdde7cf4b5a8aef764`. The inspected `tools/bench/src/comparison_run.mjs` index blob was `3c78bd0ca250ac2a0d2c5dc2a0b111001fbaf3cc`.
**Result**: 0 defects, 0 smells, 0 nitpicks in this bounded pass.

## Ownership and release

The native `/held` endpoint reports distinct counts of cached file entries and decoded frame entries, plus in-flight body charges. `store_frame_with` takes out the encoded file entry when all its packed frames are cached. The native Rust control already checks the transition from one cached file to one decoded frame with zero cached files. The observed browser snapshots match this production route. Immediately after opening and again after scrolling, the two single-frame inputs had zero cached encoded files, two native decoded frames, two page-held file IDs and 524,288 bytes of page greyscale cache. The new positive assertions observe all three owners that the workload exercised.

The page samples `openIds.size` and `cacheBytes` directly. `releaseSyntheticMemory` calls `readFolder([])`, which clears the page cache and starts an empty open that sends the previous IDs to `/forget`. The native route removes cached frames and file entries for those IDs and prevents in-flight work for a forgotten ID from recaching a frame. The helper polls all five release counters to zero on each call, including the repeat call. The browser test then samples the live endpoints again and independently checks the same counters. This checks cleared workload owners while permitting explicitly separate reusable native buffers to follow their existing policy.

## Evidence

| Check | Own exit and observation |
|-------|--------------------------|
| `node --check tools/bench/tests/comparison_page_test.mjs` | 0, syntax valid. |
| Exact before and after assertion blocks with synthetic counter perturbations | 0, both expected states pass. Each of three missing-owner and five retained-owner mutations refuses independently. |
| `git diff --cached --check -- tools/bench/tests/comparison_page_test.mjs` | 0, patch whitespace checks pass. |
| Coordinator's real release diagnostic and rerun logs | Reviewed both, the earlier assertion failed with the two live snapshots described above, and all five corrected comparison browser controls passed with zero skips. |
| Coordinator's explicit benchmark browser log | Reviewed, 32 controls passed with zero skips. |

This pass independently checked source and assertion behavior. The coordinator owns the cited actual-browser runs. Process-footprint acquisition and feature closure remain separate.
