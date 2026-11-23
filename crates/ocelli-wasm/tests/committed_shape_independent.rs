//! Independent F-279 AC9 controls through the public Session API.
//! Four bytes per sample. A2x2 extent admits4 mono or12 RGB samples.
//! Debug names permit compiled semantic RED before Shape is introduced.
#![cfg(feature = "render-worker")]
use ocelli_viewport::commands::StackViewport;
use ocelli_wasm::{FrameMeta, Session, SessionError};
type TestResult = Result<(), String>;
fn session() -> Result<Session, String> {
    Ok(Session::new(
        StackViewport::try_identity(7).map_err(|_| "identity viewport".to_owned())?,
    ))
}
fn slot(session: &mut Session, bytes: &[u8]) -> Result<u32, String> {
    let len = u32::try_from(bytes.len()).map_err(|_| "fixture length".to_owned())?;
    let address = session.alloc(len);
    assert_ne!(address, 0, "small synthetic slot");
    let ticket = session.bulk_ticket();
    assert_ne!(ticket, 0);
    session
        .bulk_mut(address)
        .ok_or_else(|| "fixture slot".to_owned())?
        .copy_from_slice(bytes);
    Ok(ticket)
}
fn meta(generation: u32) -> FrameMeta {
    FrameMeta {
        viewport: 7,
        columns: 2,
        rows: 2,
        generation,
    }
}
fn shape(result: Result<(), SessionError>) {
    assert!(
        matches!(result, Err(error) if format!("{error:?}") == "Shape"),
        "admission must name Shape before storing samples"
    );
}
#[test]
fn independent_unshaped_commits_leave_fresh_state_empty_and_consume_the_slot() -> TestResult {
    for bytes in [vec![0; 20], vec![0; 3], vec![0; 64]] {
        let mut session = session()?;
        let generation = session.viewport().generation();
        let len = u32::try_from(bytes.len()).map_err(|_| "tiny fixture".to_owned())?;
        let ticket = slot(&mut session, &bytes)?;
        shape(session.commit_frame(ticket, len, meta(3)));
        assert_eq!(session.bulk_ticket(), 0);
        assert!(
            !session.release_bulk(ticket),
            "refused slot consumed exactly once"
        );
        assert!(session.last_frame().is_empty());
        assert!(session.stored_samples().is_empty());
        assert_eq!(session.last_meta(), None);
        assert_eq!(session.viewport().generation(), generation);
    }
    Ok(())
}
#[test]
fn independent_both_declared_sample_kinds_still_commit() -> TestResult {
    for bytes in [vec![0; 16], vec![0; 48]] {
        let mut session = session()?;
        let len = u32::try_from(bytes.len()).map_err(|_| "tiny fixture".to_owned())?;
        let ticket = slot(&mut session, &bytes)?;
        assert_eq!(session.commit_frame(ticket, len, meta(3)), Ok(()));
        assert_eq!(session.last_frame(), bytes);
        assert_eq!(session.last_meta(), Some(meta(3)));
        assert_eq!(session.stored_samples().len(), bytes.len() / 4);
    }
    Ok(())
}
#[test]
fn independent_overflow_extent_refuses_without_publishing_empty_samples() -> TestResult {
    let mut session = session()?;
    let ticket = slot(&mut session, &[])?;
    shape(session.commit_frame(
        ticket,
        0,
        FrameMeta {
            viewport: 7,
            columns: 2_147_483_648,
            rows: 2_147_483_648,
            generation: 3,
        },
    ));
    assert_eq!(session.bulk_ticket(), 0);
    assert_eq!(session.last_meta(), None);
    assert!(session.last_frame().is_empty());
    Ok(())
}
fn replacement(cached: bool) -> TestResult {
    let mut session = session()?;
    assert!(session.bind_cpu(2.0, 2.0, 1.0).is_ok());
    let mut epoch = 0;
    if cached {
        let mut key = Vec::new();
        key.extend(7_u64.to_le_bytes());
        key.extend(0_u32.to_le_bytes());
        key.extend(0_u32.to_le_bytes());
        let ticket = slot(&mut session, &key)?;
        epoch = session
            .configure_stack(ticket, 16)
            .map_err(|_| "fixture stack".to_owned())?;
        assert_ne!(epoch, 0);
        assert_eq!(session.set_frame_budget(1024), 1);
    }
    let bytes: Vec<u8> = [10.0_f32, 20.0, 30.0, 40.0]
        .into_iter()
        .flat_map(f32::to_le_bytes)
        .collect();
    let ticket = slot(&mut session, &bytes)?;
    let accepted = if cached {
        session.commit_cached_frame(ticket, 16, meta(3), 0, epoch, 11)
    } else {
        session.commit_frame(ticket, 16, meta(3))
    };
    assert_eq!(accepted, Ok(()));
    let drawn = session
        .draw_committed_mono()
        .map_err(|_| "fixture CPU draw".to_owned())?;
    assert!(drawn.wrote);
    assert_ne!(session.publish_cpu_frame(drawn.extent), u64::MAX);
    let previous_bytes = session.last_frame().to_vec();
    let previous_samples: Vec<u32> = session
        .stored_samples()
        .iter()
        .map(|sample| sample.0.to_bits())
        .collect();
    let previous_meta = session.last_meta();
    let previous_generation = session.viewport().generation();
    let previous_visible = session.presented_frame().to_vec();
    assert!(
        !previous_visible.is_empty(),
        "compare real visible CPU bytes"
    );
    let ticket = slot(&mut session, &[0; 20])?;
    let refused = if cached {
        session.commit_cached_frame(ticket, 20, meta(99), 0, epoch, 22)
    } else {
        session.commit_frame(ticket, 20, meta(99))
    };
    shape(refused);
    assert_eq!(session.last_frame(), previous_bytes);
    assert_eq!(
        session
            .stored_samples()
            .iter()
            .map(|sample| sample.0.to_bits())
            .collect::<Vec<_>>(),
        previous_samples
    );
    assert_eq!(session.last_meta(), previous_meta);
    assert_eq!(session.viewport().generation(), previous_generation);
    assert_eq!(session.presented_frame(), previous_visible);
    assert_eq!(session.bulk_ticket(), 0);
    assert!(!session.release_bulk(ticket));
    if cached {
        assert!(session.frame_resident(0, epoch, 11, 2, 2));
        assert!(!session.frame_resident(0, epoch, 22, 2, 2));
    }
    let ticket = slot(&mut session, &bytes)?;
    let retry = if cached {
        session.commit_cached_frame(ticket, 16, meta(4), 0, epoch, 22)
    } else {
        session.commit_frame(ticket, 16, meta(4))
    };
    assert_eq!(retry, Ok(()));
    assert_eq!(session.last_meta(), Some(meta(4)));
    if cached {
        assert!(session.frame_resident(0, epoch, 22, 2, 2));
    }
    Ok(())
}

#[test]
fn independent_plain_bad_replacement_preserves_visible_state_then_retries() -> TestResult {
    replacement(false)
}

#[test]
fn independent_cached_bad_replacement_preserves_visible_cache_then_retries() -> TestResult {
    replacement(true)
}
