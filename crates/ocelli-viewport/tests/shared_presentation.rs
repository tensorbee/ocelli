use ocelli_viewport::shared_presentation::SharedPresentation;
use serde_json::{Value, json};

const FIRST: &str = "00000000-0000-4000-8000-000000000001";
const SECOND: &str = "00000000-0000-4000-8000-000000000002";

fn presentation(file: u32, frame: u32, center: f32, width: f32, invert: bool) -> Value {
    json!({"file":file,"frame":frame,"series":{"file":0,"frame":0},
           "center":center,"width":width,"fn":"LINEAR","invert":invert})
}

fn applied(state: &SharedPresentation) -> Result<Value, serde_json::Error> {
    serde_json::from_str(&state.presentation().unwrap_or_default())
}

#[test]
fn concurrent_frame_and_window_changes_converge_in_both_orders()
-> Result<(), Box<dyn std::error::Error>> {
    let base = presentation(0, 0, 40.0, 400.0, false);
    let mut a = SharedPresentation::seed(FIRST, &base.to_string()).ok_or("seed A")?;
    let mut b =
        SharedPresentation::restore(SECOND, &a.state().ok_or("initial state")?).ok_or("seed B")?;
    assert!(a.publish(
        &base.to_string(),
        &presentation(0, 1, 40.0, 400.0, false).to_string()
    ));
    assert!(b.publish(
        &base.to_string(),
        &presentation(0, 0, 50.0, 100.0, true).to_string()
    ));
    let a_wire = a.state().ok_or("A state")?;
    let b_wire = b.state().ok_or("B state")?;
    assert!(a.merge(&b_wire));
    assert!(b.merge(&a_wire));
    assert_eq!(applied(&a)?, presentation(0, 1, 50.0, 100.0, true));
    assert_eq!(a.state(), b.state());
    assert!(!a.merge(&b_wire));
    assert!(!b.merge(&a_wire));
    Ok(())
}

#[test]
fn same_clock_tie_preserves_the_winning_window_as_a_group() -> Result<(), Box<dyn std::error::Error>>
{
    let base = presentation(0, 0, 40.0, 400.0, false);
    let mut a = SharedPresentation::seed(FIRST, &base.to_string()).ok_or("seed A")?;
    let mut b =
        SharedPresentation::restore(SECOND, &a.state().ok_or("initial state")?).ok_or("seed B")?;
    assert!(a.publish(
        &base.to_string(),
        &presentation(0, 0, 60.0, 400.0, false).to_string()
    ));
    let mut changed = presentation(0, 0, 40.0, 2.0, false);
    *changed.get_mut("fn").ok_or("window function")? = json!("SIGMOID");
    assert!(b.publish(&base.to_string(), &changed.to_string()));
    assert!(a.merge(&b.state().ok_or("B state")?));
    assert_eq!(applied(&a)?, changed);
    assert!(!b.merge(&a.state().ok_or("A state")?));
    Ok(())
}

#[test]
fn another_series_cannot_apply_its_window_or_polarity_to_the_selected_frame()
-> Result<(), Box<dyn std::error::Error>> {
    let base = presentation(0, 0, 40.0, 400.0, false);
    let mut a = SharedPresentation::seed(FIRST, &base.to_string()).ok_or("seed A")?;
    let mut b =
        SharedPresentation::restore(SECOND, &a.state().ok_or("initial state")?).ok_or("seed B")?;
    let mut different_series = presentation(3, 0, 70.0, 500.0, false);
    *different_series
        .get_mut("series")
        .and_then(|series| series.get_mut("file"))
        .ok_or("series file")? = json!(3);
    assert!(a.publish(&base.to_string(), &different_series.to_string()));
    assert!(b.publish(
        &base.to_string(),
        &presentation(0, 0, 50.0, 100.0, true).to_string()
    ));
    assert!(a.merge(&b.state().ok_or("B state")?));
    assert_eq!(applied(&a)?, different_series);
    assert!(b.merge(&a.state().ok_or("A state")?));
    assert_eq!(applied(&b)?, different_series);
    Ok(())
}

#[test]
fn malformed_update_does_not_block_a_later_valid_one() -> Result<(), Box<dyn std::error::Error>> {
    let base = presentation(0, 0, 40.0, 400.0, false);
    let mut a = SharedPresentation::seed(FIRST, &base.to_string()).ok_or("seed A")?;
    let mut b =
        SharedPresentation::restore(SECOND, &a.state().ok_or("initial state")?).ok_or("seed B")?;
    let changed = presentation(0, 2, 50.0, 100.0, true);
    assert!(b.publish(&base.to_string(), &changed.to_string()));
    let good_wire = b.state().ok_or("B state")?;
    let mut bad: Value = serde_json::from_str(&good_wire)?;
    let width = bad
        .pointer_mut("/window/value/value/width")
        .ok_or("window width")?;
    *width = json!(0);
    let original = a.state();
    assert!(!a.merge(&bad.to_string()));
    assert!(!a.merge(&" ".repeat(4097)));
    assert_eq!(a.state(), original);
    assert!(a.merge(&good_wire));
    assert_eq!(applied(&a)?, changed);
    Ok(())
}
