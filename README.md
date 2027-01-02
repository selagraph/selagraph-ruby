# selagraph-ruby

The Ruby runtime for Selagraph.

Rust-first: the engine is written once in
[selagraph/selagraph-rs](https://github.com/selagraph/selagraph-rs) and this
gem binds to it through a **magnus** native extension over the `selagraph`
crate (engine 0.0.22). No rule of the language is implemented here.

## Installation

Precompiled platform gems carry the magnus native extension (and with it the
engine crate), so installing them needs no Rust toolchain, compiler or
Botan/librnp stack:

| Platform | Gem platform |
|---|---|
| Linux x86_64 | `x86_64-linux` |
| Linux aarch64 | `aarch64-linux` |
| macOS x86_64 | `x86_64-darwin` |
| macOS arm64 | `arm64-darwin` |

```sh
gem install selagraph
# or select a platform explicitly
gem install selagraph --platform arm64-darwin
```

Where no platform gem matches, `gem install selagraph` falls back to the
source gem and compiles the extension with cargo at install time. The source
gem needs:

- a Rust toolchain (Rust 1.89 or later, the `selagraph` crate's MSRV);
- a C/C++ toolchain (`gcc`/`clang`, `make`), `cmake`, `python3`, `git` and
  `pkg-config`;
- Botan 3, discoverable through pkg-config as `botan-3` (for example
  `brew install botan pkgconf` on macOS, or a distribution `botan-3`
  development package such as `libbotan-3-dev` on Debian/Ubuntu or
  `botan3-devel` on Fedora).

The engine's `vendored-rnp` build compiles `librnp` and its own Botan from
source during the build; a system `librnp` package is not required.

## Usage

```ruby
require "selagraph"

Selagraph.version                       # => "0.0.22", the engine version
Selagraph.parse("~~ Scope\ntype: x.y\n") # {"ok" => false, "diagnostics" => [...]}
```

## API

- `Selagraph.version` — the version of the engine (`selagraph` crate).
- `Selagraph.abi_version` — the C ABI major the linked engine implements
  (`1` for Edition 1.0); `Selagraph::ABI_VERSION` declares the major this
  runtime binds.
- `Selagraph.parse(source)` — parse a document: `{"ok" => true}` or
  `{"ok" => false, "diagnostics" => [...]}`. A diagnostic is a Hash with
  `code`, `path`, `message`, and `slot`, `value`, `constraint`/`suggestion`
  where the engine names them (the stable codes of R3).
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
  "served", "description"?, "diagnostic"?, "reason"?}]}` or diagnostics.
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
  `asciidoc` (`adoc`), `markdown` (`md`), `rst`, `cham`, `pandoc-json`
  (`pandoc`), `niso-sts`, `jats`, `dita`, `s1000d`, `iirds`, `aas-json`
  (`aas`), `linkml`, `shacl`, `owl` (`turtle`) and `xliff`; `to_surface`
  defaults to `sel`: `{"ok" => true, "text" => "...", "losses" =>
  [{path, reason}], "diagnostics" => [...]}` or diagnostics. An unknown
  surface returns `{"ok" => false, "error" => "..."}`.
- `Selagraph.render(source, target, options = nil)` — render a document to a
  projection target with the options of the CLI `render` verb: targets are
  the engine targets (`json`, `yaml`, `xml`, `csv`, `text`, `jsonld`, `html`,
  `pdf`, `svg`, `epub`, `toml`, `lml`, `urn`, `rdf`, `mathml`, `latex`,
  `omml`, `openmath`, `cml`, `skos`, `rxl`, `niso-sts`, `jats`, `dita`,
  `s1000d`, `iirds`, `aas-json`, `linkml`, `shacl`, `owl`, `xliff`, ...).
  Options are `theme` (`default`, `light`, `dark`, `print`), `highlight`,
  `stream`, `source_map`, `locale`, and the security view options `view`
  (`full`, `protected`, `sanitized`), `holder`, `capabilities`, `keys` and
  `now`. Returns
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
- `Selagraph.import_lml(source)` — parse canonical LML 1.0 text and return
  its canonical interchange report: `{"ok" => true, "canonical" => "...",
  "is_canonical" => true|false, "fixed_point" => true|false, "coverage" =>
  {...}, "requires" => [...], "namespaces" => [...], "diagnostics" => [...]}`
  or `{"ok" => false, "diagnostics" => [...]}` when the text does not parse.
- `Selagraph.export_lml(source)` — export a Selagraph document to canonical
  LML text: `{"ok" => true, "output" => "...", "fixed_point" => true|false}`
  or diagnostics.
- `Selagraph.lml_round_trip(source)` — verify a canonical LML load, dump and
  load round trip: `{"ok" => true, "canonical" => "...", "fixed_point" =>
  true|false, "graph_preserved" => true|false}` or diagnostics.
- `Selagraph.profile_info(name)` — inspect a built-in canonical LML profile
  (`selm` or `primmel`): `{"ok" => true, "profile" => {...}, "manifest_lml"
  => "...", "model_lml" => "...", "capabilities" => {...}, "diagnostics" =>
  []}` or `{"ok" => false, "diagnostics" => [...]}` with `SG-Profile-003` for
  an unknown profile.
- `Selagraph.profile_validate(source)` — validate a canonical LML profile
  manifest or profile-aware canonical LML document: the JSON validation report
  (`{"ok" => true|false, "manifest"|"profile" => {...}, "diagnostics" =>
  [...]}`) or diagnostics.
- `Selagraph.evaluator_check(source, options = nil)` — delegate `check`,
  `coverage`, `verdict` or `evaluation` to the external Primmel evaluator.
  `options` accepts `query` (default `check`), `provider` (default `primmel`;
  `external:primmel` is accepted), `subject` and `roots` (root directories
  for path confinement). Returns the structured evaluator outcome
  `{"ok" => ..., "status" => "ok"|"degraded"|"error", "provider" => "...",
  "query" => "...", "results" => ..., "diagnostics" => [...], "provenance" =>
  {...}}`, including the explicit degraded diagnostic `SG-Evaluator-001`
  when the evaluator is unavailable and `SG-Evaluator-002` for an unknown
  query; no verdict is fabricated. Unknown or malformed options return
  `{"ok" => false, "error" => "..."}`.

The option arguments of `evaluate`, `render`, `protect`, `verify_chain` and
`evaluator_check` are Ruby Hashes (symbol or string keys; values nil, boolean,
number, string, symbol, array or Hash) or their JSON text. Unknown options
and malformed values return `{"ok" => false, "error" => "..."}` as the C ABI
does.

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
Linux). Building against the engine crate needs the same native prerequisites
as a source-gem install: Rust 1.89+, a C/C++ toolchain (`gcc`/`clang`,
`make`), `cmake`, `python3`, `git`, `pkg-config` and Botan 3 (pkg-config
module `botan-3`); `vendored-rnp` compiles `librnp` and its own Botan from
source during the build. CI builds the pinned minimal Botan through
`.github/actions/setup-enprot-stack` (the engine's
`scripts/ci/prepare-botan-src.sh` and `install-botan.sh`). See
[CONTRIBUTING.md](CONTRIBUTING.md) and the
[selagraph-rs README](https://github.com/selagraph/selagraph-rs#native-prerequisites-enprot)
for the setup. The specification is the Core and Extension series at
[selagraph.org/docs](https://www.selagraph.org/docs/); the conformance suite is
[selagraph/testsuite](https://github.com/selagraph/testsuite). The extension
pins the engine to `selagraph` 0.0.22 (`selagraph-v0.0.22`) and passes the
686-case conformance suite shipped at that engine tag.

## Versioning

The gem version has the form `<engine major>.<engine minor>.<Ruby runtime
patch>`: the first two components equal the major and minor of the engine it
binds, and the third is the Ruby runtime's own patch. Ruby `0.0.11` therefore
pins engine 0.0.22 (`selagraph-v0.0.22`) as runtime patch 11 on the 0.0 engine
line.
