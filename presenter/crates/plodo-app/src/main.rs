//! plodo: the tray app (the binary; everything is in the library).

// Windows: a tray app has no console window. Debug builds keep it for the output; redirected output (`--licenses > f`)
// works in both.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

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
