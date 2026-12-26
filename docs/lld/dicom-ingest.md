# DICOM ingest

**F-IDs that contributed:** F-016, F-017, F-019, F-020, F-021, F-025, F-211, F-234, F-225, F-244, F-245, F-249, F-250, F-265, F-260, F-259, F-258, F-310, F-299, F-124, F-139, F-140, F-141, F-142, F-135, F-143, F-144, F-145, F-146
**Last updated:** 2026-12-26

`ocelli-dicom` owns the first ingest boundary. It accepts an in-memory DICOM
Part 10 file, resolves its declared transfer syntax, and returns the complete
dicom-rs object together with evidence of the parser route that produced it.
It projects metadata without collapsing absence, emptiness, value
multiplicity, signedness, or nested data sets. It does not decode compressed
pixel frames.

`SeriesSource` is the transport-neutral response boundary above this parser.
Its first implementation, `DicomwebSource`, consumes bytes already fetched
and content-negotiated by TypeScript. QIDO JSON becomes ordered
`MetadataSet` values. WADO-URI and WADO-RS instance payloads reuse
`parse_part10`. WADO-RS frame payloads remain encoded ranges into one owned
multipart response. The source does not perform I/O or depend on browser
APIs.

## Public boundary

```rust
pub fn parse_part10(bytes: &[u8]) -> Result<ParsedDicom, ParseError>
```

`ParsedDicom::object()` borrows the complete `DefaultDicomObject`, including
File Meta Information. `into_object()` transfers ownership. The separate
`TransferSyntaxInfo` records the canonical registry UID, registry name, and
`DispatchPath`. Keeping that evidence beside the object prevents later code
from having to infer which wire encoding was selected.

`parse_part10` requires the 128-byte preamble and `DICM` prefix. A bare data
set is not accepted because it carries no Part 10 Transfer Syntax UID and would
require an encoding guess.

## Parse order

The order is fixed by DICOM PS3.10 sections 7 and 7.1.

1. Require the complete preamble and `DICM` prefix.
2. Read File Meta Information under Explicit VR Little Endian, independent of
   the syntax declared for the following data set.
3. Resolve Transfer Syntax UID `(0002,0010)` once through the static dicom-rs
   registry. An unknown UID or a syntax with no readable data-set encoding is
   refused.
4. Apply the resolved whole-data-set adapter once. This is where Deflated
   Explicit VR Little Endian is inflated.
5. Walk the adapted bytes with a strict lazy parser under the resolved syntax.
   Odd lengths, malformed nesting, incomplete values, and top-level group 0002
   elements are refused. Sequence nesting deeper than `MAX_SEQUENCE_DEPTH` is
   refused as `SequenceTooDeep` at the push of a Sequence container, before
   dicom-rs's recursive collection runs.
6. Append a fixed completion marker and collect the data set once under the
   same resolved syntax. Require and remove the marker before returning the
   object.

There is no retry with Explicit VR Little Endian and no alternate-syntax
fallback.

## Whole-slide pyramid discovery

`ocelli_dicom::discover_slide_pyramid` takes a selected set of
VL Whole Slide Microscopy Part 10 inputs. Only VOLUME instances
contribute levels. Their study, series, slide frame of reference
and optional Pyramid UID must agree. For legacy input without a
Pyramid UID, the caller selects one coherent set from the series.
Pixel spacing determines the level order. The returned spacing and
relative scale are in column, row order. Matrix origin and slide
orientation are retained per level.

For TILED_FULL, the instance-local frame number selects a compact
interval. The concatenation offset places that interval in the
layer's implicit column, row, focal plane and optical path order.
The pieces must agree on the original source instance as well as the
addressing attributes. One result admits only one representation of
each original SOP. An unsupplied interval stays absent. Full layers
require the optical path count and spacing for multiple focal planes.
Any explicit full frame location is checked against its implicit address
and physical position with the existing geometry tolerance.

For TILED_SPARSE or when
Dimension Organization Type is absent, the index retains each
encoded position, optical path and Z offset. A frame's tile size
comes from its own SOP instance. Exact duplicate sparse positions
in the same path and focal plane are refused. Distinct sparse tile
origins can overlap across SOP instances. Within one SOP, the tile
origins must share the row and column grid residues, including across
pieces of one original SOP. The pixel measures come from the shared
functional group. The returned extent is clipped to the matrix
while the nominal tile size remains available on the instance.

The source index caps its temporary workspace per input at 64 MiB.
Discovery accepts up to 4,096 inputs and retains up to 1,048,576
explicit sparse frames per pyramid. Dense metadata size depends on
the number of supplied instances, independent of grid dimensions.
The parser uses each input's declared transfer syntax. The output
retains the syntax UID and does not materialize a pixel array.
Coordinates inside the matrix use zero-based columns and rows.
Frame lookup uses one-based SOP-local frame numbers.

## DICOMweb whole-slide tiles

The Folder viewer requests series metadata from the configured DICOMweb
service when the user opens a whole slide. The native JSON reader uses
the same pyramid admission as Part 10. It accepts at most 16 MiB of JSON
and binds the admitted Study and Series Instance UIDs to the selection.

The native view planner projects the camera into each level's physical
geometry. It chooses the coarsest admitted resolution that supplies at
least one source pixel per backing pixel on both axes, up to the finest
available. When a plan exceeds 256 tiles, it tries coarser admitted
levels. Full layouts enumerate intersecting rows and columns within
the SOP's frame interval. Sparse layouts preserve their explicit gaps.
The first supported tile supplies the ordinary view's optical path and physical focus.
Across SOP instances, the same path identifier must also have matching
declared illumination, filters and channel descriptions. Sparse focal
coordinates select exactly one retained position. When a dense ordinal
supplies the reference focus, each sparse level resolves it to its closest
declared plane within the numerical tolerance.
Each tile records both the nominal encoded dimensions and the visible
extent clipped to the matrix.

