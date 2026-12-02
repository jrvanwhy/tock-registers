# `register_structs!` -> `register_map!` migration tool

This tool helps you migrate code off the deprecated `register_structs!` API onto
the new `register_map!` API. It performs the most-repetitive parts of the
migration for you. The goal of this tool is that you can run it, it'll do *most*
of the work, and then you can edit a dozen-ish lines to make your driver compile.

One major limitation of this tool is that it does not understand `use`
statements or the Rust name resolution rules. It assumes that types are
uniquely-named and not renamed.

The main fixups you are expected to do by hand are:

1. Changing `use` statements to the new APIs.
1. Changing `register_map_mmio32` to `register_map`/`register_map_mmio64` for
   64-bit systems.
1. Making the driver generic over the registers' `Interface` trait and updating
   the driver's constructor.
1. Adjusting uses of array registers (other than basic `[]` indexing) to use the
   new APIs.
