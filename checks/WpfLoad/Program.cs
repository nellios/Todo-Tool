using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Media;
using System.Windows.Input;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Todo;

internal static partial class WpfLoad
{
    private static int checks;
    private static int exitCode = -1;

    [STAThread]
    private static int Main()
    {
        string testDirectory = Path.Combine(Path.GetTempPath(), "Todo-WpfLoad-" + Guid.NewGuid().ToString("N"));
        Directory.CreateDirectory(testDirectory);
        string databasePath = Path.Combine(testDirectory, "wpf-load.db");
        using var store = new Store(databasePath);
        var cards = new List<Card>
        {
            new() { Name = "隔离空卡片", Theme = 1, Pinned = false },
            new()
            {
                Name = "隔离任务卡片", Theme = 2, Pinned = false, Expanded = true,
                Items =
                [
                    new Entry { Name = "未完成合成任务" },
                    new Entry { Name = "已完成合成任务", Done = true }
                ]
            }
        };
        store.Save(cards);

        var desktopType = typeof(Card).Assembly.GetType("Todo.Desktop", throwOnError: true)!;
        var desktop = (Application)CreateInternal(desktopType, store);
        cards = (List<Card>)desktopType.GetField("cards", BindingFlags.Instance | BindingFlags.NonPublic)!.GetValue(desktop)!;
        var windowType = typeof(Card).Assembly.GetType("Todo.CardWindow", throwOnError: true)!;
        var windows = new List<Window>();
        desktop.Dispatcher.BeginInvoke(DispatcherPriority.Normal, new Action(() =>
        {
            try
            {
                Window emptyWindow = CreateCardWindow(windowType, desktop, cards[0], 35, 35);
                windows.Add(emptyWindow);
                Window taskWindow = CreateCardWindow(windowType, desktop, cards[1], 430, 35);
                windows.Add(taskWindow);

                Drain(desktop.Dispatcher, emptyWindow);
                Drain(desktop.Dispatcher, taskWindow);
                Verify(emptyWindow.IsVisible && taskWindow.IsVisible, "synthetic windows displayed");
                Verify(Control<StackPanel>(emptyWindow, "Rows").Children.Count == 0, "empty card loaded");
                var rows = Control<StackPanel>(taskWindow, "Rows");
                Verify(rows.Children.Count == 2, "completed and incomplete tasks loaded");
                foreach (DependencyObject row in rows.Children)
                {
                    var taskCheck = FindVisual<CheckBox>(row)
                        ?? throw new InvalidOperationException("Task completion checkbox was not created");
                    taskCheck.ApplyTemplate();
                }
                Verify(rows.Children.Cast<DependencyObject>().All(row => FindVisual<CheckBox>(row) is not null),
                    "completed and incomplete checkbox templates loaded");

                OpenTaskDrawer(taskWindow, cards[1].Items[0]);
                Drain(desktop.Dispatcher, taskWindow);
                Verify(Control<Grid>(taskWindow, "Overlay").IsVisible, "reminder drawer opened");

                var timeField = Control<TextBox>(taskWindow, "TimeField");
                Verify(timeField.Text.Length == 5, "time field initialized");
                Invoke(taskWindow, "OpenTimeWheel");
                Drain(desktop.Dispatcher, taskWindow);
                var timeWheelPopup = Control<Popup>(taskWindow, "TimeWheelPopup");
                Verify(timeWheelPopup.IsOpen && timeWheelPopup.PlacementTarget == Control<Border>(taskWindow, "TimeFieldFrame") &&
                    timeWheelPopup.StaysOpen == false, "time wheel opened as a dismissible field popup");
                Verify(timeWheelPopup.Placement == PlacementMode.Custom &&
                    timeWheelPopup.CustomPopupPlacementCallback is not null, "time wheel uses work-area-aware side and above candidates");
                Verify(Control<Grid>(taskWindow, "TimeWheelPanel").IsVisible, "popup time wheel grid loaded");
                var hourWheel = Control<ListBox>(taskWindow, "HourWheel");
                var minuteWheel = Control<ListBox>(taskWindow, "MinuteWheel");
                Verify(hourWheel.Items.Count == 26 && minuteWheel.Items.Count == 62,
                    "hour and minute wheel templates loaded");
                Verify(hourWheel.ItemContainerGenerator.ContainerFromIndex(2) is ListBoxItem &&
                    minuteWheel.ItemContainerGenerator.ContainerFromIndex(2) is ListBoxItem,
                    "hour and minute wheel item containers realized");

                var datePicker = Control<DatePicker>(taskWindow, "DateField");
                var dateFrame = Control<Border>(taskWindow, "DateFieldFrame");
                Verify(dateFrame.ActualWidth > 180 && datePicker.ActualWidth > 150,
                    "optional date field fills the aligned value column");
                Console.WriteLine($"Date frame and picker widths: {dateFrame.ActualWidth:F1} / {datePicker.ActualWidth:F1} DIP");
                Verify(datePicker.SelectedDate is null && string.IsNullOrEmpty(datePicker.Text),
                    "task without deadline opens with an empty optional date");
                datePicker.IsDropDownOpen = true;
                Drain(desktop.Dispatcher, taskWindow);
                var calendarPopup = (Popup?)datePicker.Template.FindName("PART_Popup", datePicker);
                Verify(calendarPopup?.IsOpen == true, "date picker popup template opened");
                Verify(FindVisual<Calendar>(calendarPopup!.Child) is not null,
                    "date picker calendar and day templates loaded");
                datePicker.IsDropDownOpen = false;

                var reminder = Control<ComboBox>(taskWindow, "Reminder");
                reminder.IsDropDownOpen = true;
                Drain(desktop.Dispatcher, taskWindow);
                var reminderPopup = (Popup?)reminder.Template.FindName("PART_Popup", reminder);
                Verify(reminderPopup?.IsOpen == true && reminder.Items.Count == 6,
                    "reminder choices template loaded");
                reminder.IsDropDownOpen = false;

                timeWheelPopup.IsOpen = false;
                VerifyDateTime(taskWindow, cards[1], desktop.Dispatcher, testDirectory);
                VerifyOptionalDate(taskWindow, cards[1], desktop.Dispatcher, store);
                VerifyContentScrolling(taskWindow, cards[1], desktop.Dispatcher, testDirectory);
                VerifyVisualPolish(taskWindow, cards[1], desktop.Dispatcher, store, testDirectory);

                Invoke(taskWindow, "Cancel", taskWindow, new RoutedEventArgs());
                Invoke(emptyWindow, "Settings", true);
                Drain(desktop.Dispatcher, emptyWindow);
                Verify(Control<Grid>(emptyWindow, "Overlay").IsVisible, "settings drawer opened on empty card");
                var edgeStyle = Control<ComboBox>(emptyWindow, "EdgeStyle");
                edgeStyle.IsDropDownOpen = true;
                Drain(desktop.Dispatcher, emptyWindow);
                var edgeStylePopup = (Popup?)edgeStyle.Template.FindName("PART_Popup", edgeStyle);
                Verify(edgeStylePopup?.IsOpen == true && edgeStyle.Items.Count == 2,
                    "edge-style choices template loaded");
                Verify(emptyWindow.Resources.Contains("Label") && emptyWindow.Resources.Contains("LabelRow") &&
                    emptyWindow.Resources.Contains("LabelText"), "label styles loaded with matching target types");
                Console.WriteLine("PASS empty card light theme");
                Console.WriteLine("PASS completed and incomplete task card dark theme");
                Console.WriteLine("PASS reminder drawer and wheel templates");
                Console.WriteLine("PASS calendar popup, day templates, and reminder dropdown");
                Console.WriteLine("PASS settings drawer and edge-style dropdown");
                Console.WriteLine($"PASS {checks} STA WPF template/property/routed-event checks");
                exitCode = 0;
            }
            catch (Exception error)
            {
                Console.Error.WriteLine(error);
                SetExiting(desktopType, desktop);
                foreach (var window in windows)
                {
                    if (window.IsVisible) window.Close();
                }
                ShutdownDesktop(desktop, -1);
                return;
            }

            SetExiting(desktopType, desktop);
            foreach (var window in windows)
            {
                if (window.IsVisible) window.Close();
            }
            ShutdownDesktop(desktop, 0);
        }));

        desktop.DispatcherUnhandledException += (_, args) =>
        {
            Console.Error.WriteLine(args.Exception);
            args.Handled = true;
            ShutdownDesktop(desktop, -1);
        };
        Dispatcher.Run();
        Console.WriteLine($"Temporary SQLite: {databasePath}");
        Console.WriteLine($"WPF_EXITCODE={exitCode}");
        return exitCode;
    }

