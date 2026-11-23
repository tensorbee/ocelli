# F-241 folder foundation final design review

Disposition: 0 defects, 0 suggestions, 0 nits. The bounded held-frame foundation design is ready. This does not approve the still-undeveloped HTTP/source/shared-WebCodecs/page lifecycle or complete F-241.

Reviewed the canonical plan's final 'Folder converted-frame foundation, proposed 2026-11-17' section, FH1-FH11, at full file SHA-256 `f6104b41eb6b20c8d87cb36d1a3b782744b5703603e48a03827b331ceca97bb9`, against the findings in `/private/tmp/S48-F241-folder-foundation-design-closure-review.md`. Review was read-only design/source reasoning, without implementation, runtime checks or acquisition.

## Closure

The last width defect is closed. Converted construction now admits width only up to the existing BAND_PIXELS65536 constant, with a named TooLarge refusal before insertion. Nonzero dimensions and checked MAX_PIXELS still apply. The cap is applied even to directly constructed converted frames, so the future upload layer is not relied upon to protect the foundation. FH11 includes supported65536x1 and rejected65537x1/65538x2 cases before insertion or scratch growth. It does not raise the existing band limit or introduce a new budget.

The original three findings remain closed:

- Explicit Packed(Box<PackedColourRecipe>) versus ConvertedVideo with only source ICC presence provides a real exhaustive route without a dummy transform or extra packed box. Converted owner/recipe mismatch refuses Decode, metadata/calibration errors remain consumer-specific, and the selected folder window policy/defaults/refusals remain distinct from the library policy.
- The converted renderer validates row/length/finite input and scratch admission before band-output writes, shares the existing window and byte sink for finite raw values, and has concrete error mappings. Whole displayed-band refusal is separate from selection-local value/ROI checks. Sentinel controls discriminate silent black and partial writes.
- Converted insertion explicitly skips encoded completeness retirement while packed behavior remains. Float capacity and converted facts heaps are charged, float storage never reaches the integer recycler/candidate lists, and reader Arc lifetime is acknowledged. Legacy packed metadata omission is explicitly bounded rather than silently claimed repaired.

The revised migration audit now explicitly includes serve.rs direct sample extraction, packed decode/recycle continuations, colour workspace selection and grey sizing. The former implicit consumer reminder is therefore concrete in the grant scope. Other required owner matches remain preview/colour/value/measure/series-window and held cache/drop/reclaim paths, plus the actual renderer provider/export.

## Adjacent consumer and shape challenge

I traced a directly constructed width65536,height2 frame with the exact131072 RGB entries. Existing rows_per_band computes one row, so both bands are exactly65536 pixels and neither exceeds the bound. The last column of row0 is flat pixel65535, and the last column of row1 is131071. A folder ROI spanning those centres must apply the page-edge-to-index conversion once, select those two pixels through the existing geometry provider, and map the second band's row offset from its own first-row origin. This combines the admitted maximum row width with FH2's cross-row/last-column discriminator and detects a width-times-three or band-relative-stride error without changing the design.

At the folder point boundary, page x==width is handled by the existing endpoint-to-last-cell rule.65536 is exactly representable in f32, so the existing exact-integer conversion does not introduce a new precision failure at this added boundary. A narrower width such as65535 selects one row per band too, while width1 can use up to65536 rows per full band. In general, for0<width<=65536, floor(65536/width)>=1 and rows*width<=65536, proving the claimed whole-row band bound. The constructor's zero-width refusal keeps the division precondition explicit.

FH11's height1 positive is a held-owner/band construction control, not a claim that map_video_planes accepts odd-height4:2:0 inputs. FH3 separately uses actual even-grid plane conversion fixtures. The producer/source qualification precondition remains explicitly deferred, so those controls do not conflict.

Selection-local nonfinite behavior remains coherent with this band model: copying a raw band can retain a nonfinite elsewhere, a finite selected point/ROI can still return, and a display of that entire band refuses before its output is written. Immutable raw owner checks, precise request validation and actual-capacity/Arc controls remain required implementation evidence rather than inferred success from the design.

## Limits

No product, plan, index or tracked report was edited. No tests, builds, browser, GPU, network, security suite, benchmark, timing or memory observation was performed and no agents were spawned. The actual source-generation/admission, planes upload, desired-frame reservation, late seek/forget handling, encoded source/table lease, producer/inflight ownership, worker destination and page cine/inspector lifecycle still need their own concrete design. This report supplies neither those designs nor runtime/whole-source memory evidence. Approval here is limited to readiness of the native held-frame foundation contract and its named controls.
