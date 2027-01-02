Gem::Specification.new do |spec|
  spec.name = "selagraph"
  spec.version = "0.0.11"
  spec.summary = "The Ruby runtime for Selagraph — the one engine, bound through magnus"
  spec.authors = ["Ribose Inc."]
  spec.email = ["open.source@ribose.com"]
  spec.license = "MIT"
  spec.homepage = "https://www.selagraph.org"

  platform = ENV["SELAGRAPH_GEM_PLATFORM"]
  platform_gem = !platform.nil? && !platform.empty?
  spec.platform = platform if platform_gem

  files = Dir["lib/**/*.rb", "README.md", "CONTRIBUTING.md", "CHANGELOG.md", "LICENSE"]
  if platform_gem
    # A platform gem carries the prebuilt extension (`rake compile` built it
    # into lib/): no cargo step and no rb_sys dependency at install.
    os = Gem::Platform.new(platform).os
    extension = case os
                when "darwin" then "bundle"
                when "linux" then "so"
                else "dll"
                end
    extensions = Dir["lib/selagraph_native.#{extension}"]
    if extensions.empty?
      raise "SELAGRAPH_GEM_PLATFORM=#{platform} needs a compiled lib/selagraph_native.#{extension}"
    end
    files += extensions
  else
    # The source gem compiles the extension with cargo at install.
    files += Dir["ext/**/*.{rs,toml,rb}"]
    files += ["ext/selagraph_native/Cargo.lock"] if File.exist?("ext/selagraph_native/Cargo.lock")
    files.reject! { |file| file.include?("/target/") || file.start_with?("target/") }
  end
  spec.files = files

  spec.require_paths = ["lib"]
  spec.required_ruby_version = ">= 3.1"
  spec.extensions = ["ext/selagraph_native/extconf.rb"] unless platform_gem
  spec.add_dependency "rb_sys", "~> 0.9" unless platform_gem
end
