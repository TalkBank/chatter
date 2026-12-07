//! Health-gated edit admission: the gate in front of the byte-splicing engine.
//!
//! [`admit_edits`] partitions a proposed edit set into what may be spliced
//! and what must be refused, using the health of the utterance and the edit's
//! unforgeable recovery-safety state. An edit whose enclosing utterance parsed
//! clean is admitted. A catalog-owned edit typed as the repair for the syntax
//! recovery at its own site is also admitted, then must pass the caller's
//! post-splice reparse. Other edits in recovered, provenance-unknown, or
//! out-of-utterance regions are refused with a reason.
//!
//! This is the mechanism that lets a fixer repair one healthy utterance in a
//! transcript whose OTHER utterances are broken, rather than refusing the
//! whole file the way whole-file repair does: a real transcript had a clean
//! utterance near its top and an unrelated parse error hundreds of lines
//! later, and the whole file was refused for want of exactly this gate.

use talkbank_model::model::{NonEmptyVec, ParseHealthState, ReadChatFile, Utterance};

use super::engine::{EditProvenance, EditTarget, RecoverySafety, SpliceEdit};

/// Why one edit was not applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkipReason {
    /// The enclosing utterance needed parser recovery.
    TaintedUtterance,
    /// The enclosing utterance carries no parse provenance at all.
    ///
    /// `ParseHealthState::Unknown` is the `#[default]` variant, so it marks
    /// content nobody ever ran through a parser path that recorded whether
    /// recovery happened. That is indistinguishable from "healthy" under a
    /// check that merely excludes `Tainted`, so it gets its own reason
    /// rather than folding into either of the other two.
    UnknownHealth,
    /// The target is not enclosed by one utterance: it starts outside speech,
    /// has no nonempty replacement extent, or crosses an utterance boundary.
    OutsideAnyUtterance,
}

/// One rejected edit and the reason.
#[derive(Clone, Debug)]
pub struct Skipped {
    /// What produced the rejected edit.
    pub provenance: EditProvenance,
    /// Why it was rejected.
    pub reason: SkipReason,
}

/// The partition of offered edits into applied and skipped.
///
/// Guards: health admission cannot be forged from raw edit vectors.
/// Kind: contract
/// Not a type: this compiler control pins a public capability restriction because the external struct-literal caller must remain rejected at the health-admission boundary.
/// State: an isolated downstream caller is compiled with typed parameters or a struct literal, without runtime resources.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail
/// use talkbank_transform::splice::Admission;
/// let forged = Admission { admitted: Vec::new(), skipped: Vec::new() };
/// ```
#[derive(Debug)]
pub struct Admission {
    /// Edits cleared for splicing.
    admitted: Vec<SpliceEdit>,
    /// Edits refused, each with a reason to report.
    skipped: Vec<Skipped>,
}

impl Admission {
    /// Read-only candidates admitted by the actual health decision.
    pub fn admitted(&self) -> &[SpliceEdit] {
        &self.admitted
    }
    /// Refused candidates and their recorded reasons.
    pub fn skipped(&self) -> &[Skipped] {
        &self.skipped
    }
    /// Consume the partition into an immutable accepted-edits receipt.
    pub fn into_admitted(self) -> AdmittedEdits {
        AdmittedEdits(self.admitted)
    }

    /// Retain the accepted edits only when there is a repair to apply.
    pub(super) fn into_repair_parts(self) -> (Vec<Skipped>, Option<NonEmptyVec<SpliceEdit>>) {
        (self.skipped, NonEmptyVec::try_from(self.admitted).ok())
    }
}

/// Edits issued by health admission, not a publicly constructible success vector.
/// This records the model's decision, not model/source identity or byte validity.
///
/// Guards: accepted edit receipts cannot be constructed from an unchecked vector.
/// Kind: contract
/// Not a type: this compiler control pins a public capability restriction because the external tuple-constructor caller must remain rejected when accepted-edit payloads evolve.
/// State: an isolated downstream caller is compiled with typed parameters or a struct literal, without runtime resources.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail
/// use talkbank_transform::splice::AdmittedEdits;
/// let forged = AdmittedEdits(Vec::new());
/// ```
#[derive(Debug)]
pub struct AdmittedEdits(Vec<SpliceEdit>);

impl AdmittedEdits {
    /// Read-only admitted candidates.
    pub fn edits(&self) -> &[SpliceEdit] {
        &self.0
    }
    /// Consume into the sole checked mapping against its retained source.
    pub fn map(self, source: &str) -> Result<super::MappedPlan<'_>, super::SpliceError> {
        super::mapped_edit_sites(source, &self.0)
    }
}

/// The edit's insertion point, or both endpoints of its nonempty replacement,
/// belong to the same parsed utterance. Byte/UTF-8 bounds remain the engine's
/// responsibility; this does not bind a mutable model to external source text.
struct UtteranceScopedEdit<'a> {
    utterance: &'a Utterance,
    edit: SpliceEdit,
}

