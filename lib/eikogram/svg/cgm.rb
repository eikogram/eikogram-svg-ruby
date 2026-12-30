# frozen_string_literal: true

require "eikogram-cgm"
require "eikogram/pdf"

module Eikogram
  module Svg
    class Cgm < Vector
      # The 0.8.17 canvas draws circles as polygons. Use the projection's
      # cubic ellipse path with equal radii, retaining the CGM area paint.
      class Projection < Eikogram::Pdf::Projection::Cgm
        private

        def draw(element)
          return super unless element.name == "CIRCLE"

          circle = element.parameters
          centre = circle.centre
          axes = [centre.with(x: centre.x + circle.radius), centre.with(y: centre.y + circle.radius)]
          @attributes.area { ellipse(Eikogram::Cgm::Parameters::Ellipse.new(centre, axes)) }
        end
      end
      private_constant :Projection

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
        Pdf.from_projection(Projection, model) do |losses, element|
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
