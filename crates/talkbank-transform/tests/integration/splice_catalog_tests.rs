//! Tests for `talkbank_transform::splice::catalog`.
//!
//! Every fixture here is either verbatim from a committed specification
//! example under `spec/rules/`, or a minimal inline literal in the style already used by
//! `crates/talkbank-transform/src/splice/admit.rs`'s own tests (never a new
//! ad hoc `.cha` file on disk, per the root `AGENTS.md` danger rule 9).
//! Each test asserts the actual spliced BYTES via [`apply_edits`], not just
//! that a fix exists, since the whole point of this catalog is that a
//! plausible-looking edit can still corrupt content (see the module docs on
//! `catalog.rs` for two cases exactly like that in the LSP source this
//! catalog was ported from).

use talkbank_parser::TreeSitterParser;

use talkbank_model::model::TranscriptName;
use talkbank_transform::splice::{
    BatchSafety, CatalogResolution, EditTarget, FixDiagnosis, FixKind, apply_edits,
};

/// Retain one source/model/finding owner. Each case selects its actual finding
/// once; an existence preflight would repeat that same diagnostic traversal.
fn diagnose(source: &str) -> Result<FixDiagnosis<'_>, String> {
    let parser = TreeSitterParser::new().map_err(|error| format!("parser init failed: {error}"))?;
    Ok(FixDiagnosis::observe(
        &parser,
        source,
        talkbank_model::validation::ReportCoverage::new(
            talkbank_model::RuleSelection::new(),
            talkbank_model::validation::AlignmentValidation::IncludeTierAlignment,
        ),
        TranscriptName::Anonymous,
    ))
}

/// E241 is the mechanical case the whole first consumer rests on.
/// Guards: E241 offers a mechanical replacement of the actual xx span.
/// Kind: policy
/// Not a type: FixDiagnosis owns exact source bytes, the parsed model and completed findings.
///   Finding-bound catalog resolution keeps a proposal associated with that observation, and closed
///   fix kinds carry mechanical semantic or alternative policy. Cases select their actual finding
///   once without a duplicate existence preflight. The supplied I said xx today source must issue
///   one replacement of exactly xx and splice to xxx without changing context.
/// State: none
/// Concurrency: none
#[test]
fn e241_yields_a_mechanical_xxx_replacement() -> Result<(), String> {
    let source = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n\
                  @ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\tI said xx today .\n@End";
    let diagnosis = diagnose(source)?;
    let finding = diagnosis
        .findings()
        .find(|error| error.code.as_str() == "E241")
        .ok_or("actual finding absent")?;
    let fix = finding
        .catalog()
        .into_offer()
        .ok_or("no catalog entry for E241")?;
    assert_eq!(fix.safety(), BatchSafety::Mechanical);
    match fix.into_kind() {
        FixKind::Mechanical(edits) | FixKind::Semantic(edits) => {
            assert_eq!(edits.len(), 1);
            match edits[0].target() {
                EditTarget::Replace(span) => assert_eq!(&source[span.to_range()], "xx"),
                EditTarget::InsertAt(_) => return Err("E241 must replace, not insert".to_string()),
            }
            let out = apply_edits(source, &edits).map_err(|error| error.to_string())?;
            assert!(out.contains("I said xxx today ."), "got {out:?}");
        }
        FixKind::Alternatives(_) => return Err("E241 must not be ambiguous".to_string()),
    }
    Ok(())
}

