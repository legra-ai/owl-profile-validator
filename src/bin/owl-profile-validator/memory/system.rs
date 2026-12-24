//! The memory this process may use.

use std::io;

/// Physical memory, or the control group's limit when that is lower.
#[derive(Debug, Clone, Copy)]
pub struct SystemMemory(u64);

impl SystemMemory {
    pub fn bytes(self) -> u64 {
        self.0
    }

    /// Read `/proc/meminfo` and the limits of this process's control groups.
    #[cfg(target_os = "linux")]
    pub async fn detect() -> io::Result<Self> {
        let text = tokio::fs::read_to_string("/proc/meminfo").await?;
        let physical = Self::physical(&text)
            .ok_or_else(|| io::Error::other("/proc/meminfo states no MemTotal"))?;
        let limit = super::cgroup::ControlGroup::of_this_process()
            .limit()
            .await?;
        Ok(Self(limit.map_or(physical, |limit| limit.min(physical))))
    }

    #[cfg(target_os = "linux")]
    fn physical(meminfo: &str) -> Option<u64> {
        let line = meminfo
            .lines()
            .find_map(|line| line.strip_prefix("MemTotal:"))?;
        let kibibytes: u64 = line.trim().strip_suffix("kB")?.trim().parse().ok()?;
        Some(kibibytes * 1024)
    }

    /// Ask the operating system for its physical memory.
    #[cfg(not(target_os = "linux"))]
    #[expect(clippy::unused_async, reason = "reading the limits on Linux awaits")]
    pub async fn detect() -> io::Result<Self> {
        let mut system = sysinfo::System::new().map_err(io::Error::other)?;
        system.refresh_memory();
        match system.total_memory() {
            0 => Err(io::Error::other("the system reports none")),
            bytes => Ok(Self(bytes)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SystemMemory;

    #[tokio::test]
    async fn this_machine_has_memory() {
        assert!(SystemMemory::detect().await.unwrap().bytes() > 64 << 20);
    }
}
