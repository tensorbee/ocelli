# Frame open

**F-IDs that contributed:** F-191, F-210, F-229, F-239, F-240, F-202, F-241, F-300
**Last updated:** 2026-12-10

`open_frame` reads one Part 10 object and returns the inputs `LutChain`
already accepts. It does not map samples. The example helper maps the
built-in fixture with `LutChain::map_into` and then fills padding.

## Public boundary

```rust
pub fn open_frame(parsed: &ParsedDicom, frame: u32) -> Result<OpenedFrame, FrameOpenError>
pub fn fill_padding(
    display: &mut [Display],
    mask: &[bool],
    photometric: PhotometricInterpretation,
    chain: &LutChain,
) -> Result<(), FrameOpenError>
pub fn read_padding(
    metadata: &MetadataSet,
    photometric: PhotometricInterpretation,
    signed: bool,
) -> Result<Option<PaddingRange>, FrameOpenError>
```

`OpenedFrame` keeps the modality transform, the window input, the photometric
interpretation, the presentation evidence, the colour selection, the padding
range, the lossy flag, the burned-in flag and the private creators. Accessors
return those pieces. `with_codec_rgb(true)` records that a codec already
emitted RGB. A second call, or a call on monochrome or palette samples, is
`SecondColourConversion`.

## What it reads

Rescale, modality LUT, window, VOI LUT, photometric interpretation,
presentation LUT evidence, padding, lossy image compression, burned-in
annotation and private creators.

Resolution uses `MultiframeMetadata::resolve` with top-level fallback. A
per-frame functional group wins over the shared group, which wins over the
top-level attribute. A missing window and a missing VOI LUT stay absent. A
zero-length value is absent.

A missing rescale slope and a missing rescale intercept together are the
identity, slope 1 and intercept 0. That matches PS3.3 C.11.1 for objects that
do not carry the pair. One of the two without the other is an attribute error.
A modality LUT still wins, and the identity is not invented in that case.

The first item of a LUT sequence is the one selected. The selected window
index is 0. The display range passed to `VoiTransform` is 0 to 255. When the
VOI LUT Function code is absent, the function is LINEAR.

LUT Descriptor may be US or SS. The first and third values are always
unsigned. The second value of a modality descriptor follows Pixel
Representation. The second value of a VOI descriptor follows PS3.3 C.11.2.1.1.
It is unsigned when a modality LUT is present. It follows Pixel Representation
when rescale is absent. When rescale is present it is signed if the pixels are
signed or either rescale term is negative.

## The shared per-frame resolvers, F-202

`frame_presentation.rs`, beside this file in `ocelli-dicom`, holds the
per-frame presentation attributes as shared resolvers, so the local preview
and the remote decode route read the same values through the same code. Each
resolver asks the frame's own functional group first and falls back to the
shared group and then the top level. `frame_rescale` reads the Pixel Value
Transformation Sequence per frame, PS3.3 C.7.6.16.2.9 and C.11.1, with the
identity for an absent pair and a refusal for a half pair or a non-finite
value. `frame_window_slots` reads the frame's position-paired window centres
and widths, PS3.3 C.7.6.16.2.10 and C.11.2.1.2.2, keeping an empty slot in
place as `None` so the pairing survives, and `first_usable_window_index`
selects the first slot that holds both a centre and a width.
`frame_voi_function` reads the VOI LUT Function with the LINEAR default and a
refusal for an unknown code. `group_has` and
`frame_has_modality_lut_sequence` answer the sequence-presence questions. The
remote route no longer refuses on either sequence, F-300.
`frame_modality_lut` and `frame_voi_lut` read the items `open_frame` reads, so
a monochrome frame's Modality LUT Sequence is stage 1 on the decode route,
PS3.3 C.11.1, and its VOI LUT Sequence travels to the render session as a
wire, PS3.3 C.11.2. A colour frame carrying either is still refused by name.
`frame_lut_tables` reads every frame's items for the remote route with a
per-frame index into the tables it keeps. Each distinct table is kept once
unless a lookup passes the probe cap below. A Shared Functional Groups or
top-level item is the same element for every frame that falls back to it,
so its answer is kept by identity and its LUT Data is hashed once. Every
per-frame item is hashed once, by its own frame. The memo is keyed by
signedness, so the bytes hashed are at most twice the LUT Data the body
carries, once per signedness a shared item is read with, never the frames
times a table. Kept items are indexed by descriptor signedness, LUT Data entry
count and an FNV-1a hash of the LUT Data, and a frame whose item equals a
kept one by identity or by value, read with the same signedness, reuses
that table unread. The hash only narrows the comparison and never decides
equality. The index starts empty, doubles from the kept count at half
load, and its slots are charged against the caller's byte bound with the
per-frame indexes and the tables. A lookup probes at most 16 occupied
slots, each probe at most one comparison of tables of equal length, even
for LUT Data chosen to collide. A table not found within that cap is read
and kept again, which costs memory under the same bound and never a wrong
table.
`resolved_slots`, `resolved_decimals`, `decimal_slots` and `resolved_text`
are the typed slot readers the others share.

