//! Pila dei dialoghi modali (A-03). Ogni dialogo resta nel suo campo
//! dello `State`; qui c'è l'elenco unico: quali sono aperti, in che
//! ordine sono stati aperti, come si disegnano e come li chiude Esc.
//! I `match` sono esaustivi: un dialogo nuovo che non dice come si
//! chiude o si disegna non compila.

use crate::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Modal {
    Sort,
    Prompt,
    Crypto,
    Help,
    Info,
    Settings,
    Chooser,
    ColorPicker,
    RegexTester,
    CsvAsk,
    FtpProfile,
    RestDialog,
    BibEditor,
    DbDialog,
    AiSettings,
    WebSearchSettings,
    PluginManager,
    Sessions,
    NumberConverter,
    Lorem,
    TextConverter,
    ColumnStats,
    Compare,
    Keybinding,
    Ai,
    LanguageTool,
    Formatter,
    ThemeEditor,
    Profiles,
    TableEditor,
    GitCommit,
    GitConflict,
    BuildAi,
    GitCredentials,
    GitDiscard,
    GitConfirm,
    CustomizeToolbar,
    SpreadsheetSave,
    OdtSave,
    WindowClose,
    ConfirmReplace,
    ConfirmClose,
    ConfirmReload,
    SpellReview,
    ColumnDialog,
    BarDialog,
    Print,
    History,
    Recovery,
    ExternalChange,
    Arcade,
}

impl Modal {
    /// Ordine di disegno di dialoghi aperti nello stesso messaggio.
    pub(crate) const ALL: [Modal; 51] = [
        Modal::Sort,
        Modal::Prompt,
        Modal::Crypto,
        Modal::Help,
        Modal::Info,
        Modal::Settings,
        Modal::Chooser,
        Modal::ColorPicker,
        Modal::RegexTester,
        Modal::CsvAsk,
        Modal::FtpProfile,
        Modal::RestDialog,
        Modal::BibEditor,
        Modal::DbDialog,
        Modal::AiSettings,
        Modal::WebSearchSettings,
        Modal::PluginManager,
        Modal::Sessions,
        Modal::NumberConverter,
        Modal::Lorem,
        Modal::TextConverter,
        Modal::ColumnStats,
        Modal::Compare,
        Modal::Keybinding,
        Modal::Ai,
        Modal::LanguageTool,
        Modal::Formatter,
        Modal::ThemeEditor,
        Modal::Profiles,
        Modal::TableEditor,
        Modal::GitCommit,
        Modal::GitConflict,
        Modal::BuildAi,
        Modal::GitCredentials,
        Modal::GitDiscard,
        Modal::GitConfirm,
        Modal::CustomizeToolbar,
        Modal::SpreadsheetSave,
        Modal::OdtSave,
        Modal::WindowClose,
        Modal::ConfirmReplace,
        Modal::ConfirmClose,
        Modal::ConfirmReload,
        Modal::SpellReview,
        Modal::ColumnDialog,
        Modal::BarDialog,
        Modal::Print,
        Modal::History,
        Modal::Recovery,
        Modal::ExternalChange,
        Modal::Arcade,
    ];
}

