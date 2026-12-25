use ocelli_viewport::shared_annotations::SharedAnnotations;
use serde_json::{Value, json};

const A: &str = "00000000-0000-4000-8000-000000000001";
const B: &str = "00000000-0000-4000-8000-000000000002";

#[test]
fn concurrent_records_and_reordered_edits_converge() -> Result<(), Box<dyn std::error::Error>> {
    let mut a = SharedAnnotations::new(A).ok_or("A")?;
    let mut b = SharedAnnotations::new(B).ok_or("B")?;
    let left = a.publish(0, 0, "2.25.11", Some("{}")).ok_or("left")?;
    let right = b.publish(0, 0, "2.25.22", Some("{}")).ok_or("right")?;
    assert!(a.merge(&right));
    assert!(b.merge(&left));
    let edit_a = a
        .publish(0, 0, "2.25.11", Some("{\"a\":1}"))
        .ok_or("A edit")?;
    let edit_b = b
        .publish(0, 0, "2.25.11", Some("{\"b\":2}"))
        .ok_or("B edit")?;
    assert!(a.merge(&edit_b));
    assert!(!b.merge(&edit_a));
    assert!(!a.merge(&left));
    assert_eq!(a.snapshot(), b.snapshot());
    let snapshot: Value = serde_json::from_str(&a.snapshot().ok_or("snapshot")?)?;
    assert_eq!(snapshot.pointer("/0/group"), Some(&json!("{\"b\":2}")));
    Ok(())
}

#[test]
fn deletion_before_create_stays_deleted_even_after_a_later_edit()
-> Result<(), Box<dyn std::error::Error>> {
    let mut a = SharedAnnotations::new(A).ok_or("A")?;
    let mut b = SharedAnnotations::new(B).ok_or("B")?;
    let first = a.publish(0, 0, "2.25.11", Some("{}")).ok_or("create")?;
    let removal = a.publish(0, 0, "2.25.11", None).ok_or("remove")?;
    assert!(b.merge(&removal));
    assert!(!b.merge(&first));
    let mut stale = SharedAnnotations::new(B).ok_or("stale peer")?;
    assert!(stale.merge(&first));
    let _ = stale.publish(0, 0, "2.25.11", Some("{\"a\":1}"));
    let edit = stale
        .publish(0, 0, "2.25.11", Some("{\"a\":2}"))
        .ok_or("edit")?;
    assert!(!b.merge(&edit));
    assert!(b.publish(0, 0, "2.25.11", Some("{}")).is_none());
    assert_eq!(a.snapshot(), b.snapshot());
    Ok(())
}

#[test]
fn malformed_and_cross_frame_updates_leave_the_record_intact()
-> Result<(), Box<dyn std::error::Error>> {
    let mut a = SharedAnnotations::new(A).ok_or("A")?;
    let record = a.publish(4, 2, "2.25.11", Some("{}")).ok_or("seed")?;
    let before = a.snapshot();
    assert!(!a.merge(&" ".repeat(32769)));
    let mut invalid: Value = serde_json::from_str(&record)?;
    *invalid.get_mut("frame").ok_or("frame")? = json!(3);
    *invalid.get_mut("clock").ok_or("clock")? = json!(505);
    assert!(!a.merge(&invalid.to_string()));
    assert_eq!(a.snapshot(), before);
    assert!(a.publish(4, 2, "2.25.11", Some("{\"a\":1}")).is_some());
    Ok(())
}
