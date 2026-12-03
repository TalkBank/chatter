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

/// A main-tier line the test names.
pub(crate) fn line(n: usize) -> crate::language_vetting::MainTierLine {
    serde_json::from_value(serde_json::json!(n)).expect("a positive line")
}

/// Run `repair` over `source`, bound to one evidence record of `kind` (its
/// `type`) holding `items` (JSON objects) for exactly these bytes, through
/// the same source-bound edit the command uses. Returns the outcome and the
/// edited model's text.
pub(crate) fn run_repair<R: crate::vetted_repair::VettedRepair>(
    repair: &R,
    source: &str,
    kind: &str,
    items: &[String],
) -> (
    crate::vetted_repair::RepairOutcome<R::Changed, R::Left>,
    String,
) {
    let digest = crate::language_vetting::SourceDigest::of(source);
    let record = format!(
        "{{\"type\":\"{kind}\",\"source\":\"{digest}\",\"items\":[{}]}}",
        items.join(",")
    );
    let vettings =
        crate::language_vetting::Vettings::<R::Item>::read(&record).expect("evidence record");
    let parser = talkbank_parser::TreeSitterParser::new().expect("grammar loads");
    let parse = crate::parse::parse_strict(&parser, source).expect("error-free fixture");
    let mut edit = crate::source_edit::SourceBoundEdit::open(source, (), parse)
        .expect("the fixture reproduces");
    let bound = edit.bind(&vettings).expect("evidence for these bytes");
    let outcome =
        crate::vetted_repair::run_vetted_repair(repair, bound).expect("declared languages");
    let text = render(edit.model_mut());
    (outcome, text)
}
