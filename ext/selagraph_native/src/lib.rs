//! The Ruby bindings for Selagraph.
//!
//! The engine is the `selagraph` crate; this cdylib binds its parser,
//! evaluator, projections, formatter, diagnostics, model descriptions,
//! materialization and conformance runner to Ruby through magnus. No rule of
//! the language is implemented here.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use magnus::r_hash::ForEach;
use magnus::{function, prelude::*, Error, RArray, RHash, RString, Ruby, Symbol, Value};
use serde_json::{json, Map as JsonMap, Value as Json};

use selagraph::change::MergePolicy;
use selagraph::core::{Diagnostic, Span};
use selagraph::projections::{HtmlOptions, ProjectOptions, Theme};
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
    if let Some(constraint) = diagnostic.constraint.as_deref() {
        hash.aset(ruby.str_new("constraint"), ruby.str_new(constraint))?;
    }
    hash.aset(ruby.str_new("message"), ruby.str_new(&diagnostic.message))?;
    if let Some(suggestion) = diagnostic.suggestion.as_deref() {
        hash.aset(ruby.str_new("suggestion"), ruby.str_new(suggestion))?;
    }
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

/// The C ABI major the linked engine crate implements.
fn abi_version() -> u32 {
    selagraph::ABI_VERSION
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
/// The optional second argument is an options Hash (or its JSON text) with the
/// optional `limits` (an object of numeric budgets `steps`, `iterations`,
/// `depth` and `output`, the baseline a `limits { … }` node of the document
/// overrides) and `inputs` (an object of external input name to value) fields,
/// as the C ABI's `selagraph_evaluate` takes them. A malformed or unknown
/// option returns `{"ok" => false, "error" => "..."}`.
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
    let options = options_input(ruby, args.get(1).copied())?;
    let parsed_options = match parse_evaluate_options(options) {
        Ok(options) => options,
        Err(message) => return error_hash(ruby, &message),
    };
    match parse_document(&source) {
        Err(diagnostics) => diagnostics_result(ruby, &diagnostics),
        Ok(document) => {
            let evaluated = match &parsed_options {
                Some(options) => selagraph::eval::evaluate_with_inputs_and_limits(
                    &document,
                    &options.inputs,
                    &options.limits,
                ),
                None => selagraph::eval::evaluate(&document),
            };
            match evaluated {
                Ok(evaluated) => {
                    let hash = ok_hash(ruby)?;
                    hash.aset(ruby.str_new("graph"), graph_value(ruby, &evaluated)?)?;
                    Ok(hash.as_value())
                }
                Err(diagnostics) => diagnostics_result(ruby, &diagnostics),
            }
        }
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
                "served": row.served,
            });
            if let Some(description) = row.description {
                entry["description"] = serde_json::Value::String(description);
            }
            if let Some(diagnostic) = row.diagnostic {
                entry["diagnostic"] = serde_json::Value::String(diagnostic.to_string());
            }
            if let Some(reason) = row.reason {
                entry["reason"] = serde_json::Value::String(reason.to_string());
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

/// An error result: `{"ok" => false, "error" => "..."}`.
fn error_hash(ruby: &Ruby, message: &str) -> Result<Value, Error> {
    let hash = ruby.hash_new();
    hash.aset(ruby.str_new("ok"), false)?;
    hash.aset(ruby.str_new("error"), ruby.str_new(message))?;
    Ok(hash.as_value())
}

/// A Ruby String or Symbol argument as text.
fn string_arg(value: Value) -> Result<String, Error> {
    if let Some(symbol) = Symbol::from_value(value) {
        return Ok(symbol.name()?.into_owned());
    }
    String::try_convert(value)
}

/// A Hash key as text: a String or a Symbol.
fn ruby_key(ruby: &Ruby, key: Value) -> Result<String, Error> {
    if let Some(symbol) = Symbol::from_value(key) {
        return Ok(symbol.name()?.into_owned());
    }
    if key.is_kind_of(ruby.class_string()) {
        return RString::try_convert(key)?.to_string();
    }
    Err(Error::new(
        ruby.exception_type_error(),
        "the option hash keys must be strings or symbols",
    ))
}

fn number_from_f64(ruby: &Ruby, float: f64) -> Result<Json, Error> {
    match serde_json::Number::from_f64(float) {
        Some(number) => Ok(Json::Number(number)),
        None => Err(Error::new(
            ruby.exception_range_error(),
            format!("{float} is not a JSON number"),
        )),
    }
}

/// Convert a Ruby value into the JSON value model: nil, true/false, Integer,
/// Float, String, Symbol (as a string), Array and Hash (String or Symbol
/// keys).
fn ruby_to_json(ruby: &Ruby, value: Value) -> Result<Json, Error> {
    if value.is_nil() {
        return Ok(Json::Null);
    }
    if value.is_kind_of(ruby.class_true_class()) {
        return Ok(Json::Bool(true));
    }
    if value.is_kind_of(ruby.class_false_class()) {
        return Ok(Json::Bool(false));
    }
    if value.is_kind_of(ruby.class_integer()) {
        if let Ok(integer) = i64::try_convert(value) {
            return Ok(Json::Number(integer.into()));
        }
        if let Ok(integer) = u64::try_convert(value) {
            return Ok(Json::Number(integer.into()));
        }
        let float = f64::try_convert(value)?;
        return number_from_f64(ruby, float);
    }
    if value.is_kind_of(ruby.class_float()) {
        let float = f64::try_convert(value)?;
        return number_from_f64(ruby, float);
    }
    if value.is_kind_of(ruby.class_string()) {
        let text = RString::try_convert(value)?.to_string()?;
        return Ok(Json::String(text));
    }
    if let Some(symbol) = Symbol::from_value(value) {
        return Ok(Json::String(symbol.name()?.into_owned()));
    }
    if let Some(array) = RArray::from_value(value) {
        let len = array.len();
        let mut items = Vec::with_capacity(len);
        for index in 0..len {
            let item: Value = array.entry(index as isize)?;
            items.push(ruby_to_json(ruby, item)?);
        }
        return Ok(Json::Array(items));
    }
    if let Some(hash) = RHash::from_value(value) {
        let mut object = JsonMap::new();
        hash.foreach(|key: Value, item: Value| {
            let name = ruby_key(ruby, key)?;
            let converted = ruby_to_json(ruby, item)?;
            object.insert(name, converted);
            Ok(ForEach::Continue)
        })?;
        return Ok(Json::Object(object));
    }
    Err(Error::new(
        ruby.exception_type_error(),
        "the option value must be nil, true, false, a number, a string, a symbol, an array or a hash",
    ))
}

/// A JSON value the option parsers read, or option text that was not JSON.
enum OptionsInput {
    Json(Json),
    InvalidJson(String),
}

/// Read an optional options argument: nil for defaults, a Hash of options, or
/// option text as a JSON string.
fn options_input(ruby: &Ruby, value: Option<Value>) -> Result<Option<OptionsInput>, Error> {
    let Some(value) = value else {
        return Ok(None);
    };
    if value.is_nil() {
        return Ok(None);
    }
    if let Some(text) = RString::from_value(value) {
        let text = text.to_string()?;
        return Ok(Some(match serde_json::from_str::<Json>(&text) {
            Ok(json) => OptionsInput::Json(json),
            Err(error) => OptionsInput::InvalidJson(error.to_string()),
        }));
    }
    Ok(Some(OptionsInput::Json(ruby_to_json(ruby, value)?)))
}

fn json_kind(value: &Json) -> &'static str {
    match value {
        Json::Null => "null",
        Json::Bool(_) => "a boolean",
        Json::Number(_) => "a number",
        Json::String(_) => "a string",
        Json::Array(_) => "an array",
        Json::Object(_) => "an object",
    }
}

