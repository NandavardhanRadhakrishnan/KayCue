namespace KayCue;

/// <summary>
/// The application made a mistake in the schema or the access rules. Log this, and do not show it to users.
/// </summary>
public sealed class KayCueConfigException : Exception
{
    internal KayCueConfigException(string message) : base(message)
    {
    }
}

/// <summary>The user's query has errors.</summary>
public sealed class KqlException : Exception
{
    internal KqlException(IReadOnlyList<Diagnostic> diagnostics)
        : base(string.Join('\n', diagnostics.Select(d => d.Message))) => Diagnostics = diagnostics;

    /// <summary>The errors, which can be shown to the user.</summary>
    public IReadOnlyList<Diagnostic> Diagnostics { get; }
}
