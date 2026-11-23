# F-241 command acknowledgement caller, pass 4

Changes required. One evidence defect, one smell, zero nitpicks.

Root and independent reviewer review_f241_identity checked GLM tree
`a5ba8a9ca9f6578abfa1f1006c9446e661c7bff7`, browser SHA256
`4478dda001802973d0b930a0cda7e7d2548a93ebb74dac5948fd28dc87bf66fa`.
The actual B2a caller now uses the registered, observed wait provider before
posting. The targeted negative observes both command-acknowledgement and
close-wait disposal, retains the tagged failure and performs real cleanup.
That closes the previous actual-caller defect.

Evidence defect: the checkpoint says the plain non-provider branch is
exercised by every green run. The same checkpoint says B2a always uses the
provider, and source confirms exactly one caller after provider setup.
Both green rows therefore use the provider branch. Correct the claim and
retain the old checkpoint as historical evidence.

Smell: the unused fallback retains the unregistered acknowledgement pattern
without a named current caller. It adds an unsupported case to reason about.
Use the existing wait factory unconditionally and remove the fallback.

Earlier shown/ring, pixel and cleanup controls remain unchanged. GLM's
final41 and the targeted negative are author evidence. Root has not replayed
this tree and will replay the final simplified tree after handback.
No whole-feature, native mutation, performance or integration acceptance
is claimed.
