// Test code: the panic-family clippy lints are relaxed by policy
// (assertions and fixture unwraps are the testing idiom); the
// workspace [lints] table holds production code to deny.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::unreachable,
    clippy::todo,
    clippy::unimplemented
)]

//! Currency of the generated views module and its vendored runtime against
//! the producer pin, checkable without the producer's tool.

use std::path::Path;

/// The producer commit a vendored crate's stamp records.
fn vendored_revision(root: &Path, crate_name: &str) -> String {
    let stamp = root
        .join("vendor")
        .join(crate_name)
        .join("TSGU-VENDORED.toml");
    let stamp = std::fs::read_to_string(&stamp)
        .unwrap_or_else(|error| panic!("{} is readable: {error}", stamp.display()));
    let stamp: toml::Table = stamp.parse().expect("the stamp is TOML");
    stamp["revision"]
        .as_str()
        .expect("the stamp names its revision")
        .to_owned()
}

/// Guards: The committed views module and both vendored runtime crates are of the pinned
///   producer commit.
/// Kind: contract
/// Not a type: The module asserts the runtime's contract number when it is compiled, which
///   holds names and signatures together, and a rule table the kernel refuses does not compile.
///   Which producer commit wrote the module, which commit the vendored crates were copied from
///   and which commit `tsgu-revision` pins are three files that change independently, and the
///   producer's own `vendor-runtime --verify` needs a tool this repository does not contain.
/// State: The pin and the two stamps are read from the repository; the module's revision is
///   the constant compiled into this test.
/// Concurrency: The test owns its reads and publishes no files.
#[test]
fn generated_views_and_vendored_runtime_are_of_the_pinned_producer() {
    let root = talkbank_repo::root().expect("runtime chatter checkout");
    let root = root.as_path();
    let pin = std::fs::read_to_string(root.join("tsgu-revision")).expect("TSGU pin is readable");
    let pin = pin.trim();
    assert_eq!(
        talkbank_parser::generated_views::PRODUCER_REVISION,
        Some(pin),
        "regenerate the views from the pinned producer (`just traversal-gen`)"
    );
    for crate_name in ["tsgu-kernel", "tsgu-runtime"] {
        assert_eq!(
            vendored_revision(root, crate_name),
            pin,
            "vendor {crate_name} from the pinned producer (`just traversal-gen`)"
        );
    }
}
