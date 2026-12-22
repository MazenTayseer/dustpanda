//! The models the helper can use, by the aliases Claude Code knows them by: an alias always
//! means that model's newest version.

/// Which model answers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Model {
    /// The one Claude Code picks for the person's plan.
    #[default]
    Default,
    Haiku,
    Sonnet,
    Opus,
    Fable,
}

impl Model {
    pub const ALL: [Model; 5] = [
        Model::Default,
        Model::Haiku,
        Model::Sonnet,
        Model::Opus,
        Model::Fable,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Model::Default => "Default",
            Model::Haiku => "Haiku",
            Model::Sonnet => "Sonnet",
            Model::Opus => "Opus",
            Model::Fable => "Fable",
        }
    }

    /// What Claude Code calls it.
    pub fn alias(self) -> &'static str {
        match self {
            Model::Default => "default",
            Model::Haiku => "haiku",
            Model::Sonnet => "sonnet",
            Model::Opus => "opus",
            Model::Fable => "fable",
        }
    }
}

/// A model's full id as people write it: "claude-opus-5-5-20270101" is "Opus 5.5". An id
/// that isn't built that way is returned as it is.
pub fn display_name(id: &str) -> String {
    let plain = id.split('[').next().unwrap_or(id);
    let Some(rest) = plain.strip_prefix("claude-") else {
        return id.to_owned();
    };
    let mut family = None;
    let mut version = Vec::new();
    for part in rest.split('-') {
        if part.chars().all(|c| c.is_ascii_digit()) {
            // A longer number is the release date.
            if (1..=2).contains(&part.len()) {
                version.push(part);
            }
        } else if family.is_none() {
            family = Some(part);
        }
    }
    let Some(family) = family else {
        return id.to_owned();
    };
    let mut letters = family.chars();
    let name: String = letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default();
    if version.is_empty() {
        name
    } else {
        format!("{name} {}", version.join("."))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_read_as_names() {
        for (id, name) in [
            ("claude-opus-5-5", "Opus 5.5"),
            ("claude-haiku-4-5-20251001", "Haiku 4.5"),
            ("claude-sonnet-5[1m]", "Sonnet 5"),
            ("claude-3-5-sonnet-20241022", "Sonnet 3.5"),
            ("my-own-model", "my-own-model"),
        ] {
            assert_eq!(display_name(id), name);
        }
    }
}
