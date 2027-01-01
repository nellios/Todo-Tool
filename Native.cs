using Microsoft.Win32;
using System.Runtime.InteropServices;
using System.Windows.Interop;
using System.Text;

namespace Todo;

public readonly record struct WorkArea(int Left, int Top, int Width, int Height, double Scale)
{
    public int Pixels(double value) => (int)Math.Round(value * Scale);
    public int Right => Left + Width;
    public int Bottom => Top + Height;
}

internal static class Native
{
    private const string Personalize = @"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
    private const string Run = @"Software\Microsoft\Windows\CurrentVersion\Run";
    private const string RunName = "TodoTool.Desktop";
    private const uint NoSize = 1, NoMove = 2, NoOrder = 4, NoActivate = 16;
    private static readonly uint TaskbarCreated = RegisterWindowMessage("TaskbarCreated");
    private static readonly DependencyProperty HookReference = DependencyProperty.RegisterAttached(
        "HookReference", typeof(HwndSourceHook), typeof(Native));

    internal static bool Dark => Read(Personalize, "AppsUseLightTheme") is 0;
    internal static bool Effects => !SystemParameters.HighContrast && Read(Personalize, "EnableTransparency") is not 0;
    internal static bool StartsAtLogin => Read(@"HKEY_CURRENT_USER\" + Run, RunName) is string;

    private static object? Read(string path, string name)
    {
        try { return Registry.GetValue(path, name, null); }
        catch (Exception error) when (error is UnauthorizedAccessException or System.Security.SecurityException or System.IO.IOException)
        {
            return null;
        }
    }

    internal static bool SetStartup(bool enabled)
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(Run, true);
            if (key == null) return false;
            if (enabled) key.SetValue(RunName, $"\"{Environment.ProcessPath}\"");
            else key.DeleteValue(RunName, false);
            return true;
        }
        catch (Exception error) when (error is UnauthorizedAccessException or System.Security.SecurityException or System.IO.IOException)
        {
            return false;
        }
    }

    private static nint Handle(Window window) => new WindowInteropHelper(window).EnsureHandle();

    internal static bool Backdrop(Window window, bool dark, bool effects)
    {
        nint handle = Handle(window);
        int mode = dark ? 1 : 0;
        int round = 2;
        int material = effects ? 3 : 1;
        DwmSetWindowAttribute(handle, 20, ref mode, 4);
        DwmSetWindowAttribute(handle, 33, ref round, 4);
        return DwmSetWindowAttribute(handle, 38, ref material, 4) == 0 && effects;
    }

    internal static void StyleMenu(nint handle, bool dark)
    {
        int mode = dark ? 1 : 0;
        int round = 2;
        DwmSetWindowAttribute(handle, 20, ref mode, 4);
        DwmSetWindowAttribute(handle, 33, ref round, 4);
    }

    [StructLayout(LayoutKind.Sequential)]
    internal struct Bounds
    {
        public int Left, Top, Right, Bottom;
        public readonly int Width => Right - Left;
        public readonly int Height => Bottom - Top;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct MonitorInfo
    {
        internal int Size;
        internal Bounds Screen, Work;
        internal int Flags;
    }

    internal static Bounds Rect(Window window)
    {
        GetWindowRect(Handle(window), out var rect);
        return rect;
    }

    internal static WorkArea Area(int? left, int? top, double width, double height)
    {
        var rect = new Bounds { Left = left ?? 0, Top = top ?? 0 };
        rect.Right = rect.Left + (int)width;
        rect.Bottom = rect.Top + (int)height;
        return Area(rect);
    }

    internal static WorkArea Area(Bounds rect)
    {
        var monitor = MonitorFromRect(ref rect, 2);
        var info = new MonitorInfo { Size = Marshal.SizeOf<MonitorInfo>() };
        GetMonitorInfo(monitor, ref info);
        GetDpiForMonitor(monitor, 0, out uint dpi, out _);
        Bounds work = info.Work;
        return new(work.Left, work.Top, work.Width, work.Height, dpi == 0 ? 1 : dpi / 96d);
    }

    internal static void Place(Window window, int left, int top, int width, int height)
    {
        SetWindowPos(Handle(window), 0, left, top, width, height, NoActivate | NoOrder);
    }

    internal static void Layer(Window window, bool pinned)
    {
        window.Topmost = pinned;
        if (!pinned) SetWindowPos(Handle(window), 1, 0, 0, 0, 0, NoActivate | NoMove | NoSize);
    }

    internal static void Restore(Window window, bool pinned)
    {
        if (!window.IsVisible) return;
        var handle = Handle(window);
        if (IsIconic(handle))
        {
            ShowWindow(handle, 4);
            Layer(window, pinned);
        }
        if (pinned) return;
        var above = GetWindow(handle, 3);
        if (above == 0) return;
        var name = new StringBuilder(32);
        GetClassName(above, name, name.Capacity);
        if (name.ToString() is "Progman" or "WorkerW" && IsWindowVisible(above))
            SetWindowPos(handle, GetWindow(above, 3), 0, 0, 0, 0, NoActivate | NoMove | NoSize);
    }

    internal static void Hook(Window window, Func<bool> pinned, Action changed, Action<bool>? moveSize = null)
    {
        var source = HwndSource.FromHwnd(Handle(window));
        HwndSourceHook hook = (nint handle, int message, nint parameter, nint data, ref bool handled) =>
        {
            const int PositionChanging = 0x46, EnterMoveSize = 0x231, ExitMoveSize = 0x232;
            const int DisplayChanged = 0x7e, SettingsChanged = 0x1a;
            if (message == PositionChanging && !pinned() && window.IsVisible)
            {
                int flagsOffset = IntPtr.Size * 2 + 16;
                int flags = Marshal.ReadInt32(data, flagsOffset);
                if ((flags & NoActivate) == 0) Marshal.WriteInt32(data, flagsOffset, flags | (int)NoOrder);
            }
            if (message == EnterMoveSize) moveSize?.Invoke(true);
            if (message == ExitMoveSize && moveSize != null) window.Dispatcher.InvokeAsync(() => moveSize(false));
            if (message == DisplayChanged || message == SettingsChanged || message == TaskbarCreated)
                changed();
            return 0;
        };
        window.SetValue(HookReference, hook);
        source.AddHook(hook);
    }

    [DllImport("user32")] private static extern bool SetWindowPos(nint handle, nint after, int left, int top, int width, int height, uint flags);
    [DllImport("user32")] private static extern bool GetWindowRect(nint handle, out Bounds rect);
    [DllImport("user32")] private static extern nint MonitorFromRect(ref Bounds rect, uint flags);
    [DllImport("user32", CharSet = CharSet.Unicode)] private static extern bool GetMonitorInfo(nint monitor, ref MonitorInfo info);
    [DllImport("shcore")] private static extern int GetDpiForMonitor(nint monitor, int type, out uint horizontal, out uint vertical);
    [DllImport("dwmapi")] private static extern int DwmSetWindowAttribute(nint window, int attribute, ref int value, int size);
    [DllImport("user32")] private static extern bool IsIconic(nint window);
    [DllImport("user32")] private static extern bool IsWindowVisible(nint window);
    [DllImport("user32")] private static extern bool ShowWindow(nint window, int command);
    [DllImport("user32")] private static extern nint GetWindow(nint window, uint direction);
    [DllImport("user32", CharSet = CharSet.Unicode)] private static extern int GetClassName(nint window, StringBuilder name, int length);
    [DllImport("user32", CharSet = CharSet.Unicode)] private static extern uint RegisterWindowMessage(string message);
}
