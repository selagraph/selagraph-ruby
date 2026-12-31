require "minitest/autorun"
require "tmpdir"
require_relative "../lib/selagraph"

class SelagraphRuntimeTest < Minitest::Test
  MODEL = <<~LML
    lml "1.0"

    profile m {
      projection card { target: "html" }
      projection data { target: "json" }
    }

    models M {
      class Sample {
        attribute mass, String { cardinality 1 }
        attribute note, String { default: "none" }
      }
    }
  LML

  MODEL_SOURCE = <<~SEL
    use m from "models/m.selm"

    ~~ Scope

    type: m.sample
    mass: 2.5 µg
  SEL

  def teardown
    Selagraph.install_files({})
  end

  def test_the_version_is_the_engine_version
    assert_match(/\A\d+\.\d+\.\d+\z/, Selagraph.version)
    cargo = File.read(File.expand_path("../ext/selagraph_native/Cargo.toml", __dir__))
    declared = cargo[/^selagraph\s*=\s*"([^"]+)"/, 1]
    refute_nil declared, "the extension declares its selagraph dependency"
    assert_equal declared, Selagraph.version
  end

  def test_a_valid_document_reads
    result = Selagraph.parse("~~ Scope\ntype: iso-standard.section.scope\n")
    assert result["ok"]
  end

  def test_a_parse_returns_the_diagnostics_of_r3
    result = Selagraph.parse("{\ntype: note\n")
    refute result["ok"]
    assert_equal "SG-Lex-002", result["diagnostics"].first["code"]
  end

  def test_parse_json_returns_the_graph
    result = Selagraph.parse_json("~~ Scope\ntype: iso-standard.section.scope\n")
    assert result["ok"]
    assert_equal "iso-standard.section.scope", result["graph"]["content"][0]["type"]
  end

  def test_check_accepts_a_well_formed_document
    result = Selagraph.check("~~ Scope\ntype: iso-standard.section.scope\n")
    assert_equal({"ok" => true, "diagnostics" => []}, result)
  end

  def test_evaluate_returns_the_evaluated_graph
    result = Selagraph.evaluate("~~ Scope\ntype: iso-standard.section.scope\n\nThere are { count(sections) } sections.\n")
    assert result["ok"]
    assert_includes result["graph"].to_s, "There are 1 sections."
  end

  def test_evaluate_accepts_and_ignores_options
    source = "~~ Scope\ntype: iso-standard.section.scope\n\nThere are { count(sections) } sections.\n"
    assert_equal Selagraph.evaluate(source), Selagraph.evaluate(source, {"budget" => 1})
  end

  def test_project_returns_the_json_output
    result = Selagraph.project("~~ Scope\ntype: iso-standard.section.scope\n", "json")
    assert result["ok"]
    assert_includes result["output"], "iso-standard.section.scope"
  end

  def test_fmt_returns_the_canonical_text
    result = Selagraph.fmt("~~ Scope\ntype: iso-standard.section.scope\n")
    assert result["ok"]
    assert_kind_of String, result["text"]
    refute_empty result["text"]
  end

  def test_diagnostics_reports_parse_static_and_evaluation_diagnostics
    clean = Selagraph.diagnostics("~~ Scope\ntype: iso-standard.section.scope\n")
    assert_equal({"ok" => true, "diagnostics" => []}, clean)

    broken = Selagraph.diagnostics("{\ntype: note\n")
    refute broken["ok"]
    assert_equal "SG-Lex-002", broken["diagnostics"].first["code"]

    static_error = Selagraph.diagnostics(
      "~~ Scope\ntype: iso-standard.section.scope\n\nValue: = \"a\" + 1\n"
    )
    refute static_error["ok"]
    assert_equal "SG-Type-001", static_error["diagnostics"].first["code"]

    assertion = Selagraph.diagnostics(
      "~~ Scope\ntype: iso-standard.section.scope\n\nassert count(sections) == 0\n"
    )
    refute assertion["ok"]
    assert_equal "SG-Eval-002", assertion["diagnostics"].first["code"]
  end

  def test_matrix_is_empty_without_projection_declarations
    result = Selagraph.matrix("~~ Scope\n\nBody.\n")
    assert_equal({"ok" => true, "matrix" => []}, result)

    broken = Selagraph.matrix("{\ntype: note\n")
    refute broken["ok"]
    assert_equal "SG-Lex-002", broken["diagnostics"].first["code"]
  end

  def test_round_trip_reports_lossless_and_reports_diagnostics
    result = Selagraph.round_trip("~~   Scope\ntype:iso-standard.section.scope\n\nBody.\n")
    assert_equal({"ok" => true, "lossless" => true, "differences" => []}, result)

    broken = Selagraph.round_trip("{\ntype: note\n")
    refute broken["ok"]
    assert_equal "SG-Lex-002", broken["diagnostics"].first["code"]
  end

  def test_describe_and_types_answer_from_the_builtin_vocabulary
    description = Selagraph.describe("rice.sample")
    assert description["ok"]
    assert_equal "Sample", description["description"]["class"]
    assert_equal %w[mass moisture origin tags], description["description"]["slots"]

    assert_equal(
      {"ok" => true, "types" => %w[rice.definition rice.note rice.sample]},
      Selagraph.types
    )
    assert_equal Selagraph.types, Selagraph.types(nil)
    assert_equal description, Selagraph.describe("rice.sample", nil)

    document_types = Selagraph.types("~~ Scope\ntype: iso-standard.section.scope\n")
    assert_equal({"ok" => true, "types" => ["iso-standard.section.scope"]}, document_types)

    bad = Selagraph.describe("rice.sample", "{\ntype: note\n")
    refute bad["ok"]
    assert_equal "SG-Lex-002", bad["diagnostics"].first["code"]

    bad_types = Selagraph.types("{\ntype: note\n")
    refute bad_types["ok"]
    assert_equal "SG-Lex-002", bad_types["diagnostics"].first["code"]
  end

  def test_installed_files_resolve_model_imports_matrix_describe_and_materialize
    installed = Selagraph.install_files("models/m.selm" => MODEL)
    assert_equal({"ok" => true, "files" => 1}, installed)

    matrix = Selagraph.matrix(MODEL_SOURCE)
    assert_equal(
      {
        "ok" => true,
        "matrix" => [
          {"type" => "m.sample", "model" => "m", "projection" => "card", "target" => "html"},
          {"type" => "m.sample", "model" => "m", "projection" => "data", "target" => "json"},
        ],
      },
      matrix
    )

    description = Selagraph.describe("m.sample", MODEL_SOURCE)
    assert description["ok"]
    assert_equal "Sample", description["description"]["class"]
    assert_equal %w[mass note], description["description"]["slots"]
    assert_equal true, description["description"]["slot-details"]["mass"]["required"]

    types = Selagraph.types(MODEL_SOURCE)
    assert_includes types["types"], "m.sample"

    materialized = Selagraph.materialize(MODEL_SOURCE, "json")
    assert materialized["ok"]
    assert_equal "m.sample", materialized["instances"].first["type"]
    assert_includes materialized["instances"].first["text"], "\"note\":\"none\""

    cleared = Selagraph.install_files({})
    assert_equal({"ok" => true, "files" => 0}, cleared)
    missing = Selagraph.matrix(MODEL_SOURCE)
    refute missing["ok"]
    assert_equal "SG-IO-001", missing["diagnostics"].first["code"]
  end

  def test_install_files_rejects_values_that_are_not_text
    result = Selagraph.install_files("models/m.selm" => 1)
    refute result["ok"]
    assert_kind_of String, result["error"]
  end

  def test_relative_model_imports_resolve_from_the_working_directory
    Dir.mktmpdir do |dir|
      Dir.mkdir(File.join(dir, "models"))
      File.write(File.join(dir, "models", "m.selm"), MODEL)
      Dir.chdir(dir) do
        assert Selagraph.parse(MODEL_SOURCE)["ok"]
        assert Selagraph.parse_json(MODEL_SOURCE)["ok"]
        assert_equal({"ok" => true, "diagnostics" => []}, Selagraph.check(MODEL_SOURCE))
        assert Selagraph.evaluate(MODEL_SOURCE)["ok"]
        assert Selagraph.project(MODEL_SOURCE, "json")["ok"]
        assert Selagraph.fmt(MODEL_SOURCE)["ok"]
        assert_equal(
          {"ok" => true, "lossless" => true, "differences" => []},
          Selagraph.round_trip(MODEL_SOURCE)
        )
        assert_equal 2, Selagraph.matrix(MODEL_SOURCE)["matrix"].length
        assert Selagraph.describe("m.sample", MODEL_SOURCE)["ok"]
        assert_includes Selagraph.types(MODEL_SOURCE)["types"], "m.sample"
        assert Selagraph.materialize(MODEL_SOURCE, "json")["ok"]
        assert_equal({"ok" => true, "diagnostics" => []}, Selagraph.diagnostics(MODEL_SOURCE))
      end
    end
  end

  def test_the_conformance_suite_passes
    suite_dir = ENV["SELAGRAPH_SUITE"]
    skip "SELAGRAPH_SUITE unset" if suite_dir.nil? || suite_dir.empty?

    result = Selagraph.test(suite_dir)
    assert result["ok"]
    assert_equal 0, result["failed"]
    assert_operator result["passed"], :>, 0
  end

  def test_test_files_runs_a_suite_given_in_memory
    files = {
      "cases/core-1/probe.yaml" => <<~YAML,
        cases:
          - id: core-1/probe/001
            clause: core-1#heading
            kind: read
            input: |
              ~~ Scope
              type: iso-standard.section.scope
            expect:
              node: iso-standard.section.scope
              title: Scope
      YAML
    }

    result = Selagraph.test_files(files)
    assert result["ok"]
    assert_equal 1, result["passed"]
    assert_equal 0, result["failed"]
    assert_equal [], result["failures"]
  end
end
