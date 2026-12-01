use super::*;

// Test concurrency send2clan-isolation: none. All inputs and outcomes are exclusively local.

// Test state send2clan-state-2: none. Local error values or raw NUL-containing strings suffice.
// CString rejection occurs before FFI effects.

/// Guards: Rust errors retain the C ABI numeric values.
/// Kind: wire
/// Not a type: The Rust wrapper admits owned `CString` buffers before FFI and Error closes the result
///   domain. Raw strings and independently compiled C ABI values still require admission or
///   semantic policy checks. The complete external code table including both invalid-parameter
///   projections must preserve the specified integer assignments.
/// State: [send2clan-state-2]
/// Concurrency: [send2clan-isolation]
#[test]
fn test_error_codes() {
    assert_eq!(Error::UnsupportedPlatform.error_code(), 1);
    assert_eq!(Error::LaunchFailed.error_code(), 2);
    assert_eq!(Error::AppNotFound.error_code(), 3);
    assert_eq!(Error::SendFailed.error_code(), 4);
    assert_eq!(Error::Timeout.error_code(), 5);
    assert_eq!(Error::InvalidParameter("test".to_string()).error_code(), 6);
    assert_eq!(Error::Unknown.error_code(), 99);
    assert_eq!(Error::NulByteInString.error_code(), 6);
}

/// Guards: Only designated transport failures are classified retryable.
/// Kind: policy
/// Not a type: The Rust wrapper admits owned `CString` buffers before FFI and Error closes the result
///   domain. Raw strings and independently compiled C ABI values still require admission or
///   semantic policy checks. The complete Error policy matrix must permit launch send and timeout
///   while rejecting platform missing-app invalid NUL and unknown errors.
/// State: [send2clan-state-2]
/// Concurrency: [send2clan-isolation]
#[test]
fn test_error_is_recoverable() {
    assert!(Error::LaunchFailed.is_recoverable());
    assert!(Error::SendFailed.is_recoverable());
    assert!(Error::Timeout.is_recoverable());

    assert!(!Error::UnsupportedPlatform.is_recoverable());
    assert!(!Error::AppNotFound.is_recoverable());
    assert!(!Error::InvalidParameter("test".to_string()).is_recoverable());
    assert!(!Error::Unknown.is_recoverable());
    assert!(!Error::NulByteInString.is_recoverable());
}

/// Guards: A raw path containing NUL is refused before any GUI effect.
/// Kind: boundary
/// Not a type: The Rust wrapper admits owned `CString` buffers before FFI and Error closes the result
///   domain. Raw strings and independently compiled C ABI values still require admission or
///   semantic policy checks. The exact path bytes with an interior zero must yield `NulByteInString`
///   at `CString` admission.
/// State: [send2clan-state-2]
/// Concurrency: [send2clan-isolation]
#[test]
fn test_null_byte_in_path() {
    let result = send_to_clan(30, "/path/with\0null", 1, 1, None);
    assert!(matches!(result, Err(Error::NulByteInString)));
}

/// Guards: An optional message containing NUL is refused before any GUI effect.
/// Kind: boundary
/// Not a type: The Rust wrapper admits owned `CString` buffers before FFI and Error closes the result
///   domain. Raw strings and independently compiled C ABI values still require admission or
///   semantic policy checks. The supplied NUL-containing message must yield `NulByteInString` even
///   when its path has no zero byte.
/// State: [send2clan-state-2]
/// Concurrency: [send2clan-isolation]
#[test]
fn test_null_byte_in_message() {
    let result = send_to_clan(30, "/path/to/file.cha", 1, 1, Some("message\0with\0nulls"));
    assert!(matches!(result, Err(Error::NulByteInString)));
}

/// Guards: User-facing bridge errors retain meaningful policy wording.
/// Kind: policy
/// Not a type: The Rust wrapper admits owned `CString` buffers before FFI and Error closes the result
///   domain. Raw strings and independently compiled C ABI values still require admission or
///   semantic policy checks. Platform missing-app and timeout values must render their specified
///   explanatory phrases.
/// State: [send2clan-state-2]
/// Concurrency: [send2clan-isolation]
#[test]
fn test_error_display() {
    assert!(
        Error::UnsupportedPlatform
            .to_string()
            .contains("Platform not supported")
    );
    assert!(Error::AppNotFound.to_string().contains("not found"));
    assert!(Error::Timeout.to_string().contains("timed out"));
}

// Test state send2clan-state: the linked native library supplies immutable ABI metadata. No
// filesystem runtime or GUI operation is needed.

// Test concurrency send2clan-isolation-2: none. The native metadata is immutable.

