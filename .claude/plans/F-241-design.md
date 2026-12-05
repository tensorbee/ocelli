# F-241, DICOM video in the folder viewer and @ocelli/core

**Status**: approved
**Epic ref**: E4.11
**Sprint**: S47
**Estimate**: 12w

Story row, `docs/sprints/BACKLOG.md`: "DICOM video in the folder viewer and @ocelli/core: the MPEG-2, MPEG-4 AVC/H.264 and HEVC/H.265 transfer syntaxes known to the codec registry, the stream demuxed in Rust, YBR_PARTIAL_420 converted once in ocelli-pixel, each frame shown and stepped exactly by the stream's own sample table with window, invert, readout and statistics on the decoded frame, better than cornerstone3D 5.8.2 on measured axes, and every stream this build cannot decode refused by name". Layer All, depends on F-214, F-223, F-231 and F-239, milestone M20.

`allocation.json` notes: "Decided by the operator on 2026-11-07: file a video story now. Ocelli refuses YBR_PARTIAL_420 by name after F-239, and no decoder handles the video transfer syntaxes. cornerstone3D 5.8.2 is the floor and Ocelli must be better on a stated measured axis. Questions 1 to 9 answered by the operator on 2026-11-07: WebCodecs in a worker for both targets, no shipped software H.264 or HEVC decoder, MPEG-2 decoded in Rust by F-242, the stream's colour description first, the VideoFrame held in the worker accepted as D-32, one F-ID in two parts."

**Why E4.11 and not E4.9.** E4 is the codec epic, where F-229 took E4.10. E4.9 is free in the allocation but is the dependency F-145 declares as `E4.9 (UNRESOLVED)`, a recorded defect that `scripts/backlog_check.py` keeps declared on purpose. Taking E4.9 would silently resolve F-145 onto this story, which is the repointing the "Recorded defects" table exists to refuse. The milestone is M20, as F-229's is, because the consumer is the folder viewer.

**Why S47.** Every dependency is in S46, and `docs/sprints/SPRINT_PLAN.md` never places a story at or before the sprint holding what it depends on. F-239 and F-214 are still pending and the folder viewer chain integrates in order, so S46 cannot hold it. S47 holds 14w today, F-120 at 8w and four small stories, and this story takes it to 26w. If F-239 carries out of S46, this story moves with it, and the lead says so at S47's opening rather than starting it on an unmerged colour route.

The operator answered questions 1 to 9 on 2026-11-07. Every answer is applied below and recorded under "Decided by the operator on 2026-11-07". The plan is approved. Its deviation row is D-32 in `docs/hld/DEVIATIONS.md`, and the patent rule of question 3 is the section "Patents, and the video decoders a shipped artefact may contain" in `docs/SOURCE-POLICY.md`, both written in the approving change. The Rust MPEG-2 decoder of question 4 is its own story, F-242, filed in the same change with a draft plan. The story is one F-ID in a library part and a viewer part under "Dependencies, write ownership and resources". Every path and line below was read on `sprint/s46` at 05d9aca2. The cornerstone3D citations are the shipped ESM under `tools/oracle/node_modules/@cornerstonejs/`, version 5.8.2 in each `package.json`. dwv, Horos and Grok were not opened.

## Normative source, transcribed

### HLD section 21, codec registry, `docs/hld/18-codec-registry.md`

```text
Explicit runtime registration, not the inventory crate - inventory does not work on WebAssembly, which is precisely why dicom-rs's own plugin registry is unavailable there. Explicit registration is also what lets a native build link C codecs the browser build cannot.

pub trait Decoder: Send + Sync {
    fn transfer_syntaxes(&self) -> &'static [&'static str];
    /// Decode one frame into `out`. Must not allocate.
    fn decode(&self, src: &[u8], desc: &FrameDesc, out: &mut [u8])
    -> Result<(), CodecError>;
}

JPEG-LS has no credible pure-Rust path, the registry design deliberately allows a JS-side bridge to @cornerstonejs/codec-charls as a registered decoder, so choosing that route costs an adapter rather than a redesign.
```

The HLD's dash in the first line is an em-dash in the source and the semicolon in the last line is the source's, both rewritten here only to satisfy `scripts/prose_check.py` over this file. `docs/hld/` holds the exact text.

### HLD sections 5 and 6, `docs/hld/04-boundary-and-data-path.md`

```text
5.2 Bulk - raw bytes into linear memory, downward
The core allocates and returns a pointer and length, JavaScript builds a typed-array view immediately before writing and discards it after.

Figure 2 - One hop disappears and one constraint disappears with it. Decoded frames stop becoming JavaScript objects, and a single GPUDevice replaces the pooled WebGL contexts cornerstone works around with an entire rendering-engine variant.
```

Decision D3, `docs/hld/11-decision-log.md:24`: "Pixels never cross the boundary | Decode in wasm, render in JS | The main architectural gain".

### HLD section 18, `docs/hld/15-lut-chain.md`

Stage 4 is "Palette / ICC, Display to RGB", implemented once in `ocelli-pixel`. D-23 keeps a three-sample frame out of stages 1 to 3, and D-29 windows and inverts colour per channel after stage 4, following cornerstone3D 5.8.2.

### Appendix B, `docs/hld/B-parity-surface.md:24`

"Viewport types | 12 | STACK, ORTHOGRAPHIC, PERSPECTIVE, VOLUME_3D, PLANAR, VIDEO, WHOLE_SLIDE, ECG and _NEXT variants".

### DICOM PS3.6 2026d, Table A-1, read at dicom.nema.org on 2026-11-07

| UID | Name |
|-----|------|
| 1.2.840.10008.1.2.4.100 | MPEG2 Main Profile / Main Level |
| 1.2.840.10008.1.2.4.100.1 | Fragmentable MPEG2 Main Profile / Main Level |
| 1.2.840.10008.1.2.4.101 | MPEG2 Main Profile / High Level |
| 1.2.840.10008.1.2.4.101.1 | Fragmentable MPEG2 Main Profile / High Level |
| 1.2.840.10008.1.2.4.102 | MPEG-4 AVC/H.264 High Profile / Level 4.1 |
| 1.2.840.10008.1.2.4.102.1 | Fragmentable MPEG-4 AVC/H.264 High Profile / Level 4.1 |
| 1.2.840.10008.1.2.4.103 | MPEG-4 AVC/H.264 BD-compatible High Profile / Level 4.1 |
| 1.2.840.10008.1.2.4.103.1 | Fragmentable MPEG-4 AVC/H.264 BD-compatible High Profile / Level 4.1 |
| 1.2.840.10008.1.2.4.104 | MPEG-4 AVC/H.264 High Profile / Level 4.2 For 2D Video |
| 1.2.840.10008.1.2.4.104.1 | Fragmentable MPEG-4 AVC/H.264 High Profile / Level 4.2 For 2D Video |
| 1.2.840.10008.1.2.4.105 | MPEG-4 AVC/H.264 High Profile / Level 4.2 For 3D Video |
| 1.2.840.10008.1.2.4.105.1 | Fragmentable MPEG-4 AVC/H.264 High Profile / Level 4.2 For 3D Video |
| 1.2.840.10008.1.2.4.106 | MPEG-4 AVC/H.264 Stereo High Profile / Level 4.2 |
| 1.2.840.10008.1.2.4.106.1 | Fragmentable MPEG-4 AVC/H.264 Stereo High Profile / Level 4.2 |
| 1.2.840.10008.1.2.4.107 | HEVC/H.265 Main Profile / Level 5.1 |
| 1.2.840.10008.1.2.4.108 | HEVC/H.265 Main 10 Profile / Level 5.1 |

Sixteen UIDs. Both HEVC UIDs permit multiple fragments under PS3.5 8.2.10 and 8.2.11. They have no separate `.1` UID. Table A-1 also lists `1.2.840.10008.1.2.7.1` to `.7.3`, SMPTE ST 2110-20 video and 2110-30 audio, which belong to DICOM Real-Time Video, PS3.22, and are not stored in a Part 10 file. They are out of scope.

### DICOM PS3.5 2026d, sections 8.2.5 to 8.2.12, read at dicom.nema.org on 2026-11-07

Re-read for the approving change on 2026-11-07, which added the 8.2.5 container sentence and 8.2.6 below. The draft took 8.2.5 to name no container, and it does name them. Section titles: 8.2.5 MPEG2 MP@ML, 8.2.6 MPEG2 MP@HL, 8.2.7 H.264 High Profile Level 4.1, 8.2.8 H.264 High Profile Level 4.2, 8.2.9 H.264 Stereo High Profile Level 4.2, 8.2.10 HEVC Main Profile Level 5.1, 8.2.11 HEVC Main 10 Profile Level 5.1, 8.2.12 constraints for audio in AVC and HEVC bit streams. As read, through the site's own summary, and to be checked against the text by AC20:

```text
8.2.5   Photometric Interpretation YBR_PARTIAL_420 for multi-component,
        MONOCHROME2 for single component. Bits Allocated 8, Bits Stored 8,
        High Bit 7, Planar Configuration 0. Non-fragmentable: one Fragment
        shall contain the whole MPEG2 stream. Fragmentable: the stream may be
        segmented into multiple Fragments. Basic Offset Table empty. Rows,
        Columns, Cine Rate (0018,0040) and Frame Time (0018,1063) or Frame
        Time Vector (0018,1065) shall be consistent. 720 by 480 or 720 by 576.
        "The container format for the video bit stream is not constrained.
        For example, it may MPEG-2 Transport Stream (MPEG-TS), MPEG-2 Program
        Stream (MPEG-PS), MPEG-2 Elementary Stream (MPEG-ES), MPEG-2
        Packetized Elementary Stream (MPEG-PES)" or MP4.
8.2.6   As 8.2.5 for MP@HL. Rows 720 or 1080, Columns 1280 if Rows is 720
        and 1920 if Rows is 1080. The same container sentence and the same
        precedence sentence.
8.2.7   The container format for the video bit stream shall be MPEG-2
        Transport Stream, a.k.a. MPEG-TS, or MPEG-4, a.k.a. MP4 container.
        Photometric Interpretation shall be YBR_PARTIAL_420. Bits Allocated 8,
        Bits Stored 8. At most 1920 by 1080. Interlace at the maximum
        resolution is supported at a field rate of 50 Hz or 60 Hz. At most
        2^31 - 1 frames. Audio follows 8.2.12.
8.2.8   "When decompressing, should the characteristics explicitly specified
        in the compressed data stream be inconsistent with those specified in
        the DICOM Data Elements, those explicitly specified in the compressed
        data stream should be used to control the decompression."
8.2.11  Photometric Interpretation YBR_PARTIAL_420. Bits Allocated 16,
        Bits Stored 10. Container MPEG-TS or MP4. The same precedence sentence.
```

### DICOM PS3.3 2026d, C.7.6.3.1.2, YBR_PARTIAL_420, read at dicom.nema.org on 2026-11-07

```text
Pixel data represent a color image described by one luminance (Y) and two
chrominance planes (CB and CR). This photometric interpretation may be used
only when Samples per Pixel (0028,0002) has a Value of 3. The CB and CR values
are sampled horizontally and vertically at half the Y rate and as a result
there are four times less CB and CR values than Y values. Planar Configuration
(0028,0006) shall be 0. Shall only be used for pixel data in an Encapsulated
(compressed) format.

Y  = + .2568R + .5041G + .0979B + 16
CB = - .1482R - .2910G + .4392B + 128
CR = + .4392R - .3678G - .0714B + 128

This Photometric Interpretation is primarily used with MPEG compressed bit
streams.
```

These are the same forward equations `crates/ocelli-pixel/src/color.rs:448` inverts for `YBR_PARTIAL_422`, and the inverse there is computed once in `f64` from them.

### What the HLD does not give

No HLD section mentions video, MPEG, H.264, HEVC or `YBR_PARTIAL_420`. `grep -n -i 'video\|mpeg\|h\.264\|hevc' docs/hld/*.md` finds only Appendix B's VIDEO viewport type. Everything below about streams, containers and decode routes is the lead's.

## What the specification does not cover

1. **A stream is not a frame.** HLD 21's `Decoder` decodes one frame from its own bytes and must not allocate. A video frame depends on earlier frames of its group of pictures, so no frame of a video stream can be decoded alone. The registry gains the sixteen UIDs as known syntaxes, and a separate stream interface beside `Decoder`, `VideoStream`, owns the demuxed sample table and a decode session. `Registry::capability` reports a video syntax as available only through that interface, so a caller of `decode_frame` gets a named refusal rather than a wrong frame.
2. **Extraction.** The stream is the concatenation of every fragment of Pixel Data after the Basic Offset Table item. MPEG-2 and AVC require one fragment for their non-fragmentable UIDs and allow multiple fragments for their `.1` UIDs. The two HEVC UIDs allow multiple fragments. The MPEG-2 encoder must write an empty table. The decoder accepts both populated and empty tables under PS3.5 A.4 note 2 and leaves their item values out of the concatenated bytes.
3. **Containers.** By PS3.5 8.2.7 an H.264 or HEVC stream is in MP4 or MPEG-TS. By 8.2.5 and 8.2.6 an MPEG-2 stream may be in MPEG-TS, MPEG-PS, MPEG-ES, MPEG-PES or MP4, so this story's demuxer reads an MPEG-2 elementary stream inside MP4, MPEG-TS or a bare elementary stream, and F-242 adds the program stream and a bare PES with its decoder. Real files also carry a bare Annex B elementary stream, which the lead has seen and not measured. A demuxer in Rust, in `ocelli-codec`, reads the MP4 sample table (`moov`, `trak`, `stsd` with `avcC` or `hvcC`, `stts`, `ctts`, `stss`, `stsz`, `stsc`, `stco` or `co64`), the MPEG-TS PAT, PMT and PES timestamps, and an Annex B stream by its start codes and slice types. Its output is one table, a sample per displayed frame with its byte range, its presentation time, its decode order and whether it is a random access point. No container crate is added.
4. **Which frame is frame N.** Frame N is the N-th sample in presentation order of that table. It is never derived from a time multiplied by a frame rate. Number of Frames `(0028,0008)` that disagrees with the table is reported, and the table wins by PS3.5 8.2.8's precedence sentence.
5. **Timing.** Cine plays each sample at its own presentation time from the stream. Frame Time, Frame Time Vector and Cine Rate are read through F-192's `read_timing` and compared with the stream, and a disagreement is reported on the page, without changing which frame is shown.
6. **Colour.** PS3.3 C.7.6.3.1.2 gives one studio-range matrix, the BT.601 form of the `YBR_PARTIAL_422` equations. An HD H.264 stream usually signals BT.709 matrix coefficients in its VUI, and PS3.5 8.2.8 says the stream's characteristics should control decompression. These give different pixels for the same file, and neither choice is visible in a screenshot. **Decided by the operator, question 5:** the stream's signalled colour description when present, PS3.3's BT.601 equations otherwise, shown in the inspector, per PS3.5 8.2.8. Applied by the lead as follows. The description read is the H.264 or HEVC VUI `matrix_coefficients` and `video_full_range_flag`, or the MP4 `colr` box of type `nclx` when the VUI has none. `matrix_coefficients` 1 selects BT.709, 5 and 6 select BT.601, and 2, unspecified, or an absent description selects PS3.3's equations. A full-range flag of 1 selects the full-range form of the signalled matrix. Any other value, BT.2020 among them, is refused by name with the value in the sentence rather than drawn through a matrix it does not signal. The inspector names the matrix, the range and where each came from.
7. **Chroma upsampling.** PS3.3 says only that chroma is sampled at half rate in both directions. The conversion replicates each chroma sample across its 2 by 2 block, as F-030 replicates 4:2:2 chroma across its pair, so the arithmetic is exact and hand-computable. A browser's `<video>` path filters chroma, and the difference is measured, AC16, and recorded under D14, never scored.
8. **Bit depth.** HEVC Main 10 gives 10-bit samples in 16-bit words. The studio-range offsets and excursions at `n` bits are the 8-bit ones multiplied by `2^(n - 8)`, Y black at `16 * 4 = 64` and chroma zero at `128 * 4 = 512` for `n = 10`, the quantisation rule of ITU-R BT.709 Part 4 and BT.601, which AC20 checks against the text. The conversion runs at the stream's bit depth with those offsets, and F-239's display scaling rule, shift by `n - 8` with `n` Bits Stored, applies after it, so a 10-bit sample is shifted right by two bits. The draft applied the 8-bit equations to 10-bit samples, which would put black at code 64 of 1023.
9. **Stereo and 3D syntaxes.** `.105` carries frame-packed 3D in a 2D frame, which is drawn as stored with a sentence saying it is frame-packed. `.106` carries a base view any High Profile decoder decodes and a second view it does not, so the base view is drawn with a sentence naming the missing view.
10. **Audio.** PS3.5 8.2.12 lets a stream carry audio. Audio is not played, and the page says the file has an audio track. cornerstone3D 5.8.2 mutes by default and has no other audio handling.
11. **Interlace.** An interlaced H.264 stream at 1080 lines is decoded to frames as the decoder outputs them, and the page names it interlaced. No deinterlacing is applied.
12. **Memory.** A decoded 1920 by 1080 4:2:0 8-bit frame is 3,110,400 bytes, so a two-minute clip at 30 frames per second is about 11 GB decoded. Decoded frames are held in F-216's bounded cache and F-231's session cache under their budgets, keyed by F-224's content id with the sample index. A frame evicted is decoded again from the nearest random access point before it, so the cold reference measures one group of pictures with its production reorder drain, as AC24 specifies.
13. **Patents.** `docs/SOURCE-POLICY.md` governed copyright only until this story's approving change. **Decided by the operator, question 3:** that change adds the section "Patents, and the video decoders a shipped artefact may contain", which says no shipped artefact contains a software H.264 or HEVC decoder and that those codecs are decoded through the browser's or the platform's decoder. This story ships none, AC21's `cargo tree` listing and AC27 check that no decoder crate entered either graph. The section records that the operator may take counsel and that it is not legal advice. MPEG-2 is F-242's, whose plan carries the patent assessment the policy section points to.

## Problem and reproducer

A DICOM file with transfer syntax `1.2.840.10008.1.2.4.102` and Photometric Interpretation `YBR_PARTIAL_420`, opened in the folder viewer today, stops at `photometric_of` in `crates/ocelli-dicom/src/frame_open.rs:451` to `:468`, which returns `FrameOpenError::Photometric` for any code but the nine it names, and the page shows "an image attribute is missing or not usable". After F-239 the same file is refused by name, F-239 plan item 3 and its floor table row "YBR_PARTIAL_420 ... Refused by name ... The gap closes with a video decoder story". The transfer syntax itself is not in `KNOWN_TRANSFER_SYNTAXES`, `crates/ocelli-codec/src/registry.rs:21` to `:36`, so `Registry::capability` reports it unknown rather than known and unavailable. `@ocelli/core` has no video route, and the shipped wasm module does not reach `ocelli-codec` at all, `docs/lld/codecs.md:18` to `:19`.

## What cornerstone3D 5.8.2 does, read from its code

Every row was read in the shipped ESM. Lines marked inference are the lead's reading, not code observed.

- **It never decodes video.** `dicom-image-loader/dist/esm/imageLoader/decodeImageFrame.js:24` to `:61` has no MPEG, H.264 or HEVC case and rejects with "No decoder for transfer syntax ..." at `:61`, and the worker does the same at `decodeImageFrameWorker.js:277`. `shared/decoders/` holds no video decoder.
- **It hands a URL to an HTML `<video>` element.** The legacy `core/dist/esm/RenderingEngine/VideoViewport.js:172` to `:176` creates a `<video>`, never attached to the page, with `muted`, `loop`, `autoplay` and `crossOrigin = 'anonymous'`, and `renderFrame` paints it into the viewport canvas with `ctx.drawImage` at `:122`. The `VIDEO_NEXT` path, `GenericViewport/Video/HtmlVideoRenderPath.js:8` to `:25`, appends a real `<video>` element to the page instead.
- **The URL is the server's `/rendered` resource.** `core/dist/esm/utilities/VideoUtilities.js:60` to `:80` takes `IMAGE_URL.rendered`, or rewrites a `wadors:` image id containing `/frames/` to `/rendered`, and `loadVideoStreamMetadata` throws "Video Image ID ... does not have a rendered video view" when it has neither, `:43` to `:45`. The wadouri metadata provider has no `IMAGE_URL` module. Inference: a local file or a `wadouri:` video fails unless the application registers its own URL, and MPEG-2 plays only when the server transcodes it, because no browser plays MPEG-2 in a `<video>` element.
- **Which syntaxes count as video.** `metadata/dist/esm/utilities/isVideoTransferSyntax.js:2` to `:19`, the same sixteen UIDs as PS3.6. `isVideoInstance` also treats Secondary Capture with 90 or more frames as video.
- **Frame identity is time times rate.** `setFrameNumber(frame)` sets `currentTime` to `(frame - 1) / this.fps`, `VideoViewport.js:351` to `:353`, and the current frame is `1 + Math.round(currentTime * this.fps)`, `:630` to `:635`. `fps` comes from Cine Rate, Recommended Display Frame Rate or `1000 / Frame Time`, `VideoUtilities.js:54` to `:56`, never from the stream. The new path seeks only when the drift exceeds half a frame, `HtmlVideoRenderPath.js:82` to `:86`.
- **Cine assumes 24 frames per second.** `tools/dist/esm/utilities/cine/playClip.js:258` to `:285` plays a video by `setPlaybackRate(fps / 24)`.
- **Window is a CSS filter, and not a window.** `setVOI` sets `canvas.style.filter` to an SVG `feColorMatrix` built by `Viewport.js:116` to `:139`, scale `(upper - lower + 1) / 255` and offset `lower / 255`, in `linearRGB`. `setWindowLevel(ww = 256, wc = 128)` gives `lower = wc - ww / 2`, `upper = wc + ww / 2 - 1`, `VideoViewport.js:514` to `:519`. A LINEAR window scales by about `255 / width` and offsets by about `-lower / width`, so this matrix narrows the output where a window widens it. The `VIDEO_NEXT` path stores `voiRange` and `invert` and nothing in its render path reads them, inference from a search.
- **No invert, rotation or flip on the legacy path.** `VideoViewportProperties` has no `invert` field, and `getRotation` returns 0 at `:99`.
- **Pixel readback is the browser's RGBA.** `getScalarData` draws the current video frame into a temporary canvas and reads `getImageData`, `:437` to `:447`, cached by the frame number computed above. ROI statistics use it. Inference: the readback is browser-converted and colour-managed RGBA, and the CSS window is not applied to it.
- **Annotations and segmentation.** Annotations reference `/frames/N`, and a labelmap draws on video through `CanvasActor`, `tools/dist/esm/stateManagement/segmentation/helpers/getViewportLabelmapRenderMode.js:40` to `:45`.
- **Audio.** Muted by default, nothing else.
- **YBR_PARTIAL_420 in the image loader.** `convertColorSpace.js:23` to `:26` copies it as RGB on the decoder's word, which never applies, because no decoder produces it.

## Routes, weighed

Three routes, and one mixed. Each is weighed against D2, D3, D5, HLD 6, the size budget, the native folder viewer and the source policy.

