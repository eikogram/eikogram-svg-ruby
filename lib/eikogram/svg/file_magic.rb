module Eikogram
  module Svg
    class FileMagic
      # GLOBAL READ-ONLY: the magic bytes every Ractor reads (frozen, so
      # shareable).
      EPS_30_MAGIC = "\x25\x21\x50\x53\x2d\x41\x64\x6f\x62\x65\x2d\x33\x2e\x30" \
                     "\x20\x45\x50\x53\x46\x2d\x33\x2e\x30"
        .force_encoding("BINARY").freeze # "%!PS-Adobe-3.0 EPSF-3.0"

      EPS_31_MAGIC = "\x25\x21\x50\x53\x2d\x41\x64\x6f\x62\x65\x2d\x33\x2e\x31" \
                     "\x20\x45\x50\x53\x46\x2d\x33\x2e\x30"
        .force_encoding("BINARY").freeze # "%!PS-Adobe-3.1 EPSF-3.0"

      PS_MAGIC = "\x25\x21\x50\x53\x2d\x41\x64\x6f\x62\x65\x2d\x33\x2e\x30"
        .force_encoding("BINARY").freeze # "%!PS-Adobe-3.0"

      EMF_MAGIC = "\x01\x00\x00\x00".force_encoding("BINARY").freeze

      PNG_MAGIC = "\x89PNG\r\n\x1a\n".b.freeze

      def self.detect(path)
        new(path).detect
      end

      def initialize(path)
        @path = path
      end

      def detect
        # Read a single binary prefix for both text and binary signatures.
        beginning = File.read(@path, 4096, mode: "rb").to_s

        eps_slice = beginning.byteslice(0, EPS_30_MAGIC.size)
        Eikogram::Svg.ui.debug("File magic is '#{to_bytes(beginning.byteslice(0, 100))}' of '#{@path}'.")

        return :eps if [EPS_30_MAGIC, EPS_31_MAGIC].include?(eps_slice)

        ps_slice = beginning.byteslice(0, PS_MAGIC.size)
        return :ps if ps_slice == PS_MAGIC

        return :emf if beginning.start_with?(EMF_MAGIC)

        return :png if beginning.start_with?(PNG_MAGIC)

        return :cgm if cgm?(beginning)

        :svg if beginning.include?("<svg")
      end

      private

      def cgm?(beginning)
        # Binary BEGIN METAFILE has class 0, id 1 and five length bits.
        return binary_cgm?(beginning) if beginning.match?(/\A\x00[\x20-\x3f]/)

        name = beginning[/\A[\s_$]*(?:%[^%]*%[\s_$]*)*(b[\w$]*)/i, 1]
        return false unless name

        require "eikogram-cgm"
        names = Eikogram::Cgm::ClearText::Names
        names.lookup(name) == names.lookup("BEGMF")
      end

      def binary_cgm?(beginning)
        require "eikogram-cgm"
        # Only the next header must fit in the prefix. A class 1 descriptor
        # can span many partitions, or BEGIN PICTURE can follow immediately.
        first = Eikogram::Cgm.parse(beginning).elements.first
        return false unless first && !first.decode_error

        header = beginning.unpack1("n", offset: first.wire.bytesize)
        header && (header >> 12 == 1 || header >> 5 == 3)
      end

      def to_bytes(str)
        str.unpack("c*").map { |e| "\\x#{e.to_s(16).rjust(2, '0')}" }.join
      end
    end
  end
end
