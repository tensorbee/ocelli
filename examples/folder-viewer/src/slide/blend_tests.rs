use super::blend::{Plane, Tint, composite};
use ocelli_dicom::SlideSamples;

#[test]
fn native_optical_channels_add_linear_light_before_srgb_encoding() {
    // PS3.3 C.8.12.4 native unsigned MONOCHROME2 at one slide position.
    // Independent sRGB transfer: 128/255 with (255,64,0) plus
    // 16384/65535 with (64,255,255) gives (190,143,137).
    let eight = [128];
    let sixteen = 16_384_u16.to_le_bytes();
    let first = Plane::tinted(&eight, SlideSamples::Grey8, Tint::new([255, 64, 0]), 1.0);
    let second = Plane::tinted(
        &sixteen,
        SlideSamples::Grey16,
        Tint::new([64, 255, 255]),
        1.0,
    );
    let mut rgb = [0; 3];
    composite(&[first, second], &mut rgb);
    assert_eq!(rgb, [190, 143, 137]);
}

fn dense_source() -> serde_json::Value {
    serde_json::json!([{
        "00080008": {"vr":"CS","Value":["ORIGINAL","PRIMARY","VOLUME","NONE"]},
        "00080016": {"vr":"UI","Value":["1.2.840.10008.5.1.4.1.1.77.1.6"]},
        "00080018": {"vr":"UI","Value":["2.25.1463"]},
        "0020000D": {"vr":"UI","Value":["2.25.1461"]},
        "0020000E": {"vr":"UI","Value":["2.25.1462"]},
        "00200052": {"vr":"UI","Value":["2.25.1464"]},
        "00209311": {"vr":"CS","Value":["TILED_FULL"]},
        "00280002": {"vr":"US","Value":[1]},
        "00280004": {"vr":"CS","Value":["MONOCHROME2"]},
        "00280008": {"vr":"IS","Value":[2]},
        "00280010": {"vr":"US","Value":[1]},
        "00280011": {"vr":"US","Value":[2]},
        "00280100": {"vr":"US","Value":[8]},
        "00280101": {"vr":"US","Value":[8]},
        "00280102": {"vr":"US","Value":[7]},
        "00280103": {"vr":"US","Value":[0]},
        "00480006": {"vr":"UL","Value":[2]},
        "00480007": {"vr":"UL","Value":[1]},
        "00480008": {"vr":"SQ","Value":[{"0040072A":{"vr":"DS","Value":[0]},"0040073A":{"vr":"DS","Value":[0]}}]},
        "00480102": {"vr":"DS","Value":[1,0,0,0,1,0]},
        "00480105": {"vr":"SQ","Value":[
            {"00480106":{"vr":"SH","Value":["a"]}},
            {"00480106":{"vr":"SH","Value":["b"]}}
        ]},
        "00480302": {"vr":"UL","Value":[2]},
        "00480303": {"vr":"UL","Value":[1]},
        "52009229": {"vr":"SQ","Value":[{"00289110":{"vr":"SQ","Value":[{"00280030":{"vr":"DS","Value":[0.01,0.01]}}]}}]}
    }])
}

