using System.Globalization;
using System.Diagnostics;
using System.Windows.Media.Animation;

namespace Todo;

public partial class CardWindow
{
    private static readonly int?[] Offsets = [null, 0, 5, 15, 30, 60];
    private Entry? editing;
    private bool creatingCard;
    private bool originalStartup;
    private bool invalidDate;
    private bool taskDrawer;
    private bool configuringTask;
    private bool configuringWheel;
    private bool taskDeadlineEnabled;
    private bool wheelDragPending;
    private bool wheelDragging;
    private Point wheelPressPoint;
    private double wheelPressOffset;
    private ListBox? activeWheel;
    private ScrollViewer? activeWheelScroll;
    private DateTime suggestedDue;
    private double snapStart;
    private double snapEnd;
    private Stopwatch? snapClock;
    private readonly DispatcherTimer snapTimer = new() { Interval = TimeSpan.FromMilliseconds(16) };

    private void ConfigureDrawer()
    {
        Reminder.ItemsSource = new[] { "不提醒", "截止时", "提前 5 分钟", "提前 15 分钟", "提前 30 分钟", "提前 1 小时" };
        Display.ItemsSource = new[] { "悬浮置顶", "仅桌面" };
        Icons.ItemsSource = new[] { "清单", "公文包", "叶子", "灵感", "家" };
        Themes.ItemsSource = new[] { "跟随系统", "浅色", "深色" };
        Tones.ItemsSource = new[] { "海蓝", "松绿", "藤紫", "莓红" };
        EdgeStyle.ItemsSource = new[] { "图标＋进度条", "仅进度条" };
        HourWheel.ItemsSource = WheelItems(24);
        MinuteWheel.ItemsSource = WheelItems(60);
        snapTimer.Tick += SnapTimerTick;
        DateField.DateValidationError += (_, args) =>
        {
            args.ThrowException = false;
            invalidDate = true;
            Error.Text = "日期无效，请重新选择或清除";
        };
    }

    private void SettingsClick(object sender, RoutedEventArgs args) => Settings(false);
    private void NewClick(object sender, RoutedEventArgs args) => Settings(true);
    private void BellClick(object sender, RoutedEventArgs args) => Edit(null);

    internal void Settings(bool create)
    {
        creatingCard = create;
        var values = create ? new Card() : Model;
        Display.SelectedIndex = values.Pinned ? 0 : 1;
        Icons.SelectedIndex = values.Icon;
        Tones.SelectedIndex = values.Tone;
        Themes.SelectedIndex = values.Theme;
        Alpha.Value = values.Alpha;
        AutoFold.IsChecked = values.AutoHide;
        ProgressToggle.IsChecked = values.ShowProgress;
        EdgeStyle.SelectedIndex = values.EdgeStyle == DockTabStyle.ProgressOnly ? 1 : 0;
        Startup.Visibility = create ? Visibility.Collapsed : Visibility.Visible;
        originalStartup = !create && Native.StartsAtLogin;
        Startup.IsChecked = originalStartup;
        OpenDrawer(create ? "新建卡片" : "卡片设置", create ? "" : values.Name, false);
    }

    private void Edit(Entry? item)
    {
        editing = item;
        invalidDate = false;
        suggestedDue = item?.Due ?? TaskDeadline.NextFiveMinute(DateTime.Now);
        taskDeadlineEnabled = item?.Due != null;
        configuringTask = true;
        DateField.SelectedDate = item?.Due?.Date ?? suggestedDue.Date;
        DateField.DisplayDate = item?.Due?.Date ?? suggestedDue.Date;
        DeadlineEnabled.IsChecked = taskDeadlineEnabled;
        TimeField.Text = item?.Due?.ToString("HH:mm") ?? suggestedDue.ToString("HH:mm");
        TimeField.IsEnabled = true;
        Reminder.IsEnabled = true;
        int offset = item?.Minutes is int minutes ? Array.IndexOf(Offsets, minutes) : 0;
        Reminder.SelectedIndex = offset < 0 ? 0 : offset;
        configuringTask = false;
        SetWheelValue(HourWheel, suggestedDue.Hour + 2);
        SetWheelValue(MinuteWheel, suggestedDue.Minute + 2);
        OpenDrawer(item == null ? "截止时间与提醒" : "编辑待办", item?.Name ?? Model.Draft, true);
        if (item == null && NameField.Text.Length > 0) DateField.Focus();
    }

