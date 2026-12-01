//! Model-JSON export failures are API evidence, not malformed CHAT specimens.

use talkbank_transform::json::{JsonError, validate_json_string};

/// Schema refusal is distinct from a malformed-JSON decoding failure.
/// Guards: schema mismatch and malformed JSON retain distinct cause categories
/// Kind: boundary
/// Not a type: ErrorFreeChatFile admission owns parse-error absence; JSON schema refusal and
///   serialization errors are distinct closed JsonError variants. External JSON bytes can fail
///   lexical parsing versus document schema independently.
/// State: none
/// Concurrency: none
#[test]
fn json_schema_policy_preserves_failure_category() {
    let JsonError::SchemaValidationError { message } =
        validate_json_string("[1,2]").expect_err("an array is not a CHAT document")
    else {
        panic!("schema mismatch must retain its category");
    };
    assert!(!message.is_empty());
    let JsonError::SerializationError(cause) =
        validate_json_string("{\n").expect_err("incomplete JSON must be refused")
    else {
        panic!("malformed JSON is not a schema mismatch");
    };
    assert!(cause.is_eof());
    assert_eq!(cause.line(), 2);
}