| Route | Library in the browser | Folder viewer | D3 and HLD 6 | Size | Source policy and patents | Availability |
|-------|------------------------|---------------|--------------|------|---------------------------|--------------|
| A. Browser decoder, WebCodecs `VideoDecoder` in a worker, frames copied into Ocelli's memory | Decodes in the core worker, planes copied into linear memory by channel 2's pattern | The page decodes in a page worker and posts the planes to the local process, which holds them like any decoded frame | No pixel reaches the main thread. A `VideoFrame` is a JavaScript object holding decoded pixels for the length of one `copyTo`, which HLD 6 says should not exist. A deviation | `web-sys` bindings and the Rust demuxer in the shipped module, measured, AC21 | No dependency. The browser vendor's decoder and the vendor's licence | H.264 in Chrome, Edge, Safari and Firefox. HEVC where the platform decodes it. **MPEG-2 nowhere**, because the WebCodecs codec registry has no MPEG-2 entry |
| B. A Rust decoder | Compiled into wasm | Compiled into the local process | Satisfied fully | Unknown and large. No H.264 decoder was found ready: `oxideav-h264` 0.1.11 says "no decode/encode functionality yet" on crates.io. `rust_h265` 0.4.1, MIT OR Apache-2.0, first published 2026-04-22, claims HEVC Main and Main 10. `openh264` 0.9.9 binds Cisco's C library, BSD-2-Clause, which the wasm build would compile from C | A software H.264 or HEVC decoder in a published npm module and binary, the case question 3 asks about. Each crate needs a SOURCE-POLICY row | Every tier and every browser, MPEG-2 only if someone writes it |
| C. The platform decoder | Not applicable | VideoToolbox on macOS, Media Foundation on Windows, VA-API or nothing on Linux | Satisfied | Native only | The OS vendor's licence. FFI is `unsafe` outside the two permitted files, and a VideoToolbox binding brings `objc2`, which F-238 removes from the shipped native build | Three decoders with three behaviours, and no Linux guarantee |
| D. cornerstone3D's route, a `<video>` element on the main thread | Main thread plays a URL | The local process serves the stream as a URL | Pixels never enter the core, so window, invert, readout and statistics are not Ocelli's arithmetic | Nothing | No dependency | As A, and frame identity is the browser's `currentTime` |

**Decided by the operator, questions 1 and 2: A for both targets.** The library decodes through WebCodecs `VideoDecoder` in the core worker, the stream demuxed in Rust, the frames copied into wasm memory and the colour converted in `ocelli-pixel`. The folder viewer runs the same WebCodecs route in a page worker that posts the frames to the local process. The lead's reasoning, kept: A is the only route that ships no patent-encumbered decoder, adds no dependency, keeps every pixel operation in `ocelli-pixel` once, and exists on every browser Ocelli supports for H.264. Its cost is one deviation from HLD 6 and the per-frame copy, which AC22 to AC25 measure against cornerstone. B for H.264 and HEVC is now refused by `docs/SOURCE-POLICY.md`, question 3. B for MPEG-2 is F-242, question 4. C contradicts F-238 and the `unsafe` rule. D is the floor, and matching it alone would not be better on any axis.

## Scope, API and compatibility

In scope, on the recommended route:

- `ocelli-codec`: the sixteen UIDs join `KNOWN_TRANSFER_SYNTAXES`, a new `video` module with `VideoContainer` (`Mp4`, `MpegTs`, `AnnexB`, `Mpeg2Es`), `demux(&[u8], VideoCodec) -> Result<SampleTable, VideoError>`, and `SampleTable` with `samples()`, each `Sample { range, pts, decode_index, random_access }`, `codec_config()` giving the WebCodecs codec string and description record (`avcC` or `hvcC`), coded size, the colour description of item 6 read from the SPS VUI or the `colr` box, and whether audio or interlace is present. `Registry::capability` reports the video syntaxes through `Capability::Stream`, and `decode_frame` refuses them with `CodecError::StreamSyntax`.
- `ocelli-dicom`: `video_stream(metadata, pixel_data) -> Result<VideoStreamBytes, FrameOpenError>`, the concatenated fragments, and `YBR_PARTIAL_420` accepted by `photometric_of` for the sixteen video syntaxes only, with every other syntax refusing it by name as F-239 does.
- `ocelli-pixel`: `ColorSpace::YbrPartial420`, the 4:2:0 replication and the PS3.3 inverse already in `color.rs`, plus the BT.709 inverse and the full-range forms of both matrices selected by item 6, each computed once in `f64` and rounded once to `f32`. The input is three planes, `I420`, `NV12` or `I420P10`, the formats WebCodecs reports, and any other format is refused by name.
- `ocelli-wasm`: a worker-side bridge that configures `VideoDecoder` from `codec_config`, checks `VideoDecoder.isConfigSupported` first and reports unavailable when it is false, feeds `EncodedVideoChunk`s in decode order from a random access point, and copies each output `VideoFrame`'s planes into a buffer the core allocated, closing the frame in the same task in a `finally`, D-32. No `VideoFrame` is posted, transferred or returned to the main thread. `wasm-bindgen` stays in this crate only.
- `@ocelli/core`: a video source on the stack viewport, `loadVideo(instance)` or a DICOMweb instance, with `play`, `pause`, `setPlaybackRate`, `setLoop`, `setFrameRange`, `setFrame(n)` and the existing frame events through the ring. A DICOMweb source reads the bulk Pixel Data stream. The server's `/rendered` resource is not read, because question 4 was answered with a Rust MPEG-2 decoder rather than cornerstone's route, and a server offering only `/rendered` is a named gap in the floor table.
- Folder viewer: a page worker running the same decode, posting planes to a new `/video-frame` route of the local process, which holds the converted frame under F-216's cache and serves `/preview`, `/value` and `/measure` on it as on any frame. Cine plays the held frames at the stream's presentation times. The inspector names the container, codec, profile, colour description, audio, interlace and any disagreement between the stream and the DICOM attributes.
- Refusals by name: MPEG-2 decode until F-242, with a sentence naming that story, a stream in MPEG-PS or a bare PES until F-242, a colour description outside item 6's set, HEVC where `isConfigSupported` is false, an unsupported container, a sample table that does not parse, a decoded format outside the three planes, and a coded size above F-239's `MAX_PIXELS`.

Non-goals: audio playback, deinterlacing, the second view of `.106`, segmentation drawn on a video frame, SMPTE ST 2110 and DICOM-RTV, encoding, Secondary Capture treated as video by frame count, which cornerstone does and PS3.6 does not, a software H.264 or HEVC decoder in any shipped artefact, which `docs/SOURCE-POLICY.md` now refuses, the MPEG-2 decoder, which is F-242, the DICOMweb `/rendered` resource, and a GPU colour conversion on tiers A and B.

## Consumer and provider map

| Consumer / entry point | Concrete provider | Caller context / policy | Observable output |
|------------------------|-------------------|-------------------------|-------------------|
| Folder viewer scan and inspect | `ocelli_dicom::video_stream`, `ocelli_codec::video::demux` | Once per file | Codec, container, sample count, colour description, or a named refusal |
| Folder viewer page worker | WebCodecs `VideoDecoder` | Decode order from a random access point | Planes posted to `/video-frame` |
| Local process held frame | `ColorTransform` with `YbrPartial420`, F-239's `DisplayScale` and `ColourWindow` | Once per held frame, window per draw | Display bytes, R, G and B readout and statistics |
| Library worker | `ocelli-wasm` bridge, same demux and same `ColorTransform` | One decoder per stream per worker, D5 | Frames committed through F-231's session cache |
| `@ocelli/core` video source | The bridge, through commands down and events up | Exact frame by sample index | `frame` events with the sample index |
| Registry callers of `decode_frame` | `Registry::capability` | Unchanged for the fifteen image syntaxes | `CodecError::StreamSyntax` for a video syntax |
| Oracle | `tools/oracle` | Headless Chromium has no H.264 decoder | No golden row, declared in `tools/oracle/unsupported.json` |

## State transitions and invariants

| Entry point / starting state | Input or event | Resulting state and output | Refusal and preserved state |
|------------------------------|----------------|----------------------------|-----------------------------|
| Folder scan | A video file | Listed as video with its sample count | A demux failure lists it with the named reason |
| Opened, nothing decoded | `setFrame(n)` | Decode from the random access point at or before `n` to `n`, sample `n` shown | Out of range is refused, the shown frame is kept |
| Playing | Frame `n + 1` not yet decoded at its presentation time | The frame stays on `n` and a late count increments | No frame is skipped silently, the count is what AC23 reports |
| Playing | `pause` then `setFrame(m)` | Sample `m` shown, decoder flushed and reset to `m`'s random access point if `m` is outside the decoded window | A stale decode output for the previous position is dropped by its generation |
| Any | Decoder error event | Video unavailable with the decoder's reason | The last shown frame stays, a retry reconfigures once |
| Any | Window drag | F-239's colour window on the held converted frame | No decode |

Invariant: frame `n` shown, read out, measured and annotated is the same sample `n` of the table.

## Ownership, commit and recovery

| Resource or visible state | Acquired or staged by | Lifetime identity | Observable commit point | Failure and duplicate-operation behavior |
|---------------------------|-----------------------|-------------------|-------------------------|------------------------------------------|
| `VideoDecoder` | The worker bridge | One per open stream, with a generation | `configure` accepted | Closed on release, error or reconfigure. A second `setFrame` to the same `n` returns the held frame without decoding |
| `VideoFrame` | The decoder's output callback | One output | `copyTo` resolved into the core's buffer | Closed in a `finally`, so an exception never leaks a frame |
| Plane buffer | The core, channel 2 | Allocation, with a generation | The core accepts the planes for sample `n` and generation `g` | A buffer for a stale generation is released unused |
| Held converted frame | F-216's cache, F-231's cache | Content id and sample index | Inserted | Evicted by budget and decoded again on demand |

## Numbered acceptance inventory

Hand-computed values use PS3.3 C.7.6.3.1.2's forward equations inverted in `f64`, the 2 by 2 chroma replication of item 7, and the tier C byte rule, then F-239's colour window. The synthetic clips are written by `scripts/corpus_synth.py` with ffmpeg, a host tool under `docs/SOURCE-POLICY.md`'s "What a dependency is", run and never read, and each frame `n` carries `n` as a 16-bit code in eight 16 by 16 blocks, so a frame's identity can be read back from its pixels.

| ID | Trigger and expected behavior | Test / observation | Wrong implementation rejected | Evidence stage / owner |
|----|-------------------------------|--------------------|-------------------------------|------------------------|
| AC1 | The sixteen UIDs are known, report `Capability::Stream`, and `decode_frame` refuses each with `CodecError::StreamSyntax`. The fifteen image syntaxes are unchanged | `crates/ocelli-codec/tests/registry.rs` | A video syntax decoded as one frame, or left unknown | implementation |
| AC2 | Extraction: one fragment, and a `.1` stream in three fragments, give the same bytes | `crates/ocelli-dicom/tests/video_stream.rs` | Dropping the last fragment, or keeping the empty offset table | implementation |
| AC3 | MP4 demux of a synthetic 64 by 64 H.264 clip of 60 frames with B-frames and a group of 12: 60 samples, presentation order differs from decode order exactly as the `ctts` box says, random access at 0, 12, 24, 36 and 48 | `crates/ocelli-codec/tests/video_demux.rs` | Taking decode order as display order, or `stss` as zero-based | implementation |
| AC4 | MPEG-TS and Annex B demux of the same clip give the same sample table as AC3 | same | A PES timestamp wrap or a missing start code | implementation |
| AC5 | MPEG-2 elementary stream demux, bare and inside MP4 and MPEG-TS, gives its table, and both targets refuse MPEG-2 decode by name with a sentence naming F-242, until F-242 replaces the refusal. An MPEG-PS or bare PES stream is refused by name the same way | same, and `examples/folder-viewer/tests/video.rs` | MPEG-2 silently drawn as grey or refused as unknown | implementation |
| AC6 | YBR_PARTIAL_420, one 2 by 2 block, Y `16 235 16 235`, Cb `128`, Cr `128`. Reply `0 0 0`, `255 255 255`, `0 0 0`, `255 255 255` | `crates/ocelli-pixel/tests/color.rs`, PS3.3 C.7.6.3.1.2 | A full-range matrix, `16 235` as grey levels | implementation |
| AC7 | YBR_PARTIAL_420 colour: Y `81`, Cb `90`, Cr `240` across one block. The implementer computes R, G and B from the inverse of the quoted equations by hand, records the working, and the reply matches it in every pixel of the block | same | Chroma read at a 4:2:2 index, which gives the next block's chroma to the second row | implementation |
| AC8 | `I420`, `NV12` and `I420P10` of one 4 by 4 frame give the same converted values, the 10-bit form after F-239's shift by 2 | same | NV12's interleaved chroma read as two planes | implementation |
| AC9 | Colour description, question 5 as item 6 applies it. The same planes under `matrix_coefficients` 1, 5, 6 and 2, an absent description, and a full-range flag of 1 give the hand-computed values of the matrix and range each selects, PS3.3's for 2 and absent, and the inspector names each choice and its source. `matrix_coefficients` 9 is refused by name with the value | same, and `examples/folder-viewer/tests/video.rs` for the inspector | One matrix for every stream, the VUI ignored, or BT.2020 drawn through BT.709 | implementation |
| AC10 | Frame identity, folder viewer. For each synthetic clip, `setFrame(n)` for every `n` in a shuffled order shows a frame whose embedded code is `n`, all `N` of `N` | `tests/browser/video.mjs` | A frame from `currentTime * fps`, which is wrong whenever Cine Rate and the stream disagree | integrated, Chrome |
| AC11 | Frame identity, library. The same through `@ocelli/core` in its worker | `packages/core` browser test | Same | integrated, Chrome |
| AC12 | Decode independence. For each synthetic 8-bit clip, the decoded planes of every frame equal ffmpeg's decoded planes byte for byte. H.264 and HEVC define decoder output exactly, so a conforming decoder has no tolerance. A mismatch is investigated, never tolerated | Recorded comparison in `docs/lld/codecs.md` | A copy at the wrong stride or a plane swapped, which no self-consistent test sees | integrated, reviewer |
| AC13 | Cine. A 25 per second clip plays each sample at its presentation time, measured by the page's presentation callback over 10 seconds, and a stream whose Cine Rate disagrees plays at the stream's rate with the disagreement named | `tests/browser/video.mjs` | Playing at Cine Rate, or at cornerstone's `fps / 24` | integrated |
| AC14 | Window, invert, readout and region statistics on a video frame use F-239's rules on the converted values. A window of width 128 and centre 128 on the AC7 block gives the hand-computed LINEAR bytes per channel | `examples/folder-viewer/tests/video.rs` | The CSS matrix cornerstone uses, scale `(upper - lower + 1) / 255` | implementation |
| AC15 | Refusals by name: HEVC where `isConfigSupported` is false, an unknown container, a bad sample table, a format outside the three planes, a coded size above `MAX_PIXELS`, a colour description outside item 6's set, and `.106`'s second view. Each shows its sentence and keeps the last frame | `tests/video.rs`, `tests/browser/video.mjs` | A blank frame, or a different picture on another browser | implementation, integrated |
| AC16 | Measured divergence from the browser's own colour. The same frame drawn by Chrome's `<video>` element and read back through a canvas, as cornerstone reads it, against Ocelli's converted frame. Largest and mean per-channel difference recorded, under D14, never scored | Recorded in `docs/lld/pixel-pipeline.md` | A claim of agreement nobody measured | integrated |
| AC17 | Tier rows. Tier C converts on the CPU. Tiers A and B draw the converted frame as any colour frame and convert nothing on the GPU, so no tier differs | `crates/ocelli-render` tests | A GPU conversion that differs from tier C | implementation |
| AC18 | Mutation. Swapping Cb and Cr, reading chroma at a 4:2:2 index, and ordering by decode index turn AC7, AC7 and AC10 red, and moving the `close` out of the `finally` turns AC26's planted-failure case red | Recorded in the review | Tests that pass on wrong code | implementation, reviewer |
| AC19 | Unchanged consumers. Every F-239 colour fixture and every monochrome fixture produce the same bytes | existing suites | A shared colour path perturbed | implementation |
| AC20 | The reviewer checks every transcription above against the published PS3.3, PS3.5 and PS3.6 text, the MP4 boxes against ISO/IEC 14496-12, MPEG-TS against ISO/IEC 13818-1, Annex B and the VUI colour fields against ITU-T H.264, H.265 and H.273, item 8's `n`-bit offsets against ITU-R BT.601 and BT.709, and AC26's closed-frame state against the W3C WebCodecs specification, and names the editions read, before fixtures are accepted | Review note | Fixtures and code that share one wrong transcription | reviewer |
| AC21 | Wasm size. `bin/ocelli.sh gate wasm` passes on the tip with `ci/wasm-size-budget.json` and `ci/wasm-decode-size.json` not edited and `--accept-size` never run. Both modules are measured on base and tip with `bin/ocelli.sh wasm` and `bin/ocelli.sh wasm-decode`, and both deltas are recorded with `twiggy top` or an equivalent listing by symbol. The bridge and demuxer live in the render-worker module only, the decode-worker module gains nothing, and `cargo tree -p ocelli-wasm -e normal --target wasm32-unknown-unknown --prefix none` on the tip names the one new edge, to `ocelli-codec`'s `video` module. The 5% tolerance of the render budget is about 107,560 bytes of 2,151,196. **Decided by the operator, question 7: measure first.** If the measured render-module delta exceeds that tolerance, the bridge, the demuxer and the 4:2:0 conversion's wasm entry move to a third wasm module loaded only when a video is opened, built by a new `bin/ocelli.sh wasm-video` step with its own budget file `ci/wasm-video-size.json` recorded from its first measurement, and the render and decode modules are then measured again and must each be within their unedited budgets. A delta within tolerance keeps video in the render module. Neither branch raises an existing budget | Recorded in `docs/lld/build-targets.md` | A budget raised to make room, or video in the decode module | implementation |
| AC22 | No regression. `bin/ocelli.sh bench viewer.open viewer.first_image viewer.window_step viewer.scroll_rate viewer.resident_memory viewer.colour_frame` on the F-216 host, base and tip, every subject within F-216's thresholds and F-239's recorded noise, both medians recorded side by side | Recorded in `docs/lld/benchmarks.md` | A video check on every image frame | external, sprint verification |
| AC23 | Video measured. A new `tools/bench` subject `viewer.video_playback`, registered in `tools/bench/subjects.json` with no threshold, runs on the F-216 host with the release build on a 1920 by 1080 H.264 High 4.1 clip of 300 frames at 30 per second with a group of 30, and a 720 by 576 clip at 25 per second. It records time to the first frame from the file post, sustained presented frames per second during 10 seconds of cine against the stream's rate, late frames, the median and 95th percentile of 50 random `setFrame` calls, and peak `ps -o rss=` sampled every 20 ms as `viewer.resident_memory` does | Recorded in `docs/lld/benchmarks.md` | A video path measured against nothing | external, sprint verification |
| AC24 | Seek bound. For each AC23 clip, the 95th percentile of random seek is no worse than the median production cold seek from its random access point to physical frame 29 on the same host. Over five fresh pages, the cold seek proves the 30 group inputs, the next key frame used to drain reordered output and the 30 group outputs | same | A reference trial served by a cached native frame, or a cold seek that consumes another group | external, sprint verification |
| AC25 | Better than cornerstone3D, measured. F-223's harness, `bin/ocelli.sh bench --compare-cornerstone --pseudo <dir>`, gains a video mode in which its bare cornerstone3D page plays the same clips through `VideoViewport` from a `/rendered` URL the harness serves, on the same host and Chrome. Recorded for both: time to first frame, sustained frames per second, peak memory, and frame identity as AC10 counts it, cornerstone's from the embedded code of the frame its canvas shows after `setFrameNumber(n)`. The target is that Ocelli is not slower to the first frame, sustains the stream's rate where cornerstone does, and shows the right frame where cornerstone does not. A miss is recorded with its cause rather than passed | Recorded in `docs/lld/benchmarks.md` | A claim of better with no cornerstone number beside it | external, sprint verification, needs F-223 |

| AC26 | D-32's bound. In the worker bridge, every `VideoFrame` the output callback receives is closed in the same task, after `copyTo` resolves and also when it rejects or throws, observed by the frame reading as closed as the WebCodecs specification defines it (`format` null and coded size zero) before the callback's task ends, over a clip of 60 frames and a planted `copyTo` failure. On the main thread, a probe installed before the worker starts records every message event and transfer list, and over AC10's and AC11's runs records no `VideoFrame` instance and no `ImageBitmap` or canvas built from one | `tests/browser/video.mjs`, the `packages/core` browser test | A frame closed only on success, closed on the next callback, or posted to the page for display | integrated, Chrome |
| AC27 | No software H.264 or HEVC decoder in a shipped artefact, `docs/SOURCE-POLICY.md`'s patent section. `cargo tree` over `ocelli-wasm` for `wasm32-unknown-unknown`, over `ocelli-native` for the host, and `npm ls --omit=dev` over `@ocelli/core` name no crate or package whose purpose is H.264 or HEVC decode, the listing recorded beside AC21's | Recorded in `docs/lld/build-targets.md` | `openh264` or `rust_h265` entering a shipped graph as a fallback for a browser without a decoder | implementation, reviewer |

Evidence feasibility, **decided by the operator, question 8.** The oracle's headless Chromium and Playwright's bundled Chromium are built without H.264, so AC10 to AC16, AC23 to AC26 run on Google Chrome's stable channel through Playwright's `channel: 'chrome'` on the F-216 host, installed as a host tool, its version recorded with every figure. HEVC rows are checked by hand in Safari on the same host, recorded with Safari's version and what was observed. A row neither browser decodes stays open, named in the review, and is never passed. MPEG-2 evidence is F-242's and is proven natively.

## Approach

1. `ocelli-codec/src/video/`: `mp4.rs`, `ts.rs`, `annexb.rs`, `mpeg2.rs` and `table.rs`, bounds-checked readers with a named constant for every size limit, no allocation per sample after the table is built.
2. `ocelli-codec/src/registry.rs`: the sixteen UIDs, `Capability::Stream`, `CodecError::StreamSyntax`.
3. `ocelli-dicom`: `video_stream` and the `YBR_PARTIAL_420` acceptance gated on the syntax.
4. `ocelli-pixel/src/color.rs`: `YbrPartial420` over three planes, reusing the partial-range inverse.
5. `ocelli-wasm`: the bridge, with `web-sys` features `VideoDecoder`, `VideoDecoderConfig`, `EncodedVideoChunk`, `VideoFrame` and `VideoFrameCopyToOptions` added at the pinned `web-sys` version, in the render-worker feature only.
6. `@ocelli/core`: the video source and its commands, reading the bulk stream only.
7. Folder viewer: the page worker, `/video-frame`, the held frame, cine on presentation times, inspector fields and sentences.
8. `scripts/corpus_synth.py`: synthetic clips for each container and codec with the embedded frame code, rows in `corpus/manifest.tsv`, never a real patient video.
9. `tools/bench`: `viewer.video_playback` and F-223's video mode.

