# frozen_string_literal: true

require "spec_helper"
require "tempfile"

RSpec.describe Eikogram::Svg::Conform::XmlWellFormedness do
  let(:profile) { :base }
  let(:profile_obj) { Eikogram::Svg::Conform::Profiles.get(profile) }

  def svg(body)
    %(<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10">#{body}</svg>)
  end

  def sax_result(content)
    Eikogram::Svg::Conform::SaxDocument.from_content(content)
      .validate_with_profile(profile_obj)
  end

  def dom_validator
    Eikogram::Svg::Conform::Validator.new(mode: :dom)
  end

  def with_svg_file(content)
    Tempfile.create(["illegal-character", ".svg"]) do |file|
      file.binmode
      file.write(content)
      file.close
      yield file.path
    end
  end

  def expect_parse_error(result, pattern = /not well-formed XML/)
    expect(result).not_to be_valid
    expect(result.errors.map(&:requirement_id)).to eq(["parse_error"])
    expect(result.errors.first.message).to match(pattern)
  end

  describe "raw XML 1.0 illegal characters" do
    it "rejects every Char-production violation in text, attributes and CDATA" do
      illegal = (0x00..0x08).to_a + [0x0B, 0x0C] + (0x0E..0x1F).to_a + [0xFFFE, 0xFFFF]

      illegal.each do |codepoint|
        char = [codepoint].pack("U")
        contexts = {
          "text" => svg("<text>a#{char}b</text>"),
          "attribute" => svg(%(<rect id="a#{char}b" width="1" height="1"/>)),
          "CDATA" => svg("<style><![CDATA[a#{char}b]]></style>"),
        }
        contexts.each do |context, content|
          result = Eikogram::Svg.validate(content, profile: profile)
          expect_parse_error(result, /U\+#{format('%04X', codepoint)}/)
        rescue RSpec::Expectations::ExpectationNotMetError => e
          raise "#{format('U+%04X', codepoint)} in #{context}: #{e.message}"
        end
      end
    end

    [
      ["U+0001", "\u0001"],
      ["U+000B", "\u000B"],
      ["U+FFFE", "\uFFFE"],
      ["U+FFFF", "\uFFFF"],
    ].each do |label, char|
      it "rejects #{label} through validate, validate_file, SaxDocument and DOM mode" do
        content = svg("<text>a#{char}b</text>")
        pattern = /#{Regexp.escape(label)}/

        expect_parse_error(Eikogram::Svg.validate(content, profile: profile),
                           pattern)
        expect_parse_error(sax_result(content), pattern)

        with_svg_file(content) do |path|
          expect_parse_error(Eikogram::Svg.validate_file(path, profile: profile),
                             pattern)
          expect_parse_error(dom_validator.validate_file(path, profile: profile),
                             pattern)
        end

        expect do
          Eikogram::Svg::Conform::Document.from_content(content)
        end.to raise_error(Eikogram::Svg::Conform::ParseError, pattern)
      end
    end

    it "rejects illegal characters in comments, processing instructions and DTD literals" do
      [
        svg("<!-- a\u0001b -->"),
        %(<?pi a\u0001b?>#{svg('<text>x</text>')}),
        %(<!DOCTYPE svg [<!ENTITY a "x\u0001y">]>#{svg('<text>x</text>')}),
      ].each do |content|
        expect_parse_error(Eikogram::Svg.validate(content, profile: profile), /U\+0001/)
      end
    end
  end

  describe "numeric character references" do
    {
      "&#0;" => "U+0000",
      "&#1;" => "U+0001",
      "&#xB;" => "U+000B",
      "&#x1F;" => "U+001F",
      "&#xD800;" => "U+D800",
      "&#xDFFF;" => "U+DFFF",
      "&#xFFFE;" => "U+FFFE",
      "&#xFFFF;" => "U+FFFF",
      "&#x110000;" => "U+110000",
      "&#0000001;" => "U+0001",
    }.each do |reference, codepoint|
      it "rejects #{reference} in text and attribute values" do
        texts = [
          svg("<text>a#{reference}b</text>"),
          svg(%(<rect id="a#{reference}b" width="1" height="1"/>)),
        ]

        texts.each do |content|
          expect_parse_error(Eikogram::Svg.validate(content, profile: profile),
                             /#{Regexp.escape(codepoint)}/)
          expect_parse_error(sax_result(content), /#{Regexp.escape(codepoint)}/)

          with_svg_file(content) do |path|
            expect_parse_error(Eikogram::Svg.validate_file(path, profile: profile),
                               /#{Regexp.escape(codepoint)}/)
            expect_parse_error(dom_validator.validate_file(path, profile: profile),
                               /#{Regexp.escape(codepoint)}/)
          end

          expect do
            Eikogram::Svg::Conform::Document.from_content(content)
          end.to raise_error(Eikogram::Svg::Conform::ParseError,
                             /#{Regexp.escape(codepoint)}/)
        end
      end
    end

    it "rejects an out-of-range reference without converting an unbounded digit run" do
      content = svg("<text>&##{'9' * 500};</text>")

      expect_parse_error(Eikogram::Svg.validate(content, profile: profile),
                         /illegal XML 1.0 character reference/)
    end

    it "accepts legal numeric references and reference text in CDATA, comments and PIs" do
      [
        svg("<text>&#9;&#10;&#13;&#x20;&#x20AC;&#x10FFFF;&#0000169;</text>"),
        svg("<style><![CDATA[&#1; &#xFFFE;]]></style>"),
        svg("<!-- &#1; &#xFFFE; -->"),
        %(<?pi &#1;?>#{svg('<text>x</text>')}),
      ].each do |content|
        expect(Eikogram::Svg.validate(content, profile: profile)).to be_valid
      end
    end
  end

  describe "invalid encodings" do
    it "rejects invalid UTF-8 bytes through every entry point" do
      content = "<svg xmlns=\"http://www.w3.org/2000/svg\" " \
                "viewBox=\"0 0 10 10\"><text>caf\xE9</text></svg>".b

      expect_parse_error(
        Eikogram::Svg.validate(content.dup.force_encoding(Encoding::UTF_8),
                               profile: profile),
        /invalid byte sequence in UTF-8/,
      )
      expect_parse_error(sax_result(content), /invalid UTF-8 encoding/)

      with_svg_file(content) do |path|
        expect_parse_error(Eikogram::Svg.validate_file(path, profile: profile),
                           /UTF-8/)
        expect_parse_error(dom_validator.validate_file(path, profile: profile),
                           /UTF-8/)
      end

      expect do
        Eikogram::Svg::Conform::Document.from_content(content)
      end.to raise_error(Eikogram::Svg::Conform::ParseError, /UTF-8/)
    end

    it "rejects an unknown encoding declaration" do
      content = %(<?xml version="1.0" encoding="no-such-encoding"?>#{svg('<text>x</text>')})

      expect_parse_error(Eikogram::Svg.validate(content, profile: profile),
                         /unsupported XML encoding/)
      expect_parse_error(sax_result(content), /unsupported XML encoding/)

      with_svg_file(content) do |path|
        expect_parse_error(Eikogram::Svg.validate_file(path, profile: profile),
                           /unsupported XML encoding/)
        expect_parse_error(dom_validator.validate_file(path, profile: profile),
                           /unsupported XML encoding/)
      end

      expect do
        Eikogram::Svg::Conform::Document.from_content(content)
      end.to raise_error(Eikogram::Svg::Conform::ParseError, /unsupported XML encoding/)
    end

    it "still accepts valid binary XML with a declared ISO-8859-1 encoding" do
      content = "<?xml version=\"1.0\" encoding=\"ISO-8859-1\"?>" \
                "<svg xmlns=\"http://www.w3.org/2000/svg\" " \
                "viewBox=\"0 0 10 10\"><text>caf\xE9</text></svg>".b

      expect(Eikogram::Svg.validate(content, profile: profile)).to be_valid
      expect(sax_result(content)).to be_valid
    end
  end

  describe "valid Unicode and legal whitespace" do
    let(:content) do
      svg("<text>café 漢字 😀\t\n\r</text>")
    end

    it "validates through validate, validate_file, SaxDocument and DOM mode" do
      expect(Eikogram::Svg.validate(content, profile: profile)).to be_valid
      expect(sax_result(content)).to be_valid

      with_svg_file(content) do |path|
        expect(Eikogram::Svg.validate_file(path, profile: profile)).to be_valid
        expect(dom_validator.validate_file(path, profile: profile)).to be_valid
      end

      document = Eikogram::Svg::Conform::Document.from_content(content)
      expect(document.root.text).to include("é", "漢字", "😀")
    end

    it "accepts escaped legal characters" do
      escaped = svg("<text>&#233; &amp; &lt; &gt; &#9; &#10; &#13;</text>")

      expect(Eikogram::Svg.validate(escaped, profile: profile)).to be_valid
      expect(sax_result(escaped)).to be_valid
    end
  end
end
