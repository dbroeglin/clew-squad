use std::{iter, slice};

use clew_content::{Exercise, Hint};
use futures_core::Stream;

use crate::dto::{ApiError, ApiErrorCode, HintEvent, HintLevel, HintProvenance};

/// The offline hint cursor for one exercise in a caller-owned session.
/// The caller resolves the exercise and the authored intent before using it.
pub struct AuthoredHintLadder<'pack> {
    hints: slice::Iter<'pack, Hint>,
}

impl<'pack> AuthoredHintLadder<'pack> {
    pub fn new(exercise: &'pack Exercise) -> Self {
        let hints = exercise
            .solution
            .as_ref()
            .map_or(&[][..], |solution| solution.hints.as_slice());
        Self {
            hints: hints.iter(),
        }
    }

    /// Advances only when a complete authored chunk is delivered. A request
    /// dropped before its first poll does not consume a hint.
    pub fn next_hint(&mut self) -> impl Stream<Item = HintEvent> + Send + '_ {
        futures_util::stream::iter(
            iter::once_with(|| match self.hints.next() {
                Some(hint) => [
                    Some(HintEvent::Chunk {
                        markdown: hint.body.clone(),
                        level: match hint.level {
                            clew_content::HintLevel::L1 => HintLevel::L1,
                            clew_content::HintLevel::L2 => HintLevel::L2,
                            clew_content::HintLevel::L3 => HintLevel::L3,
                            clew_content::HintLevel::L4 => HintLevel::L4,
                        },
                        provenance: HintProvenance::Authored,
                    }),
                    Some(HintEvent::End),
                ],
                None => [
                    Some(HintEvent::Error {
                        error: ApiError {
                            code: ApiErrorCode::NoAuthoredHint,
                        },
                    }),
                    None,
                ],
            })
            .flatten()
            .flatten(),
        )
    }
}
