//! The Tier B fallback inventory for the shipped compute operations.
use ocelli_compute::{
    DispatchRoute, Filter, FilterKind, KernelFamily, Region, filter_cpu, grow_cpu,
};
use ocelli_render::{Caps, Tier};

#[test]
fn shipped_kernels_declare_cpu_on_downlevel_and_cpu() -> Result<(), Box<dyn std::error::Error>> {
    for caps in [
        Caps {
            tier: Tier::B,
            compute: true,
            max_tex_3d: 1,
            max_buffer: 0,
        },
        Caps {
            tier: Tier::Cpu,
            compute: false,
            max_tex_3d: 1,
            max_buffer: 0,
        },
        Caps {
            tier: Tier::A,
            compute: false,
            max_tex_3d: 1,
            max_buffer: 0,
        },
    ] {
        assert_eq!(
            KernelFamily::RegionGrow.route(&caps),
            DispatchRoute::Fallback
        );
        let mut mask = [0; 9];
        // PS3.3 C.7.6.2.1.1 supplies the acquired-plane grid. Seed at the
        // upper left, with two eligible islands and no diagonal crossing.
        grow_cpu(
            Region {
                size: [3, 3, 1],
                seed: [0, 0, 0],
            },
            &[1, 1, 0, 0, 1, 0, 1, 0, 1],
            &mut mask,
            &mut [0; 9],
        )?;
        assert_eq!(mask, [1, 1, 0, 0, 1, 0, 0, 0, 0]);
        assert_eq!(
            KernelFamily::DisplayFilter.route(&caps),
            DispatchRoute::Fallback
        );
        // C.11.2 LINEAR at 128/256 supplies these display bytes. At 100%,
        // median removes the impulse, Gaussian retains 4/16, sharpen clips
        // 320-40 and the symmetric Sobel centre has zero gradient.
        for (kind, expected) in [
            (FilterKind::Denoise, 0),
            (FilterKind::Smooth, 40),
            (FilterKind::Sharpen, 255),
            (FilterKind::Gradient, 0),
        ] {
            let mut out = [0; 9];
            filter_cpu(
                [3, 3],
                &[0, 0, 0, 0, 160, 0, 0, 0, 0],
                &mut out,
                Filter::new(kind, 100)?,
            )?;
            assert_eq!(out[4], expected, "{kind:?}");
        }
        // The statistics route's CPU calculation is the native measurement
        // consumer, exercised by the padded histogram/ROI browser fixture.
        assert_eq!(
            KernelFamily::ModalityFrequencies.route(&caps),
            DispatchRoute::Fallback
        );
        assert_eq!(
            KernelFamily::VolumeReslice.route(&caps),
            DispatchRoute::Fallback
        );
    }
    let capable = Caps {
        tier: Tier::A,
        compute: true,
        max_tex_3d: 8,
        max_buffer: 1024,
    };
    for family in [
        KernelFamily::RegionGrow,
        KernelFamily::DisplayFilter,
        KernelFamily::ModalityFrequencies,
        KernelFamily::VolumeReslice,
    ] {
        assert_eq!(family.route(&capable), DispatchRoute::Gpu);
    }
    Ok(())
}
