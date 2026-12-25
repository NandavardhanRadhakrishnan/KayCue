using System.Globalization;
using System.Text.Json;

namespace KayCue;

/// <summary>
/// A value that a column must have in an access rule. Booleans, integers, floating-point numbers, and strings
/// convert to this type implicitly. Other types, such as <see cref="decimal"/>, <see cref="DateTime"/>, and enums, do
/// not compile, so that the application decides how to convert them. An access rule rejects null.
/// </summary>
public sealed class FilterValue
{
    /// <summary>A bool, long, ulong, double, string, FilterValue[], or null, which is rejected.</summary>
    private readonly object? _value;

    private FilterValue(object? value) => _value = value;

    /// <summary>Matches any of the values. An empty list matches no rows.</summary>
    /// <example><c>FilterValue.AnyOf([1, 2])</c>, or <c>FilterValue.AnyOf([.. ids])</c> for an existing list.</example>
    /// <exception cref="KayCueConfigException">The list is null.</exception>
    public static FilterValue AnyOf(IEnumerable<FilterValue> values) => new(Wire.Copy(values, "The list for 'AnyOf'"));

    /// <summary>Matches a Boolean.</summary>
    public static implicit operator FilterValue(bool value) => new(value);

    // The compiler needs an exact match for the smaller unsigned types, because it could widen them in two ways.

    /// <summary>Matches an integer.</summary>
    public static implicit operator FilterValue(byte value) => new((long)value);

    /// <summary>Matches an integer.</summary>
    public static implicit operator FilterValue(ushort value) => new((long)value);

    /// <summary>Matches an integer.</summary>
    public static implicit operator FilterValue(int value) => new((long)value);

    /// <summary>Matches an integer.</summary>
    public static implicit operator FilterValue(uint value) => new((long)value);

    /// <summary>Matches an integer.</summary>
    public static implicit operator FilterValue(long value) => new(value);

    /// <summary>Matches an integer. Without this, C# would convert the value to a double and lose digits.</summary>
    public static implicit operator FilterValue(ulong value) => new(value);

    /// <summary>Matches a floating-point number, which must be finite.</summary>
    public static implicit operator FilterValue(double value) => new(value);

    /// <summary>Matches a string exactly. An access rule rejects null.</summary>
    public static implicit operator FilterValue(string value) => new(value);

    /// <summary>Not supported. Without this, C# would convert a character to its number.</summary>
    [Obsolete("Convert the character to a string.", error: true)]
    public static implicit operator FilterValue(char value) => new(value.ToString());

    /// <summary>Not supported. Without this, a cast would drop digits.</summary>
    [Obsolete("Convert the decimal to a long or a double.", error: true)]
    public static explicit operator FilterValue(decimal value) => throw new NotSupportedException();

    internal void WriteTest(Utf8JsonWriter writer, string what)
    {
        writer.WriteStartObject("test");
        if (_value is FilterValue[] values)
        {
            writer.WriteStartArray("in");
            foreach (var value in values)
            {
                Write(writer, value, what);
            }
            writer.WriteEndArray();
        }
        else
        {
            writer.WritePropertyName("equals");
            Write(writer, this, what);
        }
        writer.WriteEndObject();
    }

    private static void Write(Utf8JsonWriter writer, FilterValue? value, string what)
    {
        writer.WriteStartObject();
        switch (value?._value)
        {
            case bool v:
                writer.WriteBoolean("bool", v);
                break;
            case long v:
                writer.WriteString("bigInt", v.ToString(CultureInfo.InvariantCulture));
                break;
            case ulong v:
                writer.WriteString("bigInt", v.ToString(CultureInfo.InvariantCulture));
                break;
            case double v when double.IsFinite(v):
                writer.WriteNumber("number", v);
                break;
            case string v:
                writer.WriteString("string", Wire.Text(v, what));
                break;
            case double:
                throw new KayCueConfigException($"{what} must be a finite number.");
            case FilterValue[]:
                throw new KayCueConfigException($"{what} must not contain a list inside a list.");
            default:
                // This often means that a user has no tenant.
                throw new KayCueConfigException($"{what} must not be null.");
        }
        writer.WriteEndObject();
    }
}