    private static void VerifyDateTime(Window window, Card card, Dispatcher dispatcher, string directory)
    {
        var date = Control<DatePicker>(window, "DateField");
        var time = Control<TextBox>(window, "TimeField");
        var toggle = Control<Button>(window, "TimeWheelToggle");
        var popup = Control<Popup>(window, "TimeWheelPopup");
        var hours = Control<ListBox>(window, "HourWheel");
        var minutes = Control<ListBox>(window, "MinuteWheel");
        var reminder = Control<ComboBox>(window, "Reminder");
        var field = Control<Border>(window, "TimeFieldFrame");
        foreach (int theme in new[] { 1, 2 })
        {
            card.Theme = theme;
            Invoke(window, "ApplyTheme", true);
            Drain(dispatcher, window);
            Verify(Math.Abs(date.ActualHeight - 36) < .1 && Math.Abs(field.ActualHeight - 36) < .1 &&
                Math.Abs(reminder.ActualHeight - 36) < .1, "date, time and reminder share a 36 DIP height");
            var dateText = (DatePickerTextBox)date.Template.FindName("PART_TextBox", date);
            var dateButton = (Button)date.Template.FindName("PART_Button", date);
            Verify(ReferenceEquals(dateText.Style, window.Resources["TaskDateText"]) &&
                dateText.Template.FindName("PART_ContentHost", dateText) is ScrollViewer &&
                FindVisual<Border>(dateText) is null && dateButton.Content?.ToString() == "\uE787",
                "actual date text and glyph templates replace default border and calendar bitmap");
            date.IsDropDownOpen = true;
            Drain(dispatcher, window);
            var datePopup = (Popup)date.Template.FindName("PART_Popup", date);
            var calendar = FindVisual<Calendar>(datePopup.Child)!;
            var calendarItem = (CalendarItem)calendar.Template.FindName("PART_CalendarItem", calendar);
            Verify(ReferenceEquals(calendar.Style, window.Resources["TaskCalendar"]) &&
                ReferenceEquals(calendarItem.Style, window.Resources["TaskCalendarItem"]),
                "actual calendar and calendar-item templates are assigned");
            var dayButtons = Visuals<CalendarDayButton>(calendar).ToArray();
            Verify(dayButtons.Length == 42 && dayButtons.All(button =>
                ReferenceEquals(button.Style, window.Resources["TaskCalendarDay"])),
                "all 42 actual day buttons use the custom day template");
            var monthView = (Grid)calendarItem.Template.FindName("PART_MonthView", calendarItem);
            Verify(monthView.Children.Cast<UIElement>().Take(7).All(title =>
                Visuals<TextBlock>(title).Any(text => !string.IsNullOrWhiteSpace(text.Text))),
                "all seven weekday titles render through the calendar-item template resource");
            Verify(dateText.FontSize == 14 && dayButtons.All(button => button.FontSize == 13),
                "date and day fonts override WPF theme font defaults");
            Verify(((SolidColorBrush)calendar.Background).Color == ((SolidColorBrush)window.Resources["Sheet"]).Color,
                "calendar popup resolves current theme resources");
            DateTime before = calendar.DisplayDate;
            var next = (Button)calendarItem.Template.FindName("PART_NextButton", calendarItem);
            next.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
            Verify(calendar.DisplayDate.Month == before.AddMonths(1).Month, "calendar next-month button handler works");
            var previous = (Button)calendarItem.Template.FindName("PART_PreviousButton", calendarItem);
            previous.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
            Verify(calendar.DisplayDate.Month == before.Month, "calendar previous-month button handler works");
            var header = (Button)calendarItem.Template.FindName("PART_HeaderButton", calendarItem);
            header.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
            Drain(dispatcher, window);
            Verify(calendar.DisplayMode == CalendarMode.Year &&
                ((Grid)calendarItem.Template.FindName("PART_YearView", calendarItem)).IsVisible &&
                Visuals<CalendarButton>(calendar).Count(button => ReferenceEquals(button.Style, window.Resources["TaskCalendarMonth"])) == 12,
                "year view has 12 styled month buttons");
            header.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
            Drain(dispatcher, window);
            Verify(calendar.DisplayMode == CalendarMode.Decade, "calendar decade navigation works");
            calendar.DisplayMode = CalendarMode.Month;
            calendar.SelectedDate = before.Date.AddDays(1);
            Verify(date.SelectedDate == before.Date.AddDays(1), "calendar date selection propagates to date field");
            Drain(dispatcher, window);
            Render(datePopup.Child, Path.Combine(directory, $"calendar-theme-{theme}.png"));
            date.IsDropDownOpen = false;
            dateText.Text = "";
            var cleared = new Entry();
            Verify(Invoke(window, "ReadTask", cleared) is true && cleared.Due is null && cleared.Minutes is null &&
                date.SelectedDate is null && reminder.SelectedIndex == 0, "clearing date text removes deadline and reminder at commit");
            window.Activate();
            time.Focus();
            Drain(dispatcher, window);
            Verify(time.IsKeyboardFocused && !popup.IsOpen, "programmatic keyboard focus never opens wheel");
            time.MoveFocus(new TraversalRequest(FocusNavigationDirection.Next));
            Verify(toggle.IsKeyboardFocused && !popup.IsOpen, "Tab traversal reaches clock button without opening wheel");
            toggle.MoveFocus(new TraversalRequest(FocusNavigationDirection.Previous));
            Verify(time.IsKeyboardFocused && !popup.IsOpen, "reverse Tab traversal restores time focus without opening wheel");
            time.RaiseEvent(new MouseButtonEventArgs(Mouse.PrimaryDevice, Environment.TickCount, MouseButton.Left)
                { RoutedEvent = UIElement.PreviewMouseLeftButtonDownEvent });
            Verify(!popup.IsOpen, "routed time-field mouse-down never opens wheel");
            time.Text = "07:43";
            Verify(!popup.IsOpen && hours.SelectedIndex == 8 && minutes.SelectedIndex == 44,
                "typing synchronizes both wheels without opening popup");
            date.SelectedDate = DateTime.Today.AddDays(1);
            time.Text = "25:99";
            Verify(Invoke(window, "ReadTask", new Entry()) is false && !popup.IsOpen,
                "invalid time reports validation without focus reopening popup");
            time.Text = "07:43";
            toggle.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
            Drain(dispatcher, window);
            Verify(popup.IsOpen && popup.Child.RenderSize == new Size(176, 112), "button opens restored three-row wheel");
            Verify(Math.Abs(hours.ActualWidth - minutes.ActualWidth) < .1, "wheel columns have equal widths");
            Wait(dispatcher, 180);
            var scroll = FindVisual<ScrollViewer>(minutes)!;
            double rowHeight = ((ListBoxItem)minutes.ItemContainerGenerator.ContainerFromIndex(1)).ActualHeight;
            Verify(Math.Abs(scroll.VerticalOffset - 43 * rowHeight) < 1, "typed minute centers at DPI-adjusted row offset");
            minutes.RaiseEvent(new MouseWheelEventArgs(Mouse.PrimaryDevice, Environment.TickCount, 120)
                { RoutedEvent = UIElement.PreviewMouseWheelEvent });
            Verify(time.Text == "07:42", "wheel up selects the previous minute and updates text");
            hours.SelectedIndex = 10;
            Verify(time.Text == "09:42", "hour selection updates text while retaining minute");
            Wait(dispatcher, 180);
            Drain(dispatcher, window);
            Verify(Math.Abs(scroll.VerticalOffset - 42 * rowHeight) < 1 &&
                Math.Abs(FindVisual<ScrollViewer>(hours)!.VerticalOffset - 9 * rowHeight) < 1,
                "switching wheel columns finishes previous snap with both selected rows centered");
            var hourItem = (ListBoxItem)hours.ItemContainerGenerator.ContainerFromIndex(hours.SelectedIndex);
            var minuteItem = (ListBoxItem)minutes.ItemContainerGenerator.ContainerFromIndex(minutes.SelectedIndex);
            var wheelPanel = Control<Grid>(window, "TimeWheelPanel");
            double hourCenter = hourItem.TransformToAncestor(wheelPanel).Transform(new Point(0, hourItem.ActualHeight / 2)).Y;
            double minuteCenter = minuteItem.TransformToAncestor(wheelPanel).Transform(new Point(0, minuteItem.ActualHeight / 2)).Y;
            Console.WriteLine($"Wheel selected centers: {hourCenter:F1} / {minuteCenter:F1}, viewport {wheelPanel.ActualHeight:F1}");
            Verify(Math.Abs(hourCenter - minuteCenter) < 1 && Math.Abs(hourCenter - wheelPanel.ActualHeight / 2) < 1,
                "actual selected item visuals align with colon and viewport center");
            Render(popup.Child, Path.Combine(directory, $"wheel-theme-{theme}.png"));
            toggle.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
            Verify(!popup.IsOpen, "button closes popup");
            time.Focus();
            Verify(!popup.IsOpen, "focus restoration does not reopen popup");
            toggle.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
            var escape = new KeyEventArgs(Keyboard.PrimaryDevice, PresentationSource.FromVisual(window),
                Environment.TickCount, Key.Escape) { RoutedEvent = UIElement.PreviewKeyDownEvent };
            popup.Child.RaiseEvent(escape);
            Verify(!popup.IsOpen && Control<Grid>(window, "Overlay").IsVisible && toggle.IsKeyboardFocused,
                "routed Escape closes only wheel and restores button focus");
            foreach (string boundary in new[] { "00:00", "23:59" })
            {
                time.Text = boundary;
                toggle.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
                Drain(dispatcher, window);
                var minuteScroll = FindVisual<ScrollViewer>(minutes)!;
                Verify(Math.Abs(minuteScroll.VerticalOffset - (boundary == "00:00" ? 0 : 59 * rowHeight)) < 1,
                    "first and last minute center without selecting padding");
                popup.IsOpen = false;
                Verify(!((DispatcherTimer)window.GetType().GetField("snapTimer", BindingFlags.Instance | BindingFlags.NonPublic)!.GetValue(window)!).IsEnabled,
                    "popup closed cleanup stops snap timer");
            }
            toggle.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
            Drain(dispatcher, window);
            hours.SelectedIndex = 10;
            time.Text = "07:43";
            minutes.SelectedIndex = 45;
            Wait(dispatcher, 180);
            Drain(dispatcher, window);
            Verify(time.Text == "07:44" && Math.Abs(FindVisual<ScrollViewer>(hours)!.VerticalOffset - 7 * rowHeight) < 1 &&
                Math.Abs(FindVisual<ScrollViewer>(minutes)!.VerticalOffset - 44 * rowHeight) < 1,
                "typing during a snap cancels stale animation before the next wheel change");
            popup.IsOpen = false;
            dateText.Text = "";
            Invoke(window, "ReadTask", new Entry());
            toggle.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
            Verify(date.SelectedDate is null, "opening wheel preserves empty optional date");
            Invoke(window, "Cancel", window, new RoutedEventArgs());
            Verify(!popup.IsOpen && !Control<Grid>(window, "Overlay").IsVisible, "drawer close dismisses popup");
            OpenTaskDrawer(window, card.Items[0]);
            Drain(dispatcher, window);
            Verify(!popup.IsOpen, "reopening drawer leaves wheel closed");
            Wait(dispatcher, 240);
            Render(window, Path.Combine(directory, $"drawer-theme-{theme}.png"));
            double originalLeft = window.Left;
            double originalTop = window.Top;
            Rect workArea = SystemParameters.WorkArea;
            foreach (var corner in new[]
            {
                workArea.TopLeft, new Point(workArea.Right - window.Width, workArea.Top),
                new Point(workArea.Left, workArea.Bottom - window.Height),
                new Point(workArea.Right - window.Width, workArea.Bottom - window.Height)
            })
            {
                window.Left = corner.X;
                window.Top = corner.Y;
                Drain(dispatcher, window);
                toggle.RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
                Drain(dispatcher, window);
                Rect bounds = ScreenRect((FrameworkElement)popup.Child);
                var screen = System.Windows.Forms.Screen.FromPoint(new System.Drawing.Point((int)bounds.X, (int)bounds.Y));
                var working = screen.WorkingArea;
                Verify(bounds.Left >= working.Left - 1 && bounds.Right <= working.Right + 1 &&
                    bounds.Top >= working.Top - 1 && bounds.Bottom <= working.Bottom + 1,
                    "actual wheel popup stays inside monitor working area at each card corner");
                Verify(!bounds.IntersectsWith(ScreenRect(Control<Button>(window, "SaveButton"))) &&
                    !bounds.IntersectsWith(ScreenRect(Control<Button>(window, "PreviewReminderButton"))),
                    "actual wheel popup leaves save and preview controls unobscured");
                popup.IsOpen = false;
            }
            window.Left = originalLeft;
            window.Top = originalTop;
        }
        Console.WriteLine("WPF template/property/routed-event checks only; no physical mouse or keyboard automation.");
        Console.WriteLine($"Synthetic WPF renders: {directory}");
    }

