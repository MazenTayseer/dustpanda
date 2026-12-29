//! The models the helper can use, by the aliases Claude Code knows them by: an alias always
//! means that model's newest version.

use crate::detect;
use crate::session::Options;
use serde_json::{Value, json};
use std::process::Command;
use std::sync::mpsc::{self, Receiver, TryRecvError};

/// Which model answers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Model {
    /// The one Claude Code picks for the person's plan, until they choose. `Models` tells
    /// which one that is.
    #[default]
    Default,
    Haiku,
    Sonnet,
    Opus,
    Fable,
}

impl Model {
    /// The ones to choose from.
    pub const ALL: [Model; 4] = [Model::Haiku, Model::Sonnet, Model::Opus, Model::Fable];

    pub fn name(self) -> &'static str {
        match self {
            Model::Default => "Claude",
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

/// Which version each model stands for, as far as Claude Code has said.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Models(Vec<(Model, String)>);

impl Models {
    /// Reads Claude Code's answer to `ask`.
    fn parse(line: &str) -> Option<Models> {
        let value: Value = serde_json::from_str(line).ok()?;
        let listed = value.pointer("/response/response/models")?.as_array()?;
        let mut models = Models::default();
        for entry in listed {
            let alias = entry["value"].as_str();
            let model = [Model::Default]
                .into_iter()
                .chain(Model::ALL)
                .find(|model| Some(model.alias()) == alias);
            if let (Some(model), Some(id)) = (model, entry["resolvedModel"].as_str()) {
                models.set(model, id);
            }
        }
        Some(models)
    }

    /// `model` stands for the one with the full id `id`.
    pub fn set(&mut self, model: Model, id: &str) {
        self.0.retain(|(known, _)| *known != model);
        self.0.push((model, display_name(id)));
    }

    /// `model` with its version ("Opus 5.5"), once that is known.
    pub fn version(&self, model: Model) -> Option<&str> {
        let known = self.0.iter().find(|(known, _)| *known == model);
        known.map(|(_, name)| name.as_str())
    }

    /// `model` with its version, or without until that is known.
    pub fn name(&self, model: Model) -> &str {
        self.version(model).unwrap_or(model.name())
    }

    /// The one of `Model::ALL` that `model` is: for the default, the one Claude Code
    /// picks. None while that isn't known, or when it is another one.
    pub fn choice(&self, model: Model) -> Option<Model> {
        let family = self.name(model).split(' ').next();
        Model::ALL
            .into_iter()
            .find(|choice| *choice == model || Some(choice.name()) == family)
    }
}

/// Asking Claude Code for its `Models`, on a thread of its own. It is no question to
/// Claude, so it uses nothing of the person's plan.
pub struct Ask(Receiver<Models>);

impl Ask {
    /// `options` are how a chat would start: the default depends on them.
    pub fn start(options: Options) -> Self {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            if let Some(models) = ask(&options) {
                let _ = tx.send(models);
            }
        });
        Ask(rx)
    }

    /// The answer, once there is one: none in it when Claude Code didn't say.
    pub fn poll(&self) -> Option<Models> {
        match self.0.try_recv() {
            Ok(models) => Some(models),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Models::default()),
        }
    }
}

fn ask(options: &Options) -> Option<Models> {
    std::fs::create_dir_all(&options.cwd).ok()?;
    let mut command = Command::new(&options.claude);
    command.args(options.args()).current_dir(&options.cwd);
    let request = json!({
        "type": "control_request",
        "request_id": "models",
        "request": {"subtype": "initialize"},
    });
    let answer = detect::ask(command, Some(&format!("{request}\n")), detect::TIMEOUT).ok()?;
    answer.said.lines().find_map(Models::parse)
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
    use crate::testing::fake_program;

    const LISTED: &str = r#"{"type":"control_response","response":{"subtype":"success","request_id":"models","response":{"models":[{"value":"default","resolvedModel":"claude-opus-5-6"},{"value":"opus","resolvedModel":"claude-opus-5-6"},{"value":"sonnet","resolvedModel":"claude-sonnet-5-6[1m]"},{"value":"new-one","resolvedModel":"claude-new-1"},{"value":"haiku"}]}}}"#;

    #[test]
    fn the_default_is_named_as_the_model_it_stands_for() {
        let models = Models::parse(LISTED).unwrap();
        assert_eq!(models.name(Model::Default), "Opus 5.6");
        assert_eq!(models.choice(Model::Default), Some(Model::Opus));
        assert_eq!(models.name(Model::Sonnet), "Sonnet 5.6");
        // Listed without its version, or not at all.
        assert_eq!(models.name(Model::Haiku), "Haiku");
        assert_eq!(models.name(Model::Fable), "Fable");
        assert_eq!(models.choice(Model::Fable), Some(Model::Fable));
    }

    #[test]
    fn a_default_that_isnt_known_is_no_choice() {
        let mut models = Models::default();
        assert_eq!(models.version(Model::Default), None);
        assert_eq!(models.choice(Model::Default), None);
        models.set(Model::Default, "my-own-model");
        assert_eq!(models.name(Model::Default), "my-own-model");
        assert_eq!(models.choice(Model::Default), None);
    }

    #[test]
    fn claude_code_is_asked_without_a_question() {
        let dir = tempfile::tempdir().unwrap();
        // Ends when its input does, as the real one.
        let script = format!("cat > asked\ncat <<'END'\n{LISTED}\nEND");
        let options = Options {
            claude: fake_program(dir.path(), "claude", &script),
            cwd: dir.path().join("empty"),
            ..Options::default()
        };
        let models = ask(&options).unwrap();
        assert_eq!(models.name(Model::Default), "Opus 5.6");
        let asked = std::fs::read_to_string(options.cwd.join("asked")).unwrap();
        assert_eq!(asked.lines().count(), 1);
        assert!(asked.contains("control_request"), "{asked}");
    }

    #[test]
    fn a_claude_code_that_doesnt_say_leaves_the_names_as_they_are() {
        let dir = tempfile::tempdir().unwrap();
        let ask = Ask::start(Options {
            claude: fake_program(dir.path(), "claude", "echo no; exit 1"),
            cwd: dir.path().join("empty"),
            ..Options::default()
        });
        let end = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let models = loop {
            if let Some(models) = ask.poll() {
                break models;
            }
            assert!(std::time::Instant::now() < end, "no answer");
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert_eq!(models, Models::default());
    }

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
