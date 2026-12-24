//! Registration attributes for Scientific Workflow.
use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{
    ItemImpl, LitStr, Token,
    parse::{Parse, ParseStream},
    parse_macro_input,
};

struct Registration {
    key: LitStr,
    staged: bool,
}
impl Parse for Registration {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let key = input.parse()?;
        let staged = !input.is_empty();
        if staged {
            input.parse::<Token![,]>()?;
            let adapter: syn::Ident = input.parse()?;
            if adapter != "staged" {
                return Err(syn::Error::new(adapter.span(), "expected staged"));
            }
        }
        Ok(Self { key, staged })
    }
}

/// Registers a simulation. Add a second argument, staged, for task-local runs.
#[proc_macro_attribute]
pub fn simulation(attribute: TokenStream, item: TokenStream) -> TokenStream {
    register(attribute, item, "simulation")
}

/// Registers a calculation under a stable study key.
#[proc_macro_attribute]
pub fn calculation(attribute: TokenStream, item: TokenStream) -> TokenStream {
    register(attribute, item, "calculation")
}

fn register(attribute: TokenStream, item: TokenStream, form: &str) -> TokenStream {
    let Registration { key, staged } = parse_macro_input!(attribute as Registration);
    let implementation = parse_macro_input!(item as ItemImpl);
    let model = &implementation.self_ty;
    let state = implementation.trait_.as_ref().is_some_and(|(path, _)| {
        path.segments
            .last()
            .is_some_and(|s| s.ident == "StateSimulation")
    });
    let adapter = if staged {
        format_ident!("staged")
    } else {
        format_ident!("native")
    };
    let constructor = if staged {
        format_ident!("local_{}", form)
    } else if state && form == "simulation" {
        format_ident!("state")
    } else {
        format_ident!("{}", form)
    };
    quote!{
        #implementation
        ::scientific_workflow::__private::inventory::submit!{
            ::scientific_workflow::__private::WorkloadRegistration::#constructor::<#model>(#key,::scientific_workflow::#adapter::ADAPTER)
        }
    }.into()
}
