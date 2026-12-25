# frozen_string_literal: true

module KayCue
  # A query, and the conversion between Ruby's string indexes, which count characters, and the
  # positions of the core, which count UTF-16 units.
  class QueryText
    # The text to send, which is valid UTF-8 and has as many characters as the original.
    attr_reader :text

    def initialize(query)
      raise TypeError, "The query must be a String." unless String === query

      # This also turns an instance of a subclass into a plain string.
      query = String.new(query)
      @text = query.encoding == Encoding::UTF_8 ? replace_invalid(query) : convert(query)
    end

    # Converts a string index to a position. An index past the end means the end.
    def position(index)
      raise TypeError, "The offset must be an Integer." unless Integer === index
      raise ArgumentError, "The offset must not be negative." if index.negative?

      index = [index, @text.length].min
      @text.ascii_only? ? index : @text[0, index].encode(Encoding::UTF_16LE).bytesize / 2
    end

    # Converts a span to a range of string indexes.
    def range(span)
      index(span["start"])...index(span["end"])
    end

    private

    def index(position)
      return position if @text.ascii_only?

      @indexes ||= @text.each_char.with_index.flat_map { |char, i| char.ord > 0xffff ? [i, i] : [i] } << @text.length
      @indexes.fetch(position)
    end

    # Each invalid part that Ruby counts as one character becomes one character, so that all
    # indexes stay the same.
    def replace_invalid(query)
      return query if query.valid_encoding?

      query.each_char.map { |char| char.valid_encoding? ? char : "\u{fffd}" }.join
    end

    def convert(query)
      converted = query.encode(Encoding::UTF_8)
      return converted if converted.length == query.length

      raise ArgumentError, "The query must be in UTF-8, because converting it from #{query.encoding} changes its length."
    rescue EncodingError
      raise ArgumentError, "The query must be in UTF-8, but it is in #{query.encoding} and cannot be converted."
    end
  end
  private_constant :QueryText
end
