using System;
using System.Runtime.InteropServices;
using System.Windows.Forms;
using System.Drawing;
[StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
public struct NotifyData
{
    public int size;
    public IntPtr h;
    public int id, flags, msg;
    public IntPtr icon;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string tip;
    public int state, mask;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string info;
    public int timeout;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string caption;
    public int infoFlags;
    public Guid guid;
    public IntPtr balloon;
}
static class Overflow
{
    [DllImport("shell32.dll", CharSet = CharSet.Unicode)] static extern bool Shell_NotifyIcon(int action, ref NotifyData n);
    public const int Callback = 0x8000 + 257;
    static Guid Identity()
    {
        using (var hash = System.Security.Cryptography.SHA256.Create())
        {
            byte[] bytes = hash.ComputeHash(System.Text.Encoding.UTF8.GetBytes("MouseBattery overflow " + Application.ExecutablePath.ToUpperInvariant()));
            Array.Resize(ref bytes, 16);
            return new Guid(bytes);
        }
    }
    static readonly Guid uid = Identity();
    public static bool Update(IntPtr window, Icon icon, string summary)
    {
        var data = new NotifyData { h = window, size = Marshal.SizeOf(typeof(NotifyData)), id = 2, flags = 1 | 2 | 4 | 32, msg = Callback, icon = icon.Handle, tip = summary, guid = uid };
        return Shell_NotifyIcon(1, ref data) || Shell_NotifyIcon(0, ref data);
    }
    public static void Remove(IntPtr window)
    {
        var data = new NotifyData { h = window, size = Marshal.SizeOf(typeof(NotifyData)), id = 2, flags = 32, guid = uid };
        Shell_NotifyIcon(2, ref data);
    }
}
