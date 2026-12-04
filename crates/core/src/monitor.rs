//! Machine metrics for the unkeyed system monitor (R8, D25).
//!
//! CPU and RAM come from `sysinfo`; the GPU is reported only when an NVIDIA
//! driver answers, because no cross-vendor source exists. A dash beats a lie.

use std::fmt;

/// The GPU reading.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gpu {
    /// Utilisation in percent, `0.0..=100.0`.
    Percent(f32),
    /// No supported GPU or driver was found.
    Unavailable,
}

/// One sample of the machine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    /// Total CPU utilisation in percent, `0.0..=100.0`.
    pub cpu_percent: f32,
    /// Used memory in bytes.
    pub memory_used: u64,
    /// Total memory in bytes.
    pub memory_total: u64,
    /// The GPU reading.
    pub gpu: Gpu,
}

impl Metrics {
    /// Returns memory utilisation in percent, or `None` when the total is zero.
    pub fn memory_percent(&self) -> Option<f32> {
        if self.memory_total == 0 {
            return None;
        }

        Some(self.memory_used as f32 / self.memory_total as f32 * 100.0)
    }
}

/// Why a sample could not be taken.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MonitorError {
    /// The platform probe failed.
    Unavailable {
        /// A short, sanitised explanation.
        message: String,
    },
}

impl fmt::Display for MonitorError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable { .. } => {
                formatter.write_str("machine metrics are unavailable on this system")
            }
        }
    }
}

impl std::error::Error for MonitorError {}

/// Takes machine samples.
///
/// Sampling is called from the UI thread, so the port does not require
/// `Send + Sync`: the platform GPU handle is not thread-safe.
pub trait Monitor {
    /// Returns one sample.
    fn sample(&self) -> Result<Metrics, MonitorError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_compute_memory_percent_when_the_total_is_known() {
        // Arrange
        let metrics = Metrics {
            cpu_percent: 10.0,
            memory_used: 512,
            memory_total: 1024,
            gpu: Gpu::Unavailable,
        };

        // Act
        let percent = metrics.memory_percent();

        // Assert
        assert_eq!(percent, Some(50.0));
    }

    #[test]
    fn should_return_none_when_the_memory_total_is_zero() {
        // Arrange
        let metrics = Metrics {
            cpu_percent: 0.0,
            memory_used: 0,
            memory_total: 0,
            gpu: Gpu::Unavailable,
        };

        // Assert
        assert_eq!(metrics.memory_percent(), None);
    }
}
