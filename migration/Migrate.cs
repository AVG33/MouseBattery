// One-time migration package for the 1.x .NET updater.
// Its only payload is the native executable built from this repository.
// The original updater holds the destination read-only until it signals "go".
using System;
using System.IO;
using System.Threading;
using System.Diagnostics;
using System.Reflection;
using System.Security.Cryptography;
using System.Windows.Forms;

[assembly: AssemblyVersion("2.2.0.0")]
[assembly: AssemblyFileVersion("2.2.0.0")]
[assembly: AssemblyDescription("One-time upgrade from Battery 1.x to the native Windows x64 application")]
#if MOUSE
[assembly: AssemblyProduct("Mouse Battery migration")]
#else
[assembly: AssemblyProduct("DualSense Battery migration")]
#endif

internal static class Migrate
{
    static readonly Assembly Self = Assembly.GetExecutingAssembly();
    static readonly string Product = Self.GetName().Name;
    static readonly string Exe = Self.Location;

    static void Check(Stream stream)
    {
        using (var sha = SHA256.Create())
            if (BitConverter.ToString(sha.ComputeHash(stream)).Replace("-", "") != Payload.Sha256)
                throw new InvalidDataException("Проверка SHA-256 не пройдена.");
    }

    static string Channel(string id)
    {
        return @"Local\" + Product + ".Update." + id;
    }

    static void Main(string[] args)
    {
        bool automatic = args.Length == 3 && args[0] == "--tray" && args[1] == "--handoff";
        string id = Guid.NewGuid().ToString("N");
        string temp = Exe + ".new-" + id;
        string backup = Exe + ".prev-" + id;
        try
        {
            if (!Environment.Is64BitOperatingSystem)
                throw new PlatformNotSupportedException("Версия 2.0 требует Windows x64.");
            using (var src = Self.GetManifestResourceStream("native.exe"))
            using (var dest = new FileStream(temp, FileMode.CreateNew, FileAccess.ReadWrite, FileShare.None))
            {
                src.CopyTo(dest);
                dest.Flush(true);
                dest.Position = 0;
                Check(dest);
            }
            if (automatic)
            {
                Guid nonce;
                if (!Guid.TryParseExact(args[2], "N", out nonce)) return;
                using (var ready = EventWaitHandle.OpenExisting(Channel(args[2]) + ".ready"))
                using (var go = EventWaitHandle.OpenExisting(Channel(args[2]) + ".go"))
                {
                    ready.Set();
                    if (!go.WaitOne(20000)) return;
                }
            }
            bool first;
            using (var single = new EventWaitHandle(false, EventResetMode.AutoReset, @"Local\" + Product + ".Reveal.v1", out first))
            using (var ready = new EventWaitHandle(false, EventResetMode.AutoReset, Channel(id) + ".ready"))
            using (var go = new EventWaitHandle(false, EventResetMode.AutoReset, Channel(id) + ".go"))
            {
                if (!automatic && !first) { single.Set(); return; }
                for (int i = 0; ; i++)
                {
                    try { File.Replace(temp, Exe, backup); break; }
                    catch (IOException)
                    {
                        if (i >= 30 || !File.Exists(temp) || File.Exists(backup)) throw;
                        Thread.Sleep(100);
                    }
                }
                try
                {
                    using (var file = new FileStream(Exe, FileMode.Open, FileAccess.Read, FileShare.Read))
                    {
                        Check(file);
                        using (var child = Process.Start(new ProcessStartInfo(Exe, "--tray --handoff " + id)
                        {
                            UseShellExecute = false, WorkingDirectory = Path.GetDirectoryName(Exe)
                        }))
                        {
                            var timer = Stopwatch.StartNew();
                            while (!ready.WaitOne(100))
                                if (child.HasExited || timer.Elapsed.TotalSeconds > 15)
                                    throw new IOException("Не удалось запустить новую версию.");
                            if (child.HasExited || !go.Set()) throw new IOException("Ошибка запуска.");
                            if (!automatic && Array.IndexOf(args, "--tray") < 0) single.Set();
                        }
                    }
                }
                catch
                {
                    File.Move(Exe, temp);
                    try { File.Move(backup, Exe); }
                    catch { File.Move(temp, Exe); throw; }
                    throw;
                }
            }
            if (automatic)
            {
                // Remove only this product's previous 1.x or 2.0.0 backup after handoff.
                string old = Exe + ".prev-" + args[2];
                for (int i = 0; i < 10 && File.Exists(old); i++)
                {
                    try
                    {
                        var native = FileVersionInfo.GetVersionInfo(old);
                        if (native.OriginalFilename == Product + ".exe" && native.FileVersion == "2.0.0")
                            File.Delete(old);
                        else
                        {
                            var assembly = AssemblyName.GetAssemblyName(old);
                            if (assembly.Name == Product && assembly.Version.Major == 1) File.Delete(old);
                        }
                        break;
                    }
                    catch (IOException) { Thread.Sleep(200); }
                    catch (UnauthorizedAccessException) { Thread.Sleep(200); }
                    catch (BadImageFormatException) { break; }
                }
            }
        }
        catch (Exception ex)
        {
            MessageBox.Show(ex.Message + "\nСкачайте " + Product + "-x64.exe из релиза GitHub и замените файл вручную.",
                Product + " • Обновление", MessageBoxButtons.OK, MessageBoxIcon.Warning);
        }
        finally
        {
            try { File.Delete(temp); } catch (IOException) { } catch (UnauthorizedAccessException) { }
        }
    }
}