Rejected: `importExternalTexture` of a `VideoFrame` into WebGPU, which skips the copy but exists only on tier A, so tiers B and C would differ. A `<video>` element and canvas readback, route D. Converting colour in the page, which would be a second copy of stage 4.

## Dependencies, write ownership and resources

Depends on F-239, which accepts colour through `ColorTransform`, adds `DisplayScale` and `ColourWindow`, and names `YBR_PARTIAL_420` as refused. F-214, cine at Frame Time in the folder viewer, whose timing rules this story extends. F-223, the cornerstone comparison harness AC25 extends. F-231, the wasm session's frame cache. All four are in S46. Writes `crates/ocelli-codec/src/video/`, `registry.rs` and tests, `crates/ocelli-dicom/src/frame_open.rs` and tests, `crates/ocelli-pixel/src/color.rs` and tests, `crates/ocelli-wasm/src/` and `Cargo.toml`, `packages/core/src/`, every folder viewer file F-239 touches plus a page worker, `scripts/corpus_synth.py`, `corpus/manifest.tsv`, `tools/bench/` and `tools/oracle/unsupported.json`. The folder viewer files are shared with F-212 to F-215, so the viewer part integrates after them. **Decided by the operator, question 9:** one F-ID in two parts, as F-239 split. The library part is Approach items 1 to 6 and 8, about 7w, and integrates first. The viewer part is items 7 and 9, about 5w, and integrates after F-212 to F-215. The Rust MPEG-2 decoder is a separate story, F-242 in S48, which depends on this one's demuxer, stream interface and conversion. Chrome on the F-216 host is an exclusive resource for the timing rows.

The estimate, 12w, is the lead's: extraction 0.5w, demux of four containers 2.5w, the stream interface 0.5w, the WebCodecs bridge 1.5w, the 4:2:0 conversion and colour description 1w, the `@ocelli/core` source 1.5w, the folder viewer 2.5w, the synthetic corpus 0.5w, and the measurements of AC21 to AC25 with F-223's video mode 1.5w.

## Verification and evidence reuse

`bin/ocelli.sh check ocelli-codec`, `check ocelli-dicom`, `check ocelli-pixel`, `check ocelli-wasm` and `check ocelli-folder-viewer` while iterating, then the feature profile once at the integration tree. The sprint profile runs once for the sprint. AC21 runs `bin/ocelli.sh gate wasm` on base and tip. AC22 to AC25 run on the F-216 host with the release build and Chrome stable, whose version is recorded with each figure. AC12's ffmpeg comparison records ffmpeg's version and exact command line. No oracle golden row is claimed, because the pinned stack image loader has no decoder branch for these video transfer syntaxes. This is separate from browser VideoViewport capability, observed functionally on the recorded Chromium and Chrome builds.

## Boundary and tier

- wasm-bindgen: `ocelli-wasm` only
- Pixels across the boundary: none to the main thread. Decoded planes move from a `VideoFrame` in the worker into linear memory by channel 2's pattern and the frame is closed in the same task, D-32, bounded by AC26.
- Render-loop allocation: none. Plane buffers are allocated per held frame by the core and reused through the cache.
- unsafe: none
- Tier A (WebGPU): full. The decode is the browser's and the conversion is `ocelli-pixel`'s, and the converted frame is drawn as any colour frame.
- Tier B (WebGL2): full, for the same reason.
- Tier C (CPU): full, the conversion is CPU arithmetic on every tier. Where the browser has no decoder for the stream, every tier reports the same named refusal.

## Tests

| Category | What it proves | Where |
|----------|----------------|-------|
| fixture | YBR_PARTIAL_420 inverse and 4:2:0 replication, PS3.3 C.7.6.3.1.2 | `crates/ocelli-pixel/tests/color.rs`, AC6 to AC9 |
| unit | Registry capability and refusal | `crates/ocelli-codec/tests/registry.rs`, AC1 |
| unit | Sample tables from MP4, MPEG-TS, Annex B and MPEG-2, ISO/IEC 14496-12, 13818-1 | `crates/ocelli-codec/tests/video_demux.rs`, AC3 to AC5 |
| unit | Fragment concatenation, PS3.5 8.2 | `crates/ocelli-dicom/tests/video_stream.rs`, AC2 |
| integration | Folder viewer frame, window, readout and refusals | `examples/folder-viewer/tests/video.rs`, AC14, AC15 |
| browser | Frame identity, cine timing, refusals | `tests/browser/video.mjs`, `packages/core` browser test, AC10, AC11, AC13, AC15 |
| conformance | Decoded planes against ffmpeg's | AC12 |

## cornerstone3D 5.8.2 is the floor

By the operator's rule: every behaviour cornerstone3D 5.8.2 has for DICOM video, Ocelli has too or this table names the gap and why, every departure is better on a measured axis and recorded under D14, and where cornerstone can be timed on the same clip Ocelli is not slower.

| Behaviour | cornerstone3D 5.8.2 | Ocelli after F-241 | Axis and measurement |
|-----------|---------------------|--------------------|----------------------|
| A local file, `wadouri:` or `dicomfile:` | Throws "does not have a rendered video view" unless the application registers a URL | Plays | Better, a local video is shown. AC10, AC25 |
| DICOMweb with a server `/rendered` resource | Plays it | Plays the bulk stream. `/rendered` is not read | Same where the server also serves the bulk stream, which a DICOMweb server does for a stored instance. **Gap, named:** a server that offers only `/rendered`. AC11, AC25 |
| H.264 in MP4 or MPEG-TS | Plays whatever the browser's `<video>` plays | Plays through the browser's decoder after a Rust demux, MPEG-TS included where `<video>` does not play TS | Same or better. AC3, AC4, AC12 |
| HEVC Main and Main 10 | Plays where `<video>` does | Plays where `isConfigSupported` is true, else named | Same availability, refusal visible. AC15 |
| MPEG-2 | Only through a server that transcodes it | Refused by name, naming F-242, until F-242's Rust decoder plays it locally on both targets | **Gap until F-242, named.** No browser decodes MPEG-2, and F-242 closes it as better, a local MPEG-2 file plays |
| Which frame is frame N | `1 + round(currentTime * fps)` with `fps` from Cine Rate or Frame Time | Sample N of the stream's own table | Better, frame identity counted N of N. AC10, AC11, AC25 |
| Cine rate | `setPlaybackRate(fps / 24)` | Each sample at its presentation time | Better, measured frames per second against the stream. AC13, AC23 |
| Play, pause, loop, frame range, rate | Yes | Yes | Same. AC13 |
| Window | CSS `feColorMatrix`, scale `(upper - lower + 1) / 255`, not a window, and ignored on `VIDEO_NEXT` | D-29's LINEAR per channel on converted values | Better, hand-computed. AC14 |
| Invert | None on the legacy path, ignored on `VIDEO_NEXT` | Per channel, D-29 | Better. AC14 |
| Zoom and pan | Yes | Yes, the folder viewer's view tools | Same |
| Rotate and flip | None, `getRotation` returns 0 | The folder viewer's view tools | Better |
| Readout and region statistics | Browser RGBA from a canvas, cached by the computed frame number | R, G and B of the converted sample N, per channel statistics | Better, the statistics belong to the frame shown. AC14, AC16 |
| Colour conversion | The browser's, matrix and chroma filter unstated | The stream's signalled matrix and range, PS3.3's otherwise, named in the inspector, exact replication | Measured divergence, AC16, not scored |
| Annotations per frame | By `/frames/N` | The folder viewer's marks per frame | Same |
| Segmentation on video | Labelmap through `CanvasActor` | Not in this story | **Gap, named.** The folder viewer draws no labelmap on any image today |
| Audio | Muted, nothing else | Not played, the track named | Same, the omission visible |
| Speed and memory | Hardware `<video>` playback | Copy and CPU conversion per frame | Target not slower to the first frame and the stream's rate sustained. AC23 to AC25. The copy is this route's measured risk |

## Parity surface covered

Appendix B's VIDEO viewport type, partly: playback, frame stepping, rate and loop of `VideoViewport` for a local file and a DICOMweb instance. Not covered: segmentation on video and `VIDEO_NEXT`'s DOM element. No scored oracle row, because the reference renders no video under the oracle's browser.

## Deviations

One row, written into `docs/hld/DEVIATIONS.md` with its reason in the change that approved this plan, per `.claude/commands/design.md` step 3. The register is authoritative and this list names it.

- **D-32**, the decoded `VideoFrame` in the worker. HLD 6 and Figure 2 say decoded frames stop becoming JavaScript objects, and D3 says decode in wasm. On the video route the browser's `VideoDecoder` decodes in the worker, and each output `VideoFrame` is a JavaScript object holding decoded pixels until its planes are copied into linear memory and it is closed in the same task. It never reaches the main thread, AC26.

D-29 already covers the colour window on a video frame. The patent rule of question 3 is a `docs/SOURCE-POLICY.md` section, a policy change rather than a deviation.

## LLD impact

- `docs/lld/codecs.md`: the stream interface, the demuxer, the sixteen UIDs and AC12's comparison.
- `docs/lld/frame-open.md`: `video_stream` and `YBR_PARTIAL_420`.
- `docs/lld/pixel-pipeline.md`: 4:2:0 in stage 4, the colour description rule and AC16.
- `docs/lld/public-api.md`: the video source.
- `docs/lld/feature-availability.md`: video per browser capability, the same on every tier.
- `docs/lld/corpus.md`: the synthetic video rows.
- `docs/lld/build-targets.md`: AC21.
- `docs/lld/benchmarks.md`: AC22 to AC25.

## User-facing documentation impact

- `README.md`: the folder viewer and library sections say which video files play, which are refused and why, and that frame N is the stream's sample N. CLAUDE.md's "fifteen of the sixteen known transfer syntaxes" count is not edited by this story, because the registry test is the authority and F-229 changes the count first.
- `examples/folder-viewer/src/use.html`: the video route, the crates and functions it calls, and the WebCodecs requirement.
- `examples/folder-viewer/src/more.html`: a video card if the page has a card list for formats at implementation, else no change.

## Decided by the operator on 2026-11-07

Each answer is the operator's unless it says lead. The original options and recommendations are kept in the history of this file at 97b1e93d.

1. **Decode route for the library.** WebCodecs `VideoDecoder` in the core worker, the stream demuxed in Rust, the frames copied into wasm memory, the colour converted in `ocelli-pixel`. Applied in "Routes, weighed", Scope and Approach items 1 to 6.
2. **Decode route for the folder viewer.** The same WebCodecs route in a page worker posting frames to the local process. Applied in Scope, the consumer map and Approach item 7.
3. **Patents.** The approving change adds a `docs/SOURCE-POLICY.md` section saying no shipped artefact contains a software H.264 or HEVC decoder, and decode goes through the browser or platform decoder. The section notes the operator may take counsel and that it is not legal advice. Applied in item 13, the non-goals and AC27.
4. **MPEG-2.** A Rust MPEG-2 decoder now, so local MPEG-2 files play, beating cornerstone, as its own story by question 9. Filed as F-242, E4.12, S48, with a draft plan carrying the patent assessment, what it relies on and its marking for verification. This story demuxes MPEG-2 and refuses its decode by name until F-242. Lead, applied: the DICOMweb `/rendered` resource is not read, and a server offering only `/rendered` is a named gap. Applied in item 3, Scope, AC5 and the floor table.
5. **Colour matrix.** The stream's signalled colour description when present, PS3.3's BT.601 otherwise, shown in the inspector, per PS3.5 8.2.8. Lead, applied: which VUI and `colr` values select which matrix and range, and the refusal of any other value. Applied in items 6 and 8, AC9 and AC15.
6. **The deviation from HLD 6.** Accepted as a new row, D-32, with a test that the frame is closed at once and never reaches the main thread. Applied in Scope, the boundary rows and AC26.
7. **Size beyond tolerance.** Measure first. If the measured growth exceeds the budget tolerance, video moves to a third wasm module loaded only for video. Applied in AC21.
8. **Evidence hosts.** Chrome stable through Playwright on the F-216 host for H.264 rows, HEVC rows checked by hand in Safari, rows neither decodes left open, MPEG-2 proven natively in F-242. Applied in the evidence feasibility paragraph.
9. **Split.** One F-ID in two parts, the library about 7w and the viewer about 5w, and a new story for the Rust MPEG-2 decoder. Applied in "Dependencies, write ownership and resources".

Measured for the approving change, lead: PS3.5 8.2.5 and 8.2.6 name the MPEG-2 containers the draft said were unnamed, MPEG-TS, MPEG-PS, MPEG-ES, MPEG-PES and MP4. Applied in the transcription and item 3. The draft's 8-bit offsets on 10-bit samples were wrong and item 8 corrects them.

## Open questions

None. Questions 1 to 9 are answered above. AC20's reviewer check of the cited standards and the HEVC rows left open where no browser decodes them are evidence rows with an owner and a stage, not open decisions.

### Lead rulings after the demux slice's review pass 1

- **D1.** Every se(v) and ue(v) the parsers read is checked against the range its clause gives before it is used in arithmetic, and a value outside it is refused by name. `delta_scale` is -128 to 127, H.264 7.4.2.1.1.1. The crafted SPS from the review becomes a test, and the no-panic sweep's comment claims only the inputs it covers.
- **D2.** Every MP4 box body is read from its own range, so no table reads past its box end. The review's raised `stss` count becomes a test that refuses by name, and each of `hdlr`, `mdhd`, `colr`, `stss` and `stsc` gets a truncated-body case.
- **D3.** The precedence is per field, and the stream controls (PS3.5 8.2.8). `video_full_range_flag` comes from the VUI whenever `video_signal_type_present_flag` is set. The colour code points come from the VUI's colour description when present, and otherwise from `colr`. The review's HEVC clip becomes a test that reports the same range from MP4 and from Annex B.
- **S1.** Each branch the review lists gets a test with hand-computed expected values that cite its clause. Use unit tests on `PocState::next` and the HEVC POC step, or small crafted byte streams. A branch that cannot be reached by any constructible stream is replaced by a named refusal rather than left untested. The POC type 2 test's citation follows the clip it uses.
- **Nitpicks taken.** `MAX_DELTA_POCS` follows its derivation, `modification_of_pic_nums_idc` values 4 and 5 are refused by name and the unreachable arm goes, and PAT and PMT with `current_next_indicator` 0 are ignored, per H.222.0 2.4.4.5. The MP4 edit-list offset stays, and the docs say pts is composition time without the edit list.

### Lead rulings after the demux slice's review pass 2

- **D1.** `parse_pps` does no SPS lookup. It reads `pic_init_qp_minus26` against the widest range, -62 to 25, and stores it. `parse_slice` checks `-(26 + 6 * bit_depth_luma_minus8)` against the SPS that slice activates, H.264 7.4.1.2.1. Both of the review's streams become tests: a PPS ahead of its SPS, and a -38 PPS ahead of its 10-bit SPS. Both are accepted.
- **D2.** At level 8.5 the DPB cap is lifted, matching the existing picture-size exemption, A.4.2. Both comments say what A-2 says and when it applies. A test covers a level 8.5 SPS with a DPB of 17, accepted.
- **S1.** One table-driven test per parser checks every new range bound at the bound, accepted, and one past it, refused by name, built with `Writer`. Pass 2's 146 rows are the starting list. The visual sample entry length check gets its own case. The generator gains one x264 10-bit low-QP clip.
- **Nitpicks taken.** N1 adds a test for the HEVC 8-1 `>=` boundary. N3's unreachable bounds go or carry a comment saying the reader refuses first. N2 and N4 are not taken, because ignoring a non-current table is H.222.0's rule.
- **Outside this range, carried to the bridge part.** N5: MP4 marks an open-GOP non-IDR I picture as random access from `stss`, while TS and Annex B mark only IDR or IRAP. The bridge decides what WebCodecs may start from, so it is recorded there. The MPEG-2 range taken from `colr` when there is no sequence display extension stays, because H.262 carries no range flag.

### Lead rulings after the demux slice's review pass 3

- **S1.** `Craft` writes a B slice per H.264 7.3.3: slice_type 6, direct_spatial_mv_pred_flag, the list 1 override and the second list modification. The bound table gains `num_ref_idx_l1_active_minus1` at 15, accepted, and 16, refused, red under the review's `O3-l1-14`.
- **S2.** The accepted area row sits exactly at 139 264, 1 024 by 136 macroblocks, red under the `>=` mutant.
- **Nitpicks taken.** N1, the HEVC VUI builder writes E.2.1's six flags, and the H.264 filler no longer reads as a QP change, so ffmpeg's `trace_headers` reads every row stream clean. N2, the builder writes separate_colour_plane_flag for 4:4:4 and omits the chroma weight denominator for monochrome. Every row stream is checked with `trace_headers` once more.

### Lead rulings after the demux slice's review pass 4

- **S1.** `Craft` writes a list 1 modification and a reference B slice, nal_ref_idc above 0 with dec_ref_pic_marking after it, per 7.3.3, and the l1 loop of 7.3.3.2 under weighted_bipred_idc 1. The bound table gains:
  - "l1 abs_diff 15", accepted
  - "l1 abs_diff 16", refused
  - a reference B slice whose memory_management_control_operation 5 must be read, so a misaligned read changes the POC
  - an l1 weight one past its 7.4.3.2 bound

  Each row is red under the review's two surviving mutants. The generator also gains one committed x264 b-pyramid clip, which carries reference B slices, matched against its own MP4 table.
- **N1 taken.** `dump_row` fails loudly, naming the path, when its write fails.

### Lead rulings after the demux slice's review pass 5

- **S1.** The two rows pass 5 tested in scratch go in as written, "reference B l1 count 2", accepted, and "reference B l1 count 2, weight 128", refused, both red under `P5-l1-count-from-l0`.
- **Convergence.** Passes 3, 4 and 5 each found one more untested count or condition in the H.264 slice header. Before the next review the implementer sweeps it systematically: every count, loop bound and presence condition `parse_slice` and its helpers read, 7.3.3 to 7.3.3.3, gets a one-change mutant, run against the suite. Rows are added for every survivor that is not equivalent, and the sweep's list, with each mutant's verdict, goes in the report. The same sweep covers the HEVC slice header fields the demuxer reads, 7.3.6.1 up to slice_pic_order_cnt_lsb.
- **N1 taken.** The builder writes no delta_pic_order_cnt_bottom that makes an IDR's Min(Top, Bottom) nonzero, per 8.2.1, and the rows keep their verdicts.

### Lead ruling on the implementer's question after the pass 5 sweep

`h265::access_units` ignores NAL units whose nal_unit_type is reserved, per H.265 7.4.2.2, so a reserved VCL type such as 22 or 23 does not start or join a picture. A test covers a stream with a reserved VCL unit between two pictures and requires the same sample table as without it, red on today's code. The sweep's equivalent survivor `E-no-output-to-cra` stays equivalent under this rule.

### Lead rulings after the demux slice's review pass 6

- **S1.** `Craft` gains `always_zero`, and `every_presence_condition_reaches_the_marking` gains pass 6's two rows, "delta_pic_order_cnt 3, no bottom" and "delta_pic_order_always_zero_flag 1", red under `R-type1-delta-when-always-zero` and `R-type1-delta1-always`.
- **The other direction of the sweep.** The implementer runs the reverse-direction mutants, each field read where its condition says absent, over the same clauses as the pass 5 sweep, pass 6's 33 included. Rows are added for every survivor that is not equivalent, and the list with verdicts goes in the report.
- **Taken from outside the range, because they are cheap and the parser is under review.** A test for the 41 to 44 access unit starter rule of 7.4.2.4.4 at layer 0 and above, red under pass 6's two surviving mutants, and a `pps_seq_parameter_set_id` row at 15 accepted and 16 refused.
- **Nitpicks taken.** N1, the `!reserved_vcl(kind)` that cannot change anything goes. N2, both segments of the TRAIL_R picture carry the same slice_pic_order_cnt_lsb, per 7.4.7.1.

### Draft close handoff, S46 close, four carried notes for the next part

Appended at the S46 close from the recovered close-backlog draft, item 9.
These are notes on the existing F-241 scope for its next part, not a new
story. F-241's row, estimate, status and dependencies are unchanged. The code
lines were read on `work/f-241-demux` at `3223ae7c` and re-read in this tree
at 31323a79, where they sit at the positions named. The plan keeps both
readings as source observations, without claiming commit ancestry for a
tree object.

- **Random access in MP4 from `stss` includes an open-GOP non-IDR I picture, where TS and Annex B mark only IDR or IRAP. The bridge decides what WebCodecs may start from.** Source: the pass 2 ruling "Outside this range, carried to the bridge part" above, from the demux slice's review pass 2 N5.
- **`P7-starter-unspec-dropped` survives. The UNSPEC48 to UNSPEC55 access unit starters of H.265 7.4.2.4.4 have no test.** A case for 48 and 55 in the 7.4.2.4.4 starter test closes it. `crates/ocelli-codec/src/video/h265.rs:752` here and on the branch. Source: `.claude/reviews/F-241-demux-working-pass-7.md`, "Limitations and handoff".
- **`P7-sps-id-bound-16` survives. An SPS with id 16 is accepted and then dropped by `get_mut`, where 7.4.3.2.1 makes it a refusal.** `crates/ocelli-codec/src/video/h265.rs:328`, `ue_max(15, "sps_seq_parameter_set_id over 15")`, with a row at 15 and none at 16. Source: the same pass 7 section. The id-16 issue is a surviving mutant and a test gap, not a claim that unchanged production accepts id 16.
- **N1. "Operation 5 has no field of its own, Table 7-9" at `crates/ocelli-codec/src/video/h264.rs:2918` should cite 7.3.3.3, the dec_ref_pic_marking syntax.** Source: pass 7, "Nitpicks".

Not carried, recorded so the next part does not re-litigate them. Pass 7's
third survivor `P7-after-vcl-layer0-only` is argued equivalent and is not
carried. The MPEG-2 range taken from `colr` when there is no sequence display
extension is the pass 2 ruling above, a decision rather than a carried item.
Pass 7's correction to pass 6's mutant count, 25 killed and 8 surviving
rather than 26 and 7, is a record fix in the review file and is not carried.
No video test ran for this filing.

## Operator design round, 2026-11-11

F-223 is removed from this story's dependencies. AC25 extends the `--compare-cornerstone` harness already on the sprint branch and does not wait on F-223's equipped acceptance, which continues as F-273.

## Coordinator converted video queries proposal, 2026-11-17

### Normative source, transcribed before this extension

HLD `13-core-types.md`, section16, specifies:

```rust
pub enum Canvas {}
pub enum World {}
pub enum Index {}
#[derive(Debug, PartialEq)]
pub struct Pt<S> { pub x: f64, pub y: f64, pub z: f64, _s: PhantomData<S> }
// NOTE: derive(Clone, Copy) would add an S: Clone bound that the marker
// types do not satisfy. Implement by hand.
impl<S> Clone for Pt<S> { fn clone(&self) -> Self { *self } }
impl<S> Copy for Pt<S> {}
impl<S> Pt<S> {
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z, _s: PhantomData }
    }
}
pub struct Transform<A, B> { m: glam::DMat4, _p: PhantomData<(A, B)> }
impl<A, B> Transform<A, B> {
    pub fn apply(&self, p: Pt<A>) -> Pt<B> { /* ... */ }
    pub fn inverse(&self) -> Transform<B, A> { /* ... */ }
    pub fn then<C>(&self, next: &Transform<B, C>) -> Transform<A, C> { /* ... */ }
}
```