/// A missing terminator has three valid answers, so it must never be
/// batch-applied to a corpus. This is E305 (`MissingTerminator`), not E301:
/// the seed source's `"E301" | "E305"` match arm was verified against a
/// real parse of this exact source to be wrong for E301 (see `catalog.rs`
/// module docs); E301 actually means "empty speaker code" and never fires
/// here at all.
/// Guards: Missing termination remains an explicit three-way linguistic choice.
/// Kind: policy
/// Not a type: FixDiagnosis owns exact source bytes, the parsed model and completed findings.
///   Finding-bound catalog resolution keeps a proposal associated with that observation, and closed
///   fix kinds carry mechanical semantic or alternative policy. Cases select their actual finding
///   once without a duplicate existence preflight. The supplied unterminated hi must offer period
///   question and exclamation alternatives with Ambiguous safety.
/// State: none
/// Concurrency: none
#[test]
fn missing_terminator_is_ambiguous_and_offers_every_alternative() -> Result<(), String> {
    let source = "@UTF8\n@Begin\n*CHI:\thi\n@End\n";
    let diagnosis = diagnose(source)?;
    let finding = diagnosis
        .findings()
        .find(|error| error.code.as_str() == "E305")
        .ok_or("actual finding absent")?;
    let fix = finding
        .catalog()
        .into_offer()
        .ok_or("no catalog entry for E305")?;
    assert_eq!(fix.safety(), BatchSafety::Ambiguous);
    match fix.into_kind() {
        FixKind::Alternatives(alts) => {
            assert_eq!(alts.len(), 3);
            let mut texts: Vec<String> = Vec::new();
            for alt in alts {
                texts.push(apply_edits(source, &alt.edits).map_err(|error| error.to_string())?);
            }
            assert!(texts.iter().any(|t| t.contains("hi .")), "got {texts:?}");
            assert!(texts.iter().any(|t| t.contains("hi ?")), "got {texts:?}");
            assert!(texts.iter().any(|t| t.contains("hi !")), "got {texts:?}");
        }
        FixKind::Mechanical(_) | FixKind::Semantic(_) => {
            return Err("E305 must not be deterministic".to_string());
        }
    }
    Ok(())
}

/// A missing terminator with a terminal bullet is inserted before the bullet,
/// not after it: since the lenient main-tier grammar the bullet is an item of
/// `contents` and `utterance_end` is only the newline, so anchoring at the
/// newline would silently move the terminator past the timing.
/// Guards: The E305 splice anchors before the ending.
/// Kind: policy
/// Not a type: FixDiagnosis owns exact source bytes, the parsed model and completed findings.
///   Finding-bound catalog resolution keeps a proposal associated with that observation. The
///   supplied unterminated hi with a bullet must offer alternatives that insert before it.
/// State: none
/// Concurrency: none
#[test]
fn missing_terminator_inserts_before_the_terminal_bullet() -> Result<(), String> {
    // A postcode cannot stand without a terminator (the ending type holds
    // them together), so the ending run this anchors before is the bullet.
    let source = "@UTF8\n@Begin\n*CHI:\thi \u{15}100_200\u{15}\n@End\n";
    let diagnosis = diagnose(source)?;
    let finding = diagnosis
        .findings()
        .find(|error| error.code.as_str() == "E305")
        .ok_or("actual finding absent")?;
    let fix = finding
        .catalog()
        .into_offer()
        .ok_or("no catalog entry for E305")?;
    let FixKind::Alternatives(alts) = fix.into_kind() else {
        return Err("E305 must not be deterministic".to_string());
    };
    let mut texts: Vec<String> = Vec::new();
    for alt in alts {
        texts.push(apply_edits(source, &alt.edits).map_err(|error| error.to_string())?);
    }
    for text in &texts {
        let terminator = text
            .find(['.', '?', '!'])
            .ok_or_else(|| format!("no terminator inserted: {text:?}"))?;
        let bullet = text
            .find('\u{15}')
            .ok_or_else(|| format!("the bullet was lost: {text:?}"))?;
        assert!(
            terminator < bullet,
            "the terminator must go before the bullet: {text:?}"
        );
    }
    Ok(())
}