impl State {
    pub(crate) fn modal_is_open(&self, modal: Modal) -> bool {
        match modal {
            Modal::Sort => self.sort_dialog,
            Modal::Arcade => self.arcade_open,
            Modal::Prompt => self.prompt.is_some() || self.bib_wizard.is_some(),
            Modal::Crypto => self.crypto.is_some(),
            Modal::Help => self.help.is_some(),
            Modal::Info => self.info.is_some(),
            Modal::Settings => self.settings_open,
            Modal::Chooser => self.chooser.is_some(),
            Modal::ColorPicker => self.color_picker.is_some(),
            Modal::RegexTester => self.regex_tester.is_some(),
            Modal::CsvAsk => self.csv_ask.is_some(),
            Modal::FtpProfile => self.ftp_profile.is_some(),
            Modal::RestDialog => self.rest.dialog.is_some(),
            Modal::BibEditor => self.bib_editor.is_some(),
            Modal::DbDialog => self.db_dialog.is_some(),
            Modal::AiSettings => self.ai_settings.is_some(),
            Modal::WebSearchSettings => self.web_search_settings.is_some(),
            Modal::PluginManager => self.plugin_manager.is_some(),
            Modal::Sessions => self.sessions_dialog.is_some(),
            Modal::ExternalChange => self.external_change.is_some(),
            Modal::NumberConverter => self.number_converter.is_some(),
            Modal::Lorem => self.lorem.is_some(),
            Modal::TextConverter => self.text_converter.is_some(),
            Modal::ColumnStats => self.column_stats.is_some(),
            Modal::Compare => self.compare.is_some(),
            Modal::Keybinding => self.keybinding.is_some(),
            Modal::Ai => self.ai_open,
            Modal::LanguageTool => self.lt_open,
            Modal::Formatter => self.fmt_open,
            Modal::ThemeEditor => self.th_editor_open,
            Modal::Profiles => self.profiles_ui.is_some(),
            Modal::TableEditor => self.table_dialog.is_some(),
            Modal::GitCommit => self.git_commit.is_some(),
            Modal::GitConflict => self.git_conflict.is_some(),
            Modal::BuildAi => self.build_ai.is_some(),
            Modal::GitCredentials => self.git_credentials.is_some(),
            Modal::GitDiscard => self.git_discard.is_some(),
            Modal::GitConfirm => self.git_panel.confirm.is_some(),
            Modal::CustomizeToolbar => self.toolbar_dialog.is_some(),
            Modal::SpreadsheetSave => self.pending_spreadsheet_save.is_some(),
            Modal::OdtSave => self.pending_odt_save.is_some(),
            Modal::WindowClose => self.pending_quit || self.pending_window_close.is_some(),
            Modal::ConfirmReplace => self.confirm_replace,
            Modal::ConfirmClose => self.confirm_close.is_some(),
            Modal::ConfirmReload => self.confirm_reload,
            Modal::Recovery => self.recovery_offer.is_some(),
            Modal::SpellReview => self.spell_review.is_some(),
            Modal::ColumnDialog => self.column_dialog.is_some(),
            Modal::BarDialog => self.bar_dialog.is_some(),
            Modal::Print => self.print.is_some(),
            Modal::History => self.history.is_some(),
        }
    }

    /// Dialoghi aperti, dal più vecchio al più recente: quelli registrati
    /// in `modal_order` e ancora aperti, poi gli altri aperti senza che
    /// `update` li abbia visti (azioni chiamate direttamente).
    pub(crate) fn open_modals(&self) -> Vec<Modal> {
        let mut open: Vec<Modal> = self
            .modal_order
            .iter()
            .copied()
            .filter(|modal| self.modal_is_open(*modal))
            .collect();
        for modal in Modal::ALL {
            if self.modal_is_open(modal) && !open.contains(&modal) {
                open.push(modal);
            }
        }
        open
    }

    /// Il dialogo in cima: riceve Esc e i tasti.
    pub(crate) fn top_modal(&self) -> Option<Modal> {
        self.open_modals().last().copied()
    }

    /// Dopo ogni messaggio: toglie i chiusi, accoda gli aperti adesso.
    pub(crate) fn sync_modals(&mut self) {
        self.modal_order = self.open_modals();
    }