impl<'a> UtteranceScopedEdit<'a> {
    fn bind<F: ReadChatFile + ?Sized>(file: &'a F, edit: SpliceEdit) -> Result<Self, Skipped> {
        let utterance = file
            .utterance_containing(edit.target().start_offset())
            .filter(|utterance| match edit.target() {
                EditTarget::InsertAt(_) => true,
                EditTarget::Replace(span) => {
                    span.start() < span.end()
                        && file
                            .utterance_containing(span.end() - 1)
                            .is_some_and(|last| std::ptr::eq(*utterance, last))
                }
            });
        match utterance {
            Some(utterance) => Ok(Self { utterance, edit }),
            None => Err(Skipped {
                provenance: edit.provenance().clone(),
                reason: SkipReason::OutsideAnyUtterance,
            }),
        }
    }

    fn admit(self) -> Result<SpliceEdit, Skipped> {
        let reason = match self.utterance.parse_health() {
            ParseHealthState::Clean => return Ok(self.edit),
            ParseHealthState::Unknown | ParseHealthState::Constructed => SkipReason::UnknownHealth,
            ParseHealthState::Tainted(_) => SkipReason::TaintedUtterance,
        };
        Err(Skipped {
            provenance: self.edit.provenance().clone(),
            reason,
        })
    }
}

/// Admit edits whose enclosing utterance parsed clean, plus catalog-owned
/// edits to a verified token of a recovery-free header.
///
/// Health is tested for `Clean` EXPLICITLY rather than for "not Tainted".
/// The two states differ precisely on `Unknown`, the derive default: an
/// utterance nobody attached parser provenance to is not evidence that its
/// text is trustworthy, so a negative test (`!= Tainted`) would silently
/// admit edits into content the parser never vouched for. That is exactly
/// the sentinel-shaped failure this engine exists to rule out, so the match
/// below also rejects checked construction, which cannot certify source spans;
/// `Clean` is the only one that admits.
pub fn admit_edits(file: &(impl ReadChatFile + ?Sized), edits: Vec<SpliceEdit>) -> Admission {
    let mut admission = Admission {
        admitted: Vec::new(),
        skipped: Vec::new(),
    };

    for edit in edits {
        // A header-token edit carries the catalog's proof and has no
        // utterance; every other edit needs a clean enclosing utterance.
        let admitted = match edit.recovery_safety() {
            RecoverySafety::VerifiedHeaderToken => Ok(edit),
            RecoverySafety::RequiresClean => {
                UtteranceScopedEdit::bind(file, edit).and_then(UtteranceScopedEdit::admit)
            }
        };
        match admitted {
            Ok(edit) => admission.admitted.push(edit),
            Err(skipped) => admission.skipped.push(skipped),
        }
    }

    admission
}

#[cfg(test)]
mod tests {
    use super::*;
    use talkbank_model::ErrorCollector;
    use talkbank_model::Span;
    use talkbank_model::model::{Line, MainTier, Terminator, Utterance};
    use talkbank_parser::TreeSitterParser;

    use super::super::engine::{EditTarget, Replacement, TransformName};

    /// Two-utterance fixture: the first utterance is well-formed, the
    /// second carries a malformed `%mor` tier (missing the tab separator),
    /// which is a construct already proven by
    /// `crates/talkbank-parser/tests/integration/test_parse_health_recovery.rs`
    /// to taint the parsing utterance without affecting any other utterance
    /// in the file. Discovered by running the real parser, not assumed.
    fn parse_two_utterance_fixture() -> talkbank_model::LenientChatFile {
        let parser = TreeSitterParser::new().expect("grammar loads");
        let errors = ErrorCollector::new();
        let input = "@UTF8\n@Begin\n*CHI:\thello .\n*CHI:\thello .\n%mor no_tab_separator\n@End\n";
        let file = parser.parse_chat_file_streaming(input, &errors);
        assert!(
            !errors.to_vec().is_empty(),
            "fixture assumption: the malformed %mor tier must produce a parse diagnostic"
        );
        file
    }

    /// Builds a `SpliceEdit` with a throwaway transform provenance; the
    /// specific transform name is never asserted on, only that a
    /// provenance travels through unchanged.
    fn make_edit(target: EditTarget) -> SpliceEdit {
        SpliceEdit::new(
            target,
            Replacement::new("x"),
            EditProvenance::Transform(TransformName::new("test")),
        )
    }