/// Guards the classification itself: a future entry cannot quietly become
/// batch-applicable by being added to the wrong tier.
/// Guards: Deleting an illegal comma retains its semantic-review classification.
/// Kind: policy
/// Not a type: FixDiagnosis owns exact source bytes, the parsed model and completed findings.
///   Finding-bound catalog resolution keeps a proposal associated with that observation, and closed
///   fix kinds carry mechanical semantic or alternative policy. Cases select their actual finding
///   once without a duplicate existence preflight. The supplied www comma source must offer
///   Semantic safety and remove the comma while preserving the surrounding words.
/// State: none
/// Concurrency: none
#[test]
fn comma_deletion_is_semantic_not_mechanical() -> Result<(), String> {
    let source = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n\
                  @ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\twww, the rest .\n@End";
    let diagnosis = diagnose(source)?;
    let finding = diagnosis
        .findings()
        .find(|error| error.code.as_str() == "E259")
        .ok_or("actual finding absent")?;
    let fix = finding
        .catalog()
        .into_offer()
        .ok_or("no catalog entry for E259")?;
    assert_eq!(fix.safety(), BatchSafety::Semantic);
    match fix.into_kind() {
        FixKind::Mechanical(edits) | FixKind::Semantic(edits) => {
            let out = apply_edits(source, &edits).map_err(|error| error.to_string())?;
            assert!(out.contains("www the rest ."), "got {out:?}");
        }
        FixKind::Alternatives(_) => return Err("E259 must not be ambiguous".to_string()),
    }
    Ok(())
}

/// A comma directly against the tab that opens the tier is the tier's
/// first character; deleting only the comma byte would leave the space
/// after it right after the tab. That space is extra whitespace (trimmed,
/// never an error since 2026-11-18), but a fix writes the canonical form;
/// this pins the widened deletion directly against the catalog function so
/// a regression fails here, not only at the CLI boundary.
/// Guards: Removing a leading comma leaves the canonical single tab before the content.
/// Kind: journey
/// Not a type: FixDiagnosis owns exact source bytes, the parsed model and completed findings.
///   Finding-bound catalog resolution keeps a proposal associated with that observation, and closed
///   fix kinds carry mechanical semantic or alternative policy. Cases select their actual finding
///   once without a duplicate existence preflight. The supplied comma-before-xx source must splice
///   to the exact canonical main-tier prefix.
/// State: none
/// Concurrency: none
#[test]
fn e259_tier_initial_comma_deletion_does_not_leave_a_leading_space() -> Result<(), String> {
    let source = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n\
                  @ID:\teng|test|CHI|||||Child|||\n*CHI:\t, xx .\n@End\n";
    let diagnosis = diagnose(source)?;
    let finding = diagnosis
        .findings()
        .find(|error| error.code.as_str() == "E259")
        .ok_or("actual finding absent")?;
    let fix = finding
        .catalog()
        .into_offer()
        .ok_or("no catalog entry for E259")?;
    match fix.into_kind() {
        FixKind::Mechanical(edits) | FixKind::Semantic(edits) => {
            let out = apply_edits(source, &edits).map_err(|error| error.to_string())?;
            assert!(
                out.contains("*CHI:\txx .\n"),
                "leading space survived: {out:?}"
            );
            assert!(
                !out.contains("*CHI:\t xx"),
                "leading space survived: {out:?}"
            );
        }
        FixKind::Alternatives(_) => return Err("E259 must not be ambiguous".to_string()),
    }
    Ok(())
}

/// The bug this catalog exists to not repeat: the LSP's seed source
/// replaces the WHOLE diagnostic span (the entire word `"ˈˈhello"`) with a
/// single `"ˈ"`, which would delete `"hello"`. This asserts the word
/// content survives.
/// Guards: Duplicate stress repair retains one mark and its word.
/// Kind: policy
/// Not a type: FixDiagnosis owns exact source bytes, the parsed model and completed findings.
///   Finding-bound catalog resolution keeps a proposal associated with that observation, and closed
///   fix kinds carry mechanical semantic or alternative policy. Cases select their actual finding
///   once without a duplicate existence preflight. The supplied repeated primary-stress bytes must
///   yield a Mechanical offer and preserve stressed hello.
/// State: none
/// Concurrency: none
#[test]
fn e244_collapses_consecutive_stress_marks_without_deleting_the_word() -> Result<(), String> {
    let source = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n\
                  @ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\t\u{2C8}\u{2C8}hello .\n@End";
    let diagnosis = diagnose(source)?;
    let finding = diagnosis
        .findings()
        .find(|error| error.code.as_str() == "E244")
        .ok_or("actual finding absent")?;
    let fix = finding
        .catalog()
        .into_offer()
        .ok_or("no catalog entry for E244")?;
    assert_eq!(fix.safety(), BatchSafety::Mechanical);
    match fix.into_kind() {
        FixKind::Mechanical(edits) | FixKind::Semantic(edits) => {
            let out = apply_edits(source, &edits).map_err(|error| error.to_string())?;
            assert!(
                out.contains("\u{2C8}hello ."),
                "stress mark not collapsed: {out:?}"
            );
            assert!(
                !out.contains("\u{2C8}\u{2C8}"),
                "duplicate stress mark survived: {out:?}"
            );
        }
        FixKind::Alternatives(_) => return Err("E244 must not be ambiguous".to_string()),
    }
    Ok(())
}

