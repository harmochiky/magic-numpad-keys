// Mapping checks for magic-numpad-keys. Pure logic only: no hooks, no input, no launches, no device access.
// Copyright (c) 2026 MagicKeyHelper Contributors. MIT License, see LICENSE.
//
// Build and run:
//   csc.exe /nologo /target:exe /define:LOGIC_TESTS /r:System.Windows.Forms.dll /r:System.Drawing.dll ^
//     /out:magic-numpad-keys-tests.exe MagicNumpadKeys.cs MagicNumpadKeysTests.cs
//   magic-numpad-keys-tests.exe      (exit code 0 = all checks passed)
#if LOGIC_TESTS
using System;
using System.Text;

static class MagicNumpadKeysTests {
    private static int checks, failures;

    private static void Check(bool ok, string name) {
        checks++;
        if (!ok) { failures++; Console.WriteLine("FAIL  " + name); }
    }

    // "2Cv" = vk 0x2C down, "2C^" = vk 0x2C up
    private static string Seq(Decision d) {
        var sb = new StringBuilder();
        foreach (KeyEvent e in d.Keys) {
            if (sb.Length > 0) sb.Append(' ');
            sb.Append(e.Key.Vk.ToString("X2")).Append(e.Up ? '^' : 'v');
        }
        return sb.ToString();
    }

    private static void Expect(Decision d, bool swallow, string keys, AppLaunch launch, string name) {
        string got = Seq(d);
        bool ok = d.Swallow == swallow && got == keys && d.Launch == launch;
        Check(ok, name + "  (swallow=" + d.Swallow + " keys=[" + got + "] launch=" + d.Launch + ")");
    }

    private const bool Down = true, Up = false, Magic = true, Other = false, Mods = true, NoMods = false;

    static int Main() {
        DeviceIds();
        F13ToF15();
        Launches();
        TaskManager();
        FunctionLock();
        Releases();
        Battery();
        Console.WriteLine(failures == 0
            ? "All " + checks + " checks passed"
            : failures + " of " + checks + " checks failed");
        return failures == 0 ? 0 : 1;
    }

    private static void DeviceIds() {
        Check(Device.IsA1843(@"\\?\HID#{00001124-0000-1000-8000-00805f9b34fb}_VID&0001004c_PID&026c&Col01#9&2a1b3c4d&0&0000#{884b96c3-56ef-11d1-bc8c-00a0c91405dd}"), "Bluetooth A1843 path matches");
        Check(Device.IsA1843(@"\\?\HID#VID_05AC&PID_026C&MI_01&Col02#8&1a2b3c&0&0001#{4d1e55b2-f16f-11cf-88cb-001111000030}"), "USB A1843 path matches");
        Check(!Device.IsA1843(@"\\?\HID#{00001124-0000-1000-8000-00805f9b34fb}_VID&0001004c_PID&0267&Col01#9&1&0&0000#{x}"), "A1644 Magic Keyboard 2 does not match");
        Check(!Device.IsA1843(@"\\?\HID#VID_05AC&PID_0267&MI_01#8&1&0&0000#{x}"), "A1644 over USB does not match");
        Check(!Device.IsA1843(@"\\?\HID#VID_05AC&PID_026C1&MI_01#x"), "longer PID does not match");
        Check(!Device.IsA1843(@"\\?\HID#VID_046D&PID_026C#x"), "other vendor with same PID does not match");
        Check(!Device.IsA1843(@"\\?\ACPI#PNP0303#4&1&0#{x}"), "laptop keyboard does not match");
        Check(!Device.IsA1843(null), "null path does not match");
        Check(!KeyRemapper.IsCandidate(0x41), "letter A is not looked at");
        Check(!KeyRemapper.IsCandidate(0x70), "F1 is not looked at");
        Check(!KeyRemapper.IsCandidate(0xB2), "media stop is not looked at");
        Check(!KeyRemapper.IsCandidate(0x1FF), "out of range vk is not looked at");
    }

