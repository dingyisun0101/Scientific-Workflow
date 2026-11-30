//! Declaration macros for `scientific-workflow`.

use proc_macro::TokenStream;
use quote::quote;
use syn::{ItemImpl, LitStr, parse_macro_input};

/// Registers one `ExecutionUnit` implementation under a stable manifest key.
#[proc_macro_attribute]
pub fn execution_unit(attribute: TokenStream, item: TokenStream) -> TokenStream {
    expand_registration(attribute, item)
}

fn expand_registration(attribute: TokenStream, item: TokenStream) -> TokenStream {
    let key = parse_macro_input!(attribute as LitStr);
    let implementation = parse_macro_input!(item as ItemImpl);
    let execution_unit_type = &implementation.self_ty;

    quote! {
        #implementation

        ::scientific_workflow::__private::inventory::submit! {
            ::scientific_workflow::__private::ExecutionUnitRegistration::new::<#execution_unit_type>(#key)
        }
    }
    .into()
}

/// Registers a deferred `Simulation` implementation and generates its task bridge.
#[proc_macro_attribute]
pub fn simulation(attribute: TokenStream, item: TokenStream) -> TokenStream {
    let key = parse_macro_input!(attribute as LitStr);
    let implementation = parse_macro_input!(item as ItemImpl);
    let simulation_type = &implementation.self_ty;
    quote! {
        #implementation
        ::scientific_workflow::__private::inventory::submit! {
            ::scientific_workflow::__private::ExecutionUnitRegistration::simulation::<#simulation_type>(#key)
        }
    }.into()
}
