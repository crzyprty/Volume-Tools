//! 8-Channel (7.1 Surround) Binaural HRIR & Acoustic Room Externalization Engine.
//!
//! Renders discrete Windows 7.1 PCM channels (`FL, FR, FC, LFE, BL, BR, SL, SR`)
//! as well as virtualized stereo stems into natural out-of-head headphone audio
//! using Woodworth fractional-delay ITD, minimum-offset directional pinna/head-shadow
//! 64-tap FIR filters, and Image-Source early room reflections.

extern crate alloc;

use alloc::boxed::Box;

use crate::{BiquadCoeffs, BiquadState};

pub const HRIR_TAPS: usize = 64;
pub const NUM_7_1_CHANNELS: usize = 8;

/// Standard Windows `WAVEFORMATEXTENSIBLE` 7.1 speaker channel indices (`0x63F`).
pub const CH_FL: usize = 0;
pub const CH_FR: usize = 1;
pub const CH_FC: usize = 2;
pub const CH_LFE: usize = 3;
pub const CH_BL: usize = 4;
pub const CH_BR: usize = 5;
pub const CH_SL: usize = 6;
pub const CH_SR: usize = 7;

/// Directional speaker azimuth (deg: -left / +right, 0=front, +-180=rear) & elevation (deg).
pub const SPEAKER_ANGLES_7_1: [(f32, f32); NUM_7_1_CHANNELS] = [
    (-30.0, 0.0),  // FL
    (30.0, 0.0),   // FR
    (0.0, 0.0),    // FC
    (0.0, -15.0),  // LFE (rendered mono centered below 120 Hz)
    (-148.0, 5.0), // BL (deep rear-left pinna cues behind listener)
    (148.0, 5.0),  // BR (deep rear-right pinna cues behind listener)
    (-105.0, 2.0), // SL (wide side-left surround behind ear axis)
    (105.0, 2.0),  // SR (wide side-right surround behind ear axis)
];

pub const HRTF_PROFILE_COUNT: usize = 41;

struct HrtfProfileSpec {
    name: &'static str,
    description: &'static str,
    head_radius_m: f32,
    pinna_contrast: f32,
    diffuse_field_lift_db: f32,
}

