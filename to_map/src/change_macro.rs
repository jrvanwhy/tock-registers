// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.

use crate::Edit;
use crate::parse_macro::FieldType::{End, Padding, Register};
use crate::parse_macro::{RegisterStructs, TypeInfo};
use syn::{Attribute, Expr, Ident, Lit, Meta, spanned::Spanned};

/// Produces the list of edits to convert a `register_structs!` macro invocation
/// into a `register_map_mmio32!` invocation. Does not change the driver code
/// that utilizes the generated items.
pub fn change_macro(invocation: &RegisterStructs, source: &str) -> Vec<Edit> {
    // Change the macro name `register_structs` -> `register_map_mmio32`.
    let mut edits = vec![Edit {
        before: invocation.register_structs.span(),
        after: "register_map_mmio32".into(),
    }];
    for s in &invocation.structs {
        // Change the name of each struct in the register_structs invocation to
        // snake case.
        edits.push(Edit {
            before: s.name.span(),
            after: to_snake_case(&s.name),
        });
        for field in &s.fields {
            match &field.field_type {
                // Delete the @END field, and downgrade its docs into regular
                // comments.
                End => {
                    edits.extend(field.docs.iter().map(|d| downgrade_doc(d, source)));
                    edits.push(Edit {
                        before: field.group.span(),
                        after: String::new(),
                    });
                    if let Some(comma) = field.comma {
                        edits.push(Edit {
                            before: comma.span(),
                            after: String::new(),
                        });
                    }
                }
                // Downgrade padding's docs to regular comments and rewrite the
                // padding syntax.
                Padding => {
                    edits.extend(field.docs.iter().map(|d| downgrade_doc(d, source)));
                    edits.push(Edit {
                        before: field.group.span(),
                        after: format!("{} => _", field.offset),
                    });
                }
                // Rewrite a normal register field.
                Register { name, type_info } => {
                    let (changed_type, ops) = change_type_info(type_info, source);
                    edits.push(Edit {
                        before: field.group.span(),
                        after: format!("{} => {name}: {changed_type}{ops}", field.offset),
                    });
                }
            };
        }
    }
    edits
}

// Returns the translated type info and operations list. These two values are
// appended in the final output, but are separated here to make the Array
// recursion easy.
fn change_type_info(type_info: &TypeInfo, source: &str) -> (String, String) {
    match type_info {
        TypeInfo::Array { element, len } => {
            let (inner, ops) = change_type_info(element, source);
            (format!("[{inner}; {len}]"), ops)
        }
        TypeInfo::Definition {
            data_type,
            read,
            write,
        } => {
            let ops = match (read, write) {
                (false, false) => " {{}}",
                (false, true) => " {{ Write }}",
                (true, false) => " {{ Read }}",
                (true, true) => " {{ Read, Write }}",
            };
            (source[data_type.span().byte_range()].into(), ops.into())
        }
        TypeInfo::Reference { inner } => {
            let mut after = match inner.leading_colon {
                None => "",
                Some(_) => "::",
            }.to_owned();
            let mut segments = inner.segments.clone();
            let last = segments.pop().expect("empty Path");
            // Push everything before the final segment as-is.
            after.push_str(&source[segments.span().byte_range()]);
            // Convert the last segment to snake case and push it.
            after.push_str(&to_snake_case(&last.ident));
            (after, "".into())
        },
    }
}

// Converts a doc comment into a non-doc comment.
fn downgrade_doc(comment: &Attribute, source: &str) -> Edit {
    let Meta::NameValue(meta) = &comment.meta else {
        panic!("unsupported attribute")
    };
    let Expr::Lit(msg) = &meta.value else {
        panic!("unsupported attribute")
    };
    let Lit::Str(msg) = &msg.lit else {
        panic!("unsupported attribute")
    };
    let after = format!("//{}", msg.value());
    // Use string manipulation to verify we've reproduced the original comment
    // exactly (this is redundant but good in case I missed a edge case).
    assert_eq!(
        source[comment.span().byte_range()],
        format!("/{after}"),
        "mis-translated comment"
    );
    Edit {
        before: comment.span(),
        after,
    }
}

fn to_snake_case(ident: &Ident) -> String {
    let mut out = String::new();
    for (i, c) in ident.to_string().chars().enumerate() {
        if !c.is_uppercase() {
            out.push(c);
            continue;
        }
        if i > 0 {
            out.push('_');
        }
        out.extend(c.to_lowercase());
    }
    out
}