    private static void VerifyOptionalDate(Window window, Card card, Dispatcher dispatcher, Store store)
    {
        var date = Control<DatePicker>(window, "DateField");
        var time = Control<TextBox>(window, "TimeField");
        var reminder = Control<ComboBox>(window, "Reminder");
        var name = Control<TextBox>(window, "NameField");
        var dateText = (DatePickerTextBox)date.Template.FindName("PART_TextBox", date);
        Verify(window.FindName("ClearDateButton") is null && window.FindName("DeadlineEnabled") is null,
            "clear button and deadline checkbox are removed from the view");
        Invoke(window, "Edit", (object)null!);
        Drain(dispatcher, window);
        Verify(date.SelectedDate is null && dateText.Text == "" &&
            ((TextBlock)dateText.Template.FindName("DateHint", dateText)).IsVisible,
            "new task starts without a date and shows optional date placeholder");
        name.Text = "空日期合成任务";
        time.Text = "09:17";
        reminder.SelectedIndex = 3;
        var noDate = new Entry();
        Verify(Invoke(window, "ReadTask", noDate) is true && noDate.Due is null && noDate.Minutes is null &&
            date.SelectedDate is null && reminder.SelectedIndex == 0,
            "changing time and reminder without a date never creates deadline or reminder");
        Invoke(window, "SaveClick", window, new RoutedEventArgs());
        Verify(card.Items[0].Due is null && card.Items[0].Name == "空日期合成任务" &&
            store.Load().Single(saved => saved.Name == card.Name).Items[0].Due is null,
            "saving new optional date task persists no deadline");
        var existing = new Entry { Name = "已有日期合成任务", Due = new DateTime(2030, 2, 3, 9, 17, 0), Minutes = 15, Sent = true };
        card.Items.Insert(0, existing);
        OpenTaskDrawer(window, existing);
        Drain(dispatcher, window);
        Verify(date.SelectedDate == existing.Due.Value.Date && time.Text == "09:17" && reminder.SelectedIndex == 3,
            "editing an existing task restores its date, minute and reminder");
        name.Text = "已有日期改标题";
        Invoke(window, "SaveClick", window, new RoutedEventArgs());
        Verify(existing.Due == new DateTime(2030, 2, 3, 9, 17, 0) && existing.Minutes == 15 && existing.Sent,
            "saving only title preserves deadline and delivered reminder status");
        OpenTaskDrawer(window, existing);
        dateText.Text = "";
        Invoke(window, "Cancel", window, new RoutedEventArgs());
        OpenTaskDrawer(window, existing);
        Drain(dispatcher, window);
        var afterCancel = new Entry();
        Verify(Invoke(window, "ReadTask", afterCancel) is true && afterCancel.Due == existing.Due &&
            existing.Due == new DateTime(2030, 2, 3, 9, 17, 0) && date.SelectedDate == existing.Due.Value.Date && existing.Sent,
            "canceling date clear leaves saved task unchanged and restores date on reopen");
        dateText.Text = "2030/4/5";
        var typed = new Entry();
        Verify(Invoke(window, "ReadTask", typed) is true && typed.Due == new DateTime(2030, 4, 5, 9, 17, 0) && typed.Minutes == 15,
            "valid manual date commits without requiring focus loss");
        dateText.Text = "不是日期";
        var rejected = new Entry();
        Verify(Invoke(window, "ReadTask", rejected) is false && rejected.Due is null,
            "invalid manual date is rejected rather than saving stale selected date");
        dateText.Text = "2030/4/5";
        Verify(Invoke(window, "ReadTask", new Entry()) is true, "correcting invalid date restores validation");
        dateText.Text = "   ";
        time.Text = "25:99";
        Invoke(window, "SaveClick", window, new RoutedEventArgs());
        Verify(existing.Due is null && existing.Minutes is null && !existing.Sent && reminder.SelectedIndex == 0 &&
            store.Load().Single(saved => saved.Name == card.Name).Items.Single(saved => saved.Name == existing.Name).Due is null,
            "blank date clears deadline and reminder at save regardless of unused time text");
        OpenTaskDrawer(window, existing);
        date.SelectedDate = new DateTime(2030, 6, 7);
        time.Text = "11:23";
        reminder.SelectedIndex = 2;
        Invoke(window, "SaveClick", window, new RoutedEventArgs());
        Verify(existing.Due == new DateTime(2030, 6, 7, 11, 23, 0) && existing.Minutes == 5,
            "selecting date automatically enables deadline when saved");
        OpenTaskDrawer(window, existing);
        dateText.Text = "2031/8/9";
        Invoke(window, "Cancel", window, new RoutedEventArgs());
        OpenTaskDrawer(window, existing);
        var afterTypedCancel = new Entry();
        Verify(Invoke(window, "ReadTask", afterTypedCancel) is true && afterTypedCancel.Due == existing.Due &&
            date.SelectedDate == new DateTime(2030, 6, 7) && existing.Due == new DateTime(2030, 6, 7, 11, 23, 0),
            "canceling typed date keeps existing deadline unchanged");
    }

