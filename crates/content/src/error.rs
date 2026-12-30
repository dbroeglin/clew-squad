use std::fmt;
use std::path::{Path, PathBuf};

/// A place in a pack: a file or directory, and a 1-based line when there is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub path: PathBuf,
    pub line: Option<usize>,
}

impl Location {
    pub(crate) fn path(path: &Path) -> Self {
        Self {
            path: path.to_path_buf(),
            line: None,
        }
    }

    pub(crate) fn line(path: &Path, line: usize) -> Self {
        Self {
            path: path.to_path_buf(),
            line: Some(line),
        }
    }
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "{}:{line}", self.path.display()),
            None => write!(f, "{}", self.path.display()),
        }
    }
}

/// Broad category of a pack error, for callers that need to match on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ErrorKind {
    /// A file or directory could not be read.
    Io,
    /// The directory layout breaks a format rule.
    Layout,
    /// The front matter or a YAML file is missing or invalid.
    FrontMatter,
    /// The Markdown body breaks a structural rule (title, headings, unclaimed content).
    Structure,
    /// A heading annotation is malformed, misplaced or incomplete.
    Annotation,
    /// An ID does not match its pattern.
    InvalidId,
    /// Two items, or two fragments of one exercise, share an ID.
    DuplicateId,
    /// A reference names an ID that does not exist or has the wrong type.
    MissingReference,
    /// A field value is outside its allowed range.
    InvalidValue,
}

/// One error found while loading a pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackError {
    pub kind: ErrorKind,
    pub location: Location,
    pub message: String,
    /// A second location involved in the error, such as the first definition of a duplicate ID.
    pub related: Option<Location>,
}

impl fmt::Display for PackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.location, self.message)?;
        if let Some(related) = &self.related {
            write!(f, " (see {related})")?;
        }
        Ok(())
    }
}

/// A pack failed to load. Holds every error found, in discovery order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadError {
    pub errors: Vec<PackError>,
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "pack failed to load with {} error(s)", self.errors.len())?;
        for error in &self.errors {
            write!(f, "\n  {error}")?;
        }
        Ok(())
    }
}

impl std::error::Error for LoadError {}