    private static void F13ToF15() {
        var r = new KeyRemapper();
        Expect(r.OnKey(Vk.F13, Down, Magic, NoMods, 1000), true, "2Cv", AppLaunch.None, "F13 press -> Print Screen down");
        Expect(r.OnKey(Vk.F13, Down, Magic, NoMods, 1500), true, "", AppLaunch.None, "F13 auto-repeat is swallowed");
        Expect(r.OnKey(Vk.F13, Down, Magic, NoMods, 1530), true, "", AppLaunch.None, "F13 second auto-repeat is swallowed");
        Expect(r.OnKey(Vk.F13, Up, Magic, NoMods, 1600), true, "2C^", AppLaunch.None, "F13 release -> Print Screen up");

        Expect(r.OnKey(Vk.F13, Down, Magic, Mods, 2000), true, "2Cv", AppLaunch.None, "Alt+F13 still maps, Alt stays held");
        Expect(r.OnKey(Vk.F13, Up, Magic, Mods, 2100), true, "2C^", AppLaunch.None, "Alt+F13 release");

        Expect(r.OnKey(Vk.F14, Down, Magic, NoMods, 3000), true, "91v", AppLaunch.None, "F14 -> Scroll Lock down");
        Expect(r.OnKey(Vk.F14, Up, Magic, NoMods, 3050), true, "91^", AppLaunch.None, "F14 -> Scroll Lock up");
        Expect(r.OnKey(Vk.F15, Down, Magic, NoMods, 4000), true, "13v", AppLaunch.None, "F15 -> Pause down");
        Expect(r.OnKey(Vk.F15, Up, Magic, NoMods, 4050), true, "13^", AppLaunch.None, "F15 -> Pause up");

        Expect(r.OnKey(Vk.F13, Down, Other, NoMods, 5000), false, "", AppLaunch.None, "F13 from another keyboard passes");
        Expect(r.OnKey(Vk.F13, Up, Magic, NoMods, 5050), false, "", AppLaunch.None, "its release passes too, even if the last key looked like the A1843");

        Expect(r.OnKey(Vk.F13, Down, Magic, NoMods, 6000), true, "2Cv", AppLaunch.None, "F13 press");
        Expect(r.OnKey(Vk.F13, Down, Magic, NoMods, 9000), true, "2C^ 2Cv", AppLaunch.None, "press after a lost release closes the old one first");
        Expect(r.OnKey(Vk.F13, Up, Magic, NoMods, 9050), true, "2C^", AppLaunch.None, "and releases normally");

        Expect(r.OnKey(Vk.F13, Up, Magic, NoMods, 9100), false, "", AppLaunch.None, "release with no press passes");
    }

