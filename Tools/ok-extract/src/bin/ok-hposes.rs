//! Threads: 8 by default; a large batch may ask for more with OK_THREADS=<n> (at most the hardware threads).
// Writes the original H scene's pose metadata (mode, service kind, anal, experience gates) as JSON:
//   ok-hposes GAME_ROOT OUTPUT.json [LOOK.json]
// LOOK.json: her gaze per state and experience (the original eyeneckbase and EyeNeckFemaleData tables).
fn main() {
    // The machine-wide rule for ok tools (lib.rs MAX_THREADS): without this, rayon sizes its global
    // pool itself and every bare par_iter here takes all of the machine's cores.
    ok_extract::limit_threads();
    let a: Vec<String> = std::env::args().collect();
    if a.len() != 3 && a.len() != 4 {
        eprintln!("usage: ok-hposes GAME_ROOT OUTPUT.json [LOOK.json]");
        std::process::exit(2);
    }
    let json = ok_extract::h_pose_table(std::path::Path::new(&a[1]));
    if let Err(e) = std::fs::write(&a[2], &json) {
        eprintln!("{e}");
        std::process::exit(1)
    }
    println!("{} bytes", json.len());
    if let Some(look) = a.get(3) {
        let json = ok_extract::h_look_table(std::path::Path::new(&a[1]));
        if let Err(e) = std::fs::write(look, &json) {
            eprintln!("{e}");
            std::process::exit(1)
        }
        println!("{} bytes of gaze", json.len());
    }
}
