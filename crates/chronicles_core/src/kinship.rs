use chronicles_ids::CharacterId;
use serde::{Deserialize, Serialize};

/// Structural basis of a family link; it does not infer social or emotional bonds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KinshipKind {
    Biological,
    Adoptive,
    Foster,
}

/// Directed parent-to-child fact. Sibling and ancestor views are derived from this graph.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parentage {
    pub parent: CharacterId,
    pub child: CharacterId,
    pub kind: KinshipKind,
}
