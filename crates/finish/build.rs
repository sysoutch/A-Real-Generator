fn main() {
    println!("cargo:rerun-if-changed=native");
    cc::Build::new()
        .cpp(true)
        .std("c++14")
        .warnings(false)
        .opt_level(3)
        .file("native/xatlas.cpp")
        .file("native/unwrap_shim.cpp")
        .compile("finish_native");
}
