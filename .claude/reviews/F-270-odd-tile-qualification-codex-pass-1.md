# F-270 odd-tile qualification, coordinator supplement 1

Reviewed 2026-11-15. Author of this investigation: root Codex coordinator.
GLM authored the product decoder. This is a qualification supplement to the
independent decoder checkpoint, not a clean feature review or implementation.

## Result and scope

Checkpoint S1 is promoted to **one confirmed packet-domain defect** by the
qualified controls below. Its original varied-image source comparison stays
unqualified and is not reused as expected truth. Checkpoint D1 remains a
separate open defect. No worker product bytes were changed.

Unchanged source is `/private/tmp/S48-f270-frozen-source`, base `bcb40b67`,
full patch SHA-256 `94cc04fb61cdb2b24d1985addfe7c52187872249489d3aee3937e43f052573af`.
The diagnostic source is a separate copy at
`/private/tmp/S48-f270-zero-resolution-source`, differing only in the packet
reader's resolution-presence experiment. It is not a proposed final patch
or part of the implementation worktree.

## Primary rule and concrete domain

I visually checked T.800 (08/2002) printed pages 49 and 50, physical PDF
pages 65 and 66, including B-16's piecewise equation. When either reduced
axis has equal endpoints, its precinct count is zero and B.6 assigns no
packets to that tile-component and resolution. This differs from an existing
precinct containing no contributing code-blocks. B.6 and B.9 still require
an empty packet header for that latter case.

For a tile spanning `[65,66)` on both axes and two decomposition levels,
B-14 gives reduced intervals `[17,17)` and `[33,33)` at resolutions 0 and 1.
Both have zero precincts. Resolution 2 is `[65,66)` and has one precinct.
B-15 leaves the finest HH band nonempty, with all coarser LL domains empty.
The packet reader currently consumes a header for every layer, resolution
and component without applying the zero-domain condition. It consumes the
real fine-resolution packet as if it belonged to a zero-precinct resolution.

Primary PDF SHA-256 is
`f6623d00cc7451c339db45dfcce3dd5d2524490e45e01f42e1eb5221cb4abf28`.
Rendered pages are `/private/tmp/S48-t800-B16-065.png` and `-066.png`.
No claim is made from a missing or misread equation.

## Qualified input construction and expected values

Generated unsigned 16-bit 65 by 65 constant images with stored values 32769,
40000 and 48064. Encoded each using OpenJPEG 2.5.4 with
`-F 65,65,1,16,u -n 3 -d 1,1 -T 1,1 -t 64,64`.

To isolate the unambiguous final one-pixel tile, retained the final tile-part
and the shared main header. The final tile's true origin is `(65,65)`.
Changed the image and tile-grid origins in SIZ to `(65,65)`, retained image
endpoints `(66,66)` and nominal tile size `(64,64)`, and reindexed that sole
tile-part from 3 to 0. Its coding and packet bytes were unchanged. This is a
one-pixel image with the same true tile domain, not a guessed removal of
packet bytes. SOT length and the terminal EOC remain intact.

The expected stored values are the independently specified constants.
F.3.6's odd one-sample inverse halves on both axes, consistent with a sole
HH coefficient of four times the DC-shifted value. Each extracted image is
independently decoded by OpenJPEG to exactly that one known value. The
reference PGX header explicitly supplies byte order, dimensions and depth.

| Known stored value | Codestream bytes | SHA-256 | OpenJPEG value |
| --- | --- | --- | --- |
| 32769 | 132 | 9d9369b989c8676f60a88193bd4d8a1883fcc956efdb97bcbac27f9ceed808e5 | 32769 |
| 40000 | 134 | 1e9a8031c8ecbbd3c7f81f76a323dce07174944a1c528d50532bef14f1d9408f | 40000 |
| 48064 | 133 | d8cfab480a14a3b3ea9eae123666543e1b0ad13f5b0cbb3b9c13746ebecaa9ed | 48064 |

Inputs, expected little-endian words, PGX references and direct tool logs
are under `/private/tmp/S48-F270-one-pixel-tile/`. Compression and all three
one-pixel decompressions exited 0. Help invocations exited 1 and identify
openjp2 library 2.5.4. Binary hashes are
`faaaf7fb212b40f07989ff12c5a9e8a6a30b917b7a54c3603dad0be36d9f98f9`
for opj_compress and
`29f46b837c299a9001d73ec07ec39f157d80c3fa482c3b91121189302ce0282a`
for opj_decompress.

## Actual comparison

The same qualified program and inputs were run against each source variant.
`/private/tmp/S48-F270-qualified-one-pixel-probe/` uses the real public
lossless adapter, independently specified constants and the earlier exact
71 by 71 sibling. No output tolerance or product rounding changed.

| Source | Own exit | 71 by 71 sibling | Three one-pixel controls |
| --- | --- | --- | --- |
| Unchanged snapshot | 1 | 0 differences | each has 1 difference |
| Isolated B-16 diagnostic | 0 | 0 differences | each has 0 differences |

Logs are `/private/tmp/S48-F270-qualified-one-pixel-baseline.log` and
`-diagnostic.log`. The last unchanged one-pixel output is 32768 instead of
48064. The diagnostic checks actual reduced axis domains before reading a
packet. It does not skip merely because a band has no code-blocks.

The original 65 by 63 varied case remains separate. The diagnostic matches
OpenJPEG on that entire image but both still differ from the original
encoder input at 63 samples. That original source assertion is not called
GREEN. Its diagnostic program still exits 1 for that observation. The
qualified program above is separate and excludes this unqualified assertion
on both source variants. It does not change a threshold to accept it.

Initial experiment setup expected a PGX filename without OpenJPEG's `_0`
suffix and raised FileNotFoundError after successful tool exits. The corrected
explicit component-file selection was rerun. That setup error supplies no
product evidence. All source, expected-value and tool observations here use
the corrected retained files.

## Required continuation

Apply B-16 to packet presence before the per-component packet-header read
and its end-of-data check. Keep headers for existing empty precincts.
Add permanent qualified one-pixel controls, x-only and y-only zero-domain
variants, and a control that kills incorrectly skipping an existing empty
precinct header. Preserve the nondegenerate sibling and original matrix.
Retain the original encoder discrepancy as a limitation rather than treating
its source as truth. GLM must implement and the final code needs a fresh
independent review. The diagnostic's small-fixture arithmetic is not a final
wasm32 geometry implementation or a new capability claim.
