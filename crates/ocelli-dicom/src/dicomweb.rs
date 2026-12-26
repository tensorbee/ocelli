//! Transport-neutral DICOMweb response parsing.
//!
//! TypeScript owns HTTP. This module consumes validated response bytes and an
//! explicit representation kind, then projects them into the same metadata
//! and Part 10 types used by the rest of the crate.

use std::{cell::Cell, fmt, ops::Range, str::FromStr};

use dicom_core::{DicomValue, PrimitiveValue, VR};
use dicom_object::DefaultDicomObject;
use serde::{
    Deserialize,
    de::{self, MapAccess, SeqAccess, Visitor},
};
use serde_json::{Map, Number, Value};
use uriparse::{URI, URIReference};

use crate::{
    MetadataElement, MetadataSet, OverlayPart10, ParseError, ParseLimits, ParsedDicom, PersonName,
    Tag,
    frame_open::{PreparedVideoError, PreparedVideoInstance, prepare_parsed_video_instance},
    parse_part10, parse_part10_with_limits,
};

/// The representation selected and validated by the transport layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceResponseKind {
    /// A QIDO-RS `application/dicom+json` response.
    QidoJson,
    /// One WADO-URI `application/dicom` Part 10 object.
    WadoUriPart10,
    /// A WADO-RS multipart response containing Part 10 instances.
    WadoRsInstances {
        /// The declared outer multipart boundary.
        boundary: String,
    },
    /// A WADO-RS multipart response containing encoded frames.
    WadoRsFrames {
        /// The declared outer multipart boundary.
        boundary: String,
        /// The requested and validated part media type.
        media_type: String,
    },
}

/// Complete bytes for one transport response.
#[derive(Debug)]
pub struct SourceResponse {
    kind: SourceResponseKind,
    bytes: Vec<u8>,
}

impl SourceResponse {
    /// Pair response bytes with their transport-validated representation.
    #[must_use]
    pub const fn new(kind: SourceResponseKind, bytes: Vec<u8>) -> Self {
        Self { kind, bytes }
    }
}

/// One source operation result.
#[derive(Debug)]
pub enum SourceBatch {
    /// Ordered QIDO result data sets.
    Query(Vec<MetadataSet>),
    /// One or more parsed DICOM Part 10 instances.
    Instances(Vec<ParsedDicom>),
    /// Encoded frame payloads retained as ranges into one owned response.
    Frames(EncodedFrames),
}

/// A validated encoded frame part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedFramePart {
    media_type: String,
    range: Range<usize>,
}

impl EncodedFramePart {
    /// The complete validated per-part media type, including parameters.
    #[must_use]
    pub fn media_type(&self) -> &str {
        &self.media_type
    }

    /// The per-part transfer-syntax parameter, when declared.
    #[must_use]
    pub fn transfer_syntax(&self) -> Option<&str> {
        media_type_parameter(&self.media_type, "transfer-syntax")
    }

    /// The payload range in [`EncodedFrames::bytes`].
    #[must_use]
    pub const fn range(&self) -> &Range<usize> {
        &self.range
    }
}

/// Ordered zero-copy views over one owned frame response.
#[derive(Debug)]
pub struct EncodedFrames {
    bytes: Vec<u8>,
    parts: Vec<EncodedFramePart>,
}

impl EncodedFrames {
    /// The complete owned multipart response.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Ordered frame-part metadata.
    #[must_use]
    pub fn parts(&self) -> &[EncodedFramePart] {
        &self.parts
    }

    /// Borrow one encoded frame payload without copying it.
    #[must_use]
    pub fn part_bytes(&self, index: usize) -> Option<&[u8]> {
        let range = self.parts.get(index)?.range.clone();
        self.bytes.get(range)
    }
}

/// A patient-safe response parsing failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum SourceError {
    /// JSON text is not syntactically valid.
    #[error("DICOM JSON is invalid")]
    InvalidJson,
    /// A QIDO response is not a top-level array of objects.
    #[error("DICOM JSON has an invalid root")]
    InvalidJsonRoot,
    /// An attribute key is not an uppercase eight-digit hexadecimal tag.
    #[error("DICOM JSON contains an invalid attribute tag")]
    InvalidJsonTag { attribute: usize },
    /// An attribute has no valid explicit VR.
    #[error("DICOM JSON contains an invalid attribute VR")]
    InvalidJsonVr { attribute: usize },
    /// An attribute has an invalid or conflicting value carrier.
    #[error("DICOM JSON contains an invalid value carrier")]
    InvalidJsonCarrier { attribute: usize },
    /// An attribute Value does not match its declared VR.
    #[error("DICOM JSON contains an invalid attribute value")]
    InvalidJsonValue { attribute: usize },
    /// A multipart boundary is absent or syntactically invalid.
    #[error("DICOM multipart boundary is invalid")]
    InvalidMultipartBoundary,
    /// Multipart delimiter lines or part headers are malformed.
    #[error("DICOM multipart framing is invalid")]
    InvalidMultipart,
    /// A part does not use the required media type.
    #[error("DICOM multipart part has an incompatible media type")]
    InvalidPartMediaType { part: usize },
    /// One DICOM Part 10 payload is invalid.
    #[error("DICOM Part 10 response payload is invalid")]
    InvalidPart10 { part: usize, error: ParseError },
    /// A response exceeds a configured size limit.
    #[error("DICOM response exceeds a size limit")]
    SizeLimit,
    /// A response uses an unsupported representation.
    #[error("DICOM response uses an unsupported representation")]
    UnsupportedRepresentation,
}

/// Patient-safe response limits supplied by the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceResponseLimits {
    /// Maximum encoded body size in bytes.
    pub encoded_body_max: usize,
    /// Maximum decoded size in bytes.
    pub decoded_max: usize,
    /// Maximum number of multipart parts.
    pub max_parts: usize,
    /// Maximum number of QIDO rows.
    pub max_rows: usize,
}

/// The requested study, series, and instance UIDs for one expected instance.
///
/// This is the shared identity definition for every consumer that fetches one
/// instance by its requested tuple and must prove the parsed object carries
/// exactly that identity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpectedInstanceIdentity {
    /// Requested StudyInstanceUID (0020,000D).
    pub study_uid: String,
    /// Requested SeriesInstanceUID (0020,000E).
    pub series_uid: String,
    /// Requested SOPInstanceUID (0008,0018).
    pub instance_uid: String,
}

