//! Recursive span movement from an admitted field plan.

use proc_macro2::TokenStream;
use quote::quote;
use std::collections::HashSet;
use syn::visit::Visit;

use crate::bindings::{IdentifierName, TypeArguments};
use crate::field_plan::{BodyPlan, FieldsPlan, InputPlan, Shape, Shift};

/// Only participating fields contribute inferred type-parameter bounds.
/// Opaque type macros retain the conservative bounds: their expansion can
/// reference a parameter even when it is not visible in the input tokens.
#[derive(Default)]
struct ActiveTypeParameters {
    names: HashSet<IdentifierName>,
    opaque: bool,
}

impl<'ast> Visit<'ast> for ActiveTypeParameters {
    fn visit_type(&mut self, ty: &'ast syn::Type) {
        match ty {
            syn::Type::Macro(_) | syn::Type::Verbatim(_) => self.opaque = true,
            syn::Type::Array(_)
            | syn::Type::FnPtr(_)
            | syn::Type::Group(_)
            | syn::Type::ImplTrait(_)
            | syn::Type::Infer(_)
            | syn::Type::Never(_)
            | syn::Type::Paren(_)
            | syn::Type::Path(_)
            | syn::Type::Ptr(_)
            | syn::Type::Reference(_)
            | syn::Type::Slice(_)
            | syn::Type::TraitObject(_)
            | syn::Type::Tuple(_)
            | _ => syn::visit::visit_type(self, ty),
        }
    }

    fn visit_type_path(&mut self, path: &'ast syn::TypePath) {
        if path.path.leading_colon.is_none()
            && let Some(segment) = path.path.segments.first()
        {
            self.names.insert(IdentifierName::of(&segment.ident));
        }
        syn::visit::visit_type_path(self, path);
    }
}

fn shift_generics(input: &InputPlan<Shift>) -> syn::Generics {
    let mut active = ActiveTypeParameters::default();
    let mut visit_fields = |fields: &FieldsPlan| {
        for field in fields.active() {
            active.visit_type(&field.ty);
        }
    };
    match &input.body {
        BodyPlan::Struct(fields) => visit_fields(fields),
        BodyPlan::Enum(variants) => {
            for variant in variants {
                visit_fields(&variant.fields);
            }
        }
    }
    let mut generics = input.generics.clone();
    for param in generics.type_params_mut() {
        if active.opaque || active.names.contains(&IdentifierName::of(&param.ident)) {
            param
                .bounds
                .push(syn::parse_quote!(::talkbank_model::SpanShift));
        }
    }
    generics
}

