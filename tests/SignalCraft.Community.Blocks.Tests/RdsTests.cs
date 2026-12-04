namespace Community.Tests;

/// <summary>
/// Rds, end to end: a multiplex written by <see cref="RdsEncoder"/> goes in,
/// and the station it carries has to come out of the block's readings.
/// </summary>
public sealed class RdsTests
{
    private const double MpxRate = 240_000;

    private static Rds Make(double mpxRate = MpxRate)
    {
        var rds = new Rds();
        Assert.True(rds.TrySetParameter("mpx_rate", mpxRate));
        rds.Start();
        return rds;
    }

    private static Complex32[] Decode(Rds rds, float[] mpx) =>
        Harness.Run<Complex32>(rds, mpx, chunk: 8192, room: 8192);

    [Fact]
    public void Decodes_the_station_from_a_clean_multiplex()
    {
        var encoder = new RdsEncoder();
        var rds = Make();
        Decode(rds, encoder.Multiplex(MpxRate, seconds: 8));

        Assert.Equal("3B2A", Harness.Text(rds, "pi"));
        Assert.Equal("KYOT-FM", Harness.Text(rds, "ps"));
        Assert.Equal("Rock", Harness.Text(rds, "pty"));                 // RBDS PTY 5
        Assert.Equal(encoder.RadioText, Harness.Text(rds, "rt"));

        Assert.True(Harness.Get(rds, "groups") >= 40, $"groups {Harness.Get(rds, "groups")}");
        Assert.InRange(Harness.Get(rds, "symbol_rate"), 1187.5 * 0.99, 1187.5 * 1.01);
        Assert.True(Harness.Get(rds, "lock") > 0.5, $"lock {Harness.Get(rds, "lock")}");
        Assert.True(Harness.Get(rds, "level") > 0, "no subcarrier level");
    }

    [Theory]
    [InlineData(240_000)]
    [InlineData(192_000)]
    [InlineData(480_000)]
    public void A_clean_multiplex_decodes_with_no_block_errors(double mpxRate)
    {
        // Until 2.0.0 the timing loop's error had the wrong sign and the
        // sampling instant slipped a whole bit every few hundred, costing
        // about a quarter of all groups - 39 block errors in 8 s of this
        // signal. A clean signal has no reason to lose a single block.
        var rds = Make(mpxRate);
        Decode(rds, new RdsEncoder().Multiplex(mpxRate, seconds: 8));

        Assert.Equal(0, Harness.Get(rds, "errors"));
        Assert.Equal(0, Harness.Get(rds, "flips"));
        // On the real axis, inside the -1 .. 1 the reading declares.
        Assert.InRange(Harness.Get(rds, "lock"), 0.8, 1.0);
        // 8 s is 9500 bits, 91 groups of 104; the first one begins wherever
        // the synchroniser first finds a block A.
        Assert.True(Harness.Get(rds, "groups") >= 89, $"groups {Harness.Get(rds, "groups")}");
    }

    [Fact]
    public void Decodes_at_another_multiplex_rate()
    {
        // 192 kHz: decimation 8, about 20.2 samples a symbol.
        var rds = Make(192_000);
        Decode(rds, new RdsEncoder().Multiplex(192_000, seconds: 8));
        Assert.Equal("KYOT-FM", Harness.Text(rds, "ps"));
        Assert.Equal("3B2A", Harness.Text(rds, "pi"));
    }

    [Fact]
    public void Decodes_through_noise()
    {
        var rds = Make();
        Decode(rds, new RdsEncoder().Multiplex(MpxRate, seconds: 10, noiseSeed: 7, noise: 0.05));
        Assert.Equal("KYOT-FM", Harness.Text(rds, "ps"));
    }

