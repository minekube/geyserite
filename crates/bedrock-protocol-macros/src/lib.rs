//! Derive macros for bedrock-protocol-rs
//!
//! A packet that is a plain list of fields needs nothing but the struct. The serializers of the
//! Java versions become attributes:
//!
//! ```ignore
//! #[derive(BedrockPacket, Debug, Clone, Default)]
//! #[packet(id = 88, internal = true)]
//! pub struct SetTitlePacket {
//!     #[wire(VarInt)]          // the codec, if it isn't the one of the type
//!     pub title_type: TitleType,
//!     pub text: String,
//!     #[since(448)]            // from this version on
//!     pub xuid: String,
//!     #[until(712)]            // up to the version before this one
//!     pub old: Option<u8>,
//! }
//! ```
//!
//! The codecs are the types in `bedrock_protocol_rs::wire`. `#[derive(Wire)]` does the same for
//! the structs inside of a packet, and for enums whose variants carry different fields:
//! `#[tag(VarUint)]` names the codec of the number in front, `#[id(3)]` the number of a variant.
//!
//! A version that shares nothing with the ones before gets its own
//! module: `#[serializer_override(since = 898, module = "text_v898")]`.

#![expect(clippy::needless_continue, reason = "darling writes them")]

use darling::{ast, FromDeriveInput};
use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::{parse_macro_input, Attribute, DeriveInput, Ident, Type};

/// Implements `VersionedPacket`, and with it `BedrockPacket`, for a struct with named fields
#[proc_macro_derive(BedrockPacket, attributes(packet, since, until, serializer_override, wire))]
pub fn derive_bedrock_packet(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let packet = match PacketInput::from_derive_input(&input) {
        Ok(packet) => packet,
        Err(e) => return e.write_errors().into(),
    };
    packet.generate().unwrap_or_else(|e| e.to_compile_error()).into()
}

/// Implements `Wire` for a struct with named fields, or an enum with a number in front
#[proc_macro_derive(Wire, attributes(since, until, wire, tag, id))]
pub fn derive_wire(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let model = match WireInput::from_derive_input(&input) {
        Ok(model) => model,
        Err(e) => return e.write_errors().into(),
    };
    model.generate().unwrap_or_else(|e| e.to_compile_error()).into()
}

#[derive(FromDeriveInput)]
#[darling(attributes(packet), supports(struct_named), forward_attrs(serializer_override))]
struct PacketInput {
    ident: Ident,
    data: ast::Data<(), FieldInput>,
    attrs: Vec<Attribute>,

    /// Packet ID (required)
    id: u32,

    /// `crate::` instead of `::bedrock_protocol_rs::`, for the packets of that crate itself
    #[darling(default)]
    internal: bool,
}

#[derive(FromDeriveInput)]
#[darling(supports(struct_named, enum_any), forward_attrs(tag))]
struct WireInput {
    ident: Ident,
    data: ast::Data<VariantInput, FieldInput>,
    attrs: Vec<Attribute>,
}

#[derive(darling::FromVariant)]
#[darling(forward_attrs(id))]
struct VariantInput {
    ident: Ident,
    fields: ast::Fields<FieldInput>,
    attrs: Vec<Attribute>,
}

#[derive(darling::FromField)]
#[darling(forward_attrs(since, until, wire))]
struct FieldInput {
    ident: Option<Ident>,
    ty: Type,
    attrs: Vec<Attribute>,
}

fn attribute<T: syn::parse::Parse>(attrs: &[Attribute], name: &str) -> syn::Result<Option<T>> {
    attrs.iter().find(|attr| attr.path().is_ident(name)).map(Attribute::parse_args::<T>).transpose()
}

