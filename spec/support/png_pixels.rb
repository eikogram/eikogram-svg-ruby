# frozen_string_literal: true

require "zlib"

# Decodes the 8-bit RGB/RGBA PNG documents the svgpng writer emits, so specs
# can prove a raster is non-blank and carries the expected colour without an
# image-processing dependency. Every scanline filter is implemented.
module PngPixels
  SIGNATURE = "\x89PNG\r\n\x1A\n".b

  module_function

  # [width, height, channels, rows] where each row is the unfiltered bytes.
  def decode(bytes)
    raise "not a PNG" unless bytes.start_with?(SIGNATURE)

    width, height, bit_depth, color_type = header(bytes)
    raise "unsupported PNG (bit depth #{bit_depth}, colour type #{color_type})" unless
      bit_depth == 8 && [2, 6].include?(color_type)

    channels = color_type == 6 ? 4 : 3
    [width, height, channels, unfilter(Zlib::Inflate.inflate(idat(bytes)), width, height, channels)]
  end

  # [r, g, b, a] at (x, y), with a opaque alpha for RGB PNGs.
  def pixel(image, column, row)
    _width, _height, channels, rows = image
    values = rows[row][column * channels, channels]
    values << 255 if channels == 3
    values
  end

  # The number of pixels with a non-zero alpha channel.
  def non_transparent_pixels(image)
    width, height, channels, rows = image
    return width * height if channels == 3

    height.times.sum do |y|
      row = rows[y]
      width.times.count { |x| row[(x * channels) + 3] != 0 }
    end
  end

  def header(bytes)
    length = bytes.byteslice(8, 4).unpack1("N")
    type = bytes.byteslice(12, 4)
    raise "PNG must start with IHDR" unless type == "IHDR"

    bytes.byteslice(16, length).unpack("NNCC")
  end

  def idat(bytes)
    offset = 8
    data = "".b
    while offset < bytes.bytesize
      length = bytes.byteslice(offset, 4).unpack1("N")
      type = bytes.byteslice(offset + 4, 4)
      data << bytes.byteslice(offset + 8, length) if type == "IDAT"
      break if type == "IEND"

      offset += 12 + length
    end
    data
  end

  def unfilter(raw, width, height, channels)
    stride = width * channels
    previous = Array.new(stride, 0)
    offset = 0
    Array.new(height) do
      filter = raw.getbyte(offset)
      offset += 1
      line = raw.byteslice(offset, stride).bytes
      offset += stride
      apply_filter(filter, line, previous, channels)
      previous = line
      line
    end
  end

  def apply_filter(filter, line, previous, channels)
    stride = line.length
    case filter
    when 0 then nil
    when 1 then unfilter_sub(line, stride, channels)
    when 2 then stride.times { |i| line[i] = (line[i] + previous[i]) & 0xff }
    when 3 then unfilter_average(line, previous, stride, channels)
    when 4 then unfilter_paeth(line, previous, stride, channels)
    else raise "unknown PNG filter #{filter}"
    end
  end

  def unfilter_sub(line, stride, channels)
    (channels...stride).each { |i| line[i] = (line[i] + line[i - channels]) & 0xff }
  end

  def unfilter_average(line, previous, stride, channels)
    stride.times do |i|
      left = i >= channels ? line[i - channels] : 0
      line[i] = (line[i] + ((left + previous[i]) / 2)) & 0xff
    end
  end

  def unfilter_paeth(line, previous, stride, channels)
    stride.times do |i|
      a = i >= channels ? line[i - channels] : 0
      b = previous[i]
      c = i >= channels ? previous[i - channels] : 0
      line[i] = (line[i] + paeth(a, b, c)) & 0xff
    end
  end

  def paeth(left, above, upper_left)
    estimate = left + above - upper_left
    pa = (estimate - left).abs
    pb = (estimate - above).abs
    pc = (estimate - upper_left).abs
    return left if pa <= pb && pa <= pc
    return above if pb <= pc

    upper_left
  end
end