const HRTF_PROFILE_SPECS: [HrtfProfileSpec; HRTF_PROFILE_COUNT] = [
    HrtfProfileSpec {
        name: "Balanced Studio",
        description: "Balanced natural 3D soundstage and externalization",
        head_radius_m: 0.0875,
        pinna_contrast: 1.00,
        diffuse_field_lift_db: 0.0,
    },
    HrtfProfileSpec {
        name: "Wide Cinema Hall",
        description: "Expanded width and room depth for movies and 3D videos",
        head_radius_m: 0.1020,
        pinna_contrast: 1.15,
        diffuse_field_lift_db: 0.0,
    },
    HrtfProfileSpec {
        name: "FPS Acoustic Radar",
        description: "Crisp front vs rear directional pinna separation for gaming",
        head_radius_m: 0.0920,
        pinna_contrast: 1.38,
        diffuse_field_lift_db: 1.5,
    },
    HrtfProfileSpec {
        name: "Compact Head Warm",
        description: "Tighter head width and smoother upper mids for IEMs",
        head_radius_m: 0.0780,
        pinna_contrast: 0.85,
        diffuse_field_lift_db: 0.0,
    },
    HrtfProfileSpec {
        name: "Diffuse-Field Neutral",
        description: "Neutral diffuse-field balance for studio clarity",
        head_radius_m: 0.0875,
        pinna_contrast: 1.10,
        diffuse_field_lift_db: 2.2,
    },
    HrtfProfileSpec {
        name: "Nearfield Monitor",
        description: "Focused nearfield desk speaker triangle imaging",
        head_radius_m: 0.0840,
        pinna_contrast: 1.04,
        diffuse_field_lift_db: 0.5,
    },
    HrtfProfileSpec {
        name: "Mastering Reference",
        description: "High-precision mastering room phase and timbre balance",
        head_radius_m: 0.0865,
        pinna_contrast: 1.08,
        diffuse_field_lift_db: 1.8,
    },
    HrtfProfileSpec {
        name: "IMAX Dome Surround",
        description: "Grand theatrical width with deep lateral externalization",
        head_radius_m: 0.1080,
        pinna_contrast: 1.22,
        diffuse_field_lift_db: 0.4,
    },
    HrtfProfileSpec {
        name: "Dolby Theater 7.1",
        description: "Cinema surround-array spacing for multichannel movies",
        head_radius_m: 0.1000,
        pinna_contrast: 1.18,
        diffuse_field_lift_db: 0.6,
    },
    HrtfProfileSpec {
        name: "Esports Footstep Pro",
        description: "Maximum front/rear/side pinna cues for competitive FPS",
        head_radius_m: 0.0940,
        pinna_contrast: 1.46,
        diffuse_field_lift_db: 2.4,
    },
    HrtfProfileSpec {
        name: "Battle Royale 360",
        description: "Wide horizon radar for open-map directional awareness",
        head_radius_m: 0.0980,
        pinna_contrast: 1.34,
        diffuse_field_lift_db: 1.7,
    },
    HrtfProfileSpec {
        name: "Open-World Horizon",
        description: "Expansive outdoor ambience with natural elevation cues",
        head_radius_m: 0.1040,
        pinna_contrast: 1.14,
        diffuse_field_lift_db: 0.8,
    },
    HrtfProfileSpec {
        name: "Sim Racing Cockpit",
        description: "Tight cabin acoustics with sharp left/right pass-by ITD",
        head_radius_m: 0.0890,
        pinna_contrast: 1.26,
        diffuse_field_lift_db: 1.1,
    },
    HrtfProfileSpec {
        name: "IEM Deep Seal",
        description: "In-ear monitor compensation with relaxed ear-canal glare",
        head_radius_m: 0.0750,
        pinna_contrast: 0.80,
        diffuse_field_lift_db: -0.6,
    },
    HrtfProfileSpec {
        name: "IEM Bright Clarity",
        description: "Airy upper-mid presence for warm in-ear monitors",
        head_radius_m: 0.0795,
        pinna_contrast: 1.06,
        diffuse_field_lift_db: 1.9,
    },
    HrtfProfileSpec {
        name: "Open-Back Planar",
        description: "Natural externalized soundstage tailored for planar headphones",
        head_radius_m: 0.0910,
        pinna_contrast: 1.12,
        diffuse_field_lift_db: 1.4,
    },
    HrtfProfileSpec {
        name: "Closed-Back Studio",
        description: "Out-of-head crossfeed relief for closed-back headphones",
        head_radius_m: 0.0935,
        pinna_contrast: 1.16,
        diffuse_field_lift_db: 0.9,
    },
    HrtfProfileSpec {
        name: "Harman Target 3D",
        description: "Smooth consumer-reference tonal balance with wide stage",
        head_radius_m: 0.0885,
        pinna_contrast: 1.02,
        diffuse_field_lift_db: 1.2,
    },
    HrtfProfileSpec {
        name: "Concert Hall Gold",
        description: "Lush symphonic hall width with natural rear reflections",
        head_radius_m: 0.1060,
        pinna_contrast: 1.10,
        diffuse_field_lift_db: 0.3,
    },
    HrtfProfileSpec {
        name: "Jazz Club Intimate",
        description: "Warm close-stage instrument separation and woody depth",
        head_radius_m: 0.0830,
        pinna_contrast: 0.92,
        diffuse_field_lift_db: -0.3,
    },
    HrtfProfileSpec {
        name: "Acoustic Unplugged",
        description: "Organic guitar & vocal imaging with gentle pinna contour",
        head_radius_m: 0.0850,
        pinna_contrast: 0.96,
        diffuse_field_lift_db: 0.4,
    },
    HrtfProfileSpec {
        name: "Live Arena Rock",
        description: "Big stadium PA spread with punchy center presence",
        head_radius_m: 0.1050,
        pinna_contrast: 1.20,
        diffuse_field_lift_db: 1.0,
    },
    HrtfProfileSpec {
        name: "Clubbing Holographic",
        description: "Wide dance-floor stereo wrap with energetic edge cues",
        head_radius_m: 0.0990,
        pinna_contrast: 1.24,
        diffuse_field_lift_db: 0.7,
    },
    HrtfProfileSpec {
        name: "EDM Festival Stage",
        description: "Ultra-wide synth field with crisp lateral separation",
        head_radius_m: 0.1090,
        pinna_contrast: 1.28,
        diffuse_field_lift_db: 1.3,
    },
    HrtfProfileSpec {
        name: "Orchestral Balcony",
        description: "Elevated listener perspective overlooking full stage",
        head_radius_m: 0.1010,
        pinna_contrast: 1.17,
        diffuse_field_lift_db: 0.9,
    },
    HrtfProfileSpec {
        name: "Vocal Booth Direct",
        description: "Centered intimate voice focus with minimal side smear",
        head_radius_m: 0.0760,
        pinna_contrast: 0.88,
        diffuse_field_lift_db: 1.6,
    },
    HrtfProfileSpec {
        name: "Podcast & Dialogue",
        description: "Clear speech intelligibility with relaxed spatial fatigue",
        head_radius_m: 0.0800,
        pinna_contrast: 0.90,
        diffuse_field_lift_db: 2.0,
    },
    HrtfProfileSpec {
        name: "ASMR Binaural Micro",
        description: "Hyper-close dummy-head ear-to-ear spatial intimacy",
        head_radius_m: 0.0875,
        pinna_contrast: 1.42,
        diffuse_field_lift_db: 1.1,
    },
    HrtfProfileSpec {
        name: "Late Night Soft",
        description: "Gentle low-fatigue spatialization for quiet night listening",
        head_radius_m: 0.0810,
        pinna_contrast: 0.78,
        diffuse_field_lift_db: -0.8,
    },
    HrtfProfileSpec {
        name: "Audiophile Pure Air",
        description: "Transparent spatial air with high-frequency openness",
        head_radius_m: 0.0895,
        pinna_contrast: 1.05,
        diffuse_field_lift_db: 2.6,
    },
    HrtfProfileSpec {
        name: "Vinyl Warm Stage",
        description: "Analog-inspired smooth stage with tamed upper-mid bite",
        head_radius_m: 0.0825,
        pinna_contrast: 0.84,
        diffuse_field_lift_db: -0.5,
    },
    HrtfProfileSpec {
        name: "Small Head Narrow",
        description: "Anatomical fit for smaller head circumference (narrow ITD)",
        head_radius_m: 0.0740,
        pinna_contrast: 1.00,
        diffuse_field_lift_db: 0.2,
    },
    HrtfProfileSpec {
        name: "Large Head Wide",
        description: "Anatomical fit for larger head circumference (extended ITD)",
        head_radius_m: 0.0970,
        pinna_contrast: 1.04,
        diffuse_field_lift_db: 0.2,
    },
    HrtfProfileSpec {
        name: "KEMAR Dummy Head",
        description: "Classic KEMAR anthropometric head & pinna reference curve",
        head_radius_m: 0.0875,
        pinna_contrast: 1.16,
        diffuse_field_lift_db: 1.5,
    },
    HrtfProfileSpec {
        name: "KU100 Binaural",
        description: "Studio dummy-head style natural 360-degree stereo image",
        head_radius_m: 0.0900,
        pinna_contrast: 1.21,
        diffuse_field_lift_db: 1.8,
    },
    HrtfProfileSpec {
        name: "Front Focus Anchor",
        description: "Strong forward stage projection with subtle rear wrap",
        head_radius_m: 0.0860,
        pinna_contrast: 1.30,
        diffuse_field_lift_db: 0.8,
    },
    HrtfProfileSpec {
        name: "Rear Surround Boost",
        description: "Emphasized behind-the-head cues for surround immersion",
        head_radius_m: 0.0955,
        pinna_contrast: 1.36,
        diffuse_field_lift_db: 0.6,
    },
    HrtfProfileSpec {
        name: "Overhead Height 3D",
        description: "Enhanced vertical pinna notch contrast for height audio",
        head_radius_m: 0.0915,
        pinna_contrast: 1.44,
        diffuse_field_lift_db: 1.4,
    },
    HrtfProfileSpec {
        name: "Ultra-Wide 180",
        description: "Maximum lateral out-of-head width for ambient soundscapes",
        head_radius_m: 0.1120,
        pinna_contrast: 1.25,
        diffuse_field_lift_db: 0.5,
    },
    HrtfProfileSpec {
        name: "Neutral Crossfeed",
        description: "Subtle speaker-like crossfeed with minimal tonal coloring",
        head_radius_m: 0.0725,
        pinna_contrast: 0.74,
        diffuse_field_lift_db: 0.0,
    },
    HrtfProfileSpec {
        name: "Off",
        description: "Base spatial rendering without headphone compensation",
        head_radius_m: 0.0875,
        pinna_contrast: 1.0,
        diffuse_field_lift_db: 0.0,
    },
];

