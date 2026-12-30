# frozen_string_literal: true

require "eikogram-emf"
require "eikogram/pdf"

module Eikogram
  module Svg
    class Emf < Vector
      def self.default_extension
        "emf"
      end

      def self.mimetype
        "image/emf"
      end

      def to_pdf
        model = Eikogram::Emf.parse(content)
        raise ParsingError, model.errors.first.message unless model.ok?

        Pdf.from_projection(Eikogram::Pdf::Projection::Emf, model) do |losses, record|
          losses.record("EMF record #{record.type_id}", nil, "unsupported record at byte #{record.offset}")
        end
      rescue Eikogram::Emf::Error => e
        raise ParsingError, e.message
      end
    end
  end
end
