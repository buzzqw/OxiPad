//! Pannello Git come `plugins/git_plugin.py` dell'upstream 2.3: intestazione
//! (repository, branch, scelta cartella, aggiorna), azioni Pull/Commit/
//! Push/Stash, schede Status/Log/Diff/Branch/Config e registro delle
//! operazioni. Il commit apre un dialogo con il messaggio e i file da
//! includere (preselezionati: in stage, oppure diversi dal remoto).
//!
//! Le operazioni girano fuori dal thread dell'interfaccia (`Task::perform`).

use std::path::{Path, PathBuf};

use iced::widget::{column, row, text_editor};

use super::*;

/// Campo del messaggio di commit (riceve il focus all'apertura).
const COMMIT_MESSAGE: &str = "git-commit-message";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Status,
    Log,
    Diff,
    Branch,
    Config,
}

const TABS: [(Tab, &str); 5] = [
    (Tab::Status, "Status"),
    (Tab::Log, "Log"),
    (Tab::Diff, "Diff"),
    (Tab::Branch, "Branch"),
    (Tab::Config, "Config"),
];

/// Stato del pannello (oltre a `State::git_tab_snapshot`).
#[derive(Debug, Default)]
pub struct Panel {
    pub tab: Tab,
    /// Cartella scelta con 📂 (altrimenti quella del file attivo).
    pub root_override: Option<PathBuf>,
    pub selected: Option<String>,
    /// Filtro sull'elenco dei file modificati.
    pub filter: String,
    pub log: Vec<gitview::LogEntry>,
    pub diff_staged: bool,
    /// (ambito, testo) dell'ultimo diff.
    pub diff: Option<(String, String)>,
    /// Diff affiancato (sinistra/destra) invece che unificato.
    pub diff_split: bool,
    pub branches: Vec<gitview::BranchInfo>,
    /// Filtro di ricerca sull'elenco delle branche.
    pub branch_filter: String,
    /// Branca su cui agisce il prompt aperto (rinomina / nuova da…).
    pub branch_target: String,
    /// Merge o rebase lasciato a metà.
    pub pending: Option<gitview::Pending>,
    /// Ultima operazione fallita: (operazione, errore), per «Chiedi all'AI».
    pub last_error: Option<(String, String)>,
    pub identity: (String, String),
    pub local_config: String,
    /// Registro operazioni: (esito, riga); `None` = in corso.
    pub ops: Vec<(Option<bool>, String)>,
    /// Registro operazioni compresso (tool window compatta).
    pub ops_collapsed: bool,
    /// Copia selezionabile del registro (sola lettura), per selezionare e copiare.
    pub ops_view: text_editor::Content,
    /// Branca sotto il puntatore (mostra il pulsante ⋯ solo su hover).
    pub hover_branch: Option<String>,
    /// Conferma in attesa per un'azione distruttiva.
    pub confirm: Option<Confirm>,
    /// Scansione repository in corso e generazione dell'ultima richiesta.
    pub scanning: bool,
    pub scan_generation: u64,
}

impl Panel {
    /// Vero se l'ultima operazione Git registrata non è ancora conclusa.
    pub fn busy(&self) -> bool {
        self.ops.last().is_some_and(|(ok, _)| ok.is_none())
    }
}

/// Azioni distruttive che chiedono conferma prima di toccare il repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Confirm {
    DeleteBranch { name: String, force: bool },
    AbortPending(gitview::Pending),
}

/// Risolutore di conflitti di un file: testo corrente e blocchi ancora aperti.
pub struct ConflictDialog {
    pub path: String,
    pub text: String,
    pub hunks: Vec<gitview::ConflictHunk>,
    /// Richiesta all'AI in corso.
    pub ai_busy: bool,
    pub ai_status: String,
    /// File già unito proposto dall'AI, da accettare o scartare.
    pub ai_proposal: Option<String>,
}

/// Dialogo di commit: messaggio e file da includere.
pub struct CommitDialog {
    pub branch: String,
    pub message: text_editor::Content,
    pub files: Vec<(String, bool)>,
}

/// Dialogo «Configura utente e token»: identità Git e token GitHub/GitLab
/// (salvati nel file segreti, mai in `settings.toml`).
#[derive(Debug, Default, Clone)]
pub struct Credentials {
    pub name: String,
    pub email: String,
    pub github: String,
    pub gitlab: String,
    pub reveal: bool,
}

/// Azioni sulla singola branca (menu contestuale della vista Branch).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchOp {
    Checkout,
    CheckoutRemote,
    NewFrom,
    Merge,
    Rebase,
    Rename,
    Delete,
    ForceDelete,
}

#[derive(Debug, Clone)]
pub enum Edit {
    Tab(Tab),
    ChooseRepo,
    StopScan,
    RepoChosen(Option<PathBuf>),
    OpenRepoFolder,
    Pull,
    Push,
    Stash,
    StageAll,
    UnstageAll,
    Stage(String, bool),
    Done(String, Result<String, String>),
    Select(String),
    Filter(String),
    OpenFile(String),
    LogLoaded(Result<Vec<gitview::LogEntry>, String>),
    ShowCommit(String),
    ShowDiff(Option<String>),
    ToggleDiffSplit,
    CompareDiff,
    DiffStaged(bool),
    DiffLoaded(String, Result<String, String>),
    BranchesLoaded(Vec<gitview::BranchInfo>),
    BranchFilter(String),
    BranchOp(BranchOp, String),
    HoverBranch(String, bool),
    ToggleOps,
    /// Selezione/scorrimento nel registro; le modifiche vengono ignorate.
    OpsAction(text_editor::Action),
    /// Copia tutto il registro negli appunti.
    CopyOps,
    ConfirmAccept,
    ConfirmCancel,
    PendingLoaded(Option<gitview::Pending>),
    AbortPending,
    ContinuePending,
    AskAi,
    Fetch,
    ConflictOpen(String),
    ConflictResolve(usize, gitview::Resolution),
    ConflictAll(gitview::Resolution),
    ConflictSave,
    ConflictAi,
    ConflictAiResolve,
    ConflictAiDone(Result<String, String>),
    ConflictAiAccept,
    ConflictAiDiscard,
    ConflictEditor,
    ConflictClose,
    ConfigLoaded(String, String, String),
    Commit,
    CommitOpen(Vec<String>),
    CommitMessage(text_editor::Action),
    CommitToggle(usize),
    CommitConfirm,
    CommitCancel,
    Discard(String),
    DiscardConfirm,
    DiscardCancel,
    OpenRemote(String),
    Credentials,
    CredentialsField(u8, String),
    CredentialsReveal,
    CredentialsSave,
    CredentialsCancel,
}

pub(crate) fn root(state: &State) -> Option<PathBuf> {
    state
        .git_tab_snapshot
        .as_ref()
        .map(|(root, _, _)| root.clone())
}

/// Cartella da cui cercare il repository: scelta con 📂, poi quella del
/// file attivo, poi la radice del pannello File.
pub fn search_dir(state: &State) -> PathBuf {
    state
        .git_panel
        .root_override
        .clone()
        .or_else(|| active_path(state).and_then(|path| path.parent().map(Path::to_path_buf)))
        .unwrap_or_else(|| state.file_browser_root.clone())
}

