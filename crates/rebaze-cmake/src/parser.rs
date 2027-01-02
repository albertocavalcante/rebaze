//! Reads CMake source into the crate's model.
//!
//! `cmake-syntax` decides what a command and an argument are. This module turns
//! each written argument into the ones the command receives.

use cmake_syntax::{ArgumentKind, Diagnostic, Severity};

use crate::ast::{Argument, ArgumentValue, CMakeFile, Command};

mod arguments;
mod limits;
pub use limits::{ParseLimits, ParseLimitsError};

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests;

/// Why source was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    #[error("CMake source byte budget exceeded ({0})")]
    SourceBytes(usize),
    /// The first problem. CMake stops there too.
    #[error("{0}")]
    Syntax(Diagnostic),
}

/// Parse a CMake file with the default size limit.
pub fn parse(src: &str) -> Result<CMakeFile, ParseError> {
    parse_with_limits(src, ParseLimits::default())
}

/// Parse a CMake file. Source that CMake refuses is an error.
pub fn parse_with_limits(src: &str, limits: ParseLimits) -> Result<CMakeFile, ParseError> {
    if src.len() > limits.source_bytes() {
        return Err(ParseError::SourceBytes(limits.source_bytes()));
    }
    let file = cmake_syntax::parse(src.as_bytes());
    let mut diagnostics = file.diagnostics().iter();
    if let Some(error) = diagnostics.find(|d| d.severity() == Severity::Error) {
        return Err(ParseError::Syntax(error.clone()));
    }
    Ok(CMakeFile {
        commands: file.commands().iter().map(command).collect(),
    })
}

fn command(command: &cmake_syntax::Command<'_>) -> Command {
    let name = String::from_utf8_lossy(command.name()).into_owned();
    Command {
        name: name.to_ascii_lowercase(),
        name_original: name,
        arguments: command.arguments().iter().flat_map(argument).collect(),
        span: command.span(),
    }
}

fn argument(argument: &cmake_syntax::Argument<'_>) -> Vec<Argument> {
    let value = argument.value();
    let text = String::from_utf8_lossy(&value);
    match argument.kind() {
        ArgumentKind::Unquoted => arguments::unquoted(&text),
        ArgumentKind::Quoted => vec![arguments::quoted(&text)],
        ArgumentKind::Bracket => vec![Argument::Bracket(text.into_owned())],
        // CMake passes inner parentheses to the command as plain arguments.
        ArgumentKind::LeftParen | ArgumentKind::RightParen => {
            vec![Argument::Unquoted(ArgumentValue::text(text))]
        }
    }
}
