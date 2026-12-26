using System.Text.Json;
using Wasmtime;

namespace KayCue;

/// <summary>
/// One running copy of <c>kaycue.wasm</c>, which holds the schema. Only one thread may use it at a time.
/// After any exception, its state is unknown, and it must be discarded.
/// </summary>
internal sealed class WasmInstance : IDisposable
{
    /// <summary>Compiling the file takes the most time, so it happens once for all instances.</summary>
    private static readonly Lazy<(Engine Engine, Module Module)> Compiled = new(() =>
    {
        var engine = new Engine();
        using var file = typeof(WasmInstance).Assembly.GetManifestResourceStream("kaycue.wasm")!;
        return (engine, Module.FromStream(engine, "kaycue", file));
    });

    private readonly Store _store;
    private readonly Memory _memory;
    private readonly Func<int, int> _reserve;
    private readonly Func<int> _call;
    private readonly Func<int> _response;

    public WasmInstance()
    {
        var (engine, module) = Compiled.Value;
        _store = new Store(engine);
        var instance = new Instance(_store, module);
        _memory = instance.GetMemory("memory")!;
        _reserve = instance.GetFunction<int, int>("kaycue_reserve")!;
        _call = instance.GetFunction<int>("kaycue_call")!;
        _response = instance.GetFunction<int>("kaycue_response")!;
    }

    /// <summary>Whether this instance uses much more memory than normal queries need.</summary>
    public bool IsLarge => _memory.GetLength() > 32 * 1024 * 1024;

    /// <summary>Makes room for a request, and returns its address.</summary>
    internal uint Reserve(int length) => unchecked((uint)_reserve(length));

    public JsonElement Send(ReadOnlySpan<byte> request)
    {
        // WebAssembly has no unsigned type, so addresses and lengths above 2 GiB arrive as negative numbers.
        var address = Reserve(request.Length);
        request.CopyTo(_memory.GetSpan(address, request.Length));
        var length = unchecked((uint)_call());
        var responseAddress = unchecked((uint)_response());
        // GetSpan reads the current position of the memory, which can move in each call.
        var reader = new Utf8JsonReader(_memory.GetSpan(responseAddress, checked((int)length)));
        return JsonElement.ParseValue(ref reader);
    }

    public void Dispose() => _store.Dispose();
}
