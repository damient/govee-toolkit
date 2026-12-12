//! The sound devices, and the streams of cpal that feed the analysis.

use std::any::Any;
use std::sync::Arc;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, FromSample, SampleFormat, SizedSample};

use super::{AudioDevice, AudioSource, Shared};
use crate::{CaptureError, ErrorKind, Result};

/// The microphones and the other inputs.
///
/// # Errors
///
/// [`ErrorKind::Failed`] where the system does not list its devices.
pub fn inputs() -> Result<Vec<AudioDevice>> {
    let host = cpal::default_host();
    let default = host.default_input_device().and_then(|d| d.id().ok());
    Ok(list(
        host.input_devices().map_err(failed)?,
        default.as_ref(),
    ))
}

/// The outputs that [`AudioSource::Output`] can capture.
///
/// On macOS the capture takes the mix of the system, whatever output plays
/// it, so the list holds one entry: `system`.
///
/// # Errors
///
/// - [`ErrorKind::Unsupported`] on Linux.
/// - [`ErrorKind::Failed`] where the system does not list its devices.
pub fn outputs() -> Result<Vec<AudioDevice>> {
    #[cfg(windows)]
    {
        let host = cpal::default_host();
        let default = host.default_output_device().and_then(|d| d.id().ok());
        Ok(list(
            host.output_devices().map_err(failed)?,
            default.as_ref(),
        ))
    }
    #[cfg(target_os = "macos")]
    {
        Ok(vec![AudioDevice {
            id: super::system::ID.to_owned(),
            name: "System audio".to_owned(),
            default: true,
        }])
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        Err(CaptureError::new(
            ErrorKind::Unsupported,
            "this platform has no capture of the sound outputs",
        ))
    }
}

fn list(
    devices: impl Iterator<Item = Device>,
    default: Option<&cpal::DeviceId>,
) -> Vec<AudioDevice> {
    devices
        .filter_map(|device| {
            let id = device.id().ok()?;
            let name = device
                .description()
                .map_or_else(|_| id.to_string(), |d| d.name().to_owned());
            Some(AudioDevice {
                default: Some(&id) == default,
                id: id.to_string(),
                name,
            })
        })
        .collect()
}

/// Open `source` and start it. The stream feeds `shared` until it drops.
pub(super) fn open(source: &AudioSource, shared: &Arc<Shared>) -> Result<Box<dyn Any>> {
    let host = cpal::default_host();
    let (device, output) = match source {
        AudioSource::Input(id) => {
            #[cfg(target_os = "macos")]
            if crate::microphone_access() != crate::Access::Granted {
                return Err(CaptureError::new(
                    ErrorKind::Permission,
                    "the Microphone permission is not given",
                ));
            }
            (find(&host, id.as_deref(), false)?, false)
        }
        #[cfg(target_os = "macos")]
        AudioSource::Output(id) => return super::system::open(id.as_deref(), shared),
        #[cfg(windows)]
        AudioSource::Output(id) => (find(&host, id.as_deref(), true)?, true),
        #[cfg(not(any(windows, target_os = "macos")))]
        AudioSource::Output(_) => {
            return Err(CaptureError::new(
                ErrorKind::Unsupported,
                "this platform has no capture of the sound outputs",
            ));
        }
    };
    // An output opened as an input is a loopback on WASAPI: it takes the mix
    // format of the output.
    let config = if output {
        device.default_output_config()
    } else {
        device.default_input_config()
    }
    .map_err(convert)?;
    let stream = match config.sample_format() {
        SampleFormat::F32 => build::<f32>(&device, &config.config(), shared),
        SampleFormat::I16 => build::<i16>(&device, &config.config(), shared),
        SampleFormat::U16 => build::<u16>(&device, &config.config(), shared),
        SampleFormat::I32 => build::<i32>(&device, &config.config(), shared),
        SampleFormat::F64 => build::<f64>(&device, &config.config(), shared),
        other => Err(CaptureError::failed(format!(
            "the device sends {other} samples, which the analysis does not read"
        ))),
    }?;
    stream.play().map_err(convert)?;
    Ok(Box::new(stream))
}

/// The device with `id`, else the default one.
fn find(host: &cpal::Host, id: Option<&str>, output: bool) -> Result<Device> {
    let device = match id {
        Some(id) => {
            let id = id
                .parse()
                .map_err(|_| no_device(format!("no sound device has the ID {id}")))?;
            host.device_by_id(&id)
        }
        None if output => host.default_output_device(),
        None => host.default_input_device(),
    };
    device.ok_or_else(|| {
        no_device(format!(
            "the sound device {} is not available",
            id.unwrap_or("by default")
        ))
    })
}

fn build<T>(
    device: &Device,
    config: &cpal::StreamConfig,
    shared: &Arc<Shared>,
) -> Result<cpal::Stream>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let channels = usize::from(config.channels);
    let rate = config.sample_rate;
    let (data, error) = (Arc::clone(shared), Arc::clone(shared));
    let mut mono = Vec::new();
    device
        .build_input_stream::<T, _, _>(
            *config,
            move |samples: &[T], _: &cpal::InputCallbackInfo| {
                mono.clear();
                mono.extend(samples.iter().map(|&s| f32::from_sample_(s)));
                data.push(&mono, channels, rate);
            },
            move |fault| match fault.kind() {
                // The stream goes on after these.
                cpal::ErrorKind::DeviceChanged
                | cpal::ErrorKind::Xrun
                | cpal::ErrorKind::RealtimeDenied => {}
                _ => error.fail(convert(fault)),
            },
            None,
        )
        .map_err(convert)
}

// By value, so that `map_err(convert)` reads.
#[allow(clippy::needless_pass_by_value)]
fn convert(error: cpal::Error) -> CaptureError {
    let kind = match error.kind() {
        cpal::ErrorKind::DeviceNotAvailable => ErrorKind::NoDevice,
        cpal::ErrorKind::PermissionDenied => ErrorKind::Permission,
        _ => ErrorKind::Failed,
    };
    CaptureError::new(kind, error.to_string())
}

fn failed(error: cpal::Error) -> CaptureError {
    CaptureError::failed(error)
}

fn no_device(message: String) -> CaptureError {
    CaptureError::new(ErrorKind::NoDevice, message)
}