fn options_object(
    input: Option<OptionsInput>,
    verb: &str,
) -> Result<JsonMap<String, Json>, String> {
    let Some(input) = input else {
        return Ok(JsonMap::new());
    };
    match input {
        OptionsInput::InvalidJson(error) => {
            Err(format!("the {verb} options are not valid JSON: {error}"))
        }
        OptionsInput::Json(Json::Object(object)) => Ok(object),
        OptionsInput::Json(other) => Err(format!(
            "the {verb} options must be a JSON object, got {}",
            json_kind(&other)
        )),
    }
}

fn check_options(
    object: &JsonMap<String, Json>,
    allowed: &[&str],
    verb: &str,
) -> Result<(), String> {
    for key in object.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(format!("unknown {verb} option `{key}`"));
        }
    }
    Ok(())
}

fn string_option(value: &Json, verb: &str, key: &str) -> Result<String, String> {
    value.as_str().map(str::to_string).ok_or_else(|| {
        format!(
            "the {verb} option `{key}` must be a string, got {}",
            json_kind(value)
        )
    })
}

fn bool_option(value: &Json, verb: &str, key: &str) -> Result<bool, String> {
    value.as_bool().ok_or_else(|| {
        format!(
            "the {verb} option `{key}` must be a boolean, got {}",
            json_kind(value)
        )
    })
}

struct EvaluateOptions {
    limits: selagraph::eval::Limits,
    inputs: BTreeMap<String, selagraph::core::Value>,
}

fn parse_evaluate_options(input: Option<OptionsInput>) -> Result<Option<EvaluateOptions>, String> {
    if input.is_none() {
        return Ok(None);
    }
    let object = options_object(input, "evaluate")?;
    check_options(&object, &["limits", "inputs"], "evaluate")?;
    let mut limits = selagraph::eval::Limits::default();
    let mut inputs = BTreeMap::new();
    for (key, value) in &object {
        match key.as_str() {
            "limits" => limits = parse_limits(value)?,
            "inputs" => inputs = parse_inputs(value)?,
            _ => unreachable!("the option keys were checked above"),
        }
    }
    Ok(Some(EvaluateOptions { limits, inputs }))
}

fn parse_limits(value: &Json) -> Result<selagraph::eval::Limits, String> {
    let Json::Object(object) = value else {
        return Err(format!(
            "the evaluate option `limits` must be a JSON object of numeric budgets, got {}",
            json_kind(value)
        ));
    };
    let mut limits = selagraph::eval::Limits::default();
    for (key, value) in object {
        let Some(number) = value.as_u64() else {
            return Err(format!(
                "the evaluate option `limits.{key}` must be a non-negative integer, got {}",
                json_kind(value)
            ));
        };
        let number = usize::try_from(number).map_err(|_| {
            format!("the evaluate option `limits.{key}` is out of range for this target")
        })?;
        match key.as_str() {
            "steps" => limits.steps = number,
            "iterations" => limits.iterations = number,
            "depth" => limits.depth = number,
            "output" => limits.output = number,
            other => return Err(format!("unknown evaluation limit `{other}`")),
        }
    }
    Ok(limits)
}

fn parse_inputs(value: &Json) -> Result<BTreeMap<String, selagraph::core::Value>, String> {
    let Json::Object(object) = value else {
        return Err(format!(
            "the evaluate option `inputs` must be a JSON object of input name to JSON value, got {}",
            json_kind(value)
        ));
    };
    Ok(object
        .iter()
        .map(|(name, value)| (name.clone(), json_to_value(value)))
        .collect())
}

