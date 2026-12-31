// magic-numpad-keys: small tray companion for Apple's Boot Camp KeyMagic2 driver and the
// Apple Magic Keyboard with Numeric Keypad (A1843).
//   Bluetooth: VID&0001004C PID&026C    USB: VID_05AC PID_026C
//
// Based on MagicKeyHelper (github.com/drewfishdesu/MagicKeyHelper).
// Copyright (c) 2026 MagicKeyHelper Contributors. MIT License, see LICENSE.
//
// What it does, for the current user only (no admin, no config file, no network, no logging):
//   F13 -> Print Screen, F14 -> Scroll Lock, F15 -> Pause/Break.
//        Held modifiers still apply, so Alt+F13 is Alt+Print Screen.
//   F16 -> File Explorer, F17 -> Calculator, F18 -> Notepad, F19 -> Task Manager (Ctrl+Shift+Esc).
//        Only with no Ctrl/Alt/Shift/Win held. One launch per press, holding the key does not repeat it.
//   Function Lock (tray menu, off at every start): F7-F12 act as the media keys printed on them,
//        and the driver's Fn+F7-F12 media keys come back as plain F7-F12.
//   Keyboard battery in the tray tooltip, when the keyboard reports it.
// Only key presses that come from the A1843 are changed. The keyboard hook is removed while the
// A1843 is disconnected or the helper is paused.
//
// Build (from a normal prompt, .NET Framework 4.x):
//   %WINDIR%\Microsoft.NET\Framework64\v4.0.30319\csc.exe /nologo /target:winexe /optimize+ ^
//     /r:System.Windows.Forms.dll /r:System.Drawing.dll /out:magic-numpad-keys.exe MagicNumpadKeys.cs
// Mapping checks (console, no hooks installed):
//   csc.exe /nologo /target:exe /define:LOGIC_TESTS /r:System.Windows.Forms.dll /r:System.Drawing.dll ^
//     /out:magic-numpad-keys-tests.exe MagicNumpadKeys.cs MagicNumpadKeysTests.cs
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;

[assembly: DefaultDllImportSearchPaths(DllImportSearchPath.System32)]

// ---------------------------------------------------------------------------------------------
// Win32 interop
// ---------------------------------------------------------------------------------------------
static class Native {
    public const int WH_KEYBOARD_LL = 13;
    public const int WM_KEYDOWN = 0x0100, WM_KEYUP = 0x0101, WM_SYSKEYDOWN = 0x0104, WM_SYSKEYUP = 0x0105;
    public const int WM_INPUT = 0x00FF, WM_INPUT_DEVICE_CHANGE = 0x00FE;
    public const uint RIDEV_REMOVE = 0x00000001, RIDEV_INPUTSINK = 0x00000100, RIDEV_DEVNOTIFY = 0x00002000;
    public const uint RIM_TYPEKEYBOARD = 1, RIM_TYPEHID = 2;
    public const uint RID_HEADER = 0x10000005, RIDI_DEVICENAME = 0x20000007;
    public const uint LLKHF_INJECTED = 0x00000010;
    public const uint INPUT_KEYBOARD = 1, KEYEVENTF_EXTENDEDKEY = 0x0001, KEYEVENTF_KEYUP = 0x0002;
    public const uint GENERIC_READ = 0x80000000, FILE_SHARE_READ = 1, FILE_SHARE_WRITE = 2, OPEN_EXISTING = 3;
    public const int HIDP_STATUS_SUCCESS = 0x00110000;
    public static readonly IntPtr INVALID_HANDLE_VALUE = new IntPtr(-1);
    public static readonly IntPtr HWND_MESSAGE = new IntPtr(-3);

    // KBDLLHOOKSTRUCT field offsets (same on x86 and x64)
    public const int KBD_VK = 0, KBD_FLAGS = 8, KBD_TIME = 12;

    public delegate IntPtr LowLevelKeyboardProc(int nCode, IntPtr wParam, IntPtr lParam);

    [StructLayout(LayoutKind.Sequential)]
    public struct INPUT { public uint type; public INPUTUNION u; }

    [StructLayout(LayoutKind.Explicit)]
    public struct INPUTUNION {
        [FieldOffset(0)] public MOUSEINPUT mi; // largest member, keeps INPUT at its native size
        [FieldOffset(0)] public KEYBDINPUT ki;
    }

    [StructLayout(LayoutKind.Sequential)]
    public struct MOUSEINPUT { public int dx, dy; public uint mouseData, dwFlags, time; public IntPtr dwExtraInfo; }

    [StructLayout(LayoutKind.Sequential)]
    public struct KEYBDINPUT { public ushort wVk, wScan; public uint dwFlags, time; public IntPtr dwExtraInfo; }

    [StructLayout(LayoutKind.Sequential)]
    public struct RAWINPUTDEVICELIST { public IntPtr hDevice; public uint dwType; }

    [StructLayout(LayoutKind.Sequential)]
    public struct RAWINPUTDEVICE { public ushort usUsagePage, usUsage; public uint dwFlags; public IntPtr hwndTarget; }

