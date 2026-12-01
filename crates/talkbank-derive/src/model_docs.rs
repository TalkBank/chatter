//! Admit documentation references before emitting rustdoc.

use proc_macro2::TokenStream;
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{Ident, LitStr, Result, Token};

const MANUAL_INDEX: &str = include_str!("../references/chat-manual-anchors.txt");
const GRAMMAR_NAMES: &str = include_str!("../references/chat-grammar-nodes.txt");

enum Documentation {
    Infrastructure,
    Construct {
        anchor: ManualAnchor,
        first_node: GrammarNode,
        other_nodes: Vec<GrammarNode>,
    },
}

struct ManualAnchor(LitStr);
struct GrammarNode(LitStr);

impl ManualAnchor {
    fn admit(reference: LitStr) -> Result<Self> {
        let value = reference.value();
        let present = MANUAL_INDEX.lines().skip(2).any(|anchor| anchor == value);
        if present {
            Ok(Self(reference))
        } else {
            Err(syn::Error::new(
                reference.span(),
                "unknown pinned CHAT manual anchor",
            ))
        }
    }
}

impl GrammarNode {
    fn admit(reference: LitStr) -> Result<Self> {
        let value = reference.value();
        if GRAMMAR_NAMES.lines().any(|node| node == value) {
            Ok(Self(reference))
        } else {
            Err(syn::Error::new(
                reference.span(),
                "unknown named CHAT grammar node",
            ))
        }
    }
}

impl Parse for Documentation {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        let mode: Ident = input.parse()?;
        if mode == "infrastructure" {
            return Ok(Self::Infrastructure);
        }
        if mode != "construct" {
            return Err(syn::Error::new(
                mode.span(),
                "expected construct or infrastructure",
            ));
        }
        let args;
        syn::parenthesized!(args in input);
        let anchor = ManualAnchor::admit(args.parse()?)?;
        args.parse::<Token![,]>()?;
        let first_node = GrammarNode::admit(args.parse()?)?;
        let mut other_nodes = Vec::new();
        while !args.is_empty() {
            args.parse::<Token![,]>()?;
            other_nodes.push(GrammarNode::admit(args.parse()?)?);
        }
        Ok(Self::Construct {
            anchor,
            first_node,
            other_nodes,
        })
    }
}

impl Documentation {
    fn write(self, item: &syn::DeriveInput) -> TokenStream {
        match self {
            Self::Infrastructure => quote!(#item),
            Self::Construct {
                anchor,
                first_node,
                other_nodes,
            } => {
                let manual = format!(
                    "[CHAT manual](https://talkbank.org/0info/manuals/CHAT.html#{})",
                    anchor.0.value(),
                );
                let names = std::iter::once(first_node)
                    .chain(other_nodes)
                    .map(|node| format!("`{}`", node.0.value()))
                    .collect::<Vec<_>>()
                    .join(", ");
                let grammar = format!("Grammar — {names}.");
                quote! {
                    #[doc = ""]
                    #[doc = #manual]
                    #[doc = #grammar]
                    #item
                }
            }
        }
    }
}

pub(super) fn expand(attr: TokenStream, item: TokenStream) -> Result<TokenStream> {
    let documentation: Documentation = syn::parse2(attr)?;
    let definition: syn::DeriveInput = syn::parse2(item)?;
    Ok(documentation.write(&definition))
}
