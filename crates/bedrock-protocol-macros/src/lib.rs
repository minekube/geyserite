//! Proc macros for bedrock-protocol-rs
//!
//! Provides the 3-tier serialization system:
//! - Tier 1: `#[since]`/`#[until]` attributes for simple version gating
//! - Tier 2: `#[hook(before)]` for inserting fields in the middle
//! - Tier 3: `#[override(since, module)]` for complete format overrides
//!
//! ## Example
//!
//! ```ignore
//! #[derive(BedrockPacket)]
//! #[packet(id = 44)]
//! pub struct AnimatePacket {
//!     pub action: VarInt,
//!     pub runtime_entity_id: VarLong,
//!
//!     #[since(859)]
//!     pub data: f32,
//!
//!     #[until(800)]
//!     pub rowing_time: f32,
//! }
//! ```

use darling::{ast, FromDeriveInput};
use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::{format_ident, quote};
use syn::{parse_macro_input, Attribute, DeriveInput, Ident, Type};

/// Main derive macro for Bedrock packets
///
/// Generates version-aware serialization code based on field attributes.
///
/// ## Field Attributes
/// - `#[since(version)]` - Field only present from this version onwards
/// - `#[until(version)]` - Field only present before this version
/// - `#[hook(before)]` / `#[hook(after)]` - Insert custom serialization at this point
/// - `#[wire(varint)]` - Serialize enum as VarInt instead of u8 (default is u8 for enums)
#[proc_macro_derive(BedrockPacket, attributes(packet, since, until, hook, serializer_override, wire))]
pub fn derive_bedrock_packet(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    match PacketInput::from_derive_input(&input) {
        Ok(packet) => packet.generate().into(),
        Err(e) => e.write_errors().into(),
    }
}

// =============================================================================
// Attribute parsing with darling
// =============================================================================

/// Container-level attributes for #[packet(...)]
#[derive(Debug, FromDeriveInput)]
#[darling(attributes(packet), supports(struct_named), forward_attrs(serializer_override))]
struct PacketInput {
    ident: Ident,
    data: ast::Data<(), PacketFieldRaw>,
    attrs: Vec<Attribute>,

    /// Packet ID (required)
    id: u32,

    /// Recipient: "client", "server", or "both" (default: "both")
    #[darling(default)]
    #[allow(dead_code)]
    recipient: Option<String>,

    /// When true, use `crate::` instead of `::bedrock_protocol_rs::`
    /// Set this when defining packets inside the bedrock-protocol-rs crate itself.
    #[darling(default)]
    internal: bool,
}

/// Parsed serializer override for Tier 3
#[derive(Debug, Clone)]
struct SerializerOverride {
    /// Version from which this override applies
    since: i32,
    /// Module path containing serialize/deserialize functions
    module: String,
}

/// Parse #[serializer_override(since = 898, module = "text_v898")]
fn parse_serializer_overrides(attrs: &[Attribute]) -> Vec<SerializerOverride> {
    let mut overrides = Vec::new();

    for attr in attrs {
        if attr.path().is_ident("serializer_override") {
            let mut since = None;
            let mut module = None;

            let _ = attr.parse_nested_meta(|meta| {
                if meta.path.is_ident("since") {
                    let value: syn::LitInt = meta.value()?.parse()?;
                    since = Some(value.base10_parse::<i32>()?);
                } else if meta.path.is_ident("module") {
                    let value: syn::LitStr = meta.value()?.parse()?;
                    module = Some(value.value());
                }
                Ok(())
            });

            if let (Some(since), Some(module)) = (since, module) {
                overrides.push(SerializerOverride { since, module });
            }
        }
    }

    // Sort by version descending (highest first) for correct if-else chain
    overrides.sort_by(|a, b| b.since.cmp(&a.since));
    overrides
}

/// Raw field from darling - we'll parse attributes manually
#[derive(Debug, darling::FromField)]
#[darling(forward_attrs(since, until, hook, wire))]
struct PacketFieldRaw {
    ident: Option<Ident>,
    ty: Type,
    attrs: Vec<Attribute>,
}