    [StructLayout(LayoutKind.Sequential)]
    public struct RAWINPUTHEADER { public uint dwType, dwSize; public IntPtr hDevice, wParam; }

    private static readonly int INPUT_SIZE = Marshal.SizeOf(typeof(INPUT));

    [DllImport("user32.dll", SetLastError = true)]
    public static extern IntPtr SetWindowsHookEx(int idHook, LowLevelKeyboardProc lpfn, IntPtr hMod, uint dwThreadId);
    [DllImport("user32.dll")] public static extern bool UnhookWindowsHookEx(IntPtr hhk);
    [DllImport("user32.dll")] public static extern IntPtr CallNextHookEx(IntPtr hhk, int nCode, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")] public static extern uint SendInput(uint nInputs, INPUT[] pInputs, int cbSize);
    [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int vKey);
    [DllImport("user32.dll")] public static extern bool DestroyIcon(IntPtr hIcon);
    [DllImport("user32.dll")] public static extern bool RegisterRawInputDevices(RAWINPUTDEVICE[] devices, uint count, uint cbSize);
    [DllImport("user32.dll")] public static extern uint GetRawInputData(IntPtr hRawInput, uint uiCommand, out RAWINPUTHEADER pData, ref uint pcbSize, uint cbSizeHeader);
    [DllImport("user32.dll")] public static extern uint GetRawInputDeviceList([Out] RAWINPUTDEVICELIST[] pList, ref uint pNum, uint cbSize);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern uint GetRawInputDeviceInfo(IntPtr hDevice, uint uiCommand, [Out] char[] pData, ref uint pcbSize);

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr GetModuleHandle(string name);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    public static extern IntPtr CreateFile(string name, uint access, uint share, IntPtr sec, uint disp, uint flags, IntPtr tmpl);
    [DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr h);

    // HidD_* return a 1-byte BOOLEAN, not a 4-byte BOOL
    [DllImport("hid.dll")] [return: MarshalAs(UnmanagedType.U1)]
    public static extern bool HidD_GetInputReport(IntPtr h, byte[] buf, uint len);
    [DllImport("hid.dll")] [return: MarshalAs(UnmanagedType.U1)]
    public static extern bool HidD_GetPreparsedData(IntPtr h, out IntPtr preparsed);
    [DllImport("hid.dll")] [return: MarshalAs(UnmanagedType.U1)]
    public static extern bool HidD_FreePreparsedData(IntPtr preparsed);
    // caps is a 64-byte HIDP_CAPS: Usage @0, UsagePage @2, InputReportByteLength @4
    [DllImport("hid.dll")] public static extern int HidP_GetCaps(IntPtr preparsed, [Out] byte[] caps);

    public static bool IsDown(int vk) { return (GetAsyncKeyState(vk) & 0x8000) != 0; }

    public static bool AnyModifierHeld() {
        return IsDown(0x10) || IsDown(0x11) || IsDown(0x12) || IsDown(0x5B) || IsDown(0x5C);
    }

    public static void Inject(List<KeyEvent> keys) {
        if (keys.Count == 0) return;
        var inputs = new INPUT[keys.Count];
        for (int i = 0; i < keys.Count; i++) {
            KeyEvent e = keys[i];
            inputs[i].type = INPUT_KEYBOARD;
            inputs[i].u.ki.wVk = e.Key.Vk;
            inputs[i].u.ki.wScan = e.Key.Scan;
            inputs[i].u.ki.dwFlags = (e.Key.Extended ? KEYEVENTF_EXTENDEDKEY : 0u) | (e.Up ? KEYEVENTF_KEYUP : 0u);
        }
        SendInput((uint)inputs.Length, inputs, INPUT_SIZE);
    }
}

// ---------------------------------------------------------------------------------------------
// Key mapping (pure logic, no Win32 calls, covered by MagicNumpadKeysTests.cs)
// ---------------------------------------------------------------------------------------------
enum AppLaunch { None = 0, Explorer = 1, Calculator = 2, Notepad = 3 }

struct KeyOut {
    public readonly ushort Vk, Scan;
    public readonly bool Extended;
    public KeyOut(ushort vk, ushort scan, bool extended) { Vk = vk; Scan = scan; Extended = extended; }
}

struct KeyEvent {
    public readonly KeyOut Key;
    public readonly bool Up;
    public KeyEvent(KeyOut key, bool up) { Key = key; Up = up; }
}

// Incoming virtual-key codes
static class Vk {
    public const uint F7 = 0x76, F8 = 0x77, F9 = 0x78, F10 = 0x79, F11 = 0x7A, F12 = 0x7B;
    public const uint F13 = 0x7C, F14 = 0x7D, F15 = 0x7E, F16 = 0x7F, F17 = 0x80, F18 = 0x81, F19 = 0x82;
    public const uint VolMute = 0xAD, VolDown = 0xAE, VolUp = 0xAF, MediaNext = 0xB0, MediaPrev = 0xB1, MediaPlay = 0xB3;
}

// Outgoing keys, with their real scan codes so apps that read scan codes see the right key
static class OutKey {
    public static readonly KeyOut PrintScreen = new KeyOut(0x2C, 0x37, true);
    public static readonly KeyOut ScrollLock = new KeyOut(0x91, 0x46, false);
    public static readonly KeyOut Pause = new KeyOut(0x13, 0x45, false);
    public static readonly KeyOut LCtrl = new KeyOut(0xA2, 0x1D, false);
    public static readonly KeyOut LShift = new KeyOut(0xA0, 0x2A, false);
    public static readonly KeyOut Esc = new KeyOut(0x1B, 0x01, false);
    public static readonly KeyOut F7 = new KeyOut(0x76, 0x41, false);
    public static readonly KeyOut F8 = new KeyOut(0x77, 0x42, false);
    public static readonly KeyOut F9 = new KeyOut(0x78, 0x43, false);
    public static readonly KeyOut F10 = new KeyOut(0x79, 0x44, false);
    public static readonly KeyOut F11 = new KeyOut(0x7A, 0x57, false);
    public static readonly KeyOut F12 = new KeyOut(0x7B, 0x58, false);
    public static readonly KeyOut MediaPrev = new KeyOut(0xB1, 0x10, true);
    public static readonly KeyOut MediaPlay = new KeyOut(0xB3, 0x22, true);
    public static readonly KeyOut MediaNext = new KeyOut(0xB0, 0x19, true);
    public static readonly KeyOut VolMute = new KeyOut(0xAD, 0x20, true);
    public static readonly KeyOut VolDown = new KeyOut(0xAE, 0x2E, true);
    public static readonly KeyOut VolUp = new KeyOut(0xAF, 0x30, true);
}

enum MapKind { Remap, Combo, Launch }

sealed class Mapping {
    public readonly uint FromVk;
    public readonly MapKind Kind;
    public readonly KeyOut To;          // Remap: pressed with the key, released with the key
    public readonly KeyOut[] Combo;     // Combo: tapped once on press, released in reverse order
    public readonly AppLaunch App;      // Launch
    public readonly bool Repeats;       // Remap: pass auto-repeat on (volume keys)
    public readonly bool FnLockOnly;
    public readonly bool NoModifiers;   // only when Ctrl/Alt/Shift/Win are all up

