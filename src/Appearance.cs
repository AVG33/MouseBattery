using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;
using Microsoft.Win32;

internal static class AppTheme
{
    internal static bool Dark
    {
        get; private set;
    }
    internal static int Mode
    {
        get; private set;
    }
    static string path;
    static readonly string[] Names = { "Как в Windows", "Светлая", "Тёмная" };
    internal static event Action Changed;
    internal static Color Ink
    {
        get
        {
            return Dark ? Color.FromArgb(239, 244, 253) : Color.FromArgb(21, 32, 55);
        }
    }
    internal static Color Muted
    {
        get
        {
            return Dark ? Color.FromArgb(175, 190, 212) : Color.FromArgb(87, 104, 130);
        }
    }
    internal static Color Paper
    {
        get
        {
            return Dark ? Color.FromArgb(19, 25, 37) : Color.FromArgb(248, 250, 254);
        }
    }
    internal static Color Card
    {
        get
        {
            return Dark ? Color.FromArgb(28, 37, 53) : Color.White;
        }
    }
    internal static Color Field
    {
        get
        {
            return Dark ? Color.FromArgb(40, 52, 72) : Color.FromArgb(242, 246, 251);
        }
    }
    internal static Color Line
    {
        get
        {
            return Dark ? Color.FromArgb(53, 67, 89) : Color.FromArgb(222, 230, 240);
        }
    }
    internal static Color Green
    {
        get
        {
            return Dark ? Color.FromArgb(91, 224, 163) : Color.FromArgb(0, 141, 100);
        }
    }
    internal static Color Red
    {
        get
        {
            return Dark ? Color.FromArgb(255, 136, 131) : Color.FromArgb(190, 55, 62);
        }
    }
    internal static Color Accent
    {
        get
        {
            return Dark ? Color.FromArgb(77, 213, 218) : Color.FromArgb(0, 124, 145);
        }
    }
    internal static Color Tint
    {
        get
        {
            return Dark ? Color.FromArgb(22, 65, 75) : Color.FromArgb(216, 243, 245);
        }
    }
    internal static Color OnAccent
    {
        get
        {
            return Dark ? Color.FromArgb(10, 25, 37) : Color.White;
        }
    }
    internal static Color ToggleOff
    {
        get
        {
            return Dark ? Color.FromArgb(80, 96, 123) : Color.FromArgb(151, 165, 184);
        }
    }
    internal static void Init(string key)
    {
        path = key;
        int choice = 0;
        try
        {
            choice = Convert.ToInt32(Registry.GetValue(path, "Theme", 0));
        }
        catch { }
        Mode = choice >= 0 && choice <= 2 ? choice : 0;
        Refresh();
    }
    internal static bool Resolve(int mode, bool appsLight)
    {
        return mode == 2 || (mode == 0 && !appsLight);
    }
    internal static void Refresh()
    {
        bool light = true;
        if (Mode == 0)
        {
            try
            {
                light = Convert.ToInt32(Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme", 1) ?? 1) != 0;
            }
            catch { }
        }
        bool dark = Resolve(Mode, light);
        if (dark == Dark)
            return;
        Dark = dark;
        if (Changed != null)
            Changed();
    }
    internal static void Choose(int n)
    {
        if (n < 0 || n > 2)
            throw new ArgumentOutOfRangeException("n");
        try
        {
            Registry.SetValue(path, "Theme", n, RegistryValueKind.DWord);
        }
        catch (Exception ex) { MessageBox.Show(ex.Message, "Не удалось сохранить тему"); return; }
        Mode = n;
        Refresh();
    }
    internal static Action OpenUpdates { get; set; }
    internal static bool UpdateAvailable { get; set; }

    static GraphicsPath Round(float x, float y, float w, float h, float radius)
    {
        float d = Math.Min(radius * 2, Math.Min(w, h));
        var path = new GraphicsPath();
        path.AddArc(x, y, d, d, 180, 90);
        path.AddArc(x + w - d, y, d, d, 270, 90);
        path.AddArc(x + w - d, y + h - d, d, d, 0, 90);
        path.AddArc(x, y + h - d, d, d, 90, 90);
        path.CloseFigure();
        return path;
    }
    static int Pixels(float value)
    {
        return (int)Math.Round(value * Scale);
    }
    static readonly float Scale = GetScale();
    static float GetScale()
    {
        using (var g = Graphics.FromHwnd(IntPtr.Zero))
            return g.DpiX / 96f;
    }
    internal static void Style(ToolStripDropDown menu)
    {
        var native = menu as ToolStripDropDownMenu;
        if (native != null)
        {
            native.ShowImageMargin = false;
            native.ShowCheckMargin = true;
            menu.Font = new Font("Segoe UI", 10f);
            menu.Padding = new Padding(2, Pixels(6), 2, Pixels(6));
            menu.ItemAdded += delegate(object sender, ToolStripItemEventArgs e)
            {
                if (e.Item is ToolStripMenuItem)
                    e.Item.Padding = new Padding(0, Pixels(6), 0, Pixels(6));
            };
        }
        menu.Renderer = new MenuRenderer();
        menu.Opening += delegate
        {
            menu.BackColor = Card;
            menu.ForeColor = Ink;
        };
        EventHandler resize = delegate
        {
            if (menu.Width < 2 || menu.Height < 2) return;
            using (var path = Round(0, 0, menu.Width, menu.Height, Pixels(12)))
                menu.Region = new Region(path);
        };
        menu.SizeChanged += resize;
        menu.Opened += resize;
        resize(null, EventArgs.Empty);
    }

    sealed class Choice : ToolStripMenuItem
    {
        readonly int mode;
        internal Choice(int index) : base(index == 3 ? "Обновления" : Names[index])
        {
            mode = index;
            AutoSize = false;
            Size = new Size(Pixels(202), Pixels(37));
            Margin = new Padding(0);
            Padding = Padding.Empty;
            Checked = index == Mode;
        }
        protected override void OnPaint(PaintEventArgs e)
        {
            var g = e.Graphics;
            var saved = g.Save();
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.ScaleTransform(Scale, Scale);
            float w = Width / Scale, cy = Height / Scale / 2;
            bool active = mode == Mode;
            Color color = active || Selected ? Accent : Muted;
            if (Selected || active)
            {
                using (var path = Round(0, 1, w, cy * 2 - 2, 8))
                using (var brush = new SolidBrush(active ? Tint : Field))
                    g.FillPath(brush, path);
            }
            using (var pen = new Pen(color, 1.65f) { StartCap = LineCap.Round, EndCap = LineCap.Round, LineJoin = LineJoin.Round })
            {
                if (mode == 0)
                {
                    using (var path = Round(12, cy - 7, 16, 11, 2)) g.DrawPath(pen, path);
                    g.DrawLine(pen, 20, cy + 4, 20, cy + 7);
                    g.DrawLine(pen, 16, cy + 7, 24, cy + 7);
                }
                else if (mode == 3)
                {
                    g.DrawLine(pen, 20, cy - 8, 20, cy + 2);
                    g.DrawLines(pen, new[] { new PointF(15, cy - 2), new PointF(20, cy + 3), new PointF(25, cy - 2) });
                    g.DrawLines(pen, new[] { new PointF(12, cy + 4), new PointF(12, cy + 8), new PointF(28, cy + 8), new PointF(28, cy + 4) });
                    if (UpdateAvailable)
                        using (var brush = new SolidBrush(Accent)) g.FillEllipse(brush, w - 24, cy - 4, 8, 8);
                    else
                        g.DrawLines(pen, new[] { new PointF(w - 22, cy - 4), new PointF(w - 18, cy), new PointF(w - 22, cy + 4) });
                }
                else DrawSymbol(g, 20, cy, color, mode == 1);
                if (active)
                    g.DrawLines(pen, new[] { new PointF(w - 26, cy), new PointF(w - 22, cy + 4), new PointF(w - 14, cy - 4) });
            }
            g.Restore(saved);
            using (var font = new Font(active ? "Segoe UI Semibold" : "Segoe UI", 10f))
                TextRenderer.DrawText(g, Text, font, new Rectangle(Pixels(39), 0, Width - Pixels(73), Height),
                    active ? Accent : Ink, TextFormatFlags.NoPadding | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine);
        }
    }

    internal static ToolStripDropDown Selector(bool updates)
    {
        var menu = new ToolStripDropDown
        {
            LayoutStyle = ToolStripLayoutStyle.Flow,
            AutoSize = true, Padding = new Padding(Pixels(6))
        };
        var flow = (FlowLayoutSettings)menu.LayoutSettings;
        flow.FlowDirection = FlowDirection.TopDown;
        flow.WrapContents = false;
        Style(menu);
        for (int i = 0; i < Names.Length; i++)
        {
            int mode = i;
            var option = new Choice(mode);
            option.Click += delegate { Choose(mode); };
            menu.Items.Add(option);
        }
        if (updates)
        {
            menu.Items.Add(new ToolStripSeparator { AutoSize = false, Size = new Size(Pixels(202), Pixels(9)), Margin = Padding.Empty });
            var link = new Choice(3);
            link.Click += delegate { if (OpenUpdates != null) OpenUpdates(); };
            menu.Items.Add(link);
        }
        menu.Opening += delegate
        {
            for (int i = 0; i < Names.Length; i++)
                ((Choice)menu.Items[i]).Checked = Mode == i;
        };
        return menu;
    }
    internal static ToolStripMenuItem MenuItem()
    {
        return new ToolStripMenuItem("Тема") { DropDown = Selector(false) };
    }
    internal static void Show(Control owner, int x, int y)
    {
        var menu = Selector(OpenUpdates != null);
        menu.Closed += delegate
        {
            if (!owner.IsDisposed && owner.IsHandleCreated)
                owner.BeginInvoke((MethodInvoker)delegate { menu.Dispose(); });
        };
        menu.Show(owner, new Point(x - Pixels(185), y));
    }
    internal static void Symbol(Graphics g, float x, float y, Color ink)
    {
        DrawSymbol(g, x, y, ink, Dark);
        if (UpdateAvailable)
            using (var brush = new SolidBrush(Accent)) g.FillEllipse(brush, x + 7, y - 13, 6, 6);
    }
    static void DrawSymbol(Graphics g, float x, float y, Color ink, bool sun)
    {
        var save = g.Save();
        g.TranslateTransform(x, y);
        g.SmoothingMode = SmoothingMode.AntiAlias;
        using (var p = new Pen(ink, 1.7f) { StartCap = LineCap.Round, EndCap = LineCap.Round })
        {
            if (sun)
            {
                g.DrawEllipse(p, -4, -4, 8, 8);
                for (int i = 0; i < 8; i++)
                {
                    g.DrawLine(p, 0, -7, 0, -9);
                    g.RotateTransform(45);
                }
            }
            else
            {
                using (var path = new GraphicsPath())
                {
                    path.AddBezier(-2, -8, -12, -4, -8, 9, 1, 8);
                    path.AddBezier(1, 8, 5, 8, 7, 5, 8, 2);
                    path.AddBezier(8, 2, 1, 5, -5, -1, -2, -8);
                    g.DrawPath(p, path);
                }
            }
        }
        g.Restore(save);
    }
    sealed class MenuRenderer : ToolStripProfessionalRenderer
    {
        internal MenuRenderer()
        {
            RoundedEdges = false;
        }
        protected override void OnRenderToolStripBackground(ToolStripRenderEventArgs e)
        {
            e.Graphics.Clear(Card);
        }
        protected override void OnRenderImageMargin(ToolStripRenderEventArgs e)
        {
        }
        protected override void OnRenderMenuItemBackground(ToolStripItemRenderEventArgs e)
        {
            if (!e.Item.Selected) return;
            e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
            using (var b = new SolidBrush(Tint))
            using (var path = Round(5, 1, e.Item.Width - 10, e.Item.Height - 2, Pixels(7)))
                e.Graphics.FillPath(b, path);
        }
        protected override void OnRenderItemText(ToolStripItemTextRenderEventArgs e)
        {
            e.TextColor = e.Item.Enabled ? Ink : Muted;
            base.OnRenderItemText(e);
        }
        protected override void OnRenderArrow(ToolStripArrowRenderEventArgs e)
        {
            e.ArrowColor = Muted;
            base.OnRenderArrow(e);
        }
        protected override void OnRenderToolStripBorder(ToolStripRenderEventArgs e)
        {
            e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
            using (var p = new Pen(Line))
            using (var path = Round(.5f, .5f, e.ToolStrip.Width - 1, e.ToolStrip.Height - 1, Pixels(12)))
                e.Graphics.DrawPath(p, path);
        }
        protected override void OnRenderSeparator(ToolStripSeparatorRenderEventArgs e)
        {
            using (var p = new Pen(Line))
                e.Graphics.DrawLine(p, 6, e.Item.Height / 2, e.Item.Width - 6, e.Item.Height / 2);
        }
        protected override void OnRenderItemCheck(ToolStripItemImageRenderEventArgs e)
        {
            Rectangle r = e.ImageRectangle;
            var g = e.Graphics;
            var save = g.Save();
            g.SmoothingMode = SmoothingMode.AntiAlias;
            using (var p = new Pen(Accent, 2f))
                g.DrawLines(p, new[] { new PointF(r.Left + r.Width * .18f, r.Top + r.Height * .5f), new PointF(r.Left + r.Width * .42f, r.Top + r.Height * .73f), new PointF(r.Left + r.Width * .85f, r.Top + r.Height * .24f) });
            g.Restore(save);
        }
    }
}
