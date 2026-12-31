//! Work scheduling policy for long-running freeze and thaw operations.
//!
//! Deliberately does not change the process priority. Windows process priority is
//! process-wide, so raising it also affects the Tauri UI and can make the app and
//! desktop less responsive while compression saturates the CPU. Memory use is
//! governed by the memory budget and MemoryGate instead.

/// Keeps the application and operating system responsive during background work.
pub struct WorkPriority;

impl WorkPriority {
    /// Enter the work scope without changing the process-wide scheduling policy.
    pub fn enter() -> Self {
        Self
    }
}