impl ExpectedInstanceIdentity {
    /// Builds the requested triple, refusing any member that is not a
    /// well-formed UID.
    ///
    /// # Errors
    ///
    /// Returns [`ExpectedIdentityError::InvalidRequest`] when any member
    /// fails [`is_valid_uid`]. No member value is echoed.
    pub fn try_new(
        study_uid: &str,
        series_uid: &str,
        instance_uid: &str,
    ) -> Result<Self, ExpectedIdentityError> {
        if !is_valid_uid(study_uid) || !is_valid_uid(series_uid) || !is_valid_uid(instance_uid) {
            return Err(ExpectedIdentityError::InvalidRequest);
        }
        Ok(Self {
            study_uid: study_uid.to_owned(),
            series_uid: series_uid.to_owned(),
            instance_uid: instance_uid.to_owned(),
        })
    }
}

/// A requested-instance identity failure with static, patient-safe classes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ExpectedIdentityError {
    /// The requested study, series, or instance UID is not well-formed.
    #[error("requested instance identity is not well-formed")]
    InvalidRequest,
    /// A parsed identity attribute is absent, has the wrong VR or
    /// multiplicity, is not a valid UID, or disagrees with the request.
    #[error("parsed instance identity does not match the request")]
    InvalidValue,
}

/// PS3.5 9.1 UID syntax, shared by every identity consumer.
///
/// Digits and dots, no empty component, no leading zero beyond a lone "0",
/// and at most 64 characters. One trailing NULL pad is not part of the value
/// and is removed by `instance_uid_text` before this check runs.
pub fn is_valid_uid(uid: &str) -> bool {
    if uid.is_empty() || uid.len() > 64 {
        return false;
    }
    uid.split('.').all(|component| {
        if component.is_empty() {
            return false;
        }
        let mut chars = component.chars();
        let first = match chars.next() {
            Some(c) => c,
            None => return false,
        };
        if !first.is_ascii_digit() {
            return false;
        }
        if first == '0' && chars.next().is_some() {
            return false;
        }
        component.chars().all(|c| c.is_ascii_digit())
    })
}

pub(crate) const TAG_STUDY_INSTANCE_UID: Tag = Tag(0x0020, 0x000D);
pub(crate) const TAG_SERIES_INSTANCE_UID: Tag = Tag(0x0020, 0x000E);
pub(crate) const TAG_SOP_INSTANCE_UID: Tag = Tag(0x0008, 0x0018);

/// Reads one UID attribute from a parsed Part 10 object. The element must be
/// present, carry the UI VR, and hold exactly one value. One trailing NULL
/// pad is removed, then PS3.5 9.1 syntax is required. No value is echoed on
/// refusal.
fn instance_uid_text(
    object: &DefaultDicomObject,
    tag: Tag,
) -> Result<String, ExpectedIdentityError> {
    let element = object
        .element(tag)
        .map_err(|_| ExpectedIdentityError::InvalidValue)?;
    if element.vr() != VR::UI {
        return Err(ExpectedIdentityError::InvalidValue);
    }
    let text: &str = match element.value() {
        DicomValue::Primitive(PrimitiveValue::Str(value)) => value.as_str(),
        DicomValue::Primitive(PrimitiveValue::Strs(values)) => {
            if values.len() != 1 {
                return Err(ExpectedIdentityError::InvalidValue);
            }
            match values.first() {
                Some(value) => value.as_str(),
                None => return Err(ExpectedIdentityError::InvalidValue),
            }
        }
        _ => return Err(ExpectedIdentityError::InvalidValue),
    };
    Ok(validated_instance_uid_text(text)?.to_owned())
}

pub(crate) fn validated_instance_uid_text(text: &str) -> Result<&str, ExpectedIdentityError> {
    let trimmed = text.strip_suffix('\0').unwrap_or(text);
    is_valid_uid(trimmed)
        .then_some(trimmed)
        .ok_or(ExpectedIdentityError::InvalidValue)
}

/// Refusal while selecting one borrowed Part 10 overlay from WADO-RS.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum RemoteOverlayEnvelopeError {
    /// The bounded MIME selection could not admit one DICOM part.
    #[error(transparent)]
    Framing(#[from] SourceError),
    /// The selected part does not have usable File Meta Information.
    #[error(transparent)]
    Part10(#[from] ParseError),
    /// The MIME part's explicit syntax disagrees with the Part 10 syntax.
    #[error("the overlay part transfer syntax disagrees with File Meta")]
    TransferSyntax,
}

/// Reads a parsed instance's own identity triple, F-299.
///
/// The parsed StudyInstanceUID, SeriesInstanceUID, and SOPInstanceUID must
/// each be present with the UI VR and exactly one value, survive the
/// PS3.5 6.2 one-NULL pad rule and the PS3.5 9.1 syntax rule. This is the
/// one reading rule [`requested_instance_identity`] also applies, for a
/// caller that has no requested triple, such as a Part 10 object fetched by
/// URL.
///
/// # Errors
///
/// Returns [`ExpectedIdentityError::InvalidValue`] for any absent, wrongly
/// typed, wrongly multiplied, or syntactically invalid member. No payload
/// value is echoed.
pub fn instance_identity(
    object: &DefaultDicomObject,
) -> Result<ExpectedInstanceIdentity, ExpectedIdentityError> {
    Ok(ExpectedInstanceIdentity {
        study_uid: instance_uid_text(object, TAG_STUDY_INSTANCE_UID)?,
        series_uid: instance_uid_text(object, TAG_SERIES_INSTANCE_UID)?,
        instance_uid: instance_uid_text(object, TAG_SOP_INSTANCE_UID)?,
    })
}

/// Validates a parsed instance's identity against the requested triple.
///
/// The parsed StudyInstanceUID, SeriesInstanceUID, and SOPInstanceUID must
/// each be present with the UI VR and exactly one value, survive the
/// PS3.5 6.2 one-NULL pad rule and the PS3.5 9.1 syntax rule, and equal the
/// requested member exactly. The normalized parsed identity is returned so
/// receipts echo the object rather than the request.
///
/// # Errors
///
/// Returns [`ExpectedIdentityError::InvalidValue`] for any absent, wrongly
/// typed, wrongly multiplied, or syntactically invalid parsed member, and
/// for any disagreement with the request. No payload or requested value is
/// echoed.
pub fn requested_instance_identity(
    object: &DefaultDicomObject,
    expected: &ExpectedInstanceIdentity,
) -> Result<ExpectedInstanceIdentity, ExpectedIdentityError> {
    let parsed = instance_identity(object)?;
    if parsed != *expected {
        return Err(ExpectedIdentityError::InvalidValue);
    }
    Ok(parsed)
}

/// The approved 32 MiB encoded-response cap of the DICOMweb video
/// composition, in bytes. This is the response body ceiling, not the
/// session's own bulk-ticket ceiling, which is the existing 64 MiB
/// `MAX_BULK_BYTES`; the composed kind2 input stays below it.
pub const VIDEO_RESPONSE_ENCODED_MAX: usize = 33_554_432;

/// The decoded data-set cap of the approved DICOMweb video composition, the
/// existing 64 MiB decoded ceiling in bytes.
pub const VIDEO_RESPONSE_DECODED_MAX: usize = 67_108_864;

/// The production limits one DICOMweb video composition applies: the encoded
/// and decoded caps above and exactly one application/dicom part for a
/// WADO-RS response, PS3.18 8.7.3.
pub const VIDEO_INSTANCE_LIMITS: SourceResponseLimits = SourceResponseLimits {
    encoded_body_max: VIDEO_RESPONSE_ENCODED_MAX,
    decoded_max: VIDEO_RESPONSE_DECODED_MAX,
    max_parts: 1,
    max_rows: 0,
};

/// The explicit representation of one fetched DICOMweb video response, PS3.18
/// sections 9 and 8.7.3. Rendered and RetrieveFrames representations carry no
/// usable video instance and have no variant here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VideoResponseRepresentation {
    /// A WADO-URI response: one complete Part 10 object.
    WadoUri,
    /// A WADO-RS single-instance multipart response, with the boundary the
    /// response used.
    WadoRs {
        /// The multipart boundary of the response.
        boundary: String,
    },
}