    private static void VerifyContentScrolling(Window window, Card card, Dispatcher dispatcher, string directory)
    {
        var savedItems = card.Items.ToList();
        double savedHeight = window.Height;
        int savedTheme = card.Theme;
        var list = Control<ScrollViewer>(window, "ListScroll");
        var form = Control<ScrollViewer>(window, "FormScroll");
        foreach (int theme in new[] { 1, 2 })
        {
            Invoke(window, "Cancel", window, new RoutedEventArgs());
            card.Theme = theme;
            card.Items = Enumerable.Range(1, 80).Select(index => new Entry { Name = $"长列表合成待办 {index:D2}" }).ToList();
            window.Height = savedHeight;
            Invoke(window, "ApplyTheme", true);
            Drain(dispatcher, window);
            VerifyScrollViewer(window, list, dispatcher, $"list theme {theme}");
            Render(window, Path.Combine(directory, $"scroll-list-theme-{theme}.png"));
            card.Items.Clear();
            Invoke(window, "RenderItems");
            Drain(dispatcher, window);
            Verify(list.ComputedVerticalScrollBarVisibility == Visibility.Collapsed &&
                Math.Abs(((ScrollContentPresenter)list.Template.FindName("PART_ScrollContentPresenter", list)).ActualWidth - list.ActualWidth) < 1,
                "short task list hides scrollbar and reclaims its content width");
            window.Height = 320;
            Invoke(window, "Settings", true);
            Wait(dispatcher, 240);
            Drain(dispatcher, window);
            VerifyScrollViewer(window, form, dispatcher, $"settings theme {theme}");
            Render(window, Path.Combine(directory, $"scroll-settings-theme-{theme}.png"));
            object settingsContent = form.Content;
            form.Content = new TextBlock { Text = "短设置内容" };
            Drain(dispatcher, window);
            Verify(form.ComputedVerticalScrollBarVisibility == Visibility.Collapsed &&
                Math.Abs(((ScrollContentPresenter)form.Template.FindName("PART_ScrollContentPresenter", form)).ActualWidth - form.ActualWidth) < 1,
                "short drawer content hides scrollbar and reclaims its content width");
            form.Content = settingsContent;
        }
        Invoke(window, "Cancel", window, new RoutedEventArgs());
        card.Items = savedItems;
        card.Theme = savedTheme;
        window.Height = savedHeight;
        Invoke(window, "ApplyTheme", true);
        Console.WriteLine("Content scrolling checked with real WPF layout and programmatic wheel/key/drag events; physical hover/drag not tested.");
    }