/// Riga del registro operazioni (come `_log` upstream), più la barra di
/// stato.
pub fn log_line(state: &mut State, ok: Option<bool>, line: impl Into<String>) {
    let line = line.into();
    state.status = format!("Git: {}", line.lines().last().unwrap_or(""));
    state.git_panel.ops.push((ok, line));
    let excess = state.git_panel.ops.len().saturating_sub(100);
    state.git_panel.ops.drain(..excess);
    let text = state
        .git_panel
        .ops
        .iter()
        .map(|(_, line)| line.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    state.git_panel.ops_view = text_editor::Content::with_text(&text);
    state
        .git_panel
        .ops_view
        .perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
}

/// Dati della scheda corrente (log, branch, config) dopo un aggiornamento.
pub fn refresh_tab(state: &State) -> Task<Msg> {
    let Some(root) = root(state) else {
        return Task::none();
    };
    // Merge/rebase a metà: il banner è visibile in ogni scheda.
    let pending_root = root.clone();
    let pending = Task::perform(
        async move { gitview::pending_operation(&pending_root) },
        |pending| Msg::Git(Edit::PendingLoaded(pending)),
    );
    let tab = match state.git_panel.tab {
        Tab::Log => Task::perform(async move { gitview::log(&root, 60) }, |result| {
            Msg::Git(Edit::LogLoaded(result))
        }),
        Tab::Branch => Task::perform(async move { gitview::branches_detailed(&root) }, |list| {
            Msg::Git(Edit::BranchesLoaded(list))
        }),
        Tab::Config => Task::perform(
            async move {
                (
                    gitview::config_get(&root, "user.name"),
                    gitview::config_get(&root, "user.email"),
                    gitview::local_config(&root),
                )
            },
            |(name, email, config)| Msg::Git(Edit::ConfigLoaded(name, email, config)),
        ),
        Tab::Diff => {
            let path = state.git_panel.selected.clone();
            diff_task(root, path, state.git_panel.diff_staged)
        }
        Tab::Status => Task::none(),
    };
    Task::batch([tab, pending])
}

fn diff_task(root: PathBuf, path: Option<String>, staged: bool) -> Task<Msg> {
    let scope = format!(
        "{}  ({})",
        path.clone()
            .unwrap_or_else(|| "intero repository".to_string()),
        if staged { "staged" } else { "worktree" }
    );
    Task::perform(
        async move { gitview::diff(&root, path.as_deref(), staged) },
        move |result| Msg::Git(Edit::DiffLoaded(scope.clone(), result)),
    )
}

fn run(
    state: &mut State,
    what: &str,
    operation: impl FnOnce(&Path) -> Result<String, String> + Send + 'static,
) -> Task<Msg> {
    if state.git_panel.busy() {
        state.status = "Operazione Git in corso…".to_string();
        return Task::none();
    }
    let Some(root) = root(state) else {
        state.status = "Nessun repository Git per questa cartella".to_string();
        return Task::none();
    };
    log_line(state, None, format!("{what} in corso…"));
    let what = what.to_string();
    Task::perform(async move { operation(&root) }, move |result| {
        Msg::Git(Edit::Done(what.clone(), result))
    })
}

/// Azione su una branca: quelle che servono un nome chiedono un prompt.
fn branch_op(state: &mut State, op: BranchOp, name: String) -> Task<Msg> {
    state.popup_menu = None;
    if state.git_panel.busy() {
        state.status = "Operazione Git in corso…".to_string();
        return Task::none();
    }
    match op {
        BranchOp::Checkout => run(state, &format!("Checkout {name}"), move |root| {
            gitview::checkout_branch(root, &name).map(|()| String::new())
        }),
        BranchOp::CheckoutRemote => run(state, &format!("Checkout {name}"), move |root| {
            gitview::checkout_remote(root, &name)
        }),
        BranchOp::Merge => run(
            state,
            &format!("Merge {name} nella branca corrente"),
            move |root| gitview::merge_branch(root, &name),
        ),
        BranchOp::Rebase => run(state, &format!("Rebase su {name}"), move |root| {
            gitview::rebase_onto(root, &name)
        }),
        BranchOp::Delete => {
            state.git_panel.confirm = Some(Confirm::DeleteBranch { name, force: false });
            state.set_editor_keyboard(false);
            Task::none()
        }
        BranchOp::ForceDelete => {
            state.git_panel.confirm = Some(Confirm::DeleteBranch { name, force: true });
            state.set_editor_keyboard(false);
            Task::none()
        }
        BranchOp::Rename | BranchOp::NewFrom => {
            let rename = op == BranchOp::Rename;
            state.git_panel.branch_target = name.clone();
            state.prompt = Some(Prompt {
                title: if rename {
                    format!("Rinomina la branca {name}")
                } else {
                    format!("Nuova branca da {name}")
                },
                hint: "Nome della branca".to_string(),
                value: if rename { name } else { String::new() },
                kind: if rename {
                    PromptKind::GitRenameBranch
                } else {
                    PromptKind::GitNewBranchFrom
                },
            });
            state.set_editor_keyboard(false);
            operation::focus(PROMPT_INPUT)
        }
    }
}

/// Conferma dei prompt «Rinomina» e «Nuova branca da…».
pub fn finish_branch_prompt(state: &mut State, rename: bool, value: String) -> Task<Msg> {
    let target = std::mem::take(&mut state.git_panel.branch_target);
    let value = value.trim().to_string();
    if rename {
        run(
            state,
            &format!("Rinomina {target} in {value}"),
            move |root| gitview::rename_branch(root, &target, &value),
        )
    } else {
        run(
            state,
            &format!("Nuova branca {value} da {target}"),
            move |root| gitview::new_branch_from(root, &value, &target),
        )
    }
}

/// Testo per l'AI: errore, stato del repository e blocchi in conflitto.
fn ai_context(state: &State) -> Option<String> {
    let (root, entries, branch) = state.git_tab_snapshot.clone()?;
    let mut out = format!(
        "Sto usando Git nel repository «{}» (branca {}).\n",
        root.file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned()),
        branch.unwrap_or_else(|| "?".to_string())
    );
    match &state.git_panel.last_error {
        Some((what, error)) => {
            out.push_str(&format!(
                "L'operazione «{what}» è fallita con questo errore:\n{error}\n"
            ));
        }
        None => out.push_str("Ho un problema con lo stato del repository.\n"),
    }
    match state.git_panel.pending {
        Some(gitview::Pending::Merge) => out.push_str("\nC'è un merge in corso, non concluso.\n"),
        Some(gitview::Pending::Rebase) => out.push_str("\nC'è un rebase in corso, non concluso.\n"),
        None => {}
    }
    let overview = gitview::ai_overview(&root);
    if !overview.is_empty() {
        out.push('\n');
        out.push_str(&overview);
    }
    let recent: Vec<&str> = state
        .git_panel
        .ops
        .iter()
        .rev()
        .take(8)
        .map(|(_, line)| line.as_str())
        .collect();
    if !recent.is_empty() {
        out.push_str("\nRegistro operazioni Git (dalla più recente):\n");
        for line in recent {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.push_str("\nStato (git status):\n");
    for entry in entries.iter().take(40) {
        out.push_str(&format!(
            "{}{} {}\n",
            entry.staged, entry.unstaged, entry.path
        ));
    }
    let mut budget = 5000usize;
    for entry in entries.iter().filter(|e| gitview::is_conflict(e)).take(4) {
        let Ok(text) = std::fs::read_to_string(root.join(&entry.path)) else {
            continue;
        };
        for hunk in gitview::parse_conflicts(&text).iter().take(6) {
            let block = format!(
                "\nConflitto in {} (righe {}–{}):\n<<<<<<< {}\n{}=======\n{}>>>>>>> {}\n",
                entry.path,
                hunk.start + 1,
                hunk.end + 1,
                hunk.ours_label,
                hunk.ours.concat(),
                hunk.theirs.concat(),
                hunk.theirs_label
            );
            if block.len() > budget {
                break;
            }
            budget -= block.len();
            out.push_str(&block);
        }
    }
    out.push_str(&related_files_context(state, &root, &entries));
    out.push_str(
        "\nPuoi chiedermi di eseguire comandi git scrivendoli in blocchi ```git (un comando \
         per riga, senza il prefisso «git»; niente pipe). Quelli di sola lettura (status, log, \
         show, diff, ls-files, branch -a…) li eseguo subito e ti rimando l'output; quelli che \
         modificano il repository li eseguo solo dopo conferma dell'utente. Prima di proporre \
         comandi che scrivono, verifica lo stato con quelli di lettura.\n",
    );
    out.push_str(
        "\nSpiegami in breve la causa e dammi i passi (comandi git esatti) per risolvere \
         senza perdere lavoro. Se ci sono conflitti, per ogni blocco scrivi la versione \
         unita corretta in un blocco di codice.",
    );
    Some(out)
}

/// File rilevanti per l'errore: quelli citati nel messaggio, il file selezionato
/// nel pannello e quello aperto nell'editor, con diff e contenuto (limitati).
fn related_files_context(state: &State, root: &Path, entries: &[gitview::RepoEntry]) -> String {
    let error = state
        .git_panel
        .last_error
        .as_ref()
        .map(|(what, error)| format!("{what}\n{error}"))
        .unwrap_or_default();
    let mut paths: Vec<String> = Vec::new();
    let mut add = |path: String| {
        if !path.is_empty() && !paths.contains(&path) {
            paths.push(path);
        }
    };
    if let Some(selected) = &state.git_panel.selected {
        add(selected.clone());
    }
    if let Some(active) = active_path(state)
        && let Ok(relative) = active.strip_prefix(root)
    {
        add(relative.to_string_lossy().replace('\\', "/"));
    }
    for entry in entries {
        if error.contains(entry.path.as_str()) {
            add(entry.path.clone());
        }
    }
    let mut out = String::new();
    let mut budget = 12_000usize;
    for path in paths.iter().take(5) {
        let tracked = entries.iter().any(|e| &e.path == path);
        let mut block = format!("\nFile coinvolto: {path}\n");
        if tracked
            && let Ok(diff) = gitview::diff(root, Some(path), false)
            && !diff.trim().is_empty()
        {
            let diff: String = diff.chars().take(3000).collect();
            block.push_str(&format!("Diff non in stage:\n```diff\n{diff}\n```\n"));
        }
        if let Ok(text) = std::fs::read_to_string(root.join(path)) {
            let text: String = text.chars().take(4000).collect();
            block.push_str(&format!("Contenuto:\n```\n{text}\n```\n"));
        } else {
            block.push_str("(file non testuale o non leggibile: contenuto omesso)\n");
        }
        if block.len() > budget {
            break;
        }
        budget -= block.len();
        out.push_str(&block);
    }
    out
}

/// «Chiedi all'AI»: apre il pannello AI con errore e contesto già scritti.
fn ask_ai(state: &mut State) -> Task<Msg> {
    match ai_context(state) {
        Some(text) => {
            state.ai.git_agent = true;
            state.ai.git_pending.clear();
            crate::ai_panel::prefill(state, &text)
        }
        None => {
            state.status = "Nessun repository Git per questa cartella".to_string();
            Task::none()
        }
    }
}

/// Risposta dell'AI → file unito, o errore se non è utilizzabile.
fn clean_ai_resolution(reply: &str, original: &str) -> Result<String, String> {
    let code = crate::ai_panel::extract_code_block(reply);
    let mut code = if code.trim().is_empty() {
        reply.to_string()
    } else {
        code
    };
    if code.trim().is_empty() {
        return Err("risposta vuota".to_string());
    }
    if !gitview::parse_conflicts(&code).is_empty()
        || code
            .lines()
            .any(|line| line.starts_with("<<<<<<<") || line.starts_with(">>>>>>>"))
    {
        return Err("la proposta contiene ancora marcatori di conflitto: scartata".to_string());
    }
    if original.ends_with('\n') && !code.ends_with('\n') {
        code.push('\n');
    }
    Ok(code)
}

/// «Risolvi con AI»: manda il file in conflitto al modello e riceve il file unito.
fn conflict_ai_resolve(state: &mut State) -> Task<Msg> {
    let Some(dialog) = &mut state.git_conflict else {
        return Task::none();
    };
    if dialog.ai_busy {
        return Task::none();
    }
    if dialog.text.chars().count() > 60_000 {
        dialog.ai_status = "File troppo grande per l'AI (oltre 60000 caratteri).".into();
        return Task::none();
    }
    let prompt = format!(
        "File: {}\n\n```\n{}\n```",
        dialog.path,
        dialog.text.trim_end_matches('\n')
    );
    let system = "You resolve git merge conflicts. You receive one file that contains conflict \
        markers (<<<<<<<, =======, >>>>>>>). Return the complete merged file with every conflict \
        resolved, keeping the intent of both sides when they are compatible. Never leave conflict \
        markers. Reply with ONLY the full file content inside a single fenced code block, with no \
        commentary.";
    let request = match crate::ai_panel::one_shot(state, system, &prompt) {
        Ok(request) => request,
        Err(error) => {
            if let Some(dialog) = &mut state.git_conflict {
                dialog.ai_status = error;
            }
            return Task::none();
        }
    };
    if let Some(dialog) = &mut state.git_conflict {
        dialog.ai_busy = true;
        dialog.ai_proposal = None;
        dialog.ai_status = "⟳ L'AI sta risolvendo il conflitto…".into();
    }
    let (sender, receiver) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let reply = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let sink = reply.clone();
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let result = crate::ai_panel::stream(&request, &cancel, move |event| {
            if let crate::ai_panel::Stream::Text(chunk) = event {
                sink.lock().expect("testo").push_str(&chunk);
            }
        })
        .map(|()| reply.lock().expect("testo").clone());
        let _ = sender.send(result);
    });
    Task::perform(receiver, |result| {
        Msg::Git(Edit::ConflictAiDone(
            result.unwrap_or_else(|_| Err("interrotto".to_string())),
        ))
    })
}

