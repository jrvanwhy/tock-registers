# `register_structs -> register_map` Migration Tool

This is a tool to automatically port some uses of `register_structs` over to
`register_map`. Read this document before using it, it has a lot of limitations
(implementation simplicity and understandability were prioritized over being a
perfect tool), and you'll want to understand its design to understand those
limitations.

## Assumptions

This tool does not understand type resolution or `use` statements. It considers
two types to be equal if their name (that is, the last part of their path) are
equal. To help reduce errors caused by this assumption, the tool errors if it
finds types of interest (register structs and/or peripherals) whose names are
defined multiple times.

This tool assumes you are running it at the root of the crate you wish to
migrate. It does not understand `mod` statements; it simply iterates over all
`.rs` files in `src`.

This tool assumes you are running it in a version-controlled repository. It does
not use atomic filesystem operations to overwrite files, so there's a chance it
truncates a file and you have to revert it.

## High-level architecture

This tool runs three passes over the source code.

### Pass 1

The code loads the source code and parses it using `syn`, then scans through the
AST looking for:

1. register_structs invocations
1. type declarations/definitions

It parses register_structs invocations and saves some information about each
generated register.

It counts how many times each type is declared/defined, which is used to
implement the "error if important names are defined multiple times"
functionality.

### Pass 2

This searches for driver structs -- structs that have a field that is a
reference to a generated register block. It records the struct name and field
name.

### Pass 3

This is the pass that modifies the code. It performs several transformations:

1. Rewrites the `register_structs` macro invocations into `register_map_mmio32`
   invocations.
1. Appends `()` after register name references in the driver impls.

It then writes the updated files onto disk.
