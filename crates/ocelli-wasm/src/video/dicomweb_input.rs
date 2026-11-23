//! The owned kind2 DICOMweb input adapter, F-241.
//!
//! One owned envelope carries a four-word header, a bounded UTF-8 JSON
//! context, and the complete raw DICOMweb response body. The envelope is
//! validated with checked arithmetic before anything is sliced, the body is
//! borrowed in place, and the validated context becomes the existing
//! [`VideoInstanceRequest`] of the accepted composer. Every fault maps to
//! the static Instance refusal 20, except a preparation refusal, which
//! keeps the existing native classes through [`instance_refusal`].
//!
//! The context JSON schema, documented here for the later TypeScript
//! sender: `representation` is exactly the string `uri` or `rs`, `expected`
//! is an object with exactly the string fields `study_uid`, `series_uid`
//! and `instance_uid`, and `boundary` is a string required for `rs` and
//! forbidden, even as an explicit null, for `uri`. Unknown, missing and
//! duplicate fields refuse. Because the derived reader admits three
//! additional JSON forms the schema forbids, a bounded
//! `serde_json::Value` shape check precedes the typed read of the raw
//! bytes and drops before it. No request or instance value is ever echoed
//! into a sentence.

use serde::Deserialize;

use super::{VideoRefusal, instance_refusal};
use ocelli_dicom::{
    ExpectedInstanceIdentity, PreparedVideoInstance, VIDEO_INSTANCE_LIMITS, VideoComposeError,
    VideoInstanceRequest, VideoResponseRepresentation, compose_video_instance,
};

/// The envelope's magic word, the ASCII bytes `DWR1` little endian.
pub const ENVELOPE_MAGIC: u32 = 0x3152_5744;
/// The envelope's version, refused unless exactly one.
pub const ENVELOPE_VERSION: u32 = 1;
/// The envelope header's length, four little-endian u32 words.
pub const ENVELOPE_HEADER_BYTES: usize = 16;
/// The context's own bound, in bytes.
pub const CONTEXT_MAX_BYTES: usize = 1024;
/// The response body's own bound, the approved 32 MiB encoded cap.
pub const BODY_MAX_BYTES: usize = 33_554_432;
/// The whole envelope's bound, header plus context plus body.
pub const ENVELOPE_MAX_BYTES: usize = 33_555_472;

const ENVELOPE_SHORT: &str = "the owned DICOMweb envelope is shorter than its 16-byte header";
const ENVELOPE_MAGIC_SENTENCE: &str =
    "the owned DICOMweb envelope does not carry the owned envelope magic";
const ENVELOPE_VERSION_SENTENCE: &str = "the owned DICOMweb envelope version is not 1";
const ENVELOPE_TRUNCATED: &str = "the owned DICOMweb envelope is shorter than its header declares";
const ENVELOPE_TRAILING: &str = "the owned DICOMweb envelope carries trailing bytes after the body";
const CONTEXT_BOUND: &str = "the owned DICOMweb envelope context exceeds 1024 bytes";
const BODY_BOUND: &str = "the owned DICOMweb envelope body exceeds 33554432 bytes";
const CONTEXT_SCHEMA: &str = "the owned DICOMweb context is not the owned context schema";
const RS_BOUNDARY_MISSING: &str = "the owned DICOMweb context is missing its rs boundary";
const URI_BOUNDARY: &str =
    "the owned DICOMweb context carries a boundary on the uri representation";

/// The envelope context's representation, exactly `uri` or `rs`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum EnvelopeRepresentation {
    /// A WADO-URI Part 10 response.
    Uri,
    /// A WADO-RS single-instance multipart response.
    Rs,
}

/// The envelope context's expected identity, exactly the three string
/// fields and nothing else.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct EnvelopeExpected {
    /// The requested StudyInstanceUID.
    study_uid: String,
    /// The requested SeriesInstanceUID.
    series_uid: String,
    /// The requested SOPInstanceUID.
    instance_uid: String,
}

/// The envelope context's boundary, which is either absent or a string. An
/// explicit JSON null refuses here, so the `uri` representation cannot
/// carry one in any form and the `rs` representation's requirement is a
/// real string.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum EnvelopeBoundary {
    /// The field is absent, the only form the `uri` representation accepts.
    #[default]
    Absent,
    /// The field is a string, which the `rs` representation requires.
    Present(String),
}

impl<'de> Deserialize<'de> for EnvelopeBoundary {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct BoundaryVisitor;
        impl serde::de::Visitor<'_> for BoundaryVisitor {
            type Value = EnvelopeBoundary;
            fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
                formatter.write_str("a boundary string")
            }
            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: serde::de::Error,
            {
                Ok(EnvelopeBoundary::Present(value.to_owned()))
            }
        }
        deserializer.deserialize_str(BoundaryVisitor)
    }
}

/// The owned envelope's context, the exact schema and nothing else. The
/// derived reader refuses unknown fields, refuses a duplicated field by
/// name, and refuses a JSON null where a string is required, so the
/// post-check below only decides the representation's own pairing.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
struct EnvelopeContext {
    /// Which representation the body is.
    representation: EnvelopeRepresentation,
    /// The requested identity triple.
    expected: EnvelopeExpected,
    /// The multipart boundary, present only for `rs`.
    #[serde(default)]
    boundary: EnvelopeBoundary,
}

