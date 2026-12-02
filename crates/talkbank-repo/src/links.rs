//! Symbolic links for tests of link policy.
//!
//! Chatter's link policy (refuse a symlinked output, follow or skip links in a
//! walk, never follow a dangling link) is portable code, and its tests run on
//! every platform. Creating a link is not: the standard library has no
//! portable call, and Windows needs to know whether the target is a file or a
//! directory, even when the target does not exist. The `symlink` crate holds
//! that per-platform choice, so neither this module nor the tests carry
//! platform code; this module is the one place tests create a link.
//!
//! On Windows, creating a symbolic link needs Developer Mode or the
//! corresponding privilege; hosted CI runners have it.

use std::io;
use std::path::Path;

/// Make `link` a symbolic link to `target`, a file or a file name that does
/// not exist (a dangling link).
pub fn to_file(target: impl AsRef<Path>, link: impl AsRef<Path>) -> io::Result<()> {
    symlink::symlink_file(target, link)
}

/// Make `link` a symbolic link to the directory `target`, which may not exist
/// (a dangling link).
pub fn to_directory(target: impl AsRef<Path>, link: impl AsRef<Path>) -> io::Result<()> {
    symlink::symlink_dir(target, link)
}
