//! Per-user GPU job lock.
//!
//! Only one GPU job may allocate solver buffers at a time. The lock is an
//! advisory file lock taken before the wgpu adapter or device is requested, so
//! a second process fails fast (or waits with `--wait`) instead of creating a
//! second device and doubling memory pressure.
//!
//! The lock file is never deleted: unlinking a held lock lets a later process
//! create a new inode and lock it while the first holder still runs.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// Why a GPU lock could not be acquired.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockError {
    /// Another live job holds the lock.
    Busy {
        holder_pid: Option<u32>,
        path: PathBuf,
    },
    /// Opening or manipulating the lock file failed.
    Io(String),
}

impl std::fmt::Display for LockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LockError::Busy { holder_pid, path } => match holder_pid {
                Some(pid) => write!(
                    f,
                    "GPU busy: held by PID {pid} (lock {}); wait with --wait or retry later",
                    path.display()
                ),
                None => write!(
                    f,
                    "GPU busy: held by another process (lock {}); wait with --wait or retry later",
                    path.display()
                ),
            },
            LockError::Io(msg) => write!(f, "GPU lock error: {msg}"),
        }
    }
}

/// Exclusive GPU lock held for the lifetime of the returned value.
#[derive(Debug)]
pub struct GpuLock {
    file: File,
    path: PathBuf,
}

impl GpuLock {
    /// Default lock path, shared by all users of this account:
    /// `$XDG_STATE_HOME/ak-vortex/gpu.lock` when set, else
    /// `$HOME/.local/state/ak-vortex/gpu.lock`, else the temp directory.
    pub fn default_path() -> PathBuf {
        if let Ok(dir) = std::env::var("XDG_STATE_HOME") {
            if !dir.trim().is_empty() {
                return PathBuf::from(dir).join("ak-vortex").join("gpu.lock");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            if !home.trim().is_empty() {
                return PathBuf::from(home)
                    .join(".local")
                    .join("state")
                    .join("ak-vortex")
                    .join("gpu.lock");
            }
        }
        std::env::temp_dir().join("ak-vortex").join("gpu.lock")
    }

    fn open(path: &Path) -> Result<File, LockError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| {
                LockError::Io(format!("failed to create {}: {e}", parent.display()))
            })?;
        }
        OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)
            .map_err(|e| LockError::Io(format!("failed to open {}: {e}", path.display())))
    }

    fn record_pid(file: &mut File) -> Result<(), LockError> {
        let pid = std::process::id();
        file.set_len(0)
            .map_err(|e| LockError::Io(format!("failed to truncate lock file: {e}")))?;
        file.seek(SeekFrom::Start(0))
            .map_err(|e| LockError::Io(format!("failed to seek lock file: {e}")))?;
        writeln!(file, "{pid}")
            .map_err(|e| LockError::Io(format!("failed to write lock pid: {e}")))?;
        file.flush()
            .map_err(|e| LockError::Io(format!("failed to flush lock pid: {e}")))?;
        Ok(())
    }

    /// Acquire the lock if free, otherwise return `LockError::Busy` naming the
    /// holder PID when it can be read.
    pub fn try_acquire(path: &Path) -> Result<Self, LockError> {
        let mut file = Self::open(path)?;
        match file.try_lock() {
            Ok(()) => {
                Self::record_pid(&mut file)?;
                Ok(Self {
                    file,
                    path: path.to_path_buf(),
                })
            }
            Err(std::fs::TryLockError::WouldBlock) => Err(LockError::Busy {
                holder_pid: read_holder_pid(path),
                path: path.to_path_buf(),
            }),
            Err(std::fs::TryLockError::Error(e)) => Err(LockError::Io(format!(
                "failed to lock {}: {e}",
                path.display()
            ))),
        }
    }

    /// Block until the lock is free, then acquire it.
    pub fn acquire_wait(path: &Path) -> Result<Self, LockError> {
        let mut file = Self::open(path)?;
        // Poll instead of a blocking flock so a lock holder that dies, or a
        // cancelled waiter, cannot wedge the call forever.
        loop {
            match file.try_lock() {
                Ok(()) => {
                    Self::record_pid(&mut file)?;
                    return Ok(Self {
                        file,
                        path: path.to_path_buf(),
                    });
                }
                Err(std::fs::TryLockError::WouldBlock) => {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                Err(std::fs::TryLockError::Error(e)) => {
                    return Err(LockError::Io(format!(
                        "failed to lock {}: {e}",
                        path.display()
                    )));
                }
            }
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// PID recorded inside the lock file.
    pub fn holder_pid(&self) -> Option<u32> {
        read_holder_pid(&self.path)
    }

    /// Release the lock explicitly. Dropping the value also releases it.
    pub fn release(self) {
        let _ = self.file.unlock();
    }
}

fn read_holder_pid(path: &Path) -> Option<u32> {
    let mut text = String::new();
    for _ in 0..3 {
        text.clear();
        let mut file = File::open(path).ok()?;
        file.read_to_string(&mut text).ok()?;
        if let Ok(pid) = text.trim().parse::<u32>() {
            return Some(pid);
        }
        // Holder may be between lock and writing its PID.
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_lock_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "ak-vortex-lock-test-{}-{}/gpu.lock",
            std::process::id(),
            tag
        ))
    }

    #[test]
    fn second_acquire_reports_holder_pid() {
        let path = temp_lock_path("busy");
        let first = GpuLock::try_acquire(&path).expect("first acquire");
        assert_eq!(first.holder_pid(), Some(std::process::id()));
        match GpuLock::try_acquire(&path) {
            Err(LockError::Busy { holder_pid, .. }) => {
                assert_eq!(holder_pid, Some(std::process::id()));
            }
            other => panic!("expected Busy, got {other:?}"),
        }
        first.release();
        let again = GpuLock::try_acquire(&path).expect("acquire after release");
        again.release();
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }
}
