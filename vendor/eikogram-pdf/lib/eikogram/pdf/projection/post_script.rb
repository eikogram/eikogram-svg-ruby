# frozen_string_literal: true

module Eikogram
  module Pdf
    module Projection
      # Draw the top-level painting operators of an Eikogram::Postscript::Model::Program.
      # PostScript uses PDF points and an upward y axis. Without DSC bounds,
      # use the same Letter page as Document::Pages#add.
      class PostScript < Base
        Projection.require_optional("eikogram-postscript")
        autoload :FontMetrics, File.expand_path("post_script/font_metrics", __dir__)
        autoload :Operands, File.expand_path("post_script/operands", __dir__)
        autoload :Path, File.expand_path("post_script/path", __dir__)

        UnsupportedOperator = Data.define(:operator, :body_index)
        Literals = Eikogram::Postscript::Model::Literals
        private_constant :Literals, :FontMetrics, :Operands, :Path

        attr_reader :warnings

        def initialize(program)
          header = program.header
          box = header.bounding_box || header.hires_bounding_box || [0, 0, 612, 792]
          super(bbox: box, scale: 1, y_down: false)
          document.fonts.extend(FontMetrics)
          @warnings = []
          @states = []
          @path = Path.new
          @font = [:Helvetica, 12]
          @operands = Operands.new
          program.body.each_with_index do |node, index|
            next if node.is_a?(Eikogram::Postscript::Model::Program::DSCMarker)

            if node.is_a?(Eikogram::Postscript::Model::Operator)
              project(node, index)
            else
              @operands.push(node)
            end
          end
          restore_state until @states.empty?
          warnings.freeze
        end

        private

        def project(op, index)
          return unsupported(op, index) if @page_finished

          resolved = @operands.resolve(op)
          return unsupported(op, index) unless resolved
          return if resolved == :consumed

          draw(resolved, index)
        end

        def draw(op, index)
          if %w[translate scale concat].include?(op.visit_name)
            return transform(op, index)
          end

          flush_transform
          case op.visit_name
          when "newpath" then @path = Path.new
          when "moveto" then @path.move_to(op.x, op.y)
          when "lineto" then @path.line_to(op.x, op.y)
          when "curveto" then @path.curve_to(*op.operand_values)
          when "rmoveto" then @path.move_to(*@path.relative(op.dx, op.dy))
          when "rlineto" then @path.line_to(*@path.relative(op.dx, op.dy))
          when "rcurveto" then @path.curve_to(*@path.relative(*op.operand_values))
          when "arc", "arcn" then @path.arc(op)
          when "closepath" then @path.close
          when "fill", "eofill", "stroke", "clip", "eoclip" then paint(op.keyword)
          when "rectfill", "rectstroke", "rectclip" then rectangle(op, index)
          when "gsave" then save_state
          when "grestore" then @states.empty? ? unsupported(op, index) : restore_state
          when "setrgbcolor" then color(:rgb, op.red, op.green, op.blue)
          when "setcmykcolor" then color(:cmyk, op.cyan, op.magenta, op.yellow, op.key)
          when "setgray" then color(:gray, op.gray)
          when "setlinewidth" then canvas.line_width = op.width
          when "setlinecap" then canvas.line_cap = op.cap_code
          when "setlinejoin" then canvas.line_join = op.join_code
          when "setmiterlimit" then canvas.miter_limit = op.limit
          when "setdash" then dash(op, index)
          when "findfont", "scalefont", "setfont" then select_font(op, index)
          when "show" then show(op, index)
          when "showpage" then @page_finished = true
          else
            @operands.invalidate(op)
            unsupported(op, index)
          end
        end

        # Compose in PostScript order and emit one PDF cm before the next
        # drawing or graphics-state operator. PDF q/Q then scope the CTM.
        def transform(operator, index)
          matrix = case operator.visit_name
                   when "translate" then Model::Matrix.translate(operator.tx, operator.ty)
                   when "scale" then Model::Matrix.scale(operator.sx, operator.sy)
                   when "concat"
                     array = operator.matrix
                     unless array.is_a?(Literals::ArrayLiteral) && array.length == 6 && array.all?(Literals::Number)
                       return unsupported(operator, index)
                     end

                     Model::Matrix.new(*array.map(&:value))
                   end
          @pending = @pending ? @pending * matrix : matrix
        end

        def flush_transform
          return unless @pending

          unless @pending.identity?
            @path.rebase(@pending)
            canvas.concat(*@pending.to_a)
          end
          @pending = nil
        end

        def unsupported(op, index)
          warnings << UnsupportedOperator.new(operator: op.keyword.dup.freeze, body_index: index)
        end

        def save_state
          @states << [@path.dup, @font]
          canvas.save_graphics_state
        end

        def restore_state
          @path, @font = @states.pop
          canvas.emit_op(Content::Operator::RestoreGraphicsState)
        end

        def color(family, *components)
          value = [family, *components.map { |c| c.clamp(0, 1) }]
          canvas.fill_color(value)
          canvas.stroke_color(value)
        end

        def dash(op, index)
          pattern = op.pattern
          unless pattern.is_a?(Literals::ArrayLiteral) && pattern.all?(Literals::Number)
            return unsupported(op, index)
          end

          canvas.dash_pattern = [pattern.map(&:value), op.offset]
        end

        def paint(keyword)
          @path.draw(canvas)
          case keyword
          when "clip" then return canvas.clip
          when "eoclip" then return canvas.clip_even_odd
          when "stroke" then canvas.stroke
          when "fill" then canvas.fill
          when "eofill" then canvas.fill(rule: :even_odd)
          end
          @path = Path.new
        end

        def rectangle(op, index)
          return unsupported(op, index) unless op.numeric_form? && !op.matrix

          canvas.rectangle(op.x, op.y, op.width, op.height)
          case op.keyword
          when "rectfill" then canvas.fill
          when "rectstroke" then canvas.stroke
          when "rectclip"
            canvas.clip
            @path = Path.new
          end
        end

        # The parser represents the results of findfont and scalefont as
        # computed operands. Keep those results until setfont consumes them.
        def select_font(op, index)
          case op.keyword
          when "findfont"
            name = op.name.to_s
            unless Document::Fonts::STANDARDS.include?(name)
              unsupported(op, index)
              name = "Helvetica"
            end
            @operands.push_font(name.to_sym, 1)
          when "scalefont"
            return unsupported(op, index) unless op.font.is_a?(Array)

            name, scale = op.font
            @operands.push_font(name, scale * op.size)
          when "setfont"
            return unsupported(op, index) unless op.font.is_a?(Array)

            @font = op.font
          end
        end

        def show(op, index)
          unless op.text.is_a?(Literals::StringLiteral) || op.text.is_a?(Literals::HexLiteral)
            return unsupported(op, index)
          end

          name, size = @font
          font = document.fonts.add(name)
          text = encoded_text(op.text.bytes, font)
          return unsupported(op, index) unless text

          canvas.text(text, at: @path.point, font: font, size: size)
          width = document.fonts.measure_text(text, font: font, size: size)
          @path.move_to(*@path.relative(width, 0))
        end

        # Both Canvas and the width lookup need the destination font's
        # bytes. Fonts with their own encoding keep the original codes.
        def encoded_text(bytes, font)
          encoding = document.fonts.encoding_for(font)
          return bytes unless encoding

          source = FontMetrics::STANDARD_ENCODING
          destination = Font::Encoding.reverse_table_for(encoding)
          bytes.each_byte.with_object("".b) do |code, text|
            byte = destination[source[code]]
            return unless byte

            text << byte
          end
        end
      end
    end
  end
end