/// Shift every participating field in place; skipped fields are not bound.
fn shifted_fields(
    fields: &FieldsPlan,
    constructor: &TokenStream,
    map: &syn::Ident,
    pass: &syn::Ident,
) -> TokenStream {
    let bindings = fields.fields.iter().map(|field| {
        let member = &field.member;
        let binding = if field.included() {
            let left = &field.left;
            quote! { #left }
        } else {
            quote! { _ }
        };
        match fields.shape {
            Shape::Named => quote! { #member: #binding },
            Shape::Tuple | Shape::Unit => binding,
        }
    });
    let shifts = fields.active().map(|field| {
        let binding = &field.left;
        quote! { ::talkbank_model::SpanShift::shift_spans(#binding, #map, #pass)?; }
    });
    let pattern = match fields.shape {
        Shape::Named => quote! { #constructor { #(#bindings,)* } },
        Shape::Tuple => quote! { #constructor(#(#bindings,)*) },
        Shape::Unit => quote! { #constructor },
    };
    quote! { #pattern => { #(#shifts)* ::core::result::Result::Ok(()) } }
}

/// Emit the in-place span map without binding user names as locals.
///
/// The generated method is the trait's required `shift_spans`, which only a
/// shift already in progress can call (it needs the pass token). Callers use
/// the trait's provided `try_map_spans`, which owns the value for the whole
/// pass and so never exposes a partially shifted one.
pub(crate) fn impl_span_shift(input: &InputPlan<Shift>) -> TokenStream {
    let name = &input.name;
    let map = &input.bindings.map;
    let error = &input.bindings.map_error;
    let pass = &input.bindings.pass;
    let generics = shift_generics(input);
    let (impl_generics, _, where_clause) = generics.split_for_impl();
    let ty_generics = TypeArguments::new(&generics);
    let body = match &input.body {
        BodyPlan::Struct(fields) => {
            let arm = shifted_fields(fields, &quote! { Self }, map, pass);
            quote! { match self { #arm } }
        }
        // An uninhabited enum has no value to shift. A reference is always
        // inhabited, so the empty match must be on the dereferenced receiver.
        BodyPlan::Enum(variants) if variants.is_empty() => {
            quote! { let _ = (#map, #pass); match *self {} }
        }
        BodyPlan::Enum(variants) => {
            let arms = variants.iter().map(|variant| {
                let variant_name = &variant.name;
                shifted_fields(&variant.fields, &quote! { Self::#variant_name }, map, pass)
            });
            quote! { match self { #(#arms,)* } }
        }
    };
    quote! {
        #[allow(non_upper_case_globals, non_camel_case_types)] // Generic declarations were linted on the input type.
        impl #impl_generics ::talkbank_model::SpanShift for #name #ty_generics #where_clause {
            fn shift_spans<#error>(
                &mut self,
                #map: &mut impl ::core::ops::FnMut(::talkbank_model::Span) -> ::core::result::Result<::talkbank_model::Span, #error>,
                #pass: ::talkbank_model::SpanShiftPass<'_>,
            ) -> ::core::result::Result<(), #error> {
                #body
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quote::ToTokens;

    /// Guards: Shift bounds follow active nested associated and opaque field types.
    /// Kind: contract
    /// Not a type: A Shift input plan retains field participation and inferred active generic
    ///   dependencies. Generated Rust syntax must preserve declared lifetimes defaults where
    ///   clauses and conservative opaque-macro bounds.
    /// State: none
    /// Concurrency: none
    #[test]
    fn generic_bounds_follow_active_field_types_and_preserve_declared_constraints()
    -> Result<(), Box<dyn std::error::Error>> {
        for (source, expected) in [
            (
                "struct Node<T, U> { values: Vec<Option<T>>, #[span_shift(skip)] cache: U }",
                "struct Node<T: ::talkbank_model::SpanShift, U> { }",
            ),
            (
                "enum Node<T, U> { Tuple(T, #[span_shift(skip)] U), Named { value: Option<T> } }",
                "struct Node<T: ::talkbank_model::SpanShift, U> { }",
            ),
            (
                "struct Node<'a, T: Clone = String, const N: usize = 2> where T: Default { #[span_shift(skip)] cache: &'a [T; N] }",
                "struct Node<'a, T: Clone = String, const N: usize = 2> where T: Default { }",
            ),
            (
                "struct Node<T> { value: T, #[span_shift(skip)] cache: T }",
                "struct Node<T: ::talkbank_model::SpanShift> { }",
            ),
            (
                "struct Node<T: Owner, U> { value: <T as Owner>::Item, #[span_shift(skip)] cache: U }",
                "struct Node<T: Owner + ::talkbank_model::SpanShift, U> { }",
            ),
            (
                "struct Node<T> { value: hidden_type!(), #[span_shift(skip)] cache: T }",
                "struct Node<T: ::talkbank_model::SpanShift> { }",
            ),
        ] {
            let input = InputPlan::<Shift>::admit(
                syn::parse_str(source).map_err(|error| format!("input syntax: {error:?}"))?,
            )
            .map_err(|error| format!("valid shift plan: {error:?}"))?;
            let expected: syn::DeriveInput =
                syn::parse_str(expected).map_err(|error| format!("expected syntax: {error:?}"))?;
            let actual = shift_generics(&input);
            // syn synthesizes a colon when printing a newly populated bounds
            // list; compare emitted syntax, not optional punctuation storage.
            assert_eq!(
                actual.to_token_stream().to_string(),
                expected.generics.to_token_stream().to_string(),
                "{source}"
            );
            assert_eq!(actual.where_clause, expected.generics.where_clause);
        }
        Ok(())
    }
}