    private Mapping(uint from, MapKind kind, KeyOut to, KeyOut[] combo, AppLaunch app, bool repeats, bool fnLockOnly, bool noModifiers) {
        FromVk = from; Kind = kind; To = to; Combo = combo; App = app;
        Repeats = repeats; FnLockOnly = fnLockOnly; NoModifiers = noModifiers;
    }

    public static Mapping Remap(uint from, KeyOut to, bool repeats, bool fnLockOnly, bool noModifiers) {
        return new Mapping(from, MapKind.Remap, to, null, AppLaunch.None, repeats, fnLockOnly, noModifiers);
    }

    public static Mapping Tap(uint from, params KeyOut[] combo) {
        return new Mapping(from, MapKind.Combo, default(KeyOut), combo, AppLaunch.None, false, false, true);
    }

    public static Mapping Start(uint from, AppLaunch app) {
        return new Mapping(from, MapKind.Launch, default(KeyOut), null, app, false, false, true);
    }
}

sealed class Decision {
    public bool Swallow;
    public AppLaunch Launch;
    public readonly List<KeyEvent> Keys = new List<KeyEvent>(6);
    internal void Clear() { Swallow = false; Launch = AppLaunch.None; Keys.Clear(); }
    internal void Add(KeyOut key, bool up) { Keys.Add(new KeyEvent(key, up)); }
}

sealed class KeyRemapper {
    public const int LaunchCooldownMs = 1000;
    // A "repeat" arriving this long after the last event for the key means its release was lost
    // (for example it went to an elevated window, which this hook cannot see). Treat it as a new press.
    public const int StaleMs = 1500;

    public static readonly Mapping[] Table = {
        Mapping.Remap(Vk.F13, OutKey.PrintScreen, false, false, false),
        Mapping.Remap(Vk.F14, OutKey.ScrollLock, false, false, false),
        Mapping.Remap(Vk.F15, OutKey.Pause, false, false, false),
        Mapping.Start(Vk.F16, AppLaunch.Explorer),
        Mapping.Start(Vk.F17, AppLaunch.Calculator),
        Mapping.Start(Vk.F18, AppLaunch.Notepad),
        Mapping.Tap(Vk.F19, OutKey.LCtrl, OutKey.LShift, OutKey.Esc),
        // Function Lock on, no modifiers: F7-F12 act as the media keys printed on them
        Mapping.Remap(Vk.F7, OutKey.MediaPrev, false, true, true),
        Mapping.Remap(Vk.F8, OutKey.MediaPlay, false, true, true),
        Mapping.Remap(Vk.F9, OutKey.MediaNext, false, true, true),
        Mapping.Remap(Vk.F10, OutKey.VolMute, false, true, true),
        Mapping.Remap(Vk.F11, OutKey.VolDown, true, true, true),
        Mapping.Remap(Vk.F12, OutKey.VolUp, true, true, true),
        // Function Lock on: the driver's Fn+F7-F12 media keys come back as plain F7-F12
        Mapping.Remap(Vk.MediaPrev, OutKey.F7, true, true, false),
        Mapping.Remap(Vk.MediaPlay, OutKey.F8, true, true, false),
        Mapping.Remap(Vk.MediaNext, OutKey.F9, true, true, false),
        Mapping.Remap(Vk.VolMute, OutKey.F10, true, true, false),
        Mapping.Remap(Vk.VolDown, OutKey.F11, true, true, false),
        Mapping.Remap(Vk.VolUp, OutKey.F12, true, true, false)
    };

