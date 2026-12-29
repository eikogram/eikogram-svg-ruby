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

        validate_pictures!(model)
        Pdf.from_projection(:Cgm, model) do |losses, element|
          losses.record(element.name, nil, "unsupported CGM element at byte #{element.offset}")
        end
      rescue Eikogram::Cgm::Error => e
        raise ParsingError, e.message
      end

      private

      # Document#valid? checks individual elements. The projection also
      # needs a matching END PICTURE to determine each picture's extent.
      def validate_pictures!(model)
        start = nil
        model.each do |element|
          case element.name
          when "BEGIN PICTURE"
            break if start

            start = element.offset
          when "END PICTURE"
            raise ParsingError, "Unexpected ENDPIC at byte #{element.offset}" unless start

            start = nil
          when "END METAFILE" then break
          end
        end
        raise ParsingError, "Missing ENDPIC for picture at byte #{start}" if start
      end
    end
  end
end
