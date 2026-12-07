//! Scalar reads from the two sources of a held fusion plane.

use ocelli_core::{Pt, Stored, World};
use ocelli_volume::{FusionPlane, PlaneSample, world_on_plane};

use super::{FusionPairs, FusionTicket, VolumeRefusal, VolumeWorker};

pub(in crate::volume) struct FusionPoint {
    pub(in crate::volume) patient: Pt<World>,
    pub(in crate::volume) stored: [Option<Stored>; 2],
}

impl FusionPairs {
    pub(super) fn probe_ticket(
        &self,
        request: FusionTicket,
    ) -> Result<FusionTicket, VolumeRefusal> {
        // A pending replacement has not presented. The applied pair can
        // still answer only for its own viewport, generation and serial.
        let active = self
            .active
            .filter(|active| {
                active.viewport == request.viewport
                    && active.generation == request.generation
                    && active.serial == request.serial
            })
            .ok_or(VolumeRefusal::FusionStale)?;
        if active.sources != request.sources {
            return Err(VolumeRefusal::WrongResidency);
        }
        Ok(active)
    }
}

impl VolumeWorker {
    pub(in crate::volume) fn sample_fusion_point(
        &self,
        ticket: FusionTicket,
        plane: &FusionPlane,
        [column, row]: [u32; 2],
    ) -> Result<FusionPoint, VolumeRefusal> {
        if column >= plane.width || row >= plane.height {
            return Err(VolumeRefusal::NoSample);
        }
        let patient = world_on_plane(plane, column, row);
        let sample = |id| {
            let volume = self
                .residencies
                .iter()
                .find(|resident| resident.id == id)
                .ok_or(VolumeRefusal::UnknownResidency)?;
            Ok(match volume.volume.sample_world(patient) {
                PlaneSample::Present(value) => Some(Stored(value)),
                PlaneSample::Absent => None,
            })
        };
        let [back, front] = ticket.sources;
        Ok(FusionPoint {
            patient,
            stored: [sample(back)?, sample(front)?],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_and_stale_tickets_cannot_probe_the_committed_pair() {
        let active = FusionTicket {
            serial: 12,
            viewport: 3,
            generation: 4,
            sources: [27, 28],
        };
        let pending = FusionTicket {
            serial: 13,
            sources: [27, 29],
            ..active
        };
        let pairs = FusionPairs {
            active: Some(active),
            pending: Some(pending),
            ..FusionPairs::default()
        };
        assert_eq!(pairs.probe_ticket(active), Ok(active));
        for stale in [
            pending,
            FusionTicket {
                viewport: 2,
                ..active
            },
            FusionTicket {
                generation: 5,
                ..active
            },
        ] {
            assert_eq!(pairs.probe_ticket(stale), Err(VolumeRefusal::FusionStale));
        }
        let wrong_source = FusionTicket {
            sources: [28, 27],
            ..active
        };
        assert_eq!(
            pairs.probe_ticket(wrong_source),
            Err(VolumeRefusal::WrongResidency)
        );
    }
}
