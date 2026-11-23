# F-241 native window owner design, pass 1

Ready for the bounded native component. Zero defects, zero smells, zero
nitpicks after one wording clarification.

Root authored the amendment in the existing F-241 plan in isolated worktree
/private/tmp/ocelli-s48-f241-window-native-glm over accepted source7de8b1e1.
Independent reviewers review_f279 and review_f265 checked plan SHA256
`02986c1df55ed376bd3a3884f6ae584ec5662de784e307ca76fa88f82f3c7a10`.
Approval changes only its status sentence, producing SHA256
`3d2efb9312b1aca91bc5d62ba16a561147e6ef2367c98e19fa8299f858b86037`.
Root mechanically verified the status-only difference. Starting staged tree
`2a3d1bcb5d8314176aad959e795541af3b5caf13` has only the plan delta from7de8.

The contract selects one Presentation owner with explicit video policy,
initial128/256/off, per-candidate LINEAR/Grey enforcement and complete
snapshot validation before assignment. Numeric LINEAR presets remain valid.
Generic constructors and still-image behavior remain. The nominal
Monochrome2 container does not relabel video data or relax D-23's refusal
to construct a colour LutChain. Converted drawing uses the existing
ColourWindow on scratch before final clipping and preserves cached samples.

Root and reviewers independently checked the interior colour/invert fixture
and the300-to129 versus preclipped255-to13 discriminator. Refusals preserve
committed samples and raster buffers while consuming owned command bulk.
The explicit wording closes the single preliminary nit.

Only viewport, CPU raster and Session native sources/tests are granted.
The worker has a separate target directory and no browser, GPU, TS, package
or release-artifact lease. Public interaction outcomes and real browser
window acceptance follow later at a combined tree. No implementation,
artifact, performance or full-feature acceptance is claimed here.
