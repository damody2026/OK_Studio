//! Stamps the build: `OK_RULES_BUILD` = `git describe` of the checkout (`-dirty` when it has changes) plus a hash of
//! the crate's own sources, so a log line can tell two builds apart even when both come from the same dirty tree.
//! The `status` rule returns it and the game logs it when it opens the DLL (A/B runs prove which rules they ran).
use std::path::{Path, PathBuf};
use std::process::Command;

fn fnv(hash: &mut u64, bytes: &[u8]) {
    for b in bytes {
        *hash ^= *b as u64;
        *hash = hash.wrapping_mul(0x100000001b3);
    }
}

fn files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() { files(&p, out) } else { out.push(p) }
    }
}

fn git(dir: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git").current_dir(dir).args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

fn main() {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let mut list = Vec::new();
    files(&dir.join("src"), &mut list);
    list.push(dir.join("Cargo.toml"));
    list.sort();
    let mut hash = 0xcbf29ce484222325u64;
    for p in &list {
        fnv(&mut hash, p.strip_prefix(&dir).unwrap_or(p).to_string_lossy().replace('\\', "/").as_bytes());
        // Line endings normalised: the same sources checked out with CRLF or LF give the same stamp.
        if let Ok(bytes) = std::fs::read(p) {
            fnv(&mut hash, &bytes.into_iter().filter(|b| *b != b'\r').collect::<Vec<u8>>());
        }
    }
    let describe = git(&dir, &["describe", "--always", "--dirty", "--abbrev=9"]).unwrap_or_else(|| "nogit".into());
    println!("cargo:rustc-env=OK_RULES_BUILD={describe} src {hash:016x}");
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=build.rs");
    // A commit or checkout changes the describe; the index is left out (every `git add` anywhere would rebuild).
    if let Some(git_dir) = git(&dir, &["rev-parse", "--absolute-git-dir"]) {
        println!("cargo:rerun-if-changed={git_dir}/HEAD");
        println!("cargo:rerun-if-changed={git_dir}/logs/HEAD");
    }
}
