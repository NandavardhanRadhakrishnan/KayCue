package kaycue;

/** The databases that KayCue can write SQL for. */
public enum Dialect {
    POSTGRES("postgres"),
    MYSQL("mysql"),
    SQLITE("sqlite");

    final String wireName;

    Dialect(String wireName) {
        this.wireName = wireName;
    }

    /** Finds a dialect by its lowercase name, such as {@code postgres}. */
    public static Dialect fromName(String name) {
        for (Dialect dialect : values()) {
            if (dialect.wireName.equals(name)) {
                return dialect;
            }
        }
        throw new KayCueConfigException("Unknown dialect '" + name + "'. Use 'postgres', 'mysql', or 'sqlite'.");
    }
}
