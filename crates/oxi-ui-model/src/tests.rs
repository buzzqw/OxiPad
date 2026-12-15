use super::*;

fn p(name: &str) -> PathBuf {
    PathBuf::from(format!("/doc/{name}"))
}

/// Apre i file indicati in ordine e restituisce i loro id.
fn open(model: &mut Model, names: &[&str]) -> Vec<TabId> {
    let events = model.apply(Command::OpenPaths(names.iter().map(|n| p(n)).collect()));
    events
        .into_iter()
        .filter_map(|e| match e {
            Event::LoadRequested { tab, .. } => Some(tab),
            _ => None,
        })
        .collect()
}

fn ids(model: &Model) -> Vec<TabId> {
    model.snapshot().tabs.iter().map(|t| t.id).collect()
}

fn closed(events: &[Event]) -> Vec<TabId> {
    events
        .iter()
        .filter_map(|e| match e {
            Event::TabClosed { tab } => Some(*tab),
            _ => None,
        })
        .collect()
}

// ── Oracolo: tests/test_non_latex_reliability.py ────────────────────────────

/// `test_close_others_requests_every_close_and_keeps_current_tab` (riga 54).
#[test]
fn close_others_requests_every_close_and_keeps_current_tab() {
    let mut m = Model::default();
    let [first, current, last] = open(&mut m, &["first", "current", "last"])[..] else {
        panic!()
    };
    m.apply(Command::ActivateTab(current));

    let events = m.apply(Command::CloseOthers {
        keep: current,
        unsaved: UnsavedPolicy::Ask,
    });

    assert_eq!(closed(&events), vec![last, first]);
    assert_eq!(
        events.last(),
        Some(&Event::CloseFinished { completed: true })
    );
    assert_eq!(ids(&m), vec![current]);
    assert_eq!(m.snapshot().active, Some(current));
}

/// `test_close_all_closes_clean_tabs_and_stops_after_cancel` (riga 63).
#[test]
fn close_all_closes_clean_tabs_and_stops_after_cancel() {
    let mut m = Model::default();
    let [first, cancel, last] = open(&mut m, &["first", "cancel", "last"])[..] else {
        panic!()
    };
    m.apply(Command::ActivateTab(first));
    m.apply(Command::SetModified {
        tab: cancel,
        modified: true,
    });

    let events = m.apply(Command::CloseAll {
        unsaved: UnsavedPolicy::Ask,
    });
    // Richieste: "last" (pulito, chiuso) poi "cancel" (conferma).
    assert_eq!(
        events,
        vec![
            Event::TabClosed { tab: last },
            Event::ConfirmClose { tab: cancel }
        ]
    );
    assert_eq!(m.snapshot().pending_close, Some(cancel));

    let events = m.apply(Command::ResolveClose {
        tab: cancel,
        reply: CloseReply::Cancel,
    });
    assert_eq!(events, vec![Event::CloseFinished { completed: false }]);
    assert_eq!(ids(&m), vec![first, cancel]);
    assert_eq!(m.snapshot().pending_close, None);
    // Come la 2.3.0: il tab della richiesta annullata resta corrente.
    assert_eq!(m.snapshot().active, Some(cancel));
}

// ── Chiusura ────────────────────────────────────────────────────────────────

#[test]
fn close_others_cancel_restores_current() {
    let mut m = Model::default();
    let [a, b, c] = open(&mut m, &["a", "b", "c"])[..] else {
        panic!()
    };
    m.apply(Command::SetModified {
        tab: a,
        modified: true,
    });
    m.apply(Command::ActivateTab(b));
    let events = m.apply(Command::CloseOthers {
        keep: b,
        unsaved: UnsavedPolicy::Ask,
    });
    assert_eq!(
        events,
        vec![Event::TabClosed { tab: c }, Event::ConfirmClose { tab: a }]
    );
    // Durante la domanda il tab in questione è corrente.
    assert_eq!(m.snapshot().active, Some(a));
    m.apply(Command::ResolveClose {
        tab: a,
        reply: CloseReply::Cancel,
    });
    assert_eq!(ids(&m), vec![a, b]);
    assert_eq!(m.snapshot().active, Some(b));
}

