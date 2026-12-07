//! Registry emission accepts only a complete, ordered metadata owner.

use proc_macro2::TokenStream;
use quote::{format_ident, quote};

use crate::registry::{CompleteRegistry, Enforcement, RegistryVariant};

/// Keep the array length and its elements under exactly the same predicates.
/// Counting occurs in the target compiler, after configuration stripping.
fn variant_array<'a>(
    variants: impl Iterator<Item = &'a RegistryVariant>,
) -> (TokenStream, TokenStream) {
    let (values, units): (Vec<_>, Vec<_>) = variants
        .map(|variant| {
            let ident = variant.name();
            let configuration = variant.configuration();
            (
                quote! { #configuration Self::#ident },
                quote! { #configuration () },
            )
        })
        .unzip();
    (
        quote! { [#(#values),*] },
        quote! { { <[()]>::len(&[#(#units),*]) } },
    )
}

/// Emit the admitted registry without reinterpreting syntax or status metadata.
pub(crate) fn emit_registry(registry: &CompleteRegistry) -> TokenStream {
    let name = registry.name();
    let status_name = format_ident!("{name}CheckStatus");
    let vis = registry.visibility();
    let attrs = registry.attributes();
    let configuration = registry.configuration();
    let variants = registry.variants();
    let enum_variants = variants.iter().map(|variant| {
        let ident = variant.name();
        let code = variant.code();
        let attrs = variant.attributes();
        quote! { #(#attrs)* #[serde(rename = #code)] #ident }
    });
    let as_str_arms = variants.iter().map(|variant| {
        let ident = variant.name();
        let code = variant.code();
        let configuration = variant.configuration();
        quote! { #configuration #name::#ident => #code }
    });
    let parse_arms = variants.iter().map(|variant| {
        let ident = variant.name();
        let code = variant.code();
        let configuration = variant.configuration();
        quote! { #configuration #code => ::core::option::Option::Some(#name::#ident) }
    });
    let status_arms = variants.iter().map(|variant| {
        let ident = variant.name();
        let configuration = variant.configuration();
        let status = match variant.enforcement() {
            Enforcement::Active => quote!(Active),
            Enforcement::OptIn => quote!(OptIn),
            Enforcement::Planned => quote!(Planned),
        };
        quote! { #configuration Self::#ident => #status_name::#status }
    });
    let (all, count) = variant_array(variants.iter());
    quote! {
        #(#attrs)*
        #[derive(::core::clone::Clone, ::core::marker::Copy, ::core::fmt::Debug,
            ::core::cmp::PartialEq, ::core::cmp::Eq, ::core::cmp::PartialOrd,
            ::core::cmp::Ord, ::core::hash::Hash, ::serde::Serialize,
            ::serde::Deserialize, ::schemars::JsonSchema)]
        #vis enum #name { #(#enum_variants,)* }

        #configuration
        /// How a registry entry is enforced.
        #[derive(::core::clone::Clone, ::core::marker::Copy, ::core::fmt::Debug,
            ::core::cmp::PartialEq, ::core::cmp::Eq)]
        #vis enum #status_name {
            /// The check is enforced by default.
            Active,
            /// The check requires a rule option to be enabled.
            OptIn,
            /// The check is documented and is not enforced by the validator.
            Planned,
        }

        // Syntax admission proves the sentinel is declared; target compilation
        // additionally proves that configuration has not removed it.
        #configuration
        const _: () = { let _ = #name::UnknownError; };

        #configuration
        impl #name {
            /// Return this variant's canonical short code.
            pub fn as_str(&self) -> &'static ::core::primitive::str {
                match self { #(#as_str_arms,)* }
            }

            /// Parse an exact short code; unknown strings are refused.
            pub fn parse_exact(code: &::core::primitive::str) -> ::core::option::Option<Self> {
                match code { #(#parse_arms,)* _ => ::core::option::Option::None }
            }

            /// Where the code pages live: the repository's generated
            /// `docs/errors/<code>.md` at the release tag of the crate that
            /// derives this enum, so a released binary links to the pages
            /// describing the rules it enforces, not to whatever `main`
            /// says later. Built from that crate's Cargo `repository` and
            /// `version`, so a rename or a release needs no edit here (the
            /// earlier `talkbank.org/errors/` host answered 404).
            pub const DOCUMENTATION_BASE: &'static ::core::primitive::str = ::core::concat!(
                ::core::env!("CARGO_PKG_REPOSITORY"),
                "/blob/v",
                ::core::env!("CARGO_PKG_VERSION"),
                "/docs/errors/"
            );

            /// Return the documentation URL for this canonical code: its page
            /// under [`Self::DOCUMENTATION_BASE`].
            pub fn documentation_url(&self) -> ::std::string::String {
                ::std::format!("{}{}.md", Self::DOCUMENTATION_BASE, self.as_str())
            }

            /// Every known variant in admitted declaration/code order.
            pub fn all() -> &'static [Self; #count] {
                &#all
            }

            /// Iterate over every known variant in admitted code order.
            pub fn iter() -> ::core::slice::Iter<'static, Self> {
                Self::all().iter()
            }

            /// The single enforcement status admitted for this code.
            #[must_use]
            pub const fn check_status(&self) -> #status_name {
                match self { #(#status_arms,)* }
            }
        }

        #configuration
        impl ::core::fmt::Display for #name {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                f.write_str(self.as_str())
            }
        }
    }
}