The call sites are the folder viewer's `preview.rs`, which resolves the same
attributes for the local route, its `value.rs`, which reads the rescale type
through `resolved_text`, and `ocelli-wasm`'s `remote.rs`, whose
`StagedDecode` resolves the decode route's per-frame presentation through the
same functions.

## Padding

DICOM PS3.3 C.7.5.1.1.2. The range is inclusive and is applied to stored
integers before the modality stage. MONOCHROME2, palette and colour require
the padding value to be less than or equal to the limit. MONOCHROME1 requires
the value to be greater than or equal to the limit. The other order is
`PaddingOrder`. A limit without a value is `PaddingLimitWithoutValue`.

`read_padding` is the same padding reader alone, for a caller that needs the
range without the window, presentation, lossy, burned-in and private creator
attributes that `open_frame` also reads and can refuse. The folder viewer's
value at a pointer uses it.

`padding_mask` reports which stored integers fall inside the range.
`fill_padding` runs after `LutChain` and writes one constant at those
indices. The constant is the black end of that same chain.
`LutChain::inverts` is the only inversion decision. `MONOCHROME1` black is
`ymin` when the chain inverts and `ymax` when it does not. `MONOCHROME2`
black is the other end. Colour and palette use `ymin`. The range is the
chain's own output range. The write is not a window.

Stored 0 under LINEAR_EXACT centre 100 and width 200 is already `ymin`, so
that pair cannot show a missing fill. The fixture therefore also fills a
padding value of 50, which the same window maps to 63.75, and requires the
filled sample to be `ymin`.

## Projection

Pixel Data `(7FE0,0010)`, Float Pixel Data `(7FE0,0008)` and Double Float
Pixel Data `(7FE0,0009)` are skipped, including an encapsulated pixel sequence.
The metadata projection used by frame open does not retain those bytes.
`MetadataSet::from_object` still copies an explicit OW payload for other
callers, and it still refuses an encapsulated sequence. Frame open does not
use that function.

## Colour, flags and creators

`PALETTE COLOR` is `ColourSelection::Palette`. RGB and the YBR family are
`ColourSelection::Colour` with `codec_already_rgb` false until
`with_codec_rgb(true)`. `XYB` maps the same way, through
`PhotometricInterpretation::Xyb`, and `ColorTransform::resolve` then refuses
it with `CodecOwnedColorTransform` unless the decoder answered `Rgb`, which
is the one legitimate route because PS3.3 C.7.6.3.1.2 gives XYB no matrix.
An unrecognised Photometric Interpretation string is still
`FrameOpenError::Photometric`.

Lossy Image Compression `00` is lossless and `01` is lossy. Any other present
code is `LossyCode`. Burned In Annotation is `YES` or `NO`. Empty and absent
stay absent.

A private creator is an odd group element `(gggg,00xx)` with `xx` from `0x10`
to `0xFF`. The record is the creator string. Private values are not copied
into it.

## Video streams and `YBR_PARTIAL_420`, F-241

The folder viewer prepares the encoded source before opening a decoder.
On macOS an eligible source owns its VideoToolbox session until retirement,
and on Linux an eligible source owns its VA-API VLD session and surface
pool until retirement.
The browser library and portable folder route open their WebCodecs worker
from the same stream and sample table. A decoded surface reaches the
current cell only after its source lease and frame request qualify.

`video_stream(metadata, pixel_data, transfer_syntax)` extracts one video
stream's bytes and nothing else. It refuses a transfer syntax outside the
sixteen video ones with `NotVideoTransferSyntax`, runs the photometric gate
below, refuses Pixel Data that is not encapsulated with `NotEncapsulated`,
and refuses a stream of no bytes, zero fragments or empty ones with
`EmptyStream`. The fragments are concatenated in one allocation sized once
from the fragments themselves, so the copy never regrows per fragment. A
present `(7FE0,0003)`, Encapsulated Pixel Data Value Total Length, PS3.5
A.4 note 2, must account for the whole stream: the VR is UV, the dictionary's
row for the tag, so a conformant value projects as one Unsigned64, and the
one value may be the byte count or the byte count without the one trailing
zero pad byte an odd-length stream carries. An empty value maps to absent
exactly as a missing element does, PS3.5 7.4.5, because the element is
Type 3. Any other length is refused naming the tag rather than cutting the
bytes or ignoring the element.

