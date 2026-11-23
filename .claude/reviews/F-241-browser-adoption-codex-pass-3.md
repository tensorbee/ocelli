# F-241 browser source and geometry controls, pass 3

One defect, zero smells, two nitpicks. Not accepted yet.
GLM full tree4f5d2b143a66cefa538477469fd41027f4001bc9 and browser SHA256
7ed90086f25b6eec9f037ffe5f9ffe0b301fbd845fd8def6f0e6b21ff84f2ee2.
Root independently passed52 browser checks with source/index/artifact hashes
stable. Evidence: /private/tmp/S48-F241-root-browser-B3b-4f5d2b14/results.json.
This remains the pinned old bridge, not the new library API artifact.

D1. The new bitmap witness counts only alpha255 as opaque. B3b2's blank
assertions use opaque0, which permits every pixel to have alpha1..254.
Worker/DOM hash agreement does not establish blankness. Count zero-alpha or
nonzero-alpha pixels and require every pixel transparent at all blank
preservation observations. Demonstrate a partially transparent alpha128
candidate fails the intended assertion. Preserve positive opacity controls.

N1. New b3shownheld diagnostic includes top-level canvasRevision despite the
test namespace's stated no production revision collision rule. Pinned main
receive ignores this op-only notice, so no product failure is observed.
Rename the diagnostic fact to heldRevision or effectRevision and its readers.

N2. Receipt claims exactly one publisher call in recovery while its assertion
only requires at least one. Qualify the receipt or prove the stronger claim.
Native show count is already exact. No other behavior change is requested.

Read-only reviewers independently inspected lifecycle and evidence. Original
holds, opaque source identity, changed versus unchanged geometry, own request
correlation and cleanup remain scoped controls rather than proof of the
unreachable independent post-select interleave. No canonical product merge,
measurement, ledger, commit or push.
