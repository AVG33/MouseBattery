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
    internal static void Style(ContextMenuStrip menu)
    {
        menu.Renderer = new MenuRenderer();
        menu.Opening += delegate
        {
            menu.BackColor = Card;
            menu.ForeColor = Ink;
        };
    }
    static void Choices(ToolStripItemCollection items)
    {
        items.Clear();
        for (int i = 0; i < Names.Length; i++)
        {
            int mode = i;
            var option = new ToolStripMenuItem(Names[i]) { Checked = Mode == i };
            option.Click += delegate
            {
                Choose(mode);
            };
            items.Add(option);
        }
    }
    internal static ToolStripMenuItem MenuItem()
    {
        var item = new ToolStripMenuItem("Тема");
        Choices(item.DropDownItems);
        item.DropDownOpening += delegate
        {
            item.DropDown.BackColor = Card;
            item.DropDown.Renderer = new MenuRenderer();
            for (int i = 0; i < item.DropDownItems.Count; i++)
                ((ToolStripMenuItem)item.DropDownItems[i]).Checked = Mode == i;
        };
        return item;
    }
    internal static void Show(Control owner, int x, int y)
    {
        var menu = new ContextMenuStrip();
        Style(menu);
        Choices(menu.Items);
        menu.Closed += delegate
        {
            if (!owner.IsDisposed && owner.IsHandleCreated)
                owner.BeginInvoke((MethodInvoker)delegate
                {
                    menu.Dispose();
                });
        };
        menu.Show(owner, new Point(x, y));
    }
    internal static void Symbol(Graphics g, float x, float y, Color ink)
    {
        var save = g.Save();
        g.TranslateTransform(x, y);
        g.SmoothingMode = SmoothingMode.AntiAlias;
        using (var p = new Pen(ink, 1.7f) { StartCap = LineCap.Round, EndCap = LineCap.Round })
        {
            if (Dark)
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
            using (var b = new SolidBrush(e.Item.Selected ? Tint : Card))
                e.Graphics.FillRectangle(b, new Rectangle(Point.Empty, e.Item.Size));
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
            using (var p = new Pen(Line))
                e.Graphics.DrawRectangle(p, 0, 0, e.ToolStrip.Width - 1, e.ToolStrip.Height - 1);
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
