# frozen_string_literal: true

require "leptris"

module Eikogram
  module Svg
    # Removes hypertext link targets that the raster reference policy refuses.
    #
    # Svgpng forbids every href that is neither a same-document fragment nor a
    # data URI, on every element — including `<a>`, whose href is a clickable
    # link rather than a resource the renderer loads. Legacy EXPRESS-G SVG
    # wrappers carry hotspot links around their polygons (`<a href="1">` to an
    # svgmap target, or an `mn://` scheme name), which have no effect on the
    # rendered pixels. Dropping those link targets lets the renderer draw the
    # embedded raster and the hotspot polygons; every resource reference and
    # every same-document fragment is left untouched for the renderer's own
    # policy to check.
    class SvgLinkFilter
      LINK_ELEMENT = /<(?:[A-Za-z_][\w.-]*:)?a[\s>\/]/
      private_constant :LINK_ELEMENT

      def self.call(content)
        return content unless content.match?(LINK_ELEMENT)

        document = Leptris::XML.parse(content)
        return content if document.respond_to?(:errors) && !document.errors.empty?

        changed = document.xpath("//*").reduce(false) do |removed, element|
          link?(element) ? remove_non_fragment_targets(element) || removed : removed
        end
        changed ? document.root.to_xml : content
      rescue Leptris::XML::ParseError
        # Let the renderer report malformed input as its own InputError.
        content
      end

      class << self
        private

        def link?(element)
          name = element.name.to_s
          name == "a" || name.end_with?(":a")
        end

        def remove_non_fragment_targets(element)
          removed = false
          (element.attribute_nodes || []).each do |attribute|
            next unless href_attribute?(attribute)
            next if fragment?(attribute.value)

            attribute.remove
            removed = true
          end
          removed
        end

        def href_attribute?(attribute)
          name = attribute.name.to_s
          name == "href" || name.end_with?(":href")
        end

        def fragment?(value)
          value.is_a?(String) && value.start_with?("#") && value.length > 1
        end
      end
    end
  end
end
