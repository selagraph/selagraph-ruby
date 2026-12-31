//! The Ruby bindings for Selagraph.
//!
//! The engine is the `selagraph` crate; this cdylib binds its parser,
//! evaluator, projections, formatter, diagnostics, model descriptions,
//! materialization and conformance runner to Ruby through magnus. No rule of
//! the language is implemented here.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use magnus::{function, prelude::*, Error, RHash, Ruby, Value};

use selagraph::core::Diagnostic;
use selagraph::Document;

/// The base directory relative model imports resolve against: the working
/// directory, the same base the C ABI uses.
const WORKING_BASE: &str = "";

fn parse_document(text: &str) -> Result<Document, Vec<Diagnostic>> {
    selagraph::parser::parse_with_base(text, Some(Path::new(WORKING_BASE)))
}

/// Convert a JSON value into real Ruby values: Hash with String keys, Array,
/// String, Integer, Float, true, false and nil.
fn json_to_ruby(ruby: &Ruby, value: &serde_json::Value) -> Result<Value, Error> {
    Ok(match value {
        serde_json::Value::Null => ruby.qnil().as_value(),
        serde_json::Value::Bool(flag) => ruby.into_value(*flag),
        serde_json::Value::Number(number) => {
            if let Some(integer) = number.as_i64() {
                ruby.into_value(integer)
            } else if let Some(integer) = number.as_u64() {
                ruby.into_value(integer)
            } else if let Some(float) = number.as_f64() {
                ruby.into_value(float)
            } else {
                return Err(Error::new(
                    ruby.exception_arg_error(),
                    format!("the graph carries an unsupported number: {number}"),
                ));
            }
        }
        serde_json::Value::String(text) => ruby.str_new(text).as_value(),
        serde_json::Value::Array(items) => {
            let array = ruby.ary_new_capa(items.len());
            for item in items {
                array.push(json_to_ruby(ruby, item)?)?;
            }
            array.as_value()
        }
        serde_json::Value::Object(entries) => {
            let hash = ruby.hash_new_capa(entries.len());
            for (key, item) in entries {
                hash.aset(ruby.str_new(key), json_to_ruby(ruby, item)?)?;
            }
            hash.as_value()
        }
    })
}

fn ok_hash(ruby: &Ruby) -> Result<RHash, Error> {
    let hash = ruby.hash_new();
    hash.aset(ruby.str_new("ok"), true)?;
    Ok(hash)
}

fn diagnostic_value(ruby: &Ruby, diagnostic: &Diagnostic) -> Result<Value, Error> {
    let hash = ruby.hash_new();
    hash.aset(ruby.str_new("code"), ruby.str_new(&diagnostic.code))?;
    hash.aset(ruby.str_new("path"), ruby.str_new(&diagnostic.path))?;
    if let Some(slot) = diagnostic.slot.as_deref() {
        hash.aset(ruby.str_new("slot"), ruby.str_new(slot))?;
    }
    if let Some(value) = diagnostic.value.as_deref() {
        hash.aset(ruby.str_new("value"), ruby.str_new(value))?;
    }
    hash.aset(ruby.str_new("message"), ruby.str_new(&diagnostic.message))?;
    Ok(hash.as_value())
}

fn diagnostics_result(ruby: &Ruby, diagnostics: &[Diagnostic]) -> Result<Value, Error> {
    let hash = ruby.hash_new();
    hash.aset(ruby.str_new("ok"), false)?;
    let items = ruby.ary_new_capa(diagnostics.len());
    for diagnostic in diagnostics {
        items.push(diagnostic_value(ruby, diagnostic)?)?;
    }
    hash.aset(ruby.str_new("diagnostics"), items)?;
    Ok(hash.as_value())
}

/// The model graph of a document as Ruby values, through the engine's JSON
/// projection.
fn graph_value(ruby: &Ruby, document: &Document) -> Result<Value, Error> {
    let json = selagraph::projections::to_json(document);
    let graph: serde_json::Value = serde_json::from_str(&json).map_err(|error| {
        Error::new(
            ruby.exception_runtime_error(),
            format!("the engine produced invalid graph JSON: {error}"),
        )
    })?;
    json_to_ruby(ruby, &graph)
}

