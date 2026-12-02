// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.

use std::{env::args_os, fs::read_to_string};
use syn::parse_file;

mod parse_macro;

fn main() {
    let source = read_to_string(args_os().nth(1).expect("missing path")).unwrap();
    let file = parse_file(&source).expect("parse failed");
    let invocations = parse_macro::find(&file);
    println!("{invocations:#?}");
}
