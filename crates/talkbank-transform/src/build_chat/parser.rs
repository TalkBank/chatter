use talkbank_model::ChatParser;
use talkbank_model::{DeclaredLanguagesRef, ErrorCollector, FragmentSemanticContext, ParseOutcome};
use talkbank_parser::TreeSitterParser;

use super::{BuildChatError, TranscriptDescription};

/// The parser, media header and semantic context for one build.
pub(super) struct BuildChatContext<'a> {
    description: &'a TranscriptDescription,
    parser: TreeSitterParser,
    semantics: FragmentSemanticContext,
    media_header: Option<talkbank_model::model::MediaHeader>,
}

impl<'a> BuildChatContext<'a> {
    /// Create the parser, write the media header and capture options once.
    ///
    /// The description's languages, participants and corpora need no check
    /// here: their types already hold at least one language, at least one
    /// participant and a nonblank corpus for each.
    pub(super) fn new(desc: &'a TranscriptDescription) -> Result<Self, BuildChatError> {
        let parser = TreeSitterParser::new()
            .map_err(|e| BuildChatError::Build(format!("Failed to create parser: {e}")))?;

        Ok(Self {
            media_header: desc.media.as_ref().map(super::MediaDescription::header),
            description: desc,
            parser,
            semantics: FragmentSemanticContext::from_flags(
                desc.options.iter().flat_map(|options| options.iter()),
            ),
        })
    }

    pub(super) fn description(&self) -> &'a TranscriptDescription {
        self.description
    }

    /// Media values admitted once from this description, never reparsed at output.
    pub(super) fn media_header(&self) -> Option<&talkbank_model::model::MediaHeader> {
        self.media_header.as_ref()
    }

    /// Parse only through this description's declared semantic context.
    ///
    /// # Errors
    /// The parser's diagnostics, when the fragment admission refused it.
    pub(super) fn parse_utterance(
        &self,
        input: &str,
    ) -> Result<talkbank_model::model::Utterance, Vec<talkbank_model::ParseError>> {
        let errors = ErrorCollector::new();
        match self
            .parser
            .parse_utterance_with_context(input, 0, &self.semantics, &errors)
        {
            // The fragment admission refuses an utterance whose parse
            // reported an error, so a parsed one is clean.
            ParseOutcome::Parsed(utterance) => Ok(utterance),
            ParseOutcome::Rejected => Err(errors.into_vec()),
        }
    }

    /// Interpret a typed main tier in this description's `@Options`
    /// context, as the fragment parser interprets one it reads: inside CA a
    /// parenthesized omission is normalized, outside CA it is refused with
    /// its location.
    pub(super) fn interpret(
        &self,
        main: talkbank_model::model::MainTier,
    ) -> Result<talkbank_model::model::MainTier, talkbank_model::Location> {
        self.semantics.interpret_main_tier(main)
    }

    /// The description's own language declaration, primary first. Every
    /// language question the builder asks (the header, the `@ID` language,
    /// a stated precode's role) is asked of this one value.
    pub(super) fn declaration(&self) -> DeclaredLanguagesRef<'a> {
        DeclaredLanguagesRef::from_non_empty(&self.description.langs)
    }
}
