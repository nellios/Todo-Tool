using System.Globalization;
using System.Windows.Automation;
using System.Windows.Controls.Primitives;
using System.Windows.Media.Animation;

namespace Todo;

internal class EdgeTab : Window
{
    private static readonly DependencyProperty ThicknessValue = DependencyProperty.Register(
        "TrackSize", typeof(double), typeof(EdgeTab), new FrameworkPropertyMetadata(6d, FrameworkPropertyMetadataOptions.AffectsRender));
    private static readonly DependencyProperty FillValue = DependencyProperty.Register(
        "FillRatio", typeof(double), typeof(EdgeTab), new FrameworkPropertyMetadata(0d, FrameworkPropertyMetadataOptions.AffectsRender));
    private Progress progress;
    private Color tone = Colors.RoyalBlue;
    private string symbol = "";
    private bool dark;
    private bool showProgress;
    private DockTabPresentation presentation;
    private bool horizontal;
    private bool left;
    protected bool Retired { get; private set; }

    internal EdgeTab(DockTabPresentation presentation, bool dark)
    {
        this.presentation = presentation;
        this.dark = dark;
        WindowStyle = WindowStyle.None;
        AllowsTransparency = true;
        Background = new SolidColorBrush(Color.FromArgb(1, 255, 255, 255));
        ResizeMode = ResizeMode.NoResize;
        ShowInTaskbar = false;
        ShowActivated = false;
        Cursor = Cursors.Hand;
        MouseEnter += (_, _) => Animate(ThicknessValue, 8, 140);
        MouseLeave += (_, _) => Animate(ThicknessValue, 6, 140);
        Closing += (_, args) => args.Cancel = !Retired && Application.Current is Desktop { Exiting: false };
    }

    internal void Retire()
    {
        Retired = true;
        Close();
    }

    internal void Place(WorkArea area, Edge edge, Slot slot)
    {
        horizontal = edge == Edge.Top;
        int thickness = area.Pixels(DockLayout.Thickness);
        int tabLeft = horizontal ? area.Left + slot.Offset : edge == Edge.Left ? area.Left : area.Right - thickness;
        int tabTop = horizontal ? area.Top : area.Top + slot.Offset;
        Native.Place(this, tabLeft, tabTop, horizontal ? slot.Length : thickness, horizontal ? thickness : slot.Length);
    }

    private void Animate(DependencyProperty property, double target, int duration)
    {
        BeginAnimation(property, new DoubleAnimation(target, TimeSpan.FromMilliseconds(
            SystemParameters.ClientAreaAnimation ? duration : 0)) { EasingFunction = new CubicEase() });
    }

    internal void Update(Card card, string icon, Color color, bool isDark)
    {
        var value = card.Measure(DateTime.Now);
        left = card.Edge == Edge.Left;
        symbol = icon;
        dark = isDark;
        tone = color;
        showProgress = card.ShowProgress;
        presentation = DockTabPresentation.For(card);
        if (value.Ratio != progress.Ratio) Animate(FillValue, value.Ratio, 310);
        progress = value;
        string label = card.Name;
        if (showProgress && progress.Total > 0)
        {
            label += $"，已完成 {progress.Completed} / {progress.Total}";
            if (progress.Overdue) label += "，有逾期待办";
        }
        AutomationProperties.SetName(this, label);
        ToolTip = label;
        InvalidateVisual();
    }