/// Selectable anatomical/acoustic HRTF personalization & headphone compensation profiles.
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HrtfProfile {
    #[default]
    BalancedStudio = 0,
    WideCinema = 1,
    FpsAcousticRadar = 2,
    CompactHeadWarm = 3,
    HeadphoneDiffuseField = 4,
    NearfieldMonitor = 5,
    MasteringReference = 6,
    ImaxDomeSurround = 7,
    DolbyTheater71 = 8,
    EsportsFootstepPro = 9,
    BattleRoyale360 = 10,
    OpenWorldHorizon = 11,
    SimRacingCockpit = 12,
    IemDeepSeal = 13,
    IemBrightClarity = 14,
    OpenBackPlanar = 15,
    ClosedBackStudio = 16,
    HarmanTarget3D = 17,
    ConcertHallGold = 18,
    JazzClubIntimate = 19,
    AcousticUnplugged = 20,
    LiveArenaRock = 21,
    ClubbingHolographic = 22,
    EdmFestivalStage = 23,
    OrchestralBalcony = 24,
    VocalBoothDirect = 25,
    PodcastDialogue = 26,
    AsmrBinauralMicro = 27,
    LateNightSoft = 28,
    AudiophilePureAir = 29,
    VinylWarmStage = 30,
    SmallHeadNarrow = 31,
    LargeHeadWide = 32,
    KemarDummyHead = 33,
    Ku100Binaural = 34,
    FrontFocusAnchor = 35,
    RearSurroundBoost = 36,
    OverheadHeight3D = 37,
    UltraWide180 = 38,
    NeutralCrossfeed = 39,
    Base = 40,
}

impl HrtfProfile {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::WideCinema,
            2 => Self::FpsAcousticRadar,
            3 => Self::CompactHeadWarm,
            4 => Self::HeadphoneDiffuseField,
            5 => Self::NearfieldMonitor,
            6 => Self::MasteringReference,
            7 => Self::ImaxDomeSurround,
            8 => Self::DolbyTheater71,
            9 => Self::EsportsFootstepPro,
            10 => Self::BattleRoyale360,
            11 => Self::OpenWorldHorizon,
            12 => Self::SimRacingCockpit,
            13 => Self::IemDeepSeal,
            14 => Self::IemBrightClarity,
            15 => Self::OpenBackPlanar,
            16 => Self::ClosedBackStudio,
            17 => Self::HarmanTarget3D,
            18 => Self::ConcertHallGold,
            19 => Self::JazzClubIntimate,
            20 => Self::AcousticUnplugged,
            21 => Self::LiveArenaRock,
            22 => Self::ClubbingHolographic,
            23 => Self::EdmFestivalStage,
            24 => Self::OrchestralBalcony,
            25 => Self::VocalBoothDirect,
            26 => Self::PodcastDialogue,
            27 => Self::AsmrBinauralMicro,
            28 => Self::LateNightSoft,
            29 => Self::AudiophilePureAir,
            30 => Self::VinylWarmStage,
            31 => Self::SmallHeadNarrow,
            32 => Self::LargeHeadWide,
            33 => Self::KemarDummyHead,
            34 => Self::Ku100Binaural,
            35 => Self::FrontFocusAnchor,
            36 => Self::RearSurroundBoost,
            37 => Self::OverheadHeight3D,
            38 => Self::UltraWide180,
            39 => Self::NeutralCrossfeed,
            40 => Self::Base,
            _ => Self::BalancedStudio,
        }
    }

    #[inline]
    pub(crate) fn placement(self)->(f32,f32,f32,f32) {
        match self {
                    HrtfProfile::Base => (40., 98., 150., 0.),
                    HrtfProfile::WideCinema => (48., 96., 145., 12.),
                    HrtfProfile::FpsAcousticRadar => (35., 80., 155., 0.),
                    HrtfProfile::CompactHeadWarm => (24., 72., 130., -8.),
                    HrtfProfile::NearfieldMonitor => (19., 65., 120., 4.),
                    HrtfProfile::EsportsFootstepPro => (43., 105., 164., -18.),
                    HrtfProfile::ConcertHallGold => (56., 115., 138., 24.),
                    HrtfProfile::VocalBoothDirect => (14., 60., 116., 0.),
                    HrtfProfile::OverheadHeight3D => (50., 94., 140., 56.),
                    HrtfProfile::UltraWide180 => (78., 108., 158., 5.),
                    _ => (30., 90., 150., 0.),
                }
    }

    fn spec(self) -> &'static HrtfProfileSpec {
        &HRTF_PROFILE_SPECS[self as usize]
    }

    pub fn name(self) -> &'static str {
        self.spec().name
    }

    pub fn description(self) -> &'static str {
        self.spec().description
    }

    #[inline]
    fn head_radius_m(self) -> f32 {
        self.spec().head_radius_m
    }

    #[inline]
    fn pinna_contrast(self) -> f32 {
        self.spec().pinna_contrast
    }

    #[inline]
    fn diffuse_field_lift_db(self) -> f32 {
        self.spec().diffuse_field_lift_db
    }
}

