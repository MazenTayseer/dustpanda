//! The charts' six-step color scales. Each step has a name, so the legend says what a
//! color means and no item depends on color alone (its size or age is always written too).
//!
//! - size: Dustpanda Disk colors files by how big they are. The steps scale with the scan,
//!   so a 300 GB home folder and a 40 MB project both use the whole ramp.
//! - age: Dustpanda Dev colors projects by how long they have gone untouched.

use super::Palette;
use egui::Color32;

/// A ramp: where its six steps start, and the legend's name for each.
#[derive(Clone, Debug, PartialEq)]
pub struct Ramp {
    /// The five boundaries between the six steps, smallest first.
    bounds: [u64; 5],
    labels: [String; 6],
}

impl Ramp {
    /// The step (0 to 5) a value falls in.
    pub fn step(&self, value: u64) -> usize {
        self.bounds.iter().take_while(|&&b| value >= b).count()
    }

    pub fn labels(&self) -> &[String; 6] {
        &self.labels
    }

    /// The size color of `bytes`.
    pub fn size_color(&self, p: &Palette, bytes: u64) -> Color32 {
        p.size[self.step(bytes)]
    }
}

/// The size steps for a scan of `total` bytes: 2, 5, 10, 20 and 30 of a round unit, where
/// the unit is a power of ten no bigger than a hundredth of the scan: a 306 GB disk reads
/// "Under 2 GB" to "Over 30 GB", a 4 TB one "Under 20 GB" to "Over 300 GB".
pub fn size_steps(total: u64) -> Ramp {
    let mut unit: u64 = 1_000;
    while unit * 1_000 <= total {
        unit *= 10;
    }
    let bounds = [2, 5, 10, 20, 30].map(|n| n * unit);
    let nbsp = '\u{a0}';
    let short = |b: u64| {
        let (n, u) = round(b);
        format!("{n}{nbsp}{u}")
    };
    // The middle steps say "2 to 5", with the unit only where it changes.
    let mut labels: [String; 6] = Default::default();
    labels[0] = format!("Under{nbsp}{}", short(bounds[0]));
    for i in 1..5 {
        let ((a, ua), (b, ub)) = (round(bounds[i - 1]), round(bounds[i]));
        labels[i] = if ua == ub {
            format!("{a} to {b}")
        } else {
            format!("{a}{nbsp}{ua} to {b}{nbsp}{ub}")
        };
    }
    labels[5] = format!("Over{nbsp}{}", short(bounds[4]));
    Ramp { bounds, labels }
}

/// A round number of bytes as a whole number and its unit: 20000 -> (20, "KB").
fn round(bytes: u64) -> (u64, &'static str) {
    let mut unit = 1;
    for name in ["B", "KB", "MB", "GB", "TB"] {
        if bytes < unit * 1000 || name == "TB" {
            return (bytes / unit, name);
        }
        unit *= 1000;
    }
    unreachable!()
}

const DAY: u64 = 24 * 60 * 60;

/// How long ago something was touched, in steps: this week, this month, 3 months,
/// 6 months, a year, 2 years or more.
pub const AGE_STEPS: [&str; 6] = [
    "This week",
    "This month",
    "3 months",
    "6 months",
    "A year",
    "2 years+",
];

/// The age step (0 = this week, 5 = two years or more) of something untouched for `secs`.
pub fn age_step(secs: u64) -> usize {
    [7 * DAY, 31 * DAY, 92 * DAY, 183 * DAY, 2 * 365 * DAY]
        .iter()
        .take_while(|&&b| secs >= b)
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_disk_reads_in_gigabytes() {
        let ramp = size_steps(306_000_000_000);
        assert_eq!(ramp.labels()[0], "Under\u{a0}2\u{a0}GB");
        assert_eq!(ramp.labels()[1], "2 to 5");
        assert_eq!(ramp.labels()[5], "Over\u{a0}30\u{a0}GB");
        assert_eq!(ramp.step(1_000_000_000), 0);
        assert_eq!(ramp.step(2_000_000_000), 1);
        assert_eq!(ramp.step(31_200_000_000), 5);
    }

    #[test]
    fn a_large_disk_uses_the_whole_ramp_too() {
        let ramp = size_steps(4_000_000_000_000);
        assert_eq!(ramp.labels()[0], "Under\u{a0}20\u{a0}GB");
        assert_eq!(ramp.labels()[5], "Over\u{a0}300\u{a0}GB");
        // A 60 GB folder is one of many here, not one of the largest.
        assert_eq!(ramp.step(60_000_000_000), 2);
        let ramp = size_steps(40_000_000_000_000);
        assert_eq!(ramp.labels()[3], "1 to 2");
        assert_eq!(ramp.labels()[2], "500\u{a0}GB to 1\u{a0}TB");
    }

    #[test]
    fn a_small_folder_still_uses_the_whole_ramp() {
        let ramp = size_steps(4_000_000);
        assert_eq!(ramp.step(300_000), 5);
        assert_eq!(ramp.step(1_000), 0);
        assert_eq!(ramp.labels()[0], "Under\u{a0}20\u{a0}KB");
    }

    #[test]
    fn ages_fall_in_their_steps() {
        assert_eq!(age_step(0), 0);
        assert_eq!(age_step(10 * DAY), 1);
        assert_eq!(age_step(100 * DAY), 3);
        assert_eq!(age_step(400 * DAY), 4);
        assert_eq!(age_step(3 * 365 * DAY), 5);
    }
}
