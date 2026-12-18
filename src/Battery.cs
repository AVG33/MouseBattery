using System;
using System.Runtime.InteropServices;
using Microsoft.Win32.SafeHandles;
using System.Threading;
using System.Diagnostics;
using System.ComponentModel;

using System.Collections.Generic;
using System.Text;
using System.Linq;

public class Reading
{
    public readonly string Name, Link, Status, Key;
    internal string[] Interfaces = new string[0];
    internal string Source = "";
    internal bool MayaEditor;
    public readonly int Percent;
    public readonly bool Charging;
    public bool Low
    {
        get
        {
            return Percent >= 0 && Percent < 20 && !Charging;
        }
    }
    public Reading(string link, string status, int percent = -1, bool charging = false, string name = "Mouse Battery", string key = "")
    {
        Name = name;
        Link = link;
        Status = status;
        Percent = percent;
        Charging = charging;
        Key = key;
    }
    public string Summary
    {
        get
        {
            string name = Name.Length > 22 ? Name.Substring(0, 21) + "…" : Name;
            string s = name + "  " + (Percent < 0 ? "" : Percent + "%  ") + Status + (Link == "" ? "" : " · " + Link);
            return s.Length <= 63 ? s : s.Substring(0, 62) + "…";
        }
    }
    public static Reading Level(string name, string key, string link, int percent, bool? charging)
    {
        if (percent < 0 || percent > 100)
            return null;
        string status = charging == true ? "Заряжается" : percent == 100 ? "Полностью заряжена" : charging == false ? "Не заряжается" : "Статус зарядки неизвестен";
        return new Reading(link, status, percent, charging == true, name, key);
    }
}

