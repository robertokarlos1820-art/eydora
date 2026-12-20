//! EYDORA game entrypoint — boots Prototype B (Personal Combat) by default.
//! Pass `--prototype-a` to launch the Prototype A performance benchmark.

fn main() {
    let run_proto_a = std::env::args().any(|arg| arg == "--prototype-a");
    if run_proto_a {
        eydora_presentation::run_prototype_a();
    } else {
        eydora_presentation::run_prototype_b();
    }
}