fn json_to_value(value: &Json) -> selagraph::core::Value {
    match value {
        Json::Null => selagraph::core::Value::Nil,
        Json::Bool(flag) => selagraph::core::Value::Boolean(*flag),
        Json::Number(number) => selagraph::core::Value::Number(number.as_f64().unwrap_or(0.0)),
        Json::String(text) => selagraph::core::Value::Text(text.clone()),
        Json::Array(items) => {
            selagraph::core::Value::List(items.iter().map(json_to_value).collect())
        }
        Json::Object(map) => selagraph::core::Value::Map(
            map.iter()
                .map(|(key, item)| (key.clone(), json_to_value(item)))
                .collect(),
        ),
    }
}

#[derive(Default)]
struct SecurityJson {
    view: Option<selagraph::security::View>,
    options: selagraph::security::SecurityOptions,
    explicit: bool,
}

struct RenderJson {
    theme: Theme,
    highlight: bool,
    stream: bool,
    source_map: bool,
    locale: Option<String>,
    security: SecurityJson,
}

fn parse_render_options(input: Option<OptionsInput>) -> Result<RenderJson, String> {
    let object = options_object(input, "render")?;
    check_options(
        &object,
        &[
            "theme",
            "highlight",
            "stream",
            "source_map",
            "locale",
            "view",
            "holder",
            "capabilities",
            "keys",
            "now",
        ],
        "render",
    )?;
    let mut render = RenderJson {
        theme: Theme::Default,
        highlight: false,
        stream: false,
        source_map: false,
        locale: None,
        security: SecurityJson::default(),
    };
    for (key, value) in &object {
        match key.as_str() {
            "theme" => {
                let name = string_option(value, "render", "theme")?;
                render.theme = Theme::from_name(&name).ok_or_else(|| {
                    format!("unknown theme `{name}` (expected default, light, dark or print)")
                })?;
            }
            "highlight" => render.highlight = bool_option(value, "render", "highlight")?,
            "stream" => render.stream = bool_option(value, "render", "stream")?,
            "source_map" => render.source_map = bool_option(value, "render", "source_map")?,
            "locale" => render.locale = Some(string_option(value, "render", "locale")?),
            _ => {
                parse_security_field(&mut render.security, key, value, "render")?;
            }
        }
    }
    Ok(render)
}

fn security_options(
    object: &JsonMap<String, Json>,
    verb: &str,
    allow_view: bool,
    allow_target: bool,
) -> Result<SecurityJson, String> {
    let mut allowed = vec!["holder", "capabilities", "keys", "now"];
    if allow_view {
        allowed.push("view");
    }
    if allow_target {
        allowed.push("target");
    }
    check_options(object, &allowed, verb)?;
    let mut parsed = SecurityJson::default();
    for (key, value) in object {
        parse_security_field(&mut parsed, key, value, verb)?;
    }
    Ok(parsed)
}

fn parse_security_field(
    parsed: &mut SecurityJson,
    key: &str,
    value: &Json,
    verb: &str,
) -> Result<bool, String> {
    match key {
        "holder" => {
            parsed.options.holder = Some(string_option(value, verb, "holder")?);
            parsed.explicit = true;
            Ok(true)
        }
        "capabilities" => {
            apply_capabilities(&mut parsed.options.capabilities, value, verb)?;
            parsed.explicit = true;
            Ok(true)
        }
        "keys" => {
            apply_keys(&mut parsed.options.keys, value, verb)?;
            parsed.explicit = true;
            Ok(true)
        }
        "now" => {
            parsed.options.now = Some(string_option(value, verb, "now")?);
            parsed.explicit = true;
            Ok(true)
        }
        "view" => {
            let name = string_option(value, verb, "view")?;
            let view = selagraph::security::View::parse(&name).ok_or_else(|| {
                format!("unknown view `{name}` for {verb} (expected full, protected or sanitized)")
            })?;
            parsed.view = Some(view);
            parsed.explicit = true;
            Ok(true)
        }
        _ => Ok(false),
    }
}

fn apply_capabilities(
    capabilities: &mut BTreeMap<String, Vec<String>>,
    value: &Json,
    verb: &str,
) -> Result<(), String> {
    match value {
        Json::Object(map) => {
            for (role, holders) in map {
                let entry = capabilities.entry(role.clone()).or_default();
                match holders {
                    Json::String(holder) => entry.push(holder.clone()),
                    Json::Array(items) => {
                        for item in items {
                            let Some(holder) = item.as_str() else {
                                return Err(format!(
                                    "the {verb} option `capabilities.{role}` must be a string or an array of strings, got {} in the array",
                                    json_kind(item)
                                ));
                            };
                            entry.push(holder.to_string());
                        }
                    }
                    other => {
                        return Err(format!(
                            "the {verb} option `capabilities.{role}` must be a string or an array of strings, got {}",
                            json_kind(other)
                        ))
                    }
                }
            }
            Ok(())
        }
        Json::Array(items) => {
            for item in items {
                let Some(spec) = item.as_str() else {
                    return Err(format!(
                        "the {verb} option `capabilities` array must hold `role=holder` strings, got {}",
                        json_kind(item)
                    ));
                };
                let Some((role, holder)) = spec.split_once('=') else {
                    return Err(format!("the {verb} capability `{spec}` needs <role>=<holder>"));
                };
                capabilities
                    .entry(role.to_string())
                    .or_default()
                    .push(holder.to_string());
            }
            Ok(())
        }
        other => Err(format!(
            "the {verb} option `capabilities` must be an object of role to holder or holders, or an array of `role=holder` strings, got {}",
            json_kind(other)
        )),
    }
}

