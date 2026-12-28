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
      handle_fn = function("selagraph_parse", [Fiddle::TYPE_VOIDP], Fiddle::TYPE_VOIDP)
      free_fn = function("selagraph_string_free", [Fiddle::TYPE_VOIDP], Fiddle::TYPE_VOIDP)

      buffer = Fiddle::Pointer.malloc(source.bytesize + 1)
      buffer[0, source.bytesize] = source
      buffer[source.bytesize] = 0
      raw = handle_fn.call(buffer)
      raise "the engine refused the source" if raw.nil? || raw == 0

      raw = Fiddle::Pointer.new(raw) if raw.is_a?(Integer)
      begin
        JSON.parse(raw.to_s)
      ensure
        free_fn.call(raw)
      end
    end

    # The path of the engine library: SELAGRAPH_LIB, or the usual names beside
    # the gem or in target/release.
    def library_path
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

    def handle
      @handle ||= Fiddle::Handle.new(library_path)
    end

    def function(name, args, ret)
      Fiddle::Function.new(handle[name], args, ret)
    end
  end
end