fn suite_result(
    ruby: &Ruby,
    result: Result<selagraph::conformance::Report, String>,
) -> Result<Value, Error> {
    let hash = ruby.hash_new();
    match result {
        Ok(report) => {
            hash.aset(ruby.str_new("ok"), true)?;
            hash.aset(ruby.str_new("passed"), report.passed)?;
            hash.aset(ruby.str_new("failed"), report.failed)?;
            let failures = ruby.ary_new_capa(report.failures.len());
            for failure in &report.failures {
                let item = ruby.hash_new();
                item.aset(ruby.str_new("id"), ruby.str_new(&failure.id))?;
                item.aset(ruby.str_new("clause"), ruby.str_new(&failure.clause))?;
                item.aset(ruby.str_new("message"), ruby.str_new(&failure.message))?;
                failures.push(item)?;
            }
            hash.aset(ruby.str_new("failures"), failures)?;
            Ok(hash.as_value())
        }
        Err(message) => {
            hash.aset(ruby.str_new("ok"), false)?;
            hash.aset(ruby.str_new("error"), ruby.str_new(&message))?;
            Ok(hash.as_value())
        }
    }
}

/// The version of the engine.
fn version() -> &'static str {
    selagraph::VERSION
}

/// Parse a Selagraph document: `{"ok" => true}` or the diagnostics of R3.
fn parse(ruby: &Ruby, source: String) -> Result<Value, Error> {
    match parse_document(&source) {
        Ok(_) => Ok(ok_hash(ruby)?.as_value()),
        Err(diagnostics) => diagnostics_result(ruby, &diagnostics),
    }
}

/// Parse a document and return its model graph.
fn parse_json(ruby: &Ruby, source: String) -> Result<Value, Error> {
    match parse_document(&source) {
        Ok(document) => {
            let hash = ok_hash(ruby)?;
            hash.aset(ruby.str_new("graph"), graph_value(ruby, &document)?)?;
            Ok(hash.as_value())
        }
        Err(diagnostics) => diagnostics_result(ruby, &diagnostics),
    }
}

