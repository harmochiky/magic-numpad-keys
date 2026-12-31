# magic-numpad-keys

A small Windows tray helper for the Apple Magic Keyboard with Numeric Keypad (A1843). It runs next to Apple's KeyMagic2 driver and adds the keys that driver leaves out. F13-F15 send Print Screen, Scroll Lock and Pause. F16-F19 open Explorer, Calculator, Notepad and Task Manager. Function Lock swaps F7-F12 with their media keys. The tray tooltip shows the keyboard battery.

This folder in WSL is the editable source. The working install lives in `%LOCALAPPDATA%\MagicKeyboardA1843` on Windows. A build never touches it. Only `make install` and `make rollback` do.

## Current machine

- The keyboard is on Bluetooth with the Microsoft-signed Apple KeyMagic2 6.1.7600.0 driver from Boot Camp package 002-34411.
- The driver handles Fn. `OSXFnBehavior` is 0. The helper only sees the keys the driver sends.
- Battery reading is confirmed under the Apple driver.
- Fn combos still need a check by hand on the keyboard.

## Files

| Path | What it is |
| --- | --- |
| `MagicNumpadKeys.cs` | The helper. One file, built as a WinExe. |
| `MagicNumpadKeysTests.cs` | Logic checks, built together with the helper as a console exe. |
| `MagicKeyHelper.cs` | The original upstream MagicKeyHelper for the A1644. Kept as reference. It is never built. |
| `setup/` | Enable and restore launchers and instructions for this PC. Kept for reference. |
| `tools/` | The scripts behind `make`. `winbuild.sh` builds and tests, `live.sh` checks and updates the installed copy. |
| `CLAUDE.md` | Notes for working on this code with Claude Code. |
| `local/` | Local tools such as 7-Zip and cpio. Ignored by Git. |
| `build/` | Build output. Ignored by Git. |

## Build and test

You need WSL with Bash, GNU Make and Windows interop enabled, Windows PowerShell and .NET Framework 4 with `csc.exe` in `%WINDIR%\Microsoft.NET\Framework64\v4.0.30319`. Nothing is downloaded.

```bash
make test    # build the test exe and run it
make build   # build magic-numpad-keys.exe and magic-numpad-keys-tests.exe
make check   # build both and run the tests
make clean   # remove generated build files
```

Each run copies the two sources to a new folder in the Windows TEMP and compiles there. `test` and `check` run the test exe in that folder. When everything passes, the exes and a `SHA256SUMS` file land in `build/` and the temp folder is deleted. Any compile error or failed check stops the run with a non-zero exit code.

Use `make check` before trying a new helper. Run `(cd build && sha256sum -c SHA256SUMS)` to verify the outputs. A test-only build leaves any previously built helper unchanged.

The test exe checks key mapping, device ID matching and battery report parsing. It installs no hook, reads no device and changes no setting.

## Installing a new build

```bash
make status     # what is installed and running right now, changes nothing
make install    # run the checks, back up the installed exe, swap in the new one and restart it
make rollback   # put the newest backup back
```

`make install` needs a helper that is already set up in `%LOCALAPPDATA%\MagicKeyboardA1843`. Don't press keys on the keyboard while it runs. If the new build doesn't stay running, the old one goes back by itself. Backups are kept in the `backup` folder next to the installed exe. Afterwards, go through the key tests in `setup/Read me.txt`.

The enable launcher only runs if the installed exe and driver match the hashes it holds. A rebuilt exe has a new hash, so `make install` and `make rollback` update it in the installed launcher. The copy in `setup/` is not updated. The restore launcher switches the driver back to Magic Utilities.

## Limitations

- There is no Fn+Space for sleep or brightness, and some eject and function row behaviour from Magic Utilities is missing.
- The helper decides which keyboard a key came from by the last raw input source. The first shortcut after switching keyboards can be misread.
- USB is not set up by the launchers.
- Hooks, raw input, the tray and app launches have no automated tests. They need a check on the real keyboard.
- The Framework `csc.exe` only supports C# 5. String interpolation, `?.`, `nameof` and expression-bodied members will not compile.

## License

MIT, see `LICENSE`. Adapted from [MagicKeyHelper](https://github.com/drewfishdesu/MagicKeyHelper).
