using System.Text.Json;

namespace KayCue;

/// <summary>What one user may read in one table. A rule cannot be changed after it is created.</summary>
public sealed class AccessRule
{
    /// <summary>The value of the protocol's <c>rows</c> field, already checked.</summary>
    private readonly byte[] _rows;
    private readonly string[] _hide;

    private AccessRule(byte[] rows, IEnumerable<string> hide)
    {
        _rows = rows;
        _hide = Wire.Copy(hide, "The list of hidden columns");
        foreach (var column in _hide)
        {
            Wire.Text(column, "The name of a hidden column");
        }
    }

    /// <summary>Allows every row, and every column.</summary>
    public static AccessRule AllRows() => AllRows([]);

    /// <summary>Allows every row.</summary>
    /// <param name="hide">Columns that the user cannot see.</param>
    /// <exception cref="KayCueConfigException">The list or a name in it is null.</exception>
    public static AccessRule AllRows(IEnumerable<string> hide) =>
        new(Wire.Write(writer => writer.WriteStringValue("all")), hide);

    /// <summary>Allows only the rows that meet every condition, and every column.</summary>
    /// <param name="conditions">At least one column, with the value that it must have.</param>
    /// <exception cref="KayCueConfigException">There are no conditions, or one of them is not valid.</exception>
    public static AccessRule Where(IEnumerable<(string Column, FilterValue Value)> conditions) => Where(conditions, []);

    /// <summary>Allows only the rows that meet every condition.</summary>
    /// <param name="conditions">At least one column, with the value that it must have.</param>
    /// <param name="hide">Columns that the user cannot see. The conditions can still use them.</param>
    /// <exception cref="KayCueConfigException">There are no conditions, or one of them is not valid.</exception>
    public static AccessRule Where(IEnumerable<(string Column, FilterValue Value)> conditions, IEnumerable<string> hide)
    {
        var copy = Wire.Copy(conditions, "The list of conditions");
        if (copy.Length == 0)
        {
            throw new KayCueConfigException("'Where' needs at least one condition. To allow every row, use 'AllRows'.");
        }
        return new AccessRule(Wire.Write(writer => WriteConditions(writer, copy)), hide);
    }

    private static void WriteConditions(Utf8JsonWriter writer, (string Column, FilterValue Value)[] conditions)
    {
        writer.WriteStartObject();
        writer.WriteStartArray("where");
        foreach (var (column, value) in conditions)
        {
            writer.WriteStartObject();
            writer.WriteString("column", Wire.Text(column, "The column of a condition"));
            var what = $"The value for '{column}'";
            if (value is null)
            {
                throw new KayCueConfigException($"{what} must not be null.");
            }
            value.WriteTest(writer, what);
            writer.WriteEndObject();
        }
        writer.WriteEndArray();
        writer.WriteEndObject();
    }

    internal void Write(Utf8JsonWriter writer, string table)
    {
        writer.WriteStartObject();
        writer.WriteString("table", table);
        writer.WritePropertyName("rows");
        writer.WriteRawValue(_rows);
        writer.WriteStrings("hide", _hide);
        writer.WriteEndObject();
    }
}