    private static void Launches() {
        var r = new KeyRemapper();
        Expect(r.OnKey(Vk.F16, Down, Magic, NoMods, 0), true, "", AppLaunch.Explorer, "F16 -> Explorer");
        Expect(r.OnKey(Vk.F16, Down, Magic, NoMods, 500), true, "", AppLaunch.None, "holding F16 does not launch again");
        Expect(r.OnKey(Vk.F16, Up, Magic, NoMods, 600), true, "", AppLaunch.None, "F16 release is swallowed");
        Expect(r.OnKey(Vk.F16, Down, Magic, NoMods, 700), true, "", AppLaunch.None, "second tap inside 1 s does not launch");
        Expect(r.OnKey(Vk.F16, Up, Magic, NoMods, 750), true, "", AppLaunch.None, "second tap release");
        Expect(r.OnKey(Vk.F16, Down, Magic, NoMods, 2000), true, "", AppLaunch.Explorer, "tap after 1 s launches again");
        Expect(r.OnKey(Vk.F16, Up, Magic, NoMods, 2050), true, "", AppLaunch.None, "release");

        Expect(r.OnKey(Vk.F17, Down, Magic, NoMods, 3000), true, "", AppLaunch.Calculator, "F17 -> Calculator");
        Expect(r.OnKey(Vk.F17, Up, Magic, NoMods, 3050), true, "", AppLaunch.None, "release");
        Expect(r.OnKey(Vk.F18, Down, Magic, NoMods, 3100), true, "", AppLaunch.Notepad, "F18 -> Notepad, own cooldown");
        Expect(r.OnKey(Vk.F18, Up, Magic, NoMods, 3150), true, "", AppLaunch.None, "release");

        Expect(r.OnKey(Vk.F17, Down, Magic, Mods, 5000), false, "", AppLaunch.None, "Ctrl+F17 passes as Ctrl+F17");
        Expect(r.OnKey(Vk.F17, Down, Magic, NoMods, 5500), false, "", AppLaunch.None, "letting go of Ctrl mid-hold does not launch");
        Expect(r.OnKey(Vk.F17, Up, Magic, NoMods, 5600), false, "", AppLaunch.None, "release passes");

        Expect(r.OnKey(Vk.F18, Down, Other, NoMods, 6000), false, "", AppLaunch.None, "F18 from another keyboard passes");
        Expect(r.OnKey(Vk.F18, Up, Other, NoMods, 6050), false, "", AppLaunch.None, "release passes");

        Expect(r.OnKey(Vk.F16, Down, Magic, NoMods, 10000), true, "", AppLaunch.Explorer, "F16 press");
        Expect(r.OnKey(Vk.F16, Down, Magic, NoMods, 20000), true, "", AppLaunch.Explorer, "press after a lost release launches");
        Expect(r.OnKey(Vk.F16, Up, Magic, NoMods, 20050), true, "", AppLaunch.None, "release");

        var w = new KeyRemapper();
        Expect(w.OnKey(Vk.F16, Down, Magic, NoMods, int.MaxValue - 100), true, "", AppLaunch.Explorer, "launch just before the tick wraps");
        Expect(w.OnKey(Vk.F16, Up, Magic, NoMods, int.MaxValue - 50), true, "", AppLaunch.None, "release");
        Expect(w.OnKey(Vk.F16, Down, Magic, NoMods, int.MinValue + 2000), true, "", AppLaunch.Explorer, "cooldown survives the tick wrap");
    }

    private static void TaskManager() {
        var r = new KeyRemapper();
        Expect(r.OnKey(Vk.F19, Down, Magic, NoMods, 0), true, "A2v A0v 1Bv 1B^ A0^ A2^", AppLaunch.None, "F19 -> Ctrl+Shift+Esc tap");
        Expect(r.OnKey(Vk.F19, Down, Magic, NoMods, 500), true, "", AppLaunch.None, "holding F19 does not repeat it");
        Expect(r.OnKey(Vk.F19, Up, Magic, NoMods, 600), true, "", AppLaunch.None, "F19 release is swallowed");
        Expect(r.OnKey(Vk.F19, Down, Magic, Mods, 1000), false, "", AppLaunch.None, "Alt+F19 passes");
        Expect(r.OnKey(Vk.F19, Up, Magic, Mods, 1050), false, "", AppLaunch.None, "release passes");
    }

