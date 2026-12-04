//! # Markdown Documentation Generator
//!
//! Generates the published error documentation: one page per rule directory
//! (`spec/rules/<code>/`) and the index of every code.
//!
//! Each page surfaces the code's implementation status from the registry as a
//! visible badge so researchers can tell at a glance whether the validator
//! actually enforces the documented check.

use std::borrow::Cow;

use crate::spec::rule_page::{RuleFiles, RulePage};
use talkbank_spec_vocabulary::Status;
use talkbank_spec_vocabulary::rule_profile::RuleProfile;

/// The status a reader sees, derived once from the registry's facts for a code.
#[derive(Clone, Copy)]
enum PublishedStatus {
    Active,
    OptIn(&'static str),
    Planned,
    InternalOnly,
    Deprecated,
}

impl PublishedStatus {
    /// From the registry's status and rule profile for a code.
    fn of(status: Status, rules: RuleProfile) -> Self {
        match status {
            Status::Implemented => match rules.cli_flag() {
                Some(flag) => Self::OptIn(flag),
                None => Self::Active,
            },
            Status::NotImplemented => Self::Planned,
            Status::UnreachableFromChat => Self::InternalOnly,
            Status::Deprecated => Self::Deprecated,
        }
    }

    fn badge(self) -> Cow<'static, str> {
        match self {
            Self::Active => Cow::Borrowed("✅ Active"),
            Self::OptIn(flag) => Cow::Owned(format!("✅ Active (requires `{flag}`)")),
            Self::Planned => Cow::Borrowed("⏳ Planned"),
            Self::InternalOnly => Cow::Borrowed("✅ Active (not reachable from CHAT)"),
            Self::Deprecated => Cow::Borrowed(Status::Deprecated.as_str()),
        }
    }

    const fn icon(self) -> &'static str {
        match self {
            Self::Active | Self::InternalOnly => "✅",
            Self::OptIn(_) => "🔧",
            Self::Planned => "⏳",
            Self::Deprecated => "?",
        }
    }
}

/// The legend the index prints beside the glyphs it explains.
const LEGEND: &str = "Status: ✅ = active in the validator, 🔧 = active only when its rule option is enabled, ⏳ = documented but not yet enforced, ? = deprecated.\n\n";

/// The index of every code, one row per rule page, in code order.
///
/// Takes the SAME pages `build_error_docs` generates the per-code pages from,
/// so a row cannot describe one page and link to another.
pub fn generate_error_index(pages: &[RulePage]) -> String {
    let mut output = String::new();
    output.push_str("# CHAT Error Reference\n\n");
    output.push_str("Every error and warning code, in code order. Follow a code for its\n");
    output.push_str("description, its examples, and the CHAT rule it enforces.\n\n");
    output.push_str(LEGEND);

    output.push_str("| Code | Name | Kind | Status |\n");
    output.push_str("|------|------|------|--------|\n");
    let mut rows: Vec<&RulePage> = pages.iter().collect();
    rows.sort_by(|left, right| left.code().cmp(right.code()));
    for page in rows {
        output.push_str(&format!(
            "| [{}]({}.md) | {} | {} | {} |\n",
            page.code(),
            page.code(),
            page.title(),
            page.kind(),
            PublishedStatus::of(page.status(), page.rules()).icon(),
        ));
    }
    output.push('\n');

    output
}

/// `text` as Markdown shows it: line breaks, not line-ending bytes. A text
/// written with CR or CRLF endings is displayed with LF, and a note saying so
/// goes to `output` first, since rendering a raw CR would hide lone-CR line
/// structure and leave control characters in the published page.
fn display_line_breaks<'text>(
    text: &'text str,
    output: &mut String,
) -> std::borrow::Cow<'text, str> {
    if text.contains('\r') {
        output.push_str(
            "> Line endings are displayed as LF; the file preserves the original bytes.\n\n",
        );
        std::borrow::Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        std::borrow::Cow::Borrowed(text)
    }
}