    private static readonly bool[] Candidates = BuildCandidates();

    private static bool[] BuildCandidates() {
        var c = new bool[256];
        foreach (Mapping m in Table) c[m.FromVk] = true;
        return c;
    }

    // Fast check used by the hook before anything else
    public static bool IsCandidate(uint vk) { return vk < 256 && Candidates[vk]; }

    private sealed class Held { public Mapping Map; public int Tick; } // Map null = passed through untouched

    private readonly Dictionary<uint, Held> held = new Dictionary<uint, Held>();
    private readonly int[] lastLaunch = new int[4];
    private readonly bool[] launchedOnce = new bool[4];
    private readonly Decision result = new Decision();

    public bool FnLock;

    // The returned Decision is reused, read it before the next call.
    // tick is milliseconds, same clock as KBDLLHOOKSTRUCT.time (wraps around).
    public Decision OnKey(uint vk, bool down, bool fromA1843, bool modifiers, int tick) {
        result.Clear();
        if (!IsCandidate(vk)) return result;

        Held h;
        bool isHeld = held.TryGetValue(vk, out h);

        if (!down) {
            if (!isHeld) return result; // press was never seen (hook installed late): leave it alone
            held.Remove(vk);
            if (h.Map == null) return result;
            result.Swallow = true;
            if (h.Map.Kind == MapKind.Remap) result.Add(h.Map.To, true);
            return result;
        }

        if (isHeld && unchecked(tick - h.Tick) <= StaleMs) {
            // Auto-repeat: keep doing what the first press did
            h.Tick = tick;
            if (h.Map == null) return result;
            result.Swallow = true;
            if (h.Map.Kind == MapKind.Remap && h.Map.Repeats) result.Add(h.Map.To, false);
            return result;
        }

        if (isHeld) {
            // Release was lost: close the old press before starting a new one
            held.Remove(vk);
            if (h.Map != null && h.Map.Kind == MapKind.Remap) result.Add(h.Map.To, true);
        }

        Mapping m = Find(vk, fromA1843, modifiers);
        held[vk] = new Held { Map = m, Tick = tick };
        if (m == null) return result;

        result.Swallow = true;
        switch (m.Kind) {
            case MapKind.Remap:
                result.Add(m.To, false);
                break;
            case MapKind.Combo:
                for (int i = 0; i < m.Combo.Length; i++) result.Add(m.Combo[i], false);
                for (int i = m.Combo.Length - 1; i >= 0; i--) result.Add(m.Combo[i], true);
                break;
            case MapKind.Launch:
                int idx = (int)m.App;
                if (!launchedOnce[idx] || unchecked(tick - lastLaunch[idx]) >= LaunchCooldownMs) {
                    launchedOnce[idx] = true;
                    lastLaunch[idx] = tick;
                    result.Launch = m.App;
                }
                break;
        }
        return result;
    }

    // Releases every key this remapper is still holding down. Call before unhooking.
    public Decision ReleaseAll() {
        result.Clear();
        foreach (KeyValuePair<uint, Held> kv in held) {
            Mapping m = kv.Value.Map;
            if (m != null && m.Kind == MapKind.Remap) result.Add(m.To, true);
        }
        held.Clear();
        return result;
    }

    private Mapping Find(uint vk, bool fromA1843, bool modifiers) {
        if (!fromA1843) return null;
        foreach (Mapping m in Table) {
            if (m.FromVk != vk) continue;
            if (m.FnLockOnly && !FnLock) continue;
            if (m.NoModifiers && modifiers) continue;
            return m;
        }
        return null;
    }
}

// Fixed launch targets only. Nothing here comes from a file, the registry or the command line.
static class Launcher {
    public static string PathFor(AppLaunch app) {
        switch (app) {
            case AppLaunch.Explorer: return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "explorer.exe");
            case AppLaunch.Calculator: return Path.Combine(Environment.SystemDirectory, "calc.exe");
            case AppLaunch.Notepad: return Path.Combine(Environment.SystemDirectory, "notepad.exe");
            default: return null;
        }
    }

