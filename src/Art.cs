using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Runtime.InteropServices;

static class Art
{
    public const int W = 396, H = 374;
    static Color Ink
    {
        get
        {
            return AppTheme.Ink;
        }
    }
    static Color Blue
    {
        get
        {
            return AppTheme.Accent;
        }
    }
    static Color Green
    {
        get
        {
            return AppTheme.Green;
        }
    }
    static Color Muted
    {
        get
        {
            return AppTheme.Muted;
        }
    }
    static Color Gray
    {
        get
        {
            return AppTheme.Line;
        }
    }
    static Color Paper
    {
        get
        {
            return AppTheme.Paper;
        }
    }
    static Color Red
    {
        get
        {
            return AppTheme.Red;
        }
    }
    static Color Accent(Reading r)
    {
        return r.Charging || r.Percent == 100 ? Green : r.Low || r.Status == "Ошибка батареи" ? Red : r.Percent < 0 ? Muted : Blue;
    }
    public static GraphicsPath Box(float x, float y, float w, float h, float r)
    {
        var p = new GraphicsPath();
        float d = r * 2;
        p.AddArc(x, y, d, d, 180, 90);
        p.AddArc(x + w - d, y, d, d, 270, 90);
        p.AddArc(x + w - d, y + h - d, d, d, 0, 90);
        p.AddArc(x, y + h - d, d, d, 90, 90);
        p.CloseFigure();
        return p;
    }
    internal static void Fill(Graphics g, Color c, float x, float y, float w, float h, float radius)
    {
        using (var path = Box(x, y, w, h, radius))
        using (var b = new SolidBrush(c))
            g.FillPath(b, path);
    }
    internal static void Dot(Graphics g, Color c, float x, float y, float radius)
    {
        using (var b = new SolidBrush(c))
            g.FillEllipse(b, x - radius, y - radius, radius * 2, radius * 2);
    }
    internal static void Label(Graphics g, string s, float x, float y, float size, Color c, bool bold = false, bool center = false)
    {
        using (var f = new Font(bold ? "Segoe UI Semibold" : "Segoe UI", size, FontStyle.Regular, GraphicsUnit.Pixel))
        using (var b = new SolidBrush(c))
        using (var fmt = (StringFormat)StringFormat.GenericTypographic.Clone())
        {
            fmt.LineAlignment = StringAlignment.Center;
            if (center)
                fmt.Alignment = StringAlignment.Center;
            g.DrawString(s, f, b, new PointF(x, y), fmt);
        }
    }
    public static void MouseShape(Graphics g, bool active)
    {
        var save = g.Save();
        g.TranslateTransform(282, 105);
        g.RotateTransform(24);
        g.TranslateTransform(-39, -56);
        using (var path = new GraphicsPath())
        {
            path.AddBezier(39, 1, 69, 1, 78, 22, 76, 53);
            path.AddBezier(76, 53, 75, 78, 85, 110, 39, 112);
            path.AddBezier(39, 112, -7, 110, 3, 78, 2, 53);
            path.AddBezier(2, 53, 0, 22, 9, 1, 39, 1);
            path.CloseFigure();
            using (var shadow = new SolidBrush(Color.FromArgb(8, 33, 49, 86)))
            {
                var st = g.Save();
                for (int i = 0; i < 8; i++)
                {
                    g.TranslateTransform(.3f, 1);
                    g.FillPath(shadow, path);
                }
                g.Restore(st);
            }
            Fill(g, Color.FromArgb(21, 32, 55), 0, 33, 6, 14, 2);
            Fill(g, Color.FromArgb(21, 32, 55), 0, 49, 6, 11, 2);
            using (var shell = new LinearGradientBrush(new Point(2, 4), new Point(76, 5), Color.White, Color.FromArgb(226, 232, 241)))
            using (var outline = new Pen(Color.FromArgb(155, 171, 193), 1.25f))
            {
                shell.InterpolationColors = new ColorBlend { Colors = new[] { Color.FromArgb(176, 193, 213), Color.FromArgb(239, 244, 251), Color.White, Color.FromArgb(234, 239, 247), Color.FromArgb(158, 174, 199) }, Positions = new[] { 0f, .12f, .4f, .78f, 1f } };
                g.FillPath(shell, path);
                g.DrawPath(outline, path);
            }
            using (var seam = new Pen(Color.FromArgb(100, 115, 139), 1.4f))
            {
                g.DrawBezier(seam, 2, 47, 18, 53, 60, 53, 76, 47);
                g.DrawLine(seam, 39, 1, 39, 50);
            }
            Fill(g, Color.FromArgb(21, 32, 55), 32, 12, 14, 30, 7);
            Fill(g, Color.FromArgb(59, 73, 92), 34, 14, 10, 24, 5);
            using (var rubber = new Pen(Color.FromArgb(143, 161, 182), 1))
                for (int y = 17; y <= 35; y += 3)
                    g.DrawLine(rubber, 35, y, 43, y);
            Fill(g, active ? Color.FromArgb(0, 124, 145) : Color.FromArgb(91, 106, 131), 36, 55, 6, 3, 1.5f);
            using (var logo = new Pen(active ? Color.FromArgb(0, 124, 145) : Color.FromArgb(91, 106, 131), 2.4f))
            {
                logo.StartCap = logo.EndCap = LineCap.Round;
                g.DrawLines(logo, new Point[] { new Point(31, 83), new Point(39, 89), new Point(47, 83) });
                g.DrawLines(logo, new Point[] { new Point(34, 79), new Point(39, 83), new Point(44, 79) });
            }
        }
        g.Restore(save);
    }
    static void Switch(Graphics g, float y, string title, bool on, bool hover)
    {
        Fill(g, on ? (hover ? (AppTheme.Dark ? Color.White : Color.FromArgb(26, 79, 148)) : Blue) : hover ? Muted : AppTheme.ToggleOff, 24, y - 9.5f, 34, 19, 9.5f);
        Dot(g, on ? AppTheme.OnAccent : Color.White, on ? 48.5f : 33.5f, y, 7);
        Label(g, title, 69, y, 14, hover || on ? Ink : Muted);
    }
    public static void Paint(Graphics g, Reading r, bool startup, int hover, bool pin = true, bool minimize = true, bool failed = false)
    {
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
        g.Clear(Paper);
        Color accent = Accent(r);
        string name = r.Name.Length > 20 ? r.Name.Substring(0, 19) + "…" : r.Name;
        float font = 19;
        using (var test = new Font("Segoe UI Semibold", font, FontStyle.Regular, GraphicsUnit.Pixel))
            font = Math.Min(font, font * 165 / g.MeasureString(name, test).Width);
        Label(g, name, 24, 28, font, Ink, true);
        if (r.Link != "")
        {
            int w = r.Link == "USB" ? 64 : r.Link == "Bluetooth" ? 96 : 86;
            Fill(g, AppTheme.Tint, 293 - w, 16, w, 25, 12);
            Dot(g, Blue, 307 - w, 28.5f, 3.5f);
            Label(g, r.Link, 317 - w, 28, 13, Blue, true);
        }
        if (hover == 8)
            Fill(g, Gray, 303, 10, 36, 36, 10);
        AppTheme.Symbol(g, 321, 28, hover == 8 ? Blue : Muted);
        if (hover == 1)
            Fill(g, Gray, 343, 10, 36, 36, 10);
        using (var pen = new Pen(Muted, 1.8f))
        {
            g.DrawLine(pen, 356, 23, 366, 33);
            g.DrawLine(pen, 366, 23, 356, 33);
        }
        if (r.Percent >= 0)
        {
            string digits = r.Percent.ToString();
            Label(g, digits, 21, 92, 64, Ink, true);
            Label(g, "%", digits.Length == 3 ? 133 : digits.Length == 2 ? 100 : 64, 102, 32, Muted, true);
        }
        else
            Label(g, "—", 24, 90, 54, Muted, true);
        if (r.Charging)
        {
            using (var b = new SolidBrush(accent))
                g.FillPolygon(b, new Point[] { new Point(34, 130), new Point(25, 142), new Point(31, 142), new Point(29, 151), new Point(40, 138), new Point(33, 138) });
        }
        else
            Dot(g, accent, 31, 141, 5);
        Label(g, r.Status, 46, 140, r.Status.Length > 19 ? 13 : 15, accent, true);
        MouseShape(g, r.Percent >= 0);
        Fill(g, Gray, 24, 172, 348, 10, 5);
        if (r.Percent > 0)
            Fill(g, accent, 24, 172, Math.Max(10f, 3.48f * r.Percent), 10, 5);
        using (var pen = new Pen(Gray))
            g.DrawLine(pen, 24, 201, 372, 201);
        Switch(g, 224.5f, "Показывать возле часов", pin, hover == 4);
        Switch(g, 259.5f, "Запускать свёрнутой", minimize, hover == 5);
        Switch(g, 294.5f, "Запуск с Windows", startup, hover == 2);
        if (failed)
            Label(g, "Настроить…", 291, 224, 13, hover == 6 ? Ink : Blue, true);
        Label(g, "Выйти", 331, 294, 14, hover == 3 ? Red : Muted, true);
        Fill(g, hover == 7 ? (AppTheme.Dark ? Color.FromArgb(123, 234, 236) : Color.FromArgb(0, 97, 116)) : Blue, 24, 319, 348, 39, 9);
        Label(g, "Полный интерфейс", 198, 338, 15, AppTheme.OnAccent, true, true);
        using (var border = Box(0.5f, 0.5f, W - 1, H - 1, 15))
        using (var pen = new Pen(Gray))
            g.DrawPath(pen, border);
    }
    [DllImport("user32.dll")] static extern bool DestroyIcon(IntPtr h);
    static void MiniMouse(Graphics g, Color ink, float x, float y, float width)
    {
        var saved = g.Save();
        g.TranslateTransform(x, y);
        g.ScaleTransform(width / 20f, width / 20f);
        using (var mouse = Box(5, 0, 10, 13, 4.95f))
        using (var brush = new SolidBrush(ink))
        {
            mouse.AddRectangle(new RectangleF(9, 1.8f, 2, 4));
            g.FillPath(brush, mouse);
        }
        g.Restore(saved);
    }
    static void Numerals(Graphics g, Color ink, int percent, int size, int height, int top)
    {
        string text = percent.ToString();
        using (var family = new FontFamily("Segoe UI"))
        using (var path = new GraphicsPath())
        using (var b = new SolidBrush(ink))
        {
            path.AddString(text, family, (int)FontStyle.Bold, 128, Point.Empty, StringFormat.GenericTypographic);
            var bounds = path.GetBounds();
            float w = text.Length == 1 ? (float)Math.Round(size * .43f) : size - (text.Length == 3 ? 0 : 2);
            float h = text.Length == 3 ? height - 1 : height;
            using (var m = new Matrix(w / bounds.Width, 0, 0, h / bounds.Height,
                (size - w) * .5f - bounds.Left * w / bounds.Width, top + height - h - bounds.Top * h / bounds.Height))
            {
                path.Transform(m);
                g.FillPath(b, path);
            }
        }
    }
    public static Icon Badge(Reading r, int size, bool light = false, bool mouse = false)
    {
        using (var bmp = new Bitmap(size, size))
        using (var g = Graphics.FromImage(bmp))
        {
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.PixelOffsetMode = PixelOffsetMode.Half;
            Color fg = light ? Color.FromArgb(31, 35, 43) : Color.White;
            Color active = r.Low || r.Status == "Ошибка батареи" ? (light ? Color.FromArgb(190, 55, 62) : Color.FromArgb(255, 102, 97))
                : r.Charging || r.Percent == 100 ? (light ? Color.FromArgb(0, 130, 95) : Color.FromArgb(68, 230, 151))
                : light ? Color.FromArgb(0, 124, 145) : Color.FromArgb(29, 216, 218);
            if (r.Percent < 0)
            {
                MiniMouse(g, r.Status == "Ошибка батареи" ? active : Color.FromArgb(165, fg), 0, size * .18f, size);
            }
            else
            {
                int inset = Math.Max(1, size / 16), bar = Math.Max(2, (int)Math.Round(size * .105)),
                    gap = Math.Max(2, (int)Math.Round(size * .12)), width = size - 2 * inset;
                int y = size - inset - bar, height = y - inset - gap;
                Color ink = r.Low || r.Charging ? active : fg;
                if (mouse)
                    MiniMouse(g, ink, 0, (y - gap - size * .64f) / 2f, size);
                else
                    Numerals(g, ink, r.Percent, size, height, inset);
                Fill(g, light ? Color.FromArgb(181, 189, 201) : Color.FromArgb(94, 103, 116), inset, y, width, bar, bar * .5f);
                Fill(g, active, inset, y, Math.Max(bar, (int)Math.Round(width * r.Percent / 100f)), bar, bar * .5f);
            }
            IntPtr h = bmp.GetHicon();
            try
            {
                return (Icon)Icon.FromHandle(h).Clone();
            }
            finally { DestroyIcon(h); }
        }
    }
}