    private static void FunctionLock() {
        var r = new KeyRemapper();
        Expect(r.OnKey(Vk.F11, Down, Magic, NoMods, 0), false, "", AppLaunch.None, "Fn Lock off: F11 passes");
        Expect(r.OnKey(Vk.F11, Up, Magic, NoMods, 50), false, "", AppLaunch.None, "Fn Lock off: F11 release passes");
        Expect(r.OnKey(Vk.MediaPlay, Down, Magic, NoMods, 100), false, "", AppLaunch.None, "Fn Lock off: Fn+F8 play passes");
        Expect(r.OnKey(Vk.MediaPlay, Up, Magic, NoMods, 150), false, "", AppLaunch.None, "release passes");

        // Every pair, both ways, so a mixed-up row in the table cannot slip through
        var all = new KeyRemapper { FnLock = true };
        uint[] fKeys = { Vk.F7, Vk.F8, Vk.F9, Vk.F10, Vk.F11, Vk.F12 };
        uint[] media = { Vk.MediaPrev, Vk.MediaPlay, Vk.MediaNext, Vk.VolMute, Vk.VolDown, Vk.VolUp };
        for (int i = 0; i < fKeys.Length; i++) {
            string f = fKeys[i].ToString("X2"), m = media[i].ToString("X2"), name = "F" + (7 + i);
            Expect(all.OnKey(fKeys[i], Down, Magic, NoMods, 0), true, m + "v", AppLaunch.None, name + " -> its media key");
            Expect(all.OnKey(fKeys[i], Up, Magic, NoMods, 50), true, m + "^", AppLaunch.None, name + " release -> media key up");
            Expect(all.OnKey(media[i], Down, Magic, NoMods, 100), true, f + "v", AppLaunch.None, "Fn+" + name + " -> " + name);
            Expect(all.OnKey(media[i], Up, Magic, NoMods, 150), true, f + "^", AppLaunch.None, "Fn+" + name + " release -> " + name + " up");
        }

        r.FnLock = true;
        Expect(r.OnKey(Vk.F11, Down, Magic, NoMods, 1000), true, "AEv", AppLaunch.None, "Fn Lock on: F11 -> volume down");
        Expect(r.OnKey(Vk.F11, Down, Magic, NoMods, 1500), true, "AEv", AppLaunch.None, "holding F11 keeps lowering volume");
        Expect(r.OnKey(Vk.F11, Up, Magic, NoMods, 1600), true, "AE^", AppLaunch.None, "F11 release -> volume down up");

        Expect(r.OnKey(Vk.F7, Down, Magic, NoMods, 2000), true, "B1v", AppLaunch.None, "Fn Lock on: F7 -> previous track");
        Expect(r.OnKey(Vk.F7, Down, Magic, NoMods, 2500), true, "", AppLaunch.None, "holding F7 does not skip again");
        Expect(r.OnKey(Vk.F7, Up, Magic, NoMods, 2600), true, "B1^", AppLaunch.None, "F7 release");
        Expect(r.OnKey(Vk.F10, Down, Magic, NoMods, 2700), true, "ADv", AppLaunch.None, "Fn Lock on: F10 -> mute");
        Expect(r.OnKey(Vk.F10, Down, Magic, NoMods, 3200), true, "", AppLaunch.None, "holding F10 does not toggle mute again");
        Expect(r.OnKey(Vk.F10, Up, Magic, NoMods, 3300), true, "AD^", AppLaunch.None, "F10 release");

        Expect(r.OnKey(Vk.F7, Down, Magic, Mods, 4000), false, "", AppLaunch.None, "Fn Lock on: Ctrl+F7 stays Ctrl+F7");
        Expect(r.OnKey(Vk.F7, Up, Magic, Mods, 4050), false, "", AppLaunch.None, "release passes");
        Expect(r.OnKey(Vk.F12, Down, Other, NoMods, 4100), false, "", AppLaunch.None, "Fn Lock on: F12 from another keyboard passes");
        Expect(r.OnKey(Vk.F12, Up, Other, NoMods, 4150), false, "", AppLaunch.None, "release passes");

        Expect(r.OnKey(Vk.MediaPlay, Down, Magic, NoMods, 5000), true, "77v", AppLaunch.None, "Fn Lock on: Fn+F8 -> F8");
        Expect(r.OnKey(Vk.MediaPlay, Up, Magic, NoMods, 5050), true, "77^", AppLaunch.None, "release -> F8 up");
        Expect(r.OnKey(Vk.VolUp, Down, Magic, Mods, 5100), true, "7Bv", AppLaunch.None, "Fn Lock on: Shift+Fn+F12 -> Shift+F12");
        Expect(r.OnKey(Vk.VolUp, Up, Magic, Mods, 5150), true, "7B^", AppLaunch.None, "release");

        Expect(r.OnKey(Vk.F12, Down, Magic, NoMods, 6000), true, "AFv", AppLaunch.None, "F12 -> volume up");
        r.FnLock = false;
        Expect(r.OnKey(Vk.F12, Down, Magic, NoMods, 6500), true, "AFv", AppLaunch.None, "turning Fn Lock off mid-hold keeps the press consistent");
        Expect(r.OnKey(Vk.F12, Up, Magic, NoMods, 6600), true, "AF^", AppLaunch.None, "and the release still lifts volume up");
        Expect(r.OnKey(Vk.F12, Down, Magic, NoMods, 7000), false, "", AppLaunch.None, "next F12 press is plain F12");
        Expect(r.OnKey(Vk.F12, Up, Magic, NoMods, 7050), false, "", AppLaunch.None, "release passes");
    }

