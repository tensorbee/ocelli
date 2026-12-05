# F-241 final integration review, pass 2

**Runtime source.** `777f5d09d97e3849060d507dae1985402733dcf4`, tree
`ba690c34703881434b1ed1c911fede7149373dd6`. This pass follows the independent
native and frontend closure reviews and their subsequent repairs. The last
three integration changes have separate local GLM reviews for callback
ownership, packed planes, the AVC restart and the folder module ordering.

**Result.** Zero defects and zero smells in the reviewed integration. The
operator carries only the outstanding browser-library HEVC Main 10
frame-identity observation from AC11 to S50.

## Changed source and independent observations

- VideoToolbox opening verifies hardware selection and bounds the output
  surface allocation. The Rust source charges its queue and current output
  and qualifies the current cell and sample before publication. A synchronous
  callback's decoder status now survives a missing surface or a dropped-frame
  flag. The installed VideoToolbox header says an API error supplies no
  callback. The old callback ordering and dropped-frame mutation both failed
  with the expected decoder-busy status erased. The restored seam passed all
  five status controls. The local GLM repair pass confirmed the ownership
  and status handling against the SDK contract.
- Output layout was independently checked against the platform planes and the
  Rust converter. NV12 preserves interleaved Cb and Cr. P010 becomes planar
  little-endian values after removing the six low padding bits. The range,
  stride and crop controls reject swaps and invalid geometry. The earlier
  standalone Main 10 oracle verified 60 timestamps and 180 plane digests.
  The normal macOS viewer separately displayed 120 shuffled Main 10 frames
  across MP4 and TS and held different frames in two cells.
- The last AVC reachability change keeps a healthy session across a genuine
  IDR with the same parameter sets. It clears pending surfaces, then verifies
  the newly submitted timestamp. GLM checked H.264 3.69 and 8.2.5.2 and found
  no concrete stale-reference counterexample. The normal integrated release
  met the native AC24 bound in each of three additional complete runs.
- The folder launches its two cached annotation imports together and awaits
  both before checking the generation, creating the store and beginning the
  open. In real Chromium, withholding the core import made the old source
  fail the two-request check. The restored source requested both. Zero file
  posts occurred until the modules resolved. GLM confirmed the unchanged
  readiness and generation order. The controlled folder-open reruns passed
  against the original band.
- The browser library used stable Chrome 158.0.8127.108. A total of 240
  eight-bit AVC and HEVC Main frames across MP4 and TS matched all three
  FFmpeg plane digests byte for byte. The library presented all 240 shuffled
  physical identities. The deliberate wrong-frame and wrong-plane controls
  failed. The earlier F-241 mutation and shipped graph reports cover AC18,
  AC26 and AC27. The library worker still closes every enumerated frame
  outcome, and the package exports no decoded frame object.

## Standards and release evidence

AC20 checked DICOM PS3.3, PS3.5 and PS3.6 2026e, ISO/IEC 14496-12:2012
and 14496-15:2024, ISO/IEC 13818-1:2023 and ITU-T H.222.0 v9, ITU-T H.264
V15, H.265 V10 and H.273 V4, ITU-R BT.601-7 and BT.709-6, and the W3C
WebCodecs Working Draft of 19 November 2026. The checked clauses and their
application are recorded in the AC20 sections of the design. This pass
also checked the updated codecs, availability, API, corpus and release
notes against the actual browser and platform observations.

The exact runtime source passed the 30-gate feature floor and the complete
corpus gate. The AC22 twelve-pair colour test, standing viewer subjects,
AC23 registered playback, AC24 cold work and repeated bounds, and AC25
side-by-side observations are recorded in the final section of
`docs/lld/benchmarks.md`. The linked review record and delivery prose
use their declared producer and leave the outstanding browser Main 10
observation to S50. The measurements keep the published budgets and
tolerances. The user already approved accepting Window Step's faster
baseline at sprint verification.
