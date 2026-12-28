use proc_macro::TokenStream;
use quote::{format_ident, quote};
use syn::{Attribute, Data, DeriveInput, Field, Fields, Path, parse_macro_input, parse_quote};

/// Generates `NewFoo` from `Foo`.
///
/// - `#[new(skip)]` on a field leaves it out.
/// - `NewFoo` derives `Debug`, `Clone`, `PartialEq`, `Eq`, `Serialize`,
///   `Deserialize` and `FromRow`.
/// - `#[new(derive(Hash))]` on the struct adds more derives.
#[proc_macro_derive(New, attributes(new))]
pub fn derive_new(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand(input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn expand(input: DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let Data::Struct(data) = &input.data else {
        return Err(syn::Error::new_spanned(
            &input.ident,
            "New only supports structs",
        ));
    };
    let Fields::Named(named) = &data.fields else {
        return Err(syn::Error::new_spanned(
            &input.ident,
            "New requires named fields",
        ));
    };

    let mut derives: Vec<Path> = vec![
        parse_quote!(::core::fmt::Debug),
        parse_quote!(::core::clone::Clone),
        parse_quote!(::core::cmp::PartialEq),
        parse_quote!(::core::cmp::Eq),
        parse_quote!(::serde::Serialize),
        parse_quote!(::serde::Deserialize),
        parse_quote!(::sqlx::FromRow),
    ];
    for attr in input.attrs.iter().filter(|a| a.path().is_ident("new")) {
        attr.parse_nested_meta(|meta| {
            if !meta.path.is_ident("derive") {
                return Err(meta.error("expected `derive(...)`"));
            }
            meta.parse_nested_meta(|inner| {
                derives.push(inner.path);
                Ok(())
            })
        })?;
    }

    let mut fields = Vec::new();
    let mut checks = Vec::new();
    for field in &named.named {
        if is_skipped(field)? {
            continue;
        }
        let Field {
            vis,
            ident,
            ty,
            attrs,
            ..
        } = field;
        let kept = attrs.iter().filter(|a| is_forwarded(a));
        fields.push(quote! { #(#kept)* #vis #ident: #ty });

        let cfgs = attrs.iter().filter(|a| a.path().is_ident("cfg"));
        checks.push(quote! {
            #(#cfgs)*
            if self.#ident != other.#ident {
                return false;
            }
        });
    }

    let vis = &input.vis;
    let name = format_ident!("New{}", input.ident);
    let generics = &input.generics;
    let where_clause = &generics.where_clause;
    let doc = format!("Insert/upsert fields of [`{}`].", input.ident);

    let original = &input.ident;
    let (impl_generics, ty_generics, _) = generics.split_for_impl();

    // Struct-level settings such as `#[serde(rename_all = "...")]`.
    let struct_attrs = input
        .attrs
        .iter()
        .filter(|a| is_forwarded(a) && !a.path().is_ident("doc"));

    Ok(quote! {
        #[doc = #doc]
        #[derive(#(#derives),*)]
        #(#struct_attrs)*
        #vis struct #name #generics #where_clause {
            #(#fields),*
        }

        impl #impl_generics ::core::cmp::PartialEq<#name #ty_generics>
            for #original #ty_generics #where_clause
        {
            fn eq(&self, other: &#name #ty_generics) -> bool {
                #(#checks)*
                true
            }
        }

        impl #impl_generics ::core::cmp::PartialEq<#original #ty_generics>
            for #name #ty_generics #where_clause
        {
            fn eq(&self, other: &#original #ty_generics) -> bool {
                other == self
            }
        }
    })
}

/// Attributes that are safe to copy, given the default derives.
fn is_forwarded(attr: &Attribute) -> bool {
    ["doc", "cfg", "serde", "sqlx"]
        .iter()
        .any(|name| attr.path().is_ident(name))
}

fn is_skipped(field: &Field) -> syn::Result<bool> {
    let mut skip = false;
    for attr in field.attrs.iter().filter(|a| a.path().is_ident("new")) {
        attr.parse_nested_meta(|meta| {
            if !meta.path.is_ident("skip") {
                return Err(meta.error("expected `skip`"));
            }
            skip = true;
            Ok(())
        })?;
    }
    Ok(skip)
}
