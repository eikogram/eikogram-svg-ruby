# frozen_string_literal: true

module Eikogram
  module Svg
    module Conform
      # Finds XML 1.0 well-formedness violations the native parsers accept
      # silently: characters outside the XML Char production, whether raw in
      # the source or reached through a numeric character reference, and
      # sources whose bytes do not decode as text.
      #
      # XML 1.0 Char:
      #   #x9 | #xA | #xD | [#x20-#xD7FF] | [#xE000-#xFFFD] | [#x10000-#x10FFFF]
      module XmlWellFormedness
        ILLEGAL_CHARACTER = /[^\u0009\u000A\u000D\u0020-\uD7FF\uE000-\uFFFD\u{10000}-\u{10FFFF}]/
        # Comments, CDATA sections and processing instructions do not expand
        # character references: a reference-looking token inside them is
        # literal text. They are consumed whole before any reference is read.
        SKIPPED_OR_REFERENCE =
          /<!--.*?(?:-->|\z)|<!\[CDATA\[.*?(?:\]\]>|\z)|<\?.*?(?:\?>|\z)|&#(?:x([0-9A-Fa-f]+)|([0-9]+));/m
        ENCODING_DECLARATION = /\A(?:\uFEFF)?\s*<\?xml[^?]*?\bencoding\s*=\s*["']([A-Za-z][A-Za-z0-9._-]*)["']/
        BINARY_ENCODING_DECLARATION = /\A(?:\xEF\xBB\xBF)?\s*<\?xml[^?]*?\bencoding\s*=\s*["']([A-Za-z][A-Za-z0-9._-]*)["']/n
        MAX_HEX_DIGITS = 6
        MAX_DECIMAL_DIGITS = 7
        MESSAGE_REFERENCE_LIMIT = 32

        Issue = Struct.new(:kind, :message, keyword_init: true)

        module_function

        # Returns an Issue for the first well-formedness violation in +source+,
        # or nil when the source is acceptable XML text.
        def check(source)
          return nil unless source.is_a?(String)

          text, issue = utf8_text(source)
          return issue if issue

          issue = encoding_declaration_issue(text)
          return issue if issue

          issue = illegal_character(text)
          return issue if issue

          illegal_character_reference(text)
        end

        def utf8_text(source)
          encoding = source.encoding
          return utf8_source(source) if encoding == Encoding::UTF_8
          return ascii_source(source) if encoding == Encoding::US_ASCII
          return binary_text(source) if encoding == Encoding::BINARY

          unless source.valid_encoding?
            return [nil, invalid_encoding_issue("invalid byte sequence in #{encoding}")]
          end

          begin
            [source.encode(Encoding::UTF_8), nil]
          rescue EncodingError
            [nil, invalid_encoding_issue("invalid byte sequence in #{encoding}")]
          end
        end

        def utf8_source(source)
          return [source, nil] if source.valid_encoding?

          [nil, invalid_encoding_issue("invalid byte sequence in UTF-8")]
        end

        def ascii_source(source)
          return [source.dup.force_encoding(Encoding::UTF_8), nil] if source.valid_encoding?

          [nil, invalid_encoding_issue("invalid byte sequence in US-ASCII")]
        end

        # A binary string carries bytes, not characters: read the XML
        # declaration (if any) to decide its encoding, falling back to UTF-8.
        def binary_text(bytes)
          declared = BINARY_ENCODING_DECLARATION.match(bytes)
          return binary_utf8_text(bytes) unless declared

          name = declared[1]
          encoding = find_encoding(name)
          unless encoding
            return [nil, invalid_encoding_issue("unsupported XML encoding #{name.inspect}")]
          end

          decoded = bytes.dup.force_encoding(encoding)
          unless decoded.valid_encoding?
            return [nil, invalid_encoding_issue("invalid byte sequence in #{name}")]
          end

          begin
            [decoded.encode(Encoding::UTF_8), nil]
          rescue EncodingError
            [nil, invalid_encoding_issue("invalid byte sequence in #{name}")]
          end
        end

        def binary_utf8_text(bytes)
          candidate = bytes.dup.force_encoding(Encoding::UTF_8)
          return [candidate, nil] if candidate.valid_encoding?

          [nil, invalid_encoding_issue("invalid UTF-8 encoding")]
        end

        def encoding_declaration_issue(text)
          match = ENCODING_DECLARATION.match(text)
          return nil unless match
          return nil if find_encoding(match[1])

          invalid_encoding_issue("unsupported XML encoding #{match[1].inspect}")
        end

        def find_encoding(name)
          Encoding.find(name)
        rescue ArgumentError
          nil
        end

        def illegal_character(text)
          match = ILLEGAL_CHARACTER.match(text)
          return nil unless match

          Issue.new(
            kind: :illegal_character,
            message: "not well-formed XML: illegal XML 1.0 character " \
                     "#{format_codepoint(match[0].ord)}",
          )
        end

        def illegal_character_reference(text)
          offset = 0
          while (match = SKIPPED_OR_REFERENCE.match(text, offset))
            offset = match.end(0)
            token = match[0]
            next unless token.start_with?("&#")

            codepoint = reference_codepoint(match[1], match[2])
            next if codepoint && xml_char?(codepoint)

            return Issue.new(
              kind: :illegal_character_reference,
              message: illegal_reference_message(token, codepoint),
            )
          end
          nil
        end

        # nil for a reference that does not name an XML Char (out of range,
        # a surrogate, or a non-character such as U+0000/U+FFFE/U+FFFF).
        def reference_codepoint(hex, decimal)
          digits = (hex || decimal).sub(/\A0+/, "")
          limit = hex ? MAX_HEX_DIGITS : MAX_DECIMAL_DIGITS
          return nil if digits.length > limit
          return 0 if digits.empty?

          digits.to_i(hex ? 16 : 10)
        end

        def xml_char?(codepoint)
          [0x9, 0xA, 0xD].include?(codepoint) ||
            (0x20..0xD7FF).cover?(codepoint) ||
            (0xE000..0xFFFD).cover?(codepoint) ||
            (0x10000..0x10FFFF).cover?(codepoint)
        end

        def illegal_reference_message(token, codepoint)
          sample = token.byteslice(0, MESSAGE_REFERENCE_LIMIT)
          sample += "..." if token.bytesize > MESSAGE_REFERENCE_LIMIT
          message = "not well-formed XML: illegal XML 1.0 character reference #{sample}"
          message += " (#{format_codepoint(codepoint)})" if codepoint
          message
        end

        def format_codepoint(codepoint)
          format("U+%04X", codepoint)
        end

        def invalid_encoding_issue(detail)
          Issue.new(kind: :invalid_encoding,
                    message: "not well-formed XML: #{detail}")
        end
      end
    end
  end
end
