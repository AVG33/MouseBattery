using System;
using System.Linq;
using System.Drawing;
using System.Windows.Forms;

internal sealed partial class Studio
{
    static string Description(byte[] code)
    {
        if (code.Length >= 3 && code[0] >= 16 && code[0] <= 18)
            return "Макрос " + code[2] + (code[0] == 17 ? " · удержание" : code[0] == 18 ? " · цикл" : code.Length > 3 ? " × " + code[3] : "");
        if (code.Length == 6 && code[0] == 7 && code[1] == 3)
            return "Удерживать " + (256 * code[2] + code[3]) + " DPI";
        if (code.Length == 6 && code[0] == 2)
            return code[3] + " щелчка · " + (256 * code[4] + code[5]) + " мс";
        if (code.Length == 3 && code[0] == 4)
        {
            string s = "";
            for (int i = 0; i < 8; i++)
                if ((code[1] & (1 << i)) != 0)
                    s += new[] { "Ctrl", "Shift", "Alt", "Win", "RCtrl", "RShift", "RAlt", "RWin" }[i] + "+";
            return s + KeyMap.FirstOrDefault(k => k.Value == code[2]).Key;
        }
        return "Текущее назначение";
    }
    void Customize(int i)
    {
        using (var dialog = new Form
        {
            Text = "Дополнительные действия",
            StartPosition = FormStartPosition.CenterParent,
            MinimizeBox = false,
            MaximizeBox = false,
            FormBorderStyle = FormBorderStyle.FixedDialog
        })
        {
            var root = At(dialog, new Panel { BackColor = Tile }, 0, 0, 410, 304);
            Txt(root, "Действие кнопки", 22, 13, 340, 35, 18, true);
            var mode = Box(root, 22, 56, 366, "Сочетание клавиш", "Макрос", "Удержание DPI", "Серия левых щелчков");
            Panel[] panels = Enumerable.Range(0, 4).Select(n => At(root, new Panel(), 22, 97, 366, 140)).ToArray();
            var codes = KeyMap.Where(k => k.Value < 224).ToArray();
            var key = Box(panels[0], 0, 6, 365, codes.Select(x => x.Key.ToString()).ToArray());
            var modifiers = new[] { "Ctrl", "Shift", "Alt", "Win" }.Select((text, j) => Check(panels[0], text, j * 91, 52, 88)).ToArray();
            var slotBox = Box(panels[1], 0, 6, 364, Enumerable.Range(1, 30).Select(n => "Макрос " + n).ToArray());
            var play = Box(panels[1], 0, 48, 364, "Повторить указанное число раз", "Пока кнопка нажата", "До повторного нажатия");
            Txt(panels[1], "Повторы", 0, 91, 130);
            var times = Num(panels[1], 174, 90, 188, 1, 252);
            play.SelectedIndexChanged += delegate
            {
                times.Enabled = play.SelectedIndex == 0;
            };
            Txt(panels[2], "DPI при удержании", 0, 10, 180);
            var dpi = Num(panels[2], 185, 9, 175, 100, 30000, 50);
            dpi.Value = 800;
            Txt(panels[3], "Число щелчков", 0, 10, 180);
            var clicks = Num(panels[3], 185, 9, 175, 2, 100);
            Txt(panels[3], "Интервал, мс", 0, 54, 180);
            var gap = Num(panels[3], 185, 53, 175, 1, 65535);
            gap.Value = 100;
            Action display = delegate
            {
                for (int j = 0; j < 4; j++)
                    panels[j].Visible = j == mode.SelectedIndex;
            };
            mode.SelectedIndexChanged += delegate
            {
                display();
            };
            var current = ((Assignment)buttons[i].SelectedItem).Bytes;
            if (current[0] >= 16 && current[0] <= 18 && current.Length >= 3 && current[2] > 0 && current[2] <= 30)
            {
                mode.SelectedIndex = 1;
                slotBox.SelectedIndex = current[2] - 1;
                play.SelectedIndex = current[0] - 16;
                if (current.Length == 4 && current[3] > 0 && current[3] <= 252)
                    times.Value = current[3];
            }
            else if (current[0] == 4 && current.Length == 3)
            {
                int pos = Array.FindIndex(codes, x => x.Value == current[2]);
                if (pos >= 0)
                    key.SelectedIndex = pos;
                for (int j = 0; j < 4; j++)
                    modifiers[j].Checked = (current[1] & (1 << j)) != 0;
            }
            display();
            var cancel = Btn(root, "Отмена", 120, 248, 112, dialog.Close);
            dialog.CancelButton = cancel;
            Btn(root, "Выбрать", 242, 248, 144, delegate
            {
                byte[] result;
                if (mode.SelectedIndex == 0)
                {
                    int flags = 0;
                    for (int j = 0; j < 4; j++)
                        if (modifiers[j].Checked)
                            flags |= 1 << j;
                    result = new byte[] { 4, (byte)flags, codes[key.SelectedIndex].Value };
                }
                else if (mode.SelectedIndex == 1)
                {
                    byte n = (byte)(slotBox.SelectedIndex + 1);
                    result = play.SelectedIndex == 0 ? new byte[] { 16, 0, n, (byte)times.Value } : new byte[] { (byte)(16 + play.SelectedIndex), 0, n };
                }
                else if (mode.SelectedIndex == 2)
                {
                    int n = (int)dpi.Value;
                    result = new byte[] { 7, 3, (byte)(n >> 8), (byte)n, (byte)(n >> 8), (byte)n };
                }
                else
                {
                    int n = (int)gap.Value;
                    result = new byte[] { 2, 1, 1, (byte)clicks.Value, (byte)(n >> 8), (byte)n };
                }
                var item = new Assignment(Description(result), result);
                buttons[i].Items.Add(item);
                buttons[i].SelectedItem = item;
                dialog.Close();
            }, true);
            float scale;
            using (var g = Graphics.FromHwnd(IntPtr.Zero))
                scale = Math.Min(1.7f, g.DpiX / 96f);
            ResizeUi(root, scale);
            PrepareDialog(dialog);
            dialog.ClientSize = root.Size;
            dialog.ShowDialog(this);
        }
    }
}
