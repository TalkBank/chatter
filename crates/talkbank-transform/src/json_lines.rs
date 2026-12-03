//! JSON Lines output: one serialized record per line, the shape every
//! `--format json` report of the Chatter binaries writes (`chatter validate`,
//! `chatter-languages`).

use std::borrow::Cow;
use std::path::Path;

use serde::Serialize;

/// A path as a JSON record carries it: text for the reader, never a key.
// Reason: the JSON records carry the host path as text for the reader, never as a key.
#[allow(clippy::disallowed_methods)]
#[must_use]
pub fn wire_path(path: &Path) -> Cow<'_, str> {
    path.to_string_lossy()
}

/// Write `record` as one JSON line to `out`, serialized straight into it (no
/// intermediate string).
///
/// # Errors
/// A serialization or write failure.
pub fn write_json_line(
    out: &mut impl std::io::Write,
    record: &impl Serialize,
) -> std::io::Result<()> {
    serde_json::to_writer(&mut *out, record).map_err(std::io::Error::from)?;
    out.write_all(b"\n")
}
