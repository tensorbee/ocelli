//! F-122. GPU residency admission, pins, generations and queue retirement.
//!
//! The expected values come from HLD section 30 and the approved F-122 plan,
//! not from the implementation. A padded atlas cell is `edge^3` samples in the
//! allocated format, so a 16-bit edge brick costs `64^3 * 2 = 524288` bytes and
//! an 8 x 64 x 64 edge brick's direct payload is `8 * 64 * 64 * 2 = 65536`,
//! eight times smaller than the cell it occupies.

use ocelli_cache::{AtlasFormat, BrickKey, Pressure, Residency, ResidencyConfig, VolumeId};

const DEFAULT_BUDGET: usize = 268_435_456;

fn key(volume: u64, brick: [u32; 3]) -> BrickKey {
    BrickKey {
        volume: VolumeId(volume),
        time: 0,
        level: 0,
        brick,
    }
}

fn default_config(budget: usize) -> ResidencyConfig {
    ResidencyConfig::new(budget)
}

/// A small fixture with only the one staging cell reserved, so five cells of
/// budget really are five cells.
fn small_config(budget: usize) -> ResidencyConfig {
    ResidencyConfig::new(budget).with_retiring_cells(0)
}

fn bank(budget_cells: usize) -> Residency {
    let cell = AtlasFormat::U16.cell_bytes();
    let mut residency = Residency::new(default_config(budget_cells * cell));
    let configured = residency.configure_bank(AtlasFormat::U16, 2048);
    assert!(configured.is_ok(), "a 2048 3D limit admits a 64 edge bank");
    residency
}

fn small(budget_cells: usize) -> Residency {
    let cell = AtlasFormat::U16.cell_bytes();
    let mut residency = Residency::new(small_config(budget_cells * cell));
    let configured = residency.configure_bank(AtlasFormat::U16, 2048);
    assert!(configured.is_ok(), "a 2048 3D limit admits a 64 edge bank");
    residency
}

/// A bank bounded by a device 3D limit, with only the staging reserve.
fn bounded(budget_cells: usize, max_dim: u32) -> Residency {
    let cell = AtlasFormat::U16.cell_bytes();
    let mut residency = Residency::new(small_config(budget_cells * cell));
    let configured = residency.configure_bank(AtlasFormat::U16, max_dim);
    assert!(configured.is_ok(), "a {max_dim} 3D limit admits a bank");
    residency
}

#[test]
fn the_atlas_cell_is_the_padded_allocated_backing() {
    assert_eq!(AtlasFormat::U16.cell_bytes(), 524_288);
    assert_eq!(AtlasFormat::I16.cell_bytes(), 524_288);
    assert_eq!(AtlasFormat::U8.cell_bytes(), 2_097_152);
    assert_eq!(AtlasFormat::F32.cell_bytes(), 1_048_576);
    // A 16-bit full brick and an 8 x 64 x 64 edge brick's direct payload.
    assert_eq!(64 * 64 * 64 * 2, 524_288);
    assert_eq!(8 * 64 * 64 * 2, 65_536);
    // The edge brick occupies a whole padded cell, eight times its payload.
    assert_eq!(AtlasFormat::U16.cell_bytes() / 65_536, 8);
}

#[test]
fn the_chunk_estimate_charges_padded_cells_and_the_full_indirection_grid() {
    // HLD 30. Three visible U16 cells occupy 3 * 64^3 * 2 bytes
    // even at a clipped edge. Every one of the 12 grid entries costs 4 bytes.
    let footprint = AtlasFormat::U16.chunk_footprint(3, 12);
    assert!(footprint.is_some());
    if let Some(footprint) = footprint {
        assert_eq!(footprint.cells, 3);
        assert_eq!(footprint.grid_bricks, 12);
        assert_eq!(footprint.cell_bytes, 1_572_864);
        assert_eq!(footprint.indirection_bytes, 48);
        assert_eq!(footprint.estimated_bytes, 1_572_912);
    }
}

#[test]
fn the_bank_capacity_is_the_largest_padded_pack_inside_the_budget() {
    let mut residency = bank(512);
    assert!(residency.charge_indirection(1, 2_592).is_ok());
    assert!(residency.charge_indirection(2, 2_592).is_ok());
    // 512 cells of budget, seventeen reserve cells, two row indirections of
    // 2592 bytes each, is 494 packed 16-bit cells.
    let expected = (DEFAULT_BUDGET - 2 * 2_592) / AtlasFormat::U16.cell_bytes() - 17;
    assert_eq!(
        usize::try_from(residency.max_cells(AtlasFormat::U16)).ok(),
        Some(expected)
    );
    assert_eq!(expected, 494);
    assert_eq!(residency.capacity(AtlasFormat::U16), 0);
    assert_eq!(
        residency.used(),
        17 * AtlasFormat::U16.cell_bytes() + 2 * 2_592
    );
}

#[test]
fn one_byte_over_the_budget_admits_one_fewer_cell() {
    let cell = AtlasFormat::U16.cell_bytes();
    let exact = 494 * cell + 17 * cell + 2 * 2_592;
    let mut exact_budget = Residency::new(default_config(exact));
    assert!(exact_budget.configure_bank(AtlasFormat::U16, 2048).is_ok());
    assert!(exact_budget.charge_indirection(1, 2_592).is_ok());
    assert!(exact_budget.charge_indirection(2, 2_592).is_ok());
    assert_eq!(exact_budget.max_cells(AtlasFormat::U16), 494);
    let mut first_over = Residency::new(default_config(exact - 1));
    assert!(first_over.configure_bank(AtlasFormat::U16, 2048).is_ok());
    assert!(first_over.charge_indirection(1, 2_592).is_ok());
    assert!(first_over.charge_indirection(2, 2_592).is_ok());
    assert_eq!(first_over.max_cells(AtlasFormat::U16), 493);
}