/// Banner di merge/rebase a metà o di ultimo errore, con le azioni utili.
fn attention_banner<'a>(state: &'a State, c: Chrome) -> Option<Element<'a, Msg>> {
    let panel = &state.git_panel;
    let conflicts = state
        .git_tab_snapshot
        .as_ref()
        .map_or(0, |(_, entries, _)| {
            entries.iter().filter(|e| gitview::is_conflict(e)).count()
        });
    let (label, color) = match panel.pending {
        Some(gitview::Pending::Merge) => (
            format!("⚠ Merge in corso — {conflicts} file in conflitto"),
            c.warning,
        ),
        Some(gitview::Pending::Rebase) => (
            format!("⚠ Rebase in corso — {conflicts} file in conflitto"),
            c.warning,
        ),
        None if panel.last_error.is_some() => {
            ("✕ Ultima operazione Git fallita".to_string(), c.danger)
        }
        None => return None,
    };
    let idle = !panel.busy();
    let mut buttons = row![].spacing(4);
    if panel.pending.is_some() {
        buttons = buttons
            .push(tip(
                c,
                dynamic_button_enabled(c, "Continua", idle, Msg::Git(Edit::ContinuePending)),
                "Conclude il merge con un commit o prosegue il rebase",
            ))
            .push(tip(
                c,
                dynamic_button_enabled(c, "Annulla", idle, Msg::Git(Edit::AbortPending)),
                "Annulla il merge o il rebase in corso (chiede conferma)",
            ));
    }
    buttons = buttons.push(tip(
        c,
        dynamic_button_enabled(c, "✨ Chiedi all'AI", idle, Msg::Git(Edit::AskAi)),
        "Apre il pannello AI con errore, stato del repository e file coinvolti già scritti; l'AI può anche eseguire comandi git (quelli che scrivono solo dopo la tua conferma)",
    ));
    Some(
        column![text(label).size(11).color(color), buttons.wrap()]
            .spacing(4)
            .padding(Padding::from([4.0, 8.0]))
            .into(),
    )
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    match edit {
        Edit::Tab(tab) => {
            state.git_panel.tab = tab;
            state.git_panel.hover_branch = None;
            return refresh_tab(state);
        }
        Edit::StopScan => {
            state.git_panel.scan_generation = state.git_panel.scan_generation.wrapping_add(1);
            state.git_panel.scanning = false;
            state.status = "Git: scansione annullata".into();
        }
        Edit::ChooseRepo => {
            let start = search_dir(state);
            return Task::perform(
                async move {
                    rfd::AsyncFileDialog::new()
                        .set_title("Apri una cartella/repository Git…")
                        .set_directory(start)
                        .pick_folder()
                        .await
                        .map(|folder| folder.path().to_path_buf())
                },
                |folder| Msg::Git(Edit::RepoChosen(folder)),
            );
        }
        Edit::RepoChosen(folder) => {
            if let Some(folder) = folder {
                if gitview::repo_root(&folder).is_none() {
                    log_line(
                        state,
                        Some(false),
                        format!("Nessun repository Git in {}", folder.display()),
                    );
                    return Task::none();
                }
                log_line(
                    state,
                    Some(true),
                    format!("Repository aperto: {}", folder.display()),
                );
                state.git_panel.root_override = Some(folder);
                return update_main(state, Msg::GitRefresh);
            }
        }
        Edit::OpenRepoFolder => {
            if let Some(root) = root(state) {
                state.status = open_url(&root.display().to_string());
            }
        }
        Edit::Pull => return run(state, "Pull", gitview::pull),
        Edit::Push => {
            let branch = state
                .git_tab_snapshot
                .as_ref()
                .and_then(|(_, _, branch)| branch.clone())
                .unwrap_or_else(|| "HEAD".to_string());
            return run(state, &format!("Push ({branch})"), gitview::push);
        }
        Edit::Stash => return run(state, "Stash", gitview::stash),
        Edit::StageAll => return run(state, "Stage di tutte le modifiche", gitview::stage_all),
        Edit::UnstageAll => return run(state, "Svuotamento dello stage", gitview::unstage_all),
        Edit::Stage(path, stage) => {
            if state.git_panel.busy() {
                state.status = "Operazione Git in corso…".to_string();
                return Task::none();
            }
            let what = if stage {
                format!("Aggiunto allo stage: {path}")
            } else {
                format!("Rimosso dallo stage: {path}")
            };
            let Some(root) = root(state) else {
                return Task::none();
            };
            return Task::perform(
                async move {
                    gitview::stage_path(&root, Path::new(&path), stage).map(|()| String::new())
                },
                move |result| Msg::Git(Edit::Done(what.clone(), result)),
            );
        }
        Edit::Done(what, result) => {
            match result {
                Ok(output) => {
                    state.git_panel.last_error = None;
                    let detail = output.trim();
                    if detail.is_empty() {
                        log_line(state, Some(true), what);
                    } else {
                        log_line(state, Some(true), format!("{what}\n{detail}"));
                    }
                }
                Err(error) => {
                    state.git_panel.last_error = Some((what.clone(), error.clone()));
                    log_line(state, Some(false), format!("{what}: {error}"));
                }
            }
            return Task::batch([update_main(state, Msg::GitRefresh), refresh_tab(state)]);
        }
        Edit::Select(path) => state.git_panel.selected = Some(path),
        Edit::Filter(value) => state.git_panel.filter = value,
        Edit::OpenFile(path) => {
            if let Some(root) = root(state) {
                return update_main(state, Msg::ProjectOpen(root.join(path)));
            }
        }
        Edit::LogLoaded(result) => match result {
            Ok(entries) => state.git_panel.log = entries,
            Err(error) => log_line(state, Some(false), format!("Log: {error}")),
        },
        Edit::ShowCommit(hash) => {
            let Some(root) = root(state) else {
                return Task::none();
            };
            return Task::perform(async move { gitview::show(&root, &hash) }, |result| {
                Msg::Git(Edit::DiffLoaded("commit".to_string(), result))
            });
        }
        Edit::ShowDiff(path) => {
            if path.is_some() {
                state.git_panel.selected = path;
            }
            state.git_panel.tab = Tab::Diff;
            return refresh_tab(state);
        }
        Edit::DiffStaged(staged) => {
            state.git_panel.diff_staged = staged;
            return refresh_tab(state);
        }
        Edit::ToggleDiffSplit => state.git_panel.diff_split = !state.git_panel.diff_split,
        Edit::CompareDiff => {
            let Some(path) = state.git_panel.selected.clone() else {
                state.status = "Seleziona un file nel pannello Git.".into();
                return Task::none();
            };
            let Some(root) = root(state) else {
                return Task::none();
            };
            let Ok(head) = gitview::head_file(&root, &path) else {
                state.status = format!("File non presente in HEAD: {path}");
                return Task::none();
            };
            let full = root.join(&path);
            if !state.open_path_at(full, 1, 1) {
                state.status = format!("File non trovato: {path}");
                return Task::none();
            }
            return compare_view::open(
                state,
                Some(compare_view::Source {
                    name: format!("HEAD: {path}"),
                    text: head,
                    origin: compare_view::Origin::Text,
                }),
            );
        }
        Edit::DiffLoaded(scope, result) => match result {
            Ok(diff) if scope == "commit" => {
                // Come upstream: il dettaglio del commit va nel registro.
                let short: String = diff.chars().take(2_000).collect();
                log_line(state, Some(true), short);
            }
            Ok(diff) => {
                let diff = if diff.trim().is_empty() {
                    "(nessuna differenza)".to_string()
                } else {
                    diff
                };
                state.git_panel.diff = Some((scope, diff));
            }
            Err(error) => log_line(state, Some(false), format!("Diff: {error}")),
        },
        Edit::BranchesLoaded(list) => state.git_panel.branches = list,
        Edit::ConflictOpen(path) => {
            let Some(root) = root(state) else {
                return Task::none();
            };
            let text = std::fs::read_to_string(root.join(&path)).unwrap_or_default();
            let hunks = gitview::parse_conflicts(&text);
            if hunks.is_empty() {
                log_line(
                    state,
                    Some(false),
                    format!(
                        "{path}: nessun marcatore di conflitto nel file (conflitto di \
                         cancellazione o già risolto): usa Stage o «Annulla modifiche»"
                    ),
                );
                return Task::none();
            }
            state.git_conflict = Some(ConflictDialog {
                path,
                text,
                hunks,
                ai_busy: false,
                ai_status: String::new(),
                ai_proposal: None,
            });
            state.set_editor_keyboard(false);
        }
        Edit::ConflictResolve(index, choice) => {
            if let Some(dialog) = &mut state.git_conflict
                && let Some(hunk) = dialog.hunks.get(index)
            {
                dialog.text = gitview::resolve_hunk(&dialog.text, hunk, choice);
                dialog.hunks = gitview::parse_conflicts(&dialog.text);
            }
        }
        Edit::ConflictAll(choice) => {
            if let Some(dialog) = &mut state.git_conflict {
                dialog.text = gitview::resolve_all(&dialog.text, choice);
                dialog.hunks = gitview::parse_conflicts(&dialog.text);
            }
        }
        Edit::ConflictSave => {
            let Some(dialog) = &state.git_conflict else {
                return Task::none();
            };
            if !dialog.hunks.is_empty() {
                state.status = format!("Restano {} blocchi da risolvere", dialog.hunks.len());
                return Task::none();
            }
            let (path, text) = (dialog.path.clone(), dialog.text.clone());
            let Some(root) = root(state) else {
                return Task::none();
            };
            if let Err(error) = std::fs::write(root.join(&path), text) {
                log_line(
                    state,
                    Some(false),
                    format!("{path}: scrittura non riuscita: {error}"),
                );
                return Task::none();
            }
            state.git_conflict = None;
            state.set_editor_keyboard(true);
            return run(state, &format!("Segna risolto {path}"), move |root| {
                gitview::stage_path(root, Path::new(&path), true).map(|()| String::new())
            });
        }
        Edit::ConflictAi => {
            state.git_conflict = None;
            state.set_editor_keyboard(true);
            return ask_ai(state);
        }
        Edit::ConflictAiResolve => return conflict_ai_resolve(state),
        Edit::ConflictAiDone(result) => {
            if let Some(dialog) = &mut state.git_conflict {
                dialog.ai_busy = false;
                match result.and_then(|reply| clean_ai_resolution(&reply, &dialog.text)) {
                    Ok(text) => {
                        dialog.ai_status =
                            "Proposta pronta: controllala prima di accettare.".into();
                        dialog.ai_proposal = Some(text);
                    }
                    Err(error) => dialog.ai_status = format!("AI: {error}"),
                }
            }
        }
        Edit::ConflictAiAccept => {
            if let Some(dialog) = &mut state.git_conflict
                && let Some(text) = dialog.ai_proposal.take()
            {
                dialog.hunks = gitview::parse_conflicts(&text);
                dialog.text = text;
                dialog.ai_status = "Proposta dell'AI applicata.".into();
            }
        }
        Edit::ConflictAiDiscard => {
            if let Some(dialog) = &mut state.git_conflict {
                dialog.ai_proposal = None;
                dialog.ai_status.clear();
            }
        }
        Edit::ConflictEditor => {
            let Some(dialog) = state.git_conflict.take() else {
                return Task::none();
            };
            state.set_editor_keyboard(true);
            if let Some(root) = root(state) {
                return update_main(state, Msg::ProjectOpen(root.join(dialog.path)));
            }
        }
        Edit::ConflictClose => {
            state.git_conflict = None;
            state.set_editor_keyboard(true);
        }
        Edit::BranchFilter(value) => state.git_panel.branch_filter = value,
        Edit::PendingLoaded(pending) => state.git_panel.pending = pending,
        Edit::AbortPending => {
            let pending = state.git_panel.pending.unwrap_or(gitview::Pending::Merge);
            state.git_panel.confirm = Some(Confirm::AbortPending(pending));
            state.set_editor_keyboard(false);
        }
        Edit::HoverBranch(name, inside) => {
            if inside {
                state.git_panel.hover_branch = Some(name);
            } else if state.git_panel.hover_branch.as_deref() == Some(name.as_str()) {
                state.git_panel.hover_branch = None;
            }
        }
        Edit::CopyOps => {
            let all = state.git_panel.ops_view.text();
            state.status = "Git: registro copiato negli appunti".to_string();
            return iced::clipboard::write(all);
        }
        Edit::OpsAction(action) => {
            if !action.is_edit() {
                state.git_panel.ops_view.perform(action);
            }
        }
        Edit::ToggleOps => state.git_panel.ops_collapsed = !state.git_panel.ops_collapsed,
        Edit::ConfirmCancel => {
            state.git_panel.confirm = None;
            state.set_editor_keyboard(true);
        }
        Edit::ConfirmAccept => {
            let Some(confirm) = state.git_panel.confirm.take() else {
                return Task::none();
            };
            state.set_editor_keyboard(true);
            return match confirm {
                Confirm::DeleteBranch { name, force } => {
                    let what = if force {
                        format!("Elimina {name} (forzato)")
                    } else {
                        format!("Elimina {name}")
                    };
                    run(state, &what, move |root| {
                        gitview::delete_branch(root, &name, force)
                    })
                }
                Confirm::AbortPending(_) => {
                    run(state, "Annulla merge/rebase", gitview::abort_pending)
                }
            };
        }
        Edit::ContinuePending => {
            return run(state, "Continua merge/rebase", gitview::continue_pending);
        }
        Edit::BranchOp(op, name) => return branch_op(state, op, name),
        Edit::AskAi => return ask_ai(state),
        Edit::Fetch => return run(state, "Fetch", gitview::fetch),
        Edit::ConfigLoaded(name, email, config) => {
            state.git_panel.identity = (name, email);
            state.git_panel.local_config = config;
        }
        Edit::Commit => {
            if state.git_panel.busy() {
                state.status = "Operazione Git in corso…".to_string();
                return Task::none();
            }
            let Some((root, entries, branch)) = state.git_tab_snapshot.clone() else {
                state.status = "Nessun repository Git per questa cartella".to_string();
                return Task::none();
            };
            if entries.is_empty() {
                log_line(state, Some(false), "Nessuna modifica da committare.");
                return Task::none();
            }
            let staged: Vec<String> = entries
                .iter()
                .filter(|entry| is_staged(entry))
                .map(|entry| entry.path.clone())
                .collect();
            if !staged.is_empty() {
                // Le scelte esplicite dell'utente hanno la precedenza.
                return update(state, Edit::CommitOpen(staged));
            }
            let _ = branch;
            return Task::perform(
                async move { gitview::changed_files_vs_remote(&root) },
                |files| Msg::Git(Edit::CommitOpen(files)),
            );
        }
        Edit::CommitOpen(preselected) => {
            let Some((_, entries, branch)) = &state.git_tab_snapshot else {
                return Task::none();
            };
            state.git_commit = Some(CommitDialog {
                branch: branch.clone().unwrap_or_default(),
                message: text_editor::Content::new(),
                files: entries
                    .iter()
                    .map(|entry| (entry.path.clone(), preselected.contains(&entry.path)))
                    .collect(),
            });
            state.set_editor_keyboard(false);
            return operation::focus(iced::widget::Id::new(COMMIT_MESSAGE));
        }
        Edit::CommitMessage(action) => {
            if let Some(dialog) = &mut state.git_commit {
                dialog.message.perform(action);
            }
        }
        Edit::CommitToggle(index) => {
            if let Some(dialog) = &mut state.git_commit
                && let Some(file) = dialog.files.get_mut(index)
            {
                file.1 = !file.1;
            }
        }
        Edit::CommitCancel => {
            state.git_commit = None;
            state.set_editor_keyboard(true);
        }
        Edit::CommitConfirm => {
            let Some(dialog) = &state.git_commit else {
                return Task::none();
            };
            let message = dialog.message.text().trim().to_string();
            let files: Vec<String> = dialog
                .files
                .iter()
                .filter(|(_, chosen)| *chosen)
                .map(|(path, _)| path.clone())
                .collect();
            if message.is_empty() || files.is_empty() {
                return Task::none();
            }
            state.git_commit = None;
            state.set_editor_keyboard(true);
            let count = files.len();
            return run(state, &format!("Commit di {count} file"), move |root| {
                gitview::commit_files(root, &message, &files)
            });
        }
        Edit::Discard(path) => {
            state.git_discard = Some(path);
            state.set_editor_keyboard(false);
        }
        Edit::DiscardCancel => {
            state.git_discard = None;
            state.set_editor_keyboard(true);
        }
        Edit::DiscardConfirm => {
            let Some(path) = state.git_discard.take() else {
                return Task::none();
            };
            state.set_editor_keyboard(true);
            return run(
                state,
                &format!("Modifiche annullate: {path}"),
                move |root| gitview::discard_file(root, &path),
            );
        }
        Edit::OpenRemote(path) => {
            let Some(root) = root(state) else {
                return Task::none();
            };
            let branch = state
                .git_tab_snapshot
                .as_ref()
                .and_then(|(_, _, branch)| branch.clone())
                .unwrap_or_default();
            match gitview::origin_url(&root) {
                Some(remote) => match gitview::web_url(&remote, &branch, &path) {
                    Some(url) => state.status = open_url(&url),
                    None => log_line(state, Some(false), format!("Remote: {remote}")),
                },
                None => log_line(state, Some(false), "Nessun remote «origin»"),
            }
        }
        Edit::Credentials => {
            state.git_credentials = Some(Credentials {
                name: state.git_panel.identity.0.clone(),
                email: state.git_panel.identity.1.clone(),
                github: state.settings.secret("git/github_token"),
                gitlab: state.settings.secret("git/gitlab_token"),
                reveal: false,
            });
            state.set_editor_keyboard(false);
        }
        Edit::CredentialsField(field, value) => {
            if let Some(credentials) = &mut state.git_credentials {
                match field {
                    0 => credentials.name = value,
                    1 => credentials.email = value,
                    2 => credentials.github = value,
                    _ => credentials.gitlab = value,
                }
            }
        }
        Edit::CredentialsReveal => {
            if let Some(credentials) = &mut state.git_credentials {
                credentials.reveal = !credentials.reveal;
            }
        }
        Edit::CredentialsCancel => {
            state.git_credentials = None;
            state.set_editor_keyboard(true);
        }
        Edit::CredentialsSave => {
            let Some(credentials) = state.git_credentials.take() else {
                return Task::none();
            };
            state.set_editor_keyboard(true);
            // Token vuoto = lascia quello salvato (come upstream).
            for (key, value) in [
                ("git/github_token", &credentials.github),
                ("git/gitlab_token", &credentials.gitlab),
            ] {
                if !value.trim().is_empty() {
                    state.settings.set_secret(key, value);
                }
            }
            let Some(root) = root(state) else {
                return Task::none();
            };
            let (name, email) = (credentials.name, credentials.email);
            return Task::perform(
                async move {
                    if !name.trim().is_empty() {
                        gitview::config_set(&root, "user.name", name.trim())?;
                    }
                    if !email.trim().is_empty() {
                        gitview::config_set(&root, "user.email", email.trim())?;
                    }
                    Ok(String::new())
                },
                |result| Msg::Git(Edit::Done("Configurazione salvata".to_string(), result)),
            );
        }
    }
    Task::none()
}

