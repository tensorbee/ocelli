//! The ray worker's complete appearance and scalar command layout.

use ocelli_render::{OpacityPreset, ShadeWeights, clip::ClipPlane, colour::VolumeRayColour};
use ocelli_viewport::view::f32_from_f64;

use super::VolumeRefusal;

const MAX_CLIP_PLANES: usize = 6;
const PLANE_BYTES: usize = 48;
const EMPTY_PLANE: ClipPlane = ClipPlane {
    origin_mm: [0.0; 3],
    normal: [0.0; 3],
};

#[derive(Clone, Copy)]
pub(super) struct RayAppearance {
    pub(super) opacity: OpacityPreset,
    pub(super) colour: VolumeRayColour,
    pub(super) shade: ShadeWeights,
    planes: [ClipPlane; MAX_CLIP_PLANES],
    count: usize,
}

impl Default for RayAppearance {
    fn default() -> Self {
        Self {
            opacity: OpacityPreset::Flat,
            colour: VolumeRayColour::Grayscale,
            shade: ShadeWeights::unlit(),
            planes: [EMPTY_PLANE; MAX_CLIP_PLANES],
            count: 0,
        }
    }
}

impl RayAppearance {
    /// F-296. A diffuse weight above 0 makes the shade depend on the
    /// gradient's six neighbours, so its bricks need the one-cell margin. At
    /// diffuse 0 the shade is the ambient weight alone, so a neighbour the
    /// shader loads cannot change a pixel and the cell footprint is enough.
    pub(super) fn footprint(&self) -> ocelli_volume::Footprint {
        if self.shade.diffuse() > 0.0 {
            ocelli_volume::Footprint::Gradient
        } else {
            ocelli_volume::Footprint::Cells
        }
    }

    pub(super) fn planes(&self) -> &[ClipPlane] {
        self.planes.get(..self.count).unwrap_or_default()
    }

    /// Read one tagged replacement while retaining every other committed
    /// setting. The graph owns clip admission before any uniform write.
    pub(super) fn changed(
        mut self,
        tag: u32,
        argument: u32,
        read: impl Fn(usize) -> f64,
    ) -> Result<Self, VolumeRefusal> {
        match (tag, argument) {
            (0, 0) => self.opacity = OpacityPreset::Flat,
            (0, 1) => self.opacity = OpacityPreset::Ramp,
            (1, 0) => self.colour = VolumeRayColour::Grayscale,
            (1, 1) => self.colour = VolumeRayColour::Stops,
            (2, 0) => {
                let ambient = read(16);
                let diffuse = read(24);
                if !(0.0..=1.0).contains(&ambient) || !(0.0..=1.0).contains(&diffuse) {
                    return Err(VolumeRefusal::RayAppearance);
                }
                self.shade =
                    ShadeWeights::from_weights(f32_from_f64(ambient), f32_from_f64(diffuse))
                        .map_err(|_| VolumeRefusal::RayAppearance)?;
            }
            (3, count) => {
                let count = usize::try_from(count).map_err(|_| VolumeRefusal::RayClipCount)?;
                if count > MAX_CLIP_PLANES {
                    return Err(VolumeRefusal::RayClipCount);
                }
                let mut planes = [EMPTY_PLANE; MAX_CLIP_PLANES];
                for (index, plane) in planes.iter_mut().take(count).enumerate() {
                    let at = 16 + index * PLANE_BYTES;
                    *plane = ClipPlane {
                        origin_mm: [read(at), read(at + 8), read(at + 16)],
                        normal: [read(at + 24), read(at + 32), read(at + 40)],
                    };
                }
                self.planes = planes;
                self.count = count;
            }
            (4, 0) => self = Self::default(),
            _ => return Err(VolumeRefusal::RayAppearance),
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diffuse_above_zero_reads_the_gradient() -> Result<(), VolumeRefusal> {
        // F-296. The default is unlit, ambient 1 and diffuse 0.
        let unlit = RayAppearance::default();
        assert_eq!(unlit.footprint(), ocelli_volume::Footprint::Cells);
        // Tag 2 reads ambient at byte 16 and diffuse at byte 24.
        let lit = unlit.changed(2, 0, |at| if at == 16 { 0.5 } else { 0.25 })?;
        assert_eq!(lit.footprint(), ocelli_volume::Footprint::Gradient);
        let off = lit.changed(2, 0, |at| if at == 16 { 1.0 } else { 0.0 })?;
        assert_eq!(off.footprint(), ocelli_volume::Footprint::Cells);
        Ok(())
    }

    #[test]
    fn ray_appearance_transport_preserves_independent_owners_and_complete_reset()
    -> Result<(), VolumeRefusal> {
        let initial = RayAppearance::default();
        let preset = initial.changed(0, 1, |_| 0.0)?.changed(1, 1, |_| 0.0)?;
        let shade = preset.changed(2, 0, |at| if at == 16 { 0.25 } else { 0.75 })?;
        let held = shade.changed(3, 2, |at| {
            if at < 64 {
                f64::from(u32::try_from(at).unwrap_or(0))
            } else {
                -f64::from(u32::try_from(at).unwrap_or(0))
            }
        })?;
        assert_eq!(held.opacity, OpacityPreset::Ramp);
        assert_eq!(held.colour, VolumeRayColour::Stops);
        assert_eq!(held.shade.ambient().to_bits(), 0.25_f32.to_bits());
        assert_eq!(held.shade.diffuse().to_bits(), 0.75_f32.to_bits());
        let mut planes = held.planes().iter();
        let first = planes.next().ok_or(VolumeRefusal::RayAppearance)?;
        let second = planes.next().ok_or(VolumeRefusal::RayAppearance)?;
        assert_eq!(
            first.origin_mm.map(f64::to_bits),
            [16.0_f64, 24.0, 32.0].map(f64::to_bits)
        );
        assert_eq!(
            first.normal.map(f64::to_bits),
            [40.0_f64, 48.0, 56.0].map(f64::to_bits)
        );
        assert_eq!(
            second.origin_mm.map(f64::to_bits),
            [-64.0_f64, -72.0, -80.0].map(f64::to_bits)
        );
        assert_eq!(
            second.normal.map(f64::to_bits),
            [-88.0_f64, -96.0, -104.0].map(f64::to_bits)
        );
        assert!(matches!(
            held.changed(3, 7, |_| 0.0),
            Err(VolumeRefusal::RayClipCount)
        ));
        assert!(matches!(
            held.changed(1, 2, |_| 0.0),
            Err(VolumeRefusal::RayAppearance)
        ));
        assert!(matches!(
            held.changed(2, 0, |_| f64::NAN),
            Err(VolumeRefusal::RayAppearance)
        ));
        let just_outside = f64::from_bits(1.0_f64.to_bits() + 1);
        assert!(matches!(
            held.changed(2, 0, |_| just_outside),
            Err(VolumeRefusal::RayAppearance)
        ));
        let reset = held.changed(4, 0, |_| 0.0)?;
        assert_eq!(reset.opacity, OpacityPreset::Flat);
        assert_eq!(reset.colour, VolumeRayColour::Grayscale);
        assert_eq!(
            reset.shade.uniform_bytes(),
            ShadeWeights::unlit().uniform_bytes()
        );
        assert!(reset.planes().is_empty());
        assert_eq!(held.planes().len(), 2);
        Ok(())
    }
}