/// Wire type override
#[derive(Debug, Clone, PartialEq, Eq)]
enum WireType {
    /// Use default for the field's Rust type
    Default,
    /// Serialize as VarInt (for enums that use VarInt encoding)
    VarInt,
    /// Serialize as big-endian i32 (rare, but used by PlayStatusPacket)
    I32BigEndian,
    /// Serialize as VarULong (unsigned variable-length 64-bit)
    VarULong,
}

/// Parsed field with version info
#[derive(Debug)]
struct PacketField {
    ident: Option<Ident>,
    ty: Type,
    since: Option<i32>,
    until: Option<i32>,
    hook_before: bool,
    hook_after: bool,
    /// Wire type override
    wire_type: WireType,
}

impl PacketField {
    fn from_raw(raw: &PacketFieldRaw) -> Self {
        let mut since = None;
        let mut until = None;
        let mut hook_before = false;
        let mut hook_after = false;
        let mut wire_type = WireType::Default;

        for attr in &raw.attrs {
            if attr.path().is_ident("since") {
                if let Ok(version) = parse_version_attr(attr) {
                    since = Some(version);
                }
            } else if attr.path().is_ident("until") {
                if let Ok(version) = parse_version_attr(attr) {
                    until = Some(version);
                }
            } else if attr.path().is_ident("hook") {
                if let Ok((before, after)) = parse_hook_attr(attr) {
                    hook_before = before;
                    hook_after = after;
                }
            } else if attr.path().is_ident("wire") {
                if let Ok(wt) = parse_wire_attr(attr) {
                    wire_type = match wt.as_str() {
                        "varint" => WireType::VarInt,
                        "i32be" => WireType::I32BigEndian,
                        "varulong" => WireType::VarULong,
                        _ => WireType::Default,
                    };
                }
            }
        }

        PacketField {
            ident: raw.ident.clone(),
            ty: raw.ty.clone(),
            since,
            until,
            hook_before,
            hook_after,
            wire_type,
        }
    }
}

/// Parse #[since(123)] or #[until(123)] attribute
fn parse_version_attr(attr: &Attribute) -> Result<i32, ()> {
    attr.parse_args::<syn::LitInt>()
        .map_err(|_| ())
        .and_then(|lit| lit.base10_parse::<i32>().map_err(|_| ()))
}

/// Parse #[hook(before)] or #[hook(after)] or #[hook(before, after)]
fn parse_hook_attr(attr: &Attribute) -> Result<(bool, bool), ()> {
    let mut before = false;
    let mut after = false;

    attr.parse_nested_meta(|meta| {
        if meta.path.is_ident("before") {
            before = true;
        } else if meta.path.is_ident("after") {
            after = true;
        }
        Ok(())
    })
    .map_err(|_| ())?;

    Ok((before, after))
}

/// Parse #[wire(u8)] attribute - returns the wire type string
fn parse_wire_attr(attr: &Attribute) -> Result<String, ()> {
    attr.parse_args::<syn::Ident>()
        .map(|ident| ident.to_string())
        .map_err(|_| ())
}

// =============================================================================
// Code generation
// =============================================================================

