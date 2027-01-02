//! Size limit for borrowed CMake source.

pub(super) const MAX_SOURCE_BYTES: usize = 1024 * 1024;

/// Resource policy for borrowed CMake source. This does not limit earlier IO or
/// subsequent variable evaluation. Fields stay private to preserve bounds.
///
/// There is no nesting limit: parsing does not recurse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParseLimits {
    source_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ParseLimitsError {
    #[error("CMake source byte limit must be between 1 and 4194304, requested {0}")]
    SourceBytes(usize),
}

impl ParseLimits {
    pub fn new(source_bytes: usize) -> Result<Self, ParseLimitsError> {
        if !(1..=4 * MAX_SOURCE_BYTES).contains(&source_bytes) {
            return Err(ParseLimitsError::SourceBytes(source_bytes));
        }
        Ok(Self { source_bytes })
    }

    pub const fn source_bytes(self) -> usize {
        self.source_bytes
    }
}

impl Default for ParseLimits {
    fn default() -> Self {
        Self {
            source_bytes: MAX_SOURCE_BYTES,
        }
    }
}