    public static void Start(object state) {
        try {
            string path = PathFor((AppLaunch)state);
            if (path == null || !File.Exists(path)) return;
            var psi = new ProcessStartInfo(path) {
                UseShellExecute = false,
                WorkingDirectory = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile)
            };
            using (Process.Start(psi)) { }
        } catch { }
    }
}

// ---------------------------------------------------------------------------------------------
// Device matching and battery
// ---------------------------------------------------------------------------------------------
static class Device {
    private static readonly uint ListEntrySize = (uint)Marshal.SizeOf(typeof(Native.RAWINPUTDEVICELIST));

    public static bool IsA1843(string path) {
        return (HasId(path, "VID&0001004C") && HasId(path, "PID&026C")) ||
               (HasId(path, "VID_05AC") && HasId(path, "PID_026C"));
    }

    public static bool Has(string s, string token) {
        return s != null && s.IndexOf(token, StringComparison.OrdinalIgnoreCase) >= 0;
    }

    // The id must not be followed by another hex digit, so PID&026C never matches a longer id
    private static bool HasId(string s, string token) {
        if (s == null) return false;
        int from = 0;
        while (from < s.Length) {
            int i = s.IndexOf(token, from, StringComparison.OrdinalIgnoreCase);
            if (i < 0) return false;
            int end = i + token.Length;
            if (end >= s.Length || !Uri.IsHexDigit(s[end])) return true;
            from = i + 1;
        }
        return false;
    }

    // Lists A1843 raw input devices of one type (RIM_TYPEKEYBOARD or RIM_TYPEHID)
    public static void Enumerate(uint type, List<IntPtr> handles, List<string> names) {
        Native.RAWINPUTDEVICELIST[] list = null;
        uint count = 0;
        for (int attempt = 0; attempt < 3 && list == null; attempt++) {
            uint num = 0;
            if (Native.GetRawInputDeviceList(null, ref num, ListEntrySize) == uint.MaxValue || num == 0) return;
            var buf = new Native.RAWINPUTDEVICELIST[num + 4];
            uint cap = (uint)buf.Length;
            uint got = Native.GetRawInputDeviceList(buf, ref cap, ListEntrySize);
            if (got != uint.MaxValue) { list = buf; count = got; }
        }
        if (list == null) return;

        char[] nameBuf = new char[512];
        for (uint i = 0; i < count && i < list.Length; i++) {
            if (list[i].dwType != type) continue;
            string name = GetName(list[i].hDevice, ref nameBuf);
            if (!IsA1843(name)) continue;
            if (handles != null) handles.Add(list[i].hDevice);
            if (names != null) names.Add(name);
        }
    }

    private static string GetName(IntPtr hDevice, ref char[] buf) {
        uint len = 0;
        if (Native.GetRawInputDeviceInfo(hDevice, Native.RIDI_DEVICENAME, null, ref len) == uint.MaxValue || len == 0) return null;
        if (buf.Length < (int)len) buf = new char[len];
        uint cap = (uint)buf.Length;
        uint rc = Native.GetRawInputDeviceInfo(hDevice, Native.RIDI_DEVICENAME, buf, ref cap);
        if (rc == uint.MaxValue || rc == 0) return null;
        int chars = (int)Math.Min(rc, (uint)buf.Length);
        while (chars > 0 && buf[chars - 1] == '\0') chars--;
        return chars > 0 ? new string(buf, 0, chars) : null;
    }
}

// Battery input report 0x90: [0x90, flags, percent]. flags bit 0 = cable connected, bit 1 = charging.
// This is the Magic Keyboard 2 family format MagicKeyHelper reads. It is assumed, not confirmed, for the A1843.
static class BatteryReader {
    public static bool TryParse(byte[] r, int len, out int pct, out bool plugged, out bool charging) {
        pct = -1; plugged = false; charging = false;
        if (r == null || len < 3 || r.Length < 3 || r[0] != 0x90 || r[2] > 100) return false;
        charging = (r[1] & 0x02) != 0;
        plugged = charging || (r[1] & 0x01) != 0;
        pct = r[2];
        return true;
    }

    public static bool TryRead(string path, out int pct, out bool plugged, out bool charging) {
        pct = -1; plugged = false; charging = false;
        int len = UsableReportLength(path);
        if (len < 3) return false;
        IntPtr h = Native.CreateFile(path, Native.GENERIC_READ, Native.FILE_SHARE_READ | Native.FILE_SHARE_WRITE,
            IntPtr.Zero, Native.OPEN_EXISTING, 0, IntPtr.Zero);
        if (h == Native.INVALID_HANDLE_VALUE) return false;
        try {
            byte[] rep = new byte[len];
            rep[0] = 0x90;
            if (!Native.HidD_GetInputReport(h, rep, (uint)len)) return false;
            return TryParse(rep, len, out pct, out plugged, out charging);
        } finally {
            Native.CloseHandle(h);
        }
    }

