namespace Community.Tests;

/// <summary>
/// Squelch, sample by sample. Every expected value is worked out from the rule
/// the block states - a sample at or above <c>threshold</c> opens it, and
/// <c>hold</c> samples of quiet in a row mute it - not from what it printed.
/// </summary>
public sealed class SquelchTests
{
    private static Squelch Make(double threshold, double hold)
    {
        var s = new Squelch();
        Assert.True(s.TrySetParameter("threshold", threshold));
        Assert.True(s.TrySetParameter("hold", hold));
        return s;
    }

    [Fact]
    public void Loud_samples_pass_unchanged()
    {
        var s = Make(0.1, 3);
        float[] x = [0.5f, -0.25f, 0.1f, -0.1f, 1f];
        Assert.Equal(x, Harness.Run<float>(s, x));
    }

    [Fact]
    public void Quiet_is_tolerated_for_hold_samples_then_muted()
    {
        // hold 3: the 1st, 2nd and 3rd quiet samples in a row - quiet counts
        // 1, 2, 3 - and the 3rd reaches hold, so it is the first muted one.
        var s = Make(0.1, 3);
        float[] x = [0.5f, 0.01f, 0.02f, 0.03f, 0.04f, 0.05f];
        float[] expected = [0.5f, 0.01f, 0.02f, 0f, 0f, 0f];
        Assert.Equal(expected, Harness.Run<float>(s, x));
    }

    [Fact]
    public void One_loud_sample_reopens_it_at_once()
    {
        var s = Make(0.1, 2);
        float[] x = [0.01f, 0.01f, 0.01f, -0.2f, 0.01f, 0.01f];
        float[] expected = [0.01f, 0f, 0f, -0.2f, 0.01f, 0f];
        Assert.Equal(expected, Harness.Run<float>(s, x));
    }

    [Fact]
    public void The_threshold_is_a_magnitude_and_reaching_it_is_loud()
    {
        var s = Make(0.25, 1);
        float[] x = [-0.25f, 0.24f, 0.25f, -0.3f, -0.2f];
        float[] expected = [-0.25f, 0f, 0.25f, -0.3f, 0f];
        Assert.Equal(expected, Harness.Run<float>(s, x));
    }

    [Fact]
    public void Its_state_carries_across_calls()
    {
        // The same stream in one call and in calls of one sample.
        float[] x = [0.5f, 0.01f, 0.02f, 0.03f, 0.6f, 0.01f, 0.01f, 0.01f, 0.01f];
        float[] whole = Harness.Run<float>(Make(0.1, 3), x);
        float[] split = Harness.Run<float>(Make(0.1, 3), x, chunk: 1);
        Assert.Equal(whole, split);
    }

    [Fact]
    public void Hold_zero_is_no_hold_every_quiet_sample_muted_every_loud_one_passed()
    {
        // In 1.1.4 hold 0 muted everything, loud samples included.
        var s = Make(0.1, 0);
        float[] x = [0.01f, 0.5f, 0.01f, -0.3f, 0.1f, 0.09f];
        Assert.Equal([0f, 0.5f, 0f, -0.3f, 0.1f, 0f], Harness.Run<float>(s, x));
    }

    [Fact]
    public void Input_the_output_has_no_room_for_is_left_for_the_next_call()
    {
        var s = Make(0.1, 3);
        (int consumed, float[] written) = Harness.Call<float>(s, [0.5f, 0.5f, 0.5f, 0.5f], room: 2);
        Assert.Equal(2, consumed);
        Assert.Equal(2, written.Length);
    }

    [Fact]
    public void Defaults_and_settings_read_back()
    {
        var s = new Squelch();
        Assert.Equal(0.02, Harness.Get(s, "threshold"), 6);
        Assert.Equal(480, Harness.Get(s, "hold"));
        Assert.True(s.TrySetParameter("hold", 12.7));
        Assert.Equal(12, Harness.Get(s, "hold"));   // a count of samples, truncated
        Assert.False(s.TrySetParameter("nonsense", 1));
    }

    [Fact]
    public void The_type_describes_itself()
    {
        Assert.Equal("level", Squelch.Category);
        Assert.Equal("Squelch", Squelch.Label);
        Assert.NotEmpty(Squelch.Doc);
        Assert.DoesNotContain(Squelch.Describe().ToArray(), p => p.IsReading);
        Assert.Equal(["threshold", "hold"], Squelch.Describe().ToArray().Select(p => p.Name));
        Assert.Single(Squelch.DescribeInputPorts().ToArray());
        Assert.Single(Squelch.DescribeOutputPorts().ToArray());
    }
}
