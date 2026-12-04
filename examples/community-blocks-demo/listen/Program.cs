// listen [seconds]: runs the generated CommunityBlocksDemo and prints what its
// RDS block has decoded, once a second.
using SignalCraft.Generated;

double seconds = args.Length > 0 ? double.Parse(args[0], System.Globalization.CultureInfo.InvariantCulture) : 8;

using var app = new CommunityBlocksDemo();
var rds = app.Rds;
app.Engine.Start();

var started = DateTime.UtcNow;
while ((DateTime.UtcNow - started).TotalSeconds < seconds)
{
    Thread.Sleep(1000);
    Console.WriteLine(
        $"{(DateTime.UtcNow - started).TotalSeconds,5:F1} s  PI {rds.Get<string>("pi"),-4}  PS \"{rds.Get<string>("ps")}\"  " +
        $"PTY {rds.Get<string>("pty")}  groups {rds.Get<double>("groups")}  errors {rds.Get<double>("errors")}  " +
        $"symbol rate {rds.Get<double>("symbol_rate"):F1}  lock {rds.Get<double>("lock"):F2}");
}

Console.WriteLine($"RT \"{rds.Get<string>("rt")}\"");
app.Engine.Stop();
return 0;