/// Computes spherical-head Woodworth ITD in seconds for `(azimuth_deg, elevation_deg)`.
/// Positive return means sound arrives at Left ear first (azimuth < 0), delay applies to Right ear.
#[inline]
pub fn woodworth_itd_seconds(azimuth_deg: f32, elevation_deg: f32, head_radius_m: f32) -> f32 {
    const SPEED_OF_SOUND: f32 = 343.0;
    let az_rad = azimuth_deg.clamp(-180.0, 180.0).to_radians();
    let el_rad = elevation_deg.clamp(-90.0, 90.0).to_radians();
    // Fold azimuth into [-90, +90] lateral angle preserving front-back symmetry for ITD.
    let lateral = (-az_rad.sin() * el_rad.cos()).clamp(-1.0, 1.0);
    let theta = lateral.asin();
    (head_radius_m / SPEED_OF_SOUND) * (theta + lateral)
}

/// Generates left and right 64-tap directional HRIR FIR kernels and fractional ITD delays (in samples)
/// for a virtual source at `(azimuth_deg, elevation_deg)`.
pub fn synthesize_directional_hrir(
    azimuth_deg: f32,
    elevation_deg: f32,
    sample_rate: f32,
    profile: HrtfProfile,
) -> ([f32; HRIR_TAPS], [f32; HRIR_TAPS], f32, f32) {
    personalized_hrir(azimuth_deg, elevation_deg, sample_rate, profile, [0, 0])
}

