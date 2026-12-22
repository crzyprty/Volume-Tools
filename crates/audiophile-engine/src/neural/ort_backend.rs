use std::path::{Path, PathBuf};

use ort::session::{
    Session,
    builder::{GraphOptimizationLevel, SessionBuilder},
};
use ort::value::Tensor;

use super::{
    NEURAL_FRAME_SAMPLES, NeuralBackend, NeuralError, NeuralFrame, NeuralUpscaler, OnnxProfile,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnnxLayout {
    BatchSamples,
    BatchChannelsSamples,
}

#[derive(Clone, Debug)]
pub struct OnnxModelSpec {
    pub profile: OnnxProfile,
    pub model_path: PathBuf,
    pub runtime_dll: Option<PathBuf>,
    pub input_name: String,
    pub output_name: String,
    pub layout: OnnxLayout,
    pub channels: usize,
    pub frame_samples: usize,
    pub prefer_directml: bool,
}

impl OnnxModelSpec {
    pub fn for_profile(
        profile: OnnxProfile,
        model_path: PathBuf,
        runtime_dll: Option<PathBuf>,
    ) -> Self {
        match profile {
            OnnxProfile::ApolloMusic => Self {
                profile,
                model_path,
                runtime_dll,
                input_name: "mix".to_owned(),
                output_name: "restored".to_owned(),
                layout: OnnxLayout::BatchChannelsSamples,
                channels: 2,
                frame_samples: NEURAL_FRAME_SAMPLES / 2,
                prefer_directml: true,
            },
            OnnxProfile::LavaSr => Self {
                profile,
                model_path,
                runtime_dll,
                input_name: "audio_in".to_owned(),
                output_name: "audio_out".to_owned(),
                layout: OnnxLayout::BatchChannelsSamples,
                channels: 2,
                frame_samples: NEURAL_FRAME_SAMPLES / 2,
                prefer_directml: true,
            },
            OnnxProfile::FlashSr | OnnxProfile::Generic => Self {
                profile,
                model_path,
                runtime_dll,
                input_name: "input".to_owned(),
                output_name: "output".to_owned(),
                layout: OnnxLayout::BatchSamples,
                channels: 2,
                frame_samples: NEURAL_FRAME_SAMPLES / 2,
                prefer_directml: true,
            },
        }
    }

    pub fn validate(&self) -> Result<(), NeuralError> {
        if !self.model_path.is_file() {
            return Err(NeuralError(format!(
                "ONNX model does not exist: {}",
                self.model_path.display()
            )));
        }
        if self.input_name.is_empty() || self.output_name.is_empty() {
            return Err(NeuralError(
                "ONNX input and output names must not be empty".to_owned(),
            ));
        }
        if self.channels == 0
            || self.channels > 2
            || self.frame_samples == 0
            || self.frame_samples * self.channels > NEURAL_FRAME_SAMPLES
        {
            return Err(NeuralError("unsupported ONNX frame shape".to_owned()));
        }
        if let Some(runtime) = &self.runtime_dll
            && !runtime.is_file()
        {
            return Err(NeuralError(format!(
                "ONNX Runtime DLL does not exist: {}",
                runtime.display()
            )));
        }
        Ok(())
    }
}

pub struct OrtNeuralBackend {
    session: Session,
    spec: OnnxModelSpec,
    planar_input: Vec<f32>,
}

impl OrtNeuralBackend {
    pub fn load(spec: OnnxModelSpec) -> Result<Self, NeuralError> {
        spec.validate()?;
        let environment_builder = if let Some(runtime_dll) = &spec.runtime_dll {
            ort::init_from(runtime_dll)
                .map_err(|error| NeuralError(format!("could not load ONNX Runtime DLL: {error}")))?
        } else {
            ort::init()
        };
        let environment = environment_builder
            .with_name("volume-tools-audiophile")
            .build()
            .map_err(ort_error)?;
        let session = match build_session(&environment, &spec.model_path, spec.prefer_directml) {
            Ok(session) => session,
            Err(_) if spec.prefer_directml => {
                build_session(&environment, &spec.model_path, false).map_err(ort_error)?
            }
            Err(error) => return Err(ort_error(error)),
        };
        Ok(Self {
            planar_input: vec![0.0; spec.channels * spec.frame_samples],
            session,
            spec,
        })
    }

    fn prepare_input(&mut self, frame: &NeuralFrame) -> Result<(), NeuralError> {
        let required = self.spec.channels * self.spec.frame_samples;
        if usize::from(frame.valid_samples) < required
            || usize::from(frame.channels) != self.spec.channels
        {
            return Err(NeuralError(format!(
                "ONNX frame mismatch: need {required} samples across {} channels",
                self.spec.channels
            )));
        }
        match self.spec.layout {
            OnnxLayout::BatchSamples => {
                self.planar_input[..required].copy_from_slice(&frame.samples[..required]);
            }
            OnnxLayout::BatchChannelsSamples => {
                for channel in 0..self.spec.channels {
                    for sample in 0..self.spec.frame_samples {
                        self.planar_input[channel * self.spec.frame_samples + sample] =
                            frame.samples[sample * self.spec.channels + channel];
                    }
                }
            }
        }
        Ok(())
    }
}

fn build_session(
    environment: &ort::environment::Environment,
    model_path: &Path,
    directml: bool,
) -> ort::Result<Session> {
    let builder = Session::builder(environment)?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|error: ort::Error<SessionBuilder>| -> ort::Error { error.into() })?
        .with_intra_threads(1)
        .map_err(|error: ort::Error<SessionBuilder>| -> ort::Error { error.into() })?;
    let mut builder = if directml {
        builder
            .with_execution_providers([ort::ep::DirectML::default().build()])
            .unwrap_or_else(|error| error.recover())
    } else {
        builder
    };
    builder.commit_from_file(model_path)
}

