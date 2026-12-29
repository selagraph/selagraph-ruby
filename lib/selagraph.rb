# The Ruby runtime for Selagraph.
#
# Rust-first: the engine is written once in selagraph/selagraph-rs and this
# library binds to it through the C ABI (selagraph-ffi). No rule of the
# language is implemented here.
require "fiddle"
require "json"

module Selagraph
  LIBRARY_NAMES = ["libselagraph.dylib", "libselagraph.so", "selagraph.dll"].freeze

  class << self
    # The version of the engine.
    def version
      fn = function("selagraph_version", [], Fiddle::TYPE_VOIDP)
      pointer = fn.call
      pointer = Fiddle::Pointer.new(pointer) if pointer.is_a?(Integer)
      pointer.to_s
    end

    # Parse a Selagraph document. Returns the engine's result as a Hash:
    # {"ok" => true} when the document reads, or {"ok" => false,
    # "diagnostics" => [...]} with the stable codes of R3.
    def parse(source)
      to_result(function("selagraph_parse", [Fiddle::TYPE_VOIDP], Fiddle::TYPE_VOIDP).call(c_string(source)))
    end

    # Parse a document and return its model graph as JSON:
    # {"ok" => true, "graph" => {...}} or the diagnostics of R3.
    def parse_json(source)
      to_result(function("selagraph_parse_json", [Fiddle::TYPE_VOIDP], Fiddle::TYPE_VOIDP).call(c_string(source)))
    end

    # Read a document and evaluate its assertions:
    # {"ok" => true, "diagnostics" => []} or {"ok" => false, "diagnostics" => [...]}.
    def check(source)
      to_result(function("selagraph_check", [Fiddle::TYPE_VOIDP], Fiddle::TYPE_VOIDP).call(c_string(source)))
    end

    # Evaluate a document and return its evaluated graph as JSON.
    def evaluate(source, options = nil)
      options_buffer = options.nil? ? 0 : c_string(JSON.generate(options))
      to_result(
        function("selagraph_evaluate", [Fiddle::TYPE_VOIDP, Fiddle::TYPE_VOIDP], Fiddle::TYPE_VOIDP)
          .call(c_string(source), options_buffer)
      )
    end

    # Project a document to a target ("json" today).
    def project(source, target)
      to_result(
        function("selagraph_project", [Fiddle::TYPE_VOIDP, Fiddle::TYPE_VOIDP], Fiddle::TYPE_VOIDP)
          .call(c_string(source), c_string(target))
      )
    end

    # Format a document in its canonical form (Core II, Normalizations):
    # {"ok" => true, "text" => "..."} or {"ok" => false, "diagnostics" => [...]}.
    def fmt(source)
      to_result(function("selagraph_fmt", [Fiddle::TYPE_VOIDP], Fiddle::TYPE_VOIDP).call(c_string(source)))
    end

    # Run the conformance suite in a directory (R8):
    # {"ok" => true, "passed" => N, "failed" => M, "failures" => [...]} or
    # {"ok" => false, "error" => "..."}.
    def test(suite_dir)
      to_result(function("selagraph_test", [Fiddle::TYPE_VOIDP], Fiddle::TYPE_VOIDP).call(c_string(suite_dir)))
    end

    # The path of the engine library: the platform library bundled in the gem
    # (lib/selagraph/libselagraph.*) when present, then SELAGRAPH_LIB, then the
    # usual names beside the gem or in target/release.
    def library_path
      bundled = File.expand_path("selagraph", __dir__)
      LIBRARY_NAMES.each do |name|
        path = File.join(bundled, name)
        return path if File.exist?(path)
      end

      configured = ENV["SELAGRAPH_LIB"]
      return configured unless configured.nil? || configured.empty?

      roots = [File.expand_path("..", __dir__), File.expand_path("../../target/release", __dir__)]
      LIBRARY_NAMES.each do |name|
        roots.each do |root|
          path = File.join(root, name)
          return path if File.exist?(path)
        end
      end
      raise LoadError,
            "libselagraph not found: build selagraph-ffi " \
            "(cargo build -p selagraph-ffi --release) or set SELAGRAPH_LIB"
    end

    private

    def c_string(text)
      buffer = Fiddle::Pointer.malloc(text.bytesize + 1)
      buffer[0, text.bytesize] = text
      buffer[text.bytesize] = 0
      buffer
    end

    def to_result(raw)
      raise "the engine refused the source" if raw.nil? || raw == 0

      raw = Fiddle::Pointer.new(raw) if raw.is_a?(Integer)
      begin
        JSON.parse(raw.to_s)
      ensure
        function("selagraph_string_free", [Fiddle::TYPE_VOIDP], Fiddle::TYPE_VOIDP).call(raw)
      end
    end

    def handle
      @handle ||= Fiddle::Handle.new(library_path)
    end

    def function(name, args, ret)
      Fiddle::Function.new(handle[name], args, ret)
    end
  end
end
