//! How much memory this PC has. One answer for the app and the `permafrost` program.

/// What the system says about its memory, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Memory {
    pub total: u64,
    /// What can still be handed out.
    pub free: u64,
}

/// `None` where the system does not say.
#[cfg(windows)]
pub fn read() -> Option<Memory> {
    #[repr(C)]
    #[derive(Default)]
    struct Status {
        length: u32,
        load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page_file: u64,
        avail_page_file: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended_virtual: u64,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(status: *mut Status) -> i32;
    }
    let mut status = Status {
        length: std::mem::size_of::<Status>() as u32,
        ..Default::default()
    };
    // SAFETY: `Status` is MEMORYSTATUSEX, with its length filled in as the call requires.
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) } != 0;
    // An allocation fails on the page file number, and the PC crawls on the other one.
    ok.then(|| Memory {
        total: status.total_phys,
        free: status.avail_phys.min(status.avail_page_file),
    })
}

#[cfg(not(windows))]
pub fn read() -> Option<Memory> {
    from_meminfo(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

/// Linux's own list. `MemAvailable` counts what it would give back from its caches.
#[cfg(any(not(windows), test))]
fn from_meminfo(text: &str) -> Option<Memory> {
    let row = |name: &str| {
        let line = text
            .lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix(':'))?;
        line.split_whitespace()
            .next()?
            .parse::<u64>()
            .ok()?
            .checked_mul(1024)
    };
    Some(Memory {
        total: row("MemTotal")?,
        free: row("MemAvailable")?,
    })
}

/// The free memory now, for `Options::free_memory`. Unknown reads as plenty.
pub fn free() -> u64 {
    read().map_or(u64::MAX, |m| m.free)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_pc_answers() {
        let memory = read().expect("a PC that says how much memory it has");
        assert!(memory.total > 1 << 28 && memory.free > 0, "{memory:?}");
    }

    #[test]
    fn linux_says_it_in_kilobytes() {
        let text = "MemTotal:       16314420 kB\nMemFree:          812340 kB\nMemAvailable:    9311044 kB\n";
        assert_eq!(
            from_meminfo(text),
            Some(Memory {
                total: 16_314_420 << 10,
                free: 9_311_044 << 10
            })
        );
        assert_eq!(from_meminfo("MemTotal: 1 kB\n"), None);
    }
}