#[test]
fn a_new_composite_plan_cannot_read_an_old_group_or_replace_a_frame_on_refusal() {
    use super::{Error, Session};

    let base = "http://archive.invalid";
    let mut slide = Session::new(
        dense_source().to_string().as_bytes(),
        "2.25.1461",
        "2.25.1462",
        base,
    )
    .unwrap_or_else(|error| unreachable!("{error:?}"));
    let plan = |revision, channel| {
        serde_json::from_value(serde_json::json!({
            "revision": revision, "camera": {"origin":[0,0],"viewport":[2,1],"scale":1,"density":1},
            "channels": [{"channel":channel,"colour":[255,0,0],"gain":1}],
        }))
        .unwrap_or_else(|error| unreachable!("{error:?}"))
    };

    assert!(slide.blend_plan(plan(1, 0)).is_ok());
    assert!(matches!(slide.blend_input(1, 0, 0, None, base), Ok(false)));
    let part = b"--slide\r\nContent-Type: application/octet-stream\r\nContent-Location: /studies/2.25.1461/series/2.25.1462/instances/2.25.1463/frames/1\r\nContent-Length: 2\r\n\r\n\xff\x00\r\n--slide--\r\n";
    let media = "multipart/related; type=application/octet-stream; boundary=slide; transfer-syntax=1.2.840.10008.1.2.1";
    assert!(matches!(
        slide.blend_input(1, 0, 0, Some((part, media)), base),
        Ok(true)
    ));
    let wrong = b"--slide\r\nContent-Type: application/octet-stream\r\nContent-Location: /studies/2.25.1461/series/2.25.1462/instances/2.25.1463/frames/2\r\nContent-Length: 2\r\n\r\n\x00\xff\r\n--slide--\r\n";
    assert!(matches!(
        slide.blend_input(1, 0, 0, Some((wrong, media)), base),
        Err(Error::Invalid)
    ));
    assert!(matches!(slide.blend_plan(plan(2, 3)), Err(Error::Scope)));
    let drawn = slide.blend_work(1, 0).and_then(super::blend::Work::draw);
    assert!(matches!(drawn.as_deref(), Ok([0, 255, 0, 0, 0, 0, 0])));
    assert!(matches!(slide.blend_plan(plan(1, 1)), Err(Error::Scope)));

    assert!(slide.blend_plan(plan(2, 1)).is_ok());
    assert!(matches!(
        slide.blend_input(1, 0, 0, None, base),
        Err(Error::Scope)
    ));
    let blank = slide.blend_work(2, 0).and_then(super::blend::Work::draw);
    assert!(matches!(blank.as_deref(), Ok([1])));
    assert!(matches!(
        slide.blend_input(2, 0, 0, Some((part, media)), base),
        Err(Error::Invalid)
    ));
    assert!(matches!(slide.blend_input(2, 0, 0, None, base), Ok(false)));
}

