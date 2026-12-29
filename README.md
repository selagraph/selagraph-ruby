# selagraph-ruby

The Ruby runtime for Selagraph.

Rust-first: the engine is written once in
[selagraph/selagraph-rs](https://github.com/selagraph/selagraph-rs) and this
gem binds to it through a **magnus** native extension over the `selagraph`
crate. No rule of the language is implemented here.

## Installation

The source gem builds the extension with cargo at install time (it needs a
Rust toolchain and depends on the `selagraph` engine crate from crates.io):

```sh
gem install selagraph
```

A platform gem (`x86_64-linux` today) ships the precompiled extension and
needs no Rust toolchain or engine build at install:

```sh
gem install selagraph --platform x86_64-linux
```

## Usage

```ruby
require "selagraph"

Selagraph.version                       # the engine version
Selagraph.parse("~~ Scope\ntype: x.y\n") # {"ok" => false, "diagnostics" => [...]}
```

## API

- `Selagraph.version` — the version of the engine (`selagraph` crate).
- `Selagraph.parse(source)` — parse a document: `{"ok" => true}` or
  `{"ok" => false, "diagnostics" => [...]}`. A diagnostic is a Hash with
  `code`, `path`, `message`, and `slot`/`value` where the engine names them
  (the stable codes of R3).
- `Selagraph.parse_json(source)` — parse a document and return its model
  graph: `{"ok" => true, "graph" => {...}}` or diagnostics.
- `Selagraph.check(source)` — read a document and evaluate its assertions:
  `{"ok" => true, "diagnostics" => []}` or diagnostics.
- `Selagraph.evaluate(source, options = nil)` — evaluate a document and
  return its evaluated model graph: `{"ok" => true, "graph" => {...}}` or
  diagnostics. `options` is accepted for API compatibility and ignored.
- `Selagraph.project(source, target)` — project a document to a target
  (`json` today): `{"ok" => true, "output" => "..."}` or diagnostics.
- `Selagraph.fmt(source)` — format a document in its canonical form:
  `{"ok" => true, "text" => "..."}` or diagnostics.
- `Selagraph.test(suite_dir)` — run the conformance suite in a directory
  (R8): `{"ok" => true, "passed" => N, "failed" => M, "failures" => [{"id",
  "clause", "message"}]}` or `{"ok" => false, "error" => "..."}`.
- `Selagraph.test_files(files)` — run a conformance suite given in memory: a
  Hash of suite-relative path to text, with the same result as `test`.

## Development

```sh
bundle install
bundle exec rake compile
SELAGRAPH_SUITE=../selagraph-rs/testsuite ruby -Ilib test/test_selagraph.rb
```

`rake compile` builds `ext/selagraph_native` (magnus + rb_sys + cargo) and
installs the compiled extension as `lib/selagraph_native.bundle` (`.so` on
Linux). The specification is the Core and Extension series at
[selagraph.org/docs](https://www.selagraph.org/docs/); the conformance suite is
[selagraph/testsuite](https://github.com/selagraph/testsuite).
