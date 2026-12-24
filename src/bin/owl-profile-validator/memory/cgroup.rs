//! The memory limit of this process's Linux control groups (v1 or v2).

use std::{
    io,
    path::{Path, PathBuf},
};

/// Version 1 writes "no limit" as a page-rounded `i64::MAX`.
const V1_UNLIMITED: u64 = 1 << 62;

/// Where the kernel describes this process's control groups.
#[derive(Debug)]
pub struct ControlGroup {
    membership: PathBuf,
    mount: PathBuf,
}

impl ControlGroup {
    pub fn of_this_process() -> Self {
        Self {
            membership: "/proc/self/cgroup".into(),
            mount: "/sys/fs/cgroup".into(),
        }
    }

    /// The lowest limit of the group and the groups it is nested in.
    pub async fn limit(&self) -> io::Result<Option<u64>> {
        let Some(text) = Self::read(&self.membership).await? else {
            return Ok(None);
        };
        let mut least: Option<u64> = None;
        for file in text.lines().flat_map(|line| self.limit_files(line)) {
            let limit = Self::read(&file).await?.and_then(|text| Self::parse(&text));
            least = match (least, limit) {
                (Some(one), Some(other)) => Some(one.min(other)),
                (one, other) => one.or(other),
            };
        }
        Ok(least)
    }

    /// The limit files of one `id:controllers:path` line, from the root
    /// group down to the process's own.
    fn limit_files(&self, line: &str) -> Vec<PathBuf> {
        let mut parts = line.splitn(3, ':');
        let (Some(id), Some(controllers), Some(path)) = (parts.next(), parts.next(), parts.next())
        else {
            return Vec::new();
        };
        let (mut directory, file) = if id == "0" && controllers.is_empty() {
            (self.mount.clone(), "memory.max")
        } else if controllers.split(',').any(|name| name == "memory") {
            (self.mount.join("memory"), "memory.limit_in_bytes")
        } else {
            return Vec::new();
        };
        // bounded: one entry per level of the group's path.
        let mut files = vec![directory.join(file)];
        for part in path.split('/').filter(|part| !matches!(*part, "" | "..")) {
            directory.push(part);
            files.push(directory.join(file));
        }
        files
    }

    fn parse(text: &str) -> Option<u64> {
        text.trim()
            .parse()
            .ok()
            .filter(|&limit| limit < V1_UNLIMITED)
    }

    async fn read(path: &Path) -> io::Result<Option<String>> {
        match tokio::fs::read_to_string(path).await {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ControlGroup;

    #[tokio::test]
    async fn the_lowest_limit_of_nested_groups_counts() {
        let root = tempfile::tempdir().unwrap();
        let group = ControlGroup {
            membership: root.path().join("membership"),
            mount: root.path().join("mount"),
        };
        assert_eq!(group.limit().await.unwrap(), None);
        let write = |path: std::path::PathBuf, text: &'static str| async move {
            tokio::fs::create_dir_all(path.parent().unwrap())
                .await
                .unwrap();
            tokio::fs::write(path, text).await.unwrap();
        };
        write(group.membership.clone(), "0::/outer/inner\n").await;
        write(group.mount.join("outer/memory.max"), "2147483648\n").await;
        write(group.mount.join("outer/inner/memory.max"), "max\n").await;
        assert_eq!(group.limit().await.unwrap(), Some(2 << 30));
        write(group.membership.clone(), "5:cpu,memory:/\n").await;
        write(
            group.mount.join("memory/memory.limit_in_bytes"),
            "9223372036854771712",
        )
        .await;
        assert_eq!(group.limit().await.unwrap(), None);
    }
}
