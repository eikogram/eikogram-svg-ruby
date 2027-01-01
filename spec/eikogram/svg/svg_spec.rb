require "base64"
require "spec_helper"

RSpec.describe Eikogram::Svg::Svg do
  describe "#mime" do
    let(:input) { "spec/examples/svg2emf/img.svg" }

    it "returns svg" do
      expect(described_class.from_path(input).mime).to eq "image/svg+xml"
    end
  end

  describe "#height" do
    let(:input) { "spec/examples/svg2emf/img.svg" }

    it "returns height" do
      expect(described_class.from_path(input).height).to eq 100
    end
  end

  describe "#width" do
    let(:input) { "spec/examples/svg2emf/img.svg" }

    it "returns width" do
      expect(described_class.from_path(input).width).to eq 100
    end
  end

  describe "::from_node" do
    let(:node) { Nokogiri::XML(File.read(input)).child }
    let(:input) { "spec/examples/svg/inline.xml" }

    it "builds an Svg from the node" do
      expect(described_class.from_node(node)).to be_a(described_class)
    end

    context "an image node with a GIF data URI src" do
      let(:bytes) do
        Base64.decode64(
          "R0lGODdhCAAIAIEAAP8AAAAA////AAAAACwAAAAACAAIAAAIIgABCAQQoGCAgQQNIjR4cCBDARAFDJg4IKJEihYpVoyoMSAAOw==",
        )
      end
      let(:node) do
        Nokogiri::XML(%(<image src="data:image/gif;base64,#{Base64.strict_encode64(bytes)}"/>)).child
      end

      it "wraps the GIF in an Svg of its dimensions" do
        svg = described_class.from_node(node)

        expect(svg).to be_a(described_class)
        expect([svg.width, svg.height]).to eq([8, 8])
        expect(svg.content).to include("data:image/gif;base64,")
      end
    end
  end

  describe "::from_datauri" do
    let(:bytes) do
      Base64.decode64(
        "R0lGODdhCAAIAIEAAP8AAAAA////AAAAACwAAAAACAAIAAAIIgABCAQQoGCAgQQNIjR4cCBDARAFDJg4IKJEihYpVoyoMSAAOw==",
      )
    end

    it "decodes an SVG data URI to Svg" do
      uri = File.read("spec/examples/svg2emf/img.svg.datauri").strip
      expect(described_class.from_datauri(uri)).to be_a(described_class)
    end

    it "wraps a GIF data URI in an Svg" do
      svg = described_class.from_datauri("data:image/gif;base64,#{Base64.strict_encode64(bytes)}")

      expect(svg).to be_a(described_class)
      expect([svg.width, svg.height]).to eq([8, 8])
      expect(svg.content).to include("data:image/gif;base64,")
    end

    it "wraps a PNG data URI in an Svg" do
      uri = "data:image/png;base64,#{Base64.strict_encode64(File.binread('spec/examples/png/rice_image1.png'))}"
      svg = described_class.from_datauri(uri)

      expect(svg).to be_a(described_class)
      expect([svg.width, svg.height]).to eq([400, 400])
    end
  end

  describe "::new" do
    context "incorrect data" do
      let(:command) { described_class.new("incorrect123svg") }

      it "raises parsing error" do
        expect { command }.to raise_error(Eikogram::Svg::ParsingError)
      end
    end
  end
end