`photometric_of` runs for both routes and the routes refuse differently.
The frame route refuses `YBR_PARTIAL_420` with `VideoOnlyPhotometric`,
naming the video-only code rather than an unknown one, because PS3.5 8.2.5
to 8.2.11 put the code on the video transfer syntaxes only. The video route
accepts `YBR_PARTIAL_420`, and `MONOCHROME2` only on the syntaxes whose
section allows a single-component stream, PS3.5 8.2.5 and 8.2.6 for the
MPEG-2 ones, while 8.2.7 requires `YBR_PARTIAL_420` and no `MONOCHROME2` is
transcribed for the H.264 and HEVC sections. Any other known code on the
video route is refused with `NotVideoPhotometric`.

## Palette tables and the ICC flag, F-239

```rust
pub fn palette_color_lut(metadata: &MetadataSet) -> Result<Option<PaletteColorLut>, FrameOpenError>
pub fn has_icc_profile(metadata: &MetadataSet) -> bool
pub fn icc_profile(metadata: &MetadataSet) -> Option<&[u8]>
```

`palette_color_lut` is the library's one Palette Color Lookup Table reader,
PS3.3 C.7.9 and C.7.6.3.1.5, from the top level. It answers `Ok(None)` for any
photometric interpretation other than `PALETTE COLOR`, so a caller can ask it
of every frame. `(0028,1101)` to `(0028,1103)` give each channel's entry count,
where 0 means 65,536, its first stored value mapped, signed when Pixel
Representation is 1, and its bits per entry. `(0028,1201)` to `(0028,1203)`
hold the entries.

An 8-bit table is "stored in a format equivalent to 8 bits allocated", one
byte per entry with OW's pad byte after an odd count. C.7.6.3.1.5's note says
some writers store 8-bit entries in 16 bits allocated instead and that the
value length tells the two apart, so two bytes per entry is read as words and
an entry above 255 there is refused rather than read wide. Every other depth
is one word per entry. A value projected as OW words is written back
little-endian to recover the bytes an 8-bit table packs.

The palette is built with `PaletteColorLut::with_entry_bits` and each
channel's declared depth, and the one palette rule of
`docs/lld/pixel-pipeline.md` decides its display scale.

Refusals, by name. `SegmentedPalette` when any of `(0028,1221)` to
`(0028,1223)` is present, because this build does not expand a segmented
table. `MissingPalette` when a descriptor or a table is absent or empty.
`PaletteDepth` for bits per entry outside 8 to 16. `Attribute` naming the
descriptor or table that cannot be read, which includes a table whose length
matches neither container and an entry beyond its declared depth, each
naming that channel's own table, and three channels that disagree on entry
count or first mapped value, naming the first descriptor that differs from
red's. A missing or unknown photometric interpretation is `Photometric`.

A palette is read as 8-bit by ruling R1 only when at least one channel is
declared above 8 bits and every entry of every such channel fits in 8 bits,
and `PaletteColorLut::entries_read_as_8_bit` is the flag the frame carries for
the page to state.

`has_icc_profile` is true when ICC Profile `(0028,2000)` is present at the top
level, whatever its length, which is deviation D-30's presence test. A profile
only inside the Optical Path Sequence is a whole-slide concern and reads false.

`icc_profile` is F-240's reader beside it. It returns the element's own bytes
when the top-level element holds one, and `None` when it is absent, empty, or
projected as words. The attribute's VR is OB, so a word-projected payload is
not a profile, and nothing is re-encoded into one. The palette reader writes
words back little-endian because PS3.3 C.7.6.3.1.5's note describes writers
that store 8-bit tables in 16 bits allocated, and ICC Profile has no such
note. The folder viewer classifies the bytes through `IccProfile::parse`,
attaches accepted matrix/TRC transforms once and retains a refused profile's
closed kind. A present element with no byte payload is named malformed. A
frame whose profile is not applied keeps F-239's device route byte for byte.

## Example helper

`examples/example-server` binds `127.0.0.1` and prints only its base URL.
`POST /frame-open` with the body `synthetic` returns the built-in fixture,
including display 63.75 and padding count 1. Any other body is a Part 10
object. That response returns colour, flags, the window label, creator slots
and a padding count of 1 when a range is declared and 0 when it is not. It
does not return a sample array. The body cap is 1 GiB. A larger declared
length is refused before the body is read.

`npm run dev:boundary-demo` starts this helper and Vite. The example page section Frame
open is the control.
