using System.Data.Common;
using System.Text.RegularExpressions;
using KayCue;
using Microsoft.Data.Sqlite;
using MySqlConnector;
using Npgsql;

/// <summary>Runs compiled queries with the common database drivers. Each method takes an open connection.</summary>
public static partial class Database
{
    /// <summary>
    /// Runs the statement that KayCue needs. Call this each time you open a connection, and not only once: the
    /// connection pools of Npgsql and MySqlConnector remove such settings when a connection is closed.
    /// </summary>
    public static async Task SetUpAsync(DbConnection connection, KayCueTranslator kaycue, Dialect dialect)
    {
        await using var command = connection.CreateCommand();
        command.CommandText = kaycue.SessionSetup(dialect);
        await command.ExecuteNonQueryAsync();
    }

    public static async Task<List<object?[]>> QueryPostgresAsync(NpgsqlConnection connection, CompiledQuery query)
    {
        await using var command = new NpgsqlCommand(query.Sql, connection);
        // A parameter without a name belongs to $1, $2, and so on, in order.
        foreach (var value in query.Params)
        {
            command.Parameters.Add(new NpgsqlParameter { Value = value });
        }
        // Stop slow queries, because a valid query can still be expensive.
        command.CommandTimeout = 5;
        return await ReadAsync(command);
    }

    public static async Task<List<object?[]>> QueryMySqlAsync(MySqlConnection connection, CompiledQuery query)
    {
        await using var command = new MySqlCommand(query.Sql, connection);
        // A parameter without a name belongs to the next question mark.
        foreach (var value in query.Params)
        {
            command.Parameters.Add(new MySqlParameter { Value = value });
        }
        command.CommandTimeout = 5;
        // Without this, the driver inserts the values into the SQL text.
        await command.PrepareAsync();
        return await ReadAsync(command);
    }

    public static async Task<List<object?[]>> QuerySqliteAsync(SqliteConnection connection, CompiledQuery query)
    {
        // This driver cannot bind a plain question mark, so each one gets its number: ?1, ?2, and so on.
        // Quoted text must stay as it is, because a column name can contain a question mark.
        var count = 0;
        var sql = QuotedTextOrParameter().Replace(query.Sql, m => m.Value == "?" ? $"?{++count}" : m.Value);
        await using var command = new SqliteCommand(sql, connection);
        for (var i = 0; i < query.Params.Count; i++)
        {
            command.Parameters.AddWithValue($"?{i + 1}", query.Params[i]);
        }
        // `CommandTimeout` only limits the time that SQLite waits for a lock, so stop slow queries this way.
        using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(5));
        using var _ = timeout.Token.Register(() => SQLitePCL.raw.sqlite3_interrupt(connection.Handle));
        return await ReadAsync(command);
    }

    [GeneratedRegex("""'[^']*'|"[^"]*"|\?""")]
    private static partial Regex QuotedTextOrParameter();

    private static async Task<List<object?[]>> ReadAsync(DbCommand command)
    {
        await using var reader = await command.ExecuteReaderAsync();
        var rows = new List<object?[]>();
        while (await reader.ReadAsync())
        {
            var row = new object?[reader.FieldCount];
            reader.GetValues(row!);
            rows.Add([.. row.Select(value => value is DBNull ? null : value)]);
        }
        return rows;
    }
}