/// The second bug this catalog exists to not repeat: the diagnostic span
/// for E258 covers exactly ONE comma, so the seed's "replace with ','"
/// action is a no-op. This asserts the pair actually collapses to one.
/// Guards: Duplicate comma repair actually changes the supplied bytes.
/// Kind: policy
/// Not a type: FixDiagnosis owns exact source bytes, the parsed model and completed findings.
///   Finding-bound catalog resolution keeps a proposal associated with that observation, and closed
///   fix kinds carry mechanical semantic or alternative policy. Cases select their actual finding
///   once without a duplicate existence preflight. The supplied hello comma-pair world must issue a
///   Mechanical offer and leave exactly one comma.
/// State: none
/// Concurrency: none
#[test]
fn e258_collapses_the_comma_pair_not_a_noop_replace() -> Result<(), String> {
    let source = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n\
                  @ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\thello ,, world .\n@End";
    let diagnosis = diagnose(source)?;
    let finding = diagnosis
        .findings()
        .find(|error| error.code.as_str() == "E258")
        .ok_or("actual finding absent")?;
    let fix = finding
        .catalog()
        .into_offer()
        .ok_or("no catalog entry for E258")?;
    assert_eq!(fix.safety(), BatchSafety::Mechanical);
    match fix.into_kind() {
        FixKind::Mechanical(edits) | FixKind::Semantic(edits) => {
            let out = apply_edits(source, &edits).map_err(|error| error.to_string())?;
            assert!(out.contains("hello , world ."), "got {out:?}");
            assert!(!out.contains(",,"), "comma pair survived: {out:?}");
        }
        FixKind::Alternatives(_) => return Err("E258 must not be ambiguous".to_string()),
    }
    Ok(())
}

/// The terminator-only specimen of E306 requires E342.
/// An empty utterance is repaired only by deleting it.
/// Guards: An empty utterance cannot gain an invented content repair.
/// Kind: policy
/// Not a type: FixDiagnosis owns exact source bytes, the parsed model and completed findings.
///   Finding-bound catalog resolution keeps a proposal associated with that observation, and closed
///   fix kinds carry mechanical semantic or alternative policy. Cases select their actual finding
///   once without a duplicate existence preflight. The supplied bare terminator source now
///   parses as an empty utterance, whose E306 finding is the only repair offered.
/// State: none
/// Concurrency: none
#[test]
fn e306_empty_utterance_offers_only_the_utterance_repair() -> Result<(), String> {
    let source = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n\
                  @ID:\teng|corpus|CHI|||||Child|||\n*CHI:\t.\n@End";
    let diagnosis = diagnose(source)?;
    let finding = diagnosis
        .findings()
        .find(|error| error.code.as_str() == "E306")
        .ok_or("actual finding absent")?;
    let node = diagnosis
        .parsed_source()
        .ok_or("source unavailable")?
        .root_node()
        .node();
    assert!(node.has_error(), "the refusal witness must retain recovery");
    assert!(matches!(finding.catalog(), CatalogResolution::Offered(_)));
    Ok(())
}

