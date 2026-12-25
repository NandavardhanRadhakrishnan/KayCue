package kaycue;

/** The application made a mistake in the schema or the access rules. Log this, and do not show it to users. */
public final class KayCueConfigException extends RuntimeException {
    private static final long serialVersionUID = 1L;

    KayCueConfigException(String message) {
        super(message);
    }
}
