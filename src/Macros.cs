using System;
using System.Collections.Generic;
using System.Linq;
using System.Drawing;
using System.Windows.Forms;
using System.IO;
using System.Diagnostics;

internal sealed partial class Studio
{
    internal static readonly Dictionary<Keys, byte> KeyMap = KeysTable();
    static Dictionary<Keys, byte> KeysTable()
    {
        var d = new Dictionary<Keys, byte>{
            {Keys.D0,39},{Keys.Enter,40},{Keys.Escape,41},{Keys.Back,42},{Keys.Tab,43},{Keys.Space,44},
            {Keys.OemMinus,45},{Keys.Oemplus,46},{Keys.OemOpenBrackets,47},{Keys.OemCloseBrackets,48},{Keys.OemPipe,49},
            {Keys.OemSemicolon,51},{Keys.OemQuotes,52},{Keys.Oemtilde,53},{Keys.Oemcomma,54},{Keys.OemPeriod,55},{Keys.OemQuestion,56},
            {Keys.CapsLock,57},{Keys.Insert,73},{Keys.Home,74},{Keys.PageUp,75},{Keys.Delete,76},{Keys.End,77},{Keys.PageDown,78},
            {Keys.Right,79},{Keys.Left,80},{Keys.Down,81},{Keys.Up,82},{Keys.ControlKey,224},{Keys.ShiftKey,225},{Keys.Menu,226},
            {Keys.LWin,227},{Keys.RControlKey,228},{Keys.RShiftKey,229},{Keys.RMenu,230},{Keys.RWin,231}
        };
        for (int i = 0; i < 26; i++)
            d[Keys.A + i] = (byte)(4 + i);
        for (int i = 0; i < 9; i++)
            d[Keys.D1 + i] = (byte)(30 + i);
        for (int i = 0; i < 12; i++)
            d[Keys.F1 + i] = (byte)(58 + i);
        return d;
    }
    internal class Step
    {
        internal byte op; internal int value;
        public Step(int cmd, int data)
        {
            op = (byte)cmd;
            value = data;
        }
        public override string ToString()
        {
            if (op >= 32)
                return "Пауза  ·  " + value + " мс";
            if (op == 16)
                return value == 1 ? "Прокрутка вверх" : "Прокрутка вниз";
            if (op == 1)
            {
                string[] names = { "ЛКМ", "ПКМ", "Колесо", "Назад", "Вперёд" };
                return value == 0 ? "Отпустить кнопки мыши" : "Удерживать  ·  " + String.Join(" + ", names.Where((x, i) => (value & (1 << i)) != 0));
            }
            int key = op == 9 || op == 10 ? 224 + (int)Math.Log(value, 2) : value;
            var name = KeyMap.FirstOrDefault(x => x.Value == key).Key;
            return (op == 2 || op == 9 ? "Нажать  ·  " : "Отпустить  ·  ") + (name == Keys.None ? "HID " + value : name.ToString());
        }
    }
    internal static List<Step> ParseMacro(byte[] bytes)
    {
        var items = new List<Step>();
        int pos = 0;
        while (pos < bytes.Length)
        {
            int op = bytes[pos++], v = 0;
            if (!new[] { 1, 2, 3, 9, 10, 16, 32, 33, 34, 35 }.Contains(op))
                throw new InvalidDataException("Для этого формата макроса нужна Aurora.");
            int length = op < 32 ? 1 : op - 31;
            if (pos + length > bytes.Length)
                throw new InvalidDataException("Неполный макрос.");
            for (int j = 0; j < length; j++)
                v = checked(v * 256 + bytes[pos++]);
            if ((op == 9 || op == 10) && v == 0)
                throw new InvalidDataException("Неизвестный модификатор.");
            items.Add(new Step(op, v));
        }
        return items;
    }
    internal static byte[] Pack(IEnumerable<Step> entries)
    {
        var result = new List<byte>();
        var down = new HashSet<int>();
        int mouseMask = 0;
        foreach (var entry in entries)
        {
            int v = entry.value, op = entry.op;
            if (op == 1)
                mouseMask = v;
            if (op == 2 || op == 9)
            {
                if (!down.Add(v + (op == 9 ? 256 : 0)))
                    throw new InvalidDataException("Есть повторное нажатие без отпускания.");
            }
            if (op == 3 || op == 10)
            {
                if (!down.Remove(v + (op == 10 ? 256 : 0)))
                    throw new InvalidDataException("Есть отпускание без нажатия.");
            }
            if (op >= 32)
                op = v <= 255 ? 32 : v <= 65535 ? 33 : v <= 16777215 ? 34 : 35;
            result.Add((byte)op);
            if (op >= 33)
                for (int j = op - 32; j >= 1; j--)
                    result.Add((byte)(v >> (j * 8)));
            result.Add((byte)v);
        }
        if (mouseMask != 0 || down.Count != 0)
            throw new InvalidDataException("Отпустите все клавиши и кнопки в конце макроса.");
        if (result.Count > 4096)
            throw new InvalidDataException("Макрос слишком длинный.");
        return result.ToArray();
    }
    ComboBox slots, delayMode, insert;
    Stepper interval;
    ListBox events;
    Button record, write, erase, undo;
    sealed class CaptureField : Panel
    {
        internal CaptureField()
        {
            SetStyle(ControlStyles.Selectable, true);
            TabStop = true;
        }
        protected override bool IsInputKey(Keys keyData)
        {
            return true;
        }
        protected override bool IsInputChar(char value)
        {
            return true;
        }
    }
    Panel capture;
    int slot, mouseBits;
    bool recording, macroDirty;
    byte[] initial;
    HashSet<Keys> pressed = new HashSet<Keys>();
    Stopwatch since = new Stopwatch();
    void BuildMacros(Panel p)
    {
        slots = Box(p, 18, 65, 161, Enumerable.Range(1, 30).Select(n => "Макрос " + n).ToArray());
        Btn(p, "Загрузить", 191, 62, 123, ReadSlot);
        Btn(p, "Новый макрос", 18, 105, 143, NewSlot);
        erase = Btn(p, "Удалить", 172, 105, 142, EraseSlot);
        events = At(p, new ListBox { IntegralHeight = false, BorderStyle = BorderStyle.None, ForeColor = Ink, Font = Face(13.5f), BackColor = Field }, 26, 156, 280, 125);
        events.Visible = false;
        p.Paint += delegate (object sender, PaintEventArgs e)
        {
            if (events.Items.Count != 0)
                return;
            var g = e.Graphics;
            var save = g.Save();
            g.ScaleTransform(p.Width / 332f, p.Width / 332f);
            g.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
            g.TextRenderingHint = System.Drawing.Text.TextRenderingHint.AntiAliasGridFit;
            Round(g, Tile, 146, 169, 40, 33, 10, Line);
            for (int j = 0; j < 2; j++)
            for (int x = 0; x < 5; x++)
                Round(g, Teal, 153 + x * 5.7f, 177 + j * 5.6f, 4, 4, 1);
            Stroke(g, Teal, 2, 160, 192, 172, 192);
            Art.Label(g, "Нет событий", 166, 222, 15, Ink, true, true);
            Art.Label(g, "Запишите или вставьте действие", 166, 248, 13, Muted, false, true);
            g.Restore(save);
        };
        insert = Box(p, 18, 301, 174, "Пауза", "Левая кнопка", "Правая кнопка", "Колесо", "Назад", "Вперёд", "Прокрутка вверх", "Прокрутка вниз");
        foreach (var k in KeyMap.Keys)
            insert.Items.Add(k.ToString());
        Btn(p, "Вставить", 200, 299, 84, Insert);
        Btn(p, "×", 286, 299, 28, RemoveStep);
        delayMode = Box(p, 18, 343, 186, "Реальные задержки", "Фиксированная, мс", "Без задержек");
        interval = Num(p, 214, 343, 100, 1, 65535);
        interval.Value = 50;
        record = Btn(p, "● Запись", 18, 385, 92, ToggleRecord);
        undo = Btn(p, "Отмена", 117, 385, 84, CancelChanges);
        write = Btn(p, "Сохранить", 208, 385, 106, SaveSlot, true);
        capture = At(p, new CaptureField { BackColor = Field, TabStop = true, Font = Face(13) }, 18, 429, 296, 62);
        capture.Resize += delegate
        {
            Clip(capture, (int)(capture.Height * .14f));
        };
        Clip(capture, 9);
        capture.Paint += delegate (object sender, PaintEventArgs e)
        {
            string msg = recording ? "Идёт запись. Нажимайте клавиши или кнопки на этом поле. F12 — стоп." : slot == 0 ? "Загрузите макрос из памяти мыши или создайте новый." : "Слот " + slot + "   ·   " + events.Items.Count + " событий" + (macroDirty ? "   ·   Изменён" : "") + "\nДля назначения откройте список кнопки.";
            TextRenderer.DrawText(e.Graphics, msg, capture.Font, Rectangle.Inflate(capture.ClientRectangle, -8, -3), recording ? Danger : Muted, TextFormatFlags.WordBreak | TextFormatFlags.VerticalCenter);
        };
        capture.PreviewKeyDown += delegate (object s, PreviewKeyDownEventArgs e)
        {
            if (recording)
                e.IsInputKey = true;
        };
        capture.KeyDown += delegate (object s, KeyEventArgs e)
        {
            if (!recording)
                return;
            e.Handled = true;
            e.SuppressKeyPress = false;
            if (e.KeyCode == Keys.F12)
            {
                StopRecording();
                return;
            }
            if (KeyMap.ContainsKey(e.KeyCode) && pressed.Add(e.KeyCode))
                AddKey(e.KeyCode, true);
        };
        capture.KeyUp += delegate (object s, KeyEventArgs e)
        {
            if (recording && pressed.Remove(e.KeyCode))
                AddKey(e.KeyCode, false);
        };
        capture.MouseDown += delegate (object s, MouseEventArgs e)
        {
            CaptureButton(e.Button, true);
        };
        capture.MouseUp += delegate (object s, MouseEventArgs e)
        {
            CaptureButton(e.Button, false);
        };
        capture.MouseWheel += delegate (object s, MouseEventArgs e)
        {
            if (recording)
                RecordStep(16, e.Delta > 0 ? 1 : 255);
        };
        capture.LostFocus += delegate
        {
            if (recording && !record.ClientRectangle.Contains(record.PointToClient(Cursor.Position)))
                StopRecording();
        };
        Deactivate += delegate
        {
            if (recording)
                StopRecording();
        };
        ClearMacro();
    }
    bool CanReplace()
    {
        return !macroDirty || Confirm("Отменить правки текущего макроса?");
    }
    void ClearMacro()
    {
        slot = 0;
        initial = null;
        slots.Enabled = true;
        events.Items.Clear();
        Dirty(false);
    }
    void Dirty(bool dirty)
    {
        macroDirty = dirty;
        events.Visible = events.Items.Count > 0;
        events.Parent.Invalidate();
        write.Enabled = dirty;
        undo.Enabled = slot != 0;
        erase.Enabled = slot != 0 && initial.Length > 0;
        record.Enabled = slot != 0;
        slots.Enabled = !dirty;
        capture.Invalidate();
    }
    void UseSlot(int n, byte[] bytes)
    {
        var parsed = ParseMacro(bytes);
        slot = n;
        initial = bytes;
        slots.SelectedIndex = n - 1;
        events.Items.Clear();
        foreach (var item in parsed)
            events.Items.Add(item);
        Dirty(false);
        Status(bytes.Length == 0 ? "Пустой слот " + n + ". Запишите или вставьте события." : "Макрос " + n + " загружен из памяти мыши.");
    }
    void ReadSlot()
    {
        if (!CanReplace())
            return;
        int n = slots.SelectedIndex + 1;
        Run("Читаю макрос…", m => m.Macro(n), b => UseSlot(n, b));
    }
    void NewSlot()
    {
        if (!CanReplace())
            return;
        int n = slots.SelectedIndex + 1;
        Run("Ищу свободный слот…", m =>
        {
            for (int i = 0; i < 30; i++)
            {
                int j = (n - 1 + i) % 30 + 1;
                if (m.MacroSize(j) == 0)
                    return j;
            }
            throw new IOException("Все слоты заняты.");
        }, j => UseSlot(j, new byte[0]));
    }
    void EraseSlot()
    {
        if (slot == 0 || slots.SelectedIndex != slot - 1)
        {
            Status("Загрузите выбранный макрос.", true);
            return;
        }
        if (!Confirm("Удалить макрос " + slot + " из памяти мыши? Это затронет все профили, которые его используют."))
            return;
        int n = slot;
        Run("Удаляю макрос…", m => { m.StoreMacro(n, initial, new byte[0]); return n; }, j => UseSlot(j, new byte[0]));
    }
    void SaveSlot()
    {
        if (slot == 0 || recording)
            return;
        try
        {
            var b = Pack(events.Items.Cast<Step>());
            if (b.Length == 0)
            {
                Status("Список пуст. Для удаления используйте «Удалить».", true);
                return;
            }
            if (!Confirm("Записать макрос " + slot + " в память мыши? Слот общий для всех профилей."))
                return;
            int n = slot;
            Run("Сохраняю макрос и проверяю запись…", m => { m.StoreMacro(n, initial, b); return n; }, j => UseSlot(j, b));
        }
        catch (Exception e) { Status(e.Message, true); }
    }
    void CancelChanges()
    {
        if (slot != 0)
            UseSlot(slot, initial);
    }
    void RemoveStep()
    {
        if (events.SelectedIndex >= 0)
        {
            int i = events.SelectedIndex;
            events.Items.RemoveAt(i);
            events.SelectedIndex = Math.Min(i, events.Items.Count - 1);
            Dirty(true);
        }
    }
    static Step KeyStep(Keys key, bool down)
    {
        int code = KeyMap[key];
        return code >= 224 ? new Step(down ? 9 : 10, 1 << (code - 224)) : new Step(down ? 2 : 3, code);
    }
    void Insert()
    {
        if (slot == 0 || slots.SelectedIndex + 1 != slot)
        {
            Status("Загрузите слот или нажмите «Новый макрос».", true);
            return;
        }
        int at = events.SelectedIndex < 0 ? events.Items.Count : events.SelectedIndex + 1;
        int sel = insert.SelectedIndex;
        if (sel == 0)
            events.Items.Insert(at++, new Step(32, (int)interval.Value));
        else if (sel < 6)
        {
            events.Items.Insert(at++, new Step(1, 1 << (sel - 1)));
            events.Items.Insert(at++, new Step(1, 0));
        }
        else if (sel < 8)
            events.Items.Insert(at++, new Step(16, sel == 6 ? 1 : 255));
        else
        {
            Keys key = (Keys)Enum.Parse(typeof(Keys), insert.Text);
            events.Items.Insert(at++, KeyStep(key, true));
            events.Items.Insert(at++, KeyStep(key, false));
        }
        events.SelectedIndex = at - 1;
        Dirty(true);
    }
    void ToggleRecord()
    {
        if (recording)
        {
            StopRecording();
            return;
        }
        if (slot == 0 || slots.SelectedIndex + 1 != slot)
        {
            Status("Сначала загрузите слот.", true);
            return;
        }
        pressed.Clear();
        since.Reset();
        mouseBits = 0;
        recording = true;
        record.Text = "■ Стоп";
        capture.BackColor = DangerFill;
        capture.Focus();
        capture.Invalidate();
        Status("Запись только внутри выделенного поля. F12 завершает запись.");
    }
    void StopRecording()
    {
        if (!recording)
            return;
        foreach (var key in pressed.ToArray())
            AddKey(key, false);
        pressed.Clear();
        if (mouseBits != 0)
            RecordStep(1, 0);
        mouseBits = 0;
        recording = false;
        record.Text = "● Запись";
        capture.BackColor = Field;
        capture.Invalidate();
        Status("Запись остановлена. Проверьте события перед сохранением.");
    }
    void AddKey(Keys k, bool down)
    {
        var item = KeyStep(k, down);
        RecordStep(item.op, item.value);
    }
    void CaptureButton(MouseButtons b, bool down)
    {
        if (!recording)
            return;
        int bit = b == MouseButtons.Left ? 1 : b == MouseButtons.Right ? 2 : b == MouseButtons.Middle ? 4 : b == MouseButtons.XButton1 ? 8 : 16;
        mouseBits = down ? mouseBits | bit : mouseBits & ~bit;
        RecordStep(1, mouseBits);
    }
    void RecordStep(int op, int v)
    {
        int delay = delayMode.SelectedIndex == 0 ? (int)Math.Min(since.ElapsedMilliseconds, 65535) : delayMode.SelectedIndex == 1 ? (int)interval.Value : 0;
        if (since.IsRunning && delay > 0)
            events.Items.Add(new Step(32, delay));
        events.Items.Add(new Step(op, v));
        events.SelectedIndex = events.Items.Count - 1;
        since.Restart();
        Dirty(true);
    }
}
