// listen [seconds]: runs the generated CommunityBlocksDemo and prints what its
// RDS block has decoded, once a second.
using SignalCraft;
using SignalCraft.Generated;

double seconds = args.Length > 0 ? double.Parse(args[0], System.Globalization.CultureInfo.InvariantCulture) : 8;

using var app = new CommunityBlocksDemo();
// A block made from a package is reached through the engine's proxy, which
// reads a setting by its type.
var rds = (NativeBlockProxy)app.Rds;
app.Engine.Start();

var started = DateTime.UtcNow;
while ((DateTime.UtcNow - started).TotalSeconds < seconds)
{
    Thread.Sleep(1000);
    Console.WriteLine(
        $"{(DateTime.UtcNow - started).TotalSeconds,5:F1} s  PI {rds.GetString("pi"),-4}  PS \"{rds.GetString("ps")}\"  " +
        $"PTY {rds.GetString("pty")}  groups {rds.GetDouble("groups")}  errors {rds.GetDouble("errors")}  " +
        $"symbol rate {rds.GetDouble("symbol_rate"):F1}  lock {rds.GetDouble("lock"):F2}");
}

Console.WriteLine($"RT \"{rds.GetString("rt")}\"");
app.Engine.Stop();
return 0;
