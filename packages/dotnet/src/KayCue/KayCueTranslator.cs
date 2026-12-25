using System.Collections.Concurrent;
using System.Text.Json;

namespace KayCue;

/// <summary>
/// Holds the schema. Create one when the application starts, and reuse it. All threads can share it.
/// </summary>
public sealed class KayCueTranslator
{
    /// <summary>The message that gives the schema to a new instance.</summary>
    private readonly byte[] _setSchema;

    /// <summary>
    /// The instances that no thread uses at the moment. A call takes one, or starts one if there is none, so
    /// there are never more instances than calls that ran at the same time.
    /// </summary>
    internal ConcurrentStack<WasmInstance> Idle { get; } = new();

    /// <summary>Checks the schema, and prepares the core.</summary>
    /// <param name="tables">The tables, by the names that users write in KQL.</param>
    /// <exception cref="KayCueConfigException">The schema is not valid.</exception>
    public KayCueTranslator(IReadOnlyDictionary<string, TableDefinition> tables)
    {
        var copy = Wire.Copy(tables, "The list of tables");
        _setSchema = Wire.Write(writer =>
        {
            writer.WriteStartObject();
            writer.WriteString("method", "setSchema");
            writer.WriteStartArray("tables");
            foreach (var (name, table) in copy)
            {
                Wire.Text(name, "The name of a table");
                (table ?? throw new KayCueConfigException($"The table '{name}' must not be null.")).Write(writer, name);
            }
            writer.WriteEndArray();
            writer.WriteEndObject();
        });
        Idle.Push(Start());
    }

    /// <summary>Applies one user's access rules. This is cheap enough to call for each request.</summary>
    /// <param name="tables">
    /// The tables that the user can query. Every other table looks as if it does not exist.
    /// </param>
    /// <exception cref="KayCueConfigException">A rule is not valid.</exception>
    public UserQueries ForUser(IReadOnlyDictionary<string, AccessRule> tables) => CreateUser(tables, null);

    /// <summary>Applies one user's access rules, and limits the size of every result.</summary>
    /// <param name="tables">
    /// The tables that the user can query. Every other table looks as if it does not exist.
    /// </param>
    /// <param name="maxRows">The most rows that any query can return.</param>
    /// <exception cref="KayCueConfigException">A rule is not valid, or <paramref name="maxRows"/> is negative.</exception>
    public UserQueries ForUser(IReadOnlyDictionary<string, AccessRule> tables, int maxRows) =>
        maxRows >= 0
            ? CreateUser(tables, maxRows)
            : throw new KayCueConfigException("'maxRows' must not be negative.");

    /// <summary>
    /// Returns the statement that must run on a database connection before a query. For SQLite, it does nothing.
    /// </summary>
    public string SessionSetup(Dialect dialect) =>
        Send("sessionSetup", writer => writer.WriteString("dialect", Wire.Name(dialect))).GetProperty("sql").GetString()!;

    private UserQueries CreateUser(IReadOnlyDictionary<string, AccessRule> tables, int? maxRows)
    {
        var copy = Wire.Copy(tables, "The list of access rules");
        var access = Wire.Write(writer =>
        {
            writer.WriteStartArray();
            foreach (var (name, rule) in copy)
            {
                Wire.Text(name, "The name of a table");
                (rule ?? throw new KayCueConfigException($"The access rule for '{name}' must not be null.")).Write(writer, name);
            }
            writer.WriteEndArray();
        });
        var user = new UserQueries(this, access, maxRows);
        user.CheckAccess();
        return user;
    }

    internal JsonElement Send(string method, Action<Utf8JsonWriter> writeFields)
    {
        var request = Wire.Write(writer =>
        {
            writer.WriteStartObject();
            writer.WriteString("method", method);
            writeFields(writer);
            writer.WriteEndObject();
        });
        if (!Idle.TryPop(out var instance))
        {
            instance = Start();
        }
        var response = SendOrDispose(instance, request);
        if (instance.IsLarge)
        {
            // Memory never shrinks, so one very long query would otherwise occupy it forever.
            instance.Dispose();
        }
        else
        {
            Idle.Push(instance);
        }
        return CheckConfig(response);
    }

    private WasmInstance Start()
    {
        var instance = new WasmInstance();
        CheckConfig(SendOrDispose(instance, _setSchema));
        return instance;
    }

    private static JsonElement SendOrDispose(WasmInstance instance, byte[] request)
    {
        try
        {
            return instance.Send(request);
        }
        catch
        {
            // After a crash, the state of the instance is unknown. A later call starts a new one.
            instance.Dispose();
            throw;
        }
    }

    private static JsonElement CheckConfig(JsonElement response) =>
        response.TryGetProperty("configError", out var message)
            ? throw new KayCueConfigException(message.GetString()!)
            : response;

}
