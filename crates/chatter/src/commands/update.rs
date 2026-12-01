//! In-process self-update from the current package's official install receipt.
//!
//! Receipt admission binds the loaded updater to its release source and this
//! executable before it can perform network or installation effects. Source
//! builds and package-manager installs receive a reinstall pointer when their
//! receipt is unavailable. The cargo-dist update facility is experimental.

use axoupdater::{AxoUpdater, AxoupdateError, ReleaseSource, ReleaseSourceType};

/// Where a user reinstalls when in-place self-update is unavailable.
const RELEASES_URL: &str = "https://github.com/TalkBank/chatter/releases/latest";

/// Optional environment variable carrying a GitHub token to lift the
/// unauthenticated GitHub API rate limit (mainly relevant in CI). axoupdater
/// recommends an app-specific name so a stale ambient `GITHUB_TOKEN` cannot
/// interfere.
const GITHUB_TOKEN_ENV: &str = "CHATTER_GITHUB_TOKEN";

/// An updater admitted from a receipt for this executable and release source.
/// No unconfigured updater can reach the update operation through this wrapper.
struct InstalledUpdater<Backend>(Backend);

/// The loaded receipt and its effect remain owned by the same backend.
/// Implementations are private adapters, never caller-supplied closures.
trait UpdateBackend: Sized {
    fn source(&self) -> Option<&ReleaseSource>;
    fn is_this_installation(&self) -> Result<bool, Box<AxoupdateError>>;
    fn install(updater: InstalledUpdater<Self>) -> Result<UpdateOutcome, Box<AxoupdateError>>;
}

#[derive(Debug, PartialEq, Eq)]
enum UpdateOutcome {
    Updated,
    Current,
}

#[derive(Debug, thiserror::Error)]
enum ReceiptError {
    #[error(transparent)]
    Load(Box<AxoupdateError>),
    #[error("the install receipt belongs to another executable installation")]
    OtherInstallation,
    #[error("the install receipt does not identify the official TalkBank/chatter release source")]
    UnexpectedSource,
}

impl From<AxoupdateError> for ReceiptError {
    fn from(error: AxoupdateError) -> Self {
        Self::Load(Box::new(error))
    }
}

impl InstalledUpdater<AxoUpdater> {
    fn load() -> Result<Self, ReceiptError> {
        let mut updater = AxoUpdater::new_for(env!("CARGO_PKG_NAME"));
        updater.load_receipt()?;
        Self::admit(updater)
    }
}

impl<Backend: UpdateBackend> InstalledUpdater<Backend> {
    fn admit(backend: Backend) -> Result<Self, ReceiptError> {
        let official_source = backend.source().is_some_and(|source| {
            matches!(source.release_type, ReleaseSourceType::GitHub)
                && source.owner.eq_ignore_ascii_case("TalkBank")
                && source.name.eq_ignore_ascii_case("chatter")
                && source.app_name == env!("CARGO_PKG_NAME")
        });
        if !official_source {
            return Err(ReceiptError::UnexpectedSource);
        }
        if !backend.is_this_installation().map_err(ReceiptError::Load)? {
            return Err(ReceiptError::OtherInstallation);
        }
        Ok(Self(backend))
    }

    fn run(self) -> Result<UpdateOutcome, Box<AxoupdateError>> {
        Backend::install(self)
    }
}

impl UpdateBackend for AxoUpdater {
    fn source(&self) -> Option<&ReleaseSource> {
        self.source.as_ref()
    }

    fn is_this_installation(&self) -> Result<bool, Box<AxoupdateError>> {
        self.check_receipt_is_for_this_executable()
            .map_err(Box::new)
    }

    fn install(updater: InstalledUpdater<Self>) -> Result<UpdateOutcome, Box<AxoupdateError>> {
        let mut backend = updater.0;
        if let Ok(token) = std::env::var(GITHUB_TOKEN_ENV) {
            backend.set_github_token(&token);
        }
        backend
            .run_sync()
            .map(|result| match result {
                Some(_) => UpdateOutcome::Updated,
                None => UpdateOutcome::Current,
            })
            .map_err(Box::new)
    }
}

