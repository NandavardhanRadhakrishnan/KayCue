// Runs KQL queries against a SQLite database in memory.
using KayCue;
using Microsoft.Data.Sqlite;

// 1. Describe the tables once, when the application starts.
var kaycue = new KayCueTranslator(new Dictionary<string, TableDefinition>
{
    ["Events"] = new(
        [
            ("tenant_id", ColumnType.Long), ("id", ColumnType.Long), ("level", ColumnType.String),
            ("created_at", ColumnType.DateTime), ("duration", ColumnType.Real),
        ],
        source: ["events"]),
});

await using var connection = new SqliteConnection("Data Source=:memory:");
await connection.OpenAsync();
await using (var command = connection.CreateCommand())
{
    command.CommandText = """
        CREATE TABLE events (tenant_id INTEGER, id INTEGER, level TEXT, created_at TEXT, duration REAL);
        INSERT INTO events VALUES
          (42, 1, 'error', '2024-01-01 10:05:00', 1.5), (42, 2, 'info', '2024-01-01 10:40:00', 0.2),
          (42, 3, 'Error', '2024-01-01 11:10:00', 2.5), (7, 4, 'error', '2024-01-01 11:20:00', 9)
        """;
    await command.ExecuteNonQueryAsync();
}

// 2. Decide what the current user may read. A real application takes this from the login session.
var user = kaycue.ForUser(
    new Dictionary<string, AccessRule> { ["Events"] = AccessRule.Where([("tenant_id", 42)], hide: ["tenant_id"]) },
    maxRows: 1000);

await RunAsync("Events | where level =~ 'error' | sort by duration");
await RunAsync("Events | summarize count(), avg(duration) by hour = bin(created_at, 1h) | sort by hour asc");
await RunAsync("Events | where levl == 'error'");
await RunAsync("Events | where tenant_id == 7");

// 4. Help the user type. An editor sends the text and the cursor position.
const string text = "Events | where le";
var suggestions = user.Complete(text, text.Length).Items.Select(i => $"{i.Label} ({i.Detail})");
Console.WriteLine($"\nSuggestions after \"{text}\": {string.Join(", ", suggestions)}");

// 3. Translate and run what the user typed.
async Task RunAsync(string kql)
{
    Console.WriteLine($"\n> {kql}");
    try
    {
        var query = user.Compile(kql, Dialect.Sqlite);
        Console.WriteLine("  " + string.Join(" | ", query.Columns.Select(c => c.Name)));
        foreach (var row in await Database.QuerySqliteAsync(connection, query))
        {
            Console.WriteLine("  " + string.Join(" | ", row));
        }
    }
    catch (KqlException error)
    {
        foreach (var (_, message, span) in error.Diagnostics)
        {
            Console.WriteLine($"  {new string(' ', span.Start)}{new string('^', Math.Max(1, span.End - span.Start))} {message}");
        }
    }
}