fn update_main(state: &mut State, msg: Msg) -> Task<Msg> {
    super::update(state, msg)
}

/// In stage: indice diverso da ` `, `?`, `!` (come upstream).
fn is_staged(entry: &gitview::RepoEntry) -> bool {
    !matches!(entry.staged, ' ' | '?' | '!')
}

/// Badge, colore e stato di una voce (tabella `_ICONS` upstream,
/// resa con lettere stile IDE e colori semantici del tema).
fn describe(entry: &gitview::RepoEntry, c: Chrome) -> (&'static str, Color, String) {
    let code = if matches!(entry.staged, ' ' | '?') {
        entry.unstaged
    } else {
        entry.staged
    };
    let (badge, color, label) = match code {
        'A' => ("A", c.success, "aggiunto"),
        'D' => ("D", c.danger, "eliminato"),
        '?' => ("?", c.muted, "non tracciato"),
        'R' | 'C' => ("R", c.info, "rinominato"),
        'U' => ("!", c.danger, "conflitto"),
        _ => ("M", c.warning, "modificato"),
    };
    let label = if !matches!(entry.staged, ' ' | '?') && !matches!(entry.unstaged, ' ' | '?') {
        format!("staged + {label}")
    } else {
        label.to_string()
    };
    (badge, color, label)
}

