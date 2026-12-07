//! The sample map (milestone M0): synthetic captures modelled on the four
//! subjects of the specification, with the answers a model would give at
//! each step (`<name>.extract.json`, `.integrate.json`, `.visuals.json`).
//! They go through the real pipeline (source storage, validation, atomic
//! apply, audit, undo), with [`FixtureProvider`] in place of a model.
//!
//! The texts are synthetic and say so. They are not real meeting content.

use std::sync::Arc;

use crate::error::AppResult;
use crate::integration::pipeline::{self, CaptureInput, CaptureOutcome};
use crate::provider::fixture::{FixtureProvider, Prepared};
use crate::services::Services;

pub struct Sample {
    pub title: &'static str,
    pub event_date: &'static str,
    pub text: &'static str,
    pub answers: Prepared,
}

/// In capture order: later samples reference knowledge from earlier ones.
pub const SAMPLES: &[Sample] = &[
    Sample {
        title: "CPF Fullstack calibration",
        event_date: "2026-11-19",
        text: include_str!("samples/cpf.txt"),
        answers: Prepared {
            extraction: include_str!("samples/cpf.extract.json"),
            integration: include_str!("samples/cpf.integrate.json"),
            visuals: Some(include_str!("samples/cpf.visuals.json")),
        },
    },
    Sample {
        title: "Deal-service plan review #2",
        event_date: "2026-11-30",
        text: include_str!("samples/deal.txt"),
        answers: Prepared {
            extraction: include_str!("samples/deal.extract.json"),
            integration: include_str!("samples/deal.integrate.json"),
            visuals: Some(include_str!("samples/deal.visuals.json")),
        },
    },
    Sample {
        title: "PrimeNG & Design System follow-up",
        event_date: "2026-12-01",
        text: include_str!("samples/primeng.txt"),
        answers: Prepared {
            extraction: include_str!("samples/primeng.extract.json"),
            integration: include_str!("samples/primeng.integrate.json"),
            visuals: Some(include_str!("samples/primeng.visuals.json")),
        },
    },
    Sample {
        title: "Now / Next / Later planning framework",
        event_date: "2026-12-03",
        text: include_str!("samples/nnl.txt"),
        answers: Prepared {
            extraction: include_str!("samples/nnl.extract.json"),
            integration: include_str!("samples/nnl.integrate.json"),
            visuals: Some(include_str!("samples/nnl.visuals.json")),
        },
    },
    // The same review again, with transcript links: enriches evidence only.
    Sample {
        title: "Deal-service plan review #2 (with transcript links)",
        event_date: "2026-11-30",
        text: include_str!("samples/deal-transcript.txt"),
        answers: Prepared {
            extraction: include_str!("samples/deal-transcript.extract.json"),
            integration: include_str!("samples/deal-transcript.integrate.json"),
            visuals: None,
        },
    },
];

pub fn provider() -> FixtureProvider {
    FixtureProvider::new(SAMPLES.iter().map(|sample| (sample.text, sample.answers)))
}

pub fn input(sample: &Sample) -> CaptureInput {
    CaptureInput {
        text: sample.text.to_string(),
        title: Some(sample.title.to_string()),
        event_date: Some(sample.event_date.to_string()),
        ..Default::default()
    }
}

/// Captures every sample. Captures already present are no-ops.
pub fn load_samples(services: &Services) -> AppResult<Vec<CaptureOutcome>> {
    let services = services.with_provider(Arc::new(provider()));
    SAMPLES.iter().map(|sample| pipeline::capture(&services, input(sample))).collect()
}