The browser requests each missing SOP-local frame with an Explicit VR
Little Endian multipart Accept header. The native route admits just one
part, resolves its Content-Location against the request URL, and checks
its native media type and exact byte count. Compatible tiles use
unsigned MONOCHROME2 or 8-bit interleaved RGB. Other representations refuse.
[PS3.18 10.4](https://dicom.nema.org/medical/Dicom/current/output/chtml/part18/sect_10.4.html)
defines series metadata and frame retrieval.

Each source session has a 32 MiB in-memory least recently used cache
keyed by SOP Instance UID and frame number. The viewer holds up to four
sessions and expires inactive entries. The browser limits itself to
four in-flight frame requests, paints in plan order and publishes only
the current camera's result. Closing the slide releases its session.
The dedicated Canvas 2D route does not load a new Wasm module.

Embedded slide ICC is read from the chosen Optical Path Sequence item
on each SOP, per PS3.3 C.8.12.5. The slide route requires the RGB
input-device class per PS3.3 C.11.15.1.1. The stack retains F-240's
support for display-device profiles. A top-level profile is ignored for
this route. The metadata reader preserves the inline or bulk carrier,
and the native session parses profiles for the scopes it admits.
Fresh RGB frames are converted to sRGB before their bytes enter the
display cache. Unsupported or missing profiles produce an explicit
visible disposition rather than a managed-colour claim.

The optional slide-channel plan admits unsigned 8-bit and 16-bit
MONOCHROME2 as specified in PS3.3 C.8.12.4. It groups frames by
acquired optical path and exact tile placement on the shared focal
plane. Channel mode requires multiple acquired paths on at least one
compatible resolution. A compatible resolution has a common nominal
tile grid. The planner prefers the grid with the most distinct
verified optical paths at the shared focus. Sparse
frames must agree with explicit physical X/Y. When the anchor focal
plane is computed from a dense ordinal, the nearest explicit focus
within the existing tolerance becomes the shared value for that
resolution. Other explicit focal planes remain separate. Explicit
non-identity monochrome declarations are excluded from intensity blending.
The native frame cache retains monochrome samples at their original
precision. Compositing uses those samples and the current appearance,
so a changed gain or colour can reuse cache entries. An untagged
channel uses its assigned display colour. An inline unsegmented
optical-path palette uses its supported ICC transform. Unsupported
authored colour and missing channel frames are disclosed in the slide
status and contribute no samples.

## Coded SR measurements

Rust authors use `measurement_item` to build an SR NUM with a
`MeasurementConcept`, a compatible `MeasurementUnit` and a finite numeric
value. The catalog uses SNOMED CT concepts from PS3.16 CIDs 7470 to 7472 and
UCUM units from CIDs 7460 to 7462. The value arrives in the requested unit.
The grouped writer preserves the unit meaning, while the basic TID 1500
writer retains its established compact form with the unit code as its meaning.
Both serialize the code value and scheme. General SR import and authoring
remain open to codes outside the catalog.

## Annotation provenance

F-142 writes Ocelli per-annotation provenance as direct HAS OBS CONTEXT
TEXT children of the measurement group. The local 99OCELLI codes are
`tool`, `engine`, `algorithm`, `algorithmVersion` and `operator`. Readback also recognizes the historical
OCELLI scheme.
Grouped Part 10 and Ocelli bulk codecs retain those children with the
group's tracking identity, measurements and source references. The legacy
basic TID 1500 API provides a measurement-only projection. Its report-level
observer follows the existing first-operator rule.

## Prompted SEG export

The BINARY SEG writer accepts a source-bound prompted mask from the
local volume worker. Its standard Algorithm Identification Sequence
records the specified model name and release. Algorithm Parameters
holds a versioned payload for zero-based spatial prompt coordinates,
the seed's SOP Instance UID, propagation, engine version and the model
file's SHA-256. Content Creator's Name records the operator identifier.
The writer validates original source geometry and records common
references and loss history for the entire inference volume. Per-frame
references identify the acquired planes carrying emitted masks. The
manual native route uses the same binary writer.

## Bulk annotation storage

The Rust APIs `write_bulk_annotations` and `read_bulk_annotations` store
ordered DICOM SR content trees in an Ocelli binary document. The bulk
tier starts at 4,000 content nodes, counting roots and descendants.
The 20-byte v1 envelope contains the eight-byte magic `OCABULK\0`,
a little-endian u16 version and reserved word, then u32 root and node
counts. Each u32-framed record contains a child count, optional field
bitmap, value type, concept, optional values and ordered child records.
See the [wire layout](../../.claude/plans/F-141-design.md#scope-api-and-compatibility)
for exact field order.

The format preserves UTF-8 strings, code tuples, source and frame
references, and the bits of finite f64 coordinates and measurements.
A document can contain up to one million nodes and 256 MiB of encoded
data. A tree can have up to 64 levels, and a string can use up to 1 MiB.
The decoder checks claims against the envelope and each record's
remaining bytes before allocating. A parse error yields no collection.
For DICOM interchange, use the Part 10 SR APIs for their supported
document sizes.

## Sequence depth bound

PS3.5 section 7.5 sets no bound on nesting, so this build sets one:
`MAX_SEQUENCE_DEPTH`, re-exported beside `parse_part10`. The structural
preflight counts open Sequence containers and refuses one more than the
constant. Items are not counted, because an item cannot open without a
sequence, and encapsulated pixel data cannot nest. The refusal is typed and
carries no depth, value or tag.

The constant is a power of two at least four times the deepest nesting
measured in the corpus, in the output or fixture of every repository DICOM
writer, Rust and TypeScript, and in the PS3.16 template shapes those writers
target, each wrapped once more by de-identification's Original Attributes
Sequence, chosen so a parse at the limit succeeds on a 2 MiB debug test
thread. The deepest known shape is the PS3.16 2026d measurement chain, at 8
open Sequences and 10 wrapped, so the value is the next power of two at or
above 4 times 10, which is 64. The chain runs from the TID 1500 row 6
"Imaging Measurements" CONTAINER and its row 9 inclusion of TID 1501,
through TID 1501 row 10's TID 300 measurement and TID 300 row 1b's TID
301, to TID 301 row 11's INFERRED FROM of TID 315 "Equation or Table" with
TID 315 row 1's CODE and row 2's HAS PROPERTIES NUM, whose Measured Value
Sequence (0040,A300) of PS3.3 C.18 carries the Measurement Units Code
Sequence (0040,08EA) and the Type 3 Equivalent Code Sequence (0008,0121)
of PS3.3 Table 8.8-1, wrapped in the Original Attributes Sequence
(0400,0561) through the Modified Attributes Sequence (0400,0550) of PS3.3
C.12.1.1.9. The templates are Extensible, so this is the deepest shape
known, not a ceiling. Re-measured on 2026-11-07: the corpus is 2 deep over
100 DICOM files, the TID 1500 document `writeTid1500` writes is 5 deep, and
the deepest shape fixture is 10 wrapped. The key-object writer's 2 and the
secondary-capture and synthetic slice writers' 0 are the 2026-11-06
measurements of the same unchanged TypeScript source, not re-measured in
this round. The measured inputs and the chosen value are recorded in the
F-234 handoff. A corpus row
or fixture that nests deeper than a quarter of the constant returns the
story to the lead rather than widening the constant in place. dicom-rs 0.10
offers no depth option, and its collector recurses, which is why the bound
sits in the preflight rather than beside it.

## Supported routes

| `DispatchPath` | Wire rule | Pixel handling |
|----------------|-----------|----------------|
| `ImplicitVrLittleEndian` | PS3.5 A.1 | Native values retained |
| `ExplicitVrLittleEndian` | PS3.5 A.2 | Native values retained |
| `ExplicitVrBigEndian` | PS3.5 A.3, retired | Native values retained |
| `DeflatedExplicitVrLittleEndian` | PS3.5 A.5 | Whole data set inflated before parsing |
| `Encapsulated` | PS3.5 A.4 | Fragment sequence retained without frame decode |

The encapsulated route covers registry entries whose data-set encoding can be
read. Codec-specific pixel capability belongs to F-023 and its dependent
stories. Deflated Explicit VR Little Endian remains a whole-data-set ingest
route rather than a frame decoder. F-025 keeps its UID `KnownUnavailable` in
`ocelli-codec` while proving this parser selects
`DispatchPath::DeflatedExplicitVrLittleEndian` and exposes the same synthetic
pixel truth as the native reference.

## Strict completion detection

dicom-rs treats EOF reached one to three bytes into a top-level tag as a clean
end. Ocelli makes that tail observable without changing dicom-rs or accepting
partial input.

The structural preflight first refuses any complete top-level group 0002
element in the main data set. Ocelli can then append `(0002,0000)` with VR `UL`
as an out-of-band completion marker, encoded according to the selected data-set
syntax. If a partial header or value consumes any marker bytes, collection
cannot return the exact marker. An unfinished encapsulated sequence also fails
the strict structural pass. The marker is removed before the object crosses
the public boundary.

This construction has no private-element allocation and no search through
untrusted value bytes.

## Error contract

| Error | Meaning |
|-------|---------|
| `TruncatedPart10` | Input ends before the complete Part 10 prefix |
| `MissingDicmPrefix` | Bytes 128 through 131 are not `DICM` |
| `InvalidFileMeta` | File Meta Information is malformed |
| `MissingTransferSyntax` | `(0002,0010)` is absent |
| `UnknownTransferSyntax` | The static registry does not know the UID |
| `UnsupportedDataSetTransferSyntax` | The registry entry cannot supply a supported data-set route |
| `TruncatedDataSet` | The data set ends inside a token, value, or sequence |
| `InvalidDataSet` | Structure is invalid under the declared syntax |
| `SequenceTooDeep` | Sequences nest deeper than `MAX_SEQUENCE_DEPTH` |

The variants carry no input bytes, attribute values, instance identifiers,
paths, or upstream parser tokens. A caller can report the error class without
placing DICOM content in logs.

## The bounded borrowed source path

F-245 adds one borrowed bounded entry beside the owned `consume`. It receives
explicit limits and returns the same `SourceBatch`, and it accepts
`QidoJson`, `WadoRsInstances` and `WadoUriPart10`. A WADO-URI Part 10 body is
parsed through `parse_part10_with_limits` with the route's decoded cap, and
a parse error maps as the multipart arm's does, with part index 0:

```rust
pub struct SourceResponseLimits {
    pub encoded_body_max: usize,
    pub decoded_max: usize,
    pub max_parts: usize,
    pub max_rows: usize,
}

pub fn consume_borrowed(
    &self,
    raw: &[u8],
    kind: &SourceResponseKind,
    limits: &SourceResponseLimits,
) -> Result<SourceBatch, SourceError>

pub struct ParseLimits {
    pub decoded_dataset_max: usize,
}

pub fn parse_part10_with_limits(
    bytes: &[u8],
    limits: &ParseLimits,
) -> Result<ParsedDicom, ParseError>
```

The method bounds the encoded length before growth, bounds inflated output
before extending a read, bounds the part count and bounds row-visitor growth.
`SourceError` gains `SizeLimit` and `UnsupportedRepresentation`, and
`ParseError` gains `SizeLimit` for a decoded data set over its cap. A second
multipart part is refused before it is parsed when the route requires exactly
one. The legacy owned `consume` covering all four source kinds and the
unbounded `parse_part10` are unchanged.

The viewer layer sets the route limits, not the parser. The native viewer's
query route admits a 2 MiB encoded body and 20000 rows, and the instance
route admits a 32 MiB encoded body, a 128 MiB decoded cap, and one part. The
viewer's own 16 MiB reply serialization cap is recorded in
`docs/lld/dicomweb.md`. These limits bound the payload, not physical heap or
resident set size, and no parser object peak is claimed bounded by them.

## Lossless metadata model

`MetadataSet::from_object` projects the parsed main data set into an ordered
map keyed by `Tag`. A missing tag is the absence of a map entry. A present
zero-length element is `MetadataValue::Empty`, so callers cannot confuse Type
2 emptiness with a missing optional value. Inserting the same tag twice is a
structural error.

Each `MetadataElement` retains its declared `VR`. `MetadataValue` keeps text,
attribute tags, binary values, every signed and unsigned integer width,
floating-point widths, partial date and time values, and nested `SQ` items in
separate variants. dicom-rs collection uses its preserved-value path, so text
components keep their source spelling and legal UI NULL or text space pad.
`MetadataElement::semantic_text` uses the retained VR to compute a view without
changing that spelling. It trims both ends only for VRs where leading spaces
are insignificant. ST, LT, UT, and other trailing-pad-only VRs retain leading
spaces. Ordered multi-valued DS text therefore remains ordered text rather
than being eagerly converted to floating point.

An ordinary sequence becomes `MetadataValue::Sequence(Vec<MetadataSet>)` and
retains item order. Encapsulated Pixel Data fragments return
`UnsupportedPixelFragments` because frame assembly and decode belong to the
codec path.

F-021 constructs the same model from DICOM JSON. Person Name component
objects, `BulkDataURI`, and `InlineBinary` have explicit typed constructors.
The constructors enforce the carrier VR sets in PS3.18 F.2.2. Inline binary
must be nonempty canonical padded base64 with valid unused bits. A present
empty DICOM JSON attribute uses `MetadataValue::Empty` as required by PS3.18
F.2.5. Neither binary carrier is flattened into an ordinary string value.
`MetadataElement::sequence` fixes the VR to `SQ` and retains ordered nested
items for the DICOM JSON path without exposing a generic unchecked
constructor.
`MetadataElement::with_null_slots` adds a checked wrapper around an existing
typed value for PS3.18 F.2.5. It retains total multiplicity and ordered null
positions without weakening the existing value constructors. SQ nulls and
binary carriers cannot use the wrapper.

## The metadata row walk

F-249 moves the Headers sheet's row walk into `ocelli-dicom`, in
`crates/ocelli-dicom/src/metadata_rows.rs`, and the folder viewer's
`POST /headers` route and the decode route both read it there. The walk is
infallible over an already parsed object: every element yields a row, the
caps become marker rows, and Pixel Data becomes a byte-count note, never
bytes. The entry points are `metadata_rows` over a `DefaultDicomObject` and
`metadata_rows_parsed` over a `ParsedDicom`. An object carries no record of
the order its elements were read in, so only the parsed entry can emit the
out-of-order notice. The decode route's
`metadata_rows_parsed_with_pixel_lengths` takes a `PixelValueLengths` of
`RecordedPixel` values, one per top-level pixel tag the stage-time edit
emptied, so the sheet keeps the byte-count note the original value gave,
with the derived value multiplicity PS3.5 6.4 gives an empty value versus
any other binary value. A pixel tag inside a sequence item is never emptied
and keeps its own value. The `metadata_rows_json` family renders the rows as
the wire form.

A row keeps the viewer's original four keys, tag, VR, keyword and value, and
adds the per-VR value multiplicity of PS3.5 6.4 and 7.5, the nesting depth,
the private creator, the `clipped` and `bulk` flags, and the kind
discriminator `RowKind`. Stored text is clipped at `VALUE_CAP`, 1024
characters per PS3.5 6.2, with a ` [truncated]` suffix. A binary value at or
under `BULK_TEXT_CAP`, 64 bytes, keeps its stored spelling, and over it the
row becomes a byte-count note. `MAX_HEADER_ROWS`, 4096 rows, is the row cap
the walk shares with both routes.

`RowKind` is `element` plus the marker and notice kinds, and markers and
notices are detected by kind, never by value equality. `section` is the one
marker before the file meta rows. `depth-cap` is the marker after the
deepest element whose children were dropped at the sequence depth cap.
`row-cap` is the one marker appended when the walk reached the row cap.
`notice` covers a Specific Character Set declaration that was not applied as
declared, a stored byte the set in force cannot decode, a character outside
the repertoire of the character set in force, a character outside the
default repertoire of the ten VRs PS3.5 6.2 limits, and the one notice with
an empty tag before the data set's first row when the parse found tags out
of order or repeated. Each sits at its own path.

## The waveform reader

F-265 adds the waveform reader beside the parse, in
`crates/ocelli-dicom/src/waveform.rs`. `read_waveform(&DefaultDicomObject)`
reads one admitted multiplex group into a calibrated `Waveform`, whose
`WaveformHeader` carries the sampling frequency, the per-channel sample
count, the group label, the sample interpretation and bits allocated, the
optional display scale and padding value, and one `WaveformChannel` per
Channel Definition Sequence item in file order. The samples are one
channel-major `f32` vector, NaN reserved for padding. The reader refuses
before it reads values, so any refusal returns before the record is
constructed and there is no partial output.

Admission is two sets. `is_waveform_storage` matches the reviewed set of
sixteen waveform storage classes transcribed from
`packages/core/src/tid2010.ts`. The display path admits the five of those
that cornerstone3D 5.8.2's `isEcgInstance` admits. A SOP Class outside the
five refuses `waveform-class`, naming only the public class UID, and a UID
that is not a waveform storage class at all refuses with the same code so a
caller can route on it. Ultrasound Waveform Storage is not in the reviewed
set, so such an instance is never offered the route at all.

The limits. The Waveform Sequence holds exactly one item, and zero or more than one
refuse `waveform-groups`. The sample form is Waveform Sample Interpretation
`SS` with Waveform Bits Allocated 16, and anything else refuses
`waveform-interpretation`. The total sample count, channels times samples
across the one group, is bounded by `WAVEFORM_MAX_SAMPLES`, 4,194,304, a
design-plan value, and over it refuses `waveform-too-large`. Waveform Data
shorter or longer than the declared count requires refuses
`waveform-truncated` or `waveform-extra`. The channel count must match the
Channel Definition item count, and an absent, zero or unreadable count
refuses `waveform-channels` or `waveform-count`. Calibration has no quiet
default: a required calibration attribute that is absent, a present value
that is non-finite, or a calibrated result that cannot remain a finite `f32`
refuses `waveform-calibration`. A sample whose bits above Waveform Bits
Stored are not the sign extension of the value, per PS3.3 C.10.9.1.7 with
the Waveform Padding Value compared first, refuses `waveform-sign-bits`.
Waveform Data in OB under a big-endian transfer syntax refuses
`waveform-vr`, because PS3.5 6.2 leaves the 16-bit word order undefined
there. Both skew forms present refuses `waveform-skew`, as does any channel
time axis value that is not finite.

Every refusal carries a stable lowercase hyphenated code from the
`waveform-` family, `WaveformError::code`, which the shell switches on:
`waveform-record`, `waveform-class`, `waveform-groups`,
`waveform-interpretation`, `waveform-channels`, `waveform-count`,
`waveform-too-large`, `waveform-truncated`, `waveform-extra`,
`waveform-frequency`, `waveform-skew`, `waveform-bits-stored`,
`waveform-sign-bits`, `waveform-calibration` and `waveform-vr`. A variant
carries only counts, tags and VR evidence, never an attribute value,
instance identifier or input byte. The one variant that names an attribute
value names only the public storage SOP Class UID.

The native viewer and the optional remote waveform module share
`write_waveform_record`. The little-endian record starts with `WFM1` and
a `u32` header length. Header JSON is space-padded to a multiple of four
and bounded at 65,536 bytes. Calibrated `f32` samples follow in
channel-major order at an offset aligned to four bytes.

The decode worker parses the remote Part 10 body once and checks the
requested Study, Series and SOP Instance UIDs. It releases the multipart
body and sends typed waveform attributes and sample fragments to the
optional module in chunks of at most 64 KiB. The waveform module uses the
shared reader and writer to create one record. The original parse drops
before calibration and record creation. The remote record carries the
decode worker's actual `parseCount` of one. The local record omits it.

## Conformance report

`ocelli_dicom::check_conformance(&ParsedDicom)` produces the native report.
The optional Checks module uses the shared rules and ordered JSON writer
for the browser report. Checks reads DICOM attributes and reports advisory
findings. Image decoding and display proceed independently.

The rule catalogue is produced by
`crates/ocelli-dicom/tests/conformance_typegen.rs`, which writes
`conformance.generated.ts` into `packages/core/src`. That file is distinct
from the boundary `generated.ts`. The VM source is `conformance/vm.rs`, 47
tags transcribed from PS3.6 2026d Table 6-1. It is not the full PS3.6
dictionary, and it is cross-checked against the dictionary VRs. Encoded UN
content is counted and is not value checked. The
[public report reader](public-api.md#conformance-report-reader) lists the
rule identifiers by family. `DS-RANGE` names the binary64 range limit, not
a violation of the decimal-string grammar.

The report carries this exact `CONFORMANCE_SCOPE` sentence:

> This report checks the rules it lists and nothing else. It is not a statement that the file conforms to DICOM.

Module presence covers Patient, General Study, General Series, General
Image, Image Plane, Image Pixel and SOP Common for the four IODs below.
Classic CR Image Storage has six, all but Image Plane. Classic CT, MR and PET Image Storage
have all seven. Other SOP classes, including the Enhanced variants, do not
evaluate module presence. Their value, VR and limited VM rules still
apply. This is not full DICOM conformance.

The decidable 1C and 2C conditions are the ones the approved plan names.
`PlanarConfiguration` when `SamplesPerPixel` is greater than 1. The six
palette elements for PALETTE COLOR. `PixelData` when `PixelDataProviderURL`
is absent. The EOT lengths when EOT is present. `SpecificCharacterSet`
when relevant text uses the expanded or replacement repertoire.
`PatientPosition` for CT and MR when (0054,0410) is absent.
`PatientOrientation` for CR. Not checked are `Laterality`, `ContentDate`
and `ContentTime`, `AnatomicalOrientationType`, `PixelAspectRatio`,
`PixelPaddingRangeLimit` and the `PixelDataProviderURL` condition itself,
plus the nonhuman, alternative calendar, deidentification, encryption,
HL7, `QueryRetrieveView` and conversion rows. The distinction matters. An
absent URL decides `PixelData`, while the condition that requires a URL is
not decided.

A finding carries tag, keyword, path, rule and section, with an optional
value ordinal and an optional measure. It never carries the original
attribute value, a substring of it or a character code from it. `path` is a
list of sequence steps. Each step's `item` and a finding's `value` are
1-based item and value ordinals, not contents. A character measure carries
a 0-based `index` and a character `class`. Retained numeric lengths and
counts are actionable. The module scope of an unevaluated SOP class may
repeat a well-formed UID under the DICOM root. Invalid UIDs and UIDs
outside that root are not repeated. The field is null with a closed note, or just null
when absent or empty. This selector is separate from a finding's value
ordinal and does not permit arbitrary attribute contents in findings.

The native `POST /conformance` endpoint accepts a raw Part 10 body or an
`X-Ocelli-File` id with an empty body. Supplying both returns 400. An unknown
id or retired encoded bytes returns 410, even if the process still holds
decoded frames. The route uses the same Part 10 refusal as `/headers` and
leaves the held frames untouched. The browser Checks requests below use
the separate Checks module.

`POST /metadata/compare` beside `/headers` compares the metadata of two
held files. The body is JSON naming two held file ids, `a` and `b`. Each
side is read through the metadata reader, as `/headers` reads it, so a
video that has since been prepared as a source is compared through its
metadata rather than answered 410 while it is still held. A malformed body
is 400 `compare`, an id the process no longer holds is 410 `file-gone`, a
reader that cannot be acquired is the busy 503, a side that is not Part 10
is refused with `not-part10`, and an incomplete comparison is 400
`compare-incomplete`. `compare-incomplete` covers a notice row, a row or
depth cap, or an out-of-order stream, including after a video is prepared.
`/headers` by file id passes the flag the preparation recorded too, so a
prepared source's sheet keeps the out-of-order notice.
Pixel Data is never compared, and file meta is not compared. The route
decodes no pixels, and nothing it compares reaches a log.

A completed decode retires an id's posted bytes, so a compare can lose a
file to a decode of the same id that finishes first. Each compare of the
sheet therefore carries the page's compare number as `X-Ocelli-Hold:
compare-<n>`, a decimal without a leading zero, and any other value is 400.
A file the compare posts carries it on `POST /file`. A file the page
already posted has the hold placed or renewed on its id by `POST
/compare-hold` with `X-Ocelli-File`, `X-Ocelli-Page` and the hold, which
answers 200 when the posted bytes are held and 410 `file-gone` when they
are not, and the page then posts the file again with the hold. The viewer
keeps a held id's posted bytes in the cache through a completed decode,
charged to the budget and reachable by eviction. The compare request
carries the page and the hold too, and when it settles, served, refused, or
refused because its body names no two ids, every hold of that page numbered
at or before it leaves. A compare that names no page releases no hold, so
it can never release another page's hold on a shared id. A hold a later
compare renewed stays, so an abandoned compare cannot release a file the
live one reuses, and the page's next settled compare releases what the
abandoned one left. Placing a hold releases nothing. A forget of the id or
its page releases its holds, and a hold whose posted bytes were evicted is
dropped at the next hold (F-310 amendment).

### Browser Checks

For a local image, the page reads the selected `File` and transfers its
owned `ArrayBuffer` to a temporary decode worker with `checks-part10`. The
worker loads the Checks module, which owns the ticketed input slot,
parses the Part 10 data and produces the report. The worker copies out
the report and releases the module's temporary data. The page terminates the temporary
worker when the request settles or is cancelled. A new folder cancels the
previous read or worker and clears the report cache. The page retains at
most 512 reports per folder, keyed by `File` object, and drops the oldest
entry when the cache is full.

For a DICOMweb image, `checks-staged` goes to the image's existing decode
worker. The request names the decode generation and the Study, Series and
SOP Instance UIDs. The worker checks the generation and the native route
checks the UID tuple before projecting the retained parse. The Checks
module receives bounded observations and produces the report. The reply
must match the current owner, request id, generation and tuple. The
viewer reuses the report across frames of that staged instance. A source release, failed
worker or superseded owner retires the pending result. A remote waveform
whose parse has been released reports Checks unavailable.

Automatic Checks wait 300 ms for a quiet selection. They defer during file
posting and thumbnail work, and on a remote stack they also wait for its
selected frame to finish publishing or fail. Later remote selections and
publications restart the quiet interval. Opening Headers can request the
report immediately or promote the pending request for that target. One
report job runs at a time. The badge shows a finding count only for the
currently shown source. A reply for a different source cannot set that badge.

The local input and decoded data set are each limited to 64 MiB. Both
browser paths refuse reports over 4,096 findings or 2 MiB of UTF-8 JSON.
The report is validated before display, and an oversized result produces
a named refusal. Checks also reports a missing library, decode worker
or Checks module. Headers and image display use their own requests.

## Derived frame geometry

F-020 is the first module in the programme that computes a coordinate from a tag
rather than retaining one, so it cannot be judged on losslessness. Every
derivation cites the PS3.3 section it implements and a value that cannot be
derived is refused rather than defaulted.

**The arithmetic is not here.** `ocelli-pixel` owns `ImagePlane` and PS3.3
C.7.6.2.1.1's index-to-world transform, and this module assembles validated
attributes into those existing types. `FrameGeometry::index_to_world` forwards.
`ImagePlane::slice_normal` and `position_vector` exist so a cross-frame consumer
can project an inter-frame vector without re-deriving the cross product.

Image Position Patient `(0020,0032)`, Image Orientation Patient `(0020,0037)`
and Pixel Spacing `(0028,0030)` resolve per-frame, then shared, then top level,
which is PS3.3 C.7.6.16.1.1's order. The top-level fallback is permitted because
a legacy single-frame instance carries all three there and has no functional
groups at all. A duplicate declaration is malformed under C.7.6.16.1.1 and is
**retained observably** in `FrameGeometrySources::duplicates` rather than
refused, which is the choice F-019 already made for the same condition.

Imager Pixel Spacing `(0018,1164)`, Gantry/Detector Tilt `(0018,1120)`, Rows and
Columns belong to no functional group macro and are read from the main data set
only.

### Spacing precedence, PS3.3 10.7.1.1

| Present | `SpacingRelationship` | Spacing used |
|---------|----------------------|--------------|
| Pixel Spacing only | `ImageOnly` | Pixel Spacing |
| both, equal within `1e-9 mm` (`ocelli_core::spacing_pair_agrees`) | `ImagerAgrees` | Pixel Spacing |
| both, different | `Calibrated` | Pixel Spacing, Imager retained |
| Imager Pixel Spacing only | refused, `UncalibratedSpacingOnly` | none |
| neither | refused, `MissingPixelSpacing` | none |

**The fourth row is the load-bearing one.** PS3.3 C.8.11.4: Imager Pixel
Spacing is measured at the front plane of the detector housing and is never
adjusted for geometric magnification. PS3.3 C.8.7.5's magnification factor
relates it to the patient plane. Substituting it would give a geometry that
renders correctly and measures in the detector plane. The caller decides.
PS3.3 10.7.1.1 says that an uncorrected Pixel Spacing has the same values
as Imager Pixel Spacing and a corrected one differs, which the second and
third rows record.

Slice Thickness `(0018,0050)` and Spacing Between Slices `(0018,0088)` are
retained as evidence and are never used as inter-frame spacing. Thickness is the
reconstructed slab thickness and may overlap or gap, and Spacing Between Slices
is frequently absent and frequently wrong.

### Stack shear, measured rather than read

`StackGeometry` projects each inter-frame step onto the slice normal
`N = X cross Y`. A stack is `AxisAligned` when every off-axis component is within
tolerance and the projected steps agree. The reported `step_mm` is the
**signed** projection, so a descending stack is negative. An off-axis
stack whose projected steps agree is `Sheared` with the largest
off-axis component, which means the volume is a sheared parallelepiped rather
than a box.

**Gantry/Detector Tilt decides nothing.** PS3.3 C.8.7.3.1.1 makes it the nominal
angle and Type 3. It is retained as evidence, and fixtures assert both
directions: a tag of `0` with sheared geometry reports `Sheared`, and a tag of
`30` with axis-aligned geometry reports `AxisAligned`.

A stack whose projected steps are not equal within tolerance is
**refused** as `NonUniformFrameSpacing` rather than averaged. The refusal
includes a sheared stack, and it is decided before that verdict. Non-uniform
spacing is real in dose-modulated and multi-slab acquisitions, and rendering it
as uniform distorts geometry in a way no measurement tool flags.

A later frame whose Pixel Spacing differs from the first is refused as
`NonUniformPixelSpacing`. The positions can still lie on one normal. Later
slices would be measured with the first frame's in-plane spacing.

A stack whose every projected step is zero within tolerance is refused as
`CoincidentFrames`. The frames occupy one plane. A shift inside that plane is
the same refusal, and it is decided before a sheared verdict. A volume built
from that step is singular. A zero step beside a real step stays
`NonUniformFrameSpacing`.

Cross-instance slice spacing over a series is not here. Within one multiframe
instance every frame's position comes from the same instance, which is what
makes the step derivable. Sorting and spacing a series of separate instances
belongs to the volume builder.

### The two tolerances, both declared once

`GEOMETRY_TOLERANCE_MM` is `1e-6`. It bounds both the off-axis component before
a stack is called sheared and the agreement between projected steps before it is
called uniform. Image Position Patient arrives as a Decimal String, which PS3.5
section 6.2 caps at sixteen characters, and a patient coordinate routinely
carries three or four digits before the point, so the attribute can express
about eleven decimal places at the very most and real files carry four to six.
The figure is therefore below the precision the source attribute can state,
which is the property wanted: it absorbs `f64` arithmetic noise and can never
mask a difference a file could actually express.

`SPACING_EQUALITY_MM` is `1e-9` and is not a physical tolerance. It lives in
`ocelli_core::spacing`, with `spacing_pair_agrees`, since F-211. `ImagerAgrees`,
in-plane agreement between frames and series, and `ocelli_geom::select_calibration`'s
PS3.3 10.7.1.1 test all call that one function. Text that differs only in
trailing zeros or exponent form already parses to the same `f64`. What the
tolerance absorbs is a difference a 16-byte Decimal String can still state, such
as `0.1430000001` against `0.143`, about 1e-10 mm.

### Decimal String parsing

`parse_decimal_string` implements PS3.5 section 6.2: an optionally signed
decimal with an optional fraction and an optional exponent, at most sixteen
bytes including the pad. `f64::from_str` performs the conversion and accepts
three spellings the grammar does not. `inf` and `nan` are refused by the
finiteness check. Rust's `1_0` digit separator is refused by a character filter
that runs **before** the parse rather than relying on the parser. A leading `+`
is legal DS and both accept it. The sixteen-byte cap is checked before trimming,
because the pad is part of the value.

## Multiframe projection and frame indexing

`MultiframeMetadata` is a borrowed checked view over one `MetadataSet`.
Number of Frames `(0028,0008)` defaults to one only when absent. A present
value must be one positive IS value whose preserved spelling, including pad,
is at most 12 bytes and whose numeric value fits DICOM's signed 32-bit IS
range. Empty, zero, multiple, malformed, and overflowing declarations are
distinct refusals. A present Per-frame Functional Groups Sequence must contain
exactly the declared number of items. Shared Functional Groups may contain
zero or one item.

Attribute resolution is scoped to one checked zero-based frame. It consults
the requested group in the per-frame item first and the shared item second.
Top-level fallback is consulted only when the caller explicitly identifies it
as legal for that attribute's module. The result borrows the original
`MetadataElement`, names its winning `FunctionalGroupSource`, and records any
lower-precedence duplicate source. Duplicate evidence is not erased merely
because the per-frame value wins.

The projection leaves sequence item order unchanged. Dimension Index, Frame
Content, rescale, window and real-world mapping values remain lossless
metadata that nothing here interprets. It does not sort frames by Dimension
Index. **Derived frame geometry is below**, and it is the one thing F-020 moved
out of this paragraph: plane position, plane orientation and pixel measures are
now interpreted, and gantry tilt is measured rather than read.

`EncapsulatedFrameIndex` groups borrowed Fragment Values without concatenating
or decoding them. Basic Offset Table entries are checked against Fragment Item
Tag offsets measured from the first Fragment Item Tag. Each Fragment advances
that offset by its 8-byte Item header plus even physical Value length. Both
table paths refuse an odd physical Fragment Value. A populated table must
contain one strictly increasing offset per frame and every offset must land on
a supplied Fragment boundary. One frame may therefore borrow several adjacent
Fragments.

An empty Basic Offset Table maps a single frame to all Fragments, and several
frames to one Fragment each when the counts match, with no marker read. F-244
adds the case PS3.5 8.2 requires and A.4 leaves without an algorithm, more
Fragments than frames. `FrameDelimiter::for_transfer_syntax` owns the
delimiter table: `JpegMarkers` for `.50`, `.51`, `.57`, `.70`, `.80` and `.81`
(A.4.1 and A.4.3), `Jpeg2000Markers` for `.90`, `.91`, `.201`, `.202` and
`.203` (A.4.4, HTJ2K read leniently because it shares the Part 1 markers), and
`Unmarked` for RLE, JPEG XL and any other UID. Frame 0 starts at Fragment 0.
Each frame ends at the first Fragment whose logical suffix through its Value
ends `FF D9`, or `FF D9 00` with A.4's one pad byte. The next frame starts at
the following Fragment, whose logical prefix across Fragment Values must
begin `FF D8 FF` or `FF 4F FF 51`. Either marker may cross an even Fragment
boundary. Only a bounded prefix and three suffix bytes are inspected, without
joining a frame. An empty-table frame count greater than the Fragment count
is refused before reservation. Marker ranges use fallible reservation, with
`AllocationFailed` on allocation failure. Exactly the declared number of
frames must be found, the last ending at the last Fragment.
Anything else, and every `Unmarked` case, is `BoundaryUnavailable`, so an
`FF D9` inside a header segment refuses the file rather than handing a decoder
the wrong bytes. The populated-table and equal-count paths read no markers.

`EncapsulatedFrameIndex::from_parsed` is the one constructor both production
callers use, the folder viewer preview and the oracle producer. It reads the
top-level Pixel Data, refusing native or absent Pixel Data as
`NotEncapsulated`. When Extended Offset Table `(7FE0,0001)` is present it
requires an empty Basic Offset Table, refusing `ExtendedWithBasicOffsets`
otherwise as A.4 forbids both, requires Extended Offset Table Lengths
`(7FE0,0002)` and both as `OV` 64-bit values, refusing
`ExtendedOffsetTableUnreadable` otherwise, and builds through `from_extended`.
Without it, it builds through `from_basic` with the transfer syntax's
delimiter. It looks elements up with `get`, because dicom-object's `element`
error captures a backtrace, about 4 microseconds per absent tag, measured.

Extended Offset Table input follows PS3.3 C.7.6.3.1.8. It requires one
Fragment per frame, one 64-bit offset and length per frame, the same Fragment
Item Tag offset origin, and exact ordered boundaries. A returned Fragment view
excludes the one trailing Item pad byte when the encoded frame length is odd.
Frame lookup never clamps an out-of-range index.

Temporal staging projects the top-level and shared groups plus the addressed Per-frame Functional Groups items. The projection retains the source numbering and sequence cardinality. Native and encapsulated decode use the selected file-frame index and place the result in the timepoint's spatial order.

### cornerstone3D 5.8.2 and decision D14

The floor is `@cornerstonejs/dicom-image-loader` 5.8.2 with `dicom-parser`
1.8.21, read from `tools/oracle/node_modules`. It reads an empty table as
empty, takes Fragment `i` for frame `i` when the counts match, and otherwise
ends each frame at the first Fragment whose last bytes hold `FF D9`. It never
reads the Extended Offset Table. Ocelli opens every case it opens, except two
named departures, both on input PS3.5 or PS3.3 call non-conformant:

- An RLE or JPEG XL frame split across Fragments, which A.4.2 and A.4.12
  forbid. cornerstone3D gives frame 0 every Fragment and throws for later
  frames. Ocelli refuses the file as `BoundaryUnavailable`, because neither
  codestream has an end marker to prove a boundary.
- An Extended Offset Table beside a populated Basic table, or one that
  disagrees with the Fragments. cornerstone3D ignores it. Ocelli refuses by
  name, because a table that disagrees with the Fragments means one of the two
  is wrong.

One case is better than the floor: an `FF D9` at the end of a Fragment that
is not the frame's end, followed by a Fragment with no start marker, is
refused rather than handed to a decoder. These are behaviours read from the
two sources, not measured divergence. The oracle measurement over the new
corpus rows is F-244's AC22, run on a GPU host.

Native Pixel Data has no per-frame offset table. After ingest retains the
complete native Value and `MultiframeMetadata` validates Number of Frames,
`ocelli-codec::NativeFrameIndex` owns its format-specific validation and frame
extraction. That boundary is required because native frames are concatenated
without per-frame padding and a later one-bit frame may begin in the middle of
a byte or word. The index validates complete-Value OB or OW physical storage,
then uses the declared frame count and descriptor to derive checked global bit
offsets without allocation. `Decoder::decode` itself receives one logical
frame and does not guess whole-Value padding from a frame slice.

## Provider order

`ProviderRegistry` is caller-owned and contains function pointers with stable
`ProviderId` values. Registration order is the complete precedence rule. A
lookup returns the first present answer together with the identity of the
provider that supplied it. A present empty element is still an answer and
stops fallback.

Duplicate provider identities are refused. A `ProviderId` is the only
registration identity because Rust function addresses have no reliable
comparison semantics. The same function can be registered under distinct
identities when the caller deliberately gives each registration a different
place in the precedence order. The registry has no implicit provider. The two
production functions are `data_set_provider`, which reads the parsed main data
set, and `file_meta_provider`, which reads File Meta Information. They expose
the same answer type while keeping the sources distinct.

## Dependencies and targets

D-18 selects the dicom-rs 0.10 component crates directly:
`dicom-core`, `dicom-object`, `dicom-encoding`, `dicom-parser`, and
`dicom-transfer-syntax-registry`. Defaults are disabled. Only the two
components that own whole-data-set deflate enable `deflate`. No pixel codec
feature is enabled by F-016.

`flate2` is a direct dependency using its Rust backend. dicom-rs uses the same
crate for its Deflate adapter, but the erased adapter exposes only `Read` and
cannot report how many encoded bytes the stream consumed. Ocelli uses the
decoder directly for this one selected route so it can require the exact
PS3.5 A.5 end of stream and mandatory NULL padding without inflating twice.

F-244 vendors `dicom-object` 0.10.0 at `vendor/dicom-object-0.10.0` with one
recorded source patch, `first = false;` at the end of the `ItemEnd` arm of
`build_encapsulated_data` in `src/collector.rs`. The published collector
cleared its first-item flag only when an Item value was read, so the first
Fragment after a zero-length Basic Offset Table was read as the table, at the
top level and inside an Icon Image Sequence item. 0.10.1 and upstream `master`
carry the same code. The pins gate's `check_dicom_object_vendor` holds the
inventory, the patched file's digest and `PATCH-PROVENANCE.md`. D-18 records
that a published `ocelli-dicom` would lose the patch, so it is not published
until a dicom-object release carries the fix, when a follow-up story removes
the vendor directory and returns the dependency to the registry.

The dicom-rs graph requires `std`, so `ocelli-dicom` is not in the repository's
self-selected no-std set. It remains a shared crate that builds for native and
`wasm32-unknown-unknown`. The `native` gate checks both targets and proves that
direct dependency features resolve identically across them.

## Verification

`crates/ocelli-dicom/tests/part10.rs` uses hand-encoded byte layouts derived
from PS3.10 section 7 and PS3.5 annex A. It exercises every route, padding and
multiplicity retention, missing and unknown syntax UIDs, malformed metadata,
odd lengths, malformed encapsulation, partial headers, truncated values, and
completion-marker collision attempts. It also binds top-level native versus
encapsulated Pixel Data to the selected transfer syntax, requires OB or OW for
Native Format, requires OB plus a Basic Offset Table and at least one nonempty
Fragment for Encapsulated Format, and rejects missing Deflate padding or
trailing bytes. Native Format Pixel Data nested in a Sequence Item remains
available under an encapsulated syntax. The depth fixtures parse at
`MAX_SEQUENCE_DEPTH`, refuse one past it on every little endian form, refuse
100,000 nested Sequences on a 256 KiB stack, refuse a deflated data set one
past the limit, and run a proptest over per-level length forms. F-244 adds PS3.5 Table A.4-1 and A.4-2
shapes by hand: an empty table then Fragments of six, eight, and four, six and
two bytes, each asserted as an empty table and exactly those Fragments, a
populated two-frame table returned unchanged, and an Icon Image Sequence item
whose encapsulated Pixel Data has an empty table and a six-byte Fragment.

The ordinary workspace suite remains self-contained. `bin/ocelli.sh gate
corpus` first checks coverage, digests, and non-sensitive metadata for the
ignored corpus. It then runs the ignored Rust integration test in
`crates/ocelli-dicom/tests/corpus.rs`, which parses every manifest row and
compares the observed UID with the manifest declaration. Its codec integration
test also compares native little-endian, native big-endian, RLE, and Deflate
syntax rows with one synthetic uncompressed reference. Native Values are read
from their wire encoding, RLE is decoded from its sole frame Fragment, and
Deflate is verified after the ingest-owned data-set adapter. Failures expose
only row numbers, fixture categories, and transfer-syntax identifiers.

`crates/ocelli-dicom/tests/metadata.rs` adds hand-encoded PS3.5 fixtures for
present empty values, legal UI and text padding, significant leading ST space,
ordered DS components, signed SS and SL values, nested sequence items, and
encapsulated-fragment refusal. PS3.18 fixtures enumerate every permitted VR for
both binary carriers and reject disallowed VRs, empty Inline Binary, and
malformed base64. Property tests exercise primitive signedness and
multiplicity. Provider tests bind first-answer precedence, present-empty
stopping, identity reporting, and duplicate `ProviderId` refusal.

`crates/ocelli-dicom/tests/dicomweb.rs` adds PS3.18 fixtures for Annex F JSON,
one-part and many-part instance responses, direct WADO-URI Part 10 input,
encoded frame ranges, boundary-like payload bytes, malformed framing, media
type refusal, and patient-safe source errors.

`crates/ocelli-dicom/tests/multiframe.rs` constructs synthetic enhanced
metadata through `MetadataSet`. It checks the absent-only frame-count default,
invalid declarations, functional-group item counts, checked frame selection,
per-frame precedence, explicit top-level permission, retained source evidence,
and frame order. `crates/ocelli-dicom/tests/frame_index.rs` uses hand-computed
Fragment Item Tag offsets to check multi-Fragment Basic Offset Table frames,
empty-table evidence, Extended Offset Table lengths and pad removal, malformed
boundaries, truncated tables, and final frame bounds. F-244 adds the marker
rule for JPEG and JPEG 2000 frames spanning Fragments, its five refusals
including a false end marker, equal counts reading no marker, the delimiter
table against A.4.1 to A.4.12, and `from_parsed` over a hand-built Extended
Offset Table with its wrong offset, wrong length, populated Basic table and
missing Lengths refusals. The ignored corpus test also decodes the nineteen
empty-table rows through `from_parsed`, each single-frame row equal to its
source row's decode and each multi-frame row frame by frame equal to the
uncompressed reference, reversed by columns and reversed by rows. The ignored corpus test
projects the exact manifest-backed enhanced CT row through `MetadataSet` and
`MultiframeMetadata`, then checks its frame count and distinct shared and
per-frame source labels without reading attribute values into the assertion.

## Grayscale presentation state

F-258 accepts a bounded Grayscale Softcopy Presentation State from an
Explicit or Implicit VR Little Endian Part 10 object. The reader checks
the Media Storage and data set SOP identities, one referenced study,
series and grayscale image or frame, a Scale to Fit displayed area and
its spacing or aspect, and the supported modality transform, VOI and
presentation shape. It validates graphic layers and their supported
pixel-coordinate points, unfilled polylines and anchored text. The
folder viewer's separate native action verifies the selected source
identity before applying the grayscale chain to stored samples and
returns the crop, graphic coordinates and exact pixel aspect when it fits
DICOM integer storage. A refused presentation state leaves the accepted
raster in place. Successful DICOMweb stack activation clears the applied
local state and cancels an unfinished local preview.

`write_grayscale_presentation_state` accepts a `GspsWriteRequest` for the
same single-image subset and returns a complete Explicit VR Little Endian
Part 10 object. It retains study identity and the reference to the
original series, SOP instance and selected frame. The caller supplies
separate output identifiers and creation date and time. The writer
converts zero-based displayed-area coordinates and frame indices to
DICOM numbering, writes a relative vertical and horizontal aspect, and
checks the rescale, window, polarity and bounded graphics through the
reader's validation rules before returning bytes.
