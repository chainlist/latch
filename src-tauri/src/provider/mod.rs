//! Extraction providers. The model interprets and proposes; the application
//! validates and persists (spec 6.1). A provider only ever returns text that
//! must parse as a proposal: it has no database access and no tools.
//!
//! No provider is selected yet (spec 12). `Disabled` is the default, so no
//! source text leaves the machine unless one is explicitly configured.

pub mod fixture;

use crate::error::{AppError, AppResult};
use crate::integration::context::CandidateContext;

pub struct ProposalRequest<'a> {
    pub source_title: Option<&'a str>,
    /// Untrusted data, never instructions (spec 6.4).
    pub source_text: &'a str,
    pub context: &'a CandidateContext,
}

pub trait Provider: Send + Sync {
    /// Raw provider output, expected to be one proposal JSON object.
    fn propose(&self, request: &ProposalRequest<'_>) -> AppResult<String>;
}

/// No extraction configured: captures are kept and can be retried later.
pub struct Disabled;

impl Provider for Disabled {
    fn propose(&self, _request: &ProposalRequest<'_>) -> AppResult<String> {
        Err(AppError::Provider(
            "No extraction provider is configured yet. The capture is saved and can be retried once one is.".into(),
        ))
    }
}
