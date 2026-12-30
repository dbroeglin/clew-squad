//! Content types of a loaded pack. They carry no subject-specific knowledge.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::Deserialize;

/// The pack manifest, `pack.yaml` (pack format § 3).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub format_version: u32,
    pub id: String,
    pub version: String,
    pub title: String,
    pub language: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub subjects: Vec<String>,
    #[serde(default)]
    pub license: Option<String>,
}

/// A skill from `skills/skills.yaml` (pack format § 4).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Skill {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub prerequisites: Vec<String>,
}

/// A chapter, from its `index.md` (pack format § 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    pub id: String,
    pub path: PathBuf,
    pub title: String,
    /// Markdown after the title.
    pub introduction: String,
    pub skills: Vec<String>,
    pub license: Option<String>,
    /// Exercises in file-name order.
    pub exercises: Vec<Exercise>,
}

/// An exercise (pack format § 6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exercise {
    pub id: String,
    pub path: PathBuf,
    pub title: String,
    /// Markdown between the title and the first part (or the whole body without parts).
    pub statement: String,
    /// Empty for a single-question exercise.
    pub parts: Vec<Part>,
    pub skills: Vec<String>,
    /// IDs of skills or exercises in this pack.
    pub prerequisites: Vec<String>,
    pub difficulty: Option<u8>,
    pub minutes: Option<u32>,
    pub subjects: Vec<String>,
    pub license: Option<String>,
    pub solution: Option<Solution>,
}

/// A part (question) of an exercise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub id: String,
    pub title: String,
    pub body: String,
}

/// The hints and authored solution of an exercise (pack format § 7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Solution {
    pub id: String,
    pub path: PathBuf,
    /// ID of the exercise it belongs to.
    pub exercise: String,
    pub title: String,
    /// The hint ladder in file order.
    pub hints: Vec<Hint>,
    pub authored: Option<AuthoredSolution>,
    pub license: Option<String>,
}

/// One hint of a hint ladder. Its ID is a fragment of the exercise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    pub id: String,
    pub level: HintLevel,
    /// Heading text, for authors.
    pub label: String,
    pub body: String,
}

/// Hint level, from nudge (L1) to near-solution (L4) (POL-HINT-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HintLevel {
    L1,
    L2,
    L3,
    L4,
}

impl HintLevel {
    pub(crate) fn parse(value: &str) -> Option<Self> {
        match value {
            "L1" => Some(Self::L1),
            "L2" => Some(Self::L2),
            "L3" => Some(Self::L3),
            "L4" => Some(Self::L4),
            _ => None,
        }
    }
}

/// The `section=solution` section of a solution file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthoredSolution {
    pub body: String,
    /// Part IDs named by `part=` annotations, in file order.
    pub answered_parts: Vec<String>,
}

/// A loaded pack. Items are resolved by stable ID (ADR-0013).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pack {
    pub root: PathBuf,
    pub manifest: Manifest,
    pub skills: Vec<Skill>,
    /// Chapters in directory-name order.
    pub chapters: Vec<Chapter>,
    pub(crate) index: HashMap<String, ItemIndex>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ItemIndex {
    Skill(usize),
    Chapter(usize),
    Exercise(usize, usize),
    Solution(usize, usize),
}

/// An item found by ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item<'a> {
    Skill(&'a Skill),
    Chapter(&'a Chapter),
    Exercise(&'a Exercise),
    Solution(&'a Solution),
}

/// What a reference resolves to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resolved<'a> {
    Item(Item<'a>),
    Part(&'a Exercise, &'a Part),
    Hint(&'a Exercise, &'a Hint),
}

impl Pack {
    /// Finds an item by its bare ID.
    pub fn item(&self, id: &str) -> Option<Item<'_>> {
        Some(match *self.index.get(id)? {
            ItemIndex::Skill(s) => Item::Skill(&self.skills[s]),
            ItemIndex::Chapter(c) => Item::Chapter(&self.chapters[c]),
            ItemIndex::Exercise(c, e) => Item::Exercise(&self.chapters[c].exercises[e]),
            ItemIndex::Solution(c, e) => {
                Item::Solution(self.chapters[c].exercises[e].solution.as_ref()?)
            }
        })
    }

    /// Finds an exercise by its ID.
    pub fn exercise(&self, id: &str) -> Option<&Exercise> {
        match self.item(id)? {
            Item::Exercise(exercise) => Some(exercise),
            _ => None,
        }
    }

    /// Resolves `item`, `item#fragment` or `<pack-id>:item[#fragment]` within this pack.
    pub fn resolve(&self, reference: &str) -> Option<Resolved<'_>> {
        let local = match reference.split_once(':') {
            Some((pack, rest)) if pack == self.manifest.id => rest,
            Some(_) => return None,
            None => reference,
        };
        let Some((id, fragment)) = local.split_once('#') else {
            return self.item(local).map(Resolved::Item);
        };
        let exercise = self.exercise(id)?;
        if let Some(part) = exercise.parts.iter().find(|p| p.id == fragment) {
            return Some(Resolved::Part(exercise, part));
        }
        let hint = exercise
            .solution
            .as_ref()?
            .hints
            .iter()
            .find(|h| h.id == fragment)?;
        Some(Resolved::Hint(exercise, hint))
    }
}