fn personalized_hrir(
    azimuth_deg: f32,
    elevation_deg: f32,
    sample_rate: f32,
    profile: HrtfProfile,
    tuning: [i8; 2],
) -> ([f32; HRIR_TAPS], [f32; HRIR_TAPS], f32, f32) {
    let sr = sample_rate.clamp(8_000.0, 384_000.0);
    let nyquist = sr * 0.5;
    let contrast = profile.pinna_contrast() * (1.0 + f32::from(tuning[1]) / 100.0);
    let df_lift = profile.diffuse_field_lift_db();

    let az_rad = azimuth_deg.clamp(-180.0, 180.0).to_radians();
    let el_rad = elevation_deg.clamp(-90.0, 90.0).to_radians();

    // Rightward lateral incidence in [-1, 1]: -1 = hard Left, +1 = hard Right
    let lateral = (az_rad.sin() * el_rad.cos()).clamp(-1.0, 1.0);
    // Front/back factor in [-1, 1]: +1 = straight front, -1 = directly behind
    let front_back = (az_rad.cos() * el_rad.cos()).clamp(-1.0, 1.0);
    let rear_amt = ((-front_back) * 0.5 + 0.5).clamp(0.0, 1.0); // 0=front, 0.5=side, 1=rear
    let elev_norm = (elevation_deg / 90.0).clamp(-1.0, 1.0);

    // Evaluate magnitude response at N/2+1 FFT bins for Left ear and Right ear
    let build_ear_fir = |ear_sign: f32| -> [f32; HRIR_TAPS] {
        // ipsi_factor in [-1, 1]: +1 when source is on THIS ear's side, -1 when contralateral (head shadow)
        let ipsi = lateral * ear_sign;
        let contra_amt = (-ipsi).max(0.0); // 0..1
        let ipsi_amt = ipsi.max(0.0); // 0..1

        let mut mag = [1.0_f32; HRIR_TAPS / 2 + 1];
        for (k, slot) in mag.iter_mut().enumerate() {
            let freq = (k as f32 / (HRIR_TAPS as f32)) * sr;
            if freq < 40.0 {
                *slot = 1.0;
                continue;
            }
            let log_f = freq.log2();
            let mut db = 0.0_f32;

            // 1. Head diffraction & contralateral head-shadow (strong above ~600 Hz on opposite ear)
            let shadow_slope = ((freq - 480.0) / 3_200.0).clamp(0.0, 1.0);
            db -= contra_amt * contra_amt.sqrt() * 13.0 * shadow_slope;
            db += ipsi_amt * 1.6 * ((freq - 1_100.0) / 3_800.0).clamp(0.0, 1.0);

            // 2. Pinna concha resonance (~3.1 kHz frontal presence, suppressed cleanly at rear)
            let concha_dist = (log_f - 3100.0_f32.log2()).abs() / 0.55;
            if concha_dist < 2.2 {
                let bell = (-concha_dist * concha_dist).exp();
                let front_boost = front_back.max(0.0) * 2.8 - rear_amt * 2.6;
                db += bell * front_boost * contrast;
            }

            // 3. Rear-pinna shading notch (~7.1 kHz) + rear upper air attenuation
            let rear_notch_center = (7_100.0_f32 - rear_amt * 950.0).clamp(1_000.0, nyquist * 0.9);
            let rear_dist = (log_f - rear_notch_center.log2()).abs() / 0.44;
            if rear_dist < 2.2 {
                let bell = (-rear_dist * rear_dist).exp();
                db -= bell * rear_amt * 7.4 * contrast;
            }
            if freq > 5_000.0 {
                db -= rear_amt * 4.2 * ((freq - 5_000.0) / 7_500.0).clamp(0.0, 1.0);
            }

            // 4. Vertical Pinna Elevation Cue (notch shifts ~4.5 kHz -> 9.2 kHz overhead; floor torso bounce)
            if elev_norm > 0.05 {
                let notch_f = 4_200.0 + elev_norm * 1_400.0;
                let crest_f = (7_600.0 + elev_norm * 1_800.0).min(nyquist * 0.9);
                let n_dist = (log_f - notch_f.log2()).abs() / 0.35;
                let c_dist = (log_f - crest_f.log2()).abs() / 0.40;
                db -= (-n_dist * n_dist).exp() * elev_norm * 3.2 * contrast;
                db += (-c_dist * c_dist).exp() * elev_norm * 3.5 * contrast;
            } else if elev_norm < -0.05 {
                let f_amt = -elev_norm;
                let floor_dist = (log_f - 290.0_f32.log2()).abs() / 0.6;
                db += (-floor_dist * floor_dist).exp() * f_amt * 2.4;
                if freq > 4_000.0 {
                    db -= f_amt * 3.0 * ((freq - 4_000.0) / 8_000.0).clamp(0.0, 1.0);
                }
            }

            // 5. Optional Diffuse-Field / Outer-ear canal balance for headphones
            if df_lift > 0.0 {
                let df_dist = (log_f - 3_100.0_f32.log2()).abs() / 0.75;
                db += (-df_dist * df_dist).exp() * df_lift;
            }

            // Gentle roll-off near Nyquist to avoid FIR ringing at boundary
            if freq > nyquist * 0.85 {
                let edge = ((freq - nyquist * 0.85) / (nyquist * 0.15)).clamp(0.0, 1.0);
                db -= edge * 6.0;
            }

            *slot = 10.0_f32.powf(db.clamp(-18.0, 7.5) / 20.0);
        }

        // Convert magnitude response to low-latency causal FIR centered at tap `CENTER_TAP = 12`
        const CENTER_TAP: f32 = 12.0;
        let mut h = [0.0_f32; HRIR_TAPS];
        let n_f = HRIR_TAPS as f32;
        for (n, out) in h.iter_mut().enumerate() {
            let shifted = n as f32 - CENTER_TAP;
            let mut sum = mag[0];
            for (k, &m_k) in mag.iter().enumerate().take(HRIR_TAPS / 2).skip(1) {
                let w = core::f32::consts::TAU * (k as f32) * shifted / n_f;
                sum += 2.0 * m_k * w.cos();
            }
            sum += mag[HRIR_TAPS / 2] * (core::f32::consts::PI * shifted).cos();
            let fir = sum / n_f;

            // Smooth asymmetric cosine window so onset (`n=0`) & tail (`n=63`) taper cleanly to zero
            let win = if n < 12 {
                0.5 - 0.5 * (core::f32::consts::PI * (n as f32) / 12.0).cos()
            } else {
                let tail = (n - 12) as f32 / (HRIR_TAPS - 1 - 12) as f32;
                0.5 + 0.5 * (core::f32::consts::PI * tail).cos()
            };
            *out = fir * win;
        }

        // Preserve exact DC unity proportionality relative to mag[0] = 1.0
        let dc_sum: f32 = h.iter().sum();
        if dc_sum.abs() > 1e-4 {
            let scale = mag[0] / dc_sum;
            for v in &mut h {
                *v *= scale;
            }
        }
        h
    };

    let h_l = build_ear_fir(-1.0);
    let h_r = build_ear_fir(1.0);

    let radius = profile.head_radius_m() * (1.0 + f32::from(tuning[0]) / 100.0);
    let itd_s = woodworth_itd_seconds(azimuth_deg, elevation_deg, radius);
    let itd_samples = itd_s * sr;
    let (delay_l, delay_r) = if itd_samples >= 0.0 {
        // Sound came from left -> delay right ear
        (0.0, itd_samples.min(MAX_ITD_SAMPLES))
    } else {
        ((-itd_samples).min(MAX_ITD_SAMPLES), 0.0)
    };

    (h_l, h_r, delay_l, delay_r)
}

// At 384 kHz even the largest profile with +20% head size needs < 390 delay samples.
// Keep the complete filter tail and one sample for fractional interpolation.
const CONVOLVER_RING: usize = 512;
const MAX_ITD_SAMPLES: f32 = (CONVOLVER_RING - HRIR_TAPS - 1) as f32;
const CONVOLVER_MASK: usize = CONVOLVER_RING - 1;

/// Per-channel directional HRIR convolver with fractional-sample Woodworth ITD.
#[derive(Clone, Debug)]
pub struct DirectionalHrirFilter {
    // Mirrored, newest first. Each ear reads a contiguous window even on wrap.
    ring: [f32; 2 * CONVOLVER_RING],
    remaining: usize,
    previous: [f32; 2],
    write_idx: usize,
    h_l: [f32; HRIR_TAPS],
    h_r: [f32; HRIR_TAPS],
    delay_l: f32,
    delay_r: f32,
}

