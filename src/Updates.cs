using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Reflection;
using System.Threading.Tasks;
using System.Windows.Forms;

partial class BatteryWindow
{
    readonly Releases feed = new Releases(Product, Assembly.GetExecutingAssembly().GetName().Version);
    readonly ToolStripMenuItem updateItem = new ToolStripMenuItem("Обновления…");
    DateTime nextCheck = DateTime.UtcNow.AddSeconds(8);
    Releases.Asset available;
    UpdateDialog updates;
    bool automatic, checking, installing;
    string notice;

    void InitUpdates()
    {
        automatic = Option("AutoCheck");
        menu.Items.Add(updateItem);
        menu.Opening += delegate(object sender, System.ComponentModel.CancelEventArgs e)
        {
            if (updates != null) { e.Cancel = true; updates.Activate(); }
        };
        updateItem.Click += delegate { OpenUpdates(); };
        tray.BalloonTipClicked += delegate { OpenUpdates(); };
        AppTheme.OpenUpdates = OpenUpdates;
    }

    void UpdateTick()
    {
        if (automatic && !checking && !installing && DateTime.UtcNow >= nextCheck)
            CheckRelease();
    }

    void OpenUpdates()
    {
        if (stopped) return;
        BeginInvoke((MethodInvoker)delegate
        {
            if (stopped) return;
            if (updates != null) { updates.Activate(); return; }
            using (var dialog = new UpdateDialog(this))
            {
                updates = dialog;
                try
                {
                    if (available == null && !checking) CheckRelease();
                    dialog.RefreshState();
                    dialog.ShowDialog();
                }
                finally { updates = null; }
            }
        });
    }

    async void CheckRelease()
    {
        if (checking || installing) return;
        checking = true;
        notice = null;
        if (updates != null) updates.RefreshState();
        try
        {
            var asset = await Task.Run(() => feed.Latest());
            if (stopped) return;
            bool notify = asset != null && (available == null || available.Version != asset.Version);
            available = asset;
            AppTheme.UpdateAvailable = asset != null;
            updateItem.Text = asset == null ? "Обновления…" : "Обновить до " + asset.Version + "…";
            Invalidate();
            if (notify && updates == null && tray.Visible)
                tray.ShowBalloonTip(5000, Text, "Доступна версия " + asset.Version + ". Нажмите, чтобы открыть обновления.", ToolTipIcon.Info);
        }
        catch (InvalidDataException) { notice = "Не удалось проверить файлы релиза."; }
        catch (Exception) { notice = "GitHub недоступен. Проверьте подключение."; }
        finally
        {
            nextCheck = DateTime.UtcNow.AddHours(notice == null ? 6 : 1);
            checking = false;
            if (!stopped && updates != null) updates.RefreshState();
        }
    }

    async void InstallRelease()
    {
        if (installing || checking || available == null) return;
        if (UpdateBlocked())
        {
            notice = "Завершите запись и сохраните изменения в редакторе мыши.";
            updates.RefreshState();
            return;
        }
        installing = true;
        notice = null;
        updates.RefreshState();
        try
        {
            var asset = available;
            var bytes = await Task.Run(() => feed.Download(asset));
            if (stopped) return;
            if (UpdateBlocked()) { notice = "Сохраните изменения перед установкой."; return; }
            await Task.Run(() => Install.Apply(feed, asset, bytes));
            if (stopped) return;
            installing = false;
            updates.Close();
            Quit();
        }
        catch (InvalidDataException) { notice = "Проверка EXE не пройдена. Установка отменена."; }
        catch (System.Net.WebException) { notice = "Ошибка загрузки. Проверьте подключение."; }
        catch (Exception) { notice = "Не удалось заменить или запустить EXE. Проверьте права на папку."; }
        finally
        {
            installing = false;
            if (!stopped && updates != null)
            {
                if (notice != null && !UpdateBlocked())
                {
                    available = null;
                    AppTheme.UpdateAvailable = false;
                    updateItem.Text = "Обновления…";
                    Invalidate();
                }
                updates.RefreshState();
            }
        }
    }

    internal sealed class UpdateDialog : Form
    {
        readonly BatteryWindow host;
        readonly Label title, subtitle, status, detail;
        readonly Button action, close;
        readonly CheckBox auto;
        readonly float scale;
        int Px(int n) { return (int)Math.Round(n * scale); }

        T Put<T>(T c, string text, int x, int y, int w, int h, float size, bool bold) where T : Control
        {
            c.Text = text;
            c.Font = new Font(bold ? "Segoe UI Semibold" : "Segoe UI", size);
            c.SetBounds(Px(x), Px(y), Px(w), Px(h));
            if (c is Label) ((Label)(Control)c).TextAlign = ContentAlignment.MiddleLeft;
            if (c is ButtonBase)
            {
                var b = (ButtonBase)(Control)c;
                b.FlatStyle = FlatStyle.Flat;
                b.FlatAppearance.BorderSize = 0;
                b.Cursor = Cursors.Hand;
                using (var path = Art.Box(0, 0, c.Width, c.Height, Px(9))) c.Region = new Region(path);
            }
            Controls.Add(c);
            return c;
        }

