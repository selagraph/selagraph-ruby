# selagraph-ruby

The Ruby runtime for Selagraph.

Rust-first: the engine is written once in
[selagraph/selagraph-rs](https://github.com/selagraph/selagraph-rs) and this
gem binds to it through the C ABI (`selagraph-ffi`, loaded with `fiddle`). No
rule of the language is implemented here.

## Usage

```ruby
require "selagraph"

Selagraph.version                       # the engine version
Selagraph.parse("~~ Scope\ntype: x.y\n") # {"ok" => false, "diagnostics" => [...]}
```

The engine library is loaded from `SELAGRAPH_LIB` when set, otherwise from the
usual names beside the gem or in `target/release`.

## Development

```sh
# build the engine's C ABI (from a checkout of selagraph-rs)
cargo build -p selagraph-ffi --release --manifest-path ../selagraph-rs/Cargo.toml
SELAGRAPH_LIB=../selagraph-rs/target/release/libselagraph.so ruby -Ilib test/test_selagraph.rb
```

The specification is the Core and Extension series at
[selagraph.org/docs](https://www.selagraph.org/docs/); the conformance suite is
[selagraph/testsuite](https://github.com/selagraph/testsuite).

## Status

Version and parse are bound; the language verbs (`check`, `fmt`, `evaluate`,
`materialize`, `render`, `test`) follow the engine (selagraph/selagraph#15).
