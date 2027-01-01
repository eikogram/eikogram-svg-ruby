# frozen_string_literal: true

require "base64"
require "image_size"

module Eikogram
  module Svg
    # A GIF raster image, the model a `data:image/gif` data URI decodes to.
    #
    # `to_svg` wraps the original GIF bytes in an SVG document so the image can
    # flow through SVG consumers (svgmap figures, PNG rasterization and the
    # conversion hub) without re-encoding the pixels.
    class Gif < Image
      SIGNATURES = ["GIF87a".b, "GIF89a".b].freeze
      private_constant :SIGNATURES

      IMAGE_SEPARATOR = 0x2C
      EXTENSION_INTRODUCER = 0x21
      TRAILER = 0x3B
      private_constant :IMAGE_SEPARATOR, :EXTENSION_INTRODUCER, :TRAILER

      def self.default_extension
        "gif"
      end

      def self.mimetype
        "image/gif"
      end

      # Why `bytes` is not a well-formed GIF, or nil.
      #
      # Walks the logical screen descriptor and the block structure (image
      # descriptors, extensions and their sub-blocks) to the trailer, so a
      # truncated or corrupt payload fails before anything tries to decode it.
      def self.structure_error(bytes)
        data = bytes.to_s.b
        return "not a GIF file" unless SIGNATURES.include?(data.byteslice(0, 6))

        return "truncated GIF" if data.bytesize < 13

        width, height, packed = data.byteslice(6, 5).unpack("vvC")
        return "GIF has zero width or height" if width.zero? || height.zero?

        offset = skip_color_table(data, 13, packed)
        return "truncated GIF color table" if offset.nil?

        walk_blocks(data, offset)
      end

      def initialize(content, initial_path = nil)
        super(content.b, initial_path)

        error = self.class.structure_error(@content)
        raise ParsingError, "Could not read GIF dimensions: #{error}" if error
      end

      def mime
        self.class.mimetype
      end

      def width
        dimensions.width
      end

      def height
        dimensions.height
      end

      def to_svg
        image_width, image_height = svg_dimensions
        Svg.from_content(<<~SVG)
          <svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="#{image_width}" height="#{image_height}" viewBox="0 0 #{image_width} #{image_height}">
            <image width="#{image_width}" height="#{image_height}" xlink:href="data:image/gif;base64,#{Base64.strict_encode64(content)}"/>
          </svg>
        SVG
      end

      class << self
        private

        # Offset past the global color table described by `packed`, or nil
        # when the table runs past the end of the data.
        def skip_color_table(data, offset, packed)
          return offset if packed.nobits?(0x80)

          table = 3 * (1 << ((packed & 0x07) + 1))
          offset + table > data.bytesize ? nil : offset + table
        end

        def walk_blocks(data, offset)
          loop do
            return "truncated GIF" if offset >= data.bytesize
            return nil if data.getbyte(offset) == TRAILER

            offset, error = next_block(data, offset)
            return error if error
          end
        end

        def next_block(data, offset)
          case data.getbyte(offset)
          when IMAGE_SEPARATOR
            image_block(data, offset)
          when EXTENSION_INTRODUCER
            extension_block(data, offset)
          else
            [offset, "malformed GIF block"]
          end
        end

        def image_block(data, offset)
          # Descriptor: 1 introducer byte + left, top, width, height, packed.
          return [offset, "truncated GIF"] if offset + 10 > data.bytesize

          packed = data.getbyte(offset + 9)
          offset = skip_color_table(data, offset + 10, packed)
          return [offset, "truncated GIF color table"] if offset.nil?
          return [offset, "truncated GIF"] if offset >= data.bytesize

          # LZW minimum code size, then the data sub-blocks.
          sub_blocks(data, offset + 1)
        end

        def extension_block(data, offset)
          # Extension introducer + label, then the data sub-blocks.
          return [offset, "truncated GIF"] if offset + 2 > data.bytesize

          sub_blocks(data, offset + 2)
        end

        def sub_blocks(data, offset)
          loop do
            return [offset, "truncated GIF"] if offset >= data.bytesize

            size = data.getbyte(offset)
            offset += 1
            return [offset, nil] if size.zero?
            return [offset, "truncated GIF"] if offset + size > data.bytesize

            offset += size
          end
        end
      end

      private

      def svg_dimensions
        info = dimensions
        if info.format == :gif && info.width.to_i.positive? && info.height.to_i.positive?
          return info.size
        end

        raise ParsingError, "Could not read GIF dimensions"
      rescue ImageSize::FormatError
        raise ParsingError, "Could not read GIF dimensions"
      end

      def dimensions
        @dimensions ||= ImageSize.new(content)
      end
    end
  end
end