/// The request context of one DICOMweb video composition: which
/// representation the caller fetched and which instance it asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoInstanceRequest {
    /// The representation of the fetched response.
    pub representation: VideoResponseRepresentation,
    /// The requested Study, Series and SOP Instance UID triple.
    pub expected: ExpectedInstanceIdentity,
}

/// A patient-safe failure of one DICOMweb video response composition.
///
/// Every class is static. No variant retains response bytes, MIME text,
/// attribute values, instance identifiers, or requested UIDs. The framing and
/// parse classes are the existing response parser's own, the identity class
/// is the shared requested-instance provider's own, and preparation keeps
/// the native [`PreparedVideoError`] unchanged, so a valid still image stays
/// [`PreparedVideoError::NotVideoTransferSyntax`] and the existing
/// declaration and colour refusals keep their names, separate from the
/// malformed, identity and limit classes a boundary maps to its static
/// request-failure code.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum VideoComposeError {
    /// The existing response parser refused the framing, media type, part
    /// count, or encoded size, named by its own static class.
    #[error(transparent)]
    Framing(#[from] SourceError),
    /// The Part 10 payload did not parse, named by the parser's own class.
    #[error(transparent)]
    Parse(#[from] ParseError),
    /// The requested UID triple is not well-formed.
    #[error("the requested video instance identity is not well-formed")]
    InvalidRequest,
    /// The shared requested-instance provider refused the parsed Study,
    /// Series, or SOP Instance UID.
    #[error(transparent)]
    Identity(#[from] ExpectedIdentityError),
    /// File Meta MediaStorageSOPInstanceUID contradicts the parsed data set
    /// or the requested instance identity.
    #[error("File Meta MediaStorageSOPInstanceUID contradicts the requested instance identity")]
    FileMetaContradiction,
    /// A WADO-RS part carries an explicit transfer-syntax parameter that
    /// disagrees with the File Meta transfer syntax. The parameter never
    /// overrides the body's own syntax.
    #[error("the part transfer-syntax parameter disagrees with the File Meta transfer syntax")]
    TransferSyntaxDisagreement,
    /// Preparation refused the parsed object through the existing video
    /// gates, unchanged: a valid still image, an unusable declaration, the
    /// colour policy, or a stream with no extractable bytes.
    #[error(transparent)]
    Prepare(#[from] PreparedVideoError),
}

/// Compose one fetched DICOMweb video response into a prepared video
/// instance.
///
/// The response is a WADO-URI Part 10 object or a WADO-RS single-instance
/// multipart body. The RS path parses the multipart framing once, borrows the
/// one `application/dicom` part's byte range in place, and parses that same
/// object once; the body is never copied merely to strip its MIME headers,
/// and there is no rendered or frame fallback. Identity is the shared
/// requested-instance provider: UI VR, exactly one value, at most one
/// trailing NUL pad, the shared syntax rule, and exact Study, Series and SOP
/// Instance matches. A File Meta MediaStorageSOPInstanceUID that contradicts
/// the data set or the request refuses. An RS part may carry an explicit
/// transfer-syntax parameter through the existing quoted parameter reader; a
/// disagreement with the File Meta transfer syntax refuses, and the
/// parameter is never used to override the body's own syntax. Preparation
/// runs once through [`prepare_parsed_video_instance`], never a second parse.
///
/// The caller supplies its own [`SourceResponseLimits`]; the approved
/// production values are [`VIDEO_INSTANCE_LIMITS`].
///
/// # Errors
///
/// [`VideoComposeError`] names the static class: the parser's own framing,
/// media type, limit, or Part 10 refusal, a malformed request triple, the
/// shared identity refusal, the File Meta contradiction, the RS
/// transfer-syntax disagreement, or the existing preparation refusal
/// unchanged.
pub fn compose_video_instance(
    raw: &[u8],
    request: &VideoInstanceRequest,
    limits: &SourceResponseLimits,
) -> Result<PreparedVideoInstance, VideoComposeError> {
    if !is_valid_uid(&request.expected.study_uid)
        || !is_valid_uid(&request.expected.series_uid)
        || !is_valid_uid(&request.expected.instance_uid)
    {
        return Err(VideoComposeError::InvalidRequest);
    }
    // The caller's encoded cap bounds the whole response before any parse,
    // for both representations, the same check the response consumer
    // applies.
    if raw.len() > limits.encoded_body_max {
        return Err(VideoComposeError::Framing(SourceError::SizeLimit));
    }
    let parsed = match &request.representation {
        VideoResponseRepresentation::WadoUri => parse_part10_with_limits(
            raw,
            &ParseLimits {
                decoded_dataset_max: limits.decoded_max,
            },
        )
        .map_err(VideoComposeError::Parse)?,
        VideoResponseRepresentation::WadoRs { boundary } => {
            let parts = parse_multipart(raw, boundary, Some(limits.max_parts))
                .map_err(VideoComposeError::Framing)?;
            let [part] = parts.as_slice() else {
                // The composition requires exactly one part. The framing
                // parser already refuses zero parts and enforces the part
                // cap, so this is the loose-limits remainder.
                return Err(VideoComposeError::Framing(SourceError::InvalidMultipart));
            };
            let Some((base, _)) = normalized_media_type(&part.media_type) else {
                return Err(VideoComposeError::Framing(
                    SourceError::InvalidPartMediaType { part: 0 },
                ));
            };
            if base != "application/dicom" {
                return Err(VideoComposeError::Framing(
                    SourceError::InvalidPartMediaType { part: 0 },
                ));
            }
            let bytes = raw
                .get(part.range.clone())
                .ok_or(VideoComposeError::Framing(SourceError::InvalidMultipart))?;
            let parsed = parse_part10_with_limits(
                bytes,
                &ParseLimits {
                    decoded_dataset_max: limits.decoded_max,
                },
            )
            .map_err(VideoComposeError::Parse)?;
            if let Some(part_syntax) = media_type_parameter(&part.media_type, "transfer-syntax")
                && part_syntax != parsed.transfer_syntax().uid()
            {
                return Err(VideoComposeError::TransferSyntaxDisagreement);
            }
            parsed
        }
    };
    let identity = requested_instance_identity(parsed.object(), &request.expected)?;
    if parsed.object().meta().media_storage_sop_instance_uid() != identity.instance_uid {
        return Err(VideoComposeError::FileMetaContradiction);
    }
    prepare_parsed_video_instance(&parsed).map_err(VideoComposeError::Prepare)
}

/// A transport-neutral source of query metadata, instances, and frame bytes.
pub trait SeriesSource {
    /// Consume one already-fetched response.
    ///
    /// # Errors
    ///
    /// Returns a structural [`SourceError`] without retaining response values.
    fn consume(&self, response: SourceResponse) -> Result<SourceBatch, SourceError>;
}

/// The pure response parser used by the TypeScript DICOMweb transport.
#[derive(Debug, Clone, Copy, Default)]
pub struct DicomwebSource;

impl DicomwebSource {
    /// Borrow one Part 10 overlay from an admitted single-instance WADO-RS body.
    /// The caller owns and charges the original response buffer. MIME provider
    /// scratch must fit in its remaining byte allowance while the body is live.
    ///
    /// # Errors
    /// Refuses an oversized response, incompatible MIME representation, unreadable
    /// File Meta, or contradictory explicit MIME transfer syntax.
    pub fn overlay_part10<'a>(
        &self,
        raw: &'a [u8],
        boundary: &str,
        encoded_max: usize,
        scratch_max: usize,
    ) -> Result<OverlayPart10<'a>, RemoteOverlayEnvelopeError> {
        if raw.len() > encoded_max {
            return Err(SourceError::SizeLimit.into());
        }
        let parts = parse_multipart_with_workspace(raw, boundary, Some(1), Some(scratch_max))?;
        let [part] = parts.as_slice() else {
            return Err(SourceError::InvalidMultipart.into());
        };
        if !normalized_media_type(&part.media_type)
            .is_some_and(|(base, _)| base == "application/dicom")
        {
            return Err(SourceError::InvalidPartMediaType { part: 0 }.into());
        }
        let bytes = raw
            .get(part.range.clone())
            .ok_or(SourceError::InvalidMultipart)?;
        let overlay = OverlayPart10::new(bytes)?;
        if let Some(syntax) = media_type_parameter(&part.media_type, "transfer-syntax")
            && syntax != overlay.transfer_syntax_uid()
        {
            return Err(RemoteOverlayEnvelopeError::TransferSyntax);
        }
        Ok(overlay)
    }

    /// Consume borrowed response bytes against explicit limits.
    ///
    /// # Errors
    ///
    /// Returns [`SourceError::UnsupportedRepresentation`] unless `kind` is
    /// [`SourceResponseKind::QidoJson`], [`SourceResponseKind::WadoUriPart10`]
    /// or [`SourceResponseKind::WadoRsInstances`].
    /// Returns [`SourceError::SizeLimit`] when the encoded body, decoded data
    /// sets, or part count exceed the supplied limits, and
    /// [`SourceError::InvalidPart10`] with the failing part index for
    /// structural Part 10 failures. A WADO-URI body is one Part 10 object,
    /// PS3.10 7.1, preamble and `DICM` included, so its failures name part 0.
    pub fn consume_borrowed(
        &self,
        raw: &[u8],
        kind: &SourceResponseKind,
        limits: &SourceResponseLimits,
    ) -> Result<SourceBatch, SourceError> {
        if raw.len() > limits.encoded_body_max {
            return Err(SourceError::SizeLimit);
        }
        match kind {
            SourceResponseKind::QidoJson => {
                parse_qido_json(raw, Some(limits.max_rows)).map(SourceBatch::Query)
            }
            SourceResponseKind::WadoUriPart10 => parse_part10_with_limits(
                raw,
                &ParseLimits {
                    decoded_dataset_max: limits.decoded_max,
                },
            )
            .map(|object| SourceBatch::Instances(vec![object]))
            .map_err(|error| match error {
                ParseError::SizeLimit => SourceError::SizeLimit,
                error => SourceError::InvalidPart10 { part: 0, error },
            }),
            SourceResponseKind::WadoRsInstances { boundary } => {
                let parts = parse_multipart(raw, boundary, Some(limits.max_parts))?;
                let mut instances = Vec::with_capacity(parts.len());
                for (index, part) in parts.iter().enumerate() {
                    if !media_type_is(&part.media_type, "application/dicom") {
                        return Err(SourceError::InvalidPartMediaType { part: index });
                    }
                    let bytes = raw
                        .get(part.range.clone())
                        .ok_or(SourceError::InvalidMultipart)?;
                    instances.push(
                        parse_part10_with_limits(
                            bytes,
                            &ParseLimits {
                                decoded_dataset_max: limits.decoded_max,
                            },
                        )
                        .map_err(|error| match error {
                            ParseError::SizeLimit => SourceError::SizeLimit,
                            error => SourceError::InvalidPart10 { part: index, error },
                        })?,
                    );
                }
                Ok(SourceBatch::Instances(instances))
            }
            _ => Err(SourceError::UnsupportedRepresentation),
        }
    }
}

impl SeriesSource for DicomwebSource {
    fn consume(&self, response: SourceResponse) -> Result<SourceBatch, SourceError> {
        match response.kind {
            SourceResponseKind::QidoJson => {
                parse_qido_json(&response.bytes, None).map(SourceBatch::Query)
            }
            SourceResponseKind::WadoUriPart10 => parse_part10(&response.bytes)
                .map(|object| SourceBatch::Instances(vec![object]))
                .map_err(|error| SourceError::InvalidPart10 { part: 0, error }),
            SourceResponseKind::WadoRsInstances { boundary } => {
                let parts = parse_multipart(&response.bytes, &boundary, None)?;
                let mut instances = Vec::with_capacity(parts.len());
                for (index, part) in parts.iter().enumerate() {
                    if !media_type_is(&part.media_type, "application/dicom") {
                        return Err(SourceError::InvalidPartMediaType { part: index });
                    }
                    let bytes = response
                        .bytes
                        .get(part.range.clone())
                        .ok_or(SourceError::InvalidMultipart)?;
                    instances.push(
                        parse_part10(bytes)
                            .map_err(|error| SourceError::InvalidPart10 { part: index, error })?,
                    );
                }
                Ok(SourceBatch::Instances(instances))
            }
            SourceResponseKind::WadoRsFrames {
                boundary,
                media_type,
            } => {
                let parts = parse_multipart(&response.bytes, &boundary, None)?;
                let mut frames = Vec::with_capacity(parts.len());
                for (index, part) in parts.into_iter().enumerate() {
                    if !media_type_is(&part.media_type, &media_type) {
                        return Err(SourceError::InvalidPartMediaType { part: index });
                    }
                    frames.push(EncodedFramePart {
                        media_type: part.media_type,
                        range: part.range,
                    });
                }
                Ok(SourceBatch::Frames(EncodedFrames {
                    bytes: response.bytes,
                    parts: frames,
                }))
            }
        }
    }
}

#[derive(Debug)]
struct MultipartPart {
    media_type: String,
    location: String,
    native_binary: bool,
    range: Range<usize>,
}

struct PartHeaders {
    media_type: String,
    location: String,
    native_binary: bool,
    content_length: Option<usize>,
}

/// Validate one native slide frame and borrow its raw pixel payload.
///
/// The location must identify the requested frame on the configured resource.
/// URI references resolve against the requested frame before comparison.
/// Both media levels must agree with the native syntax when they declare it.
pub fn native_slide_frame<'a>(
    bytes: &'a [u8],
    content_type: &str,
    location: &str,
    expected_size: usize,
) -> Result<&'a [u8], SourceError> {
    let payload = native_slide_part(bytes, content_type, location)?;
    if payload.len() != expected_size {
        return Err(SourceError::InvalidMultipart);
    }
    Ok(payload)
}

