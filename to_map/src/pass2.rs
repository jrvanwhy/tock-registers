// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.

use crate::pass1::{Field, Pass1, SrcFile};
use std::collections::HashMap;
use syn::{GenericArgument, Ident, PathArguments, Type, visit};

pub struct Pass2 {
    /// Maps the name of a driver struct to information about its registers.
    pub drivers: HashMap<Ident, RegsRef>,
    pub files: Vec<SrcFile>,
    /// Same as Pass1::structs
    pub structs: HashMap<Ident, Vec<Field>>,
}

pub struct RegsRef {
    /// The name of the field in the driver struct that refers to the registers.
    pub field_name: Ident,
    /// The name of the registers that it points to (for lookup in `structs`).
    pub registers: Ident,
}

pub fn run(pass1: Pass1) -> Pass2 {
    let mut visitor = Visitor {
        declaration_counts: pass1.declaration_counts,
        drivers: HashMap::new(),
        structs: pass1.structs,
    };
    for file in &pass1.files {
        visit::visit_file(&mut visitor, &file.parsed);
    }
    for driver in visitor.drivers.keys() {
        assert_eq!(
            visitor.declaration_counts[driver], 1,
            "driver struct name collision"
        );
    }
    Pass2 {
        drivers: visitor.drivers,
        files: pass1.files,
        structs: visitor.structs,
    }
}

struct Visitor {
    declaration_counts: HashMap<Ident, usize>,
    drivers: HashMap<Ident, RegsRef>,
    structs: HashMap<Ident, Vec<Field>>,
}

impl visit::Visit<'_> for Visitor {
    fn visit_item_struct(&mut self, i: &syn::ItemStruct) {
        if let syn::Fields::Named(fields) = &i.fields {
            for f in &fields.named {
                let Type::Path(type_path) = &f.ty else {
                    continue;
                };
                let last = type_path.path.segments.last().expect("empty TypePath");
                if last.ident != "StaticRef" {
                    continue;
                };
                let PathArguments::AngleBracketed(generics) = &last.arguments else {
                    panic!("unexpected type");
                };
                assert_eq!(
                    generics.args.len(),
                    1,
                    "unexpected number of StaticRef generics"
                );
                let referee = generics.args.first().unwrap();
                let GenericArgument::Type(Type::Path(referee)) = referee else {
                    panic!("unexpected StaticRef referee type");
                };
                let referee = referee
                    .path
                    .segments
                    .last()
                    .expect("empty TypePath")
                    .ident
                    .clone();
                if !self.structs.contains_key(&referee) {
                    continue;
                };
                self.drivers.insert(
                    i.ident.clone(),
                    RegsRef {
                        field_name: f.ident.clone().expect("unnamed field in FieldsNamed"),
                        registers: referee,
                    },
                );
                break;
            }
        }
        visit::visit_item_struct(self, i)
    }
}