HLD `14-the-boundary-in-code.md`, sections17.1 and17.3, specifies:

```rust
// wire format, little-endian
// [u16 kind][u16 viewport_id][u32 payload_len][payload ...] repeated
#[repr(C)]
pub struct RingHeader {
    pub head: u32, // producer writes
    pub tail: u32, // consumer writes
    pub cap: u32, // power of two
    pub dropped: u32, // overflow count; nonzero means JS is not draining
}
#[repr(C)]
pub struct Event {
    pub kind: u32,
    pub viewport: u32,
    pub seq: u64,
    pub payload: [u8; 32],
}
// 48-byte stride. JS reads with a DataView at header_size + i * 48.
```

Section17.4 states: "Copied into a JS-owned buffer on request. Never returned
as a JS object graph". HLD `23-performance-rules.md`, section26, states:
"No allocation in the render loop." and "Batch pointer events into one
command buffer per animation frame. Never cross the boundary per event."

### Proposal status, dependencies and absent specification

Approved component design after pass3 and consumer delta2, no implementation
grant yet. Implementation leases remain separately bound to their own
reviewed private provider plans. This append does not integrate any product code or
replace the approved folder worker-planes-to-local-held-frame route.

Source facts use accepted native29fbee, accepted primary70caef and library
accepted557905 with its separately recorded source/CPU repair. The source
identities and reports are in canonical native/window/adoption reviews.
This query component starts only after the library repair is accepted and
complete provider reconciliation over shared7de8 preserves the primary
branch's later source/lifecycle fixes. Matched artifacts remain a later
exclusive build/browser stage.

The HLD does not specify video query APIs, point coordinates, unavailable
visible samples, ROI selection, query ordering, binary readback or temporary
scratch. The following are explicit local choices for AC14, rather than
claims that the HLD already settles them. AppendixB's VIDEO viewport and
annotation tool classes are the applicable broad rows. It does not list
individual probe or ROI classes. No broader tool-parity claim is made.

### Public API and coordinates

Add to VideoSource and re-export through core:

```ts
interface VideoIndexPoint { readonly column: number; readonly row: number }
type VideoRegion =
  | { readonly kind: "rectangle"; readonly corner: VideoIndexPoint;
      readonly opposite: VideoIndexPoint }
  | { readonly kind: "ellipse"; readonly center: VideoIndexPoint;
      readonly radiusColumns: number; readonly radiusRows: number }
  | { readonly kind: "polygon"; readonly points: readonly VideoIndexPoint[] };
interface VideoValue {
  readonly index: number;
  readonly column: number;
  readonly row: number;
  readonly unit: "RGB";
  readonly rgb: readonly [number, number, number];
}
interface VideoChannelStatistics {
  readonly mean: number; readonly sd: number;
  readonly min: number; readonly max: number;
}
interface VideoRegionStatistics {
  readonly index: number;
  readonly unit: "RGB";
  readonly count: number;
  readonly areaPx2: number;
  readonly paddingExcluded: 0;
  readonly r: VideoChannelStatistics;
  readonly g: VideoChannelStatistics;
  readonly b: VideoChannelStatistics;
}
// VideoSource
readValue(column: number, row: number): Promise<VideoValue>;
regionStatistics(region: VideoRegion): Promise<VideoRegionStatistics>;
```

Coordinates address the native converted VISIBLE image grid, whose first
sample centre is index(0,0). readValue locally requires column/row integers
in0..=4,294,967,295, before replacing any queued or issued query intent.
Negative, fractional, nonfinite and2^32 inputs reject0 without retiring a
valid pending point or independent ROI. Checked u32 encoding never truncates.
Actual image-grid bounds remain native authority. Region coordinates are finite f64
index points, including fractional and outside-grid points. They are neither
CSS points nor page image-edge coordinates. There is no half-pixel shift in
this API. The existing folder ImagePoint conversion retains its own single
page-to-index shift. Native geometry uses Pt<Index>, never an untyped world
or canvas point. No folder coordinate provider is copied or rewritten.

Rectangle and ellipse have exactly their named fields, polygon has3..4000
points, and ellipse radii are positive finite numbers. Snapshot input scalars
and polygon points once at the call. Unknown keys, malformed objects and
invalid scalar shapes reject locally0 without posting or poisoning another
query. Native geometry remains authoritative for bounds, overflow, empty
selection and self-intersection. Public results are immutable owned scalar
observations. They contain no decoded frame, pixel plane or RGBA array.

Values are native committed f32 RGB promoted exactly to JavaScript numbers,
after the existing colour conversion/display scale but BEFORE ColourWindow,
inversion and byte clipping. Do not unpack them again as integer DICOM
samples, apply modality rescale, repeat colour conversion or reconstruct
them from a canvas. Negative and above255 finite values remain observable.
The unit is RGB, never HU or another clinical modality unit.

areaPx2 names continuous geometric area in index-pixel units, computed by
existing rectangle/ellipse/polygon providers. It is not sample count or a
physical calibration claim. Even an instance with spacing still receives
this explicitly named index area, with no guessed mm2 conversion. Folder
calibrated measurements continue through their existing independent route.

### Availability, ordering and effects

A query captures the main thread's adopted source epoch, accepted physical
index and canvas effect revision at its call. Missing association or pending
geometry gives named query-unavailable21. Closed gives17, terminal worker
failure gives0. A source/frame/effect change before flush or before result
adoption gives16. Never use shownIndex alone as the data identity.

Queue at most the latest point and latest region intent per animation frame.
An older unposted intent of the SAME kind rejects16, rather than receiving
another point's values. Invalid input does not advance this ordering. Point
and region intents do not supersede each other. A newer valid query intent
also prevents a delayed older result of that kind being exposed as current.
This is read-only observation ordering, distinct from the actual-acceptance
rules for source replacement or viewport window ownership.

Use existing request ids and pending machinery. Flush surviving intents in
one transferred owned packed buffer, at most two records. Recheck each
captured target before packing, so all surviving records share the current
target. No second committed-frame cache or observation owner is introduced.
Catch preparation/post failures and settle every affected caller0, retaining
unrelated operations. Close/error cancels queued and issued observations
with17/0. Late replies make no state or listener change.

The worker validates the captured source/index/revision against its actual
accepted canvas association before native work. Native query code separately
requires the live video source and Session stack epoch, selection, last_meta,
dimensions and exactly3 committed samples per pixel to match. That second
check must not be replaced by worker acceptedEpoch or decoder shown history.
Epochs are equality identities, not ordered counters.

Visible old3 while selection/copy5 has cleared commitment is unavailable21.
An installed new native source while an old opened reply is held cannot
produce old-labeled data. Queries never Scroll, decode, show, recover, draw,
clear, adopt metadata/range, advance canvas revisions or emit synthetic frame
events. They return their own refusal and do not overwrite global video_error
or retire a pending open. Query refusals are returned on their own promises,
without emitting the playback/source onError callback for normal query
unavailability, stale intent or geometry refusal.

### Providers, geometry and bounded scratch

Reuse Session stored_samples and has_committed_video_frame, with the live
native VIDEO epoch checked separately. A small validated borrowed frame view
may carry samples and dimensions inside the native query implementation.
It must not retain a wasm view or add another image owner.

Reuse ocelli-geom RegionShape, region_bounds, region_contains,
rectangle, ellipse, polygon_area and roi_statistics. The existing
polygon_crosses_itself internally allocates a nonzero-edge Vec. Do not call
that allocating entry from the query path or omit its storage accounting.
Add a concrete caller-scratch entry in the SAME region.rs:

```rust
pub fn polygon_crosses_itself_with_scratch(
    points: &[Pt<Index>],
    edges: &mut Vec<(Pt<Index>, Pt<Index>)>,
) -> Result<bool, GeomError>;
```

Both entries share one private edge-building/comparison implementation.
The existing public entry retains its current signature, validation-before-
allocation and allocation policy, preserving folder callers. The scratch
entry validates the ring and capacity before writing, refuses insufficient
capacity with GeomError::Frame, clears workspace only after those checks,
and never allocates or grows it. It writes at most points.len() edges.
This is a real capacity/ownership entry, not a forwarding-only alias or a
second intersection formula. Query caller reserves it fallibly under the
same temporary owner. Keep all existing touch, neighbour, folded-edge and
repeated-vertex semantics, with independent fixtures through both entries.
Containment includes sample centres on boundaries. Bounds clip iteration,
while area remains the FULL drawn shape. A wholly outside or empty sample
selection refuses22. Preserve existing provider semantics for zero-area
rectangles with included samples. All three channels use the same selected
centres, no grayscale padding or rendered-alpha mask. Any included nonfinite
sample refuses the whole query rather than being silently excluded.

Use one fallibly allocated membership bitset, not three copied RGB images
or f64 channel vectors. Generalize the EXISTING roi_statistics input to a
cloneable scalar iterator, retaining its two-pass arithmetic and dense-slice
behavior. This generic has two actual input representations in this change:
existing borrowed f64 slices and the new filtered interleaved f32 RGB view
promoted to f64. Add no new trait or forwarding-only statistics wrapper and
duplicate no formula. Keep all existing dense consumer results/refusals and
iteration order. Native channel iterators borrow immutable committed samples
and the immutable membership mask, so cloned iterators replay the same
sequence rather than closing over mutable decoder or traversal state.

Keep4096*4096 clipped bounding samples, polygon work at most2^28 for
bounding samples times vertices, and the4000-vertex limit. Actual admitted
converted video is at most5,592,405 pixels under its existing64MiB RGB bound,
so its membership payload is at most699,051 bytes. The wire carries pairs,
but existing polygon providers require contiguous Pt<Index>. Decode at most
4000 native points, with z0, into one fallibly reserved Vec, whose4000*24
payload is96,000 bytes at the existing type layout. Use actual checked
size_of::<Pt<Index>>() and Vec capacities for admission, not an unsafe cast
of packed pairs or an assumed16-byte typed point. RegionShape borrows this
Vec and never clones it. Wire input is at most64,080 bytes and output224.

One private operation-local QueryScratch owns the consumed native input,
typed polygon points, staged edge workspace, membership mask and result Vec for the synchronous
query call. It allocates no channel sample vectors and retains nothing per
frame. Every grow uses checked byte arithmetic and fallible reservation.
Account these buffers TOGETHER under a1MiB query sub-limit of the existing
64MiB MAX_BULK_BYTES allowance, not as four independent64MiB allowances or
a new retained/cache budget. Serialize into one pre-reserved result Vec,
without per-record heap copies. Reserve that result buffer fallibly FIRST,
so later allocation failures can serialize24 without allocating an error
buffer. If even the small result reservation fails, return an empty Vec and
let the bridge reject0 honestly rather than attempt an infallible allocation
while reporting allocation failure. Drop all owned query scratch on every error
or return. A foreign ticket leaves the other bulk owner untouched. Refuse an
oversized consumed input before allocating geometry/mask, then release that
input before serializing the small global refusal.

Self-intersection checking has its own explicit earlier phase: at most4000
edges of two Pt<Index> each, payload192,000 bytes at the current type layout.
Input64,080, typed points96,000, edges192,000 and result224 coexist,
native payload352,304. Charge actual edge capacity under the same owner and
admission limit. Drop the EDGE ALLOCATION, not merely its length, before
reserving the membership bitset. RegionShape borrows only typed points and
does not retain edges. A refused crossing/geometry ends before membership
allocation. There is no edge/mask capacity overlap or retained edge cache.

The membership/statistics phase maximum native payload is64,080+96,000+699,051+224
=859,355 bytes. Conservatively include the worker's received wire buffer
64,080, up to two additional224-byte JS readback copies, and64,016 bytes
of normalized JS coordinate payload including the point:987,899 bytes.
Reserve those128,544 non-native payload bytes within the1MiB sub-limit,
admitting the summed actual native Vec capacities only up to the remaining
920,032 bytes. The earlier edge phase plus that same128,544 reserve is
480,848 bytes. Thus allocator capacity growth is not independently allowed
to spend another full1MiB. Fixed scalar/object headers remain qualified below.
The main queue drops normalized geometry references once packed and stores
only pending correlation/target information. Transfer detaches its wire
buffer. The worker copies native readback immediately and transfers only
that owned copy. No query await overlaps native scratch ownership, and the
native Session borrow prevents another query allocation transaction inside
the same call. Existing source/candidate/decoder buffers remain separately
live under their unchanged owners, not silently reclassified as query data.

These are buffer/coordinate payload bounds. Admission checks actual native
Vec capacities, and names any additional owned allocation before introducing
it. JS object headers, allocator overhead, garbage awaiting collection and
the retained wasm linear-memory high-water are NOT proved by payload sums.
Final memory acceptance must include queries overlapping allowed source or
decoder phases under the unchanged total target. That observation remains
deferred, not passed. Do not use a cache-budget increase, eviction or cache
touch to fund readout. A zero decoded-cache budget still permits queries of
the already committed frame. Include a4000-vertex accounting control,
bulk-allocation/admission refusal with state retained, and release on every
return. No optimisation or speed comparison is claimed.

### Existing bulk channel and fixed binary readback

Add video-only export video_query(ticket:u32,len:u32)->Vec<u8>, with no async
gap. Consume through Session.take_bulk, preserving foreign tickets and
consuming owned malformed inputs as existing bulk discipline requires.
Do NOT call claim_owned_bytes or claim_owned, which stamp OPEN_INTENT for
source replacement. A query must not supersede a candidate awaiting support.

Reuse writeCommands/CommandSink ownership for the query entry point, with
an operation-local sink capturing the ticket and immediately copied result.
Do not pass query records to ordinary viewport apply_commands. Their private
kind namespace is1=point,2=region, using the transcribed8-byte header with
viewport1. The existing global viewport command catalogue remains unchanged.

All fields are little-endian, explicitly serialized without unsafe casts.
Each input payload starts with requestId:u64, epoch:u32, frame:u32 and
targetRevision:u64. Point appends column:u32,row:u32. Region appends
shape:u32,count:u32 and count pairs of f64. Shapes1/2/3 are rectangle,
ellipse and polygon. Rectangle carries its two corners. Ellipse carries
centre and positive radii as two pairs. Polygon carries its vertices.
At most one record of each kind, equal target tuples and distinct ids are
permitted, with total bytes at most65,536. Maximum normal packet is64,080
bytes. JS ids/revisions must be safe integers, encoded with checked BigInt
u64 conversion, without truncating them to u32 or comparing them to epochs.

Readback begins version:u32=1, globalCode:u32 and recordCount:u32.
Malformed envelopes have nonzero globalCode and no records. Otherwise each
record has the same8-byte header and requestId:u64, ok:u32, code:u32,
epoch:u32, frame:u32,targetRevision:u64. A successful point adds column/row
u32 and three f32 values. A successful region adds count:u32,
paddingExcluded:u32=0, areaPx2:f64 and mean/sd/min/max f64 for r,g,b in that
order. Refused records have only the common payload. Maximum readback is224
bytes. targetRevision is an ECHO of the worker-qualified target, not a native
canvas getter or effect notification. Query readback never advances a canvas
or source state. Reject malformed/mismatched replies0 without adopting data.

Native success validates epoch/frame against the actual committed source.
Copy returned bytes before another allocating native call and transfer only
owned copied readback, with no wasm view across await. No native JS object
graph, full pixel buffer or per-event pointer crossing is added. This is a
small requested readback on the existing boundary, not a fourth data channel.

Keep existing codes1..20 unchanged and add21=query unavailable,
22=invalid/empty query,23=query limit,24=query allocation refused. Use16 for
a stale source/target,17 for released,13 for a foreign input ticket and14
for a busy native Session. Local normalization/transport/malformed bridge
keeps code0. Extend the existing typed catalogue and conformance controls,
not numeric string matching or raw input error dumps.

### Independent fixtures and evidence stages

Native fixture: a3-column,2-row interleaved RGB image, row-major triples:
[(10,20,300),(20,40,-3.5),(30,60,9)],
[(40,80,12),(50,100,15),(60,120,18)]. readValue(1,0) returns20/40/-3.5,
readValue(2,1) returns60/120/18. Rectangle(-0.5,-0.5)..(1.5,0.5) includes
only the first two samples, area2,count2. R mean15/sd5/min10/max20,
G mean30/sd10/min20/max40, B mean148.25/sd151.75/min-3.5/max300.
Ellipse centre(0.5,0),radii(0.5,0.5) includes those boundary centres,
area PI/4. Triangle(-0.5,-0.5),(1.5,-0.5),(0.5,0.5) includes the same
centres, area1. Rectangle(-1,-1)..(1,0.5) retains full area3,count2.
Window/invert changes must leave these values/statistics unchanged.
The stage citation is PS3.3 C.7.6.3.1.2 and the approved D-29 pre-window
RGB rule. The population statistics and index geometry are the existing
geom providers' local contracts, not invented DICOM formulas.

For actual browser proof, independent ffmpeg plane inspection of existing
identity clip SHA521ba8aa confirms frame3,index(56,24) has Y235/Cb128/Cr128.
Record `/private/tmp/S48-F241-readout-white-plane-oracle.json` has own exit0,
raw plane digest and the rational neutral reference547500/2147, above255.
The forward coefficients were checked in
[PS3.3 2026d C.7.6.3.1.2](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.7.6.3.html).
This reference is not a claim of bit-identical converted cache channels.
Before applying the white reference, bind the actual accepted source's
native returned colour declaration to absent/unspecified matrix and studio
range under the existing resolution rule. At29fbee, metadata.colour is null
when absent or contains matrix_coefficients/full_range and their sources.
None or unspecified matrix2 with non-full range selects the existing
PARTIAL_RANGE PS3.3/BT601 provider. These metadata fields are declaration
inputs, not an executed-matrix getter. The output discriminator separately
tests their actual use. Do not infer native choice solely from ffprobe's
missing tags, add a getter or assume an arbitrary709/full-range reference.
At the qualified frame3 bitmap, require all native RGB channels above255,
while the canvas bytes are255. After window/invert the same readout triple
is unchanged while the expected physical bytes change. This distinguishes
an unclipped query from canvas byte sampling without a new tolerance.

| ID | Required observation | Wrong implementation rejected | Stage |
|----|----------------------|-------------------------------|-------|
| RQ1 | Exact3x2 point/ROI fixture, per-channel counts and values above255/below0, shape areas and boundary inclusion | Clipped/windowed values, planar stride, wrong row or per-channel membership | native CPU |
| RQ2 | Existing dense statistics consumers retain values/errors/order; old and caller-scratch polygon entries retain independent crossing fixtures and insufficient-capacity refusal without growth | A second formula, denominator, hidden edge allocation or changed folder geometry | geom and unchanged native consumers |
| RQ3 | Actual native epoch/selection/meta mismatch refuses without mutation, decode or fallback | Decoder history mislabeled as currently queryable pixels | native Session and video consumer |
| RQ4 | Owned/foreign/reused bulk tickets, malformed lengths and query during held candidate support preserve open intent/source;4000-point storage, admission refusal and every-return release are accounted | A readout supersedes an open, releases another input or hides native geometry allocation | native plus built wasm ABI |
| RQ5 | Point and ROI intents batch once per RAF, earlier same-kind intent16, invalid2^32/negative/fractional/nonfinite point does not retire a valid pending point or ROI, captured target changes refuse | Per-pointer crossings, truncation or values for another coordinate/source | core/actual worker CPU |
| RQ6 | Old actual query result held across newer valid intent, show, source adoption or canvas effect is refused16 before public values | Late numeric data displayed under a new image label | CPU and real Chrome |
| RQ7 | Visible3/current5 is unavailable until matching committed presentation, with no query-triggered Scroll/decode/show | Recovery hides missing retained data | CPU and held-copy Chrome |
| RQ8 | Queued/issued close17 and terminal0, old ready/results ignored, postthrow settles both kinds and later valid transport recovers | Stranded callers or resurrected query lifetime | public/worker CPU |
| RQ9 | Actual native colour declaration/fallback inputs first qualify PS3.3 studio use, then matched wasm at qualified frame3 reports unclipped white unchanged under window/invert; single-sample ROI count1/sd0/area1 | Wrong matrix context, mock or rounded RGBA stands in for native committed RGB | built Chrome |
| RQ10 | Crop query validates native visible-grid bounds; direct same-module wrong-epoch query export refuses without new getter/second instance | Coded dimensions or worker-only source check hide native mistakes | built wasm/Chrome |
| RQ11 | Intended stage/membership/identity mutation fails a named numerical or lifecycle assertion, exact restoration followed by green | Compiler/setup failure called semantic sensitivity | scoped native and integrated controls |
| RQ12 | All accepted browser controls and unchanged mono/RGB/ICC/palette and folder query/calibration consumers remain, final source/artifact/graph sizes match | Query support changes image owners, unit policy or shipped module closure | combined feature tree |

### Write ownership, tier and approval boundary

Proposed files: existing Session/video/glue and a concrete video/query.rs,
video.rs/protocol/worker/core index and tests, a concrete video-query.ts codec
and test, geom stats/region/lib re-exports and their tests, optional video-worker geom dependency,
lock/graph proof only if the actual resolved closure requires them. List
unchanged dense callers and verify them before generalizing the provider.
Do not edit existing viewport math, colour conversion, caches, tolerances,
main/decode wasm budgets or folder routes. Add only the named local geom
edge to the video graph after inspecting its actual closure, never relax
the allowlist to make a build green.

All arithmetic uses existing native providers on tiersA/B/C, with no GPU
needed for queries. wasm-bindgen remains only in ocelli-wasm. No unsafe,
decoded frame transfer, native object graph or render-loop allocation.
Temporary query storage is per explicit command, not retained per frame.
CPU tests and compilation cannot qualify actual readback bytes or canvas
identity. Initial implementation grant, when approved, is source/CPU only.
Matched release modules, ordinary size checks, actual Chrome and semantic
controls require the later exclusive artifact/browser lease.

LLD impact: public-api, pixel-pipeline, frame-open, build-targets and feature
availability describe final query coordinates, units, source association,
unavailable cases and compiled closure. README names the library readout
methods and their index coordinates. Folder use/more documentation waits
for its actual server-held-frame consumer, which this proposal does not
implement or replace. DICOMweb, folder integration, corpus and benchmark
instruments and deferred measurements remain separate open ACs.

### Design review resolution

Pass3 and consumer delta2 independently approve the private packed layout,
real scalar iterators, phased allocation ownership and lifetime compatibility
at reviewed proposal SHA42353e22. Canonical readout design pass3 records the
reports and scope. There are no new operator questions. Implementation waits
for complete provider reconciliation and an explicit bounded GLM grant.
The1MiB bound is per native transaction and named associated payload, not
a global browser transport-queue or combined high-water acceptance.


## Coordinator publisher consumer correction, 2026-11-17

