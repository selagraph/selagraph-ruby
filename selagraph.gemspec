Gem::Specification.new do |spec|
  spec.name = "selagraph"
  spec.version = "0.0.8"
  spec.summary = "The Ruby runtime for Selagraph — the one engine, bound through magnus"
  spec.authors = ["Ribose Inc."]
  spec.email = ["open.source@ribose.com"]
  spec.license = "MIT"
  spec.homepage = "https://www.selagraph.org"

  platform = ENV["SELAGRAPH_GEM_PLATFORM"]
  platform_gem = !platform.nil? && !platform.empty?
  spec.platform = platform if platform_gem

  files = Dir["lib/**/*.rb", "ext/**/*.{rs,toml,rb}", "README.md", "LICENSE"]
  files += ["ext/selagraph_native/Cargo.lock"] if File.exist?("ext/selagraph_native/Cargo.lock")
  files.reject! { |file| file.include?("/target/") || file.start_with?("target/") }
  # A platform gem carries the prebuilt extension (built by `rake compile`);
  # the source gem compiles it with cargo at install.
  files += Dir["lib/selagraph_native.{so,bundle,dll}"] if platform_gem
  spec.files = files

  spec.require_paths = ["lib"]
  spec.required_ruby_version = ">= 3.1"
  spec.extensions = ["ext/selagraph_native/extconf.rb"] unless platform_gem
  spec.add_dependency "rb_sys", "~> 0.9"
end
