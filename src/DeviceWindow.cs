using System;
using Microsoft.Win32;
using System.Drawing;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows.Forms;

internal sealed partial class Studio
{
    internal sealed class DeviceWindow : Form
    {
        readonly CanvasPanel page = new CanvasPanel();
        readonly Stepper speed, lines;
        readonly Label title, subtitle, tip, notice;
        readonly Button editor, apply, preset;
        readonly MouseInput input = new MouseInput();
        readonly Timer timer = new Timer { Interval = 500 };
        readonly Stopwatch elapsed = new Stopwatch();
        Reading mouse;
        int hz, peak, initialSpeed, initialLines;
        bool listening;

        [DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")]
        static extern bool ReadSystem(uint action, uint param, out int value, uint flags);
        [DllImport("user32.dll", EntryPoint = "SystemParametersInfoW")]
        static extern bool WriteSystem(uint action, uint param, IntPtr value, uint flags);

        internal DeviceWindow(Reading reading, Action compact, Action maya, Action refresh)
        {
            AutoScaleMode = AutoScaleMode.None;
            FormBorderStyle = FormBorderStyle.None;
            StartPosition = FormStartPosition.CenterScreen;
            KeyPreview = true;
            Text = "Mouse Battery  •  Устройство";
            At(this, page, 0, 0, 760, 504);
            title = Txt(page, "", 30, 15, 406, 31, 21, true);
            subtitle = Txt(page, "", 31, 46, 410, 22);
            editor = Btn(page, "Редактор Maya X", 446, 24, 135, maya);
            Btn(page, "Малое окно", 589, 24, 103, compact);
            var theme = At(page, new ActionButton { Plain = true, Symbol = "theme", AccessibleName = "Тема и обновления", Font = Face(13) }, 699, 24, 34, 32);
            theme.Click += delegate { AppTheme.Show(theme, theme.Width / 2, theme.Height + 4); };
            speed = At(page, new Stepper(1, 20, 1) { Font = Face(13) }, 585, 135, 127, 34);
            lines = At(page, new Stepper(0, 100, 1) { Font = Face(13) }, 585, 180, 127, 34);
            tip = Txt(page, "", 414, 302, 295, 52);
            preset = Btn(page, "Загрузить мой профиль", 413, 227, 298, LoadPreset);
            apply = Btn(page, "Применить в Windows", 413, 365, 298, ApplyWindows, true, 39);
            notice = Txt(page, "", 27, 444, 396, 40);
            Btn(page, "Сброс теста", 430, 448, 106, ResetTest);
            Btn(page, "Обновить", 545, 448, 96, delegate { refresh(); LoadWindows(); });
            Btn(page, "Закрыть", 650, 448, 82, Close);
            page.Paint += Draw;
            page.MouseDown += delegate(object sender, MouseEventArgs e)
            {
                if (e.Button == MouseButtons.Left && e.Y < page.Height * .16)
                {
                    ReleaseCapture();
                    SendMessage(Handle, 0xa1, (IntPtr)2, IntPtr.Zero);
                }
            };
            var area = Screen.FromPoint(Cursor.Position).WorkingArea;
            using (var g = Graphics.FromHwnd(IntPtr.Zero))
                ResizeUi(page, Math.Min(g.DpiX / 96f, Math.Min((area.Width - 16) / 760f, (area.Height - 16) / 504f)));
            ClientSize = page.Size;
            Clip(this, Width / 45);
            UpdateReading(reading);
            SetColors();
            AppTheme.Changed += SetColors;
            timer.Tick += delegate
            {
                hz = (int)Math.Round(input.Moves * 1000.0 / Math.Max(1, elapsed.ElapsedMilliseconds));
                peak = Math.Max(peak, hz);
                input.Moves = 0;
                elapsed.Restart();
                page.Invalidate();
            };
            VisibleChanged += delegate
            {
                if (!Visible)
                {
                    timer.Stop();
                    if (listening) input.Register(IntPtr.Zero);
                    listening = false;
                    return;
                }
                listening = input.Register(Handle);
                elapsed.Restart();
                timer.Start();
            };
        }

        void SetColors()
        {
            BackColor = Paper;
            PaintControls(this);
            tip.BackColor = Tile;
            foreach (Control c in new Control[] { speed, lines, preset, apply })
                Clip(c, (int)(8 * Width / 760f));
            subtitle.ForeColor = Teal;
            Invalidate(true);
        }
        void LoadWindows()
        {
            bool ok = ReadSystem(0x70, 0, out initialSpeed, 0);
            speed.Enabled = ok;
            if (ok) speed.Value = initialSpeed;
            lines.Enabled = ReadSystem(0x68, 0, out initialLines, 0) && initialLines >= 0 && initialLines <= 100;
            lines.Visible = lines.Enabled;
            if (lines.Enabled) lines.Value = initialLines;
            apply.Enabled = ok || lines.Enabled;
            notice.Text = "Изменения Windows действуют для всех мышей.";
        }
        const string Profiles = @"HKEY_CURRENT_USER\Software\MouseBattery\PointerProfiles";
        string ProfileName { get { return mouse.Key + "|" + mouse.Name; } }
        int Saved()
        {
            if (mouse.Key == "") return 0;
            try { return Convert.ToInt32(Registry.GetValue(Profiles, ProfileName, 0)); }
            catch { return 0; }
        }
        void LoadPreset()
        {
            int value = Saved();
            if (value == 0) return;
            if (speed.Enabled) speed.Value = value / 256;
            if (lines.Enabled && value % 256 <= 100) lines.Value = value % 256;
            notice.Text = "Профиль загружен. Нажмите «Применить в Windows».";
        }
        void ApplyWindows()
        {
            bool ok = true;
            if (speed.Enabled && speed.Value != initialSpeed)
                ok = WriteSystem(0x71, 0, new IntPtr((int)speed.Value), 3);
            if (ok && lines.Enabled && lines.Value != initialLines)
                ok = WriteSystem(0x69, (uint)lines.Value, IntPtr.Zero, 3);
            LoadWindows();
            notice.Text = ok ? "Параметры Windows обновлены." : "Не удалось применить все параметры.";
            if (ok && speed.Enabled && mouse.Key != "")
            {
                try
                {
                    Registry.SetValue(Profiles, ProfileName, initialSpeed * 256 + (lines.Enabled ? initialLines : 255));
                    preset.Enabled = true;
                    notice.Text = "Профиль сохранён для этой мыши и применён в Windows.";
                }
                catch { notice.Text = "Настройки применены. Не удалось сохранить профиль."; }
            }
        }

        internal void UpdateReading(Reading r)
        {
            bool changed = mouse == null || mouse.Key != r.Key || mouse.Name != r.Name ||
                !System.Linq.Enumerable.SequenceEqual(mouse.Interfaces, r.Interfaces);
            mouse = r;
            title.Text = r.Key == "" ? "Мышь не выбрана" : r.Name;
            string code = MouseInfo.Hardware(r);
            subtitle.Text = r.Key == "" ? "Подключите мышь или выберите её в трее" :
                MouseInfo.Family(r) + "   ·   " + r.Link + (code == "" ? "" : "   ·   " + code);
            tip.Text = MouseInfo.Tip(r);
            editor.Visible = r.MayaEditor;
            if (changed)
            {
                ResetTest();
                LoadWindows();
                preset.Enabled = Saved() != 0;
            }
            page.Invalidate();
        }

        void ResetTest()
        {
            input.Select(mouse.Interfaces);
            hz = peak = 0;
            elapsed.Restart();
            page.Invalidate();
        }
        protected override void WndProc(ref Message msg)
        {
            if (msg.Msg == 255 && listening) input.Read(msg.LParam);
            base.WndProc(ref msg);
        }
        protected override void OnKeyDown(KeyEventArgs e)
        {
            if (e.KeyCode == Keys.Escape) Close();
            else base.OnKeyDown(e);
        }
        protected override void Dispose(bool disposing)
        {
            if (disposing)
            {
                timer.Dispose();
                if (listening) input.Register(IntPtr.Zero);
                listening = false;
                AppTheme.Changed -= SetColors;
            }
            base.Dispose(disposing);
        }

        void Draw(object sender, PaintEventArgs e)
        {
            var g = e.Graphics;
            float z = page.Width / 760f;
            g.ScaleTransform(z, z);
            Round(g, Paper, 0, 0, 760, 504, 16, Line);
            Round(g, Tile, 26, 85, 350, 151, 16, Line);
            Round(g, Tile, 26, 248, 350, 178, 16, Line);
            Round(g, Tile, 389, 85, 345, 341, 16, Line);
            var c = mouse.Charging ? AppTheme.Green : mouse.Low ? Danger : Teal;
            Art.Label(g, mouse.Percent < 0 ? "—" : mouse.Percent + "%", 47, 126, 40, Ink, true);
            Art.Label(g, mouse.Status, 48, 164, 13, c, true);
            Art.Label(g, mouse.Source == "" ? "Нет данных о батарее" : "Источник  ·  " + mouse.Source, 48, 187, 12, Muted);
            var saved = g.Save();
            g.TranslateTransform(307, 146);
            g.ScaleTransform(.75f, .75f);
            g.TranslateTransform(-282, -105);
            Art.MouseShape(g, mouse.Key != "");
            g.Restore(saved);
            Art.Fill(g, Field, 48, 208, 305, 7, 3);
            if (mouse.Percent > 0) Art.Fill(g, c, 48, 208, Math.Max(7, mouse.Percent * 3.05f), 7, 3);

            Art.Label(g, "Проверка ввода", 48, 275, 16, Ink, true);
            Art.Label(g, hz + " Гц", 48, 310, 24, Teal, true);
            Art.Label(g, "Пик   " + peak + " Гц", 210, 311, 14, Muted);
            Art.Label(g, listening && mouse.Interfaces.Length > 0 ? "Двигайте мышь и нажимайте кнопки" : "Нет данных от устройства", 48, 337, 13, Muted);
            string[] names = { "ЛКМ", "ПКМ", "СКМ", "Назад", "Вперёд", "Колесо" };
            for (int i = 0; i < 6; i++)
            {
                int count = i == 5 ? input.Wheel / 120 : input.Clicks[i];
                float x = 70 + 52 * i;
                Round(g, count == 0 ? Field : Aqua, x - 23, 356, 47, 53, 8);
                Art.Label(g, names[i], x, 370, 11, Muted, false, true);
                Art.Label(g, count.ToString(), x, 391, 14, count == 0 ? Ink : Teal, true, true);
            }
            Art.Label(g, "Параметры Windows", 413, 110, 17, Ink, true);
            Art.Label(g, "Скорость курсора", 413, 152, 14, Ink);
            Art.Label(g, "Строк за прокрутку", 413, 197, 14, Ink);
            if (!lines.Enabled) Art.Label(g, "По системе", 590, 197, 13, Muted);
            Stroke(g, Line, 1, 413, 272, 710, 272);
            Art.Label(g, "Для этой мыши", 413, 292, 13, Teal, true);
        }
    }
}