/// Colore di una riga di diff (`_colorize_diff` upstream).
fn diff_color(line: &str, c: Chrome) -> Color {
    if line.starts_with('+') && !line.starts_with("+++") {
        c.success
    } else if line.starts_with('-') && !line.starts_with("---") {
        c.danger
    } else if line.starts_with("@@") {
        c.accent
    } else {
        c.text
    }
}

fn small(label: String, c: Chrome) -> iced::widget::Text<'static> {
    text(label).size(11).color(c.text)
}

pub fn view(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let panel = &state.git_panel;
    let busy = panel.busy();
    let (repo_label, branch_label) = match &state.git_tab_snapshot {
        Some((root, _, branch)) => (
            root.file_name().map_or_else(
                || root.display().to_string(),
                |name| name.to_string_lossy().into_owned(),
            ),
            branch.clone().unwrap_or_else(|| "HEAD".to_string()),
        ),
        None => ("Nessun repository".to_string(), String::new()),
    };
    let header = row![
        text(repo_label).size(11).color(c.text).width(Length::Fill),
        // Clic sulla branch: cambio rapido (menu delle branch).
        mouse_area(text(branch_label).size(11).color(c.info)).on_press(Msg::GitBranchMenu),
        tip(
            c,
            dynamic_button(c, "Repo…", Msg::Git(Edit::ChooseRepo)),
            "Sceglie la cartella del repository Git da usare"
        ),
        if panel.scanning {
            tip(
                c,
                dynamic_button(c, "■", Msg::Git(Edit::StopScan)),
                "Annulla la scansione del repository in corso",
            )
        } else {
            tip(
                c,
                dynamic_button_enabled(c, "↻", !busy, Msg::GitRefresh),
                "Rilegge lo stato del repository su richiesta",
            )
        },
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center)
    .padding(Padding::from([4.0, 6.0]));
    let Some((_, entries, _)) = &state.git_tab_snapshot else {
        return column![
            header,
            container(
                text("Apri un file in un repository Git oppure scegli una cartella (Repo…).")
                    .size(11)
                    .color(c.text_dim)
            )
            .padding(Padding::from([6.0, 8.0])),
        ]
        .height(Length::Fill)
        .into();
    };
    let actions = row![
        tip(
            c,
            dynamic_button_enabled(c, "↓ Pull", !busy, Msg::Git(Edit::Pull)),
            "Scarica e integra le modifiche dal remoto (git pull)"
        ),
        tip(
            c,
            dynamic_button_enabled(c, "✓ Commit", !busy, Msg::Git(Edit::Commit)),
            "Apre il dialogo di commit con i file da includere"
        ),
        tip(
            c,
            dynamic_button_enabled(c, "↑ Push", !busy, Msg::Git(Edit::Push)),
            "Pubblica i commit locali sul remoto (git push)"
        ),
        tip(
            c,
            dynamic_button_enabled(c, "≡ Stash", !busy, Msg::Git(Edit::Stash)),
            "Mette da parte le modifiche locali (git stash)"
        ),
        tip(
            c,
            dynamic_button_enabled(c, "⋯", !busy, Msg::GitActionsMenu),
            "Altre azioni Git (stash pop, annulla ultimo commit, …)"
        ),
    ]
    .spacing(4)
    .padding(Padding::from([0.0, 6.0]))
    .wrap()
    .vertical_spacing(4.0);
    let busy_line: Option<Element<'_, Msg>> = busy.then(|| {
        container(
            row![
                text("⟳").size(11).color(c.info),
                text("Operazione Git in corso…").size(11).color(c.info),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center),
        )
        .padding(Padding::from([2.0, 8.0]))
        .width(Length::Fill)
        .into()
    });
    let banner: Element<'_, Msg> = attention_banner(state, c)
        .unwrap_or_else(|| Space::new().height(Length::Fixed(0.0)).into());
    // Schede in alto, subito sotto intestazione/azioni: come una tool
    // window IDE, con il registro operazioni comprimibile a destra.
    let mut tab_items: Vec<Element<'_, Msg>> = TABS
        .iter()
        .map(|(tab, label)| {
            let hint = match tab {
                Tab::Status => "File modificati, in stage e non tracciati",
                Tab::Log => "Cronologia dei commit",
                Tab::Diff => "Differenze del file selezionato",
                Tab::Branch => "Branche locali e remote: cambio, merge, rebase…",
                Tab::Config => "Identità, credenziali e configurazione locale",
            };
            tip(
                c,
                panel_tab(label, panel.tab == *tab, Msg::Git(Edit::Tab(*tab)), c),
                hint,
            )
        })
        .collect();
    tab_items.push(Space::new().width(Length::Fill).into());
    tab_items.push(tip(
        c,
        dynamic_button_enabled(
            c,
            "📋 Copia",
            !panel.ops.is_empty(),
            Msg::Git(Edit::CopyOps),
        ),
        "Copia negli appunti tutto il registro delle operazioni",
    ));
    tab_items.push(tip(
        c,
        dynamic_button(
            c,
            if panel.ops_collapsed {
                "▸ Log"
            } else {
                "▾ Log"
            },
            Msg::Git(Edit::ToggleOps),
        ),
        "Mostra o nasconde il registro delle operazioni",
    ));
    let tabs = row(tab_items)
        .spacing(2)
        .padding(Padding::from([2.0, 6.0]))
        .align_y(iced::Alignment::Center)
        .wrap();
    let body: Element<'_, Msg> = match panel.tab {
        Tab::Status => status_view(state, entries, c),
        Tab::Log => log_view(panel, c),
        Tab::Diff => diff_view(state, panel, c),
        Tab::Branch => branch_view(state, c),
        Tab::Config => config_view(panel, c),
    };
    let mut root = column![header, actions].spacing(4).height(Length::Fill);
    if let Some(line) = busy_line {
        root = root.push(line);
    }
    root = root.push(banner);
    root = root.push(tabs);
    root = root.push(container(body).height(Length::Fill));
    if !panel.ops_collapsed {
        root = root.push(
            container(
                text_editor(&panel.ops_view)
                    .on_action(|action| Msg::Git(Edit::OpsAction(action)))
                    .size(10)
                    .font(Font::MONOSPACE)
                    .padding(Padding::from([2.0, 4.0]))
                    .height(Length::Fixed(90.0)),
            )
            .padding(Padding::from([2.0, 6.0]))
            .width(Length::Fill),
        );
    }
    root.into()
}

fn visible_entries<'a>(
    entries: &'a [gitview::RepoEntry],
    filter: &str,
) -> Vec<&'a gitview::RepoEntry> {
    let needle = filter.trim().to_ascii_lowercase();
    entries
        .iter()
        .filter(|entry| needle.is_empty() || entry.path.to_ascii_lowercase().contains(&needle))
        .collect()
}

fn status_view<'a>(
    state: &'a State,
    entries: &'a [gitview::RepoEntry],
    c: Chrome,
) -> Element<'a, Msg> {
    let busy = state.git_panel.busy();
    let visible = visible_entries(entries, &state.git_panel.filter);
    let filter = text_input("Filtra file…", &state.git_panel.filter)
        .on_input(|value| Msg::Git(Edit::Filter(value)))
        .padding(Padding::from([3.0, 6.0]))
        .size(11);
    let buttons = column![
        container(filter)
            .padding(Padding::from([0.0, 6.0]))
            .width(Length::Fill),
        row![
            tip(
                c,
                dynamic_button_enabled(c, "Stage all", !busy, Msg::Git(Edit::StageAll)),
                "Aggiunge allo stage tutti i file modificati"
            ),
            tip(
                c,
                dynamic_button_enabled(c, "Unstage all", !busy, Msg::Git(Edit::UnstageAll)),
                "Toglie dallo stage tutti i file"
            ),
        ]
        .spacing(4)
        .padding(Padding::from([0.0, 6.0])),
    ]
    .spacing(2);
    let mut list = column![].spacing(0);
    if visible.is_empty() {
        let message = if entries.is_empty() {
            "Nessuna modifica"
        } else {
            "Nessun file corrisponde al filtro"
        };
        list = list.push(
            container(text(message).size(11).color(c.text_dim)).padding(Padding::from([4.0, 8.0])),
        );
    }
    let selected = state.git_panel.selected.as_deref();
    let staged: Vec<&gitview::RepoEntry> =
        visible.iter().filter(|e| is_staged(e)).copied().collect();
    let unstaged: Vec<&gitview::RepoEntry> = visible
        .iter()
        .filter(|e| !is_staged(e) && !e.is_untracked())
        .copied()
        .collect();
    let untracked: Vec<&gitview::RepoEntry> = visible
        .iter()
        .filter(|e| e.is_untracked())
        .copied()
        .collect();
    // Albero stile IDE: tre sezioni con conteggio, badge M/A/D/R/?/!.
    for (title, group) in [
        ("Modifiche in stage", staged),
        ("Modifiche", unstaged),
        ("Non tracciati", untracked),
    ] {
        if group.is_empty() {
            continue;
        }
        list = list.push(
            container(
                row![
                    text(title).size(10).color(c.text_dim),
                    text(group.len().to_string()).size(10).color(c.text_dim),
                ]
                .spacing(4)
                .align_y(iced::Alignment::Center),
            )
            .padding(Padding::from([6.0, 8.0]))
            .width(Length::Fill),
        );
        for entry in group {
            let staged_entry = is_staged(entry);
            let (badge, color, label) = describe(entry, c);
            let path = entry.path.clone();
            let badge = container(text(badge).size(10).font(Font::MONOSPACE).color(color))
                .width(Length::Fixed(18.0))
                .center_x(Length::Fixed(18.0))
                .style(move |_| container::Style {
                    border: iced::Border {
                        color,
                        width: 1.0,
                        radius: 3.0.into(),
                    },
                    ..Default::default()
                });
            let line = row![
                tip(
                    c,
                    dynamic_button_enabled(
                        c,
                        if staged_entry { "☑" } else { "☐" },
                        !busy,
                        Msg::Git(Edit::Stage(path.clone(), !staged_entry)),
                    ),
                    "Aggiunge o toglie il file dallo stage",
                ),
                badge,
                text(entry.path.clone())
                    .size(11)
                    .font(Font::MONOSPACE)
                    .color(c.text)
                    .width(Length::Fill),
                text(if gitview::is_conflict(entry) {
                    String::new()
                } else {
                    label
                })
                .size(10)
                .color(c.text_dim),
            ]
            .spacing(4)
            .align_y(iced::Alignment::Center)
            .padding(Padding::from([0.0, 6.0]));
            let conflict = gitview::is_conflict(entry);
            let line = if conflict {
                line.push(tip(
                    c,
                    dynamic_button_enabled(
                        c,
                        "Risolvi…",
                        !busy,
                        Msg::Git(Edit::ConflictOpen(path.clone())),
                    ),
                    "Apre il risolutore dei conflitti per questo file",
                ))
            } else {
                line
            };
            let highlight = selected == Some(entry.path.as_str());
            let row = list_row_button(
                c,
                container(line).width(Length::Fill),
                highlight,
                Some(c.tab_active),
                Msg::Git(Edit::Select(path.clone())),
            );
            list = list.push(
                mouse_area(row)
                    .on_double_click(if conflict {
                        Msg::Git(Edit::ConflictOpen(path.clone()))
                    } else {
                        Msg::Git(Edit::OpenFile(path.clone()))
                    })
                    .on_right_press(Msg::PopupOpen(vec![
                        PopupItem::Item(
                            "Aggiungi allo stage".to_string(),
                            Msg::Git(Edit::Stage(path.clone(), true)),
                        ),
                        PopupItem::Item(
                            "Rimuovi dallo stage".to_string(),
                            Msg::Git(Edit::Stage(path.clone(), false)),
                        ),
                        PopupItem::Sep,
                        PopupItem::Item(
                            "Mostra diff".to_string(),
                            Msg::Git(Edit::ShowDiff(Some(path.clone()))),
                        ),
                        PopupItem::Item(
                            "Apri nell'editor".to_string(),
                            Msg::Git(Edit::OpenFile(path.clone())),
                        ),
                        PopupItem::Item(
                            "Apri su GitHub/GitLab".to_string(),
                            Msg::Git(Edit::OpenRemote(path.clone())),
                        ),
                        PopupItem::Sep,
                        PopupItem::Item(
                            "Annulla modifiche…".to_string(),
                            Msg::Git(Edit::Discard(path.clone())),
                        ),
                    ])),
            );
        }
    }
    let staged_count = visible.iter().filter(|entry| is_staged(entry)).count();
    let summary = if state.git_panel.filter.trim().is_empty() {
        format!(
            "{} file modificati · {staged_count} in stage",
            visible.len()
        )
    } else {
        format!(
            "{} di {} file · {staged_count} in stage",
            visible.len(),
            entries.len()
        )
    };
    column![
        buttons,
        scrollable(list).height(Length::Fill),
        container(small(summary, c)).padding(Padding::from([0.0, 8.0])),
    ]
    .spacing(4)
    .into()
}

