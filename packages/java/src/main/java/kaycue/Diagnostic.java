package kaycue;

import java.io.Serializable;

/**
 * An error in a query.
 *
 * @param code a stable identifier, such as {@code unknown_column}
 * @param message an explanation for the person who wrote the query
 * @param span the text to underline
 */
public record Diagnostic(String code, String message, Span span) implements Serializable {}
