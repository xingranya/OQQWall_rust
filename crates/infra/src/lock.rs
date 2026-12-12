use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::{InfraError, InfraResult};

const LOCK_FILE_NAME: &str = "oqqwall.lock";

/// 数据目录单实例独占文件锁，防止多个服务进程并发写入同一 journal 与 snapshot。
pub struct InstanceLock {
    _file: File,
    path: PathBuf,
}

impl InstanceLock {
    /// 获取 `<data_dir>/oqqwall.lock` 的非阻塞独占锁，并将当前进程 PID 写入锁文件。
    pub fn acquire(data_dir: impl AsRef<Path>) -> InfraResult<Self> {
        let dir = data_dir.as_ref();
        fs::create_dir_all(dir)?;
        let path = dir.join(LOCK_FILE_NAME);
        let mut file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(&path)?;

        match file.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                let holder = read_lock_holder(&mut file);
                let holder_hint = holder
                    .map(|pid| format!("（当前占用 PID={}）", pid))
                    .unwrap_or_default();
                return Err(InfraError::InvalidData(format!(
                    "数据目录 '{}' 已被另一个 OQQWall 实例占用{}，锁文件: {}",
                    dir.display(),
                    holder_hint,
                    path.display()
                )));
            }
            Err(TryLockError::Error(err)) => return Err(InfraError::Io(err)),
        }

        // 写入当前 PID 供排障参考，不因写 PID 失败而丢失已获取的文件锁。
        let _ = file.set_len(0);
        let _ = file.seek(SeekFrom::Start(0));
        let _ = writeln!(file, "{}", std::process::id());
        let _ = file.sync_all();

        Ok(Self { _file: file, path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

fn read_lock_holder(file: &mut File) -> Option<String> {
    let _ = file.seek(SeekFrom::Start(0));
    let mut raw = String::new();
    file.read_to_string(&mut raw).ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

#[cfg(test)]
mod tests {
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    #[test]
    fn acquire_blocks_second_instance_until_released() {
        let dir = temp_lock_dir("single-instance");
        let first = InstanceLock::acquire(&dir).expect("first lock should succeed");
        assert!(first.path().exists());

        let second = InstanceLock::acquire(&dir);
        let err = second
            .err()
            .expect("second lock must fail while first holds lock");
        assert!(err.to_string().contains(&std::process::id().to_string()));

        drop(first);

        let third = InstanceLock::acquire(&dir).expect("lock should succeed after drop");
        drop(third);
        fs::remove_dir_all(dir).ok();
    }

    fn temp_lock_dir(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "oqqwall-lock-{}-{}-{}",
            name,
            std::process::id(),
            nanos
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }
}