    protected override void OnRender(DrawingContext drawing)
    {
        base.OnRender(drawing);
        double length = horizontal ? ActualWidth : ActualHeight;
        double cross = (horizontal ? ActualHeight : ActualWidth) / 2;
        if (length < 2 || cross < 1) return;
        double radius = Math.Min(11.5, cross - 1);
        Rect Pill(double extra) => horizontal
            ? new Rect(0, cross - radius - extra, length, (radius + extra) * 2)
            : new Rect(cross - radius - extra, 0, (radius + extra) * 2, length);
        var baseColor = dark ? Color.FromRgb(34, 47, 66) : Colors.White;
        if (presentation.ShowCapsule)
        {
            for (int blur = 3; blur > 0; blur--)
                drawing.DrawRoundedRectangle(new SolidColorBrush(Color.FromArgb(12, 18, 42, 86)), null, Pill(blur), 15, 15);
            var frost = new LinearGradientBrush(Mix(baseColor, tone, .04), Mix(baseColor, tone, .13), 60) { Opacity = .93 };
            var outline = new SolidColorBrush(IsMouseOver ? tone : Colors.White) { Opacity = dark ? .38 : .87 };
            drawing.DrawRoundedRectangle(frost, new Pen(outline, 1), Pill(0), radius, radius);
        }
        bool compact = length < DockLayout.MinimumLength - 1;
        if (presentation.ShowIcon && symbol.Length > 0 && (!compact || !showProgress))
        {
            var text = new FormattedText(symbol, CultureInfo.InvariantCulture, FlowDirection.LeftToRight,
                new Typeface("Segoe Fluent Icons"), 15, new SolidColorBrush(tone), VisualTreeHelper.GetDpi(this).PixelsPerDip);
            Point center = horizontal ? new(14, cross) : new(cross, 14);
            drawing.DrawText(text, new Point(center.X - text.Width / 2, center.Y - text.Height / 2));
        }
        if (!presentation.ShowTrack) return;
        double size = (double)GetValue(ThicknessValue);
        double start = !presentation.ShowIcon ? 4 : compact ? 3 : 29;
        double end = length - (!presentation.ShowIcon ? 4 : compact ? 3 : 8);
        if (end > start)
        {
            Rect Track(double fraction)
            {
                double amount = (end - start) * fraction;
                return horizontal ? new Rect(start, cross - size / 2, amount, size)
                    : new Rect(cross - size / 2, end - amount, size, amount);
            }
            var track = new SolidColorBrush(Mix(baseColor, tone, .21));
            drawing.DrawRoundedRectangle(track, null, Track(1), size / 2, size / 2);
            var color = progress.Finished ? Color.FromRgb(36, 155, 104) : tone;
            var fill = new LinearGradientBrush(color, Mix(color, Colors.White, .23), horizontal ? 0 : 270);
            if (showProgress && progress.Total > 0)
                drawing.DrawRoundedRectangle(fill, null, Track((double)GetValue(FillValue)), size / 2, size / 2);
        }
        if (showProgress && progress.Overdue)
        {
            Point dot = horizontal ? new(5, cross + 8) : new(cross + (left ? 8 : -8), 5);
            drawing.DrawEllipse(new SolidColorBrush(Color.FromRgb(235, 67, 79)), new Pen(Brushes.White, 1.3), dot, 3.6, 3.6);
        }
    }

    private static Color Mix(Color first, Color second, double ratio)
    {
        byte Blend(byte start, byte end) => (byte)(start + (end - start) * ratio);
        return Color.FromRgb(Blend(first.R, second.R), Blend(first.G, second.G), Blend(first.B, second.B));
    }
}

internal sealed class OverflowTab : EdgeTab
{
    private readonly CardWindow[] members;
    private readonly ContextMenu chooser = new();
    private readonly TextBlock count = new() { Foreground = Brushes.RoyalBlue, FontWeight = FontWeights.SemiBold };
    internal bool MenuOpen => chooser.IsOpen;

    internal OverflowTab(Desktop desktop, CardWindow[] members, WorkArea area, Edge edge, Slot slot)
        : base(DockTabPresentation.Overflow, Native.Dark)
    {
        this.members = members;
        Content = new Viewbox { Child = count, Margin = new Thickness(4), StretchDirection = StretchDirection.DownOnly };
        bool pinned = members.Any(window => window.Model.Pinned);
        Native.Hook(this, () => pinned, desktop.QueueLayout);
        Place(area, edge, slot);
        Native.Layer(this, pinned);
        chooser.PlacementTarget = this;
        chooser.Placement = edge switch
        {
            Edge.Left => PlacementMode.Right,
            Edge.Right => PlacementMode.Left,
            _ => PlacementMode.Bottom
        };
        chooser.MaxHeight = Math.Min(440, area.Height / area.Scale * .75);
        MouseLeftButtonUp += (_, _) => OpenMenu();
        KeyDown += (_, args) =>
        {
            if (args.Key is Key.Enter or Key.Space) OpenMenu();
        };
        Closed += (_, _) => CloseMenu();
    }

    internal void Refresh()
    {
        if (Retired) return;
        int folded = members.Count(window => window.Folded);
        if (folded == 0)
        {
            CloseMenu();
            Hide();
            return;
        }
        count.Text = $"+{folded}";
        string label = $"选择卡片（{folded} 张）";
        AutomationProperties.SetName(this, label);
        ToolTip = label;
        if (IsVisible) return;
        Show();
        Native.Layer(this, Topmost);
    }

    private void OpenMenu()
    {
        if (!IsVisible || MenuOpen || Retired) return;
        chooser.Items.Clear();
        for (int index = 0; index < members.Length; index++)
        {
            var window = members[index];
            if (!window.Folded) continue;
            var item = new MenuItem
            {
                Header = new TextBlock { Text = $"{index + 1}. {window.Model.Name}", MaxWidth = 280, TextTrimming = TextTrimming.CharacterEllipsis },
                ToolTip = window.Model.Name,
                MinHeight = 32
            };
            item.Click += (_, _) =>
            {
                if (!Retired && window.Folded) window.Reveal();
            };
            chooser.Items.Add(item);
        }
        chooser.IsOpen = true;
    }

    internal void CloseMenu() => chooser.IsOpen = false;
}
