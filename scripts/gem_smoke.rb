#!/usr/bin/env ruby
# frozen_string_literal: true

# Installed-gem smoke: the shared release train's smoke_script
# (scripts/gem_smoke.rb). Runs AFTER the platform gem is installed —
# never against the checkout's sources. Proves the vendored
# claricle-ffi cdylib is inside the installed gem and that the native
# engine round-trips one corpus SVG byte-identically against the Ruby
# lane (the smoke_native.rb roundtrip, without the canon comparison).

require "eikogram/svg"
require "leptris"

spec = Gem.loaded_specs.fetch("eikogram-svg")
abort "FAIL: the installed gem is the ruby-platform source gem, not a platform gem" if spec.platform.to_s == "ruby"

path = Eikogram::Svg::Native.library_path
abort "FAIL: the installed eikogram-svg gem carries no vendored cdylib" if path.nil?
unless File.expand_path(path).start_with?(File.expand_path(spec.full_gem_path))
  abort "FAIL: engine #{path} is not inside #{spec.full_gem_path}"
end

corpus = File.expand_path("../spec/fixtures/svg_transform/pipeline_inputs/selected.svg", __dir__)
abort "FAIL: corpus fixture missing at #{corpus}" unless File.file?(corpus)
content = File.read(corpus)

ruby_bytes = Leptris::XML.parse(content).root.to_xml.b
ENV["EIKOGRAM_SVG_RUNTIME"] = "native"
native_bytes = Eikogram::Svg::Runtime.roundtrip(content, profile: :ruby_xml).to_s.b
abort "FAIL: native roundtrip differs from the Ruby lane" unless ruby_bytes == native_bytes

puts "PASS: eikogram-svg #{spec.version} (#{spec.platform}) native roundtrip " \
     "(#{File.basename(path)})"
