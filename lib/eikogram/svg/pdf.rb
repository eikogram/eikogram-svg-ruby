# frozen_string_literal: true

module Eikogram
  module Svg
    class Pdf < Vector
      autoload :Renderer, "eikogram/svg/pdf/renderer"

      autoload :LossReport, "eikogram/svg/pdf/loss_report"

      attr_writer :losses

      def self.from_projection(adapter, model)
        projection = adapter.new(model)
        io = StringIO.new("".b)
        projection.document.write(io: io)
        pdf = from_content(io.string)
        projection.warnings.each { |warning| yield pdf.losses, warning }
        pdf
      rescue Eikogram::Pdf::ValidationError => e
        raise ParsingError, e.message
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
