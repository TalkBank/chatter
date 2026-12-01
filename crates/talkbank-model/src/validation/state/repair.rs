//! Input-rejection planning and application keep one original model through completion.

use super::ValidationFailure;
use crate::{ChatFile, ParseError};

/// Input rejection retaining its model and the complete validation record.
/// Planning consumes this owner before any editing authority is available.
///
/// Guards: rejected input cannot enter mutable repair before a plan is retained.
/// Kind: contract
/// Not a type: this downstream compiler control pins the planning prerequisite of the public repair API.
/// State: an isolated caller compiles with a rejected input parameter.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0599
/// fn edit(rejected: talkbank_model::validation::RejectedChatFile) {
///     let _ = rejected.document_mut();
/// }
/// ```
#[derive(Debug)]
pub struct RejectedChatFile {
    failure: ValidationFailure,
}

impl RejectedChatFile {
    pub(super) const fn new(failure: ValidationFailure) -> Self {
        Self { failure }
    }

    /// Read the original model, policy, name, reason and findings together.
    #[must_use]
    pub const fn validation_failure(&self) -> &ValidationFailure {
        &self.failure
    }

    /// Derive a repair plan against the original immutable rejected model.
    /// Findings move into the plan callback. Only a completed plan receives
    /// ownership of the corresponding editing draft.
    pub fn plan<Plan, E>(
        self,
        planner: impl FnOnce(&ChatFile, Vec<ParseError>) -> Result<Plan, E>,
    ) -> Result<PlannedChatRepair<Plan>, E> {
        let (document, diagnostics) = self.failure.into_repair_parts();
        let plan = planner(&document, diagnostics)?;
        Ok(PlannedChatRepair {
            edit: crate::ChatFileEdit::new(*document, Vec::new()),
            plan,
        })
    }
}

/// Original rejected input and its completed plan, awaiting consuming application.
/// The mutable draft is borrowed only inside the application callback.
///
/// Guards: a repair callback cannot retain mutable draft access after completion.
/// Kind: contract
/// Not a type: this compiler control pins the callback borrow lifetime while generic plan payloads evolve.
/// State: an isolated caller compiles with a unit repair plan and no resources.
/// Concurrency: none, the compiler checks one caller.
///
/// ```compile_fail,E0521
/// fn leak(planned: talkbank_model::validation::PlannedChatRepair<()>) {
///     let mut escaped = None;
///     let _: Result<_, talkbank_model::RefusedChatEdit> = planned.apply(|edit, _| {
///         escaped = Some(edit);
///         Ok(())
///     });
/// }
/// ```
#[derive(Debug)]
pub struct PlannedChatRepair<Plan> {
    edit: crate::ChatFileEdit,
    plan: Plan,
}

impl<Plan> PlannedChatRepair<Plan> {
    /// Apply the owned plan to its original draft and complete edit admission.
    /// Callback errors propagate before completion. Recovery refusal retains
    /// the candidate in the caller's error through `From<RefusedChatEdit>`.
    pub fn apply<E>(
        mut self,
        apply: impl FnOnce(&mut crate::ChatFileEdit, Plan) -> Result<(), E>,
    ) -> Result<crate::ErrorFreeChatFile<crate::EditedChatFile>, E>
    where
        E: From<crate::RefusedChatEdit>,
    {
        apply(&mut self.edit, self.plan)?;
        self.edit.admit().map_err(E::from)
    }
}
