// Integration tests for the error_code_enum attribute macro.
//
// The macro generates serde/schemars derives, Display, as_str(), parse_exact(), and
// documentation_url(). We test the generated API surface here.

use talkbank_derive::error_code_enum;

mod macro_shadowing {
    use super::error_code_enum;

    macro_rules! format {
        ($($tokens:tt)*) => {
            ::std::string::String::from("caller format")
        };
    }
    macro_rules! write {
        ($sink:expr, $($tokens:tt)*) => {
            $sink.write_str("caller write")
        };
    }

    #[error_code_enum]
    enum Code {
        #[code("E999")]
        UnknownError,
    }

    /// Guards: Caller format and write macros cannot alter generated code text.
    /// Kind: contract
    /// Not a type: The completed registry emits fully qualified consumer APIs from retained code
    ///   literals. The compiled consumer deliberately shadows both macros while generated Display
    ///   and documentation URLs must retain E999.
    /// State: none
    /// Concurrency: none
    #[test]
    fn generated_code_text_does_not_resolve_caller_macros() -> Result<(), Box<dyn std::error::Error>>
    {
        use ::std::fmt::Write;
        assert_eq!(format!(control), "caller format");
        let mut control = ::std::string::String::new();
        write!(&mut control, "control")?;
        assert_eq!(control, "caller write");
        assert_eq!(Code::UnknownError.to_string(), "E999");
        assert_eq!(
            Code::UnknownError.documentation_url(),
            ::std::format!("{}E999.md", Code::DOCUMENTATION_BASE)
        );
        Ok(())
    }
}

mod type_shadowing {
    use super::error_code_enum;

    #[error_code_enum]
    enum String {
        #[code("E999")]
        UnknownError,
    }

    #[error_code_enum]
    enum Option {
        #[code("E999")]
        UnknownError,
    }

    /// Guards: Registry names String and Option cannot capture generated return types.
    /// Kind: contract
    /// Not a type: The completed registry emits fully qualified consumer APIs from retained code
    ///   literals. The compiled consumer namespace must preserve `parse_exact` Display documentation
    ///   and iteration APIs.
    /// State: none
    /// Concurrency: none
    #[test]
    fn registry_names_do_not_replace_generated_return_types() {
        assert_eq!(String::parse_exact("E999"), Some(String::UnknownError));
        assert_eq!(Option::parse_exact("E999"), Some(Option::UnknownError));
        assert_eq!(Option::parse_exact("missing"), None);
        assert_eq!(String::UnknownError.to_string(), "E999");
        assert_eq!(
            String::UnknownError.documentation_url(),
            format!("{}E999.md", String::DOCUMENTATION_BASE)
        );
        assert_eq!(Option::iter().count(), 1);
    }
}

/// A fixture that ascends, including across a digit-count boundary.
///
/// `E1000` is declared AFTER `E999`, which the macro accepts only because it
/// orders by the parsed NUMBER. A string comparison would call `"E1000"` less
/// than `"E999"` and reject this enum, so the fixture pins that the key is
/// numeric rather than lexicographic. No real code has four digits yet, which
/// is exactly why the fixture must.
#[error_code_enum]
enum OrderedCode {
    #[code("E100")]
    Earlier,
    #[code("E500")]
    Later,
    #[code("E999")]
    UnknownError,
    #[code("E1000")]
    FourDigit,
    #[code("W108")]
    Warning,
}

/// SURVIVES: behaviour a signature cannot describe. `Ord` promises only that
/// SOME total order exists; that it is the order of the CODE is what a caller
/// printing a `BTreeSet<ErrorCode>` relies on.
///
/// This used to be a test that declaration order and code order DIFFER, over a
/// deliberately scrambled fixture. It is gone because the macro now refuses to
/// expand a descending declaration, so the two orders cannot differ: the type
/// obsoleted the test. Verified by watching it fail, which is how the fixture
/// above came to be ascending at all:
///
/// ```text
/// error: error codes must be declared in ascending order: E100 follows E500.
///        Declaration order IS the sort order (see the `Ord` derive), so move
///        this variant rather than relaxing the rule.
/// ```
/// Guards: Emitted Ord follows numeric code order across the digit-width boundary.
/// Kind: contract
/// Not a type: The completed registry emits fully qualified consumer APIs from retained code
///   literals. A real `BTreeSet` must order E999 before E1000 and the W-prefix family afterward.
/// State: none
/// Concurrency: none
#[test]
fn ordering_follows_the_code() {
    use std::collections::BTreeSet;

    let codes: BTreeSet<OrderedCode> = [
        OrderedCode::Warning,
        OrderedCode::Later,
        OrderedCode::UnknownError,
        OrderedCode::FourDigit,
        OrderedCode::Earlier,
    ]
    .into_iter()
    .collect();

    let ordered: Vec<&str> = codes.iter().map(OrderedCode::as_str).collect();
    assert_eq!(ordered, ["E100", "E500", "E999", "E1000", "W108"]);
}
