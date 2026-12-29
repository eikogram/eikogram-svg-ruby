# frozen_string_literal: true

require "tmpdir"

require "eikogram/svg"
require "eikogram/svg/conform"
require "rspec/matchers"
require "canon"

Dir["./spec/support/**/*.rb"].sort.each { |file| require file }

# Configure Canon RSpec matchers to use whitespace normalization
Canon::RSpecMatchers.configure do |config|
  config.xml_match_profile = :spec_friendly
end

RSpec.configure do |config|
  # Enable flags like --only-failures and --next-failure
  config.example_status_persistence_file_path = ".rspec_status"

  config.include Eikogram::Svg::Helper

  # Disable RSpec exposing methods globally on `Module` and `main`
  config.disable_monkey_patching!

  config.expect_with :rspec do |c|
    c.syntax = :expect
  end

  # The embedded conformance lens caches compiled profiles, requirement
  # configuration and per-Ractor profiles; clear them between examples so
  # one example cannot leak state into the next.
  config.before do
    if defined?(Eikogram::Svg::Conform::Requirements::AllowedElementsRequirement)
      Eikogram::Svg::Conform::Requirements::AllowedElementsRequirement.configuration_validation_cache.clear
    end

    if defined?(Eikogram::Svg::Conform::ProfileCompiler)
      Eikogram::Svg::Conform::ProfileCompiler.compile_cache.clear
    end

    if defined?(Eikogram::Svg::Conform::Profiles)
      Eikogram::Svg::Conform::Profiles.clear_cache!
    end
  end
end
