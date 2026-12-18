using System.Drawing;
using System.Drawing.Imaging;
using System.Drawing.Drawing2D;
using System.IO;
class MakeIcon
{
    static void Main()
    {
        using (var w = new BinaryWriter(File.Create("src/mouse.ico")))
        {
            w.Write((ushort)0);
            w.Write((ushort)1);
            w.Write((ushort)1);
            using (var b = new Bitmap(256, 256))
            using (var g = Graphics.FromImage(b))
            using (var m = new MemoryStream())
            {
                g.SmoothingMode = SmoothingMode.AntiAlias;
                using (var p = Art.Box(0, 0, 256, 256, 56))
                using (var bg = new LinearGradientBrush(new Point(0, 0), new Point(0, 256), Color.FromArgb(15, 185, 194), Color.FromArgb(0, 66, 92)))
                    g.FillPath(bg, p);
                g.TranslateTransform(128, 124);
                g.ScaleTransform(1.8f, 1.8f);
                g.TranslateTransform(-282, -105);
                Art.MouseShape(g, true);
                b.Save(m, ImageFormat.Png);
                w.Write(0);
                w.Write((ushort)1);
                w.Write((ushort)32);
                w.Write((int)m.Length);
                w.Write(22);
                w.Write(m.ToArray());
            }
        }
    }
}
