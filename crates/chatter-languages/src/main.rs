//! `chatter-languages`: audit CHAT transcripts' language labels against a
//! language detector.
//!
//! Its own binary, beside `chatter` (Franklin, 2026-12-03): the detector
//! (the `lingua` crate) compiles its language models in, about 210 MB, and
//! `chatter` stays small for everyone who does not audit languages. The
//! audit is the `talkbank_language_audit` library; this binary parses the
//! arguments, runs it over the files ([`audit`]) and maps the result to an
//! exit status with the same meanings `chatter` uses.

use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, ValueEnum};

mod audit;

/// Write one formatted line to standard output, returning a failed write as
/// [`Stop::Output`] from the enclosing function.
macro_rules! outln {
    () => {
        $crate::write_stdout(format_args!("\n"))?
    };
    ($($arg:tt)*) => {
        $crate::write_stdout(format_args!("{}\n", format_args!($($arg)*)))?
    };
}
pub(crate) use outln;

/// Compare transcripts' language labels with what a language detector says
/// (experimental).
///
/// Groups each utterance's words into runs that share one resolved language
/// (the primary @Languages language by default, or a precode, @s mark or
/// span) and asks a language detector which declared language each run is
/// in. Reports a file whose unmarked lines are clearly in another declared
/// language (default-language-mismatch: a reversed @Languages order), whose
/// unmarked lines no declared language clearly holds
/// (mixed-default-language), whose unmarked lines are clearly in a language
/// it does not declare (undeclared-language), and marked runs confidently in
/// another declared language (tag-mismatch). Runs too short to judge,
/// languages the detector cannot separate (zho and yue), languages it does
/// not model and possibly romanized text are reported as abstentions. Reads
/// only.
#[derive(Debug, Parser)]
#[command(
    name = "chatter-languages",
    version,
    long_version = concat!(env!("CARGO_PKG_VERSION"), " (build ", env!("BUILD_HASH"), ")"),
    after_help = "Exit codes:\n  0    Every file was audited, whatever it found\n  1    A file could not be audited, or output could not be written\n  2    Invalid arguments\n  3    Internal failure (parser, worker)"
)]
struct Args {
    /// CHAT file(s) or directories
    #[arg(required = true)]
    path: Vec<PathBuf>,

    /// Output format: a per-file report; one JSON object per file and a
    /// summary object per line; or, with `precodes` or `unmarked`, a reading
    /// of every `[- code]` precoded utterance, or of every utterance with no
    /// precode, or with `orders`, a comparison of every `@Languages` order,
    /// or with `shortcuts`, every bare `@s` word under the transcriber's and
    /// the proposed order, instead of the file checks
    #[arg(long, value_enum, default_value_t = Format::Text)]
    format: Format,

    /// Number of parallel jobs (default: number of CPUs). At least 1:
    /// `--jobs 0` is a usage error. The report is in input order whatever
    /// the count.
    #[arg(short, long)]
    jobs: Option<NonZeroUsize>,
}

