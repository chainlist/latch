//! Domain vocabulary shared by the integration pipeline and the read models.
//! See docs/product-spec.md sections 4.2 and 4.3.

pub mod check;
pub mod limits;
pub mod payload;
pub mod run;
pub mod visual;

/// The version of the provider contract every answer declares
/// (`provider/knowledge-integration.schema.json`).
pub const SCHEMA_VERSION: &str = "3.0";

/// Declares a closed set of values stored as text in SQLite and sent as text
/// over IPC. One declaration gives serde, SQL conversion and parsing, so a new
/// value is added in one place here (plus the SQL CHECK in a migration, the
/// TypeScript union in `src/lib/api/types.ts` and, for values a model may
/// send, `provider/knowledge-integration.schema.json`).
macro_rules! string_enum {
    ($(#[$meta:meta])* $name:ident { $($(#[$vmeta:meta])* $variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
        pub enum $name {
            $($(#[$vmeta])* #[serde(rename = $text)] $variant),+
        }

        impl $name {
            pub fn as_str(self) -> &'static str {
                match self { $($name::$variant => $text),+ }
            }

            pub fn parse(text: &str) -> Option<Self> {
                match text { $($text => Some($name::$variant),)+ _ => None }
            }
        }

        impl rusqlite::types::ToSql for $name {
            fn to_sql(&self) -> rusqlite::Result<rusqlite::types::ToSqlOutput<'_>> {
                Ok(rusqlite::types::ToSqlOutput::from(self.as_str()))
            }
        }

        impl rusqlite::types::FromSql for $name {
            fn column_result(value: rusqlite::types::ValueRef<'_>) -> rusqlite::types::FromSqlResult<Self> {
                let text = value.as_str()?;
                Self::parse(text).ok_or_else(|| {
                    rusqlite::types::FromSqlError::Other(
                        format!("unknown {} value '{}'", stringify!($name), text).into(),
                    )
                })
            }
        }
    };
}

string_enum!(
    /// What kind of knowledge a card holds (spec 4.2).
    CardType {
        Fact => "fact",
        Decision => "decision",
        Mechanism => "mechanism",
        Question => "question",
        Action => "action",
        Risk => "risk",
        Reference => "reference",
    }
);

string_enum!(
    /// What the evidence says about a claim. Not independent verification.
    EpistemicStatus {
        Reported => "reported",
        Agreed => "agreed",
        Proposed => "proposed",
        Unresolved => "unresolved",
        Disputed => "disputed",
    }
);

string_enum!(
    LifecycleStatus {
        Active => "active",
        Superseded => "superseded",
        Archived => "archived",
    }
);

string_enum!(
    /// Action progress. Never inferred from an elapsed due date.
    ActionStatus {
        Unknown => "unknown",
        Open => "open",
        Done => "done",
        Cancelled => "cancelled",
    }
);

string_enum!(
    RelationKind {
        RelatedTo => "related_to",
        DependsOn => "depends_on",
        Explains => "explains",
        Contradicts => "contradicts",
        Supersedes => "supersedes",
        PartOf => "part_of",
        Mitigates => "mitigates",
    }
);

string_enum!(
    RunStatus {
        Queued => "queued",
        Processing => "processing",
        Completed => "completed",
        Failed => "failed",
        Undone => "undone",
    }
);

string_enum!(
    /// What a visual draws. Graph types use nodes, edges and groups; data
    /// types use labeled rows of data.
    VisualType {
        Architecture => "architecture",
        Flow => "flow",
        Hierarchy => "hierarchy",
        StateMachine => "state_machine",
        Comparison => "comparison",
        Timeline => "timeline",
        Metric => "metric",
    }
);

impl VisualType {
    pub fn is_graph(self) -> bool {
        matches!(self, VisualType::Architecture | VisualType::Flow | VisualType::Hierarchy | VisualType::StateMachine)
    }
}

string_enum!(
    /// The level a visual belongs to, whatever it draws.
    VisualScope {
        Subject => "subject",
        Zone => "zone",
        Card => "card",
    }
);

string_enum!(
    /// Which state of the world a visual shows.
    VisualState {
        Current => "current",
        Target => "target",
        Planned => "planned",
        Historical => "historical",
        Unspecified => "unspecified",
    }
);

string_enum!(
    /// What became of one knowledge unit the model found in a source.
    CoverageDisposition {
        Created => "created",
        Integrated => "integrated",
        AlreadyKnown => "already_known",
        Ignored => "ignored",
    }
);

string_enum!(
    /// Why a model flags part of its proposal for the user's attention.
    WarningKind {
        PotentialDuplicate => "potential_duplicate",
        InsufficientContext => "insufficient_context",
        Conflict => "conflict",
        Ambiguity => "ambiguity",
    }
);

string_enum!(
    /// The extraction provider chosen in Settings. `none` keeps every source
    /// on this computer (spec 7: an external provider is opt-in).
    ProviderKind {
        None => "none",
        OpenAi => "openai",
    }
);

string_enum!(
    /// The three provider calls of one run, in order. Each has its own
    /// prompt, output schema and model, so the cheapest model that does a
    /// step well can do it.
    PipelineStep {
        /// Knowledge units of the source and the excerpts that support them.
        Extraction => "extraction",
        /// Where each unit goes in the map: cards, revisions, links, conflicts.
        Integration => "integration",
        /// Overview visuals of the zones whose cards changed.
        Visuals => "visuals",
    }
);

impl PipelineStep {
    pub const ALL: [PipelineStep; 3] = [PipelineStep::Extraction, PipelineStep::Integration, PipelineStep::Visuals];
}

string_enum!(
    /// Where one step of a run stands, as the capture dialog shows it.
    StepStatus {
        Running => "running",
        Done => "done",
        /// Not needed: no zone's cards changed, so no visual can be stale.
        Skipped => "skipped",
        Failed => "failed",
    }
);

/// Subject colours, assigned once in slot order and then persisted. The UI
/// maps each key to a palette in `src/app.css` (`[data-color='...']`).
pub const SUBJECT_COLORS: &[&str] = &["violet", "blue", "amber", "green", "rose", "teal", "indigo", "orange"];

pub fn color_for_slot(slot: i64) -> &'static str {
    SUBJECT_COLORS[(slot.rem_euclid(SUBJECT_COLORS.len() as i64)) as usize]
}
