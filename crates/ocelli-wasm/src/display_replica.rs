//! Metadata-only adapter for the Compare linked-window replica.

use ocelli_viewport::shared_presentation::SharedPresentation;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct DisplayReplica {
    replica: SharedPresentation,
}

#[wasm_bindgen(js_name = createDisplayReplica)]
pub fn create_display_replica(actor: &str, record: &str, join: bool) -> Option<DisplayReplica> {
    let replica = if join {
        SharedPresentation::restore(actor, record)
    } else {
        SharedPresentation::seed(actor, record)
    }?;
    Some(DisplayReplica { replica })
}

#[wasm_bindgen]
impl DisplayReplica {
    pub fn admission(&self, record: &str) -> Option<String> {
        SharedPresentation::admission(record)
    }

    pub fn state(&self) -> Option<String> {
        self.replica.state()
    }

    pub fn presentation(&self) -> Option<String> {
        self.replica.presentation()
    }

    pub fn merge(&mut self, record: &str) -> bool {
        self.replica.merge(record)
    }

    pub fn publish(&mut self, previous: &str, next: &str) -> bool {
        self.replica.publish(previous, next)
    }
}
