// make-mpx <file> [seconds] [rate]: an FM multiplex carrying the test station
// (PI 3B2A, "KYOT-FM", RBDS Rock, a line of radio text), raw Float32.
using Community.Tests;

string path = args.Length > 0 ? args[0] : "build/mpx.f32";
double seconds = args.Length > 1 ? double.Parse(args[1], System.Globalization.CultureInfo.InvariantCulture) : 10;
double rate = args.Length > 2 ? double.Parse(args[2], System.Globalization.CultureInfo.InvariantCulture) : 240_000;

var encoder = new RdsEncoder();
float[] mpx = encoder.Multiplex(rate, seconds);

Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(path))!);
using (var file = File.Create(path))
{
    file.Write(System.Runtime.InteropServices.MemoryMarshal.AsBytes(mpx.AsSpan()));
}

Console.WriteLine($"wrote {mpx.Length} samples ({seconds} s at {rate} Hz) to {path}");
Console.WriteLine($"  PI {encoder.Pi:X4}, PS \"{encoder.Ps.Trim()}\", PTY {encoder.Pty}, RT \"{encoder.RadioText}\"");
