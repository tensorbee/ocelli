# F-259 product documentation clearing, pass 3

Reviewed alternate staged tree c6f53d788672800df37272cc597b3f05cda86bcc against cd17a8804fe7b960d4abc2d81f2a7e50fb483229.

Result is 0 defects, 0 smells and 1 deliberately retained diagnostic nitpick.

The revised More status, detail and matrix all describe the admitted
lossless, general and supported 8-bit Baseline recompression paths.
Use agrees on the availability count and the progressive and bounded
reconstruction refusals. The 5.8.2 disposition matches the standing
tested image-loader record for all three JPEG XL syntaxes. This keeps
the newer reference qualification separate.

The plan keeps the reconstructed JPEG inside the decoder and preserves
the existing decoded-sample transfer. The dedicated reconstruction
selector remains chained to the existing worker controls in the same
viewer-browser gate. The changes are limited to More, Use and design
documentation. The alternate index and whitespace check match. The
active b7bc929f feature worktree and runtime remain unchanged.

The existing tracker diagnostics still say “tracker pair” for the
five-component slot. The exact final release profile and qualified
paired AC8 timing still need direct receipts.