impl Default for DirectionalHrirFilter {
    fn default() -> Self {
        Self {
            ring: [0.0; 2 * CONVOLVER_RING],
            remaining: 0,
            previous: [0.0; 2],
            write_idx: 0,
            h_l: [0.0; HRIR_TAPS],
            h_r: [0.0; HRIR_TAPS],
            delay_l: 0.0,
            delay_r: 0.0,
        }
    }
}

impl DirectionalHrirFilter {
    pub fn reset(&mut self) {
        self.ring.fill(0.0);
        self.remaining = 0;
        self.previous = [0.; 2];
        self.write_idx = 0;
    }

    pub fn configure(
        &mut self,
        azimuth_deg: f32,
        elevation_deg: f32,
        sample_rate: f32,
        profile: HrtfProfile,
    ) {
        self.configure_personal(azimuth_deg, elevation_deg, sample_rate, profile, [0, 0]);
    }

    pub(crate) fn configure_personal(&mut self, azimuth_deg: f32, elevation_deg: f32,
        sample_rate: f32, profile: HrtfProfile, tuning: [i8; 2]) {
        let (hl, hr, dl, dr) =
            personalized_hrir(azimuth_deg, elevation_deg, sample_rate, profile, tuning);
        self.h_l = hl;
        self.h_r = hr;
        self.delay_l = dl;
        self.delay_r = dr;
        // A profile change keeps the input history but changes both kernels.
        self.previous = [
            dot_hrir(&self.ring, self.write_idx + dl as usize, &hl),
            dot_hrir(&self.ring, self.write_idx + dr as usize, &hr),
        ];
    }

    #[inline]
    pub fn process_mono(&mut self, input: f32) -> (f32, f32) {
        let x = if input.is_finite() { input } else { 0.0 };
        if x != 0.0 {
            self.remaining = CONVOLVER_RING;
        } else if self.remaining == 0 {
            // Only skip an empty history, even after a rate or profile change.
            return (0., 0.);
        } else {
            self.remaining -= 1;
        }
        let wi = self.write_idx.wrapping_sub(1) & CONVOLVER_MASK;
        self.write_idx = wi;
        self.ring[wi] = x;
        self.ring[wi + CONVOLVER_RING] = x;
        let l = dot_hrir(&self.ring, wi + self.delay_l as usize, &self.h_l);
        let r = dot_hrir(&self.ring, wi + self.delay_r as usize, &self.h_r);
        // The second interpolation tap is exactly the preceding FIR result.
        let [prev_l, prev_r] = self.previous;
        self.previous = [l, r];
        let fl = self.delay_l.fract();
        let fr = self.delay_r.fract();
        (l * (1.0 - fl) + prev_l * fl, r * (1.0 - fr) + prev_r * fr)
    }
}

#[inline]
fn dot_hrir(ring: &[f32], start: usize, taps: &[f32; HRIR_TAPS]) -> f32 {
    let mut sum = 0.0;
    for (&sample, &h) in ring[start..start + HRIR_TAPS].iter().zip(taps) {
        sum += sample * h;
    }
    sum
}

const ROOM_RING: usize = 4096;
const ROOM_MASK: usize = ROOM_RING - 1;

/// 6-Tap Image-Source Early Room Reflection generator for natural headphone externalization.
/// Strictly bypassed (`level == 0`) in zero-echo modes (e.g. Stage-only / FPS Radar).
pub struct RoomExternalizer {
    ring_l: Box<[f32]>,
    ring_r: Box<[f32]>,
    idx: usize,
    damp_l: BiquadState,
    damp_r: BiquadState,
    damp_coeffs: BiquadCoeffs,
    cached_sr: f32,
}

impl Default for RoomExternalizer {
    fn default() -> Self {
        let mut s = Self {
            ring_l: alloc::vec![0.0_f32; ROOM_RING].into_boxed_slice(),
            ring_r: alloc::vec![0.0_f32; ROOM_RING].into_boxed_slice(),
            idx: 0,
            damp_l: BiquadState::default(),
            damp_r: BiquadState::default(),
            damp_coeffs: BiquadCoeffs::low_pass(4_200.0, 48_000.0, 0.707),
            cached_sr: 48_000.0,
        };
        s.ensure_sr(48_000.0);
        s
    }
}

impl RoomExternalizer {
    pub fn reset(&mut self) {
        self.ring_l.fill(0.0);
        self.ring_r.fill(0.0);
        self.idx = 0;
        self.damp_l.reset();
        self.damp_r.reset();
    }

    #[inline]
    fn ensure_sr(&mut self, sr: f32) {
        let sr = sr.max(8_000.0);
        if (sr - self.cached_sr).abs() > 1.0 {
            self.cached_sr = sr;
            self.damp_coeffs = BiquadCoeffs::low_pass(4_200.0_f32.min(sr * 0.44), sr, 0.707);
        }
    }