Fresh matched native/API unione54eb714 passed50 of52 standing browser
checks. The publication-order and held-recovery checks both caught a real
consumer defect. Session commitment is absent after Scroll while the older
physical bitmap can remain. The new native publisher correctly returnsfalse
instead of throwing. The existing resize consumer ignoredfalse, advanced a
successful-publication revision and claimed the current selection over a
blank cleared canvas. The original expected-refusal assertions are retained.

False from the converted publisher must follow the existing publication
failure path in show and resize. A changed current-source resize still
records its physical clear, with null producer index and one revision step.
If republish returnsfalse, its own acknowledgement is unsuccessful with
the existing error path, not a second successful-publication revision/index.
A show whose publisher returnsfalse reports its own shown refusal0 through
the existing failed-publication path, with no new successful revision, index
or ring claim. This does not promise physical rollback after arbitrary
post-write failures. Existing true results and declared legacy void-return
behavior for show/resize remain compatible. The presentation handler still
requires strict boolean, accepts a valid no-frame choice without paint and
reports undefined as its named bridge error. Native publication truth,
window ownership and source guards remain unchanged.

Implementation is a bounded GLM worker.ts and worker.test.ts repair on the
complete isolated provider union. Meaningful actual producer controls must
exercisefalse after changed resize and show, preserving prior association
facts and all current source/terminal behavior. The existing52 real Chrome
controls must pass with their original assertions unchanged after a fresh
core build. No native rebuild is needed if native source/artifacts remain
identical. Actual window-specific controls remain subsequent work.


## Coordinator DICOMweb video proposal, 2026-11-17

Approved component design after general review1 and consumer delta2. No
implementation grant follows this approval alone. Existing GLM leases remain
bound to their private approved plans. This section does not change
the folder worker-planes-to-local-held-frame route or introduce F202.

### Scope and source authority

Support initial and replacement library video opens from bounded WADO-URI
Part10 and WADO-RS single-instance multipart responses. RetrieveFrames and
rendered representations do not supply this input. Servers offering only
rendered video remain a named gap. Native WebCodecs support/refusal and F242's
MPEG2 boundary remain unchanged. No software video fallback is added.

