// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.

//! Locates and parses register_structs invocations.

use proc_macro2::{Group, TokenTree};
use syn::parse::{Parse, ParseStream, Parser};
use syn::visit::{Visit, visit_file};
use syn::{
    Attribute, File, GenericArgument, Ident, LitInt, Path, PathArguments::AngleBracketed, Result,
    Token, Type, Visibility, braced, bracketed, punctuated::Punctuated, token::Bracket,
};

/// Parsed form of a single register_structs invocation.
#[derive(Debug)]
pub struct RegisterStructs {
    pub register_structs: Path,
    pub structs: Vec<Struct>,
}

/// An individual struct declaration inside register_structs.
#[derive(Debug)]
pub struct Struct {
    pub name: Ident,
    pub fields: Vec<Field>,
}

/// An individual field inside a register struct.
#[derive(Debug)]
pub struct Field {
    pub docs: Vec<Attribute>,
    /// The TokenTree spanning the field's `(` to its `)`.
    pub group: Group,
    pub offset: LitInt,
    pub field_type: FieldType,
    pub comma: Option<Token![,]>,
}

/// Begins after the `=>` in the field definition, and ends before the final
/// `)`.
#[derive(Debug, PartialEq)]
pub enum FieldType {
    End,
    Padding,
    Register { name: Ident, type_info: TypeInfo },
}

#[derive(Debug, PartialEq)]
pub enum TypeInfo {
    /// This can be an array of definitions, array of references, or an array of
    /// arrays. For now we only support arrays with literal length. Once we know
    /// how many arrays have non-literal length we can decide whether to migrate
    /// them all to literal lengths or add non-literal length support into
    /// tock-registers.
    Array { element: Box<TypeInfo>, len: LitInt },
    /// Defines a register.
    /// - `ReadOnly<u32>` becomes `{ data_type: u32, read: true, write: false }`
    /// - `ReadWrite<Ctrl::Register>` becomes
    ///   `{ data_type: Ctrl::Register, read: true, write: true }`
    Definition {
        data_type: Box<Type>,
        read: bool,
        write: bool,
    },
    /// References a register defined elsewhere. Example: `GpioPin` (no
    /// ReadOnly/WriteOnly/ReadWrite around it).
    Reference { inner: Path },
}

/// Finds all register_structs invocations in `file` and parses them.
pub fn find(file: &File) -> Vec<RegisterStructs> {
    let mut visitor = Visitor {
        invocations: vec![],
    };
    visit_file(&mut visitor, file);
    visitor.invocations
}

struct Visitor {
    invocations: Vec<RegisterStructs>,
}

impl Visit<'_> for Visitor {
    fn visit_item_macro(&mut self, i: &syn::ItemMacro) {
        if !i.mac.path.is_ident("register_structs") {
            // There's nothing inside `syn::ItemMacro` which can recurse into
            // visit_item_macro, so we can shortcut. This doesn't handle the
            // case where a macro expands to a register_structs invocation
            // (recursive register_structs).
            return;
        };
        assert!(
            i.attrs.is_empty(),
            "attributes on register_structs invocation"
        );
        self.invocations.push(RegisterStructs {
            register_structs: i.mac.path.clone(),
            structs: Punctuated::<Struct, Token![,]>::parse_terminated
                .parse2(i.mac.tokens.clone())
                .expect("failed to parse macro invocation")
                .into_iter()
                .collect(),
        });
    }
}

impl Parse for Struct {
    fn parse(input: ParseStream) -> Result<Self> {
        // Structs' doc comments and visibility are parsed but dropped; we don't
        // need to keep them because we will not edit them.
        input.call(Attribute::parse_outer)?;
        input.parse::<Visibility>()?;
        let name = input.parse()?;
        let content;
        braced!(content in input);
        // Not using Punctuated here because Field's Parse impl parses the comma
        // as well.
        let mut fields = vec![];
        while !content.is_empty() {
            fields.push(content.parse()?);
        }
        Ok(Self { name, fields })
    }
}

impl Parse for Field {
    fn parse(input: ParseStream) -> Result<Self> {
        let docs = input.call(Attribute::parse_outer)?;
        let TokenTree::Group(group) = input.parse()? else {
            panic!("expected () TokenTree")
        };
        // Parse the contents of the group as:
        // [offset] => [field_type]
        let (offset, field_type) = (|inner: ParseStream| {
            Ok((inner.parse()?, {
                inner.parse::<Token![=>]>()?;
                inner.parse()?
            }))
        })
        .parse2(group.stream())?;
        Ok(Self {
            docs,
            group,
            offset,
            field_type,
            comma: input.parse()?,
        })
    }
}