    private static void VerifyScrollViewer(Window window, ScrollViewer viewer, Dispatcher dispatcher, string label)
    {
        var bar = (ScrollBar)viewer.Template.FindName("PART_VerticalScrollBar", viewer);
        var presenter = (ScrollContentPresenter)viewer.Template.FindName("PART_ScrollContentPresenter", viewer);
        var track = (Track)bar.Template.FindName("PART_Track", bar);
        var rail = (Border)bar.Template.FindName("Rail", bar);
        var grip = (Border)track.Thumb.Template.FindName("Grip", track.Thumb);
        Verify(ReferenceEquals(viewer.Style, window.Resources["ContentScrollViewer"]) &&
            ReferenceEquals(bar.Style, window.Resources["ContentScrollBar"]), $"{label}: actual viewer and scrollbar use scoped templates");
        Verify(viewer.ScrollableHeight > 0 && bar.IsVisible && viewer.ComputedVerticalScrollBarVisibility == Visibility.Visible,
            $"{label}: real overflowing content displays vertical scrollbar");
        Console.WriteLine($"{label}: bar={bar.ActualWidth:F1}, thumb-hit={track.Thumb.ActualWidth:F1}, viewer={viewer.ActualWidth:F1}, presenter={presenter.ActualWidth:F1}");
        Verify(Math.Abs(bar.ActualWidth - 12) < .1 && Math.Abs(track.Thumb.ActualWidth - 12) < .1 &&
            Math.Abs(viewer.ActualWidth - presenter.ActualWidth - 12) < 1, $"{label}: full 12 DIP hit area uses only 12 DIP content width");
        double expectedWidth = bar.IsMouseOver ? 6 : 4;
        Verify(Math.Abs(rail.ActualWidth - expectedWidth) < .81 && Math.Abs(grip.ActualWidth - expectedWidth) < .81 &&
            ((SolidColorBrush)grip.Background).Color == ((SolidColorBrush)window.Resources["Muted"]).Color &&
            ((SolidColorBrush)rail.Background).Color == ((SolidColorBrush)window.Resources["Line"]).Color,
            $"{label}: visible rail/thumb widths and current theme resources resolve in actual visuals");
        Verify(track.Thumb.Template.Triggers.OfType<DataTrigger>().Any(trigger => trigger.Setters.OfType<Setter>()
                .Any(setter => setter.TargetName == "Grip" && setter.Property == FrameworkElement.WidthProperty && Equals(setter.Value, 6d))) &&
            bar.Template.Triggers.OfType<Trigger>().Any(trigger => trigger.Property == UIElement.IsMouseOverProperty &&
                trigger.Setters.OfType<Setter>().Any(setter => setter.TargetName == "Rail" && Equals(setter.Value, 6d))),
            $"{label}: applied templates declare 6 DIP hover expansion");
        Console.WriteLine($"{label}: hit={bar.ActualWidth:F1}, rail={rail.ActualWidth:F1}, thumb={grip.ActualWidth:F1} DIP");
        viewer.ScrollToTop();
        Drain(dispatcher, window);
        viewer.RaiseEvent(new MouseWheelEventArgs(Mouse.PrimaryDevice, Environment.TickCount, -120) { RoutedEvent = Mouse.MouseWheelEvent });
        Drain(dispatcher, window);
        Verify(viewer.VerticalOffset > 0, $"{label}: routed mouse wheel scrolls content");
        viewer.ScrollToTop();
        Drain(dispatcher, window);
        viewer.RaiseEvent(new KeyEventArgs(Keyboard.PrimaryDevice, PresentationSource.FromVisual(window), Environment.TickCount, Key.PageDown)
            { RoutedEvent = Keyboard.KeyDownEvent });
        Drain(dispatcher, window);
        Verify(viewer.VerticalOffset > 0, $"{label}: routed PageDown key scrolls content");
        viewer.ScrollToTop();
        Drain(dispatcher, window);
        track.Thumb.RaiseEvent(new DragStartedEventArgs(0, 0) { RoutedEvent = Thumb.DragStartedEvent });
        track.Thumb.RaiseEvent(new DragDeltaEventArgs(0, 24) { RoutedEvent = Thumb.DragDeltaEvent });
        track.Thumb.RaiseEvent(new DragCompletedEventArgs(0, 24, false) { RoutedEvent = Thumb.DragCompletedEvent });
        Drain(dispatcher, window);
        Verify(viewer.VerticalOffset > 0, $"{label}: routed thumb drag updates viewer offset");
        viewer.ScrollToTop();
        Drain(dispatcher, window);
        ScrollBar.PageDownCommand.Execute(null, bar);
        Drain(dispatcher, window);
        Verify(viewer.VerticalOffset > 0, $"{label}: scrollbar paging command reaches viewer");
        viewer.ScrollToBottom();
        Drain(dispatcher, window);
        Verify(Math.Abs(viewer.VerticalOffset - viewer.ScrollableHeight) < 1, $"{label}: content end remains reachable");
    }

