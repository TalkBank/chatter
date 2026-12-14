//! Owned PTY sessions; input stays open until the child completes.

use rustix::fs::{Mode, OFlags, open};
use rustix::io::{FdFlags, fcntl_setfd};
use rustix::process::{ioctl_tiocsctty, setsid};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{LocalModes, Winsize, tcgetattr, tcsetwinsize};
use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, ExitStatus};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

/// An admitted terminal pair, including the original line-discipline flags.
pub struct Pty {
    pub master: File,
    pub slave: File,
    pub original_flags: LocalModes,
}

impl Pty {
    /// Open a terminal pair whose descriptors are close-on-exec, so a child a
    /// concurrent test spawns never inherits them. An inherited copy of the
    /// master or slave keeps the terminal open after this test's child exits:
    /// its reader then never sees end of file, and the test waits out its
    /// deadline. (`openpty(3)`, used before 2026-12-09, opens both ends
    /// inheritable.)
    ///
    /// The slave is opened with `O_CLOEXEC`. The master comes from `posix_openpt`, which takes `O_CLOEXEC` only on some
    /// systems (not Darwin), so the flag is set right after; a `fork` on
    /// another thread inside that one-call window can still copy the master
    /// (the same gap std's own `pipe` has on Darwin, see `closed_stdout`).
    pub fn open() -> Self {
        let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).expect("posix_openpt");
        fcntl_setfd(&master, FdFlags::CLOEXEC).expect("master close-on-exec");
        grantpt(&master).expect("grantpt");
        unlockpt(&master).expect("unlockpt");
        let name = ptsname(&master, Vec::new()).expect("ptsname");
        let slave = File::from(
            open(
                name.as_c_str(),
                OFlags::RDWR | OFlags::NOCTTY | OFlags::CLOEXEC,
                Mode::empty(),
            )
            .expect("open the slave terminal"),
        );
        tcsetwinsize(
            &slave,
            Winsize {
                ws_row: 24,
                ws_col: 100,
                ws_xpixel: 0,
                ws_ypixel: 0,
            },
        )
        .expect("window size");
        let master = File::from(master);
        let original_flags = terminal_flags(&slave);
        assert_eq!(
            terminal_flags(&master),
            original_flags,
            "both ends observe the same terminal"
        );
        Self {
            master,
            slave,
            original_flags,
        }
    }

    // Reason: `pre_exec` is std's only hook between fork and exec, and it is unsafe.
    #[allow(unsafe_code)]
    pub fn launch(
        self,
        mut command: std::process::Command,
        output: TerminalOutput,
    ) -> RunningTerminal {
        command
            .stdin(self.slave.try_clone().unwrap())
            .stderr(self.slave.try_clone().unwrap());
        match output {
            TerminalOutput::Terminal => {
                command.stdout(self.slave.try_clone().unwrap());
            }
            TerminalOutput::Closed => {
                super::closed_stdout::attach(&mut command);
            }
        }
        // SAFETY: only async-signal-safe system calls run between fork and exec
        // (`setsid`, then the `TIOCSCTTY` ioctl on descriptor 0), and nothing is
        // allocated. The child has its own session and stdin is already the
        // slave terminal.
        unsafe {
            command.pre_exec(|| {
                setsid()?;
                ioctl_tiocsctty(std::os::fd::BorrowedFd::borrow_raw(0))?;
                Ok(())
            });
        }
        let child = command.spawn().unwrap();
        let mut reader = self.master.try_clone().unwrap();
        let (sender, output) = channel();
        std::thread::spawn(move || {
            let mut buffer = [0; 4096];
            loop {
                match reader.read(&mut buffer) {
                    Ok(0) | Err(_) => break,
                    Ok(count) => {
                        if sender.send(buffer[..count].to_vec()).is_err() {
                            break;
                        }
                    }
                }
            }
        });
        RunningTerminal {
            child,
            pty: self,
            output,
        }
    }
}

/// The line-discipline flags the CLI must restore: canonical input, echo
/// and signal keys.
pub fn terminal_flags(file: &File) -> LocalModes {
    tcgetattr(file).expect("tcgetattr").local_modes
        & (LocalModes::ICANON | LocalModes::ECHO | LocalModes::ISIG)
}

pub enum TerminalOutput {
    Terminal,
    Closed,
}

/// Own the child and its PTY together so failed assertions cannot leave a live UI.
pub struct RunningTerminal {
    child: Child,
    pub pty: Pty,
    output: Receiver<Vec<u8>>,
}

impl RunningTerminal {
    /// Supply input only after the child has presented its prompt.
    pub fn answer_after(mut self, prompt: &[u8], answer: &[u8]) -> Self {
        self.wait_for(prompt);
        self.pty.master.write_all(answer).unwrap();
        self
    }

    pub fn wait_for(&self, marker: &[u8]) {
        let deadline = Instant::now() + Duration::from_secs(20);
        let mut seen = Vec::new();
        loop {
            seen.extend(
                self.output
                    .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                    .unwrap_or_else(|error| {
                        panic!(
                            "waiting for {marker:?}: {error}; {}",
                            String::from_utf8_lossy(&seen)
                        )
                    }),
            );
            if seen.windows(marker.len()).any(|window| window == marker) {
                return;
            }
        }
    }

    pub fn wait(&mut self) -> ExitStatus {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            assert!(Instant::now() < deadline, "TUI did not return");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    pub fn assert_restored(&self) {
        // Darwin revokes the slave descriptor when its controlling session
        // ends. The retained master observes the same terminal without reopening
        // (and potentially reinitializing) the slave.
        assert_eq!(terminal_flags(&self.pty.master), self.pty.original_flags);
    }
}

impl Drop for RunningTerminal {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
