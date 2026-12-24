fn main() {
    if let Err(e) = onedin::ui::run() {
        eprintln!("onedin: {e}");
        std::process::exit(1);
    }
}
