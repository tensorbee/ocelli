# F-241 native closure regression tests, independent source review

Result: 0 defects, 0 smells, 0 nitpicks in the two test-only patches. This is not approval of their production repairs or a runtime decoder claim.

Author: Codex review_benchmark_checkpoint. Reviewer: Codex folder_browser_harness. Reviewed against frozen ed45b99a9c99804df2437df4edf8f3278cfdd681, with read-only source inspection in /private/tmp/ocelli-s48-f241-frontend-closure. Neither test was authored or modified by this reviewer.

Patch identities:

- /private/tmp/F241-multi-pps-native-regressions.patch, SHA256 52b2287f7ccb4271d390954b5b679b0dd7cd0e15060ffc1e6b21276d4c97a39b.
- /private/tmp/F241-converted-draw-admission-regression.patch, SHA256 0507a5dfbf14e93badd1efffacc5b24fa8fedfab84240161dc0ca9bbf42c509e.

The multi-PPS fixture is 509 synthetic coded bytes, SHA256 cf953fab4e71039319cd0746eff68116545d0b0574185b91f649359ce0d62902. A separate labelled CPU control extracted the patch's bytes and walked actual MP4 boxes, avcC array lengths, sample lengths and H.264 bit headers without invoking the Rust parser. It independently confirmed two configured PPS records, IDs0 and1 referencing SPS0, twelve pictures, a signalled reorder bound4, and IDR tuples sample/PPS/discard of0/0/0,4/1/1 and8/1/0. The second configured PPS is therefore actually referenced by the next discarding IDR. These inputs discriminate a scanner that loads only the first configured PPS. In the model, requesting target0 must stop through decode index3 and flush before sample4 can discard its waiting predecessor.

Control source and own0 output: /private/tmp/F241-native-regression-fixture-source-control.py and .log. This only inspects supplied synthetic coded headers. No encoder, decoder, browser or native test was acquired by this reviewer. The fixture is a hand-authored model input with minimal slice data, not claimed as WebCodecs decoding evidence.

The converted-raster test constructs only a device-sized raster. Its helper calls CpuRaster::open and does not reserve a source. The1x1 source has exactly three finite channels, the target and output lengths agree, and generation0 is current. Thus admission cannot refuse for an unrelated malformed input. The expected Extent refusal follows reserve_source's documented explicit caller contract and the no-allocation-in-draw rule. The test also checks the raster's own allocation counter and exact untouched sentinel output. Those assertions establish this source-scratch admission contract, not a census of every process allocation.

Root's prior native logs were inspected, not rerun: /private/tmp/F241-closure-native-old-source-RED/results.json reports own101 for both filtered invocations. The two multi-PPS cases fail at the intended flag and plan assertions, with actual through index4 versus expected3. The raster case fails because the old implementation returned Ok with wrote=true instead of Extent. This is actual semantic RED, separate from the source control above.

Production remediation and final composed-source review remain independent work. The tests must retain their exact expectations and synthetic input identities when integrated. No clinical data was inspected or reproduced.
