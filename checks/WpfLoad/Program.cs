using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Media;
using System.Windows.Threading;
using Todo;

internal static class WpfLoad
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
                Verify(timeWheelPopup.IsOpen && timeWheelPopup.PlacementTarget == timeField &&
                    timeWheelPopup.StaysOpen == false, "time wheel opened as a dismissible field popup");
                Verify(Math.Abs(timeWheelPopup.HorizontalOffset - (timeField.ActualWidth - 292) / 2) < 0.1,
                    "time wheel popup centers on the time field");
                Verify(Control<Grid>(taskWindow, "TimeWheelPanel").IsVisible, "popup time wheel grid loaded");
                var hourWheel = Control<ListBox>(taskWindow, "HourWheel");
                var minuteWheel = Control<ListBox>(taskWindow, "MinuteWheel");
                Verify(hourWheel.Items.Count == 28 && minuteWheel.Items.Count == 64,
                    "hour and minute wheel templates loaded");
                Verify(hourWheel.ItemContainerGenerator.ContainerFromIndex(2) is ListBoxItem &&
                    minuteWheel.ItemContainerGenerator.ContainerFromIndex(2) is ListBoxItem,
                    "hour and minute wheel item containers realized");

                var datePicker = Control<DatePicker>(taskWindow, "DateField");
                var dateFrame = Control<Border>(taskWindow, "DateFieldFrame");
                Verify(dateFrame.ActualWidth > 180 && datePicker.ActualWidth > 150,
                    "date field has its own full-width framed row");
                Console.WriteLine($"Date frame and picker widths: {dateFrame.ActualWidth:F1} / {datePicker.ActualWidth:F1} DIP");
                Verify(datePicker.SelectedDate == DateTime.Today,
                    "date field displays today while the deadline toggle is off");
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
                Console.WriteLine($"PASS {checks} STA WPF initialization checks");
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
