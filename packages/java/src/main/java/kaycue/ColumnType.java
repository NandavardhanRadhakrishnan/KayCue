package kaycue;

/** The type of a column. */
public enum ColumnType {
    BOOL("bool"),
    LONG("long"),
    REAL("real"),
    STRING("string"),
    DATETIME("datetime"),
    /** A whole number of microseconds. Only results can have this type, and not the columns of a {@link Table}. */
    TIMESPAN("timespan");

    final String wireName;

    ColumnType(String wireName) {
        this.wireName = wireName;
    }

    /** Finds a type by its KQL name, such as {@code long}. */
    public static ColumnType fromName(String name) {
        for (ColumnType type : values()) {
            if (type.wireName.equals(name)) {
                return type;
            }
        }
        throw new KayCueConfigException("Unknown column type '" + name + "'. Use bool, long, real, string, or datetime.");
    }
}
