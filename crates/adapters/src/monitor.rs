//! `sysinfo` adapter for the system monitor (R8, D25).
//!
//! CPU and memory come from `System`; the GPU comes from `Gpus`, which uses
//! NVML when an NVIDIA driver is present and Vulkan otherwise. When no GPU is
//! reachable the reading is `Unavailable`, rendered as `n/a` — a dash beats a
//! lie (D25).

use std::sync::Mutex;

use robin_core::monitor::{Gpu, Metrics, Monitor, MonitorError};
use sysinfo::{Gpus, System};

/// Samples the local machine through `sysinfo`.
pub struct SysMonitor {
    system: Mutex<Option<System>>,
    gpus: Mutex<Option<Gpus>>,
}

impl std::fmt::Debug for SysMonitor {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("SysMonitor")
    }
}

impl Default for SysMonitor {
    fn default() -> Self {
        Self::new()
    }
}

impl SysMonitor {
    /// Creates a monitor and primes the CPU counters.
    pub fn new() -> Self {
        // The first CPU reading is a delta; without an initial sample it is 0.
        let system = System::new().ok().map(|mut system| {
            system.refresh_cpu_usage();
            system
        });
        // A machine without a GPU subsystem is normal, not an error.
        let gpus = Gpus::new_with_refreshed_list().ok();

        Self {
            system: Mutex::new(system),
            gpus: Mutex::new(gpus),
        }
    }
}

impl Monitor for SysMonitor {
    fn sample(&self) -> Result<Metrics, MonitorError> {
        let mut guard = self.system.lock().map_err(|_| MonitorError::Unavailable {
            message: "the metrics lock was poisoned".to_owned(),
        })?;
        let Some(system) = guard.as_mut() else {
            return Err(MonitorError::Unavailable {
                message: "the system metrics backend failed to start".to_owned(),
            });
        };
        system.refresh_cpu_usage();
        system.refresh_memory();

        let mut gpus = self.gpus.lock().map_err(|_| MonitorError::Unavailable {
            message: "the GPU lock was poisoned".to_owned(),
        })?;
        let gpu = gpus
            .as_mut()
            .and_then(|gpus| {
                gpus.refresh(true);
                gpus.first().and_then(|gpu| gpu.usage())
            })
            .map(Gpu::Percent)
            .unwrap_or(Gpu::Unavailable);

        Ok(Metrics {
            cpu_percent: system.global_cpu_usage(),
            memory_used: system.used_memory(),
            memory_total: system.total_memory(),
            gpu,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_return_a_sample_with_a_memory_total() {
        // Arrange
        let monitor = SysMonitor::new();

        // Act
        let metrics = monitor.sample().expect("the machine is readable");

        // Assert
        assert!(metrics.memory_total > 0);
        assert!(metrics.cpu_percent >= 0.0);
    }
}