/// An undeclared speaker does not establish the missing participant's role.
/// Guards: An undeclared speaker cannot gain an invented participant role.
/// Kind: policy
/// Not a type: FixDiagnosis owns exact source bytes, the parsed model and completed findings.
///   Finding-bound catalog resolution keeps a proposal associated with that observation, and closed
///   fix kinds carry mechanical semantic or alternative policy. Cases select their actual finding
///   once without a duplicate existence preflight. The supplied MOT utterance without MOT metadata
///   must produce E308 with Unsupported catalog resolution.
/// State: none
/// Concurrency: none
#[test]
fn e308_does_not_invent_a_participant_role() -> Result<(), String> {
    let source = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n@ID:\teng|corpus|CHI|||||Child|||\n*MOT:\thello world .\n@End";
    let diagnosis = diagnose(source)?;
    let finding = diagnosis
        .findings()
        .find(|error| error.code.as_str() == "E308")
        .ok_or("actual finding absent")?;
    assert!(matches!(finding.catalog(), CatalogResolution::Unsupported));
    Ok(())
}

/// The E501 spec assigns duplicate document headers to grammar rejection.
/// Do not manufacture a DuplicateHeader diagnostic to exercise its old repair.
/// Guards: Duplicate Begin grammar recovery cannot gain a catalog repair.
/// Kind: policy
/// Not a type: FixDiagnosis owns exact source bytes, the parsed model and completed findings.
///   Finding-bound catalog resolution keeps a proposal associated with that observation, and closed
///   fix kinds carry mechanical semantic or alternative policy. Cases select their actual finding
///   once without a duplicate existence preflight. The embedded duplicate-header fixture must
///   produce actual E316 and Unsupported resolution.
/// State: none
/// Concurrency: none
#[test]
fn duplicate_begin_grammar_rejection_has_no_catalog_repair() -> Result<(), String> {
    let source = include_str!("../../../../spec/rules/E501/duplicate-begin.cha");
    let diagnosis = diagnose(source)?;
    let finding = diagnosis
        .findings()
        .find(|error| error.code.as_str() == "E316")
        .ok_or("actual finding absent")?;
    assert!(matches!(finding.catalog(), CatalogResolution::Unsupported));
    Ok(())
}

/// E502: appends `@End` at end of file, inserting a leading newline first
/// since this fixture's last line has none of its own.
/// Guards: Missing End repair appends the exact required header at EOF.
/// Kind: policy
/// Not a type: FixDiagnosis owns exact source bytes, the parsed model and completed findings.
///   Finding-bound catalog resolution keeps a proposal associated with that observation, and closed
///   fix kinds carry mechanical semantic or alternative policy. Cases select their actual finding
///   once without a duplicate existence preflight. The supplied final speech without End must issue
///   a Mechanical proposal producing the exact newline/End suffix.
/// State: none
/// Concurrency: none
#[test]
fn e502_appends_end_header_at_eof() -> Result<(), String> {
    let source = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n\
                  @ID:\teng|corpus|CHI|||||Child|||\n*CHI:\thello world .";
    let diagnosis = diagnose(source)?;
    let finding = diagnosis
        .findings()
        .find(|error| error.code.as_str() == "E502")
        .ok_or("actual finding absent")?;
    let fix = finding
        .catalog()
        .into_offer()
        .ok_or("no catalog entry for E502")?;
    assert_eq!(fix.safety(), BatchSafety::Mechanical);
    match fix.into_kind() {
        FixKind::Mechanical(edits) | FixKind::Semantic(edits) => {
            let out = apply_edits(source, &edits).map_err(|error| error.to_string())?;
            assert!(out.ends_with("hello world .\n@End\n"), "got {out:?}");
        }
        FixKind::Alternatives(_) => return Err("E502 must not be ambiguous".to_string()),
    }
    Ok(())
}