    // Opens with no access rights just to read the collection's caps. Skips keyboard, consumer
    // and generic desktop collections so the battery poll never touches typing or media input.
    private static int UsableReportLength(string path) {
        IntPtr h = Native.CreateFile(path, 0, Native.FILE_SHARE_READ | Native.FILE_SHARE_WRITE,
            IntPtr.Zero, Native.OPEN_EXISTING, 0, IntPtr.Zero);
        if (h == Native.INVALID_HANDLE_VALUE) return 0;
        try {
            IntPtr pp;
            if (!Native.HidD_GetPreparsedData(h, out pp)) return 0;
            try {
                byte[] caps = new byte[64];
                if (Native.HidP_GetCaps(pp, caps) != Native.HIDP_STATUS_SUCCESS) return 0;
                int page = caps[2] | (caps[3] << 8);
                int inLen = caps[4] | (caps[5] << 8);
                if (page == 0x01 || page == 0x07 || page == 0x0C) return 0;
                return (inLen >= 3 && inLen <= 256) ? inLen : 0;
            } finally {
                Native.HidD_FreePreparsedData(pp);
            }
        } finally {
            Native.CloseHandle(h);
        }
    }
}

// Polls the battery every 2 minutes while the keyboard is connected. Reports -1 when unknown.
sealed class BatteryMonitor : IDisposable {
    public const int PollMs = 120000;
    private readonly System.Threading.Timer timer;
    private readonly Action<int, bool, bool> report; // called on a thread pool thread
    private volatile string cachedPath;
    private volatile bool active;
    private int busy;

    public BatteryMonitor(Action<int, bool, bool> report) {
        this.report = report;
        timer = new System.Threading.Timer(Tick, null, Timeout.Infinite, Timeout.Infinite);
    }

    public void SetActive(bool on) {
        active = on;
        if (!on) cachedPath = null;
        try { timer.Change(on ? 2000 : Timeout.Infinite, on ? PollMs : Timeout.Infinite); } catch (ObjectDisposedException) { }
    }

    public void Dispose() {
        active = false;
        timer.Dispose();
    }

    private void Tick(object state) {
        if (!active || Interlocked.Exchange(ref busy, 1) != 0) return;
        try {
            int pct = -1;
            bool plugged = false, charging = false;
            string path = cachedPath;
            if (path == null || !BatteryReader.TryRead(path, out pct, out plugged, out charging)) {
                path = null;
                var names = new List<string>();
                Device.Enumerate(Native.RIM_TYPEHID, null, names);
                // MagicKeyHelper found the report on Col02, so try that collection first
                names.Sort((a, b) => (Device.Has(b, "Col02") ? 1 : 0) - (Device.Has(a, "Col02") ? 1 : 0));
                foreach (string n in names) {
                    if (BatteryReader.TryRead(n, out pct, out plugged, out charging)) { path = n; break; }
                }
            }
            cachedPath = path;
            if (active) report(path != null ? pct : -1, plugged, charging);
        } catch {
        } finally {
            Interlocked.Exchange(ref busy, 0);
        }
    }
}

// Tracks whether the A1843 is connected and whether the last key came from it.
// Raw input is registered as a sink only while the A1843 is connected.
sealed class RawInputTracker : NativeWindow {
    private static readonly uint HeaderSize = (uint)Marshal.SizeOf(typeof(Native.RAWINPUTHEADER));
    private static readonly uint DeviceSize = (uint)Marshal.SizeOf(typeof(Native.RAWINPUTDEVICE));
    private IntPtr[] handles = new IntPtr[0];

    public bool Connected { get; private set; }
    public bool LastKeyWasA1843 { get; private set; }
    public event Action ConnectionChanged;

    public RawInputTracker() {
        CreateHandle(new CreateParams { Caption = "MagicNumpadKeysRawInput", Parent = Native.HWND_MESSAGE });
        Refresh(true);
    }

    private void Register(uint flags, IntPtr target) {
        var rid = new[] {
            new Native.RAWINPUTDEVICE { usUsagePage = 0x01, usUsage = 0x06, dwFlags = flags, hwndTarget = target }
        };
        Native.RegisterRawInputDevices(rid, 1, DeviceSize);
    }

    public void Unregister() { Register(Native.RIDEV_REMOVE, IntPtr.Zero); }

    private void Refresh(bool force) {
        var found = new List<IntPtr>();
        Device.Enumerate(Native.RIM_TYPEKEYBOARD, found, null);
        bool now = found.Count > 0;
        bool changed = now != Connected;
        if (now && !Connected) LastKeyWasA1843 = true;
        handles = found.ToArray();
        Connected = now;
        if (changed || force) {
            Register(now ? (Native.RIDEV_INPUTSINK | Native.RIDEV_DEVNOTIFY) : Native.RIDEV_DEVNOTIFY, Handle);
        }
        if (changed) {
            var ev = ConnectionChanged;
            if (ev != null) ev();
        }
    }