    /// Chiude un dialogo come il suo «Annulla» (Esc, ADR 0020).
    pub(crate) fn close_modal(&mut self, modal: Modal) -> Task<Msg> {
        match modal {
            // Il primo Esc mette in pausa, il secondo torna al testo.
            Modal::Arcade => {
                if arcade::escape(self) {
                    return Task::none();
                }
                arcade::close(self);
            }
            Modal::Sort => {
                self.sort_dialog = false;
                self.set_editor_keyboard(true);
            }
            Modal::Prompt => {
                if matches!(
                    self.prompt.as_ref().map(|prompt| prompt.kind),
                    Some(PromptKind::UpdateInstall)
                ) {
                    self.pending_update = None;
                    self.status = "Aggiornamento annullato".to_string();
                }
                if let Some(tag) = self.update_installed.clone().filter(|_| {
                    matches!(
                        self.prompt.as_ref().map(|prompt| prompt.kind),
                        Some(PromptKind::UpdateRestart)
                    )
                }) {
                    self.status = format!("OxiPad {tag} installato: parte al prossimo avvio");
                }
                self.prompt = None;
                self.bib_wizard = None;
                self.set_editor_keyboard(true);
            }
            Modal::Crypto => {
                self.crypto = None;
                self.set_editor_keyboard(true);
            }
            Modal::Help => {
                self.help = None;
                self.set_editor_keyboard(true);
            }
            Modal::Info => {
                self.info = None;
                self.set_editor_keyboard(true);
            }
            Modal::Settings => {
                cancel_preferences(self);
            }
            Modal::Chooser => {
                self.chooser = None;
                self.set_editor_keyboard(true);
            }
            Modal::ColorPicker => {
                self.color_picker = None;
                self.set_editor_keyboard(true);
            }
            Modal::RegexTester => {
                self.regex_tester = None;
                self.set_editor_keyboard(true);
            }
            Modal::CsvAsk => {
                self.csv_ask = None;
                self.set_editor_keyboard(true);
            }
            Modal::FtpProfile => {
                self.ftp_profile = None;
                self.set_editor_keyboard(true);
            }
            Modal::RestDialog => {
                return rest_panel::update(self, rest_panel::Edit::Close);
            }
            Modal::BibEditor => {
                let answer = if self
                    .bib_editor
                    .as_ref()
                    .is_some_and(|bib| bib.confirm_close)
                {
                    bib_editor::Edit::CloseAnswer(2)
                } else {
                    bib_editor::Edit::Close
                };
                return bib_editor::update(self, answer);
            }
            Modal::DbDialog => {
                self.db_dialog = None;
                self.set_editor_keyboard(true);
            }
            Modal::AiSettings => {
                self.ai_settings = None;
                self.set_editor_keyboard(true);
            }
            Modal::WebSearchSettings => {
                self.web_search_settings = None;
                self.set_editor_keyboard(true);
            }
            Modal::PluginManager => {
                self.plugin_manager = None;
                self.set_editor_keyboard(true);
            }
            Modal::Sessions => {
                self.sessions_dialog = None;
                self.set_editor_keyboard(true);
            }
            Modal::ExternalChange => {
                // Esc = mantieni la versione in memoria (come il pulsante
                // omonimo): il prompt non si ripresenta per lo stesso stamp.
                if let Some((tab, stamp, len)) = self.external_change.take() {
                    self.follow_mtimes.insert(tab, (stamp, len));
                    self.external_notices.remove(&tab);
                }
                self.set_editor_keyboard(true);
            }
            Modal::NumberConverter => {
                self.number_converter = None;
                self.set_editor_keyboard(true);
            }
            Modal::Lorem => {
                self.lorem = None;
                self.set_editor_keyboard(true);
            }
            Modal::TextConverter => {
                self.text_converter = None;
                self.set_editor_keyboard(true);
            }
            Modal::ColumnStats => {
                self.column_stats = None;
                self.set_editor_keyboard(true);
            }
            Modal::Compare => {
                self.compare = None;
                self.set_editor_keyboard(true);
            }
            Modal::Keybinding => {
                if let Some(keybinding) = self.keybinding.take() {
                    keybinding.restore(&mut self.settings);
                }
                self.set_editor_keyboard(true);
            }
            Modal::Ai => {
                self.ai_open = false;
                self.set_editor_keyboard(true);
            }
            Modal::LanguageTool => {
                self.lt_open = false;
                self.set_editor_keyboard(true);
            }
            Modal::Formatter => {
                self.fmt_open = false;
                self.set_editor_keyboard(true);
            }
            Modal::ThemeEditor => {
                self.th_editor_open = false;
                self.set_editor_keyboard(true);
            }
            Modal::Profiles => {
                self.profiles_ui = None;
                self.set_editor_keyboard(true);
            }
            Modal::TableEditor => {
                self.table_dialog = None;
                self.set_editor_keyboard(true);
            }
            Modal::GitCommit => {
                self.git_commit = None;
                self.set_editor_keyboard(true);
            }
            Modal::GitConflict => {
                self.git_conflict = None;
                self.set_editor_keyboard(true);
            }
            Modal::BuildAi => {
                self.build_ai = None;
                self.set_editor_keyboard(true);
            }
            Modal::GitCredentials => {
                self.git_credentials = None;
                self.set_editor_keyboard(true);
            }
            Modal::GitDiscard => {
                self.git_discard = None;
                self.set_editor_keyboard(true);
            }
            Modal::GitConfirm => {
                self.git_panel.confirm = None;
                self.set_editor_keyboard(true);
            }
            Modal::CustomizeToolbar => {
                self.toolbar_dialog = None;
                self.set_editor_keyboard(true);
            }
            Modal::SpreadsheetSave => {
                self.pending_spreadsheet_save = None;
                self.set_editor_keyboard(true);
            }
            Modal::OdtSave => {
                self.pending_odt_save = None;
                self.set_editor_keyboard(true);
            }
            Modal::WindowClose => {
                self.pending_window_close = None;
                self.pending_quit = false;
            }
            Modal::ConfirmReplace => {
                self.confirm_replace = false;
            }
            Modal::ConfirmClose => {
                // Chiudere il modale con Esc deve risolvere la conferma
                // nel modello (Cancel): azzerare solo il campo desktop
                // lascerebbe il pending aperto e il modello ignorerebbe
                // ogni comando successivo (tab «bloccata»).
                if let Some(tab) = self.confirm_close.take() {
                    let events = self.model.apply(Command::ResolveClose {
                        tab,
                        reply: CloseReply::Cancel,
                    });
                    self.handle_events(events);
                }
                self.set_editor_keyboard(true);
            }
            Modal::ConfirmReload => {
                self.confirm_reload = false;
                self.set_editor_keyboard(true);
            }
            // Esc non perde nulla: il file resta come recovery.prev.json.
            Modal::Recovery => {
                recovery::decline(self);
                self.set_editor_keyboard(true);
            }
            Modal::SpellReview => {
                self.spell_review = None;
                self.set_editor_keyboard(true);
            }
            Modal::ColumnDialog => {
                self.column_dialog = None;
                self.set_editor_keyboard(true);
            }
            Modal::BarDialog => {
                self.bar_dialog = None;
                self.set_editor_keyboard(true);
            }
            Modal::Print => {
                self.print = None;
                self.set_editor_keyboard(true);
            }
            Modal::History => {
                self.history = None;
                self.set_editor_keyboard(true);
            }
        }
        self.sync_modals();
        // Sotto ne resta un altro: la tastiera resta a lui.
        if !self.modal_order.is_empty() {
            self.set_editor_keyboard(false);
        }
        Task::none()
    }

