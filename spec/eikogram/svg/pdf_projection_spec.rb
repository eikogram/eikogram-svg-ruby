# frozen_string_literal: true

require "spec_helper"
require "eikogram/pdf"
require "fileutils"
require "open3"

RSpec.describe Eikogram::Svg::Pdf do
  {
    Eikogram::Svg::Svg => ["svg2emf/img.svg", [0, 0, 100, 100]],
    Eikogram::Svg::Emf => ["eps2emf/ref.emf", [36, 36, 576, 756]],
    Eikogram::Svg::Eps => ["eps2svg/img.eps", [36, 36, 576, 756]],
    Eikogram::Svg::Ps => ["svg2ps/ref.ps", [0, 0, 100, 100]],
    Eikogram::Svg::Cgm => ["line.cgm", [0, 0, 200, 100]],
  }.each do |input, (fixture, bounds)|
    it "projects #{fixture} to a byte-stable, valid PDF with painted paths" do
      path = File.join("spec/examples", fixture)
      expect(Eikogram::Svg::FileMagic.detect(path)).to eq(input.default_extension.to_sym)
      pdf = input.from_path(path).to_pdf
      expect(pdf).to be_a(described_class)
      expect(input.from_path(path).to_pdf.content.b).to eq(pdf.content.b)
      expect(Eikogram::Pdf::Lens.validate(pdf.content).valid).to be(true)

      page = Eikogram::Pdf.parse(pdf.content).pages.first
      expect(page.media_box).to eq(bounds)
      expect(page.decoded_content).to match(/^(?:S|f\*?)$/)
    end
  end

  it "reports unsupported PostScript operators in the PDF losses" do
    pdf = Eikogram::Svg::Eps.from_path("spec/examples/eps2svg/img.eps").to_pdf
    expect(pdf.losses.map(&:construct)).to include("def")
  end

  it "maps PS StandardEncoding quotes and em dash to WinAnsi and advances by their glyph widths" do
    source = <<~PS
      %!PS-Adobe-3.0
      /Helvetica findfont 10 scalefont setfont
      0 20 moveto (`') show <D0A9C1> show (X) show
    PS
    pdf = Eikogram::Svg::Ps.from_content(source).to_pdf
    page = Eikogram::Pdf.parse(pdf.content).pages.first

    expect(pdf.losses).to be_empty
    expect(page.decoded_content).to include("(\x91\x92) Tj".b, "(\x97'`) Tj".b)
    # Helvetica widths in thousandths of an em: 222 + 222, then 1000 + 191 + 333.
    widths = page.document.resolve(page.resources[:Font][:F1])[:Widths]
    expect(widths.values_at(0x91, 0x92, 0x97, 0x27, 0x60)).to eq([222, 222, 1000, 191, 333])
    expect(page.decoded_content).to include("4.44 20 Tm", "19.68 20 Tm")
    expect(Eikogram::Pdf::Lens.validate(pdf.content).valid).to be(true)
  end

  it "keeps EPS Symbol codes and advances by their native widths" do
    source = <<~EPS
      %!PS-Adobe-3.0 EPSF-3.0
      %%BoundingBox: 0 0 100 40
      /Symbol findfont 10 scalefont setfont
      0 20 moveto <27A9> show (A) show
    EPS
    pdf = Eikogram::Svg::Eps.from_content(source).to_pdf
    page = Eikogram::Pdf.parse(pdf.content).pages.first

    expect(pdf.losses).to be_empty
    expect(page.decoded_content).to include("('\xA9) Tj".b, "11.92 20 Tm")
    widths = page.document.resolve(page.resources[:Font][:F1])[:Widths]
    expect(widths.values_at(0x27, 0xA9)).to eq([439, 753])
    expect(Eikogram::Pdf::Lens.validate(pdf.content).valid).to be(true)
  end

  it "projects all four non-SVG inputs using only the files shipped in the gem" do
    spec = Gem::Specification.load("eikogram-svg.gemspec")
    Dir.mktmpdir do |dir|
      spec.files.grep(%r{\A(?:lib|vendor)/}).each do |file|
        target = File.join(dir, file)
        FileUtils.mkdir_p(File.dirname(target))
        FileUtils.cp(file, target)
      end
      output, status = Open3.capture2e(RbConfig.ruby, "-I#{dir}/lib", "-e", <<~RUBY)
        $LOAD_PATH.delete(File.expand_path("lib"))
        require "eikogram/svg"
        require "eikogram/pdf"
        %w[eps2emf/ref.emf eps2svg/img.eps svg2ps/ref.ps line.cgm].each do |fixture|
          path = File.join("spec/examples", fixture)
          type = Eikogram::Svg::FileMagic.detect(path)
          input = Eikogram::Svg.const_get(type.capitalize).from_path(path)
          abort fixture unless Eikogram::Pdf::Lens.validate(input.to_pdf.content).valid
        end
      RUBY
      expect(status).to be_success, output
    end
  end

  it "detects and projects a binary CGM just like its clear-text source" do
    source = Eikogram::Svg::Cgm.from_path("spec/examples/line.cgm")
    binary = Eikogram::Cgm.parse_cleartext(source.content).to_binary
    Dir.mktmpdir do |dir|
      path = File.join(dir, "drawing.bin")
      File.binwrite(path, binary)
      expect(Eikogram::Svg::FileMagic.detect(path)).to eq(:cgm)
      expect(Eikogram::Svg::Cgm.from_path(path).to_pdf.content).to eq(source.to_pdf.content)
    end
  end

  it "rejects a truncated binary CGM header" do
    Dir.mktmpdir do |dir|
      path = File.join(dir, "truncated.cgm")
      File.binwrite(path, "\x00\x22\x01P")
      expect(Eikogram::Svg::FileMagic.detect(path)).to be_nil
      expect { Eikogram::Svg::Cgm.from_path(path).to_pdf }.to raise_error(Eikogram::Svg::ParsingError)
    end
  end
end