public static partial class Sensors
{
    [DllImport("hid.dll")] static extern void HidD_GetHidGuid(out Guid guid);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_Interface_List_SizeW(out int count, ref Guid guid, string id, int flags);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_Interface_ListW(ref Guid guid, string id, IntPtr list, int count, int flags);
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)] static extern SafeFileHandle CreateFile(string path, uint access, int share, IntPtr security, int mode, uint flags, IntPtr template);
    [DllImport("hid.dll")] static extern bool HidD_GetPreparsedData(SafeFileHandle h, out IntPtr d);
    [DllImport("hid.dll")] static extern bool HidD_FreePreparsedData(IntPtr d);
    [DllImport("hid.dll")] static extern int HidP_GetCaps(IntPtr d, [Out] ushort[] caps);
    [DllImport("hid.dll", SetLastError = true)] static extern bool HidD_GetFeature(SafeFileHandle h, [In, Out] byte[] bytes, int size);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool ReadFile(SafeFileHandle h, IntPtr buffer, int size, IntPtr count, IntPtr ov);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool GetOverlappedResult(SafeFileHandle h, IntPtr ov, out int count, bool wait);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool CancelIoEx(SafeFileHandle h, IntPtr ov);
    internal static string[] Paths(Guid? service = null)
    {
        Guid guid;
        HidD_GetHidGuid(out guid);
        if (service.HasValue)
            guid = service.Value;
        for (int i = 0; i < 3; i++)
        {
            int length;
            if (CM_Get_Device_Interface_List_SizeW(out length, ref guid, null, 0) != 0)
                break;
            IntPtr mem = Marshal.AllocHGlobal(length * 2);
            try
            {
                if (CM_Get_Device_Interface_ListW(ref guid, null, mem, length, 0) == 0)
                    return Marshal.PtrToStringUni(mem, length).Split(new char[] { '\0' }, StringSplitOptions.RemoveEmptyEntries);
            }
            finally { Marshal.FreeHGlobal(mem); }
        }
        throw new InvalidOperationException("Список устройств недоступен");
    }

    [DllImport("hid.dll")] static extern bool HidD_SetFeature(SafeFileHandle h, byte[] buf, int len);
    [DllImport("hid.dll")] static extern bool HidD_GetInputReport(SafeFileHandle h, [In, Out] byte[] buf, int len);
    [DllImport("hid.dll")] static extern int HidP_GetValueCaps(int type, [Out] byte[] caps, ref ushort count, IntPtr data);
    [DllImport("hid.dll")] static extern int HidP_GetUsageValue(int type, ushort page, ushort collection, ushort usage, out uint value, IntPtr data, byte[] report, int size);
    [StructLayout(LayoutKind.Sequential)]
    struct Key
    {
        public Guid guid; public int index;
        public Key(string id, int pid)
        {
            guid = new Guid(id);
            index = pid;
        }
    }
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_ID_List_SizeW(out int len, string filter, int flags);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Get_Device_ID_ListW(string filter, IntPtr mem, int len, int flags);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Locate_DevNodeW(out uint node, string id, int flags);
    [DllImport("cfgmgr32.dll")] static extern int CM_Get_DevNode_Status(out uint status, out uint problem, uint node, int flags);
    [DllImport("cfgmgr32.dll", CharSet = CharSet.Unicode)] static extern int CM_Get_DevNode_PropertyW(uint node, ref Key key, out uint type, [Out] byte[] data, ref int length, int flags);
    static readonly Key Group = new Key("8c7ed206-3f8a-4827-b3ab-ae9e1faefc6c", 2),
        Title = new Key("a45c254e-df1c-4efd-8020-67d146a850e0", 14),
        Bus = new Key("540b947e-8b40-45bc-a8a2-6a0b894cbda2", 4),
        LevelKey = new Key("104ea319-6ee2-4701-bd47-8ddbf425bbe5", 2);
    static string[] IDs(string filter = null)
    {
        int flags = filter == null ? 0x100 : 0x300;
        for (int tries = 0; tries < 3; tries++)
        {
            int n;
            if (CM_Get_Device_ID_List_SizeW(out n, filter, flags) != 0 || n < 1)
                break;
            var mem = Marshal.AllocHGlobal(n * 2);
            try
            {
                if (CM_Get_Device_ID_ListW(filter, mem, n, flags) == 0)
                    return Marshal.PtrToStringUni(mem, n).Split(new[] { '\0' }, StringSplitOptions.RemoveEmptyEntries);
            }
            finally { Marshal.FreeHGlobal(mem); }
        }
        return new string[0];
    }
    static byte[] Prop(uint dev, Key key)
    {
        var value = new byte[1024];
        int length = value.Length;
        uint type;
        if (CM_Get_DevNode_PropertyW(dev, ref key, out type, value, ref length, 0) != 0)
            return null;
        Array.Resize(ref value, length);
        return value;
    }
    static string Text(uint dev, Key key)
    {
        var bytes = Prop(dev, key);
        return bytes == null ? "" : Encoding.Unicode.GetString(bytes).Trim('\0', ' ');
    }
    static string Container(string id, out uint node)
    {
        if (CM_Locate_DevNodeW(out node, id, 0) != 0)
            return "";
        var data = Prop(node, Group);
        if (data == null || data.Length != 16)
            return "";
        var guid = new Guid(data);
        return guid == Guid.Empty || guid == new Guid("00000000-0000-0000-ffff-ffffffffffff") ? "" : guid.ToString();
    }
    class Mouse
    {
        public string id, name = "Мышь", link = "USB";
        public int level = -1;
        public bool bt, connected, keyboard;
        public List<string> paths = new List<string>();
    }
    static Dictionary<string, Mouse> Devices()
    {
        var groups = new Dictionary<string, Mouse>();
        uint node;
        foreach (string id in IDs("{4D36E96F-E325-11CE-BFC1-08002BE10318}"))
        {
            string k = Container(id, out node);
            if (k != "")
            {
                Mouse mouse;
                if (!groups.TryGetValue(k, out mouse))
                    groups[k] = mouse = new Mouse { id = k };
                if (id.ToUpperInvariant().Contains("&MI_01&COL"))
                    mouse.keyboard = true;
            }
        }
        foreach (string id in IDs())
        {
            if (!id.StartsWith("HID\\") && !id.StartsWith("BTH") && !id.StartsWith("USB\\"))
                continue;
            string k = Container(id, out node);
            Mouse m;
            if (!groups.TryGetValue(k, out m))
                continue;
            bool bt = id.StartsWith("BTH");
            if (bt)
            {
                m.link = "Bluetooth";
                m.bt = true;
                uint status, problem;
                if (CM_Get_DevNode_Status(out status, out problem, node, 0) == 0 && (status & 0x2000000) == 0 && (status & 8) != 0)
                    m.connected = true;
                if (id.Contains("\\DEV_"))
                {
                    var title = Text(node, Title);
                    if (title.Length != 0)
                        m.name = title;
                }
            }
            if (id.StartsWith("USB\\") && !m.bt)
            {
                var name = Text(node, Bus);
                if (name.Length > 0)
                    m.name = name;
            }
            var level = Prop(node, LevelKey);
            if (level != null && level.Length == 1 && level[0] <= 100)
                m.level = level[0];
        }
        foreach (var path in Paths())
        {
            int end = path.LastIndexOf("#{", StringComparison.Ordinal);
            if (end <= 4)
                continue;
            var id = path.Substring(4, end - 4).Replace('#', '\\').ToUpperInvariant();
            Mouse m;
            if (groups.TryGetValue(Container(id, out node), out m))
                m.paths.Add(path.ToLowerInvariant());
        }
        return groups;
    }

    // Only query feature 0x83 on known mouse IDs and the expected vendor collection.
    internal static bool Supports83(string p)
    {
        if (p.Contains("vid_373e&pid_"))
            return new[] { "001c", "001d", "001e", "0016", "000a", "0009", "0039", "0038", "0067", "0066" }.Any(pid => p.Contains("pid_" + pid));
        if (p.Contains("vid_37b0&pid_"))
            return "001f 0005 000b 000c 001c 001e 0009 000f 0010 0011 0013 0015 0007 000d 000e 0017 0019 001b 0021 0003 0023 0030 0032 0040 0025 0027 0028 002b 002a 003e 003f 002c 0052 003a 003b 0044 003c 0050 0042 0056 0046 0054".Split(' ').Any(pid => p.Contains("pid_" + pid));
        return p.Contains("vid_36a7&pid_a880") || p.Contains("vid_33e4&pid_3854");
    }
    internal static Reading Decode83(byte[] data, string name, string id, string link)
    {
        if (data == null || data.Length < 8)
            return null;
        int start = data[0] == 0 ? 1 : 0;
        if (data.Length < start + 8 || data[start] != 0xa1 || data[start + 3] != 2 || data[start + 5] != 0x83)
            return null;
        int state = data[start + 6], percent = data[start + 7];
        if (state > 1 || percent == 0 || percent > 100)
            return null;
        return Reading.Level(name, id, link, percent, state == 1);
    }
    static Reading Query83(Mouse m, string p)
    {
        if (!Supports83(p))
            return null;
        using (var h = CreateFile(p, 0xc0000000, 3, IntPtr.Zero, 3, 0, IntPtr.Zero))
        {
            IntPtr d;
            if (h.IsInvalid || !HidD_GetPreparsedData(h, out d))
                return null;
            ushort[] caps = new ushort[32];
            try
            {
                if (HidP_GetCaps(d, caps) != 0x110000 || caps[1] != 0xffff || caps[0] != 0 || caps[4] != 65)
                    return null;
            }
            finally { HidD_FreePreparsedData(d); }
            if (p.Contains("vid_373e&pid_001") && !p.Contains("&mi_02"))
                return null;
            string name = m.name;
            if (p.Contains("vid_373e&pid_001c") || p.Contains("vid_373e&pid_001d") || p.Contains("vid_373e&pid_001e"))
                name = "LAMZU Maya X";
            bool radio = p.Contains("vid_373e&pid_001e") || p.Contains("vid_373e&pid_001d") ||
              p.Contains("pid_a880") || p.Contains("pid_3854") ||
              System.Text.RegularExpressions.Regex.IsMatch(m.name, @"dongle|receiver|2\.4g", System.Text.RegularExpressions.RegexOptions.IgnoreCase);
            var link = radio ? "2,4 ГГц" : "USB";
            var cmd = new byte[65];
            cmd[3] = cmd[4] = 2;
            cmd[6] = 0x83;
            if (!HidD_SetFeature(h, cmd, cmd.Length))
                return null;
            for (int i = 0; i < 2; i++)
            {
                Thread.Sleep(125);
                var reply = new byte[65];
                if (HidD_GetFeature(h, reply, reply.Length))
                {
                    var r = Decode83(reply, name, m.id, link);
                    if (r != null)
                        return r;
                }
            }
            return new Reading(link, "Нет ответа от мыши", -1, false, name, m.id);
        }
    }

    // HID Generic Device Controls / Battery Strength (06:20) and Battery System / RelativeStateOfCharge.
    static Reading Standard(Mouse m, string path)
    {
        using (var h = CreateFile(path, 0, 3, IntPtr.Zero, 3, 0, IntPtr.Zero))
        {
            IntPtr d;
            if (h.IsInvalid || !HidD_GetPreparsedData(h, out d))
                return null;
            try
            {
                var caps = new ushort[32];
                if (HidP_GetCaps(d, caps) != 0x110000 || (caps[1] == 1 && caps[0] == 6))
                    return null;
                foreach (int type in new[] { 2, 0 })
                {
                    ushort count = caps[type == 2 ? 30 : 24];
                    if (count == 0 || count > 512)
                        continue;
                    var values = new byte[count * 72];
                    if (HidP_GetValueCaps(type, values, ref count, d) != 0x110000)
                        continue;
                    for (int i = 0; i < count; i++)
                    {
                        int j = i * 72;
                        ushort page = BitConverter.ToUInt16(values, j), usage = BitConverter.ToUInt16(values, j + 56);
                        if (!((page == 6 && usage == 0x20) || (page == 0x85 && usage == 0x64)))
                            continue;
                        int lo = BitConverter.ToInt32(values, j + 40), hi = BitConverter.ToInt32(values, j + 44);
                        if (lo != 0 || hi < 1 || hi > 65535)
                            continue;
                        var buf = new byte[caps[type == 2 ? 4 : 2]];
                        if (buf.Length < 2)
                            continue;
                        buf[0] = values[j + 2];
                        if (!(type == 2 ? HidD_GetFeature(h, buf, buf.Length) : HidD_GetInputReport(h, buf, buf.Length)))
                            continue;
                        uint value;
                        if (HidP_GetUsageValue(type, page, BitConverter.ToUInt16(values, j + 6), usage, out value, d, buf, buf.Length) == 0x110000 && value <= hi)
                            return Reading.Level(m.name, m.id, m.link, (int)Math.Round(value * 100.0 / hi), null);
                    }
                }
            }
            finally { HidD_FreePreparsedData(d); }
        }
        return null;
    }
    internal static List<Reading> Poll()
    {
        var results = new List<Reading>();
        foreach (var m in Devices().Values)
        {
            try
            {
                Reading r = null;
                string source = "HID";
                foreach (string p in m.paths)
                {
                    var v = Query83(m, p);
                    if (v != null)
                    {
                        r = v;
                        r.MayaEditor = p.Contains("vid_373e&pid_001c&") || p.Contains("vid_373e&pid_001d&") || p.Contains("vid_373e&pid_001e&");
                        source = "HID · 0x83";
                    }
                    if (r != null && r.Percent >= 0)
                        break;
                }
                if (r == null && m.level >= 0 && (!m.bt || m.connected))
                {
                    r = Reading.Level(m.name, m.id, m.link, m.level, null);
                    source = "Windows";
                }
                if (r == null && m.bt && m.connected)
                {
                    r = BluetoothLevel(m);
                    if (r != null) source = "Bluetooth LE";
                }
                if (r == null)
                {
                    r = Logitech(m);
                    if (r != null) source = "Logitech HID++";
                }
                if (r == null)
                    foreach (string p in m.paths)
                    {
                        r = Standard(m, p);
                        if (r != null)
                            break;
                    }
                if (r != null)
                {
                    r.Interfaces = m.paths.ToArray();
                    r.Source = source;
                    results.Add(r);
                    continue;
                }
                m.keyboard = m.keyboard && m.paths.Any(p => p.Contains("&mi_00"));
                if (!m.keyboard && m.paths.Count != 0 && (!m.bt || m.connected))
                    results.Add(new Reading(m.link, "Заряд недоступен", -1, false, m.name, m.id) { Interfaces = m.paths.ToArray() });
            }
            catch (Exception) { results.Add(new Reading(m.link, "Нет ответа", -1, false, m.name, m.id)); }
        }
        return results.OrderByDescending(x => x.Percent >= 0).ThenBy(x => x.Name).ToList();
    }
}
