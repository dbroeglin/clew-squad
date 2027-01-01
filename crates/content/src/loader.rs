//! Loads a pack directory into content types (pack format v0, `docs/content/pack-format.md`).

use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::error::{ErrorKind, LoadError, Location, PackError};
use crate::frontmatter::{self, Document};
use crate::markdown::{self, Annotation, Heading};
use crate::model::{
    AuthoredSolution, Chapter, Exercise, Hint, HintLevel, ItemIndex, Manifest, Pack, Part, Skill,
    Solution,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChapterFrontMatter {
    id: String,
    #[serde(default)]
    skills: Vec<String>,
    #[serde(default)]
    license: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExerciseFrontMatter {
    id: String,
    #[serde(default)]
    skills: Vec<String>,
    #[serde(default)]
    prerequisites: Vec<String>,
    #[serde(default)]
    difficulty: Option<u8>,
    #[serde(default)]
    minutes: Option<u32>,
    #[serde(default)]
    subjects: Vec<String>,
    #[serde(default)]
    license: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SolutionFrontMatter {
    id: String,
    exercise: String,
    #[serde(default)]
    license: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SkillsFile {
    skills: Vec<Skill>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Skill,
    Chapter,
    Exercise,
    Solution,
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Kind::Skill => "skill",
            Kind::Chapter => "chapter",
            Kind::Exercise => "exercise",
            Kind::Solution => "solution",
        })
    }
}

/// Where an item's front matter is, to report errors on a key's line.
struct Origin {
    path: PathBuf,
    yaml: String,
    yaml_line: usize,
}

impl Origin {
    fn key(&self, key: &str) -> Location {
        Location::line(
            &self.path,
            frontmatter::key_line(&self.yaml, self.yaml_line, key),
        )
    }
}

struct ChapterDraft {
    chapter: Chapter,
    origin: Origin,
    exercises: Vec<ExerciseDraft>,
}

struct ExerciseDraft {
    exercise: Exercise,
    origin: Origin,
    part_lines: Vec<usize>,
    /// A part heading was rejected, so `part=` references cannot be checked reliably.
    parts_incomplete: bool,
}

struct SolutionDraft {
    solution: Solution,
    origin: Origin,
    hint_lines: Vec<usize>,
    part_refs: Vec<(String, usize)>,
}

struct Body<'a> {
    text: &'a str,
    first_line: usize,
    headings: Vec<Heading>,
}

impl Body<'_> {
    fn line(&self, offset: usize) -> usize {
        markdown::line_of(self.text, self.first_line, offset)
    }

    fn slice(&self, start: usize, end: usize) -> String {
        trim_blank_lines(&self.text[start..end])
    }
}

/// Loads the pack in directory `root`. Fails with every error found if the pack breaks a format rule.
pub fn load_pack(root: impl AsRef<Path>) -> Result<Pack, LoadError> {
    let root = root.as_ref();
    let mut loader = Loader {
        errors: Vec::new(),
        incomplete: false,
    };
    if !root.is_dir() {
        loader.error(
            ErrorKind::Io,
            Location::path(root),
            "pack directory not found",
        );
        return Err(loader.into_error());
    }

    for (name, path, is_dir) in loader.list(root) {
        let message = match (name.as_str(), is_dir) {
            // `manifest` reports a `pack.yaml` that is not a file.
            ("pack.yaml", _) | ("skills", true) | ("chapters", true) => continue,
            ("skills" | "chapters", false) => "must be a directory",
            _ => "unexpected entry in the pack directory",
        };
        loader.error(ErrorKind::Layout, Location::path(&path), message);
    }

    let manifest = loader.manifest(&root.join("pack.yaml"));
    let skills_path = root.join("skills").join("skills.yaml");
    let (skills, skills_yaml) = loader.skills(&skills_path);
    let mut chapters = Vec::new();
    let mut solutions = Vec::new();
    let chapters_dir = root.join("chapters");
    if chapters_dir.is_dir() {
        for (_, path, is_dir) in loader.list(&chapters_dir) {
            if is_dir {
                loader.chapter(&path, &mut chapters, &mut solutions);
            } else {
                loader.error(
                    ErrorKind::Layout,
                    Location::path(&path),
                    "unexpected file in `chapters/`; items belong in a chapter directory",
                );
            }
        }
    }

    let ids = loader.register_ids(&skills, &skills_path, &skills_yaml, &chapters, &solutions);
    loader.attach_solutions(&mut chapters, solutions, &ids);
    loader.check_references(&skills, &skills_path, &skills_yaml, &chapters, &ids);

    let Some(manifest) = manifest else {
        return Err(loader.into_error());
    };
    if !loader.errors.is_empty() {
        return Err(loader.into_error());
    }
    Ok(build_pack(root, manifest, skills, chapters))
}

fn build_pack(
    root: &Path,
    manifest: Manifest,
    skills: Vec<Skill>,
    drafts: Vec<ChapterDraft>,
) -> Pack {
    let mut index = HashMap::new();
    for (s, skill) in skills.iter().enumerate() {
        index.insert(skill.id.clone(), ItemIndex::Skill(s));
    }
    let chapters = drafts
        .into_iter()
        .enumerate()
        .map(|(c, draft)| {
            index.insert(draft.chapter.id.clone(), ItemIndex::Chapter(c));
            let exercises = draft
                .exercises
                .into_iter()
                .enumerate()
                .map(|(e, exercise)| {
                    let exercise = exercise.exercise;
                    index.insert(exercise.id.clone(), ItemIndex::Exercise(c, e));
                    if let Some(solution) = &exercise.solution {
                        index.insert(solution.id.clone(), ItemIndex::Solution(c, e));
                    }
                    exercise
                })
                .collect();
            Chapter {
                exercises,
                ..draft.chapter
            }
        })
        .collect();
    Pack {
        root: root.to_path_buf(),
        manifest,
        skills,
        chapters,
        index,
    }
}

struct Loader {
    errors: Vec<PackError>,
    /// An item could not be loaded, so an unknown ID may only be a consequence of that error.
    incomplete: bool,
}

impl Loader {
    fn into_error(self) -> LoadError {
        LoadError {
            errors: self.errors,
        }
    }

