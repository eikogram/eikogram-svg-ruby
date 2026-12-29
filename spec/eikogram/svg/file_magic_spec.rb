require "spec_helper"

RSpec.describe Eikogram::Svg::FileMagic do
  describe "#detect" do
    references = {
      "spec/examples/eps2svg/img.eps" => :eps,
      "spec/examples/eps2emf/img.eps" => :eps,
      "spec/examples/eps2svg/ref.svg" => :svg,
      "spec/examples/svg2emf/img.svg" => :svg,
      "spec/examples/eps2emf/ref.emf" => :emf,
      "spec/examples/svg2emf/ref.emf" => :emf,
      "spec/examples/png/rice_image1.png" => :png,
    }

    it "returns nil for an empty file" do
      Dir.mktmpdir do |dir|
        path = File.join(dir, "empty.svg")
        File.binwrite(path, "")
        expect(described_class.detect(path)).to be_nil
      end
    end

    it "detects PNG bytes regardless of the extension" do
      Dir.mktmpdir do |dir|
        path = File.join(dir, "image.svg")
        File.binwrite(path, File.binread("spec/examples/png/rice_image1.png"))
        expect(described_class.detect(path)).to eq(:png)
      end
    end

    it "detects clear-text CGM after a long comment and leading whitespace" do
      Dir.mktmpdir do |dir|
        path = File.join(dir, "drawing.bin")
        prefix = (" " * 120) + "%#{'comment ' * 40}%\n"
        File.binwrite(path, prefix + File.binread("spec/examples/line.cgm"))
        expect(described_class.detect(path)).to eq(:cgm)
      end
    end

    context "with CGM input" do
      let(:source) { File.binread("spec/examples/line.cgm") }

      def expect_cgm(bytes)
        Dir.mktmpdir do |dir|
          path = File.join(dir, "drawing.bin")
          File.binwrite(path, bytes)
          expect(described_class.detect(path)).to eq(:cgm)
          pdf = Eikogram::Svg::Cgm.from_path(path).to_pdf
          expect(Eikogram::Pdf::Lens.validate(pdf.content).valid).to be(true)
        end
      end

      ["", "MFDESC 'diagram';"].each do |descriptor|
        it "detects binary CGM with #{descriptor.empty? ? 'no descriptor' : 'a description first'}" do
          require "eikogram-cgm"
          text = source.sub("MFVERSION 1;", descriptor)
          expect_cgm(Eikogram::Cgm.parse_cleartext(text).to_binary)
        end
      end

      it "detects binary CGM when the first descriptor extends beyond the sniffed prefix" do
        require "eikogram-cgm"
        text = source.sub("MFVERSION 1;", "MFDESC '#{'d' * 6000}';")
        binary = Eikogram::Cgm.parse_cleartext(text).to_binary
        expect(binary.bytesize).to be > 4096
        expect_cgm(binary)
      end

      %w[BEGMETAFILE BEGINMETAFILE Begin_Meta$File].each do |name|
        it "recognizes the clear-text #{name} spelling" do
          expect_cgm(source.sub("BEGMF", name))
        end
      end
    end

    # The prefix is sniffed in binary: a text-mode read would answer nothing
    # past the Ctrl-Z byte on Windows, and so miss the tag that follows it.
    it "detects the svg tag after a Ctrl-Z byte" do
      Dir.mktmpdir do |dir|
        path = File.join(dir, "ctrl-z.svg")
        ctrl_z_prefix = "\x1A\x00".b * 64
        File.binwrite(path, "#{ctrl_z_prefix}<svg/>")
        expect(described_class.detect(path)).to eq(:svg)
      end
    end

    references.each do |file, format|
      context file do
        it "returns #{format} format" do
          expect(described_class.detect(file)).to eq format
        end
      end
    end
  end
end