    private static IEnumerable<T> Visuals<T>(DependencyObject root) where T : DependencyObject
    {
        if (root is T match) yield return match;
        for (int index = 0; index < VisualTreeHelper.GetChildrenCount(root); index++)
            foreach (var child in Visuals<T>(VisualTreeHelper.GetChild(root, index))) yield return child;
    }

    private static void Wait(Dispatcher dispatcher, int milliseconds)
    {
        var frame = new DispatcherFrame();
        var timer = new DispatcherTimer(DispatcherPriority.Background, dispatcher) { Interval = TimeSpan.FromMilliseconds(milliseconds) };
        timer.Tick += (_, _) => { timer.Stop(); frame.Continue = false; };
        timer.Start();
        Dispatcher.PushFrame(frame);
    }

    private static void Render(UIElement element, string path)
    {
        var bitmap = new RenderTargetBitmap((int)Math.Ceiling(element.RenderSize.Width),
            (int)Math.Ceiling(element.RenderSize.Height), 96, 96, PixelFormats.Pbgra32);
        bitmap.Render(element);
        var encoder = new PngBitmapEncoder();
        encoder.Frames.Add(BitmapFrame.Create(bitmap));
        using var output = File.Create(path);
        encoder.Save(output);
    }

    private static Rect ScreenRect(FrameworkElement element) =>
        new(element.PointToScreen(new Point()), element.PointToScreen(new Point(element.ActualWidth, element.ActualHeight)));

