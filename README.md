# magic-numpad-keys

A small Windows app for the Apple Magic Keyboard with Numeric Keypad (A1843). It runs next to Apple's KeyMagic2 driver and adds the keys that driver leaves out. F13-F15 send Print Screen, Scroll Lock and Pause. F16-F19 open Explorer, Calculator, Notepad and Task Manager. Function Lock swaps F7-F12 with their media keys. You can change or turn off each of these.

It sits in the tray. Double-click the icon to see the keyboard live, look up what each key does and change settings.

![The app with option and F13 held](docs/ui/images/app-live.png)

This folder in WSL is the editable source. The working install lives in `%LOCALAPPDATA%\MagicKeyboardA1843` on Windows. A build never touches it. Only `make install` and `make rollback` do.

## Current machine

- The keyboard is on Bluetooth with the Microsoft-signed Apple KeyMagic2 6.1.7600.0 driver from Boot Camp package 002-34411.
- The driver handles Fn. `OSXFnBehavior` is 0. The helper only sees the keys the driver sends.
- The driver turns F14 into Print Screen, F15 into Scroll Lock and F16 into Pause (`Keymap` in its `Keymagic2.inf`). The helper turns those back into F14-F16 when they come from this keyboard, and then applies your mapping. If you turn one of these mappings off, you get the driver's key.
- Battery reading is confirmed under the Apple driver.
- Fn combos still need a check by hand on the keyboard.

## Files

| Path | What it is |
| --- | --- |
| `src/` | The app, in Rust. Everything outside `src/win/` is plain logic with tests. `src/win/` talks to Windows. |
| `assets/`, `build.rs` | Icons, manifest and version, added to the exe. |
| `MagicNumpadKeys.cs`, `MagicNumpadKeysTests.cs` | The previous version, in C#. No longer built. Can go once the new one has passed the key checks. |
| `setup/` | Enable and restore launchers and instructions for this PC. Kept for reference. |
| `tools/` | The scripts behind `make`. `winbuild.sh` builds and tests, `live.sh` checks and updates the installed copy, `shots.sh` runs a development copy and takes pictures of it. |
| [Keyboard view](docs/ui/README.md) | Design guide and screenshots. Open [the interactive prototype](docs/ui/index.html) locally to try live keys, mappings and input sources. |
| `CLAUDE.md` | Notes for working on this code with Claude Code. |
| `local/` | The Windows linker and other local tools. Ignored by Git. |
| `build/` | Build output. Ignored by Git. |

## Build and test

You need WSL with Bash and GNU Make, and Rust from <https://rustup.rs>. The right Rust version installs itself on the first build. `make setup` downloads the Windows linker into `local/`, once.

```bash
make setup   # get the Windows linker, about 620 MB in local/
make test    # run the logic tests, in WSL
make build   # build build/magic-numpad-keys.exe
make check   # formatting, lints, tests and the build
make shots   # run a development copy and retake the pictures in docs/ui/images
make clean   # remove the built exe. cargo clean empties the build cache
```

Use `make check` before trying a new version. Run `(cd build && sha256sum -c SHA256SUMS)` to verify the output.

### Trying it without installing

Copy `build/magic-numpad-keys.exe` to an empty Windows folder and start it with `--dev --show`. A development copy shows everything but never installs the key hook, so it can run next to the installed helper. It can't change the startup setting either. The installed helper takes F13-F19 first, so those don't light up in a development copy.

## Settings

Choices are saved in `settings.ini` next to the exe. Delete the file to go back to the defaults. It holds settings only, never anything you typed. **Start with Windows** uses the same startup shortcut the original setup made, and only changes it when you flip the switch.

## Installing a new build

```bash
make status     # what is installed and running right now, changes nothing
make install    # run the checks, back up the installed exe, swap in the new one and restart it
make rollback   # put the newest backup back
```

`make install` needs a helper that is already set up in `%LOCALAPPDATA%\MagicKeyboardA1843`. Don't press keys on the keyboard while it runs. If the new build doesn't stay running, the old one goes back by itself. Backups are kept in the `backup` folder next to the installed exe. Afterwards, go through the key tests in `setup/Read me.txt`. `make rollback` also takes you back to the C# version.

The enable launcher only runs if the installed exe and driver match the hashes it holds. A rebuilt exe has a new hash, so `make install` and `make rollback` update it in the installed launcher. The copy in `setup/` is not updated. The restore launcher switches the driver back to Magic Utilities.

## Limitations

- There is no Fn+Space for sleep or brightness, and some eject and function row behaviour from Magic Utilities is missing.
- The helper decides which keyboard a key came from by the last raw input source. The first shortcut after switching keyboards can be misread.
- USB is not set up by the launchers.
- fn stays inside Apple's driver. The app can't see it, so it never lights up. You can still click it on screen.
- As far as we know eject sends nothing the app can read, so it doesn't light up either.
- Keys don't show while an app that runs as administrator is in front, and aren't changed there. Windows blocks that.
- The hook, Raw Input, touch and app launches have no automated tests. They need a check on the real keyboard.

## License

MIT, see `LICENSE`.
