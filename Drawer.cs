using System.Globalization;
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

    private void ConfigureDrawer()
    {
        Reminder.ItemsSource = new[] { "不提醒", "截止时", "提前 5 分钟", "提前 15 分钟", "提前 30 分钟", "提前 1 小时" };
        Display.ItemsSource = new[] { "悬浮置顶", "仅桌面" };
        Icons.ItemsSource = new[] { "清单", "公文包", "叶子", "灵感", "家" };
        Themes.ItemsSource = new[] { "跟随系统", "浅色", "深色" };
        Tones.ItemsSource = new[] { "海蓝", "松绿", "藤紫", "莓红" };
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
        Startup.Visibility = create ? Visibility.Collapsed : Visibility.Visible;
        originalStartup = !create && Native.StartsAtLogin;
        Startup.IsChecked = originalStartup;
        OpenDrawer(create ? "新建卡片" : "卡片设置", create ? "" : values.Name, false);
    }

    private void Edit(Entry? item)
    {
        editing = item;
        DateField.SelectedDate = item?.Due?.Date;
        TimeField.Text = item?.Due?.ToString("HH:mm") ?? "18:00";
        TimeField.IsEnabled = Reminder.IsEnabled = DateField.SelectedDate != null;
        Reminder.SelectedIndex = Array.IndexOf(Offsets, item?.Minutes);
        invalidDate = false;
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
        MainPanel.IsEnabled = true;
        Overlay.Visibility = Visibility.Collapsed;
        if (taskDrawer && editing == null) Quick.Focus();
        editing = null;
        ScheduleFold();
    }

    private void ClearDate(object sender, RoutedEventArgs args)
    {
        DateField.SelectedDate = null;
        DateField.Text = "";
        invalidDate = false;
        Error.Text = "";
    }

    private void DateChanged(object? sender, SelectionChangedEventArgs args)
    {
        invalidDate = false;
        Reminder.IsEnabled = TimeField.IsEnabled = DateField.SelectedDate.HasValue;
        if (!Reminder.IsEnabled) Reminder.SelectedIndex = 0;
    }

    private bool ReadTask(Entry item)
    {
        DateTime? due = null;
        if (invalidDate)
        {
            Error.Text = "请选择有效日期或清除日期";
            return false;
        }
        if (DateField.SelectedDate is DateTime date)
        {
            if (!TimeOnly.TryParseExact(TimeField.Text.Trim(), ["H:mm", "HH:mm"], CultureInfo.InvariantCulture,
                DateTimeStyles.None, out var time))
            {
                Error.Text = "时间格式应为 09:30 或 18:00";
                TimeField.Focus();
                return false;
            }
            due = date.Date + time.ToTimeSpan();
            if (TimeZoneInfo.Local.IsInvalidTime(due.Value))
            {
                Error.Text = "本地时区跳过了这个时间，请调整";
                return false;
            }
        }
        item.Update(NameField.Text, due, Offsets[Reminder.SelectedIndex]);
        return true;
    }

    private void PreviewClick(object sender, RoutedEventArgs args)
    {
        Error.Text = "";
        var item = new Entry();
        if (!ReadTask(item)) return;
        Sample.Text = $"Todo · {Model.Name}\n{item.Name}　{item.Timing()}";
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