    fn error(&mut self, kind: ErrorKind, location: Location, message: impl Into<String>) {
        self.errors.push(PackError {
            kind,
            location,
            message: message.into(),
            related: None,
        });
    }

    fn error_with(
        &mut self,
        kind: ErrorKind,
        location: Location,
        message: impl Into<String>,
        related: Location,
    ) {
        self.errors.push(PackError {
            kind,
            location,
            message: message.into(),
            related: Some(related),
        });
    }

    // ---- Files and layout ----

    fn read(&mut self, path: &Path) -> Option<String> {
        match fs::read(path) {
            Err(error) => {
                self.error(
                    ErrorKind::Io,
                    Location::path(path),
                    format!("cannot read file: {error}"),
                );
                None
            }
            Ok(bytes) => match String::from_utf8(bytes) {
                Ok(text) => Some(text),
                Err(_) => {
                    self.error(
                        ErrorKind::Io,
                        Location::path(path),
                        "file is not valid UTF-8",
                    );
                    None
                }
            },
        }
    }

    /// Entries of `dir` as `(name, path, is_dir)`, sorted by name byte by byte.
    fn list(&mut self, dir: &Path) -> Vec<(String, PathBuf, bool)> {
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(error) => {
                self.error(
                    ErrorKind::Io,
                    Location::path(dir),
                    format!("cannot read directory: {error}"),
                );
                return Vec::new();
            }
        };
        let mut list = Vec::new();
        for entry in entries {
            let entry = match entry {
                Ok(entry) => entry,
                Err(error) => {
                    self.error(
                        ErrorKind::Io,
                        Location::path(dir),
                        format!("cannot read directory: {error}"),
                    );
                    continue;
                }
            };
            let path = entry.path();
            let Ok(name) = entry.file_name().into_string() else {
                self.error(
                    ErrorKind::Layout,
                    Location::path(&path),
                    "file name is not valid UTF-8",
                );
                continue;
            };
            match fs::metadata(&path) {
                Ok(metadata) => list.push((name, path, metadata.is_dir())),
                Err(error) => self.error(
                    ErrorKind::Io,
                    Location::path(&path),
                    format!("cannot read file metadata: {error}"),
                ),
            }
        }
        list.sort_by(|a, b| a.0.cmp(&b.0));
        list
    }

    fn chapter(
        &mut self,
        dir: &Path,
        chapters: &mut Vec<ChapterDraft>,
        solutions: &mut Vec<SolutionDraft>,
    ) {
        let mut index = None;
        let mut has_index = false;
        let mut exercises = Vec::new();
        for (name, path, is_dir) in self.list(dir) {
            if is_dir {
                self.error(
                    ErrorKind::Layout,
                    Location::path(&path),
                    "a chapter directory must not contain subdirectories",
                );
            } else if name == "index.md" {
                has_index = true;
                index = self.parse_chapter(&path);
            } else if name.ends_with(".solution.md") {
                solutions.extend(self.parse_solution(&path));
            } else if name.ends_with(".md") {
                match self.parse_exercise(&path) {
                    Some(exercise) => exercises.push(exercise),
                    None => self.incomplete = true,
                }
            }
        }
        if !has_index {
            self.error(
                ErrorKind::Layout,
                Location::path(dir),
                "chapter directory has no `index.md`",
            );
        }
        match index {
            Some((chapter, origin)) => chapters.push(ChapterDraft {
                chapter,
                origin,
                exercises,
            }),
            None => self.incomplete = true,
        }
    }

    // ---- YAML files ----

    fn yaml<T: DeserializeOwned>(
        &mut self,
        path: &Path,
        yaml: &str,
        first_line: usize,
    ) -> Option<T> {
        match frontmatter::parse(yaml, first_line) {
            Ok(value) => Some(value),
            Err((line, message)) => {
                self.error(ErrorKind::FrontMatter, Location::line(path, line), message);
                None
            }
        }
    }

    fn manifest(&mut self, path: &Path) -> Option<Manifest> {
        if !path.is_file() {
            self.error(
                ErrorKind::Layout,
                Location::path(path),
                "missing pack manifest `pack.yaml`",
            );
            return None;
        }
        let text = self.read(path)?;
        let manifest: Manifest = self.yaml(path, &text, 1)?;
        let at = |key| Location::line(path, frontmatter::key_line(&text, 1, key));
        if manifest.format_version != 0 {
            self.error(
                ErrorKind::InvalidValue,
                at("format_version"),
                format!(
                    "unsupported `format_version` {}; this loader reads format 0",
                    manifest.format_version
                ),
            );
        }
        if !is_pack_id(&manifest.id) {
            self.error(
                ErrorKind::InvalidId,
                at("id"),
                format!(
                    "pack ID `{}` must match `[a-z0-9-]+(\\.[a-z0-9-]+)*`",
                    manifest.id
                ),
            );
        }
        Some(manifest)
    }

    fn skills(&mut self, path: &Path) -> (Vec<Skill>, String) {
        if !path.is_file() {
            return (Vec::new(), String::new());
        }
        let Some(text) = self.read(path) else {
            self.incomplete = true;
            return (Vec::new(), String::new());
        };
        match self.yaml::<SkillsFile>(path, &text, 1) {
            Some(file) => (file.skills, text),
            None => {
                self.incomplete = true;
                (Vec::new(), text)
            }
        }
    }

    // ---- Markdown items ----

    fn read_markdown(&mut self, path: &Path) -> Option<String> {
        let text = self.read(path)?;
        Some(if text.contains("\r\n") {
            text.replace("\r\n", "\n")
        } else {
            text
        })
    }

    fn document<'t, T: DeserializeOwned>(
        &mut self,
        path: &Path,
        text: &'t str,
    ) -> Option<(Document<'t>, T, Origin)> {
        let doc = match frontmatter::split(text) {
            Ok(doc) => doc,
            Err((line, message)) => {
                self.error(ErrorKind::FrontMatter, Location::line(path, line), message);
                return None;
            }
        };
        let front_matter = self.yaml(path, doc.yaml, doc.yaml_line)?;
        let origin = Origin {
            path: path.to_path_buf(),
            yaml: doc.yaml.to_string(),
            yaml_line: doc.yaml_line,
        };
        Some((doc, front_matter, origin))
    }

    /// Scans the body and checks the title rules shared by every item (§ 2).
    fn body<'t>(&mut self, path: &Path, doc: &Document<'t>) -> Option<Body<'t>> {
        let scan = markdown::scan(doc.body, doc.body_line);
        for (line, message) in scan.structure_errors {
            self.error(ErrorKind::Structure, Location::line(path, line), message);
        }
        for (line, message) in scan.annotation_errors {
            self.error(ErrorKind::Annotation, Location::line(path, line), message);
        }
        let body = Body {
            text: doc.body,
            first_line: doc.body_line,
            headings: scan.headings,
        };
        match body.headings.first() {
            Some(heading) if heading.level == 1 => {}
            Some(heading) => {
                self.error(
                    ErrorKind::Structure,
                    Location::line(path, heading.line),
                    "the first heading must be the level-1 title",
                );
                return None;
            }
            None => {
                self.error(
                    ErrorKind::Structure,
                    Location::line(path, doc.body_line),
                    "missing level-1 title heading",
                );
                return None;
            }
        }
        for heading in body.headings.iter().skip(1).filter(|h| h.level == 1) {
            self.error(
                ErrorKind::Structure,
                Location::line(path, heading.line),
                "only one level-1 heading is allowed",
            );
        }
        self.blank_only(path, &body, 0, body.headings[0].start, "before the title");
        self.annotation(path, &body.headings[0], &[]);
        Some(body)
    }

    fn blank_only(&mut self, path: &Path, body: &Body, start: usize, end: usize, place: &str) {
        if let Some(offset) = markdown::first_unclaimed(&body.text[start..end]) {
            self.error(
                ErrorKind::Structure,
                Location::line(path, body.line(start + offset)),
                format!(
                    "unexpected content {place}; only blank lines and author notes are allowed here"
                ),
            );
        }
    }

    /// Checks a heading's annotation against the keys allowed on it, as `(key, required)`.
    /// Returns its pairs (empty if none), or `None` if it is invalid.
    fn annotation(
        &mut self,
        path: &Path,
        heading: &Heading,
        allowed: &[(&str, bool)],
    ) -> Option<Vec<(String, String)>> {
        let location = Location::line(path, heading.line);
        let pairs = match &heading.annotation {
            Annotation::Invalid => return None,
            Annotation::None => Vec::new(),
            Annotation::Valid(_) if allowed.is_empty() => {
                self.error(
                    ErrorKind::Annotation,
                    location,
                    "misplaced annotation: this heading takes no annotation",
                );
                return None;
            }
            Annotation::Valid(pairs) => pairs.clone(),
        };
        let mut valid = true;
        for (key, _) in &pairs {
            if !allowed.iter().any(|(allowed, _)| allowed == key) {
                self.error(
                    ErrorKind::Annotation,
                    location.clone(),
                    format!("annotation key `{key}` is not allowed on this heading"),
                );
                valid = false;
            }
        }
        for (key, required) in allowed {
            if *required && !pairs.iter().any(|(k, _)| k == key) {
                self.error(
                    ErrorKind::Annotation,
                    location.clone(),
                    format!("this heading must carry an annotation with `{key}=`"),
                );
                valid = false;
            }
        }
        valid.then_some(pairs)
    }

    fn fragment_id(&mut self, path: &Path, heading: &Heading, id: &str) -> bool {
        let valid = is_item_id(id);
        if !valid {
            self.error(
                ErrorKind::InvalidId,
                Location::line(path, heading.line),
                format!("ID `{id}` must match `[a-z0-9-]+`"),
            );
        }
        valid
    }

    fn parse_chapter(&mut self, path: &Path) -> Option<(Chapter, Origin)> {
        let text = self.read_markdown(path)?;
        let (doc, front_matter, origin) = self.document::<ChapterFrontMatter>(path, &text)?;
        let body = self.body(path, &doc)?;
        for heading in &body.headings[1..] {
            self.annotation(path, heading, &[]);
        }
        let chapter = Chapter {
            id: front_matter.id,
            path: path.to_path_buf(),
            title: body.headings[0].title.clone(),
            introduction: body.slice(body.headings[0].end, body.text.len()),
            skills: front_matter.skills,
            license: front_matter.license,
            exercises: Vec::new(),
        };
        Some((chapter, origin))
    }

    fn parse_exercise(&mut self, path: &Path) -> Option<ExerciseDraft> {
        let text = self.read_markdown(path)?;
        let (doc, front_matter, origin) = self.document::<ExerciseFrontMatter>(path, &text)?;
        if front_matter
            .difficulty
            .is_some_and(|d| !(1..=5).contains(&d))
        {
            self.error(
                ErrorKind::InvalidValue,
                origin.key("difficulty"),
                "`difficulty` must be an integer from 1 to 5",
            );
        }
        if front_matter.minutes == Some(0) {
            self.error(
                ErrorKind::InvalidValue,
                origin.key("minutes"),
                "`minutes` must be a positive integer",
            );
        }
        let body = self.body(path, &doc)?;
        let headings = &body.headings;
        let has_parts = headings.iter().skip(1).any(|h| {
            h.level == 2
                && matches!(&h.annotation, Annotation::Valid(pairs) if pairs.iter().any(|(k, _)| k == "id"))
        });

        let mut parts: Vec<Part> = Vec::new();
        let mut part_lines = Vec::new();
        let mut parts_incomplete = false;
        let mut statement_end = body.text.len();
        for (i, heading) in headings.iter().enumerate().skip(1) {
            match heading.level {
                1 => {}
                2 => {
                    if has_parts {
                        statement_end = statement_end.min(heading.start);
                    }
                    let Some(pairs) = self.annotation(path, heading, &[("id", has_parts)]) else {
                        parts_incomplete = true;
                        continue;
                    };
                    let Some(id) = value(&pairs, "id") else {
                        parts_incomplete |= has_parts;
                        continue;
                    };
                    if !self.fragment_id(path, heading, id) {
                        parts_incomplete = true;
                        continue;
                    }
                    if let Some(first) = parts.iter().position(|p| p.id == id) {
                        self.error_with(
                            ErrorKind::DuplicateId,
                            Location::line(path, heading.line),
                            format!(
                                "duplicate part ID `{id}`, already used at {}",
                                Location::line(path, part_lines[first])
                            ),
                            Location::line(path, part_lines[first]),
                        );
                        continue;
                    }
                    let end = headings[i + 1..]
                        .iter()
                        .find(|h| h.level <= 2)
                        .map_or(body.text.len(), |h| h.start);
                    parts.push(Part {
                        id: id.to_string(),
                        title: heading.title.clone(),
                        body: body.slice(heading.end, end),
                    });
                    part_lines.push(heading.line);
                }
                _ => {
                    self.annotation(path, heading, &[]);
                }
            }
        }

        let exercise = Exercise {
            id: front_matter.id,
            path: path.to_path_buf(),
            title: headings[0].title.clone(),
            statement: body.slice(headings[0].end, statement_end),
            parts,
            skills: front_matter.skills,
            prerequisites: front_matter.prerequisites,
            difficulty: front_matter.difficulty,
            minutes: front_matter.minutes,
            subjects: front_matter.subjects,
            license: front_matter.license,
            solution: None,
        };
        Some(ExerciseDraft {
            exercise,
            origin,
            part_lines,
            parts_incomplete,
        })
    }

    fn parse_solution(&mut self, path: &Path) -> Option<SolutionDraft> {
        let text = self.read_markdown(path)?;
        let (doc, front_matter, origin) = self.document::<SolutionFrontMatter>(path, &text)?;
        let body = self.body(path, &doc)?;
        let headings = &body.headings;
        let len = body.text.len();
        let sections: Vec<usize> = (1..headings.len())
            .filter(|&i| headings[i].level == 2)
            .collect();
        let first_section = sections.first().map_or(len, |&i| headings[i].start);
        self.blank_only(
            path,
            &body,
            headings[0].end,
            first_section,
            "between the title and the first section",
        );

        let mut seen_sections: Vec<String> = Vec::new();
        let mut hints = Vec::new();
        let mut hint_lines = Vec::new();
        let mut authored = None;
        let mut part_refs = Vec::new();
        for (n, &s) in sections.iter().enumerate() {
            let heading = &headings[s];
            let next = sections.get(n + 1).copied().unwrap_or(headings.len());
            let end = headings.get(next).map_or(len, |h| h.start);
            let inner = &headings[s + 1..next];
            let Some(pairs) = self.annotation(path, heading, &[("section", true)]) else {
                continue;
            };
            let Some(section) = value(&pairs, "section") else {
                continue;
            };
            if !matches!(section, "hints" | "solution") {
                self.error(
                    ErrorKind::InvalidValue,
                    Location::line(path, heading.line),
                    format!("`section` must be `hints` or `solution`, not `{section}`"),
                );
                continue;
            }
            if seen_sections.iter().any(|s| s == section) {
                self.error(
                    ErrorKind::Structure,
                    Location::line(path, heading.line),
                    format!("section `{section}` appears more than once"),
                );
                continue;
            }
            seen_sections.push(section.to_string());
            if section == "hints" {
                self.hints(
                    path,
                    &body,
                    inner,
                    (heading.end, end),
                    &mut hints,
                    &mut hint_lines,
                );
            } else {
                let mut answered_parts = Vec::new();
                for sub in inner {
                    if sub.level == 3 {
                        let pairs = self.annotation(path, sub, &[("part", false)]);
                        if let Some(part) = pairs.as_deref().and_then(|p| value(p, "part")) {
                            answered_parts.push(part.to_string());
                            part_refs.push((part.to_string(), sub.line));
                        }
                    } else if sub.level > 3 {
                        self.annotation(path, sub, &[]);
                    }
                }
                authored = Some(AuthoredSolution {
                    body: body.slice(heading.end, end),
                    answered_parts,
                });
            }
        }

        let solution = Solution {
            id: front_matter.id,
            path: path.to_path_buf(),
            exercise: front_matter.exercise,
            title: headings[0].title.clone(),
            hints,
            authored,
            license: front_matter.license,
        };
        Some(SolutionDraft {
            solution,
            origin,
            hint_lines,
            part_refs,
        })
    }

    fn hints(
        &mut self,
        path: &Path,
        body: &Body,
        inner: &[Heading],
        (start, end): (usize, usize),
        hints: &mut Vec<Hint>,
        hint_lines: &mut Vec<usize>,
    ) {
        let first_hint = inner.iter().find(|h| h.level == 3).map_or(end, |h| h.start);
        self.blank_only(
            path,
            body,
            start,
            first_hint,
            "between the hints heading and the first hint",
        );
        let mut previous: Option<HintLevel> = None;
        for (k, heading) in inner.iter().enumerate() {
            if heading.level != 3 {
                if heading.level > 3 {
                    self.annotation(path, heading, &[]);
                }
                continue;
            }
            let Some(pairs) = self.annotation(path, heading, &[("id", true), ("level", true)])
            else {
                continue;
            };
            let (Some(id), Some(level)) = (value(&pairs, "id"), value(&pairs, "level")) else {
                continue;
            };
            if !self.fragment_id(path, heading, id) {
                continue;
            }
            let Some(level) = HintLevel::parse(level) else {
                self.error(
                    ErrorKind::InvalidValue,
                    Location::line(path, heading.line),
                    format!("hint `level` must be L1, L2, L3 or L4, not `{level}`"),
                );
                continue;
            };
            if let Some(previous) = previous
                && level < previous
            {
                self.error(
                    ErrorKind::Structure,
                    Location::line(path, heading.line),
                    format!(
                        "hint level {level:?} follows {previous:?}; levels must not decrease along the ladder"
                    ),
                );
            }
            previous = Some(level);
            let hint_end = inner[k + 1..]
                .iter()
                .find(|h| h.level <= 3)
                .map_or(end, |h| h.start);
            hints.push(Hint {
                id: id.to_string(),
                level,
                label: heading.title.clone(),
                body: body.slice(heading.end, hint_end),
            });
            hint_lines.push(heading.line);
        }
    }

    // ---- Cross-item checks ----

    /// Checks item ID patterns and pack-wide uniqueness. Returns each ID's first definition.
    fn register_ids(
        &mut self,
        skills: &[Skill],
        skills_path: &Path,
        skills_yaml: &str,
        chapters: &[ChapterDraft],
        solutions: &[SolutionDraft],
    ) -> HashMap<String, (Kind, Location)> {
        let mut ids = HashMap::new();
        for (n, skill) in skills.iter().enumerate() {
            let location = skill_location(skills, n, skills_path, skills_yaml);
            self.register(&mut ids, &skill.id, Kind::Skill, location);
        }
        for draft in chapters {
            self.register(
                &mut ids,
                &draft.chapter.id,
                Kind::Chapter,
                draft.origin.key("id"),
            );
            for exercise in &draft.exercises {
                self.register(
                    &mut ids,
                    &exercise.exercise.id,
                    Kind::Exercise,
                    exercise.origin.key("id"),
                );
            }
        }
        for draft in solutions {
            self.register(
                &mut ids,
                &draft.solution.id,
                Kind::Solution,
                draft.origin.key("id"),
            );
        }
        ids
    }

    fn register(
        &mut self,
        ids: &mut HashMap<String, (Kind, Location)>,
        id: &str,
        kind: Kind,
        location: Location,
    ) {
        if !is_item_id(id) {
            self.error(
                ErrorKind::InvalidId,
                location.clone(),
                format!("ID `{id}` must match `[a-z0-9-]+`"),
            );
        }
        if let Some((_, first)) = ids.get(id) {
            let first = first.clone();
            self.error_with(
                ErrorKind::DuplicateId,
                location,
                format!("duplicate ID `{id}`, already used at {first}"),
                first,
            );
        } else {
            ids.insert(id.to_string(), (kind, location));
        }
    }

    fn attach_solutions(
        &mut self,
        chapters: &mut [ChapterDraft],
        solutions: Vec<SolutionDraft>,
        ids: &HashMap<String, (Kind, Location)>,
    ) {
        let mut positions = HashMap::new();
        for (c, chapter) in chapters.iter().enumerate() {
            for (e, exercise) in chapter.exercises.iter().enumerate() {
                positions
                    .entry(exercise.exercise.id.clone())
                    .or_insert((c, e));
            }
        }
        for draft in solutions {
            let target = draft.solution.exercise.clone();
            let at = draft.origin.key("exercise");
            let Some(&(c, e)) = positions.get(&target) else {
                let message = match ids.get(&target) {
                    Some((kind, _)) => {
                        format!("`exercise` names {kind} `{target}`; expected an exercise")
                    }
                    None if self.incomplete => continue,
                    None => format!("`exercise` names unknown ID `{target}`"),
                };
                self.error(ErrorKind::MissingReference, at, message);
                continue;
            };
            let exercise = &mut chapters[c].exercises[e];
            if let Some(existing) = &exercise.exercise.solution {
                let first = Location::path(&existing.path);
                self.error_with(
                    ErrorKind::Structure,
                    at,
                    format!("exercise `{target}` already has a solution file at {first}"),
                    first,
                );
                continue;
            }

            let mut fragments: Vec<(String, Location)> = exercise
                .exercise
                .parts
                .iter()
                .zip(&exercise.part_lines)
                .map(|(part, &line)| {
                    (
                        part.id.clone(),
                        Location::line(&exercise.exercise.path, line),
                    )
                })
                .collect();
            for (hint, &line) in draft.solution.hints.iter().zip(&draft.hint_lines) {
                let location = Location::line(&draft.solution.path, line);
                if let Some((_, first)) = fragments.iter().find(|(id, _)| *id == hint.id) {
                    let first = first.clone();
                    self.error_with(
                        ErrorKind::DuplicateId,
                        location,
                        format!(
                            "duplicate fragment ID `{}` in exercise `{target}`, already used at {first}",
                            hint.id
                        ),
                        first,
                    );
                } else {
                    fragments.push((hint.id.clone(), location));
                }
            }
            for (part, line) in draft
                .part_refs
                .iter()
                .filter(|_| !exercise.parts_incomplete)
            {
                if !exercise.exercise.parts.iter().any(|p| p.id == *part) {
                    self.error(
                        ErrorKind::MissingReference,
                        Location::line(&draft.solution.path, *line),
                        format!("`part={part}` is not a part of exercise `{target}`"),
                    );
                }
            }
            exercise.exercise.solution = Some(draft.solution);
        }
    }

    fn check_references(
        &mut self,
        skills: &[Skill],
        skills_path: &Path,
        skills_yaml: &str,
        chapters: &[ChapterDraft],
        ids: &HashMap<String, (Kind, Location)>,
    ) {
        for (n, skill) in skills.iter().enumerate() {
            let at = skill_location(skills, n, skills_path, skills_yaml);
            for id in &skill.prerequisites {
                self.reference(ids, id, &[Kind::Skill], "prerequisites", &at);
            }
        }
        for draft in chapters {
            for id in &draft.chapter.skills {
                self.reference(
                    ids,
                    id,
                    &[Kind::Skill],
                    "skills",
                    &draft.origin.key("skills"),
                );
            }
            for exercise in &draft.exercises {
                let origin = &exercise.origin;
                for id in &exercise.exercise.skills {
                    self.reference(ids, id, &[Kind::Skill], "skills", &origin.key("skills"));
                }
                for id in &exercise.exercise.prerequisites {
                    self.reference(
                        ids,
                        id,
                        &[Kind::Skill, Kind::Exercise],
                        "prerequisites",
                        &origin.key("prerequisites"),
                    );
                }
            }
        }
    }

    fn reference(
        &mut self,
        ids: &HashMap<String, (Kind, Location)>,
        id: &str,
        expected: &[Kind],
        field: &str,
        at: &Location,
    ) {
        let message = match ids.get(id) {
            Some((kind, _)) if expected.contains(kind) => return,
            Some((kind, _)) => {
                let expected: Vec<String> = expected.iter().map(Kind::to_string).collect();
                format!(
                    "`{field}` names {kind} `{id}`; expected {}",
                    expected.join(" or ")
                )
            }
            None if self.incomplete => return,
            None => format!("`{field}` names unknown ID `{id}`"),
        };
        self.error(ErrorKind::MissingReference, at.clone(), message);
    }
}

