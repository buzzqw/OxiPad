//! Dialogo Cifra/Decifra testo: algoritmo, password, opzioni legacy.
//!
//! Spostato dalla radice e da `app/` senza riscritture (A-04 fase 2).

use crate::*;
use iced::widget::column;

/// Messaggi del dialogo; la radice li porta in `Msg::Crypto`.
#[derive(Debug, Clone)]
pub(crate) enum Edit {
    Open(bool),
    Close,
    Algorithm(usize),
    Password(String),
    ToggleShow,
    ToggleLegacy,
    Shift(String),
    Submit,
}

#[derive(Debug, Clone)]
pub(crate) struct CryptoDialog {
    pub(crate) decrypt: bool,
    pub(crate) algorithm: usize,
    pub(crate) password: String,
    pub(crate) show: bool,
    pub(crate) legacy: bool,
    pub(crate) shift: String,
}

impl CryptoDialog {
    pub(crate) fn new(decrypt: bool, algorithm: usize) -> Self {
        Self {
            decrypt,
            algorithm,
            password: String::new(),
            show: false,
            legacy: false,
            shift: "13".to_string(),
        }
    }

    pub(crate) fn algorithms(&self) -> Vec<&'static str> {
        let mut out = vec![
            "AES-256-GCM",
            "ChaCha20-Poly1305",
            "AES-256-CBC-HMAC-SHA512",
        ];
        if self.decrypt && self.legacy {
            // Ordine di `_set_algorithms` di upstream.
            out.extend([
                "Legacy AES-256-GCM",
                "Legacy ChaCha20-Poly1305",
                "Legacy AES-256-CBC",
                "Legacy AES-128-CBC",
                "Legacy 3DES-CBC",
                "Legacy DES-CBC",
                "Legacy XOR",
                "Legacy Caesar cipher",
            ]);
        }
        out
    }

    pub(crate) fn caesar(&self) -> bool {
        self.algorithms().get(self.algorithm) == Some(&"Legacy Caesar cipher")
    }
}

