// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.

mod apply_edits;
mod change_macro;
mod find_drivers;
mod parse_macro;
mod write_file;

use apply_edits::{EditedLine, apply_edits};
use change_macro::change_macro;
use clap::Parser;
use find_drivers::find_drivers;
use proc_macro2::Span;
use std::{fs::read_to_string, path::PathBuf};
use syn::parse_file;
use write_file::write_file;

#[derive(Parser)]
struct Cli {
    /// The .rs file to operate on.
    file: PathBuf,

    /// Prints out the generated diff.
    #[clap(long)]
    print_diff: bool,

    /// Prints the file name to stdout.
    // This is useful when running this tool from `find`.
    #[clap(long)]
    print_path: bool,

    /// Overwrites the input file with the updated file.
    #[clap(long)]
    write: bool,
}

#[derive(Clone)]
struct Edit {
    before: Span,
    after: String,
}

fn main() {
    let cli = Cli::parse();
    if cli.print_path {
        eprintln!("{}", cli.file.display());
    }
    let source = read_to_string(&cli.file).unwrap();
    let file = parse_file(&source).expect("parse failed");
    let invocations = parse_macro::find(&file);
    let drivers = find_drivers(&file, &invocations);
    if !invocations.is_empty() && drivers.is_empty() {
        eprintln!("{}", cli.file.display());
    }
    let mut edits = vec![];
    for invocation in invocations {
        edits.extend(change_macro(&invocation, &source));
    }
    let edited = apply_edits(&edits, &source);
    if cli.print_diff {
        for (i, line) in edited.iter().enumerate() {
            let i = i + 1;
            const RED: &str = "\x1b[31m";
            const GREEN: &str = "\x1b[32m";
            const RESET: &str = "\x1b[0m";
            match line {
                EditedLine::Deleted(content) => println!("{RED}-{i:4} {content}{RESET}"),
                EditedLine::Modified { before, after } => {
                    println!("{RED}-{i:4} {before}\n{GREEN}+{i:4} {after}{RESET}")
                }
                EditedLine::Unchanged(content) => println!(" {i:4} {content}"),
            }
        }
    }
    if cli.write {
        write_file(&cli.file, &edited);
    }
}
