using System.Windows.Media.Animation;

namespace Todo;

public partial class CardWindow
{
    private readonly DispatcherTimer hideDelay = new() { Interval = TimeSpan.FromMilliseconds(500) };
    private readonly DispatcherTimer openDelay = new() { Interval = TimeSpan.FromMilliseconds(150) };
    private EdgeTab? tab;
    private OverflowTab? overflow;
    private int inset;
    private bool folded;
    internal bool Folded => folded;
    private bool sliding;
    private bool moving;
    private bool menuOpen;
    private int transition;
    internal bool Docked => Model.AutoHide && Model.Edge != Edge.None;
    internal WorkArea Area => Native.Area(Model.Left, Model.Top, Model.Width, Model.Height);
    private bool Busy => moving || sorting || menuOpen || desktop.MenuOpen || Overlay.Visibility == Visibility.Visible ||
        Mouse.Captured != null || Quick.IsKeyboardFocusWithin && (composing || Quick.Text.Length > 0);

    private void ConfigureWindow()
    {
        Native.Hook(this, () => Model.Pinned, desktop.QueueLayout, OnMoveSize);
        Closing += (_, args) =>
        {
            if (desktop.Exiting) return;
            args.Cancel = true;
            Conceal();
        };
        MouseEnter += (_, _) =>
        {
            hideDelay.Stop();
            if (sliding) Reveal();
        };
        MouseLeave += (_, _) => ScheduleFold();
        Quick.LostKeyboardFocus += (_, _) => ScheduleFold();
        ContextMenuOpening += (_, args) =>
        {
            menuOpen = args.OriginalSource is System.Windows.Controls.Primitives.TextBoxBase ||
                args.OriginalSource is FrameworkElement { ContextMenu: not null };
        };
        ContextMenuClosing += (_, _) => { menuOpen = false; ScheduleFold(); };
        hideDelay.Tick += (_, _) =>
        {
            hideDelay.Stop();
            if (Busy) ScheduleFold();
            else if (!IsMouseOver && Docked && IsVisible && !folded) Fold();
        };
        openDelay.Tick += (_, _) =>
        {
            openDelay.Stop();
            if (tab?.IsMouseOver == true && !desktop.MenuOpen) Reveal();
        };
        ApplyTheme(true);
    }

    internal void ShowCard()
    {
        if (folded || sliding) Reveal();
        else if (!IsVisible) Show();
        ApplyLayer();
        ScheduleFold();
    }

    internal void Conceal()
    {
        StopMotion();
        hideDelay.Stop();
        openDelay.Stop();
        tab?.Hide();
        Hide();
        folded = false;
        overflow?.Refresh();
    }

    internal void ApplyLayer()
    {
        Native.Layer(this, Model.Pinned);
        if (tab != null) Native.Layer(tab, Model.Pinned);
    }

    internal void Pulse(bool updateTime)
    {
        if (moving) return;
        Native.Restore(this, Model.Pinned);
        if (tab != null) Native.Restore(tab, Model.Pinned);
        if (!updateTime) return;
        if (currentDate != DateTime.Today.ToShortDateString()) RenderItems();
        else RefreshTab();
    }

    private void DragHeader(object sender, MouseButtonEventArgs args)
    {
        if (args.LeftButton != MouseButtonState.Pressed || args.Handled) return;
        hideDelay.Stop();
        StopMotion();
        moving = true;
        try { DragMove(); }
        finally { moving = false; ScheduleFold(); }
    }

    private void OnMoveSize(bool started)
    {
        moving = started;
        if (started) hideDelay.Stop();
        else RememberBounds();
    }

    private void RememberBounds()
    {
        if (!IsVisible || WindowState != WindowState.Normal) return;
        var rect = Native.Rect(this);
        var area = Native.Area(rect);
        Model.Left = rect.Left;
        Model.Top = rect.Top;
        Model.Width = rect.Width / area.Scale;
        Model.Height = rect.Height / area.Scale;
        int range = area.Pixels(12);
        bool retained = inset > 0 && Model.Edge switch
        {
            Edge.Left => rect.Left <= area.Left + inset + range,
            Edge.Right => rect.Right >= area.Right - inset - range,
            Edge.Top => rect.Top <= area.Top + inset + range,
            _ => false
        };
        if (!retained) Model.Edge = DockLayout.Snap(area, rect.Left, rect.Top, rect.Right);
        Model.Anchor = Model.Edge == Edge.Top ? (rect.Left + rect.Width / 2d - area.Left) / area.Width
            : (rect.Top + rect.Height / 2d - area.Top) / area.Height;
        desktop.Arrange();
        desktop.Save();
    }

