//! Binario del desktop OxiPad: tutta l'applicazione vive nella libreria
//! `oxi_desktop` (testabile con `cargo test -p oxi-desktop --lib`).

fn main() -> iced::Result {
    oxi_desktop::run()
}
