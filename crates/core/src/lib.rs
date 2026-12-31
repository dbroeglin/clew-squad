//! Shared application service boundary for the desktop and server apps.

pub mod consent;
pub mod dto;
pub mod hints;
pub mod local;
pub mod service;

#[cfg(feature = "contract-fixture")]
pub mod contract;
