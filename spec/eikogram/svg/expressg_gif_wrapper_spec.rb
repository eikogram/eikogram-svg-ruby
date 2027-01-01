# frozen_string_literal: true

require "spec_helper"

# Legacy Illustrator-exported EXPRESS-G wrappers embed the diagram as a
# base64 GIF data URI and draw the clickable hotspots as <a> links around
# polygons. Rasterizing them exercises the GIF data-URI model, the raster
# embedding of GIF in an SVG wrapper, and the link-safe rendering boundary.
RSpec.describe "EXPRESS-G GIF data-URI wrappers" do # rubocop:disable RSpec/DescribeClass
  include PngPixels

  let(:wrapper_path) { "spec/examples/svg/expressg_gif_wrapper.svg" }
  let(:minimal_path) { "spec/examples/svg/expressg_gif_minimal.svg" }

  describe "the iso-10303-shaped wrapper fixture" do
    let(:svg) { Eikogram::Svg::Svg.from_path(wrapper_path) }

    it "parses at the wrapper dimensions with the embedded GIF" do
      expect([svg.width, svg.height]).to eq([552, 1040])
      expect(svg.content).to include("data:image/gif;base64,")
      expect(svg.content).to include("<polygon")
    end

    it "is recognised as a GIF model through the data URI" do
      image = Leptris::XML.parse(svg.content)
        .at_xpath("//*[local-name()='image']")
      gif = Eikogram::Svg::Datauri.new(image["href"]).to_vector

      expect(gif).to be_a(Eikogram::Svg::Gif)
      expect([gif.width, gif.height]).to eq([552, 1040])
    end

    it "renders a deterministic, non-blank PNG with the embedded GIF pixels" do
      png = svg.to_png
      again = Eikogram::Svg::Svg.from_path(wrapper_path).to_png
      image = PngPixels.decode(png.content)

      expect([png.width, png.height]).to eq([552, 1040])
      expect(png.warnings).to eq([])
      expect(again.content).to eq(png.content)
      expect(PngPixels.non_transparent_pixels(image)).to be_positive
      # The four GIF quadrants: red, blue, yellow, black.
      expect(PngPixels.pixel(image, 10, 10)).to eq([255, 0, 0, 255])
      expect(PngPixels.pixel(image, 400, 100)).to eq([0, 0, 255, 255])
      expect(PngPixels.pixel(image, 100, 900)).to eq([255, 255, 0, 255])
      expect(PngPixels.pixel(image, 400, 900)).to eq([0, 0, 0, 255])
      # The visible hotspot polygon over the top-right quadrant.
      expect(PngPixels.pixel(image, 520, 30)).to eq([0, 255, 0, 255])
    end

    it "declares the embedded image and hotspot links as PDF losses" do
      pdf = svg.to_pdf

      expect(pdf.losses.map(&:construct)).to eq(["<image>", "<a>", "<a>"])
    end
  end

  describe "the minimal hand-written wrapper fixture" do
    let(:svg) { Eikogram::Svg::Svg.from_path(minimal_path) }

    it "renders the GIF quadrants at the wrapper dimensions deterministically" do
      png = svg.to_png
      image = PngPixels.decode(png.content)

      expect([png.width, png.height]).to eq([8, 8])
      expect(Eikogram::Svg::Svg.from_path(minimal_path).to_png.content).to eq(png.content)
      expect(PngPixels.pixel(image, 1, 1)).to eq([255, 0, 0, 255])
      expect(PngPixels.pixel(image, 6, 1)).to eq([0, 0, 255, 255])
      expect(PngPixels.pixel(image, 1, 6)).to eq([255, 255, 0, 255])
      expect(PngPixels.pixel(image, 6, 6)).to eq([0, 0, 0, 255])
    end

    it "declares the embedded image and hotspot link as PDF losses" do
      expect(svg.to_pdf.losses.map(&:construct)).to eq(["<image>", "<a>"])
    end
  end

  describe "existing EXPRESS-G fixtures" do
    it "renders the hotspot fixture with its relative anchor link" do
      png = Eikogram::Svg::Svg.from_path("spec/examples/svg/hotspot.svg").to_png
      image = PngPixels.decode(png.content)

      expect([png.width, png.height]).to eq([200, 100])
      expect(PngPixels.non_transparent_pixels(image)).to be_positive
    end

    %w[action_schemaexpg1.svg action_schemaexpg2.svg].each do |name|
      it "renders the legacy Illustrator wrapper #{name} with mn:// hotspot links" do
        png = Eikogram::Svg::Svg.from_path("spec/examples/svg/#{name}").to_png
        image = PngPixels.decode(png.content)

        expect([png.width, png.height]).to eq([595, 842])
        expect(PngPixels.non_transparent_pixels(image)).to be_positive
      end
    end
  end

  describe "the renderer reference policy" do
    it "still refuses an external image resource" do
      svg = Eikogram::Svg::Svg.from_content(
        %(<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8">) +
          %(<image href="https://example.test/a.png" width="8" height="8"/></svg>),
      )

      expect { svg.to_png }
        .to raise_error(Eikogram::Svg::ForbiddenExternalReferenceError, /network at image@href/)
    end
  end
end
