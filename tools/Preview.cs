using System.Drawing;
using Microsoft.Win32;
using System.Drawing.Imaging;
class Preview
{
    static void Main()
    {
        string temp = @"Software\BatteryPreview" + System.Guid.NewGuid().ToString("N");
        try
        {
            AppTheme.Init(@"HKEY_CURRENT_USER\" + temp);
            AppTheme.Choose(1);
            Draw("window");
            AppTheme.Choose(2);
            Draw("dark");
        }
        finally { Registry.CurrentUser.DeleteSubKey(temp, false); }
    }
    static void Draw(string name)
    {
        var levels = new[] { Reading.Level("LAMZU Maya X", "", "2,4 ГГц", 68, false), Reading.Level("Logitech", "", "USB", 75, true), Reading.Level("Мышь", "", "Bluetooth", 100, null), Reading.Level("Мышь", "", "Bluetooth", 15, null), Reading.Level("Мышь", "", "USB", 5, false), new Reading("", "Заряд недоступен") };
        using (var b = new Bitmap(495, (int)(1.25f * Art.H + .5f)))
        using (var g = Graphics.FromImage(b))
        {
            g.ScaleTransform(1.25f, 1.25f);
            using (var clip = Art.Box(0, 0, Art.W, Art.H, 15))
                g.SetClip(clip);
            Art.Paint(g, levels[0], true, 0, true, true, false);
            b.Save("docs/" + name + ".png", ImageFormat.Png);
        }
        using (var bmp = new Bitmap(300, 100))
        using (var g = Graphics.FromImage(bmp))
        {
            g.Clear(Color.FromArgb(37, 37, 37));
            for (int row = 0; row < 2; row++)
                for (int col = 0; col < 6; col++)
                {
                    using (var icon = Art.Badge(levels[col], 20, false, row == 1))
                        g.DrawIconUnstretched(icon, new Rectangle(col * 50 + 15, 15 + 50 * row, 20, 20));
                }
            bmp.Save("docs/tray.png", ImageFormat.Png);
        }
    }
}
