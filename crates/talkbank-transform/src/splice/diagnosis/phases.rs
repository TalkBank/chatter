//! Consuming application phases keep the diagnosis, rather than substitute inputs.

use talkbank_model::model::NonEmptyVec;

use super::{FixDiagnosis, SelectionSkipped, SpliceEdit};
use crate::splice::{ByteVerifiedSplice, GateError, Skipped, admit_edits, mapped_edit_sites};

/// Selected candidates owned by their complete actual diagnosis.
///
/// ```compile_fail
/// use talkbank_transform::splice::SelectedRepairs;
/// let forged = SelectedRepairs { candidates: Vec::new() };
/// ```
///
/// A finding from another diagnosis cannot be appended, even with equal lifetimes.
/// ```compile_fail
/// use talkbank_transform::splice::{SelectedRepairs, FixFinding};
/// fn mix<'a>(mut selected: SelectedRepairs<'a>, other: FixFinding<'_, 'a>) {
///     selected.append(other);
/// }
/// ```
#[derive(Debug)]
pub struct SelectedRepairs<'source> {
    pub(super) diagnosis: FixDiagnosis<'source>,
    pub(super) candidates: Vec<SpliceEdit>,
    pub(super) skipped: Vec<SelectionSkipped>,
}

impl<'source> SelectedRepairs<'source> {
    /// Actual selection refusals, ready for reporting.
    pub fn skipped(&self) -> &[SelectionSkipped] {
        &self.skipped
    }
    /// Consume into health admission against this owner's model only.
    /// Guards: selected repair admission uses its own diagnosed model.
    /// Kind: contract
    /// Not a type: this compiler control pins a public capability restriction because the external caller attempts to supply another model, pinning the consuming method signature.
    /// State: an isolated downstream caller is compiled with typed parameters or a struct literal, without runtime resources.
    /// Concurrency: none, the compiler checks one caller.
    ///
    /// ```compile_fail
    /// use talkbank_transform::splice::SelectedRepairs;
    /// fn substitute(selected: SelectedRepairs<'_>, other: &talkbank_model::ChatFile) {
    ///     selected.admit(other);
    /// }
    /// ```
    pub fn admit(self) -> RepairAdmission<'source> {
        let admission = admit_edits(self.diagnosis.document(), self.candidates);
        let (skipped, edits) = admission.into_repair_parts();
        let repairs = edits.map(|edits| AdmittedRepairs {
            diagnosis: self.diagnosis,
            edits,
        });
        RepairAdmission { skipped, repairs }
    }
}

/// Health refusals alongside any plan that can change the diagnosed source.
#[derive(Debug)]
pub struct RepairAdmission<'source> {
    skipped: Vec<Skipped>,
    repairs: Option<AdmittedRepairs<'source>>,
}

impl<'source> RepairAdmission<'source> {
    /// Return the recorded refusals and a plan only when some edits passed health admission.
    pub fn into_parts(self) -> (Vec<Skipped>, Option<AdmittedRepairs<'source>>) {
        (self.skipped, self.repairs)
    }
}

/// At least one health-admitted edit bound to its original diagnosis.
#[derive(Debug)]
pub struct AdmittedRepairs<'source> {
    diagnosis: FixDiagnosis<'source>,
    edits: NonEmptyVec<SpliceEdit>,
}
impl<'source> AdmittedRepairs<'source> {
    /// Immutable admitted candidates.
    pub fn edits(&self) -> &NonEmptyVec<SpliceEdit> {
        &self.edits
    }
    /// Map once against the diagnosis's input and retain verified bytes/context.
    /// No external source can substitute at this transition.
    /// Guards: verified repair application uses the diagnosed source.
    /// Kind: contract
    /// Not a type: this compiler control pins a public capability restriction because the external caller attempts to substitute another source at the application edge.
    /// State: an isolated downstream caller is compiled with typed parameters or a struct literal, without runtime resources.
    /// Concurrency: none, the compiler checks one caller.
    ///
    /// ```compile_fail
    /// use talkbank_transform::splice::AdmittedRepairs;
    /// fn substitute(admitted: AdmittedRepairs<'_>, other: &str) {
    ///     admitted.apply_verified(other);
    /// }
    /// ```
    pub fn apply_verified(self) -> Result<VerifiedRepairs<'source>, GateError> {
        let verified =
            mapped_edit_sites(self.diagnosis.source(), self.edits.as_slice())?.apply_verified()?;
        Ok(VerifiedRepairs {
            diagnosis: self.diagnosis,
            verified,
        })
    }
}

/// Byte-verified candidates carry their actual baseline diagnosis into post-check.
/// This is still not semantic correctness or application permission.
///
/// Guards: verified repair authority cannot be forged from separately supplied fields.
/// Kind: contract
/// Not a type: this compiler control pins a public capability restriction because the external struct-literal caller must remain rejected as the receipt changes.
/// State: an isolated downstream caller is compiled with typed parameters or a struct literal, without runtime resources.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail
/// use talkbank_transform::splice::VerifiedRepairs;
/// let forged = VerifiedRepairs { verified: todo!(), diagnosis: todo!() };
/// ```
///
/// Raw byte verification does not issue diagnosis-associated repair authority.
/// Guards: raw byte verification cannot acquire diagnosis-associated repair authority.
/// Kind: contract
/// Not a type: this compiler control pins a public capability restriction because the external conversion caller must remain rejected across changes to public conversion implementations.
/// State: an isolated downstream caller is compiled with typed parameters or a struct literal, without runtime resources.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail
/// use talkbank_transform::splice::{ByteVerifiedSplice, VerifiedRepairs};
/// fn promote(raw: ByteVerifiedSplice<'_>) -> VerifiedRepairs<'_> { raw.into() }
/// ```
#[derive(Debug)]
pub struct VerifiedRepairs<'source> {
    diagnosis: FixDiagnosis<'source>,
    verified: ByteVerifiedSplice<'source>,
}
impl<'source> VerifiedRepairs<'source> {
    /// Actual immutable baseline, including name, policy and all findings.
    pub fn diagnosis(&self) -> &FixDiagnosis<'source> {
        &self.diagnosis
    }
    /// Read-only bytes and their actual mapping; no consuming raw constructor.
    pub fn bytes(&self) -> &ByteVerifiedSplice<'source> {
        &self.verified
    }
}
