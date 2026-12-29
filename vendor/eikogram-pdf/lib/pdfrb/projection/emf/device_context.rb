# frozen_string_literal: true

module Eikogram
  module Pdf
    module Projection
      class Emf
        # SaveDC copies selections and mapping state. The handle table itself
        # belongs to the metafile and survives RestoreDC.
        class DeviceContext
          PS_INSIDEFRAME = 6
          PS_USERSTYLE = 7
          PS_ALTERNATE = 8
          PS_GEOMETRIC = 0x10000
          Pen = Data.define(:color, :width, :style, :dash, :cosmetic)
          Brush = Data.define(:color)
          Font = Data.define(:name, :size, :charset)
          DASHES = Ractor.make_shareable([[], [3, 1], [1, 1], [3, 1, 1, 1], [3, 1, 1, 1, 1, 1]])

          attr_accessor :position, :rule, :align, :text_color, :background
          attr_reader :pen, :brush, :clips, :font

          def initialize
            @pen = Pen.new(0, 1, 0, [], true)
            @brush = Brush.new(1)
            @font = Font.new("Helvetica", 12, 0)
            @text_color = @align = 0
            @background = 1
            @rule = :even_odd
            @clips = []
            @position = @window = @viewport = [0, 0]
            @window_size = @viewport_size = [1, 1]
            @world = Model::Matrix.identity
          end

          def self.stock_objects
            objects = {}
            [1, 0.75, 0.5, 0.25, 0, nil].each_with_index { |color, i| objects[0x80000000 + i] = Brush.new(color) }
            [1, 0, nil].each_with_index { |color, i| objects[0x80000006 + i] = Pen.new(color, 1, 0, [], true) }
            fixed = [10, 11, 16]
            [10, 11, 12, 13, 14, 16, 17].each do |i|
              charset = i == 10 ? 255 : 0 # OEM_FIXED_FONT uses the OEM code page.
              name = fixed.include?(i) ? "Courier" : "Helvetica"
              objects[0x80000000 + i] = Font.new(name, 12, charset)
            end
            objects
          end

          def self.rgb(color)
            [:rgb, color.red / 255.0, color.green / 255.0, color.blue / 255.0]
          end

          def self.brush(wire)
            case wire.brush_style.to_i
            when 0 then Brush.new(rgb(wire.color))
            when 1 then Brush.new(nil)
            end
          end

          def self.pen(wire)
            style = wire.pen_style.to_i
            kind = style & 15
            return Pen.new(nil, 0, style, [], false) if kind == 5

            extended = wire.is_a?(Records::ExtCreatePen)
            return if extended && !wire.brush_style.zero?

            width = (extended ? wire.width : wire.width.x).to_i.abs
            # LOGPEN uses a zero width for a device pen. EXTLOGPEN
            # specifies the pen type explicitly in its style bits.
            cosmetic = extended ? style.nobits?(PS_GEOMETRIC) : width.zero?
            width = 1 if cosmetic
            dash = case kind
                   when PS_INSIDEFRAME then []
                   when PS_USERSTYLE then wire.style_entries.map(&:to_i) if extended
                   when PS_ALTERNATE then [1, 1] if extended && cosmetic
                   else
                     DASHES[kind]&.map { |n| n * [width, 1].max }
                   end
            Pen.new(rgb(wire.color), width, style, dash, cosmetic) if dash
          end

          def select(object)
            case object
            when Pen then @pen = object
            when Brush then @brush = object
            when Font then @font = object
            end
          end

          def apply_pen(canvas)
            canvas.stroke_color(pen.color)
            canvas.line_width = pen.width
            # A PDF dash pattern must contain a positive length. Each stroke
            # starts with the solid default in its own graphics state.
            canvas.dash = pen.dash if pen.dash.any?(&:positive?)
            # Butt caps keep the one-unit gaps in PS_ALTERNATE open.
            canvas.line_cap = (pen.style & 15) == PS_ALTERNATE ? 0 : [1, 2, 0].fetch((pen.style >> 8) & 15, 1)
            canvas.line_join = [1, 2, 0].fetch((pen.style >> 12) & 15, 1)
          end

          def map(wire)
            case wire
            when Records::SetWorldTransform then return modify(wire.xform, 4)
            when Records::ModifyWorldTransform then return modify(wire.xform, wire.modify_mode.to_i)
            when Records::SetWindowOrgEx then @window = [wire.origin.x.to_i, wire.origin.y.to_i]
            when Records::SetViewportOrgEx then @viewport = [wire.origin.x.to_i, wire.origin.y.to_i]
            when Records::SetMapMode
              return false unless [1, 7, 8].include?(wire.map_mode.to_i)

              @map_mode = wire.map_mode.to_i
            when Records::SetWindowExtEx, Records::SetViewportExtEx
              size = [wire.extent.cx.to_i, wire.extent.cy.to_i]
              return false if size.include?(0)

              if wire.is_a?(Records::SetWindowExtEx)
                @window_size = size
              else
                @viewport_size = size
              end
            else return false
            end
            true
          end

          def transform
            sx, sy = if [7, 8].include?(@map_mode)
                       @viewport_size.zip(@window_size).map { |v, w| v.fdiv(w) }
                     else
                       [1, 1]
                     end
            if @map_mode == 7
              magnitude = [sx.abs, sy.abs].min
              sx = sx.negative? ? -magnitude : magnitude
              sy = sy.negative? ? -magnitude : magnitude
            end
            Model::Matrix.new(sx, 0, 0, sy, @viewport[0] - (@window[0] * sx), @viewport[1] - (@window[1] * sy)) * @world
          end

          private

          # A saved DC can share completed paths, but intersections and
          # replacements must only change the current list.
          def initialize_copy(other)
            super
            @clips = other.clips.dup
          end

          def modify(xform, mode)
            matrix = Model::Matrix.new(xform.m11, xform.m12, xform.m21, xform.m22, xform.dx, xform.dy)
            # GDI multiplies row vectors. Model::Matrix uses column vectors.
            result = case mode
                     when 1 then Model::Matrix.identity
                     when 2 then @world * matrix
                     when 3 then matrix * @world
                     when 4 then matrix
                     end
            @world = result if result&.to_a&.all?(&:finite?)
          end
        end
      end
    end
  end
end