    private static Window CreateCardWindow(Type windowType, Application desktop, Card card, double left, double top)
    {
        var window = (Window)CreateInternal(windowType, desktop, card);
        window.Left = left;
        window.Top = top;
        window.ShowInTaskbar = false;
        window.ShowActivated = false;
        window.Topmost = false;
        window.Show();
        return window;
    }

    private static object CreateInternal(Type type, params object[] arguments) =>
        Activator.CreateInstance(type, BindingFlags.Instance | BindingFlags.NonPublic,
            binder: null, args: arguments, culture: null)
        ?? throw new InvalidOperationException($"Could not create {type.Name}");

    private static void OpenTaskDrawer(Window window, Entry entry) => Invoke(window, "Edit", entry);

    private static object? Invoke(Window window, string name, params object[] arguments)
    {
        var method = window.GetType().GetMethod(name, BindingFlags.Instance | BindingFlags.NonPublic)
            ?? throw new MissingMethodException(window.GetType().Name, name);
        return method.Invoke(window, arguments);
    }

    private static void SetExiting(Type desktopType, Application desktop)
    {
        var exiting = desktopType.GetProperty("Exiting", BindingFlags.Instance | BindingFlags.NonPublic);
        exiting?.GetSetMethod(nonPublic: true)?.Invoke(desktop, [true]);
    }