    /// The whole point of the ruling: a broken region elsewhere in the file
    /// must not block a fix in a region that parsed clean.
    /// Guards: Unrelated recovered content does not block editing a clean utterance.
    /// Kind: boundary
    /// Not a type: Admission privately owns the accepted/refused partition and consumes it into
    ///   AdmittedEdits. RecoverySafety restricts catalog-issued recovery authority. Raw ChatFile
    ///   models and edit locations still cross the health/policy admission edge. The supplied
    ///   two-utterance source must admit the first utterance insertion despite malformed morphology
    ///   in the second.
    /// State: none
    /// Concurrency: none
    #[test]
    fn an_edit_in_a_clean_utterance_is_admitted_despite_damage_elsewhere() {
        let file = parse_two_utterance_fixture();
        let first = file
            .utterances()
            .next()
            .expect("fixture assumption: a first utterance exists");
        assert_eq!(
            first.parse_health(),
            ParseHealthState::Clean,
            "fixture assumption: the first utterance must parse clean despite \
             the second utterance's malformed %mor tier"
        );
        let offset = first.main.location.span().expect("located").start();

        let admission = admit_edits(&file, vec![make_edit(EditTarget::InsertAt(offset))]);

        assert_eq!(admission.admitted().len(), 1);
        assert!(
            admission.skipped().is_empty(),
            "got {:?}",
            admission.skipped()
        );
    }

    /// `ParseHealthState::Unknown` is `#[default]`, so it is indistinguishable
    /// from "no provenance was ever attached". Treating it as clean is exactly
    /// the silent-sentinel failure this engine exists to stop.
    /// Guards: A constructed model without parse provenance cannot authorize a clean edit.
    /// Kind: boundary
    /// Not a type: Admission privately owns the accepted/refused partition and consumes it into
    ///   AdmittedEdits. RecoverySafety restricts catalog-issued recovery authority. Raw ChatFile
    ///   models and edit locations still cross the health/policy admission edge. The explicitly
    ///   constructed Unknown-health main tier must refuse the insertion with UnknownHealth.
    /// State: none
    /// Concurrency: none
    #[test]
    fn unknown_health_is_refused_not_treated_as_clean() {
        // Ordinary construction cannot certify parser provenance, even when
        // the caller supplies source locations.
        let main = MainTier::new(
            talkbank_model::MainTierLocations {
                line: Span::new(0, 20).into(),
                speaker: talkbank_model::Location::Unlocated,
                content: talkbank_model::Location::Unlocated,
            },
            "CHI",
            vec![],
            Terminator::Period {
                location: talkbank_model::Location::Unlocated,
            },
        );
        let utterance = Utterance::new(main);
        let file = talkbank_model::ChatFile::new(vec![Line::Utterance(Box::new(utterance))]);

        let admission = admit_edits(&file, vec![make_edit(EditTarget::InsertAt(5))]);

        assert!(
            admission.admitted().is_empty(),
            "got {:?}",
            admission.admitted()
        );
        assert_eq!(admission.skipped().len(), 1);
        assert_eq!(admission.skipped()[0].reason, SkipReason::UnknownHealth);
    }

    /// Guards: A recovered utterance refuses an ordinary transform edit.
    /// Kind: boundary
    /// Not a type: Admission privately owns the accepted/refused partition and consumes it into
    ///   AdmittedEdits. RecoverySafety restricts catalog-issued recovery authority. Raw ChatFile
    ///   models and edit locations still cross the health/policy admission edge. The supplied
    ///   malformed morphology must taint its own utterance and produce TaintedUtterance for the
    ///   insertion.
    /// State: none
    /// Concurrency: none
    #[test]
    fn an_edit_in_a_tainted_utterance_is_skipped_with_a_reason() {
        let file = parse_two_utterance_fixture();
        let second = file
            .utterances()
            .nth(1)
            .expect("fixture assumption: a second utterance exists");
        assert!(
            matches!(second.parse_health(), ParseHealthState::Tainted(_)),
            "fixture assumption: the malformed %mor tier must taint its own utterance, got {:?}",
            second.parse_health()
        );
        let offset = second.main.location.span().expect("located").start();

        let admission = admit_edits(&file, vec![make_edit(EditTarget::InsertAt(offset))]);

        assert!(
            admission.admitted().is_empty(),
            "got {:?}",
            admission.admitted()
        );
        assert_eq!(admission.skipped().len(), 1);
        assert_eq!(admission.skipped()[0].reason, SkipReason::TaintedUtterance);
    }

    /// Guards: An ordinary transform edit outside utterances receives no speech authority.
    /// Kind: boundary
    /// Not a type: Admission privately owns the accepted/refused partition and consumes it into
    ///   AdmittedEdits. RecoverySafety restricts catalog-issued recovery authority. Raw ChatFile
    ///   models and edit locations still cross the health/policy admission edge. The byte-zero
    ///   insertion before the supplied utterances must yield OutsideAnyUtterance.
    /// State: none
    /// Concurrency: none
    #[test]
    fn an_edit_matching_no_utterance_is_skipped_rather_than_applied() {
        let file = parse_two_utterance_fixture();

        // Offset 0 falls inside "@UTF8\n", the header region preceding the
        // first utterance: no utterance's main tier or dependent tier spans
        // it.
        let admission = admit_edits(&file, vec![make_edit(EditTarget::InsertAt(0))]);

        assert!(
            admission.admitted().is_empty(),
            "got {:?}",
            admission.admitted()
        );
        assert_eq!(admission.skipped().len(), 1);
        assert_eq!(
            admission.skipped()[0].reason,
            SkipReason::OutsideAnyUtterance
        );
    }
}