/// Applica cifratura o decifratura al testo selezionato (o all'intero
/// documento, come il plugin Encrypt dell'upstream). Gli algoritmi
/// moderni e i formati legacy autenticati, XOR e Cesare passano da
/// [`oxi_crypto`], compatibile byte per byte con l'originale.
pub(crate) fn submit_crypto(state: &mut State) -> Task<Msg> {
    use oxi_crypto::Algorithm;
    let Some(dialog) = state.crypto.take() else {
        return Task::none();
    };
    state.set_editor_keyboard(true);
    let Some(editor) = state.active_editor_mut() else {
        state.status = "Nessun documento attivo".to_string();
        return Task::none();
    };
    let selected = editor.selected_text().to_string();
    let (text, whole) = if selected.is_empty() {
        (editor.text().to_string(), true)
    } else {
        (selected, false)
    };
    if text.is_empty() {
        state.status = "Cifra/Decifra: nessun testo".to_string();
        return Task::none();
    }
    let algorithms = dialog.algorithms();
    let Some(algorithm) = algorithms.get(dialog.algorithm).copied() else {
        state.status = "Cifra/Decifra: algoritmo non valido".to_string();
        return Task::none();
    };
    let caesar = dialog.caesar();
    if !caesar && dialog.password.is_empty() {
        state.info = Some((
            if dialog.decrypt { "Decifra" } else { "Cifra" }.to_string(),
            "Password richiesta".to_string(),
        ));
        return Task::none();
    }
    let result: Result<String, String> = if dialog.decrypt {
        match algorithm {
            "AES-256-GCM" => oxi_crypto::decrypt(Algorithm::AesGcm, &text, &dialog.password)
                .map_err(|error| error.to_string()),
            "ChaCha20-Poly1305" => {
                oxi_crypto::decrypt(Algorithm::ChaCha20, &text, &dialog.password)
                    .map_err(|error| error.to_string())
            }
            "AES-256-CBC-HMAC-SHA512" => {
                oxi_crypto::decrypt(Algorithm::AesCbcHmacSha512, &text, &dialog.password)
                    .map_err(|error| error.to_string())
            }
            "Legacy AES-256-GCM" => {
                oxi_crypto::legacy_decrypt(Algorithm::AesGcm, &text, &dialog.password)
                    .map_err(|error| error.to_string())
            }
            "Legacy ChaCha20-Poly1305" => {
                oxi_crypto::legacy_decrypt(Algorithm::ChaCha20, &text, &dialog.password)
                    .map_err(|error| error.to_string())
            }
            "Legacy AES-256-CBC" | "Legacy AES-128-CBC" | "Legacy 3DES-CBC" | "Legacy DES-CBC" => {
                let format = match algorithm {
                    "Legacy AES-256-CBC" => oxi_crypto::LegacyCbc::Aes256,
                    "Legacy AES-128-CBC" => oxi_crypto::LegacyCbc::Aes128,
                    "Legacy 3DES-CBC" => oxi_crypto::LegacyCbc::TripleDes,
                    _ => oxi_crypto::LegacyCbc::Des,
                };
                oxi_crypto::legacy_cbc_decrypt(format, &text, &dialog.password)
                    .map_err(|error| error.to_string())
            }
            "Legacy XOR" => {
                oxi_crypto::xor_decrypt(&text, &dialog.password).map_err(|error| error.to_string())
            }
            "Legacy Caesar cipher" => {
                let shift = dialog
                    .shift
                    .trim()
                    .parse::<i32>()
                    .unwrap_or(13)
                    .clamp(1, 25);
                Ok(oxi_crypto::caesar_decrypt(&text, shift))
            }
            other => Err(format!("algoritmo non supportato: {other}")),
        }
    } else {
        match algorithm {
            "AES-256-GCM" => Ok(oxi_crypto::encrypt(
                Algorithm::AesGcm,
                &text,
                &dialog.password,
            )),
            "ChaCha20-Poly1305" => Ok(oxi_crypto::encrypt(
                Algorithm::ChaCha20,
                &text,
                &dialog.password,
            )),
            "AES-256-CBC-HMAC-SHA512" => Ok(oxi_crypto::encrypt(
                Algorithm::AesCbcHmacSha512,
                &text,
                &dialog.password,
            )),
            other => Err(format!("algoritmo non supportato: {other}")),
        }
    };
    match result {
        Ok(output) => {
            if whole && let Some(editor) = state.active_editor_mut() {
                let length = editor.buffer().len_bytes();
                editor.set_selection(Selection {
                    anchor: oxi_editor::ByteOffset(0),
                    head: oxi_editor::ByteOffset(length),
                });
            }
            match state.replace_active_selection(&output) {
                Ok(()) => {
                    state.status = if dialog.decrypt {
                        format!("Testo decifrato con {algorithm}")
                    } else {
                        format!("Testo cifrato con {algorithm}")
                    };
                }
                Err(error) => state.status = format!("Cifra/Decifra non applicato: {error}"),
            }
        }
        Err(error) => {
            state.info = Some((
                if dialog.decrypt { "Decifra" } else { "Cifra" }.to_string(),
                error,
            ));
        }
    }
    Task::none()
}