        internal UpdateDialog(BatteryWindow owner)
        {
            host = owner;
            scale = owner.zoom;
            Text = owner.Text + " • Обновления";
            AutoScaleMode = AutoScaleMode.None;
            StartPosition = FormStartPosition.CenterScreen;
            ShowInTaskbar = false;
            FormBorderStyle = FormBorderStyle.None;
            DoubleBuffered = true;
            ClientSize = new Size(Px(392), Px(267));
            using (var path = Art.Box(0, 0, Width, Height, Px(16))) Region = new Region(path);
            title = Put(new Label(), "Обновления", 22, 14, 340, 32, 16, true);
            subtitle = Put(new Label(), owner.Text + "   ·   " + owner.feed.Current, 23, 45, 345, 23, 10, false);
            status = Put(new Label(), "", 36, 87, 320, 24, 11, true);
            detail = Put(new Label(), "", 36, 111, 320, 38, 9.5f, false);
            auto = Put(new CheckBox { Appearance = Appearance.Button, TextAlign = ContentAlignment.MiddleLeft },
                "Проверять каждые 6 часов", 22, 161, 348, 36, 10.5f, false);
            auto.Padding = new Padding(Px(48), 0, 0, 0);
            auto.Checked = host.automatic;
            auto.Click += delegate
            {
                if (host.StoreOption("AutoCheck", auto.Checked)) host.automatic = auto.Checked;
                else auto.Checked = host.automatic;
            };
            auto.Paint += delegate(object sender, PaintEventArgs e)
            {
                var g = e.Graphics;
                g.SmoothingMode = SmoothingMode.AntiAlias;
                using (var path = Art.Box(Px(2), Px(8), Px(35), Px(20), Px(10)))
                using (var b = new SolidBrush(auto.Checked ? AppTheme.Accent : AppTheme.ToggleOff))
                    g.FillPath(b, path);
                using (var b = new SolidBrush(auto.Checked ? AppTheme.OnAccent : Color.White))
                    g.FillEllipse(b, Px(auto.Checked ? 20 : 5), Px(11), Px(14), Px(14));
            };
            close = Put(new Button(), "Закрыть", 22, 208, 112, 39, 10.5f, true);
            action = Put(new Button(), "", 144, 208, 226, 39, 10.5f, true);
            close.Click += delegate { Close(); };
            action.Click += delegate
            {
                if (host.available == null) host.CheckRelease();
                else host.InstallRelease();
            };
            CancelButton = close;
            FormClosing += delegate(object sender, FormClosingEventArgs e)
            {
                if (host.installing && e.CloseReason == CloseReason.UserClosing) e.Cancel = true;
            };
            AppTheme.Changed += RefreshState;
            RefreshState();
        }

        protected override CreateParams CreateParams
        {
            get { var p = base.CreateParams; p.ClassStyle |= 0x20000; return p; }
        }

        internal void RefreshState()
        {
            bool busy = host.checking || host.installing;
            bool newer = host.available != null;
            bool error = host.notice != null;
            BackColor = auto.BackColor = auto.FlatAppearance.CheckedBackColor = AppTheme.Paper;
            title.ForeColor = auto.ForeColor = close.ForeColor = AppTheme.Ink;
            subtitle.ForeColor = detail.ForeColor = AppTheme.Muted;
            status.BackColor = detail.BackColor = AppTheme.Card;
            status.ForeColor = error ? AppTheme.Red : AppTheme.Accent;
            close.BackColor = auto.FlatAppearance.MouseOverBackColor = AppTheme.Field;
            action.BackColor = busy ? AppTheme.Field : AppTheme.Accent;
            action.ForeColor = AppTheme.OnAccent;
            status.Text = error ? "Нужно внимание" : host.installing ? "Устанавливаем обновление…" :
                host.checking ? "Проверяем GitHub…" : newer ? "Доступна версия " + host.available.Version : "Установлена последняя версия";
            detail.Text = host.notice ?? (host.installing ? "Проверяем файл и запускаем новую версию." :
                host.checking ? "Ищем последний стабильный выпуск." :
                newer ? "Программа перезапустится в трее. Настройки сохранятся." :
                "Источник · github.com/AVG33/" + Product);
            action.Text = host.installing ? "Установка…" : host.checking ? "Проверка…" :
                newer ? "Обновить до " + host.available.Version : error ? "Повторить проверку" : "Проверить ещё раз";
            action.Enabled = !busy;
            close.Enabled = auto.Enabled = !host.installing;
            Invalidate(true);
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            var g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            using (var path = Art.Box(Px(22), Px(78), Px(348), Px(78), Px(12)))
            using (var b = new SolidBrush(AppTheme.Card)) g.FillPath(b, path);
            using (var path = Art.Box(.5f, .5f, Width - 1, Height - 1, Px(16)))
            using (var pen = new Pen(AppTheme.Line)) g.DrawPath(pen, path);
        }

        protected override void Dispose(bool disposing)
        {
            if (disposing) AppTheme.Changed -= RefreshState;
            base.Dispose(disposing);
        }
    }
}
