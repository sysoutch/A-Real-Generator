//! Stands in for every engine program in the tests. Which one is clear from the arguments;
//! FAKE_MODE makes it fail in the ways the real ones do.

use std::io::Write;
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let after = |name: &str| args.iter().position(|a| a == name).map(|i| args[i + 1].clone());
    let copy = |from: &str, to: &str| std::fs::copy(std::env::var(from).unwrap(), to).unwrap();
    // Plays the app: runs an engine that hangs, until the test kills it.
    if args.first().is_some_and(|a| a == "app") {
        let mut engine = std::process::Command::new(std::env::current_exe().unwrap());
        engine.args(["--prompt", "HANG", "--output", "x.png"]);
        let _ = core3d::process::run(&mut engine, "it", "app.log".as_ref(), &Default::default(), |_| {});
        return;
    }
    // The prompt decides, so tests running side by side do not disturb each other.
    let mode = after("--prompt").unwrap_or_default();

    if let Some(output) = after("--output") {
        eprint!("  |####| 86/386 -   2.39GB/s\r");
        for step in 1..=8 {
            eprint!("  |==> | {step}/8 -   1.45it/s\r");
            std::io::stderr().flush().unwrap();
        }
        if mode.contains("HANG") {
            std::fs::write("pid", std::process::id().to_string()).unwrap();
            std::thread::sleep(Duration::from_secs(60));
        }
        if mode.contains("CRASH") {
            eprintln!("something odd happened");
            std::process::exit(3);
        }
        if mode.contains("MEMORY") {
            eprintln!("ggml_backend_cuda_buffer_type_alloc_buffer: failed to allocate 8 MiB");
            std::process::exit(1);
        }
        copy("FAKE_PICTURE", &output);
    } else if let Some(mesh) = after("--out-mesh") {
        println!("  stage 10  step 6/12");
        assert!(std::path::Path::new("object.png").exists());
        std::fs::write(mesh, "raw").unwrap();
        if let Some(grid) = after("--save-grid") {
            std::fs::write(grid, "raw").unwrap();
        }
    } else if args[0].ends_with(".t2mesh") {
        assert!(std::path::Path::new(&args[0]).exists());
        copy("FAKE_GLB", &args[1]);
        println!("Report {{ triangles: 12, charts: 6, texture_width: 256 }}");
    } else {
        std::fs::copy(&args[1], &args[2]).unwrap();
    }
}
