pub mod analysis;
#[cfg(feature = "editor")]
pub mod capture;
#[cfg(feature = "editor")]
pub mod fake;
#[cfg(all(feature = "editor", any(test, not(windows))))]
mod resample;
#[cfg(feature = "editor")]
pub mod sessions;

pub use analysis::{AnalysisFrame, AnalysisSettings, Analyzer};
#[cfg(feature = "editor")]
pub use capture::{AudioEngine, CaptureState, PER_APP, SAMPLE_RATE};
#[cfg(feature = "editor")]
pub use fake::FakeAudio;
#[cfg(feature = "editor")]
pub use sessions::AudioApp;
