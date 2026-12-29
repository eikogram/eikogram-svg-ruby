# frozen_string_literal: true

module Eikogram
  module Pdf
    module Projection
      class PostScript
        # Backport the upstream encoding and width fixes to this projection's
        # font registry only. The 0.8.16 StandardEncoding table is ASCII-only.
        module FontMetrics
          metrics = Font::AFMParser.from_file(DataDir.resolve("afm", "Helvetica.afm"))
          STANDARD_ENCODING = Array.new(256) do |code|
            Font::GlyphList[metrics.char_metrics.dig(code, :name)]&.ord
          end.freeze

          private

          # Called by Document::Fonts#add for both the PDF /Widths array
          # and the advances used to position consecutive show operations.
          def build_winansi_widths(parser)
            if parser.encoding_scheme == "FontSpecific"
              return Array.new(256) do |code|
                parser.char_metrics.dig(code, :width)&.to_i || Document::Fonts::DEFAULT_WIDTH
              end
            end

            # WinAnsi and the AFM's StandardEncoding differ at these two
            # ASCII positions. Extended codes already use glyph names.
            widths = super
            widths[0x27] = parser.width_for("quotesingle").to_i
            widths[0x60] = parser.width_for("grave").to_i
            widths
          end
        end
      end
    end
  end
end
