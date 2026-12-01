//! The checked-in fixture populations the native-AST tests read: one entry
//! per blank-line-separated block, `#` lines skipped, each entry ending in
//! one newline. The integration target splits the same files the same way
//! in its own `fixture_utils`; the two read the same bytes, and the
//! snapshots of both pin what each entry is.

/// The entries of `tests/fixtures/<name>.txt`, at least one.
pub(super) fn load_fixture(name: &str) -> Vec<String> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(format!("{name}.txt"));
    let content = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("could not read fixture {}: {error}", path.display()));
    let mut entries = Vec::new();
    let mut current = String::new();
    for line in content.lines().filter(|line| !line.starts_with('#')) {
        if line.is_empty() {
            if !current.is_empty() {
                current.push('\n');
                entries.push(std::mem::take(&mut current));
            }
        } else {
            if !current.is_empty() {
                current.push('\n');
            }
            current.push_str(line);
        }
    }
    if !current.is_empty() {
        current.push('\n');
        entries.push(current);
    }
    assert!(
        !entries.is_empty(),
        "fixture {} contains no entries",
        path.display()
    );
    entries
}
