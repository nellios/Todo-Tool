using System.ComponentModel;
using Drawing = System.Drawing;
using Forms = System.Windows.Forms;

namespace Todo;

internal sealed class TrayMenu : Forms.ContextMenuStrip
{
    private readonly Func<bool> useDark;
    private readonly Func<bool> useHighContrast;
    private readonly MenuRenderer painter = new();
    private readonly Forms.ToolStripSystemRenderer systemPainter = new();
    private bool highContrast;

    internal TrayMenu(Action show, Action hide, Action create, Action settings, Action quit,
        Func<bool>? dark = null, Func<bool>? contrast = null)
    {
        useDark = dark ?? (() => Native.Dark);
        useHighContrast = contrast ?? (() => Forms.SystemInformation.HighContrast);
        Items.Add(new MenuItem("显示全部", show));
        Items.Add(new MenuItem("隐藏全部", hide));
        Items.Add(new Forms.ToolStripSeparator());
        Items.Add(new MenuItem("新建卡片", create));
        Items.Add(new MenuItem("卡片设置", settings));
        Items.Add(new Forms.ToolStripSeparator());
        Items.Add(new MenuItem("退出", quit));
    }

    protected override Forms.Padding DefaultPadding
    {
        get
        {
            var padding = base.DefaultPadding;
            return highContrast ? padding : new(padding.Left, Scale(8), padding.Right, Scale(8));
        }
    }

    private int Scale(int value) => (int)Math.Round(value * DeviceDpi / 96d);

    protected override void OnOpening(CancelEventArgs args)
    {
        ApplyAppearance();
        base.OnOpening(args);
    }

    protected override void OnOpened(EventArgs args)
    {
        ApplyAppearance();
        ConstrainToWorkArea();
        base.OnOpened(args);
    }

    protected override void OnDpiChangedAfterParent(EventArgs args)
    {
        base.OnDpiChangedAfterParent(args);
        ApplyAppearance();
        if (Visible) ConstrainToWorkArea();
    }

    private void ConstrainToWorkArea()
    {
        var work = Forms.Screen.FromRectangle(Bounds).WorkingArea;
        Location = new Drawing.Point(Math.Clamp(Left, work.Left, Math.Max(work.Left, work.Right - Width)),
            Math.Clamp(Top, work.Top, Math.Max(work.Top, work.Bottom - Height)));
    }

    private void ApplyAppearance()
    {
        highContrast = useHighContrast();
        painter.Dark = useDark();
        SuspendLayout();
        Renderer = highContrast ? systemPainter : painter;
        ShowImageMargin = highContrast;
        BackColor = highContrast ? Drawing.SystemColors.Menu : painter.Background;
        ForeColor = highContrast ? Drawing.SystemColors.MenuText : painter.Ink;
        MinimumSize = highContrast ? Drawing.Size.Empty : new Drawing.Size(Scale(180), 0);
        ResumeLayout(true);
        PerformLayout();
        UpdateOutline();
        Invalidate();
    }

    protected override void OnSizeChanged(EventArgs args)
    {
        base.OnSizeChanged(args);
        UpdateOutline();
    }

    private void UpdateOutline()
    {
        var previous = Region;
        if (highContrast || Width < 2 || Height < 2) Region = null;
        else
        {
            using var shape = MenuRenderer.Rounded(new Drawing.RectangleF(0, 0, Width, Height), Scale(8));
            Region = new Drawing.Region(shape);
        }
        previous?.Dispose();
    }

    private sealed class MenuItem(string text, Action action) : Forms.ToolStripMenuItem(text, null, (_, _) => action())
    {
        public override Drawing.Size GetPreferredSize(Drawing.Size constrainingSize)
        {
            var size = base.GetPreferredSize(constrainingSize);
            if (Owner is TrayMenu menu && !menu.highContrast)
            {
                size.Width = Math.Max(size.Width, menu.Scale(180));
                size.Height = Math.Max(size.Height, menu.Scale(32));
            }
            return size;
        }
    }