/// E503: prepends `@UTF8` as the very first line. This is the concrete
/// case `EditTarget::InsertAt(0)` exists for.
/// Guards: Missing UTF8 repair inserts its header before Begin.
/// Kind: policy
/// Not a type: FixDiagnosis owns exact source bytes, the parsed model and completed findings.
///   Finding-bound catalog resolution keeps a proposal associated with that observation, and closed
///   fix kinds carry mechanical semantic or alternative policy. Cases select their actual finding
///   once without a duplicate existence preflight. The supplied source beginning with Begin must
///   issue a Mechanical proposal producing the exact UTF8/Begin prefix.
/// State: none
/// Concurrency: none
#[test]
fn e503_prepends_utf8_header() -> Result<(), String> {
    let source = "@Begin\n@Languages:\teng\n@Participants:\tCHI Child\n\
                  @ID:\teng|corpus|CHI|||||Child|||\n*CHI:\thello world .\n@End";
    let diagnosis = diagnose(source)?;
    let finding = diagnosis
        .findings()
        .find(|error| error.code.as_str() == "E503")
        .ok_or("actual finding absent")?;
    let fix = finding
        .catalog()
        .into_offer()
        .ok_or("no catalog entry for E503")?;
    assert_eq!(fix.safety(), BatchSafety::Mechanical);
    match fix.into_kind() {
        FixKind::Mechanical(edits) | FixKind::Semantic(edits) => {
            let out = apply_edits(source, &edits).map_err(|error| error.to_string())?;
            assert!(out.starts_with("@UTF8\n@Begin\n"), "got {out:?}");
        }
        FixKind::Alternatives(_) => return Err("E503 must not be ambiguous".to_string()),
    }
    Ok(())
}

/// Missing participant declarations require user facts, not placeholders.
/// Guards: Missing participant metadata cannot gain fabricated identities.
/// Kind: policy
/// Not a type: FixDiagnosis owns exact source bytes, the parsed model and completed findings.
///   Finding-bound catalog resolution keeps a proposal associated with that observation, and closed
///   fix kinds carry mechanical semantic or alternative policy. Cases select their actual finding
///   once without a duplicate existence preflight. The supplied header-only document must produce
///   E504 and Unsupported catalog resolution.
/// State: none
/// Concurrency: none
#[test]
fn e504_does_not_invent_participants() -> Result<(), String> {
    let source = "@UTF8\n@Begin\n@Languages:\teng\n@End";
    let diagnosis = diagnose(source)?;
    let finding = diagnosis
        .findings()
        .find(|error| error.code.as_str() == "E504")
        .ok_or("actual finding absent")?;
    assert!(matches!(finding.catalog(), CatalogResolution::Unsupported));
    Ok(())
}

/// The E507 spec assigns the empty header to E316 grammar rejection.
/// A guessed language is not a repair for unstructured recovery.
/// Guards: An empty Languages grammar rejection cannot gain an invented language.
/// Kind: policy
/// Not a type: FixDiagnosis owns exact source bytes, the parsed model and completed findings.
///   Finding-bound catalog resolution keeps a proposal associated with that observation, and closed
///   fix kinds carry mechanical semantic or alternative policy. Cases select their actual finding
///   once without a duplicate existence preflight. The embedded empty-language fixture must produce
///   E316 and Unsupported catalog resolution.
/// State: none
/// Concurrency: none
#[test]
fn empty_languages_grammar_rejection_has_no_catalog_repair() -> Result<(), String> {
    let source = include_str!("../../../../spec/rules/E507/languages-without-tab.cha");
    let diagnosis = diagnose(source)?;
    let finding = diagnosis
        .findings()
        .find(|error| error.code.as_str() == "E316")
        .ok_or("actual finding absent")?;
    assert!(matches!(finding.catalog(), CatalogResolution::Unsupported));
    Ok(())
}

