#[cfg(test)]
mod check;
#[cfg(feature = "cli")]
pub(crate) mod command;
#[cfg(test)]
mod corpus;
#[cfg(feature = "cli")]
mod diff;
#[cfg(any(feature = "cli", test))]
mod discovery;
mod edit;
mod engine;
mod fingerprint;
#[cfg(test)]
mod generate;
#[cfg(any(feature = "cli", test))]
mod renderer;
#[cfg(any(feature = "cli", test))]
mod rules;

use anyhow::Result;

pub use self::edit::{Formatted, NotFormatted};

/// Formats `input` with the rules of the engine. Gives the formatted text and
/// the blocks that are not formatted. Writes nothing to stderr.
pub fn format_markdown(input: &str) -> Result<Formatted> {
    edit::format_source_quietly(input)
}

/// Formats `input` as `format_markdown` does, and writes the warnings of the
/// caption transform for `input` to stderr.
#[cfg(any(feature = "cli", test))]
pub(crate) fn format_markdown_with_warnings(input: &str) -> Result<Formatted> {
    edit::format_source(input)
}

#[cfg(any(feature = "cli", test))]
pub(crate) fn format_prepared_markdown(
    prepared: &crate::graph::PreparedDocument,
    profile: &crate::conditional::RenderProfile,
) -> Result<Formatted> {
    engine::format_prepared_markdown(prepared, profile)
}
