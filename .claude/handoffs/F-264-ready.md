# F-264 ready for integration

**Branch**: work/f-264-codex
**Base**: cab4875f51bdd0aad6e601153c10449a8e6b9a3d
**Head**: 31b5728b5f301cc2b955beceb0c96f326352120a
**Files touched**: Segmentation edit providers and acquired geometry, BINARY SEG writer, folder viewer routes, Use and More, registered browser cases, approved design and LLD.
**Review**: Independent pass 3 cleared, with the native preview and fixture reference follow-ups.
**Verify tree**: b06933289036b68bd78c347d01a87f159c384e3b

The exact feature floor and approved corpus passed. The registered viewer
browser gate passed on the prior test tree. The native viewer, its render,
decode and volume modules and their glue were verified byte-identical to the
corrected source. Explicit CPU canvas and physical WebGPU, Metal WebGL2
and CPU editing and SEG reimport passed. Shared annotation and segmentation
history, local source retirement and the named remote and MPR scope were
observed through the viewer and its routes.

Keep the standing requirement for the final integrated sprint profile and
comparison. No merge to main, tag or release is part of this handoff.