pub(crate) fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Open(decrypt) => {
            let algorithm = match state.settings.encrypt_algorithm() {
                "chacha20" => 1,
                "cbc-hmac" => 2,
                _ => 0,
            };
            state.crypto = Some(CryptoDialog::new(decrypt, algorithm));
            state.info = None;
            state.chooser = None;
            state.set_editor_keyboard(false);
            return operation::focus(CRYPTO_PASSWORD_INPUT);
        }
        Edit::Close => {
            state.crypto = None;
            state.set_editor_keyboard(true);
        }
        Edit::Algorithm(index) => {
            if let Some(algorithm) = ["aes-gcm", "chacha20", "cbc-hmac"].get(index) {
                state.set_encrypt_algorithm(algorithm);
            }
            if let Some(dialog) = &mut state.crypto {
                dialog.algorithm = index;
            }
        }
        Edit::Password(value) => {
            if let Some(dialog) = &mut state.crypto {
                dialog.password = value;
            }
        }
        Edit::ToggleShow => {
            if let Some(dialog) = &mut state.crypto {
                dialog.show = !dialog.show;
            }
        }
        Edit::ToggleLegacy => {
            if let Some(dialog) = &mut state.crypto {
                dialog.legacy = !dialog.legacy;
                let count = dialog.algorithms().len();
                dialog.algorithm = dialog.algorithm.min(count.saturating_sub(1));
            }
        }
        Edit::Shift(value) => {
            if let Some(dialog) = &mut state.crypto {
                dialog.shift = value.chars().filter(char::is_ascii_digit).collect();
            }
        }
        Edit::Submit => return submit_crypto(state),
    }
    Task::none()
}

/// Dialogo «Cifra/Decifra»: algoritmo, password (con mostra/nascondi),
/// formati legacy in decifratura e shift Cesare.
pub(crate) fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(dialog) = &state.crypto else {
        return Space::new().into();
    };
    let algorithms = dialog.algorithms();
    let mut choices = column![].spacing(2);
    for (index, algorithm) in algorithms.iter().enumerate() {
        let label = format!(
            "{} {algorithm}",
            if index == dialog.algorithm {
                "●"
            } else {
                "○"
            }
        );
        choices = choices.push(dynamic_button(
            c,
            &label,
            Msg::Crypto(Edit::Algorithm(index)),
        ));
    }
    let field = text_input("Password / chiave di cifratura", &dialog.password)
        .style(qt_line_edit_style(c))
        .id(CRYPTO_PASSWORD_INPUT)
        .secure(!dialog.show)
        .on_input(|value| Msg::Crypto(Edit::Password(value)))
        .on_submit(Msg::Crypto(Edit::Submit))
        .padding(Padding::from([6.0, 10.0]));
    let mut body = column![
        row![
            text(if dialog.decrypt {
                "Decifra testo"
            } else {
                "Cifra testo"
            })
            .size(14)
            .color(c.text)
            .width(Length::Fill),
            setting_button("✕", Msg::Crypto(Edit::Close)),
        ]
        .align_y(iced::alignment::Vertical::Center)
        .spacing(8),
        settings_divider(c),
        text("Algoritmo").size(12).color(c.text_dim),
        choices,
        row![
            field,
            setting_button(
                if dialog.show { "Nascondi" } else { "Mostra" },
                Msg::Crypto(Edit::ToggleShow)
            ),
        ]
        .spacing(6)
        .align_y(iced::alignment::Vertical::Center),
    ]
    .spacing(8);
    if dialog.decrypt {
        body = body.push(setting_button(
            if dialog.legacy {
                "☑ Formati legacy"
            } else {
                "☐ Formati legacy"
            },
            Msg::Crypto(Edit::ToggleLegacy),
        ));
    }
    if dialog.caesar() {
        body = body.push(
            text_input("Shift Cesare (1-25)", &dialog.shift)
                .style(qt_line_edit_style(c))
                .on_input(|value| Msg::Crypto(Edit::Shift(value)))
                .padding(Padding::from([6.0, 10.0])),
        );
    }
    body = body.push(
        row![
            Space::new().width(Length::Fill),
            settings_button(c, "Annulla", Msg::Crypto(Edit::Close)),
            settings_button(c, "OK", Msg::Crypto(Edit::Submit)),
        ]
        .spacing(8),
    );
    let panel = container(body)
        .width(Length::Fixed(520.0))
        .padding(Padding::from(16))
        .style(move |_| overlay_style(c, dark));
    modal_layer(panel.into(), dark, Msg::Crypto(Edit::Close))
}