/// Borrow an ICC BulkData value from a native octet stream or one multipart part.
pub fn native_slide_profile<'a>(
    bytes: &'a [u8],
    content_type: &str,
    location: &str,
) -> Result<&'a [u8], SourceError> {
    if media_type_is(content_type, "application/octet-stream")
        || media_type_is(
            content_type,
            "application/octet-stream; transfer-syntax=1.2.840.10008.1.2.1",
        )
    {
        return Ok(bytes);
    }
    native_slide_part(bytes, content_type, location)
}

/// Resolve an ICC bulk location against its metadata resource within the
/// configured archive origin. Reject fragments and embedded credentials.
pub fn slide_profile_url(metadata: &str, location: &str) -> Result<String, SourceError> {
    let mut base = URI::try_from(metadata).map_err(|_| SourceError::InvalidMultipart)?;
    let reference = URIReference::try_from(location).map_err(|_| SourceError::InvalidMultipart)?;
    let mut served = base.resolve(&reference);
    base.normalize();
    served.normalize();
    if !matches!(base.scheme().as_str(), "http" | "https")
        || base.host().is_none()
        || !same_http_origin(&base, &served)
        || served.username().is_some()
        || served.password().is_some()
        || served.fragment().is_some()
    {
        return Err(SourceError::InvalidMultipart);
    }
    Ok(served.to_string())
}

