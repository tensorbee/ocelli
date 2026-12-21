//! Optional native acceleration for the existing modality sample walk.

use ocelli_geom::{Histogram, RoiStats};
use std::cell::Cell;

#[derive(Clone, Copy)]
pub(crate) enum StatisticsProvider {
    Cpu,
    Gpu,
}

impl StatisticsProvider {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Gpu => "gpu",
        }
    }
}

/// Per-request provenance stays separate from the measurement payload.
pub(crate) struct StatisticsRequest<'a> {
    owner: &'a Statistics,
    gpu: Cell<bool>,
}

impl<'a> StatisticsRequest<'a> {
    pub(crate) fn new(owner: &'a Statistics) -> Self {
        Self {
            owner,
            gpu: Cell::new(false),
        }
    }

    pub(crate) fn frequencies(&self, samples: &[f64]) -> Option<Frequencies> {
        self.owner.frequencies(samples)
    }

    pub(crate) fn used_gpu(&self) {
        self.gpu.set(true);
    }

    pub(crate) fn provider(&self) -> StatisticsProvider {
        if self.gpu.get() {
            StatisticsProvider::Gpu
        } else {
            StatisticsProvider::Cpu
        }
    }
}

/// The result of the bounded GPU frequency pass. Sample minimum and offsets
/// are integral and the two endpoint buckets are occupied.
pub(crate) struct Frequencies {
    min: f64,
    counts: Vec<u32>,
}

impl Frequencies {
    pub(crate) fn histogram(&self, bins: &mut [u32; 256]) -> Histogram {
        let span = u32::try_from(self.counts.len() - 1).unwrap_or_default();
        for (i, &count) in (0..=span).zip(&self.counts) {
            // Exact integral distances. The last value belongs to bin 255,
            // and a flat frame has width zero and uses bin zero.
            let bin = i
                .saturating_mul(256)
                .checked_div(span)
                .unwrap_or(0)
                .min(255);
            if let Some(slot) = usize::try_from(bin).ok().and_then(|i| bins.get_mut(i)) {
                *slot += count;
            }
        }
        Histogram {
            min: self.min,
            max: self.min + f64::from(span),
            width: f64::from(span) / 256.0,
        }
    }

