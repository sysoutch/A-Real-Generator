//! Runs one of the engine programs: follows its output, keeps a log, and can stop it at once.

use anyhow::{Context, Result};
use std::collections::VecDeque;
use std::fmt;
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::Duration;

/// How often a silent engine is checked for having been cancelled.
const CANCEL_CHECK: Duration = Duration::from_millis(100);
/// Lines of the log shown when an engine fails.
const TAIL: usize = 12;

#[derive(Debug)]
pub struct Cancelled;

impl fmt::Display for Cancelled {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "cancelled")
    }
}
impl std::error::Error for Cancelled {}

#[derive(Debug)]
pub struct EngineFailed {
    pub what: String,
    pub tail: Vec<String>,
    pub out_of_memory: bool,
}

impl fmt::Display for EngineFailed {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} stopped working", self.what)
    }
}
impl std::error::Error for EngineFailed {}

/// Set once to stop everything a job is doing.
#[derive(Default)]
pub struct Stop(AtomicBool);

impl Stop {
    pub fn now(&self) {
        self.0.store(true, Relaxed);
    }
    pub fn check(&self) -> Result<()> {
        if self.0.load(Relaxed) {
            return Err(Cancelled.into());
        }
        Ok(())
    }
}

/// Starts an engine tied to the app: the system ends it when the app ends, even if the app crashes.
/// Without this, an engine left behind would go on filling the graphics card.
#[cfg(windows)]
fn spawn_tied(command: &mut Command) -> std::io::Result<Child> {
    use std::os::windows::{io::AsRawHandle, process::CommandExt};
    use std::sync::OnceLock;
    use windows_sys::Win32::Foundation::HANDLE;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    };
    /// Keeps a console window from flashing up.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    static GROUP: OnceLock<usize> = OnceLock::new();
    let group = *GROUP.get_or_init(|| unsafe {
        let group = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let size = size_of_val(&limits) as u32;
        SetInformationJobObject(group, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size);
        group as usize // never closed: Windows does that when the app ends
    });
    let child = command.creation_flags(CREATE_NO_WINDOW).spawn()?;
    // Should it fail, the engine still works and is still stopped on a normal exit.
    unsafe { AssignProcessToJobObject(group as HANDLE, child.as_raw_handle()) };
    Ok(child)
}

/// Linux ties it to the thread that starts it. `run` stays on that thread until the engine has ended.
#[cfg(target_os = "linux")]
fn spawn_tied(command: &mut Command) -> std::io::Result<Child> {
    use std::os::unix::process::CommandExt;
    let app = std::process::id();
    // Only calls that are allowed between fork and exec.
    unsafe {
        command.pre_exec(move || {
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            // The app may have ended just before the line above.
            if libc::getppid() as u32 != app {
                return Err(std::io::ErrorKind::Interrupted.into());
            }
            Ok(())
        });
    }
    command.spawn()
}

/// Stops the program when dropped, so no path out of here leaves it running.
struct Running(Child);

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// `what` names the program for people. `on_line` gets every line, and every redrawn progress bar.
pub fn run(command: &mut Command, what: &str, log: &Path, stop: &Stop, mut on_line: impl FnMut(&str)) -> Result<()> {
    stop.check()?;
    let mut log = File::create(log).with_context(|| format!("cannot write {}", log.display()))?;
    let mut child = Running(
        spawn_tied(command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()))
            .with_context(|| format!("cannot start {}", command.get_program().to_string_lossy()))?,
    );
    let (send, lines) = channel();
    let output = child.0.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>);
    let errors = child.0.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>);
    for pipe in [output, errors].into_iter().flatten() {
        let send = send.clone();
        std::thread::spawn(move || split_lines(pipe, |line| send.send(line).is_ok()));
    }
    drop(send);

    let mut tail = VecDeque::new();
    let mut out_of_memory = false;
    loop {
        stop.check()?;
        match lines.recv_timeout(CANCEL_CHECK) {
            Ok(line) => {
                let _ = writeln!(log, "{line}");
                out_of_memory |= tells_out_of_memory(&line);
                on_line(&line);
                tail.push_back(line);
                if tail.len() > TAIL {
                    tail.pop_front();
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    let status = child.0.wait()?;
    if status.success() {
        return Ok(());
    }
    let _ = writeln!(log, "ended with {status}");
    Err(EngineFailed { what: what.into(), tail: tail.into(), out_of_memory }.into())
}

fn tells_out_of_memory(line: &str) -> bool {
    let line = line.to_lowercase();
    // Memory for faster copying ("pinned") may run short without harm; the engine carries on without it.
    !line.contains("pinned") && ["out of memory", "failed to allocate", "cudamalloc failed"].iter().any(|t| line.contains(t))
}

/// Progress bars redraw their line with a carriage return, so that ends a line too.
fn split_lines(mut pipe: impl Read, mut each: impl FnMut(String) -> bool) {
    let mut waiting = vec![];
    let mut buffer = [0; 4096];
    while let Ok(count @ 1..) = pipe.read(&mut buffer) {
        waiting.extend(&buffer[..count]);
        while let Some(end) = waiting.iter().position(|b| [b'\r', b'\n'].contains(b)) {
            let line: Vec<u8> = waiting.drain(..=end).collect();
            let line = String::from_utf8_lossy(&line).trim().to_string();
            if !line.is_empty() && !each(line) {
                return;
            }
        }
    }
    let rest = String::from_utf8_lossy(&waiting).trim().to_string();
    if !rest.is_empty() {
        each(rest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_engines_words_for_a_full_graphics_card() {
        let full = "ggml_backend_cuda_buffer_type_alloc_buffer: allocating 3000.00 MiB on device 0: cudaMalloc failed: out of memory";
        assert!(tells_out_of_memory(full));
        assert!(!tells_out_of_memory("ggml_cuda_host_malloc: failed to allocate 8.00 MiB of pinned memory: out of memory"));
    }

    #[test]
    fn a_redrawn_progress_bar_is_one_line_per_drawing() {
        let mut lines = vec![];
        split_lines("one\r two\r\n\nthree".as_bytes(), |line| {
            lines.push(line);
            true
        });
        assert_eq!(lines, ["one", "two", "three"]);
    }
}
