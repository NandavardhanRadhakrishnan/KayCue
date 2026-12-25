package kaycue;

/**
 * A description of a word in a query.
 *
 * @param span the word
 * @param title a short summary, such as {@code level: string}
 * @param documentation an explanation, which can be empty
 */
public record Hover(Span span, String title, String documentation) {}
