namespace Confluo.Core.Voice;

public enum VoicePlaybackSpeed
{
    X1,
    X1_5,
    X2,
}

public static class VoicePlaybackPolicy
{
    public static VoicePlaybackSpeed Next(this VoicePlaybackSpeed speed) => speed switch
    {
        VoicePlaybackSpeed.X1 => VoicePlaybackSpeed.X1_5,
        VoicePlaybackSpeed.X1_5 => VoicePlaybackSpeed.X2,
        _ => VoicePlaybackSpeed.X1,
    };

    public static string ToLabel(this VoicePlaybackSpeed speed) => speed switch
    {
        VoicePlaybackSpeed.X1 => "1x",
        VoicePlaybackSpeed.X1_5 => "1.5x",
        VoicePlaybackSpeed.X2 => "2x",
        _ => "1x",
    };

    public static double ToRate(this VoicePlaybackSpeed speed) => speed switch
    {
        VoicePlaybackSpeed.X1 => 1.0,
        VoicePlaybackSpeed.X1_5 => 1.5,
        VoicePlaybackSpeed.X2 => 2.0,
        _ => 1.0,
    };

    public static string FormatDuration(double seconds)
    {
        if (double.IsNaN(seconds) || double.IsInfinity(seconds) || seconds <= 0)
        {
            return "0:00";
        }

        var total = (long)Math.Floor(seconds);
        var hours = total / 3600;
        var minutes = (total % 3600) / 60;
        var secs = total % 60;
        return hours > 0
            ? $"{hours}:{minutes:00}:{secs:00}"
            : $"{minutes}:{secs:00}";
    }

    public static double ProgressFraction(double positionSeconds, double durationSeconds)
    {
        if (double.IsNaN(positionSeconds) || double.IsNaN(durationSeconds)
            || double.IsInfinity(positionSeconds) || double.IsInfinity(durationSeconds)
            || durationSeconds <= 0)
        {
            return 0;
        }

        return Math.Clamp(positionSeconds / durationSeconds, 0, 1);
    }
}