impl NeuralBackend for OrtNeuralBackend {
    fn process_frame(
        &mut self,
        input: &NeuralFrame,
        output: &mut NeuralFrame,
    ) -> Result<(), NeuralError> {
        self.prepare_input(input)?;
        let required = self.spec.channels * self.spec.frame_samples;
        let shape = match self.spec.layout {
            OnnxLayout::BatchSamples => vec![1_i64, required as i64],
            OnnxLayout::BatchChannelsSamples => vec![
                1_i64,
                self.spec.channels as i64,
                self.spec.frame_samples as i64,
            ],
        };
        let tensor = Tensor::from_array((shape, self.planar_input[..required].to_vec()))
            .map_err(ort_error)?;
        let outputs = self
            .session
            .run(ort::inputs![self.spec.input_name.as_str() => tensor])
            .map_err(ort_error)?;
        let value = outputs
            .get(&self.spec.output_name)
            .ok_or_else(|| NeuralError(format!("missing ONNX output {}", self.spec.output_name)))?;
        let (_, data) = value.try_extract_tensor::<f32>().map_err(ort_error)?;
        let copy_len = data.len().min(NEURAL_FRAME_SAMPLES);
        output.sequence = input.sequence;
        output.sample_rate_hz = input.sample_rate_hz;
        output.channels = input.channels;
        output.valid_samples = copy_len as u16;
        match self.spec.layout {
            OnnxLayout::BatchSamples => {
                output.samples[..copy_len].copy_from_slice(&data[..copy_len]);
            }
            OnnxLayout::BatchChannelsSamples => {
                let frames = (copy_len / self.spec.channels).min(self.spec.frame_samples);
                for channel in 0..self.spec.channels {
                    for sample in 0..frames {
                        output.samples[sample * self.spec.channels + channel] =
                            data[channel * self.spec.frame_samples + sample];
                    }
                }
                output.valid_samples = (frames * self.spec.channels) as u16;
            }
        }
        Ok(())
    }
}

impl NeuralUpscaler for OrtNeuralBackend {
    fn profile(&self) -> OnnxProfile {
        self.spec.profile
    }

    fn chunk_frames(&self) -> usize {
        self.spec.frame_samples
    }
}

fn ort_error(error: ort::Error) -> NeuralError {
    NeuralError(format!("ONNX Runtime error: {error}"))
}
