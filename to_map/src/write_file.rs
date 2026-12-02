// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.

use crate::apply_edits::EditedLine::{self, Deleted, Modified, Unchanged};
use std::{fs::write, path::Path};

/// Writes the updated file to the filesystem.
pub fn write_file(path: &Path, edited: &[EditedLine]) {
    let mut contents = String::new();
    for line in edited {
        contents.push_str(match line {
            Deleted(_) => continue,
            Modified { after, .. } => after,
            Unchanged(after) => after,
        });
    }
    write(path, contents).expect("file write failed");
}
