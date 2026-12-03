//! Helpers shared by the unit tests of the in-place language transforms.

use talkbank_model::model::LanguageCode;

/// Parse authored bytes that must be error-free into an editable model.
pub(crate) fn parse(source: &str) -> talkbank_model::ChatFileEdit {
    let parser = talkbank_parser::TreeSitterParser::new().expect("grammar loads");
    crate::parse::parse_strict(&parser, source)
        .expect("error-free fixture")
        .into_editable()
}

/// The edited model's lines, observed: a repair claims no validity, and the
/// command writes it through a source-bound edit.
pub(crate) fn render(file: &talkbank_model::ChatFileEdit) -> String {
    file.document().unvalidated_text().into_unvalidated_string()
}

/// A language code the test names.
pub(crate) fn code(s: &str) -> LanguageCode {
    LanguageCode::new(s).expect("valid code")
}