fn log_view(panel: &Panel, c: Chrome) -> Element<'_, Msg> {
    // Due righe per commit: il pannello laterale è stretto per quattro
    // colonne (Hash, Data, Autore, Messaggio come upstream).
    let rows = column(panel.log.iter().map(|entry| {
        list_row_button(
            c,
            column![
                row![
                    text(entry.short.clone())
                        .size(11)
                        .font(Font::MONOSPACE)
                        .color(c.warning),
                    text(entry.date.clone()).size(10).color(c.text_dim),
                    text(entry.author.clone()).size(10).color(c.text_dim),
                ]
                .spacing(8),
                text(entry.message.clone()).size(11).color(c.text),
            ]
            .spacing(1)
            .padding(Padding::from([3.0, 8.0])),
            false,
            None,
            Msg::Git(Edit::ShowCommit(entry.hash.clone())),
        )
    }));
    scrollable(rows).height(Length::Fill).into()
}

fn diff_view<'a>(state: &'a State, panel: &'a Panel, c: Chrome) -> Element<'a, Msg> {
    let mut top = row![
        tip(
            c,
            dynamic_button(
                c,
                if panel.diff_staged {
                    "☑ Staged"
                } else {
                    "☐ Staged"
                },
                Msg::Git(Edit::DiffStaged(!panel.diff_staged)),
            ),
            "Mostra le modifiche in stage invece di quelle ancora da aggiungere",
        ),
        tip(
            c,
            dynamic_button(c, "Aggiorna diff", Msg::Git(Edit::ShowDiff(None))),
            "Ricalcola le differenze"
        ),
        tip(
            c,
            dynamic_button(
                c,
                if panel.diff_split {
                    "☑ Affiancato"
                } else {
                    "☐ Affiancato"
                },
                Msg::Git(Edit::ToggleDiffSplit),
            ),
            "Mostra il diff in due colonne affiancate (sinistra: prima, destra: dopo)",
        ),
    ]
    .spacing(4);
    if panel.selected.is_some() {
        top = top.push(tip(
            c,
            dynamic_button(c, "Apri confronto", Msg::Git(Edit::CompareDiff)),
            "Apri il confronto affiancato editabile tra HEAD e il file di lavoro",
        ));
    }
    let top = top.padding(Padding::from([0.0, 6.0]));
    let (scope, diff) = panel
        .diff
        .as_ref()
        .map_or(("", ""), |(scope, diff)| (scope.as_str(), diff.as_str()));
    let body: Element<'_, Msg> = if panel.diff_split {
        let rows = gitview::split_rows(diff);
        let lines = column(rows.into_iter().take(5_000).map(|(left, right)| {
            row![
                text(left.clone())
                    .size(11)
                    .font(Font::MONOSPACE)
                    .color(diff_color(&left, c))
                    .width(Length::FillPortion(1)),
                container(Space::new().width(Length::Fixed(1.0)).height(Length::Fill)).style(
                    move |_| container::Style {
                        background: Some(Background::Color(c.border)),
                        ..Default::default()
                    }
                ),
                text(right.clone())
                    .size(11)
                    .font(Font::MONOSPACE)
                    .color(diff_color(&right, c))
                    .width(Length::FillPortion(1)),
            ]
            .spacing(6)
            .into()
        }));
        scrollable(container(lines).padding(Padding::from([0.0, 8.0])))
            .height(Length::Fill)
            .into()
    } else {
        let lines = column(diff.lines().take(5_000).map(|line| {
            text(line.to_string())
                .size(11)
                .font(Font::MONOSPACE)
                .color(diff_color(line, c))
                .into()
        }));
        scrollable(container(lines).padding(Padding::from([0.0, 8.0])))
            .height(Length::Fill)
            .into()
    };
    let _ = state;
    column![
        top,
        container(small(scope.to_string(), c)).padding(Padding::from([0.0, 8.0])),
        body,
    ]
    .spacing(4)
    .into()
}

fn branch_row<'a>(
    info: &gitview::BranchInfo,
    c: Chrome,
    hovered: bool,
    busy: bool,
) -> Element<'a, Msg> {
    let accent = c.info;
    let mut head = row![
        text(if info.current { "★" } else { " " })
            .size(11)
            .color(accent),
        text(info.name.clone())
            .size(11)
            .color(if info.current { accent } else { c.text }),
    ]
    .spacing(6)
    .align_y(iced::Alignment::Center);
    if info.ahead > 0 {
        head = head.push(text(format!("↑{}", info.ahead)).size(10).color(c.success));
    }
    if info.behind > 0 {
        head = head.push(text(format!("↓{}", info.behind)).size(10).color(c.warning));
    }
    if info.gone {
        head = head.push(text("✕ remoto assente").size(10).color(c.danger));
    }
    let mut detail = info.subject.clone();
    if !info.date.is_empty() {
        detail = format!("{detail} · {}", info.date);
    }
    if !info.upstream.is_empty() && !info.remote {
        detail = format!("→ {} · {detail}", info.upstream);
    }
    let main = iced::widget::button(
        container(
            column![
                head,
                text(detail)
                    .size(10)
                    .color(c.text_dim)
                    .wrapping(iced::widget::text::Wrapping::None)
            ]
            .spacing(1),
        )
        .padding(Padding::from([3.0, 8.0]))
        .width(Length::Fill)
        .clip(true),
    )
    .on_press(Msg::Nothing)
    .padding(0)
    .width(Length::Fill)
    .style(list_row_style(c, info.current, Some(c.tab_active)));
    let items = branch_menu(info);
    let default = if info.remote {
        BranchOp::CheckoutRemote
    } else {
        BranchOp::Checkout
    };
    let main = mouse_area(main)
        .on_double_click(Msg::Git(Edit::BranchOp(default, info.name.clone())))
        .on_right_press(Msg::PopupOpen(items.clone()));
    // Il pulsante ⋯ compare solo sulla riga sotto il puntatore (o sulla
    // branca corrente): meno rumore nel pannello stretto.
    let action: Element<'a, Msg> = if (hovered || info.current) && !busy {
        tip(
            c,
            dynamic_button(c, "⋯", Msg::PopupOpen(items)),
            "Azioni sulla branca (cambia, merge, rebase, elimina…)",
        )
    } else {
        Space::new()
            .width(Length::Fixed(22.0))
            .height(Length::Fixed(22.0))
            .into()
    };
    let content: Element<'a, Msg> = row![main, action]
        .spacing(2)
        .align_y(iced::Alignment::Center)
        .into();
    let name = info.name.clone();
    mouse_area(content)
        .on_enter(Msg::Git(Edit::HoverBranch(name.clone(), true)))
        .on_exit(Msg::Git(Edit::HoverBranch(name, false)))
        .into()
}

