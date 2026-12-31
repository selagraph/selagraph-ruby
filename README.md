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
  diagnostics. `options` is accepted for signature compatibility with the C
  ABI (`selagraph-ffi`), which ignores its options argument too; it has no
  effect.
- `Selagraph.project(source, target)` — project a document to a target
  (`json` today): `{"ok" => true, "output" => "..."}` or diagnostics.
- `Selagraph.fmt(source)` — format a document in its canonical form:
  `{"ok" => true, "text" => "..."}` or diagnostics.
- `Selagraph.diagnostics(source)` — report the live diagnostics of a
  document: parse with recovery, then the static check and evaluation when
  parsing is clean, in document order: `{"ok" => true, "diagnostics" => []}`
  or diagnostics.
- `Selagraph.matrix(source)` — generate the projection matrix from the
  projection declarations of the document's loaded models (R4):
  `{"ok" => true, "matrix" => [{"type", "model", "projection", "target",
  "description"?}]}` or diagnostics.
- `Selagraph.round_trip(source)` — round-trip a document through its
  canonical form: `{"ok" => true, "lossless" => true|false, "differences" =>
  [...]}` or diagnostics.
- `Selagraph.describe(type_value, source = nil)` — describe a type value in
  machine-readable form (`type`, `slots`, `subtypes`, `slot-details`,
  `mappings`, and `class`/`model`/`abstract` where it resolves to a class):
  `{"ok" => true, "description" => {...}}` or diagnostics. A `nil` `source`
  queries the built-in modules' vocabulary.
- `Selagraph.types(source = nil)` — list the type values a document has
  available (`types.available`): `{"ok" => true, "types" => [...]}` or
  diagnostics. A `nil` `source` lists the built-in modules' type values.
- `Selagraph.materialize(source, format)` — materialize the typed nodes of a
  document into the classes of its imported models and write each through
  the model's own wire mapping (`json`, `yaml`, `xml`, `toml`):
  `{"ok" => true, "instances" => [{"path", "type", "text"}]}` or
  diagnostics.
- `Selagraph.install_files(files)` — install a virtual file map for relative
  model imports, schemas and collection members: a Hash of path relative to
  the working root to text. An empty Hash clears the map:
  `{"ok" => true, "files" => N}` or `{"ok" => false, "error" => "..."}`. The
  map is process-wide, as in the engine.
- `Selagraph.test(suite_dir)` — run the conformance suite in a directory
  (R8): `{"ok" => true, "passed" => N, "failed" => M, "failures" => [{"id",
  "clause", "message"}]}` or `{"ok" => false, "error" => "..."}`.
- `Selagraph.test_files(files)` — run a conformance suite given in memory: a
  Hash of suite-relative path to text, with the same result as `test`.

`use <module> from "<path>"` resolves relative model imports against the
process working directory, matching the C ABI (`WORKING_BASE = ""`); install
files with `Selagraph.install_files` to resolve them from an in-memory map.

## Development

```sh
bundle install
bundle exec rake compile
SELAGRAPH_SUITE=../selagraph-rs/testsuite ruby -Ilib test/test_selagraph.rb
```

`rake compile` builds `ext/selagraph_native` (magnus + rb_sys + cargo) and
installs the compiled extension as `lib/selagraph_native.bundle` (`.so` on
Linux). The engine crate carries its native prerequisites (a C/C++ toolchain,
`cmake`, `python3`, `git`, `pkg-config` and Botan 3); see the
[selagraph-rs README](https://github.com/selagraph/selagraph-rs#native-prerequisites-enprot)
for the setup. The specification is the Core and Extension series at
[selagraph.org/docs](https://www.selagraph.org/docs/); the conformance suite is
[selagraph/testsuite](https://github.com/selagraph/testsuite).
