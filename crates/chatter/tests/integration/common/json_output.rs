//! A completed successful process paired with its one decoded JSON payload.

use serde_json::Value;
use std::process::Output;
use talkbank_parser_tests::test_error::TestError;

/// Private construction prevents JSON consumers from overlooking failed exit status
/// or decoding a different process's stdout. The original bytes remain available.
pub struct SuccessfulJson {
    output: Output,
    value: Value,
}

impl SuccessfulJson {
    /// Admit one complete process result and decode its JSON exactly once.
    pub fn admit(output: Output) -> Result<Self, TestError> {
        if !output.status.success() {
            return Err(TestError::Failure(format!(
                "JSON command failed with {}\n{}",
                output.status,
                super::combined_output(&output)
            )));
        }
        let value = super::parse_json(&output)?;
        Ok(Self { output, value })
    }

    /// Parsed payload issued by this observation's successful process.
    pub fn value(&self) -> &Value {
        &self.value
    }

    /// Original stdout bytes, retained for transport assertions.
    pub fn stdout(&self) -> &[u8] {
        &self.output.stdout
    }
}

/// A completed native validation process with its one admitted summary.
/// The file-state payload restricts single-file access to admitted singleton streams.
pub struct CompletedValidation<Files = Vec<Value>> {
    output: Output,
    summary: Value,
    files: Files,
}

impl CompletedValidation {
    /// Decode all records once and bind selected observations to their producing process.
    pub fn admit(output: Output) -> Result<Self, TestError> {
        let records = super::parse_json_lines(&output.stdout)?;
        let mut files = Vec::new();
        let mut summary = None;
        for record in records {
            match record["type"].as_str() {
                Some("file") => files.push(record),
                Some("summary") => {
                    let previous = summary.replace(record);
                    if previous.is_some() {
                        return Err(TestError::Failure(
                            "validation emitted duplicate summaries".into(),
                        ));
                    }
                }
                _ => {}
            }
        }
        let summary =
            summary.ok_or_else(|| TestError::Failure("validation emitted no summary".into()))?;
        Ok(Self {
            output,
            summary,
            files,
        })
    }

    pub fn files(&self) -> &[Value] {
        &self.files
    }

    /// Consume the stream before granting access to its unique file observation.
    pub fn into_single(self) -> Result<CompletedValidation<Value>, TestError> {
        let [file]: [Value; 1] = self.files.try_into().map_err(|files: Vec<Value>| {
            TestError::Failure(format!(
                "expected one validation file, observed {}",
                files.len()
            ))
        })?;
        Ok(CompletedValidation {
            output: self.output,
            summary: self.summary,
            files: file,
        })
    }
}

impl<Files> CompletedValidation<Files> {
    pub fn output(&self) -> &Output {
        &self.output
    }

    pub fn summary(&self) -> &Value {
        &self.summary
    }
}

impl CompletedValidation<Value> {
    pub fn file(&self) -> &Value {
        &self.files
    }
}
