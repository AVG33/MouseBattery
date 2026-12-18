using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;

internal static class MouseInfo
{
    internal static string Hardware(Reading r)
    {
        foreach (var path in r.Interfaces)
        {
            var match = Regex.Match(path, @"vid(?:_|&[0-9a-f]{4})([0-9a-f]{4})&pid[_&]([0-9a-f]{4})", RegexOptions.IgnoreCase);
            if (match.Success) return (match.Groups[1].Value + ":" + match.Groups[2].Value).ToUpperInvariant();
        }
        return "";
    }

    internal static string Family(Reading r)
    {
        if (r.MayaEditor) return "LAMZU Maya X";
        string name = r.Name.ToUpperInvariant(), code = Hardware(r);
        if (name.Contains("MX MASTER") || name.Contains("MX ANYWHERE") || name.Contains("MX VERTICAL"))
            return "Logitech MX";
        if (Regex.IsMatch(name, @"\bG\s?(305|304|502|703|903|309|604|PRO)\b|SUPERLIGHT"))
            return "Logitech G";
        if (name.Contains("LOGITECH") || code.StartsWith("046D:") || r.Source == "Logitech HID++") return "Logitech";
        if (name.Contains("RAZER") || code.StartsWith("1532:")) return "Razer";
        if (name.Contains("STEELSERIES") || code.StartsWith("1038:")) return "SteelSeries";
        if (name.Contains("LAMZU") || code.StartsWith("373E:")) return "LAMZU";
        if (name.Contains("CORSAIR") || code.StartsWith("1B1C:")) return "Corsair";
        if (name.Contains("PULSAR")) return "Pulsar";
        return r.Link == "Bluetooth" ? "Bluetooth" : "HID";
    }

    internal static string Tip(Reading r)
    {
        switch (Family(r))
        {
            case "Logitech MX": return "Жесты и функции колеса настраиваются в Logi Options+.";
            case "Logitech G": return "Профили, DPI и назначения кнопок доступны в Logitech G HUB.";
            case "Razer": return "Для настройки DPI и кнопок используйте Razer Synapse.";
            case "SteelSeries": return "Настройки сенсора ищите в разделе Engine приложения SteelSeries GG.";
            case "Corsair": return "Для настройки профилей и подсветки используйте Corsair iCUE.";
            case "LAMZU Maya X": return "DPI, профили и макросы доступны в редакторе Maya X.";
            case "LAMZU": return "Для параметров сенсора откройте утилиту своей модели LAMZU.";
            default: return r.Link == "Bluetooth" ? "Если заряд недоступен, проверьте подключение в параметрах Bluetooth." :
                "Для настройки DPI используйте кнопку на мыши или приложение производителя.";
        }
    }
}

// Foreground raw input only. Never suppress normal mouse events or count another mouse.
internal sealed class MouseInput
{
    [StructLayout(LayoutKind.Sequential)]
    struct Device { public ushort page, usage; public uint flags; public IntPtr target; }
    [DllImport("user32.dll")] static extern bool RegisterRawInputDevices(Device[] devices, uint count, uint size);
    [DllImport("user32.dll")] static extern uint GetRawInputData(IntPtr input, uint cmd, byte[] buffer, ref uint size, uint header);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern uint GetRawInputDeviceInfoW(IntPtr device, uint cmd, StringBuilder name, ref uint size);
    readonly byte[] buffer = new byte[128];
    readonly Dictionary<IntPtr, bool> matches = new Dictionary<IntPtr, bool>();
    string[] paths = new string[0];
    internal int Moves, Wheel;
    internal readonly int[] Clicks = new int[5];

    internal void Select(string[] interfaces)
    {
        paths = interfaces;
        matches.Clear();
        Moves = Wheel = 0;
        Array.Clear(Clicks, 0, Clicks.Length);
    }
    internal bool Register(IntPtr target)
    {
        var device = new Device { page = 1, usage = 2, target = target, flags = target == IntPtr.Zero ? 1u : 0u };
        return RegisterRawInputDevices(new[] { device }, 1, (uint)Marshal.SizeOf(device));
    }
    internal void Read(IntPtr input)
    {
        uint size = (uint)buffer.Length;
        int offset = 8 + IntPtr.Size * 2;
        uint n = GetRawInputData(input, 0x10000003, buffer, ref size, (uint)offset);
        if (n > buffer.Length || n < offset + 24 || BitConverter.ToUInt32(buffer, 0) != 0) return;
        var id = IntPtr.Size == 8 ? new IntPtr(BitConverter.ToInt64(buffer, 8)) : new IntPtr(BitConverter.ToInt32(buffer, 8));
        bool match;
        if (!matches.TryGetValue(id, out match))
        {
            uint len = 1024;
            var name = new StringBuilder((int)len);
            if (GetRawInputDeviceInfoW(id, 0x20000007, name, ref len) == UInt32.MaxValue) return;
            string path = name.ToString();
            match = Array.Exists(paths, p => String.Equals(p, path, StringComparison.OrdinalIgnoreCase));
            matches[id] = match;
        }
        if (match) Count(BitConverter.ToUInt16(buffer, offset + 4), BitConverter.ToInt16(buffer, offset + 6),
            BitConverter.ToInt64(buffer, offset + 12) != 0);
    }
    internal void Count(int flags, int delta, bool moved)
    {
        if (moved) Moves++;
        for (int i = 0; i < 5; i++)
            if ((flags & (1 << (i * 2))) != 0) Clicks[i]++;
        if ((flags & 1024) != 0) Wheel += Math.Abs(delta);
    }
}
