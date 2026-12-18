using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Runtime.InteropServices;
using System.Windows.Forms;
internal sealed partial class Studio
{
    [DllImport("user32.dll")] static extern bool ReleaseCapture();
    [DllImport("user32.dll")] static extern IntPtr SendMessage(IntPtr h, int m, IntPtr wp, IntPtr lp);
    protected override CreateParams CreateParams
    {
        get
        {
            var p = base.CreateParams;
            p.ClassStyle |= 0x20000;
            return p;
        }
    }
    internal Action DetailsRequested;
    void BuildHeader()
    {
        surface.MouseDown += delegate (object sender, MouseEventArgs e)
        {
            if (e.Button == MouseButtons.Left && e.Y < 98 * surface.Width / 1064f)
            {
                ReleaseCapture();
                SendMessage(Handle, 0xa1, (IntPtr)2, IntPtr.Zero);
            }
        };
        surface.Paint += delegate (object sender, PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            var save = g.Save();
            float z = surface.Width / 1064f;
            g.ScaleTransform(z, z);
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
            var img = g.Save();
            g.TranslateTransform(58, 46);
            g.ScaleTransform(.6f, .6f);
            g.TranslateTransform(-282, -105);
            Art.MouseShape(g, current.Percent >= 0);
            g.Restore(img);
            Art.Label(g, "LAMZU Maya X", 102, 32, 21, Ink, true);
            if (!string.IsNullOrEmpty(current.Link))
            {
                int w = current.Link == "USB" ? 57 : 78;
                Round(g, Aqua, 263, 21, w, 23, 12);
                Art.Dot(g, Teal, 275, 32.5f, 3.2f);
                Art.Label(g, current.Link, 284, 32, 12.5f, Teal, true);
            }
            Color accent = current.Low ? Danger : current.Charging || current.Percent == 100 ? AppTheme.Green : Teal;
            if (current.Percent >= 0)
            {
                Art.Label(g, current.Percent + "%", 103, 63, 16, Ink, true);
                Round(g, Line, 150, 60, 78, 7, 3.5f);
                if (current.Percent > 0)
                    Round(g, accent, 150, 60, Math.Max(7, current.Percent * .78f), 7, 3.5f);
                Art.Label(g, current.Status, 240, 63, 12.5f, accent, true);
            }
            else
                Art.Label(g, current.Status, 103, 63, 14, Muted, true);
            Stroke(g, Line, 1, 401, 21, 401, 75);
            using (var border = Art.Box(.5f, .5f, 1063, 687, 17))
            using (var pen = new Pen(Line))
                g.DrawPath(pen, border);
            g.Restore(save);
        };
        profile = Box(surface, 428, 16, 162, "Профиль 1", "Профиль 2", "Профиль 3");
        activate = Check(surface, "Сделать активным", 429, 51, 190);
        Btn(surface, "Компактный вид", 631, 31, 151, delegate
        {
            if (CompactRequested != null)
                CompactRequested();
        });
        var more = Btn(surface, "Устройство", 793, 31, 125, delegate
        {
        });
        var theme=At(surface,new ActionButton{Symbol="theme",Plain=true,Font=Face(13),Cursor=Cursors.Hand,AccessibleName="Тема и обновления"},925,29,34,35);
        theme.Click+=delegate{AppTheme.Show(theme,theme.Width/2,theme.Height+3);};
        var options = new ContextMenuStrip();
        AppTheme.Style(options);
        options.Items.Add("Устройство и тест кнопок", null, delegate
        {
            if (DetailsRequested != null) DetailsRequested();
        });
        options.Items.Add("Сопряжение…", null, delegate
        {
            OpenPair();
        });
        options.Items.Add(new ToolStripSeparator());
        options.Items.Add("Полный сброс…", null, delegate
        {
            OpenReset();
        });
        more.Click += delegate
        {
            options.Show(more, new Point(0, more.Height + 3));
        };
        Disposed += delegate
        {
            options.Dispose();
        };
        var min = At(surface, new ActionButton { Symbol = "min", Plain = true, Font = Face(13), Cursor = Cursors.Hand, AccessibleName = "Свернуть" }, 965, 29, 34, 35);
        var close = At(surface, new ActionButton { Symbol = "close", Plain = true, Font = Face(13), Cursor = Cursors.Hand, AccessibleName = "Закрыть" }, 1007, 29, 35, 35);
        min.Click += delegate
        {
            WindowState = FormWindowState.Minimized;
        };
        close.Click += delegate
        {
            Close();
        };
    }
    internal void Stash()
    {
        if (recording)
            StopRecording();
        Hide();
    }
}
