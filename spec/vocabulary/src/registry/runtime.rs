//! Admission from documented code metadata to current runtime code generation.

use super::{CodeEntry, ErrorKind, Rustdoc, Status, VariantName};
use crate::SpecErrorCode;

/// The status of a code that has an `ErrorCode` variant: every [`Status`]
/// but `deprecated`.
///
/// A separate type so that the policies below, which are only ever asked of
/// a code the binary carries, have no `deprecated` arm to answer: a
/// deprecated code has no variant, so nothing could ask. With the full
/// [`Status`] those arms existed, unreachable, and had to be given an answer
/// anyway.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuntimeStatus {
    /// The rule is implemented; a claim on some example must name the code.
    Implemented,
    /// The rule is not implemented yet; no claim may name the code.
    NotImplemented,
    /// The rule is implemented, but no CHAT input can trigger it.
    UnreachableFromChat,
}

impl RuntimeStatus {
    /// Does the binary actually run this check?
    ///
    /// Only `not_implemented` means unenforced. `unreachable_from_chat` is a
    /// check that EXISTS: it cannot be reached from a `.cha` file but is
    /// reachable from a deserialized model. That is the same judgement the
    /// CLI's old hand-written 43-code list made by omitting it, and it lived
    /// in `SpecStatusGate::as_check_status` until R1 deleted the gate.
    ///
    /// It is deliberately NOT baked into the variants: other callers read
    /// the status with different policies (see
    /// [`Self::excuses_demonstration`]), so a single "is this live" bit
    /// would be wrong for them. This method answers ONE question and says in
    /// its name which.
    #[must_use]
    pub const fn is_enforced(self) -> bool {
        match self {
            Self::NotImplemented => false,
            Self::Implemented | Self::UnreachableFromChat => true,
        }
    }

    /// Does this status excuse a code from being demonstrated by a claim?
    ///
    /// Only `implemented` owes a demonstration: a code nothing enforces, or
    /// one no CHAT input reaches, has no example that could show it firing.
    /// The same set is also what a claim must never name, since a claim the
    /// harness holds shows the code fires. (A deprecated code has no variant,
    /// so no claim can name it at all.)
    #[must_use]
    pub const fn excuses_demonstration(self) -> bool {
        match self {
            Self::Implemented => false,
            Self::NotImplemented | Self::UnreachableFromChat => true,
        }
    }
}

/// A registered diagnostic whose status admits a current `ErrorCode`
/// variant: every status but `deprecated`. A deprecated code keeps its
/// registry entry, so its number and documentation page stay, and has no
/// variant; a number with nothing left to document is `[[retired]]`
/// instead, which keeps it from being reused.
///
/// Its [`Self::status`] is a [`RuntimeStatus`]. There is deliberately no
/// `Deref` to the entry: through one, the entry's own `status()` (a full
/// [`Status`]) would be one coercion away, so the guarantee would rest on
/// method resolution. The entry's other facts are forwarded instead.
#[derive(Clone, Copy, Debug)]
pub struct RuntimeCode<'registry> {
    entry: &'registry CodeEntry,
    status: RuntimeStatus,
}

impl<'registry> RuntimeCode<'registry> {
    /// The one admission: `None` exactly for a deprecated entry.
    pub(super) fn admit(entry: &'registry CodeEntry) -> Option<Self> {
        let status = match entry.status() {
            Status::Deprecated => return None,
            Status::Implemented => RuntimeStatus::Implemented,
            Status::NotImplemented => RuntimeStatus::NotImplemented,
            Status::UnreachableFromChat => RuntimeStatus::UnreachableFromChat,
        };
        Some(Self { entry, status })
    }

    /// The code's status, which is never `deprecated`.
    #[must_use]
    pub const fn status(&self) -> RuntimeStatus {
        self.status
    }

    /// The code (`E241`).
    #[must_use]
    pub fn code(&self) -> &'registry SpecErrorCode {
        self.entry.code()
    }

    /// The `ErrorCode` variant's name.
    #[must_use]
    pub fn variant(&self) -> &'registry VariantName {
        self.entry.variant()
    }

    /// The variant's documentation.
    #[must_use]
    pub fn rustdoc(&self) -> &'registry Rustdoc {
        self.entry.rustdoc()
    }

    /// What the diagnostic is.
    #[must_use]
    pub fn kind(&self) -> ErrorKind {
        self.entry.kind()
    }

    /// The rules the code's rule runs under.
    #[must_use]
    pub fn rules(&self) -> crate::rule_profile::RuleProfile {
        self.entry.rules()
    }
}

#[cfg(test)]
mod tests {
    // Test assertions may unwrap, expect and panic; production code in this
    // crate stays under the workspace's deny of all three.
    #![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

    use super::super::CodeRegistry;

    /// Guards: admitted registry metadata preserves historical entries while runtime generation selects current status.
    /// Kind: policy
    /// Not a type: RuntimeCode excludes historical metadata after admission, while external TOML status values determine the selection policy at that edge.
    /// State: one in-memory registry observation, without generated code, files or processes.
    /// Concurrency: none, one admitted registry owns every borrowed entry.
    #[test]
    fn documented_history_cannot_enter_runtime_generation() {
        let source = "[[code]]\ncode = 'E001'\nvariant = 'Current'\nsummary = 'Current rule.'\nkind = 'Invalidity'\nstatus = 'implemented'\n\n[[code]]\ncode = 'E002'\nvariant = 'Old'\nsummary = 'Historical rule.'\nkind = 'Invalidity'\nstatus = 'deprecated'\n";
        let registry =
            CodeRegistry::parse(source).expect("registered current and historical codes");
        assert_eq!(registry.entries().len(), 2);
        let current: Vec<_> = registry
            .runtime_entries()
            .map(|entry| entry.code().to_string())
            .collect();
        assert_eq!(current, ["E001"]);
    }
}
