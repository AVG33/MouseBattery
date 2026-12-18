using System;
using System.IO;
using Microsoft.Win32;
using System.Windows.Forms;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;
[StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
public struct TrayItem
{
    [MarshalAs(UnmanagedType.LPWStr)] public string app;
    [MarshalAs(UnmanagedType.LPWStr)] public string tip;
    public IntPtr icon, window;
    public uint pref, id;
    public Guid guid;
}
[ComVisible(true), Guid("D782CCBA-AFB0-43F1-94DB-FDA3779EACCB"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IObserver
{
    [PreserveSig] int Notify(uint change, IntPtr ptr);
}
[ComImport, Guid("D133CE13-3537-48BA-93A7-AFCD5D2053B4"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface ITray
{
    void RegisterCallback([MarshalAs(UnmanagedType.Interface)] IObserver observer, out uint cookie);
    void UnregisterCallback(uint cookie);
    void SetPreference(IntPtr item);
}


[ComVisible(true), ClassInterface(ClassInterfaceType.None)]
public class PinTray : IObserver
{
    uint targetPid;
    int target;
    ITray shell;
    bool seen, correct;
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    public int Notify(uint change, IntPtr ptr)
    {
        if (ptr == IntPtr.Zero || seen)
            return 0;
        var i = (TrayItem)Marshal.PtrToStructure(ptr, typeof(TrayItem));
        uint pid;
        if (i.window == IntPtr.Zero || GetWindowThreadProcessId(i.window, out pid) == 0 || pid != targetPid ||
            String.IsNullOrEmpty(i.tip))
            return 0;
        seen = true;
        correct = i.pref == target;
        // The shell owns the complete record, including version-specific fields.
        // Use it only during this callback and restore the original value.
        if (!correct && shell != null)
        {
            int offset = Marshal.OffsetOf(typeof(TrayItem), "pref").ToInt32();
            Marshal.WriteInt32(ptr, offset, target);
            try
            {
                shell.SetPreference(ptr);
            }
            catch (COMException) { }
            finally { Marshal.WriteInt32(ptr, offset, (int)i.pref); }
        }
        return 0;
    }
    static bool Inspect(ITray t, uint pid, int target, bool change)
    {
        var sink = new PinTray { targetPid = pid, target = target, shell = change ? t : null };
        uint cookie;
        t.RegisterCallback(sink, out cookie);
        sink.shell = null;
        t.UnregisterCallback(cookie);
        return sink.correct;
    }
    static bool Legacy(bool pin)
    {
        uint pid;
        using (var p = Process.GetCurrentProcess())
            pid = (uint)p.Id;
        var instance = Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("25DEAD04-1EAC-4911-9E3A-AD0A4AB560FD")));
        try
        {
            var tray = (ITray)instance;
            int target = pin ? 2 : 0;
            return Inspect(tray, pid, target, true) || Inspect(tray, pid, target, false);
        }
        finally { Marshal.ReleaseComObject(instance); }
    }

    [DllImport("shell32.dll")] static extern int SHGetKnownFolderPath(ref Guid id, uint flags, IntPtr token, out IntPtr path);
    internal static bool Matches(string raw, string exe)
    {
        if (String.IsNullOrWhiteSpace(raw))
            return false;
        string path = Environment.ExpandEnvironmentVariables(raw.Trim().Trim('"'));
        if (!String.Equals(Path.GetFileName(path), Path.GetFileName(exe), StringComparison.OrdinalIgnoreCase))
            return false;
        if (path.StartsWith("{"))
        {
            int end = path.IndexOf('}');
            Guid id;
            if (end < 0 || !Guid.TryParse(path.Substring(0, end + 1), out id))
                return false;
            IntPtr mem = IntPtr.Zero;
            try
            {
                if (SHGetKnownFolderPath(ref id, 0, IntPtr.Zero, out mem) != 0 || mem == IntPtr.Zero)
                    return false;
                path = Path.Combine(Marshal.PtrToStringUni(mem), path.Substring(end + 1).TrimStart('\\', '/'));
            }
            finally { if (mem != IntPtr.Zero) Marshal.FreeCoTaskMem(mem); }
        }
        if (path.StartsWith(@"\\?\"))
            path = path.Substring(4);
        return Path.IsPathRooted(path) && String.Equals(Path.GetFullPath(path), Path.GetFullPath(exe), StringComparison.OrdinalIgnoreCase);
    }
    // Windows 11 may record a known-folder identifier instead of a drive path.
    internal static bool Modern(RegistryKey root, string exe, bool pin)
    {
        if (root == null)
            return false;
        bool found = false;
        int target = pin ? 1 : 0;
        foreach (var name in root.GetSubKeyNames())
        {
            try
            {
                using (var entry = root.OpenSubKey(name))
                {
                    if (entry == null || !Matches(entry.GetValue("ExecutablePath") as string, exe))
                        continue;
                    if (Convert.ToInt32(entry.GetValue("IsPromoted", -1)) == target)
                    {
                        found = true;
                        continue;
                    }
                }
                using (var entry = root.OpenSubKey(name, true))
                {
                    if (entry == null || !Matches(entry.GetValue("ExecutablePath") as string, exe))
                        continue;
                    entry.SetValue("IsPromoted", target, RegistryValueKind.DWord);
                    if (Convert.ToInt32(entry.GetValue("IsPromoted", -1)) == target)
                        found = true;
                }
            }
            catch (UnauthorizedAccessException) { }
            catch (IOException) { }
            catch (ArgumentException) { }
            catch (FormatException) { }
        }
        return found;
    }
    internal static bool ModernSystem
    {
        get
        {
            try
            {
                return Convert.ToInt32(Registry.GetValue(@"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber", "0")) >= 22621;
            }
            catch { return false; }
        }
    }
    internal static bool Apply(bool pin, int attempt)
    {
        try
        {
            int build = 0;
            Int32.TryParse(Convert.ToString(Registry.GetValue(@"HKEY_LOCAL_MACHINE\SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber", "")), out build);
            if (build >= 22000 || build == 0)
            {
                using (var root = Registry.CurrentUser.OpenSubKey(@"Control Panel\NotifyIconSettings"))
                {
                    if (Modern(root, Application.ExecutablePath, pin))
                        return true;
                    // During sign-in Explorer may not have registered this icon yet.
                    if (build >= 22621)
                        return false;
                }
            }
            return Legacy(pin);
        }
        catch (Exception) { return false; }
    }
}