#[test]
fn discard_continues_the_batch() {
    let mut m = Model::default();
    let [a, b, c] = open(&mut m, &["a", "b", "c"])[..] else {
        panic!()
    };
    for tab in [a, c] {
        m.apply(Command::SetModified {
            tab,
            modified: true,
        });
    }
    let events = m.apply(Command::CloseAll {
        unsaved: UnsavedPolicy::Ask,
    });
    assert_eq!(events, vec![Event::ConfirmClose { tab: c }]);
    let events = m.apply(Command::ResolveClose {
        tab: c,
        reply: CloseReply::Discard,
    });
    assert_eq!(
        events,
        vec![
            Event::TabClosed { tab: c },
            Event::TabClosed { tab: b },
            Event::ConfirmClose { tab: a },
        ]
    );
    let events = m.apply(Command::ResolveClose {
        tab: a,
        reply: CloseReply::Discard,
    });
    assert_eq!(
        events,
        vec![
            Event::TabClosed { tab: a },
            Event::CloseFinished { completed: true }
        ]
    );
    // `_keep_empty_tab`: resta un tab vuoto nuovo.
    let snap = m.snapshot();
    assert_eq!(snap.tabs.len(), 1);
    assert_eq!(snap.tabs[0].title, TabTitle::Untitled);
    assert!(snap.tabs[0].id > a && snap.tabs[0].id > c);
    assert_eq!(snap.active, Some(snap.tabs[0].id));
}

#[test]
fn close_all_with_discard_policy_never_asks() {
    let mut m = Model::new(Options {
        keep_empty_tab: false,
    });
    let [a, b] = open(&mut m, &["a", "b"])[..] else {
        panic!()
    };
    m.apply(Command::SetModified {
        tab: a,
        modified: true,
    });
    let events = m.apply(Command::CloseAll {
        unsaved: UnsavedPolicy::Discard,
    });
    assert_eq!(closed(&events), vec![b, a]);
    let snap = m.snapshot();
    assert!(snap.tabs.is_empty());
    assert_eq!(snap.active, None);
    assert!(snap.mru.is_empty());
}

#[test]
fn close_single_modified_asks_without_activating() {
    let mut m = Model::default();
    let [a, b] = open(&mut m, &["a", "b"])[..] else {
        panic!()
    };
    m.apply(Command::SetModified {
        tab: a,
        modified: true,
    });
    let events = m.apply(Command::CloseTab {
        tab: a,
        unsaved: UnsavedPolicy::Ask,
    });
    assert_eq!(events, vec![Event::ConfirmClose { tab: a }]);
    assert_eq!(m.snapshot().active, Some(b));
    let events = m.apply(Command::ResolveClose {
        tab: a,
        reply: CloseReply::Discard,
    });
    assert_eq!(
        events,
        vec![
            Event::TabClosed { tab: a },
            Event::CloseFinished { completed: true }
        ]
    );
    assert_eq!(ids(&m), vec![b]);
}

#[test]
fn close_unknown_tab_reports_failure() {
    let mut m = Model::default();
    let events = m.apply(Command::CloseTab {
        tab: TabId(99),
        unsaved: UnsavedPolicy::Ask,
    });
    assert_eq!(events, vec![Event::CloseFinished { completed: false }]);
}

#[test]
fn commands_are_ignored_while_confirmation_is_pending() {
    let mut m = Model::default();
    let [a, b] = open(&mut m, &["a", "b"])[..] else {
        panic!()
    };
    m.apply(Command::SetModified {
        tab: b,
        modified: true,
    });
    m.apply(Command::CloseTab {
        tab: b,
        unsaved: UnsavedPolicy::Ask,
    });
    let before = m.snapshot();
    assert!(m.apply(Command::ActivateTab(a)).is_empty());
    assert!(m.apply(Command::NewUntitled).is_empty());
    // Risposta per un tab diverso da quello in attesa: ignorata.
    assert!(
        m.apply(Command::ResolveClose {
            tab: a,
            reply: CloseReply::Discard
        })
        .is_empty()
    );
    assert!(Arc::ptr_eq(&before, &m.snapshot()));
}

/// Il salvataggio dalla conferma deve poter spegnere `modified` e
/// assegnare il percorso mentre l'attesa è ancora aperta: sono i due
/// comandi con cui il desktop registra l'esito di «Salva».
#[test]
fn save_sync_passes_while_confirmation_is_pending() {
    let mut m = Model::default();
    let [a] = open(&mut m, &["a"])[..] else {
        panic!()
    };
    m.apply(Command::SetModified {
        tab: a,
        modified: true,
    });
    m.apply(Command::CloseTab {
        tab: a,
        unsaved: UnsavedPolicy::Ask,
    });
    m.apply(Command::SetModified {
        tab: a,
        modified: false,
    });
    m.apply(Command::SetPath {
        tab: a,
        path: PathBuf::from("salvato.txt"),
    });
    let snap = m.snapshot();
    let tab = &snap.tabs[0];
    assert!(!tab.modified, "SetModified deve passare durante l'attesa");
    assert_eq!(
        tab.path.as_deref(),
        Some(Path::new("salvato.txt")),
        "SetPath deve passare durante l'attesa"
    );
    // La conferma resta aperta e risolvibile.
    let events = m.apply(Command::ResolveClose {
        tab: a,
        reply: CloseReply::Discard,
    });
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::TabClosed { tab: t } if *t == a))
    );
}

