# frozen_string_literal: true

module Eikogram
  module Pdf
    module Projection
      class PostScript
        # PostScript saves the current path with gsave and retains it after
        # clip. PDF does neither, so replay the path at each paint or clip.
        class Path
          attr_reader :point

          def initialize
            @segments = []
            @point = [0, 0]
          end

          def initialize_copy(other)
            super
            @segments = @segments.dup
          end

          def move_to(x, y)
            @start = @point = [x, y]
            @segments << [:move_to, x, y]
          end

          def line_to(x, y)
            @point = [x, y]
            @segments << [:line_to, x, y]
          end

          def curve_to(*coordinates)
            @point = coordinates.last(2)
            @segments << [:curve_to, *coordinates]
          end

          def close
            return unless @start

            @point = @start
            @segments << [:close_path]
          end

          def relative(*offsets)
            offsets.each_slice(2).flat_map { |dx, dy| [point[0] + dx, point[1] + dy] }
          end

          # PostScript fixes each point in device space when it is added.
          # Express the buffered points in the new user space so a later
          # transform cannot move earlier segments when we replay the path.
          def rebase(matrix)
            return if @segments.empty?

            a, b, c, d, e, f = matrix.to_a
            det = (a * d) - (b * c)
            raise ValidationError, "Singular PostScript path transform" if det.zero?

            inverse = Model::Matrix.new(d / det, -b / det, -c / det, a / det,
                                        ((c * f) - (d * e)) / det, ((b * e) - (a * f)) / det)
            @point = inverse.transform_point(*@point)
            @start = inverse.transform_point(*@start) if @start
            @segments.map! do |method, *coords|
              points = coords.each_slice(2).flat_map { |x, y| inverse.transform_point(x, y) }
              [method, *points]
            end
          end

          def draw(canvas)
            @segments.each { |method, *args| canvas.public_send(method, *args) }
          end

          # Connect to the start of the arc, then approximate each span of
          # at most 90 degrees with a cubic tangent to the circle at both ends.
          def arc(op)
            direction = op.keyword == "arc" ? 1 : -1
            span = direction * (op.angle2 - op.angle1)
            span %= 360 if span.negative?
            span = [span, 360].min
            angle = op.angle1 * Math::PI / 180
            start = circle_point(op, angle)
            @segments.empty? ? move_to(*start) : line_to(*start)
            return if span.zero?

            count = (span / 90.0).ceil
            step = direction * span * Math::PI / (180 * count)
            tangent = 4 * op.radius * Math.tan(step / 4) / 3
            count.times do
              x, y = point
              x1 = x - (tangent * Math.sin(angle))
              y1 = y + (tangent * Math.cos(angle))
              angle += step
              x, y = circle_point(op, angle)
              curve_to(x1, y1, x + (tangent * Math.sin(angle)), y - (tangent * Math.cos(angle)), x, y)
            end
          end

          private

          def circle_point(op, angle)
            [op.x + (op.radius * Math.cos(angle)), op.y + (op.radius * Math.sin(angle))]
          end
        end
      end
    end
  end
end
