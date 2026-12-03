//! Typed model for the `@Media` header.
//!
//! CHAT format:
//! `@Media:\tfilename, media_type[, status]`
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Media_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Working_with_Media>

use super::{KnownMediaStatus, MediaStatus, MediaType, WriteChat, codes::MediaFilename};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use talkbank_derive::{SemanticEq, SpanShift};

/// Parsed payload of one `@Media` header line.
///
/// `filename` and `media_type` are required by CHAT. `status` is optional and
/// used by some corpora to mark missing or not-yet-linked assets.
#[derive(
    Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, SemanticEq, SpanShift,
)]
pub struct MediaHeader {
    /// Media basename without extension.
    pub filename: MediaFilename,

    /// Capture modality token (`audio` or `video`).
    pub media_type: MediaType,

    /// Optional availability status (`missing`, `unlinked`, `notrans`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<MediaStatus>,
}

impl MediaHeader {
    /// Builds an `@Media` payload with required fields.
    ///
    /// Takes a [`MediaFilename`] rather than anything string-like, so the
    /// only way to reach this constructor is through
    /// [`MediaFilename::parse`], which is where the "can this be written to a
    /// `@Media` line and read back" question is answered.
    #[must_use]
    pub const fn new(filename: MediaFilename, media_type: MediaType) -> Self {
        Self {
            filename,
            media_type,
            status: None,
        }
    }

    /// The same header naming `filename`: media type and status unchanged.
    #[must_use]
    pub fn with_filename(&self, filename: MediaFilename) -> Self {
        Self {
            filename,
            ..self.clone()
        }
    }

    /// Sets optional media-link status metadata.
    #[must_use]
    pub fn with_status(mut self, status: MediaStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// What this header claims about whether a recording EXISTS.
    ///
    /// The answer is a function of the status alone: the type is `audio` or
    /// `video` (`missing` is a status, never a type, E535), and the status
    /// that matters is not the one the shape suggests. `unlinked` and
    /// `notrans` sit in the same `Option<MediaStatus>` slot as `missing` and
    /// mean the OPPOSITE, that the recording is there.
    ///
    /// It was documented on [`MediaStatus`] in prose and derived nowhere, so
    /// every consumer re-decided it. Two independent ones wrote
    /// `status.is_some()` and thereby told operators that a transcript awaiting
    /// forced alignment had declared its media absent, on the exact command
    /// that exists to align it.
    #[must_use]
    pub const fn declared_recording(&self) -> DeclaredRecording {
        // Exhaustive on purpose: a status added to CHAT has to be classified
        // here, where the meaning is documented, rather than falling into a
        // catch-all in whichever crate happens to read it next.
        match &self.status {
            Some(MediaStatus::Known(KnownMediaStatus::Missing)) => DeclaredRecording::Absent,
            Some(
                MediaStatus::Known(KnownMediaStatus::Unlinked | KnownMediaStatus::Notrans)
                | MediaStatus::Unsupported(_),
            )
            | None => DeclaredRecording::Expected,
        }
    }
}

/// What an `@Media` header claims about the recording's existence.
///
/// Two variants because two is what the question has, and the finer states
/// (linked, unlinked, untranscribed) remain on [`MediaStatus`] for anyone who
/// needs them. Deliberately NOT a `bool`: `is_missing()` reads as a property of
/// the header, and the fact wanted is a claim about a file somewhere else.
///
/// A claim, never a measurement. Measured over one 106k-file corpus, no
/// transcript declaring `missing` had a recording on disk, but that is an
/// observation about today's data and not a licence to skip looking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DeclaredRecording {
    /// `@Media: name, missing`, or a `missing` status. The transcript says the
    /// recording is gone or was never captured.
    Absent,
    /// Everything else, including `unlinked` and `notrans`, both of which
    /// assert that the recording EXISTS.
    Expected,
}

impl WriteChat for MediaHeader {
    /// Serializes canonical `@Media` text, including optional status.
    fn write_chat<W: crate::model::ChatWriter>(&self, w: &mut W) -> Result<(), W::Error> {
        {
            crate::model::HeaderPrefix::from(crate::model::StructuredKind::Media).write_start(w)?;
            crate::model::WriteChat::write_chat(&self.filename, w)?;
            w.write_str(", ")?;
            crate::model::WriteChat::write_chat(&self.media_type.as_str(), w)
        }?;

        if let Some(ref status) = self.status {
            {
                w.write_str(", ")?;
                crate::model::WriteChat::write_chat(&status.as_str(), w)
            }?;
        }

        Ok(())
    }
}

