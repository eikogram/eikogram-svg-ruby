# frozen_string_literal: true

module Eikogram
  module Pdf
    module Projection
      class Cgm
        # The CGM gem retains COLOUR TABLE and POLYBEZIER as raw parameters.
        # Use its numeric readers and the precisions in force at the element.
        module RawElements
          Decoder = Eikogram::Cgm::Binary::Decoder
          Cursor = Eikogram::Cgm::Binary::Cursor
          private_constant :Decoder, :Cursor

          module_function

          def colour_table(octets, state)
            cursor = Cursor.new(octets)
            index = cursor.read_unsigned(state.colour_index_bits)
            return unless index && !cursor.empty?

            colours = {}
            until cursor.empty?
              colour = Decoder.direct_colour_value(state, cursor)
              return unless colour

              colours[index] = colour.value
              index += 1
            end
            colours
          end

          def polybezier(octets, state)
            cursor = Cursor.new(octets)
            continuity = cursor.read_signed(state.index_bits)
            points = Decoder.point_list_value(cursor, state)&.points
            return unless points && points.size >= 4

            case continuity
            when 1 # Discontinuous curves each carry their own start point.
              points.each_slice(4) if (points.size % 4).zero?
            when 2 # Continuous curves share the previous endpoint.
              [points.first(4), *points.drop(4).each_slice(3)] if ((points.size - 1) % 3).zero?
            end
          end
        end
      end
    end
  end
end