impl PacketInput {
    fn generate(&self) -> TokenStream2 {
        let struct_name = &self.ident;
        let packet_id = self.id;

        let raw_fields = match &self.data {
            ast::Data::Struct(fields) => &fields.fields,
            _ => unreachable!("only structs supported"),
        };

        // Convert raw fields to parsed fields
        let fields: Vec<PacketField> = raw_fields.iter().map(PacketField::from_raw).collect();

        // Parse serializer overrides for Tier 3
        let overrides = parse_serializer_overrides(&self.attrs);

        // Generate field serialization with version checks
        let serialize_fields = self.generate_serialize_fields(&fields);
        let deserialize_fields = self.generate_deserialize_fields(&fields);

        // Generate hook trait
        let hook_trait = self.generate_hook_trait(&fields);
        let hook_impl = self.generate_default_hook_impl(&fields);

        // Generate the packet type enum variant name (strip "Packet" suffix)
        let struct_name_str = struct_name.to_string();
        let variant_name = struct_name_str.strip_suffix("Packet").unwrap_or(&struct_name_str);
        let packet_type_variant = format_ident!("{}", variant_name);

        let trait_name = format_ident!("{}Hooks", struct_name);
        let default_hooks_name = format_ident!("{}DefaultHooks", struct_name);

        // Choose crate path based on internal flag
        let crate_path: TokenStream2 = if self.internal {
            quote! { crate }
        } else {
            quote! { ::bedrock_protocol_rs }
        };

        // Generate override routing for serialize (Tier 3)
        let serialize_override_routing = self.generate_serialize_override_routing(&overrides, &default_hooks_name, &trait_name, &crate_path);

        // Generate override routing for deserialize (Tier 3)
        let deserialize_override_routing = self.generate_deserialize_override_routing(&overrides, &default_hooks_name, &trait_name, &crate_path);

        quote! {
            // Hook trait for version-specific insertions (Tier 2)
            #hook_trait

            // Default hook implementation (does nothing)
            #hook_impl

            impl #struct_name {
                /// Packet ID constant
                pub const PACKET_ID: u32 = #packet_id;

                /// Serialize this packet for the given protocol version
                ///
                /// This method handles Tier 3 overrides automatically, routing to
                /// override modules when the version matches.
                pub fn serialize_versioned(
                    &self,
                    buf: &mut ::bytes::BytesMut,
                    version: i32,
                ) -> ::std::result::Result<(), #crate_path::types::ProtocolError> {
                    #serialize_override_routing
                }

                /// Serialize with custom hooks (Tier 1 + Tier 2)
                ///
                /// This method is used when no Tier 3 override applies.
                pub fn serialize_versioned_with_hooks<H: #trait_name>(
                    &self,
                    buf: &mut ::bytes::BytesMut,
                    version: i32,
                ) -> ::std::result::Result<(), #crate_path::types::ProtocolError> {
                    use ::bytes::BufMut;
                    use #crate_path::types::{WriteExt, VarIntWrite, VarInt, VarLong};

                    #serialize_fields