impl FieldInput {
    /// The versions that have this field, or nothing if all of them do
    fn versions(&self) -> syn::Result<Option<TokenStream2>> {
        let since = attribute::<syn::LitInt>(&self.attrs, "since")?;
        let until = attribute::<syn::LitInt>(&self.attrs, "until")?;
        Ok(match (since, until) {
            (Some(since), Some(until)) => Some(quote!((#since..#until).contains(&wire_version))),
            (Some(since), None) => Some(quote!(wire_version >= #since)),
            (None, Some(until)) => Some(quote!(wire_version < #until)),
            (None, None) => None,
        })
    }

    /// The codec, `Own` if the field doesn't name one
    fn codec(&self, krate: &TokenStream2) -> syn::Result<TokenStream2> {
        let ty = &self.ty;
        let codec = match attribute::<Type>(&self.attrs, "wire")? {
            Some(codec) => quote!(#codec),
            None => quote!(Own),
        };
        Ok(quote!(<#codec as #krate::wire::Codec<#ty>>))
    }
}

/// The statements that write the fields, the ones that read them, and the names they get
fn fields(
    fields: &[FieldInput],
    own: bool,
    krate: &TokenStream2,
) -> syn::Result<(TokenStream2, TokenStream2, Vec<Ident>)> {
    let (mut writes, mut reads, mut names) = (Vec::new(), Vec::new(), Vec::new());
    for (index, field) in fields.iter().enumerate() {
        let name = field.ident.clone().unwrap_or_else(|| format_ident!("field_{index}"));
        let codec = field.codec(krate)?;
        let value = if own { quote!(&self.#name) } else { quote!(#name) };
        let write = quote!(#codec::write(#value, buf, wire_version)?;);
        let read = quote!(#codec::read(buf, wire_version)?);
        match field.versions()? {
            Some(versions) => {
                writes.push(quote!(if #versions { #write }));
                reads.push(quote!(let #name = if #versions { #read } else { Default::default() };));
            }
            None => {
                writes.push(write);
                reads.push(quote!(let #name = #read;));
            }
        }
        names.push(name);
    }
    Ok((quote!(#(#writes)*), quote!(#(#reads)*), names))
}

/// The bodies of `write` and `read` of a struct
fn struct_body(input: &ast::Fields<FieldInput>, krate: &TokenStream2) -> syn::Result<(TokenStream2, TokenStream2)> {
    let (write, read, names) = fields(&input.fields, true, krate)?;
    Ok((quote!(#write Ok(())), quote!(#read Ok(Self { #(#names),* }))))
}

/// The bodies of `write` and `read` of an enum
fn enum_body(
    name: &Ident,
    variants: &[VariantInput],
    attrs: &[Attribute],
) -> syn::Result<(TokenStream2, TokenStream2)> {
    let tag = attribute::<Type>(attrs, "tag")?.ok_or_else(|| syn::Error::new_spanned(name, "needs #[tag(...)]"))?;
    let (mut writes, mut reads) = (Vec::new(), Vec::new());
    for variant in variants {
        let ident = &variant.ident;
        let id = attribute::<syn::LitInt>(&variant.attrs, "id")?
            .ok_or_else(|| syn::Error::new_spanned(ident, "needs #[id(...)]"))?;
        let (write, read, names) = fields(&variant.fields.fields, false, &quote!(crate))?;
        let pattern = match variant.fields.style {
            ast::Style::Unit => quote!(Self::#ident),
            ast::Style::Tuple => quote!(Self::#ident(#(#names),*)),
            ast::Style::Struct => quote!(Self::#ident { #(#names),* }),
        };
        writes.push(quote!(#pattern => { <#tag as Codec<u32>>::write(&#id, buf, wire_version)?; #write }));
        reads.push(quote!(#id => { #read #pattern }));
    }
    Ok((
        quote!(match self { #(#writes)* } Ok(())),
        quote!(Ok(match <#tag as Codec<u32>>::read(buf, wire_version)? {
            #(#reads)*
            id => return Err(crate::types::ProtocolError::InvalidEnumValue(id as i32)),
        })),
    ))
}

impl WireInput {
    fn generate(&self) -> syn::Result<TokenStream2> {
        let name = &self.ident;
        let (write, read) = match &self.data {
            ast::Data::Struct(fields) => struct_body(fields, &quote!(crate))?,
            ast::Data::Enum(variants) => enum_body(name, variants, &self.attrs)?,
        };
        Ok(quote! {
            impl crate::wire::Wire for #name {
                fn write(&self, buf: &mut ::bytes::BytesMut, wire_version: i32) -> crate::types::ProtocolResult<()> {
                    #[allow(unused_imports, reason = "not every packet needs them")]
                    use crate::wire::*;
                    #write
                }

                fn read(buf: &mut ::bytes::Bytes, wire_version: i32) -> crate::types::ProtocolResult<Self> {
                    #[allow(unused_imports, reason = "not every packet needs them")]
                    use crate::wire::*;
                    #read
                }
            }
        })
    }
}

impl PacketInput {
    /// `#[serializer_override(since = 898, module = "text_v898")]`, the newest version first
    fn overrides(&self) -> syn::Result<Vec<(i32, Ident)>> {
        let mut overrides = Vec::new();
        for attr in &self.attrs {
            let (mut since, mut module) = (None, None);
            attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("since") {
                    since = Some(meta.value()?.parse::<syn::LitInt>()?.base10_parse()?);
                } else if meta.path.is_ident("module") {
                    module = Some(format_ident!("{}", meta.value()?.parse::<syn::LitStr>()?.value()));
                }
                Ok(())
            })?;
            match (since, module) {
                (Some(since), Some(module)) => overrides.push((since, module)),
                _ => return Err(syn::Error::new_spanned(attr, "needs since and module")),
            }
        }
        overrides.sort_by_key(|(since, _)| std::cmp::Reverse(*since));
        Ok(overrides)
    }

    fn generate(&self) -> syn::Result<TokenStream2> {
        let (name, id) = (&self.ident, self.id);
        let krate = if self.internal { quote!(crate) } else { quote!(::bedrock_protocol_rs) };

        let ast::Data::Struct(fields) = &self.data else { unreachable!("only structs are supported") };
        let (write, read) = struct_body(fields, &krate)?;
        let (mut write_overrides, mut read_overrides) = (Vec::new(), Vec::new());
        for (since, module) in self.overrides()? {
            write_overrides
                .push(quote!(if wire_version >= #since { return super::#module::serialize(buf, self, wire_version); }));
            read_overrides
                .push(quote!(if wire_version >= #since { return super::#module::deserialize(buf, wire_version); }));
        }

        Ok(quote! {
            impl #name {
                /// Packet ID constant
                pub const PACKET_ID: u32 = #id;
            }

            impl #krate::packet::VersionedPacket for #name {
                fn packet_id() -> u32 { #id }

                fn serialize(&self, buf: &mut ::bytes::BytesMut, wire_version: i32) -> #krate::types::ProtocolResult<()> {
                    #[allow(unused_imports, reason = "not every packet needs them")]
                    use #krate::wire::*;
                    #(#write_overrides)*
                    #write
                }

                fn deserialize(buf: &mut ::bytes::Bytes, wire_version: i32) -> #krate::types::ProtocolResult<Self> {
                    #[allow(unused_imports, reason = "not every packet needs them")]
                    use #krate::wire::*;
                    #(#read_overrides)*
                    #read
                }
            }
        })
    }
}