    pub(crate) fn modal_view(&self, modal: Modal) -> Element<'_, Msg> {
        match modal {
            Modal::Sort => sort_dialog::view(self),
            Modal::Arcade => arcade::view(self),
            Modal::Prompt => {
                if self.prompt.is_some() {
                    prompt_overlay(self)
                } else {
                    Space::new().into()
                }
            }
            Modal::Crypto => crypto_dialog::view(self),
            Modal::Help => help_overlay(self),
            Modal::Info => info_overlay(self),
            Modal::Settings => preferences::view(self),
            Modal::Chooser => chooser_overlay(self),
            Modal::ColorPicker => color_picker::view(self),
            Modal::RegexTester => regex_tester::view(self),
            Modal::CsvAsk => sheet_tab::csv_overlay(self),
            Modal::FtpProfile => ftp_panel::profile_overlay(self),
            Modal::RestDialog => rest_panel::dialog_overlay(self),
            Modal::BibEditor => bib_editor::overlay(self),
            Modal::DbDialog => db_tab::dialog_overlay(self),
            Modal::AiSettings => ai_panel::settings_overlay(self),
            Modal::WebSearchSettings => web_search::settings_overlay(self),
            Modal::PluginManager => plugin_manager::overlay(self),
            Modal::Sessions => sessions_dialog::overlay(self),
            Modal::ExternalChange => external_change_overlay(self),
            Modal::NumberConverter => number_converter::view(self),
            Modal::Lorem => lorem::view(self),
            Modal::TextConverter => text_converter::view(self),
            Modal::ColumnStats => column_stats::view(self),
            Modal::Compare => compare_view::overlay(self),
            Modal::Keybinding => keybinding_editor::view(self),
            Modal::Ai => ai_overlay(self),
            Modal::LanguageTool => languagetool_overlay(self),
            Modal::Formatter => formatter_overlay(self),
            Modal::ThemeEditor => theme_editor_overlay(self),
            Modal::Profiles => profiles_overlay(self),
            Modal::TableEditor => table_editor_overlay(self),
            Modal::GitCommit => git_panel::commit_overlay(self),
            Modal::GitConflict => git_panel::conflict_overlay(self),
            Modal::BuildAi => build_panel::ai_overlay(self),
            Modal::GitCredentials => git_panel::credentials_overlay(self),
            Modal::GitDiscard => git_panel::discard_overlay(self),
            Modal::GitConfirm => git_panel::confirm_overlay(self),
            Modal::CustomizeToolbar => customize_toolbar::overlay(self),
            Modal::SpreadsheetSave => spreadsheet_save_overlay(self),
            Modal::OdtSave => odt_save_overlay(self),
            Modal::WindowClose => window_close_overlay(self),
            Modal::ConfirmReplace => replace_overlay(self),
            Modal::ConfirmClose => confirm_overlay(chrome(self), self.settings.is_dark()),
            Modal::ConfirmReload => reload_overlay(chrome(self), self.settings.is_dark()),
            Modal::Recovery => recovery_overlay(self),
            Modal::SpellReview => spell::overlay(self),
            Modal::ColumnDialog => column_dialog::overlay(self),
            Modal::BarDialog => bar_dialogs::overlay(self),
            Modal::Print => print::overlay(self),
            Modal::History => local_history::view(self),
        }
    }
}