impl std::fmt::Display for MediaHeader {
    /// Formats the media header in canonical CHAT text form.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.write_chat(f)
    }
}

#[cfg(test)]
mod declared_recording_tests {
    use super::*;
    use crate::model::KnownMediaType;
    use crate::model::header::codes::MediaFilename;

    fn header(
        media_type: MediaType,
        status: Option<MediaStatus>,
    ) -> Result<MediaHeader, Box<dyn std::error::Error>> {
        let filename = MediaFilename::parse("sample")
            .map_err(|error| format!("a bare stem is a valid filename: {error:?}"))?;
        let header = MediaHeader::new(filename, media_type);
        Ok(match status {
            Some(status) => header.with_status(status),
            None => header,
        })
    }

    /// Guards: An audio declaration without status expects an existing recording.
    /// Kind: policy
    /// Not a type: `DeclaredRecording` is a closed interpretation of `MediaType` and optional
    ///   `MediaStatus`. The absence-of-status policy must keep audio eligible for alignment.
    /// State: none
    /// Concurrency: none
    #[test]
    fn a_plain_declaration_expects_a_recording() -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(
            header(MediaType::Known(KnownMediaType::Audio), None)?.declared_recording(),
            DeclaredRecording::Expected
        );
        Ok(())
    }

    /// Guards: Unlinked and notrans status both preserve expected media availability.
    /// Kind: policy
    /// Not a type: `DeclaredRecording` is a closed interpretation of `MediaType` and optional
    ///   `MediaStatus`. These two status values mean pending alignment or transcription while
    ///   retaining recording existence.
    /// State: none
    /// Concurrency: none
    #[test]
    fn unlinked_and_notrans_expect_a_recording() -> Result<(), Box<dyn std::error::Error>> {
        // The distinction this method exists for. Both sit in the same
        // `Option<MediaStatus>` slot as `missing` and mean the opposite: the
        // recording is there, it just has no bullets (or no transcription) yet.
        // Two downstream consumers independently wrote `status.is_some()` and
        // so reported a transcript awaiting forced alignment as having declared
        // its media absent, on the very command that exists to align it.
        for status in [
            MediaStatus::Known(KnownMediaStatus::Unlinked),
            MediaStatus::Known(KnownMediaStatus::Notrans),
        ] {
            assert_eq!(
                header(
                    MediaType::Known(KnownMediaType::Audio),
                    Some(status.clone())
                )?
                .declared_recording(),
                DeclaredRecording::Expected,
                "{status:?} asserts the recording exists"
            );
        }
        Ok(())
    }

    /// Guards: An explicit `missing` status declares recording absence.
    /// Kind: policy
    /// Not a type: `DeclaredRecording` is a closed interpretation of the optional
    ///   `MediaStatus`. The one missing encoding, a status after the type, must map to the absent
    ///   outcome (`missing` is not a type: E535).
    /// State: none
    /// Concurrency: none
    #[test]
    fn only_missing_declares_a_recording_absent() -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(
            header(
                MediaType::Known(KnownMediaType::Audio),
                Some(MediaStatus::Known(KnownMediaStatus::Missing))
            )?
            .declared_recording(),
            DeclaredRecording::Absent
        );
        Ok(())
    }

    /// Guards: An unknown nonblank media status preserves expected recording availability.
    /// Kind: policy
    /// Not a type: `DeclaredRecording` is a closed interpretation of `MediaType` and optional
    ///   `MediaStatus`. The wat recovery token must remain a validation issue without suppressing
    ///   media work.
    /// State: none
    /// Concurrency: none
    #[test]
    fn an_unrecognised_status_still_expects_a_recording() -> Result<(), Box<dyn std::error::Error>>
    {
        // An unsupported token is a validation problem, and validation reports
        // it. It is not a reason to conclude the recording is gone, which would
        // make a typo suppress alignment.
        assert_eq!(
            header(
                MediaType::Known(KnownMediaType::Audio),
                Some(MediaStatus::try_new("wat").map_err(|error| format!("nonblank: {error:?}"))?)
            )?
            .declared_recording(),
            DeclaredRecording::Expected
        );
        Ok(())
    }
}
