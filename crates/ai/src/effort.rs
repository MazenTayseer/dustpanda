//! How hard a model thinks before it answers, in Claude Code's own levels.

/// How much thought goes into an answer: more takes longer and uses more of the plan.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Effort {
    Low,
    #[default]
    Medium,
    High,
    ExtraHigh,
    Max,
}

impl Effort {
    pub const ALL: [Effort; 5] = [
        Effort::Low,
        Effort::Medium,
        Effort::High,
        Effort::ExtraHigh,
        Effort::Max,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Effort::Low => "Low",
            Effort::Medium => "Medium",
            Effort::High => "High",
            Effort::ExtraHigh => "Extra high",
            Effort::Max => "Max",
        }
    }

    /// What Claude Code calls it.
    pub fn alias(self) -> &'static str {
        match self {
            Effort::Low => "low",
            Effort::Medium => "medium",
            Effort::High => "high",
            Effort::ExtraHigh => "xhigh",
            Effort::Max => "max",
        }
    }
}
