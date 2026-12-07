//! Which extraction provider Vestige uses, and which model does each step
//! of a run, as chosen in Settings. The choice lives in `app_state`; the API
//! key lives in the OS credential store (`secret`). Both are read when
//! needed, never kept in memory.

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::openai::{self, OpenAi};
use super::secret;
use crate::domain::{PipelineStep, ProviderKind};
use crate::error::{invalid, AppError, AppResult};
use crate::repo::app_state;
use crate::services::Services;

const MODEL_MAX: usize = 100;
const KEY_MAX: usize = 400;

/// What is stored. The key is not part of it. A choice saved before models
/// were set per step (`{ kind, model }`) loads with the default models.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderSettings {
    pub kind: ProviderKind,
    #[serde(default)]
    pub models: StepModels,
}

impl Default for ProviderSettings {
    fn default() -> Self {
        ProviderSettings { kind: ProviderKind::None, models: StepModels::default() }
    }
}

/// The model each step of a run uses. A cheap model extracts and draws; a
/// stronger one integrates (`openai::DEFAULT_MODELS`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StepModels {
    pub extraction: String,
    pub integration: String,
    pub visuals: String,
}

impl Default for StepModels {
    fn default() -> Self {
        let [extraction, integration, visuals] = openai::DEFAULT_MODELS.map(str::to_string);
        StepModels { extraction, integration, visuals }
    }
}

impl StepModels {
    /// Every step on the same model.
    pub fn all(model: &str) -> Self {
        StepModels { extraction: model.into(), integration: model.into(), visuals: model.into() }
    }

    pub fn of(&self, step: PipelineStep) -> &str {
        match step {
            PipelineStep::Extraction => &self.extraction,
            PipelineStep::Integration => &self.integration,
            PipelineStep::Visuals => &self.visuals,
        }
    }

    /// Each model once, in step order.
    pub fn distinct(&self) -> Vec<&str> {
        let mut models: Vec<&str> = Vec::new();
        for step in PipelineStep::ALL {
            if !models.contains(&self.of(step)) {
                models.push(self.of(step));
            }
        }
        models
    }

    fn trimmed(&self) -> Self {
        StepModels {
            extraction: self.extraction.trim().into(),
            integration: self.integration.trim().into(),
            visuals: self.visuals.trim().into(),
        }
    }
}

/// What Settings shows: never the key, only whether one is saved and its
/// last characters, so the user can recognize it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderView {
    pub kind: ProviderKind,
    pub models: StepModels,
    pub suggested_models: &'static [&'static str],
    pub has_key: bool,
    pub key_hint: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProviderInput {
    pub kind: ProviderKind,
    pub models: StepModels,
    /// A new key to store. Absent or empty keeps the saved one.
    #[serde(default)]
    pub api_key: Option<String>,
}

pub fn load(conn: &Connection) -> AppResult<ProviderSettings> {
    match app_state::get(conn, app_state::PROVIDER)? {
        Some(json) => Ok(serde_json::from_str(&json)?),
        None => Ok(ProviderSettings::default()),
    }
}

pub fn view(services: &Services) -> AppResult<ProviderView> {
    let settings = services.db.read(load)?;
    let key = secret::get(secret::OPENAI_KEY)?;
    Ok(ProviderView {
        kind: settings.kind,
        models: settings.models,
        suggested_models: openai::SUGGESTED_MODELS,
        has_key: key.is_some(),
        key_hint: key.as_deref().map(hint),
    })
}

pub fn save(services: &Services, input: ProviderInput) -> AppResult<ProviderView> {
    let models = input.models.trimmed();
    for model in models.distinct() {
        check_model(model)?;
    }
    let api_key = input.api_key.as_deref().map(str::trim).filter(|k| !k.is_empty());
    if let Some(key) = api_key {
        check_key(key)?;
        secret::set(secret::OPENAI_KEY, key)?;
    }
    let settings = ProviderSettings { kind: input.kind, models };
    services.db.write(|tx| app_state::set(tx, app_state::PROVIDER, &serde_json::to_string(&settings)?))?;
    view(services)
}

pub fn forget_key(services: &Services) -> AppResult<ProviderView> {
    secret::delete(secret::OPENAI_KEY)?;
    view(services)
}

/// Checks the saved key and each step's model with OpenAI. Sends no knowledge.
pub fn check(services: &Services) -> AppResult<()> {
    let settings = services.db.read(load)?;
    openai_for(settings.models)?.check()
}

/// OpenAI with the saved key, read now.
pub fn openai_for(models: StepModels) -> AppResult<OpenAi> {
    let key = secret::get(secret::OPENAI_KEY)?
        .ok_or_else(|| AppError::Provider("OpenAI is selected but no API key is saved. Add one in Settings.".into()))?;
    Ok(OpenAi::new(key, models))
}

/// Model ids go into request paths: letters, digits and a few separators.
fn check_model(model: &str) -> AppResult<()> {
    let valid = !model.is_empty()
        && model.len() <= MODEL_MAX
        && model.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'));
    if valid {
        Ok(())
    } else {
        Err(invalid("A model name uses letters, digits, '-', '_', '.' or ':'"))
    }
}

fn check_key(key: &str) -> AppResult<()> {
    if key.len() > KEY_MAX || key.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err(invalid("This does not look like an API key"));
    }
    Ok(())
}

fn hint(key: &str) -> String {
    let tail: String = key.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    format!("ending in {tail}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    #[test]
    fn defaults_to_no_provider_and_round_trips() {
        let db = Db::in_memory().unwrap();
        assert_eq!(db.read(load).unwrap(), ProviderSettings::default());
        let models = StepModels { visuals: "gpt-6.1-terra".into(), ..StepModels::default() };
        let chosen = ProviderSettings { kind: ProviderKind::OpenAi, models };
        db.write(|tx| app_state::set(tx, app_state::PROVIDER, &serde_json::to_string(&chosen)?)).unwrap();
        assert_eq!(db.read(load).unwrap(), chosen);
    }

    #[test]
    fn steps_default_to_their_tiers_even_for_an_older_choice() {
        let defaults = StepModels::default();
        assert_eq!(defaults.distinct(), ["gpt-6-luna", "gpt-6.1-terra"]);
        assert_eq!(defaults.of(PipelineStep::Visuals), "gpt-6-luna");
        let db = Db::in_memory().unwrap();
        db.write(|tx| app_state::set(tx, app_state::PROVIDER, r#"{"kind":"openai","model":"gpt-6.2-sol"}"#)).unwrap();
        assert_eq!(db.read(load).unwrap(), ProviderSettings { kind: ProviderKind::OpenAi, models: defaults });
    }

    #[test]
    fn model_names_cannot_reach_other_paths() {
        assert!(check_model("gpt-6.2-sol").is_ok());
        assert!(check_model("ft:gpt-6-luna:org:custom:id").is_ok());
        assert!(check_model("../files").is_err());
        assert!(check_model("").is_err());
    }

    #[test]
    fn keys_are_shown_by_their_last_characters_only() {
        assert_eq!(hint("sk-proj-abcdefWXYZ"), "ending in WXYZ");
        assert!(check_key("sk-proj-abc").is_ok());
        assert!(check_key("sk abc").is_err());
    }
}
