# Quillmend

System-wide AI autocorrect for Windows. Select text in any app, press the hotkey (default `Ctrl+Alt+Space`), and the text is replaced with a corrected version. With nothing selected, Quillmend fixes the text before the caret on the current line.

See [SPEC.md](SPEC.md) for the full plan. This is Phase 1 (hotkey fix).

## Requirements

- Windows 10/11 with WebView2 (preinstalled on Windows 11)
- Node.js 18+
- Rust (stable, MSVC toolchain) via rustup
- Visual Studio 2022 Build Tools with the "Desktop development with C++" workload
- An Anthropic API key

## Run

```bash
npm install
npm run dev
```

Quillmend starts in the system tray. On first run the settings window opens. Paste your API key there and click Save. The key is stored in Windows Credential Manager.

## Build an installer

```bash
npm run build
```

The NSIS installer is written to `src-tauri/target/release/bundle/nsis/`.

## Test

```bash
cd src-tauri && cargo test
```

## Layout

| Path | What |
|---|---|
| `src-tauri/src/lib.rs` | App setup, tray menu, hotkey registration, commands for the settings UI |
| `src-tauri/src/fix.rs` | Hotkey flow: copy selection, call AI, paste result, restore clipboard |
| `src-tauri/src/ai.rs` | Anthropic Messages API call and the "change too large" guard |
| `src-tauri/src/input.rs` | Win32 `SendInput` key presses (Ctrl+C, Ctrl+V, Shift+Home) |
| `src-tauri/src/settings.rs` | `settings.json` in the app config dir; API key in Credential Manager |
| `ui/` | Settings window (plain HTML/JS, no bundler) |

## Privacy

Quillmend does not log keystrokes. Only the text you select (or the current line) is sent to the Anthropic API when you press the hotkey.

## License

[MIT](LICENSE)
