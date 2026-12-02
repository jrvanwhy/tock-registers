// Licensed under the Apache License, Version 2.0 or the MIT License.
// SPDX-License-Identifier: Apache-2.0 OR MIT
// Copyright Tock Contributors 2026.

// This is an example input file, to make it easy to test with tricky inputs
// without having to dig through or modify tock/tock.

register_structs! {
    GpioController {
        // A register reference where it needs to preserve some of the path but
        // case-convert the last segment.
        (0 => pins: [::crate::ModA::ModB::GpioPin; 8]),
    },
}

mod ModA {
    pub mod ModB {
        register_structs! {
            pub GpioPin {
                (0 => status: ReadOnly<u8>),
            },
        }
    }
}
