//! Forma's engines: every conversion and tool, with no UI dependency.
//!
//! The desktop shell (`src-tauri`) only schedules work and shows progress; everything that
//! touches files lives here and is covered by `cargo test`.

#![allow(clippy::type_complexity)]

pub mod caption;
pub mod catalog;
pub mod context;
pub mod convert;
pub mod document;
pub mod error;
pub mod external;
pub mod files;
pub mod format;
pub mod media;
pub mod pdf;
pub mod picture;
pub mod tools;
#[cfg(windows)]
mod wincodec;

pub use context::{Ctx, Settings};
pub use error::{Error, Result};
pub use format::{Family, Format};
