using System.Windows.Media.Animation;

namespace Todo;

public partial class CardWindow : Window
{
    private static readonly string[] Glyphs = ["\uE8FD", "\uE821", "\uE8BE", "\uEA80", "\uE80F"];
    private static readonly string[] ColorsLight = ["#2359C9", "#087866", "#7143BD", "#B23C63"];
    private static readonly string[] ColorsDark = ["#98BCFF", "#69D9B6", "#CEACFF", "#FF99B9"];
    private readonly Desktop desktop;
    internal Card Model { get; }
    private readonly Stack<(Entry Item, int Index)> removed = new();
    private bool composing;
    private bool sorting;
    private string currentDate = "";
    private bool dark;
    private bool glass;
    private bool themed;
    private Brush Tone => (Brush)Resources["Tone"];
    private string CardIcon => Glyphs[Model.Icon];

    internal CardWindow(Desktop desktop, Card model)
    {
        this.desktop = desktop;
        Model = model;
        InitializeComponent();
        Width = model.Width;
        Height = model.Height;
        Quick.Text = model.Draft;
        TextCompositionManager.AddPreviewTextInputStartHandler(Quick, (_, _) => composing = true);
        Quick.AddHandler(TextCompositionManager.PreviewTextInputEvent,
            new TextCompositionEventHandler((_, _) => composing = false), true);
        Quick.LostKeyboardFocus += (_, _) => composing = false;
        ConfigureDrawer();
        ConfigureWindow();
    }

    internal void ApplyTheme(bool force = false)
    {
        bool isDark = Model.Theme == 2 || Model.Theme == 0 && Native.Dark;
        bool effects = Native.Effects;
        if (themed && !force && dark == isDark && effects == glass) return;
        dark = isDark;
        glass = effects;
        themed = true;
        bool backdrop = Native.Backdrop(this, dark, effects);
        Color tone = ColorOf((dark ? ColorsDark : ColorsLight)[Model.Tone]);
        Resources["Tone"] = new SolidColorBrush(tone);
        Resources["Solid"] = BrushOf(ColorsLight[Model.Tone]);
        Resources["Ink"] = BrushOf(dark ? "#F0F5FF" : "#162847");
        Resources["Muted"] = BrushOf(dark ? "#B7C7DF" : "#50617B");
        Resources["Line"] = BrushOf(dark ? "#34DFE8FF" : "#24415D82");
        Resources["Field"] = BrushOf(dark ? "#A6374357" : "#BDFFFFFF");
        Resources["Sheet"] = BrushOf(dark ? "#202B3C" : "#F7FAFF");
        Resources["Danger"] = BrushOf(dark ? "#FF989E" : "#B53243");
        Resources["Tint"] = new SolidColorBrush(tone) { Opacity = .13 };
        Surface.Background = new SolidColorBrush(ColorOf(dark ? "#182337" : "#F6FAFF"))
        {
            Opacity = backdrop ? Model.Alpha / 100d : 1
        };
        Surface.BorderBrush = BrushOf(dark ? "#43FFFFFF" : "#D0FFFFFF");
        RenderItems();
    }

    private static Color ColorOf(string value) => (Color)ColorConverter.ConvertFromString(value);
    private static SolidColorBrush BrushOf(string value) => new(ColorOf(value));

    private void RenderItems()
    {
        var progress = Model.Measure(DateTime.Now);
        Title = "Todo · " + Model.Name;
        Heading.Text = Model.Name;
        Heading.ToolTip = Model.Name;
        Symbol.Text = CardIcon;
        Remaining.Text = (progress.Total - progress.Completed).ToString();
        Chevron.Text = Model.Expanded ? "\uE70D" : "\uE76C";
        Completed.Text = "已完成  " + progress.Completed;
        Mode.Text = Model.Pinned ? "悬浮置顶" : "仅桌面";
        Pin.Content = Model.Pinned ? "\uE718" : "\uE7F4";
        Pin.Foreground = Model.Pinned ? Tone : (Brush)Resources["Muted"];
        Pin.ToolTip = Model.Pinned ? "切换到仅桌面" : "切换到悬浮置顶";
        Rows.Children.Clear();
        foreach (var item in Model.Items.Where(item => Model.Expanded || !item.Done).OrderBy(item => item.Done))
            Rows.Children.Add(BuildRow(item));
        currentDate = DateTime.Today.ToShortDateString();
        RefreshTab();
    }

