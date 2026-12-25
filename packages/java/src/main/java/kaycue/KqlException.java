package kaycue;

import java.util.List;
import java.util.stream.Collectors;

/** The user's query has errors. */
public final class KqlException extends RuntimeException {
    private static final long serialVersionUID = 1L;

    @SuppressWarnings("serial") // The list that KayCue creates is serializable.
    private final List<Diagnostic> diagnostics;

    KqlException(List<Diagnostic> diagnostics) {
        super(diagnostics.stream().map(Diagnostic::message).collect(Collectors.joining("\n")));
        this.diagnostics = diagnostics;
    }

    /** The errors, with their positions in the query. */
    public List<Diagnostic> diagnostics() {
        return diagnostics;
    }
}
