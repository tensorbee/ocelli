//! The decoded members of a temporal volume share one patient grid.

use alloc::collections::BTreeMap;
use glam::DMat3;
use ocelli_cache::Budgeted;
use ocelli_core::{Pt, World, spacing_pair_agrees};
use ocelli_pixel::DIRECTION_COSINE_TOLERANCE;

use crate::{
    FrameOfReferenceUid, LATERAL_BOUND_MM, PlaneCandidate, Volume, VolumeError, VoxelKind,
};

/// Geometry that must agree for every timepoint of one volume.
#[derive(Clone, Debug, PartialEq)]
pub struct TemporalGeometry {
    /// Width, height and slice count.
    pub dims: [u32; 3],
    /// Column, row and slice step in millimetres.
    pub spacing: [f64; 3],
    /// Patient location of voxel zero.
    pub origin: Pt<World>,
    /// Orthonormal direction columns in patient space.
    pub direction: DMat3,
    /// The stored voxel kind.
    pub voxel: VoxelKind,
}

impl TemporalGeometry {
    /// Read the assembled volume's geometry.
    #[must_use]
    pub fn from_volume(volume: &Volume) -> Self {
        Self {
            dims: volume.dims,
            spacing: volume.spacing,
            origin: volume.origin,
            direction: volume.direction,
            voxel: volume.voxel,
        }
    }

    /// Compare against another temporal member using the existing volume and image spacing bounds.
    #[must_use]
    pub fn agrees_with(&self, volume: &Volume) -> bool {
        let [x, y, z] = self.spacing;
        let [other_x, other_y, other_z] = volume.spacing;
        let directions = (self.direction - volume.direction).to_cols_array();
        self.dims == volume.dims
            && self.voxel == volume.voxel
            && spacing_pair_agrees(x, y, other_x, other_y)
            && (z - other_z).abs() <= LATERAL_BOUND_MM
            && (self.origin.x - volume.origin.x).abs() <= LATERAL_BOUND_MM
            && (self.origin.y - volume.origin.y).abs() <= LATERAL_BOUND_MM
            && (self.origin.z - volume.origin.z).abs() <= LATERAL_BOUND_MM
            && directions
                .into_iter()
                .all(|component| component.abs() <= DIRECTION_COSINE_TOLERANCE)
    }
}

/// A requested decoded timepoint cannot join the temporal volume.
#[derive(Debug, PartialEq, thiserror::Error)]
pub enum TemporalError {
    /// The request does not name a declared timepoint.
    #[error("temporal-gap")]
    TemporalGap,
    /// The timepoint is already present.
    #[error("temporal-duplicate")]
    TemporalDuplicate,
    /// The dimensions, voxel kind, frame of reference or patient geometry differ.
    #[error("temporal-geometry-mismatch")]
    TemporalGeometryMismatch,
    /// The required spatial assembly refused the slice headers.
    #[error(transparent)]
    Volume(#[from] VolumeError),
}

/// Decoded members indexed by time. Empty times allocate no voxel store.
pub struct TemporalVolume {
    times: u32,
    geometry: Option<(FrameOfReferenceUid, TemporalGeometry)>,
    volumes: BTreeMap<u32, Volume>,
}

impl TemporalVolume {
    /// Reserve the declared time axis, initially with no decoded members.
    ///
    /// # Errors
    /// Refuses a zero-length time axis.
    pub fn new(times: u32) -> Result<Self, TemporalError> {
        if times == 0 {
            return Err(TemporalError::TemporalGap);
        }
        Ok(Self {
            times,
            geometry: None,
            volumes: BTreeMap::new(),
        })
    }

    /// Number of declared timepoints, including those absent from memory.
    #[must_use]
    pub const fn times(&self) -> u32 {
        self.times
    }

    /// Number of slices on the established shared grid, or zero before assembly.
    #[must_use]
    pub fn slices(&self) -> u32 {
        self.geometry.as_ref().map_or(0, |(_, grid)| grid.dims[2])
    }

    /// Read an assembled member without affecting its lifetime.
    #[must_use]
    pub fn volume_at(&self, time: u32) -> Option<&Volume> {
        self.volumes.get(&time)
    }

    /// Access an assembled member for incremental placement of slice samples.
    pub fn volume_at_mut(&mut self, time: u32) -> Option<&mut Volume> {
        self.volumes.get_mut(&time)
    }

    /// Assemble one selected timepoint with the ordinary spatial rules.
    ///
    /// # Errors
    /// Refuses invalid time, geometry, spatial assembly and an existing member.
    pub fn assemble_timepoint(
        &mut self,
        time: u32,
        candidate: PlaneCandidate,
    ) -> Result<(), TemporalError> {
        let reference = candidate.frame_of_reference.clone();
        let volume = Volume::assemble_planes(candidate)?;
        self.install_timepoint(time, reference, volume)
    }

    /// Adopt an existing decoded candidate after checking its shared geometry.
    ///
    /// # Errors
    /// Refuses invalid time, geometry or an existing member. Held members stay in place.
    pub fn install_timepoint(
        &mut self,
        time: u32,
        reference: FrameOfReferenceUid,
        volume: Volume,
    ) -> Result<(), TemporalError> {
        if time >= self.times {
            return Err(TemporalError::TemporalGap);
        }
        if self.volumes.contains_key(&time) {
            return Err(TemporalError::TemporalDuplicate);
        }
        if let Some((held_reference, geometry)) = &self.geometry {
            if *held_reference != reference || !geometry.agrees_with(&volume) {
                return Err(TemporalError::TemporalGeometryMismatch);
            }
        } else {
            self.geometry = Some((reference, TemporalGeometry::from_volume(&volume)));
        }
        self.volumes.insert(time, volume);
        Ok(())
    }

    /// Release one assembled member, preserving the shared geometry for reload.
    pub fn release_timepoint(&mut self, time: u32) -> Option<Volume> {
        self.volumes.remove(&time)
    }

    /// Bytes owned by the decoded members and their stored pyramid levels.
    #[must_use]
    pub fn resident_bytes(&self) -> usize {
        self.volumes
            .values()
            .map(Budgeted::bytes)
            .fold(0, usize::saturating_add)
    }
}
