//! EYDORA game entrypoint — boots Prototype D (Global Map & Battle Loop) by default.
//! Pass `--prototype-c`, `--prototype-b`, or `--prototype-a` for earlier prototypes.

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--prototype-a") {
        eydora_presentation::run_prototype_a();
    } else if args.iter().any(|a| a == "--prototype-b") {
        eydora_presentation::run_prototype_b();
    } else if args.iter().any(|a| a == "--prototype-c") {
        eydora_presentation::run_prototype_c();
    } else {
        eydora_presentation::run_prototype_d();
    }
}