PS3.18 2026d [URI Service](https://dicom.nema.org/medical/dicom/current/output/chtml/part18/chapter_9.html)
requires the study/series/object UID query context. Its URI media-type rules
forbid transfer-syntax and charset parameters. Existing bounded
DicomwebClient.retrieveWadoUri already requests application/dicom.
[Instance media types](https://dicom.nema.org/medical/dicom/current/output/chtml/part18/sect_8.7.3.html)
identify application/dicom as the PS3.10 file representation, including video
transfer syntaxes. [Instance resource payload](https://dicom.nema.org/medical/dicom/current/output/chtml/part18/sect_10.4.3.3.html)
contains the requested instances. These are representation requirements,
not claims that a fetch's completion order establishes source freshness.

Source facts use fullunion98887aa1, with reports
/private/tmp/S48-F241-dicomweb-video-groundwork.md and
/private/tmp/S48-F241-dicomweb-intent-groundwork.md. Native MIME, parsed DICOM,
UID identity and prepared-video providers remain the only attribute authority.
No JS MIME/Part10 parser, BitsStored guess or HTTP parameter overriding File
Meta is introduced. All query strings/UID fixtures in tests are synthetic.
Errors name static classes and do not echo response values or requested UIDs.

### Public entry and common open ownership

Add VideoDicomwebRequest and VideoSource.openDicomweb(request):Promise<void>.
The request captures representation wado-uri or wado-rs, the existing bounded
client's studiesServiceUrl, wadoUriUrl, injected fetch and optional cache,
expected studyUid/seriesUid/instanceUid, and optional AbortSignal. Both base
URLs use the existing client's configuration shape. The representation
selects its existing retrieveWadoUri or retrieveInstance method. No client
wrapper class, duplicate transport, arbitrary response callback or public
native-response injection API is needed.

Extend loadVideo's mutually exclusive initial input union with
{dicomweb:VideoDicomwebRequest}. Existing raw and instance options remain.
Normalize its identifiers, representation, endpoint configuration, callable
fetch and signal before transferring the initial canvas, as existing inputs
do. Capture primitive values and the fetch reference once, never reread a
mutable request during later awaits. Malformed openDicomweb input rejects
VideoError0 with no post, intent retirement or onError. The initial loader
retains its existing VideoControlRefused/OcelliError normalization convention
before canvas transfer. An already-aborted signal rejects
the existing transport Aborted error before retiring another valid fetch.
Closed or failed entry follows the existing open-local refusal0 policy.

Use the existing source request allocator, open-intent counter and pending
map. An open entry has a concrete fetching or posted phase. A valid fetched
open reserves its own logical id/intent BEFORE fetching and retains that SAME
id/intent for the eventual native post. Calling ordinary open later would
incorrectly give an old HTTP completion a new intent, so do not implement this
as fetch followed by an unrelated public open call.

A newer normalized local or remote open retires only older FETCHING entries
with VideoError16 and aborts their owned transport controllers. Invalid local
input does not retire them. Already POSTED native candidates keep their
existing actual-acceptance rules. In particular an actually accepted A may
still adopt while a newer HTTP request is pending or later fails. A newer
mere issue never becomes an actual native acceptance fence. No native source
epoch is ordered numerically and no native release is used to cancel HTTP.

An unposted retired body may never call the native issue seam, even if an
injected fetch ignores abort and completes late. Remove its pending entry,
drop body references and observe all losing asynchronous completions. Its
promise settles exactly once. This is an explicit latest-normalized-intent
rule for unposted transport, not a change to accepted native adoption.

The bounded client's receive callback only captures its owned raw bytes and
response kind, then returns. Native open is invoked OUTSIDE that callback
AFTER retrieval settles and the same fetching entry/signal is rechecked.
This prevents callback wrapping from erasing VideoError and prevents an
HTTP abort check after receive from relabelling an actual native acceptance.
Never mutate shared DicomwebClient callback/error semantics for this entry.

Caller abort applies only while fetching, through one owned AbortController
and an owned user-signal listener. Before posting, an abort reports existing
transport Aborted, drops the body and makes no native call. On transition to
posted, remove that listener and do not claim later caller abort can cancel
or undo native acceptance. Once posted, the promise reports its own actual
native outcome, preserving existing open semantics. This phase boundary is
part of the API documentation, not a rollback promise. Close retires fetching
entries17 and terminal worker failure retires them0, then uses existing
posted-request handling. New calls after terminal state retain open0.

For the initial loader, fetching explicitly includes the PRE-READY startup
wait as well as HTTP. Reserve the same pre-post operation immediately after
source construction, before fallible geometry setup or awaiting ready, and
attach its abort/terminal ownership then. Native post requires actual ready
and the completed bounded body. Do not leave the existing bare ready promise
outside this cancellation scope. The operation owns and can dispose startup
message/error subscriptions, observes losing promises and rechecks an already
aborted signal when acquiring ownership. Abort while ready is held settles
transport Aborted without fetching or posting native open. Loader failure
cleans up the internal source and its subscriptions, preserves the primary
refusal and terminates only a worker it owns. The existing rule is exact:
options.worker === undefined is owned, ANY supplied factory is caller-owned.
Do not terminate a supplied worker or claim the canvas transfer can roll back.
Late ready/body continuations cannot reopen or post after retirement.

Transport failures retain their own existing DicomwebError/OcelliError on the
returned promise. Unposted cancellation and local preparation/postthrow do
not synthesize playback onError callbacks. Already-posted native VideoError
and actual worker-error handling retain their existing callback behavior.
No new error namespace or generic CommitRefused wrapper hides native refusal.

Post preparation and synchronous postMessage throw must remove the real
pending entry, release fetching resources and settle that operation0 once.
Refactor the common issue seam so existing local opens gain the same cleanup.
Do not advance last-adopted state or alter an unrelated pending request.

### Encoded representation and native preparation

Keep the five-argument video_open_input ABI and add private input kind2.
It carries empty raw uid and bitsStored0, just as an instance input cannot
supply replacement pixel attributes. Extend the private worker input with
encoded response body, representation, boundary for RS and expected UID
identity. These are transport/request context, never JS-resolved attributes.

Kind2's SINGLE existing bulk ticket owns an encoded envelope. Four explicit
little-endian u32 words are magic0x31525744, version1, contextByteLength and
bodyByteLength. They precede bounded UTF8 JSON context and then the complete
raw response body, with no trailing bytes. JSON contains representation,
expected UID triple and boundary only for RS. Unknown/missing fields, wrong
representation/boundary combinations and malformed lengths refuse Instance20.
Context is at most1024 bytes and body at most33554432 bytes, so maximum
input is33555472 bytes, below the existing64MiB bulk cap. No second ticket or
new result channel is added. Existing alloc/copy/claim ownership applies.

The claim occurs ONCE through claim_owned before any owned-envelope/native
validation, stamping exactly one native open intent. Foreign/missing/reused
tickets preserve the existing transaction laws. An owned invalid envelope is
a new refused candidate and may retire an older pending native candidate,
while preserving the last accepted source. Preparation never stamps a fresh
intent and the usual install_candidate support/acceptance pipeline is reused.
Operation-local UTF8 opened outcomes retain their current schema/codes.

URI parses one Part10 with decoded_dataset_max67108864. RS uses the existing
native MIME parser under encoded_body_max33554432, decoded_max67108864 and
max_parts1, requiring exactly one application/dicom part. Empty/multiple parts
refuse. Reuse prepare_parsed_video_instance after that parse, never parse the
same object again or feed MIME framing to the Part10 parser.

Extract the existing folder expected-identity checks into the actual native
provider and use them from BOTH folder and video. Require UI VR, one value,
existing UID syntax/padding normalization and exact Study/Series/SOP Instance
UID matches. Preserve the folder's current behavior and static error classes.
For video also reject a present File Meta MediaStorageSOPInstanceUID that
contradicts the dataset/request. File Meta supplies transfer syntax and parsed
attributes supply the video declarations. If an RS part supplies an explicit
transfer-syntax parameter, the native composition must reject disagreement
with File Meta and cannot use it to override the body. Share existing MIME
parsing, including quoted parameters, rather than introducing a second parser.
Native identity, malformed MIME/context and limit errors map to Instance20.
A valid still image retains NotVideo and supported video retains its own
existing codec/colour/support refusal codes.

Preparation borrows the envelope's body range rather than creating a second
whole-body split/copy merely to remove its header. The native parsed object
and prepared stream have their existing bounded ownership. Release raw,
context, parser and candidate temporaries on every refusal/acceptance path.
No extra retained cache, decoder pool, fixed allowance or wasm budget is
approved. Browser chunks/assembly, source post clone, worker/envelope/bulk,
parsed data and prepared stream are DISTINCT owners to enumerate in the
implementation receipt. Per-response bounds do not prove combined memory
high-water, especially when an injected fetch ignores cancellation. Combined
memory acceptance remains deferred under the unchanged existing target.

### Controls, write set and acceptance boundary

| ID | Required observation | Plausible wrong implementation rejected |
|----|----------------------|----------------------------------------|
| DW1 | Initial and replacement URI/RS use only existing encoded-instance request paths and real native parsing, expected UIDs and all60 identities of the synthetic stream | Rendered bytes, MIME-as-Part10, JS attribute guess or mock substituted for native preparation |
| DW2 | Empty/two-part RS, malformed boundaries/context, wrong UID VR/VM/value, FileMeta mismatch and part syntax disagreement refuse20 while old metadata/range/window/bitmap survive | Wrong instance or header override installs silently |
| DW3 | Chunk cap and EOF checks retain existing bounded client behavior and abort/cancel releases its own transport resources | ContentLength trusted or unbounded response assembled |
| DW4 | Old HTTP finishes after newer local/remote normalized open and never posts, both when abort works and when the injected provider ignores it | Late HTTP gets a fresh newer native intent |
| DW5 | Already-posted A actually accepts while newer HTTP is pending then fails, and A still adopts its own actual result | Latest transport issue suppresses actual acceptance |
| DW6 | Abort before post makes zero native calls, abort after post does not relabel or undo own actual result, native refusal remains VideoError rather than generic CommitRefused | Transport outcome claims native rollback or erases own refusal |
| DW7 | Abort while initial ready is held settles without fetch/native post, startup subscriptions release, only default-created worker terminates, supplied factory survives and late ready cannot reopen. Close/error retire entries17/0 once and postthrow cleans only its own entry | Stranded initial load, wrong worker termination, leaked entry, late install or duplicate settlement |
| DW8 | Direct built kind2 owned/foreign/malformed input controls, same-module actual support/adoption and meaningful intended stale/identity negative | CPU mock or setup exception called native/Chrome proof |

Source/CPU implementation first, then an isolated matched module/core build,
unchanged size/graph limits and exclusive actual Chrome controls. No live PACS
or patient payload is required. No timing/RSS/HWM or benchmark acquisition is
authorized. Existing library and folder/DICOMweb clients retain their affected
consumer regressions. The folder video-frame route remains separate.

Actual write ownership: native ocelli-dicom dicomweb/identity/frame_open and
tests, existing folder identity caller, wasm video preparation/glue and tests,
core video/protocol/worker/index and tests, current browser harness and final
public-api/frame-open/build-target/availability documentation. Any resolved
graph change requires an exact actual delta and a reviewed named local edge,
not a widened allowlist to green. No new trait, forwarding-only wrapper,
software decoder, dependency version, tolerance or budget change is implied.

General review1 and consumer delta2 confirmed common pending-map phases,
error/abort precedence, envelope/body lifetimes, shared native UID/MIME paths
and the explicit initial pre-ready cleanup at reviewed SHA74db4be9. Canonical
DICOMweb design pass2 records those scoped0D/0S/0N confirmations. There are no
new operator questions. Any implementation needs a bounded GLM lease on a
complete reconciled provider base and separate executed source/runtime proof.

## Folder converted-frame foundation, proposed 2026-11-17

Status: bounded foundation approved after independent pass3 with0D0S0N
on2026-11-17. This grants only FH1-FH11 and their named native consumers.
It fills in the held-frame part
of the approved page-worker planes to local-process route. The source,
upload, worker destination and page lifecycle contracts still need their
own concrete design before that route can be built.

### Confirmed representation and affected consumers

`ColorTransform::map_video_planes` writes caller-owned `Rgb` triples. The
current folder `HeldFrame` owns integer sample bytes with a
`StoredPixelDescription` and byte order. Those representations cannot be
interchanged by relabeling the bytes. Video RGB is already converted, can
be negative or above255 and remains raw until a display draw.

Use one concrete pixel-owner enum on `HeldFrame`: packed integer samples
with their description and byte order, or converted `Vec<Rgb>`. Move the
producer's converted vector into the latter variant. Do not retain a second
full-frame sample owner or manufacture an integer descriptor for floats.
Frame facts, calibration and sample-table frame identity remain explicit
frame metadata. A converted recipe must not run a second matrix, sample
scale or ICC transform.

Make the colour recipe itself concrete: `ColourRecipe::Packed` owns one
`Box<PackedColourRecipe>` containing the current transform, ICC disposition
and palette-fallback fields. `ColourRecipe::ConvertedVideo` carries only the
original source's ICC-presence boolean, never profile bytes or a transform.
`Recipe::Colour` holds that enum directly, replacing its
current outer box. Packed colour retains one box and converted colour needs
none. `colour::recipe` still returns a borrowed colour recipe for value and
statistics callers, now with an exhaustive two-case dispatch. Do not use a
dummy transform, optional transform whose absence is ambiguous, or a second
borrowed wrapper hierarchy.

The converted construction/insertion entry takes the intended file key,
sample index, actual sample-table count, dimensions, owned RGB vector, the
source-derived ICC-presence flag and
the supplied facts/calibration results together. It checks count positive,
index below count, nonzero checked dimensions within the existing folder
`MAX_PIXELS`, converted width no greater than the existing65536-pixel
`BAND_PIXELS` bound, and exactly one `Rgb` per pixel before construction. Reuse
that existing band constant rather than introducing a second numeric limit.
The width cap keeps a complete row within the current whole-row scratch
policy, including directly constructed converted frames. The same
validated index is used for insertion. Zero dimensions refuse Attribute,
checked size overflow, width beyond that band bound or the existing pixel
cap refuses TooLarge, wrong RGB
length refuses Decode, and zero count or index outside count refuses Frame,
all before insertion. `HeldFrame.frames` is the
actual table count, not a substitute DICOM Number of Frames. Source/file
qualification remains a required precondition of the later upload design.

The constructor sets converted colour recipe, preserves the supplied facts
and calibration results without inventing attributes, and marks automatic
window and scalar ValueFacts as ColourNotApplicable. Metadata errors keep
their existing consumer-specific use: RGB readout does not acquire a spacing
requirement merely because calibrated measurements need spacing. Converted
preview keeps `Preview.icc` and its header as the source's profile presence,
not an applied-profile flag, and reports palette fallback false. No profile
is applied. The source inspector separately states that video colour comes
from the stream and a present ICC profile was not applied. An inconsistent successful
pixel-owner/recipe pairing refuses Decode before any integer unpack or RGB
read. Existing packed recipe errors keep their refusal behavior.

The affected consumers are `preview::render_held`, colour band access,
`value::colour_value_json`, `measure::colour_statistics`, every integer
sample accessor, `HeldFrame::charged_bytes`, cache insertion and the cached
frame drop, retirement and byte-recycle paths. Audit their exhaustive matches
and image fixtures together. Include `serve.rs`'s direct sample extractions,
decode/recycle continuations, colour-workspace dispatch and grey sizing in
that owner/accessor migration. The native folder does not depend on the wasm
boundary crate.

### Sampling, display and resource ownership

Existing colour band access supplies both readout and statistics. For
converted frames, it takes the checked row range directly from cached RGB
and fills at most the existing bounded scratch band. It does not unpack
integers, rescale, clip, window or apply ICC. Existing packed branches keep
their providers. Raw observations use RGB units and report paddingExcluded
as zero. Numerical zeros participate in the selection like other finite
channel values.

Rendering uses the existing `ColourWindow` followed by the existing renderer
byte sink. The current integer `colour_bytes_into` entry is insufficient:
it deliberately rejects stored colour outside the display range. A named
converted-RGB entry may share its existing private byte sink and window
provider. It must not add a rounding, clamp or window formula in the viewer.
Window into bounded draw scratch while cached raw RGB remains immutable.

Both colour recipe variants share the existing folder draw request policy
and validation order: presets, window index, series window and a non-LINEAR
function refuse ColourNotApplicable. Numeric window and invert remain
supported, with the current omitted-field defaults128/256 and existing
ColourWindow validation producing Window for an invalid pair. The library's
different preset policy does not replace this folder policy. Packed draw
output and refusal mapping remain unchanged.

The new renderer entry takes immutable raw RGB, columns, a validated
ColourWindow, existing RGB scratch and caller-owned three-byte output. It
requires nonempty whole rows, nonzero columns and exactly three output bytes
per input pixel, with checked arithmetic. Wrong output length refuses
RasterError::OutputLength, invalid extent or scratch admission refuses
RasterError::Extent. Every channel in the displayed input band must be
finite, otherwise it refuses RasterError::Unavailable. All checks and scratch
admission precede the first band-output write. Finite negative and above255
inputs remain allowed and reach the shared byte sink only after the window.
Do not use that sink's existing nonfinite-to-zero behavior for this entry.

The converted folder branch maps that unavailable result to Attribute,
extent/admission to TooLarge and an output/layout mismatch to Decode. Its
invalid-window result remains Window from the shared request validator.
This new branch does not change the packed renderer's existing mapping.
A later-band failure returns no preview for publication even if earlier
scratch bands were filled. This whole displayed-band rule is independent of
value/ROI selection-local finite checks. Construction does not scan the
entire vector for finiteness and thereby poison an unrelated finite query.

The cache charges the active vector's actual capacity times the element
size, plus the actual frame size and its charged recipe/value heaps. Packed
recipe charging includes its one box and existing transform heaps. Converted
recipe has no heap. For converted frames additionally count the actual
capacities of owned FrameFacts strings/corner data through one concrete heap
size calculation. Facts errors and inline calibration add no hidden heap.
The existing packed FrameFacts heap omission is legacy scope, not evidence
that all metadata was already charged. Preserve its existing admission terms
apart from the actual struct-size change, and make no total resident-memory
claim from that legacy accounting. Do not silently broaden packed charging.

Converted RGB never enters the integer `Vec<u8>` recycler, free-byte counters
or same-length byte-reclamation candidate lists. Ordinary budget eviction
and forget can drop either owner. Refused insertion still returns the
existing reader Arc for its own response, so the allocation releases only
when its final reader drops. The later upload design must charge the
producer/inflight owner before cache admission and through rejected readers.

Converted-frame insertion explicitly skips `take_encoded_if_ready`, even
when every converted frame index is cached or the source has one frame.
Packed insertion retains the existing all-frames retirement rule. This
discriminator belongs in the foundation, not a later source patch. It does
not pin encoded files against ordinary LRU pressure or forget. The future
source design must account separately for source/table owners and outstanding
upload/preview readers, without relying on converted-cache completeness.

The folder keeps its existing single page-edge to index-centre coordinate
conversion. Library query coordinates do not replace that convention.
Existing region membership, calibration and population statistics remain
the providers. A selected nonfinite channel refuses the complete observation.
An unrelated pixel outside the selection does not poison it.

### Acceptance controls and boundary

| ID | Required observation | Wrong implementation rejected | Stage |
|----|----------------------|--------------------------------|-------|
| FH1 | Converted RGB above255 and below0 is unchanged through readout and channel statistics before and after window and invert, while display bytes change | Integer relabel, clipping before readout or mutating cached RGB | Native consumers |
| FH2 | Independent rectangle, ellipse, polygon and last-column cross-row fixtures retain the folder coordinate convention and raw channel values | Library half-pixel convention copied into the folder or wrong stride | Native consumers |
| FH3 | Existing studio and full-range 8/10-bit plane fixtures convert once, then the produced vector moves into the held owner | Re-conversion, second scale or ICC pass | Native conversion and held-frame composition |
| FH4 | Excess RGB capacity is charged, rejected insertion and forget release it, integer recycle behavior remains unchanged | Uncharged float owner or float allocation treated as integer bytes | Actual cache owners |
| FH5 | Mono, RGB, palette and ICC image controls retain their existing output and refusals | New representation weakens existing image acceptance | Native regressions |
| FH6 | A deliberate raw clipping or second-conversion mutation fails its intended raw-value assertion, exact source restored and green | A screenshot or display-byte assertion mistaken for raw preservation | Negative control |
| FH7 | Converted renderer rejects wrong output length, empty/non-row extent and nonfinite display input before changing sentinel output, but windows finite negative/above255 RGB through the shared sink | Silent black for nonfinite, partial band write or premature clipping | Renderer provider |
| FH8 | Converted construction rejects dimensions/count/index/sample-length mismatch, owner/recipe misuse refuses, and preset/index/series/non-LINEAR/invalid numeric-window controls retain the selected folder policy | Dummy descriptor/transform or library caller policy applied to the folder | Native consumer composition |
| FH9 | Inserting all converted frame indices retains the encoded file absent ordinary pressure, while the packed all-frames retirement regression still passes | Converted cache completeness retires the seek source | Actual cache insertion |
| FH10 | Converted charge includes excess RGB capacity and owned facts capacities, no float reaches byte reuse, and a refused/forgotten frame remains alive only through its actual reader Arc | Length-only charge, metadata omission or claimed immediate free with a reader alive | Native owner lifetime |
| FH11 | Width65536 with height1 constructs and uses one supported whole-row band, width65537,height1 and width65538,height2 refuse TooLarge before insertion or scratch growth | Pixel-cap-only admission permits a row larger than the promised65536-pixel band | Native admission boundary |

Use the earlier approved3x2 RGB values and independent geometry expectations
for FH1 and FH2, with the folder's existing point conversion applied once.
This is consumer composition evidence, not actual browser video playback.
The future HTTP tests must call these same consumers with an actually posted
frame and qualify its source and sample identity.

No HTTP route, source-generation scheme, new decoder, dependency, memory
budget or performance acquisition is approved by this foundation. The complete
folder design must still specify bounded planes admission, desired-frame
reservation, late upload refusal after seek or forget, encoded-source
lifetime, the shared WebCodecs producer's destination and the page's actual
cine and inspector behavior. No full-feature completion follows from FH1
through FH6 alone. Memory and timing observations remain deferred.


## Folder source and planes transport proposal, 2026-11-17

Status: approved after independent pass3 with0D0S0N on2026-11-17.
Implementation proceeds through the bounded handoffs below. The approved
FH1-FH11 foundation is separate. This section supplies the concrete native
source, reservation and transport contract missing from the original route A.
The shared producer and page composition below are contract requirements,
with a separate implementation handoff after this design is clean.

### Existing authority and chosen owners

The normative source remains the transcribed HLD boundary and codec rules,
PS3.3 colour rule, original route A and operator decision2 above. They do not
specify HTTP tokens or source ownership. Those are project choices here.
The native folder never depends on ocelli-wasm. Browser decoding still uses
the existing Rust WebCodecs producer, not a second JavaScript demuxer or
planner. A native or browser source is never identified by a file name,
last-modified time, currentTime or decoder history alone.

Extend the existing value at HeldKey::File(FileId) to ordinary PostedBytes
or a prepared folder video source. Keep the same non-reused FileId and page
ownership, not a second independently evicted source map. The prepared owner
holds one extracted stream vector, one SampleTable, transfer syntax, Bits
Stored, narrow source declarations, source ICC presence and bounded original
metadata-only bytes. It owns no decoded frame. The metadata bytes come from a new narrow native helper over the SAME parsed
object. After prepare_parsed_video_instance has extracted its stream and all
source declarations, consume ParsedDicom::into_object, remove top-level Pixel
Data, Float Pixel Data and Double Float Pixel Data, then call the existing
dicom-object write_all into a bounded fallibly growing Vec writer. The
metadata File Meta retains the original transfer syntax. dicom-object0.10.1
writes encapsulated-syntax data sets without a pixel decoder. No parsed-object
clone or fragment owner survives. Serialization failure or capacity beyond
the source metadata cap refuses before installation. The existing
split_pixel_payload walker is NOT used here: it supports uncompressed syntax
and defined-length Pixel Data, so it cannot strip these video objects. The
original posted body is
released after successful replacement and its last existing reader.

A new concrete SampleTable owned-heap-size method counts actual capacities
of samples, reassembled TS bytes, codec string and description. The source
charge includes those heaps, stream and metadata byte capacities and actual
source structure. Sample ranges for TS continue to use sample_data and its
reassembled owner. Never infer capacity from slice length or clone the table
for another owner. This source charge replaces the old posted byte charge
under the same LRU key. Existing packed files retain their accounting.

Preparation uses the actual parsed object and prepare_parsed_video_instance,
then codec demux. It captures metadata-only bytes and ICC presence from that
same file. Existing frame_facts and calibration_inputs remain the metadata
providers, evaluated for the requested sample through a narrow helper over
the retained metadata bytes. Their existing invalid/out-of-declared-range
metadata results remain explicit, while table sample count and index govern
video identity. A wrong DICOM Number of Frames does not shorten the table,
invent valid per-frame metadata or prevent RGB readout. No metadata result
becomes a fabricated spacing or calibration success.

Preparation is outside the cache lock under an existing decode permit.
Before replacing the entry, recheck under the cache lock that the exact
original PostedBytes owner remains live for that FileId and page. A missing,
evicted, forgotten or already replaced entry refuses. No Flight/doomed
entry or surviving Arc alone authorizes replacement. Invalid preparation
leaves the existing entry untouched. Concurrent preparations may reuse a
prepared winner only when it is the same FileId and same live source.

Source stream and metadata byte limits derive from the existing64MiB video
bulk/input ceiling. Visible pixels use the existing library converted-frame
ceiling,64MiB divided by12, plus folder MAX_PIXELS and BAND_PIXELS width.
This route does not raise those limits or promise larger browser frames.
Dimension multiplication, sample count conversion and all charge arithmetic
are checked. Named too-large or allocation refusals precede installation.
Ordinary LRU eviction and forget may revoke a source. Converted completeness
never retires it. A cached converted frame may remain readable afterwards,
but another decode/upload requires a newly posted live source identity.

### Page slots and wanted-frame authority

The existing page supports at most nine viewports. Keep at most nine fixed
video reservation slots per live PageToken, within existing page ownership
and sweep lifetime. Each slot contains a safe integer issue high-water mark
and optional selected FileId, table sample index and worker epoch echo.
A page owns one increasing issue counter per slot across file changes and
worker replacement. Exhaustion refuses before mutation, never wraps.

A valid want names page, slot0..8, live source FileId, sample index, issue and
worker epoch. Native route headers are X-Ocelli-File, X-Ocelli-Page,
X-Ocelli-Frame, X-Ocelli-Video-Slot, X-Ocelli-Video-Issue and
X-Ocelli-Video-Epoch. Slot, sample and epoch are canonical unsigned decimal
u32 values, with slot additionally0..8. Issue is canonical decimal in
1..=Number.MAX_SAFE_INTEGER. Page and FileId retain their existing parsers.
Duplicate, missing or unusable required headers refuse without changing
a reservation. All scalar validation and sample bounds checks precede changing
the slot. A strictly newer issue replaces its wanted tuple. The same issue
and identical tuple is an idempotent retry. A lower issue or same issue with
a different tuple refuses stale. Two viewports of one source are independent.
A native cache hit is reported for the exact tuple, not inferred from the
worker's previously shown index. A miss authorizes only that exact upload.

Selection of another file in a slot and explicit release use a newer issue
to clear the old wanted tuple before any new decode. Retain the high-water
mark until the page loses its final live file or is forgotten. File forget
revokes every slot selecting it. Page forget removes its slots and files.
Source eviction invalidates wants through live-source lookup even if a slot
still contains the old identity. Sweeping never leaves slot maps for pages
that hold nothing. A late want cannot create page/source ownership anew.

Uploads qualify live page/source and the exact wanted tuple before body
admission and again atomically with cache insertion after conversion.
Recheck source owner identity after any cache reservation that can evict it.
The final commit requires BOTH source and new frame to remain admitted.
If their charges cannot coexist, refuse cache admission and acknowledge no
frame. Do not publish200 from the foundation's response-local Arc when cache
insertion was refused. No stale upload may recreate an absent FileId.

A source Arc borrowed for preparation, delivery or upload remains an owner
after eviction. Pair each such borrow with an RAII inflight charge until its
final request reader drops. A conservative full source charge per outstanding
lease is permitted and explicitly overcounts shared live allocations. Do not
claim it is exact process RSS or a new cache budget. Plane bodies, temporary
10-bit words and RGB capacity are separately charged to their actual owners.
Conversion uses the existing two decode permits, never32 connection-sized
RGB allocations. Rejected insertion retains its RGB charge until the final
actual reader drops. No cache lock is held over body reads, conversion or HTTP.

### Concrete HTTP shape and bounded admission

Use POST /video-source with existing file and page headers and an empty body
to prepare or describe a live source. Return its source identity, actual
sample count, timing, coded/visible sizes, colour and diagnostics. POST
/video-stream with the same live identity and empty body returns those exact
extracted encoded bytes to the page worker once. Its UID and Bits Stored are
native response metadata, never caller authority. Both routes refuse gone
rather than reposting a source internally. They never return decoded pixels
to the main thread. The worker fetches the encoded body itself.

POST /video-want carries the validated slot/issue/sample/epoch headers and
no body. POST /video-release carries page/slot/new issue and no body. Returns
carry only qualified scalar identities and hit/miss or named refusal.
Native FileId and worker epoch are distinct namespaces. An epoch is compared
only inside the source/slot/issue tuple, never used as a FileId substitute.

POST /video-frame names the same FileId and page in existing HTTP headers.
Its slot, issue, sample and epoch headers duplicate their binary fields and
must match exactly. Its fixed48-byte little-endian header contains magic:u32=0x3146564f,
version:u32=1, issue:u64, slot:u32, sample:u32, format:u32, columns:u32,
rows:u32, payloadLength:u32, workerEpoch:u32 and reserved:u32=0. Format1 is
I420,2 is NV12 and3 is I420P10. Header and body must agree exactly, including
no trailing bytes. Require positive even visible dimensions, supported width
and pixel ceiling, and source visible dimensions/depth agreement. Payload
is tightly packed Y,Cb,Cr for I420, Y,CbCr for NV12 and little-endian
16-bit Y,Cb,Cr for I420P10. Eight-bit payload is pixels*3/2 bytes and
10-bit payload is pixels*3 bytes, with checked arithmetic and exact lengths.
No arbitrary strides, plane offsets, RGB payload or unsupported format is
silently normalized.

Before collecting the body, require usable Content-Length, qualified file,
page and slot headers and a live wanted reservation. Cap the declared length
at48 plus three times the existing converted-pixel ceiling. After reading
the fixed header, compare exact dimensions/format-derived length before
reserving the payload. Reject malformed or oversized input before a body-sized allocation. The
existing bounded header read-ahead may already contain a small body prefix,
which remains charged. It is not permission to reserve or collect the full
planes before the fixed-header checks. BodyCharge records actual collected
capacity. Do not use the
generic1GiB BODY_CAP as the video planes limit or allocate a full generic body
then announce a smaller route limit. Malformed input is400, oversized413,
gone410, stale409 and unavailable permit/cache503, with static named reasons.

A small pure tight-plane/depth helper in ocelli-pixel is the shared lower
provider for format, checked plane ranges and10-bit word assembly. Both the
existing wasm build_planes wrapper and native upload use it. Native conversion
uses the existing ColorTransform video matrix, DisplayScale and map_video_planes
once. Caller error mapping remains explicit and existing library codes stay
unchanged. No new dependency, trait, matrix or quantization formula is added.
Move the converted Vec<Rgb> into the approved foundation constructor, supplying
actual table count, index, source ICC presence and metadata results.

On a video frame miss, /preview, /value, /measure and region consumers return
video-frame-required, never feed stream syntax to the image registry. Hits
use the actual converted held owner and existing consumers. Successful upload
returns only the accepted tuple. The page then requests its normal preview.
An intervening eviction may require another qualified want/decode. Preview
publication still checks the page's current file/frame/window/geometry issue.
Upload acknowledgement alone is not a physical-presentation event.

Coordinator note of 2026-11-21: the existing region consumer changed under
F-279, whose approved plan windows a colour region through Rec. 709
luminance rather than refusing it (F-279 plan, the operator decision and the
`POST /region` row). A converted video frame hit therefore answers 200 with
its luminance extremes, and the native-source stream test in `serve.rs` now
pins that reply, one pixel at 224.2517865709613 within one f32 ulp, where
it first pinned the pre-F-279 refusal of 400.

### Shared producer and page composition requirements

Add a concrete Library versus Folder destination to the existing Rust
WebCodecs session. Open/support/plan/queue/output selection/copy/close/flush
and decoder backstop remain the same providers. The transport deadline below
is separate. Open a lazy private Folder worker and wasm instance per occupied
video slot, at most nine per page. Each instance has its own existing VIDEO,
WAITS and OPEN_INTENT globals. Reusing the producer implementation does not
mean sharing one mutable session between slots. Hide/removal, page unload
and slot release close that decoder, abort its owned uploads and terminate
its page-owned worker. File replacement in a slot releases its former source
before installing the replacement. Native issue revocation is independent.

The private folder open export binds an immutable Folder upload callback for
that open, with the native file/page/slot destination. A private folder show
entry takes sample and already reserved issue, snapshots them with the actual
worker epoch/target/generation before any copy await, and passes only that
captured tuple and its owned buffer to the callback. It never reads a mutable
latest issue to label an older copy. The normal library exports retain their
existing destination and signatures. At the existing CopiedFrame seam,
after VideoFrame has closed and before wasm land_frame conversion, the Folder
branch posts the owned tight planes directly from the worker. For Folder
only, allocate48 plus allocationSize once and give copyTo a Uint8Array view
of the payload range at offset48. After closing the frame, fill the fixed
header in that buffer. The worker takes an immutable Blob snapshot only
after validating the complete prefixed envelope and sends it as the raw
HTTP body. The header is filled in place. Library keeps its existing
offset0 ArrayBuffer copy and landing. The copied-frame representation records
the payload offset and length explicitly, never treats the prefix as a plane.
A private upload callback stays in the worker and receives no wasm view. It does not
commit a hidden wasm RGB frame, create a library canvas or convert twice.
The same source/target/generation and WAITS checks apply before upload and
after its response. Native reservation checks independently govern insertion.
Each upload owns an AbortController and a15-second settlement deadline,
matching the existing native request read-timeout duration but separate from
the decoder backstop. Timeout refuses with a static upload-timeout transport
reason and settles the owning show once. A promise race bounds settlement
even if fetch ignores abort. Completion, supersession, release and source
replacement clear the timer and active callback references, abort only the
owned controller and drop worker-held plane references. If the browser still
owns an ignored fetch, it can retain its request body until that fetch ends,
which is a transport owner, not a claimed freed allocation. Late success or
failure cannot change WAITS, source/shown state, native reservation or public
events. Supersession/release also settle the old show by their existing names.
A worker reports a complete scalar timeout tuple containing file, page,
slot, issue and epoch. It never mints a page issue. The page compares it to
its CURRENT complete slot tuple. Only an identical current tuple may cause
the page-owned counter to advance and send a higher-issue release, gating
further use until that release or a successful newer want/release. If a newer
want or worker tuple already exists, the old timeout causes no native mutation.
A failed release leaves only its still-matching current tuple unusable. A
late release response never clears or marks a newer tuple unusable. Abort
alone is never treated as native revocation. Controlled timers and held responses test this lifetime
without latency or throughput acquisition.

Folder held fast paths require the native want's actual cache hit. Decoder
history or video.shown cannot suppress a required upload after eviction.
The worker aborts its owned fetch on supersession/release, but native authority
is revoked by the new issue, not assumed from abort. Only the default-owned
worker is terminated by its owning lifecycle. No VideoFrame, planes, RGB,
ImageBitmap or decoder canvas is posted to the page. Main-thread messages are
bounded commands, metadata and scalar outcomes only.

Integrate video ensure-frame before the existing requestGrey/preview chain.
Keep normal window, readout, region statistics and per-sample annotation
identities. Window or invert on a held frame redraws raw RGB without decode.
Native source/table fields drive inspector and sample expansion, including
stream-authoritative mismatch diagnostics and ignored ICC presence. Cine uses
successive stream PTS/timescale intervals, keeps the previous image on a late
frame and advances no sample silently. Missing/unusable stream timing is a
named fallback to the existing slider, never currentTime-derived identity.

Serve the actual private page worker, wasm glue/module and all real imported
core modules. Update the existing LIBRARY_FILES import-closure test to cover
the complete module graph without weakening it. No broad security/CSP suite
is part of this assignment. Existing serving policy is preserved.

### Route acceptance controls and implementation boundary

| ID | Required observation | Wrong implementation rejected |
|----|----------------------|-------------------------------|
| FV1 | Real synthetic H264/HEVC preparation serializes pixel-free metadata and later reads per-sample facts, using the same parsed object's UID, stream, table, colour and TS reassembled ownership | Browser attributes override source or table ranges use wrong owner |
| FV2 | Two slots independently upload different samples of one file, same-slot newer issue retires only its predecessor | One global wanted frame per file |
| FV3 | Hold old body, then seek, switch file, forget or evict source, release body and reject without cache resurrection | Admission-only check or Flight treated as durable authority |
| FV4 | Hold conversion before insertion and repeat FV3, including coincident worker epochs in different files | Check-before-conversion race or epoch-only identity |
| FV5 | Source+frame cannot coexist, insertion refuses and no200 acknowledgement is emitted | Response-local reader mistaken for cache admission |
| FV6 | Source/table/metadata/vector capacity and evicted-source reader charges remain until actual release | Slice length charge or off-cache Arc hidden from accounting |
| FV7 | Header limit, exact tight layouts, even dimensions, depth and trailing controls fail before payload allocation or conversion as applicable | Generic1GiB body collection or malformed plane normalization |
| FV8 | Actual shared producer closes frame before upload on success, copy throw and rejection, with no wasm conversion on Folder destination | Second decoder, duplicate conversion or leaked VideoFrame |
| FV9 | Cache eviction followed by same-index want miss performs a new upload, held window/invert does no decode | shown-history fast path or decode for presentation-only change |
| FV10 | Actual Chrome folder pixels, sample labels, native value/ROI and annotations refer to the same embedded sample code through rapid seeks | currentTime identity, canvas-derived values or stale public adoption |
| FV11 | Stream timing and mismatch inspector are functionally exercised, unsupported decoder keeps last frame with its named refusal | DICOM Cine Rate overrides stream or blank failure |
| FV12 | Existing image fixtures, module closure and library browser lifetime/window/query controls remain unchanged | Folder destination weakens the shipping library route |
| FV13 | Two occupied page slots own independent real workers, concurrent different-frame shows and replacement in one leave the other usable | Nine native slots backed by one mutable VIDEO session |
| FV14 | Held upload times out and settles once even when fetch ignores abort, release/supersession clear timers and late200 changes no state | Decoder backstop mistaken for an HTTP deadline |
| FV15 | Folder copy writes into the48-byte-prefixed payload view, closes before fetch and posts exact native envelope, library copy remains offset0 | Full-plane concatenation, prefix interpreted as pixels or mutable latest issue labels an old copy |
| FV16 | Delay timeout41 until want42 succeeds, then deliver timeout and late HTTP result, leaving42 usable with no release43 for41. Current41 timeout separately sends a qualified higher release, including failure handling | Stale timeout or release response revokes a newer slot |

These controls require actual native HTTP and final matched Chrome composition,
not helper tests alone. Source and reservation, transport/native conversion,
shared producer, page composition and benchmark instrument are separate GLM
handoffs after design review. Performance, cine throughput, latency, RSS/HWM
and comparison acquisitions remain deferred. Functional scheduler controls
supply no performance score. No complete-feature claim follows from this draft.


## Native page-slot storage amendment, proposed 2026-11-18

Status: approved after independent review, 0 defects and 0 smaller issues.
Controller implementation is authorized within this bounded amendment.
Native C1 source preparation proceeds separately. This makes the previously
approved per-page nine-slot authority a concrete accounted owner, based on
actual CacheState.pages, holds, keep_inspect and Lru admission behavior.

Use one CacheState-owned Vec<PageVideoSlots>. Each record contains PageToken
and an inline array of nine slots. Each slot contains a safe issue high-water
mark and an optional scalar FileId/sample/worker-epoch tuple. Released means
wanted=None with its high-water retained. It owns no source, frame, String,
Box, Arc or separate map node. No reference into this Vec survives unlocking.
Lookup is a bounded linear scan, with no speed or optimization claim.

Share the existing KEPT_INSPECT_CAP16MiB retained-metadata allowance:

    retained inspect heaps + actual slot Vec capacity * size_of(record)
        <= existing KEPT_INSPECT_CAP

The fixed Vec header is inline CacheState bookkeeping. Existing map/allocator
and request-reader qualifications remain explicit. This is a retained-payload
bound, not measured process RSS. No new retained budget is added and no
inspection or high-water protection is disabled to admit a controller.

This explicitly changes mixed video/inspect admission: slots consume some
existing inspect quota. An image-only viewer with no slot allocation retains
its previous behavior. Existing live inspect replies and live controllers
are kept. New inspect replies and new controllers may refuse when their
combined retained payload cannot fit. Admission may sweep dead replies and
dead controllers, never evict a live controller or live reply for room.
Existing slot updates/releases require no allocation and remain available
when the shared pool is full. GET /held's retained metadata count includes
both owners, so the old field does not silently omit controller storage.

When growth is needed, build a fallibly reserved candidate Vec without
changing the live vector. Check its actual resulting capacity and the shared
quota before publishing, copy only the small scalar records, then swap under
the existing cache mutex. Account this candidate as a temporary inflight owner
until swap or refusal. At most one growth transaction exists because that
same mutex serializes it. The old retained vector and new temporary allocation
may coexist. No process-peak success is inferred from the retained cap, and
final memory acceptance remains deferred. On refusal, existing records and
high-water values remain byte-identical. The implementation must release a
failed candidate and its charge on every return. Remaining spare capacity
following record removal stays charged. When no controllers remain, replace
the Vec with a new empty one to release its allocation.

A page is live while any FileId associated with that PageToken has actual
held bytes/source OR a held frame. Check holds under the cache mutex, not
membership in the lazily swept pages map. Evicting the last video source
while an ordinary packed file or its decoded frame remains does not reset
that page's marks. Audit pruning after complete LRU removal/replacement,
frame reclamation, encoded retirement and explicit forget transactions.
Forget of a source revokes wants naming it. Frame eviction alone does not
revoke a want whose source remains live. Final actual held ID disappearance
prunes the controller even below the old4096 membership sweep threshold.
An inflight reader never authorizes recreation of the page or source.

A release may arrive before the first delayed want. On a live page, validate
slot and safe issue before allocation, admit a controller within the same
quota if absent, and record the released high-water. An absent controller is
not permission to acknowledge release as a no-op. Lower wants then refuse.
Equal release is idempotent only for an already released identical issue.
Equal issue against an active want is a changed operation and refuses. No
live page means no controller creation. Quota refusal is a real failure,
which the page's existing current-tuple rule must preserve as unusable until
a successful newer want/release. Old timeout and release responses cannot
mutate a newer slot, as FV16 already specifies.

Required controls add to FV2-FV7/FV16:

- Video A and ordinary B share a page. Evict A, retain B bytes or only B's
  decoded frame, and retain all high-water marks. A fresh source C cannot
  accept an older or changed equal want. No source is pinned.
- Receive release42 before delayed want41 on an otherwise live page with no
  controller. Record42/None, then refuse41. Full-quota admission failure must
  not be reported as successful release.
- Remove the last actual held ID while stale pages-map rows remain, then
  refuse a late old want/upload without recreating authority.
- Fill the shared quota with live inspect heaps plus actual slot capacity.
  Existing update/release succeeds, a new controller refuses atomically and
  accepted inspection replies remain usable. Image-only controls retain old
  admission and census behavior when slot allocation is zero.
- Remove one controller while another survives and keep spare capacity
  charged. Release the allocation when the final controller leaves. Check
  temporary-growth charge and exact rollback after a refused candidate.
- Hold an upload across vector growth, removal or same-slot supersession.
  Its copied scalar tuple must be requalified at final insert, preserving
  another slot. No pointer or borrow into the vector crosses that gap.

This amendment grants no benchmark or process-memory acquisition. The actual
allocation/lifetime tests are functional owner accounting, not an RSS figure.

Native C1 implementation confirmed the locked dicom-object dependency is0.10.0.
The metadata-only path uses that pinned version's existing write_all writer.
No dependency version change is required.

Private Folder show outcome clarification, 2026-11-18, approved under the
existing operation-local refusal ownership contract. The new private
video_show_folder resolves UTF8 JSON status bytes, accepted:true/code:0 on
success or accepted:false/code/error from that show's own Result. It never
reconstructs its result from global REFUSAL after an await and does not write
that compatibility slot. Existing Library video_show keeps its numeric return
and existing global semantics. This prevents a superseded old show from
relabeling a newer Folder refusal. The worker captures its complete wanted
tuple before awaiting and uses only that operation's status, with upload
transport failures retaining their own captured code and static sentence.
Source and consumer controls, independent review and final matched runtime
verification remain required for this clarification.

## Native pre-page integration amendment, 2026-11-18

Status: approved after independent design review, 0 defects and 0 smaller issues.
Bounded native C4 implementation is authorized.

The page's actual inspect/grouping and metadata-reader consumers require these
native facts and owners before video activation. The existing source, cache,
slot and upload contracts remain authority. No operator budget, tolerance,
decoder capability or ordinary-image degradation policy changes.

Add an additive inspect JSON boolean named videoTransferSyntax. Compute it
from the actual parsed object's resolved transfer syntax through the existing
codec_for_transfer_syntax provider. This says only that the transfer syntax
belongs to a video family. It does not say that declarations are valid, that
the source is admitted or that a decoder supports it. Produce it in the
existing file inspection and file-post flow, including held0, with no second
parse or JavaScript UID list. MPEG-2 and malformed genuine video remain true
when their envelope parsed and their resolved transfer syntax is a video one.
Ordinary images remain false and retain their existing held0 body fallback.

Before groupSeries expands a held video, the page can request /video-source
for actual table count and timing. Keep the raw DICOM declarations separate
for the inspector. Held0 video has no live source authority and must report
its named cache-unavailable state. It cannot silently take ordinary-image
body decode, repost itself or infer an actual sample count from declarations.
Only the existing video-not-video refusal permits ordinary source fallback.
Every other genuine-video refusal remains a named video failure.

PreparedFolderVideo already retains metadata-only Part10 bytes with all
three pixel payload tags removed. Add a narrow metadata reader owner for the
existing /headers and /inspect-with-FileId consumers: ordinary PostedBytes reader
or charged SourceLease borrowing those retained metadata bytes. It must not
change the general file_bytes API, encoded export, preview or original-file
ownership. No uncharged source Arc escapes. Source leases retain conservative
full-owner charging through the actual metadata read and drop, even after
eviction. A request lease grants no authority to recreate an absent FileId.
Live prepared metadata must not report410 merely because PostedBytes was
replaced, which currently causes the page to repost and change a live FileId.
A truly missing ID still reports gone. Metadata inspection preserves the raw
declared frame count and is never the actual video table authority. Existing
/inspect frame-range refusals remain unchanged. File-level video inspection
uses its baseline frame rather than pretending a table-valid frame has
undeclared DICOM frame metadata. Per-frame facts and calibration still use
the accepted ConvertedFrame caller policies, including empty facts and
explicit calibration refusal beyond the declared metadata range.

The existing held_or_body_json helper also serves /conformance. Do not feed
metadata-only bytes into conformance. Keep its original-byte file_bytes
semantics and the page's existing410-to-original-File body fallback, which
does not repost /file or change FileId. Narrow the metadata reader to the
two named metadata consumers.

Serve the actual core import closure for accepted library and worker source.
The missing stems are video, video-dicomweb, video-folder,
video-folder.worker, video-outcome, video-protocol, video-query and
video.worker. The real worker entry is /lib/ocelli-core/video.worker.js.
video-folder.worker.js is its imported concrete owner, not a second worker.
Keep the existing module closure control strict. Additional page-client
imports must join the same audited closure when that client lands.

Serve only the two fixed separate video module paths
/lib/ocelli-video/ocelli_wasm.js and
/lib/ocelli-video/ocelli_wasm_bg.wasm, backed by the existing pkg-video
directory. Glue resolves its wasm sibling normally. JS and wasm have their
correct content types. Missing built artifacts return the existing named
build-unavailable behavior, never a fake module or an implicit build.
No source-supplied file path chooses a served artifact.

Controls pair ordinary mono/RGB and genuine malformed/unsupported video
classification, including held0, without changing ordinary preview behavior.
Exercise actual /headers and /inspect with its FileId header before preparation, after live
preparation and while a charged metadata reader survives forget/eviction.
The live source's FileId must not change or trigger a repost, raw declared
metadata must not become sample-table count, and true gone stays gone.
Check actual served JavaScript closure and fixed video glue/wasm artifact
routing, preserving existing library controls and missing-build refusals.
These are functional source and native HTTP checks. Browser composition,
release rebuild and memory/timing acquisitions remain separate evidence.

## Folder page controller and consumer completion, 2026-11-18

Status: approved after independent review, 0 defects and 0 smaller issues.
Page controller and consumer implementation is authorized within this contract.

The actual page call map is recorded in the existing local F-241 handoff.
This completes the approved single-viewer route, not a second viewer or
decoder. Keep DOM, existing window ownership, coordinate transforms,
annotations and grey painting in page.html. Put native control transport
and worker ownership in one private core page-client module, without adding
it to the public index API. Its real filename joins the strict served closure.

Own exactly nine cell controllers outside blankViewport/resetViewports.
Each keeps its safe page issue high-water for the entire PAGE_TOKEN lifetime,
including hidden cells, folder changes and worker replacement. Exhaustion
refuses without wrap or claimed revocation. Each occupied video cell owns at
most one lazy actual video.worker.js and its wasm instance. Correlate ready,
open, show and terminal replies to the exact Worker and an immutable
worker-lifetime context plus command ID. Epoch alone is insufficient.

Classify from native videoTransferSyntax before groupSeries. Ordinary files,
including held0, keep their existing path. Held video requests /video-source
before expansion and shares one immutable source description per File,
including its actual count and visible grid. Keep raw declared metadata
separate for diagnostics. A genuine video preparation/refusal is never sent
to ordinary image decode. Held0 video reports cache unavailability with no
repost or fabricated actual sample count. Existing unknown/nonimage refusal
behavior stays explicit. A video thumbnail may use only an already held
native preview. A missing thumbnail is named unavailable until its sample is
held. Thumbnails create no decoder pool and steal no occupied cell.

Every cell has one active production/control turn. Foreground work has
priority, at most one newest queued foreground intent is retained, and
auxiliary work is bounded by the existing four-tile and three-prefetch
limits. Only explicit render/navigation/window-trial work owns the
replaceable foreground slot. Painted-frame readout or measurement first
tries already held native data without a new want or decoder operation.
If restoration is needed, it is subordinate auxiliary work. It waits and
requalifies after explicit rendering or reports unavailable. It never
retires, replaces or forces retry of a queued render/window trial. Include
readout/measurement restoration within the same total of at most seven
queued auxiliary items, with obsolete reads removed and full-queue refusal
rather than unbounded mark work. Every queued item captures its
FileId/sample, page load, viewport/image/window or tile identity and abort
signal. Remove obsolete queued work rather than accumulating old folders.
Four tiles already request sequentially and use this same cell owner,
including mixed files. Prefetch may not rebind a foreground source while
the foreground consumer is reading its preview. Ordinary-image scheduling
and global completed-grey caching remain unchanged.

A foreground supersession can cancel an active auxiliary turn. For the
same accepted worker/source, add a private folderRetarget command that
carries the complete validated new tuple. It is a worker intent, not native
reservation success. It updates the latest valid show intent and
settles/cancels the prior owned show/upload16 without decoding, converting,
publishing, minting an issue or opening a source. Lower or changed-equal
tuples refuse without cancelling current work. Exact-source and worker
qualification remain mandatory. A native cache hit therefore can retire old
worker work without issuing folderShow. The existing producer may finish an
old copy, but its callback has no current owner and cannot upload or change
a newer result. A real miss invokes the same existing folderShow only after
its qualified native want acknowledgement. No new native decoder/planner
or cancel algorithm is introduced.

Source replacement first makes old work unusable, advances the page issue
and sends native release before the replacement decode. It also retires
the old worker/open/upload owners. Native revoke and browser abort are
independent. A retained FileId or source lease is not permission to recreate
a gone source. Only a still-current unchanged original File may explicitly
repost after a true source410, adopt the new FileId, prepare/open and reserve
again. Notify other cells bound to the old identity, preserve issue marks
and never repost a changed or closed File.

All turns capture actual accepted worker epoch and full file/page/slot/
issue/sample/epoch before awaits. Native want replies must match that exact
tuple and boolean hit. Native misses must produce again regardless of
decoder history. Keep producer ownership through the relevant native
preview/value/measure request reaching its response, rather than starting
same-cell speculative eviction before that consumer acquired its frame.
Recheck the actual page consumer before adopting body bytes or results.
A concurrent eviction can cause a current retry or named refusal, never an
infinite unqualified recovery or a fabricated cached success.

Ensure also precedes the foreground takeGrey fast path. A completed page
grey does not prove native raw RGB remains available. Pending video grey
work must not share a cancellable reservation promise across cells under
the global image/window cache key. Completed greys may remain shared.
Live and trial window previews retain the real originating cell and current
window-choice token even when their synthetic view record lacks cell.

Native readout and measurement restoration binds the accepted painted
File/sample, not merely currentImage navigation intent. A historical mark
on an undisplayed frame uses only already held native data or reports
unavailable, rather than hijacking the active cell. Existing region-window
monochrome policy is unchanged here. Keep native RGB units, calibrated
versus unavailable geometry and the existing single image-edge/index shift.

Store one accepted painted identity per viewport only after an actual
qualified draw. During pending or refused video work, retain the old
bitmap, its labels, overlays, annotations, spacing facts and readout
identity. Navigation intent stays separate. Video failure displays its named
notice and stops/refuses that cine step without hiding the retained bitmap
or pretending the requested sample published. Per-frame shown facts come
from that accepted preview, never baseline file inspection. A later
successful ordinary or video paint replaces the accepted identity.

For timeout, compare the complete captured tuple AND current Worker
context. Old41 after42, including42 pending, does nothing and mints no43.
Only current41 can advance its page-owned counter and send higher release,
leaving its reservation unusable while pending. Release acknowledgement or
failure qualifies the exact release operation before changing anything.
A late release or old worker event cannot clear or poison a newer want.
Close/hide/file change/folder reset/pagehide dispose owned pending waits,
signals, uploads and workers while keeping issue marks. Other visible
cells remain usable. Pagehide retains the existing final page-forget
beacon, without claiming asynchronous release completed.

One video timing helper serves fileInterval, stepInterval and cine labels.
Validate the native decimal i64 PTS strings and positive timescale.
Subtract BigInt timestamps before converting a bounded whole/remainder
millisecond ratio to Number. For a wrap within one source/range containing at least two samples, use
the final adjacent interval pts[to]-pts[to-1], requiring it to be positive.
Do not search earlier intervals. A singleton Folder range explicitly uses
the named slider fallback. This caller policy deliberately differs from
the existing Library singleton-range average fallback, which this page
change does not modify. Forward steps use their actual positive PTS
difference. Missing/non-increasing timing, source boundaries and an
interval beyond the host timer range give an explicit slider fallback,
not DICOM Frame Time, currentTime identity or timer overflow. Preserve
ordinary-image timing and the reader's existing explicit slider choice.
A late frame is awaited, never skipped to catch up. These controls are
functional scheduling evidence, not throughput or latency measurements.

Required controls cover two independent real cells, hidden/replaced worker
epoch reuse, old timeout/release after a newer pending want, cached-grey/
native-miss restoration, foreground preemption of bounded auxiliary work,
mixed-file sequential tiles, held-only thumbnails, synthetic window-trial
ownership, old painted labels/marks/readout through refusal, native
classification before grouping and both held0 policies. PTS controls near
both i64 endpoints must retain a small correct interval and ordinary cine
behavior. Final actual Chrome/native HTTP composition and intended identity
mutations remain required. No benchmark or process-memory acquisition is
granted by this amendment.

### AC9 numeric refusal transport clarification

The existing requirement to name an unsupported matrix includes its numeric
value on the Folder path. Native preparation preserves the existing shared
`PixelError::UnsupportedMatrixCoefficients(u16)` as a typed source refusal.
The existing `video-colour` HTTP400 response carries
`X-Ocelli-Video-Matrix` only for that refusal, as canonical decimal u16.
The response sentence and private page client name `matrix_coefficients` and
that value. Other colour failures omit this header and keep the static generic
refusal. No arbitrary metadata or error string crosses this error path.
This completes AC9's existing policy and introduces no new matrix selection.
An actual native HTTP control pairs supported1/2/5/6 with refused9/65535.
The private page consumer validates the bounded header and uses its own static
sentence. Independent implementation review remains required.

## Synthetic corpus and evidence completion amendment

**Status**: approved after independent pass2, 0 defects, 0 smaller issues and
0 nitpicks. This grants scoped corpus source work, not a coverage pass.

The existing corpus gate requires every one of its nineteen image syntaxes and
rejects unknown syntax rows. Video has a separate stream capability. Keep the
image list, every existing manifest row, image decode digest and reference
attempt unchanged. Add the sixteen existing video registry UIDs as a distinct
known stream set. Do not classify them as image decoders or known-unavailable
image syntax. New stream rows require a `video` category token, and an image
syntax carrying that token is refused. `YBR_PARTIAL_420` becomes a colour
metadata value only on an actual stream row, with the exact video declarations
and unsigned 8-bit or 10-in-16 descriptor appropriate to its syntax.

The positive generated matrix is H.264 High4.1 in MP4 and MPEG-TS, HEVC Main
in MP4 and MPEG-TS, HEVC Main10 in MP4 and MPEG-TS, and MPEG-2 Main/Main in
MPEG-ES and MPEG-TS. Use .102 for the H.264 MP4 row, .102.1 for its fragmented
TS row, .107 and .108 for the respective HEVC depths, .100 and .100.1 for
MPEG-2. All eight positive stream rows have an empty Basic Offset Table.
The .1 rows have three even-length fragments. Non-fragmentable rows have one
fragment. Do not reuse an encapsulation helper's populated offset-table
default. The audit reads the actual parsed pixel sequence's offset table and
fragment count before shared preparation, without parsing a second time.
A nonempty offset table is a failed conformance row, with a dedicated MPEG-2
negative control. This audit does not change the product stream extractor's
existing input policy. Frame count remains the decoded picture count, never
a fragment count. The small H.264 and HEVC clips have
60 pictures at25fps with a GOP12. MPEG-2 uses720 by576 at25fps,60 pictures,
with GOP12. The existing eight-block marker supplies all identities.

This is per-codec and per-container corpus coverage. It does not assert valid
encodes of all sixteen profile UIDs. Keep that distinction explicit in the
coverage report. In particular, .103 has the BD timing and resolution limits,
.105 requires stereo packing and .106 requires a dependent MVC view. Do not
relabel a 2D clip to manufacture these conformance rows. Existing Annex B
parser fixtures remain parser controls. Bare H.264 and HEVC are not claimed as
conforming DICOM positive corpus rows. Missing stereo fixtures remain a named
conformance gap rather than a passed decode or a new supported-view claim.

The native generator and audit share one video case definition. Add the video
case producers to `scripts/corpus_synth.py`, reusing its deterministic UIDs,
metadata writer and existing encapsulation utilities. Reuse the original
identity generator and the new host fixture helper rather than duplicating
its eight-block algorithm. All Part10 files, clips and decoded gold are written
under ignored corpus data. Only generator source and manifest rows are tracked.
No sample carries patient data. Pixel declarations and actual ffprobe codec,
profile, visible grid, rate, sample count and random access positions must agree.
Record exact host commands and versions, source and encoded digests and each
actual decoded plane digest. The gold contains each actual decoded identity,
not a claimed identity derived from frame position. A wrong frame, a short
picture, an extra picture or a nonzero decoder exit refuses publication.

Keep image decode-gold handling on its current route. Add a separate stream
audit that validates encapsulation and source metadata, extracts the actual
stream using the existing native provider, and verifies independent host
ffmpeg plane digests and all picture identities. MPEG-2 native extraction and
demux are testable now, while actual Ocelli MPEG-2 decoding remains F-242.
Host ffmpeg is an independent fixture tool, never a shipped decoder. Add a
bounded host example `ocelli-dicom/examples/video_corpus.rs` which uses the
existing preparation and demux providers once to write the extracted stream
and only the closed technical source facts. It accepts only synthetic input
paths named by the corpus audit, uses the existing64MiB bound and invokes no
image decoder. The audit compares actual native facts with independently
probed codec/container/depth/grid/count facts before decoding the extracted
stream through host ffmpeg. An unsupported or invalid native extraction is a
failed row, never an audit skip. A positive corpus audit is not WebCodecs,
wasm, Safari or GPU evidence.

For Main10 the fixture input and gold remain tight `yuv420p10le`, right-aligned
unsigned words with levels64/356/648/940 and neutral512. Do not convert its
gold to8bit or use8bit digests for it. The independent reader checks actual
10bit words and the same sixteen-bit identity. The existing8bit cases keep
their original I420 levels16/89/162/235 and neutral128. Both depths record
actual per-plane digests at native depth, source depth and exact decoder argv.

Every new manifest row still enters the reference harness. Preserve its
existing attempted, failed, unsupported and compared accounting. Do not add
invented entries to `tools/oracle/unsupported.json`, and do not exclude stream
rows before a reference attempt. Only an observed row-specific reference error
may qualify a new unsupported entry. Those actual Chrome/oracle observations
remain pending while browser work is deferred. No reference golden image or
candidate comparison is claimed for an unsupported video row.

Controls must reject an unknown UID, a stream row without its video token,
an image row relabelled as video, a missing required codec/container case,
wrong depth or photometric declarations, non-fragmentable multi-fragment data,
a damaged digest, an identity wrapped at256 and fabricated stereo coverage.
Existing nineteen-image coverage and decode tests remain green. Retain semantic
mutation failures and exact restoration. No tolerance, gate or image coverage
requirement changes, no performance acquisition and no completion claim.

Normative grounding rechecked against PS3.5 2026d. Section8.2.5 leaves MPEG-2
container choice unconstrained, including MPEG-ES. Sections8.2.7 and8.2.10
require MP4 or MPEG-TS for H.264 and HEVC. Section8.2.11 specifies the
Main10 unsigned16/10/9 descriptor. Sections8.2.8 and8.2.9 distinguish the
stereo requirements. See [MPEG-2](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.5.html),
[H.264](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.7.html),
[HEVC](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.10.html),
[Main10](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.11.html),
[High4.2](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.8.html)
and [StereoHigh](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.9.html).


### Corpus audit scope and Main10 IOD discrepancy

These are transfer-syntax, encapsulation and stream fixtures. They are not a
full SOP/IOD conformance certificate. Use the nominal Video Photographic
Image Storage SOP with ModalityXC, as PS3.3 A.32.7.4.1 requires. Preserve
Main10's actual16/10/9 descriptor and right-aligned10bit gold. PS3.3 2026d
C.8.12.1.1.2 enumerates8/8/7 for the VL Image Module while PS3.5 8.2.11
specifies16/10/9 for Main10. Record that discrepancy as `iod-depth-conflict`
on the two Main10 cases and their manifest/audit facts. Do not invent a fully
conforming alternative SOP or relabel the samples as8bit. The closed audit
facts declare `validationScope: stream-transfer-syntax`, compare the actual
parsed SOP/modality/descriptor to the case definition and preserve the named
gap. Eight stream codec/container cases do not assert eight full-IOD passes.
This clarifies evidence scope and does not change the product conversion or
refusal policy. See [VL Image Module](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.8.12.html),
[Video Photographic Modality](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_A.32.7.4.html)
and [Main10](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.11.html).

## Coordinator publication scope amendment, 2026-11-18

The shared local publication path retains the last successfully painted image
while a newer ordinary-image or video request is pending. During that interval,
the image number, frame number, acquisition facts and committed window corner
all describe that retained painted image. They switch together when the new
image publishes. A selected image with no prior successful paint may use its
scan metadata until its first reply. A late or refused reply publishes no
replacement. This extends the explicit video wording to the shared ordinary
image path already implemented by `displayedImage` and `paintOverlays`.

The adjacent F-267 held-frame browser contract must observe both selected and
painted identities, hold the exact synthetic file/frame request, prove an
actual retained canvas witness and assert the retained image's own facts
before release, then the new image's facts after publication. An unqualified
hold and guessed prefetch delay cannot establish that interval. The historical
F-267 scan-metadata fallback still applies when there is no matching committed
paint, rather than relabelling an old visible image as the pending selection.
This is a publication-contract amendment requiring independent review, not a
pixel tolerance or gate change.

## Carried to S49, 2026-11-23

The operator closed S48 with the ready set and carried F-241. DICOM video
is integrated in the folder viewer and `@ocelli/core`. The S48 whole-sprint
review found AC18, AC22, AC24 and AC27 open, beside partial rows, the Safari
evidence and the deferred measurements. F-242 depends on this story.

## Operator ruling on the AC24 reference, 2026-12-03

Use the production cold seek including its reorder drain. The AC23 clips
carry reordered frames, and the production planner feeds the following IDR
to emit the last frame of the group. AC24 keeps the random seek p95 against
the same-host cold median. Use a fresh page and its new held file ID for
each repetition, then release its opening producer before timing the
request for frame 29. Verify one initial configure and one cold reset
configure, key identities 0 and 30, all group inputs 0 through 29 and all
group outputs 0 through 29. The reference requires a physical commit
after its setup watermark. No benchmark tolerance or gate changes.

## Operator-approved AC22 colour reference, 2026-12-04

Use the registered `viewer.colour_frame` subject on the F-216 host with
the same instrument and four synthetic workloads at both release builds.
Freeze the maximum absolute paired difference across three base-only
pairs before any tip observation. A fourth base pair must fall within that
reference. Then measure four base and tip pairs, alternating the order.
Use each run's untagged RGB8 held-window median and express the paired
difference as tip minus base divided by their mean. Compare each paired
increase with the frozen reference. The five F-216 subjects retain their
standing bands and thresholds.

The comparison of `bcb40b67` and `85cfb7a5` froze 1.013 percent. The
holdout measured 0.436 percent. All four tip pairs exceeded the colour
reference, with a 7.82 percent median paired slowdown. AC22 stays open.
The five F-216 observations and all four pairs are in
`docs/lld/benchmarks.md`. The measured reference was approved for this
acquisition, and the standing benchmark and gates keep their existing rules.

## Controlled AC25 comparison, 2026-12-04

The complete release comparison ran on the F-216 host at `dc32b08e`.
Both sides used stable Chrome 158.0.8127.108 with the same synthetic clips.
Ocelli showed all 300 requested frames in the seek batteries. The reference
canvas showed the previous frame in 63 of 150 HD requests and 12 of 150 SD requests. Ocelli
exceeded the reference first-frame time for both clips and missed the HD
playback rate target. The figures and session RSS are in
`docs/lld/benchmarks.md`. AC25 remains open on performance.

## Folder transport performance investigation, 2026-12-04

A synthetic Chrome diagnostic measured median worker upload dispatch to
response headers at 113 ms for the ArrayBuffer body and 9 ms for the Blob
snapshot of the same envelope. The worker posts the same bytes, content
type and reservation tuple to the same route. The copy remains worker
local and no plane enters a worker message. The snapshot can use temporary
browser-owned storage for one request body.

The native preview's default colour window quantizes the immutable cached
RGB directly after the existing extent, scratch and finiteness admission.
The shared quantizer rounds ties to even, clips the rounded value to a byte
and preserves the nonfinite refusal or zero policy of each caller. Other
windows draw from a scratch copy through the existing window provider.

The combined diagnostic measured 29.67 frames per second in the synthetic
HD workload and 118 ms to first visible frame, with the Blob upload and
native preview changes.

## Controlled follow-up at `81a797b0`, 2026-12-04

AC23 completed on both clips and AC24 met the approved seek bound. All 100
random seeks returned the requested frame. Each of five cold trials per
clip exercised the next key frame to drain the 30 group outputs. HD random
seek p95 was 50.8 ms against a cold median of 67.3 ms. SD p95 was 17.3 ms
against 39.0 ms.

The balanced AC25 comparison measured HD cine at 29.59 fps and SD cine at
24.59 fps. Ocelli again returned all 300 requested frames. Its median first
physical frame was 116.1 ms for HD and 94.3 ms for SD, against 57.6 ms and
56.0 ms in cornerstone3D. The complete comparison, including RSS, is in
`docs/lld/benchmarks.md`. AC25 remains open on startup and cine rate.

The AC22 held-out pre-video pair differed by 3.218%, exceeding the frozen
1.013% reference. The approved method left the candidate colour comparison
inconclusive. The five standard viewer subjects met their functional floors.
Window step was again faster than its existing range.

## Composition offset versions, 2026-12-04

ISO/IEC 14496-12:2012 section 8.6.1.3 defines unsigned offsets for
`ctts` version 0 and signed offsets for version 1. The MP4 demuxer now
refuses undefined versions before applying any composition offsets. It
still refuses version 0 offsets with the high bit set because the
QuickTime File Format interprets those offsets as negative. Sections
8.4.2.2 and 8.5.2.2 also confirm the media header timescale and the
`nclx` colour and range fields. [ISO/IEC 14496-12:2012, corrected fourth edition](https://ossrs.net/lts/zh-cn/assets/files/ISO_IEC_14496-12-base-format-2012-b70dd5f101daecd072700609842c9649.pdf)

The new synthetic fixture test changes the version byte of the existing
single-track H.264 MP4 to 2 and requires the composition offset box's
named malformed result. The old version check accepted the file and
failed the new test. With the refusal restored, all 78 demux tests
passed. This verifies the composition-offset part of AC20.

## DICOM encoding and WebCodecs review, 2026-12-04

PS3.6 2026e Table A-1 confirms all sixteen listed video UIDs. PS3.5
2026e 8.2.5 through 8.2.9 define the MPEG-2 and AVC fragment rules.
Sections 8.2.10 and 8.2.11 permit multiple fragments under both listed
HEVC UIDs. The existing HEVC Main split-fragment test exercises that
rule. Annex A.4 calls for the decoder to accept empty and populated
Basic Offset Tables. The video extraction excludes either table from
the stream bytes. [PS3.6 Table A-1](https://dicom.nema.org/medical/dicom/current/output/chtml/part06/chapter_A.html)
[PS3.5 8.2.10](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.10.html)
[PS3.5 8.2.11](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_8.2.11.html)
[PS3.5 Annex A.4](https://dicom.nema.org/medical/dicom/current/output/chtml/part05/sect_A.4.html)

PS3.3 2026e C.7.6.3.1.2 confirms half-resolution chroma in both axes,
Samples per Pixel 3, Planar Configuration 0 and encapsulated use. Its
printed conversion matrix applies to 8 Bits Allocated. The same section
specifies chroma sample siting at the first luma sample in each two by
two group. Replication from that sample across the group is the
implementation choice in item 7. [PS3.3 C.7.6.3.1.2](https://dicom.nema.org/medical/dicom/current/output/chtml/part03/sect_C.7.6.3.html#sect_C.7.6.3.1.2)

The 19 November 2026 W3C WebCodecs Working Draft, section 9.4.6, confirms
that closing a VideoFrame clears its format and coded dimensions, as
the AC26 browser test observes. Section 9.9 specifies three separate
planes and little-endian 16-bit storage for I420P10. Chrome stable
158.0.8127.108 emitted a 64 by 64 VideoFrame with a null format for each
Main 10 fixture. Both triggered the named refusal. Explicitly enabling
Chrome's high-bit-depth WebCodecs flag in a separate diagnostic produced
the same result. That probe establishes the refusal before copy, and
the end-to-end Main 10 frame evidence remains open.
[W3C WebCodecs, 19 November 2026](https://www.w3.org/TR/2026/WD-webcodecs-20261119/)

## Container, bitstream and colour specification review, 2026-12-05

ISO/IEC 14496-12:2012, corrected fourth edition, defines the MP4 box
hierarchy and timescale in 8.2 through 8.4, the sample description and
colour box in 8.5.2, the decoding time, composition offset and sync sample
tables in 8.6, and the size, chunk mapping and offset tables in 8.7. The
earlier composition-offset repair follows the unsigned version 0 and
signed version 1 rule in 8.6.1.3. ISO/IEC 14496-15:2024, seventh edition,
5.3.2.1 and 8.3.2.1 confirm the AVC and HEVC parameter set counts and
lengths and the NAL length-field encodings used by the MP4 reader.
[ISO/IEC 14496-12:2012](https://www.iso.org/standard/61988.html)
[ISO/IEC 14496-15:2024](https://webstore.iec.ch/en/publication/102880)

Rec. ITU-T H.222.0 V9 (08/2023), equivalent to ISO/IEC 13818-1:2023,
2.4.3.2 through 2.4.3.7 and 2.4.4 confirm the packet size and sync byte,
PID and programme association, PES timestamps and the PAT and PMT
forms. Tables 2-3, 2-31 and 2-34 give the PID, table and stream type
assignments the demultiplexer uses. The container timestamps use a
90 kHz clock with 33-bit wrap.
[ITU-T H.222.0 V9](https://www.itu.int/rec/T-REC-H.222.0-202308-S/en)

Rec. ITU-T H.264 V15 (08/2024) B.1 and B.2 and H.265 V10 (07/2024) B.2
and B.3 confirm the Annex B prefix and the preceding zero byte required
for parameter sets and the first NAL unit of an access unit.
Their Table 7-1 and access-unit and coded-picture clauses, H.264
7.4.1.2.3 and 7.4.1.2.4 and H.265 7.4.2.4, distinguish the NAL and
picture-boundary fields used by the demultiplexer. H.264 E.1.1 and E.2.1
and H.265 E.2.1 and E.3.1 confirm the VUI presence flags, limited-range
default and unspecified matrix code 2. The code records an absent
signal separately so it can apply the plan's MP4 container precedence
before a display default.
[ITU-T H.264 V15](https://www.itu.int/rec/T-REC-H.264-202408-S/en)
[ITU-T H.265 V10](https://www.itu.int/rec/T-REC-H.265-202407-S/en)

ITU-T H.273 V4 (07/2024), Table 4 and 8.3, establishes the matrix code
points and the separate full-range and narrow-range quantization.
ITU-R BT.601-7 (03/2011), 2.5.2 and 2.5.3, gives the 8-bit studio
offsets of 16 and 128 and excursions of 219 and 224, with a factor of
four for 10-bit signals. ITU-R BT.709-6 (06/2015), table items 3.2 to
3.4, gives the BT.709 coefficients and the same bit-depth scaling.
These agree with item 8's offsets and excursions and AC9's matrix
assignments.
[ITU-T H.273 V4](https://www.itu.int/rec/T-REC-H.273-202407-I/en)
[ITU-R BT.601-7](https://www.itu.int/rec/R-REC-BT.601-7-201103-I/en)
[ITU-R BT.709-6](https://www.itu.int/rec/R-REC-BT.709-6-201506-I/en)

## macOS folder viewer VideoToolbox design, 2026-12-05

The operator approved preparing this design after the isolated viewer
experiment. The platform route belongs to the macOS native folder viewer.
The `@ocelli/core` library, its DICOMweb video API and its WebCodecs worker
continue to use the browser decoder. Other native folder viewer builds keep
the current producer. No H.264 or HEVC software decoder enters any shipped
graph. The choice follows the platform decoder allowance in
`docs/SOURCE-POLICY.md`.

### Why this route

Stable Chrome 158.0.8127.108 returned a VideoFrame with no readable format
for both HEVC Main 10 fixtures. Safari 27.0.1 returned 8-bit planes. On the Apple
M4 Max, the isolated VideoToolbox route supplied two native 10-bit planes
for both formats. All 120 displayed frame identities and all 360 independent
plane digests matched. The same route matched the WebCodecs viewer's RGBA
for the 8-bit controls and the chromatic fixture. A timestamp mutation
failed physical identity. A Cb and Cr swap failed the chromatic comparison.
Firefox Developer Edition 162.0 on this host refused both Main 10
configurations under each hardware preference. Its AVC control produced
12 frames per preference in BGRX. This does not provide a browser
source of exact Main 10 planes.

The registered Cornerstone instrument ran on the isolated retained-session
viewer with 96 qualified host observations. Median first paint was
49.9 versus 58.2 ms for HD and 23.3 versus 55.4 ms for SD. Median cine was
29.87 versus 29.97 fps for HD and 24.59 versus 25.06 fps for SD. Ocelli had
zero wrong identities in 300 requests. The reference had 63 HD and 12 SD
misses. Median sampled product RSS was 1,875,525,632 versus 842,448,896 bytes.
The comparison text's standard architecture paragraph still describes the
WebCodecs control. The isolated binary actually selected VideoToolbox and
the observer checked the native producer. The diagnostic uses independent
H.264 hardware priming at viewer startup before the input file is posted.
Priming cost about 54 to 57 ms in the isolated subtest. These results
motivate the production design. The production build has its own admission
path and must earn fresh results. AC25 remains open.

A second isolated candidate copied directly into the Rust destination and
accumulated video-only presentation deadlines. Its registered-measurement
startup was 46.9 versus 57.6 ms for HD and 23.5 versus 56.2 ms for SD. Cine
was 29.974 versus 30.058 fps for HD and 25.068 versus 25.067 fps for SD.
Ocelli had zero wrong identities and the reference had 75. Median sampled
product RSS was 1,860,075,520 versus 840,810,496 bytes.

### Ownership and build

1. Use the existing Part 10 preparation, demux and Rust presentation table.
   On macOS, admission of a platform source makes one producer responsible
   for that source. Select the platform route only for a codec, layout and
   fixed configuration the installed VideoToolbox can admit. Sources that
   lack platform hardware capability, readable range-preserving planes,
   or an available SDK entry point may select WebCodecs before the first
   publication. Require the hardware-accelerated decoder specification
   and confirm the active session reports hardware decoding. Return the
   existing named refusal for malformed input and video-busy for
   exhausted capacity. A failure after platform admission
   retains the last accepted frame and does not change producers.
2. Keep the actual decoder state with the existing charged native source
   lease. Use the existing two native decode permits and the file, page,
   slot, issue and epoch qualification for every requested output. Keep a
   bounded queue of native surfaces for decoded frames that are ahead in
   presentation order. The stream's reorder bound and the existing cache
   accounting govern admission. Reserve space for the next queued output
   before submitting its compressed packet. The admitted adapter layout
   must provide a checked upper bound on the allocation including stride
   and padding. Reject native admission when the bound is unavailable.
   Reconcile the reservation downward against the actual buffer allocation
   before retaining the buffer. If the actual allocation exceeds the
   bound, release that output and retire the decoder with
   video-platform-output. With no capacity for the reservation, return
   video-busy through the native request and stop packet submission.
   Keep all queued frames and the last accepted frame. Account for
   retained pixel buffers using their measured bytes, including stride and
   plane padding. Use the IOSurface allocation size when present. A
   non-IOSurface buffer needs an available contiguous allocation size.
   A surface releases its charge when consumed or retired.
   Eviction, source retirement and process shutdown close the decoder and
   release every surface. Reopening an evicted source creates a fresh
   session and incurs session creation again. The experimental
   process-global two-source cache and JSON
   packet copy are not production interfaces.
3. Submit compressed packets in Rust's decode order, from the nearest
   eligible random access point when a reset is required. Require exact
   acknowledgement of the requested presentation time and frame identity.
   Ocelli's demux already refuses duplicate presentation times. A missing
   or invalid target callback returns video-platform-output and discards
   the suspect decoder. Keep the current state on compatible forward
   requests. Recreate it for incompatible parameter sets or sequence
   discontinuities. Preserve AVC IDR and the HEVC IDR, BLA, CRA, RASL and
   RADL rules from the existing table. Keep the existing named refusals.
4. Accept only the expected range-preserving 8-bit NV12 or 10-bit P010
   pixel buffer for the source. Validate plane count, format, dimensions,
   the visible crop and strides before copying. Use the authoritative
   stream conformance window and the adapter's visible-plane geometry,
   reject inconsistent rectangles and copy each visible row using its
   source stride. P010 stores each code in the upper ten bits of a
   little-endian word. Deinterleave Cb and Cr and shift each word right
   by six into the existing planar I420P10 layout. The adapter keeps the
   CVPixelBuffer retained and locked while filling the Rust-owned
   destination. It unlocks and releases on every exit. Use the original
   source colour decision, Rust `ColorTransform` and held-frame
   publication. A buffer that fails validation is video-platform-output:
   retain the last published frame and discard the suspect session.
   Planes stay inside the native viewer.
5. Retain the Rust folder viewer CLI and the npm and CI launch paths as
   normal entry points. Link a macOS-only adapter against the platform
   SDK. The isolated Swift executable proves the API and binary
   boundary. Use the tested small C adapter and
   a generated C interface so the Rust launcher remains the executable
   entry point. Compile it only for macOS using the existing native
   compiler dependency. Keep the adapter out of the portable
   `ocelli-native`, WebAssembly and npm library artifacts. Use the
   prototype's `safer-ffi` 0.1.13 generated ABI to expose registration
   from Rust to the adapter. The macOS-only bootstrap registers a typed
   callback table before the native Rust launcher accepts requests. Give
   Rust owned numeric session handles and synchronous calls for open,
   submit, copy and close. The C adapter keeps the corresponding platform
   handles and references. The decode permit calls the adapter with
   asynchronous and temporal callback flags clear. The platform header
   guarantees completion before submission returns and makes no promise
   about callback thread identity. The callback retains its buffer and
   deposits status, timestamp and the retained reference in a synchronized
   adapter-owned per-submission slot. The submitting permit holder
   consumes that slot after return. Only that holder touches the session
   queue and the Rust destination. The callback never accesses Rust
   borrows. Rust has
   no handwritten unsafe. Generated ABI code lives in the versioned
   binding dependency's expansion. The bridge owns no colour conversion.
   Review the exact Cargo.lock diff, generator version, generated
   declaration, deployment-target linking and all affected cargo tree
   edges before integration.
6. Measure both fresh process startup and the file-post first frame
   after application-level decoder priming. The proposed production build
   primes once with a small independent H.264 synthetic stream of
   reviewed provenance. Bounded initialization runs before a user input
   is supplied. Record its time and memory separately in delivery
   evidence. A failure to prime leaves normal source admission available.
   An unavailable adapter preserves the portable launcher.
7. On playback that follows stream timestamps, schedule the next frame
   against the accumulated presentation deadline. An on-time request
   keeps the existing deadline sequence and does not accumulate timer
   dispatch overhead. A step that overruns the deadline advances the
   sequence from the actual completion. An on-time sequence accumulates
   each PTS interval from the preceding deadline, including the defined
   wrap interval when the same source loops. Stop and source changes
   invalidate the previous sequence. Preserve every frame and the
   existing late notice, and leave slider and still-frame timing unchanged.

### Verification and completion

- Exercise an eligible AVC source and both HEVC Main 10 containers in
  the ordinary macOS native entry point. A 10-bit chromatic fixture must
  verify byte-exact normalized plane values against the independent
  oracle, including channel order, active depth, bit justification, range and visible crop.
  Also verify displayed identities in shuffled order in two viewports,
  cancellation and retirement while a request is pending, an induced
  hardware refusal, and portable WebCodecs selection. Prove the boundary cases
  reject the corresponding mutations.
- Verify deadlines with a controlled clock independently of decoder
  timings. Sub-frame timer overruns may not accumulate across an on-time
  sequence. A genuinely late step keeps the indicated late state and
  every frame. Verify regular sequence order, loop transitions, stop,
  restart and explicit slider timing.
- Re-run AC23, AC24 and AC25 on the final release candidate. AC24's
  current WebCodecs reference requires observed reorder drain through the
  next key frame. The platform's synchronous callback can expose the
  selected sample before a browser would drain it. Use the existing
  WebCodecs route to confirm its established reference separately. The
  selected native route needs its own traced production cold seek with
  the target, actual coded inputs, decoded outputs and reset witnessed
  from independent fresh pages. Draft native AC24 addition for review:
  the existing p95 versus cold median comparison and five fresh pages
  apply to the selected native producer. In each trial identify the
  random access point and record the actual coded submissions and decoded
  outputs through publication of frame 29. In both fixtures that frame
  is at decode index 28, while presentation frame 28 is at decode index
  29. A native session may need only the first 29 coded submissions.
  The trace, including the exact target timestamp, decides. Record
  any decode work genuinely needed to drain or flush the session. The
  WebCodecs reference still witnesses the next key frame as agreed.
  Observe decoded output at the adapter mailbox and accepted output at
  exact target publication. The F-241 reviewer must review the AC24
  amendment as a separate item before scoring it, against the existing
  WebCodecs reference and AC25 trial structure. AC25 keeps its own fixed
  trial counts. No latency limit changes.
- Before measuring the release candidate, correct AC25's explanatory
  architecture metadata to name the observed producer and any
  application-level priming. Keep trial counts, endpoints, fixture
  inputs, reference and metrics fixed. The prototype report remains
  linked as a diagnostic.
- Keep AC11's library coverage and named refusals visible. This native
  producer does not supply an `@ocelli/core` Main 10 result on a browser
  without readable planes. Leave that row open unless the reviewed
  delivery record gives explicit scope for the browser capability gap.
- Update D-32's description of the folder viewer before production
  integration. Preserve its worker boundary and library WebCodecs
  obligations.
- Run the approved AC22 acquisition on the exact candidate after the
  native changes settle, without changing the margin or any budget.
  Finish AC20's remaining normative review and F-241's feature review.
  The whole-sprint gates and close preflight remain in their normal order.

### Design review and isolated entry-point proof

The third independent local GLM design pass found no blocking defects in
the revised ownership, platform isolation or versioned ABI. The follow-up
AC24 method review found no defects in recording each producer's actual
cold work. Its release-candidate evidence is still due.

A standalone release proof linked an Apple C adapter into a normal
Rust executable through `cc` and a whole-archive link. Its loader-time
constructor registered a generated safe ABI export before the Rust
entry point. The typed registration worked under Rust's
`forbid(unsafe_code)` lint. The host admitted the AVC hardware route and
refused an invalid codec. This exercises registration and linkage.
The isolated C adapter selected hardware and decoded all 60 Main 10 MP4
packets through its synchronized output slot. Every output timestamp and
all 180 normalized plane digests matched the checked fixture. Separate
IOSurface controls passed both ranges at 8 and 10 bits, padded strides,
an odd-sized crop, and invalid geometry and lengths. The timestamp and
chroma-swap mutants failed their respective assertions.
Separate isolated AVC cold probes observed exact frame 29 on coded
submission 29 for both clips and confirmed its three plane digests. These
are decoder diagnostics. The production five-page measurement is still
due, and WebCodecs retains the agreed next-key drain reference.
The normal folder viewer still needs its full adapter implementation.

### Isolated Rust viewer route

The regular folder-viewer executable now selects the eligible macOS
producer before publication. The existing local want route qualifies
and commits its frames under the same permits and held-frame contract
as MPEG-2. The platform session and its reorder queue belong to one
prepared source. The existing cache charges that source for its maximum
queue and one additional output before admission. The in-flight charge
for each platform surface starts before submission, falls to the actual
allocation, and lives until the reference is released.

The initial native producer admits streams whose in-band parameter sets
are already represented by its format description. A stream with a
changing configuration selects WebCodecs at open. This preserves the
portable route while native reconfiguration remains separate work.
The source's first-frame colour, named refusals and detected depth
continue to use existing Rust conversion and metadata paths.

The executable primes the hardware route with the existing independent
64-by-64 H.264 fixture, whose generator and digest are recorded beside it.
The real Chrome folder page painted all 60 shuffled physical identities
in each of the Main 10 MP4 and MPEG-TS fixtures. Two cells retained frames
47 and 17 without a video worker. HD and SD AVC matched the portable
route's full RGBA bytes on fourteen requests. Seven chromatic sample
comparisons also matched. The controlled page-clock test and the
parameter-set compatibility test failed under their target mutations
and passed restored. Formal timing, cancellation, platform refusal,
portable fallback, and library Main 10 acceptance are still open.

### S49 delivery ruling on browser Main 10

The operator carried only the browser-library Main 10 acceptance
evidence for AC11 to S50. The macOS folder viewer's Main 10 playback
stays in S49 under AC10. The other browser frame-identity, refusal and
boundary evidence stays in S49.

The portable library continues to accept exact 10-bit planes when its
browser exposes them. Stable Chrome, Safari, Firefox Developer Edition,
Edge, Safari Technology Preview 257 and Chrome Beta 160 did not expose
readable 10-bit HEVC planes on the test host. The browser route keeps the
existing refusal for an unavailable decoder or output format. The S50
evidence must show both synthetic Main 10 containers, exact frame
identity and retained 10-bit output through the actual library worker.

## Final S49 acceptance

The local feature checkpoint `777f5d09` retains a healthy VideoToolbox
session across AVC seeks at a stream-verified IDR. H.264 (08/2024) 3.69
and 8.2.5.2 define the restart boundary. The source's admitted parameter
sets remain fixed. It discards pending outputs before the seek, checks
the new timestamp before publication and resets the decoder after a
platform submission refusal. HEVC continues to reopen on a seek restart.

The exact release observations, including the earlier mixed seek timings
and the revised repeated seek bounds, are in `docs/lld/benchmarks.md`.
The separately traced matching source proves the submissions and
timestamps. The released portable path retains the WebCodecs next-key
reorder drain. The browser library's Main 10 frame-identity check is the
only F-241 acceptance carried to S50.
