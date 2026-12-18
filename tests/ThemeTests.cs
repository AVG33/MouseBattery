using System;
using System.Drawing;
using System.Drawing.Imaging;
using System.Windows.Forms;
using Microsoft.Win32;

class ThemeTests
{
    static int checks;
    static void Check(bool ok)
    {
        if (!ok)
            throw new Exception("Test " + checks);
        checks++;
    }
    [STAThread]
    static void Main()
    {
        string key = @"Software\BatteryThemeTest-" + Guid.NewGuid().ToString("N");
        string path = @"HKEY_CURRENT_USER\" + key;
        try
        {
            AppTheme.Init(path);
            Check(AppTheme.Mode == 0);
            Check(AppTheme.Resolve(0, false));
            Check(!AppTheme.Resolve(0, true));
            Check(!AppTheme.Resolve(1, false));
            Check(AppTheme.Resolve(2, true));
            int changes = 0;
            AppTheme.Changed += delegate
            {
                changes++;
            };
            AppTheme.Choose(1);
            int previous = changes;
            AppTheme.Choose(2);
            Check(changes == previous + 1 && AppTheme.Dark);
            AppTheme.Init(path);
            Check(AppTheme.Mode == 2 && AppTheme.Dark);
            Check(AppTheme.Paper.GetBrightness() < .22f && AppTheme.Ink.GetBrightness() > .85f);
            using (var menu = new ContextMenuStrip())
            {
                AppTheme.Style(menu);
                var item = AppTheme.MenuItem();
                menu.Items.Add(item);
                Check(item.DropDownItems.Count == 3);
                item.DropDownItems[1].PerformClick();
                Check(AppTheme.Mode == 1 && !AppTheme.Dark);
            }
            AppTheme.Init(path);
            Check(!AppTheme.Dark && AppTheme.Mode == 1);
            AppTheme.Choose(0);
            Check(AppTheme.Mode == 0);
            Console.WriteLine(checks + " theme tests passed.");
        }
        finally { Registry.CurrentUser.DeleteSubKey(key, false); }
    }
}