fn native_slide_part<'a>(
    bytes: &'a [u8],
    content_type: &str,
    location: &str,
) -> Result<&'a [u8], SourceError> {
    const OCTETS: &str = "application/octet-stream";
    let (base, parameters) =
        normalized_media_type(content_type).ok_or(SourceError::InvalidMultipart)?;
    let mut has_boundary = false;
    let mut octets = false;
    let mut syntax = false;
    for (name, value) in &parameters {
        match name.as_str() {
            "boundary" if !has_boundary => has_boundary = true,
            "type" if !octets && value == OCTETS => octets = true,
            "transfer-syntax" if !syntax && value == crate::SLIDE_NATIVE_SYNTAX => syntax = true,
            _ => return Err(SourceError::UnsupportedRepresentation),
        }
    }
    if base != "multipart/related" || !octets {
        return Err(SourceError::UnsupportedRepresentation);
    }
    // MIME parameters are normalized above for comparison, but the boundary
    // is case-sensitive in the body.
    let boundary = media_type_parameter(content_type, "boundary")
        .filter(|_| has_boundary)
        .ok_or(SourceError::InvalidMultipartBoundary)?;
    let parts = parse_multipart_with_workspace(bytes, boundary, Some(1), Some(256 * 1024))?;
    let part = parts.first().ok_or(SourceError::InvalidMultipart)?;
    if !media_type_is(&part.media_type, OCTETS)
        && !media_type_is(
            &part.media_type,
            "application/octet-stream; transfer-syntax=1.2.840.10008.1.2.1",
        )
    {
        return Err(SourceError::InvalidPartMediaType { part: 0 });
    }
    let mut expected = URI::try_from(location).map_err(|_| SourceError::InvalidMultipart)?;
    let reference = URIReference::try_from(part.location.as_str())
        .map_err(|_| SourceError::InvalidMultipart)?;
    let mut served = expected.resolve(&reference);
    served.normalize();
    expected.normalize();
    if !same_frame_resource(&served, &expected) {
        return Err(SourceError::InvalidMultipart);
    }
    if !part.native_binary {
        return Err(SourceError::UnsupportedRepresentation);
    }
    bytes
        .get(part.range.clone())
        .ok_or(SourceError::InvalidMultipart)
}

fn same_frame_resource(left: &URI<'_>, right: &URI<'_>) -> bool {
    same_http_origin(left, right)
        && left.username() == right.username()
        && left.password() == right.password()
        && left.path() == right.path()
        && left.query() == right.query()
        && left.fragment() == right.fragment()
}

fn same_http_origin(left: &URI<'_>, right: &URI<'_>) -> bool {
    let port = |uri: &URI<'_>| {
        uri.port().or(match uri.scheme().as_str() {
            "http" => Some(80),
            "https" => Some(443),
            _ => None,
        })
    };
    left.scheme() == right.scheme() && left.host() == right.host() && port(left) == port(right)
}

fn parse_multipart(
    bytes: &[u8],
    boundary: &str,
    max_parts: Option<usize>,
) -> Result<Vec<MultipartPart>, SourceError> {
    parse_multipart_with_workspace(bytes, boundary, max_parts, None)
}

