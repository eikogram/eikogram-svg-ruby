# frozen_string_literal: true

module Eikogram
  module Pdf
    module Projection
      class Cgm
        # CGM keeps separate pens for lines and area edges. Resolve colour
        # indices at paint time, since a later table can redefine an entry.
        class Attributes
          Pen = Struct.new(:type, :width, :colour)
          DASHES = Ractor.make_shareable({
            1 => [], 2 => [6, 3], 3 => [1, 3], 4 => [6, 3, 1, 3], 5 => [6, 3, 1, 3, 1, 3]
          })
          private_constant :Pen, :DASHES

          def initialize(canvas, state, fonts, box:, scale:)
            @canvas = canvas
            @state = state
            @fonts = fonts
            width = (box[2] - box[0]).abs
            height = (box[3] - box[1]).abs
            # Canvas widths are in VDC units. The PDF device's nominal pen
            # is one point, independent of the page's VDC-to-point scale.
            @width_units = {
              absolute: 1, scaled: 1.0 / scale, fractional: width,
              millimetre: 72.0 / 25.4 / scale
            }
            @table = { 0 => [:rgb, 1, 1, 1] }
            @line = Pen.new(1, @width_units[:scaled], 1)
            @edge = Pen.new(1, @width_units[:scaled], 1)
            @interior = :hollow
            @fill = @text = 1
            @height = [width, height].max / 100.0
            @font = "Helvetica"
          end

          def update_table(colours)
            colours.each { |index, components| @table[index] = rgb(components) }
          end

          def set(element)
            params = element.parameters
            case element.name
            when "LINE TYPE", "EDGE TYPE"
              return yield unless DASHES.key?(params.value)

              pen(element).type = params.value
            when "LINE WIDTH", "EDGE WIDTH"
              unit = @width_units[params.mode]
              return yield unless unit

              pen(element).width = params.value.to_f * unit
            when "LINE COLOUR", "EDGE COLOUR"
              pen(element).colour = params.value
            when "EDGE VISIBILITY" then @edges = params.meaning == :on
            when "INTERIOR STYLE"
              return yield unless %i[hollow solid empty].include?(params.meaning)

              @interior = params.meaning
            when "FILL COLOUR" then @fill = params.value
            when "TEXT COLOUR" then @text = params.value
            when "CHARACTER HEIGHT" then @height = params.value.to_f
            when "TEXT FONT INDEX"
              font = @fonts[params.value - 1] if params.value.positive?
              return yield unless Document::Fonts::STANDARDS.include?(font)

              @font = font
            else yield
            end
          end

          def line
            stroke(@line)
            yield
            @canvas.stroke
          end

          def area
            return if @interior == :empty && !@edges

            stroke(@edge) if @edges
            @canvas.fill_color(colour(@fill)) if @interior == :solid
            if @interior == :hollow && !@edges
              @canvas.stroke_color(colour(@fill))
              @canvas.line_width = @width_units[:scaled]
            end
            yield
            if @interior != :solid
              @canvas.stroke
            elsif @edges
              @canvas.fill_stroke(rule: :even_odd)
            else
              @canvas.fill(rule: :even_odd)
            end
          end

          def text(params, position)
            @canvas.fill_color(colour(@text))
            font = @canvas.document.fonts.add(@font)
            @canvas.text(params.characters, at: position, font: font, size: @height)
          end

          private

          def pen(element)
            element.name.start_with?("LINE") ? @line : @edge
          end

          def stroke(pen)
            @canvas.stroke_color(colour(pen.colour))
            @canvas.line_width = pen.width
            @canvas.dash = DASHES.fetch(pen.type)
          end

          def colour(value)
            value.is_a?(Array) ? rgb(value) : @table.fetch(value, [:rgb, 0, 0, 0])
          end

          def rgb(components)
            maximum = (1 << @state.colour_bits) - 1
            [:rgb, *components.map { |channel| channel.fdiv(maximum) }]
          end
        end
      end
    end
  end
end
