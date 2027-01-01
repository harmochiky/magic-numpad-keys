# magic-numpad-keys development

Read `README.md` for the current hardware and build commands. Edit the WSL project here. The Windows installation at `%LOCALAPPDATA%\MagicKeyboardA1843` runs at sign-in. Normal development and testing never touch that installation.

- The app is in Rust, in `src/`. `MagicNumpadKeys.cs` and its tests are the previous version. Don't change or build them.
- The files under `setup/` capture the original Windows setup. The launchers use machine-specific paths and hashes. A rebuild needs no driver switch. Avoid touching the live helper, driver, service, registry or startup items unless the task calls for it.

## Commands

| Command | What it does |
| --- | --- |
| `make setup` | Downloads the Windows linker into `local/`. Once. |
| `make test` | Runs the logic tests in WSL. About a second. |
| `make check` | Format check, clippy, tests and the release build. Needed before handing over. |
| `make shots` | Runs a development copy and retakes `docs/ui/images/app-*.png`. Opens a window for a few seconds, without taking focus. |
| `make status` | Read-only look at the real install: running copy, build hash, driver, Fn setting, sign-in shortcut. |
| `make install` | Runs `check`, then swaps the new exe into the real install and restarts it. Ask the user first. |
| `make rollback` | Puts the newest backup back. Ask the user first. |

`tools/winbuild.sh` does the building, `tools/live.sh` does status, install and rollback, and `tools/win.sh` holds what they share. `tools/shots.sh` drives a development copy with posted clicks and keys and takes pictures, at any scale. Use it to look at every UI change. To try `live.sh` changes safely, set `NUMPAD_KEYS_HOME` to a throwaway Windows folder that holds a dummy `magic-numpad-keys.exe`. Only one copy can run, so the app there opens the installed one's window and exits, and `live.sh` then reports that it did not stay running.

## Module map

The library (`src/*.rs`) is pure logic and runs in WSL. Most behaviour changes belong there.

| File | Job |
| --- | --- |
| `mapping.rs` | `SLOTS` (the keys that can be changed), `Action`, `Config`, `KeyRemapper`. `on_key(vk, down, from_a1843, modifiers, tick)` returns a `Decision`: swallow, keys to send, app to open. `release_all` lets go of held keys. |
| `keys.rs` | The 109 keys: position in photo pixels, legend, group. `from_windows` finds the key behind a Windows message. |
| `holds.rs` | What is held, by keyboard, pointer or latch. |
| `describe.rs` | Every text about a key: inspector, mapping rows, predicted output, search. |
| `settings.rs` | `settings.ini`, read and written. |
| `battery.rs`, `device_id.rs`, `icons.rs` | Battery report, A1843 device paths, icon paths. |

The Windows side is `src/win/`.

| File | Job |
| --- | --- |
| `engine.rs` | Its own thread with the only hook and the only Raw Input registration. Talks to the window by posted messages. |
| `device.rs`, `launch.rs`, `startup.rs`, `tray.rs` | Device list, battery and driver, opening apps, the startup shortcut, the tray icon and menu. |
| `gfx.rs`, `scene.rs` | Direct2D drawing, and the list of items on screen. Only items that changed are repainted. |
| `view.rs` | Layout: where everything goes. |
| `ui.rs` | State, and what each control does. Calls the engine and the startup shortcut, never the window. |
| `window.rs` | Window messages, input, menus, showing and hiding. |
| `a11y.rs` | What a screen reader gets. |

## Dev loop

1. Make the change in the library where you can.
2. Add or update a test in the same file.
3. Run `make test` until it passes, then `make check` before handing over.
4. For UI changes, run `tools/shots.sh` and look at the pictures.
5. Report the test results and which hardware checks are still open.

The hook, Raw Input, tray, touch and app launches have no automated tests. You can't press keys on the real keyboard, so for those give the user a short list of keys to press and what should happen, based on `setup/Read me.txt`. Don't call a hook or tray change working until they confirm it.

`--dev` runs a copy with no hook next to the installed one. `--show`, `--as-focused`, `--scale N` and `--pos X,Y` go with it.

## Keyboard view design

Before changing the window, read `docs/ui/README.md` and open `docs/ui/index.html`. The prototype is the spec for layout, states and clearing rules. The README covers source handling, including why the view must not register raw input or install a hook of its own.

- The view is a small fixed window: 1000 × 640 logical px, scaled for DPI and clamped to the screen's work area. No manual resizing, no maximise on a title bar double-click. Minimise and close send it to the tray.
- Everything fits in the window with no page scroll. Long lists scroll inside their own box. Zoom only scales the drawing inside its area. There is no expand or full screen mode.
- The board is drawn to measure from Apple's MQ052 photo, in photo pixels (`keys.rs`). Change those numbers from the photo, don't redraw by eye. No markers or badges on the drawing.

## Keyboard hook safety

- The hook callback must return fast and call `CallNextHookEx` for every key it lets through. Windows removes a slow low-level hook without warning.
- Skip injected events (`LLKHF_INJECTED`) so the helper never reacts to its own output.
- Only change keys that come from the A1843. Keep the hook removed while the helper is paused or the keyboard is gone.
- Every swallowed key press needs a matching release. Call `release_all` on pause and exit so no key stays stuck down.
- No keystroke logging, ever. Key codes, typed text and timing never go to a file, the console, debug output or the network. Tests use made-up key codes only.

## Hardware and releases

- Apple KeyMagic2 handles physical Fn with `OSXFnBehavior=0`. Windows may only deliver the resulting action. Do not assume the hook sees a standalone Fn press. Function Lock starts off unless the user picks something else in Settings, and only swaps the F7-F12 layer.
- KeyMagic2 renames three keys before the helper sees them: F14 arrives as Print Screen, F15 as Scroll Lock, F16 as Pause. `Slot::driver_vk` in `mapping.rs` holds this. It comes from `Keymap` in the driver's INF. Check that table before assuming what a key sends.
- Device attribution uses the most recent Raw Input source. Check the first shortcut after switching keyboards, including the other keyboard. Also check long presses, modifier release, pause, reconnect and exit.
- When the user asks for a helper update, run `make install`, then `make status`, then have them do the key checks. If something is off, run `make rollback`. It stops the old copy without going through its tray menu, so tell the user to keep their hands off the keyboard for those few seconds.
- The restore launcher in `setup/` is not a rollback. It switches back to the paid Magic Utilities driver.
- The enable launcher checks the installed exe against a hash it holds. `make install` and `make rollback` update that hash in the installed launcher, not in `setup/`. Don't copy the `setup/` one over it without fixing the hash.
