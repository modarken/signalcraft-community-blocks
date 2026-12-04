namespace Community.Tests;

/// <summary>
/// Calls a block the way the .NET host does: one <c>Process</c> over
/// <see cref="InteropBuffer"/>s that point at the caller's memory, then reads
/// back what it consumed and produced.
/// </summary>
internal static unsafe class Harness
{
    /// <summary>One call: what was consumed from <paramref name="input"/> and
    /// what was written into <paramref name="room"/> elements of output.</summary>
    public static (int Consumed, TOut[] Output) Call<TOut>(BlockBase block, float[] input, int room)
        where TOut : unmanaged
    {
        var output = new TOut[room];
        fixed (float* x = input)
        fixed (TOut* y = output)
        {
            Span<InteropBuffer> readables = stackalloc InteropBuffer[1];
            Span<InteropBuffer> writables = stackalloc InteropBuffer[1];
            readables[0].Data = x;
            readables[0].Count = input.Length;
            writables[0].Data = y;
            writables[0].Count = room;
            block.Process(readables, writables);
            return (readables[0].Consumed, output[..writables[0].Produced]);
        }
    }

    /// <summary>The whole of <paramref name="input"/>, in calls of
    /// <paramref name="chunk"/>, with as much room as each call's input.</summary>
    public static TOut[] Run<TOut>(BlockBase block, float[] input, int chunk = 4096, int room = -1)
        where TOut : unmanaged
    {
        var all = new List<TOut>(input.Length);
        for (int at = 0; at < input.Length; at += chunk)
        {
            float[] piece = input[at..Math.Min(input.Length, at + chunk)];
            (int consumed, TOut[] written) = Call<TOut>(block, piece, room < 0 ? piece.Length : room);
            Assert.Equal(piece.Length, consumed);
            all.AddRange(written);
        }
        return [.. all];
    }

    public static double Get(BlockBase block, string name)
    {
        Assert.True(block.TryGetParameter(name, out double value), $"{name} is not readable");
        return value;
    }

    public static string Text(BlockBase block, string name)
    {
        Assert.True(block.TryGetParameterString(name, out string value), $"{name} is not readable as text");
        return value;
    }
}
