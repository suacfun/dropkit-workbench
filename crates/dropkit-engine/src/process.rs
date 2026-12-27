//! Supervised local media processes. No shell or inherited standard input.
use crate::{Code, Problem, Result, control::Control};
use std::{
    ffi::OsString,
    io::{self, Read},
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

#[cfg(windows)]
mod job {
    use std::{
        io,
        os::windows::{
            io::{AsRawHandle, FromRawHandle, OwnedHandle},
            process::CommandExt,
        },
        process::{Child, Command},
    };
    use windows_sys::Win32::{
        Foundation::{HANDLE, INVALID_HANDLE_VALUE},
        System::{
            Diagnostics::ToolHelp::*,
            JobObjects::*,
            Threading::{
                CREATE_NO_WINDOW, CREATE_SUSPENDED, OpenThread, ResumeThread, THREAD_SUSPEND_RESUME,
            },
        },
    };
    fn owned(h: HANDLE) -> io::Result<OwnedHandle> {
        if h.is_null() || h == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: all callers transfer sole ownership of fresh kernel handles.
        Ok(unsafe { OwnedHandle::from_raw_handle(h) })
    }
    pub fn prepare(cmd: &mut Command) {
        cmd.creation_flags(CREATE_SUSPENDED | CREATE_NO_WINDOW);
    }
    pub fn attach(child: &Child) -> io::Result<OwnedHandle> {
        // SAFETY: every handle lives through its call, buffers are sized with the matching Win32 types,
        // and only the thread of this just-created suspended child may be resumed.
        unsafe {
            let job = owned(CreateJobObjectW(std::ptr::null(), std::ptr::null()))?;
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags =
                JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_JOB_MEMORY;
            limits.JobMemoryLimit = 2 * 1024 * 1024 * 1024;
            if SetInformationJobObject(
                job.as_raw_handle(),
                JobObjectExtendedLimitInformation,
                (&raw const limits).cast(),
                std::mem::size_of_val(&limits) as u32,
            ) == 0
                || AssignProcessToJobObject(job.as_raw_handle(), child.as_raw_handle()) == 0
            {
                return Err(io::Error::last_os_error());
            }
            let snap = owned(CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0))?;
            let mut item = THREADENTRY32 {
                dwSize: std::mem::size_of::<THREADENTRY32>() as u32,
                ..Default::default()
            };
            let mut valid = Thread32First(snap.as_raw_handle(), &mut item);
            while valid != 0 {
                if item.th32OwnerProcessID == child.id() {
                    let th = owned(OpenThread(THREAD_SUSPEND_RESUME, 0, item.th32ThreadID))?;
                    if ResumeThread(th.as_raw_handle()) == u32::MAX {
                        return Err(io::Error::last_os_error());
                    }
                    return Ok(job);
                }
                item.dwSize = std::mem::size_of_val(&item) as u32;
                valid = Thread32Next(snap.as_raw_handle(), &mut item);
            }
            Err(io::Error::other("no suspended child thread"))
        }
    }
}

const CAP: usize = 2 * 1024 * 1024;
fn reader(
    mut pipe: impl Read + Send + 'static,
    progress: Option<mpsc::SyncSender<f64>>,
) -> thread::JoinHandle<io::Result<Vec<u8>>> {
    thread::spawn(move || {
        let mut buf = [0; 8192];
        let mut result = Vec::new();
        let mut line = Vec::new();
        loop {
            let n = pipe.read(&mut buf)?;
            if n == 0 {
                break;
            }
            if let Some(tx) = &progress {
                for &b in &buf[..n] {
                    if b == b'\n' {
                        if let Ok(s) = std::str::from_utf8(&line)
                            && let Some(t) = progress_time(s)
                        {
                            let _ = tx.try_send(t);
                        }
                        line.clear()
                    } else if line.len() < 256 {
                        line.push(b)
                    }
                }
            } else if result.len() < CAP {
                result.extend_from_slice(&buf[..n.min(CAP - result.len())]);
            }
        }
        Ok(result)
    })
}
pub fn progress_time(line: &str) -> Option<f64> {
    let raw = line
        .trim()
        .strip_prefix("out_time_us=")?
        .parse::<i64>()
        .ok()?;
    Some(raw.max(0) as f64 / 1_000_000.)
}

