//! plodo: the tray app (the binary; everything is in the library).

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--licenses") {
        // Ignored: a closed pipe is not an error here.
        let _ = std::io::Write::write_all(
            &mut std::io::stdout(),
            plodo_app::THIRD_PARTY_LICENSES.as_bytes(),
        );
        return;
    }
    plodo_app::run();
}