    protected override void WndProc(ref Message m) {
        if (m.Msg == Native.WM_INPUT_DEVICE_CHANGE) {
            Refresh(false);
        } else if (m.Msg == Native.WM_INPUT) {
            uint sz = HeaderSize;
            Native.RAWINPUTHEADER hdr;
            if (Native.GetRawInputData(m.LParam, Native.RID_HEADER, out hdr, ref sz, HeaderSize) == HeaderSize &&
                hdr.dwType == Native.RIM_TYPEKEYBOARD && hdr.hDevice != IntPtr.Zero) {
                // Injected input has no device handle and is ignored above
                bool isA1843 = false;
                for (int i = 0; i < handles.Length; i++) {
                    if (handles[i] == hdr.hDevice) { isA1843 = true; break; }
                }
                LastKeyWasA1843 = isA1843;
            }
        }
        base.WndProc(ref m);
    }
}

// ---------------------------------------------------------------------------------------------
// Tray app
// ---------------------------------------------------------------------------------------------
sealed class TrayApp : ApplicationContext {
    private const int LowBatteryAt = 20, LowBatteryResetAt = 25;
    private static readonly WaitCallback LaunchCallback = Launcher.Start;

    private readonly NotifyIcon tray;
    private readonly ToolStripMenuItem statusItem, fnLockItem, pauseItem;
    private readonly SynchronizationContext ui;
    private readonly RawInputTracker raw;
    private readonly BatteryMonitor battery;
    private readonly KeyRemapper remap = new KeyRemapper();
    private readonly Native.LowLevelKeyboardProc hookProc;
    private readonly Icon iconIdle, iconActive, iconFnLock, iconPaused;
    private readonly IntPtr hIdle, hActive, hFnLock, hPaused;

    private IntPtr hook = IntPtr.Zero;
    private bool hookFailed, paused, exiting;
    private int batteryPct = -1;
    private bool batteryCharging, lowNotified;

    public TrayApp() {
        iconIdle = CreateIcon(Color.FromArgb(105, 105, 110), out hIdle);
        iconActive = CreateIcon(Color.FromArgb(45, 45, 50), out hActive);
        iconFnLock = CreateIcon(Color.FromArgb(0, 120, 212), out hFnLock);
        iconPaused = CreateIcon(Color.FromArgb(190, 120, 20), out hPaused);

        var menu = new ContextMenuStrip();
        ui = SynchronizationContext.Current ?? new WindowsFormsSynchronizationContext();
        statusItem = new ToolStripMenuItem("Checking keyboard...") { Enabled = false };
        fnLockItem = new ToolStripMenuItem("Function Lock (F7-F12 as media keys)", null, (s, e) => ToggleFnLock());
        pauseItem = new ToolStripMenuItem("Pause", null, (s, e) => { paused = !paused; SyncHook(); UpdateTray(); });
        menu.Items.Add(statusItem);
        menu.Items.Add(new ToolStripSeparator());
        menu.Items.Add(fnLockItem);
        menu.Items.Add(pauseItem);
        menu.Items.Add(new ToolStripSeparator());
        menu.Items.Add(new ToolStripMenuItem("F13 Print Screen, F14 Scroll Lock, F15 Pause") { Enabled = false });
        menu.Items.Add(new ToolStripMenuItem("F16 Explorer, F17 Calculator, F18 Notepad, F19 Task Manager") { Enabled = false });
        menu.Items.Add(new ToolStripSeparator());
        menu.Items.Add("Exit", null, (s, e) => ExitApp());
        tray = new NotifyIcon { Icon = iconIdle, Text = "magic-numpad-keys", ContextMenuStrip = menu, Visible = true };

        hookProc = HookCallback;
        battery = new BatteryMonitor(OnBatteryRead);
        raw = new RawInputTracker();
        raw.ConnectionChanged += OnConnectionChanged;
        OnConnectionChanged();
    }

    private void OnConnectionChanged() {
        if (exiting) return;
        battery.SetActive(raw.Connected);
        if (!raw.Connected) { batteryPct = -1; batteryCharging = false; lowNotified = false; }
        SyncHook();
        UpdateTray();
    }

    private void OnBatteryRead(int pct, bool plugged, bool charging) {
        try {
            ui.Post(_ => {
                if (exiting || !raw.Connected) return;
                batteryPct = pct;
                batteryCharging = charging;
                if (pct >= 0) {
                    if (plugged || pct >= LowBatteryResetAt) {
                        lowNotified = false;
                    } else if (pct <= LowBatteryAt && !lowNotified) {
                        lowNotified = true;
                        try {
                            tray.ShowBalloonTip(5000, "Magic Keyboard battery low",
                                "Battery is at " + pct + "%. Connect the Lightning cable to charge it.", ToolTipIcon.None);
                        } catch { }
                    }
                }
                UpdateTray();
            }, null);
        } catch { }
    }

