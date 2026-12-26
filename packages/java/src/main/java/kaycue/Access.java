package kaycue;

import com.google.gson.JsonArray;
import com.google.gson.JsonElement;
import com.google.gson.JsonObject;
import com.google.gson.JsonPrimitive;
import java.util.Collection;
import java.util.Map;

/**
 * What one user may read in one table. Start with {@link #where} or {@link #whereIn} to limit the rows, or with
 * {@link #allRows()} to allow every row.
 *
 * <pre>{@code
 * Access.where("tenant_id", tenantId).and("deleted", false).hide("tenant_id", "deleted")
 * }</pre>
 *
 * <p>Values can be a {@link Boolean}, a {@link String}, a {@link Double}, a {@link Float}, or any integer type up to
 * {@link java.math.BigInteger}. Everything else, including null, is rejected with a {@link KayCueConfigException}.
 *
 * <p>The methods change this object and return it, so create a new one for each user.
 * {@link KayCue#forUser} copies it, so later changes have no effect on that user.
 */
public final class Access {
    /** Null only if {@link #allRows()} created this rule. */
    private final JsonArray conditions;

    private final JsonArray hidden = new JsonArray();

    private Access(JsonArray conditions) {
        this.conditions = conditions;
    }

    /** Allows every row. */
    public static Access allRows() {
        return new Access(null);
    }

    /** Allows only the rows in which the column has this value. */
    public static Access where(String column, Object value) {
        return new Access(new JsonArray()).and(column, value);
    }

    /** Allows only the rows in which every column has the value that the map gives. The map cannot be empty. */
    public static Access where(Map<String, ?> values) {
        if (values == null || values.isEmpty()) {
            throw new KayCueConfigException("'where' needs at least one column. To allow every row, use Access.allRows().");
        }
        Access access = new Access(new JsonArray());
        values.forEach(access::and);
        return access;
    }

    /** Allows only the rows in which the column has one of these values. An empty collection allows no rows. */
    public static Access whereIn(String column, Collection<?> values) {
        return new Access(new JsonArray()).andIn(column, values);
    }

    /** Adds a condition like {@link #where(String, Object)}. Every condition must match. */
    public Access and(String column, Object value) {
        return add(column, "equals", Wire.value(value, column));
    }

    /** Adds a condition like {@link #whereIn}. Every condition must match. */
    public Access andIn(String column, Collection<?> values) {
        if (values == null) {
            throw new KayCueConfigException("The list of values for '" + column + "' is null.");
        }
        JsonArray list = new JsonArray();
        for (Object value : values) {
            list.add(Wire.value(value, column));
        }
        return add(column, "in", list);
    }

    private synchronized Access add(String column, String operator, JsonElement operand) {
        if (conditions == null) {
            throw new KayCueConfigException("Access.allRows() cannot have conditions. Use Access.where(...) instead.");
        }
        JsonObject test = new JsonObject();
        test.add(operator, operand);
        JsonObject condition = new JsonObject();
        condition.add("column", Wire.string(column, "The column name in an access rule"));
        condition.add("test", test);
        conditions.add(condition);
        return this;
    }

    /** Hides columns, so that they look as if they do not exist. Conditions can still use them. */
    public synchronized Access hide(String... columns) {
        hidden.addAll(Wire.strings(columns, "A hidden column name"));
        return this;
    }

    synchronized JsonObject toWire(String table) {
        JsonObject rule = new JsonObject();
        rule.add("table", Wire.string(table, "The table name of an access rule"));
        if (conditions == null) {
            rule.add("rows", new JsonPrimitive("all"));
        } else {
            JsonObject rows = new JsonObject();
            rows.add("where", conditions.deepCopy());
            rule.add("rows", rows);
        }
        rule.add("hide", hidden.deepCopy());
        return rule;
    }
}
