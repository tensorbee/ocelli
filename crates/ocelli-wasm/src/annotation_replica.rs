//! Metadata-only adapter for the linked annotation room.

use ocelli_viewport::shared_annotations::SharedAnnotations;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct AnnotationReplica {
    replica: SharedAnnotations,
}

#[wasm_bindgen(js_name = createAnnotationReplica)]
pub fn create_annotation_replica(actor: &str) -> Option<AnnotationReplica> {
    SharedAnnotations::new(actor).map(|replica| AnnotationReplica { replica })
}

#[wasm_bindgen]
impl AnnotationReplica {
    pub fn publish(
        &mut self,
        file: u32,
        frame: u32,
        id: &str,
        group: Option<String>,
    ) -> Option<String> {
        self.replica.publish(file, frame, id, group.as_deref())
    }

    pub fn merge(&mut self, record: &str) -> bool {
        self.replica.merge(record)
    }
}