#[test]
fn closing_active_tab_selects_right_then_left() {
    let mut m = Model::new(Options {
        keep_empty_tab: false,
    });
    let [a, b, c] = open(&mut m, &["a", "b", "c"])[..] else {
        panic!()
    };
    m.apply(Command::ActivateTab(b));
    m.apply(Command::CloseTab {
        tab: b,
        unsaved: UnsavedPolicy::Ask,
    });
    assert_eq!(m.snapshot().active, Some(c)); // SelectRightTab
    m.apply(Command::CloseTab {
        tab: c,
        unsaved: UnsavedPolicy::Ask,
    });
    assert_eq!(m.snapshot().active, Some(a)); // nessun tab a destra
    m.apply(Command::CloseTab {
        tab: a,
        unsaved: UnsavedPolicy::Ask,
    });
    assert_eq!(m.snapshot().active, None);
}

// ── Apertura e MRU ──────────────────────────────────────────────────────────

#[test]
fn new_tabs_append_and_become_current() {
    let mut m = Model::default();
    assert!(m.apply(Command::NewUntitled).is_empty());
    let [a] = open(&mut m, &["a.tex"])[..] else {
        panic!()
    };
    let snap = m.snapshot();
    assert_eq!(snap.tabs.len(), 2);
    assert_eq!(snap.tabs[0].title, TabTitle::Untitled);
    assert_eq!(snap.tabs[0].path, None);
    assert_eq!(snap.tabs[1].title, TabTitle::Name("a.tex".into()));
    assert_eq!(snap.tabs[1].path, Some(p("a.tex")));
    assert_eq!(snap.active, Some(a));
}

#[test]
fn already_open_path_activates_instead_of_duplicating() {
    let mut m = Model::default();
    let [a, _b] = open(&mut m, &["a", "b"])[..] else {
        panic!()
    };
    let events = m.apply(Command::OpenPaths(vec![p("a"), p("c"), p("c")]));
    assert_eq!(
        events.len(),
        1,
        "solo c viene caricato, una volta: {events:?}"
    );
    let Event::LoadRequested { tab: c, .. } = events[0] else {
        panic!()
    };
    assert_eq!(ids(&m).len(), 3);
    assert_eq!(m.snapshot().active, Some(c));
    assert_eq!(&m.snapshot().mru[..2], &[c, a]);
}

#[test]
fn mru_puts_current_first_and_drops_closed_tabs() {
    let mut m = Model::default();
    let [a, b, c] = open(&mut m, &["a", "b", "c"])[..] else {
        panic!()
    };
    assert_eq!(&*m.snapshot().mru, &[c, b, a]);
    m.apply(Command::ActivateTab(a));
    assert_eq!(&*m.snapshot().mru, &[a, c, b]);
    // Ctrl+Tab nel primo spike: il secondo dell'MRU.
    m.apply(Command::ActivateMru(1));
    assert_eq!(m.snapshot().active, Some(c));
    assert_eq!(&*m.snapshot().mru, &[c, a, b]);
    m.apply(Command::ActivateMru(1));
    assert_eq!(m.snapshot().active, Some(a));
    m.apply(Command::CloseTab {
        tab: c,
        unsaved: UnsavedPolicy::Ask,
    });
    assert_eq!(&*m.snapshot().mru, &[a, b]);
    // Indice fuori intervallo: nessun effetto.
    let before = m.snapshot();
    m.apply(Command::ActivateMru(5));
    assert!(Arc::ptr_eq(&before, &m.snapshot()));
}

#[test]
fn closing_active_tab_moves_successor_to_mru_head() {
    let mut m = Model::default();
    let [a, b, c] = open(&mut m, &["a", "b", "c"])[..] else {
        panic!()
    };
    m.apply(Command::ActivateTab(a));
    // MRU: a, c, b. Chiudendo a, Qt seleziona b (destra) che va in testa.
    m.apply(Command::CloseTab {
        tab: a,
        unsaved: UnsavedPolicy::Ask,
    });
    assert_eq!(&*m.snapshot().mru, &[b, c]);
}

