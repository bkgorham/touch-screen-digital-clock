fn main() {
    embuild::espidf::sysenv::output();
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("build time must be after the Unix epoch")
        .as_secs();
    println!("cargo:rustc-env=CLOCK_BUILD_UNIX={seconds}");
}