    private void OpenDrawer(string title, string name, bool task)
    {
        taskDrawer = task;
        DrawerTitle.Text = title;
        NameField.Text = name;
        TaskFields.Visibility = task ? Visibility.Visible : Visibility.Collapsed;
        Options.Visibility = task ? Visibility.Collapsed : Visibility.Visible;
        Remove.Visibility = task && editing != null ? Visibility.Visible : Visibility.Collapsed;
        Error.Text = Sample.Text = "";
        MainPanel.IsEnabled = false;
        Overlay.Visibility = Visibility.Visible;
        FormScroll.ScrollToTop();
        Rise.BeginAnimation(TranslateTransform.YProperty, Motion(ActualHeight * .75, 0, 210));
        NameField.Focus();
        NameField.CaretIndex = name.Length;
    }

    private void ShadeClick(object sender, MouseButtonEventArgs args)
    {
        if (args.OriginalSource == Overlay) Cancel(sender, args);
    }

    private void Cancel(object sender, RoutedEventArgs args)
    {
        TimeWheelPopup.IsOpen = false;
        snapTimer.Stop();
        if (wheelDragging && activeWheel?.IsMouseCaptured == true) activeWheel.ReleaseMouseCapture();
        wheelDragging = wheelDragPending = false;
        activeWheel = null;
        activeWheelScroll = null;
        MainPanel.IsEnabled = true;
        Overlay.Visibility = Visibility.Collapsed;
        if (taskDrawer && editing == null) Quick.Focus();
        editing = null;
        ScheduleFold();
    }

    private void ClearDate(object sender, RoutedEventArgs args)
    {
        ClearDeadline();
    }

    private void ClearDeadline()
    {
        configuringTask = true;
        taskDeadlineEnabled = false;
        DateField.SelectedDate = suggestedDue.Date;
        DateField.DisplayDate = suggestedDue.Date;
        DeadlineEnabled.IsChecked = false;
        Reminder.SelectedIndex = 0;
        configuringTask = false;
        invalidDate = false;
        Error.Text = "";
    }

    private void DateChanged(object? sender, SelectionChangedEventArgs args)
    {
        if (configuringTask) return;
        invalidDate = false;
        if (DateField.SelectedDate is not DateTime date)
        {
            ClearDeadline();
            return;
        }
        taskDeadlineEnabled = true;
        DateField.DisplayDate = date;
        configuringTask = true;
        DeadlineEnabled.IsChecked = true;
        configuringTask = false;
    }

    private void DeadlineToggle(object sender, RoutedEventArgs args)
    {
        if (configuringTask) return;
        if (DeadlineEnabled.IsChecked != true)
        {
            ClearDeadline();
            return;
        }
        taskDeadlineEnabled = true;
        if (DateField.SelectedDate is null)
            DateField.SelectedDate = suggestedDue.Date;
        DateField.DisplayDate = DateField.SelectedDate ?? suggestedDue.Date;
    }

    private void ActivateDeadline()
    {
        if (taskDeadlineEnabled) return;
        taskDeadlineEnabled = true;
        if (DateField.SelectedDate is null)
            DateField.SelectedDate = suggestedDue.Date;
        DateField.DisplayDate = DateField.SelectedDate ?? suggestedDue.Date;
        configuringTask = true;
        DeadlineEnabled.IsChecked = true;
        configuringTask = false;
    }

    private void ReminderChanged(object sender, SelectionChangedEventArgs args)
    {
        if (!configuringTask && Reminder.SelectedIndex > 0) ActivateDeadline();
    }

    private void TimeFieldChanged(object sender, TextChangedEventArgs args)
    {
        if (configuringTask) return;
        ActivateDeadline();
        if (TaskDeadline.TryParseTime(TimeField.Text, out var time))
        {
            configuringWheel = true;
            HourWheel.SelectedIndex = time.Hour + 2;
            MinuteWheel.SelectedIndex = time.Minute + 2;
            configuringWheel = false;
            CenterWheel(HourWheel);
            CenterWheel(MinuteWheel);
        }
    }

    private void TimeFieldFocus(object sender, KeyboardFocusChangedEventArgs args) => OpenTimeWheel();
    private void TimeFieldMouseDown(object sender, MouseButtonEventArgs args) => OpenTimeWheel();

    private void TimeWheelToggleClick(object sender, RoutedEventArgs args)
    {
        if (TimeWheelPopup.IsOpen)
        {
            TimeWheelPopup.IsOpen = false;
            TimeWheelToggle.ToolTip = "展开时间滚轴";
            return;
        }
        OpenTimeWheel();
    }

    private void TimeWheelClosed(object? sender, EventArgs args)
    {
        TimeWheelToggle.ToolTip = "展开时间滚轴";
    }

