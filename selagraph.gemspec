Gem::Specification.new do |spec|
  spec.name = "selagraph"
  spec.version = "0.0.2"
  spec.summary = "The Ruby runtime for Selagraph — the one engine, bound through its C ABI"
  spec.authors = ["Ribose Inc."]
  spec.email = ["open.source@ribose.com"]
  spec.license = "MIT"
  spec.homepage = "https://www.selagraph.org"
  spec.files = Dir["lib/**/*.rb", "README.md", "LICENSE"]
  spec.require_paths = ["lib"]
  spec.required_ruby_version = ">= 3.1"
  spec.add_dependency "fiddle"
end
