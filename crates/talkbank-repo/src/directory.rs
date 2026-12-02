//! Directory listings for tests of file publication.
//!
//! A publication test shows that nothing was left behind (no temporary file,
//! no stray copy) by comparing a directory's names before and after, without
//! knowing the random part of any temporary name. This is the one listing
//! those tests share.

use std::io;
use std::path::Path;

/// Every name in `directory`, sorted.
///
/// # Errors
///
/// When the directory cannot be read, or a name is not Unicode (test
/// directories hold only names the test chose).
pub fn sorted_names(directory: &Path) -> io::Result<Vec<String>> {
    let mut names = std::fs::read_dir(directory)?
        .map(|entry| {
            entry?.file_name().into_string().map_err(|name| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("a name in a test directory is not Unicode: {name:?}"),
                )
            })
        })
        .collect::<io::Result<Vec<String>>>()?;
    names.sort();
    Ok(names)
}
