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

/// Build the command's draft and one evidence record for the same source.
pub(crate) fn repair_input<'source, T: crate::language_vetting::VettedItem>(
    source: &'source str,
    items: &[String],
) -> (
    crate::source_edit::SourceBoundEdit<'source, ()>,
    crate::language_vetting::Vettings<T>,
) {
    let digest = crate::language_vetting::SourceDigest::of(source);
    let record = format!(
        "{{\"type\":\"{}\",\"source\":\"{digest}\",\"items\":[{}]}}",
        T::FORMAT,
        items.join(",")
    );
    let vettings = crate::language_vetting::Vettings::read(&record).expect("evidence record");
    let parser = talkbank_parser::TreeSitterParser::new().expect("grammar loads");
    let parse = crate::parse::parse_strict(&parser, source).expect("error-free fixture");
    let edit = crate::source_edit::SourceBoundEdit::open(source, (), parse)
        .expect("the fixture reproduces");
    (edit, vettings)
}

/// Run the actual source-bound repair, returning its outcome and edited text.
pub(crate) fn run_repair<R: crate::vetted_repair::VettedRepair>(
    repair: &R,
    source: &str,
    items: &[String],
) -> (
    crate::vetted_repair::RepairOutcome<R::Changed, R::Left>,
    String,
) {
    let (edit, vettings) = repair_input::<R::Item>(source, items);
    let bound = edit.bind(&vettings).expect("evidence for these bytes");
    let (edit, outcome) = crate::vetted_repair::run_vetted_repair(repair, bound)
        .expect("declared languages")
        .into_parts();
    let finished = edit.finish().expect("admitted repair");
    (outcome, finished.text().to_owned())
}

/// A language precode fixture shared by the writer and the source preflight.
pub(crate) const REDUNDANT_PRECODE_SOURCE: &str = "@UTF8\n@Begin\n@Languages:\tspa, eng\n\
    @Participants:\tCHI Target_Child\n@ID:\tspa|test|CHI|||||Target_Child|||\n\
    *CHI:\t[- spa] quiero el perro grande .\n\
    *CHI:\t[- spa] I want the big dog .\n\
    *CHI:\t[- spa] no .\n\
    *CHI:\t[- spa] dame la pelota roja .\n\
    *CHI:\t[- eng] I want the ball .\n\
    *CHI:\tsin marca .\n@End\n";
