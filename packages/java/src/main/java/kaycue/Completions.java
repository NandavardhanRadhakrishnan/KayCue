package kaycue;

import java.util.List;

/**
 * What the user can type at a position.
 *
 * @param replace the text that the chosen item replaces
 * @param items the suggestions
 */
public record Completions(Span replace, List<Item> items) {
    public Completions {
        items = List.copyOf(items);
    }

    /**
     * One suggestion.
     *
     * @param label the text to show
     * @param insertText the text to insert, which has quotes if the name needs them
     * @param kind {@code table}, {@code column}, {@code operator}, {@code function}, {@code aggregate}, or {@code keyword}
     * @param detail a short description, such as a column's type
     * @param documentation an explanation, which can be empty
     */
    public record Item(String label, String insertText, String kind, String detail, String documentation) {}
}