fn apply_keys(keys: &mut BTreeMap<String, String>, value: &Json, verb: &str) -> Result<(), String> {
    let Json::Object(map) = value else {
        return Err(format!(
            "the {verb} option `keys` must be a JSON object of key name to key material, got {}",
            json_kind(value)
        ));
    };
    for (name, material) in map {
        let Some(material) = material.as_str() else {
            return Err(format!(
                "the {verb} option `keys.{name}` must be a string, got {}",
                json_kind(material)
            ));
        };
        keys.insert(name.clone(), material.to_string());
    }
    Ok(())
}

fn diagnostic_json(diagnostic: &Diagnostic) -> Json {
    let mut object = JsonMap::new();
    object.insert("code".to_string(), Json::String(diagnostic.code.clone()));
    object.insert("path".to_string(), Json::String(diagnostic.path.clone()));
    if let Some(slot) = &diagnostic.slot {
        object.insert("slot".to_string(), Json::String(slot.clone()));
    }
    if let Some(value) = &diagnostic.value {
        object.insert("value".to_string(), Json::String(value.clone()));
    }
    object.insert(
        "message".to_string(),
        Json::String(diagnostic.message.clone()),
    );
    Json::Object(object)
}

fn diagnostics_array(diagnostics: &[Diagnostic]) -> Json {
    Json::Array(diagnostics.iter().map(diagnostic_json).collect())
}

fn diagnostics_result_with_locale(
    ruby: &Ruby,
    locale: Option<&str>,
    diagnostics: &[Diagnostic],
) -> Result<Value, Error> {
    match locale {
        Some(locale) if !locale.trim().is_empty() => {
            let localized = selagraph::locales::localize_all(locale, diagnostics);
            diagnostics_result(ruby, &localized)
        }
        _ => diagnostics_result(ruby, diagnostics),
    }
}

fn span_json(span: &Span) -> Json {
    json!({
        "start": span.start,
        "end": span.end,
        "line": span.line,
        "column": span.column,
    })
}

fn insert_output(object: &mut JsonMap<String, Json>, bytes: &[u8]) {
    match std::str::from_utf8(bytes) {
        Ok(text) => {
            object.insert("output".to_string(), Json::String(text.to_string()));
        }
        Err(_) => {
            object.insert("output".to_string(), Json::Null);
            object.insert("output_hex".to_string(), Json::String(hex_encode(bytes)));
        }
    }
}