                    Ok(())
                }

                /// Deserialize this packet for the given protocol version
                ///
                /// This method handles Tier 3 overrides automatically, routing to
                /// override modules when the version matches.
                pub fn deserialize_versioned(
                    buf: &mut ::bytes::Bytes,
                    version: i32,
                ) -> ::std::result::Result<Self, #crate_path::types::ProtocolError> {
                    #deserialize_override_routing
                }

                /// Deserialize with custom hooks (Tier 1 + Tier 2)
                ///
                /// This method is used when no Tier 3 override applies.
                pub fn deserialize_versioned_with_hooks<H: #trait_name>(
                    buf: &mut ::bytes::Bytes,
                    version: i32,
                ) -> ::std::result::Result<Self, #crate_path::types::ProtocolError> {
                    use ::bytes::Buf;
                    use #crate_path::types::{ReadExt, VarIntRead, VarInt, VarLong};

                    #deserialize_fields
                }
            }

            impl #crate_path::packet::BedrockPacket for #struct_name {
                fn packet_type(&self) -> #crate_path::packet::BedrockPacketType {
                    #crate_path::packet::BedrockPacketType::#packet_type_variant
                }

                fn as_any(&self) -> &dyn ::std::any::Any {
                    self as &dyn ::std::any::Any
                }

                fn as_any_mut(&mut self) -> &mut dyn ::std::any::Any {
                    self as &mut dyn ::std::any::Any
                }
            }

            impl #crate_path::packet::VersionedPacket for #struct_name {
                fn packet_id() -> u32 {
                    #packet_id
                }

                fn serialize(
                    &self,
                    buf: &mut ::bytes::BytesMut,
                    version: i32,
                ) -> ::std::result::Result<(), #crate_path::types::ProtocolError> {
                    self.serialize_versioned(buf, version)
                }

                fn deserialize(
                    buf: &mut ::bytes::Bytes,
                    version: i32,
                ) -> ::std::result::Result<Self, #crate_path::types::ProtocolError>
                where
                    Self: Sized,
                {
                    Self::deserialize_versioned(buf, version)
                }
            }
        }
    }

    /// Generate version routing code for serialize that checks Tier 3 overrides
    fn generate_serialize_override_routing(
        &self,
        overrides: &[SerializerOverride],
        default_hooks_name: &Ident,
        _trait_name: &Ident,
        _crate_path: &TokenStream2,
    ) -> TokenStream2 {
        if overrides.is_empty() {
            // No overrides - just use default hooks
            quote! {
                self.serialize_versioned_with_hooks::<#default_hooks_name>(buf, version)
            }
        } else {
            // Generate if-else chain from highest version to lowest
            let mut checks = Vec::new();

            for ovr in overrides {
                let since = ovr.since;
                let module_path = format_ident!("{}", ovr.module);

                checks.push(quote! {
                    if version >= #since {
                        return super::#module_path::serialize(buf, self, version);
                    }
                });
            }

            quote! {
                #(#checks)*
                // Fall through to default Tier 1/2 serialization
                self.serialize_versioned_with_hooks::<#default_hooks_name>(buf, version)
            }
        }
    }

    /// Generate version routing code for deserialize that checks Tier 3 overrides
    fn generate_deserialize_override_routing(
        &self,
        overrides: &[SerializerOverride],
        default_hooks_name: &Ident,
        _trait_name: &Ident,
        _crate_path: &TokenStream2,
    ) -> TokenStream2 {
        if overrides.is_empty() {
            // No overrides - just use default hooks
            quote! {
                Self::deserialize_versioned_with_hooks::<#default_hooks_name>(buf, version)
            }
        } else {
            // Generate if-else chain from highest version to lowest
            let mut checks = Vec::new();

            for ovr in overrides {
                let since = ovr.since;
                let module_path = format_ident!("{}", ovr.module);

                checks.push(quote! {
                    if version >= #since {
                        return super::#module_path::deserialize(buf, version);
                    }
                });
            }

            quote! {
                #(#checks)*
                // Fall through to default Tier 1/2 deserialization
                Self::deserialize_versioned_with_hooks::<#default_hooks_name>(buf, version)
            }
        }
    }

    fn generate_serialize_fields(&self, fields: &[PacketField]) -> TokenStream2 {
        let mut statements = Vec::new();

        for field in fields {
            let field_name = field.ident.as_ref().unwrap();
            let field_ty = &field.ty;

            // Generate the write statement based on type
            let write_stmt = generate_write_for_type(field_name, field_ty, &field.wire_type);

            // Check for hook before this field
            if field.hook_before {
                let hook_method = format_ident!("hook_before_{}", field_name);
                statements.push(quote! {
                    H::#hook_method(buf, self, version);
                });
            }

            // Wrap in version check if needed
            let stmt = match (field.since, field.until) {
                (Some(since_v), Some(until_v)) => {
                    quote! {
                        if version >= #since_v && version < #until_v {
                            #write_stmt
                        }
                    }
                }
                (Some(since_v), None) => {
                    quote! {
                        if version >= #since_v {
                            #write_stmt
                        }
                    }
                }
                (None, Some(until_v)) => {
                    quote! {
                        if version < #until_v {
                            #write_stmt
                        }
                    }
                }
                (None, None) => write_stmt,
            };

            statements.push(stmt);

            // Check for hook after this field
            if field.hook_after {
                let hook_method = format_ident!("hook_after_{}", field_name);
                statements.push(quote! {
                    H::#hook_method(buf, self, version);
                });
            }
        }

        quote! { #(#statements)* }
    }

    fn generate_deserialize_fields(&self, fields: &[PacketField]) -> TokenStream2 {
        let mut field_reads = Vec::new();
        let mut field_names = Vec::new();

        for field in fields {
            let field_name = field.ident.as_ref().unwrap();
            let field_ty = &field.ty;
            field_names.push(field_name);

            // Generate the read statement based on type
            let read_expr = generate_read_for_type(field_ty, &field.wire_type);

            // Check for hook before this field
            let hook_before = if field.hook_before {
                let hook_method = format_ident!("hook_before_{}_read", field_name);
                Some(quote! {
                    H::#hook_method(buf, version);
                })
            } else {
                None
            };

            // Wrap in version check if needed
            let stmt = match (field.since, field.until) {
                (Some(since_v), Some(until_v)) => {
                    quote! {
                        #hook_before
                        let #field_name = if version >= #since_v && version < #until_v {
                            #read_expr
                        } else {
                            Default::default()
                        };
                    }
                }
                (Some(since_v), None) => {
                    quote! {
                        #hook_before
                        let #field_name = if version >= #since_v {
                            #read_expr
                        } else {
                            Default::default()
                        };
                    }
                }
                (None, Some(until_v)) => {
                    quote! {
                        #hook_before
                        let #field_name = if version < #until_v {
                            #read_expr
                        } else {
                            Default::default()
                        };
                    }
                }
                (None, None) => {
                    quote! {
                        #hook_before
                        let #field_name = #read_expr;
                    }
                }
            };

            field_reads.push(stmt);
        }

        quote! {
            #(#field_reads)*

            Ok(Self {
                #(#field_names),*
            })
        }
    }

    fn generate_hook_trait(&self, fields: &[PacketField]) -> TokenStream2 {
        let struct_name = &self.ident;
        let trait_name = format_ident!("{}Hooks", struct_name);

        let mut hook_methods = Vec::new();

        for field in fields {
            let field_name = field.ident.as_ref().unwrap();

            if field.hook_before {
                let method_name = format_ident!("hook_before_{}", field_name);
                let method_name_read = format_ident!("hook_before_{}_read", field_name);
                hook_methods.push(quote! {
                    /// Hook called before serializing this field
                    fn #method_name(buf: &mut ::bytes::BytesMut, packet: &#struct_name, version: i32) {}

                    /// Hook called before deserializing this field
                    fn #method_name_read(buf: &mut ::bytes::Bytes, version: i32) {}
                });
            }

            if field.hook_after {
                let method_name = format_ident!("hook_after_{}", field_name);
                let method_name_read = format_ident!("hook_after_{}_read", field_name);
                hook_methods.push(quote! {
                    /// Hook called after serializing this field
                    fn #method_name(buf: &mut ::bytes::BytesMut, packet: &#struct_name, version: i32) {}

                    /// Hook called after deserializing this field
                    fn #method_name_read(buf: &mut ::bytes::Bytes, version: i32) {}
                });
            }
        }

        if hook_methods.is_empty() {
            // No hooks - generate empty trait
            quote! {
                /// Hook trait for version-specific field insertions
                pub trait #trait_name {
                    // No hooks defined for this packet
                }
            }
        } else {
            quote! {
                /// Hook trait for version-specific field insertions
                ///
                /// Implement this trait to add version-specific fields in the middle
                /// of serialization (Tier 2 packets).
                pub trait #trait_name {
                    #(#hook_methods)*
                }
            }
        }
    }

    /// Generate default hook implementation for the packet.
    // Fields parameter reserved for future field-specific default hook generation
    fn generate_default_hook_impl(&self, _: &[PacketField]) -> TokenStream2 {
        let struct_name = &self.ident;
        let trait_name = format_ident!("{}Hooks", struct_name);
        let default_hooks_name = format_ident!("{}DefaultHooks", struct_name);

        quote! {
            /// Default hooks implementation (does nothing)
            pub struct #default_hooks_name;

            impl #trait_name for #default_hooks_name {}
        }
    }
}

