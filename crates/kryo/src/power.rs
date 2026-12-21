//! What the PC does when a long job ends. Shared by the app and the setup.

/// How long somebody has to say no.
pub const NOTICE_SECS: u64 = 60;

fn shutdown(args: &[&str]) {
    let mut command = std::process::Command::new("shutdown");
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000); // CREATE_NO_WINDOW
    let _ = command.args(args).spawn();
}

/// Windows counts down by itself, so this holds when the program is closed.
/// `call_off`, or `shutdown /a`, stops it.
pub fn shut_down_soon() {
    shutdown(&["/s", "/t", &NOTICE_SECS.to_string()]);
}

pub fn call_off() {
    shutdown(&["/a"]);
}

/// At once: Windows has no countdown for this one, so the caller keeps it.
pub fn hibernate() {
    shutdown(&["/h"]);
}