#[test]
fn a_two_gib_device_bounds_the_atlas_by_its_3d_dimension() {
    let cell = AtlasFormat::U16.cell_bytes();
    let mut residency = Residency::new(default_config(512 * cell));
    assert!(residency.configure_bank(AtlasFormat::U16, 256).is_ok());
    // 256 / 64 is four cells per axis, so 64 cells, 32 MiB.
    assert_eq!(residency.max_cells(AtlasFormat::U16), 64);
    let mut eight = Residency::new(default_config(512 * cell));
    assert!(eight.configure_bank(AtlasFormat::U8, 256).is_ok());
    // 256 / 128 is two cells per axis, so eight cells, 16 MiB.
    assert_eq!(eight.max_cells(AtlasFormat::U8), 8);
}

#[test]
fn two_rows_share_one_charge_and_a_late_trial_admits_without_eviction() {
    // F-122. A growth charges the old atlas until queue safety, so a bank
    // that reaches four cells peaks at six and a later five-cell growth peaks
    // higher again. Twelve cells leave room for both growths.
    let mut residency = small(12);
    let shared = key(1, [0, 0, 0]);
    let a = key(1, [1, 0, 0]);
    let b = key(2, [0, 0, 0]);
    let c = key(1, [2, 0, 0]);
    let first = residency.begin(AtlasFormat::U16, &[shared, a], 1, false);
    assert!(first.is_ok());
    let Some(first) = first.ok() else { return };
    assert_eq!(first.upload.len(), 2);
    residency.commit(first);
    let second = residency.begin(AtlasFormat::U16, &[shared, b], 1, false);
    assert!(second.is_ok());
    let Some(second) = second.ok() else { return };
    // The shared key is a hit, so only `b` is uploaded.
    assert_eq!(second.upload.len(), 1);
    assert_eq!(second.reused, [shared]);
    residency.commit(second);
    assert_eq!(residency.resident(), 3);
    assert_eq!(residency.stats().admissions, 3);
    // Hits and misses are recorded once at the accepted bind, not by the
    // upload that committed the cells.
    assert_eq!(residency.stats().hits, 0);
    residency.note_bind(&[shared, b], 1, 1);
    assert_eq!(residency.stats().hits, 1);
    assert_eq!(residency.stats().misses, 1);
    let late = residency.begin(AtlasFormat::U16, &[shared, a, c], 1, false);
    assert!(late.is_ok(), "one free cell admits c without eviction");
    let Some(late) = late.ok() else { return };
    assert_eq!(late.upload.len(), 1);
    residency.commit(late);
    assert_eq!(residency.resident(), 4);
    assert_eq!(residency.stats().evictions, 0);
}

#[test]
fn a_failed_late_trial_rolls_back_only_its_staged_key() {
    // Twelve cells cover the two growth peaks, as the peer fixture above.
    let mut residency = small(12);
    let shared = key(1, [0, 0, 0]);
    let a = key(1, [1, 0, 0]);
    let b = key(2, [0, 0, 0]);
    let c = key(1, [2, 0, 0]);
    let first = residency.begin(AtlasFormat::U16, &[shared, a], 1, false);
    assert!(first.is_ok());
    if let Ok(first) = first {
        residency.commit(first);
    }
    let second = residency.begin(AtlasFormat::U16, &[shared, b], 1, false);
    assert!(second.is_ok());
    if let Ok(second) = second {
        residency.commit(second);
    }
    let late = residency.begin(AtlasFormat::U16, &[shared, a, c], 1, false);
    assert!(late.is_ok());
    if let Ok(late) = late {
        residency.rollback(late);
    }
    // K, A and B stay committed and row 2's B survives. Only C was staged.
    assert!(residency.is_resident(&shared));
    assert!(residency.is_resident(&a));
    assert!(residency.is_resident(&b));
    assert!(!residency.is_resident(&c));
    assert_eq!(residency.resident(), 3);
    assert_eq!(residency.pinned(&shared), 2);
    assert_eq!(residency.pinned(&a), 1);
    assert_eq!(residency.pinned(&b), 1);
    // A later sufficient trial works.
    let later = residency.begin(AtlasFormat::U16, &[shared, a, c], 1, false);
    assert!(later.is_ok());
    if let Ok(later) = later {
        residency.commit(later);
    }
    assert!(residency.is_resident(&c));
}

