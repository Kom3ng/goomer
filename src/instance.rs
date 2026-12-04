use anyhow::{Context, Result};
use std::env;
use std::fs;
use std::io::{ErrorKind, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Outcome of attempting to acquire the single-instance control socket.
#[derive(Debug)]
pub enum AcquireResult {
    /// This process is now the primary running instance.
    Primary(SingleInstance),
    /// An existing instance was already running and has been signaled to exit.
    SignaledExisting,
}

/// Unix domain socket guard ensuring only one goomer instance runs at a time.
#[derive(Debug)]
pub struct SingleInstance {
    listener: UnixListener,
    path: PathBuf,
}

impl SingleInstance {
    /// Returns the default per-user control socket path (`$XDG_RUNTIME_DIR/goomer.sock`).
    pub fn socket_path() -> PathBuf {
        if let Some(dir) = env::var_os("XDG_RUNTIME_DIR")
            && !dir.is_empty()
        {
            return PathBuf::from(dir).join("goomer.sock");
        }
        env::temp_dir().join("goomer.sock")
    }

    /// Acquires the default single-instance socket or signals the active instance to quit.
    pub fn acquire() -> Result<AcquireResult> {
        Self::acquire_at(Self::socket_path())
    }

    /// Acquires the single-instance socket at `path` or signals the active instance to quit.
    pub fn acquire_at(path: PathBuf) -> Result<AcquireResult> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = fs::create_dir_all(parent);
        }

        match UnixListener::bind(&path) {
            Ok(listener) => Self::finish_bind(listener, path),
            Err(err) if err.kind() == ErrorKind::AddrInUse => {
                if try_signal_existing(&path) {
                    return Ok(AcquireResult::SignaledExisting);
                }
                // Stale socket left behind by an unclean exit; remove and rebind.
                let _ = fs::remove_file(&path);
                let listener = UnixListener::bind(&path).with_context(|| {
                    format!("failed to bind single-instance socket `{}`", path.display())
                })?;
                Self::finish_bind(listener, path)
            }
            Err(err) => Err(err).with_context(|| {
                format!("failed to bind single-instance socket `{}`", path.display())
            }),
        }
    }

    fn finish_bind(listener: UnixListener, path: PathBuf) -> Result<AcquireResult> {
        listener
            .set_nonblocking(true)
            .context("failed to set single-instance socket non-blocking")?;
        Ok(AcquireResult::Primary(Self { listener, path }))
    }

    /// Exposes the underlying listener file descriptor for `poll()`.
    pub fn as_fd(&self) -> BorrowedFd<'_> {
        self.listener.as_fd()
    }

    /// Returns true if another instance connected to request toggle-quit.
    pub fn poll_quit_requested(&self) -> bool {
        let mut quit = false;
        loop {
            match self.listener.accept() {
                Ok((_stream, _addr)) => {
                    quit = true;
                }
                Err(err) if err.kind() == ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }
        quit
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn try_signal_existing(path: &Path) -> bool {
    match UnixStream::connect(path) {
        Ok(mut stream) => {
            let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
            let _ = stream.write_all(b"quit\n");
            let _ = stream.flush();
            true
        }
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn second_acquire_signals_primary_and_drop_cleans_socket() {
        let dir = TempDir::new().unwrap();
        let sock = dir.path().join("goomer.sock");

        let primary = match SingleInstance::acquire_at(sock.clone()).unwrap() {
            AcquireResult::Primary(inst) => inst,
            AcquireResult::SignaledExisting => panic!("first acquire should be primary"),
        };
        assert!(!primary.poll_quit_requested());

        match SingleInstance::acquire_at(sock.clone()).unwrap() {
            AcquireResult::SignaledExisting => {}
            AcquireResult::Primary(_) => panic!("second acquire should signal existing"),
        }
        assert!(primary.poll_quit_requested());
        assert!(!primary.poll_quit_requested());

        drop(primary);
        assert!(!sock.exists());

        match SingleInstance::acquire_at(sock).unwrap() {
            AcquireResult::Primary(_) => {}
            AcquireResult::SignaledExisting => panic!("acquire after drop should be primary"),
        }
    }

    #[test]
    fn stale_socket_file_is_recovered() {
        let dir = TempDir::new().unwrap();
        let sock = dir.path().join("stale.sock");
        {
            let _temp_listener = UnixListener::bind(&sock).unwrap();
        }
        assert!(sock.exists());

        match SingleInstance::acquire_at(sock).unwrap() {
            AcquireResult::Primary(_) => {}
            AcquireResult::SignaledExisting => panic!("stale socket should be replaced"),
        }
    }
}
