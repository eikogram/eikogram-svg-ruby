require "spec_helper"
require "base64"

RSpec.describe Eikogram::Svg::Datauri do
  describe "::from_vector" do
    describe "svg" do
      let(:input) { "spec/examples/svg2emf/img.svg" }
      let(:vector) { Eikogram::Svg::Svg.from_path(input) }

      it "returns datauri content" do
        expect(described_class.from_vector(vector).content)
          .to eq File.read("#{input}.datauri")
      end
    end
  end

  describe "#to_vector" do
    context "incorrect data" do
      let(:not_a_datauri) { "123abc" }

      it "raises conversion error" do
        expect { described_class.new(not_a_datauri).to_vector }
          .to raise_error(Eikogram::Svg::ConversionError)
      end
    end

    context "svg" do
      let(:input)     { "spec/examples/svg2emf/img.svg.datauri" }
      let(:reference) { "spec/examples/svg2emf/img.svg" }

      it "returns svg content" do
        expect(described_class.from_path(input).to_vector.content)
          .to be_xml_equivalent_to File.read(reference)
      end

      it "returns Svg class" do
        expect(described_class.from_path(input).to_vector)
          .to be_a(Eikogram::Svg::Svg)
      end
    end

    context "gif" do
      let(:bytes) do
        Base64.decode64(
          "R0lGODdhCAAIAIEAAP8AAAAA////AAAAACwAAAAACAAIAAAIIgABCAQQoGCAgQQNIjR4cCBDARAFDJg4IKJEihYpVoyoMSAAOw==",
        )
      end
      let(:uri) { "data:image/gif;base64,#{Base64.strict_encode64(bytes)}" }

      it "returns a Gif model with the decoded bytes and dimensions" do
        vector = described_class.new(uri).to_vector

        expect(vector).to be_a(Eikogram::Svg::Gif)
        expect(vector.content).to eq(bytes)
        expect([vector.width, vector.height]).to eq([8, 8])
        expect(described_class.new(uri).mime).to eq("image/gif")
        expect(described_class.new(uri).height).to eq(8)
        expect(described_class.new(uri).width).to eq(8)
      end

      it "round-trips through from_vector" do
        gif = described_class.new(uri).to_vector
        expect(described_class.from_vector(gif).content).to eq(uri)
      end

      it "raises a parsing error for a truncated GIF" do
        truncated = bytes.byteslice(0, bytes.bytesize - 3)
        bad_uri = "data:image/gif;base64,#{Base64.strict_encode64(truncated)}"

        expect { described_class.new(bad_uri).to_vector }
          .to raise_error(Eikogram::Svg::ParsingError, /truncated GIF/)
        expect { described_class.new(bad_uri).height }
          .to raise_error(Eikogram::Svg::ParsingError, /truncated GIF/)
      end
    end

    context "png" do
      let(:uri) do
        "data:image/png;base64,#{Base64.strict_encode64(File.binread('spec/examples/png/rice_image1.png'))}"
      end

      it "returns a Png model with the decoded dimensions" do
        vector = described_class.new(uri).to_vector

        expect(vector).to be_a(Eikogram::Svg::Png)
        expect([vector.width, vector.height]).to eq([400, 400])
        expect(described_class.new(uri).mime).to eq("image/png")
      end
    end

    context "unsupported media type" do
      it "raises a conversion error naming the media type" do
        expect { described_class.new("data:image/webp;base64,AAAA").to_vector }
          .to raise_error(Eikogram::Svg::ConversionError, "Could not detect image type 'image/webp'.")
      end
    end
  end

  describe "#mime" do
    context "incorrect data" do
      let(:not_a_datauri) { "123abc" }

      it "raises conversion error" do
        expect { described_class.new(not_a_datauri).mime }
          .to raise_error(Eikogram::Svg::ConversionError)
      end
    end

    context "svg" do
      let(:input) { "spec/examples/svg2emf/img.svg.datauri" }

      it "returns svg" do
        expect(described_class.from_path(input).mime).to eq "image/svg+xml"
      end
    end
  end

  describe "dimensions (#height / #width)" do
    context "incorrect data" do
      let(:not_a_datauri) { "123abc" }

      it "raises conversion error" do
        expect { described_class.new(not_a_datauri).height }
          .to raise_error(Eikogram::Svg::ConversionError)

        expect { described_class.new(not_a_datauri).width }
          .to raise_error(Eikogram::Svg::ConversionError)
      end
    end

    context "svg" do
      let(:input) { "spec/examples/svg2emf/img.svg.datauri" }

      it "returns height and width" do
        expect(described_class.from_path(input).height).to eq 100
        expect(described_class.from_path(input).width).to eq 100
      end
    end
  end

  describe "round-trip integrity" do
    context "svg" do
      let(:input_path) { "spec/examples/svg2emf/img.svg" }

      it "preserves SVG content through Data URI round-trip" do
        original = Eikogram::Svg::Svg.from_path(input_path)
        datauri1 = described_class.from_vector(original)
        restored = datauri1.to_vector
        datauri2 = described_class.from_vector(restored)

        expect(datauri2.content).to eq datauri1.content
      end
    end
  end
end
