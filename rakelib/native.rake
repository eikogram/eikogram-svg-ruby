# frozen_string_literal: true

require "rb_sys/toolchain_info"
require "rubygems/package"

# The vendored-cdylib skeleton (lane 3, eikogram/eikogram-svg-ruby#99; the
# etassia-rs machinery). The gem builds exactly the way rb-sys-dock drives
# it — `rake native:$RUBY_TARGET gem` inside the cross container. Each
# native:<platform> task vendors the claricle-ffi cdylib for that triple
# into lib/eikogram/svg/native/ inside the rake process — triple from rb_sys's
# own platform table, cargo build, cp, then declare the file on the spec
# and package it. The Ruby (source) gem never carries binaries: the
# gemspec rejects them unless EIKOGRAM_SVG_VENDOR_CDYLIB=1, which only these
# tasks set the vendored file under.
#
# The table is the fleet's ten native platforms — the set the super-model
# gems (eikogram-ruby, eikopixel-ruby, eikomatrix-ruby) build in their
# release.yml — so a host that resolves one eiko* platform gem resolves
# eikogram-svg's too. Each entry is the gem platform (the file name suffix),
# the `rake native:<platform>` task name and rb-sys-dock's --platform value
# (RUBY_TARGET inside the container). The lane that builds and smokes them is
# .github/workflows/cross-gem.yml.
PLATFORM_GEMS = %w[
  x86_64-linux-gnu
  aarch64-linux-gnu
  arm-linux-gnu
  x86_64-linux-musl
  aarch64-linux-musl
  arm-linux-musl
  x86_64-darwin
  arm64-darwin
  x64-mingw-ucrt
  aarch64-mingw-ucrt
].freeze

REPO_ROOT = File.expand_path("..", __dir__) # the repository root (rakelib/..)
RUST_ROOT = File.join(REPO_ROOT, "vectory-rs") # the in-repo Rust workspace
FFI_BASENAME = "claricle_ffi"

# rb_sys's own toolchain entry for a gem platform: the triple lives there, so
# the table above never repeats it. The table keys the glibc Linux triples
# without the libc suffix (x86_64-linux, aarch64-linux, arm-linux) and lists
# the two 64-bit `-gnu` spellings as aliases — but not arm-linux-gnu, the
# fleet's gem-platform spelling — so the suffix is stripped the way the
# cross-gem action maps a gem platform to its dock image platform.
def toolchain_data(plat)
  data = RbSys::ToolchainInfo::DATA[plat] ||
         RbSys::ToolchainInfo::DATA.values.find { |d| Array(d["aliases"]).include?(plat) } ||
         RbSys::ToolchainInfo::DATA[plat.sub(/-gnu\z/, "")]
  raise "no rb_sys toolchain data for #{plat}" unless data

  data
end

def vendor_cdylib(plat)
  triple = toolchain_data(plat).fetch("rust-target")
  target_dir = ENV["CARGO_TARGET_DIR"] || File.join(RUST_ROOT, "target")

  sh "cargo", "build", "--release", "-p", "claricle-ffi", "--target", triple, chdir: RUST_ROOT
  art = Dir[File.join(target_dir, "#{triple}/release/lib#{FFI_BASENAME}.{so,dylib}"),
            File.join(target_dir, "#{triple}/release/#{FFI_BASENAME}.dll")].first
  raise "cdylib artifact not found for #{plat} (#{triple})" unless art

  mkdir_p "lib/eikogram/svg/native"
  cp art, "lib/eikogram/svg/native/"
  File.join("lib/eikogram/svg/native", File.basename(art))
end

namespace :native do
  desc "Build the host cdylib and smoke one corpus SVG natively (both lanes)"
  task :smoke do
    sh "cargo", "build", "--release", "-p", "claricle-ffi", chdir: RUST_ROOT
    dylib = Dir[File.join(RUST_ROOT, "target/release/libclaricle_ffi.{so,dylib}"),
                File.join(RUST_ROOT, "target/release/claricle_ffi.dll")].first
    raise "host cdylib artifact not found" unless dylib

    ruby File.join("scripts", "smoke_native.rb"),
         dylib,
         File.join("spec", "fixtures", "svg_transform", "pipeline_inputs", "selected.svg"),
         File.join("spec", "fixtures", "svg_transform", "pipeline_inputs", "selected.svg")
  end

  PLATFORM_GEMS.each do |plat|
    desc "Vendor the #{plat} cdylib and build the #{plat} platform gem"
    task plat do
      vendored = vendor_cdylib(plat)

      spec = Gem::Specification.load("eikogram-svg.gemspec")
      raise "eikogram-svg.gemspec failed to load" if spec.nil?

      spec.platform = plat
      spec.files << vendored
      ENV["EIKOGRAM_SVG_VENDOR_CDYLIB"] = "1"
      gem_file = Gem::Package.build(spec)
      mkdir_p "pkg"
      mv gem_file, "pkg/"
      puts "Built pkg/#{File.basename(gem_file)}"
    end
  end
end