#[test]
fn a_coarse_composite_uses_one_nearest_explicit_focus_and_verified_xy() {
    use serde_json::{Value, json};

    let set = |item: &mut Value, key: &str, field: Value| {
        item.as_object_mut()
            .unwrap_or_else(|| unreachable!("synthetic SOP is an object"))
            .insert(key.to_owned(), field);
    };
    let mut dense = dense_source()
        .as_array()
        .and_then(|rows| rows.first())
        .cloned()
        .unwrap_or_else(|| unreachable!("one synthetic SOP"));
    let paths = json!({"vr":"SQ","Value":[
        {"00480106":{"vr":"SH","Value":["a"]},"00220055":{"vr":"FL","Value":[470]},
         "00220016":{"vr":"SQ","Value":[{"00080100":{"vr":"SH","Value":["fluor"]},"00080102":{"vr":"SH","Value":["99LOCAL"]}}]}},
        {"00480106":{"vr":"SH","Value":["b"]},"00220055":{"vr":"FL","Value":[620]},
         "00220016":{"vr":"SQ","Value":[{"00080100":{"vr":"SH","Value":["fluor"]},"00080102":{"vr":"SH","Value":["99LOCAL"]}}]}}
    ]});
    set(&mut dense, "00480105", paths);
    set(&mut dense, "00480006", json!({"vr":"UL","Value":[4]}));
    set(&mut dense, "00480007", json!({"vr":"UL","Value":[2]}));
    set(&mut dense, "00280008", json!({"vr":"IS","Value":[8]}));
    set(
        &mut dense,
        "00480008",
        json!({"vr":"SQ","Value":[{
            "0040072A":{"vr":"DS","Value":[0]}, "0040073A":{"vr":"DS","Value":[0]},
            "0040074A":{"vr":"DS","Value":[1.0000000004]}
        }]}),
    );

    let mut sparse = dense.clone();
    let frame = |path, x, z| {
        json!({
            "00480207":{"vr":"SQ","Value":[{"00480106":{"vr":"SH","Value":[path]}}]},
            "0048021A":{"vr":"SQ","Value":[{
                "0048021E":{"vr":"SL","Value":[1]}, "0048021F":{"vr":"SL","Value":[1]},
                "0040072A":{"vr":"DS","Value":[x]}, "0040073A":{"vr":"DS","Value":[0]},
                "0040074A":{"vr":"DS","Value":[z]}
            }]}
        })
    };
    set(
        &mut sparse,
        "00080018",
        json!({"vr":"UI","Value":["2.25.1465"]}),
    );
    set(
        &mut sparse,
        "00209311",
        json!({"vr":"CS","Value":["TILED_SPARSE"]}),
    );
    set(&mut sparse, "00480006", json!({"vr":"UL","Value":[2]}));
    set(&mut sparse, "00480007", json!({"vr":"UL","Value":[1]}));
    set(&mut sparse, "00280008", json!({"vr":"IS","Value":[3]}));
    set(
        &mut sparse,
        "52009229",
        json!({"vr":"SQ","Value":[{"00289110":{"vr":"SQ","Value":[{"00280030":{"vr":"DS","Value":[0.02,0.02]}}]}}]}),
    );
    // A: position and closest explicit focal plane. B1: same logical tile
    // but contradictory X. B2: aligned in X/Y but on another explicit Z.
    set(
        &mut sparse,
        "52009230",
        json!({"vr":"SQ","Value":[
            frame("a", 0.0, 1.0), frame("b", 0.02, 1.0), frame("b", 0.0, 1.000000002)
        ]}),
    );
    let mut unsupported = sparse.clone();
    set(
        &mut unsupported,
        "00080018",
        json!({"vr":"UI","Value":["2.25.1460"]}),
    );
    set(
        &mut unsupported,
        "00280004",
        json!({"vr":"CS","Value":["MONOCHROME1"]}),
    );
    set(&mut unsupported, "00280008", json!({"vr":"IS","Value":[1]}));
    set(&mut unsupported, "00480302", json!({"vr":"UL","Value":[1]}));
    set(
        &mut unsupported,
        "00480105",
        json!({"vr":"SQ","Value":[{"00480106":{"vr":"SH","Value":["unavailable"]}}]}),
    );
    set(
        &mut unsupported,
        "52009230",
        json!({"vr":"SQ","Value":[frame("unavailable",0.0,1.0)]}),
    );
    let metadata = json!([unsupported, dense.clone(), sparse.clone()]).to_string();
    assert!(
        ocelli_dicom::discover_slide_pyramid_json(metadata.as_bytes()).is_ok(),
        "{:?}",
        ocelli_dicom::discover_slide_pyramid_json(metadata.as_bytes())
    );
    let mut slide = super::Session::new(
        metadata.as_bytes(),
        "2.25.1461",
        "2.25.1462",
        "http://archive.invalid",
    )
    .unwrap_or_else(|error| unreachable!("{error:?}"));
    let plan = |revision, channels| {
        serde_json::from_value(json!({
        "revision": revision, "camera": {"origin":[0,0],"viewport":[2,1],"scale":0.5,"density":1},
        "channels": channels,
    })).unwrap_or_else(|error| unreachable!("{error:?}"))
    };
    let a = json!({"channel":0,"colour":[255,0,0],"gain":1});
    let b = json!({"channel":1,"colour":[0,255,0],"gain":1});
    let bytes = slide
        .blend_plan(plan(1, json!([a, b])))
        .unwrap_or_else(|error| unreachable!("{error:?}"));
    let result: Value =
        serde_json::from_slice(&bytes).unwrap_or_else(|error| unreachable!("{error:?}"));
    assert_eq!(result.pointer("/level"), Some(&json!(1)));
    assert_eq!(
        result.pointer("/groups/0/frames/0/sop"),
        Some(&json!("2.25.1465"))
    );
    assert_eq!(result.pointer("/groups/0/frames/0/frame"), Some(&json!(1)));
    assert!(result.pointer("/groups/0/frames/1").is_none());
    let bytes = slide
        .blend_plan(plan(2, json!([b])))
        .unwrap_or_else(|error| unreachable!("{error:?}"));
    let result: Value =
        serde_json::from_slice(&bytes).unwrap_or_else(|error| unreachable!("{error:?}"));
    assert_eq!(result.pointer("/level"), Some(&json!(0)));
    assert_eq!(
        result.pointer("/groups/0/frames/0/channel"),
        Some(&json!(1))
    );

    let mut single_path_fine = dense.clone();
    let first_path = dense
        .pointer("/00480105/Value/0")
        .cloned()
        .unwrap_or_else(|| unreachable!("synthetic path a"));
    set(
        &mut single_path_fine,
        "00480105",
        json!({"vr":"SQ","Value":[first_path]}),
    );
    set(
        &mut single_path_fine,
        "00480302",
        json!({"vr":"UL","Value":[1]}),
    );
    set(
        &mut single_path_fine,
        "00280008",
        json!({"vr":"IS","Value":[4]}),
    );

    // An unsupported finest level cannot suppress the admitted coarser view.
    set(
        &mut dense,
        "00280004",
        json!({"vr":"CS","Value":["MONOCHROME1"]}),
    );
    set(&mut sparse, "00280008", json!({"vr":"IS","Value":[2]}));
    set(
        &mut sparse,
        "52009230",
        json!({"vr":"SQ","Value":[frame("a", 0.0, 1.0), frame("b", 0.0, 1.0)]}),
    );
    let metadata = json!([dense, sparse.clone()]).to_string();
    let mut slide = super::Session::new(
        metadata.as_bytes(),
        "2.25.1461",
        "2.25.1462",
        "http://archive.invalid",
    )
    .unwrap_or_else(|error| unreachable!("{error:?}"));
    assert!(slide.channels_limited);
    let bytes = slide
        .blend_plan(plan(1, json!([a, b])))
        .unwrap_or_else(|error| unreachable!("{error:?}"));
    let result: Value =
        serde_json::from_slice(&bytes).unwrap_or_else(|error| unreachable!("{error:?}"));
    assert_eq!(result.pointer("/level"), Some(&json!(1)));
    assert_eq!(
        result.pointer("/groups/0/frames/1/channel"),
        Some(&json!(1))
    );

    let metadata = json!([single_path_fine, sparse.clone()]).to_string();
    let mut slide = super::Session::new(
        metadata.as_bytes(),
        "2.25.1461",
        "2.25.1462",
        "http://archive.invalid",
    )
    .unwrap_or_else(|error| unreachable!("{error:?}"));
    let bytes = slide
        .blend_plan(plan(1, json!([a, b])))
        .unwrap_or_else(|error| unreachable!("{error:?}"));
    let result: Value =
        serde_json::from_slice(&bytes).unwrap_or_else(|error| unreachable!("{error:?}"));
    assert_eq!(result.pointer("/level"), Some(&json!(1)));
    assert_eq!(
        result.pointer("/groups/0/frames/1/channel"),
        Some(&json!(1))
    );

    // A supported representation with no physically placed tile must not
    // choose its shifted grid over two verified paths at this level.
    let mut displaced = sparse.clone();
    set(
        &mut displaced,
        "00080018",
        json!({"vr":"UI","Value":["2.25.1459"]}),
    );
    set(&mut displaced, "00280008", json!({"vr":"IS","Value":[1]}));
    let mut bad_tile = frame("a", 0.0, 1.0);
    let column = bad_tile
        .pointer_mut("/0048021A/Value/0/0048021E/Value/0")
        .unwrap_or_else(|| unreachable!("fixture matrix column"));
    *column = json!(2);
    set(
        &mut displaced,
        "52009230",
        json!({"vr":"SQ","Value":[bad_tile]}),
    );
    let metadata = json!([displaced.clone(), sparse.clone()]).to_string();
    let mut slide = super::Session::new(
        metadata.as_bytes(),
        "2.25.1461",
        "2.25.1462",
        "http://archive.invalid",
    )
    .unwrap_or_else(|error| unreachable!("{error:?}"));
    assert!(slide.channels_limited);
    let bytes = slide
        .blend_plan(plan(1, json!([a, b])))
        .unwrap_or_else(|error| unreachable!("{error:?}"));
    let result: Value =
        serde_json::from_slice(&bytes).unwrap_or_else(|error| unreachable!("{error:?}"));
    assert_eq!(
        result.pointer("/groups/0/frames/0/sop"),
        Some(&json!("2.25.1465"))
    );
    assert_eq!(
        result.pointer("/groups/0/frames/1/channel"),
        Some(&json!(1))
    );

    // Fix the displaced frame's physical position, but give its SOP a
    // distinct path C. Its valid grid still cannot displace the A/B group.
    let mut offset_c = frame("c", 0.02, 1.0);
    *offset_c
        .pointer_mut("/0048021A/Value/0/0048021E/Value/0")
        .unwrap_or_else(|| unreachable!("fixture matrix column")) = json!(2);
    set(&mut displaced, "00480302", json!({"vr":"UL","Value":[1]}));
    set(
        &mut displaced,
        "00480105",
        json!({"vr":"SQ","Value":[{"00480106":{"vr":"SH","Value":["c"]}}]}),
    );
    set(
        &mut displaced,
        "52009230",
        json!({"vr":"SQ","Value":[offset_c]}),
    );
    let metadata = json!([displaced, sparse]).to_string();
    let mut slide = super::Session::new(
        metadata.as_bytes(),
        "2.25.1461",
        "2.25.1462",
        "http://archive.invalid",
    )
    .unwrap_or_else(|error| unreachable!("{error:?}"));
    assert!(slide.channels_limited);
    let bytes = slide
        .blend_plan(plan(1, json!([a, b])))
        .unwrap_or_else(|error| unreachable!("{error:?}"));
    let result: Value =
        serde_json::from_slice(&bytes).unwrap_or_else(|error| unreachable!("{error:?}"));
    assert_eq!(
        result.pointer("/groups/0/frames/0/sop"),
        Some(&json!("2.25.1465"))
    );
    assert_eq!(
        result.pointer("/groups/0/frames/1/channel"),
        Some(&json!(1))
    );
    assert!(result.pointer("/groups/1").is_none());
}

