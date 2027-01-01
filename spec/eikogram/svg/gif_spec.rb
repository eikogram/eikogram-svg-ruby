# frozen_string_literal: true

require "spec_helper"
require "base64"

RSpec.describe Eikogram::Svg::Gif do
  # An 8x8 GIF87a with four quadrants: red, blue, yellow, black.
  let(:bytes) do
    Base64.decode64(
      "R0lGODdhCAAIAIEAAP8AAAAA////AAAAACwAAAAACAAIAAAIIgABCAQQoGCAgQQNIjR4cCBDARAFDJg4IKJEihYpVoyoMSAAOw==",
    )
  end
  let(:gif) { described_class.from_content(bytes) }

  it "exposes binary GIF bytes, dimensions and metadata" do
    expect(gif.content).to eq(bytes)
    expect(gif.content.encoding).to eq(Encoding::BINARY)
    expect([gif.width, gif.height]).to eq([8, 8])
    expect(gif.mime).to eq("image/gif")
    expect(described_class.mimetype).to eq("image/gif")
    expect(described_class.default_extension).to eq("gif")
    expect(gif.size).to eq(bytes.bytesize)
  end

  it "embeds the original bytes in one image at the original dimensions" do
    svg = gif.to_svg
    root = Leptris::XML.parse(svg.content).root
    images = root.xpath("svg:image", "svg" => Eikogram::Svg::Svg::SVG_NS)

    expect(svg).to be_a(Eikogram::Svg::Svg)
    expect([root["width"], root["height"]]).to eq(%w[8 8])
    expect(root["viewBox"]).to eq("0 0 8 8")
    expect(images.size).to eq(1)
    expect([images.first["width"], images.first["height"]]).to eq(%w[8 8])
    uri = images.first["xlink:href"]
    expect(uri).to start_with("data:image/gif;base64,")
    expect(Base64.strict_decode64(uri.split(",", 2).last)).to eq(bytes)
  end

  it "produces deterministic SVG from content and paths" do
    Dir.mktmpdir do |dir|
      path = File.join(dir, "image.gif")
      File.binwrite(path, bytes)
      expected = gif.to_svg.content

      expect(described_class.from_content(bytes).to_svg.content).to eq(expected)
      expect(described_class.from_path(path).to_svg.content).to eq(expected)
    end
  end

  it "accepts GIF87a and GIF89a signatures" do
    gif89 = bytes.dup
    gif89[4] = "9"
    expect(described_class.structure_error(bytes)).to be_nil
    expect(described_class.structure_error(gif89)).to be_nil
  end

  it "walks GIF89a extension blocks" do
    with_extension = bytes.dup
    with_extension[4] = "9"
    # Replace the trailer with a graphic control extension, then the trailer.
    with_extension.setbyte(with_extension.bytesize - 1, 0x21)
    with_extension << "\xF9\x04\x00\x00\x00\x00\x00\x3B".b

    expect(described_class.structure_error(with_extension)).to be_nil
  end

  { "garbage" => "garbage", "empty content" => "" }.each do |label, input|
    context "with #{label}" do
      it "raises a GIF parsing error" do
        expect { described_class.from_content(input) }
          .to raise_error(Eikogram::Svg::ParsingError, /Could not read GIF dimensions/)
      end
    end
  end

  it "raises a GIF parsing error for a truncated payload" do
    truncated = bytes.byteslice(0, bytes.bytesize - 3)

    expect(described_class.structure_error(truncated)).to eq("truncated GIF")
    expect { described_class.from_content(truncated) }
      .to raise_error(Eikogram::Svg::ParsingError, /truncated GIF/)
  end

  it "reports a truncated global colour table" do
    header = "GIF89a".b + [8, 8, 0x81, 0, 0].pack("vvCCC")

    expect(described_class.structure_error(header)).to eq("truncated GIF color table")
  end

  it "reports a malformed block introducer" do
    malformed = bytes.dup
    malformed.setbyte(malformed.bytesize - 1, 0x7E)

    expect(described_class.structure_error(malformed)).to eq("malformed GIF block")
  end

  it "reports zero dimensions" do
    zero = ["GIF89a".bytes, [0, 0, 0, 0, 0, 0, 0], [0x3B]].flatten.pack("C*")

    expect(described_class.structure_error(zero)).to eq("GIF has zero width or height")
  end
end
