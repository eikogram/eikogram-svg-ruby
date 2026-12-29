# frozen_string_literal: true

require "eikogram/emf/text/ansi"

module Eikogram
  module Pdf
    module Projection
      class Emf
        # Standard PDF fonts keep output independent of local font discovery.
        module Text
          GM_COMPATIBLE = 1
          ETO_OPAQUE = 0x2
          ETO_CLIPPED = 0x4
          ETO_GLYPH_INDEX = 0x10
          ETO_NO_RECT = 0x100
          ETO_PDY = 0x2000

          private

          def font_for(font)
            font = font.log_font unless font.is_a?(Eikogram::Emf::Emr::Binary::LogFont)
            size = font.height.to_i.abs
            DeviceContext::Font.new(standard_font_name(font), size.zero? ? 12 : size, font.char_set.to_i)
          end

          def standard_font_name(font)
            # Keep unsupported fonts selectable so only the drawing record warns.
            return if font.char_set == Eikogram::Emf::Text::Ansi::SYMBOL_CHARSET
            return unless font.escapement.zero? && font.orientation.zero?

            style = +""
            style << "Bold" if font.weight >= 700
            style << "Oblique" unless font.italic.zero?
            style.empty? ? "Helvetica" : "Helvetica-#{style}".freeze
          end

          def decode_ansi(wire, dx)
            bytes = wire.string_bytes
            return unless bytes

            result = Eikogram::Emf::Text::Ansi.decode(bytes, @dc.font.charset)
            return unless result.diagnostics.empty?
            return [result.string, dx] unless dx && dx.size != result.string.length

            # ExtTextOutA supplies one distance per source byte. Combine
            # every byte of a multibyte character into one glyph advance.
            offset = 0
            advances = bytes.force_encoding(result.encoding).each_char.map do |char|
              advance = dx.slice(offset, char.bytesize).sum
              offset += char.bytesize
              advance
            end
            [result.string, advances]
          end

          # Font widths and PDF string operands both use WinAnsi byte indices.
          def win_ansi_run(wire, dx, options)
            return if @building || options.anybits?(ETO_GLYPH_INDEX | ETO_PDY)
            return if options.anybits?(ETO_NO_RECT) && options.anybits?(ETO_OPAQUE | ETO_CLIPPED)
            return ["".b, nil] if wire.n_chars.zero?
            return unless @dc.font.name

            if wire.is_a?(Records::ExtTextOutW)
              text = wire.text
            else
              text, dx = decode_ansi(wire, dx)
            end
            return unless text
            return unless text.each_codepoint.all? { |cp| Font::Encoding::WinAnsiEncoding.encodable?(cp) }

            [Font::Encoding::WinAnsiEncoding.encode(text), dx]
          end

          def draw_text(wire)
            options = wire.f_options.to_i
            transform = @dc.transform
            # GM_COMPATIBLE maps the anchor but keeps the text axes facing
            # right and down, including the offsets used for alignment.
            compatible = wire.i_graphics_mode == GM_COMPATIBLE
            x_dir = compatible && transform.a.negative? ? -1 : 1
            y_dir = compatible && transform.d.negative? ? -1 : 1
            # The reader exposes signed logical distances as unsigned DWORDs.
            dx = wire.dx&.map { |n| n >= 0x80000000 ? n - 0x100000000 : n }
            bytes, advances = win_ansi_run(wire, dx, options)
            unless bytes
              advance_skipped_run(dx, options, x_dir, y_dir) if dx && @dc.align.odd?
              return
            end
            return true if bytes.empty? && options.nobits?(ETO_OPAQUE)

            canvas.save_graphics_state do
              canvas.concat(*transform.to_a) unless transform.identity?
              text_rectangle(wire.rcl, options) if options.anybits?(ETO_OPAQUE | ETO_CLIPPED)
              show_text(bytes, wire.ptl_reference, advances, x_dir, y_dir) unless bytes.empty?
            end
          end

          def advance_skipped_run(dx, options, x_dir, y_dir)
            return update_text_position(dx.sum * x_dir) if options.nobits?(ETO_PDY)

            horizontal = vertical = 0
            dx.each_slice(2) do |x, y|
              horizontal += x
              vertical += y
            end
            update_text_position(horizontal * x_dir, vertical * y_dir)
          end

          def text_rectangle(rect, options)
            box = [rect.left.to_i, rect.top.to_i, rect.right - rect.left, rect.bottom - rect.top]
            canvas.fill_color(@dc.background).rectangle(*box).fill if options.anybits?(ETO_OPAQUE)
            canvas.rectangle(*box).clip if options.anybits?(ETO_CLIPPED)
          end

          def show_text(bytes, reference, dx, x_dir, y_dir)
            resource = document.fonts.add(@dc.font.name)
            size = @dc.font.size
            advance = dx&.sum || document.fonts.measure_text(bytes, font: resource, size: size)
            x, y = text_origin(reference, advance * x_dir, resource, size * y_dir)
            # Counter the page reflection as well as any compatible-mode axis flips.
            canvas.concat(x_dir, 0, 0, -y_dir, x, y)
            canvas.fill_color(@dc.text_color)
            return canvas.text(bytes, at: [0, 0], font: resource, size: size) unless dx

            offset = 0
            bytes.each_char.with_index do |char, i|
              canvas.text(char, at: [offset, 0], font: resource, size: size)
              offset += dx[i]
            end
          end

          def text_origin(reference, advance, resource, height)
            align = @dc.align
            x, y = align.odd? ? @dc.position : [reference.x.to_i, reference.y.to_i]
            update_text_position(advance)
            case align & 6
            when 2 then x -= advance
            when 6 then x -= advance / 2.0
            end
            metrics = document.fonts.metrics_for(resource) || {}
            case align & 24
            when 0 then y += metrics.fetch(:ascent, 800) * height / 1000.0
            when 8 then y += metrics.fetch(:descent, -200) * height / 1000.0
            end
            [x, y]
          end

          # TA_UPDATECP moves to the opposite edge of the run. Centered
          # text leaves the anchor unchanged, as does the vertical alignment.
          def update_text_position(advance, vertical = 0)
            return unless @dc.align.odd?

            x, y = @dc.position
            case @dc.align & 6
            when 0 then @dc.position = [x + advance, y + vertical]
            when 2 then @dc.position = [x - advance, y - vertical]
            end
          end
        end
      end
    end
  end
end