impl Parse for FieldType {
    fn parse(input: ParseStream) -> Result<Self> {
        if input.peek(Token![@]) {
            input.parse::<Token![@]>().unwrap();
            assert_eq!(input.parse::<Ident>()?, "END", "unknown field");
            return Ok(Self::End);
        }
        input.parse::<Visibility>()?;
        let name = input.parse()?;
        if input.is_empty() {
            return Ok(Self::Padding);
        }
        input.parse::<Token![:]>()?;
        Ok(Self::Register {
            name,
            type_info: input.parse()?,
        })
    }
}

impl Parse for TypeInfo {
    fn parse(input: ParseStream) -> Result<Self> {
        // Parse arrays recursively.
        if input.peek(Bracket) {
            let content;
            bracketed!(content in input);
            let element = content.parse()?;
            content.parse::<Token![;]>()?;
            return Ok(Self::Array {
                element,
                len: content.parse()?,
            });
        }
        let mut path: Path = input.parse()?;
        let last = path.segments.last().unwrap();
        let (read, write) = match &last.ident {
            i if i == "ReadOnly" => (true, false),
            i if i == "ReadWrite" => (true, true),
            i if i == "WriteOnly" => (false, true),
            _ => {
                // This isn't a known register definition type, so assume it is
                // a register reference.
                assert!(
                    path.segments.iter().all(|s| s.arguments.is_none()),
                    "unexpected register type"
                );
                return Ok(Self::Reference { inner: path });
            }
        };
        assert_eq!(path.segments.len(), 1, "unexpected register type path");

        // The data type is the last generic argument to
        // ReadOnly/ReadWrite/WriteOnly.
        let AngleBracketed(mut args) = path.segments.pop().unwrap().arguments else {
            panic!("unexpected register type");
        };
        assert!(args.args.len() <= 2, "unexpected register generic argument");
        let GenericArgument::Type(data_type) = args.args.pop().expect("missing register type")
        else {
            panic!("unexpected register data type");
        };

        Ok(Self::Definition {
            data_type: Box::new(data_type),
            read,
            write,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use syn::parse_quote;

    #[test]
    fn field() {
        let parsed: Field = parse_quote![(0x45 => ctrl: ReadWrite<u32, Ctrl::Register>)];
        let expected = Field {
            docs: vec![],
            group: parse_quote![()], // Not checking group because Group is !PartialEq
            offset: parse_quote![0x45],
            field_type: parse_quote![ctrl: ReadWrite<u32, Ctrl::Register>],
            comma: None,
        };
        assert_eq!(parsed.docs, expected.docs);
        assert_eq!(parsed.offset, expected.offset);
        assert_eq!(parsed.field_type, expected.field_type);
        assert_eq!(parsed.comma, expected.comma);
        let parsed: Field = parse_quote! {
            /// Doc 1
            /// Doc 2
            (0x45 => _reserved1),
        };
        let expected = Field {
            docs: vec![
                parse_quote![#[doc=r" Doc 1"]],
                parse_quote![#[doc=r" Doc 2"]],
            ],
            group: parse_quote![()], // Not checking group because Group is !PartialEq
            offset: parse_quote![0x45],
            field_type: parse_quote![_reserved1],
            comma: Some(parse_quote![,]),
        };
        assert_eq!(parsed.docs, expected.docs);
        assert_eq!(parsed.offset, expected.offset);
        assert_eq!(parsed.field_type, expected.field_type);
        assert_eq!(parsed.comma, expected.comma);
    }

    #[test]
    fn type_info() {
        use TypeInfo::*;
        let parsed: TypeInfo = parse_quote![ReadOnly<u32>];
        assert_eq!(
            parsed,
            Definition {
                data_type: parse_quote![u32],
                read: true,
                write: false
            }
        );
        let parsed: TypeInfo = parse_quote![ReadOnly<u32, Ctrl::Register>];
        assert_eq!(
            parsed,
            Definition {
                data_type: parse_quote![Ctrl::Register],
                read: true,
                write: false
            }
        );
        let parsed: TypeInfo = parse_quote![GpioPin];
        assert_eq!(
            parsed,
            Reference {
                inner: parse_quote![GpioPin]
            }
        );
        let parsed: TypeInfo = parse_quote![[GpioPin; 3]];
        assert_eq!(
            parsed,
            Array {
                element: Box::new(Reference {
                    inner: parse_quote![GpioPin]
                }),
                len: parse_quote![3]
            }
        );
        let parsed: TypeInfo = parse_quote![[[GpioPin; 3]; 4]];
        assert_eq!(
            parsed,
            Array {
                element: Box::new(Array {
                    element: Box::new(Reference {
                        inner: parse_quote![GpioPin]
                    }),
                    len: parse_quote![3]
                }),
                len: parse_quote![4]
            }
        );
    }
}
