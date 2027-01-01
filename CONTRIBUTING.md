# Contributing to selagraph-ruby

The Ruby runtime binds the Selagraph engine
([selagraph/selagraph-rs](https://github.com/selagraph/selagraph-rs)) through a
magnus native extension (the `selagraph` crate). No rule of the language is
implemented here — the runtime is a binding and a call.

## Development prerequisites

Building the extension against the engine crate (and installing the source
gem) needs:

- Ruby 3.1 or later (CI uses Ruby 3.4) with Bundler;
- a Rust toolchain, Rust 1.89 or later (the `selagraph` crate's MSRV);
- a C/C++ toolchain (`gcc`/`clang`, `make`), `cmake`, `python3`, `git` and
  `pkg-config`;
- Botan 3, discoverable through pkg-config as `botan-3` (for example
  `brew install botan pkgconf` on macOS, `libbotan-3-dev` on Debian/Ubuntu
  or `botan3-devel` on Fedora).

The engine's `vendored-rnp` build compiles `librnp` and its own Botan from
source through `rnp-src` during the build, so a system `librnp` package is not
required. A precompiled platform gem needs none of the native stack or the
Rust toolchain at install.

## Build and test

```sh
bundle install
bundle exec rake compile
SELAGRAPH_SUITE=../selagraph-rs/testsuite ruby -Ilib test/test_selagraph.rb
```

`SELAGRAPH_SUITE` must point at the `testsuite/` submodule of the pinned
engine tag (`selagraph-v0.0.20`); when it is unset the conformance test is
skipped. The engine version is pinned in `ext/selagraph_native/Cargo.toml`
(the `selagraph` crate dependency), in the engine checkouts of
`.github/workflows/ci.yml` and `.github/workflows/release.yml`, and in the
cache keys of `.github/actions/setup-enprot-stack/action.yml`.

CI builds the pinned minimal Botan through
`.github/actions/setup-enprot-stack` (the engine's
`scripts/ci/prepare-botan-src.sh` and `install-botan.sh`); see the
[selagraph-rs README](https://github.com/selagraph/selagraph-rs#native-prerequisites-enprot)
for the full native setup.

## Platform gems

The release workflow builds precompiled platform gems for `x86_64-linux`,
`aarch64-linux`, `x86_64-darwin` and `arm64-darwin` by compiling the magnus
extension on each runner and building the gem with `SELAGRAPH_GEM_PLATFORM`
set. A platform gem carries `lib/selagraph_native.{so,bundle}` and does not
compile at install; the source gem carries `ext/` and compiles with cargo and
`rb_sys`. To build a platform gem locally:

```sh
bundle exec rake compile
SELAGRAPH_GEM_PLATFORM=arm64-darwin \
  gem build selagraph.gemspec --output dist/selagraph-arm64-darwin.gem
```

## Release

Releases use RubyGems Trusted Publishing through
`.github/workflows/release.yml` (environment `rubygems`). After the version
bump in `selagraph.gemspec` and `ext/selagraph_native/Cargo.toml` is on `main`,
trigger the workflow with `workflow_dispatch` on `main` (or publish a GitHub
release): the `publish` job builds and pushes the source gem and creates the
`vX.Y.Z` tag, and the `platform` matrix builds, tests and pushes each
platform gem. Use the `platform_only` dispatch input to rebuild platform gems
when the source gem is already released.
