/// Supported voice note playback speeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VoicePlaybackSpeed {
    #[default]
    X1,
    X1_5,
    X2,
}

impl VoicePlaybackSpeed {
    pub fn next(self) -> Self {
        match self {
            Self::X1 => Self::X1_5,
            Self::X1_5 => Self::X2,
            Self::X2 => Self::X1,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::X1 => "1x",
            Self::X1_5 => "1.5x",
            Self::X2 => "2x",
        }
    }

    pub fn rate(self) -> f64 {
        match self {
            Self::X1 => 1.0,
            Self::X1_5 => 1.5,
            Self::X2 => 2.0,
        }
    }
}

pub fn format_duration_secs(seconds: f64) -> String {
    if !seconds.is_finite() || seconds <= 0.0 {
        return "0:00".to_string();
    }
    let total = seconds.floor() as u64;
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let secs = total % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else {
        format!("{minutes}:{secs:02}")
    }
}

pub fn progress_fraction(position_secs: f64, duration_secs: f64) -> f64 {
    if !position_secs.is_finite() || !duration_secs.is_finite() || duration_secs <= 0.0 {
        return 0.0;
    }
    (position_secs / duration_secs).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_cycles_and_exposes_rate() {
        assert_eq!(VoicePlaybackSpeed::X1.next(), VoicePlaybackSpeed::X1_5);
        assert_eq!(VoicePlaybackSpeed::X1_5.next(), VoicePlaybackSpeed::X2);
        assert_eq!(VoicePlaybackSpeed::X2.next(), VoicePlaybackSpeed::X1);
        assert_eq!(VoicePlaybackSpeed::X1_5.label(), "1.5x");
        assert!((VoicePlaybackSpeed::X1_5.rate() - 1.5).abs() < 1e-6);
    }

    #[test]
    fn formats_durations_cleanly() {
        assert_eq!(format_duration_secs(-1.0), "0:00");
        assert_eq!(format_duration_secs(f64::NAN), "0:00");
        assert_eq!(format_duration_secs(9.8), "0:09");
        assert_eq!(format_duration_secs(125.0), "2:05");
        assert_eq!(format_duration_secs(3665.0), "1:01:05");
    }

    #[test]
    fn clamps_progress_fraction() {
        assert_eq!(progress_fraction(5.0, 0.0), 0.0);
        assert!((progress_fraction(5.0, 10.0) - 0.5).abs() < 1e-6);
        assert_eq!(progress_fraction(20.0, 10.0), 1.0);
    }
}
