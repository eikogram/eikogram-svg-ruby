#!/bin/sh
# The cross-gem lane's installed-gem smoke (eikogram/eikogram-svg-ruby#109):
# install the cross-built platform gem from pkg/ with the smoke-only
# dependencies, prove the vendored claricle-ffi cdylib is inside the installed
# gem and is the engine Eikogram::Svg::Native picks up (the etassia-rs
# installed-gem check), then run scripts/smoke_native.rb through that engine —
# never through a checkout.
#
# One procedure for every smoke row: it runs on the runner itself for the
# runner-native platforms and inside a matching-architecture container for the
# musl and 32-bit ARM ones (alpine for musl, Debian for armv7 glibc), so the
# container rows need no Ruby on the runner and the two cannot drift.
#
# Usage: smoke_installed_gem.sh <platform> [--roundtrip-only]
#
# --roundtrip-only skips the canon-equal svg_cleanup comparison, and with it
# the canon install, on a platform where canon's dependency chain has no
# precompiled gem: scripts/smoke_native.rb then runs the byte-exact roundtrip
# against the Ruby lane alone.
#
# Exit 0 when the install, the engine check and scripts/smoke_native.rb all
# pass; nonzero otherwise.

set -eu

platform="${1:?usage: smoke_installed_gem.sh <platform> [--roundtrip-only]}"
mode="${2:-}"
corpus="spec/fixtures/svg_transform/pipeline_inputs/selected.svg"

gem_file="$(find pkg -maxdepth 1 -name "eikogram-svg-*-$platform.gem" | head -n 1)"
if [ -z "$gem_file" ]; then
  echo "FAIL: no pkg/eikogram-svg-*-$platform.gem" >&2
  exit 1
fi

# Installed-gem context, no bundler (the per-platform smoke lane): the gem's
# own dependencies resolve from rubygems.org.
gem install --no-document "$gem_file"

# scripts/smoke_native.rb roundtrips one corpus SVG byte-exactly against the
# Ruby lane, and runs the svg_cleanup manipulation canon-equal when a fixture
# argument is given: the full smoke passes the corpus twice.
set -- "$corpus"
if [ "$mode" = "--roundtrip-only" ]; then
  echo "smoke mode: roundtrip only (no canon comparison on $platform)"
else
  gem install --no-document -v "~> 0.1.7" canon
  # canon 0.1.23 requires rainbow at runtime without declaring it; the dev
  # bundle used to get it transitively through the absorbed EMF/PostScript
  # dependencies, so install it explicitly here.
  gem install --no-document rainbow
  set -- "$corpus" "$corpus"
fi

# The vendored cdylib must be inside the installed gem and must be the engine
# Eikogram::Svg::Native picks up (etassia-rs's installed-gem check).
EXPECTED_PLATFORM="$platform" ruby -e '
  require "eikogram/svg"
  spec = Gem.loaded_specs.fetch("eikogram-svg")
  expected = ENV.fetch("EXPECTED_PLATFORM")
  abort "FAIL: installed platform is #{spec.platform}, expected #{expected}" unless spec.platform.to_s == expected
  path = Eikogram::Svg::Native.library_path or abort "FAIL: no vendored cdylib in the installed gem"
  unless File.expand_path(path).start_with?(File.expand_path(spec.full_gem_path))
    abort "FAIL: engine #{path} is not inside #{spec.full_gem_path}"
  end
  puts "vendored engine: #{path}"'

dylib="$(ruby -r eikogram-svg -e 'puts Eikogram::Svg::Native.library_path')"
EIKOGRAM_SVG_RUNTIME=auto ruby scripts/smoke_native.rb "$dylib" "$@"