    private static void Releases() {
        var r = new KeyRemapper();
        r.FnLock = true;
        Expect(r.OnKey(Vk.F14, Down, Magic, NoMods, 0), true, "91v", AppLaunch.None, "F14 held");
        Expect(r.OnKey(Vk.F11, Down, Magic, NoMods, 10), true, "AEv", AppLaunch.None, "F11 held");
        Expect(r.OnKey(Vk.F16, Down, Magic, NoMods, 20), true, "", AppLaunch.Explorer, "F16 held");
        Decision d = r.ReleaseAll();
        string s = Seq(d);
        Check(d.Keys.Count == 2 && s.Contains("91^") && s.Contains("AE^") && !d.Swallow,
            "pause/exit releases every key it pressed  (keys=[" + s + "])");
        Expect(r.OnKey(Vk.F14, Up, Magic, NoMods, 100), false, "", AppLaunch.None, "the later physical release passes");
        Expect(r.OnKey(Vk.F16, Up, Magic, NoMods, 110), false, "", AppLaunch.None, "F16 release passes after reset");
        Check(r.ReleaseAll().Keys.Count == 0, "nothing left to release");
        Expect(r.OnKey(0x41, Down, Magic, NoMods, 200), false, "", AppLaunch.None, "normal typing passes");
    }

    private static void Battery() {
        int pct; bool plugged, charging;
        Check(BatteryReader.TryParse(new byte[] { 0x90, 0x03, 85 }, 3, out pct, out plugged, out charging) &&
              pct == 85 && plugged && charging, "battery 85%, plugged, charging");
        Check(BatteryReader.TryParse(new byte[] { 0x90, 0x01, 100, 0, 0 }, 5, out pct, out plugged, out charging) &&
              pct == 100 && plugged && !charging, "battery full on cable, longer report");
        Check(BatteryReader.TryParse(new byte[] { 0x90, 0x00, 15 }, 3, out pct, out plugged, out charging) &&
              pct == 15 && !plugged && !charging, "battery 15% on battery");
        Check(!BatteryReader.TryParse(new byte[] { 0x90, 0x00, 101 }, 3, out pct, out plugged, out charging), "over 100% rejected");
        Check(!BatteryReader.TryParse(new byte[] { 0x91, 0x00, 50 }, 3, out pct, out plugged, out charging), "wrong report id rejected");
        Check(!BatteryReader.TryParse(new byte[] { 0x90, 0x00 }, 2, out pct, out plugged, out charging), "short report rejected");
        Check(!BatteryReader.TryParse(null, 3, out pct, out plugged, out charging) && pct == -1, "null rejected");
        Check(Launcher.PathFor(AppLaunch.None) == null, "no path for None");
        Check(Launcher.PathFor(AppLaunch.Explorer).EndsWith("explorer.exe", StringComparison.OrdinalIgnoreCase), "Explorer path");
        Check(Launcher.PathFor(AppLaunch.Calculator).EndsWith("calc.exe", StringComparison.OrdinalIgnoreCase), "Calculator path");
        Check(Launcher.PathFor(AppLaunch.Notepad).EndsWith("notepad.exe", StringComparison.OrdinalIgnoreCase), "Notepad path");
    }
}
#endif
