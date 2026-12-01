//! A JSON field that must be written even when its value is `null`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A JSON field that must be written even when its value is `null`.
///
/// Serde reads a MISSING `Option` field as `None`. Wrapping the option keeps
/// an omitted field from being taken for a stated `null`: `Required<Option<T>>`
/// is refused when its key is absent and read as `None` only from an
/// explicit `null`. This is the one mechanism the wire types use for a
/// required nullable field.
#[derive(Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Required<T>(pub(crate) T);

/// The wrapper is a reading rule, not a shape: its schema is exactly the
/// wrapped type's, under the wrapped type's name, so no definition called
/// `Required` appears in the published schema, and the field stays in its
/// object's `required` list.
impl<T: JsonSchema> JsonSchema for Required<T> {
    fn inline_schema() -> bool {
        T::inline_schema()
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        T::schema_name()
    }

    fn schema_id() -> std::borrow::Cow<'static, str> {
        T::schema_id()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        T::json_schema(generator)
    }
}
