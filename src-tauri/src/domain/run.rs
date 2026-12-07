//! What one integration run changed, in terms the UI can show
//! ("1 subject created · 6 zones · 14 cards") and act on (open the
//! affected subject).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeSummary {
    pub subjects_created: u32,
    pub zones_created: u32,
    pub cards_created: u32,
    pub cards_updated: u32,
    pub evidence_added: u32,
    pub links_added: u32,
    /// Subjects whose knowledge changed, in the order they were first touched.
    #[serde(default)]
    pub subject_ids: Vec<String>,
}

impl ChangeSummary {
    pub fn touch_subject(&mut self, id: &str) {
        if !self.subject_ids.iter().any(|known| known == id) {
            self.subject_ids.push(id.to_string());
        }
    }
}