#[test]
fn a_pinned_cell_is_never_an_eviction_candidate() {
    let mut residency = small(4);
    let shared = key(1, [0, 0, 0]);
    let pinned = key(1, [1, 0, 0]);
    let loose = key(1, [2, 0, 0]);
    let trial = residency.begin(AtlasFormat::U16, &[shared, pinned, loose], 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    // Row 1 still binds the pinned key, row 2 holds the others.
    let held = residency.begin(AtlasFormat::U16, &[shared, loose], 1, false);
    assert!(held.is_ok());
    if let Ok(held) = held {
        residency.commit(held);
    }
    let wants = key(1, [3, 0, 0]);
    let refused = residency.begin(AtlasFormat::U16, &[wants], 1, false);
    assert!(refused.is_err());
    assert_eq!(
        refused.err(),
        Some(Pressure {
            tier: ocelli_cache::CacheTier::Gpu,
            used: residency.used(),
            budget: residency.budget(),
        })
    );
    // Row 2 stops binding its keys. The pinned cell is not an eviction
    // candidate, even when it is the oldest use.
    residency.unpin(&shared);
    residency.unpin(&shared);
    residency.unpin(&loose);
    residency.unpin(&loose);
    assert!(residency.evict(&shared));
    assert!(residency.evict(&loose));
    assert!(!residency.evict(&pinned));
    assert!(residency.is_resident(&pinned));
    assert_eq!(residency.stats().evictions, 2);
    residency.settle();
    let retry = residency.begin(AtlasFormat::U16, &[wants], 1, false);
    assert!(retry.is_ok(), "queue retirement frees the evicted slots");
    if let Ok(retry) = retry {
        residency.commit(retry);
    }
    assert!(residency.is_resident(&wants));
}

#[test]
fn retiring_bytes_stay_charged_until_the_queue_retires() {
    let mut residency = Residency::new(
        ResidencyConfig::new(10 * AtlasFormat::U16.cell_bytes()).with_retiring_cells(0),
    );
    assert!(residency.configure_bank(AtlasFormat::U16, 2048).is_ok());
    // Nine cells of capacity beside the one staging cell.
    assert_eq!(residency.max_cells(AtlasFormat::U16), 9);
    let keys: Vec<_> = (0..9).map(|x| key(1, [x, 0, 0])).collect();
    let trial = residency.begin(AtlasFormat::U16, &keys, 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    assert_eq!(residency.resident(), 9);
    // Evict one unpinned cell. The total charge stays where it was.
    let before = residency.used();
    let Some(last) = keys.get(8) else {
        return;
    };
    residency.unpin(last);
    assert!(residency.release(last));
    assert_eq!(residency.used(), before);
    assert_eq!(residency.resident(), 8);
    assert_eq!(residency.retiring(), 1);
    let wants = key(1, [9, 0, 0]);
    let refused = residency.begin(AtlasFormat::U16, &[wants], 1, false);
    assert!(refused.is_err(), "no free slot before queue retirement");
    residency.settle();
    assert_eq!(residency.retiring(), 0);
    let retry = residency.begin(AtlasFormat::U16, &[wants], 1, false);
    assert!(retry.is_ok(), "queue retirement frees one slot");
    if let Ok(retry) = retry {
        residency.commit(retry);
    }
    assert!(residency.is_resident(&wants));
}

#[test]
fn a_generation_change_makes_a_stale_cell_a_miss() {
    let mut residency = small(4);
    let held = key(1, [0, 0, 0]);
    let trial = residency.begin(AtlasFormat::U16, &[held], 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    let stale = residency.begin(AtlasFormat::U16, &[held], 2, false);
    assert!(stale.is_ok());
    if let Ok(stale) = stale {
        assert_eq!(stale.upload.len(), 1, "a new generation reuses the cell");
        assert_eq!(stale.reused, []);
        residency.commit(stale);
    }
    assert_eq!(residency.resident(), 1);
}

#[test]
fn indirection_is_charged_per_row_and_shrinks_the_capacity() {
    let cell = AtlasFormat::U16.cell_bytes();
    let mut residency = Residency::new(default_config(512 * cell));
    assert!(residency.configure_bank(AtlasFormat::U16, 2048).is_ok());
    assert_eq!(residency.max_cells(AtlasFormat::U16), 495);
    assert!(residency.charge_indirection(1, 2_592).is_ok());
    assert!(residency.charge_indirection(2, 2_592).is_ok());
    assert_eq!(residency.max_cells(AtlasFormat::U16), 494);
    assert_eq!(residency.used(), 17 * cell + 2 * 2_592);
    residency.release_indirection(2);
    // One indirection of 2592 bytes is still less than one 524288-byte cell,
    // so the packed capacity stays 494.
    assert_eq!(residency.max_cells(AtlasFormat::U16), 494);
}

#[test]
fn two_banks_share_one_budget_and_never_both_reach_the_whole() {
    let u16 = AtlasFormat::U16.cell_bytes();
    let u8 = AtlasFormat::U8.cell_bytes();
    let mut residency = Residency::new(default_config(DEFAULT_BUDGET));
    assert!(residency.configure_bank(AtlasFormat::U16, 2048).is_ok());
    assert_eq!(residency.used(), 17 * u16);
    assert!(residency.configure_bank(AtlasFormat::U8, 2048).is_ok());
    // The reserve is seventeen cells of the largest active cell, 34 MiB.
    assert_eq!(residency.used(), 17 * u8);
    let sixteen: Vec<_> = (0..200).map(|x| key(1, [x, 0, 0])).collect();
    let trial = residency.begin(AtlasFormat::U16, &sixteen, 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    assert!(residency.used() <= DEFAULT_BUDGET);
    let eight: Vec<_> = (0..110).map(|x| key(2, [x, 0, 0])).collect();
    let refused = residency.begin(AtlasFormat::U8, &eight, 1, false);
    assert!(
        refused.is_err(),
        "the second bank cannot size to the whole budget"
    );
    // A smaller U8 set fits the shared remainder.
    let small: Vec<_> = (0..10).map(|x| key(2, [x, 0, 0])).collect();
    let admitted = residency.begin(AtlasFormat::U8, &small, 1, false);
    assert!(admitted.is_ok());
    if let Ok(admitted) = admitted {
        residency.commit(admitted);
    }
    assert!(residency.used() <= DEFAULT_BUDGET);
    assert_eq!(
        residency.used(),
        residency.capacity(AtlasFormat::U16) as usize * u16
            + residency.capacity(AtlasFormat::U8) as usize * u8
            + 17 * u8
    );
    assert!(residency.capacity(AtlasFormat::U16) < 494);
    assert!(residency.capacity(AtlasFormat::U8) < 110);
}

#[test]
fn releasing_a_volume_retires_every_level_of_its_cells() {
    let mut residency = small(8);
    let keys = [key(7, [0, 0, 0]), key(7, [1, 0, 0]), key(8, [0, 0, 0])];
    let trial = residency.begin(AtlasFormat::U16, &keys, 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    for key in &keys {
        residency.unpin(key);
    }
    assert_eq!(residency.release_volume(VolumeId(7)), 2);
    assert_eq!(residency.resident(), 1);
    assert!(residency.is_resident(&keys[2]));
}

#[test]
fn replacing_a_resident_key_keeps_its_cell_and_does_not_admit_again() {
    let mut residency = small(4);
    let key = key(1, [0, 0, 0]);
    let trial = residency.begin(AtlasFormat::U16, &[key], 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    let Some(index) = residency.cell_index(&key) else {
        return;
    };
    assert_eq!(
        residency.replace(&key, AtlasFormat::U16, false),
        Some(index)
    );
    assert_eq!(residency.cell_index(&key), Some(index));
    assert_eq!(residency.resident(), 1);
    assert_eq!(residency.stats().admissions, 1);
    assert_eq!(residency.replace(&key, AtlasFormat::U8, false), None);
}

#[test]
fn a_pin_protects_a_cell_and_unpin_releases_it() {
    let mut residency = small(2);
    let key = key(1, [0, 0, 0]);
    let trial = residency.begin(AtlasFormat::U16, &[key], 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    // An upload hands its cell to the next bind, so it drops the trial pin.
    residency.unpin(&key);
    assert!(residency.pin(&key));
    assert_eq!(residency.pinned(&key), 1);
    assert!(!residency.evict(&key));
    residency.unpin(&key);
    assert!(residency.evict(&key));
    assert!(!residency.pin(&key));
}

#[test]
fn an_indirection_deduction_shrinks_the_advertised_capacity_without_charging() {
    let residency = bank(512);
    let before = residency.used();
    let without = residency.max_cells(AtlasFormat::U16);
    let with = residency.max_cells_less(AtlasFormat::U16, 2_592);
    assert!(with < without);
    assert_eq!(residency.used(), before);
}

#[test]
fn a_growth_charges_old_and_new_capacity_until_settle() {
    let cell = AtlasFormat::U16.cell_bytes();
    let mut residency = bank(32);
    let first: Vec<_> = (0..4).map(|index| key(1, [index, 0, 0])).collect();
    let trial = residency.begin(AtlasFormat::U16, &first, 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    assert_eq!(residency.capacity(AtlasFormat::U16), 4);
    assert_eq!(residency.used(), (17 + 4) * cell);
    let second: Vec<_> = (4..8).map(|index| key(1, [index, 0, 0])).collect();
    let trial = residency.begin(AtlasFormat::U16, &second, 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    // The new capacity and the old atlas both stay charged until queue
    // safety, so the peak carries the growth's old and new backing.
    assert_eq!(residency.capacity(AtlasFormat::U16), 8);
    assert_eq!(residency.used(), (17 + 8 + 4) * cell);
    assert_eq!(residency.stats().peak_used, (17 + 8 + 4) * cell);
    residency.settle();
    assert_eq!(residency.used(), (17 + 8) * cell);
    assert_eq!(residency.reusable_slots(AtlasFormat::U16), 0);
}

#[test]
fn a_growth_leaves_room_for_the_speculative_lookahead() {
    // F-122. The atlas doubles to the target pack, so a mandatory growth
    // from sixteen to twenty cells lands on thirty-two and leaves twelve
    // free cells. Speculation spends that headroom without growing again.
    let cell = AtlasFormat::U16.cell_bytes();
    let mut residency = bank(96);
    let first: Vec<_> = (0..16).map(|index| key(1, [index, 0, 0])).collect();
    let trial = residency.begin(AtlasFormat::U16, &first, 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    assert_eq!(residency.capacity(AtlasFormat::U16), 16);
    let second: Vec<_> = (16..20).map(|index| key(1, [index, 0, 0])).collect();
    let trial = residency.begin(AtlasFormat::U16, &second, 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    assert_eq!(residency.capacity(AtlasFormat::U16), 32);
    assert_eq!(residency.reusable_slots(AtlasFormat::U16), 12);
    let lookahead: Vec<_> = (20..24).map(|index| key(1, [index, 0, 0])).collect();
    let trial = residency.begin(AtlasFormat::U16, &lookahead, 1, true);
    assert!(trial.is_ok(), "the spare cells admit the lookahead");
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    assert_eq!(residency.capacity(AtlasFormat::U16), 32);
    assert_eq!(residency.stats().speculative_admissions, 4);
    // The old atlas is still charged until queue safety, then drops.
    assert_eq!(residency.used(), (17 + 32 + 16) * cell);
    residency.settle();
    assert_eq!(residency.used(), (17 + 32) * cell);
}

#[test]
fn the_one_slot_reclaim_picks_the_oldest_unpinned_and_speculative_first() {
    // Four cells plus the one staging reserve.
    let mut residency = small(5);
    let keys: Vec<_> = (0..4).map(|index| key(1, [index, 0, 0])).collect();
    let trial = residency.begin(AtlasFormat::U16, &keys, 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    for key in &keys {
        residency.unpin(key);
    }
    assert_eq!(residency.capacity(AtlasFormat::U16), 4);
    // Reclaim a slot so a speculative cell can enter the full bank.
    if let Some(first) = keys.first() {
        assert!(residency.release(first));
    }
    residency.settle();
    let speculative = key(1, [4, 0, 0]);
    let trial = residency.begin(AtlasFormat::U16, &[speculative], 1, true);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    residency.unpin(&speculative);
    assert_eq!(residency.reusable_slots(AtlasFormat::U16), 0);
    // Speculation sorts first, then the oldest mandatory key.
    assert_eq!(
        residency.lru_unpinned_one(AtlasFormat::U16),
        Some(speculative)
    );
    assert!(residency.evict(&speculative));
    assert_eq!(residency.reusable_slots(AtlasFormat::U16), 1);
    assert_eq!(
        residency.lru_unpinned_one(AtlasFormat::U16),
        keys.get(1).copied()
    );
    residency.settle();
    assert_eq!(residency.reusable_slots(AtlasFormat::U16), 1);
    assert_eq!(residency.free_slots(AtlasFormat::U16), 1);
    assert_eq!(residency.resident(), 3);
}

#[test]
fn a_growth_fits_the_bytes_left_and_one_less_refuses_unchanged() {
    let cell = AtlasFormat::U16.cell_bytes();
    let keys: Vec<_> = (0..4).map(|index| key(1, [index, 0, 0])).collect();
    let first_key = key(1, [0, 0, 0]);
    let new_key = key(1, [4, 0, 0]);
    let mut union = keys.clone();
    union.push(new_key);
    // Four pinned cells and the one staging reserve are already charged. The
    // union of five needs one upload, so old 4 + new 5 + staging 1 is exactly
    // ten cells. Doubling to eight would refuse an exact fit.
    let mut exact = small(10);
    let first = exact.begin(AtlasFormat::U16, &keys, 1, false);
    assert!(first.is_ok());
    if let Ok(first) = first {
        exact.commit(first);
    }
    exact.settle();
    assert_eq!(exact.capacity(AtlasFormat::U16), 4);
    assert_eq!(exact.used(), 5 * cell);
    let trial = exact.begin(AtlasFormat::U16, &union, 1, false);
    assert!(
        trial.is_ok(),
        "old 4 + new 5 + staging 1 is exactly ten cells"
    );
    if let Ok(trial) = trial {
        assert_eq!(trial.upload.len(), 1);
        assert_eq!(trial.grown.map(|(_, capacity)| capacity), Some(5));
        exact.commit(trial);
    }
    assert_eq!(exact.capacity(AtlasFormat::U16), 5);
    // The new five cells and the old four retiring cells both stay charged.
    assert_eq!(exact.used(), 10 * cell);
    exact.settle();
    assert_eq!(exact.used(), 6 * cell);

    // One cell less leaves four after the old atlas and the staging reserve,
    // one short of the five-cell union, so nothing changes.
    let mut tight = small(9);
    let first = tight.begin(AtlasFormat::U16, &keys, 1, false);
    assert!(first.is_ok());
    if let Ok(first) = first {
        tight.commit(first);
    }
    tight.settle();
    let refused = tight.begin(AtlasFormat::U16, &union, 1, false);
    assert!(
        refused.is_err(),
        "nine cells leave only four for the growth"
    );
    assert_eq!(tight.capacity(AtlasFormat::U16), 4);
    assert_eq!(tight.used(), 5 * cell);
    assert_eq!(tight.resident(), 4);
    assert!(!tight.is_resident(&new_key));
    assert_eq!(tight.pinned(&new_key), 0);
    assert_eq!(tight.pinned(&first_key), 1);
}

#[test]
fn a_later_growth_counts_the_retiring_atlas_until_settle() {
    let cell = AtlasFormat::U16.cell_bytes();
    let first: Vec<_> = (0..4).map(|index| key(1, [index, 0, 0])).collect();
    let second: Vec<_> = (4..8).map(|index| key(1, [index, 0, 0])).collect();
    let first_third_key = key(1, [8, 0, 0]);
    let third: Vec<_> = (8..12).map(|index| key(1, [index, 0, 0])).collect();
    let mut residency = small(24);
    let trial = residency.begin(AtlasFormat::U16, &first, 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    residency.settle();
    assert_eq!(residency.capacity(AtlasFormat::U16), 4);
    assert_eq!(residency.used(), 5 * cell);
    let trial = residency.begin(AtlasFormat::U16, &second, 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    // The second growth leaves the old four-cell atlas retiring until queue
    // safety, so the charge is the new eight plus the old four.
    assert_eq!(residency.capacity(AtlasFormat::U16), 8);
    assert_eq!(residency.used(), 13 * cell);
    // The third growth needs twelve cells and eleven remain while the old
    // atlas is still charged, so it refuses and changes nothing.
    let refused = residency.begin(AtlasFormat::U16, &third, 1, false);
    assert!(refused.is_err(), "the retiring atlas leaves eleven cells");
    assert_eq!(residency.capacity(AtlasFormat::U16), 8);
    assert_eq!(residency.used(), 13 * cell);
    assert_eq!(residency.resident(), 8);
    assert_eq!(residency.pinned(&first_third_key), 0);
    residency.settle();
    assert_eq!(residency.used(), 9 * cell);
    // After settle fifteen cells remain, so the third growth lands on
    // fifteen, the doubling target bounded by the bytes left.
    let trial = residency.begin(AtlasFormat::U16, &third, 1, false);
    assert!(
        trial.is_ok(),
        "after settle fifteen cells remain for the growth"
    );
    if let Ok(trial) = trial {
        assert_eq!(trial.upload.len(), 4);
        assert_eq!(trial.grown.map(|(_, capacity)| capacity), Some(15));
        residency.commit(trial);
    }
    assert_eq!(residency.capacity(AtlasFormat::U16), 15);
    assert_eq!(residency.used(), 24 * cell);
    residency.settle();
    assert_eq!(residency.used(), 16 * cell);
}

#[test]
fn a_prime_union_rounds_up_to_the_smallest_grid_the_device_admits() {
    let cell = AtlasFormat::U16.cell_bytes();
    let keys: Vec<_> = (0..5).map(|index| key(1, [index, 0, 0])).collect();
    // A 256 3D limit packs four 64 edge cells per axis, so no grid holds
    // exactly five cells. The smallest grid that does is 1 by 2 by 3, six
    // cells, and seven cells of budget cover the staging reserve plus it.
    for budget in 7..=10 {
        let mut residency = bounded(budget, 256);
        let trial = residency.begin(AtlasFormat::U16, &keys, 1, false);
        assert!(
            trial.is_ok(),
            "budget {budget} admits five cells in a six-cell grid"
        );
        if let Ok(trial) = trial {
            assert_eq!(trial.grown.map(|(_, capacity)| capacity), Some(6));
            residency.commit(trial);
        }
        assert_eq!(residency.capacity(AtlasFormat::U16), 6);
        assert_eq!(residency.used(), (1 + 6) * cell);
        assert_eq!(residency.resident(), 5);
    }
    // Six cells leave five after the staging reserve, short of the six-cell
    // grid, so the trial refuses and changes nothing.
    let mut tight = bounded(6, 256);
    let refused = tight.begin(AtlasFormat::U16, &keys, 1, false);
    assert!(refused.is_err(), "five affordable cells cannot hold five");
    assert_eq!(tight.capacity(AtlasFormat::U16), 0);
    assert_eq!(tight.used(), cell);
    assert_eq!(tight.resident(), 0);
    for key in &keys {
        assert_eq!(tight.pinned(key), 0);
    }
}

#[test]
fn the_packed_maximum_matches_an_independent_axis_product_for_every_capacity()
-> Result<(), std::num::TryFromIntError> {
    // F-122 review pass 2. An independent enumerator over every axis product
    // within the four-per-axis device limit checks that `pack_fit` reports
    // the true maximum at or below each capacity, not a skipped row.
    let per_axis = 256 / 64;
    for capacity in 1..=64_u32 {
        let residency = bounded(usize::try_from(capacity)? + 1, 256);
        let mut expected = 0;
        for x in 1..=per_axis {
            for y in 1..=per_axis {
                for z in 1..=per_axis {
                    let total = x * y * z;
                    if total <= capacity && total > expected {
                        expected = total;
                    }
                }
            }
        }
        assert_eq!(
            residency.max_cells(AtlasFormat::U16),
            expected,
            "capacity {capacity} packs to its true maximum"
        );
    }
    Ok(())
}

/// The smallest product of three axes bounded by `per_axis` that is at least
/// `capacity`, by direct enumeration.
fn smallest_axis_product(capacity: u32, per_axis: u32) -> Option<u32> {
    let mut best: Option<u32> = None;
    for x in 1..=per_axis {
        for y in 1..=per_axis {
            for z in 1..=per_axis {
                let total = x * y * z;
                if total < capacity {
                    continue;
                }
                best = match best {
                    None => Some(total),
                    Some(current) if total < current => Some(total),
                    other => other,
                };
            }
        }
    }
    best
}

#[test]
fn every_new_union_admits_at_its_smallest_grid_and_refuses_one_cell_less()
-> Result<(), Box<dyn std::error::Error>> {
    // F-122 review pass 2 D1. A new union of any size on a four-per-axis bank
    // grows to the smallest feasible grid, and a budget one cell short of
    // that grid refuses unchanged. The twenty-five cell union is the case
    // the ceil_sqrt search missed by trying 2 by 4 by 4 instead of 3 by 3 by 3.
    let cell = AtlasFormat::U16.cell_bytes();
    let per_axis = 256 / 64;
    for capacity in 1..=64_u32 {
        let smallest_grid =
            smallest_axis_product(capacity, per_axis).ok_or("no grid on a four-per-axis bank")?;
        let smallest = usize::try_from(smallest_grid)?;
        let size = usize::try_from(capacity)?;
        let keys: Vec<_> = (0..capacity).map(|index| key(1, [index, 0, 0])).collect();
        let mut exact = bounded(smallest + 1, 256);
        let trial = exact.begin(AtlasFormat::U16, &keys, 1, false);
        assert!(
            trial.is_ok(),
            "size {size} admits at its smallest grid of {smallest} cells plus staging"
        );
        if let Ok(trial) = trial {
            assert_eq!(trial.upload.len(), size);
            assert_eq!(
                trial.grown.map(|(_, capacity)| capacity),
                Some(smallest_grid)
            );
            exact.commit(trial);
        }
        assert_eq!(exact.capacity(AtlasFormat::U16), smallest_grid);
        assert_eq!(exact.used(), (smallest + 1) * cell);
        assert_eq!(exact.resident(), size);

        let mut tight = bounded(smallest, 256);
        let refused = tight.begin(AtlasFormat::U16, &keys, 1, false);
        assert!(
            refused.is_err(),
            "size {size} needs {smallest} cells, one cell less refuses"
        );
        assert_eq!(tight.capacity(AtlasFormat::U16), 0);
        assert_eq!(tight.used(), cell);
        assert_eq!(tight.resident(), 0);
        for key in &keys {
            assert_eq!(tight.pinned(key), 0);
        }
    }
    Ok(())
}

#[test]
fn a_reclaimed_slot_is_consumed_by_its_commit() {
    // F-122 review pass 2 D1, the collision the probe reproduced. A release
    // and settle make cell zero reusable. The first commit must consume it,
    // so a second reclaim cycle assigns cell one instead of overwriting a
    // live key at cell zero.
    let mut residency = small(5);
    let slot_zero = key(1, [0, 0, 0]);
    let slot_one = key(1, [1, 0, 0]);
    let keys = [slot_zero, slot_one, key(1, [2, 0, 0]), key(1, [3, 0, 0])];
    let trial = residency.begin(AtlasFormat::U16, &keys, 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    for key in &keys {
        residency.unpin(key);
    }
    assert!(residency.release(&slot_zero));
    residency.settle();
    let first = key(1, [4, 0, 0]);
    let trial = residency.begin(AtlasFormat::U16, &[first], 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        assert_eq!(trial.upload.first().map(|(_, index)| *index), Some(0));
        residency.commit(trial);
    }
    residency.unpin(&first);
    assert_eq!(residency.cell_index(&first), Some(0));

    assert!(residency.release(&slot_one));
    residency.settle();
    let second = key(1, [5, 0, 0]);
    let trial = residency.begin(AtlasFormat::U16, &[second], 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        assert_eq!(trial.upload.first().map(|(_, index)| *index), Some(1));
        residency.commit(trial);
    }
    residency.unpin(&second);
    assert_eq!(residency.cell_index(&second), Some(1));
    assert_eq!(residency.cell_index(&first), Some(0));
}

#[test]
fn a_batch_consumes_every_reclaimed_slot_and_the_next_batch_uses_new_ones() {
    let mut residency = small(7);
    let slot_zero = key(1, [0, 0, 0]);
    let slot_one = key(1, [1, 0, 0]);
    let slot_two = key(1, [2, 0, 0]);
    let slot_three = key(1, [3, 0, 0]);
    let keys = [
        slot_zero,
        slot_one,
        slot_two,
        slot_three,
        key(1, [4, 0, 0]),
        key(1, [5, 0, 0]),
    ];
    let trial = residency.begin(AtlasFormat::U16, &keys, 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    for key in &keys {
        residency.unpin(key);
    }
    assert!(residency.release(&slot_zero));
    assert!(residency.release(&slot_two));
    residency.settle();
    let first_batch: Vec<_> = (6..8).map(|index| key(1, [index, 0, 0])).collect();
    let trial = residency.begin(AtlasFormat::U16, &first_batch, 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        let indices: Vec<u32> = trial.upload.iter().map(|(_, index)| *index).collect();
        assert_eq!(indices, vec![0, 2]);
        residency.commit(trial);
    }
    for key in &first_batch {
        residency.unpin(key);
    }

    assert!(residency.release(&slot_one));
    assert!(residency.release(&slot_three));
    residency.settle();
    let second_batch: Vec<_> = (8..10).map(|index| key(1, [index, 0, 0])).collect();
    let trial = residency.begin(AtlasFormat::U16, &second_batch, 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        let indices: Vec<u32> = trial.upload.iter().map(|(_, index)| *index).collect();
        assert_eq!(indices, vec![1, 3]);
        residency.commit(trial);
    }
    for key in &second_batch {
        residency.unpin(key);
    }
    let mut indices: Vec<u32> = residency
        .resident_keys()
        .iter()
        .filter_map(|key| residency.cell_index(key))
        .collect();
    indices.sort_unstable();
    indices.dedup();
    assert_eq!(indices.len(), residency.resident());
}

#[test]
fn a_mixed_union_reuses_a_hit_and_consumes_one_reclaimed_slot() {
    let mut residency = small(5);
    let slot_zero = key(1, [0, 0, 0]);
    let reused = key(1, [1, 0, 0]);
    let slot_two = key(1, [2, 0, 0]);
    let base = [slot_zero, reused, slot_two];
    let trial = residency.begin(AtlasFormat::U16, &base, 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    for key in &base {
        residency.unpin(key);
    }
    assert!(residency.release(&slot_zero));
    residency.settle();
    let fresh = key(1, [3, 0, 0]);
    let trial = residency.begin(AtlasFormat::U16, &[reused, fresh], 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        assert_eq!(trial.reused, vec![reused]);
        assert_eq!(trial.upload.len(), 1);
        assert_eq!(trial.upload.first().map(|(_, index)| *index), Some(0));
        residency.commit(trial);
    }
    residency.unpin(&reused);
    residency.unpin(&fresh);
    assert_eq!(residency.cell_index(&reused), Some(1));
    assert_eq!(residency.cell_index(&fresh), Some(0));

    // A later reclaim must not hand cell zero to a second live key.
    assert!(residency.release(&slot_two));
    residency.settle();
    let later = key(1, [4, 0, 0]);
    let trial = residency.begin(AtlasFormat::U16, &[later], 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        assert_eq!(trial.upload.first().map(|(_, index)| *index), Some(2));
        residency.commit(trial);
    }
    residency.unpin(&later);
    assert_eq!(residency.cell_index(&later), Some(2));
    assert_eq!(residency.cell_index(&fresh), Some(0));
}

#[test]
fn a_refused_or_rolled_back_trial_leaves_the_reclaimed_slot_usable() {
    let mut residency = small(5);
    let slot_zero = key(1, [0, 0, 0]);
    let slot_one = key(1, [1, 0, 0]);
    let keys = [slot_zero, slot_one, key(1, [2, 0, 0]), key(1, [3, 0, 0])];
    let trial = residency.begin(AtlasFormat::U16, &keys, 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    for key in &keys {
        residency.unpin(key);
    }
    assert!(residency.release(&slot_zero));
    residency.settle();
    assert_eq!(residency.free_slots(AtlasFormat::U16), 1);
    // Two uploads need two cells, and no growth fits, so the trial refuses
    // without consuming the one free slot.
    let pair: Vec<_> = (4..6).map(|index| key(1, [index, 0, 0])).collect();
    let refused = residency.begin(AtlasFormat::U16, &pair, 1, false);
    assert!(refused.is_err());
    assert_eq!(residency.free_slots(AtlasFormat::U16), 1);
    let single = key(1, [6, 0, 0]);
    let trial = residency.begin(AtlasFormat::U16, &[single], 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        assert_eq!(trial.upload.first().map(|(_, index)| *index), Some(0));
        residency.commit(trial);
    }
    residency.unpin(&single);
    assert_eq!(residency.cell_index(&single), Some(0));

    // A rollback releases only its pins, so the slot stays assignable.
    assert!(residency.release(&slot_one));
    residency.settle();
    let rolled = key(1, [7, 0, 0]);
    let trial = residency.begin(AtlasFormat::U16, &[rolled], 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.rollback(trial);
    }
    assert_eq!(residency.pinned(&rolled), 0);
    assert!(!residency.is_resident(&rolled));
    let next = key(1, [8, 0, 0]);
    let trial = residency.begin(AtlasFormat::U16, &[next], 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        assert_eq!(trial.upload.first().map(|(_, index)| *index), Some(1));
        residency.commit(trial);
    }
    residency.unpin(&next);
    assert_eq!(residency.cell_index(&next), Some(1));
}

#[test]
fn pressure_with_pins_and_speculation_reuses_a_slot_without_colliding() {
    let mut residency = small(5);
    let slot_zero = key(1, [0, 0, 0]);
    let slot_one = key(1, [1, 0, 0]);
    let slot_two = key(1, [2, 0, 0]);
    let slot_three = key(1, [3, 0, 0]);
    let keys = [slot_zero, slot_one, slot_two, slot_three];
    let trial = residency.begin(AtlasFormat::U16, &keys, 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        residency.commit(trial);
    }
    for key in &keys {
        residency.unpin(key);
    }
    // Two rows pin disjoint peers.
    for key in &keys {
        assert!(residency.pin(key));
    }
    residency.unpin(&slot_zero);
    assert!(residency.release(&slot_zero));
    residency.settle();
    let look = key(1, [4, 0, 0]);
    let trial = residency.begin(AtlasFormat::U16, &[look], 1, true);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        assert_eq!(trial.upload.first().map(|(_, index)| *index), Some(0));
        residency.commit(trial);
    }
    residency.unpin(&look);
    assert!(residency.is_speculative(&look));
    // A second row drops its first peer. The mandatory admission must take
    // cell one, not the speculative cell zero that is still live.
    residency.unpin(&slot_one);
    assert!(residency.release(&slot_one));
    residency.settle();
    let mandatory = key(1, [5, 0, 0]);
    let trial = residency.begin(AtlasFormat::U16, &[mandatory], 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        assert_eq!(trial.upload.first().map(|(_, index)| *index), Some(1));
        residency.commit(trial);
    }
    residency.unpin(&mandatory);
    assert_eq!(residency.cell_index(&look), Some(0));
    assert_eq!(residency.cell_index(&mandatory), Some(1));
    // Under full pressure the speculative cell is evicted first, and its
    // slot is then reused without colliding with the live mandatory peer.
    let next = key(1, [6, 0, 0]);
    let refused = residency.begin(AtlasFormat::U16, &[next], 1, false);
    assert!(refused.is_err());
    assert!(residency.evict(&look));
    residency.settle();
    let trial = residency.begin(AtlasFormat::U16, &[next], 1, false);
    assert!(trial.is_ok());
    if let Ok(trial) = trial {
        assert_eq!(trial.upload.first().map(|(_, index)| *index), Some(0));
        residency.commit(trial);
    }
    residency.unpin(&next);
    assert!(!residency.is_resident(&look));
    assert_eq!(residency.cell_index(&next), Some(0));
    assert_eq!(residency.cell_index(&mandatory), Some(1));
    for (key, index) in [(&slot_two, 2), (&slot_three, 3)] {
        assert_eq!(residency.pinned(key), 1);
        assert!(residency.is_resident(key));
        assert_eq!(residency.cell_index(key), Some(index));
    }
}

#[test]
fn one_volume_pins_and_releases_each_timepoint_independently() {
    let zero = key(7, [0, 0, 0]);
    let one = BrickKey { time: 1, ..zero };
    let mut residency = small(12);
    let Some(trial) = residency
        .begin(AtlasFormat::U16, &[zero, one], 1, false)
        .ok()
    else {
        unreachable!("two timepoints fit");
    };
    assert_eq!(trial.upload.len(), 2);
    residency.commit(trial);
    residency.unpin(&zero);
    residency.unpin(&one);
    assert_ne!(residency.cell_index(&zero), residency.cell_index(&one));
    assert!(residency.pin(&zero));
    assert!(residency.pin(&one));
    assert_eq!(residency.release_timepoint(zero.volume, zero.time), 0);
    residency.unpin(&zero);
    assert_eq!(residency.release_timepoint(zero.volume, zero.time), 1);
    assert!(!residency.is_resident(&zero));
    assert!(residency.is_resident(&one));
    residency.unpin(&one);
    assert_eq!(residency.release_volume(zero.volume), 1);
}
