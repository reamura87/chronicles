//! A seam yields one item. Keep the owner's receipt as the single durable
//! record for both inventory and depletion. Sorted for streaming lookups.
use super::*;

#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Mineral {
    Iron,
    Copper,
    Gold,
    Silver,
    Coal,
    Quartz,
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Extraction {
    pub(super) node: NodeId,
    pub(super) mineral: Mineral,
    pub(super) owner: Option<CharacterId>,
    #[serde(default,skip_serializing_if="Option::is_none")]
    pub(super) warehouse: Option<u64>,
}

impl HarvestLedger {
    pub(super) fn release_minerals(&mut self, owner: &CharacterId) {
        for receipt in &mut self.deposits {
            if receipt.owner.as_ref() == Some(owner) {
                receipt.owner = None;
            }
        }
    }

    /// It has gone into something. The seam it came from stays empty.
    pub(super) fn spend_mineral(&mut self, owner: &CharacterId, mineral: Mineral, count: u32) {
        let theirs = |e: &&mut Extraction| e.mineral == mineral && e.owner.as_ref() == Some(owner);
        for receipt in self.deposits.iter_mut().filter(theirs).take(count as usize) {
            receipt.owner = None;
        }
    }

    pub fn exhausted(&self, node: NodeId) -> bool {
        self.deposits
            .binary_search_by_key(&node, |e| e.node)
            .is_ok()
    }

    pub fn mineral_count(&self, owner: &CharacterId, mineral: Mineral) -> u32 {
        self.deposits
            .iter()
            .filter(|e| e.mineral == mineral && e.owner.as_ref() == Some(owner))
            .count() as u32
    }

    pub fn mined_sites(&self) -> impl ExactSizeIterator<Item = (NodeId, Mineral)> + '_ {
        self.deposits.iter().map(|e| (e.node, e.mineral))
    }
}

impl WorldState {
    pub(super) fn minerals_valid(&self) -> bool {
        let seams = &self.harvest.deposits;
        seams.windows(2).all(|p| p[0].node < p[1].node)
            && seams.iter().all(|e| {
                e.node.source == Source::Boulder
                    && e.warehouse.is_none_or(|id| id != 0 && e.owner.is_none() && self.harvest.stores.contains_key(&id))
                    && e.owner
                        .as_ref()
                        .is_none_or(|id| self.characters.contains_key(id))
            })
    }

    /// The region supplies the veins accessible on the current storey. A
    /// cancelled swing or crossing out of reach before impact earns nothing.
    pub fn mine_deposit(
        &mut self,
        actor: &CharacterId,
        node: NodeId,
        catalog: impl FnOnce(NodeId) -> Option<Mineral>,
    ) -> Result<Mineral, HarvestError> {
        if node.source != Source::Boulder {
            return Err(HarvestError::Unknown);
        }
        let mineral = catalog(node).ok_or(HarvestError::Unknown)?;
        if !self.character_life(actor).is_ok_and(|life| life.is_alive()) {
            return Err(HarvestError::Unavailable);
        }
        let at = self
            .spatial_state(actor)
            .ok_or(HarvestError::Unavailable)?
            .position();
        if !node.in_reach(at) {
            return Err(HarvestError::TooFar);
        }
        let entries = &mut self.harvest.deposits;
        let index = match entries.binary_search_by_key(&node, |e| e.node) {
            Ok(_) => return Err(HarvestError::Depleted),
            Err(i) => i,
        };
        entries.insert(
            index,
            Extraction {
                node,
                mineral,
                owner: Some(actor.clone()),
                warehouse: None,
            },
        );
        Ok(mineral)
    }
}