    private sealed class MenuRenderer : Forms.ToolStripProfessionalRenderer
    {
        internal bool Dark { get; set; }
        internal Drawing.Color Background => Drawing.ColorTranslator.FromHtml(Dark ? "#2B2B2B" : "#F9F9F9");
        internal Drawing.Color Ink => Drawing.ColorTranslator.FromHtml(Dark ? "#F5F5F5" : "#1A1A1A");
        private Drawing.Color Line => Drawing.ColorTranslator.FromHtml(Dark ? "#454545" : "#D8D8D8");
        private Drawing.Color Hover => Drawing.ColorTranslator.FromHtml(Dark ? "#3D3D3D" : "#EEEEEE");
        private Drawing.Color Muted => Drawing.ColorTranslator.FromHtml(Dark ? "#9C9C9C" : "#8A8A8A");

        internal MenuRenderer() => RoundedEdges = false;

        protected override void OnRenderToolStripBackground(Forms.ToolStripRenderEventArgs args) => args.Graphics.Clear(Background);

        protected override void OnRenderToolStripBorder(Forms.ToolStripRenderEventArgs args)
        {
            using var shape = Rounded(new Drawing.RectangleF(.5f, .5f, args.ToolStrip.Width - 1, args.ToolStrip.Height - 1),
                8 * args.ToolStrip.DeviceDpi / 96f);
            using var pen = new Drawing.Pen(Line);
            args.Graphics.SmoothingMode = Drawing.Drawing2D.SmoothingMode.AntiAlias;
            args.Graphics.DrawPath(pen, shape);
        }

        protected override void OnRenderMenuItemBackground(Forms.ToolStripItemRenderEventArgs args)
        {
            if (!args.Item.Selected || !args.Item.Enabled) return;
            float scale = (args.ToolStrip?.DeviceDpi ?? 96) / 96f;
            using var shape = Rounded(new Drawing.RectangleF(6 * scale, 2 * scale,
                args.Item.Width - 12 * scale, args.Item.Height - 4 * scale), 4 * scale);
            using var fill = new Drawing.SolidBrush(Hover);
            args.Graphics.SmoothingMode = Drawing.Drawing2D.SmoothingMode.AntiAlias;
            args.Graphics.FillPath(fill, shape);
        }

        protected override void OnRenderItemText(Forms.ToolStripItemTextRenderEventArgs args)
        {
            var text = args.TextRectangle;
            int inset = (int)Math.Round(14 * (args.ToolStrip?.DeviceDpi ?? 96) / 96d);
            text.X = Math.Max(text.X, inset);
            text.Width = Math.Min(text.Width, Math.Max(0, args.Item.Width - text.X - inset));
            text.Y = 0;
            text.Height = args.Item.Height;
            args.TextRectangle = text;
            args.TextFormat |= Forms.TextFormatFlags.VerticalCenter | Forms.TextFormatFlags.SingleLine;
            args.TextColor = args.Item.Enabled ? Ink : Muted;
            if (args.Item.Enabled) base.OnRenderItemText(args);
            else Forms.TextRenderer.DrawText(args.Graphics, args.Text, args.TextFont, args.TextRectangle, args.TextColor, args.TextFormat);
        }

        protected override void OnRenderSeparator(Forms.ToolStripSeparatorRenderEventArgs args)
        {
            using var pen = new Drawing.Pen(Line);
            float inset = 14 * (args.ToolStrip?.DeviceDpi ?? 96) / 96f;
            args.Graphics.DrawLine(pen, inset, args.Item.Height / 2, args.Item.Width - inset, args.Item.Height / 2);
        }

        internal static Drawing.Drawing2D.GraphicsPath Rounded(Drawing.RectangleF bounds, float radius)
        {
            var shape = new Drawing.Drawing2D.GraphicsPath();
            float diameter = Math.Min(2 * radius, Math.Min(bounds.Width, bounds.Height));
            shape.AddArc(bounds.Left, bounds.Top, diameter, diameter, 180, 90);
            shape.AddArc(bounds.Right - diameter, bounds.Top, diameter, diameter, 270, 90);
            shape.AddArc(bounds.Right - diameter, bounds.Bottom - diameter, diameter, diameter, 0, 90);
            shape.AddArc(bounds.Left, bounds.Bottom - diameter, diameter, diameter, 90, 90);
            shape.CloseFigure();
            return shape;
        }
    }
}
