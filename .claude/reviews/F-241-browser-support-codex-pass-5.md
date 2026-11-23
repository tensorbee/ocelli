# F-241 Part 10 complete held-support matrix, pass 5

Accepted bounded matrix. Zero defects, zero smells, one comment nit.

GLM candidate `ad6318df5f4da4ce51866c9135a5681e4a63fcd4` extends accepted
`6d05c538c0da02601afbd2670830acf79f7d8ea0`. Only browser/video.mjs changes,
SHA256 `954ea35c40ac21e255eb40b7870a90200e53123be4debb8a589cbdb8f3635165`.
Codex root and independent reviewers review_f241_identity and review_f279
reviewed the input matrix and pixel/module refactor.

The complete invalid-newer flow has five concrete callers: malformed
nonempty instance over raw/instance, empty instance over raw/instance and
native-invalid raw over instance. Two valid success directions remain
separate. Actual kind, byte length, id, issued intent and raw scalars bind
each row. Independent fixture inspection confirms the raw clip is3701
bytes. The expected records are separate literals, not observed-value
copies. The raw row requires native NotVideo1, other invalid rows20, and
every retired older candidate16.

All prior invalid-flow assertions remain, with stronger per-row hash and
input bindings. Each row retains native selection3, metadata, callbacks,
physical publication, zero decoder-call delta and exact64x48 RGBA prefix
after a changed resize. Dynamic canvas references prevent a different row
from supplying the saved or compared bitmap. Production transfer arguments
are forwarded unchanged. Earlier34 check blocks and the success helper
remain unchanged.

Root independently passed syntax and all39 browser checks on stable
Chrome157.0.8103.79 with stable source, staged tree and compiled artifacts.
GLM separately records final39 checks, lint and normal guards passing.
Its first diagnostic run expected a null raw length in the test record.
Correcting that record to the independently known3701-byte fixture leaves
the intended input contract intact. Both diagnostic and final logs remain.
Browser/server resources are closed. No rebuild was needed.

N1: a generic release comment still calls every newer refusal Instance20,
although the raw-invalid row requires NotVideo1. The assertions correctly
use the row's expected code. Queue the wording correction with the next
browser edit, before feature integration. No functional repair is needed.

This completes the seven held-support input combinations as scoped. B2/B3,
native browser mutation evidence, library/folder work, measurements and
whole-feature verification remain open. No mutation result, feature
completion, canonical integration or performance acceptance is claimed.
