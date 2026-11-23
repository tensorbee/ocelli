# F-241 folder foundation design closure review

Disposition: 1 remaining design defect, 0 suggestions, 0 nits. The original three defects are closed. One adjacent width-bound case must be made explicit before the foundation grant. No HTTP/source/playback design is approved here.

Reviewed canonical F-241 plan's final 'Folder converted-frame foundation, proposed 2026-11-17' section, FH1-FH10, at full file SHA-256 `1b122a6788a2885627017becb0d1699813f3c7b167a1135512734915e7db10b3`. I checked the same hash before and after the source audit. Relevant source remains canonical preview.rs, colour.rs, value.rs, measure.rs, held.rs, serve.rs, series_window.rs and renderer cpu.rs/lib.rs. Work was read-only source/design inspection, with no runtime execution or mutation.

## Remaining D1: new converted width admission can exceed the promised band bound

The converted constructor currently accepts nonzero checked dimensions under MAX_PIXELS with an exact one-Rgb-per-pixel vector. It does not impose a width limit. Existing colour::rows_per_band at colour.rs:197 computes `(BAND_PIXELS / width).max(1)` with BAND_PIXELS65536. The plan promises converted band access fills at most the existing bounded scratch band.

A converted width65538,height2 is even4:2:0-compatible, has131076 pixels below the existing67108864 pixel cap, and can have the exact required RGB vector. It passes the proposed constructor checks, but whole-row band selection returns one row, forcing65538 RGB entries into a band. Width65537,height1 is the simpler constructor-only case. Old DICOM US Columns bounds prevented this in the existing image path, but the new converted dimensions and ImageDimensions are u32. The deferred upload design is not an admission guard for this directly testable foundation constructor.

Minimal resolution: explicitly cap converted width to the supported existing whole-row band size, with a named existing refusal, or specify another bounded policy. A new tiler is unnecessary if the width cap is chosen. Add a maximum-supported-width positive and one-above refusal control, preserving packed behavior and the current budget. Do not silently grow the claimed65536-pixel band or leave the bound to a later HTTP validation layer.

## Original D1 closure: representation and consumer dispatch

ColourRecipe::Packed(Box<PackedColourRecipe>) versus ConvertedVideo with only source ICC presence now gives actual consumers an exhaustive representation without a dummy or optional transform. Recipe::Colour holds that enum directly, retaining exactly one packed box and none for converted. Native dimensions/count/index/length construction and insertion use the same validated index and sample-table count, with named errors. Wrong successful owner/recipe pairing refuses Decode before integer or RGB access, while existing packed recipe errors preserve their prior refusal.

The shared folder request policy is explicit: preset/index/series/non-LINEAR refuses ColourNotApplicable, defaults128/256, numeric/invert through ColourWindow, invalid window maps Window. This deliberately preserves folder behavior rather than copying the library video preset contract. Converted Preview.icc is source presence, matching current IccStatus::present semantics which includes NotApplied. Palette fallback is false. The later source inspector must separately describe the stream matrix and ignored profile, without holding a profile transform in the converted recipe.

Facts/calibration results remain supplied rather than invented. Readout retains RGB/ColourNotApplicable scalar facts and does not inherit the calibrated measurement's spacing requirement. Existing coordinate conversion, membership and population statistics remain the actual folder providers. FH1-FH3/FH5/FH8 now give concrete consumer controls.

## Original D2 closure: renderer contract

The new renderer entry's extent, output length, admission and finite checks are explicit and precede any band-output write. It rejects nonfinite displayed input with Unavailable rather than invoking the byte sink's nonfinite-to-zero fallback. Finite negative/above255 channels reach the existing window and byte sink in that order with immutable raw cache storage. Named converted mappings are Attribute, TooLarge and Decode, leaving packed mappings intact. A later-band failure produces no published preview.

Raw value/ROI checks remain selection-local and construction deliberately does not reject all nonfinite values globally. Thus a nonfinite elsewhere does not poison a finite observation even if drawing the whole band refuses. FH7's sentinel-output/shape/finite controls discriminate the previously ambiguous implementations without adding a second formula.

## Original D3 closure: retirement and ownership

Converted insertion explicitly skips take_encoded_if_ready even for one source frame or complete cache coverage, while packed insertion keeps its previous rule. Ordinary pressure and forget remain free to evict encoded entries. This is a sufficient foundation discriminator without pretending to supply the still-missing complete source lease.

Charge now distinguishes actual RGB capacity from packed bytes, records the converted FrameFacts heap calculation, and explicitly names the legacy packed facts omission rather than broadening packed admission silently. Float owners are excluded from byte recycler/free counters and same-length reclaim lists. Refused or forgotten frames may remain alive through a real reader Arc until its final drop, as the existing ownership model requires. FH4/FH9/FH10 cover these facts without claiming producer/inflight or whole-source resident memory is solved.

## Actual implementation write-set reminders

The plan's broad exhaustive-accessor/recycle audit also includes serve.rs's direct owned-sample extractions at992/997/1010/1119/2014, not just value/measure functions. Those existing packed decode/recycle continuations must remain packed-only. serve::with_colour_workspace at1757 and grey sizing use channels(), so converted owners must select three channels without an invented integer description. series_window::fold remains a monochrome-only packed consumer. The renderer export in ocelli-render/src/lib.rs must expose the actual named converted entry used by the viewer. These are consequences of the present contract, not additional route architecture.

## Limits

No product code, index, plan or tracked report was edited. I ran no tests, builds, browser, GPU, network, security suites, timing or memory acquisition and spawned no agents. The not-yet-designed planes upload, desired-frame reservation, late seek/forget refusal, source/table lifetime, inflight owner charging, shared WebCodecs destination and page cine/inspector lifecycle remain outside this foundation approval. A clean foundation design would not approve them or complete F-241. The independent source width case above is static arithmetic, not an executed allocation experiment.

## Coordinator ruling

Remaining width-bound D1 requires converted width at most the existing
BAND_PIXELS65536, with TooLarge for one-above or larger widths. FH11 adds
maximum-supported positive and both constructor-only/even-plane-shaped
one-above refusal controls. No budget or tiling policy changes. Canonical
text now names the serve.rs accessor/recycle consumers as an implementation
write-set reminder. Revised foundation needs one final closure review before
its bounded implementation grant. Full source/HTTP/playback design remains
open.