fn parse_multipart_with_workspace(
    bytes: &[u8],
    boundary: &str,
    max_parts: Option<usize>,
    scratch_max: Option<usize>,
) -> Result<Vec<MultipartPart>, SourceError> {
    if !valid_boundary(boundary) {
        return Err(SourceError::InvalidMultipartBoundary);
    }
    let marker = [b"--".as_slice(), boundary.as_bytes()].concat();
    if !bytes.starts_with(&marker) {
        return Err(SourceError::InvalidMultipart);
    }
    let mut cursor = marker.len();
    let mut parts = Vec::new();
    loop {
        if bytes.get(cursor..cursor + 2) == Some(b"--") {
            cursor += 2;
            if bytes
                .get(cursor..)
                .is_some_and(|tail| tail.is_empty() || tail == b"\r\n")
            {
                return if parts.is_empty() {
                    Err(SourceError::InvalidMultipart)
                } else {
                    Ok(parts)
                };
            }
            return Err(SourceError::InvalidMultipart);
        }
        if bytes.get(cursor..cursor + 2) != Some(b"\r\n") {
            return Err(SourceError::InvalidMultipart);
        }
        cursor += 2;
        let header_end =
            find_from(bytes, b"\r\n\r\n", cursor).ok_or(SourceError::InvalidMultipart)?;
        let header_bytes = bytes
            .get(cursor..header_end)
            .ok_or(SourceError::InvalidMultipart)?;
        if let Some(scratch_max) = scratch_max {
            if max_parts.is_some_and(|max| parts.len() >= max) {
                return Err(SourceError::SizeLimit);
            }
            // Bounds the header reference pairs, materialized MIME parameters,
            // their strings, and the single part's marker and range records.
            let workspace = header_bytes
                .len()
                .checked_mul(64)
                .and_then(|size| size.checked_add(1024))
                .ok_or(SourceError::SizeLimit)?;
            if workspace > scratch_max {
                return Err(SourceError::SizeLimit);
            }
        }
        let headers = parse_part_headers(header_bytes)?;
        let payload_start = header_end + 4;
        let delimiter = [b"\r\n--".as_slice(), boundary.as_bytes()].concat();
        let mut search = payload_start;
        let (payload_end, after_marker) = loop {
            let candidate =
                find_from(bytes, &delimiter, search).ok_or(SourceError::InvalidMultipart)?;
            let after = candidate + delimiter.len();
            let valid_suffix = matches!(bytes.get(after..after + 2), Some(b"\r\n" | b"--"));
            if valid_suffix {
                break (candidate, after);
            }
            search = candidate + 1;
        };
        if headers
            .content_length
            .is_some_and(|length| length != payload_end - payload_start)
        {
            return Err(SourceError::InvalidMultipart);
        }
        if max_parts.is_some_and(|max| parts.len() >= max) {
            return Err(SourceError::SizeLimit);
        }
        parts.push(MultipartPart {
            media_type: headers.media_type,
            location: headers.location,
            native_binary: headers.native_binary,
            range: payload_start..payload_end,
        });
        cursor = after_marker;
    }
}

fn find_from(haystack: &[u8], needle: &[u8], start: usize) -> Option<usize> {
    let tail = haystack.get(start..)?;
    tail.windows(needle.len())
        .position(|window| window == needle)
        .map(|position| start + position)
}

fn parse_part_headers(bytes: &[u8]) -> Result<PartHeaders, SourceError> {
    let text = std::str::from_utf8(bytes).map_err(|_| SourceError::InvalidMultipart)?;
    let headers = text
        .split("\r\n")
        .map(|line| {
            line.split_once(':')
                .map(|(name, value)| (name, value.trim()))
                .ok_or(SourceError::InvalidMultipart)
        })
        .collect::<Result<Vec<_>, _>>()?;
    let required = headers.get(..3).ok_or(SourceError::InvalidMultipart)?;
    let [content_type, content_location, length_or_encoding] = required else {
        return Err(SourceError::InvalidMultipart);
    };
    if !content_type.0.eq_ignore_ascii_case("content-type")
        || !content_location.0.eq_ignore_ascii_case("content-location")
        || !(length_or_encoding.0.eq_ignore_ascii_case("content-length")
            || length_or_encoding
                .0
                .eq_ignore_ascii_case("transfer-encoding"))
        || required.iter().any(|(_, value)| value.is_empty())
        || URIReference::try_from(content_location.1).is_err()
    {
        return Err(SourceError::InvalidMultipart);
    }
    for (index, (name, _value)) in headers.iter().enumerate() {
        if (index >= 3 && matches_required_header(name))
            || headers
                .iter()
                .take(index)
                .any(|(previous, _)| previous.eq_ignore_ascii_case(name))
        {
            return Err(SourceError::InvalidMultipart);
        }
    }
    let content_length = if length_or_encoding.0.eq_ignore_ascii_case("content-length") {
        if !length_or_encoding
            .1
            .bytes()
            .all(|byte| byte.is_ascii_digit())
        {
            return Err(SourceError::InvalidMultipart);
        }
        Some(
            length_or_encoding
                .1
                .parse::<usize>()
                .map_err(|_| SourceError::InvalidMultipart)?,
        )
    } else {
        None
    };
    Ok(PartHeaders {
        media_type: content_type.1.to_owned(),
        location: content_location.1.to_owned(),
        native_binary: (content_length.is_some()
            || length_or_encoding.1.eq_ignore_ascii_case("binary"))
            && !headers.iter().any(|(name, _)| {
                name.eq_ignore_ascii_case("content-encoding")
                    || name.eq_ignore_ascii_case("content-transfer-encoding")
            }),
        content_length,
    })
}

fn matches_required_header(name: &str) -> bool {
    [
        "content-type",
        "content-location",
        "content-length",
        "transfer-encoding",
    ]
    .iter()
    .any(|required| name.eq_ignore_ascii_case(required))
}

fn valid_boundary(boundary: &str) -> bool {
    let bytes = boundary.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 70
        && bytes.last() != Some(&b' ')
        && bytes.iter().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(
                    byte,
                    b'\''
                        | b'('
                        | b')'
                        | b'+'
                        | b'_'
                        | b','
                        | b'-'
                        | b'.'
                        | b'/'
                        | b':'
                        | b'='
                        | b'?'
                        | b' '
                )
        })
}

fn media_type_is(actual: &str, expected: &str) -> bool {
    normalized_media_type(actual) == normalized_media_type(expected)
}