    private FrameworkElement BuildRow(Entry item)
    {
        var panel = new DockPanel { LastChildFill = true };
        var circle = new Border
        {
            Width = 19, Height = 19, CornerRadius = new CornerRadius(10), BorderThickness = new Thickness(1.4),
            BorderBrush = item.Done ? Tone : BrushOf("#899DB9"), Background = item.Done ? Tone : Brushes.Transparent
        };
        if (item.Done) circle.Child = new TextBlock
        {
            Text = "\uE73E", FontFamily = (FontFamily)Resources["Symbols"], FontSize = 12,
            Foreground = dark ? Brushes.Black : Brushes.White,
            HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center
        };
        var check = new Button { Content = circle, ToolTip = item.Done ? "恢复" : "完成", Padding = new Thickness(2, 6, 6, 6) };
        check.Click += (_, _) => { item.Done = !item.Done; Changed(); };
        panel.Children.Add(check);
        var star = new Button
        {
            Content = item.Star ? "★" : "☆", FontSize = 20, ToolTip = item.Star ? "取消星标" : "星标",
            Foreground = BrushOf(item.Star ? "#E69B17" : "#889AB3"), Padding = new Thickness(4),
            Opacity = item.Star ? 1 : .73
        };
        star.Click += (_, _) => { item.Star = !item.Star; Changed(); };
        DockPanel.SetDock(star, Dock.Right);
        panel.Children.Add(star);
        var label = new StackPanel { VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(3, 4, 3, 4) };
        label.Children.Add(new TextBlock
        {
            Text = item.Name, TextWrapping = TextWrapping.Wrap, FontSize = 15, LineHeight = 22,
            TextDecorations = item.Done ? TextDecorations.Strikethrough : null,
            Foreground = (Brush)Resources[item.Done ? "Muted" : "Ink"]
        });
        if (item.Due != null)
        {
            var timing = new DockPanel { Margin = new Thickness(0, 4, 0, 0) };
            timing.Children.Add(new TextBlock
            {
                Text = item.Minutes == null ? "\uE917" : "\uEA8F", FontFamily = (FontFamily)Resources["Symbols"],
                FontSize = 13, Foreground = Tone, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(0, 0, 5, 0)
            });
            timing.Children.Add(new TextBlock { Text = item.Timing(), FontSize = 12, TextWrapping = TextWrapping.Wrap, Foreground = Tone });
            label.Children.Add(timing);
        }
        var body = new Button { Content = label, Padding = new Thickness(0), AllowDrop = true };
        body.HorizontalContentAlignment = HorizontalAlignment.Stretch;
        body.Click += (_, _) => Edit(item);
        Point origin = default;
        body.PreviewMouseLeftButtonDown += (_, args) => origin = args.GetPosition(this);
        body.PreviewMouseMove += (_, args) =>
        {
            if (!body.IsPressed || sorting || args.LeftButton != MouseButtonState.Pressed) return;
            Vector delta = args.GetPosition(this) - origin;
            if (Math.Abs(delta.Y) < SystemParameters.MinimumVerticalDragDistance &&
                Math.Abs(delta.X) < SystemParameters.MinimumHorizontalDragDistance) return;
            sorting = true;
            body.ReleaseMouseCapture();
            try { DragDrop.DoDragDrop(body, new DataObject(typeof(Entry), item), DragDropEffects.Move); }
            finally { sorting = false; }
        };
        body.DragOver += (_, args) =>
        {
            bool canMove = args.Data.GetData(typeof(Entry)) is Entry source && Model.Items.Contains(source) && source.Done == item.Done;
            args.Effects = canMove ? DragDropEffects.Move : DragDropEffects.None;
            args.Handled = true;
            if (!canMove) return;
            double position = args.GetPosition(ListScroll).Y;
            if (position < 22) ListScroll.LineUp();
            if (position > ListScroll.ActualHeight - 22) ListScroll.LineDown();
        };
        body.Drop += (_, args) =>
        {
            if (args.Data.GetData(typeof(Entry)) is not Entry source || !Model.Items.Contains(source)) return;
            Model.Move(source, item);
            Changed();
        };
        panel.Children.Add(body);
        return new Border
        {
            BorderThickness = new Thickness(0, 1, 0, 0), BorderBrush = (Brush)Resources["Line"],
            Child = panel, Padding = new Thickness(0, 7, 0, 7)
        };
    }

    private void Changed()
    {
        RenderItems();
        desktop.Save();
    }

    private void DraftChanged(object sender, TextChangedEventArgs args)
    {
        Hint.Visibility = Quick.Text.Length == 0 ? Visibility.Visible : Visibility.Collapsed;
        if (Model.Draft == Quick.Text) return;
        Model.Draft = Quick.Text;
        desktop.QueueSave();
    }

    private void QuickKey(object sender, KeyEventArgs args)
    {
        if (args.Key != Key.Enter || composing) return;
        args.Handled = true;
        if (!args.IsRepeat) QuickClick(sender, args);
    }

    private void QuickClick(object sender, RoutedEventArgs args)
    {
        if (Model.AddDraft())
        {
            Quick.Clear();
            Changed();
            ListScroll.ScrollToTop();
        }
        Quick.Focus();
    }

    private void ToggleCompleted(object sender, RoutedEventArgs args)
    {
        Model.Expanded = !Model.Expanded;
        Changed();
        if (Model.Expanded) ListScroll.ScrollToBottom();
    }

    private void ToggleMode(object sender, RoutedEventArgs args)
    {
        Model.Pinned = !Model.Pinned;
        ApplyLayer();
        if (overflow != null) desktop.Arrange();
        Changed();
    }

    private void Undo(object sender, RoutedEventArgs args)
    {
        if (!removed.TryPop(out var deletion)) return;
        Model.Items.Insert(Math.Min(deletion.Index, Model.Items.Count), deletion.Item);
        if (deletion.Item.Done) Model.Expanded = true;
        UpdateUndo();
        Changed();
    }

    private void UpdateUndo()
    {
        UndoBar.Visibility = removed.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        Deleted.Text = removed.Count > 0 ? "已删除 · " + removed.Peek().Item.Name : "";
    }

    private void WindowKey(object sender, KeyEventArgs args)
    {
        if (args.Key == Key.Escape && Overlay.IsVisible)
        {
            Cancel(sender, args);
            args.Handled = true;
        }
        else if (args.Key == Key.Z && Keyboard.Modifiers == ModifierKeys.Control && !Overlay.IsVisible && !Quick.IsKeyboardFocused)
            Undo(sender, args);
    }

    private static DoubleAnimation Motion(double from, double to, int milliseconds) => new(from, to,
        TimeSpan.FromMilliseconds(SystemParameters.ClientAreaAnimation ? milliseconds : 0))
    {
        EasingFunction = new CubicEase { EasingMode = EasingMode.EaseOut }
    };
}