fn hex_encode(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn changes_json(changes: &[selagraph::change::Change]) -> Json {
    let canonical: Json =
        serde_json::from_str(&selagraph::change::canonical_diff(changes, None, None))
            .unwrap_or(Json::Null);
    canonical
        .get("diff")
        .cloned()
        .unwrap_or_else(|| Json::Array(Vec::new()))
}

fn conflict_json(conflict: &selagraph::change::Conflict) -> Json {
    json!({
        "id": conflict.id,
        "target": conflict.target,
        "slot": conflict.slot,
        "ours": selagraph::change::value_json(&conflict.ours),
        "theirs": selagraph::change::value_json(&conflict.theirs),
        "resolution": conflict.resolution.map(MergePolicy::as_str),
    })
}

fn reviews_json(annotations: &[selagraph::change::ReviewAnnotation]) -> Json {
    Json::Array(
        annotations
            .iter()
            .map(|annotation| {
                json!({
                    "path": annotation.path,
                    "reviewer": annotation.reviewer,
                    "date": annotation.date,
                    "target": annotation.target,
                    "state": annotation.state,
                    "text": annotation.text,
                })
            })
            .collect(),
    )
}

/// Semantic diff of two Selagraph documents (Extension 10, *The diff*):
/// `{"ok" => true, "equal" => true|false, "diff" => [...]}` or diagnostics.
fn diff(ruby: &Ruby, base: String, source: String) -> Result<Value, Error> {
    let base_document = match parse_document(&base) {
        Ok(document) => document,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    let source_document = match parse_document(&source) {
        Ok(document) => document,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    match selagraph::change::diff(&base_document, &source_document) {
        Ok(changes) => json_to_ruby(
            ruby,
            &json!({
                "ok": true,
                "equal": changes.is_empty(),
                "diff": changes_json(&changes),
            }),
        ),
        Err(diagnostics) => diagnostics_result(ruby, &diagnostics),
    }
}

/// Three-way merge of `ours` and `theirs` against `base` (Extension 10):
/// `{"ok" => true, "conflicts" => [...], "text" => "...", "document" => {...}}`
/// or diagnostics, with an optional policy (`ours`, `theirs` or `both`).
fn merge(ruby: &Ruby, args: &[Value]) -> Result<Value, Error> {
    if args.len() < 3 || args.len() > 4 {
        return Err(Error::new(
            ruby.exception_arg_error(),
            format!(
                "wrong number of arguments (given {}, expected 3..4)",
                args.len()
            ),
        ));
    }
    let base: String = String::try_convert(args[0])?;
    let ours: String = String::try_convert(args[1])?;
    let theirs: String = String::try_convert(args[2])?;
    let policy = if args.len() == 4 && !args[3].is_nil() {
        let name = string_arg(args[3])?;
        match name.trim() {
            "" => None,
            "ours" => Some(MergePolicy::Ours),
            "theirs" => Some(MergePolicy::Theirs),
            "both" => Some(MergePolicy::Both),
            other => {
                return error_hash(
                    ruby,
                    &format!("unknown merge policy `{other}` (expected ours, theirs or both)"),
                )
            }
        }
    } else {
        None
    };
    let base_document = match parse_document(&base) {
        Ok(document) => document,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    let ours_document = match parse_document(&ours) {
        Ok(document) => document,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    let theirs_document = match parse_document(&theirs) {
        Ok(document) => document,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    for side in [&ours_document, &theirs_document] {
        if let Err(diagnostics) = selagraph::change::diff(&base_document, side) {
            return diagnostics_result(ruby, &diagnostics);
        }
    }
    let result = selagraph::change::merge(&base_document, &ours_document, &theirs_document, policy);
    let conflicts: Vec<Json> = result.conflicts.iter().map(conflict_json).collect();
    let unresolved: Vec<&selagraph::change::Conflict> = result
        .conflicts
        .iter()
        .filter(|conflict| conflict.resolution.is_none())
        .collect();
    if !unresolved.is_empty() {
        let diagnostics: Vec<Diagnostic> = unresolved
            .iter()
            .map(|conflict| Diagnostic {
                code: "SG-Diff-002".to_string(),
                path: conflict.target.clone(),
                slot: conflict.slot.clone(),
                value: Some(conflict.id.clone()),
                message: format!(
                    "the merge conflict `{}` at `{}` is unresolved: ours {}, theirs {}",
                    conflict.id,
                    conflict.target,
                    selagraph::change::value_json(&conflict.ours),
                    selagraph::change::value_json(&conflict.theirs)
                ),
                span: None,
                constraint: None,
                suggestion: None,
            })
            .collect();
        let unresolved_json = Json::Array(unresolved.iter().map(|c| conflict_json(c)).collect());
        return json_to_ruby(
            ruby,
            &json!({
                "ok": false,
                "diagnostics": diagnostics_array(&diagnostics),
                "conflicts": unresolved_json,
            }),
        );
    }
    let canonical = selagraph::canonical::canonical(&result.document);
    let document: Json = serde_json::from_str(&canonical).unwrap_or(Json::Null);
    json_to_ruby(
        ruby,
        &json!({
            "ok": true,
            "conflicts": conflicts,
            "text": selagraph::projections::to_text(&result.document),
            "document": document,
        }),
    )
}

/// List the review annotations of `source`, with the semantic diff from the
/// optional `base` to `source` (Extension 10).
fn review(ruby: &Ruby, args: &[Value]) -> Result<Value, Error> {
    if args.is_empty() || args.len() > 2 {
        return Err(Error::new(
            ruby.exception_arg_error(),
            format!(
                "wrong number of arguments (given {}, expected 1..2)",
                args.len()
            ),
        ));
    }
    let source = string_arg(args[0])?;
    let base = if args.len() == 2 && !args[1].is_nil() {
        Some(string_arg(args[1])?)
    } else {
        None
    };
    let reviewed = match parse_document(&source) {
        Ok(document) => document,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    let annotations = selagraph::change::review_annotations(&reviewed);
    let reviews = reviews_json(&annotations);
    let mut result = JsonMap::new();
    if let Some(baseline_text) = base {
        let baseline = match parse_document(&baseline_text) {
            Ok(document) => document,
            Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
        };
        match selagraph::change::diff(&baseline, &reviewed) {
            Ok(changes) => {
                result.insert("equal".to_string(), Json::Bool(changes.is_empty()));
                result.insert("diff".to_string(), changes_json(&changes));
            }
            Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
        }
    }
    let diagnostics = selagraph::change::validate_review_annotations(&reviewed);
    result.insert("ok".to_string(), Json::Bool(diagnostics.is_empty()));
    result.insert("reviews".to_string(), reviews);
    if !diagnostics.is_empty() {
        result.insert("diagnostics".to_string(), diagnostics_array(&diagnostics));
    }
    json_to_ruby(ruby, &Json::Object(result))
}

/// Convert a document between surfaces (Extension 2): the engine's `convert`
/// verb.
fn convert(ruby: &Ruby, args: &[Value]) -> Result<Value, Error> {
    if args.len() < 2 || args.len() > 3 {
        return Err(Error::new(
            ruby.exception_arg_error(),
            format!(
                "wrong number of arguments (given {}, expected 2..3)",
                args.len()
            ),
        ));
    }
    let source: String = String::try_convert(args[0])?;
    let from_name = string_arg(args[1])?;
    let Some(from) = selagraph::interop::Surface::parse_name(&from_name) else {
        return error_hash(
            ruby,
            &format!(
                "unknown surface `{from_name}` (expected {})",
                selagraph::interop::Surface::names()
            ),
        );
    };
    let to = if args.len() < 3 || args[2].is_nil() {
        selagraph::interop::Surface::Sel
    } else {
        let to_name = string_arg(args[2])?;
        if to_name.trim().is_empty() {
            selagraph::interop::Surface::Sel
        } else {
            match selagraph::interop::Surface::parse_name(&to_name) {
                Some(surface) => surface,
                None => {
                    return error_hash(
                        ruby,
                        &format!(
                            "unknown surface `{to_name}` (expected {})",
                            selagraph::interop::Surface::names()
                        ),
                    )
                }
            }
        }
    };
    match selagraph::interop::convert_with_base(&source, from, to, Some(Path::new(WORKING_BASE))) {
        Err(diagnostics) => diagnostics_result(ruby, &diagnostics),
        Ok(output) => {
            let losses: Json = Json::Array(
                output
                    .losses
                    .iter()
                    .map(|loss| json!({"path": loss.path, "reason": loss.reason}))
                    .collect(),
            );
            json_to_ruby(
                ruby,
                &json!({
                    "ok": true,
                    "text": output.text,
                    "losses": losses,
                    "diagnostics": diagnostics_array(&output.diagnostics),
                }),
            )
        }
    }
}

/// Render a document to a projection target with the options of the CLI's
/// `selagraph render` verb.
fn render(ruby: &Ruby, args: &[Value]) -> Result<Value, Error> {
    if args.len() < 2 || args.len() > 3 {
        return Err(Error::new(
            ruby.exception_arg_error(),
            format!(
                "wrong number of arguments (given {}, expected 2..3)",
                args.len()
            ),
        ));
    }
    let source: String = String::try_convert(args[0])?;
    let target = string_arg(args[1])?;
    let options = options_input(ruby, args.get(2).copied())?;
    let render = match parse_render_options(options) {
        Ok(render) => render,
        Err(message) => return error_hash(ruby, &message),
    };
    if render.stream && render.source_map {
        return error_hash(
            ruby,
            "the render option `stream` cannot be combined with `source_map`",
        );
    }
    let locale = render.locale.as_deref();
    let document = match parse_document(&source) {
        Ok(document) => document,
        Err(diagnostics) => return diagnostics_result_with_locale(ruby, locale, &diagnostics),
    };
    let evaluated = match selagraph::eval::evaluate(&document) {
        Ok(evaluated) => evaluated,
        Err(diagnostics) => return diagnostics_result_with_locale(ruby, locale, &diagnostics),
    };
    let viewed = if render.security.explicit {
        let view = render
            .security
            .view
            .unwrap_or(selagraph::security::View::Protected);
        match selagraph::security::materialize_view(&evaluated, view, &render.security.options) {
            Ok(viewed) => viewed,
            Err(diagnostics) => return diagnostics_result_with_locale(ruby, locale, &diagnostics),
        }
    } else {
        evaluated
    };
    let losses = match selagraph::projections::loss_report(&viewed, &target) {
        Ok(losses) => losses,
        Err(diagnostics) => return diagnostics_result_with_locale(ruby, locale, &diagnostics),
    };
    let options = ProjectOptions {
        html: HtmlOptions {
            theme: render.theme,
            highlight: render.highlight,
        },
    };
    let mut result = JsonMap::new();
    result.insert("ok".to_string(), Json::Bool(true));
    result.insert(
        "losses".to_string(),
        Json::Array(
            losses
                .iter()
                .map(|loss| json!({"path": loss.path, "reason": loss.reason}))
                .collect(),
        ),
    );
    if render.stream {
        let stream =
            match selagraph::projections::project_stream_with_options(&viewed, &target, &options) {
                Ok(stream) => stream,
                Err(diagnostics) => {
                    return diagnostics_result_with_locale(ruby, locale, &diagnostics)
                }
            };
        let mut output = String::new();
        let mut chunks = Vec::new();
        for event in stream {
            let (kind, span) = match &event {
                selagraph::projections::StreamEvent::Start(_) => ("start", None),
                selagraph::projections::StreamEvent::Node(chunk) => ("node", chunk.span.as_ref()),
                selagraph::projections::StreamEvent::End(_) => ("end", None),
            };
            output.push_str(event.chunk());
            chunks.push(json!({
                "event": kind,
                "path": event.path(),
                "span": span.map(span_json),
                "chunk": event.chunk(),
            }));
        }
        result.insert("output".to_string(), Json::String(output));
        result.insert("chunks".to_string(), Json::Array(chunks));
    } else if render.source_map {
        let (bytes, map) = match selagraph::projections::project_with_options_and_map(
            &viewed, &target, &options,
        ) {
            Ok(projected) => projected,
            Err(diagnostics) => return diagnostics_result_with_locale(ruby, locale, &diagnostics),
        };
        let map_value: Json = serde_json::from_str(&map.to_json()).unwrap_or(Json::Null);
        insert_output(&mut result, &bytes);
        result.insert("source_map".to_string(), map_value);
    } else {
        let bytes = match selagraph::projections::project_with_options(&viewed, &target, &options) {
            Ok(bytes) => bytes,
            Err(diagnostics) => return diagnostics_result_with_locale(ruby, locale, &diagnostics),
        };
        insert_output(&mut result, &bytes);
    }
    json_to_ruby(ruby, &Json::Object(result))
}

/// Protect a document (Extension 7): classify its nodes, encrypt protected
/// content, mute muted content and sign chain anchors.
fn protect(ruby: &Ruby, args: &[Value]) -> Result<Value, Error> {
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
    let options = options_input(ruby, args.get(1).copied())?;
    let object = match options_object(options, "protect") {
        Ok(object) => object,
        Err(message) => return error_hash(ruby, &message),
    };
    let parsed = match security_options(&object, "protect", false, true) {
        Ok(parsed) => parsed,
        Err(message) => return error_hash(ruby, &message),
    };
    let target = match object.get("target") {
        Some(Json::String(target)) => target.clone(),
        Some(other) => {
            return error_hash(
                ruby,
                &format!(
                    "the protect option `target` must be a string, got {}",
                    json_kind(other)
                ),
            )
        }
        None => "json".to_string(),
    };
    let document = match parse_document(&source) {
        Ok(document) => document,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    let evaluated = match selagraph::eval::evaluate(&document) {
        Ok(evaluated) => evaluated,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    let protected = match selagraph::security::protect(&evaluated, &parsed.options) {
        Ok(protected) => protected,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    let bytes = match selagraph::projections::project(&protected.document, &target) {
        Ok(bytes) => bytes,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    let classifications: JsonMap<String, Json> = protected
        .classifications
        .iter()
        .map(|(path, level)| (path.clone(), Json::String(level.as_str().to_string())))
        .collect();
    let anchors: Json = Json::Array(
        protected
            .anchors
            .iter()
            .map(|anchor| {
                json!({
                    "id": anchor.id,
                    "path": anchor.path,
                    "ok": anchor.ok,
                    "reason": anchor.reason,
                })
            })
            .collect(),
    );
    let muted: JsonMap<String, Json> = protected
        .muted
        .iter()
        .map(|(path, address)| (path.clone(), Json::String(address.clone())))
        .collect();
    let mut result = JsonMap::new();
    result.insert("ok".to_string(), Json::Bool(true));
    result.insert("target".to_string(), Json::String(target));
    insert_output(&mut result, &bytes);
    result.insert("classifications".to_string(), Json::Object(classifications));
    result.insert("anchors".to_string(), anchors);
    result.insert("muted".to_string(), Json::Object(muted));
    result.insert(
        "protected".to_string(),
        Json::Array(
            protected
                .protected
                .iter()
                .cloned()
                .map(Json::String)
                .collect(),
        ),
    );
    json_to_ruby(ruby, &Json::Object(result))
}

/// Verify the chain anchors of a document (Extension 7).
fn verify_chain(ruby: &Ruby, args: &[Value]) -> Result<Value, Error> {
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
    let options = options_input(ruby, args.get(1).copied())?;
    let object = match options_object(options, "verify_chain") {
        Ok(object) => object,
        Err(message) => return error_hash(ruby, &message),
    };
    let parsed = match security_options(&object, "verify_chain", false, false) {
        Ok(parsed) => parsed,
        Err(message) => return error_hash(ruby, &message),
    };
    let document = match parse_document(&source) {
        Ok(document) => document,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    let evaluated = match selagraph::eval::evaluate(&document) {
        Ok(evaluated) => evaluated,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    match selagraph::security::verify_chain(&evaluated, &parsed.options) {
        Ok(statuses) => {
            let anchors: Json = Json::Array(
                statuses
                    .iter()
                    .map(|status| {
                        json!({
                            "id": status.id,
                            "path": status.path,
                            "ok": status.ok,
                            "reason": status.reason,
                        })
                    })
                    .collect(),
            );
            json_to_ruby(ruby, &json!({"ok": true, "anchors": anchors}))
        }
        Err(diagnostics) => diagnostics_result(ruby, &diagnostics),
    }
}

/// Resolve the model imports of a document into the lockfile text the CLI
/// `selagraph lock` verb would write, without writing a file.
fn lock(ruby: &Ruby, source: String) -> Result<Value, Error> {
    let document = match parse_document(&source) {
        Ok(document) => document,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    let base = Path::new(WORKING_BASE);
    let mut diagnostics = Vec::new();
    let existing = selagraph::registry::read_lockfile_for(Some(base), &mut diagnostics);
    if !diagnostics.is_empty() {
        return diagnostics_result(ruby, &diagnostics);
    }
    let entries = match selagraph::registry::resolve_lock_entries(Some(base), &document, &existing)
    {
        Ok(entries) => entries,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    let lock_path = selagraph::registry::lockfile_path(base);
    let lock = match selagraph::registry::lockfile_text(&lock_path, &entries) {
        Ok(text) => text,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    let entry_json: JsonMap<String, Json> = entries
        .iter()
        .map(|(module, entry)| {
            (
                module.clone(),
                json!({
                    "version": entry.version,
                    "location": entry.location,
                    "checksum": entry.checksum,
                }),
            )
        })
        .collect();
    json_to_ruby(
        ruby,
        &json!({
            "ok": true,
            "lock": lock,
            "entries": Json::Object(entry_json),
        }),
    )
}

/// Parse canonical LML 1.0 text and return its canonical interchange report.
fn import_lml(ruby: &Ruby, source: String) -> Result<Value, Error> {
    match selagraph::canonical_lml::CanonicalLml::parse(&source) {
        Ok(parsed) => json_to_ruby(ruby, &parsed.report()),
        Err(diagnostics) => diagnostics_result(ruby, &diagnostics),
    }
}

/// Export a Selagraph document to canonical LML text.
fn export_lml(ruby: &Ruby, source: String) -> Result<Value, Error> {
    let document = match parse_document(&source) {
        Ok(document) => document,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    let evaluated = match selagraph::eval::evaluate(&document) {
        Ok(evaluated) => evaluated,
        Err(diagnostics) => return diagnostics_result(ruby, &diagnostics),
    };
    let canonical = selagraph::canonical_lml::to_canonical_lml(&evaluated);
    let fixed_point = selagraph::canonical_lml::fixed_point_of(&canonical);
    let hash = ok_hash(ruby)?;
    hash.aset(ruby.str_new("output"), ruby.str_new(&canonical))?;
    hash.aset(ruby.str_new("fixed_point"), fixed_point)?;
    Ok(hash.as_value())
}

/// Verify a canonical LML load, dump and load round trip.
fn lml_round_trip(ruby: &Ruby, source: String) -> Result<Value, Error> {
    match selagraph::canonical_lml::round_trip(&source) {
        Ok(round_trip) => {
            let hash = ok_hash(ruby)?;
            hash.aset(
                ruby.str_new("canonical"),
                ruby.str_new(&round_trip.canonical),
            )?;
            hash.aset(ruby.str_new("fixed_point"), round_trip.fixed_point)?;
            hash.aset(ruby.str_new("graph_preserved"), round_trip.graph_preserved)?;
            Ok(hash.as_value())
        }
        Err(diagnostics) => diagnostics_result(ruby, &diagnostics),
    }
}

/// Inspect a built-in canonical LML profile (`selm` or `primmel`).
fn profile_info(ruby: &Ruby, name: String) -> Result<Value, Error> {
    match selagraph::profile::profile_info(&name) {
        Some(info) => {
            let mut object = match info {
                Json::Object(object) => object,
                _ => JsonMap::new(),
            };
            object.insert("ok".to_string(), Json::Bool(true));
            object.insert("diagnostics".to_string(), Json::Array(Vec::new()));
            json_to_ruby(ruby, &Json::Object(object))
        }
        None => {
            let diagnostic = Diagnostic {
                constraint: Some("canonical LML profile contract".to_string()),
                suggestion: None,
                code: "SG-Profile-003".to_string(),
                path: "profile".to_string(),
                slot: Some("name".to_string()),
                value: Some(name.clone()),
                message: format!("unknown profile `{name}` (expected selm or primmel)"),
                span: None,
            };
            diagnostics_result(ruby, &[diagnostic])
        }
    }
}

/// Validate a canonical LML profile manifest or profile-aware document.
fn profile_validate(ruby: &Ruby, source: String) -> Result<Value, Error> {
    match selagraph::profile::validate_text(&source) {
        Ok(report) => json_to_ruby(ruby, &report),
        Err(diagnostics) => diagnostics_result(ruby, &diagnostics),
    }
}

struct EvaluatorCallOptions {
    query: String,
    provider: String,
    subject: Option<String>,
    roots: Vec<PathBuf>,
}

fn parse_evaluator_call_options(
    input: Option<OptionsInput>,
) -> Result<EvaluatorCallOptions, String> {
    let object = options_object(input, "evaluator")?;
    check_options(
        &object,
        &["query", "provider", "subject", "roots"],
        "evaluator",
    )?;
    let mut options = EvaluatorCallOptions {
        query: "check".to_string(),
        provider: selagraph::profile::PRIMMEL_EVALUATOR.to_string(),
        subject: None,
        roots: Vec::new(),
    };
    for (key, value) in &object {
        match key.as_str() {
            "query" => options.query = string_option(value, "evaluator", "query")?,
            "provider" => options.provider = string_option(value, "evaluator", "provider")?,
            "subject" => {
                if !value.is_null() {
                    options.subject = Some(string_option(value, "evaluator", "subject")?);
                }
            }
            "roots" => {
                let Json::Array(items) = value else {
                    return Err(format!(
                        "the evaluator option `roots` must be an array of root directories, got {}",
                        json_kind(value)
                    ));
                };
                for item in items {
                    let Some(root) = item.as_str() else {
                        return Err(format!(
                            "the evaluator option `roots` must be an array of strings, got {} in the array",
                            json_kind(item)
                        ));
                    };
                    options.roots.push(PathBuf::from(root));
                }
            }
            _ => unreachable!("the option keys were checked above"),
        }
    }
    Ok(options)
}

/// Delegate check, coverage, verdict or evaluation to the external evaluator.
fn evaluator_check(ruby: &Ruby, args: &[Value]) -> Result<Value, Error> {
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
    let input = options_input(ruby, args.get(1).copied())?;
    let options = match parse_evaluator_call_options(input) {
        Ok(options) => options,
        Err(message) => return error_hash(ruby, &message),
    };
    let Some(query) = selagraph::evaluator::EvaluatorQuery::parse(&options.query) else {
        let diagnostic = Diagnostic {
            constraint: Some("evaluator protocol".to_string()),
            suggestion: None,
            code: "SG-Evaluator-002".to_string(),
            path: "evaluator".to_string(),
            slot: Some("query".to_string()),
            value: Some(options.query.clone()),
            message: format!("unknown evaluator query `{}`", options.query),
            span: None,
        };
        return diagnostics_result(ruby, &[diagnostic]);
    };
    let adapter = selagraph::evaluator::EvaluatorAdapter {
        provider: options.provider.clone(),
        program: None,
        roots: options.roots.clone(),
        timeout: std::time::Duration::from_secs(selagraph::evaluator::EVALUATOR_TIMEOUT_SECS),
    };
    let outcome = adapter.invoke(&selagraph::evaluator::EvaluatorRequest {
        provider: options.provider.clone(),
        query: query.as_str().to_string(),
        source,
        subject: options.subject,
        path: None,
        roots: options.roots,
    });
    json_to_ruby(ruby, &outcome.to_json())
}

#[magnus::init]
fn init(ruby: &Ruby) -> Result<(), Error> {
    let module = ruby.define_module("Selagraph")?;
    module.define_singleton_method("version", function!(version, 0))?;
    module.define_singleton_method("abi_version", function!(abi_version, 0))?;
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
    module.define_singleton_method("diff", function!(diff, 2))?;
    module.define_singleton_method("merge", function!(merge, -1))?;
    module.define_singleton_method("review", function!(review, -1))?;
    module.define_singleton_method("convert", function!(convert, -1))?;
    module.define_singleton_method("render", function!(render, -1))?;
    module.define_singleton_method("protect", function!(protect, -1))?;
    module.define_singleton_method("verify_chain", function!(verify_chain, -1))?;
    module.define_singleton_method("lock", function!(lock, 1))?;
    module.define_singleton_method("import_lml", function!(import_lml, 1))?;
    module.define_singleton_method("export_lml", function!(export_lml, 1))?;
    module.define_singleton_method("lml_round_trip", function!(lml_round_trip, 1))?;
    module.define_singleton_method("profile_info", function!(profile_info, 1))?;
    module.define_singleton_method("profile_validate", function!(profile_validate, 1))?;
    module.define_singleton_method("evaluator_check", function!(evaluator_check, -1))?;
    Ok(())
}
