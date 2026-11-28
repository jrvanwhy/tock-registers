// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.

mod pass1;
mod pass2;
mod pass3;

fn main() {
    let pass1 = pass1::run();
    let pass2 = pass2::run(pass1);
    pass3::run(pass2);
}