/// Run `chatter update`: self-update the running binary in place to the latest
/// release. Return success or a reported failure to the program boundary.
pub fn run_update() -> crate::exit_codes::CommandResult {
    let updater = match InstalledUpdater::load() {
        Ok(updater) => updater,
        Err(err) => {
            eprintln!(
                "chatter update: cannot use an official install receipt for this executable."
            );
            eprintln!(
                "It works for installs from the official chatter installer. If you built from source"
            );
            eprintln!(
                "or used a package manager, update the same way, or reinstall the latest release:"
            );
            eprintln!("  {RELEASES_URL}");
            eprintln!("(details: {err})");
            return Err(crate::exit_codes::ReportedFailure::Input.into());
        }
    };

    match updater.run() {
        Ok(UpdateOutcome::Updated) => outln!("chatter has been updated to the latest release."),
        Ok(UpdateOutcome::Current) => outln!("chatter is already up to date."),
        Err(err) => {
            eprintln!("chatter update: self-update failed: {err}");
            eprintln!("You can reinstall the latest release from:");
            eprintln!("  {RELEASES_URL}");
            return Err(crate::exit_codes::ReportedFailure::Input.into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, rc::Rc};

    #[derive(Debug, PartialEq, Eq)]
    enum Effect {
        Source,
        Installation,
        Install,
    }

    enum Installation {
        Current,
        Other,
        Unreadable,
    }

    struct ScriptedUpdater {
        source: Option<ReleaseSource>,
        installation: Installation,
        outcome: Result<UpdateOutcome, Box<AxoupdateError>>,
        effects: Rc<RefCell<Vec<Effect>>>,
    }

    impl ScriptedUpdater {
        fn official() -> Self {
            Self {
                source: Some(ReleaseSource {
                    release_type: ReleaseSourceType::GitHub,
                    owner: "tAlKbAnK".into(),
                    name: "cHaTtEr".into(),
                    app_name: env!("CARGO_PKG_NAME").into(),
                }),
                installation: Installation::Current,
                outcome: Ok(UpdateOutcome::Current),
                effects: Rc::new(RefCell::new(Vec::new())),
            }
        }
    }

    fn observation_error() -> AxoupdateError {
        AxoupdateError::Io(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "scripted effect refusal",
        ))
    }

    impl UpdateBackend for ScriptedUpdater {
        fn source(&self) -> Option<&ReleaseSource> {
            self.effects.borrow_mut().push(Effect::Source);
            self.source.as_ref()
        }

        fn is_this_installation(&self) -> Result<bool, Box<AxoupdateError>> {
            self.effects.borrow_mut().push(Effect::Installation);
            match self.installation {
                Installation::Current => Ok(true),
                Installation::Other => Ok(false),
                Installation::Unreadable => Err(Box::new(observation_error())),
            }
        }

        fn install(updater: InstalledUpdater<Self>) -> Result<UpdateOutcome, Box<AxoupdateError>> {
            updater.0.effects.borrow_mut().push(Effect::Install);
            updater.0.outcome
        }
    }

    /// Guards: Receipt admission stops at the first unestablished source or installation fact.
    /// Kind: policy
    /// Not a type: InstalledUpdater privately retains the exact loaded backend after consuming
    ///   admission. Execution consumes that owner. Raw release fields and fallible executable
    ///   observations remain external values. This matrix pins official case folding, exact
    ///   package spelling and effect ordering before any admitted execution can exist.
    /// State: A shared typed effect double carries one source, installation observation and
    ///   scripted result. Its owned log qualifies ordering without filesystem or network effects.
    /// Concurrency: Each case owns its Rc log on the test thread, without global state.
    #[test]
    fn receipt_admission_observes_each_dependency_once() {
        enum Refusal {
            Source,
            Other,
            Unreadable,
        }
        let official = ScriptedUpdater::official();
        let source = official.source.as_ref().expect("authored source");
        let sources = [
            None,
            Some(ReleaseSource {
                owner: "other".into(),
                ..source.clone()
            }),
            Some(ReleaseSource {
                name: "other".into(),
                ..source.clone()
            }),
            Some(ReleaseSource {
                app_name: "TALKBANK-CHATTER".into(),
                ..source.clone()
            }),
            Some(ReleaseSource {
                release_type: ReleaseSourceType::Axo,
                ..source.clone()
            }),
        ];
        let sources = sources.into_iter().map(|source| {
            let mut backend = ScriptedUpdater::official();
            backend.source = source;
            (backend, Refusal::Source)
        });
        let installations = [
            (Installation::Other, Refusal::Other),
            (Installation::Unreadable, Refusal::Unreadable),
        ]
        .into_iter()
        .map(|(installation, refusal)| {
            let mut backend = ScriptedUpdater::official();
            backend.installation = installation;
            (backend, refusal)
        });
        let cases = sources.chain(installations);
        for (backend, refusal) in cases {
            let effects = Rc::clone(&backend.effects);
            match (InstalledUpdater::admit(backend), refusal) {
                (Err(ReceiptError::UnexpectedSource), Refusal::Source) => {
                    assert_eq!(*effects.borrow(), [Effect::Source]);
                }
                (Err(ReceiptError::OtherInstallation), Refusal::Other) => {
                    assert_eq!(*effects.borrow(), [Effect::Source, Effect::Installation]);
                }
                (Err(ReceiptError::Load(error)), Refusal::Unreadable) => {
                    assert!(matches!(*error, AxoupdateError::Io(ref error)
                        if error.kind() == std::io::ErrorKind::PermissionDenied));
                    assert_eq!(*effects.borrow(), [Effect::Source, Effect::Installation]);
                }
                _ => panic!("admission did not preserve the authored refusal"),
            }
        }
    }

    /// Guards: An admitted updater consumes its retained effect and preserves the update result.
    /// Kind: contract
    /// Not a type: Consuming InstalledUpdater prevents repeated execution and receipt substitution.
    ///   The real updater can report installed, current or failure. These effect results and their
    ///   ordering remain runtime observations after the source and installation proof is carried.
    /// State: The typed effect double returns each authored outcome with an owned effect log.
    ///   No executable replacement, credentials, filesystem or network resources are used.
    /// Concurrency: Each case has an independent Rc log and no shared mutable environment.
    #[test]
    fn admitted_execution_preserves_its_owned_outcome() {
        for outcome in [
            Ok(UpdateOutcome::Updated),
            Ok(UpdateOutcome::Current),
            Err(Box::new(observation_error())),
        ] {
            let mut backend = ScriptedUpdater::official();
            backend.outcome = outcome;
            let expected = backend
                .outcome
                .as_ref()
                .map(|outcome| match outcome {
                    UpdateOutcome::Updated => "updated",
                    UpdateOutcome::Current => "current",
                })
                .map_err(ToString::to_string);
            let effects = Rc::clone(&backend.effects);
            let result = InstalledUpdater::admit(backend)
                .expect("official current receipt")
                .run();
            let observed = result
                .map(|outcome| match outcome {
                    UpdateOutcome::Updated => "updated",
                    UpdateOutcome::Current => "current",
                })
                .map_err(|error| error.to_string());
            assert_eq!(observed, expected);
            assert_eq!(
                *effects.borrow(),
                [Effect::Source, Effect::Installation, Effect::Install]
            );
        }
    }
}
