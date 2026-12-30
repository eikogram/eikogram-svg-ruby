# frozen_string_literal: true

module Eikogram
  module Svg
    class Ps < Vector
      # Extend the 0.8.17 adapter at its operator dispatch. The parser
      # resolves calls to procedures, but leaves their operands on the stack.
      class Projection < Eikogram::Pdf::Projection::PostScript
        Matrix = Eikogram::Pdf::Model::Matrix
        PS = Eikogram::Postscript::Model
        DRAWING_OPERATORS = %w[
          moveto lineto curveto rmoveto rlineto rcurveto arc arcn
          rectfill rectstroke rectclip setrgbcolor setcmykcolor setgray
          setlinewidth setlinecap setlinejoin setmiterlimit setdash
          findfont scalefont setfont show translate scale rotate concat
          newpath closepath fill eofill stroke clip eoclip gsave grestore
        ].freeze

        def initialize(program)
          @save_depths = []
          super
        end

        private

        def project(operator, index)
          return super if @page_finished

          case operator.visit_name
          when "unknown"
            return draw(operator, index) if %w[save restore].include?(operator.keyword)
            return if operator.keyword == "bind" && @operands.peek.is_a?(PS::Literals::Procedure)
          when "def"
            name = @operands.peek(1)
            if name.is_a?(PS::Literals::Name) && name.literal? && drawing_alias(@operands.peek)
              @operands.pop # procedure
              return @operands.pop # literal name
            end
          when "invoke_procedure"
            target = drawing_alias(operator.procedure)
            return super unless target
            return concatenate(numbers(6), operator, index) if target == :matrix

            operator = target
          end

          case operator.visit_name
          when "translate", "scale"
            values = numbers(2)
            return unsupported(operator, index) if values.include?(nil)

            compose(operator.visit_name == "scale" ? Matrix.scale(*values) : Matrix.translate(*values))
          when "rotate"
            degrees = @operands.pop_number
            return unsupported(operator, index) unless degrees

            compose(rotation(degrees))
          when "concat"
            array = @operands.pop
            return unsupported(operator, index) unless array.is_a?(PS::Literals::ArrayLiteral) &&
              array.all?(PS::Literals::Number)

            concatenate(array.map(&:value), operator, index)
          else
            super
          end
        end

        # Only expand direct drawing aliases and Cairo's six-number matrix
        # shorthand. Other procedures go through the normal loss reporting.
        def drawing_alias(procedure)
          return unless procedure.is_a?(PS::Literals::Procedure)

          case procedure.body
          in [PS::Operator => target] if DRAWING_OPERATORS.include?(target.visit_name)
            target
          in [PS::Literals::Number => count, PS::UnknownOperator => array,
              PS::Operators::Container::Astore, PS::Operators::Transformations::Concat]
            :matrix if count.value == 6 && array.keyword == "array"
          else
            nil
          end
        end

        def numbers(count)
          Array.new(count) { @operands.pop_number }.reverse
        end

        def concatenate(values, operator, index)
          return unsupported(operator, index) unless values.size == 6 && values.all? { |value| value&.finite? }

          compose(Matrix.new(*values))
        end

        def rotation(degrees)
          # Keep quarter turns exact even when a later scale magnifies them.
          angle = degrees % 360
          case angle
          when 0 then Matrix.identity
          when 90 then Matrix.new(0, 1, -1, 0)
          when 180 then Matrix.scale(-1)
          when 270 then Matrix.new(0, -1, 1, 0)
          else Matrix.rotate(angle * Math::PI / 180)
          end
        end

        def compose(matrix)
          @pending = @pending ? @pending * matrix : matrix
          raise ParsingError, "Non-finite PostScript transform" unless @pending.to_a.all?(&:finite?)
        end

        # Emit one cm before the next drawing or graphics-state operator.
        # PDF q/Q then scope the matrix along with the rest of the state.
        def draw(operator, index)
          if @pending && !@pending.identity?
            @path = RebasedPath.new(@path, @pending).path
            canvas.concat(*@pending.to_a)
          end
          @pending = nil

          case operator.keyword
          when "save"
            save_state
            @save_depths << @states.size
          when "restore"
            depth = @save_depths.pop
            return unsupported(operator, index) unless depth

            # A restore also discards any gsave frames above its save.
            restore_state while @states.size >= depth
          when "grestore"
            # A grestore at a save boundary restores but retains that frame.
            return super unless @states.size == @save_depths.last

            restore_state
            save_state
          else
            super
          end
        end

        # PostScript fixes path points in device space as they are added.
        # Replay the projection's buffered path in the new user coordinates.
        class RebasedPath
          attr_reader :path

          def initialize(original, matrix)
            @path = original.class.new
            @matrix = matrix
            original.draw(self)
          end

          def move_to(*point)
            path.move_to(*transform(point))
          end

          def line_to(*point)
            path.line_to(*transform(point))
          end

          def curve_to(*points)
            path.curve_to(*points.each_slice(2).flat_map { |point| transform(point) })
          end

          def close_path
            path.close
          end

          private

          def transform(point)
            result = inverse.transform_point(*point)
            raise ParsingError, "Non-finite PostScript transform" unless result.all?(&:finite?)

            result
          end

          def inverse
            return @inverse if @inverse

            a, b, c, d, e, f = @matrix.to_a
            det = (a * d) - (b * c)
            raise ParsingError, "Non-finite PostScript transform" unless det.finite?
            raise ParsingError, "Singular PostScript path transform" if det.zero?

            @inverse = Matrix.new(d / det, -b / det, -c / det, a / det,
                                  ((c * f) - (d * e)) / det, ((b * e) - (a * f)) / det)
          end
        end
      end
      private_constant :Projection
    end
  end
end
