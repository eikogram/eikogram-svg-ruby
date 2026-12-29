# frozen_string_literal: true

require "eikogram-postscript"
require "eikogram/pdf"

module Eikogram
  module Svg
    class Ps < Vector
      def self.default_extension
        "ps"
      end

      def self.mimetype
        "application/postscript"
      end

      def to_pdf
        program = Eikogram::Postscript.parse(content)
        Pdf.from_projection(Eikogram::Pdf::Projection::PostScript.new(program)) do |losses, op|
          losses.record(op.operator, nil, "unsupported PostScript operator at body index #{op.body_index}")
        end
      rescue Eikogram::Postscript::Error => e
        raise ParsingError, e.message
      end
    end
  end
end
