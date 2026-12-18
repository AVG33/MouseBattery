using Microsoft.Win32.SafeHandles;
using System;
using System.Threading;
using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
public static partial class Sensors
{
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool WriteFile(SafeFileHandle h, IntPtr buffer, int size, IntPtr count, IntPtr ov);
    static int Transfer(SafeFileHandle h, byte[] buf, bool send, int timeout)
    {
        using (ManualResetEvent done = new ManualResetEvent(false))
        {
            int bytes = IntPtr.Size * 3 + 8;
            IntPtr ov = Marshal.AllocHGlobal(bytes + buf.Length);
            try
            {
                Marshal.Copy(new byte[bytes], 0, ov, bytes);
                Marshal.WriteIntPtr(ov, bytes - IntPtr.Size, done.SafeWaitHandle.DangerousGetHandle());
                IntPtr dest = IntPtr.Add(ov, bytes);
                if (send)
                    Marshal.Copy(buf, 0, dest, buf.Length);
                if (!(send ? WriteFile(h, dest, buf.Length, IntPtr.Zero, ov) : ReadFile(h, dest, buf.Length, IntPtr.Zero, ov)))
                {
                    if (Marshal.GetLastWin32Error() != 997)
                        throw new Win32Exception();
                    if (!done.WaitOne(timeout))
                        CancelIoEx(h, ov);
                }
                int read;
                if (!GetOverlappedResult(h, ov, out read, true))
                    throw new Win32Exception();
                if (!send)
                    Marshal.Copy(dest, buf, 0, read);
                return read;
            }
            finally { Marshal.FreeHGlobal(ov); }
        }
    }

    // HID++ 2.0 long messages. Ask only for device identity and battery features.
    static byte[] Ask(SafeFileHandle h, int slot, int feature, int fn, int a = 0, int b = 0)
    {
        byte[] query = new byte[20];
        query[0] = 0x11;
        query[1] = (byte)slot;
        query[2] = (byte)feature;
        query[3] = (byte)((fn << 4) | 0x0d);
        query[4] = (byte)a;
        query[5] = (byte)b;
        try
        {
            if (Transfer(h, query, true, 200) != 20)
                return null;
            var sw = Stopwatch.StartNew();
            while (sw.ElapsedMilliseconds < 180)
            {
                var reply = new byte[20];
                if (Transfer(h, reply, false, 180) != 20 || reply[0] != 17 || reply[1] != slot)
                    continue;
                if (reply[2] == 0xff && reply[3] == feature && reply[4] == query[3])
                    return null;
                if (reply[2] == feature && reply[3] == query[3])
                    return reply;
            }
        }
        catch (Win32Exception) { }
        return null;
    }
    static int Index(SafeFileHandle h, int slot, int feature)
    {
        byte[] reply = Ask(h, slot, 0, 0, feature >> 8, feature & 255);
        return reply == null ? 0 : reply[4];
    }
    internal static Reading DecodeLogi(byte[] r, string name, string id, string link)
    {
        if (r == null || r.Length < 7 || r[0] != 17 || r[4] > 100 || r[6] > 6)
            return null;
        if (r[6] == 5 || r[6] == 6)
            return new Reading(link, "Ошибка батареи", -1, false, name, id);
        if (r[6] == 3)
            return Reading.Level(name, id, link, 100, false);
        if (r[4] == 0)
            return null;
        return Reading.Level(name, id, link, r[4], r[6] != 0);
    }
    static Reading Logitech(Mouse m)
    {
        foreach (var path in m.paths)
        {
            if (!path.Contains("vid_046d&") && !path.Contains("vid&0002046d") && !path.Contains("vid&0001046d"))
                continue;
            using (var h = CreateFile(path, 0xc0000000, 3, IntPtr.Zero, 3, 0x40000000, IntPtr.Zero))
            {
                IntPtr d;
                if (h.IsInvalid || !HidD_GetPreparsedData(h, out d))
                    continue;
                var caps = new ushort[32];
                try
                {
                    if (HidP_GetCaps(d, caps) != 0x110000 || caps[2] != 20 || caps[3] != 20)
                        continue;
                    if (!(caps[1] == 0xff00 && caps[0] == 2) && !(caps[1] == 0xff43 && caps[0] == 0x202))
                        continue;
                }
                finally { HidD_FreePreparsedData(d); }
                bool receiver = !m.bt && (path.Contains("pid_c5") || m.name.ToLowerInvariant().Contains("receiver"));
                foreach (int slot in receiver ? new[] { 1, 2, 3, 4, 5, 6 } : new[] { 255, 1 })
                {
                    int identity = Index(h, slot, 5);
                    if (identity == 0)
                        continue;
                    var kind = Ask(h, slot, identity, 2);
                    if (kind == null || (kind[4] != 3 && kind[4] != 5))
                        continue;
                    int battery = Index(h, slot, 0x1004), fn = 1;
                    if (battery == 0)
                    {
                        battery = Index(h, slot, 0x1000);
                        fn = 0;
                    }
                    if (battery == 0)
                        continue;
                    var data = Ask(h, slot, battery, fn);
                    var title = Ask(h, slot, identity, 0);
                    var name = "Logitech";
                    if (title != null && title[4] > 0 && title[4] <= 64)
                    {
                        var label = new byte[title[4]];
                        for (int start = 0; start < label.Length; start += 16)
                        {
                            var piece = Ask(h, slot, identity, 1, start);
                            if (piece == null)
                                break;
                            Array.Copy(piece, 4, label, start, Math.Min(16, label.Length - start));
                        }
                        var text = Encoding.UTF8.GetString(label).Trim('\0', ' ');
                        if (text.Length > 0)
                            name = text;
                    }
                    var result = DecodeLogi(data, name, m.id, receiver ? "2,4 ГГц" : m.link);
                    if (result != null)
                        return result;
                }
            }
        }
        return null;
    }
}
