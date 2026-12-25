package example;

import java.net.URI;
import java.sql.Connection;
import java.sql.DriverManager;
import java.sql.SQLException;
import java.sql.Statement;
import java.util.Properties;
import kaycue.Dialect;
import kaycue.KayCue;

/** Opens database connections that are set up the way KayCue needs. */
public record Database(Dialect dialect, Connection connection) implements AutoCloseable {
    /** The address starts with {@code sqlite:}, {@code postgres://}, or {@code mysql://}. */
    public static Database open(String address, KayCue kaycue) throws SQLException {
        if (address.startsWith("sqlite:")) {
            return new Database(Dialect.SQLITE, DriverManager.getConnection("jdbc:" + address));
        }
        URI uri = URI.create(address);
        String[] login = uri.getUserInfo().split(":", 2);
        Properties options = new Properties();
        options.setProperty("user", login[0]);
        options.setProperty("password", login[1]);
        Dialect dialect = address.startsWith("mysql:") ? Dialect.MYSQL : Dialect.POSTGRES;
        String server = uri.getRawAuthority().substring(uri.getRawUserInfo().length() + 1) + uri.getRawPath();
        String url = (dialect == Dialect.MYSQL ? "jdbc:mysql://" : "jdbc:postgresql://") + server;
        if (dialect == Dialect.MYSQL) {
            // Bind the values on the server. Otherwise, the driver inserts them into the SQL text.
            options.setProperty("useServerPrepStmts", "true");
            // Leave the SQL as it is. Otherwise, the driver looks for JDBC escapes such as {fn ...}, even inside names.
            options.setProperty("processEscapeCodesForPrepStmts", "false");
            // Read datetimes as UTC, and not in the time zone of this machine.
            options.setProperty("connectionTimeZone", "UTC");
            if (uri.getHost().equals("127.0.0.1")) {
                // A password login without TLS needs this. It is safe only on one machine.
                options.setProperty("allowPublicKeyRetrieval", "true");
            }
        }
        Connection connection = DriverManager.getConnection(url, options);
        try (Statement statement = connection.createStatement()) {
            // Without this, some datetimes would use another time zone.
            statement.execute(kaycue.sessionSetup(dialect));
            // Stop slow queries after 5 seconds, because a valid query can still be expensive.
            statement.execute(dialect == Dialect.MYSQL ? "SET max_execution_time = 5000" : "SET statement_timeout = 5000");
        } catch (SQLException error) {
            connection.close();
            throw error;
        }
        return new Database(dialect, connection);
    }

    /** Runs SQL that has no values, such as CREATE TABLE. */
    public void execute(String sql) throws SQLException {
        try (Statement statement = connection.createStatement()) {
            statement.execute(sql);
        }
    }

    /** The column type for datetimes. */
    public String timestampType() {
        return switch (dialect) {
            case POSTGRES -> "timestamptz";
            case MYSQL -> "datetime(6)";
            case SQLITE -> "text";
        };
    }

    @Override
    public void close() throws SQLException {
        connection.close();
    }
}
