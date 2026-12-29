# The Ruby runtime for Selagraph.
#
# The engine is the `selagraph` crate, written once in Rust and bound to Ruby
# through magnus (a native extension, not a C ABI). No rule of the language is
# implemented here.
require "selagraph_native"
