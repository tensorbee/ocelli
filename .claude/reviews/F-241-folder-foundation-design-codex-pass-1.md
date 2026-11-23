# F-241 folder converted-frame foundation design review

Disposition: not ready for a foundation implementation grant, 3 design defects, 0 suggestions, 0 nits. The single concrete pixel-owner direction is sound. The missing choices below concern the foundation's existing consumers, not the explicitly deferred HTTP/source/playback design.

Reviewed only the final section 'Folder converted-frame foundation, proposed 2026-11-17' in canonical `.claude/plans/F-241-design.md`, beginning at line1156. Observed full file SHA-256 `402a8c6b613848260ff37a5d0b779bfcbc95576956b112e29a13443e68de3e43`. Canonical folder/renderer sources were read, plus the existing video conversion in the supplied query worktree because canonical pixel source lacks it. No implementation, tests or acquisition were performed.

## D1: converted recipe and its consumer policies are not yet concrete

Current colour::recipe at colour.rs:380 returns Option<&ColourRecipe>, and ColourRecipe at :116 requires a ColorTransform, IccStatus and palette_fallback. render_held at preview.rs:1355 assumes that recipe and publishes its palette/ICC flags. Both colour_value_json and colour_statistics take the same recipe. A pixel-owner enum alone therefore does not provide a valid converted dispatch without either making up an image transform or changing the colour-provider contract.

The proposal names a 'converted recipe' and correctly forbids a second matrix/scale/ICC pass, but must state how the converted branch is represented and selected by these actual consumers, what its preview ICC/palette flags mean, and how packed/converted recipe-owner mismatches refuse. It should also bind converted FrameRequest behavior: current colour::draw at :321 refuses presets, window_index, series_window and non-LINEAR functions, defaults128/256 and accepts numeric window/invert. The accepted library video window has a different preset policy. The folder foundation should explicitly choose its own reuse policy rather than silently inheriting whichever branch is easiest.

A bounded resolution is a concrete converted colour path with no dummy ColorTransform, shared raw band/display routing, explicit flags and the selected existing folder request/refusal policy, while keeping packed image behavior unchanged. No new operator decision is needed. Constructor validation must establish nonzero bounded width/height, exact one Rgb per pixel, valid sample identity metadata and the specific outcomes carried in the remaining HeldFrame fields. Reject shape mismatch before any consumer can silently truncate a row. FrameFacts/calibration can be supplied facts rather than designed here, but the constructor must not invent image attributes to satisfy a byte description.

## D2: sharing the byte sink does not define converted display refusal behavior

The required new converted renderer entry is appropriate, but the proposal does not yet specify its shape/finite refusal boundary. Existing colour_bytes_into at cpu.rs:907 validates output length, nonempty whole-row extent, transform source and stored sample domain before mapping. Its private rgb_bytes sink at :1043 calls byte_from_channel at :1162, which maps every nonfinite channel to0. Merely copying RGB, applying ColourWindow and using this sink can therefore silently paint black rather than refuse a nonfinite converted observation.

State the converted entry's exact input/output extent contract and nonfinite policy separately from selection-local readout/statistics. In particular, an unrelated nonfinite pixel must not poison a finite value/ROI, so whole-frame finite rejection at held-owner construction would conflict with the stated raw-query policy. Rendering can define its own whole displayed-band refusal before byte writes, or explicitly choose the existing sink behavior, but the present 'selected nonfinite refuses the complete observation' wording does not settle that distinction. Add named controls for length/whole-row mismatch, nonfinite selected display input, immutable raw storage and window-before-byte clipping. Preserve packed colour's current refusals and share the actual ColourWindow and byte conversion implementation rather than duplicating either formula.

## D3: encoded retirement cannot be deferred past this cache insertion foundation

The proposal says admission must not remove encoded source/sample tables while another consumer needs them, then defers those owners to the future source design. However, current store_frame_with at held.rs:1386 unconditionally calls take_encoded_if_ready after successful insertion. That helper at :2207 removes HeldKey::File once every0..frames key is cached. A converted frame using the current insertion path can therefore retire the video source merely because its frames are all cached, including a single-frame source.

The foundation needs an explicit insertion/retirement discriminator now. For example, converted frame insertion must not trigger the current packed image all-frames encoded retirement rule, while packed image behavior remains unchanged. Its actual source lifetime and outstanding reader/upload ownership can remain deferred. Add a foundation cache control inserting all converted frame indices while retaining the encoded owner, plus the existing packed retirement regression. This does not require designing the HTTP or WebCodecs producer.

## Actual consumers and ownership audit

