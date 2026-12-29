# frozen_string_literal: true

module Eikogram
  module Pdf
    module Projection
      # Draw a parsed Eikogram::Emf::Model::Metafile in device coordinates.
      # One device unit is one point unless the caller supplies a scale.
      class Emf < Base
        Projection.require_optional("eikogram-emf")

        autoload :DeviceContext, File.expand_path("emf/device_context", __dir__)
        autoload :Path, File.expand_path("emf/path", __dir__)
        autoload :Text, File.expand_path("emf/text", __dir__)
        include Text

        Records = Eikogram::Emf::Emr::Binary::Records
        UnsupportedRecord = Data.define(:type_id, :offset)
        RGN_AND = 1
        RGN_COPY = 5
        attr_reader :warnings

        def initialize(model, scale: 1)
          @bounds = model.header.bounds
          super(bbox: [@bounds.left, @bounds.top, @bounds.right, @bounds.bottom], scale: scale)
          @warnings = []
          @dc = DeviceContext.new
          @saved = []
          @pdf_saves = 0
          @objects = DeviceContext.stock_objects
          model.records.each do |record|
            next if project(record.wire)

            @warnings << UnsupportedRecord.new(record.type_id.to_i, record.offset)
          end
          unwind
          @warnings.freeze
        end

        private

        # Return false or nil for a record we cannot project.
        def project(wire)
          case wire
          when Records::Eof then true
          when Records::SaveDc
            @saved << @dc.dup
            @pdf_saves += 1
            canvas.save_graphics_state
          when Records::RestoreDc then restore(wire.saved_dc.to_i)
          when Records::CreatePen, Records::ExtCreatePen
            @objects[wire.ih_pen.to_i] = DeviceContext.pen(wire)
          when Records::CreateBrushIndirect
            @objects[wire.ih_brush.to_i] = DeviceContext.brush(wire)
          when Records::CreateFontIndirectW
            @objects[wire.ih_object.to_i] = font_for(wire.elw)
          when Records::SelectObject then @dc.select(@objects[wire.ih_object.to_i])
          when Records::DeleteObject
            handle = wire.ih_object.to_i
            handle.anybits?(0x80000000) || @objects.delete(handle)
          when Records::SetPolyFillMode then @dc.rule = wire.poly_fill_mode == 2 ? :nonzero : :even_odd
          when Records::SetTextAlign then @dc.align = wire.text_align_mode.to_i
          when Records::SetTextColor then @dc.text_color = DeviceContext.rgb(wire.color)
          when Records::SetBkColor then @dc.background = DeviceContext.rgb(wire.color)
          when Records::ExtTextOutA, Records::ExtTextOutW then draw_text(wire)
          else @dc.map(wire) || project_path(wire)
          end
        end

        def restore(level)
          index = level.negative? ? @saved.size + level : level - 1
          return unless index.between?(0, @saved.size - 1)

          states = @saved.slice!(index..)
          @dc = states.first
          if states.size <= @pdf_saves
            states.size.times { canvas.emit_op(Content::Operator::RestoreGraphicsState) }
            @pdf_saves -= states.size
          else
            unwind
            @dc.clips.each { |path, rule| apply_clip(path, rule) }
          end
          true
        end

        # PDF clips can only shrink. RGN_COPY can widen an inherited clip,
        # so unwind the PDF stack and retain the logical SaveDC snapshots.
        # RestoreDC replays a snapshot's clips if its q was unwound here.
        def unwind
          @pdf_saves.times { canvas.emit_op(Content::Operator::RestoreGraphicsState) }
          @pdf_saves = 0
          canvas.emit_op(Content::Operator::RestoreGraphicsState) if @root_clip
          @root_clip = false
        end

        def project_path(wire)
          case wire
          when Records::BeginPath
            @path = nil
            @building = Path.new
          when Records::EndPath
            return unless @building

            @path = @building
            @building = nil
            true
          when Records::AbortPath
            @path = @building = nil
            true
          when Records::FillPath, Records::StrokePath, Records::StrokeAndFillPath
            paint(consume_path, fill: !wire.is_a?(Records::StrokePath), stroke: !wire.is_a?(Records::FillPath))
          when Records::SelectClipPath then clip(consume_path, wire.region_mode.to_i, @dc.rule)
          when Records::IntersectClipRect
            clip(Path.rectangle(wire.rcl_clip, @dc.transform), RGN_AND, :nonzero)
          when Records::ExcludeClipRect
            outside = Path.rectangle(@bounds, Model::Matrix.identity)
            clip(outside.rectangle(wire.rcl_clip, @dc.transform), RGN_AND, :even_odd)
          else geometry(wire)
          end
        end

        def consume_path
          path = @path
          @path = nil
          path
        end

        def geometry(wire)
          return @building.append(wire, @dc) if @building

          path = Path.new
          mode = path.shape(wire, @dc)
          return unless mode
          return true if mode == :move

          paint(path, fill: mode == :closed, stroke: true)
        end

        def clip(path, mode, rule)
          return unless path && !path.empty? && [RGN_AND, RGN_COPY].include?(mode)

          if mode == RGN_COPY && !@dc.clips.empty?
            unwind
            @dc.clips.clear
          end
          @dc.clips << [path, rule]
          apply_clip(path, rule)
        end

        def apply_clip(path, rule)
          if @pdf_saves.zero? && !@root_clip
            canvas.save_graphics_state
            @root_clip = true
          end
          path.draw(canvas, Model::Matrix.identity)
          rule == :even_odd ? canvas.clip_even_odd : canvas.clip
        end

        def paint(path, fill:, stroke:)
          return unless path

          close = fill && stroke
          fill &&= @dc.brush.color
          stroke &&= @dc.pen.color
          return true if path.empty? || !(fill || stroke)

          transform = path.paint_transform(@dc, stroke: stroke)
          canvas.save_graphics_state do
            canvas.concat(*transform.to_a) unless transform.identity?
            @dc.apply_pen(canvas) if stroke
            canvas.fill_color(fill) if fill
            path.draw(canvas, transform, close: close)
            if fill && stroke
              canvas.fill_stroke(rule: @dc.rule)
            elsif fill
              canvas.fill(rule: @dc.rule)
            else
              canvas.stroke
            end
          end
        end
      end
    end
  end
end
