//! EYDORA game entrypoint — boots Prototype C (Squad Command + Personal Combat) by default.
//! Pass `--prototype-b` for Personal Combat duel or `--prototype-a` for Performance Benchmark.

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--prototype-a") {
        eydora_presentation::run_prototype_a();
    } else if args.iter().any(|a| a == "--prototype-b") {
        eydora_presentation::run_prototype_b();
    } else {
        eydora_presentation::run_prototype_c();
    }
}
