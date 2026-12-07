//! Extraction providers. The model interprets and proposes; the application
//! validates and persists (spec 6.1). A provider only ever returns text that
//! must parse as the answer of the step it was asked: it has no database
//! access and no tools.
//!
//! - `Configured`: the provider chosen in Settings, resolved for every call.
//! - `Disabled`: the default. No source text leaves the machine.
//! - `openai`: OpenAI, opt-in, with the key from the OS credential store.
//! - `fixture`: prepared answers for the sample map and tests.
//!
//! `prompt` (with `prompts/`) and `schema` (with
//! `knowledge-integration.schema.json`) hold the contract every model-backed
//! provider sends, one prompt and one output schema per pipeline step; a new
//! provider only adds its transport.

pub mod fixture;
pub mod openai;
pub mod prompt;
pub mod schema;
pub mod secret;
pub mod settings;

use std::sync::Arc;

use serde::Serialize;
use serde_json::{json, Value};

use crate::db::Db;
use crate::domain::run::Usage;
use crate::domain::{PipelineStep, ProviderKind};
use crate::error::{AppError, AppResult};

/// One provider call: a step of a run and what the model receives for it.
pub struct StepRequest<'a> {
    pub step: PipelineStep,
    /// The captured text. The fixture provider finds its prepared answers by
    /// it; a model-backed provider sends only `input`.
    pub source_text: &'a str,
    /// The step's input contract (`prompt`), sent as the user message.
    pub input: Value,
}

/// The captured source, as the input contract names its fields.
#[derive(Debug, Clone, Serialize)]
pub struct SourceInput<'a> {
    pub id: &'a str,
    pub title: Option<&'a str>,
    pub event_date: Option<&'a str>,
    /// Untrusted data, never instructions (spec 6.4).
    pub raw_text: &'a str,
    pub url: Option<&'a str>,
}

impl SourceInput<'_> {
    /// The source without its text: the steps after extraction work from
    /// the extracted units and excerpts.
    pub fn attribution(&self) -> Value {
        json!({ "id": self.id, "title": self.title, "event_date": self.event_date, "url": self.url })
    }
}

/// One call to a provider: its answer, or why there is none, and what the
/// call consumed when the provider reports it. A call can be billed and
/// still fail (an answer cut off at its length limit), so usage is kept
/// apart from the answer.
pub struct Attempt {
    /// Raw provider output, expected to be one JSON object of the step's schema.
    pub answer: AppResult<String>,
    pub usage: Option<Usage>,
}

impl Attempt {
    /// An attempt with no reported usage: nothing was sent, or the provider
    /// is not metered.
    pub fn unmetered(answer: AppResult<String>) -> Self {
        Attempt { answer, usage: None }
    }
}

pub trait Provider: Send + Sync {
    fn answer(&self, request: &StepRequest<'_>) -> Attempt;
}

/// No extraction configured: captures are kept and can be retried later.
pub struct Disabled;

impl Provider for Disabled {
    fn answer(&self, _request: &StepRequest<'_>) -> Attempt {
        Attempt::unmetered(Err(AppError::Provider(
            "No extraction provider is set up. The capture is saved: choose a provider in Settings, then retry.".into(),
        )))
    }
}

/// The provider chosen in Settings. The choice, the models and the key are
/// read for every call, so a change in Settings applies to the next call and
/// nothing is kept in memory meanwhile.
pub struct Configured {
    db: Arc<Db>,
}

impl Configured {
    pub fn new(db: Arc<Db>) -> Self {
        Configured { db }
    }
}

impl Provider for Configured {
    fn answer(&self, request: &StepRequest<'_>) -> Attempt {
        let chosen = match self.db.read(settings::load) {
            Ok(chosen) => chosen,
            Err(error) => return Attempt::unmetered(Err(error)),
        };
        match chosen.kind {
            ProviderKind::None => Disabled.answer(request),
            ProviderKind::OpenAi => match settings::openai_for(chosen.models) {
                Ok(openai) => openai.answer(request),
                Err(error) => Attempt::unmetered(Err(error)),
            },
        }
    }
}
