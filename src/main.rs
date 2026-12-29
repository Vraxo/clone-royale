#[cfg(feature = "app")]
fn main() {
    riverhold::battle::run();
}

#[cfg(not(feature = "app"))]
fn main() {
    eprintln!("Riverhold's window needs the `app` feature (enabled by default).");
    std::process::exit(1);
}
