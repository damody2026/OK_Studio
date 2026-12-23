//! Whose game a process is. The checkouts on one machine run the same exe with the same lane names (the test scripts'
//! defaults) and can have the same ports, so neither says whose it is: on 2026-12-23 a `reader_stop {lane: "liveface"}` sent
//! from C: ended F:'s reader twice. A game of the editor names its project on the command line; a packaged one is the exe
//! inside its own folder.
use anyhow::{Result, bail};
use std::path::Path;

pub struct Process {
    pub pid: u32,
    pub exe: String,
    pub command: String,
}

/// Every game process of the machine (UnrealEditor, OpenKoikatsu).
pub fn processes() -> Result<Vec<Process>> {
    let script = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-CimInstance Win32_Process | Where-Object { $_.Name -like 'UnrealEditor*' -or $_.Name -like 'OpenKoikatsu*' } | ForEach-Object { [string]$_.ProcessId + \"`t\" + $_.ExecutablePath + \"`t\" + $_.CommandLine }";
    Ok(crate::reader::powershell(script)?
        .lines()
        .filter_map(|l| {
            let mut f = l.trim_end_matches('\r').splitn(3, '\t');
            Some(Process { pid: f.next()?.trim().parse().ok()?, exe: f.next()?.into(), command: f.next().unwrap_or("").into() })
        })
        .collect())
}

/// The arguments of a command line, the quotes taken off.
fn arguments(command: &str) -> Vec<String> {
    let (mut all, mut one, mut quoted) = (Vec::new(), String::new(), false);
    for c in command.chars() {
        match c {
            '"' => quoted = !quoted,
            c if c.is_whitespace() && !quoted => {
                if !one.is_empty() { all.push(std::mem::take(&mut one)); }
            }
            c => one.push(c),
        }
    }
    if !one.is_empty() { all.push(one); }
    all
}

/// A path as it is compared: one kind of slash, no case, no slash at the end.
fn plain(path: &str) -> String {
    path.trim_start_matches(r"\\?\").replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// The ways a folder can be written: as it is given, and where a junction leads.
fn spellings(root: &Path) -> Vec<String> {
    let mut all = vec![plain(&root.to_string_lossy())];
    if let Ok(real) = root.canonicalize() { all.push(plain(&real.to_string_lossy())); }
    all
}

/// Whether the process is a game of the tree at `root`: the project it was started with is `root`'s. A packaged game is given
/// none, or one relative to its exe: then its exe lies inside `root`.
pub fn belongs(root: &Path, process: &Process) -> bool {
    let roots = spellings(root);
    let project = arguments(&process.command).into_iter().skip(1).map(|a| {
        let a = plain(&a);
        a.strip_prefix("-project=").map(str::to_owned).unwrap_or(a)
    }).find(|a| a.ends_with(".uproject") && a.get(1..3) == Some(":/"));
    match project {
        Some(project) => project.rsplit_once('/').is_some_and(|(folder, _)| roots.iter().any(|r| r == folder)),
        None => {
            let exe = plain(&process.exe);
            roots.iter().any(|r| !r.is_empty() && exe.strip_prefix(r.as_str()).is_some_and(|rest| rest.starts_with('/')))
        }
    }
}

/// Which of the machine's games a stop names: those of this tree with that pid or lane, and beside them the ones another tree
/// has under the same lane, which are only told of. A pid that is not a game of this tree is refused.
pub fn named(root: &Path, all: &[Process], pid: Option<u32>, lane: Option<&str>) -> Result<(Vec<u32>, Vec<u32>)> {
    let (mut ours, mut others) = (Vec::new(), Vec::new());
    if let Some(pid) = pid {
        let Some(process) = all.iter().find(|p| p.pid == pid) else { bail!("pid {pid} is not a running game process (UnrealEditor / OpenKoikatsu)") };
        if !belongs(root, process) {
            bail!("pid {pid} is not a game of {}, so it is not stopped (a package's: OK_ROOT=<its folder>): {}", root.display(), process.command.chars().take(200).collect::<String>());
        }
        ours.push(pid);
    }
    if let Some(lane) = lane {
        let marker = format!("-OKLane={lane}");
        for process in all.iter().filter(|p| arguments(&p.command).contains(&marker)) {
            if belongs(root, process) { ours.push(process.pid) } else { others.push(process.pid) }
        }
    }
    ours.sort_unstable();
    ours.dedup();
    Ok((ours, others))
}

/// The same question about one pid; a process that is gone, or no game, is nobody's.
pub fn ours(root: &Path, pid: u32) -> bool {
    processes().is_ok_and(|all| all.iter().any(|p| p.pid == pid && belongs(root, p)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn editor(pid: u32, tree: &str, lane: &str) -> Process {
        Process { pid, exe: r"D:\PhysX\UE5.8\Engine\Binaries\Win64\UnrealEditor.exe".into(),
            command: format!("D:/PhysX/UE5.8/Engine/Binaries/Win64/UnrealEditor.exe {tree}/OpenKoikatsu.uproject /Engine/Maps/Templates/Template_Default -game -OKLane={lane}") }
    }

    #[test]
    fn a_lane_two_trees_have_stops_only_this_trees_reader() {
        let all = [editor(10, "C:/portable/OpenKoikatsu", "liveface"), editor(20, "F:/OpenKoikatsu", "liveface"),
            editor(30, "F:/OpenKoikatsu", "looks"), editor(40, "F:/OpenKoikatsu", "liveface2")];
        let (c, f) = (Path::new(r"C:\portable\OpenKoikatsu"), Path::new("f:/openkoikatsu/"));
        assert_eq!(named(c, &all, None, Some("liveface")).unwrap(), (vec![10], vec![20]));
        assert_eq!(named(f, &all, None, Some("liveface")).unwrap(), (vec![20], vec![10]));
        assert_eq!(named(c, &all, None, Some("looks")).unwrap(), (vec![], vec![30]));
    }

    #[test]
    fn a_pid_of_another_tree_is_refused() {
        let all = [editor(10, "C:/portable/OpenKoikatsu", "a"), editor(20, "F:/OpenKoikatsu", "a")];
        let c = Path::new("C:/portable/OpenKoikatsu");
        assert_eq!(named(c, &all, Some(10), None).unwrap().0, [10]);
        assert!(named(c, &all, Some(20), None).is_err());
        assert!(named(c, &all, Some(20), Some("a")).is_err());
        assert!(named(c, &all, Some(99), None).is_err());
        assert_eq!(named(c, &all, None, None).unwrap(), (vec![], vec![]));
    }

    #[test]
    fn a_tree_is_told_by_its_project_or_its_packaged_exe() {
        let process = |exe: &str, command: &str| Process { pid: 1, exe: exe.into(), command: command.into() };
        let c = Path::new("C:/portable/OpenKoikatsu");
        // Names that only begin the same.
        assert!(!belongs(c, &editor(1, "C:/portable/OpenKoikatsu2", "a")));
        // Quoted, with a space, and given as -project=.
        let spaced = process(r"D:\UE\UnrealEditor.exe", "\"D:\\UE\\UnrealEditor.exe\" -project=\"D:\\My Trees\\OK\\OpenKoikatsu.uproject\" -game");
        assert!(belongs(Path::new("D:/My Trees/OK"), &spaced));
        assert!(!belongs(c, &spaced));
        // A package: its project is relative to its exe, or not named.
        let exe = r"D:\Packages\Reader\OpenKoikatsu\Binaries\Win64\OpenKoikatsu.exe";
        for command in ["OpenKoikatsu.exe -OKLane=a", r"OpenKoikatsu.exe ..\..\..\OpenKoikatsu\OpenKoikatsu.uproject -OKLane=a"] {
            assert!(belongs(Path::new("D:/Packages/Reader"), &process(exe, command)));
            assert!(!belongs(Path::new("D:/Packages/Read"), &process(exe, command)));
            assert!(!belongs(c, &process(exe, command)));
        }
        // The engine inside a tree does not make another tree's editor this one's.
        assert!(!belongs(Path::new("D:/PhysX"), &editor(1, "F:/OpenKoikatsu", "a")));
    }
}
