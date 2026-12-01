use crate::alignment::{join_with_and, location_of, unknown_alignment_warning};
use crate::model::{NonEmptyVec, ParseHealthState, ParseHealthTier};
use crate::{ErrorCode, ErrorLabel, Location, ParseError};

/// One tier of an alignment between two single tiers: its label, where it
/// is, and the parse-health domain that says whether it was recovered.
pub(crate) struct TierSide<'a> {
    pub(crate) label: &'a str,
    pub(crate) location: Location,
    pub(crate) tier: ParseHealthTier,
}

/// The warning that replaces an alignment between two single tiers when
/// parse health does not vouch for it.
///
/// Unknown provenance and recovery are different facts and get different
/// wording; the match is on the health state itself, so a new state must
/// choose its wording here.
///
/// The Phon companion bindings do not come through here: a companion reads
/// one or two source tiers, and its warning names exactly the tiers that
/// were recovered ([`recovered_tiers_warning`]).
pub(crate) fn blocked_alignment_warning(
    health: ParseHealthState,
    alignment_name: &str,
    left: TierSide<'_>,
    right: TierSide<'_>,
) -> ParseError {
    match health {
        ParseHealthState::Unknown => unknown_alignment_warning(
            alignment_name,
            left.label,
            left.location,
            right.label,
            Some(right.location),
        ),
        ParseHealthState::Clean | ParseHealthState::Constructed | ParseHealthState::Tainted(_) => {
            skipped_alignment_warning(
                alignment_name,
                left.label,
                health.is_tier_clean(left.tier),
                left.location,
                right.label,
                health.is_tier_clean(right.tier),
                right.location,
            )
        }
    }
}

/// Build a warning emitted when parse-health taint blocks one alignment pass
/// between two single tiers. The spans are as for [`location_of`].
fn skipped_alignment_warning(
    alignment_name: &str,
    left_label: &str,
    left_clean: bool,
    left_location: Location,
    right_label: &str,
    right_clean: bool,
    right_location: Location,
) -> ParseError {
    let tainted = match (!left_clean, !right_clean) {
        (true, true) => format!("{left_label} and {right_label}"),
        (true, false) => left_label.to_string(),
        (false, true) => right_label.to_string(),
        (false, false) => "an internal parse-health gate".to_string(),
    };

    let mut error = skipped_warning(
        alignment_name,
        &tainted,
        location_of(left_location, Some(right_location)),
    );
    if !left_clean && let Some(left_span) = left_location.span() {
        error.labels.push(ErrorLabel::new(left_span, left_label));
    }
    if !right_clean && let Some(right_span) = right_location.span() {
        error.labels.push(ErrorLabel::new(right_span, right_label));
    }

    error
}

/// The skipped-alignment warning itself: one wording, whoever names the
/// recovered tiers.
fn skipped_warning(
    alignment_name: &str,
    recovered: &str,
    location: impl Into<crate::DiagnosticLocation>,
) -> ParseError {
    ParseError::at_location(
        ErrorCode::AlignmentNotChecked,
        location,
        format!(
            "Tier validation warning: skipped {alignment_name} alignment because {recovered} had parse errors during recovery"
        ),
    )
    .with_suggestion("Fix parse errors in the affected tier(s) first, then rerun validation")
}

/// A tier that parse recovery touched, as a warning names and marks it.
pub(crate) struct RecoveredTier {
    /// How the warning names the tier, such as `%mod tier`.
    pub(crate) label: String,
    /// Where that tier is.
    pub(crate) location: Location,
}

/// The warning that replaces a binding of several tiers when some of them
/// were recovered from parse damage.
///
/// `recovered` lists exactly the recovered tiers, at least one: each is
/// named in the message and marked at its own span. `primary` is where the
/// warning points first (the tier the binding is computed for); when it has
/// no span the first located recovered tier is used.
pub(crate) fn recovered_tiers_warning(
    alignment_name: &str,
    primary: Location,
    recovered: &NonEmptyVec<RecoveredTier>,
) -> ParseError {
    // "A", "A and B", "A, B and C"; the list is nonempty by its type.
    let labels: Vec<&str> = recovered
        .as_slice()
        .iter()
        .map(|tier| tier.label.as_str())
        .collect();
    let names = join_with_and(&labels);

    let location = location_of(
        primary,
        recovered
            .iter()
            .map(|tier| tier.location)
            .find(|location| location.span().is_some()),
    );
    let mut error = skipped_warning(alignment_name, &names, location);
    for tier in recovered {
        if let Some(span) = tier.location.span() {
            error.labels.push(ErrorLabel::new(span, &tier.label));
        }
    }
    error
}
