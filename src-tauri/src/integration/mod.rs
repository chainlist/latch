//! Automatic knowledge integration (spec 6): from a raw capture to atomic,
//! reversible, evidence-backed changes in the knowledge graph, in three
//! provider steps (extraction, integration, visuals) applied as one run.

pub mod context;
pub mod extraction;
pub mod integrate;
pub mod pipeline;
pub mod proposal;
pub mod quote;
pub mod undo;
pub mod visual_context;
