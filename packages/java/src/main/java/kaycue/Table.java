package kaycue;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;

/**
 * Describes one table of the database.
 *
 * <pre>{@code
 * new Table().source("public", "events").column("id", ColumnType.LONG).column("level", ColumnType.STRING)
 * }</pre>
 *
 * <p>The methods change this object and return it. A {@link KayCue} copies it, so later changes have no effect there.
 */
public final class Table {
    private JsonArray source;
    private final JsonArray columns = new JsonArray();

    /**
     * Sets the name in the database, one part at a time, such as {@code source("public", "events")}.
     * The default is the table's KQL name.
     */
    public synchronized Table source(String... parts) {
        source = Wire.strings(parts, "The source name of a table");
        return this;
    }

    /** Adds a column. The name must match the database exactly. */
    public synchronized Table column(String name, ColumnType type) {
        if (type == null) {
            throw new KayCueConfigException("The column '" + name + "' has no type.");
        }
        JsonArray column = new JsonArray();
        column.add(Wire.string(name, "A column name"));
        column.add(type.wireName);
        columns.add(column);
        return this;
    }

    synchronized JsonObject toWire(String name) {
        JsonObject table = new JsonObject();
        table.add("name", Wire.string(name, "A table name"));
        table.add("source", source == null ? Wire.strings(new String[] {name}, "A table name") : source.deepCopy());
        table.add("columns", columns.deepCopy());
        return table;
    }
}
