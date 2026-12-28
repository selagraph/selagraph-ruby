require "minitest/autorun"
require_relative "../lib/selagraph"

class SelagraphRuntimeTest < Minitest::Test
  def test_the_version_is_the_engine_version
    assert_match(/\A\d+\.\d+\.\d+\z/, Selagraph.version)
  end

  def test_a_parse_returns_the_diagnostics_of_r3
    result = Selagraph.parse("~~ Scope\ntype: iso-standard.section.scope\n")
    refute result["ok"]
    assert_equal "SG-Parser", result["diagnostics"].first["code"]
  end
end
