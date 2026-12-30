![Smena — ghbdtn → привет, руддщ → hello](docs/smena.svg)

# Smena · Смена

[Русский](README.md) · **English** · [Download for Windows x64](https://github.com/Valox10201/Smena/releases/latest/download/Smena-Windows-x64.zip) · [Licensing](#licensing)

**Smena is an open-source, offline alternative to Punto Switcher for Windows 10 and 11.** It lives in the system tray and corrects words typed with the wrong Russian or English keyboard layout. Type `ghbdtn` and press Space to get `привет`. With the Russian layout active, `руддщ` becomes `hello`.

**Text stays on your computer.** Smena checks words against 1,894,603 entries embedded in the executable. It works without an internet connection, keeps no typing diary and does not monitor the clipboard.

## Licensing

Businesses can use, modify and distribute Smena free of charge. When distributing copies, keep the copyright and license notices, including the `LICENSE` file and the `licenses` directory supplied with the release.

| Component | License |
| --- | --- |
| Original Smena code | [MIT](LICENSE) |
| Russian word list by [Danakt Frost](https://github.com/danakt/russian-words) | [MIT](licenses/danakt.txt) |
| English word list from [dwyl/english-words](https://github.com/dwyl/english-words) | [The Unlicense](licenses/dwyl.txt) |
| Cargo dependencies in the Windows x64 build | MIT option, plus [Unicode-3.0](https://www.unicode.org/license.txt) for `unicode-ident` |

[SOURCES.md](SOURCES.md) lists the upstream sources, SHA-256 checksums and preprocessing steps in Russian. The release includes notices for Rust libraries and dependencies. Licensing information for each word list comes from its maintainers. The origin of each individual entry has not been independently verified.

Smena is an independent implementation, unaffiliated with Yandex. It includes no code or dictionaries from Punto Switcher.

## Quick start

1. Enable the standard Russian and English (US) layouts in Windows. Extract the entire [release ZIP](https://github.com/Valox10201/Smena/releases/latest/download/Smena-Windows-x64.zip) into a permanent folder and run `Smena.exe` as a regular user.
2. Find **RU** or **EN** in the notification area. Check the hidden icons menu if needed. Try one of the examples above in a text field.
3. Left-click the icon to open settings. Launching the app again or using `Smena.exe --settings` does the same. The interface is in Russian. Choose **Сохранить** to save, or **Отмена** to discard edits.
4. Right-click the tray icon to pause (**Приостановить работу**), resume (**Возобновить работу**) or exit (**Выход**). Pausing removes input hooks and releases registered shortcuts. A grey language icon indicates that automatic layout correction is off. Snippet expansion has a separate switch.

Startup at sign-in, sound, accidental Caps Lock correction and the floating language indicator are off by default.

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| Pause | Undo the last supported automatic change within 12 seconds in the same field, with the cursor immediately after the replacement. Otherwise convert the selection or last word |
| Shift+Pause | Convert the selection between layouts |
| Alt+Pause | Invert the case of the selection or last word |
| Ctrl+Alt+T | Transliterate the selection or last word |
| Ctrl+Alt+Space | Toggle automatic layout correction |
| Ctrl+Alt+L | Switch the input language of the active window without editing text |

Change these under **Горячие клавиши**. If there is no Pause key, try F8. Clear a field to disable its shortcut. Windows reserves registered shortcuts while Smena is active.

## Rules and exceptions

- **Automatic correction** checks the last word after a single space. A recognized word keeps its original layout. If only the alternate spelling is recognized, Smena replaces it and can ask the active app to switch layouts. One- and two-letter words are skipped and three-letter words use a limited list.
- **Snippets** (**Автозамена**) expand after Space. Enter one rule per line, such as `brg=Best regards,`. Abbreviations are case-insensitive and can contain up to 48 characters without spaces. Each replacement can contain up to 400 characters on one line.
- **Exclusions** (**Исключения**) accept space-separated words, one executable name per line such as `editor.exe`, or a title fragment prefixed with an asterisk such as `*Bank`. Matching uses window titles, not URLs. An excluded application also skips manual text changes and language switching.
- **Preview** (**Проверка**) lets you try unsaved rules and convert text pasted from unsupported editors. Select the result and press Ctrl+C to copy it.

## Privacy and compatibility

Smena uses Windows keyboard and mouse hooks to detect spaces and cancel outdated operations. It does not reconstruct text from letter key events. It ignores simulated spaces for automatic correction. Windows UI Automation supplies up to 56 characters before the caret for a normal check. Undoing an expanded snippet may require a longer fragment. One recent supported automatic correction is held temporarily in memory for undo. Manual conversion accepts a single-line selection of up to 2,048 UTF-16 units. Replacements use SendInput.

Smena skips fields identified as passwords or read-only and skips checks when password status is unavailable. Detection depends on the editor. Exclude sensitive applications or pause Smena when needed. Several password managers, terminals and the Remote Desktop client are excluded by default.

Some web editors, elevated apps, remote sessions and fields without UI Automation TextPattern may not work. Corrections may be skipped if focus changes, typing continues or the editor responds slowly. Transliteration is approximate. Smena does not reproduce every Punto Switcher feature.

## Deployment

Settings are stored as plain JSON in `%APPDATA%\Smena\settings.json` and loaded at startup. Keep credentials and confidential information out of snippets. The optional startup entry is named `Smena` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. Disable startup and exit from the tray before moving or uninstalling the application.

The executable is unsigned. Verify the release checksum and test input hooks, shortcuts and editor compatibility in a pilot group before wider deployment. The archive includes `SHA256.txt` for the executable.

## Build from source

Tested with Rust 1.101.0 and the Windows x64 GNU toolchain. From the repository root, run the following in PowerShell.

```powershell
rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal
cargo +stable-gnu test --locked
cargo +stable-gnu build --release --locked
.\scripts\package.ps1
```

The executable is written to `target\release\smena.exe`. The packaging script checks the dictionary hashes, runs tests and bundles notices into `dist\Smena-Windows-x64.zip`. Word lists are already included. Once Cargo dependencies are cached, tests and builds support `--offline`.

For a manual test, run Smena and start `cargo +stable-gnu run --locked --example field`. Place the caret at the end of either of the first two fields, press Space, then Pause. Select the third field’s phrase and press Shift+Pause. The last two fields simulate password and read-only input.
