using System;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Threading;

// The running program keeps its singleton handle until its replacement has
// initialized. Neither the destination nor the backup path comes from a URL.
internal static class Install
{
    static string Channel(string nonce)
    {
        return @"Local\" + Assembly.GetExecutingAssembly().GetName().Name + ".Update." + nonce;
    }

    internal static void Apply(Releases feed, Releases.Asset asset, byte[] bytes)
    {
        string exe = Assembly.GetExecutingAssembly().Location;
        string nonce = Guid.NewGuid().ToString("N");
        string temp = exe + ".new-" + nonce, backup = exe + ".prev-" + nonce;
        using (var ready = new EventWaitHandle(false, EventResetMode.AutoReset, Channel(nonce) + ".ready"))
        using (var go = new EventWaitHandle(false, EventResetMode.AutoReset, Channel(nonce) + ".go"))
        {
            try
            {
                using (var file = new FileStream(temp, FileMode.CreateNew, FileAccess.Write, FileShare.None))
                {
                    file.Write(bytes, 0, bytes.Length);
                    file.Flush(true);
                }
                feed.CheckFile(asset, temp);
                File.Replace(temp, exe, backup);
                try
                {
                    using (var guard = new FileStream(exe, FileMode.Open, FileAccess.Read, FileShare.Read))
                    {
                        feed.CheckFile(asset, exe);
                        var start = new ProcessStartInfo(exe, "--tray --handoff " + nonce);
                        start.WorkingDirectory = Path.GetDirectoryName(exe);
                        start.UseShellExecute = false;
                        using (var child = Process.Start(start))
                        {
                            var timer = Stopwatch.StartNew();
                            while (!ready.WaitOne(100))
                                if (child.HasExited || timer.Elapsed.TotalSeconds > 15)
                                    throw new IOException("Startup failed");
                            if (child.HasExited || !go.Set()) throw new IOException("Startup failed");
                        }
                    }
                }
                catch
                {
                    // ReplaceFile requires write access to its source. The old
                    // executable is still mapped, but Windows permits renaming it.
                    File.Move(exe, temp);
                    try { File.Move(backup, exe); }
                    catch { File.Move(temp, exe); throw; }
                    throw;
                }
            }
            finally
            {
                try { File.Delete(temp); } catch (IOException) { }
                catch (UnauthorizedAccessException) { }
            }
        }
    }

    internal static bool Accept(string nonce)
    {
        Guid id;
        if (!Guid.TryParseExact(nonce, "N", out id)) return false;
        try
        {
            using (var ready = EventWaitHandle.OpenExisting(Channel(nonce) + ".ready"))
            using (var go = EventWaitHandle.OpenExisting(Channel(nonce) + ".go"))
            {
                ready.Set();
                if (!go.WaitOne(20000)) return false;
            }
        }
        catch (WaitHandleCannotBeOpenedException) { return false; }
        catch (UnauthorizedAccessException) { return false; }

        string backup = Assembly.GetExecutingAssembly().Location + ".prev-" + nonce;
        ThreadPool.QueueUserWorkItem(delegate
        {
            for (int i = 0; i < 30; i++)
            {
                Thread.Sleep(500);
                try { File.Delete(backup); return; }
                catch (IOException) { }
                catch (UnauthorizedAccessException) { }
            }
        });
        return true;
    }
}
