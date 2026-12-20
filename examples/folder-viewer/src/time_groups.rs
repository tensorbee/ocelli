//! The local folder viewer's bounded temporal index route, F-124.

use ocelli_dicom::{TemporalFrame, group_time_frames, is_valid_uid};
use serde_json::{Value, json};

use crate::link::plane_from_token;
use crate::preview::FRAME_LIST_CAP;

// A descriptor contains two u32 values, one 64-byte DICOM UID and one
// eleven-float/two-count link token. Allow 512 bytes including JSON framing.
pub(crate) const TIME_GROUPS_BODY_CAP: usize = FRAME_LIST_CAP * 512;

type FrameWire = (Option<u32>, Option<u32>, Option<String>, Option<String>);

/// The request is an array of position, count, reference and plane tuples in
/// the viewer's final display order. No file or pixel data crosses this route.
pub(crate) fn time_groups_json(body: &[u8]) -> Result<Value, String> {
    if body.len() > TIME_GROUPS_BODY_CAP {
        return Err("time-groups-too-large".to_owned());
    }
    let rows: Vec<FrameWire> =
        serde_json::from_slice(body).map_err(|_| "invalid-time-groups".to_owned())?;
    if rows.len() > FRAME_LIST_CAP {
        return Err("time-groups-too-large".to_owned());
    }
    let descriptors: Vec<_> = rows
        .iter()
        .map(|(position, count, reference, plane)| TemporalFrame {
            position: *position,
            count: *count,
            frame_of_reference: reference.as_deref().filter(|uid| is_valid_uid(uid)),
            plane: plane.as_deref().and_then(plane_from_token),
        })
        .collect();
    let groups = group_time_frames(&descriptors).map_err(|error| error.to_string())?;
    Ok(groups.map_or(Value::Null, |groups| {
        let inverse: Vec<_> = groups
            .inverse
            .iter()
            .map(|slot| [slot.time, slot.slice])
            .collect();
        json!({ "timeGroups": groups.time_groups, "inverse": inverse })
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inverse_maps_the_supplied_display_order_and_refuses_invalid_descriptors()
    -> Result<(), Box<dyn std::error::Error>> {
        let rows: Vec<_> = (0..8)
            .flat_map(|slice| {
                (1..=12).rev().map(move |time| {
                    (
                        Some(time),
                        Some(12_u32),
                        Some("2.25.124".to_string()),
                        Some(format!("0,0,{},1,0,0,0,1,0,1,1,64,64", slice * 3)),
                    )
                })
            })
            .collect();
        let group =
            |rows: &[FrameWire]| time_groups_json(&serde_json::to_vec(rows).unwrap_or_default());
        let axis = group(&rows)?;
        for time in 0..12 {
            for slice in 0..8 {
                let display = slice * 12 + 11 - time;
                let index = axis
                    .get("timeGroups")
                    .and_then(|groups| groups.get(time))
                    .and_then(|group| group.get(slice));
                assert_eq!(index, Some(&json!(display)));
                let mapped = axis.get("inverse").and_then(|inverse| inverse.get(display));
                assert_eq!(mapped, Some(&json!([time, slice])));
            }
        }
        assert_eq!(
            group(rows.get(1..).unwrap_or_default()),
            Err("temporal-gap".into())
        );
        let mut duplicate = rows.clone();
        if let Some(first) = rows.first() {
            duplicate.push(first.clone());
        }
        assert_eq!(group(&duplicate), Err("temporal-duplicate".into()));
        let mut partial = rows.clone();
        if let Some(first) = partial.first_mut() {
            first.0 = None;
        }
        assert_eq!(group(&partial), Err("temporal-position-missing".into()));
        let mut count = rows.clone();
        if let Some(first) = count.first_mut() {
            first.1 = Some(11);
        }
        assert_eq!(group(&count), Err("temporal-count-disagreement".into()));
        let mut geometry = rows;
        if let Some(first) = geometry.first_mut() {
            first.2 = Some("2.25.125".to_owned());
        }
        assert_eq!(group(&geometry), Err("temporal-geometry-mismatch".into()));
        assert_eq!(group(&[(None, None, None, None)]), Ok(Value::Null));
        Ok(())
    }
}