// =============================================================================
// Type-specific serialization helpers
// =============================================================================

fn generate_write_for_type(field_name: &Ident, ty: &Type, wire_type: &WireType) -> TokenStream2 {
    let ty_str = quote!(#ty).to_string();

    // Check for Vec<T> pattern
    if ty_str.starts_with("Vec <") || ty_str.starts_with("Vec<") {
        // Extract inner type
        if ty_str.contains("String") {
            // Vec<String> - write length prefix then each string
            return quote! {
                buf.write_var_int(self.#field_name.len() as i32);
                for item in &self.#field_name {
                    buf.write_string(item);
                }
            };
        }
        // Generic Vec - assume elements have serialize method
        return quote! {
            buf.write_var_int(self.#field_name.len() as i32);
            for item in &self.#field_name {
                item.serialize(buf, version)?;
            }
        };
    }

    // Handle wire type overrides first
    match wire_type {
        WireType::VarInt => {
            // #[wire(varint)] - serialize as VarInt (for enums)
            return quote! { buf.write_var_int(self.#field_name as i32); };
        }
        WireType::I32BigEndian => {
            // #[wire(i32be)] - serialize as big-endian i32 (for enums like PlayStatus)
            return quote! { buf.put_i32(self.#field_name as i32); };
        }
        WireType::VarULong => {
            // #[wire(varulong)] - serialize as unsigned variable-length 64-bit
            return quote! { buf.write_unsigned_var_long(self.#field_name); };
        }
        WireType::Default => {}
    }

    match ty_str.as_str() {
        "u8" => quote! { buf.put_u8(self.#field_name); },
        "i8" => quote! { buf.put_i8(self.#field_name); },
        "u16" => quote! { buf.put_u16_le(self.#field_name); },
        "i16" => quote! { buf.put_i16_le(self.#field_name); },
        "u32" => quote! { buf.put_u32_le(self.#field_name); },
        // i32 uses VarInt encoding in Bedrock protocol
        "i32" => quote! { buf.write_var_int(self.#field_name); },
        "u64" => quote! { buf.put_u64_le(self.#field_name); },
        "i64" => quote! { buf.put_i64_le(self.#field_name); },
        "f32" => quote! { buf.put_f32_le(self.#field_name); },
        "f64" => quote! { buf.put_f64_le(self.#field_name); },
        "bool" => quote! { buf.put_u8(if self.#field_name { 1 } else { 0 }); },
        "String" => quote! { buf.write_string(&self.#field_name); },
        "VarInt" => quote! { buf.write_var_i32(self.#field_name.0); },
        "VarLong" => quote! { buf.write_var_u64(self.#field_name.0); },
        _ => {
            // Default for unknown types (enums): serialize as u8
            quote! { buf.put_u8(self.#field_name as u8); }
        }
    }
}

fn generate_read_for_type(ty: &Type, wire_type: &WireType) -> TokenStream2 {
    let ty_str = quote!(#ty).to_string();

    // Check for Vec<T> pattern
    if ty_str.starts_with("Vec <") || ty_str.starts_with("Vec<") {
        if ty_str.contains("String") {
            // Vec<String> - read length prefix then each string
            return quote! {
                {
                    let len = buf.read_var_i32()? as usize;
                    let mut vec = Vec::with_capacity(len);
                    for _ in 0..len {
                        vec.push(buf.read_string()?);
                    }
                    vec
                }
            };
        }
        // Generic Vec - inner type extraction not supported, uses Default trait
        return quote! {
            {
                let len = buf.read_var_i32()? as usize;
                let mut vec = Vec::with_capacity(len);
                for _ in 0..len {
                    vec.push(Default::default()); // Complex types use Default trait
                }
                vec
            }
        };
    }

    // Handle wire type overrides first
    match wire_type {
        WireType::VarInt => {
            // #[wire(varint)] - deserialize from VarInt with TryFrom<i32>
            return quote! { #ty::try_from(buf.read_var_i32()?)? };
        }
        WireType::I32BigEndian => {
            // #[wire(i32be)] - deserialize from big-endian i32 with TryFrom<i32>
            return quote! { #ty::try_from(buf.get_i32())? };
        }
        WireType::VarULong => {
            // #[wire(varulong)] - deserialize as unsigned variable-length 64-bit
            return quote! { buf.read_unsigned_var_long()? };
        }
        WireType::Default => {}
    }

    match ty_str.as_str() {
        "u8" => quote! { buf.get_u8() },
        "i8" => quote! { buf.get_i8() },
        "u16" => quote! { buf.get_u16_le() },
        "i16" => quote! { buf.get_i16_le() },
        "u32" => quote! { buf.get_u32_le() },
        // i32 uses VarInt encoding in Bedrock protocol
        "i32" => quote! { buf.read_var_i32()? },
        "u64" => quote! { buf.get_u64_le() },
        "i64" => quote! { buf.get_i64_le() },
        "f32" => quote! { buf.get_f32_le() },
        "f64" => quote! { buf.get_f64_le() },
        "bool" => quote! { buf.get_u8() != 0 },
        "String" => quote! { buf.read_string()? },
        "VarInt" => quote! { VarInt(buf.read_var_i32()?) },
        "VarLong" => quote! { VarLong(buf.read_var_u64()?) },
        _ => {
            // Default for unknown types (enums): deserialize from single byte
            quote! { #ty::try_from(buf.get_u8())? }
        }
    }
}
