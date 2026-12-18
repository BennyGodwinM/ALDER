fn main() {
    println!(
        "cargo:rustc-env=ALDER_TARGET={}",
        std::env::var("TARGET").expect("cargo sets TARGET")
    );
}
