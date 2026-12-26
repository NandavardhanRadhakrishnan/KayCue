using System.Text.Json;

namespace KayCue;

/// <summary>A database that KayCue can generate SQL for.</summary>
public enum Dialect
{
    /// <summary>PostgreSQL.</summary>
    Postgres = 1,

    /// <summary>MySQL.</summary>
    MySql,

    /// <summary>SQLite.</summary>
    Sqlite,
}

/// <summary>The KQL type of a column.</summary>
public enum ColumnType
{
    /// <summary>A Boolean.</summary>
    Bool = 1,

    /// <summary>A 64-bit integer.</summary>
    Long,

    /// <summary>A 64-bit floating-point number.</summary>
    Real,

    /// <summary>Text.</summary>
    String,

    /// <summary>A point in time.</summary>
    DateTime,

    /// <summary>A whole number of microseconds. Only query results can have this type, and not tables.</summary>
    TimeSpan,
}

/// <summary>Describes a table that users can query. It cannot be changed after it is created.</summary>
public sealed class TableDefinition
{
    private readonly (string Name, ColumnType Type)[] _columns;
    private readonly string[]? _source;

    /// <summary>Describes a table.</summary>
    /// <param name="columns">The columns, in order. The names must match the database exactly.</param>
    /// <param name="source">
    /// The name in the database, such as <c>["public", "events"]</c>. The default is the table's KQL name.
    /// </param>
    /// <exception cref="KayCueConfigException">A list or a name is null.</exception>
    public TableDefinition(IEnumerable<(string Name, ColumnType Type)> columns, IEnumerable<string>? source = null)
    {
        _columns = Wire.Copy(columns, "The list of columns");
        _source = source?.ToArray();
        foreach (var (name, _) in _columns)
        {
            Wire.Text(name, "The name of a column");
        }
        foreach (var part in _source ?? [])
        {
            Wire.Text(part, "A part of 'source'");
        }
    }

    internal void Write(Utf8JsonWriter writer, string name)
    {
        writer.WriteStartObject();
        writer.WriteString("name", name);
        writer.WriteStrings("source", _source ?? [name]);
        writer.WriteStartArray("columns");
        foreach (var (column, type) in _columns)
        {
            writer.WriteStartArray();
            writer.WriteStringValue(column);
            writer.WriteStringValue(Wire.Name(type));
            writer.WriteEndArray();
        }
        writer.WriteEndArray();
        writer.WriteEndObject();
    }
}
