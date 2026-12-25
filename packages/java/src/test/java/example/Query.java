package example;

import java.sql.PreparedStatement;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.util.List;
import java.util.Map;
import java.util.stream.Collectors;
import kaycue.Access;
import kaycue.ColumnType;
import kaycue.CompiledQuery;
import kaycue.Diagnostic;
import kaycue.KayCue;
import kaycue.KqlException;
import kaycue.Table;
import kaycue.UserQueries;

/**
 * Runs KQL queries against a real database. By default, this is SQLite in memory. To use another database, set
 * DATABASE_URL to a sqlite:, postgres://, or mysql:// address. It creates the table kaycue_java_example, and removes it
 * at the end.
 */
public final class Query {
    public static void main(String[] args) throws SQLException {
        // 1. Describe the tables once, when the application starts.
        KayCue kaycue = new KayCue(Map.of("Events", new Table()
                .source("kaycue_java_example")
                .column("tenant_id", ColumnType.LONG)
                .column("id", ColumnType.LONG)
                .column("level", ColumnType.STRING)
                .column("created_at", ColumnType.DATETIME)
                .column("duration", ColumnType.REAL)));

        // 2. Decide what the current user may read. A real application takes this from the login session.
        UserQueries user = kaycue.forUser(Map.of("Events", Access.where("tenant_id", 42).hide("tenant_id")), 1000);

        String url = System.getenv().getOrDefault("DATABASE_URL", "sqlite::memory:");
        try (Database db = Database.open(url, kaycue)) {
            System.out.println("Using " + db.dialect() + ".");
            db.execute("CREATE TABLE kaycue_java_example (tenant_id bigint, id bigint, level varchar(20), created_at "
                    + db.timestampType() + ", duration double precision)");
            try {
                db.execute("INSERT INTO kaycue_java_example VALUES"
                        + " (42, 1, 'error', '2024-01-01 10:05:00', 1.5), (42, 2, 'info', '2024-01-01 10:40:00', 0.2),"
                        + " (42, 3, 'Error', '2024-01-01 11:10:00', 2.5), (7, 4, 'error', '2024-01-01 11:20:00', 9)");
                run(db, user, "Events | where level =~ 'error' | sort by duration");
                run(db, user, "Events | summarize count(), avg(duration) by hour = bin(created_at, 1h) | sort by hour asc");
                run(db, user, "Events | where levl == 'error'");
                run(db, user, "Events | where tenant_id == 7");
            } finally {
                db.execute("DROP TABLE kaycue_java_example");
            }
        }

        // 4. Help the user type. An editor sends the text and the cursor position.
        String text = "Events | where le";
        System.out.println("\nSuggestions after \"" + text + "\":");
        user.complete(text, text.length()).items().forEach(i -> System.out.println("  " + i.label() + " (" + i.detail() + ")"));
    }

    /** 3. Translates and runs what the user typed. */
    private static void run(Database db, UserQueries user, String query) throws SQLException {
        System.out.println("\n> " + query);
        CompiledQuery compiled;
        try {
            compiled = user.compile(query, db.dialect());
        } catch (KqlException error) {
            for (Diagnostic d : error.diagnostics()) {
                int length = Math.max(1, d.span().end() - d.span().start());
                System.out.println("  " + " ".repeat(d.span().start()) + "^".repeat(length) + " " + d.message());
            }
            return;
        }
        List<CompiledQuery.Column> columns = compiled.columns();
        System.out.println("  " + columns.stream().map(CompiledQuery.Column::name).collect(Collectors.joining(" | ")));
        try (PreparedStatement statement = compiled.prepare(db.connection()); ResultSet rows = statement.executeQuery()) {
            while (rows.next()) {
                StringBuilder line = new StringBuilder("  ");
                for (int i = 1; i <= columns.size(); i++) {
                    line.append(i > 1 ? " | " : "").append(rows.getObject(i));
                }
                System.out.println(line);
            }
        }
    }
}
