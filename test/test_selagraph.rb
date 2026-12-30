require "minitest/autorun"
require_relative "../lib/selagraph"

class SelagraphRuntimeTest < Minitest::Test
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