/// E604: the diagnostic anchors to the main tier the orphaned `%gra`
/// belongs to, not to the `%gra` line itself; the fix must delete the
/// FOLLOWING line, never the main tier the diagnostic's span sits on.
/// Guards: Orphan grammar repair preserves its actual main speech.
/// Kind: policy
/// Not a type: FixDiagnosis owns exact source bytes, the parsed model and completed findings.
///   Finding-bound catalog resolution keeps a proposal associated with that observation, and closed
///   fix kinds carry mechanical semantic or alternative policy. Cases select their actual finding
///   once without a duplicate existence preflight. The supplied GRA-without-MOR source must offer
///   Semantic removal of GRA while retaining hello world speech.
/// State: none
/// Concurrency: none
#[test]
fn e604_deletes_the_orphaned_gra_tier_not_the_main_tier() -> Result<(), String> {
    let source = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n\
                  @ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\thello world .\n\
                  %gra:\t1|2|NSUBJ 2|0|ROOT\n@End";
    let diagnosis = diagnose(source)?;
    let finding = diagnosis
        .findings()
        .find(|error| error.code.as_str() == "E604")
        .ok_or("actual finding absent")?;
    let fix = finding
        .catalog()
        .into_offer()
        .ok_or("no catalog entry for E604")?;
    assert_eq!(fix.safety(), BatchSafety::Semantic);
    match fix.into_kind() {
        FixKind::Mechanical(edits) | FixKind::Semantic(edits) => {
            let out = apply_edits(source, &edits).map_err(|error| error.to_string())?;
            assert!(
                out.contains("*CHI:\thello world .\n"),
                "main tier was deleted: {out:?}"
            );
            assert!(
                !out.contains("%gra"),
                "orphaned %gra tier survived: {out:?}"
            );
        }
        FixKind::Alternatives(_) => return Err("E604 must not be ambiguous".to_string()),
    }
    Ok(())
}

/// The E301 spec assigns an empty speaker to E316 grammar rejection;
/// missing-terminator alternatives would invent a repair for another defect.
/// Guards: An empty speaker grammar rejection cannot gain an invented speaker.
/// Kind: policy
/// Not a type: FixDiagnosis owns exact source bytes, the parsed model and completed findings.
///   Finding-bound catalog resolution keeps a proposal associated with that observation, and closed
///   fix kinds carry mechanical semantic or alternative policy. Cases select their actual finding
///   once without a duplicate existence preflight. The embedded empty-speaker fixture must produce
///   E316 and Unsupported catalog resolution.
/// State: none
/// Concurrency: none
#[test]
fn empty_speaker_grammar_rejection_has_no_catalog_repair() -> Result<(), String> {
    let source = include_str!("../../../../spec/rules/E301/no-speaker-code.cha");
    let diagnosis = diagnose(source)?;
    let error = diagnosis
        .findings()
        .find(|error| error.code.as_str() == "E316")
        .expect("actual finding");
    assert!(matches!(error.catalog(), CatalogResolution::Unsupported));
    Ok(())
}

/// E242's real diagnostic ("Unbalanced quotation") has no relation to the
/// seed source's `"+..."` trailing-off insertion, and no single answer is
/// derivable from the diagnostic alone (a missing open and a missing close
/// both look the same). No catalog entry.
///
/// The seed is the CHAT delimiter `“` (U+201C): since E242 is decided from
/// CST structure, an ASCII straight quote is not a quotation delimiter and
/// reaches E316/E342 instead, which would make this test assert about the
/// wrong code.
/// Guards: A quote mismatch cannot inherit an unrelated catalog repair.
/// Kind: policy
/// Not a type: FixDiagnosis owns exact source bytes, the parsed model and completed findings.
///   Finding-bound catalog resolution keeps a proposal associated with that observation, and closed
///   fix kinds carry mechanical semantic or alternative policy. Cases select their actual finding
///   once without a duplicate existence preflight. The supplied opening typographic quote source
///   must produce E242 and Unsupported resolution.
/// State: none
/// Concurrency: none
#[test]
fn e242_has_no_catalog_entry_because_the_seed_fix_is_unrelated() -> Result<(), String> {
    let source = "@UTF8\n@Begin\n@Languages:\teng\n@Participants:\tCHI Target_Child\n\
                  @ID:\teng|corpus|CHI|||||Target_Child|||\n*CHI:\t\u{201C}hello .\n@End";
    let diagnosis = diagnose(source)?;
    let error = diagnosis
        .findings()
        .find(|error| error.code.as_str() == "E242")
        .expect("actual finding");
    assert!(
        matches!(error.catalog(), CatalogResolution::Unsupported),
        "E242 has no verified single-answer fix"
    );
    Ok(())
}