    #[inline]
    pub fn process(
        &mut self,
        in_l: f32,
        in_r: f32,
        room_scale: f32,
        wet_amount: f32,
        sr: f32,
    ) -> (f32, f32) {
        self.ensure_sr(sr);
        let wi = self.idx;
        self.ring_l[wi] = in_l;
        self.ring_r[wi] = in_r;

        // 6 Image-Source wall/ceiling reflections (in ms @ 1.0x reference studio room).
        // Symmetric delay lengths keep L/R energy strictly balanced on mono center sources
        // while opposite-polarity cross-wall bounces preserve natural stereo room spaciousness.
        const TAPS_MS: [f32; 6] = [4.1, 6.3, 9.8, 12.7, 16.9, 21.8];
        const GAINS_IPSI: [f32; 6] = [0.22, 0.16, 0.17, 0.12, 0.09, 0.07];
        const GAINS_CROSS: [f32; 6] = [0.13, -0.18, 0.11, -0.14, 0.08, -0.06];

        let scale = (room_scale.clamp(0.30, crate::ROOM_SCALE_MAX) * sr * 0.001).max(0.5);
        let mut refl_l = 0.0_f32;
        let mut refl_r = 0.0_f32;
        for i in 0..6 {
            let d = ((TAPS_MS[i] * scale).round() as usize).clamp(4, ROOM_MASK - 8);
            let sl = self.ring_l[wi.wrapping_sub(d) & ROOM_MASK];
            let sr_sample = self.ring_r[wi.wrapping_sub(d) & ROOM_MASK];
            refl_l += sl * GAINS_IPSI[i] + sr_sample * GAINS_CROSS[i];
            refl_r += sr_sample * GAINS_IPSI[i] + sl * GAINS_CROSS[i];
        }

        self.idx = (wi + 1) & ROOM_MASK;
        let damped_l = self.damp_l.process(refl_l, &self.damp_coeffs);
        let damped_r = self.damp_r.process(refl_r, &self.damp_coeffs);
        (damped_l * wet_amount, damped_r * wet_amount)
    }
}

/// Parameters controlling per-frame 7.1 -> Binaural HRIR rendering.
#[derive(Clone, Copy, Debug)]
pub struct BinauralRenderParams {
    pub sample_rate: f32,
    pub profile: HrtfProfile,
    pub room_scale: f32,
    pub room_wet: f32,
    pub bass_gain: f32,
    pub vocal_gain: f32,
    pub surround_gain: f32,
}

impl Default for BinauralRenderParams {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            profile: HrtfProfile::BalancedStudio,
            room_scale: 1.0,
            room_wet: 0.15,
            bass_gain: 1.0,
            vocal_gain: 1.0,
            surround_gain: 1.0,
        }
    }
}

/// Complete 8-Channel (7.1 Surround -> Binaural Stereo) HRIR Spatial Renderer.
pub struct Multichannel71BinauralEngine {
    tuning: [i8; 2],
    speaker_hrirs: [DirectionalHrirFilter; NUM_7_1_CHANNELS],
    lfe_lp: BiquadState,
    lfe_lp_coeffs: BiquadCoeffs,
    room: RoomExternalizer,
    profile: HrtfProfile,
    cached_sr: f32,
    configured: bool,
}

impl Default for Multichannel71BinauralEngine {
    fn default() -> Self {
        Self {
            tuning: [0; 2],
            speaker_hrirs: core::array::from_fn(|_| DirectionalHrirFilter::default()),
            lfe_lp: BiquadState::default(),
            lfe_lp_coeffs: BiquadCoeffs::low_pass(120.0, 48_000.0, 0.707),
            room: RoomExternalizer::default(),
            profile: HrtfProfile::BalancedStudio,
            cached_sr: 0.0,
            configured: false,
        }
    }
}

impl Multichannel71BinauralEngine {
    pub fn reset(&mut self) {
        for f in &mut self.speaker_hrirs {
            f.reset();
        }
        self.lfe_lp.reset();
        self.room.reset();
    }

    pub(crate) fn tune(&mut self, tuning: [i8; 2]) {
        if self.tuning != tuning {
            self.tuning = tuning;
            self.configured = false;
        }
    }

    pub fn ensure_configured(&mut self, sample_rate: f32, profile: HrtfProfile) {
        let sr = sample_rate.clamp(8_000.0, 384_000.0);
        if self.configured && (sr - self.cached_sr).abs() < 1.0 && self.profile == profile {
            return;
        }
        self.cached_sr = sr;
        self.profile = profile;
        self.configured = true;
        self.lfe_lp_coeffs = BiquadCoeffs::low_pass(120.0_f32.min(sr * 0.44), sr, 0.707);

        for (ch, &(az, el)) in SPEAKER_ANGLES_7_1.iter().enumerate() {
            if ch != CH_LFE {
                // Different virtual speaker placements, in addition to the
                // acoustic head model. Maintain the center and left/right order.
                let (front,side,rear,height)=profile.placement();
                let angle = match ch {
                    CH_FL | CH_FR => front,
                    CH_SL | CH_SR => side,
                    CH_BL | CH_BR => rear,
                    _ => 0.,
                };
                let curated = profile == HrtfProfile::Base || (crate::PROFILE_MENU.contains(&(profile as usize)) && profile as usize != 0);
                let (az, el) = if curated && ch != CH_FC { (az.signum()*angle,height) } else { (az,el) };
                self.speaker_hrirs[ch].configure_personal(az, el, sr, profile, self.tuning);
            }
        }
    }

    /// Renders one 8-channel `7.1` frame (`[FL, FR, FC, LFE, BL, BR, SL, SR]`) into
    /// binaural `(Left, Right)` headphone audio with real HRIR + room externalization.
    #[inline]
    pub fn process_frame_7_1(
        &mut self,
        frame: &[f32; NUM_7_1_CHANNELS],
        params: BinauralRenderParams,
    ) -> (f32, f32) {
        self.process_with_center_pan(frame, params, 0.0)
    }

