require "minitest/autorun"
require_relative "../lib/selagraph"

class SelagraphRuntimeTest < Minitest::Test
  def test_the_version_is_the_engine_version
    assert_match(/\A\d+\.\d+\.\d+\z/, Selagraph.version)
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
end