/// Guards: The independently compiled C ABI agrees with the Rust compile target.
/// Kind: contract
/// Not a type: The Rust wrapper admits owned `CString` buffers before FFI and Error closes the result
///   domain. Raw strings and independently compiled C ABI values still require admission or
///   semantic policy checks. The linked platform-supported result must be true on macOS/Windows and
///   false on Linux.
/// State: [send2clan-state]
/// Concurrency: [send2clan-isolation-2]
#[test]
fn test_platform_support_matches_compile_target() {
    let supported = is_platform_supported();

    #[cfg(target_os = "macos")]
    assert!(supported, "macOS must report platform supported");

    #[cfg(target_os = "windows")]
    assert!(supported, "Windows must report platform supported");

    #[cfg(target_os = "linux")]
    assert!(!supported, "Linux must report platform not supported");
}

/// Guards: The opted-in native capability response carries the platform Unicode and timeout bits.
/// Kind: contract
/// Not a type: The Rust wrapper admits owned `CString` buffers before FFI and Error closes the result
///   domain. Raw strings and independently compiled C ABI values still require admission or
///   semantic policy checks. The actual native query must succeed and carry the specified bit
///   projections in the consented live environment.
/// State: One opted-in native capability query requires the installed GUI and macOS automation
///   consent where applicable.
/// Concurrency: The live query stays explicitly ignored for unattended runs. Its environment may
///   change independently of Rust ownership.
#[test]
#[ignore = "live Apple Events round-trip to the installed CLAN app; blocks on macOS automation consent (TCC) for every fresh test-binary hash, so it cannot run unattended - opt-in via --run-ignored"]
fn test_capabilities_platform_bit_consistent() -> std::result::Result<(), Box<dyn std::error::Error>>
{
    let caps = get_capabilities().map_err(|error| {
        format!("capability adapter must succeed in the opted-in environment: {error:?}")
    })?;
    assert_eq!(caps & 0x01 != 0, is_platform_supported());
    assert_ne!(caps & 0x04, 0);
    assert_ne!(caps & 0x08, 0);
    Ok(())
}

/// Guards: C error codes decode to their specific Rust variants and payloads.
/// Kind: wire
/// Not a type: The Rust wrapper admits owned `CString` buffers before FFI and Error closes the result
///   domain. Raw strings and independently compiled C ABI values still require admission or
///   semantic policy checks. The complete supplied known ABI table must preserve each exact error
///   including the C invalid-parameter payload.
/// State: [send2clan-state-2]
/// Concurrency: [send2clan-isolation]
#[test]
fn test_error_code_roundtrip_through_from_code() {
    // For each error code, from_code should produce the matching variant,
    // and error_code() on that variant should return the original code.
    let codes_and_variants = [
        (1, Error::UnsupportedPlatform),
        (2, Error::LaunchFailed),
        (3, Error::AppNotFound),
        (4, Error::SendFailed),
        (5, Error::Timeout),
        (99, Error::Unknown),
        (
            6,
            Error::InvalidParameter("C library reported invalid parameter".into()),
        ),
    ];

    for (code, expected_variant) in &codes_and_variants {
        let reconstructed = Error::from_code(*code);
        assert_eq!(
            reconstructed.error_code(),
            *code,
            "from_code({code}).error_code() must round-trip",
        );
        assert_eq!(
            &reconstructed, expected_variant,
            "from_code({code}) must produce the correct variant",
        );
    }
}

/// Guards: Unrecognized C return codes preserve the explicit Unknown refusal.
/// Kind: wire
/// Not a type: The Rust wrapper admits owned `CString` buffers before FFI and Error closes the result
///   domain. Raw strings and independently compiled C ABI values still require admission or
///   semantic policy checks. Zero negative and unassigned positive ABI integers must map to Unknown
///   with code 99.
/// State: [send2clan-state-2]
/// Concurrency: [send2clan-isolation]
#[test]
fn test_error_from_code_unknown_codes() {
    // Unrecognized error codes should map to Unknown.
    for code in [0, 7, 50, 100, -1, i32::MAX, i32::MIN] {
        let err = Error::from_code(code);
        assert_eq!(
            err.error_code(),
            99,
            "Unrecognized code {code} should map to Unknown (code 99)",
        );
    }
}

/// Guards: The linked native bridge reports its own ABI version.
/// Kind: contract
/// Not a type: The Rust wrapper admits owned `CString` buffers before FFI and Error closes the result
///   domain. Raw strings and independently compiled C ABI values still require admission or
///   semantic policy checks. The borrowed native C version bytes must decode to the specified 1.0.0
///   ABI string.
/// State: [send2clan-state]
/// Concurrency: [send2clan-isolation-2]
#[test]
fn test_version_is_semver_like() {
    assert_eq!(version(), "1.0.0");
}