/// Read a document and evaluate its assertions.
fn check(ruby: &Ruby, source: String) -> Result<Value, Error> {
    let document = match parse_document(&source) {
        Ok(document) => document,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    match selagraph::eval::evaluate(&document) {
        Ok(_) => {
            let hash = ok_hash(ruby)?;
            hash.aset(ruby.str_new("diagnostics"), ruby.ary_new())?;
            Ok(hash.as_value())
        }
        Err(diagnostics) => diagnostics_result(ruby, &diagnostics),
    }
}

/// Evaluate a document and return its evaluated model graph.
///
/// The optional second argument (evaluation options) is accepted for API
/// compatibility and ignored, as the C ABI ignores its options argument.
fn evaluate(ruby: &Ruby, args: &[Value]) -> Result<Value, Error> {
    if args.is_empty() || args.len() > 2 {
        return Err(Error::new(
            ruby.exception_arg_error(),
            format!(
                "wrong number of arguments (given {}, expected 1..2)",
                args.len()
            ),
        ));
    }
    let source: String = String::try_convert(args[0])?;
    match parse_document(&source) {
        Err(diagnostics) => diagnostics_result(ruby, &diagnostics),
        Ok(document) => match selagraph::eval::evaluate(&document) {
            Ok(evaluated) => {
                let hash = ok_hash(ruby)?;
                hash.aset(ruby.str_new("graph"), graph_value(ruby, &evaluated)?)?;
                Ok(hash.as_value())
            }
            Err(diagnostics) => diagnostics_result(ruby, &diagnostics),
        },
    }
}

/// Project a document to a target (`json` today).
fn project(ruby: &Ruby, source: String, target: String) -> Result<Value, Error> {
    let document = match parse_document(&source) {
        Ok(document) => document,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    let evaluated = match selagraph::eval::evaluate(&document) {
        Ok(evaluated) => evaluated,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    match selagraph::projections::project(&evaluated, &target) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(output) => {
                let hash = ok_hash(ruby)?;
                hash.aset(ruby.str_new("output"), ruby.str_new(&output))?;
                Ok(hash.as_value())
            }
            Err(error) => Err(Error::new(
                ruby.exception_encoding_error(),
                format!("the projection is not valid UTF-8: {error}"),
            )),
        },
        Err(diagnostics) => diagnostics_result(ruby, &diagnostics),
    }
}

/// Format a document in its canonical form (Core II, Normalizations).
fn fmt(ruby: &Ruby, source: String) -> Result<Value, Error> {
    match selagraph::fmt::format_with_base(&source, Some(Path::new(WORKING_BASE))) {
        Ok(formatted) => {
            let hash = ok_hash(ruby)?;
            hash.aset(ruby.str_new("text"), ruby.str_new(&formatted))?;
            Ok(hash.as_value())
        }
        Err(diagnostics) => diagnostics_result(ruby, &diagnostics),
    }
}

/// Report the live diagnostics of a document: parse with recovery, run the
/// static check and evaluate it, collecting every diagnostic in document
/// order.
fn diagnostics(ruby: &Ruby, source: String) -> Result<Value, Error> {
    let output = match selagraph::parser::parse_recovering(
        &source,
        &selagraph::parser::ParseOptions {
            base: Some(Path::new(WORKING_BASE)),
            ..Default::default()
        },
    ) {
        Ok(output) => output,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    let mut diagnostics = output.diagnostics;
    if diagnostics.is_empty() {
        let static_diagnostics = selagraph::check::check(&output.document);
        if static_diagnostics.is_empty() {
            if let Err(evaluation_diagnostics) = selagraph::eval::evaluate(&output.document) {
                diagnostics.extend(evaluation_diagnostics);
            }
        } else {
            diagnostics.extend(static_diagnostics);
        }
    }
    if diagnostics.is_empty() {
        let hash = ok_hash(ruby)?;
        hash.aset(ruby.str_new("diagnostics"), ruby.ary_new())?;
        Ok(hash.as_value())
    } else {
        diagnostics_result(ruby, &diagnostics)
    }
}

/// Generate the projection matrix of a document from the projection
/// declarations of its loaded models (R4).
fn matrix(ruby: &Ruby, source: String) -> Result<Value, Error> {
    let document = match parse_document(&source) {
        Ok(document) => document,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    let rows: Vec<serde_json::Value> = selagraph::projections::matrix(&document)
        .into_iter()
        .map(|row| {
            let mut entry = serde_json::json!({
                "type": row.type_value,
                "model": row.model,
                "projection": row.projection,
                "target": row.target,
            });
            if let Some(description) = row.description {
                entry["description"] = serde_json::Value::String(description);
            }
            entry
        })
        .collect();
    let hash = ok_hash(ruby)?;
    hash.aset(
        ruby.str_new("matrix"),
        json_to_ruby(ruby, &serde_json::Value::Array(rows))?,
    )?;
    Ok(hash.as_value())
}

/// Round-trip a document through its canonical form (Core II, Round trip).
fn round_trip(ruby: &Ruby, source: String) -> Result<Value, Error> {
    match selagraph::fmt::round_trip(&source, Some(Path::new(WORKING_BASE))) {
        Ok(differences) => {
            let hash = ok_hash(ruby)?;
            hash.aset(ruby.str_new("lossless"), differences.is_empty())?;
            hash.aset(
                ruby.str_new("differences"),
                json_to_ruby(ruby, &serde_json::json!(differences))?,
            )?;
            Ok(hash.as_value())
        }
        Err(diagnostics) => diagnostics_result(ruby, &diagnostics),
    }
}

/// Describe a type value in machine-readable form (Core II). `source` is the
/// document whose resolved vocabulary answers the query; `nil` queries the
/// built-in modules' vocabulary.
fn describe(ruby: &Ruby, args: &[Value]) -> Result<Value, Error> {
    if args.is_empty() || args.len() > 2 {
        return Err(Error::new(
            ruby.exception_arg_error(),
            format!(
                "wrong number of arguments (given {}, expected 1..2)",
                args.len()
            ),
        ));
    }
    let type_value: String = String::try_convert(args[0])?;
    let source: Option<String> = if args.len() == 2 {
        Option::<String>::try_convert(args[1])?
    } else {
        None
    };
    let description = match source {
        None => selagraph::schema::describe(&selagraph::lml::Vocabulary::builtin(), &type_value),
        Some(text) => match parse_document(&text) {
            Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
            Ok(document) => {
                let value = selagraph::eval::describe(&document, &type_value);
                selagraph::schema::value_to_json(&value)
            }
        },
    };
    let hash = ok_hash(ruby)?;
    hash.aset(
        ruby.str_new("description"),
        json_to_ruby(ruby, &description)?,
    )?;
    Ok(hash.as_value())
}

/// List the type values a document has available (`types.available`); `nil`
/// lists the type values of the built-in modules.
fn types(ruby: &Ruby, args: &[Value]) -> Result<Value, Error> {
    if args.len() > 1 {
        return Err(Error::new(
            ruby.exception_arg_error(),
            format!(
                "wrong number of arguments (given {}, expected 0..1)",
                args.len()
            ),
        ));
    }
    let source: Option<String> = if args.is_empty() {
        None
    } else {
        Option::<String>::try_convert(args[0])?
    };
    let types = match source {
        None => selagraph::lml::Vocabulary::builtin().type_values(),
        Some(text) => match parse_document(&text) {
            Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
            Ok(document) => selagraph::eval::available_types(&document),
        },
    };
    let hash = ok_hash(ruby)?;
    hash.aset(
        ruby.str_new("types"),
        json_to_ruby(ruby, &serde_json::json!(types))?,
    )?;
    Ok(hash.as_value())
}

/// Materialize the typed nodes of a document into the classes of its imported
/// models and write each through the model's own wire mapping (Extension 3).
fn materialize(ruby: &Ruby, source: String, format: String) -> Result<Value, Error> {
    let document = match parse_document(&source) {
        Ok(document) => document,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    let evaluated = match selagraph::eval::evaluate(&document) {
        Ok(evaluated) => evaluated,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    match selagraph::materialize::materialize(&evaluated, &format) {
        Err(diagnostics) => diagnostics_result(ruby, &diagnostics),
        Ok(instances) => {
            let items: Vec<serde_json::Value> = instances
                .into_iter()
                .map(|item| {
                    serde_json::json!({
                        "path": item.path,
                        "type": item.type_value,
                        "text": item.text,
                    })
                })
                .collect();
            let hash = ok_hash(ruby)?;
            hash.aset(
                ruby.str_new("instances"),
                json_to_ruby(ruby, &serde_json::Value::Array(items))?,
            )?;
            Ok(hash.as_value())
        }
    }
}

/// Install a virtual file map: a Hash of path relative to the working root to
/// its text. The files are what relative model imports, schemas and
/// collection members resolve to; an empty Hash clears the map.
fn install_files(ruby: &Ruby, files: RHash) -> Result<Value, Error> {
    let files_map: BTreeMap<String, String> = match files.to_btree_map::<String, String>() {
        Ok(files) => files,
        Err(error) => {
            let hash = ruby.hash_new();
            hash.aset(ruby.str_new("ok"), false)?;
            hash.aset(
                ruby.str_new("error"),
                ruby.str_new(&format!(
                    "the installed files are not a JSON object of path to text: {error}"
                )),
            )?;
            return Ok(hash.as_value());
        }
    };
    let count = files_map.len();
    let map: BTreeMap<PathBuf, String> = files_map
        .into_iter()
        .map(|(path, text)| (PathBuf::from(path), text))
        .collect();
    selagraph::vfs::install(map);
    let hash = ok_hash(ruby)?;
    hash.aset(ruby.str_new("files"), count)?;
    Ok(hash.as_value())
}

/// Run the conformance suite in a directory (R8).
fn test(ruby: &Ruby, suite_dir: String) -> Result<Value, Error> {
    suite_result(
        ruby,
        selagraph::conformance::run_suite(Path::new(&suite_dir)),
    )
}

/// Run a conformance suite given in memory (R8): a Hash of suite-relative
/// path to text.
fn test_files(ruby: &Ruby, files: RHash) -> Result<Value, Error> {
    let files_map: BTreeMap<String, String> = files
        .to_btree_map::<String, String>()
        .map_err(|error| Error::new(ruby.exception_type_error(), error.to_string()))?;
    let files_json = serde_json::to_string(&files_map).map_err(|error| {
        Error::new(
            ruby.exception_runtime_error(),
            format!("the suite files are not a JSON object of path to text: {error}"),
        )
    })?;
    let files: BTreeMap<String, String> = serde_json::from_str(&files_json).map_err(|error| {
        Error::new(
            ruby.exception_runtime_error(),
            format!("the suite files are not a JSON object of path to text: {error}"),
        )
    })?;
    suite_result(ruby, selagraph::conformance::run_suite_from_files(&files))
}

#[magnus::init]
fn init(ruby: &Ruby) -> Result<(), Error> {
    let module = ruby.define_module("Selagraph")?;
    module.define_singleton_method("version", function!(version, 0))?;
    module.define_singleton_method("parse", function!(parse, 1))?;
    module.define_singleton_method("parse_json", function!(parse_json, 1))?;
    module.define_singleton_method("check", function!(check, 1))?;
    module.define_singleton_method("evaluate", function!(evaluate, -1))?;
    module.define_singleton_method("project", function!(project, 2))?;
    module.define_singleton_method("fmt", function!(fmt, 1))?;
    module.define_singleton_method("diagnostics", function!(diagnostics, 1))?;
    module.define_singleton_method("matrix", function!(matrix, 1))?;
    module.define_singleton_method("round_trip", function!(round_trip, 1))?;
    module.define_singleton_method("describe", function!(describe, -1))?;
    module.define_singleton_method("types", function!(types, -1))?;
    module.define_singleton_method("materialize", function!(materialize, 2))?;
    module.define_singleton_method("install_files", function!(install_files, 1))?;
    module.define_singleton_method("test", function!(test, 1))?;
    module.define_singleton_method("test_files", function!(test_files, 1))?;
    Ok(())
}
