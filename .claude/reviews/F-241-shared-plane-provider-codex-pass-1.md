# F-241 shared plane provider review

Author: Codex implement_plane_provider. Independent reviewer: root Codex.
Reviewed staged source tree `0d959f19166cf1728a25af70a4a88619def7cb4e`
against accepted base `327f2d925979ba8f5b2c841bc6c39dc8c495bf7c`.

Disposition: 0 defects, 0 smells, 0 nitpicks. Accepted bounded source provider.
No canonical product integration, rebuilt runtime or whole-feature approval.

The five-path change centralizes checked plane offsets, format and little-endian
word assembly in ocelli-pixel. It changes no matrix, window or scaling formula.
Eight-bit views retain borrowed source ranges without touching word storage.
Ten-bit admission is fallible before clearing prior workspace, with actual
capacity reused. The appended allocation refusal maps to existing CodedSize4.
Other layout failures retain Format7. Existing public wasm aliases and wrapper
signatures remain, and the actual library build_planes calls the lower provider.

Independent consumer challenge: a3x3 copy retains floor-divided chroma ranges
and reaches the existing even-grid converter refusal rather than changing
its error stage. Empty input follows the same ordering. Permitted trailing
10-bit bytes still form complete words in the workspace while only the required
plane ranges are borrowed. Checked overflowing lengths now refuse without
wrapping offsets. Native upload will separately require exact length and even
geometry, as the approved route design specifies. No native wasm dependency,
new trait, duplicated conversion or additional package edge was introduced.

I inspected all four new lower-provider fixtures and both actual library
consumer controls. Asymmetric chroma and10-bit words distinguish swapped planes
and endianness, and exact raw bits agree across I420, NV12 and scaled I420P10.
Existing pixel fixtures still supply independent matrix/range expectations.
The hand-calculated actual library colour control retains the existing tolerance.

Executed author evidence was independently audited in
`/private/tmp/S48-F241-plane-provider-Codex-checks/final.json` and raw logs.
All five commands returned0:164 pixel tests,217 native video tests, strict
clippy, formatting and explicit wasm32 video compilation. Four scoped normal
guards returned0 over the staged tree. Native jobs were serialized. The shared
LE-to-BE mutation failed the intended raw-word assertion44035 versus940 with
exit101. Exact bytes and tree were restored, and the same test returned0.
This is actual native/provider proof and source compilation, not Chrome proof.

HTTP source ownership, upload admission and the Folder destination remain
separate consumers to implement and verify. No release rebuild, size acceptance,
process-memory, timing or performance observation is supplied by this review.