    private static void ShutdownDesktop(Application desktop, int result)
    {
        if (result != 0) exitCode = result;
        desktop.Shutdown(result);
        if (!desktop.Dispatcher.HasShutdownStarted)
            desktop.Dispatcher.BeginInvokeShutdown(DispatcherPriority.Background);
    }

    private static T Control<T>(Window window, string name) where T : FrameworkElement =>
        window.FindName(name) as T ?? throw new InvalidOperationException($"Missing {name}");

    private static T? FindVisual<T>(DependencyObject root) where T : DependencyObject
    {
        if (root is T match) return match;
        int children = VisualTreeHelper.GetChildrenCount(root);
        for (int index = 0; index < children; index++)
        {
            var found = FindVisual<T>(VisualTreeHelper.GetChild(root, index));
            if (found is not null) return found;
        }
        return null;
    }

    private static void Drain(Dispatcher dispatcher, Window window)
    {
        window.ApplyTemplate();
        window.UpdateLayout();
        var frame = new DispatcherFrame();
        dispatcher.BeginInvoke(DispatcherPriority.ApplicationIdle,
            new Action(() => frame.Continue = false));
        Dispatcher.PushFrame(frame);
        window.ApplyTemplate();
        window.UpdateLayout();
    }

    private static void Verify(bool condition, string label)
    {
        if (!condition) throw new InvalidOperationException(label);
        checks++;
    }
}