    #[inline]
    pub(crate) fn process_with_center_pan(
        &mut self,
        frame: &[f32; NUM_7_1_CHANNELS],
        params: BinauralRenderParams,
        pan: f32,
    ) -> (f32, f32) {
        self.ensure_configured(params.sample_rate, params.profile);

        let fl = if frame[CH_FL].is_finite() {
            frame[CH_FL]
        } else {
            0.0
        };
        let fr = if frame[CH_FR].is_finite() {
            frame[CH_FR]
        } else {
            0.0
        };
        let fc = if frame[CH_FC].is_finite() {
            frame[CH_FC] * 0.78 * params.vocal_gain
        } else {
            0.0
        };
        let lfe_in = if frame[CH_LFE].is_finite() {
            frame[CH_LFE]
        } else {
            0.0
        };
        let bl = if frame[CH_BL].is_finite() {
            frame[CH_BL] * params.surround_gain
        } else {
            0.0
        };
        let br = if frame[CH_BR].is_finite() {
            frame[CH_BR] * params.surround_gain
        } else {
            0.0
        };
        let sl = if frame[CH_SL].is_finite() {
            frame[CH_SL] * params.surround_gain
        } else {
            0.0
        };
        let sr_ch = if frame[CH_SR].is_finite() {
            frame[CH_SR] * params.surround_gain
        } else {
            0.0
        };

        let (fl_l, fl_r) = self.speaker_hrirs[CH_FL].process_mono(fl);
        let (fr_l, fr_r) = self.speaker_hrirs[CH_FR].process_mono(fr);
        let (fc_l, fc_r) = self.speaker_hrirs[CH_FC].process_mono(fc);
        // Steer the real dialogue feed before summing. Do not pan the whole bed or the LFE.
        let pan = pan.clamp(-1., 1.);
        let (fc_l, fc_r) = (fc_l * (1. - pan).sqrt(), fc_r * (1. + pan).sqrt());
        let (bl_l, bl_r) = self.speaker_hrirs[CH_BL].process_mono(bl);
        let (br_l, br_r) = self.speaker_hrirs[CH_BR].process_mono(br);
        let (sl_l, sl_r) = self.speaker_hrirs[CH_SL].process_mono(sl);
        let (sr_l, sr_r) = self.speaker_hrirs[CH_SR].process_mono(sr_ch);

        // LFE summed cleanly in mono without HRIR ear-comb filtering (<120 Hz)
        let lfe = self.lfe_lp.process(lfe_in, &self.lfe_lp_coeffs) * 0.707 * params.bass_gain;

        let dry_l = fl_l + fr_l + fc_l + bl_l + br_l + sl_l + sr_l + lfe;
        let dry_r = fl_r + fr_r + fc_r + bl_r + br_r + sl_r + sr_r + lfe;

        if params.room_wet > 0.001 {
            let (ext_l, ext_r) = self.room.process(
                dry_l,
                dry_r,
                params.room_scale,
                params.room_wet,
                params.sample_rate,
            );
            (dry_l + ext_l, dry_r + ext_r)
        } else {
            (dry_l, dry_r)
        }
    }
}

/// Lossless ITU-R BS.775 7.1 -> Stereo fold-down when 3D Spatialization is disabled.
#[inline]
pub fn downmix_7_1_to_stereo_itu(frame: &[f32; NUM_7_1_CHANNELS]) -> (f32, f32) {
    let g = |i: usize| if frame[i].is_finite() { frame[i] } else { 0.0 };
    const SQRT_HALF: f32 = core::f32::consts::FRAC_1_SQRT_2;
    let center = g(CH_FC) * SQRT_HALF;
    let lfe = g(CH_LFE) * 0.5;
    let l = g(CH_FL) + center + lfe + g(CH_SL) * SQRT_HALF + g(CH_BL) * 0.5;
    let r = g(CH_FR) + center + lfe + g(CH_SR) * SQRT_HALF + g(CH_BR) * 0.5;
    (l, r)
}

#[cfg(test)]
mod steering_tests {
    use super::*;

    #[test]
    fn center_pan_steers_dialogue_and_leaves_lfe_alone() {
        let energy = |channel: usize, pan: f32| {
            let mut engine = Multichannel71BinauralEngine::default();
            let mut result = [0.0f32; 2];
            for i in 0..512 {
                let mut input = [0.; NUM_7_1_CHANNELS];
                if i == 0 { input[channel] = 0.5; }
                let (l, r) = engine.process_with_center_pan(
                    &input, BinauralRenderParams { room_wet: 0., ..Default::default() }, pan,
                );
                result[0] += l * l;
                result[1] += r * r;
            }
            result
        };
        let left = energy(CH_FC, -1.);
        let right = energy(CH_FC, 1.);
        assert!(left[0] > 0. && right[1] > 0.);
        assert_eq!((left[1], right[0]), (0., 0.));
        assert_eq!(energy(CH_LFE, -1.), energy(CH_LFE, 1.));
    }
}

#[cfg(test)]
#[test]
fn tuning_changes_delay_and_pinna_and_invalidates_profile_cache() {
    let profile = HrtfProfile::BalancedStudio;
    let baseline = synthesize_directional_hrir(95., 15., 384000., profile);
    let wider = personalized_hrir(95., 15., 384000., profile, [20, 0]);
    let brighter = personalized_hrir(95., 15., 384000., profile, [0, 25]);
    assert_eq!(baseline.0, wider.0);
    assert!((wider.2 - baseline.2 * 1.2).abs() < 0.001 && wider.2 > 0.);
    assert_eq!(baseline.2, brighter.2);
    assert_ne!(baseline.0, brighter.0);
    let mut engine = Multichannel71BinauralEngine::default();
    engine.ensure_configured(48000., profile);
    let previous = engine.speaker_hrirs[CH_SL].delay_r;
    engine.tune([-20, 0]);
    engine.ensure_configured(48000., profile);
    assert!(engine.speaker_hrirs[CH_SL].delay_r < previous);
}
