// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.

use crate::Edit;
use EditedLine::{Deleted, Modified, Unchanged};

pub enum EditedLine {
    Deleted(String),
    Modified { before: String, after: String },
    Unchanged(String),
}

impl EditedLine {
    pub fn after(&self) -> Option<&str> {
        match self {
            Deleted(_) => None,
            Modified { after, .. } => Some(after),
            Unchanged(contents) => Some(contents),
        }
    }

    pub fn before(&self) -> &str {
        match self {
            Deleted(contents) => contents,
            Modified { before, .. } => before,
            Unchanged(contents) => contents,
        }
    }
}

/// Takes a list of edits and the input source file, and returns the resulting
/// diff. Will panic if edits overlap.
pub fn apply_edits(edits: &[Edit], source: &str) -> Vec<EditedLine> {
    // Check for overlapping or multiline edits.
    let mut edits: Vec<_> = edits.into();
    edits.sort_unstable_by_key(|e| e.before.byte_range().start);
    let mut pos = 0;
    for edit in &edits {
        assert_eq!(
            edit.before.start().line,
            edit.before.end().line,
            "multiline edit"
        );
        assert!(edit.before.byte_range().start >= pos, "overlapping edits");
        pos = edit.before.byte_range().end;
    }

    let mut edited: Vec<_> = source.lines().map(|l| Unchanged(l.into())).collect();
    // Applying edits in reverse so we don't have to track how line/column
    // numbers changed due to earlier edits.
    for edit in edits.into_iter().rev() {
        // Span::start() returns a LineColumn, and LineColumn::line is
        // 1-indexed.
        let line = &mut edited[edit.before.start().line - 1];

        let len_chars = edit.before.end().column - edit.before.start().column;
        let mut char_iter = line.after().expect("modified deleted line").chars();
        // Initialize `after` to the section of the line from index 0 up to the
        // start of the edit's span.
        let mut after: String = (0..edit.before.start().column)
            .map(|_| char_iter.next().unwrap())
            .collect();
        // Append the edit's `after` string.
        after.push_str(&edit.after);
        // Add the portion of the line after the edit's span.
        after.extend(char_iter.skip(len_chars));
        *line = EditedLine::Modified {
            before: line.before().into(),
            after,
        };
    }
    // If any lines were modified to be whitespace-only, delete the line.
    for line in edited.iter_mut() {
        if let Modified { before, after } = line
            && after.trim().is_empty()
        {
            *line = Deleted(before.clone());
        }
    }
    edited
}
