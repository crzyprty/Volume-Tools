//! Renderer-neutral spatial scene primitives.
//!
//! The built-in renderer mixes channel beds and positioned objects.

pub const SPATIAL_BED_7_1_4_CHANNELS: usize = 12;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpatialPosition {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl SpatialPosition {
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    fn normalized(self) -> Self {
        let length = (self.x * self.x + self.y * self.y + self.z * self.z).sqrt();
        if !length.is_finite() || length < 1.0e-5 {
            return Self::new(0.0, 1.0, 0.0);
        }
        Self::new(self.x / length, self.y / length, self.z / length)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpatialObjectMetadata {
    pub position: SpatialPosition,
    /// `0.0` is a point source and `1.0` is fully diffuse.
    pub size: f32,
    pub gain: f32,
}

impl Default for SpatialObjectMetadata {
    fn default() -> Self {
        Self {
            position: SpatialPosition::new(0.0, 1.0, 0.0),
            size: 0.0,
            gain: 1.0,
        }
    }
}

/// One independent mono object and its per-block renderer metadata.
///
/// Callers may update the metadata for every block to implement motion without
/// changing or reallocating the object's sample buffer.
#[derive(Clone, Copy, Debug)]
pub struct SpatialObjectBlock<'a> {
    pub samples: &'a [f32],
    pub metadata: SpatialObjectMetadata,
}

/// FL, FR, FC, LFE, BL, BR, SL, SR, TFL, TFR, TBL, TBR.
pub const SPEAKER_POSITIONS_7_1_4: [SpatialPosition; SPATIAL_BED_7_1_4_CHANNELS] = [
    SpatialPosition::new(-0.50, 0.866, 0.0),
    SpatialPosition::new(0.50, 0.866, 0.0),
    SpatialPosition::new(0.0, 1.0, 0.0),
    SpatialPosition::new(0.0, 1.0, -0.35),
    SpatialPosition::new(-0.53, -0.848, 0.0),
    SpatialPosition::new(0.53, -0.848, 0.0),
    SpatialPosition::new(-0.966, -0.259, 0.0),
    SpatialPosition::new(0.966, -0.259, 0.0),
    SpatialPosition::new(-0.354, 0.612, 0.707),
    SpatialPosition::new(0.354, 0.612, 0.707),
    SpatialPosition::new(-0.354, -0.612, 0.707),
    SpatialPosition::new(0.354, -0.612, 0.707),
];

/// Adds a mono object to an interleaved 7.1.4 bed without allocating.
pub fn render_object_to_bed_7_1_4(
    mono: &[f32],
    metadata: SpatialObjectMetadata,
    output: &mut [f32],
) -> Result<(), &'static str> {
    if output.len() != mono.len() * SPATIAL_BED_7_1_4_CHANNELS {
        return Err("object and bed frame counts do not match");
    }
    if !metadata.size.is_finite() {
        return Err("non-finite object size");
    }
    let position = metadata.position.normalized();
    let size = metadata.size.clamp(0.0, 1.0);
    let gain = if metadata.gain.is_finite() {
        metadata.gain.clamp(0.0, 4.0)
    } else {
        0.0
    };
    let diffuse = size / (SPATIAL_BED_7_1_4_CHANNELS as f32).sqrt();
    let mut weights = [0.0_f32; SPATIAL_BED_7_1_4_CHANNELS];
    let mut energy = 0.0_f32;
    for (index, speaker) in SPEAKER_POSITIONS_7_1_4.iter().enumerate() {
        // LFE is a non-positional effects channel. Dynamic objects never feed it directly.
        if index == 3 {
            continue;
        }
        let alignment =
            (position.x * speaker.x + position.y * speaker.y + position.z * speaker.z).max(0.0);
        let focused = alignment * alignment * (1.0 - size);
        weights[index] = focused + diffuse;
        energy += weights[index] * weights[index];
    }
    // There are no floor speakers in this layout. Near the nadir, smoothly
    // distribute the point among the seven ear-level speakers, never LFE.
    if position.z < 0. && energy < 1.0e-4 {
        let spread = 0.01 - energy.sqrt();
        for (i, weight) in weights[..8].iter_mut().enumerate() {
            if i != 3 {
                *weight += spread;
            }
        }
        energy = weights.iter().map(|x| x * x).sum();
    }
    let normalization = gain / energy.sqrt().max(1.0e-9);
    for (frame, &sample) in output
        .as_chunks_mut::<SPATIAL_BED_7_1_4_CHANNELS>()
        .0
        .iter_mut()
        .zip(mono)
    {
        let sample = if sample.is_finite() { sample } else { 0.0 };
        for (channel, weight) in frame.iter_mut().zip(weights) {
            *channel += sample * weight * normalization;
        }
    }
    Ok(())
}

/// Renders an optional 7.1.4 bed plus independent objects into one speaker bed.
pub fn render_scene_to_bed_7_1_4(
    bed: Option<&[f32]>,
    objects: &[SpatialObjectBlock<'_>],
    output: &mut [f32],
) -> Result<(), &'static str> {
    if !output.len().is_multiple_of(SPATIAL_BED_7_1_4_CHANNELS) {
        return Err("output is not an interleaved 7.1.4 bed");
    }
    let frames = output.len() / SPATIAL_BED_7_1_4_CHANNELS;
    if bed.is_some_and(|b| b.len() != output.len()) {
        return Err("input and output bed frame counts do not match");
    }
    for object in objects {
        if object.samples.len() != frames {
            return Err("object and scene frame counts do not match");
        }
        if !object.metadata.size.is_finite() {
            return Err("non-finite object size");
        }
    }
    if let Some(bed) = bed {
        for (target, source) in output.iter_mut().zip(bed.iter().copied()) {
            *target = if source.is_finite() { source } else { 0.0 };
        }
    } else {
        output.fill(0.0);
    }
    for object in objects {
        render_object_to_bed_7_1_4(object.samples, object.metadata, output)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channel_energy(bed: &[f32], channel: usize) -> f32 {
        bed.as_chunks::<SPATIAL_BED_7_1_4_CHANNELS>()
            .0
            .iter()
            .map(|frame| frame[channel] * frame[channel])
            .sum()
    }

    #[test]
    fn overhead_object_prefers_top_speakers_and_never_lfe() {
        let mono = vec![0.5; 128];
        let mut bed = vec![0.0; mono.len() * SPATIAL_BED_7_1_4_CHANNELS];
        render_object_to_bed_7_1_4(
            &mono,
            SpatialObjectMetadata {
                position: SpatialPosition::new(0.0, 0.4, 1.0),
                ..Default::default()
            },
            &mut bed,
        )
        .unwrap();
        let top = (8..12).map(|ch| channel_energy(&bed, ch)).sum::<f32>();
        let floor = (0..8)
            .filter(|&ch| ch != 3)
            .map(|ch| channel_energy(&bed, ch))
            .sum::<f32>();
        assert!(top > floor, "top={top}, floor={floor}");
        assert_eq!(channel_energy(&bed, 3), 0.0);
    }

    #[test]
    fn moving_object_changes_side_and_height_without_energy_jump() {
        let mono = vec![0.25; 64];
        let mut left = vec![0.0; mono.len() * SPATIAL_BED_7_1_4_CHANNELS];
        let mut right_top = left.clone();
        render_object_to_bed_7_1_4(
            &mono,
            SpatialObjectMetadata {
                position: SpatialPosition::new(-1.0, 0.2, 0.0),
                ..Default::default()
            },
            &mut left,
        )
        .unwrap();
        render_object_to_bed_7_1_4(
            &mono,
            SpatialObjectMetadata {
                position: SpatialPosition::new(1.0, 0.2, 0.8),
                ..Default::default()
            },
            &mut right_top,
        )
        .unwrap();
        assert!(channel_energy(&left, 0) > channel_energy(&left, 1));
        assert!(channel_energy(&right_top, 9) > channel_energy(&right_top, 8));
        let energy = |signal: &[f32]| signal.iter().map(|sample| sample * sample).sum::<f32>();
        assert!((energy(&left) - energy(&right_top)).abs() < 0.001);
    }

    #[test]
    fn object_renderer_rejects_mismatched_buffers_and_sanitizes_nan() {
        let mut wrong = [0.0; 11];
        assert!(render_object_to_bed_7_1_4(&[1.0], Default::default(), &mut wrong).is_err());
        let mut bed = [0.0; SPATIAL_BED_7_1_4_CHANNELS];
        render_object_to_bed_7_1_4(&[f32::NAN], Default::default(), &mut bed).unwrap();
        assert!(bed.iter().all(|sample| *sample == 0.0));
    }

    #[test]
    fn scene_combines_bed_and_independent_moving_objects_without_allocation_contract_changes() {
        let frames = 32;
        let mut bed = vec![0.0; frames * SPATIAL_BED_7_1_4_CHANNELS];
        for frame in bed.as_chunks_mut::<SPATIAL_BED_7_1_4_CHANNELS>().0 {
            frame[2] = 0.1;
        }
        let object_samples = vec![0.25; frames];
        let object = SpatialObjectBlock {
            samples: &object_samples,
            metadata: SpatialObjectMetadata {
                position: SpatialPosition::new(1.0, 0.5, 0.8),
                size: 0.15,
                gain: 0.8,
            },
        };
        let mut output = vec![0.0; bed.len()];
        render_scene_to_bed_7_1_4(Some(&bed), &[object], &mut output).unwrap();
        assert!(channel_energy(&output, 2) > 0.0);
        assert!(channel_energy(&output, 9) > channel_energy(&output, 8));
        assert_eq!(channel_energy(&output, 3), 0.0);
    }
}
