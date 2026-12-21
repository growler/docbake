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
mod renderer;
mod rules;

use anyhow::Result;

pub(crate) use self::edit::Formatted;

/// Formats `input` with the rules of the engine. Gives the formatted text and
/// the blocks that are not formatted. Writes the warnings of the caption
/// transform for `input` to stderr.
pub(crate) fn format_markdown(input: &str) -> Result<Formatted> {
    edit::format_source(input)
}

pub(crate) fn format_prepared_markdown(
    prepared: &crate::graph::PreparedDocument,
    profile: &crate::conditional::RenderProfile,
) -> Result<Formatted> {
    engine::format_prepared_markdown(prepared, profile)
}