/// How the report is written.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub(crate) enum Format {
    /// A per-file report for a person
    Text,
    /// One JSON object per file and a summary, one per line
    Json,
    /// Per precode, one JSON object per file and a summary, one per line:
    /// in the file record's `items`, for each `[- code]` precoded utterance,
    /// its main tier's line, the precode's code and its role in `@Languages`
    /// (`primary` is a redundant precode, E780; `null` for a code the header
    /// does not declare), the words it governs, what the detectors read them as (`named`,
    /// `other_declared`, `undeclared`, `not_confident` or `not_judged` with
    /// the reason) and the evidence that gives (`confirmed`, `contradicted`,
    /// `unjudged`). The file's record (`type: precodes`) carries the digest
    /// of the bytes judged; it is the input of `chatter experimental
    /// transform drop-redundant-precodes --vetting`
    Precodes,
    /// Per unmarked utterance, one JSON object per file and a summary, one
    /// per line: in the file record's `items`, for each utterance with no
    /// `[- code]` precode, its main
    /// tier's line, the words in the primary language it claims by default,
    /// what the detectors read them as against that primary (`named` is the
    /// primary; `other_declared`, `undeclared`, `not_confident`,
    /// `not_judged` with the reason) and the evidence that gives
    /// (`in_force`, `declared` with the code, `other`, `unjudged`). The
    /// file's record (`type: unmarked`) carries the digest of the bytes
    /// judged and the primary. It only proposes: a person reads each
    /// candidate in context, and their recorded decisions, bound to the
    /// same digest, are what `chatter experimental transform tag-languages
    /// --decisions` applies
    Unmarked,
    /// Per `@Languages` order, one JSON object per file and a summary, one
    /// per line: the transcriber's order and every other choice of first
    /// and second code (the codes not chosen keep the transcriber's
    /// relative order), each with the unmarked runs and bare `@s` words the
    /// detector judged under it, how many it contradicts, the unjudged ones
    /// by reason, and whether its counts are comparable; then the proposal:
    /// `reorder` when the default-language check finds the transcriber's
    /// order a mismatch and the orders with the fewest contradicted
    /// computed languages have fewer than the transcriber's and one is
    /// chosen (the only one, or among several with one first code the one
    /// that moves only that code to the front), or `stands` with the reason
    /// (`fewest`, `not_clearly_wrong`, `tied`, `too_few_judged`,
    /// `transcriber_not_comparable`).
    /// The file's record (`type: orders`) carries the digest of the bytes
    /// judged. It only proposes: a person decides
    Orders,
    /// Per bare `@s` word, one JSON object per file and a summary, one per
    /// line: in the file record's `items`, for each word governed by a bare
    /// `@s` (its own `word@s`, or an enclosing `<...> [@s]` span), its main
    /// tier's line, the word, the `scope` (`word` or `span`), what it is
    /// under the transcriber's order and under the proposed one (the
    /// utterance's language, the language the word resolves to or
    /// `unresolved`, and how the detector's reading fares against it), and
    /// what the detector read (`read` with the language and confidence, or
    /// `not_judged` with the reason). The file's record (`type: shortcuts`)
    /// carries the digest of the bytes judged, the `orders` proposal and the
    /// proposed order
    Shortcuts,
}

/// Why a run did not end cleanly, already reported on standard error.
#[derive(Debug)]
pub(crate) enum Stop {
    /// The input was refused, or a file could not be audited: exit 1.
    Refused,
    /// The tool failed (the parser, a worker): exit 3.
    Internal,
    /// Standard output could not be written: exit 1, silently for a closed
    /// pipe (`chatter-languages ... | head`).
    Output(std::io::Error),
}

/// What a step of the run returns.
pub(crate) type Outcome<T = ()> = Result<T, Stop>;

/// Write `args` to standard output.
pub(crate) fn write_stdout(args: std::fmt::Arguments<'_>) -> Outcome {
    use std::io::Write;
    let mut stdout = std::io::stdout().lock();
    stdout
        .write_fmt(args)
        .and_then(|()| stdout.flush())
        .map_err(Stop::Output)
}

/// The one message for a parser that cannot be made.
pub(crate) fn parser_init_failed(error: &impl std::fmt::Debug) -> String {
    format!("parser initialization failed: {error:?}")
}

fn main() -> ExitCode {
    let args = Args::parse();
    match audit::run_language_audit(&args.path, args.format, args.jobs) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Stop::Refused) => ExitCode::from(1),
        Err(Stop::Internal) => ExitCode::from(3),
        Err(Stop::Output(error)) => {
            if error.kind() != std::io::ErrorKind::BrokenPipe {
                eprintln!("chatter-languages: cannot write to standard output: {error}");
            }
            ExitCode::from(1)
        }
    }
}
