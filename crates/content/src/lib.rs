//! Course pack boundary, independent of learner state.
//!
//! Loads a pack directory in format v0 (`docs/content/pack-format.md`) into content types and
//! resolves items by stable ID (ADR-0013). The loader knows the format, not any subject.

mod error;
mod frontmatter;
mod loader;
mod markdown;
mod model;

pub use error::{ErrorKind, LoadError, Location, PackError};
pub use loader::load_pack;
pub use model::{
    AuthoredSolution, Chapter, Exercise, Hint, HintLevel, Item, Manifest, Pack, Part, Resolved,
    Skill, Solution,
};