/// Voci del menu di una branca, come nel popup «Git Branches» di IntelliJ.
fn branch_menu(info: &gitview::BranchInfo) -> Vec<PopupItem> {
    let op = |label: &str, op: BranchOp| {
        PopupItem::Item(
            label.to_string(),
            Msg::Git(Edit::BranchOp(op, info.name.clone())),
        )
    };
    let mut items = Vec::new();
    if info.remote {
        items.push(op(
            "Checkout (crea branca locale)",
            BranchOp::CheckoutRemote,
        ));
        items.push(op("Nuova branca da qui…", BranchOp::NewFrom));
        items.push(PopupItem::Sep);
        items.push(op("Unisci nella branca corrente", BranchOp::Merge));
        items.push(op(
            "Rebase della branca corrente su questa",
            BranchOp::Rebase,
        ));
    } else if info.current {
        items.push(op("Nuova branca da qui…", BranchOp::NewFrom));
        items.push(op("Rinomina…", BranchOp::Rename));
    } else {
        items.push(op("Checkout", BranchOp::Checkout));
        items.push(op("Nuova branca da qui…", BranchOp::NewFrom));
        items.push(PopupItem::Sep);
        items.push(op("Unisci nella branca corrente", BranchOp::Merge));
        items.push(op(
            "Rebase della branca corrente su questa",
            BranchOp::Rebase,
        ));
        items.push(PopupItem::Sep);
        items.push(op("Rinomina…", BranchOp::Rename));
        items.push(op("Elimina", BranchOp::Delete));
        items.push(op("Elimina (forza)", BranchOp::ForceDelete));
    }
    items
}

fn branch_view(state: &State, c: Chrome) -> Element<'_, Msg> {
    let panel = &state.git_panel;
    let needle = panel.branch_filter.trim().to_lowercase();
    let shown = |info: &&gitview::BranchInfo| {
        needle.is_empty() || info.name.to_lowercase().contains(&needle)
    };
    let local: Vec<&gitview::BranchInfo> = panel
        .branches
        .iter()
        .filter(|b| !b.remote)
        .filter(shown)
        .collect();
    let remote: Vec<&gitview::BranchInfo> = panel
        .branches
        .iter()
        .filter(|b| b.remote)
        .filter(shown)
        .collect();
    let busy = panel.busy();
    let hovered =
        |info: &gitview::BranchInfo| panel.hover_branch.as_deref() == Some(info.name.as_str());
    let filter = text_input("Cerca una branca…", &panel.branch_filter)
        .on_input(|value| Msg::Git(Edit::BranchFilter(value)))
        .padding(Padding::from([3.0, 6.0]))
        .size(11);
    let section = |title: String| {
        container(text(title).size(10).color(c.text_dim)).padding(Padding::from([6.0, 8.0]))
    };
    let mut list = column![].spacing(1);
    list = list.push(section(format!("LOCALI ({})", local.len())));
    for info in &local {
        list = list.push(branch_row(info, c, hovered(info), busy));
    }
    list = list.push(section(format!("REMOTE ({})", remote.len())));
    for info in &remote {
        list = list.push(branch_row(info, c, hovered(info), busy));
    }
    if local.is_empty() && remote.is_empty() {
        list = list.push(
            container(
                text("Nessuna branca corrisponde")
                    .size(11)
                    .color(c.text_dim),
            )
            .padding(Padding::from([4.0, 8.0])),
        );
    }
    column![
        container(filter)
            .padding(Padding::from([0.0, 6.0]))
            .width(Length::Fill),
        row![
            tip(
                c,
                dynamic_button_enabled(c, "Nuova branca", !busy, Msg::GitNewBranchPrompt),
                "Crea una nuova branca a partire da quella corrente"
            ),
            tip(
                c,
                dynamic_button_enabled(c, "↻ Fetch", !busy, Msg::Git(Edit::Fetch)),
                "Scarica i riferimenti dal remoto senza toccare i file (git fetch)"
            ),
        ]
        .spacing(4)
        .padding(Padding::from([0.0, 6.0])),
        scrollable(list).height(Length::Fill),
        container(small(
            "Doppio clic = checkout · ⋯ o clic destro = altre azioni".to_string(),
            c
        ))
        .padding(Padding::from([0.0, 8.0])),
    ]
    .spacing(4)
    .into()
}

fn config_view(panel: &Panel, c: Chrome) -> Element<'_, Msg> {
    let (name, email) = &panel.identity;
    let dash = |value: &str| {
        if value.is_empty() {
            "—".to_string()
        } else {
            value.to_string()
        }
    };
    column![
        small(format!("Nome: {}", dash(name)), c),
        small(format!("Email: {}", dash(email)), c),
        tip(
            c,
            dynamic_button(c, "Configura utente e token…", Msg::Git(Edit::Credentials)),
            "Imposta nome, email e token di accesso al remoto"
        ),
        dynamic_button(
            c,
            "Apri cartella repository",
            Msg::Git(Edit::OpenRepoFolder)
        ),
        small("Configurazione locale:".to_string(), c),
        scrollable(
            text(panel.local_config.clone())
                .size(10)
                .font(Font::MONOSPACE)
                .color(c.text_dim)
        )
        .height(Length::Fill),
    ]
    .spacing(6)
    .padding(Padding::from([4.0, 8.0]))
    .into()
}

/// Pulsante con tooltip esplicativo.
fn tip<'a>(c: Chrome, element: Element<'a, Msg>, hint: &str) -> Element<'a, Msg> {
    iced::widget::tooltip(
        element,
        crate::menu_view::tooltip_box(hint, c.panel_alt, c.border, c.text),
        iced::widget::tooltip::Position::Bottom,
    )
    .delay(std::time::Duration::from_millis(400))
    .gap(4)
    .into()
}

