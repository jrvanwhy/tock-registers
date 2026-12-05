// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.

use crate::parse_macro::RegisterStructs;
use std::collections::{HashMap, HashSet};
use syn::{File, Ident, ItemStruct, GenericArgument, PathArguments, Type, visit::{Visit, visit_file, visit_item_struct}};

pub struct RegsRef {
    /// The name of the StaticRef field in the driver struct.
    pub field_name: Ident,
    /// The register block this driver uses, for field name lookup.
    pub registers: Ident,
}

/// Locates the drivers that use register_structs.
///
/// This finds the drivers by looking for `struct` declarations that have a
/// field of type StaticRef<R> where `R` is a `register_structs` struct name.
pub fn find_drivers(file: &File, invocations: &[RegisterStructs]) -> HashMap<Ident, RegsRef> {
    let mut visitor = Visitor {
        drivers: HashMap::new(),
        reg_names: invocations.into_iter().flat_map(|i| &i.structs).map(|s| s.name.clone()).collect(),
    };
    visit_file(&mut visitor, file);
    visitor.drivers
}

struct Visitor {
    // The list of drivers to be returned from find_drivers();
    drivers: HashMap<Ident, RegsRef>,
    // Names of register blocks.
    reg_names: HashSet<Ident>,
}

impl Visit<'_> for Visitor {
    fn visit_item_struct(&mut self, i: &ItemStruct) {
        let syn::Fields::Named(fields) = &i.fields else {
            return visit_item_struct(self, i);
        };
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
            let pointee = generics.args.first().unwrap();
            let GenericArgument::Type(Type::Path(pointee)) = pointee else {
                panic!("unexpected StaticRef pointee type");
            };
            let pointee = pointee
                .path
                .segments
                .last()
                .expect("empty TypePath")
                .ident
                .clone();
            if !self.reg_names.contains(&pointee) {
                continue;
            };
            assert!(self.drivers.insert(
                i.ident.clone(),
                RegsRef {
                    field_name: f.ident.clone().expect("unnamed field in FieldsNamed"),
                    registers: pointee,
                },
            ).is_none(), "duplicate driver name");
            break;
        }
    }
}
