# 0006 — Desktop-first con gpui-kit (GPUI)

- **Stato**: superato da ADR-0007 (iced)
- **Data**: 2026-12-09
- **Decisori**: maintainer
- **Requisiti toccati**: `T1`, `T2`, `T3`, `P1`, `P2`, `P8`, `A1`–`A4`
- **Supera**: `ADR-0003` (TUI prima del desktop)
- **Chiude**: `D-04` (toolkit UI desktop)

## Contesto

L'ADR-0003 metteva la TUI prima del desktop per validare a basso costo il
contratto view-model. Il maintainer ha deciso di **saltare la Fase 2** e
puntare direttamente al desktop, scegliendo
[`gpui-kit`](https://github.com/longbridge/gpui-kit) (versione 0.13.0) come
libreria di componenti sopra **GPUI**, il framework GPU di Zed.

## Verifica delle licenze

| Componente | Licenza | Note |
|---|---|---|
| `gpui-kit` 0.13.0 | Apache-2.0 | `crates/kit/Cargo.toml` |
| `gpui-pre` 0.3.16 (GPUI) | Apache-2.0 | crate usato da gpui-kit; l'editor Zed è GPL-3 ma il framework pubblicato no |
| `gpui-base`, `gpui-component` | Apache-2.0 | stesse condizioni |

Compatibile con l'allowlist Apache-2.0 del progetto. `cargo-deny` va comunque
eseguito sul lockfile effettivo, perché le dipendenze transitive possono
cambiare.

## Decisione

1. Il primo frontend è **`oxi-desktop`**, costruito su `gpui-kit`.
2. La TUI (`oxi-tui`, ratatui) resta un frontend **opzionale successivo**, non
   un prerequisito.
3. Il contratto `oxi-ui-model` (comandi → snapshot → eventi) resta il confine
   tra core e frontend: `oxi-desktop` non parla direttamente con i crate di
   dominio.
4. GPUI viene pinnato a una versione esatta (`gpui-pre = 0.3.16`); gli
   aggiornamenti sono commit dedicati con build e test, non `cargo update`
   silenziosi.

## Conseguenze e rischi accettati

- **API in movimento**: GPUI è distribuito come snapshot settimanali; il pin
  esatto è obbligatorio.
- **Accessibilità e IME**: restano da verificare con il gate di D-04
  (accesskit, composizione CJK su Wayland/Windows); non si aggiungono alla
  fine.
- **WASM**: gpui-kit offre un backend web, ma va provato sul nostro contratto.
- **Toolkit irreversibile**: il costo di cambio resta 6–12 mesi-persona. La
  mitigazione è il contratto `oxi-ui-model`, non un'astrazione del toolkit.
- **Licenza**: verificata Apache-2.0; nessuna GPL statica.

## Verifica (gate desktop)

Prima di dichiarare il desktop pronto:

1. Una schermata reale (editor + tab + find) sul core Rust.
2. P1/P1b, P2 p99 e P8 misurati sulla stessa macchina di riferimento.
3. IME CJK e screen reader (`accesskit`) provati su Wayland e Windows.
4. Build CI su Linux, Windows MSVC e macOS senza patch locali.
5. `cargo-deny` verde con l'allowlist.

## Come si annulla

Costo alto ma non infinito: `oxi-ui-model` e i crate di dominio restano
indipendenti; una TUI o un secondo frontend possono riusare lo stesso
contratto. La scelta di GPUI non deve filtrare nei crate del core.
