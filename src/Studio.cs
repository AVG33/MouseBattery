using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows.Forms;
using System.Drawing;
using System.Threading;
using System.IO;

internal sealed partial class Studio : Form
{
    static Color Ink {get{return AppTheme.Ink;}}
    static Color Muted {get{return AppTheme.Muted;}}
    static Color Teal {get{return AppTheme.Accent;}}
    static Color Paper {get{return AppTheme.Paper;}}
    static Color Line {get{return AppTheme.Line;}}
    readonly Reading mouse;
    Profile original, edit;
    bool working, loading;
    readonly Panel surface = new CanvasPanel(), body = new CanvasPanel();
    Label state;
    Reading current;
    internal Action CompactRequested;
    Button apply, refresh, reset;
    ComboBox profile, stage, rate, lift, sleep;
    ComboBox[] buttons = new ComboBox[6];
    CheckBox activate, fast, track, sync, snap, split;
    SensitivityBar sensitivity;
    Stepper dx, dy, angle, debounce;
    Button color, add, remove;
    int index;
    static Font Face(float size, bool bold = false)
    {
        return new Font(bold ? "Segoe UI Semibold" : "Segoe UI", size, FontStyle.Regular, GraphicsUnit.Pixel);
    }
    static T At<T>(Control parent, T c, int x, int y, int w, int h) where T : Control
    {
        c.Bounds = new Rectangle(x, y, w, h);
        parent.Controls.Add(c);
        return c;
    }
    static Label Txt(Control p, string s, int x, int y, int w, int h = 22, int size = 13, bool bold = false)
    {
        return At(p, new Label { Text = s, ForeColor = bold ? Ink : Muted, Font = Face(size, bold), AutoEllipsis = true, TextAlign = ContentAlignment.MiddleLeft, UseMnemonic = false }, x, y, w, h);
    }
    static Button Btn(Control p, string s, int x, int y, int w, Action action, bool main = false, int h = 32)
    {
        string symbol = s == "…" ? "more" : s == "−" ? "minus" : s == "+" ? "plus" : s == "×" ? "close" : null;
        var b = At(p, new ActionButton { Primary = main, Swatch = s == "", Text = s, Symbol = symbol, Font = Face(13, true), Cursor = Cursors.Hand }, x, y, w, h);
        b.Click += delegate
        {
            action();
        };
        return b;
    }
    static ComboBox Box(Control p, int x, int y, int w, params string[] items)
    {
        var c = At(p, new Picker { Font = Face(13.5f), ForeColor = Ink, DropDownHeight = 280 }, x, y, w, 30);
        c.Items.AddRange(items);
        if (items.Length > 0)
            c.SelectedIndex = 0;
        return c;
    }
    static Stepper Num(Control p, int x, int y, int w, int min, int max, int step = 1)
    {
        return At(p, new Stepper(min, max, step) { Font = Face(13.5f) }, x, y - 1, w, 30);
    }
    static CheckBox Check(Control p, string s, int x, int y, int w)
    {
        return At(p, new Toggle { Text = s, Font = Face(13), ForeColor = Ink }, x, y, w, 26);
    }
    Panel Card(int x, string title)
    {
        var card = At(body, new Sheet { Kind = x / 346 }, x, 0, 332, 510);
        Txt(card, title, 59, 13, 256, 33, 17, true);
        return card;
    }
    internal Studio(Reading selected)
    {
        mouse = selected;
        AppTheme.Changed+=Restyle;
        Disposed+=delegate{AppTheme.Changed-=Restyle;};
        AutoScaleMode = AutoScaleMode.None;
        StartPosition = FormStartPosition.CenterScreen;
        Text = "Mouse Battery  •  Настройки мыши";
        BackColor = Paper;
        Font = Face(14);
        DoubleBuffered = true;
        Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath);
        MaximizeBox = false;
        FormBorderStyle = FormBorderStyle.None;
        AutoScroll = true;
        At(this, surface, 0, 0, 1064, 688);
        current = selected;
        BuildHeader();
        At(surface, body, 20, 98, 1024, 510);
        BuildPerformance(Card(0, "Сенсор и DPI"));
        BuildButtons(Card(346, "Назначение кнопок"));
        BuildMacros(Card(692, "Макросы"));
        state = Txt(surface, "", 27, 619, 539, 50, 13);
        state.ForeColor = Teal;
        reset = Btn(surface, "Сброс профиля", 582, 626, 144, ResetProfile);
        refresh = Btn(surface, "Перечитать", 738, 626, 124, delegate
        {
            if (CanLeave())
                LoadData(original == null ? 0 : original.Number);
        });
        apply = Btn(surface, "Применить", 875, 623, 169, Apply, true, 40);
        profile.SelectedIndexChanged += delegate
        {
            if (loading || working || original == null)
                return;
            var n = profile.SelectedIndex + 1;
            if (CanLeave())
                LoadData(n);
            else
            {
                loading = true;
                profile.SelectedIndex = original.Number - 1;
                loading = false;
            }
        };
        Shown += delegate
        {
            LoadData(0);
        };
        FormClosing += delegate (object sender, FormClosingEventArgs e)
        {
            if (e.CloseReason == CloseReason.UserClosing && (working || !CanLeave()))
                e.Cancel = true;
        };
        float scale;
        using (var g = Graphics.FromHwnd(IntPtr.Zero))
            scale = g.DpiX / 96f;
        var area = Screen.FromPoint(Cursor.Position).WorkingArea;
        scale = Math.Min(scale, Math.Max(1f, Math.Min((area.Width - 45) / 1064f, (area.Height - 70) / 688f)));
        ResizeUi(surface, scale);
        ClientSize = new Size(Math.Min(area.Width - 22, surface.Width + (surface.Height > area.Height - 55 ? 24 : 0)), Math.Min(area.Height - 55, surface.Height));
        Clip(this, (int)(17 * scale));
        Restyle();
        body.Enabled = profile.Enabled = activate.Enabled = apply.Enabled = reset.Enabled = false;
    }
    static void ResizeUi(Control parent, float scale)
    {
        if (scale == 1)
            return;
        var bounds = parent.Bounds;
        parent.Font = Face(parent.Font.Size * scale, parent.Font.Name.Contains("Semibold"));
        parent.SetBounds((int)Math.Round(bounds.Left * scale), (int)Math.Round(bounds.Top * scale), (int)Math.Round(bounds.Width * scale), (int)Math.Round(bounds.Height * scale));
        if (parent is Picker)
        {
            var box = (ComboBox)parent;
            box.DropDownWidth = Math.Max(box.Width, (int)(box.DropDownWidth * scale));
        }
        if (parent is Panel)
            foreach (Control c in parent.Controls)
                ResizeUi(c, scale);
    }
    internal void UpdateBattery(Reading r)
    {
        current = r.Key == mouse.Key ? r : new Reading("", "Мышь не подключена");
        surface.Invalidate();
    }
    void BuildPerformance(Panel p)
    {
        Txt(p, "Уровень DPI", 18, 63, 100);
        stage = Box(p, 123, 62, 107);
        remove = Btn(p, "−", 239, 60, 34, delegate
        {
            ChangeCount(-1);
        }, false, 29);
        add = Btn(p, "+", 280, 60, 34, delegate
        {
            ChangeCount(1);
        }, false, 29);
        Txt(p, "X", 17, 103, 19).AutoEllipsis = false;
        dx = Num(p, 36, 100, 100, 100, 30000, 50);
        Txt(p, "Y", 147, 103, 19).AutoEllipsis = false;
        dy = Num(p, 166, 100, 100, 100, 30000, 50);
        color = Btn(p, "", 277, 100, 37, PickColor, false, 28);
        split = Check(p, "X и Y отдельно", 18, 132, 137);
        sensitivity = At(p, new SensitivityBar(), 155, 133, 159, 27);
        sensitivity.Scroll += delegate
        {
            dx.Value = Math.Max(100, 50 * (int)Math.Round(sensitivity.Value / 50.0));
        };
        dx.ValueChanged += delegate
        {
            if (!split.Checked)
                dy.Value = dx.Value;
            sensitivity.Value = (int)dx.Value;
        };
        split.CheckedChanged += delegate
        {
            dy.Enabled = split.Checked;
            if (!loading && !split.Checked && edit != null)
            {
                dy.Value = dx.Value;
                Array.Copy(edit.X, edit.Y, edit.Count);
            }
        };
        stage.SelectedIndexChanged += delegate
        {
            if (loading || stage.SelectedIndex < 0 || edit == null)
                return;
            StoreDpi();
            index = stage.SelectedIndex;
            edit.Stage = index + 1;
            ShowDpi();
        };
        Txt(p, "Частота опроса", 18, 174, 152);
        rate = Box(p, 183, 173, 131, "500 Гц", "1000 Гц", "2000 Гц", "4000 Гц", "8000 Гц");
        Txt(p, "Высота отрыва", 18, 212, 156);
        lift = Box(p, 183, 211, 131, "0,7 мм", "1 мм", "2 мм");
        Txt(p, "Время до сна", 18, 250, 156);
        sleep = Box(p, 183, 249, 131, "10 секунд", "30 секунд", "1 минута", "5 минут", "10 минут", "30 минут");
        Txt(p, "Отклик кнопок, мс", 18, 288, 164);
        debounce = Num(p, 183, 287, 131, 0, 15);
        Txt(p, "Angle Tune, °", 18, 326, 158);
        angle = Num(p, 183, 325, 131, -30, 30);
        sync = Check(p, "Motion Sync", 18, 365, 146);
        snap = Check(p, "Angle Snap", 175, 365, 138);
        fast = Check(p, "High Speed", 18, 399, 146);
        track = Check(p, "20K FPS", 175, 399, 138);
        fast.CheckedChanged += delegate
        {
            track.Enabled = fast.Checked;
            if (!fast.Checked)
                track.Checked = false;
        };
        Txt(p, "Для 20K FPS включите High Speed. Высокая частота опроса ускоряет разряд.", 18, 431, 296, 62);
    }
    void StoreDpi()
    {
        if (edit != null)
        {
            edit.X[index] = (int)dx.Value;
            edit.Y[index] = (int)dy.Value;
        }
    }
    void ShowDpi()
    {
        dx.Value = edit.X[index];
        dy.Value = edit.Y[index];
        sensitivity.Value = edit.X[index];
        color.BackColor = Color.FromArgb(edit.Colors[index * 3], edit.Colors[index * 3 + 1], edit.Colors[index * 3 + 2]);
        add.Enabled = edit.Count < 6;
        remove.Enabled = edit.Count > 1;
    }
    void FillStages()
    {
        loading = true;
        stage.Items.Clear();
        for (int i = 1; i <= edit.Count; i++)
            stage.Items.Add(i + " из " + edit.Count);
        index = edit.Stage - 1;
        stage.SelectedIndex = index;
        ShowDpi();
        loading = false;
    }
    void ChangeCount(int delta)
    {
        StoreDpi();
        int count = edit.Count + delta;
        if (count < 1 || count > 6)
            return;
        if (delta > 0)
        {
            edit.X[count - 1] = edit.Y[count - 1] = new[] { 400, 800, 1600, 3200, 6400, 12800 }[count - 1];
            edit.Colors[(count - 1) * 3 + 1] = 170;
            edit.Colors[(count - 1) * 3 + 2] = 190;
        }
        edit.Count = count;
        edit.Stage = delta > 0 ? count : Math.Min(count, edit.Stage == count + 1 ? original.Stage : edit.Stage);
        FillStages();
    }
    void PickColor()
    {
        using (var c = new ColorDialog { FullOpen = true, Color = color.BackColor })
        {
            if (c.ShowDialog(this) != DialogResult.OK)
                return;
            color.BackColor = c.Color;
            edit.Colors[index * 3] = c.Color.R;
            edit.Colors[index * 3 + 1] = c.Color.G;
            edit.Colors[index * 3 + 2] = c.Color.B;
        }
    }
    class Assignment
    {
        public string Name; public byte[] Bytes;
        public Assignment(string name, params byte[] bytes)
        {
            Name = name;
            Bytes = bytes;
        }
        public override string ToString()
        {
            return Name;
        }
    }
    static readonly Assignment[] actions ={
        new Assignment("Левый щелчок",1,1),new Assignment("Правый щелчок",1,2),new Assignment("Средняя кнопка",1,3),
        new Assignment("Назад",1,4),new Assignment("Вперёд",1,5),new Assignment("Прокрутка вверх",1,16),new Assignment("Прокрутка вниз",1,17),
        new Assignment("Двойной щелчок",2,1,1,2,0,100),new Assignment("Игровой режим",20,0),
        new Assignment("Переключать DPI",7,6),new Assignment("DPI вверх",7,1),new Assignment("DPI вниз",7,2),
        new Assignment("Сменить профиль",8,3),new Assignment("Частота опроса",13,3),new Assignment("Высота отрыва",14,3),
        new Assignment("Пуск / пауза",5,0,205),new Assignment("Следующий трек",5,0,181),new Assignment("Предыдущий трек",5,0,182),
        new Assignment("Громче",5,0,233),new Assignment("Тише",5,0,234),new Assignment("Выключить звук",5,0,226),
        new Assignment("Отключить",0)
    };
    void BuildButtons(Panel p)
    {
        string[] labels = { "Левая", "Правая", "Колесо", "Назад", "Вперёд", "Нижняя" };
        for (int i = 0; i < 6; i++)
        {
            Txt(p, labels[i], 18, 70 + 48 * i, 70, 27);
            buttons[i] = Box(p, 90, 68 + 48 * i, 185);
            buttons[i].DropDownWidth = 244;
            int buttonIndex = i;
            Btn(p, "…", 281, 68 + 48 * i, 33, delegate
            {
                Customize(buttonIndex);
            }, false, 30);
        }
        Txt(p, "Дополнительные действия", 29, 374, 272, 26, 14, true).Tag = "note";
        Txt(p, "Нажмите «…», чтобы назначить сочетание клавиш, повтор макроса или фиксацию DPI. Сохраните один левый щелчок.", 29, 397, 270, 84).Tag = "note";
    }
    void FillButtons()
    {
        for (int i = 0; i < 6; i++)
        {
            var c = buttons[i];
            c.Items.Clear();
            c.Items.AddRange(actions);
            for (int j = 1; j <= 30; j++)
                c.Items.Add(new Assignment("Макрос " + j, 16, 0, (byte)j, 1));
            foreach (var pair in KeyMap)
                if (pair.Value < 224)
                    c.Items.Add(new Assignment("Клавиша " + pair.Key, 4, 0, pair.Value));
            var selected = c.Items.Cast<Assignment>().FirstOrDefault(a => a.Bytes.SequenceEqual(edit.Buttons[i]));
            if (selected == null)
            {
                selected = new Assignment(Description(edit.Buttons[i]), edit.Buttons[i]);
                c.Items.Add(selected);
            }
            c.SelectedItem = selected;
        }
    }
    void ShowProfile(Profile p)
    {
        original = p;
        edit = p.Copy();
        loading = true;
        profile.SelectedIndex = p.Number - 1;
        activate.Checked = p.Active == p.Number;
        activate.Text = activate.Checked ? "Активный профиль" : "Сделать активным";
        rate.SelectedIndex = Array.IndexOf(Profile.Rates, p.Rate);
        lift.SelectedIndex = Array.IndexOf(Profile.Heights, p.Lift);
        sleep.SelectedIndex = Array.IndexOf(Profile.Sleeps, p.Sleep);
        angle.Value = p.Angle;
        debounce.Value = p.Debounce;
        sync.Checked = p.Sync;
        snap.Checked = p.Snap;
        fast.Checked = p.Fast;
        track.Enabled = p.Fast;
        track.Checked = p.Tracking;
        split.Checked = p.Separate;
        dy.Enabled = split.Checked;
        FillButtons();
        FillStages();
        loading = false;
    }
    Profile Edited()
    {
        StoreDpi();
        edit.Rate = Profile.Rates[rate.SelectedIndex];
        edit.Lift = Profile.Heights[lift.SelectedIndex];
        edit.Sleep = Profile.Sleeps[sleep.SelectedIndex];
        edit.Angle = (int)angle.Value;
        edit.Debounce = (int)debounce.Value;
        edit.Fast = fast.Checked;
        edit.Tracking = track.Checked;
        edit.Snap = snap.Checked;
        edit.Sync = sync.Checked;
        edit.Separate = split.Checked;
        for (int i = 0; i < 6; i++)
            edit.Buttons[i] = ((Assignment)buttons[i].SelectedItem).Bytes;
        return edit;
    }
    bool Confirm(string message)
    {
        return MessageBox.Show(this, message, "Mouse Battery", MessageBoxButtons.YesNo, MessageBoxIcon.Question, MessageBoxDefaultButton.Button2) == DialogResult.Yes;
    }
    internal bool SafeToRestart
    {
        get { return !working && !recording && !macroDirty && (original == null || original.EqualsConfig(Edited())); }
    }
    bool CanLeave()
    {
        if (recording)
            StopRecording();
        return original == null || (!macroDirty && original.EqualsConfig(Edited())) || Confirm("Отменить несохранённые изменения?");
    }
    void Status(string s, bool error = false)
    {
        state.Text = s;
        statusError=error;state.ForeColor=error?Danger:Teal;
    }
    void Run<T>(string message, Func<Maya, T> work, Action<T> done)
    {
        if (working)
            return;
        if (recording)
            StopRecording();
        working = true;
        surface.Enabled = false;
        UseWaitCursor = true;
        Status(message);
        ThreadPool.QueueUserWorkItem(delegate
        {
            T result = default(T);
            string error = null;
            try
            {
                result = Sensors.WithMaya(mouse.Key, work);
            }
            catch (Exception e) { error = e.Message; }
            if (IsDisposed)
                return;
            try
            {
                BeginInvoke((MethodInvoker)delegate
                {
                    working = false;
                    surface.Enabled = true;
                    UseWaitCursor = false;
                    if (error == null)
                    {
                        try
                        {
                            done(result);
                        }
                        catch (Exception e) { error = e.Message; }
                    }
                    if (error != null)
                    {
                        Status(error, true);
                        if (original != null)
                        {
                            loading = true;
                            profile.SelectedIndex = original.Number - 1;
                            loading = false;
                        }
                    }
                    body.Enabled = profile.Enabled = apply.Enabled = reset.Enabled = original != null;
                    activate.Enabled = original != null && original.Number != original.Active;
                });
            }
            catch (InvalidOperationException) { }
        });
    }
    void LoadData(int number)
    {
        Run("Читаю настройки мыши…", m => m.Read(number), p =>
        {
            ShowProfile(p);
            ClearMacro();
            Status("Активен профиль " + p.Active + ". Изменения сохраняются по кнопке «Применить».");
        });
    }
    void Apply()
    {
        try
        {
            if (macroDirty)
            {
                Status("Сначала сохраните макрос или отмените правки.", true);
                return;
            }
            var p = Edited().Copy();
            p.Validate();
            bool use = activate.Checked;
            if (original.EqualsConfig(p) && (!use || p.Active == p.Number))
            {
                Status("Нет изменений.");
                return;
            }
            var before = original;
            Run("Проверяю профиль и записываю изменения…", m =>
            {
                for (int i = 0; i < 6; i++)
                {
                    var a = p.Buttons[i];
                    if (!a.SequenceEqual(before.Buttons[i]) && a[0] >= 16 && a[0] <= 18 && m.MacroSize(a[2]) == 0)
                        throw new IOException("Сначала сохраните макрос " + a[2] + ".");
                }
                return m.Save(before, p, use);
            }, actual => { ShowProfile(actual); Status("Настройки подтверждены мышью. Активен профиль " + actual.Active + "."); });
        }
        catch (Exception e) { Status(e.Message, true); }
    }
    void ResetProfile()
    {
        int n = original.Number;
        if (!Confirm("Сбросить профиль " + n + " на мыши до заводских настроек? Назначения кнопок и параметры профиля будут потеряны."))
            return;
        Run("Сбрасываю профиль…", m => { m.Reset(n); return m.Read(n); }, p => { ShowProfile(p); Status("Профиль перечитан после сброса."); });
    }
    void OpenPair()
    {
        if (recording)
            StopRecording();
        using (var dialog = new Form
        {
            Text = "Сопряжение Maya X",
            Font = Face(14),
            FormBorderStyle = FormBorderStyle.FixedDialog,
            StartPosition = FormStartPosition.CenterParent,
            MaximizeBox = false,
            MinimizeBox = false,
            ClientSize = new Size(460, 358)
        })
        {
            var surface = At(dialog, new Panel { BackColor = Tile }, 0, 0, 460, 358);
            Txt(surface, "Подключение приёмника", 24, 18, 410, 36, 19, true);
            Txt(surface, "1. Извлеките приёмник из USB-порта.", 24, 65, 412, 35, 15);
            Txt(surface, "2. Удерживайте левую, среднюю и правую кнопки одновременно 3 секунды, пока не замигает индикатор.", 24, 101, 412, 75, 15);
            Txt(surface, "3. Вставьте приёмник в USB-порт и поднесите включённую мышь к нему.", 24, 180, 412, 61, 15);
            var connection = Txt(surface, "Ожидание отключения приёмника…", 24, 244, 410, 47, 14, true);
            connection.ForeColor = Teal;
            Btn(surface, "Закрыть", 307, 303, 129, dialog.Close, true);
            float scale;
            using (var g = Graphics.FromHwnd(IntPtr.Zero))
                scale = Math.Min(g.DpiX / 96f, 1.65f);
            ResizeUi(surface, scale);
            PrepareDialog(dialog);
            dialog.ClientSize = surface.Size;
            bool absent = false, checking = false;
            using (var t = new System.Windows.Forms.Timer { Interval = 950 })
            {
                t.Tick += delegate
                {
                    if (checking)
                        return;
                    checking = true;
                    ThreadPool.QueueUserWorkItem(delegate
                    {
                        bool linked = false, attached = true;
                        try
                        {
                            lock (Sensors.Channel)
                            {
                                attached = Sensors.Paths().Any(x => Sensors.MayaPath(x.ToLowerInvariant()) && !x.ToLowerInvariant().Contains("pid_001c&"));
                                if (attached && absent)
                                    linked = Sensors.Poll().Any(r => r.Name == "LAMZU Maya X" && r.Link != "USB" && r.Percent >= 0);
                            }
                        }
                        catch { }
                        try
                        {
                            dialog.BeginInvoke((MethodInvoker)delegate
                            {
                                checking = false;
                                if (!attached)
                                {
                                    absent = true;
                                    connection.Text = "Приёмник извлечён. Выполните шаги 2 и 3.";
                                }
                                else if (absent && linked)
                                {
                                    connection.Text = "Связь с Maya X подтверждена.";
                                    t.Stop();
                                }
                                else if (absent)
                                    connection.Text = "Приёмник обнаружен. Ожидание мыши…";
                            });
                        }
                        catch (InvalidOperationException) { }
                    });
                };
                t.Start();
                dialog.ShowDialog(this);
                t.Stop();
            }
        }
    }
    void OpenReset()
    {
        if (recording)
            StopRecording();
        if (!Confirm("Вернуть LAMZU Maya X к заводским настройкам? Будут потеряны настройки всех профилей, кнопок и макросов. Возможно, потребуется повторное сопряжение. Для одного профиля используйте «Сброс профиля»."))
            return;
        ClearMacro();
        original = null;
        edit = null;
        Run("Выполняется полный сброс…", m => { m.FactoryReset(); return m.Read(); }, p => { ShowProfile(p); Status("Настройки перечитаны после сброса."); });
    }
}
