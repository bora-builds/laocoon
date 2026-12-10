// Freezing a program with "cgroups".
//
// A cgroup is a group of programs that Linux can control together. We make one
// that is permanently frozen. Moving a program into it stops it dead, and only
// root can move it out again.
//
// Why not just pause it with `kill -STOP`? Because a stealer could have a
// second program that wakes it straight back up.

use std::fs;
use std::io;

const ALL_GROUPS: &str = "/sys/fs/cgroup";
const JAIL: &str = "/sys/fs/cgroup/laocoon";

/// Creates the frozen group.
pub fn prepare() -> io::Result<()> {
    if let Err(e) = fs::create_dir(JAIL) {
        if e.kind() != io::ErrorKind::AlreadyExists {
            return Err(e);
        }
    }
    fs::write(format!("{JAIL}/cgroup.freeze"), "1")
}

/// Freezes a program. Returns the group it came from, so we can put it back.
pub fn freeze(pid: i32) -> io::Result<String> {
    let info = fs::read_to_string(format!("/proc/{pid}/cgroup"))?;
    let came_from = info
        .lines()
        .find_map(|line| line.strip_prefix("0::"))
        .unwrap_or("/")
        .to_string();
    fs::write(format!("{JAIL}/cgroup.procs"), pid.to_string())?;
    Ok(came_from)
}

/// Lets a program carry on.
pub fn thaw(pid: i32, came_from: &str) {
    let back = format!("{ALL_GROUPS}{came_from}/cgroup.procs");
    if fs::write(back, pid.to_string()).is_err() {
        // Its old group is gone, so put it in the top one.
        fs::write(format!("{ALL_GROUPS}/cgroup.procs"), pid.to_string()).ok();
    }
}

pub fn kill(pid: i32) {
    unsafe { libc::kill(pid, libc::SIGKILL) };
}

pub fn release_all() -> usize {
    let list = fs::read_to_string(format!("{JAIL}/cgroup.procs")).unwrap_or_default();
    let mut count = 0;
    for pid in list.lines().filter_map(|line| line.parse::<i32>().ok()) {
        thaw(pid, "");
        count += 1;
    }
    count
}

pub fn remove() {
    fs::remove_dir(JAIL).ok();
}