fn normalized_media_type(media_type: &str) -> Option<(String, Vec<(String, String)>)> {
    let mut parts = media_type.split(';');
    let base = parts.next()?.trim().to_ascii_lowercase();
    if !base.contains('/') {
        return None;
    }
    let mut parameters = parts
        .map(|part| {
            let (name, value) = part.split_once('=')?;
            let name = name.trim().to_ascii_lowercase();
            let value = value.trim().trim_matches('"').to_ascii_lowercase();
            (!name.is_empty() && !value.is_empty()).then_some((name, value))
        })
        .collect::<Option<Vec<_>>>()?;
    parameters.sort();
    Some((base, parameters))
}

fn media_type_parameter<'a>(media_type: &'a str, requested: &str) -> Option<&'a str> {
    media_type.split(';').skip(1).find_map(|part| {
        let (name, value) = part.split_once('=')?;
        name.trim()
            .eq_ignore_ascii_case(requested)
            .then_some(value.trim().trim_matches('"'))
    })
}

pub(crate) fn parse_qido_json(
    bytes: &[u8],
    max_rows: Option<usize>,
) -> Result<Vec<MetadataSet>, SourceError> {
    let DuplicateCheckedValue(value) = match max_rows {
        None => serde_json::from_slice(bytes).map_err(|_| SourceError::InvalidJson)?,
        Some(max_rows) => {
            let limit_hit = Cell::new(false);
            let visitor = DuplicateCheckedVisitor {
                max_rows: Some(max_rows),
                limit_hit: Some(&limit_hit),
            };
            let mut deserializer = serde_json::Deserializer::from_slice(bytes);
            let value =
                serde::Deserializer::deserialize_any(&mut deserializer, visitor).map_err(|_| {
                    if limit_hit.get() {
                        SourceError::SizeLimit
                    } else {
                        SourceError::InvalidJson
                    }
                })?;
            deserializer.end().map_err(|_| SourceError::InvalidJson)?;
            value
        }
    };
    let rows = value.as_array().ok_or(SourceError::InvalidJsonRoot)?;
    rows.iter()
        .map(|row| {
            row.as_object()
                .ok_or(SourceError::InvalidJsonRoot)
                .and_then(parse_data_set)
        })
        .collect()
}

struct DuplicateCheckedValue(Value);

impl<'de> Deserialize<'de> for DuplicateCheckedValue {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_any(DuplicateCheckedVisitor {
            max_rows: None,
            limit_hit: None,
        })
    }
}

struct DuplicateCheckedVisitor<'a> {
    max_rows: Option<usize>,
    limit_hit: Option<&'a Cell<bool>>,
}

impl<'de> Visitor<'de> for DuplicateCheckedVisitor<'_> {
    type Value = DuplicateCheckedValue;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON value without duplicate object members")
    }

    fn visit_bool<E>(self, value: bool) -> Result<Self::Value, E> {
        Ok(DuplicateCheckedValue(Value::Bool(value)))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Self::Value, E> {
        Ok(DuplicateCheckedValue(Value::Number(value.into())))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Self::Value, E> {
        Ok(DuplicateCheckedValue(Value::Number(value.into())))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Self::Value, E>
    where
        E: de::Error,
    {
        Number::from_f64(value)
            .map(Value::Number)
            .map(DuplicateCheckedValue)
            .ok_or_else(|| E::custom("JSON number is not finite"))
    }

    fn visit_str<E>(self, value: &str) -> Result<Self::Value, E> {
        Ok(DuplicateCheckedValue(Value::String(value.to_owned())))
    }

    fn visit_string<E>(self, value: String) -> Result<Self::Value, E> {
        Ok(DuplicateCheckedValue(Value::String(value)))
    }

    fn visit_none<E>(self) -> Result<Self::Value, E> {
        Ok(DuplicateCheckedValue(Value::Null))
    }

    fn visit_unit<E>(self) -> Result<Self::Value, E> {
        Ok(DuplicateCheckedValue(Value::Null))
    }

    fn visit_seq<A>(self, mut sequence: A) -> Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut values = Vec::new();
        while let Some(DuplicateCheckedValue(value)) = sequence.next_element()? {
            if let Some(max_rows) = self.max_rows
                && values.len() >= max_rows
            {
                if let Some(limit_hit) = self.limit_hit {
                    limit_hit.set(true);
                }
                return Err(de::Error::custom("row limit exceeded"));
            }
            values.push(value);
        }
        Ok(DuplicateCheckedValue(Value::Array(values)))
    }

    fn visit_map<A>(self, mut entries: A) -> Result<Self::Value, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut object = Map::new();
        while let Some(key) = entries.next_key::<String>()? {
            if object.contains_key(&key) {
                return Err(de::Error::custom("duplicate JSON object member"));
            }
            let DuplicateCheckedValue(value) = entries.next_value()?;
            object.insert(key, value);
        }
        Ok(DuplicateCheckedValue(Value::Object(object)))
    }
}

fn parse_data_set(object: &Map<String, Value>) -> Result<MetadataSet, SourceError> {
    let mut data_set = MetadataSet::new();
    for (attribute, (key, value)) in object.iter().enumerate() {
        let tag = parse_attribute_tag(key).ok_or(SourceError::InvalidJsonTag { attribute })?;
        let element = parse_element(value, attribute)?;
        data_set
            .insert(tag, element)
            .map_err(|_| SourceError::InvalidJsonCarrier { attribute })?;
    }
    Ok(data_set)
}

fn parse_tag(value: &str) -> Option<Tag> {
    let bytes = value.as_bytes();
    if bytes.len() != 8
        || bytes
            .iter()
            .any(|byte| !byte.is_ascii_digit() && !(b'A'..=b'F').contains(byte))
    {
        return None;
    }
    let group = u16::from_str_radix(value.get(..4)?, 16).ok()?;
    let element = u16::from_str_radix(value.get(4..)?, 16).ok()?;
    Some(Tag(group, element))
}

fn parse_attribute_tag(value: &str) -> Option<Tag> {
    parse_tag(value).filter(|tag| tag.1 != 0)
}

