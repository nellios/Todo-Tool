using System.ComponentModel;
using Drawing = System.Drawing;
using Forms = System.Windows.Forms;

namespace Todo;

internal sealed class TrayMenu : Forms.ContextMenuStrip
{
    private readonly Func<bool> useDark;
    private readonly Drawing.Font menuFont = new("Microsoft YaHei UI", 10f);
    private readonly MenuRenderer painter = new();
    private int layoutDpi;

    internal TrayMenu(Action show, Action hide, Action create, Action settings, Action quit, Func<bool>? dark = null)
    {
        useDark = dark ?? (() => Native.Dark);
        Font = menuFont;
        ShowImageMargin = false;
        ShowCheckMargin = false;
        AutoClose = true;
        DropShadowEnabled = true;
        Renderer = painter;
        Items.Add("显示全部", null, (_, _) => show());
        Items.Add("隐藏全部", null, (_, _) => hide());
        Items.Add(new Forms.ToolStripSeparator());
        Items.Add("新建卡片", null, (_, _) => create());
        Items.Add("卡片设置", null, (_, _) => settings());
        Items.Add(new Forms.ToolStripSeparator());
        Items.Add("退出", null, (_, _) => quit());
    }

    protected override void OnOpening(CancelEventArgs args)
    {
        ApplyAppearance();
        base.OnOpening(args);
    }

    protected override void OnOpened(EventArgs args)
    {
        if (layoutDpi != DeviceDpi) ApplyAppearance();
        Native.StyleMenu(Handle, painter.Dark);
        var work = Forms.Screen.FromRectangle(Bounds).WorkingArea;
        Location = new Drawing.Point(Math.Clamp(Left, work.Left, Math.Max(work.Left, work.Right - Width)),
            Math.Clamp(Top, work.Top, Math.Max(work.Top, work.Bottom - Height)));
        base.OnOpened(args);
    }

    private void ApplyAppearance()
    {
        painter.Dark = useDark();
        BackColor = painter.Background;
        ForeColor = painter.Ink;
        layoutDpi = DeviceDpi;
        int Scale(int value) => (int)Math.Round(value * DeviceDpi / 96d);
        Padding = new Forms.Padding(Scale(6));
        int width = Math.Max(Scale(172), Items.OfType<Forms.ToolStripMenuItem>()
            .Max(item => Forms.TextRenderer.MeasureText(item.Text, Font).Width) + Scale(32));
        MinimumSize = new Drawing.Size(width + Padding.Horizontal, 0);
        foreach (Forms.ToolStripItem item in Items)
        {
            item.AutoSize = false;
            item.Size = new Drawing.Size(width, item is Forms.ToolStripSeparator ? Scale(10) : Math.Max(Scale(34), Font.Height + Scale(12)));
            item.Margin = Forms.Padding.Empty;
            item.ForeColor = painter.Ink;
            item.Padding = new Forms.Padding(Scale(12), 0, Scale(12), 0);
        }
        PerformLayout();
        Invalidate();
    }

    protected override void Dispose(bool disposing)
    {
        base.Dispose(disposing);
        if (disposing) menuFont.Dispose();
    }

    private sealed class MenuRenderer : Forms.ToolStripProfessionalRenderer
    {
        internal bool Dark { get; set; }
        internal Drawing.Color Background => Drawing.ColorTranslator.FromHtml(Dark ? "#202B3C" : "#F7FAFF");
        internal Drawing.Color Ink => Drawing.ColorTranslator.FromHtml(Dark ? "#F0F5FF" : "#162847");
        private Drawing.Color Line => Drawing.ColorTranslator.FromHtml(Dark ? "#40506A" : "#D9E2F0");
        private Drawing.Color Hover => Drawing.ColorTranslator.FromHtml(Dark ? "#304463" : "#E4EDFC");
        private Drawing.Color Muted => Drawing.ColorTranslator.FromHtml(Dark ? "#8393AC" : "#8190A7");

        internal MenuRenderer() => RoundedEdges = false;

        protected override void OnRenderToolStripBackground(Forms.ToolStripRenderEventArgs args) => args.Graphics.Clear(Background);

        protected override void OnRenderToolStripBorder(Forms.ToolStripRenderEventArgs args)
        {
            var bounds = new Drawing.Rectangle(0, 0, args.ToolStrip.Width - 1, args.ToolStrip.Height - 1);
            using var outline = Rounded(bounds, 8 * args.ToolStrip.DeviceDpi / 96f);
            using var pen = new Drawing.Pen(Line);
            args.Graphics.SmoothingMode = Drawing.Drawing2D.SmoothingMode.AntiAlias;
            args.Graphics.DrawPath(pen, outline);
        }

        protected override void OnRenderMenuItemBackground(Forms.ToolStripItemRenderEventArgs args)
        {
            if (!args.Item.Selected || !args.Item.Enabled) return;
            var bounds = new Drawing.Rectangle(0, 1, args.Item.Width - 1, args.Item.Height - 2);
            using var shape = Rounded(bounds, 6 * (args.ToolStrip?.DeviceDpi ?? 96) / 96f);
            using var fill = new Drawing.SolidBrush(Hover);
            args.Graphics.SmoothingMode = Drawing.Drawing2D.SmoothingMode.AntiAlias;
            args.Graphics.FillPath(fill, shape);
        }

        protected override void OnRenderItemText(Forms.ToolStripItemTextRenderEventArgs args)
        {
            args.TextColor = args.Item.Enabled ? Ink : Muted;
            base.OnRenderItemText(args);
        }

        protected override void OnRenderSeparator(Forms.ToolStripSeparatorRenderEventArgs args)
        {
            using var pen = new Drawing.Pen(Line);
            int inset = (int)Math.Round(8 * (args.ToolStrip?.DeviceDpi ?? 96) / 96d);
            args.Graphics.DrawLine(pen, inset, args.Item.Height / 2, args.Item.Width - inset, args.Item.Height / 2);
        }

        private static Drawing.Drawing2D.GraphicsPath Rounded(Drawing.Rectangle bounds, float radius)
        {
            var path = new Drawing.Drawing2D.GraphicsPath();
            float diameter = Math.Min(radius * 2, Math.Min(bounds.Width, bounds.Height));
            path.AddArc(bounds.Left, bounds.Top, diameter, diameter, 180, 90);
            path.AddArc(bounds.Right - diameter, bounds.Top, diameter, diameter, 270, 90);
            path.AddArc(bounds.Right - diameter, bounds.Bottom - diameter, diameter, diameter, 0, 90);
            path.AddArc(bounds.Left, bounds.Bottom - diameter, diameter, diameter, 90, 90);
            path.CloseFigure();
            return path;
        }
    }
}
