#[cfg(feature = "app")]
fn main() {
    cloneroyale::battle::run();
}

#[cfg(not(feature = "app"))]
fn main() {
    eprintln!("CloneRoyale's window needs the `app` feature (enabled by default).");
    std::process::exit(1);
}