fn parse_element(value: &Value, attribute: usize) -> Result<MetadataElement, SourceError> {
    let object = value
        .as_object()
        .ok_or(SourceError::InvalidJsonCarrier { attribute })?;
    if object.keys().any(|key| {
        !matches!(
            key.as_str(),
            "vr" | "Value" | "BulkDataURI" | "InlineBinary"
        )
    }) {
        return Err(SourceError::InvalidJsonCarrier { attribute });
    }
    let vr = object
        .get("vr")
        .and_then(Value::as_str)
        .and_then(|text| VR::from_str(text).ok())
        .ok_or(SourceError::InvalidJsonVr { attribute })?;
    let carriers = ["Value", "BulkDataURI", "InlineBinary"]
        .iter()
        .filter(|name| object.contains_key(**name))
        .count();
    if carriers > 1 {
        return Err(SourceError::InvalidJsonCarrier { attribute });
    }
    if let Some(uri) = object.get("BulkDataURI") {
        let uri = uri
            .as_str()
            .ok_or(SourceError::InvalidJsonCarrier { attribute })?;
        return MetadataElement::bulk_data_uri(vr, uri.to_owned())
            .map_err(|_| SourceError::InvalidJsonCarrier { attribute });
    }
    if let Some(encoded) = object.get("InlineBinary") {
        let encoded = encoded
            .as_str()
            .ok_or(SourceError::InvalidJsonCarrier { attribute })?;
        return MetadataElement::inline_binary(vr, encoded.to_owned())
            .map_err(|_| SourceError::InvalidJsonCarrier { attribute });
    }
    let Some(values) = object.get("Value") else {
        return Ok(MetadataElement::empty(vr));
    };
    let values = values
        .as_array()
        .filter(|values| !values.is_empty())
        .ok_or(SourceError::InvalidJsonValue { attribute })?;
    value_element(vr, values, attribute)
}

fn value_element(
    vr: VR,
    values: &[Value],
    attribute: usize,
) -> Result<MetadataElement, SourceError> {
    let empty_slots = values
        .iter()
        .enumerate()
        .filter_map(|(index, value)| value.is_null().then_some(index))
        .collect::<Vec<_>>();
    if !empty_slots.is_empty() {
        if vr == VR::SQ {
            return Err(SourceError::InvalidJsonValue { attribute });
        }
        let compact = values
            .iter()
            .filter(|value| !value.is_null())
            .cloned()
            .collect::<Vec<_>>();
        return value_element(vr, &compact, attribute)?
            .with_null_slots(values.len(), empty_slots)
            .map_err(|_| SourceError::InvalidJsonValue { attribute });
    }
    let invalid = || SourceError::InvalidJsonValue { attribute };
    let primitive = match vr {
        VR::PN => {
            let names = values
                .iter()
                .map(|value| {
                    let object = value.as_object().ok_or_else(invalid)?;
                    if object.keys().any(|key| {
                        !matches!(key.as_str(), "Alphabetic" | "Ideographic" | "Phonetic")
                    }) {
                        return Err(invalid());
                    }
                    Ok(PersonName::new(
                        optional_string(object, "Alphabetic", &invalid)?,
                        optional_string(object, "Ideographic", &invalid)?,
                        optional_string(object, "Phonetic", &invalid)?,
                    ))
                })
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(MetadataElement::person_names(names));
        }
        VR::SQ => {
            let items = values
                .iter()
                .map(|value| {
                    value
                        .as_object()
                        .ok_or_else(invalid)
                        .and_then(parse_data_set)
                })
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(MetadataElement::sequence(items));
        }
        VR::AT => PrimitiveValue::Tags(
            values
                .iter()
                .map(|value| value.as_str().and_then(parse_tag).ok_or_else(invalid))
                .collect::<Result<Vec<_>, _>>()?
                .into(),
        ),
        VR::SS => PrimitiveValue::I16(
            values
                .iter()
                .map(|value| {
                    value
                        .as_i64()
                        .and_then(|number| i16::try_from(number).ok())
                        .ok_or_else(invalid)
                })
                .collect::<Result<Vec<_>, _>>()?
                .into(),
        ),
        VR::SL => PrimitiveValue::I32(
            values
                .iter()
                .map(|value| {
                    value
                        .as_i64()
                        .and_then(|number| i32::try_from(number).ok())
                        .ok_or_else(invalid)
                })
                .collect::<Result<Vec<_>, _>>()?
                .into(),
        ),
        VR::SV => PrimitiveValue::I64(
            values
                .iter()
                .map(|value| parse_i64(value).ok_or_else(invalid))
                .collect::<Result<Vec<_>, _>>()?
                .into(),
        ),
        VR::US => PrimitiveValue::U16(
            values
                .iter()
                .map(|value| {
                    value
                        .as_u64()
                        .and_then(|number| u16::try_from(number).ok())
                        .ok_or_else(invalid)
                })
                .collect::<Result<Vec<_>, _>>()?
                .into(),
        ),
        VR::UL => PrimitiveValue::U32(
            values
                .iter()
                .map(|value| {
                    value
                        .as_u64()
                        .and_then(|number| u32::try_from(number).ok())
                        .ok_or_else(invalid)
                })
                .collect::<Result<Vec<_>, _>>()?
                .into(),
        ),
        VR::UV => PrimitiveValue::U64(
            values
                .iter()
                .map(|value| parse_u64(value).ok_or_else(invalid))
                .collect::<Result<Vec<_>, _>>()?
                .into(),
        ),
        VR::FL => PrimitiveValue::F32(
            values
                .iter()
                .map(|value| {
                    value
                        .as_number()
                        .and_then(|number| number.to_string().parse::<f32>().ok())
                        .filter(|number| number.is_finite())
                        .ok_or_else(invalid)
                })
                .collect::<Result<Vec<_>, _>>()?
                .into(),
        ),
        VR::FD => PrimitiveValue::F64(
            values
                .iter()
                .map(|value| {
                    value
                        .as_f64()
                        .filter(|number| number.is_finite())
                        .ok_or_else(invalid)
                })
                .collect::<Result<Vec<_>, _>>()?
                .into(),
        ),
        VR::OB | VR::OD | VR::OF | VR::OL | VR::OV | VR::OW | VR::UN => {
            return Err(invalid());
        }
        _ => PrimitiveValue::Strs(
            values
                .iter()
                .map(|value| match value {
                    Value::String(text) => Ok(text.clone()),
                    Value::Number(number) if matches!(vr, VR::DS | VR::IS) => {
                        Ok(number.to_string())
                    }
                    _ => Err(invalid()),
                })
                .collect::<Result<Vec<_>, _>>()?
                .into(),
        ),
    };
    Ok(MetadataElement::from_primitive(vr, &primitive))
}

fn parse_i64(value: &Value) -> Option<i64> {
    value
        .as_i64()
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
}

fn parse_u64(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
}

fn optional_string(
    object: &Map<String, Value>,
    key: &str,
    invalid: &impl Fn() -> SourceError,
) -> Result<Option<String>, SourceError> {
    object
        .get(key)
        .map(|value| value.as_str().map(str::to_owned).ok_or_else(invalid))
        .transpose()
}