/// Location of `skills[n]`, telling apart entries that share an ID.
fn skill_location(skills: &[Skill], n: usize, path: &Path, yaml: &str) -> Location {
    let id = &skills[n].id;
    let nth = skills[..n].iter().filter(|s| s.id == *id).count();
    Location::line(path, frontmatter::entry_line(yaml, 1, id, nth))
}

fn value<'p>(pairs: &'p [(String, String)], key: &str) -> Option<&'p str> {
    pairs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

fn is_item_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_pack_id(id: &str) -> bool {
    id.split('.').all(is_item_id)
}

/// Drops leading blank lines and trailing whitespace.
fn trim_blank_lines(text: &str) -> String {
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        if !line.trim().is_empty() {
            break;
        }
        start += line.len();
    }
    text[start..].trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Item, Resolved};

    const SAMPLE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packs/sample-pt");

    fn write(root: &Path, relative: &str, content: &str) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// A small valid pack; tests overwrite files to break one rule at a time.
    fn valid_pack() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write(
            root,
            "pack.yaml",
            "format_version: 0\nid: test.pack\nversion: '0.1.0'\ntitle: Test\nlanguage: en\n",
        );
        write(
            root,
            "skills/skills.yaml",
            "skills:\n  - id: skill-a\n    label: A\n  - id: skill-b\n    label: B\n    prerequisites: [skill-a]\n",
        );
        write(
            root,
            "chapters/01-one/index.md",
            "---\nid: ch-one\nskills: [skill-a]\n---\n# One\n\nIntro.\n",
        );
        write(
            root,
            "chapters/01-one/ex.md",
            "---\nid: ex-one\nskills: [skill-b]\nprerequisites: [skill-a]\n---\n# Ex\n\nStatement.\n\n## Q1 <!-- id=q1 -->\n\nFirst.\n\n## Q2 <!-- id=q2 -->\n\nSecond.\n",
        );
        write(
            root,
            "chapters/01-one/ex.solution.md",
            "---\nid: sol-one\nexercise: ex-one\n---\n# Solution\n\n## Hints <!-- section=hints -->\n\n### H1 <!-- id=hint-1 level=L1 -->\n\nNudge.\n\n## Solution <!-- section=solution -->\n\n### Q1 <!-- part=q1 -->\n\nAnswer.\n",
        );
        dir
    }

    fn errors(root: &Path) -> Vec<PackError> {
        load_pack(root).expect_err("pack should not load").errors
    }

    fn only_error(root: &Path) -> PackError {
        let mut errors = errors(root);
        assert_eq!(errors.len(), 1, "{errors:#?}");
        errors.remove(0)
    }

    #[test]
    fn loads_the_sample_pack() {
        let pack = load_pack(SAMPLE).unwrap();
        assert_eq!(pack.manifest.id, "fr.prepa.pt.sample");
        assert_eq!(pack.manifest.language, "fr");
        assert_eq!(pack.skills.len(), 2);
        assert_eq!(pack.chapters.len(), 1);

        let chapter = &pack.chapters[0];
        assert_eq!(chapter.id, "ch-reduction");
        assert_eq!(chapter.title, "Réduction des matrices symétriques");
        assert!(chapter.introduction.starts_with("Ce chapitre"));

        let exercise = &chapter.exercises[0];
        assert_eq!(exercise.id, "ex-iterations");
        assert_eq!((exercise.difficulty, exercise.minutes), (Some(3), Some(20)));
        assert!(exercise.statement.starts_with("Soit"));
        let parts: Vec<_> = exercise.parts.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(parts, ["q1", "q2", "q3"]);
        assert_eq!(exercise.parts[2].title, "Question 3");
        assert!(exercise.parts[2].body.starts_with("Déterminer la limite"));

        let solution = exercise.solution.as_ref().unwrap();
        let ladder: Vec<_> = solution
            .hints
            .iter()
            .map(|h| (h.id.as_str(), h.level))
            .collect();
        assert_eq!(
            ladder,
            [
                ("hint-1", HintLevel::L1),
                ("hint-2", HintLevel::L2),
                ("hint-3", HintLevel::L3)
            ]
        );
        assert!(solution.hints[0].body.starts_with("Quel théorème"));
        let authored = solution.authored.as_ref().unwrap();
        assert_eq!(authored.answered_parts, ["q1", "q2", "q3"]);
        assert!(authored.body.starts_with("### Question 1"));
    }

    #[test]
    fn normalizes_crlf_in_every_markdown_item() {
        let dir = valid_pack();
        let chapter_dir = dir.path().join("chapters/01-one");
        for (file, from, to) in [
            ("index.md", "Intro.\n", "Intro.\n\nMore.\n"),
            ("ex.md", "Statement.\n", "Statement.\n\nMore.\n"),
        ] {
            let text = fs::read_to_string(chapter_dir.join(file)).unwrap();
            fs::write(chapter_dir.join(file), text.replace(from, to)).unwrap();
        }
        let lf = load_pack(dir.path()).unwrap();
        for file in ["index.md", "ex.md", "ex.solution.md"] {
            let text = fs::read_to_string(chapter_dir.join(file)).unwrap();
            fs::write(chapter_dir.join(file), text.replace('\n', "\r\n")).unwrap();
        }
        let crlf = load_pack(dir.path()).unwrap();

        let chapter = &crlf.chapters[0];
        let exercise = &chapter.exercises[0];
        let solution = exercise.solution.as_ref().unwrap();
        assert_eq!(chapter.introduction, "Intro.\n\nMore.");
        assert_eq!(exercise.statement, "Statement.\n\nMore.");
        assert_eq!(exercise.parts[0].body, "First.");
        assert_eq!(solution.hints[0].body, "Nudge.");
        assert_eq!(
            solution.authored.as_ref().unwrap().body,
            "### Q1 <!-- part=q1 -->\n\nAnswer."
        );
        assert_eq!(crlf.chapters, lf.chapters);
    }

    #[test]
    fn resolves_items_and_fragments_by_id() {
        let pack = load_pack(SAMPLE).unwrap();
        assert!(matches!(pack.item("ch-reduction"), Some(Item::Chapter(_))));
        assert!(matches!(
            pack.item("skill-theoreme-spectral"),
            Some(Item::Skill(_))
        ));
        assert!(
            matches!(pack.item("sol-iterations"), Some(Item::Solution(s)) if s.exercise == "ex-iterations")
        );
        assert!(
            matches!(pack.resolve("ex-iterations#q2"), Some(Resolved::Part(_, p)) if p.id == "q2")
        );
        assert!(matches!(
            pack.resolve("fr.prepa.pt.sample:ex-iterations#hint-3"),
            Some(Resolved::Hint(e, h)) if e.id == "ex-iterations" && h.level == HintLevel::L3
        ));
        assert!(pack.resolve("other.pack:ex-iterations").is_none());
        assert!(pack.resolve("ex-iterations#q9").is_none());
        assert!(pack.item("missing").is_none());
    }

    #[test]
    fn duplicate_item_id_fails_with_both_file_paths() {
        let dir = valid_pack();
        write(
            dir.path(),
            "chapters/01-one/ex2.md",
            "---\nid: ex-one\n---\n# Copy\n",
        );
        let error = only_error(dir.path());
        assert_eq!(error.kind, ErrorKind::DuplicateId);
        assert!(error.location.path.ends_with("chapters/01-one/ex2.md"));
        assert_eq!(error.location.line, Some(2));
        let first = error.related.as_ref().unwrap();
        assert!(first.path.ends_with("chapters/01-one/ex.md"));
        let shown = error.to_string();
        assert!(
            shown.contains("ex2.md") && shown.contains("ex.md:2"),
            "{shown}"
        );
    }

    #[test]
    fn duplicate_ids_across_item_types_and_fragments_are_errors() {
        let dir = valid_pack();
        write(
            dir.path(),
            "chapters/01-one/index.md",
            "---\nid: skill-a\n---\n# One\n",
        );
        write(
            dir.path(),
            "chapters/01-one/ex.solution.md",
            "---\nid: sol-one\nexercise: ex-one\n---\n# S\n\n## Hints <!-- section=hints -->\n\n### H <!-- id=q2 level=L1 -->\n\nNudge.\n",
        );
        let errors = errors(dir.path());
        assert_eq!(errors.len(), 2, "{errors:#?}");
        assert!(errors.iter().all(|e| e.kind == ErrorKind::DuplicateId));
        assert!(
            errors[0]
                .related
                .as_ref()
                .unwrap()
                .path
                .ends_with("skills/skills.yaml")
        );
        assert!(errors[1].location.path.ends_with("ex.solution.md"));
        assert!(errors[1].related.as_ref().unwrap().path.ends_with("ex.md"));
    }

    #[test]
    fn missing_references_are_errors() {
        let dir = valid_pack();
        write(
            dir.path(),
            "chapters/01-one/ex.md",
            "---\nid: ex-one\nskills: [skill-x]\nprerequisites: [ch-one]\n---\n# Ex\n\n## Q1 <!-- id=q1 -->\n",
        );
        write(
            dir.path(),
            "chapters/01-one/ex.solution.md",
            "---\nid: sol-one\nexercise: ex-one\n---\n# S\n\n## Solution <!-- section=solution -->\n\n### Q9 <!-- part=q9 -->\n",
        );
        write(
            dir.path(),
            "chapters/01-one/orphan.solution.md",
            "---\nid: sol-orphan\nexercise: ex-gone\n---\n# S\n",
        );
        let errors = errors(dir.path());
        let found: Vec<_> = errors
            .iter()
            .map(|e| {
                let file = e.location.path.file_name().unwrap().to_str().unwrap();
                (e.kind, file, e.location.line)
            })
            .collect();
        assert_eq!(
            found,
            [
                (ErrorKind::MissingReference, "ex.solution.md", Some(9)),
                (ErrorKind::MissingReference, "orphan.solution.md", Some(3)),
                (ErrorKind::MissingReference, "ex.md", Some(3)),
                (ErrorKind::MissingReference, "ex.md", Some(4)),
            ],
            "{errors:#?}"
        );
        assert!(errors[3].message.contains("chapter `ch-one`"));
    }

    #[test]
    fn invalid_front_matter_reports_file_and_line() {
        let dir = valid_pack();
        write(
            dir.path(),
            "chapters/01-one/ex.md",
            "---\nid: ex-one\nskills: [skill-b]\ndifficulty: hard\n---\n# Ex\n",
        );
        let error = only_error(dir.path());
        assert_eq!(error.kind, ErrorKind::FrontMatter);
        assert!(error.location.path.ends_with("ex.md"));
        assert_eq!(error.location.line, Some(4));

        write(
            dir.path(),
            "chapters/01-one/ex.md",
            "---\nid: ex-one\ncolour: blue\n---\n# Ex\n",
        );
        let error = only_error(dir.path());
        assert_eq!(
            (error.kind, error.location.line),
            (ErrorKind::FrontMatter, Some(3))
        );
        assert!(error.message.contains("colour"), "{}", error.message);

        write(dir.path(), "chapters/01-one/ex.md", "# Ex\n");
        let error = only_error(dir.path());
        assert_eq!(
            (error.kind, error.location.line),
            (ErrorKind::FrontMatter, Some(1))
        );
    }

    #[test]
    fn layout_errors_report_a_path_without_a_line() {
        let dir = valid_pack();
        fs::remove_file(dir.path().join("chapters/01-one/index.md")).unwrap();
        write(dir.path(), "chapters/01-one/extra/notes.md", "x");
        let errors = errors(dir.path());
        assert_eq!(errors.len(), 2, "{errors:#?}");
        assert!(
            errors
                .iter()
                .all(|e| e.kind == ErrorKind::Layout && e.location.line.is_none())
        );
        assert!(errors[0].location.path.ends_with("chapters/01-one/extra"));
        assert!(errors[1].location.path.ends_with("chapters/01-one"));
        assert!(errors[1].to_string().contains("index.md"));
    }

    #[test]
    fn unknown_entries_at_the_root_and_in_chapters_are_errors() {
        let dir = valid_pack();
        write(dir.path(), ".DS_Store", "x");
        write(dir.path(), "README.md", "x");
        write(dir.path(), "notes/a.txt", "x");
        write(dir.path(), "chapters/stray.md", "x");
        write(dir.path(), "chapters/01-one/image.png", "x");
        let paths: Vec<_> = errors(dir.path())
            .iter()
            .inspect(|e| assert!(e.kind == ErrorKind::Layout && e.location.line.is_none()))
            .map(|e| e.location.path.strip_prefix(dir.path()).unwrap().to_owned())
            .collect();
        assert_eq!(
            paths,
            [
                Path::new(".DS_Store"),
                Path::new("README.md"),
                Path::new("notes"),
                Path::new("chapters/stray.md")
            ]
        );
    }

    #[test]
    fn a_pack_without_chapters_loads_empty() {
        let dir = valid_pack();
        fs::remove_dir_all(dir.path().join("chapters")).unwrap();
        assert!(load_pack(dir.path()).unwrap().chapters.is_empty());
    }

    #[test]
    fn raw_html_is_an_error_with_its_line() {
        let dir = valid_pack();
        write(
            dir.path(),
            "chapters/01-one/index.md",
            "---\nid: ch-one\n---\n# One\n\nIntro <br> here.\n",
        );
        let error = only_error(dir.path());
        assert_eq!(
            (error.kind, error.location.line),
            (ErrorKind::Structure, Some(6))
        );
    }

    #[test]
    fn unclaimed_content_is_an_error() {
        let dir = valid_pack();
        write(
            dir.path(),
            "chapters/01-one/ex.solution.md",
            "---\nid: sol-one\nexercise: ex-one\n---\n<!-- note -->\n# S\n\nStray text.\n\n## Hints <!-- section=hints -->\n\nMore stray text.\n\n### H1 <!-- id=hint-1 level=L1 -->\n",
        );
        let lines: Vec<_> = errors(dir.path())
            .iter()
            .map(|e| (e.kind, e.location.line))
            .collect();
        assert_eq!(
            lines,
            [
                (ErrorKind::Structure, Some(8)),
                (ErrorKind::Structure, Some(12))
            ]
        );
    }

    #[test]
    fn heading_and_annotation_rules_are_enforced() {
        let dir = valid_pack();
        write(
            dir.path(),
            "chapters/01-one/ex.md",
            "---\nid: ex-one\n---\nIntro\n# Ex\n\n## Q1 <!-- id=q1 -->\n\n### Step <!-- id=s1 -->\n\n## Untagged\n\n## Q1 again <!-- id=q1 -->\n\n# Second title\n",
        );
        let found: Vec<_> = errors(dir.path())
            .iter()
            .map(|e| (e.kind, e.location.line))
            .collect();
        assert_eq!(
            found,
            [
                (ErrorKind::Structure, Some(15)),
                (ErrorKind::Structure, Some(4)),
                (ErrorKind::Annotation, Some(9)),
                (ErrorKind::Annotation, Some(11)),
                (ErrorKind::DuplicateId, Some(13)),
            ]
        );
    }

    #[test]
    fn hint_ladder_rules_are_enforced() {
        let dir = valid_pack();
        write(
            dir.path(),
            "chapters/01-one/ex.solution.md",
            "---\nid: sol-one\nexercise: ex-one\n---\n# S\n\n## Hints <!-- section=hints -->\n\n### H2 <!-- id=hint-2 level=L2 -->\n\n### H1 <!-- id=hint-1 level=L1 -->\n\n### H3 <!-- id=hint-3 -->\n\n## Again <!-- section=hints -->\n",
        );
        let found: Vec<_> = errors(dir.path())
            .iter()
            .map(|e| (e.kind, e.location.line))
            .collect();
        assert_eq!(
            found,
            [
                (ErrorKind::Structure, Some(11)),
                (ErrorKind::Annotation, Some(13)),
                (ErrorKind::Structure, Some(15)),
            ]
        );
    }

    #[test]
    fn duplicate_skill_ids_point_at_each_entry() {
        let dir = valid_pack();
        write(
            dir.path(),
            "skills/skills.yaml",
            "skills:\n  - id: skill-a\n    label: A\n  - id: skill-b\n    label: B\n  - id: skill-a\n    label: A2\n",
        );
        let error = only_error(dir.path());
        assert_eq!(error.kind, ErrorKind::DuplicateId);
        assert_eq!(error.location.line, Some(6));
        assert_eq!(error.related.unwrap().line, Some(2));
    }

    #[test]
    fn rejected_headings_do_not_cascade() {
        let dir = valid_pack();
        write(
            dir.path(),
            "chapters/01-one/ex.md",
            "---\nid: ex-one\n---\n# Ex\n\n## Q1 <!-- id=q1 x=y -->\n",
        );
        write(
            dir.path(),
            "chapters/01-one/ex.solution.md",
            "---\nid: sol-one\nexercise: ex-one\n---\n# S\n\n## Hints <!-- section=hints -->\n\n### H <!-- id=hint-1 level=L1 -->\n\n# Stray\n\n## Solution <!-- section=solution -->\n\n### Q1 <!-- part=q1 -->\n",
        );
        let found: Vec<_> = errors(dir.path())
            .iter()
            .map(|e| (e.kind, e.location.line))
            .collect();
        assert_eq!(
            found,
            [
                (ErrorKind::Annotation, Some(6)),
                (ErrorKind::Structure, Some(11)),
            ]
        );
    }

    #[test]
    fn single_question_exercise_has_no_parts() {
        let dir = valid_pack();
        write(
            dir.path(),
            "chapters/01-one/ex.md",
            "---\nid: ex-one\n---\n# Ex\n\nDo it.\n\n## Method\n\nHint text.\n",
        );
        write(
            dir.path(),
            "chapters/01-one/ex.solution.md",
            "---\nid: sol-one\nexercise: ex-one\n---\n# S\n",
        );
        let pack = load_pack(dir.path()).unwrap();
        let exercise = pack.exercise("ex-one").unwrap();
        assert!(exercise.parts.is_empty());
        assert!(exercise.statement.contains("## Method"));
        assert!(exercise.solution.as_ref().unwrap().authored.is_none());
    }
}
