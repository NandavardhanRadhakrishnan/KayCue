package kaycue;

import java.io.Serializable;

/** A range of {@link String} indexes, from {@code start} up to but not including {@code end}. */
public record Span(int start, int end) implements Serializable {}
