//! The participant-role vocabulary of `@Participants` and the `@ID` role
//! field.
//!
//! CHAT names a closed set of roles. [`StandardRole`] is that set, and it is
//! the one list: validation (E532), the speaker-identification mapping and
//! every builder read it, and nothing else in Chatter spells a role name.
//!
//! What a transcript wrote is a [`ParticipantRole`]: a standard role, or a
//! word outside the vocabulary kept as written (`Unsupported`) so the
//! validator can flag it and the file writes back unchanged. A builder that
//! means a role names a [`StandardRole`], so it cannot write one CHAT lacks.
//! Both types come from [`closed_vocabulary!`](crate::closed_vocabulary),
//! like every header vocabulary.
//!
//! References:
//! - <https://talkbank.org/0info/manuals/CHAT.html#Participants_Header>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Role_Field>

use super::ParticipantWord;

crate::closed_vocabulary! {
    /// The role a participant declaration or `@ID` line wrote.
    ///
    /// A standard role, or any other word kept as written for validation to
    /// flag (E532). Never empty: an `@ID` line that leaves its role blank
    /// holds [`RequiredIdField::Blank`](crate::model::RequiredIdField::Blank),
    /// and a `@Participants` entry without a role holds
    /// [`ParticipantDetails::MissingRole`](crate::model::ParticipantDetails::MissingRole).
    ///
    /// Reference: <https://talkbank.org/0info/manuals/CHAT.html#Participants_Header>
    pub enum ParticipantRole;
    /// A role in CHAT's closed participant-role vocabulary.
    ///
    /// The one list of legal roles: a role written in `@Participants` or
    /// `@ID` is valid exactly when it is one of these names, spelled exactly
    /// (case matters).
    known StandardRole, "CHAT participant role" {
    /// `Target_Child`: the child whose language the transcript studies.
    TargetChild => "Target_Child",
    /// `Target_Adult`: the adult whose language the transcript studies.
    TargetAdult => "Target_Adult",
    /// `Child`.
    Child => "Child",
    /// `Mother`.
    Mother => "Mother",
    /// `Father`.
    Father => "Father",
    /// `Brother`.
    Brother => "Brother",
    /// `Sister`.
    Sister => "Sister",
    /// `Sibling`.
    Sibling => "Sibling",
    /// `Grandfather`.
    Grandfather => "Grandfather",
    /// `Grandmother`.
    Grandmother => "Grandmother",
    /// `Relative`.
    Relative => "Relative",
    /// `Participant`.
    Participant => "Participant",
    /// `Therapist`.
    Therapist => "Therapist",
    /// `Informant`.
    Informant => "Informant",
    /// `Subject`.
    Subject => "Subject",
    /// `Investigator`.
    Investigator => "Investigator",
    /// `Partner`.
    Partner => "Partner",
    /// `Boy`.
    Boy => "Boy",
    /// `Girl`.
    Girl => "Girl",
    /// `Adult`.
    Adult => "Adult",
    /// `Teenager`.
    Teenager => "Teenager",
    /// `Male`.
    Male => "Male",
    /// `Female`.
    Female => "Female",
    /// `Visitor`.
    Visitor => "Visitor",
    /// `Friend`.
    Friend => "Friend",
    /// `Playmate`.
    Playmate => "Playmate",
    /// `Caretaker`.
    Caretaker => "Caretaker",
    /// `Environment`.
    Environment => "Environment",
    /// `Group`.
    Group => "Group",
    /// `Unidentified`.
    Unidentified => "Unidentified",
    /// `Uncertain`.
    Uncertain => "Uncertain",
    /// `Other`.
    Other => "Other",
    /// `Text`.
    Text => "Text",
    /// `Media`.
    Media => "Media",
    /// `PlayRole`.
    PlayRole => "PlayRole",
    /// `LENA`.
    Lena => "LENA",
    /// `Justice`.
    Justice => "Justice",
    /// `Attorney`.
    Attorney => "Attorney",
    /// `Doctor`.
    Doctor => "Doctor",
    /// `Nurse`.
    Nurse => "Nurse",
    /// `Student`.
    Student => "Student",
    /// `Teacher`.
    Teacher => "Teacher",
    /// `Host`.
    Host => "Host",
    /// `Guest`.
    Guest => "Guest",
    /// `Leader`.
    Leader => "Leader",
    /// `Member`.
    Member => "Member",
    /// `Narrator`.
    Narrator => "Narrator",
    /// `Speaker`.
    Speaker => "Speaker",
    /// `Audience`.
    Audience => "Audience",
    }
}

impl ParticipantRole {
    /// Read the role word of an `@Participants` entry, which its type
    /// already proves nonempty, as [`Self::from_text`] reads header text.
    #[must_use]
    pub fn from_word(word: &ParticipantWord) -> Self {
        Self::from_non_empty(word)
    }
}

impl AsRef<str> for ParticipantRole {
    /// The role as written.
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

#[cfg(test)]
mod tests {
    use super::{ParticipantRole, StandardRole};

    /// Guards: JSON writes a role as its text and reads it back through the
    ///   one admission: a standard name becomes its standard role, other
    ///   text (another case included) is kept as written and unsupported,
    ///   which E532 relies on; blank text is refused rather than becoming a
    ///   role, and a `StandardRole` admits only a standard name.
    /// Kind: wire
    /// Not a type: external JSON is a string the types cannot constrain
    ///   before it is read.
    /// State: none
    /// Concurrency: none
    #[test]
    fn json_roles_cross_the_same_admission() -> Result<(), Box<dyn std::error::Error>> {
        for (text, standard) in [
            ("Target_Child", Some(StandardRole::TargetChild)),
            ("target_child", None),
            ("Investigatr", None),
        ] {
            let wire = serde_json::to_string(text)?;
            let role: ParticipantRole = serde_json::from_str(&wire)?;
            assert_eq!(role.known(), standard);
            assert_eq!(role.as_str(), text);
            assert_eq!(serde_json::to_string(&role)?, wire);
        }
        assert!(serde_json::from_str::<ParticipantRole>("\"\"").is_err());
        assert_eq!(
            serde_json::from_str::<StandardRole>("\"Target_Child\"")?,
            StandardRole::TargetChild
        );
        assert!(serde_json::from_str::<StandardRole>("\"Investigatr\"").is_err());
        Ok(())
    }
}