- preview.rs:674 HeldFrame owns Vec<u8>, description and byte_order separately today. channels(:709), charge(:723), render_held(:1340), grey_from_table(:1486), grey_from_samples(:1533) and fixtures require representation-aware access. Packed-only accessors should refuse converted misuse, not manufacture integer descriptions.
- colour.rs:208 unpack_band, :284 map_band, :313 draw and :380 recipe form the shared colour route. Converted map_band can copy only the checked row span into the existing bounded ColourScratch.rgb. It must retain raw values and avoid whole-band finite rejection for point/ROI calls. Existing BAND_PIXELS65536 and rows_per_band are reusable limits.
- value.rs:301 dispatches via colour::recipe, :352 colour_value_json reads selected cells from mapped bands and refuses any selected nonfinite component. stored_at at :422 is an integer-only consumer that must not reinterpret converted memory.
- measure.rs:315 converts folder page-edge points to Index exactly once. Its region/calibration providers determine membership and full geometric area. colour_statistics at :656 reads only selected RGB, uses shared population roi_statistics and paddingExcluded0. Retaining this existing folder path does not imply the library query bitset or allocation policy has been integrated. These current folder statistics intentionally have their existing three sample vectors.
- series_window.rs:338 fold accesses integer description/sample bytes but first requires Recipe::Monochrome. Converted colour must remain ineligible, without changing packed image automatic-window semantics.
- held.rs:339 CachedFrame::drop, :1386 insertion, :2023 keep_buffer_if_room, :2160 reclaim/discard and :2199 reclaim_owned currently operate on integer Vec<u8>. Every path needs an exhaustive owner match so floats are dropped, never sent to Sender<Vec<u8>>, free-byte accounting or byte retirement. Refused cache insertion still returns an Arc for its own response, so release means final reader drop, not claiming immediate deallocation while that Arc remains live.
- crates/ocelli-render/src/cpu.rs:907 and src/lib.rs:105 are the actual renderer implementation/export seams. The named converted entry must be consumed by the viewer, not a forwarding-only API with a duplicate viewer byte formula.

The proposed capacity-times-size charge is correct for Vec<Rgb>. Preserve the distinction between length and capacity, including excess capacity and active readers. Current HeldFrame::charged_bytes counts sample capacity, struct, ValueFacts and ColourRecipe heaps, but FrameFacts has owned strings/corner data which its own comment explicitly says are currently uncharged. The phrase 'existing owned metadata heaps' should identify whether this foundation now adds those charges or means the existing charged heap set. Do not accidentally claim all metadata heaps were already charged, or alter packed admission policy as an unrecorded side effect. This is a charge-scope clarification to address with the construction/owner contract above.

## Representation and controls that are already sound

The supplied pixel implementation's ColorTransform::map_video_planes takes &mut[Rgb], validates even whole-row4:2:0 plane/depth shape and writes converted triples. Rgb is three f32 channels, so moving its Vec is the correct owner boundary. Reinterpreting Vec<u8> or rebuilding an integer description cannot substitute for this. No wasm dependency is needed in the native viewer.

FH1/FH2's3x2 fixture is a useful independent raw oracle: R15/population sd5, G30/10, B148.25/151.75 with extrema-3.5 and300. Folder point/ROI coordinates must use the existing floor/edge and half-pixel conversion once rather than copying library Index coordinates. A last-column ROI spanning rows is essential to discriminate row stride. FH3 appropriately checks the actual8/10-bit studio/full-range conversion output moved into the held owner, rather than inventing a second conversion. FH4 should observe actual owner capacity and final Arc release, with no float recycler. FH5 preserves mono/RGB/palette/ICC callers. FH6 must fail a raw readout assertion, not merely change rendered bytes.

The foundation's constructor/window/refusal and retirement cases above need explicit additions to these controls. They can be tested directly with native held frames and cache owners without a new endpoint, decoder or browser flow.

## Scope limits

No new transport, upload generation, source reservation, late seek/forget response, encoded-source protocol, page worker destination, cine/UI or complete folder playback design is demanded or supplied by this review. Those remain explicitly deferred. No patient payloads, banned sources, F273 plan, browser, GPU, builds, runtime checks, security suites, performance or memory measurements were accessed or executed. No product/index/plan changes or subagents were used. This temporary report is bounded design review, not a parallel sprint plan or implementation approval.

## Coordinator rulings

All3 design defects require revision before a foundation grant. The next
canonical revision makes the converted recipe/consumer policies concrete,
separates renderer whole-band refusal from selection-local raw checks and
adds the explicit converted encoded-retirement guard. It also names the
existing packed facts charge omission and the converted charge/reader scope.
The revised text needs independent closure review. No code or full source/HTTP
design is approved by these rulings.