    internal void Position(WorkArea area, Slot? slot, bool crowded = false, OverflowTab? shared = null)
    {
        if (moving) return;
        overflow = shared;
        openDelay.Stop();
        if (slot == null || shared != null)
        {
            tab?.Retire();
            tab = null;
            if (slot == null && (folded || sliding))
            {
                StopMotion();
                Reveal();
            }
        }
        int width = Math.Min(area.Width, area.Pixels(Math.Max(MinWidth, Model.Width)));
        int height = Math.Min(area.Height, area.Pixels(Math.Max(MinHeight, Model.Height)));
        int left = Model.Left ?? area.Left + (area.Width - width) / 2;
        int top = Model.Top ?? area.Top + (area.Height - height) / 3;
        if (slot is Slot place)
        {
            int center = place.Offset + place.Length / 2;
            bool horizontal = Model.Edge == Edge.Top;
            if (horizontal) left = area.Left + center - width / 2;
            else top = area.Top + center - height / 2;
            if (shared == null)
            {
                EnsureTab();
                tab!.Place(area, Model.Edge, place);
                RefreshTab();
                if (folded) ShowTab();
            }
        }
        int space = Model.Edge == Edge.Top ? area.Height - height : area.Width - width;
        inset = crowded ? Math.Min(area.Pixels(DockLayout.Thickness), space) : 0;
        if (Model.Edge == Edge.Left) left = area.Left + inset;
        if (Model.Edge == Edge.Right) left = area.Right - width - inset;
        if (Model.Edge == Edge.Top) top = area.Top + inset;
        left = Math.Clamp(left, area.Left, area.Right - width);
        top = Math.Clamp(top, area.Top, area.Bottom - height);
        Model.Left = left;
        Model.Top = top;
        Native.Place(this, left, top, width, height);
        ScheduleFold();
    }

    private void EnsureTab()
    {
        if (tab != null) return;
        tab = new EdgeTab(DockTabPresentation.For(Model), dark);
        Native.Hook(tab, () => Model.Pinned, desktop.QueueLayout);
        tab.MouseEnter += (_, _) => openDelay.Start();
        tab.MouseLeave += (_, _) => openDelay.Stop();
        tab.MouseLeftButtonDown += (_, _) => Reveal();
        tab.KeyDown += (_, args) =>
        {
            if (args.Key is Key.Enter or Key.Space) Reveal();
        };
        Native.Layer(tab, Model.Pinned);
    }

    private void RefreshTab() => tab?.Update(Model, CardIcon, ((SolidColorBrush)Tone).Color, dark);

    private void ScheduleFold()
    {
        hideDelay.Stop();
        if (Docked && IsVisible && !folded && !sliding && !IsMouseOver) hideDelay.Start();
    }

    private void StopMotion()
    {
        transition++;
        sliding = false;
        Slide.BeginAnimation(TranslateTransform.XProperty, null);
        Slide.BeginAnimation(TranslateTransform.YProperty, null);
    }

    private void SlideCard(bool closing, Action complete)
    {
        int id = ++transition;
        bool horizontal = Model.Edge == Edge.Top;
        var axis = horizontal ? TranslateTransform.YProperty : TranslateTransform.XProperty;
        double distance = horizontal ? -ActualHeight : Model.Edge == Edge.Right ? ActualWidth : -ActualWidth;
        double start = closing || sliding ? (double)Slide.GetValue(axis) : distance;
        var animation = Motion(start, closing ? distance : 0, 210);
        animation.Completed += (_, _) =>
        {
            if (transition != id) return;
            sliding = false;
            complete();
        };
        sliding = true;
        Slide.BeginAnimation(axis, animation);
    }

    private void Fold()
    {
        if (!Docked) return;
        SlideCard(true, () =>
        {
            if (Busy || IsMouseOver || !Docked) { Reveal(); return; }
            folded = true;
            Hide();
            ShowTab();
        });
    }

    private void ShowTab()
    {
        if (overflow != null) overflow.Refresh();
        else if (tab != null)
        {
            tab.Show();
            Native.Layer(tab, Model.Pinned);
        }
    }

    internal void Reveal()
    {
        openDelay.Stop();
        hideDelay.Stop();
        tab?.Hide();
        bool animate = folded || sliding;
        folded = false;
        overflow?.Refresh();
        if (!IsVisible) Show();
        Native.Layer(this, Model.Pinned);
        if (animate) SlideCard(false, ScheduleFold);
        else ScheduleFold();
    }
}