    private void OpenTimeWheel()
    {
        TimeWheelPopup.HorizontalOffset = (TimeField.ActualWidth - 292) / 2;
        TimeWheelPopup.IsOpen = true;
        TimeWheelToggle.ToolTip = "收起时间滚轴";
        Dispatcher.BeginInvoke(DispatcherPriority.Loaded, new Action(() =>
        {
            CenterWheel(HourWheel);
            CenterWheel(MinuteWheel);
        }));
    }

    private static string[] WheelItems(int count) =>
        new[] { "", "" }.Concat(Enumerable.Range(0, count).Select(value => value.ToString("D2")))
            .Concat(new[] { "", "" }).ToArray();

    private void SetWheelValue(ListBox wheel, int selectedIndex)
    {
        configuringWheel = true;
        wheel.SelectedIndex = Math.Clamp(selectedIndex, 2, wheel.Items.Count - 3);
        configuringWheel = false;
    }

    private void WheelChanged(object sender, SelectionChangedEventArgs args)
    {
        if (configuringWheel || wheelDragging || sender is not ListBox wheel) return;
        int selectedIndex = Math.Clamp(wheel.SelectedIndex, 2, wheel.Items.Count - 3);
        if (selectedIndex != wheel.SelectedIndex)
        {
            SetWheelValue(wheel, selectedIndex);
            return;
        }
        SetTimeFromWheels();
        SmoothWheelSnap(wheel);
    }

    private void WheelMouseWheel(object sender, MouseWheelEventArgs args)
    {
        if (sender is not ListBox wheel || args.Delta == 0) return;
        args.Handled = true;
        SetWheelValue(wheel, wheel.SelectedIndex + Math.Sign(args.Delta));
        SetTimeFromWheels();
        SmoothWheelSnap(wheel);
    }

    private void WheelMouseDown(object sender, MouseButtonEventArgs args)
    {
        if (sender is not ListBox wheel || args.ChangedButton != MouseButton.Left) return;
        activeWheel = wheel;
        activeWheelScroll = FindWheelScroll(wheel);
        wheelPressPoint = args.GetPosition(wheel);
        wheelPressOffset = activeWheelScroll?.VerticalOffset ?? 0;
        wheelDragPending = true;
        wheelDragging = false;
    }

    private void WheelMouseMove(object sender, MouseEventArgs args)
    {
        if (!wheelDragPending || activeWheel != sender || activeWheelScroll is null ||
            args.LeftButton != MouseButtonState.Pressed) return;
        Point current = args.GetPosition(activeWheel);
        double difference = Math.Abs(current.Y - wheelPressPoint.Y);
        if (!wheelDragging && difference < SystemParameters.MinimumVerticalDragDistance) return;
        if (!wheelDragging)
        {
            wheelDragging = true;
            snapTimer.Stop();
            activeWheel.CaptureMouse();
        }
        double offset = Math.Clamp(wheelPressOffset + wheelPressPoint.Y - current.Y,
            0, activeWheelScroll.ScrollableHeight);
        activeWheelScroll.ScrollToVerticalOffset(offset);
        int center = (int)Math.Round(offset / 30) + 2;
        int selected = Math.Clamp(center, 2, activeWheel.Items.Count - 3);
        SetWheelValue(activeWheel, selected);
        SetTimeFromWheels();
        args.Handled = true;
    }

    private void WheelMouseUp(object sender, MouseButtonEventArgs args)
    {
        if (sender is not ListBox wheel) return;
        wheelDragPending = false;
        if (!wheelDragging) return;
        wheelDragging = false;
        wheel.ReleaseMouseCapture();
        SmoothWheelSnap(wheel);
        args.Handled = true;
    }

    private void SetTimeFromWheels()
    {
        int hour = HourWheel.SelectedIndex - 2;
        int minute = MinuteWheel.SelectedIndex - 2;
        if (TaskDeadline.FromWheel(hour, minute) is not TimeOnly time) return;
        configuringTask = true;
        TimeField.Text = time.ToString("HH:mm", CultureInfo.InvariantCulture);
        configuringTask = false;
        ActivateDeadline();
    }

    private void CenterWheel(ListBox wheel)
    {
        ScrollViewer? view = FindWheelScroll(wheel);
        int index = Math.Clamp(wheel.SelectedIndex, 2, wheel.Items.Count - 3);
        view?.ScrollToVerticalOffset((index - 2) * 30);
    }

    private static ScrollViewer? FindWheelScroll(DependencyObject parent)
    {
        if (parent is ScrollViewer view) return view;
        for (int index = 0; index < VisualTreeHelper.GetChildrenCount(parent); index++)
        {
            var match = FindWheelScroll(VisualTreeHelper.GetChild(parent, index));
            if (match is not null) return match;
        }
        return null;
    }