    // The hook is installed only while the A1843 is connected and the helper is not paused
    private void SyncHook() {
        bool want = raw.Connected && !paused && !exiting;
        if (want && hook == IntPtr.Zero) {
            hook = Native.SetWindowsHookEx(Native.WH_KEYBOARD_LL, hookProc, Native.GetModuleHandle(null), 0);
            hookFailed = hook == IntPtr.Zero;
        } else if (!want) {
            Apply(remap.ReleaseAll());
            if (hook != IntPtr.Zero) {
                Native.UnhookWindowsHookEx(hook);
                hook = IntPtr.Zero;
            }
            hookFailed = false;
        }
    }

    private void Apply(Decision d) {
        Native.Inject(d.Keys);
        if (d.Launch != AppLaunch.None) ThreadPool.QueueUserWorkItem(LaunchCallback, d.Launch);
    }

    private IntPtr HookCallback(int nCode, IntPtr wParam, IntPtr lParam) {
        if (nCode >= 0) {
            try {
                uint vk = (uint)Marshal.ReadInt32(lParam, Native.KBD_VK);
                if (KeyRemapper.IsCandidate(vk)) {
                    uint flags = (uint)Marshal.ReadInt32(lParam, Native.KBD_FLAGS);
                    int msg = wParam.ToInt32();
                    bool down = msg == Native.WM_KEYDOWN || msg == Native.WM_SYSKEYDOWN;
                    bool up = msg == Native.WM_KEYUP || msg == Native.WM_SYSKEYUP;
                    if ((flags & Native.LLKHF_INJECTED) == 0 && (down || up)) {
                        int time = Marshal.ReadInt32(lParam, Native.KBD_TIME);
                        Decision d = remap.OnKey(vk, down, raw.LastKeyWasA1843, Native.AnyModifierHeld(), time);
                        bool swallow = d.Swallow;
                        Apply(d);
                        if (swallow) return new IntPtr(1);
                    }
                }
            } catch { }
        }
        return Native.CallNextHookEx(hook, nCode, wParam, lParam);
    }

    private void ToggleFnLock() {
        remap.FnLock = !remap.FnLock;
        UpdateTray();
    }

    private void UpdateTray() {
        if (exiting) return;
        string state;
        Icon icon;
        if (!raw.Connected) { state = "keyboard not connected"; icon = iconIdle; }
        else if (paused) { state = "paused"; icon = iconPaused; }
        else if (hookFailed) { state = "key hook failed"; icon = iconPaused; }
        else if (remap.FnLock) { state = "Fn Lock on"; icon = iconFnLock; }
        else { state = "active"; icon = iconActive; }

        string bat = batteryPct >= 0 ? batteryPct + "%" + (batteryCharging ? " charging" : "") : null;
        string tip = "magic-numpad-keys: " + state + (bat != null ? " | battery " + bat : "");
        if (tip.Length > 63) tip = tip.Substring(0, 63);
        try {
            tray.Text = tip;
            tray.Icon = icon;
            statusItem.Text = "A1843: " + state + (bat != null ? ", battery " + bat : "");
            fnLockItem.Checked = remap.FnLock;
            fnLockItem.Enabled = raw.Connected && !paused;
            pauseItem.Checked = paused;
        } catch { }
    }

    private void ExitApp() {
        if (exiting) return;
        exiting = true;
        SyncHook(); // releases held keys and removes the hook
        battery.Dispose();
        raw.Unregister();
        raw.DestroyHandle();
        tray.Visible = false;
        var menu = tray.ContextMenuStrip;
        tray.ContextMenuStrip = null;
        tray.Dispose();
        if (menu != null) menu.Dispose();
        iconIdle.Dispose(); iconActive.Dispose(); iconFnLock.Dispose(); iconPaused.Dispose();
        Native.DestroyIcon(hIdle); Native.DestroyIcon(hActive); Native.DestroyIcon(hFnLock); Native.DestroyIcon(hPaused);
        ExitThread();
    }

    private static Icon CreateIcon(Color bg, out IntPtr rawHandle) {
        using (var bmp = new Bitmap(32, 32))
        using (var g = Graphics.FromImage(bmp))
        using (var font = new Font("Segoe UI", 14, FontStyle.Bold, GraphicsUnit.Pixel))
        using (var fmt = new StringFormat { Alignment = StringAlignment.Center, LineAlignment = StringAlignment.Center }) {
            g.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
            g.TextRenderingHint = System.Drawing.Text.TextRenderingHint.AntiAlias;
            g.Clear(Color.Transparent);
            using (var b = new SolidBrush(bg)) g.FillEllipse(b, 1, 1, 30, 30);
            g.DrawString("fn", font, Brushes.White, new RectangleF(0, -1, 32, 32), fmt);
            rawHandle = bmp.GetHicon();
            return Icon.FromHandle(rawHandle);
        }
    }
}

#if !LOGIC_TESTS
static class Program {
    [STAThread]
    static int Main() {
        bool createdNew;
        using (new Mutex(true, "Local\\MagicNumpadKeys_SingleInstance", out createdNew)) {
            if (!createdNew) return 0;
            Application.EnableVisualStyles();
            Application.Run(new TrayApp());
        }
        return 0;
    }
}
#endif
