# Changelog

## 0.0.11 - 2027-01-02

- Pin the engine to selagraph 0.0.22 (`ext/selagraph_native/Cargo.toml`,
  `ext/selagraph_native/Cargo.lock`), cut from the 686-case conformance suite.
  Update the engine checkouts of `.github/workflows/ci.yml` and
  `.github/workflows/release.yml` and the cache keys of
  `.github/actions/setup-enprot-stack/action.yml` to `selagraph-v0.0.22`.
- Run the 686-case conformance suite (`selagraph/testsuite` at
  `selagraph-v0.0.22`): 686 passed, 0 failed.
- Follow the engine version scheme: Ruby `0.0.11` is engine major 0, engine
  minor 0, Ruby runtime patch 11 (`enginemajor.engineminor.runtimepatch`).
- Follow engine 0.0.22's additive projection matrix fields (`served`,
  `description`, `diagnostic` and `reason`).
- Declare the C ABI version contract: `Selagraph::ABI_VERSION` (1 for
  Edition 1.0) and `Selagraph.abi_version`.
- Document engine 0.0.22 and the 686-case conformance suite in `README.md`.

## 0.0.10 - 2027-01-01

- Pin the engine to selagraph 0.0.21 (`ext/selagraph_native/Cargo.toml`,
  `ext/selagraph_native/Cargo.lock`): engine 0.0.21 keeps the 0.0.20 API
  surface and ships the 527-case conformance suite. Update the engine
  checkouts of `.github/workflows/ci.yml` and `.github/workflows/release.yml`
  and the cache keys of `.github/actions/setup-enprot-stack/action.yml` to
  `selagraph-v0.0.21`.
- Run the 527-case conformance suite (`selagraph/testsuite` at
  `selagraph-v0.0.21`): 527 passed, 0 failed.
- Rebuild and test the platform gem extension (`arm64-darwin`) against engine
  0.0.21.
- Document engine 0.0.21 and the 527-case conformance suite in `README.md`.

## 0.0.9 - 2027-01-01

- Pin the engine to selagraph 0.0.20 (`ext/selagraph_native/Cargo.toml`).
- Bind the engine 0.0.20 verbs `import_lml`, `export_lml`, `lml_round_trip`,
  `profile_info`, `profile_validate` and `evaluator_check`.
- Support the engine 0.0.20 interoperability surfaces in `convert`
  (`niso-sts`, `jats`, `dita`, `s1000d`, `iirds`, `aas-json`, `linkml`,
  `shacl`, `owl`, `xliff`) and the new projection targets in `render`.
- Report `constraint` and `suggestion` on diagnostics where the engine
  supplies them, matching the C ABI shape.
- Update the built-in type vocabulary expectations for engine 0.0.20.
- Build and publish precompiled platform gems for `x86_64-linux`,
  `aarch64-linux`, `x86_64-darwin` and `arm64-darwin` in the release
  workflow; platform gems carry the compiled extension and no longer depend
  on `rb_sys`.
- Document the source-gem prerequisites accurately in `README.md` and
  `CONTRIBUTING.md`.
