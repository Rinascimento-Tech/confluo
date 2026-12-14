using Confluo.Core.Voice;
using Xunit;

namespace Confluo.Core.Tests;

public sealed class VoicePlaybackPolicyTests
{
    [Fact]
    public void Speed_CyclesAndExposesRates()
    {
        Assert.Equal(VoicePlaybackSpeed.X1_5, VoicePlaybackSpeed.X1.Next());
        Assert.Equal(VoicePlaybackSpeed.X2, VoicePlaybackSpeed.X1_5.Next());
        Assert.Equal(VoicePlaybackSpeed.X1, VoicePlaybackSpeed.X2.Next());
        Assert.Equal("1.5x", VoicePlaybackSpeed.X1_5.ToLabel());
        Assert.Equal(2.0, VoicePlaybackSpeed.X2.ToRate());
    }

    [Fact]
    public void FormatDuration_HandlesEdgeCases()
    {
        Assert.Equal("0:00", VoicePlaybackPolicy.FormatDuration(-1));
        Assert.Equal("0:00", VoicePlaybackPolicy.FormatDuration(double.NaN));
        Assert.Equal("0:09", VoicePlaybackPolicy.FormatDuration(9.8));
        Assert.Equal("2:05", VoicePlaybackPolicy.FormatDuration(125));
        Assert.Equal("1:01:05", VoicePlaybackPolicy.FormatDuration(3665));
    }

    [Fact]
    public void ProgressFraction_ClampsBounds()
    {
        Assert.Equal(0, VoicePlaybackPolicy.ProgressFraction(5, 0));
        Assert.Equal(0.5, VoicePlaybackPolicy.ProgressFraction(5, 10), precision: 3);
        Assert.Equal(1.0, VoicePlaybackPolicy.ProgressFraction(20, 10), precision: 3);
    }
}
