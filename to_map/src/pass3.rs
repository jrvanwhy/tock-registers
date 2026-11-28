// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.

use crate::{pass1::{Field, SrcFile}, pass2::{Pass2, RegsRef}};
use proc_macro2::Span;
use std::{collections::HashMap, path::PathBuf};
use syn::{Expr, ExprField, ExprPath, Ident, parse_quote, visit::{self, Visit, visit_file}};

pub struct Pass3 {
    pub files: Vec<SrcFile>,
    pub edits: Vec<Edit>,
}

/// An edit to be applied to the source code. Contains the location of the edit,
/// as well as both the before string (used to double-check that the correct
/// replacement is being made) and the after string.
pub struct Edit {
    /// Span contains the path, but we keep this separate to guarantee it
    /// compares equal with the path from the SrcFile.
    path: PathBuf,
    span: Span,
    before: String,
    after: String,
}

pub fn run(pass2: Pass2) -> Pass3 {
    let mut visitor = Visitor {
        cur_file: PathBuf::default(),
        cur_impl: None,
        drivers: pass2.drivers,
        files: &pass2.files,
        structs: pass2.structs,
        edits: vec![],
    };
    for file in &pass2.files {
        visitor.cur_file = file.path.clone();
        visit_file(&mut visitor, &file.parsed);
    }
    Pass3 {
        edits: visitor.edits,
        files: pass2.files,
    }
}

struct Visitor<'p> {
    cur_file: PathBuf,
    cur_impl: Option<Ident>,
    drivers: HashMap<Ident, RegsRef>,
    files: &'p [SrcFile],
    structs: HashMap<Ident, Vec<Field>>,
    edits: Vec<Edit>,
}

impl Visit<'_> for Visitor<'_> {
    fn visit_expr_field(&mut self, i: &ExprField) {
        // I don't see how code that needs modification could be nested inside
        // an expression field, so we don't recurse if this field is not a
        // register access.
        let Some(driver) = &self.cur_impl else { return };
        let mut fields = vec![i];
        let path_self: ExprPath = parse_quote![self];
        loop {
            match &*fields.last().unwrap().base {
                Expr::Field(f) => fields.push(f),
                Expr::Path(p) if *p == path_self => break,
                _ => return visit::visit_expr_field(self, i),
            }
        }
        let regsref = self.drivers[driver];
        // Verify this is a register access.
        let innermost_field = fields.pop();
        if innermost_field.member != regsref.field_name { return; }
        // This is a register access. Iterate through the access tree, adding ()
        // to each thing that is a register.
        let mut cur_registers = self.structs[regsref.registers];
        for field in fields.iter().rev() {
        }
    }
}
