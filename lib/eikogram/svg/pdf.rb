# frozen_string_literal: true

module Eikogram
  module Svg
    class Pdf < Vector
      autoload :Renderer, "eikogram/svg/pdf/renderer"

      autoload :LossReport, "eikogram/svg/pdf/loss_report"

      attr_writer :losses

      def self.from_projection(adapter, model)
        unless defined?(Eikogram::Pdf::Projection)
          raise ConversionError, "This eikogram-pdf build lacks PDF projections. " \
                                 "Use the eikogram-pdf Gemfile entry in the README."
        end

        projection = Eikogram::Pdf::Projection.const_get(adapter, false).new(model)
        io = StringIO.new("".b)
        projection.document.write(io: io)
        pdf = from_content(io.string)
        projection.warnings.each { |warning| yield pdf.losses, warning }
        pdf
      end

      # The source constructs this PDF does not carry, see LossReport.
      def losses
        @losses ||= LossReport.new
      end

      def self.default_extension
        "pdf"
      end

      def self.mimetype
        "application/pdf"
      end
    end
  end
end
