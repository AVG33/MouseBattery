using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Windows.Forms;
using System.Runtime.InteropServices;

internal sealed partial class Studio
{
    static Color Field {get{return AppTheme.Field;}}
    static Color Hover {get{return AppTheme.Dark?Color.FromArgb(52,73,94):Color.FromArgb(231,241,247);}}
    static Color Aqua {get{return AppTheme.Tint;}}
    static Color Faint {get{return AppTheme.Dark?Color.FromArgb(136,155,181):Color.FromArgb(147,161,182);}}
    static Color Danger {get{return AppTheme.Red;}}
    static Color DangerFill {get{return AppTheme.Dark?Color.FromArgb(80,43,51):Color.MistyRose;}}
    static Color Tile {get{return AppTheme.Card;}}
    static void Round(Graphics g, Color fill, float x, float y, float w, float h, float r, Color? stroke = null)
    {
        if (w <= 1 || h <= 1)
            return;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        using (var path = Art.Box(x + .5f, y + .5f, w - 1, h - 1, Math.Min(r, Math.Min(w - 1, h - 1) / 2)))
        using (var brush = new SolidBrush(fill))
        {
            g.FillPath(brush, path);
            if (stroke.HasValue)
            using (var pen = new Pen(stroke.Value))
                g.DrawPath(pen, path);
        }
    }
    static void Caption(Graphics g, string s, Font font, Color c, int x, int y, int w, int h, bool center = false)
    {
        TextRenderer.DrawText(g, s, font, new Rectangle(x, y, w, h), c, TextFormatFlags.NoPadding | TextFormatFlags.VerticalCenter |
            TextFormatFlags.EndEllipsis | TextFormatFlags.NoPrefix | TextFormatFlags.SingleLine | (center ? TextFormatFlags.HorizontalCenter : TextFormatFlags.Left));
    }
    static void Stroke(Graphics g, Color c, float width, params float[] pts)
    {
        using (var pen = new Pen(c, width) { StartCap = LineCap.Round, EndCap = LineCap.Round, LineJoin = LineJoin.Round })
        {
            var points = new PointF[pts.Length / 2];
            for (int i = 0; i < points.Length; i++)
                points[i] = new PointF(pts[i * 2], pts[2 * i + 1]);
            g.DrawLines(pen, points);
        }
    }
    static void Clip(Control c, int radius)
    {
        if (c.Width <= 2 || c.Height <= 2)
            return;
        using (var path = Art.Box(0, 0, c.Width, c.Height, Math.Min(radius, Math.Min(c.Width, c.Height) / 2f)))
        {
            var old = c.Region;
            c.Region = new Region(path);
            if (old != null)
                old.Dispose();
        }
    }
    sealed class CanvasPanel : Panel
    {
        internal CanvasPanel()
        {
            DoubleBuffered = true;
            ResizeRedraw = true;
        }
    }
    sealed class Sheet : Panel
    {
        internal int Kind;
        internal Sheet()
        {
            DoubleBuffered = true;
            ResizeRedraw = true;
            BackColor = Tile;
        }
        protected override void OnPaint(PaintEventArgs e)
        {
            var g = e.Graphics;
            float z = Width / 332f;
            g.Clear(Paper);
            Round(g, Tile, 0, 0, Width, Height, 16 * z, Line);
            var save = g.Save();
            g.ScaleTransform(z, z);
            Round(g, Aqua, 18, 14, 32, 32, 10);
            g.TranslateTransform(34, 30);
            using (var pen = new Pen(Teal, 1.6f))
            {
                if (Kind == 0)
                {
                    g.DrawEllipse(pen, -7, -7, 14, 14);
                    g.DrawEllipse(pen, -2, -2, 4, 4);
                    for (int i = 0; i < 4; i++)
                    {
                        Stroke(g, Teal, 1.6f, 0, -9, 0, -5);
                        g.RotateTransform(90);
                    }
                }
                else if (Kind == 1)
                {
                    using (var path = Art.Box(-6.5f, -9, 13, 18, 6.4f))
                        g.DrawPath(pen, path);
                    Stroke(g, Teal, 1.6f, 0, -9, 0, -1);
                    Stroke(g, Teal, 1.6f, -6, -1, 6, -1);
                }
                else
                {
                    Stroke(g, Teal, 1.8f, -9, 0, -6, 0, -3, -7, 1, 7, 5, -4, 7, 0, 10, 0);
                }
            }
            g.Restore(save);
            if (Kind == 1)
            {
                Round(g, Field, 17 * z, 362 * z, 298 * z, 129 * z, 11 * z);
            }
            if (Kind == 2)
            {
                Round(g, Field, 18 * z, 148 * z, 296 * z, 141 * z, 10 * z, Line);
            }
            base.OnPaint(e);
        }
    }
    sealed class ActionButton : Button
    {
        internal bool Primary, Plain, Swatch;
        internal string Symbol;
        bool hot, down;
        internal ActionButton()
        {
            FlatStyle = FlatStyle.Flat;
            DoubleBuffered = true;
            ResizeRedraw = true;
            UseVisualStyleBackColor = false;
        }
        protected override void OnMouseEnter(EventArgs e)
        {
            hot = true;
            Invalidate();
            base.OnMouseEnter(e);
        }
        protected override void OnMouseLeave(EventArgs e)
        {
            hot = down = false;
            Invalidate();
            base.OnMouseLeave(e);
        }
        protected override void OnMouseDown(MouseEventArgs e)
        {
            down = true;
            Invalidate();
            base.OnMouseDown(e);
        }
        protected override void OnMouseUp(MouseEventArgs e)
        {
            down = false;
            Invalidate();
            base.OnMouseUp(e);
        }
        protected override void OnPaint(PaintEventArgs e)
        {
            var g = e.Graphics;
            float z = Font.Size / 13f;
            int w = Width, h = Height;
            var bg = Parent == null ? Paper : Parent.BackColor;
            g.Clear(bg);
            bool danger = Text == "Удалить" || Symbol == "close" && Plain;
            bool rec = Text.StartsWith("●") || Text.StartsWith("■");
            var fill = Primary ? (Enabled ? (hot ? (AppTheme.Dark?Color.FromArgb(121,237,239):Color.FromArgb(0,102,120)) : Teal) : (AppTheme.Dark?Line:Color.FromArgb(209,224,232))) :
                Plain ? bg : Field;
            if (!Primary && hot && Enabled)
                fill = danger ? DangerFill : Hover;
            if (down)
                fill = Primary ? (AppTheme.Dark?Color.FromArgb(68,184,199):Color.FromArgb(0,84,108)) : Aqua;
            if (Swatch)
                fill = BackColor;
            var ink = Primary ? (Enabled ? AppTheme.OnAccent : Muted) : !Enabled ? Faint : danger && (hot || !Plain) ? Danger : Plain ? Muted : Teal;
            if (!Plain && bg == Paper && !Primary && !hot)
                fill = Tile;
            Round(g, fill, 0, 0, w, h, 8 * z, Focused && ShowFocusCues ? Teal : Swatch || (!Plain && bg == Paper && !Primary) ? (Color?)Line : null);
            if (Symbol != null)
            {
                var save = g.Save();
                g.TranslateTransform(w / 2f, h / 2f);
                g.ScaleTransform(z, z);
                g.SmoothingMode = SmoothingMode.AntiAlias;
                if (Symbol == "close")
                {
                    Stroke(g, ink, 1.8f, -5, -5, 5, 5);
                    Stroke(g, ink, 1.8f, -5, 5, 5, -5);
                }
                if(Symbol=="theme")AppTheme.Symbol(g,0,0,ink);
                if (Symbol == "min")
                    Stroke(g, ink, 1.8f, -5, 0, 5, 0);
                if (Symbol == "more")
                for (int j = -1; j < 2; j++)
                    Art.Dot(g, ink, 5 * j, 0, 1.45f);
                if (Symbol == "minus" || Symbol == "plus")
                {
                    Stroke(g, ink, 1.7f, -4, 0, 4, 0);
                    if (Symbol == "plus")
                        Stroke(g, ink, 1.7f, 0, -4, 0, 4);
                }
                g.Restore(save);
                return;
            }
            if (rec)
            {
                int offset = (int)(13 * z);
                Art.Dot(g, Enabled ? Danger : Faint, 14 * z, h / 2f, 4 * z);
                Caption(g, Text.Substring(2), Font, ink, offset, 0, w - offset, h, true);
            }
            else
                Caption(g, Text, Font, ink, 0, 0, w, h, true);
        }
    }
    sealed class Toggle : CheckBox
    {
        internal Toggle()
        {
            AutoSize = false;
            Cursor = Cursors.Hand;
            DoubleBuffered = true;
            SetStyle(ControlStyles.UserPaint, true);
        }
        protected override void OnPaint(PaintEventArgs e)
        {
            var g = e.Graphics;
            g.Clear(Parent.BackColor);
            float z = Font.Size / 13f, y = Height / 2f;
            Round(g, Checked ? Teal : Enabled ? AppTheme.ToggleOff : Line, 1, y - 8.5f * z, 31 * z, 17 * z, 9 * z);
            Art.Dot(g, Checked?AppTheme.OnAccent:Color.White, (Checked ? 23 : 9) * z + 1, y, 5.9f * z);
            Caption(g, Text, Font, Enabled || Checked ? Ink : Faint, (int)(39 * z), 0, Width - (int)(39 * z), Height);
            if (Focused && ShowFocusCues)
                ControlPaint.DrawFocusRectangle(g, Rectangle.Inflate(ClientRectangle, -1, -1));
        }
    }
    sealed class Picker : ComboBox
    {
        internal Picker()
        {
            DrawMode = DrawMode.OwnerDrawFixed;
            DropDownStyle = ComboBoxStyle.DropDownList;
            FlatStyle = FlatStyle.Flat;
            IntegralHeight = false;
            Cursor = Cursors.Hand;
            SetStyle(ControlStyles.UserPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
        }
        protected override void OnFontChanged(EventArgs e)
        {
            base.OnFontChanged(e);
            ItemHeight = (int)Math.Round(Font.Size * 1.72);
        }
        protected override void OnDrawItem(DrawItemEventArgs e)
        {
            if (e.Index < 0 || e.Index >= Items.Count)
                return;
            bool selected = (e.State & DrawItemState.Selected) != 0;
            using (var b = new SolidBrush(selected ? Aqua : Tile))
                e.Graphics.FillRectangle(b, e.Bounds);
            Caption(e.Graphics, GetItemText(Items[e.Index]), Font, selected ? Teal : Ink, e.Bounds.Left + 8, e.Bounds.Top, e.Bounds.Width - 11, e.Bounds.Height);
        }
        protected override void OnSelectedIndexChanged(EventArgs e)
        {
            base.OnSelectedIndexChanged(e);
            Invalidate();
        }
        protected override void OnDropDownClosed(EventArgs e)
        {
            base.OnDropDownClosed(e);
            Invalidate();
        }
        protected override void OnGotFocus(EventArgs e)
        {
            base.OnGotFocus(e);
            Invalidate();
        }
        protected override void OnLostFocus(EventArgs e)
        {
            base.OnLostFocus(e);
            Invalidate();
        }
        protected override void OnPaint(PaintEventArgs e)
        {
            float z = Font.Size / 13.5f;
            var g = e.Graphics;
            var bg = Parent.BackColor;
            g.Clear(bg);
            Round(g, bg == Paper ? Tile : Field, 0, 0, Width, Height, 8 * z, Focused ? Teal : bg == Paper ? (Color?)Line : null);
            Caption(g, SelectedIndex < 0 ? "" : GetItemText(SelectedItem), Font, Enabled ? Ink : Faint, (int)(10 * z), 0, Width - (int)(34 * z), Height);
            float x = Width - 14 * z, y = Height / 2f;
            Stroke(g, Enabled ? Muted : Faint, 1.55f * z, x - 3.6f * z, y - 1.6f * z, x, y + 1.9f * z, x + 3.6f * z, y - 1.6f * z);
        }
    }
    sealed class Stepper : UserControl
    {
        readonly TextBox entry;
        int value;
        readonly int min, max, step;
        internal event EventHandler ValueChanged;
        internal decimal Value
        {
            get
            {
                return value;
            }
            set
            {
                int v = Math.Max(min, Math.Min(max, (int)value));
                bool change = v != this.value;
                this.value = v;
                entry.Text = v.ToString();
                if (change && ValueChanged != null)
                    ValueChanged(this, EventArgs.Empty);
            }
        }
        internal Stepper(int low, int high, int amount)
        {
            min = low;
            max = high;
            step = amount;
            DoubleBuffered = true;
            ResizeRedraw = true;
            entry = new TextBox { TextAlign = HorizontalAlignment.Center, BorderStyle = BorderStyle.None, ForeColor = Ink, BackColor = Field, MaxLength = 7, TabStop = true };
            Controls.Add(entry);
            Value = min;
            entry.Enter += delegate
            {
                Invalidate();
                entry.SelectAll();
            };
            entry.Leave += delegate
            {
                Commit();
                Invalidate();
            };
            entry.KeyDown += delegate (object sender, KeyEventArgs e)
            {
                if (e.KeyCode == Keys.Enter || e.KeyCode == Keys.Up || e.KeyCode == Keys.Down)
                {
                    Commit();
                    if (e.KeyCode != Keys.Enter)
                        Value += e.KeyCode == Keys.Up ? step : -step;
                    entry.SelectAll();
                    e.SuppressKeyPress = true;
                }
            };
            Cursor = Cursors.Hand;
            entry.Cursor = Cursors.IBeam;
            TabStop = false;
        }
        void Commit()
        {
            int n;
            Value = Int32.TryParse(entry.Text, out n) ? n : value;
        }
        protected override void OnMouseDown(MouseEventArgs e)
        {
            base.OnMouseDown(e);
            if (e.Button != MouseButtons.Left)
                return;
            Commit();
            Value += e.X > Width / 2 ? step : -step;
        }
        protected override void OnLayout(LayoutEventArgs e)
        {
            base.OnLayout(e);
            if (entry == null)
                return;
            int edge = (int)Math.Min(Width * .205f, Font.Size * 1.65f);
            entry.SetBounds(edge, (Height - entry.PreferredHeight) / 2, Math.Max(12, Width - 2 * edge), entry.PreferredHeight);
        }
        protected override void OnPaint(PaintEventArgs e)
        {
            var g = e.Graphics;
            g.Clear(Parent.BackColor);
            float z = Font.Size / 13.5f, y = Height / 2f, x = entry.Left / 2f;
            Round(g, Field, 0, 0, Width, Height, 8 * z, ContainsFocus ? (Color?)Teal : null);
            var c = Enabled ? Teal : Faint;
            Stroke(g, c, 1.45f * z, x - 3.6f * z, y, x + 3.6f * z, y);
            Stroke(g, c, 1.45f * z, Width - x - 3.6f * z, y, Width - x + 3.6f * z, y);
            Stroke(g, c, 1.45f * z, Width - x, y - 3.6f * z, Width - x, y + 3.6f * z);
        }
    }
    sealed class SensitivityBar : Control
    {
        int current = 100;
        internal int Value
        {
            get
            {
                return current;
            }
            set
            {
                current = value;
                Invalidate();
            }
        }
        internal event EventHandler Scroll;
        internal SensitivityBar()
        {
            DoubleBuffered = true;
            ResizeRedraw = true;
            Cursor = Cursors.Hand;
            TabStop = true;
        }
        void Change(int x)
        {
            float k = Math.Max(0, Math.Min(1, (x - Height * .35f) / (Width - Height * .7f)));
            Value = (int)Math.Round((100 + 29900 * k) / 50) * 50;
            if (Scroll != null)
                Scroll(this, EventArgs.Empty);
        }
        protected override void OnMouseDown(MouseEventArgs e)
        {
            if (e.Button == MouseButtons.Left)
            {
                Focus();
                Capture = true;
                Change(e.X);
            }
        }
        protected override void OnMouseMove(MouseEventArgs e)
        {
            if (Capture && e.Button == MouseButtons.Left)
                Change(e.X);
        }
        protected override void OnMouseUp(MouseEventArgs e)
        {
            Capture = false;
        }
        protected override bool IsInputKey(Keys k)
        {
            return k == Keys.Left || k == Keys.Right || base.IsInputKey(k);
        }
        protected override void OnKeyDown(KeyEventArgs e)
        {
            if (e.KeyCode == Keys.Left || e.KeyCode == Keys.Right)
            {
                Value = Math.Max(100, Math.Min(30000, Value + (e.KeyCode == Keys.Left ? -50 : 50)));
                if (Scroll != null)
                    Scroll(this, EventArgs.Empty);
            }
        }
        protected override void OnPaint(PaintEventArgs e)
        {
            var g = e.Graphics;
            g.Clear(Parent.BackColor);
            float h = Height / 2f, x = h * .7f, pos = x + (Width - 2 * x) * (Value - 100) / 29900f;
            Round(g, Line, x, h - h * .19f, Width - 2 * x, h * .38f, h * .19f);
            Round(g, Teal, x, h - h * .19f, pos - x, h * .38f, h * .19f);
            Art.Dot(g, Teal, pos, h, h * .54f);
            Art.Dot(g, AppTheme.OnAccent, pos, h, h * .29f);
        }
    }
}