#[test]
fn never_activated_tabs_follow_in_tab_order() {
    // Con i soli comandi pubblici ogni tab viene attivato alla creazione;
    // la coda di `mru_widgets` si verifica sullo stato interno.
    let mut m = Model::default();
    let [a, b, c] = open(&mut m, &["a", "b", "c"])[..] else {
        panic!()
    };
    m.mru = vec![b];
    assert_eq!(m.mru_order(), vec![b, a, c]);
}

// ── Versioni ────────────────────────────────────────────────────────────────

#[test]
fn versions_are_monotonic_and_per_section() {
    let mut m = Model::default();
    let s0 = m.snapshot();
    assert_eq!(s0.seq, SnapshotSeq(0));

    let [a, b] = open(&mut m, &["a", "b"])[..] else {
        panic!()
    };
    let s1 = m.snapshot();
    assert_eq!(s1.seq, SnapshotSeq(1));
    assert!(s1.versions.tabs > s0.versions.tabs);
    assert!(s1.versions.mru > s0.versions.mru);
    assert_eq!(s1.versions.close, s0.versions.close);

    // Solo il tab attivo cambia: versione `tabs` invariata.
    m.apply(Command::ActivateTab(a));
    let s2 = m.snapshot();
    assert_eq!(s2.seq, SnapshotSeq(2));
    assert_eq!(s2.versions.tabs, s1.versions.tabs);
    assert!(s2.versions.mru > s1.versions.mru);

    // Solo lo stato "modificato": versione `mru` invariata.
    m.apply(Command::SetModified {
        tab: b,
        modified: true,
    });
    let s3 = m.snapshot();
    assert!(s3.versions.tabs > s2.versions.tabs);
    assert_eq!(s3.versions.mru, s2.versions.mru);
    assert!(s3.tabs[1].modified);

    // Comandi senza effetto: stesso snapshot (stesso Arc, stessa seq).
    m.apply(Command::ActivateTab(a));
    m.apply(Command::SetModified {
        tab: b,
        modified: true,
    });
    m.apply(Command::ActivateTab(TabId(999)));
    assert!(Arc::ptr_eq(&s3, &m.snapshot()));

    // Conferma in attesa: cambia la sezione `close`.
    m.apply(Command::CloseTab {
        tab: b,
        unsaved: UnsavedPolicy::Ask,
    });
    let s4 = m.snapshot();
    assert!(s4.versions.close > s3.versions.close);
    assert_eq!(s4.versions.tabs, s3.versions.tabs);
    assert!(s4.seq > s3.seq);
}

#[test]
fn tab_ids_are_never_reused() {
    let mut m = Model::new(Options {
        keep_empty_tab: false,
    });
    let [a] = open(&mut m, &["a"])[..] else {
        panic!()
    };
    m.apply(Command::CloseTab {
        tab: a,
        unsaved: UnsavedPolicy::Ask,
    });
    let [a2] = open(&mut m, &["a"])[..] else {
        panic!()
    };
    assert!(a2 > a);
}

#[test]
fn snapshot_is_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Snapshot>();
    assert_send_sync::<Arc<Snapshot>>();
    fn assert_send<T: Send>() {}
    assert_send::<Model>();
}

#[test]
fn set_path_updates_title_and_keeps_state() {
    let mut m = Model::new(Options::default());
    m.apply(Command::NewUntitled);
    let tab = m.snapshot().active.unwrap();
    m.apply(Command::SetModified {
        tab,
        modified: true,
    });
    m.apply(Command::SetPath {
        tab,
        path: PathBuf::from("/tmp/nuovo.tex"),
    });
    let snapshot = m.snapshot();
    let entry = snapshot.tabs.iter().find(|entry| entry.id == tab).unwrap();
    assert_eq!(entry.path.as_deref(), Some(Path::new("/tmp/nuovo.tex")));
    assert!(matches!(entry.title, TabTitle::Name(_)));
    assert!(entry.modified);
}

#[test]
fn move_tab_reorders_without_changing_the_current_one() {
    let mut m = Model::default();
    let [a, b, c] = open(&mut m, &["a", "b", "c"])[..] else {
        panic!()
    };
    m.apply(Command::ActivateTab(b));
    m.apply(Command::MoveTab { tab: a, index: 2 });
    let order: Vec<TabId> = m.snapshot().tabs.iter().map(|tab| tab.id).collect();
    assert_eq!(order, [b, c, a]);
    assert_eq!(m.snapshot().active, Some(b));
    m.apply(Command::MoveTab { tab: c, index: 99 });
    let order: Vec<TabId> = m.snapshot().tabs.iter().map(|tab| tab.id).collect();
    assert_eq!(order, [b, a, c]);
}
