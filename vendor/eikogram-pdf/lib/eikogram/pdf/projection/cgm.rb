# frozen_string_literal: true

module Eikogram
  module Pdf
    module Projection
      # Project an Eikogram::Cgm::Document, one page per picture. By default
      # one VDC unit is one PDF point. Write the result with #document.write.
      class Cgm < Base
        Projection.require_optional("eikogram-cgm")

        autoload :Attributes, File.expand_path("cgm/attributes", __dir__)
        autoload :RawElements, File.expand_path("cgm/raw_elements", __dir__)

        UnsupportedElement = Data.define(:name, :element_class, :identifier, :offset)
        attr_reader :warnings

        def initialize(model, scale: 1)
          @warnings = []
          @state = Eikogram::Cgm::State.defaults
          @fonts = model.font_list
          @default_extent = model.vdc_type == :real ? 1 : 32_767
          raise ValidationError.new("CGM has no picture", field_name: :picture) if model.pictures.empty?

          boxes = model.pictures.map { |picture| bounds(picture) }
          super(bbox: boxes.first, scale:)
          pictures = boxes.each_with_index
          model.each do |element|
            if element.name == "BEGIN PICTURE"
              box, index = pictures.next
              add_page(bbox: box, scale:) unless index.zero?
              start_picture(box, scale)
            end
            project(element)
          end
          warnings.freeze
        end

        private

        def bounds(picture)
          extent = picture.vdc_extent
          return [0, @default_extent, @default_extent, 0] unless extent

          x1, y1 = point(extent.first_corner)
          x2, y2 = point(extent.second_corner)
          if x1 == x2 || y1 == y2
            raise ValidationError.new("Empty CGM VDC extent", field_name: :vdc_extent)
          end

          # VDC EXTENT gives the lower left, then the upper right.
          [x1, y2, x2, y1]
        end

        def start_picture(box, scale)
          @attributes = Attributes.new(canvas, @state, @fonts, box:, scale:)
          @clip = nil
          @clipping = true
        end

        def project(element)
          return unsupported(element) if element.decode_error

          params = element.parameters
          transition = Eikogram::Cgm::Catalogue.resolve(element.element_class, element.identifier).apply
          return @state.apply(transition, params) if transition

          case element.name
          when "NO-OP", "BEGIN METAFILE", "END METAFILE", "BEGIN PICTURE BODY",
               "METAFILE VERSION", "METAFILE DESCRIPTION", "METAFILE ELEMENT LIST", "FONT LIST",
               "CHARACTER CODING ANNOUNCER", "MAXIMUM COLOUR INDEX", "VDC EXTENT"
            # Structural elements, metadata and descriptors already consumed by the model.
          when "SCALING MODE" then unsupported(element) if params.mode == :metric
          when "END PICTURE" then @attributes = nil
          when "CLIP RECTANGLE" then @clip = params
          when "CLIP INDICATOR" then @clipping = params.meaning == :on
          else
            project_picture_element(element)
          end
        end

        def project_picture_element(element)
          return unsupported(element) unless @attributes

          case [element.element_class, element.identifier]
          in [5, 34]
            colours = RawElements.colour_table(element.octets, @state)
            colours ? @attributes.update_table(colours) : unsupported(element)
          in [5, _]
            @attributes.set(element) { unsupported(element) }
          in [4, _]
            canvas.save_graphics_state do
              rectangle(@clip).clip if @clipping && @clip
              draw(element)
            end
          else
            unsupported(element)
          end
        end

        def draw(element)
          params = element.parameters
          return polybezier(element) if element.identifier == 26

          case element.name
          when "POLYLINE" then @attributes.line { canvas.polyline(params.points.map { |p| point(p) }) }
          when "TEXT" then @attributes.text(params, point(params.position))
          when "POLYGON" then @attributes.area { canvas.polygon(params.points.map { |p| point(p) }) }
          when "RECTANGLE" then @attributes.area { rectangle(params) }
          when "CIRCLE" then @attributes.area { circle(params) }
          when "ELLIPSE" then @attributes.area { ellipse(params) }
          else unsupported(element)
          end
        end

        def point(p)
          [p.x.to_f, p.y.to_f]
        end

        def rectangle(extent)
          x, y = point(extent.first_corner)
          right, top = point(extent.second_corner)
          canvas.rectangle(x, y, right - x, top - y)
        end

        def circle(params)
          radius = params.radius.to_f
          ellipse_path(point(params.centre), [radius, 0], [0, radius])
        end

        def ellipse(params)
          x, y = point(params.centre)
          (ax, ay), (bx, by) = params.conjugate_diameter_endpoints.map { |p| point(p) }
          ellipse_path([x, y], [ax - x, ay - y], [bx - x, by - y])
        end

        def ellipse_path((x, y), (ux, uy), (vx, vy))
          # Each quarter runs from radius u to radius v, with tangents v
          # and -u. Map the cubic controls directly so the pen and graphics
          # state stay unchanged from path construction through painting.
          k = 4 * (Math.sqrt(2) - 1) / 3
          canvas.move_to(x + ux, y + uy)
          4.times do
            canvas.curve_to(x + ux + (k * vx), y + uy + (k * vy),
                            x + vx + (k * ux), y + vy + (k * uy), x + vx, y + vy)
            ux, uy, vx, vy = vx, vy, -ux, -uy
          end
          canvas.close_path
        end

        def polybezier(element)
          curves = RawElements.polybezier(element.octets, @state)
          return unsupported(element) unless curves

          @attributes.line do
            curves.each do |segment|
              canvas.move_to(*point(segment.first)) if segment.size == 4
              canvas.curve_to(*segment.last(3).flat_map { |p| point(p) })
            end
          end
        end

        def unsupported(element)
          warnings << UnsupportedElement.new(element.name, element.element_class, element.identifier, element.offset)
        end
      end
    end
  end
end
