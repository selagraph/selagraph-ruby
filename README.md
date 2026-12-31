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
  diagnostics. `options` is an optional Hash (or its JSON text) with
  `limits` (an object of numeric budgets `steps`, `iterations`, `depth` and
  `output`; a `limits { … }` node of the document overrides the fields it
  names) and `inputs` (an object of external input name to value bound
  before the document's own `let` bindings), as the C ABI's
  `selagraph_evaluate` takes them. An unknown or malformed option returns
  `{"ok" => false, "error" => "..."}`.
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
- `Selagraph.diff(base, source)` — semantic diff of two documents
  (Extension 10): `{"ok" => true, "equal" => true|false, "diff" => [...]}`
  or diagnostics. Each change carries `kind` (`node-added`, `node-removed`,
  `slot-changed`, `content-changed`), `target`, and the operation's fields
  (`type` for `node-added`; `slot`, `from`, `to` for `slot-changed`).
- `Selagraph.merge(base, ours, theirs, policy = nil)` — three-way merge
  (Extension 10). A clean or policy-resolved merge (`policy` is `ours`,
  `theirs` or `both`) returns `{"ok" => true, "conflicts" => [{id, target,
  slot, ours, theirs, resolution}], "text" => "...", "document" => {...}}`;
  unresolved conflicts return `{"ok" => false, "diagnostics" => [...SG-Diff-002
  ...], "conflicts" => [...]}`; an unknown policy returns `{"ok" => false,
  "error" => "..."}`.
- `Selagraph.review(source, base = nil)` — list the review annotations of a
  document (Extension 10): `{"ok" => true, "reviews" => [{path, reviewer,
  date, target, state, text}], ...}`; with a baseline the result also carries
  `equal` and `diff` from `base` to `source`. Invalid annotation states
  report `SG-Diff-003`.
- `Selagraph.convert(source, from_surface, to_surface = nil)` — convert a
  document between surfaces (Extension 2). Surface names are `sel`,
  `asciidoc` (`adoc`), `markdown` (`md`) and `pandoc-json` (`pandoc`);
  `to_surface` defaults to `sel`: `{"ok" => true, "text" => "...", "losses"
  => [{path, reason}], "diagnostics" => [...]}` or diagnostics. An unknown
  surface returns `{"ok" => false, "error" => "..."}`.
- `Selagraph.render(source, target, options = nil)` — render a document to a
  projection target with the options of the CLI `render` verb: `theme`
  (`default`, `light`, `dark`, `print`), `highlight`, `stream`, `source_map`,
  `locale`, and the security view options `view` (`full`, `protected`,
  `sanitized`), `holder`, `capabilities`, `keys` and `now`. Returns
  `{"ok" => true, "output" => "...", "losses" => [...]}`, with `chunks` when
  `stream` is set or `source_map` when `source_map` is set (binary output
  carries `output_hex`), or diagnostics. Unknown or malformed options return
  `{"ok" => false, "error" => "..."}`.
- `Selagraph.protect(source, options = nil)` — protect a document
  (Extension 7): classify its nodes, encrypt protected content, mute muted
  content and sign chain anchors. `options` accepts `holder`, `capabilities`,
  `keys`, `now` and `target` (`json` by default). Returns `{"ok" => true,
  "target" => "...", "output" => "...", "classifications" => {path =>
  level}, "anchors" => [{id, path, ok, reason}], "muted" => {path =>
  address}, "protected" => [path]}` or diagnostics.
- `Selagraph.verify_chain(source, options = nil)` — verify the chain anchors
  of a document (Extension 7): `{"ok" => true, "anchors" => [{id, path, ok,
  reason}]}` or diagnostics (a failed anchor is `SG-Security-007`).
- `Selagraph.lock(source)` — resolve the model imports of a document into the
  lockfile text without writing a file: `{"ok" => true, "lock" => "<yaml>",
  "entries" => {module => {version, location, checksum}}}` or diagnostics.

The option arguments of `evaluate`, `render`, `protect` and `verify_chain`
are Ruby Hashes (symbol or string keys; values nil, boolean, number, string,
symbol, array or Hash) or their JSON text. Unknown options and malformed
values return `{"ok" => false, "error" => "..."}` as the C ABI does.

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
