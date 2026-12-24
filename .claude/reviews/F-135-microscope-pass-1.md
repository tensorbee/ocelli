# F-135 microscope review, pass 1

**Reviewed**: staged tree 913615992918f0aed160ebead9d9b64644df7bf8, based on design commit 839d654841981361c2102f246a5df2bb5f49e3ba.
**Author / reviewer**: Codex root implementation / independent Codex reviewer f135_review.
**Result**: 2 defects, 1 smell, 0 nitpicks.

## Acceptance challenged

AC1 and AC2 through the staged browser export composition function linked to
the production native SEG writer. Synthetic one-frame source instances
have distinct source UIDs. Only the neighboring input has declared lossy
history. Three readbacks distinguish single-slice selection, propagated
background and propagated foreground. This checks the difference between a
model input reference and the image spatially corresponding to a SEG frame.

AC3 through the staged worker's async export and retirement bodies. An
unresolved readback makes a concurrent request refuse busy. Replacing the
owner while that readback is held must defer exactly one free and refuse its
answer. A valid new owner must still be able to export.

AC4 through the prior and staged page's actual construct request producers,
plus tracing the Wasm residency admission path. This checks a plain local
Acquired MPR entry before any prompt or segmentation is requested by the user.

## Evidence

| Command / selected cases | Source and input identity | Executed now / prior receipt | Exit and observation |
|--------------------------|---------------------------|------------------------------|----------------------|
| rustc -C panic=abort -C lto and probe | Staged export.rs with only the JS field constructor replaced by fixture input, production native ocelli-dicom rlib, two synthetic DICOM references | Executed now | 0, three complete Part 10 objects |
| pydicom on the three probe objects | Synthetic readback and standard reference and compression tags | Executed now | 0, single and propagated with lossy neighbor empty emitted 00 and one reference. Propagated positive control emitted 01 and two references |
| node worker-owner-probe.mjs | Staged worker current-owner and retirement functions, deferred synthetic readback | Executed now | 0, busy, delayed free, stale refusal and retry |
| node construct-probe.mjs | S65 and staged volumeConstructCell, single-time local viewport with no configured overlays | Executed now | 0, S65 request has no segSources field, staged request has segSources true |
| Browser device output in the feature scratch logs | Earlier equipped native artifacts and signed synthetic source slices | Prior operator receipt | Positive physical A binary checks and WebGL2 refusal. The commands were outside this independent run |

## Defects

### D1, non-emitted model inputs lose their loss history and references

**Where**: crates/ocelli-wasm/src/volume/inference/export.rs:222 and :244,
crates/ocelli-dicom/src/seg_writer.rs:619 and :674.
**What**: Single-slice export only considers the seed. Propagated export
only incorporates history for planes with a positive voxel. The resident
model reads the whole input tensor in either case. The writer's ordinary
constituent filtering also omits the non-emitted image from the common
source references.
**Why it is wrong**: DICOM PS3.3 C.8.20.2.2 requires Lossy Image Compression
01 if any source image has 01. HLD 32 and AC1 require source-bound export
of the actual applied result. Spatial reference for each SEG frame and
whole-volume model input evidence serve different purposes.
**Evidence**: Independent staged-function probe emits one frame, one
reference and loss 00 when the lossy neighbor is unselected or has an empty
mask. A foreground neighbor emits two frames, two references and loss 01.
**Scope and regression**: Prompted SEG on mixed-history volumes. Reproduce
both the seed-only and propagated-empty cases with an admitted lossy input,
checking common references, per-frame spatial references, and loss tags.
Keep the native editor's existing constituent-specific source behavior.

### D2, export-only records can block a plain volume at the residency boundary

**Where**: examples/folder-viewer/src/page.html:23727,
crates/ocelli-wasm/src/volume/segmentation.rs:107,
crates/ocelli-wasm/src/volume.rs:2371 and :2592 and :3138.
**What**: A plain local volume now always requests retained segmentation
source geometry. Each SourcePlane contains the full inline optional
ExportSource allocation. That storage counts as required residency.
When the previously admitted volume and staged byte counts leave fewer
bytes than the new export-only records occupy, construction can evict a
volume or return ResidencyExceeded before preview or ordinary browsing.
**Why it is wrong**: AC4 preserves preview-only and legacy behavior. Export
is a separate action and its optional evidence must not take precedence
over an otherwise usable volume.
**Evidence**: The direct page probe observes the changed request across
S65 and the staged implementation before any prompt. Source inspection
then follows the exact Vec-capacity and required-budget arithmetic to the
named refusal. No browser memory-limit case was run in this pass.
**Scope and regression**: Plain local MPR at a near-limit residency.
Exercise continued volume admission when the baseline fits and the
optional export evidence does not, followed by a named export refusal
and a positive export where the extra evidence fits.

## Smells

### S1, fixed release number makes the browser probe stale on version changes

examples/folder-viewer/tests/browser/prompted-segmentation.mjs asserts
engineVersion 0.1.1, while the writer obtains engineVersion from the Cargo
package version. The next ordinary version bump changes valid output. Use
the package version from the checkout as the independent expected value.

## Verified clean

The checked source preserves a separate native unprompted writer path, uses
the expected standard AI code and algorithm attributes, and freezes the
successful run's prompt and model fingerprint. The async worker probe
confirmed that stale completion does not publish bytes, and exactly one
owner retirement occurs. Construct scope and the metadata-budget defect
are separate from the downloaded binary geometry already shown by the
equipped browser proof.

## Limitations and handoff

The scratch composition probes use synthetic data. The Rust probe stubs
only held worker residency access and provides its own RGBA readback.
The worker probe uses a deferred return in place of a GPU buffer. No GPU,
browser, production pacing or full sprint gates were executed during this
review. Remediate the two defects and rerun independent review on the
repaired staged tree.