    [Fact]
    public void The_symbols_settle_on_the_real_axis()
    {
        // Two dots, carrier and timing both locked: across the last second of
        // symbols the in-phase half is far bigger than the quadrature half.
        var rds = Make();
        Complex32[] symbols = Decode(rds, new RdsEncoder().Multiplex(MpxRate, seconds: 6));

        // About 1187.5 a second, less what the loops take to fill.
        Assert.InRange(symbols.Length, 6 * 1187 - 300, 6 * 1188);
        Complex32[] last = symbols[^1187..];
        double inPhase = last.Average(s => Math.Abs(s.Real));
        double quadrature = last.Average(s => Math.Abs(s.Imag));
        Assert.True(inPhase > 5 * quadrature, $"|I| {inPhase:F3}, |Q| {quadrature:F3}");
    }

    [Fact]
    public void Noise_alone_decodes_nothing()
    {
        var rds = Make();
        var random = new Random(3);
        float[] noise = new float[(int)(MpxRate * 4)];
        for (int i = 0; i < noise.Length; i++) noise[i] = (float)((random.NextDouble() * 2) - 1) * 0.2f;
        Decode(rds, noise);

        Assert.Equal(0, Harness.Get(rds, "groups"));
        Assert.Equal("", Harness.Text(rds, "pi"));
        Assert.Equal("", Harness.Text(rds, "ps"));
        Assert.Equal("", Harness.Text(rds, "rt"));
    }

    [Fact]
    public void A_new_radio_text_flag_clears_the_old_text()
    {
        var rds = Make();
        Decode(rds, new RdsEncoder { RadioText = "First song, a long title that fills the line" }
            .Multiplex(MpxRate, seconds: 8));
        Assert.Equal("First song, a long title that fills the line", Harness.Text(rds, "rt"));

        Decode(rds, new RdsEncoder { RadioText = "Second", RadioTextFlag = 1 }
            .Multiplex(MpxRate, seconds: 6));
        Assert.Equal("Second", Harness.Text(rds, "rt"));
    }

    [Fact]
    public void Start_forgets_the_previous_station()
    {
        var rds = Make();
        Decode(rds, new RdsEncoder().Multiplex(MpxRate, seconds: 8));
        Assert.Equal("KYOT-FM", Harness.Text(rds, "ps"));

        rds.Start();
        Assert.Equal("", Harness.Text(rds, "ps"));
        Assert.Equal("", Harness.Text(rds, "pi"));
        Assert.Equal(0, Harness.Get(rds, "groups"));
    }

    [Fact]
    public void Mpx_rate_is_read_back_and_a_rate_too_low_for_57_kHz_is_refused()
    {
        var rds = new Rds();
        Assert.Equal(480_000, Harness.Get(rds, "mpx_rate"));
        Assert.Equal(1187.5, Harness.Get(rds, "symbol_rate"), 6);

        Assert.True(rds.TrySetParameter("mpx_rate", 250_000));
        Assert.Equal(250_000, Harness.Get(rds, "mpx_rate"));
        Assert.Equal(1187.5, Harness.Get(rds, "symbol_rate"), 6);

        Assert.False(rds.TrySetParameter("mpx_rate", 100_000));
        Assert.Equal(250_000, Harness.Get(rds, "mpx_rate"));
    }

    [Fact]
    public void The_type_describes_itself()
    {
        Assert.Equal("modulation", Rds.Category);
        string[] settings = Rds.Describe().ToArray().Select(p => p.Name).ToArray();
        Assert.Equal(
            ["pi", "ps", "rt", "pty", "groups", "errors", "level", "symbol_rate", "lock", "flips",
             "mpx_rate", "costas_bandwidth", "timing_bandwidth"],
            settings);
        // What the block reports is a reading, which nothing may set; the
        // three loop settings are settings.
        string[] readings = Rds.Describe().ToArray().Where(p => p.IsReading).Select(p => p.Name).ToArray();
        Assert.Equal(
            ["pi", "ps", "rt", "pty", "groups", "errors", "level", "symbol_rate", "lock", "flips"],
            readings);
        Assert.Equal("RDS", Rds.Label);
        Assert.StartsWith("Decodes the RDS subcarrier", Rds.Doc);        Assert.Single(Rds.DescribeInputPorts().ToArray());
        Assert.Single(Rds.DescribeOutputPorts().ToArray());
    }
}