#[test]
fn an_unacquired_optical_path_does_not_create_channel_controls() {
    use serde_json::{Value, json};
    let mut data = dense_source();
    let sop = data
        .pointer_mut("/0")
        .and_then(Value::as_object_mut)
        .unwrap_or_else(|| unreachable!("synthetic SOP"));
    sop.insert(
        "00209311".to_owned(),
        json!({"vr":"CS","Value":["TILED_SPARSE"]}),
    );
    sop.insert("00280008".to_owned(), json!({"vr":"IS","Value":[1]}));
    sop.insert(
        "52009230".to_owned(),
        json!({"vr":"SQ","Value":[{
            "00480207":{"vr":"SQ","Value":[{"00480106":{"vr":"SH","Value":["a"]}}]},
            "0048021A":{"vr":"SQ","Value":[{
                "0048021E":{"vr":"SL","Value":[1]}, "0048021F":{"vr":"SL","Value":[1]},
                "0040072A":{"vr":"DS","Value":[0]}, "0040073A":{"vr":"DS","Value":[0]},
                "0040074A":{"vr":"DS","Value":[0]}
            }]}
        }]}),
    );
    let slide = super::Session::new(
        data.to_string().as_bytes(),
        "2.25.1461",
        "2.25.1462",
        "http://archive.invalid",
    )
    .unwrap_or_else(|error| unreachable!("{error:?}"));
    assert!(slide.blend.is_none());
    assert!(slide.channels_limited);
}

#[test]
fn a_declared_non_identity_monochrome_slope_cannot_enter_channel_mode() {
    let mut source = dense_source();
    source
        .pointer_mut("/0")
        .and_then(serde_json::Value::as_object_mut)
        .unwrap_or_else(|| unreachable!("synthetic SOP object"))
        .insert(
            "00281053".to_owned(),
            serde_json::json!({"vr":"DS","Value":[2]}),
        );
    let mut slide = super::Session::new(
        source.to_string().as_bytes(),
        "2.25.1461",
        "2.25.1462",
        "http://archive.invalid",
    )
    .unwrap_or_else(|error| unreachable!("{error:?}"));
    let plan = serde_json::from_value(serde_json::json!({
        "revision":1,"camera":{"origin":[0,0],"viewport":[2,1],"scale":1,"density":1},
        "channels":[{"channel":0,"colour":[255,0,0],"gain":1}],
    }))
    .unwrap_or_else(|error| unreachable!("{error:?}"));
    assert!(matches!(slide.blend_plan(plan), Err(super::Error::Scope)));
}
