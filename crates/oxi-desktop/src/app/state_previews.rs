//! Anteprime Markdown, Mermaid e foglio di calcolo.
//!
//! Blocco `impl State` spostato da `main.rs` senza riscritture (ADR 0018).

use crate::*;

impl State {
    pub(crate) fn refresh_markdown(&mut self) {
        let Some(tab) = self.active() else { return };
        let Some(editor) = self.documents.get(&tab) else {
            return;
        };
        if self
            .markdown_cache
            .get(&tab)
            .is_some_and(|cache| cache.revision == editor.revision())
        {
            return;
        }
        oxi_editor::bench::preview_refreshed();
        let extension = self
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|entry| entry.id == tab)
            .and_then(|entry| entry.path.as_ref())
            .and_then(|path| path.extension())
            .and_then(OsStr::to_str)
            .unwrap_or_default()
            .to_ascii_lowercase();
        let markdown_file = matches!(extension.as_str(), "md" | "markdown");
        // Documento grande: si analizza solo la parte col cursore (costo
        // costante anche su un libro da 50.000 righe).
        let parts = if markdown_file && markdown_needs_parts(editor.line_count()) {
            markdown_parts(editor.text())
        } else {
            Vec::new()
        };
        let part = markdown_part_of(&parts, editor.source_position().0);
        let items = if markdown_file {
            markdown_part_items(editor.text(), &parts, part)
        } else {
            Vec::new()
        };
        let revision = editor.revision();
        self.render_mermaid(&items);
        self.markdown_cache.insert(
            tab,
            MarkdownCache {
                revision,
                items,
                parts,
                part,
                pinned: false,
            },
        );
    }

    /// Diagrammi Mermaid dei blocchi, in cache per sorgente.
    pub(crate) fn render_mermaid(&mut self, items: &[markdown::Item]) {
        if !self.settings.preview_mermaid() {
            return;
        }
        for item in items {
            if let markdown::Item::CodeBlock {
                language: Some(language),
                code,
                ..
            } = item
                && language == "mermaid"
                && !self.mermaid_cache.contains_key(code)
                && let Ok(svg) = oxmaid::render(&if code.trim_start().starts_with("---") {
                    code.clone()
                } else {
                    // Look classic: etichette come veri <text> SVG
                    // (il neo usa foreignObject HTML, invisibile a resvg).
                    format!("---\nconfig:\n  look: classic\n  theme: default\n---\n{code}")
                })
            {
                self.mermaid_cache.insert(
                    code.clone(),
                    iced::widget::svg::Handle::from_memory(svg.into_bytes()),
                );
            }
        }
    }

    /// Mostra la parte `part` del Markdown grande attivo; `pinned` la
    /// blocca finché non si scrive (navigazione con ◀ ▶).
    pub(crate) fn show_markdown_part(&mut self, part: usize, pinned: bool) {
        let Some(tab) = self.active() else { return };
        let Some(editor) = self.documents.get(&tab) else {
            return;
        };
        let Some(cache) = self.markdown_cache.get(&tab) else {
            return;
        };
        if cache.parts.is_empty() || cache.revision != editor.revision() {
            return;
        }
        let part = part.min(cache.parts.len() - 1);
        if part == cache.part {
            if let Some(cache) = self.markdown_cache.get_mut(&tab) {
                cache.pinned |= pinned;
            }
            return;
        }
        let items = markdown_part_items(editor.text(), &cache.parts, part);
        self.render_mermaid(&items);
        if let Some(cache) = self.markdown_cache.get_mut(&tab) {
            cache.items = items;
            cache.part = part;
            cache.pinned = pinned;
        }
    }

    /// Il cursore è passato in un'altra parte: l'anteprima lo segue.
    pub(crate) fn follow_markdown_part(&mut self) {
        let Some(tab) = self.active() else { return };
        let (Some(editor), Some(cache)) = (self.documents.get(&tab), self.markdown_cache.get(&tab))
        else {
            return;
        };
        if cache.parts.is_empty() || cache.pinned || cache.revision != editor.revision() {
            return;
        }
        let part = markdown_part_of(&cache.parts, editor.source_position().0);
        if part != cache.part {
            self.show_markdown_part(part, false);
        }
    }

    pub(crate) fn commit_spreadsheet(&mut self) -> Result<(), String> {
        let Some(tab) = self.active() else {
            return Err("nessun documento attivo".to_string());
        };
        let Some((_, table)) = self.spreadsheet_cache.get(&tab).cloned() else {
            return Err("nessuna tabella attiva".to_string());
        };
        let text = table.to_delimited();
        let Some(editor) = self.documents.get_mut(&tab) else {
            return Err("nessun documento attivo".to_string());
        };
        let len = editor.text().len() as u64;
        editor.set_selection(Selection {
            anchor: oxi_editor::ByteOffset(0),
            head: oxi_editor::ByteOffset(len),
        });
        if !editor.insert(&text) {
            return Err("tabella non applicata".to_string());
        }
        let revision = editor.revision();
        self.doc_stats
            .insert(tab, (editor.line_count(), editor.buffer().len_bytes()));
        self.spreadsheet_cache.insert(tab, (revision, table));
        self.model.apply(Command::SetModified {
            tab,
            modified: true,
        });
        Ok(())
    }

    pub(crate) fn update_spreadsheet_table(&mut self, change: impl FnOnce(&mut Table)) {
        let Some(tab) = self.active() else { return };
        let Some((_, table)) = self.spreadsheet_cache.get_mut(&tab) else {
            return;
        };
        change(table);
        let _ = self.commit_spreadsheet();
    }

    pub(crate) fn refresh_spreadsheet(&mut self) {
        let Some(tab) = self.active() else { return };
        let Some(editor) = self.documents.get(&tab) else {
            return;
        };
        if self
            .spreadsheet_cache
            .get(&tab)
            .is_some_and(|(revision, _)| *revision == editor.revision())
        {
            return;
        }
        let extension = self
            .model
            .snapshot()
            .tabs
            .iter()
            .find(|entry| entry.id == tab)
            .and_then(|entry| entry.path.as_ref())
            .and_then(|path| path.extension())
            .and_then(OsStr::to_str)
            .unwrap_or_default()
            .to_ascii_lowercase();
        let imported = self.spreadsheet_imported.contains(&tab);
        let table = if imported || matches!(extension.as_str(), "csv" | "tsv") {
            oxi_spreadsheet::parse(editor.text()).unwrap_or(Table {
                delimiter: ',',
                rows: Vec::new(),
            })
        } else {
            Table {
                delimiter: ',',
                rows: Vec::new(),
            }
        };
        self.spreadsheet_cache
            .insert(tab, (editor.revision(), table));
    }
}