    private void SmoothWheelSnap(ListBox wheel)
    {
        ScrollViewer? view = FindWheelScroll(wheel);
        if (view is null) return;
        int selected = Math.Clamp(wheel.SelectedIndex, 2, wheel.Items.Count - 3);
        snapStart = view.VerticalOffset;
        snapEnd = Math.Clamp((selected - 2) * 30, 0, view.ScrollableHeight);
        snapClock = Stopwatch.StartNew();
        snapTimer.Stop();
        if (Math.Abs(snapEnd - snapStart) < .5)
        {
            view.ScrollToVerticalOffset(snapEnd);
            return;
        }
        activeWheel = wheel;
        activeWheelScroll = view;
        snapTimer.Start();
    }

    private void SnapTimerTick(object? sender, EventArgs args)
    {
        if (activeWheelScroll is null || snapClock is null)
        {
            snapTimer.Stop();
            return;
        }
        double progress = Math.Clamp(snapClock.Elapsed.TotalMilliseconds / 150, 0, 1);
        double eased = 1 - Math.Pow(1 - progress, 3);
        activeWheelScroll.ScrollToVerticalOffset(snapStart + (snapEnd - snapStart) * eased);
        if (progress < 1) return;
        snapTimer.Stop();
        activeWheelScroll.ScrollToVerticalOffset(snapEnd);
        snapClock = null;
    }

    private bool ReadTask(Entry item)
    {
        DateTime? due = null;
        if (invalidDate)
        {
            Error.Text = "请选择有效日期或清除日期";
            return false;
        }
        if (taskDeadlineEnabled)
        {
            if (!TaskDeadline.TryParseTime(TimeField.Text, out var time))
            {
                Error.Text = "时间格式应为 09:30 或 18:00";
                TimeField.Focus();
                return false;
            }
            DateTime date = DateField.SelectedDate ?? suggestedDue.Date;
            DateTime scheduled = TaskDeadline.Compose(date, suggestedDue, time);
            due = scheduled;
            if (TimeZoneInfo.Local.IsInvalidTime(scheduled))
            {
                Error.Text = "本地时区跳过了这个时间，请调整";
                return false;
            }
        }
        int reminderIndex = Math.Clamp(Reminder.SelectedIndex, 0, Offsets.Length - 1);
        item.Update(NameField.Text, due, due is null ? null : Offsets[reminderIndex]);
        return true;
    }

    private void PreviewClick(object sender, RoutedEventArgs args)
    {
        Error.Text = "";
        var item = new Entry();
        if (!ReadTask(item)) return;
        string timing = item.Due is DateTime due
            ? item.Timing()
            : $"未设置截止 · 默认 {suggestedDue:MM-dd HH:mm}";
        Sample.Text = $"{Model.Name}\n{item.Name}　{timing}";
        FormScroll.ScrollToBottom();
    }

    private void SaveClick(object sender, RoutedEventArgs args)
    {
        string name = NameField.Text.Trim();
        if (name.Length == 0)
        {
            Error.Text = "请输入名称";
            NameField.Focus();
            return;
        }
        if (taskDrawer)
        {
            var item = editing ?? new Entry();
            if (!ReadTask(item)) return;
            if (editing == null)
            {
                Model.Items.Insert(0, item);
                Quick.Clear();
                ListScroll.ScrollToTop();
            }
            Changed();
        }
        else
        {
            if (!creatingCard && Startup.IsChecked != originalStartup && !Native.SetStartup(Startup.IsChecked == true))
            {
                Error.Text = "无法更改登录启动设置，请检查权限";
                return;
            }
            var card = creatingCard ? new Card() : Model;
            card.Name = name;
            card.Icon = Icons.SelectedIndex;
            card.Theme = Themes.SelectedIndex;
            card.Tone = Tones.SelectedIndex;
            card.EdgeStyle = EdgeStyle.SelectedIndex == 1 ? DockTabStyle.ProgressOnly : DockTabStyle.IconAndProgress;
            card.Alpha = (int)Alpha.Value;
            card.AutoHide = AutoFold.IsChecked == true;
            card.ShowProgress = ProgressToggle.IsChecked == true;
            card.Pinned = Display.SelectedIndex == 0;
            if (creatingCard) desktop.Add(card, this);
            else
            {
                ApplyTheme(true);
                ApplyLayer();
                desktop.Arrange();
                desktop.Save();
            }
        }
        Cancel(sender, args);
    }

    private void DeleteClick(object sender, RoutedEventArgs args)
    {
        if (editing == null) return;
        removed.Push((editing, Model.Items.IndexOf(editing)));
        Model.Items.Remove(editing);
        UpdateUndo();
        Changed();
        Cancel(sender, args);
    }
}
