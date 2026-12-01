//! File-send API for opening CHAT files in CLAN.
//!
//! # Related CHAT Manual Sections
//!
//! - <https://talkbank.org/0info/manuals/CHAT.html#File_Format>
//! - <https://talkbank.org/0info/manuals/CHAT.html#Utterances>

use std::ffi::CString;
use std::os::raw::c_long;

use crate::error::{Error, Result};
use crate::ffi;

/// Send file information to CLAN application.
///
/// This function performs a complete workflow to communicate with CLAN:
/// 1. Validates all parameters
/// 2. Launches CLAN if not already running (platform-specific)
/// 3. Sends file path, cursor position, and optional message to CLAN
///
/// The API has no caller-owned context, but Windows calls share a message file
/// without synchronization. Do not overlap sends; a caller-local lock cannot
/// coordinate other processes using that file. The combined formatted request
/// can be truncated by the C implementation's fixed buffer.
/// Oversized Windows message-file destinations are refused before file opening;
/// the launch attempt may already have happened.
/// Windows notification follows only a successful message-file write and close.
/// Write/close failure is reported as send failure and may leave partial bytes.
///
/// # Arguments
///
/// * `timeout` - Seconds for selected platform waits, not an end-to-end deadline.
///   Nonpositive values select platform defaults. macOS launch does not use
///   this limit. Windows launch waits separately; window lookup and notification
///   share a post-publication budget (default 30 seconds). Positive values above
///   4,294,967 seconds are refused before publication, possibly after launch.
///   Windows ignores the notification timeout for a target on the calling
///   thread's queue. Failure does not establish whether CLAN acted.
///
/// * `file_path` - Path to the .cha file to open in CLAN. Must be non-empty.
///   Can be absolute or relative (relative to CLAN's working directory).
///
/// * `line_number` - Requested 1-based line number, admitted in `1..=1_000_000`.
///
/// * `column_number` - Requested 1-based column number, admitted in `1..=10_000`.
///
/// * `message` - Optional error/status message to display in CLAN.
///   Typical use: error descriptions, warnings.
///
/// # Returns
///
/// * `Ok(())` - The bridge reported transport success; GUI navigation is not verified.
/// * `Err(Error)` - Operation failed with specific error details
///
/// # Platform Support
///
/// * **macOS**: Apple Events and Launch Services implementation
/// * **Windows**: Win32/message-file implementation, with the coordination and
///   installation-query limits described here and in [`crate::is_clan_available`]
/// * **Linux**: Returns `Err(Error::UnsupportedPlatform)`
///
/// A reported failure can follow partial external effects. Retrying is not an
/// exactly-once delivery mechanism; assess whether duplicate GUI requests are
/// acceptable before using the retry example below. No latency bound is promised.
///
/// # Examples
///
/// ```rust,no_run
/// use send2clan::send_to_clan;
///
/// // Basic usage
/// send_to_clan(30, "/path/to/file.cha", 42, 15, Some("Syntax error"))?;
///
/// // Without error message
/// send_to_clan(30, "/path/to/file.cha", 1, 1, None)?;
///
/// // With custom timeout
/// send_to_clan(60, "/path/to/file.cha", 10, 5, Some("Warning"))?;
/// # Ok::<(), send2clan::Error>(())
/// ```
///
/// # Example with error handling and retry
///
/// ```rust,no_run
/// use send2clan::{send_to_clan, Error};
/// use std::thread;
/// use std::time::Duration;
///
/// let mut retries = 3;
/// loop {
///     match send_to_clan(30, "/path/to/file.cha", 42, 15, Some("Error")) {
///         Ok(()) => {
///             println!("Success!");
///             break;
///         }
///         Err(e) if e.is_recoverable() && retries > 0 => {
///             eprintln!("Retrying after error: {}", e);
///             retries -= 1;
///             thread::sleep(Duration::from_secs(1));
///         }
///         Err(e) => {
///             eprintln!("Failed: {}", e);
///             return Err(e);
///         }
///     }
/// }
/// # Ok::<(), send2clan::Error>(())
/// ```
///
/// # Errors
///
/// Returns [`Error::NulByteInString`](crate::Error::NulByteInString) when
/// `file_path` or `message` contains a NUL byte, and the library's error when
/// CLAN cannot be launched, reached or sent the request in time.
// Reason: send2clan C library FFI; this crate's safe API wraps each call.
#[allow(unsafe_code)]
pub fn send_to_clan(
    timeout: c_long,
    file_path: &str,
    line_number: i32,
    column_number: i32,
    message: Option<&str>,
) -> Result<()> {
    let file_path_c = CString::new(file_path)?;
    let message_c = message.map(CString::new).transpose()?;

    let result = unsafe {
        ffi::send2clan(
            timeout,
            file_path_c.as_ptr(),
            line_number,
            column_number,
            message_c.as_ref().map_or(std::ptr::null(), |c| c.as_ptr()),
        )
    };

    if result == 0 {
        Ok(())
    } else {
        Err(Error::from_code(result))
    }
}

/// Canonical CLAN Apple-Event timeout (seconds) for "open this file at this
/// location" requests.
///
/// The CLI/TUI has always passed `30`. Exposing it as a shared constant lets
/// every surface (CLI and desktop GUI) issue the byte-identical request the
/// working CLI does, instead of each picking its own timeout (the desktop GUI
/// previously passed a different value and diverged).
pub const OPEN_LOCATION_TIMEOUT_SECS: c_long = 30;

/// Open `file_path` in CLAN at an already-resolved CLAN line/column, asking CLAN
/// to highlight `message`.
///
/// Thin convenience over [`send_to_clan`] that fixes the canonical
/// [`OPEN_LOCATION_TIMEOUT_SECS`] timeout, so every caller issues identical
/// parameters and the surfaces cannot drift apart. Convert a `ParseError`
/// location into CLAN coordinates with `talkbank_model::resolve_clan_location`
/// first, then pass the resulting line/column and the error's message here.
///
/// # Errors
///
/// Returns the error [`send_to_clan`] returns.
pub fn open_location_in_clan(
    file_path: &str,
    clan_line: i32,
    clan_column: i32,
    message: &str,
) -> Result<()> {
    send_to_clan(
        OPEN_LOCATION_TIMEOUT_SECS,
        file_path,
        clan_line,
        clan_column,
        Some(message),
    )
}
