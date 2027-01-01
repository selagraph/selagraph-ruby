# Changelog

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