pub fn run(
    exe: &Path,
    args: &[OsString],
    ctx: &Control,
    timeout: Duration,
    progress: Option<(&str, f64)>,
) -> Result<String> {
    ctx.check()?;
    if !exe.is_absolute() || !exe.is_file() {
        return Err(Problem::new(
            Code::EngineNotFound,
            "local executable missing",
        ));
    }
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .env_remove("FFREPORT")
        .env_remove("AV_LOG_FORCE_COLOR")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(dir) = exe.parent() {
        cmd.current_dir(dir);
    }
    #[cfg(windows)]
    job::prepare(&mut cmd);
    let mut child = cmd.spawn()?;
    #[cfg(windows)]
    let guard = match job::attach(&child) {
        Ok(g) => g,
        Err(e) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Problem::new(
                Code::EngineExecutionFailed,
                format!("containment: {e}"),
            ));
        }
    };
    let (tx, rx) = mpsc::sync_channel(16);
    let out = reader(
        child.stdout.take().expect("piped stdout"),
        progress.map(|_| tx),
    );
    let err = reader(child.stderr.take().expect("piped stderr"), None);
    let started = Instant::now();
    let mut last = started;
    let result = (|| -> Result<_> {
        loop {
            ctx.check()?;
            while let Ok(secs) = rx.try_recv() {
                last = Instant::now();
                if let Some((stage, duration)) = progress {
                    ctx.update(
                        stage,
                        if duration > 0. {
                            Some(secs / duration)
                        } else {
                            None
                        },
                    )?;
                }
            }
            if let Some(status) = child.try_wait()? {
                return Ok(status);
            }
            if started.elapsed() > timeout || last.elapsed() > Duration::from_secs(180) {
                return Err(Problem::new(Code::Timeout, "media process"));
            }
            thread::sleep(Duration::from_millis(35));
        }
    })();
    #[cfg(windows)]
    drop(guard);
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let joined = |h: thread::JoinHandle<io::Result<Vec<u8>>>| {
        h.join()
            .map_err(|_| Problem::new(Code::InternalError, "process reader"))
    };
    let stdout = joined(out);
    let stderr = joined(err);
    let status = result?;
    let errors = stderr??;
    if !status.success() {
        let mut text = String::from_utf8_lossy(&errors).into_owned();
        for arg in args.iter().filter(|a| Path::new(a).is_absolute()) {
            text = text.replace(arg.to_string_lossy().as_ref(), "<file>");
        }
        let code = if text.contains("No space left") {
            Code::DiskFull
        } else if text.contains("Permission denied") {
            Code::PermissionDenied
        } else {
            Code::EngineExecutionFailed
        };
        return Err(Problem::new(
            code,
            format!(
                "exit {status}: {}",
                text.lines().take(4).collect::<Vec<_>>().join(" ")
            ),
        ));
    }
    let output = stdout??;
    if progress.is_none() && output.len() >= CAP {
        return Err(Problem::limit("process metadata"));
    }
    Ok(String::from_utf8_lossy(&output).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_real_progress() {
        assert_eq!(progress_time("out_time_us=1234567\r"), Some(1.234567));
        assert_eq!(progress_time("out_time_us=N/A"), None);
        assert_eq!(progress_time("frame=99"), None)
    }
}

#[cfg(all(test, windows))]
mod job_tests {
    use super::*;
    /// Re-enter only this test as a worker. A deliberately long-lived descendant inherits the job.
    #[test]
    fn child_tree_cancel() {
        let exe = std::env::current_exe().unwrap();
        let test = "process::job_tests::child_tree_cancel";
        let argv = std::env::args().collect::<Vec<_>>();
        if argv.iter().any(|x| x == "dropkit-sleeper") {
            thread::sleep(Duration::from_secs(30));
            return;
        }
        if let Some(tag) = argv.iter().find_map(|x| x.strip_prefix("dropkit-monitor-")) {
            let uuid = uuid::Uuid::parse_str(tag).unwrap();
            let dest = std::env::temp_dir().join(format!("dk-tree-{uuid}"));
            let mut child = Command::new(&exe)
                .args(["--exact", test, "--skip", "dropkit-sleeper"])
                .spawn()
                .unwrap();
            std::fs::File::create_new(&dest)
                .and_then(|mut f| {
                    std::io::Write::write_all(&mut f, child.id().to_string().as_bytes())
                })
                .unwrap();
            child.wait().unwrap();
            return;
        }
        let id = uuid::Uuid::new_v4();
        let dest = std::env::temp_dir().join(format!("dk-tree-{id}"));
        let ctrl = Control::default();
        let token = ctrl.clone();
        let mark = dest.clone();
        let monitor = thread::spawn(move || {
            for _ in 0..150 {
                if mark.exists() {
                    break;
                }
                thread::sleep(Duration::from_millis(20))
            }
            token.cancel()
        });
        let result = run(
            &exe,
            &[
                "--exact".into(),
                test.into(),
                "--skip".into(),
                format!("dropkit-monitor-{id}").into(),
            ],
            &ctrl,
            Duration::from_secs(5),
            None,
        );
        assert!(monitor.join().unwrap());
        assert_eq!(result.unwrap_err().code, Code::Cancelled);
        let pid = std::fs::read_to_string(&dest)
            .unwrap()
            .parse::<u32>()
            .unwrap();
        std::fs::remove_file(dest).unwrap();
        use windows_sys::Win32::{
            Foundation::{CloseHandle, WAIT_OBJECT_0},
            System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
        };
        // SAFETY: this test only requests a synchronization handle for the freshly generated child PID.
        unsafe {
            let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if !h.is_null() {
                let state = WaitForSingleObject(h, 2000);
                CloseHandle(h);
                assert_eq!(state, WAIT_OBJECT_0)
            }
        }
    }
}