/// Prepare one owned kind2 envelope into a prepared video instance through
/// the accepted composer, which owns the MIME, identity, File Meta, part
/// transfer-syntax and limit rules and runs one
/// `prepare_parsed_video_instance`. The body is borrowed in place, never
/// copied out of the owned vector merely to remove its MIME header, and
/// the context temporaries release on every path.
///
/// # Errors
///
/// [`VideoRefusal::Instance`] with a static sentence for every envelope,
/// schema, framing, identity and limit fault, and the existing native
/// classes through [`instance_refusal`] for a preparation refusal, so a
/// valid still image keeps its NotVideo refusal and the colour policy
/// keeps its own.
pub fn prepare_dicomweb(bytes: &[u8]) -> Result<PreparedVideoInstance, VideoRefusal> {
    let (request, body) = split_envelope(bytes)?;
    match compose_video_instance(body, &request, &VIDEO_INSTANCE_LIMITS) {
        Ok(prepared) => Ok(prepared),
        Err(VideoComposeError::Prepare(error)) => Err(instance_refusal(&error)),
        Err(error) => Err(VideoRefusal::Instance(error.to_string())),
    }
}

/// Validate one owned envelope and split it into its request and its
/// borrowed body. The header's four words are read with typed byte-window
/// reads, the bounds and the exact total are checked with checked
/// arithmetic before anything is sliced, and the body range borrows the
/// owned bytes in place.
///
/// # Errors
///
/// [`VideoRefusal::Instance`] with a static sentence for each fault class.
fn split_envelope(bytes: &[u8]) -> Result<(VideoInstanceRequest, &[u8]), VideoRefusal> {
    let instance = |sentence: &'static str| VideoRefusal::Instance(sentence.to_owned());
    if bytes.len() < ENVELOPE_HEADER_BYTES {
        return Err(instance(ENVELOPE_SHORT));
    }
    let word = |offset: usize| {
        bytes
            .get(offset..offset + 4)
            .and_then(|window| <[u8; 4]>::try_from(window).ok())
            .map(u32::from_le_bytes)
    };
    if word(0) != Some(ENVELOPE_MAGIC) {
        return Err(instance(ENVELOPE_MAGIC_SENTENCE));
    }
    if word(4) != Some(ENVELOPE_VERSION) {
        return Err(instance(ENVELOPE_VERSION_SENTENCE));
    }
    let Some(context_len) = word(8).and_then(|value| usize::try_from(value).ok()) else {
        return Err(instance(CONTEXT_BOUND));
    };
    let Some(body_len) = word(12).and_then(|value| usize::try_from(value).ok()) else {
        return Err(instance(BODY_BOUND));
    };
    if context_len > CONTEXT_MAX_BYTES {
        return Err(instance(CONTEXT_BOUND));
    }
    if body_len > BODY_MAX_BYTES {
        return Err(instance(BODY_BOUND));
    }
    let Some(context_end) = ENVELOPE_HEADER_BYTES.checked_add(context_len) else {
        return Err(instance(CONTEXT_BOUND));
    };
    let Some(total) = context_end.checked_add(body_len) else {
        return Err(instance(BODY_BOUND));
    };
    if total > ENVELOPE_MAX_BYTES {
        return Err(instance(BODY_BOUND));
    }
    if total > bytes.len() {
        return Err(instance(ENVELOPE_TRUNCATED));
    }
    if total < bytes.len() {
        return Err(instance(ENVELOPE_TRAILING));
    }
    let context = bytes
        .get(ENVELOPE_HEADER_BYTES..context_end)
        .ok_or_else(|| instance(CONTEXT_SCHEMA))?;
    let body = bytes
        .get(context_end..total)
        .ok_or_else(|| instance(ENVELOPE_TRAILING))?;
    // A bounded temporary shape check on the raw context bytes: the
    // derived reader admits three JSON forms the schema forbids, an
    // externally tagged representation object such as `{"uri":null}`,
    // a positional expected array, and a whole-context array. The
    // `serde_json::Value` answers shape only, never becomes the request,
    // and drops here; the authoritative read is the typed
    // `serde_json::from_slice` below on the same raw bytes, which alone
    // owns the duplicate-key and unknown-field refusals a `Value` would
    // erase.
    let shape: serde_json::Value =
        serde_json::from_slice(context).map_err(|_| instance(CONTEXT_SCHEMA))?;
    let shaped = shape.is_object()
        && shape
            .get("representation")
            .is_some_and(serde_json::Value::is_string)
        && shape
            .get("expected")
            .is_some_and(serde_json::Value::is_object);
    if !shaped {
        return Err(instance(CONTEXT_SCHEMA));
    }
    drop(shape);
    let parsed: EnvelopeContext =
        serde_json::from_slice(context).map_err(|_| instance(CONTEXT_SCHEMA))?;
    let representation = match parsed.representation {
        EnvelopeRepresentation::Uri => {
            if parsed.boundary != EnvelopeBoundary::Absent {
                return Err(instance(URI_BOUNDARY));
            }
            VideoResponseRepresentation::WadoUri
        }
        EnvelopeRepresentation::Rs => {
            let boundary = match parsed.boundary {
                EnvelopeBoundary::Present(boundary) => boundary,
                EnvelopeBoundary::Absent => return Err(instance(RS_BOUNDARY_MISSING)),
            };
            VideoResponseRepresentation::WadoRs { boundary }
        }
    };
    let expected = ExpectedInstanceIdentity {
        study_uid: parsed.expected.study_uid,
        series_uid: parsed.expected.series_uid,
        instance_uid: parsed.expected.instance_uid,
    };
    Ok((
        VideoInstanceRequest {
            representation,
            expected,
        },
        body,
    ))
}
