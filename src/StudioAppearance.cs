using System;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Windows.Forms;

internal sealed partial class Studio
{
    bool statusError;
    [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr window, int attribute, ref int value, int size);

    // Repaint in place: switching themes must never reload a mouse profile or a macro.
    static void PaintControls(Control root)
    {
        foreach (Control c in root.Controls)
        {
            if (c is Label)
            {
                c.ForeColor = c.Font.Name.Contains("Semibold") ? Ink : Muted;
                c.BackColor = (c.Tag as string) == "note" ? Field : root.BackColor;
            }
            else if (c is Picker || c is ListBox || c is TextBox)
            {
                c.ForeColor = Ink;
                c.BackColor = Field;
            }
            else if (c is Stepper)
            {
                c.BackColor = Field;
            }
            else if (c is Sheet)
            {
                c.BackColor = Tile;
            }
            else if (c is Panel)
            {
                c.BackColor = root.BackColor;
            }
            if (c.HasChildren)
                PaintControls(c);
        }
    }
    void Restyle()
    {
        if (IsDisposed)
            return;
        BackColor = Paper;
        PaintControls(this);
        state.ForeColor = statusError ? Danger : Teal;
        capture.BackColor = recording ? DangerFill : Field;
        Invalidate(true);
    }
    static void PrepareDialog(Form dialog)
    {
        Action paint = delegate
        {
            if (dialog.IsDisposed)
                return;
            dialog.BackColor = Tile;
            PaintControls(dialog);
            if (dialog.IsHandleCreated)
            {
                int dark = AppTheme.Dark ? 1 : 0;
                if (DwmSetWindowAttribute(dialog.Handle, 20, ref dark, 4) != 0)
                    DwmSetWindowAttribute(dialog.Handle, 19, ref dark, 4);
            }
            dialog.Invalidate(true);
        };
        dialog.HandleCreated += delegate
        {
            paint();
        };
        AppTheme.Changed += paint;
        dialog.Disposed += delegate
        {
            AppTheme.Changed -= paint;
        };
        paint();
    }
}