/// The page of a code: its `spec/rules/<code>/README.md` as written,
/// its status from the registry, then every example file in the table's
/// order, so a reader who follows a diagnostic's link sees the reason, the
/// claims and the files without leaving the page.
pub fn generate_rule_page(page: &RulePage) -> String {
    let status = PublishedStatus::of(page.status(), page.rules());
    let mut output = String::new();
    output.push_str(&published_links(page.page().trim_end()));
    output.push_str(&format!("\n\n**Status**: {}\n\n", status.badge()));
    let files = match page.files() {
        RuleFiles::Examples(files) => files,
        // A code no CHAT input reaches has no files, and its page says why.
        RuleFiles::Unreachable => return output,
    };
    output.push_str("## The files\n\n");
    output.push_str(
        "Each file is a complete CHAT file; the table above is what Chatter must report for it.\n\n",
    );
    for file in files {
        output.push_str(&format!("### `{}`\n\n", file.path));
        let displayed = display_line_breaks(&file.text, &mut output);
        output.push_str(&format!("```chat\n{displayed}"));
        if !displayed.ends_with('\n') {
            output.push('\n');
        }
        output.push_str("```\n\n");
    }
    output
}

/// A rule page links another rule's page by the path between two rule
/// directories, `../<CODE>/README.md`, which resolves under `spec/rules/`.
/// The published copy sits in `docs/errors/` beside the others as
/// `<CODE>.md`, so each such link target is rewritten to that sibling; the
/// rest of the page is copied as written.
fn published_links(page: &str) -> Cow<'_, str> {
    const OPEN: &str = "](../";
    const CLOSE: &str = "/README.md)";
    if !page.contains(OPEN) {
        return Cow::Borrowed(page);
    }
    let mut output = String::with_capacity(page.len());
    let mut rest = page;
    while let Some(at) = rest.find(OPEN) {
        let (before, after) = rest.split_at(at + OPEN.len());
        let code = after.find(CLOSE).map(|end| &after[..end]).filter(|code| {
            !code.is_empty() && code.bytes().all(|byte| byte.is_ascii_alphanumeric())
        });
        match code {
            Some(code) => {
                // `before` ends with `](../`; the sibling keeps only `](`.
                output.push_str(&before[..before.len() - "../".len()]);
                output.push_str(code);
                output.push_str(".md)");
                rest = &after[code.len() + CLOSE.len()..];
            }
            None => {
                output.push_str(before);
                rest = after;
            }
        }
    }
    output.push_str(rest);
    Cow::Owned(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::{Context, Result};
    use talkbank_spec_vocabulary::registry::CodeRegistry;

    /// Guards: Readable Markdown preserves an explanation for the authored carriage-return example.
    /// Kind: wire
    /// Not a type: Source admission retains example bytes. The output still needs real line
    ///   breaks and an explanation that distinguishes the display from the original fixture.
    /// State: Reads the checked-in E747 spec and renders it in memory.
    /// Concurrency: The checkout is immutable and each test owns its rendered page.
    #[test]
    fn carriage_return_examples_render_as_readable_markdown() -> Result<()> {
        let registry = crate::test_registry::declaring(&[("E747", Status::Implemented)])?;
        let root = talkbank_repo::root()?;
        let page = crate::spec::rule_page::RulePage::load(
            &root.as_path().join("spec/rules/E747"),
            &registry,
        )?;
        let crate::spec::rule_page::RuleFiles::Examples(files) = page.files() else {
            anyhow::bail!("E747 lists example files");
        };
        assert!(files.iter().any(|file| file.text.contains('\r')));
        let rendered = generate_rule_page(&page);
        assert!(
            !rendered.contains('\r'),
            "Markdown must use display line breaks"
        );
        assert!(rendered.contains("the file preserves the original bytes"));
        Ok(())
    }

    /// Guards: a rule page's link to another rule's page, written as the path between two
    ///   `spec/rules/` directories, resolves in the published `docs/errors/` copy (E529's link to
    ///   E555 and W780's to W257 pointed above the directory there); other links are copied as
    ///   written.
    /// Kind: wire
    /// Not a type: the link is prose an author writes in Markdown; the published page is text a
    ///   reader's viewer resolves, and the rewrite acts on that text.
    /// State: Reads the checked-in E529 spec and renders it in memory.
    /// Concurrency: Only reads the checked-in spec directory; the rendered page and the rewritten
    ///   sample text are values this test alone holds.
    #[test]
    fn rule_links_resolve_in_the_published_directory() -> Result<()> {
        let registry = crate::test_registry::declaring(&[("E529", Status::Implemented)])?;
        let root = talkbank_repo::root()?;
        let page = crate::spec::rule_page::RulePage::load(
            &root.as_path().join("spec/rules/E529"),
            &registry,
        )?;
        assert!(page.page().contains("](../E555/README.md)"));
        let rendered = generate_rule_page(&page);
        assert!(rendered.contains("](E555.md)"), "{rendered}");
        assert!(!rendered.contains("](../"), "{rendered}");
        assert_eq!(
            published_links("[a](../notes/guide.md) [b](https://example.org/README.md)"),
            "[a](../notes/guide.md) [b](https://example.org/README.md)"
        );
        Ok(())
    }

    /// Guards: Each enforcement state agrees across the rendered code page and index.
    /// Kind: wire
    /// Not a type: PublishedStatus carries the selected policy. The emitted flag, status
    ///   badge and index glyph must still convey that same policy to readers.
    /// State: One admitted registry with three codes and a private directory of three rule
    ///   pages, each with one example file; generated strings are in memory.
    /// Concurrency: The test owns its directory and all data, and publishes no files.
    #[test]
    fn enforcement_status_agrees_between_page_and_index() -> Result<()> {
        let registry = CodeRegistry::parse(
            r#"
            [[code]]
            code = 'E241'
            variant = 'E241'
            kind = 'Invalidity'
            status = 'implemented'
            summary = 'A default check.'

            [[code]]
            code = 'E351'
            variant = 'E351'
            kind = 'Invalidity'
            status = 'implemented'
            rules = 'strict_linkers'
            summary = 'An opt-in check.'

            [[code]]
            code = 'E321'
            variant = 'E321'
            kind = 'Invalidity'
            status = 'not_implemented'
            summary = 'A planned check.'
            "#,
        )?;
        let repo = tempfile::tempdir()?;
        for (code, title) in [
            ("E241", "Default check"),
            ("E351", "Optional check"),
            ("E321", "Planned check"),
        ] {
            let directory = repo.path().join("spec/rules").join(code);
            std::fs::create_dir_all(&directory)?;
            std::fs::write(
                directory.join("README.md"),
                format!(
                    "# {code}: {title}\n\n## Examples\n\n\
                     | File | What it shows | Must report |\n\
                     | --- | --- | --- |\n\
                     | `example.cha` | An example | {code} line 3 |\n"
                ),
            )?;
            std::fs::write(directory.join("example.cha"), "@UTF8\n@Begin\nxx .\n@End\n")?;
        }
        let pages = RulePage::load_all(repo.path(), &registry)?;
        let index = generate_error_index(&pages);
        assert!(index.contains("active only when its rule option is enabled"));
        for page in &pages {
            let code = page.code().as_str();
            let rendered = generate_rule_page(page);
            let prefix = format!("| [{code}](");
            let row = index
                .lines()
                .find(|line| line.starts_with(&prefix))
                .with_context(|| format!("missing index row for {code}"))?;
            match code {
                "E241" => {
                    assert!(rendered.starts_with("# E241: Default check"));
                    assert!(rendered.contains("**Status**: ✅ Active\n"));
                    assert!(row.ends_with("| Invalidity | ✅ |"), "{row}");
                }
                "E351" => {
                    assert!(
                        rendered.contains("**Status**: ✅ Active (requires `--strict-linkers`)")
                    );
                    assert!(row.ends_with("| 🔧 |"), "{row}");
                }
                "E321" => {
                    assert!(rendered.contains("**Status**: ⏳ Planned"));
                    assert!(row.ends_with("| ⏳ |"), "{row}");
                }
                _ => anyhow::bail!("unexpected rendered code {code}"),
            }
        }
        Ok(())
    }
}
