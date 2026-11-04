# Quillmend — Product & Technical Spec

System-wide AI autocorrect for Windows. Fixes typos as you type in any app, and offers AI grammar fixes on demand.

## Decisions

| Area | Choice |
|---|---|
| Scope | System-wide (every app), Windows first |
| AI | Cloud LLM (Claude Haiku 5.5, `claude-haiku-5-5`), pluggable backend |
| Language | English first |
| Distribution | Public: signed installer, auto-update |
| Stack | Tauri 2 (Rust core + web UI for settings/overlay) |

**Why Tauri:** small installer (~10 MB), Rust `windows` crate covers keyboard hooks, UI Automation and SendInput, built-in updater and signing, and a later macOS port reuses the UI.

## Features by phase

### Phase 1 — MVP: hotkey fix
- Tray app, launches at login.
- Global hotkey (default `Ctrl+Alt+Space`): copy selection, send to AI, paste fixed text back.
- Clipboard is saved before and restored after.
- If nothing is selected, fix the current sentence/line (select it via `Shift+Home`).
- Settings window: hotkey, API key, on/off.

### Phase 2 — Live typo correction (no AI, local)
- Low-level keyboard hook (`WH_KEYBOARD_LL`) keeps a buffer of the current word.
- On word boundary (space, punctuation, Enter), check the word with SymSpell + English frequency dictionary.
- Replace only high-confidence fixes (edit distance 1, strong frequency gap): send backspaces + corrected word via `SendInput`.
- **Instant undo:** Backspace right after a fix restores the original word and adds it to the user dictionary.
- Budget: < 5 ms per word.

### Phase 3 — AI sentence suggestions
- On typing pause (~800 ms) after sentence end, read the surrounding text via UI Automation (`TextPattern`).
- Send it to the AI and show a small overlay near the caret with the suggestion.
- `Tab` accepts, `Esc` dismisses. Never auto-replaces.
- Cancel the in-flight request on new keystrokes.

### Phase 4 — Personalization
- User dictionary (names, slang, jargon).
- Learn from undone fixes and dismissed suggestions.
- Per-app allow/deny list.
- Tone presets (casual / professional).

## Architecture

```
┌──────────────── Rust core ────────────────┐
│ KeyboardHook ─► WordBuffer ─► TypoEngine  │──► Replacer (SendInput)
│      │                         (SymSpell) │
│      └─► PauseDetector ─► ContextReader   │
│                           (UI Automation) │
│                                 │         │
│                           AiClient ──────────► Cloud API
│ AppFilter · UserDict · Settings · Updater │
└──────────────────┬────────────────────────┘
                   │ Tauri IPC
        ┌──────────▼──────────┐
        │ Web UI: tray menu,  │
        │ settings, overlay   │
        └─────────────────────┘
```

- Hook thread stays minimal: push key events to a channel, return at once. All work happens on worker threads.
- AI calls are async with a timeout (~3 s) and cancellation.

## AI design

- System prompt: "Fix spelling and grammar only. Keep meaning, tone, formatting and line breaks. Return only the corrected text." Plus few-shot examples.
- If the output differs too much from the input (large edit ratio), discard it. Guards against rewrites.
- Short inputs only (sentence or paragraph), to keep latency and cost low.

### API key and billing (sharing)
- **v1: bring your own key.** User pastes an API key; stored in Windows Credential Manager, never in plain files.
- **Later: hosted proxy.** Small backend holds the key, adds accounts, rate limits and a subscription. Needed for non-technical users.

## Safety and privacy

- Never log or store keystrokes. Buffer holds only the current word/sentence in memory.
- Skip password fields (UIA `IsPassword`) and elevated/secure desktops.
- Default deny list: terminals, code editors, games, remote-desktop clients.
- Only text sent to the AI leaves the machine. State this clearly in onboarding and the privacy policy.
- Global pause toggle in the tray, plus a visible "Quillmend is active" indicator.

## Distribution

- MSI/NSIS installer via Tauri bundler.
- Code-signing certificate required: unsigned keyboard-hook apps get flagged by SmartScreen and antivirus.
- Tauri updater with signed update manifests, hosted on GitHub Releases.
- Later: Microsoft Store listing.

## Known hard problems

- Replacing text reliably across apps (Electron, browsers, Office, UWP each behave differently).
- Apps that ignore `SendInput` or block UI Automation.
- Non-QWERTY layouts and dead keys. IME input: disable while IME is composing.
- Caret position for the overlay in apps that don't expose it.

## Open items

- Name: Quillmend (replaced Corrivo, which collides with US trademark 90678115; see `NAME-CHECK-corrivo.md`, `NAME-SHORTLIST.md`). UK IPO, EUIPO and WIPO searches done by hand on 2026-11-04: no conflicts. No website or domain for now: Quillmend is shared through GitHub.
- Pricing model for the hosted proxy.
- Telemetry: opt-in only, counts only (fixes accepted/undone), no text.