    pub(crate) fn roi(&self, area: f64) -> Option<RoiStats> {
        let count: u32 = self.counts.iter().sum();
        let indexed = (0_u32..).zip(&self.counts);
        // Bounded integral samples and count keep the signed numerator
        // exact in f64. Divide once in the modality coordinate system,
        // including when rounding the displayed value at a decimal tie.
        let mean = indexed
            .clone()
            .map(|(i, &n)| (self.min + f64::from(i)) * f64::from(n))
            .sum::<f64>()
            / f64::from(count);
        let variance = indexed
            .map(|(i, &n)| {
                let delta = self.min + f64::from(i) - mean;
                (delta * delta) * f64::from(n)
            })
            .sum::<f64>()
            / f64::from(count);
        let sd = variance.sqrt();
        // Grouping identical squared deviations changes the addition order.
        // Both passes add at most count nonzero terms of one sign. The
        // relative roundoff of each sum is bounded by n*u/(1-n*u), with
        // n <= 2^20 and unit roundoff u = EPSILON/2. Four times count plus
        // a constant covers both sums, the multiply/divide/root operations
        // and scaling to tenths. Keep raster order if that bound crosses a
        // decimal tie in the existing one-decimal statistics label.
        let tenths = sd * 10.0;
        let guard = 4.0 * (f64::from(count) + 8.0) * f64::EPSILON * tenths;
        if (tenths.fract() - 0.5).abs() <= guard {
            return None;
        }
        let span = u32::try_from(self.counts.len() - 1).ok()?;
        Some(RoiStats {
            count,
            mean,
            sd,
            min: self.min,
            max: self.min + f64::from(span),
            area,
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::Statistics;

#[cfg(target_arch = "wasm32")]
pub(crate) struct Statistics;

#[cfg(target_arch = "wasm32")]
impl Statistics {
    pub(crate) fn frequencies(&self, _: &[f64]) -> Option<Frequencies> {
        None
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::Frequencies;
    use ocelli_compute::{
        DispatchRoute, FREQUENCY_SAMPLES, FREQUENCY_VALUES, FrequencyKernel, KernelFamily,
    };
    use ocelli_render::{Tier, TierRequest, resolve_adapter};
    use std::sync::{Mutex, OnceLock, mpsc};
    use std::time::{Duration, Instant};

    struct Job {
        offsets: Vec<u32>,
        values: u32,
        reply: mpsc::Sender<Option<Vec<u32>>>,
    }

    /// The request thread uses CPU if the one bounded GPU owner is busy.
    #[derive(Default)]
    pub(crate) struct Statistics {
        request: Option<TierRequest>,
        sender: OnceLock<Option<Mutex<mpsc::SyncSender<Job>>>>,
    }

    impl Statistics {
        pub(crate) fn server() -> Self {
            let request = match std::env::var("OCELLI_TIER") {
                Ok(setting) => Tier::from_override_str(&setting),
                Err(std::env::VarError::NotPresent) => TierRequest::Auto,
                Err(std::env::VarError::NotUnicode(_)) => TierRequest::Unrecognised,
            };
            let request = matches!(request, TierRequest::Auto | TierRequest::Requested(Tier::A))
                .then_some(request);
            Self {
                request,
                sender: OnceLock::new(),
            }
        }

        pub(crate) fn frequencies(&self, samples: &[f64]) -> Option<Frequencies> {
            let request = self.request?;
            let (min, offsets, values) = offsets(samples)?;
            let sender = self
                .sender
                .get_or_init(|| start(request))
                .as_ref()?
                .try_lock()
                .ok()?;
            let (reply, result) = mpsc::channel();
            sender
                .try_send(Job {
                    offsets,
                    values,
                    reply,
                })
                .ok()?;
            let counts = result.recv_timeout(Duration::from_secs(20)).ok()??;
            Some(Frequencies { min, counts })
        }
    }

    fn start(request: TierRequest) -> Option<Mutex<mpsc::SyncSender<Job>>> {
        let (tx, rx) = mpsc::sync_channel::<Job>(1);
        std::thread::Builder::new()
            .name("viewer-modality-frequencies".to_owned())
            .spawn(move || {
                let start = Instant::now();
                let mut clock = || u64::try_from(start.elapsed().as_nanos()).unwrap_or(u64::MAX);
                let Some(adapter) = pollster::block_on(resolve_adapter(request, &mut clock)) else {
                    return;
                };
                if KernelFamily::ModalityFrequencies.route(&adapter.resolution().caps)
                    == DispatchRoute::Fallback
                {
                    return;
                }
                let Ok(gpu) = pollster::block_on(adapter.open()) else {
                    return;
                };
                let Ok(mut counter) = FrequencyKernel::new(&gpu) else {
                    return;
                };
                for job in rx {
                    let counts = counter.count(&job.offsets, job.values);
                    let failed = counts.is_none();
                    let _ = job.reply.send(counts);
                    if failed {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Mutex::new(tx))
    }

    fn offsets(samples: &[f64]) -> Option<(f64, Vec<u32>, u32)> {
        if samples.is_empty() || samples.len() > FREQUENCY_SAMPLES {
            return None;
        }
        let first = *samples.first()?;
        let (mut min, mut max) = (first, first);
        for &sample in samples {
            if !(-8_388_608.0..=8_388_608.0).contains(&sample)
                || sample.to_bits() != sample.trunc().to_bits()
                || sample.to_bits() == (-0.0_f64).to_bits()
            {
                return None;
            }
            min = min.min(sample);
            max = max.max(sample);
        }
        let span = max - min;
        if span >= f64::from(FREQUENCY_VALUES) {
            return None;
        }
        // Each offset is a nonnegative integer below 2^16. At 2^52 the
        // representable spacing is exactly one, so the low bits give that
        // integer without a narrowing float cast or rounding ambiguity.
        const INTEGER_UNIT: f64 = 4_503_599_627_370_496.0;
        let word = |offset: f64| {
            u32::try_from((INTEGER_UNIT + offset).to_bits() - INTEGER_UNIT.to_bits()).ok()
        };
        let input = samples
            .iter()
            .map(|sample| word(sample - min))
            .collect::<Option<Vec<_>>>()?;
        Some((min, input, word(span)? + 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mean_retains_the_existing_rounding_at_a_display_tie() -> Result<(), &'static str> {
        // 23×-20 + 37×1 = -423, divided by 60 before display rounding.
        let mut counts = [0; 22];
        counts[0] = 23;
        counts[21] = 37;
        let stats = Frequencies {
            min: -20.0,
            counts: counts.to_vec(),
        }
        .roi(1.0)
        .ok_or("expected eligible variance")?;
        assert_eq!(stats.mean.to_bits(), (-423.0_f64 / 60.0).to_bits());
        assert_eq!(format!("{:.1}", stats.mean), "-7.0");
        Ok(())
    }

    #[test]
    fn a_display_tie_in_sd_keeps_the_raster_order_fold() {
        // 31×0, 6×1, 43×2 gives mean 1.15 and SD 0.95. Grouped
        // arithmetic and sequential raster arithmetic straddle that tie.
        assert!(
            Frequencies {
                min: 0.0,
                counts: vec![31, 6, 43]
            }
            .roi(1.0)
            .is_none()
        );
    }

    #[test]
    fn padding_and_rescale_fixture_folds_integral_frequencies() -> Result<(), &'static str> {
        // PS3.3 C.11.1 and C.7.5.1.1.2. Exclude stored 0, map stored
        // [1, 2, 3] by 2s-8. The remaining values are [-6, -4, -2].
        let frequencies = Frequencies {
            min: -6.0,
            counts: vec![1, 0, 1, 0, 1],
        };
        let mut bins = [0; 256];
        let range = frequencies.histogram(&mut bins);
        let mut expected = [0; 256];
        expected[0] = 1;
        expected[128] = 1;
        expected[255] = 1;
        assert_eq!(bins, expected);
        assert_eq!(
            [range.min, range.max, range.width].map(f64::to_bits),
            [-6.0_f64, -2.0, 1.0 / 64.0].map(f64::to_bits)
        );
        let stats = frequencies.roi(12.0).ok_or("expected eligible variance")?;
        assert_eq!(stats.count, 3);
        assert_eq!(stats.mean.to_bits(), (-4.0_f64).to_bits());
        assert_eq!(stats.sd.to_bits(), (8.0_f64 / 3.0).sqrt().to_bits());
        assert_eq!(stats.area.to_bits(), 12.0_f64.to_bits());
        let mut bins = [0; 256];
        let flat = Frequencies {
            min: -4.0,
            counts: vec![3],
        };
        assert_eq!(flat.histogram(&mut bins).width.to_bits(), 0);
        assert_eq!(bins[0], 3);
        assert_eq!(bins.into_iter().sum::<u32>(), 3);
        assert_eq!(
            flat.roi(1.0).ok_or("expected flat variance")?.sd.to_bits(),
            0
        );
        Ok(())
    }
}
