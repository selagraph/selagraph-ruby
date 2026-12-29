Gem::Specification.new do |spec|
  spec.name = "selagraph"
  spec.version = "0.0.7"
  spec.summary = "The Ruby runtime for Selagraph — the one engine, bound through its C ABI"
  spec.authors = ["Ribose Inc."]
  spec.email = ["open.source@ribose.com"]
  spec.license = "MIT"
  spec.homepage = "https://www.selagraph.org"

  # A platform gem carries the engine library the build copied to
  # lib/selagraph/; the source gem carries the loader only.
  bundled = Dir["lib/selagraph/libselagraph.{dylib,so,dll}"]
  spec.files = Dir["lib/**/*.rb", "README.md", "LICENSE"] + bundled
  platform = ENV["SELAGRAPH_GEM_PLATFORM"]
  spec.platform = platform unless platform.nil? || platform.empty?

  spec.require_paths = ["lib"]
  spec.required_ruby_version = ">= 3.1"
  spec.add_dependency "fiddle"
end
