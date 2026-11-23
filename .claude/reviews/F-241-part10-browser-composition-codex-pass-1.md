# F-241 Part 10 browser composition wave A, pass 1

Changes required. One defect, zero smells, three nitpicks.

Reviewed candidate `f4d50350812b741b46a52599dc745e26daa728c5` against
accepted CPU tree `6e7d9351267e240a9e2f65d79d3293614c1b17ff`. GLM reports
31 passing Chrome 157.0.8103.52 checks, comprising the original 25 and six
new composition checks. Root has not yet independently rerun the browser
suite. Independent source reviews confirm the real instance API, production
worker and native extraction route, with no raw-input substitution.

## D1, new identity checks lack a qualified publication witness

The new first-frame, shuffled identity and fresh-load recovery checks read
the embedded code before matching the expected worker publication to the
DOM bitmap. The code reader ignores alpha, so transparent cleared pixels
can decode as zero. The single-instance case's later extent/hash comparison
can also compare two blank images. The triple and diagnostic loops do not
perform that comparison. The crop case checks final DOM alpha without a
paired worker publication witness.

Before each new identity read, require the matching case's worker snapshot,
expected presented index and qualifying producer revision, opaque published
pixels, and equal DOM/worker extent and hash. Apply the witness to first
zero, all single/triple/diagnostic identities, cropped presentation and the
fresh valid load. Preserve every original standing assertion. A deliberate
blank-bitmap negative must fail rather than pass as frame zero.

## Evidence labels and scope cleanup

N1: embedded frame-code identity is not a byte-exact comparison of the full
RGBA image. Reserve byte-exact wording for the standing decoded-plane
comparison, and describe the new identity checks accurately.

N2: the empty-load case recovers with a new canvas and worker. Correct the
same-canvas comment and avoid claiming retained-source replacement recovery.
Those held-request and lifecycle rows remain wave B work.

N3: checkpoint metadata retains an empty delta field alongside the actual
nonempty delta, and its first staged-path count was zero. Make the final
record unambiguous. Root independently observed 41 staged paths and unchanged
HEAD `091c85ad86d4faa1a208f84feda3651bb804b278`, with no commit.

The ESLint Buffer global addition is outside the browser-only grant. Restore
that own addition to the accepted CPU version and import Buffer explicitly
inside the browser test file. No rule suppression or gate change is needed.

## Fixture evidence and limits

Root independently executed a snapshot of the authored fixture builders and
read all four outputs with pydicom 3.0.2, exit zero and no warnings. VRs,
single-valued declarations, transfer syntaxes, empty Basic Offset Tables,
even nonempty fragments, exact UV lengths, final padding and original payload
bytes agree. GLM's saved outputs are byte-identical to those reviewed files.
The triple contains 1400, 1400 and 902 serialized bytes, with 3701 original
payload bytes. Diagnostic and cropped declarations match the approved cases.

The original 25 checks retain their assertions. Native and production
TypeScript sources and the video wasm artifact remain unchanged. A passing
author run does not discharge D1. No whole-feature acceptance, integration,
performance result or wave B race proof is supplied by this review.
