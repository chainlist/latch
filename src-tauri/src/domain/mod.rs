//! Domain vocabulary shared by the integration pipeline and the read models.
//! See docs/product-spec.md sections 4.2 and 4.3.

pub mod check;
pub mod limits;
pub mod payload;
pub mod run;

/// Declares a closed set of values stored as text in SQLite and sent as text
/// over IPC. One declaration gives serde, SQL conversion and parsing, so a new
/// value is added in exactly one place (plus the SQL CHECK in a migration and
/// the TypeScript union in `src/lib/api/types.ts`).
macro_rules! string_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
        pub enum $name {
            $(#[serde(rename = $text)] $variant),+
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
    /// Why an `update_card` changes a card. Supersession and dispute are
    /// explicit, never implied by recency (spec 6.2 rule 7).
    UpdateDisposition {
        Enrich => "enrich",
        Supersede => "supersede",
        Dispute => "dispute",
    }
);

string_enum!(
    DiagramKind {
        Flow => "flow",
        Hierarchy => "hierarchy",
        Comparison => "comparison",
        Timeline => "timeline",
        Metric => "metric",
        None => "none",
    }
);

string_enum!(
    Tone {
        Neutral => "neutral",
        Accent => "accent",
        Positive => "positive",
        Warning => "warning",
        Muted => "muted",
    }
);

/// Subject colours, assigned once in slot order and then persisted. The UI
/// maps each key to a palette in `src/app.css` (`[data-color='...']`).
pub const SUBJECT_COLORS: &[&str] = &["violet", "blue", "amber", "green", "rose", "teal", "indigo", "orange"];

pub fn color_for_slot(slot: i64) -> &'static str {
    SUBJECT_COLORS[(slot.rem_euclid(SUBJECT_COLORS.len() as i64)) as usize]
}
