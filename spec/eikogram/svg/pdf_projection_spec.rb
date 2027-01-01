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

  context "with an invalid EMF record" do
    let(:source) { File.binread("spec/examples/eps2emf/ref.emf") }

    [200, 2818].each do |length|
      it "rejects an EMF truncated at byte #{length} before rendering a partial page" do
        emf = Eikogram::Svg::Emf.from_content(source.byteslice(0, length))
        expect { emf.to_pdf }.to raise_error(Eikogram::Svg::ParsingError, /truncated record/)
      end
    end

    it "reports a corrupt record size and its offset" do
      offset = Eikogram::Emf.parse(source).records.fetch(50).offset
      source[offset + 4, 4] = [0].pack("V")
      emf = Eikogram::Svg::Emf.from_content(source)
      expect { emf.to_pdf }.to raise_error(Eikogram::Svg::ParsingError, /nSize 0 .*offset #{offset}/)
    end
  end

  context "with CGM pictures" do
    let(:picture) do
      <<~CGM
        BEGMF 'drawing';
        MFVERSION 1;
        BEGPIC 'picture';
        VDCEXT (0,0) (200,100);
        BEGPICBODY;
        CIRCLE (50,50) 10;
      CGM
    end

    ["", "ENDMF;"].each do |ending|
      it "reports missing ENDPIC before #{ending.empty? ? 'end of input' : 'ENDMF'}" do
        cgm = Eikogram::Svg::Cgm.from_content(picture + ending)
        expect { cgm.to_pdf }.to raise_error(Eikogram::Svg::ParsingError, /ENDPIC/)
      end
    end

    it "draws a circle as four smooth quarter curves with the requested centre and radius" do
      pdf = Eikogram::Svg::Cgm.from_content("#{picture}ENDPIC; ENDMF;").to_pdf
      content = Eikogram::Pdf.parse(pdf.content).pages.first.decoded_content
      expect(content).to include("60 50 m\n")
      expect(content.lines.grep(/ c$/).map { |line| line.split.last(3).join(" ") })
        .to eq(["50 60 c", "40 50 c", "50 40 c", "60 50 c"])
      expect(content).not_to match(/ l$/)
      expect(content).to include("h\nS")
      expect(pdf.losses).to be_empty
      expect(Eikogram::Pdf::Lens.validate(pdf.content).valid).to be(true)
    end
  end

  context "with PostScript coordinates" do
    def stream(pdf)
      Eikogram::Pdf.parse(pdf.content).pages.first.decoded_content
    end

    transforms = ["0 0 scale", "[1 1 1 1 0 0] concat"]
    [Eikogram::Svg::Ps, Eikogram::Svg::Eps].each do |input|
      transforms.each do |transform|
        it "reports a singular #{transform} after a path point as a parsing error for #{input}" do
          source = <<~PS
            %!PS-Adobe-3.0#{' EPSF-3.0' if input == Eikogram::Svg::Eps}
            %%BoundingBox: 0 0 100 100
            10 10 moveto #{transform} 20 20 lineto stroke
          PS
          expect { input.from_content(source).to_pdf }
            .to raise_error(Eikogram::Svg::ParsingError, /Singular PostScript path transform/)
        end
      end
    end

    it "preserves the source SVG's vertical flip in the PS projection" do
      pdf = Eikogram::Svg::Ps.from_path("spec/examples/svg2ps/ref.ps").to_pdf
      expect(pdf.losses).to be_empty
      expect(stream(pdf)).to start_with("1 0 0 -1 0 100 cm\n")
      expect(stream(pdf)).to include("33 26 m\n78 26 l")
    end

    it "keeps the EMF flip through the EPS file's nested concat operations" do
      pdf = Eikogram::Svg::Eps.from_path("spec/examples/emf2eps/ref.eps").to_pdf
      expect(pdf.losses).to be_empty
      expect(stream(pdf)).to start_with("1 0 0 -1 0 1275 cm\n")
      expect(stream(pdf)).to include("413 325 m\n975 325 l")
    end

    it "translates and scales an EPS triangle to span (50,50) through (70,70)" do
      source = <<~EPS
        %!PS-Adobe-3.0 EPSF-3.0
        %%BoundingBox: 0 0 100 100
        50 50 translate 2 2 scale
        newpath 0 0 moveto 10 0 lineto 10 10 lineto closepath fill
      EPS
      pdf = Eikogram::Svg::Eps.from_content(source).to_pdf
      expect(stream(pdf)).to include("2 0 0 2 50 50 cm\n0 0 m\n10 0 l\n10 10 l\nh\nf")
      expect(pdf.losses).to be_empty
    end

    it "applies a nonidentity concat only inside its saved graphics state" do
      source = "gsave [0 1 -1 0 40 10] concat 1 2 3 4 rectfill grestore 5 6 7 8 rectfill"
      pdf = Eikogram::Svg::Ps.from_content(source).to_pdf
      expect(stream(pdf)).to include("q\n0 1 -1 0 40 10 cm\n1 2 3 4 re\nf\nQ\n5 6 7 8 re\nf")
      expect(pdf.losses).to be_empty
    end

    it "restores the original EPS coordinates after a translated rectangle" do
      source = <<~EPS
        %!PS-Adobe-3.0 EPSF-3.0
        %%BoundingBox: 0 0 100 100
        save 50 50 translate 0 0 10 10 rectfill restore 0 0 5 5 rectfill
      EPS
      pdf = Eikogram::Svg::Eps.from_content(source).to_pdf
      expect(stream(pdf)).to eq("q\n1 0 0 1 50 50 cm\n0 0 10 10 re\nf\nQ\n0 0 5 5 re\nf\n")
      expect(pdf.losses).to be_empty
    end

    it "unwinds intervening graphics states to the matching PostScript save" do
      source = <<~PS
        7 8 translate save 2 2 scale save gsave [1 0 0 1 3 4] concat
        0 0 5 5 rectfill restore 1 1 2 2 rectfill restore 0 0 1 1 rectfill
      PS
      pdf = Eikogram::Svg::Ps.from_content(source).to_pdf
      expect(stream(pdf)).to start_with("1 0 0 1 7 8 cm\nq\n2 0 0 2 0 0 cm\nq\nq\n1 0 0 1 3 4 cm\n")
      expect(stream(pdf)).to end_with("0 0 5 5 re\nf\nQ\nQ\n1 1 2 2 re\nf\nQ\n0 0 1 1 re\nf\n")
      expect(pdf.losses).to be_empty
    end

    it "keeps the save available for restore after a grestore at the save boundary" do
      source = "save 10 10 translate grestore 0 0 1 1 rectfill 5 5 translate restore 1 1 2 2 rectfill"
      pdf = Eikogram::Svg::Ps.from_content(source).to_pdf
      expect(stream(pdf)).to include("Q\nq\n0 0 1 1 re\nf\n1 0 0 1 5 5 cm\nQ\n1 1 2 2 re\nf")
      expect(pdf.losses).to be_empty
    end

    it "rotates a horizontal EPS rectangle counterclockwise around the translated origin" do
      source = "50 50 translate 90 rotate 0 0 40 5 rectfill"
      pdf = Eikogram::Svg::Eps.from_content(source).to_pdf
      expect(stream(pdf)).to eq("0 1 -1 0 50 50 cm\n0 0 40 5 re\nf\n")
      expect(pdf.losses).to be_empty
    end

    it "uses degrees for a negative rotation through a drawing alias" do
      pdf = Eikogram::Svg::Ps.from_content("/r { rotate } bind def -30 r 0 0 40 5 rectfill").to_pdf
      matrix = stream(pdf).lines.first.split
      expect(matrix.pop).to eq("cm")
      expect(matrix.map { |value| Float(value).round(12) }).to eq([0.866025403784, -0.5, 0.5, 0.866025403784, 0, 0])
      expect(pdf.losses).to be_empty
    end

    %w[scale translate].each do |operation|
      it "rejects a non-finite matrix produced by composing scale and #{operation}" do
        source = "1e200 1e200 scale 1e200 1e200 #{operation} 0 0 5 5 rectfill"
        expect { Eikogram::Svg::Ps.from_content(source).to_pdf }
          .to raise_error(Eikogram::Svg::ParsingError, /Non-finite PostScript transform/)
      end
    end

    it "rejects overflow when transforming an existing point into new coordinates" do
      source = "10 10 moveto 1e-308 1 scale 20 20 lineto stroke"
      expect { Eikogram::Svg::Ps.from_content(source).to_pdf }
        .to raise_error(Eikogram::Svg::ParsingError, /Non-finite PostScript transform/)
    end

    it "keeps existing path points fixed when the coordinate system changes" do
      source = "10 10 moveto 5 5 translate 2 2 scale 5 0 rlineto stroke"
      pdf = Eikogram::Svg::Ps.from_content(source).to_pdf
      # The original point stays at (10, 10) and the new endpoint is (20, 10).
      expect(stream(pdf)).to include("2 0 0 2 5 5 cm\n2.5 2.5 m\n7.5 2.5 l\nS")
    end

    it "reports an incomplete matrix alias and preserves subsequent drawing" do
      source = "/cm { 6 array astore concat } bind def 1 0 0 cm 0 0 20 10 rectfill"
      pdf = Eikogram::Svg::Ps.from_content(source).to_pdf
      expect(pdf.losses.map(&:construct)).to eq(["cm"])
      expect(stream(pdf)).to eq("0 0 20 10 re\nf\n")
    end

    it "paints the strokes and filled outlines in the Cairo PS fixture through its bound procedures" do
      pdf = Eikogram::Svg::Ps.from_path("spec/examples/ps2svg/img.ps").to_pdf
      content = stream(pdf)
      expect(content).to include("1 0 0 -1 0 721 cm", "1 0 0 -1 0 0 cm\n27 -603 m\n513 -603 l\nS")
      expect(content.scan(/^S$/).size).to eq(30)
      expect(content.scan(/ c$/).size).to eq(407)
      expect(content).to include("207.742 413.004 m\nf")
      expect(pdf.losses.map(&:construct) & %w[q Q cm m l c h S f]).to be_empty
      expect(Eikogram::Pdf::Lens.validate(pdf.content).valid).to be(true)
    end
  end

  it "reports unsupported PostScript operators in the PDF losses" do
    pdf = Eikogram::Svg::Eps.from_path("spec/examples/eps2svg/img.eps").to_pdf
    expect(pdf.losses.map(&:construct)).to include("findfont")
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

  it "requires a released PDF gem with all three projection adapters" do
    spec = Gem::Specification.load("eikogram-svg.gemspec")
    dependency = spec.runtime_dependencies.find { |dep| dep.name == "eikogram-pdf" }
    expect(dependency.requirement).not_to be_satisfied_by(Gem::Version.new("0.8.17"))
    expect(dependency.requirement).to be_satisfied_by(Gem::Version.new("0.8.18"))
  end

  it "projects all four non-SVG inputs using only the files shipped in the gem" do
    spec = Gem::Specification.load("eikogram-svg.gemspec")
    Dir.mktmpdir do |dir|
      spec.files.grep(%r{\Alib/}).each do |file|
        target = File.join(dir, file)
        FileUtils.mkdir_p(File.dirname(target))
        FileUtils.cp(file, target)
      end
      script = File.join(dir, "project.rb")
      File.binwrite(script, <<~RUBY)
        $LOAD_PATH.delete(File.expand_path("lib"))
        $LOAD_PATH.unshift(File.join(__dir__, "lib"))
        require "eikogram/svg"
        require "eikogram/pdf"
        %w[eps2emf/ref.emf eps2svg/img.eps svg2ps/ref.ps line.cgm].each do |fixture|
          path = File.join("spec/examples", fixture)
          type = Eikogram::Svg::FileMagic.detect(path)
          input = Eikogram::Svg.const_get(type.capitalize).from_path(path)
          abort fixture unless Eikogram::Pdf::Lens.validate(input.to_pdf.content).valid
        end
      RUBY
      output, status = Open3.capture2e(RbConfig.ruby, script)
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
