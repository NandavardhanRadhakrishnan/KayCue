using System.Buffers;
using System.Text;
using System.Text.Json;

namespace KayCue;

/// <summary>Writes the messages that <c>PROTOCOL.md</c> describes.</summary>
internal static class Wire
{
    private static readonly UTF8Encoding StrictUtf8 = new(encoderShouldEmitUTF8Identifier: false, throwOnInvalidBytes: true);

    public static byte[] Write(Action<Utf8JsonWriter> write)
    {
        var buffer = new ArrayBufferWriter<byte>();
        using (var writer = new Utf8JsonWriter(buffer))
        {
            write(writer);
        }
        return buffer.WrittenSpan.ToArray();
    }

    /// <summary>
    /// Checks text that the application supplies. Half of a surrogate pair is rejected here, because the JSON
    /// writer would replace it, and a filter would then compare with a different value.
    /// </summary>
    public static string Text(string? value, string what)
    {
        if (value is null)
        {
            throw new KayCueConfigException($"{what} must not be null.");
        }
        try
        {
            StrictUtf8.GetByteCount(value);
        }
        catch (EncoderFallbackException)
        {
            throw new KayCueConfigException($"{what} is not valid Unicode text.");
        }
        return value;
    }

    /// <summary>Copies a list, so that later changes to it have no effect. This also runs a lazy query only once.</summary>
    public static T[] Copy<T>(IEnumerable<T>? values, string what) =>
        values?.ToArray() ?? throw new KayCueConfigException($"{what} must not be null.");

    /// <summary>The protocol's name for an enum member. The core rejects a value that is not a member, such as 99.</summary>
    public static string Name<T>(T value) where T : struct, Enum => value.ToString().ToLowerInvariant();

    public static void WriteStrings(this Utf8JsonWriter writer, string name, IEnumerable<string> values)
    {
        writer.WriteStartArray(name);
        foreach (var value in values)
        {
            writer.WriteStringValue(value);
        }
        writer.WriteEndArray();
    }
}