/// Dialogo di commit (`_CommitDialog` upstream).
pub fn commit_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(dialog) = &state.git_commit else {
        return Space::new().into();
    };
    let chosen = dialog.files.iter().filter(|(_, on)| *on).count();
    let ready = chosen > 0 && !dialog.message.text().trim().is_empty();
    let files = column(dialog.files.iter().enumerate().map(|(index, (path, on))| {
        dynamic_button(
            c,
            &format!("{} {path}", if *on { "☑" } else { "☐" }),
            Msg::Git(Edit::CommitToggle(index)),
        )
    }))
    .spacing(2);
    let confirm: Element<'_, Msg> = if ready {
        settings_button(c, "Commit", Msg::Git(Edit::CommitConfirm))
    } else {
        text("Commit").size(13).color(c.text_dim).into()
    };
    let panel = container(
        column![
            text("Commit").size(20).color(c.text),
            text(format!(
                "Branch: {} — {} file modificati",
                if dialog.branch.is_empty() {
                    "?"
                } else {
                    &dialog.branch
                },
                dialog.files.len()
            ))
            .size(13)
            .color(c.text),
            text(
                "Preselezionati i file in stage o modificati rispetto al remote; \
                 i file non tracciati restano deselezionati."
            )
            .size(11)
            .color(c.text_dim),
            text("Messaggio di commit:").size(12).color(c.text_dim),
            text_editor(&dialog.message)
                .id(iced::widget::Id::new(COMMIT_MESSAGE))
                .placeholder("Descrivi la modifica (obbligatorio)…")
                .on_action(|action| Msg::Git(Edit::CommitMessage(action)))
                .height(Length::Fixed(90.0))
                .padding(Padding::from([6.0, 8.0])),
            text("File da includere:").size(12).color(c.text_dim),
            scrollable(files).height(Length::Fixed(200.0)),
            row![
                Space::new().width(Length::Fill),
                confirm,
                settings_button(c, "Annulla", Msg::Git(Edit::CommitCancel)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        ]
        .spacing(8),
    )
    .width(Length::Fixed(560.0))
    .padding(Padding::from(20))
    .style(move |_| overlay_style(c, dark));
    centered(panel, Msg::Git(Edit::CommitCancel))
}

/// Risolutore di conflitti: i blocchi «mio» / «loro» con le scelte rapide.
pub fn conflict_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(dialog) = &state.git_conflict else {
        return Space::new().into();
    };
    let ours_color = c.success;
    let theirs_color = c.info;
    let code = |lines: &[String], color: Color| {
        container(
            text(if lines.is_empty() {
                "(vuoto)".to_string()
            } else {
                lines.concat().trim_end_matches(['\n', '\r']).to_string()
            })
            .size(11)
            .font(Font::MONOSPACE)
            .color(c.text),
        )
        .padding(Padding::from([4.0, 6.0]))
        .width(Length::FillPortion(1))
        .style(move |_| container::Style {
            background: Some(Background::Color(Color { a: 0.14, ..color })),
            border: iced::Border {
                color: Color { a: 0.5, ..color },
                width: 1.0,
                radius: 3.0.into(),
            },
            ..Default::default()
        })
    };
    let mut hunks = column![].spacing(10);
    for (index, hunk) in dialog.hunks.iter().enumerate() {
        let label = |what: &str, name: &str, color: Color| {
            text(format!("{what}: {name}")).size(10).color(color)
        };
        hunks = hunks.push(
            column![
                text(format!(
                    "Blocco {} · righe {}–{}",
                    index + 1,
                    hunk.start + 1,
                    hunk.end + 1
                ))
                .size(11)
                .color(c.text_dim),
                row![
                    column![
                        label("Mio", &hunk.ours_label, ours_color),
                        code(&hunk.ours, ours_color)
                    ]
                    .spacing(2)
                    .width(Length::FillPortion(1)),
                    column![
                        label("Loro", &hunk.theirs_label, theirs_color),
                        code(&hunk.theirs, theirs_color)
                    ]
                    .spacing(2)
                    .width(Length::FillPortion(1)),
                ]
                .spacing(8),
                row![
                    tip(
                        c,
                        dynamic_button(
                            c,
                            "Tieni mio",
                            Msg::Git(Edit::ConflictResolve(index, gitview::Resolution::Ours)),
                        ),
                        "Tiene la versione del tuo ramo per questo blocco",
                    ),
                    tip(
                        c,
                        dynamic_button(
                            c,
                            "Tieni loro",
                            Msg::Git(Edit::ConflictResolve(index, gitview::Resolution::Theirs)),
                        ),
                        "Tiene la versione in arrivo per questo blocco",
                    ),
                    tip(
                        c,
                        dynamic_button(
                            c,
                            "Entrambi",
                            Msg::Git(Edit::ConflictResolve(index, gitview::Resolution::Both)),
                        ),
                        "Tiene entrambe le versioni, la tua prima",
                    ),
                ]
                .spacing(6),
            ]
            .spacing(4),
        );
    }
    // Altezza fissa: scegliendo un blocco il dialogo non deve rimpicciolirsi
    // e spostare i pulsanti sotto il puntatore.
    let body: Element<'_, Msg> = if let Some(proposal) = &dialog.ai_proposal {
        column![
            text("Proposta dell'AI (file unito):")
                .size(12)
                .color(c.text_dim),
            scrollable(
                container(
                    text(proposal.clone())
                        .size(11)
                        .font(Font::MONOSPACE)
                        .color(c.text)
                )
                .padding(Padding::from([4.0, 6.0]))
                .width(Length::Fill)
            )
            .height(Length::Fixed(292.0)),
        ]
        .spacing(4)
        .into()
    } else if dialog.hunks.is_empty() {
        container(
            text("Tutti i blocchi sono risolti: salva per segnare il file come risolto.")
                .size(12)
                .color(c.text),
        )
        .height(Length::Fixed(320.0))
        .into()
    } else {
        scrollable(hunks).height(Length::Fixed(320.0)).into()
    };
    let ai_row: Element<'_, Msg> = if dialog.ai_proposal.is_some() {
        row![
            dynamic_button(c, "✓ Accetta proposta", Msg::Git(Edit::ConflictAiAccept)),
            dynamic_button(c, "Scarta", Msg::Git(Edit::ConflictAiDiscard)),
        ]
        .spacing(6)
        .into()
    } else if dialog.ai_busy {
        text("⟳ L'AI sta risolvendo il conflitto…")
            .size(12)
            .color(c.text_dim)
            .into()
    } else {
        tip(
            c,
            dynamic_button(c, "✨ Risolvi con AI", Msg::Git(Edit::ConflictAiResolve)),
            "Chiede all'AI di proporre il file già unito",
        )
    };
    let save: Element<'_, Msg> = if dialog.hunks.is_empty() && dialog.ai_proposal.is_none() {
        settings_button(c, "Salva e segna risolto", Msg::Git(Edit::ConflictSave))
    } else {
        text("Salva e segna risolto")
            .size(13)
            .color(c.text_dim)
            .into()
    };
    let panel = container(
        column![
            text(format!("Conflitti in {}", dialog.path))
                .size(18)
                .color(c.text),
            text(if dialog.ai_status.is_empty() {
                format!("{} blocchi da risolvere", dialog.hunks.len())
            } else {
                format!(
                    "{} blocchi da risolvere · {}",
                    dialog.hunks.len(),
                    dialog.ai_status
                )
            })
            .size(12)
            .color(c.text_dim),
            body,
            row![
                tip(
                    c,
                    dynamic_button(
                        c,
                        "Tutti miei",
                        Msg::Git(Edit::ConflictAll(gitview::Resolution::Ours)),
                    ),
                    "Tiene la tua versione in tutti i blocchi",
                ),
                tip(
                    c,
                    dynamic_button(
                        c,
                        "Tutti loro",
                        Msg::Git(Edit::ConflictAll(gitview::Resolution::Theirs)),
                    ),
                    "Tiene la versione in arrivo in tutti i blocchi",
                ),
                ai_row,
                tip(
                    c,
                    dynamic_button(c, "Chiedi nel pannello AI", Msg::Git(Edit::ConflictAi)),
                    "Apre il pannello AI con il conflitto già scritto"
                ),
                tip(
                    c,
                    dynamic_button(c, "Apri nell'editor", Msg::Git(Edit::ConflictEditor)),
                    "Apre il file in conflitto nell'editor per risolverlo a mano"
                ),
            ]
            .spacing(6)
            .wrap(),
            row![
                Space::new().width(Length::Fill),
                save,
                settings_button(c, "Chiudi", Msg::Git(Edit::ConflictClose)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        ]
        .spacing(10),
    )
    .width(Length::Fixed(760.0))
    .padding(Padding::from(20))
    .style(move |_| overlay_style(c, dark));
    centered(panel, Msg::Git(Edit::ConflictClose))
}

/// Conferma «Annulla modifiche» (non recuperabile).
pub fn discard_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(path) = &state.git_discard else {
        return Space::new().into();
    };
    let panel = container(
        column![
            text("Git").size(18).color(c.text),
            text(format!(
                "Annullare le modifiche a «{path}»?\nL'operazione non è recuperabile."
            ))
            .size(13)
            .color(c.text),
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Sì", Msg::Git(Edit::DiscardConfirm)),
                settings_button(c, "No", Msg::Git(Edit::DiscardCancel)),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(440.0))
    .padding(Padding::from(20))
    .style(move |_| overlay_style(c, dark));
    centered(panel, Msg::Git(Edit::DiscardCancel))
}

/// Dialogo «Configura utente e token» (`_CredentialsDialog` upstream).
pub fn credentials_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(credentials) = &state.git_credentials else {
        return Space::new().into();
    };
    let field = |label: &'static str, value: &str, index: u8, secret: bool| {
        row![
            text(label)
                .size(12)
                .color(c.text)
                .width(Length::Fixed(120.0)),
            text_input("", value)
                .secure(secret && !credentials.reveal)
                .style(qt_line_edit_style(c))
                .on_input(move |value| Msg::Git(Edit::CredentialsField(index, value)))
                .padding(Padding::from([5.0, 8.0])),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center)
    };
    let panel = container(
        column![
            text("Credenziali Git").size(20).color(c.text),
            text("Identità").size(12).color(c.text_dim),
            field("Nome", &credentials.name, 0, false),
            field("Email", &credentials.email, 1, false),
            text("GitHub Personal Access Token")
                .size(12)
                .color(c.text_dim),
            field("Token", &credentials.github, 2, true),
            text("GitLab Personal Access Token")
                .size(12)
                .color(c.text_dim),
            field("Token", &credentials.gitlab, 3, true),
            text("I token restano nel file segreti (permessi 0600), mai nelle impostazioni.")
                .size(11)
                .color(c.text_dim),
            row![
                dynamic_button(
                    c,
                    if credentials.reveal {
                        "☑ Mostra token"
                    } else {
                        "☐ Mostra token"
                    },
                    Msg::Git(Edit::CredentialsReveal),
                ),
                Space::new().width(Length::Fill),
                settings_button(c, "Salva", Msg::Git(Edit::CredentialsSave)),
                settings_button(c, "Annulla", Msg::Git(Edit::CredentialsCancel)),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
        ]
        .spacing(8),
    )
    .width(Length::Fixed(520.0))
    .padding(Padding::from(20))
    .style(move |_| overlay_style(c, dark));
    centered(panel, Msg::Git(Edit::CredentialsCancel))
}

/// Conferma per azioni Git distruttive (elimina branca, annulla merge/rebase).
pub fn confirm_overlay(state: &State) -> Element<'_, Msg> {
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let Some(confirm) = &state.git_panel.confirm else {
        return Space::new().into();
    };
    let message = match confirm {
        Confirm::DeleteBranch { name, force: true } => format!(
            "Eliminare forzatamente la branca «{name}»?\nLe modifiche non unite andranno perse."
        ),
        Confirm::DeleteBranch { name, force: false } => format!("Eliminare la branca «{name}»?"),
        Confirm::AbortPending(gitview::Pending::Merge) => {
            "Annullare il merge in corso?\nLe modifiche non salvate andranno perse.".to_string()
        }
        Confirm::AbortPending(gitview::Pending::Rebase) => {
            "Annullare il rebase in corso?\nLe modifiche non salvate andranno perse.".to_string()
        }
    };
    let panel = container(
        column![
            text("Git").size(18).color(c.text),
            text(message).size(13).color(c.text),
            row![
                Space::new().width(Length::Fill),
                settings_button(c, "Sì", Msg::Git(Edit::ConfirmAccept)),
                settings_button(c, "No", Msg::Git(Edit::ConfirmCancel)),
            ]
            .spacing(8),
        ]
        .spacing(12),
    )
    .width(Length::Fixed(460.0))
    .padding(Padding::from(20))
    .style(move |_| overlay_style(c, dark));
    centered(panel, Msg::Git(Edit::ConfirmCancel))
}

fn centered<'a>(panel: iced::widget::Container<'a, Msg>, outside: Msg) -> Element<'a, Msg> {
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
    )
    .on_press(outside)
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_url_follows_upstream_rules() {
        assert_eq!(
            gitview::web_url("git@github.com:buzzqw/OxiPad.git", "master", "docs/a.md").as_deref(),
            Some("https://github.com/buzzqw/OxiPad/blob/master/docs/a.md")
        );
        assert_eq!(
            gitview::web_url("https://gitlab.com/x/y.git", "dev", "f").as_deref(),
            Some("https://gitlab.com/x/y/-/blob/dev/f")
        );
        assert_eq!(gitview::web_url("/srv/repo.git", "m", "f"), None);
    }

    #[test]
    fn status_filter_matches_path_case_insensitively() {
        let entries = vec![
            gitview::RepoEntry {
                path: "src/main.rs".into(),
                orig_path: None,
                staged: ' ',
                unstaged: 'M',
            },
            gitview::RepoEntry {
                path: "docs/readme.md".into(),
                orig_path: None,
                staged: '?',
                unstaged: '?',
            },
        ];
        let visible = visible_entries(&entries, "MAIN");
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].path, "src/main.rs");
        assert_eq!(visible_entries(&entries, "  ").len(), 2);
        assert!(visible_entries(&entries, "assente").is_empty());
    }

    #[test]
    fn log_lines_parse() {
        let out = "abc123\u{1f}abc\u{1f}2026-12-13 10:00\u{1f}Ada\u{1f}Primo commit\n";
        let log = gitview::parse_log(out);
        assert_eq!(log.len(), 1);
        assert_eq!(log[0].short, "abc");
        assert_eq!(log[0].message, "Primo commit");
    }

    #[test]
    fn ai_resolution_is_validated_before_being_proposed() {
        let original = "a\n<<<<<<< HEAD\nx\n=======\ny\n>>>>>>> f\nz\n";
        // Blocco di codice: si prende il contenuto e si ripristina il newline finale.
        let ok = clean_ai_resolution("Ecco:\n```\na\nx\ny\nz\n```\n", original).unwrap();
        assert_eq!(ok, "a\nx\ny\nz\n");
        let no_newline = clean_ai_resolution("```text\na\nxy\nz\n```", original).unwrap();
        assert!(no_newline.ends_with('\n'));
        // Marcatori residui, risposta vuota: scartate.
        assert!(
            clean_ai_resolution("```\n<<<<<<< HEAD\nx\n=======\ny\n>>>>>>> f\n```", original)
                .is_err()
        );
        assert!(clean_ai_resolution("   ", original).is_err());
    }

    #[test]
    fn stop_scan_invalidates_the_pending_generation() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("git-stop-scan");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        state.git_panel.scanning = true;
        state.git_panel.scan_generation = 4;
        let _ = update(&mut state, Edit::StopScan);
        assert!(!state.git_panel.scanning);
        assert_eq!(state.git_panel.scan_generation, 5);
    }
}
