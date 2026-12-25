# frozen_string_literal: true

require_relative "lib/kaycue/version"

Gem::Specification.new do |spec|
  spec.name = "kaycue"
  spec.version = KayCue::VERSION
  spec.authors = ["Nandavardhan Radhakrishnan"]
  spec.summary = "Lets an application's users query its database in Kusto Query Language (KQL)"
  spec.homepage = "https://github.com/NandavardhanRadhakrishnan/KayCue"
  spec.license = "Apache-2.0"
  spec.metadata = { "source_code_uri" => "https://github.com/NandavardhanRadhakrishnan/KayCue/tree/main/packages/ruby" }

  # The list is written out, so that the build fails if a file from dist/ is missing.
  spec.files = %w[
    LICENSE
    NOTICE
    README.md
    THIRD_PARTY_LICENSES.txt
    lib/kaycue.rb
    lib/kaycue/core.rb
    lib/kaycue/kaycue.wasm
    lib/kaycue/query_text.rb
    lib/kaycue/version.rb
    lib/kaycue/wire.rb
    sig/kaycue.rbs
  ]

  # The precompiled versions of wasmtime also need Ruby 3.3 or later.
  spec.required_ruby_version = ">= 3.3"
  spec.add_dependency "json", "~> 2.0"
  spec.add_dependency "wasmtime", ">= 50.0"
end
