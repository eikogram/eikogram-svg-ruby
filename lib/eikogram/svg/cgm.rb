# frozen_string_literal: true

require "eikogram-cgm"
require "eikogram/pdf"

module Eikogram
  module Svg
    class Cgm < Vector
      def self.default_extension
        "cgm"
      end

      def self.mimetype
        "image/cgm"
      end

      def to_pdf
        model = if content.start_with?("\x00")
                  Eikogram::Cgm.parse(content)
                else
                  Eikogram::Cgm.parse_cleartext(content)
                end
        raise ParsingError, model.errors.first.message unless model.valid?

        Pdf.from_projection(Eikogram::Pdf::Projection::Cgm.new(model)) do |losses, element|
          losses.record(element.name, nil, "unsupported CGM element at byte #{element.offset}")
        end
      rescue Eikogram::Cgm::Error, Eikogram::Pdf::ValidationError => e
        raise ParsingError, e.message
      end
    end
  end
end
