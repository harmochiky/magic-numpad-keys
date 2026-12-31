# magic-numpad-keys development

Read `README.md` for the current hardware and build commands. Edit the WSL project here. The Windows installation at `%LOCALAPPDATA%\MagicKeyboardA1843` runs at sign-in. Normal development and testing never touch that installation.

- Use `MagicNumpadKeys.cs` for changes. Keep the compiler source list explicit.
- Keep `THIRD-PARTY-NOTICES.txt`. The MIT license requires that notice for as long as any of that code is in here. Exclude proprietary drivers, machine shortcuts and generated output from Git.
- The files under `setup/` capture the original Windows setup. The launchers use machine-specific paths and hashes. A rebuild needs no driver switch. Avoid touching the live helper, driver, service, registry or startup items unless the task calls for it.

## Commands

| Command | What it does |
| --- | --- |
| `make test` | Builds and runs the logic tests. About a second. |
| `make check` | Builds the helper and the tests, then runs the tests. Needed before handing over. |
| `make status` | Read-only look at the real install: running copy, build hash, driver, Fn setting, sign-in shortcut. |
| `make install` | Runs `check`, then swaps the new exe into the real install and restarts it. Ask the user first. |
| `make rollback` | Puts the newest backup back. Ask the user first. |

`tools/winbuild.sh` does the building, `tools/live.sh` does status, install and rollback, and `tools/win.sh` holds what they share. To try `live.sh` changes safely, set `NUMPAD_KEYS_HOME` to a throwaway Windows folder that holds a dummy `magic-numpad-keys.exe`. The real helper would exit at once there, because only one copy can run.

## Module map

`MagicNumpadKeys.cs`, top to bottom.

| Part | Job |
| --- | --- |
| `Native` | P/Invoke for the hook, `SendInput`, raw input and HID. `Inject` sends key events. |
| `KeyOut`, `KeyEvent`, `Vk`, `OutKey`, `AppLaunch` | Key and action types. |
| `Mapping`, `Decision`, `KeyRemapper` | Pure mapping logic. `OnKey(vk, down, fromA1843, modifiers, tick)` returns a `Decision` with swallow, keys to inject and an app to launch. `ReleaseAll` lets go of held keys. Most behaviour changes belong here. |
| `Launcher` | Starts Explorer, Calculator and Notepad. |
| `Device` | Matches A1843 device paths (Bluetooth 004C:026C, USB 05AC:026C) and lists raw input devices. |
| `BatteryReader`, `BatteryMonitor` | Parse and poll the HID battery report. |
| `RawInputTracker` | Remembers which device sent the last key. |
| `TrayApp` | Tray icon and menu, the low-level keyboard hook, Function Lock and pause. |
| `Program` | `Main` with the single-instance mutex. Left out of test builds by `#if !LOGIC_TESTS`. |

`MagicNumpadKeysTests.cs` has one method per area: `DeviceIds`, `F13ToF15`, `Launches`, `TaskManager`, `FunctionLock`, `Releases` and `Battery`. `Expect` compares a `Decision` against a key string such as `2Cv 2C^` (vk 0x2C down, then up).

## Dev loop

1. Make the change in a pure class where you can, usually `KeyRemapper`.
2. Add or update a check in the matching test method.
3. Run `make test` until it passes, then `make check` before handing over.
4. Report the test results and which hardware checks are still open.

The tests cover `KeyRemapper`, `Device.IsA1843`, `BatteryReader.TryParse` and `Launcher.PathFor`. The hook, raw input, tray and app launches have no automated tests. You can't press keys on the real keyboard, so for those give the user a short list of keys to press and what should happen, based on `setup/Read me.txt`. Don't call a hook or tray change working until they confirm it.

The Framework compiler is C# 5. No string interpolation, `?.`, `nameof` or expression-bodied members.

## Keyboard hook safety

- The hook callback must return fast and call `CallNextHookEx` for every key it lets through. Windows removes a slow low-level hook without warning.
- Skip injected events (`LLKHF_INJECTED`) so the helper never reacts to its own output.
- Only change keys that come from the A1843. Keep the hook removed while the helper is paused or the keyboard is gone.
- Every swallowed key press needs a matching release. Call `ReleaseAll` on pause and exit so no key stays stuck down.
- No keystroke logging, ever. Key codes, typed text and timing never go to a file, the console, debug output or the network. Tests use made-up key codes only.

## Hardware and releases

- Apple KeyMagic2 handles physical Fn with `OSXFnBehavior=0`. Windows may only deliver the resulting action. Do not assume the hook sees a standalone Fn press. Function Lock starts off and only swaps the F7-F12 layer. The helper has no persistent settings yet.
- Device attribution uses the most recent Raw Input source. Check the first shortcut after switching keyboards, including the other keyboard. Also check long presses, modifier release, pause, reconnect and exit.
- When the user asks for a helper update, run `make install`, then `make status`, then have them do the key checks. If something is off, run `make rollback`. It stops the old copy without going through its tray menu, so tell the user to keep their hands off the keyboard for those few seconds.
- The restore launcher in `setup/` is not a rollback. It switches back to the paid Magic Utilities driver.
- The enable launcher checks the installed exe against a hash it holds. `make install` and `make rollback` update that hash in the installed launcher, not in `setup/`. Don't copy the `setup/` one over it without fixing the hash.
