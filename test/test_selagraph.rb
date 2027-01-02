require "minitest/autorun"
require "tmpdir"
require "selagraph"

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

  def test_the_runtime_declares_the_abi_version
    assert_equal 1, Selagraph::ABI_VERSION
    assert_equal Selagraph::ABI_VERSION, Selagraph.abi_version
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

  def test_evaluate_applies_inputs_and_limits
    source = "~~ Scope\ntype: iso-standard.section.scope\n\nvalue: = name\n"
    result = Selagraph.evaluate(source, {"inputs" => {"name" => "World"}})
    assert result["ok"], result.inspect
    assert_includes result["graph"].to_s, "World"
    assert_equal result, Selagraph.evaluate(source, '{"inputs":{"name":"World"}}')
    assert_equal result, Selagraph.evaluate(source, {inputs: {name: "World"}})

    counting = "~~ Scope\ntype: iso-standard.section.scope\n\n{ count(sections) }\n"
    limited = Selagraph.evaluate(counting, {"limits" => {"steps" => 1}})
    refute limited["ok"]
    assert_equal "SG-Eval-001", limited["diagnostics"].first["code"]

    bad = Selagraph.evaluate(counting, {"nope" => true})
    refute bad["ok"]
    assert_includes bad["error"], "unknown evaluate option"
  end

  def test_diff_reports_equal_and_changed_graphs
    left = "{\ntype: probe.clause\nid: clause-7\nobligation: recommended\n}\n"
    right = "{\ntype: probe.clause\nid: clause-7\nobligation: normative\n}\n"
    assert_equal({"ok" => true, "equal" => true, "diff" => []}, Selagraph.diff(left, left))

    changed = Selagraph.diff(left, right)
    assert changed["ok"]
    assert_equal false, changed["equal"]
    change = changed["diff"].first
    assert_equal "slot-changed", change["kind"]
    assert_equal "document.#clause-7", change["target"]
    assert_equal "obligation", change["slot"]
    assert_equal "recommended", change["from"]
    assert_equal "normative", change["to"]

    diagnosed = Selagraph.diff(left, "{\ntype: note\n")
    refute diagnosed["ok"]
    assert_equal "SG-Lex-002", diagnosed["diagnostics"].first["code"]
  end

  def test_merge_resolves_or_reports_conflicts
    base = "{\ntype: probe.clause\nid: clause-7\nobligation: recommended\n}\n"
    ours = "{\ntype: probe.clause\nid: clause-7\nobligation: normative\n}\n"
    theirs = "{\ntype: probe.clause\nid: clause-7\nobligation: may\n}\n"

    clean = Selagraph.merge(base, ours, base)
    assert clean["ok"], clean.inspect
    assert_equal [], clean["conflicts"]
    assert_includes clean["text"], "normative"
    assert_equal "normative", clean["document"]["content"][0]["slots"]["obligation"]

    conflicted = Selagraph.merge(base, ours, theirs)
    refute conflicted["ok"]
    assert_equal "SG-Diff-002", conflicted["diagnostics"].first["code"]
    conflict = conflicted["conflicts"].first
    assert_equal "conflict-1", conflict["id"]
    assert_equal "document.#clause-7", conflict["target"]
    assert_equal "obligation", conflict["slot"]
    assert_equal "normative", conflict["ours"]
    assert_equal "may", conflict["theirs"]
    assert_nil conflict["resolution"]

    resolved = Selagraph.merge(base, ours, theirs, "theirs")
    assert resolved["ok"], resolved.inspect
    assert_equal "theirs", resolved["conflicts"].first["resolution"]
    assert_includes resolved["text"], "may"
    assert_equal "ours", Selagraph.merge(base, ours, theirs, :ours)["conflicts"].first["resolution"]

    unknown = Selagraph.merge(base, ours, theirs, "mine")
    refute unknown["ok"]
    assert_includes unknown["error"], "unknown merge policy"
  end

  def test_review_lists_annotations_and_validates_their_state
    source = "review(name: ISO, date: 20170101) {\n  target: #change-1\n  state: open\n  text: A note.\n}\n"
    value = Selagraph.review(source)
    assert value["ok"], value.inspect
    annotation = value["reviews"].first
    assert_equal "ISO", annotation["reviewer"]
    assert_equal "20170101", annotation["date"]
    assert_equal "#change-1", annotation["target"]
    assert_equal "open", annotation["state"]
    assert_equal "A note.", annotation["text"]

    invalid = "{\ntype: review\nid: review-1\ntarget: #change-1\nstate: pending\ntext: A note.\n}\n"
    invalid_result = Selagraph.review(invalid)
    refute invalid_result["ok"]
    assert_equal "SG-Diff-003", invalid_result["diagnostics"].first["code"]
    assert_equal "pending", invalid_result["diagnostics"].first["value"]
    assert_equal "pending", invalid_result["reviews"].first["state"]

    with_base = Selagraph.review(source, "~~ Scope\ntype: iso-standard.section.scope\n")
    assert with_base["ok"], with_base.inspect
    assert_equal false, with_base["equal"]
    refute_empty with_base["diff"]
  end

  def test_convert_imports_and_projects_surfaces
    imported = Selagraph.convert("# Title\n\nBody.\n", "markdown")
    assert imported["ok"], imported.inspect
    refute_empty imported["text"]
    assert_kind_of Array, imported["losses"]
    assert_kind_of Array, imported["diagnostics"]

    source = "~~ Scope\ntype: iso-standard.section.scope\n\nBody.\n"
    projected = Selagraph.convert(source, "sel", "markdown")
    assert projected["ok"]
    assert_includes projected["text"], "Body"

    error = Selagraph.convert(source, "nope")
    refute error["ok"]
    assert_includes error["error"], "unknown surface"

    unsupported = Selagraph.convert(source, :sel, "pandoc-json")
    refute unsupported["ok"]
    assert_equal "SG-Unresolved-006", unsupported["diagnostics"].first["code"]

    xliff = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<xliff xmlns=\"urn:oasis:names:tc:xliff:document:2.0\" version=\"2.2\" srcLang=\"en\"><file id=\"f1\"><unit id=\"u1\" name=\"title\"><segment><source>Rice</source><target>米</target></segment></unit></file></xliff>\n"
    imported = Selagraph.convert(xliff, "xliff")
    assert imported["ok"], imported.inspect
    assert_includes imported["text"], "type: xliff.document"
    assert_includes imported["text"], "type: xliff.unit"
    assert_equal [], imported["losses"]

    exported = Selagraph.convert(imported["text"], "sel", "xliff")
    assert exported["ok"], exported.inspect
    assert_includes exported["text"], "<xliff "
    assert_includes exported["text"], "<target>米</target>"
    assert_equal [], exported["losses"]
  end

  def test_render_serves_options_stream_and_source_map
    source = "~~ Code\ntype: iso-standard.section.scope\n\n{\ntype: code\nsurface: ruby\n\nputs \"Hello\"\n}\n"
    plain = Selagraph.render(source, "json")
    assert plain["ok"], plain.inspect
    assert_includes plain["output"], "iso-standard.section.scope"
    assert_equal [], plain["losses"]

    styled = Selagraph.render(source, "html", {"theme" => "dark", "highlight" => true})
    assert styled["ok"], styled.inspect
    assert_includes styled["output"], "<style"
    assert_includes styled["output"], "color-scheme: dark"
    assert_includes styled["output"], "tok-"

    streamed = Selagraph.render(
      source, "html", {"stream" => true, "theme" => "dark", "highlight" => true}
    )
    assert streamed["ok"], streamed.inspect
    assert_equal styled["output"], streamed["output"]
    refute_empty streamed["chunks"]
    assert streamed["chunks"].all? { |chunk| chunk["event"].is_a?(String) }

    mapped = Selagraph.render(source, "html", {"source_map" => true})
    assert mapped["ok"], mapped.inspect
    assert_equal "html", mapped["source_map"]["target"]
    refute_empty mapped["source_map"]["entries"]

    both = Selagraph.render(source, "html", {"stream" => true, "source_map" => true})
    refute both["ok"]
    assert_includes both["error"], "cannot be combined"

    option_error = Selagraph.render(source, "html", {"nope" => true})
    refute option_error["ok"]
    assert_includes option_error["error"], "unknown render option"

    theme_error = Selagraph.render(source, "html", {"theme" => "neon"})
    refute theme_error["ok"]
    assert_includes theme_error["error"], "unknown theme"

    target_error = Selagraph.render(source, "htmk")
    refute target_error["ok"]
    assert_equal "SG-Unresolved-006", target_error["diagnostics"].first["code"]

    english = Selagraph.render("{\ntype: note\n", "json")
    localized = Selagraph.render("{\ntype: note\n", "json", {"locale" => "fr"})
    refute english["ok"]
    refute localized["ok"]
    assert_equal "SG-Lex-002", localized["diagnostics"].first["code"]
    refute_equal english["diagnostics"].first["message"], localized["diagnostics"].first["message"]

    jats = Selagraph.render("~~ Scope\ntype: iso-standard.section.scope\n\nBody.\n", "jats")
    assert jats["ok"], jats.inspect
    assert_includes jats["output"], "<article "
    assert_kind_of Array, jats["losses"]
  end

  def test_protect_and_verify_chain_use_security_options
    muted = "{\ntype: draft-note\nid: note-1\nsecurity.muted: true\n\nThe note is preserved and produces no output.\n}\n"
    value = Selagraph.protect(muted)
    assert value["ok"], value.inspect
    assert_equal "public", value["classifications"]["document"]
    assert_equal [], value["anchors"]
    assert_equal 1, value["muted"].length
    assert_equal 64, value["muted"].values.first.length
    refute_includes value["output"], "preserved"

    protected_doc = "security.cert {\n  name: alice\n  sha3-256: \"…\"\n}\n\n{\ntype: clause\nid: clause-1\nclassification: confidential\nsecurity.protected {\n  recipients: [alice]\n  algorithm: aes-256-gcm\n}\n\nThe moisture content shall not exceed 15 %.\n}\n"
    options = {
      "holder" => "alice",
      "capabilities" => {"reader" => ["alice"]},
      "keys" => {"alice" => "correct horse battery staple"},
      "now" => "2026-01-01",
    }
    protected_result = Selagraph.protect(protected_doc, options)
    assert protected_result["ok"], protected_result.inspect
    assert protected_result["protected"].any? { |path| path.end_with?("#clause-1") }
    refute_includes protected_result["output"], "moisture"

    missing = Selagraph.protect(protected_doc)
    refute missing["ok"]
    assert_equal "SG-Security-011", missing["diagnostics"].first["code"]

    bad = Selagraph.protect(muted, {"view" => "full"})
    refute bad["ok"]
    assert_includes bad["error"], "unknown protect option"

    plain = "~~ Scope\ntype: iso-standard.section.scope\n"
    assert_equal({"ok" => true, "anchors" => []}, Selagraph.verify_chain(plain))

    anchored = "security.cert {\n  name: alice\n  sha3-256: \"0000000000000000000000000000000000000000000000000000000000000000\"\n}\n\n{\ntype: clause\nid: clause-1\n\nAnchored clause.\n}\n\nsecurity.chain-anchor {\n  id: anchor-1\n  parents: []\n  signer: alice\n  timestamp: 2026-12-27T10:00:00Z\n  payload-hash: \"sha3-256:0000000000000000000000000000000000000000000000000000000000000000\"\n  signature: \"ml-dsa:00\"\n}\n"
    failed = Selagraph.verify_chain(anchored)
    refute failed["ok"]
    assert_equal "SG-Security-007", failed["diagnostics"].first["code"]
  end

  def test_lock_resolves_imports_in_memory
    Selagraph.install_files("models/m.selm" => MODEL)
    value = Selagraph.lock(MODEL_SOURCE)
    assert value["ok"], value.inspect
    assert_equal "0.0.0", value["entries"]["m"]["version"]
    assert_equal "models/m.selm", value["entries"]["m"]["location"]
    assert_match(/\Asha3-256:\h{64}\z/, value["entries"]["m"]["checksum"])
    assert_includes value["lock"], "m:"
    assert_includes value["lock"], "location: models/m.selm"

    empty = Selagraph.lock("~~ Scope\ntype: iso-standard.section.scope\n")
    assert empty["ok"], empty.inspect
    assert_equal({}, empty["entries"])

    Selagraph.install_files({})
    missing = Selagraph.lock(MODEL_SOURCE)
    refute missing["ok"]
    assert missing["diagnostics"].first["code"].start_with?("SG-IO-00")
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

    builtin_types = %w[
      annotation.annotation-section annotation.entry annotation.hierarchy annotation.marker
      annotation.reference annotation.registry annotation.section annotation.text
      annotation.text-block cham.annotation cham.annotation-section cham.book cham.frontmatter
      cham.marker cham.part cham.piece cham.reference cham.registry cham.subordinate cham.text-block
      diagram.diagram diagram.edge diagram.node gml.feature gml.geometry matrix.symbol
      primmel.conformance-test primmel.evidence primmel.form primmel.limit primmel.passport
      primmel.process primmel.profile primmel.requirement primmel.state-machine primmel.subject
      primmel.verdict raster.image rice.definition rice.note rice.sample selm.annotation
      selm.assertion selm.class selm.config selm.config-option selm.content-model selm.data
      selm.evaluation selm.function selm.meta selm.meta-slot selm.node selm.param selm.profile
      selm.profile-block selm.projection selm.region selm.rule selm.security selm.shorthand
      selm.slot selm.surface selm.surface-member selm.template selm.view vector.graphic
      vector.path vector.shape visual.value
    ]
    assert_equal({"ok" => true, "types" => builtin_types}, Selagraph.types)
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
          {"type" => "m.sample", "model" => "m", "projection" => "card", "target" => "html", "served" => true},
          {"type" => "m.sample", "model" => "m", "projection" => "data", "target" => "json", "served" => true},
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

  def test_canonical_lml_import_export_and_round_trip
    lml = <<~LML
      lml "1.0"

      class Sample {
        attribute name, String
      }
    LML
    imported = Selagraph.import_lml(lml)
    assert imported["ok"], imported.inspect
    assert_equal true, imported["fixed_point"]
    assert_includes imported["canonical"], "class Sample"
    assert_equal [], imported["diagnostics"]
    assert_kind_of Hash, imported["coverage"]

    round_trip = Selagraph.lml_round_trip(lml)
    assert round_trip["ok"], round_trip.inspect
    assert_equal true, round_trip["fixed_point"]
    assert_equal true, round_trip["graph_preserved"]
    assert_includes round_trip["canonical"], "class Sample"

    exported = Selagraph.export_lml("~~ Scope\ntype: iso-standard.section.scope\n")
    assert exported["ok"], exported.inspect
    assert_equal true, exported["fixed_point"]
    assert_includes exported["output"], "iso-standard.section.scope"

    bad = Selagraph.import_lml("lml \"1.0\"\n\nclass {\n")
    refute bad["ok"]
    refute_empty bad["diagnostics"]

    bad_export = Selagraph.export_lml("{\ntype: note\n")
    refute bad_export["ok"]
    assert_equal "SG-Lex-002", bad_export["diagnostics"].first["code"]
  end

  def test_profile_info_and_validate
    info = Selagraph.profile_info("selm")
    assert info["ok"], info.inspect
    assert_equal "selm", info["profile"]["namespace"]
    assert_includes info["manifest_lml"], "Profile"
    assert_includes info["model_lml"], "class Region"
    assert_kind_of Hash, info["capabilities"]
    assert_equal [], info["diagnostics"]

    primmel = Selagraph.profile_info("primmel")
    assert primmel["ok"], primmel.inspect
    assert_equal "primmel", primmel["profile"]["namespace"]

    missing = Selagraph.profile_info("nope")
    refute missing["ok"]
    assert_equal "SG-Profile-003", missing["diagnostics"].first["code"]
    assert_equal "nope", missing["diagnostics"].first["value"]

    manifest = <<~LML
      lml "1.0"

      selm::Profile {
        name = "selm"
        version = "1.0"
        namespace = "selm"
        uri = "https://www.selagraph.org/ns/selm#"
        evaluator = "selagraph"
        constructs = ["region"]
      }
    LML
    valid = Selagraph.profile_validate(manifest)
    assert valid["ok"], valid.inspect
    assert_equal "selm", valid["manifest"]["namespace"]

    invalid = Selagraph.profile_validate("lml \"1.0\"\n\nselm::Profile {\n  name = \"selm\"\n}\n")
    refute invalid["ok"]
    refute_empty invalid["diagnostics"]
  end

  def test_evaluator_check_delegates_and_reports_degraded
    source = "lml \"1.0\"\n\nprimmel::Requirement \"r1\" {\n  title = \"x\"\n}\n"
    degraded = Selagraph.evaluator_check(
      source, {"query" => "check", "provider" => "external:unconfigured"}
    )
    refute degraded["ok"]
    assert_equal "degraded", degraded["status"]
    assert_equal "check", degraded["query"]
    assert_equal "external:unconfigured", degraded["provider"]
    assert_nil degraded["results"]
    assert_equal "SG-Evaluator-001", degraded["diagnostics"].first["code"]
    assert_kind_of Hash, degraded["provenance"]

    defaults = Selagraph.evaluator_check(source)
    assert_equal "primmel", defaults["provider"]
    assert_equal "check", defaults["query"]
    assert_kind_of String, defaults["status"]
    assert_equal defaults, Selagraph.evaluator_check(source, {query: "check", provider: "primmel"})

    unknown = Selagraph.evaluator_check(source, {"query" => "nope"})
    refute unknown["ok"]
    assert_equal "SG-Evaluator-002", unknown["diagnostics"].first["code"]
    assert_equal "nope", unknown["diagnostics"].first["value"]
    assert_equal "query", unknown["diagnostics"].first["slot"]

    malformed = Selagraph.evaluator_check(source, "not json")
    refute malformed["ok"]
    assert_includes malformed["error"], "evaluator"

    unknown_option = Selagraph.evaluator_check(source, {"nope" => true})
    refute unknown_option["ok"]
    assert_includes unknown_option["error"], "unknown evaluator option"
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
