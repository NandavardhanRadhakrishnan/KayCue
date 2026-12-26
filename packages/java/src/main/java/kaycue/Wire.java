package kaycue;

import com.google.gson.JsonArray;
import com.google.gson.JsonObject;
import com.google.gson.JsonPrimitive;
import java.math.BigInteger;

/** Converts the application's names and values for the core, and rejects everything that it cannot convert exactly. */
final class Wire {
    private Wire() {}

    static JsonPrimitive string(String text, String what) {
        if (text == null) {
            throw new KayCueConfigException(what + " is null.");
        }
        // Half of a surrogate pair has no UTF-8 form. Replacing it would change the meaning of a filter.
        if (text.codePoints().anyMatch(Wire::isSurrogate)) {
            throw new KayCueConfigException(what + " is not valid text.");
        }
        return new JsonPrimitive(text);
    }

    static JsonArray strings(String[] texts, String what) {
        if (texts == null) {
            throw new KayCueConfigException(what + " is null.");
        }
        JsonArray array = new JsonArray();
        for (String text : texts) {
            array.add(string(text, what));
        }
        return array;
    }

    static JsonObject value(Object value, String column) {
        String what = "The value for '" + column + "'";
        JsonObject wire = new JsonObject();
        if (value instanceof Boolean bool) {
            wire.addProperty("bool", bool);
        } else if (value instanceof String text) {
            wire.add("string", string(text, what));
        } else if (value instanceof Long || value instanceof Integer || value instanceof Short || value instanceof Byte
                || value instanceof BigInteger) {
            wire.addProperty("bigInt", value.toString());
        } else if ((value instanceof Double || value instanceof Float) && Double.isFinite(((Number) value).doubleValue())) {
            wire.addProperty("number", ((Number) value).doubleValue());
        } else {
            // This includes null, which often means that a user has no tenant.
            String problem = value == null
                    ? "null"
                    : value instanceof Double || value instanceof Float ? value.toString() : "a " + value.getClass().getName();
            throw new KayCueConfigException(what + " must be a boolean, integer, finite double, or string, but it is " + problem
                    + ". For several values, use whereIn or andIn.");
        }
        return wire;
    }

    /** Replaces each half of a surrogate pair in a query. This keeps all positions the same. */
    static String wellFormed(String query) {
        StringBuilder text = new StringBuilder(query.length());
        query.codePoints().forEach(c -> text.appendCodePoint(isSurrogate(c) ? 0xFFFD : c));
        return text.toString();
    }

    /** {@link String#codePoints} joins each valid pair, so any surrogate that remains is alone. */
    private static boolean isSurrogate(int codePoint) {
        return codePoint >= Character.MIN_SURROGATE && codePoint <= Character.MAX_SURROGATE;
    }
}
