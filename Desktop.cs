using System.IO;
using System.Threading;
using Forms = System.Windows.Forms;
using Drawing = System.Drawing;
using System.Runtime.InteropServices;

namespace Todo;

internal sealed class Desktop : Application
{
    private readonly Store store;
    private readonly List<Card> cards;
    private readonly List<CardWindow> windows = [];
    private readonly List<OverflowTab> overflowTabs = [];
    private readonly Forms.NotifyIcon tray = new();
    private readonly Forms.ContextMenuStrip menu = new();
    private readonly DispatcherTimer saveDelay = new() { Interval = TimeSpan.FromMilliseconds(350) };
    private readonly DispatcherTimer layoutDelay = new() { Interval = TimeSpan.FromMilliseconds(250) };
    private readonly DispatcherTimer clock = new() { Interval = TimeSpan.FromSeconds(1) };
    private bool saveFailed;
    private int ticks;
    private long nextAlert;
    private CardWindow? recent;
    internal bool Exiting { get; private set; }
    internal bool MenuOpen => menu.Visible || overflowTabs.Any(tab => tab.MenuOpen);

    [STAThread]
    public static int Main()
    {
        if (!OperatingSystem.IsWindowsVersionAtLeast(10, 0, 22000))
        {
            MessageBox.Show("请在 Windows 11 上运行 Todo。", "Todo");
            return 1;
        }
        using var single = new Mutex(true, @"Local\TodoTool.Desktop.V6", out bool first);
        if (!first) return 0;
        try
        {
            string folder = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            using var store = new Store(Path.Combine(folder, "Todo-Tool", "todo.db"));
            return new Desktop(store).Run();
        }
        catch (Exception error) when (error is IOException or UnauthorizedAccessException or System.Text.Json.JsonException or InvalidDataException)
        {
            MessageBox.Show("无法读取待办，请检查本地数据库和目录权限。", "Todo");
            return 1;
        }
    }

    internal Desktop(Store database)
    {
        ShutdownMode = ShutdownMode.OnExplicitShutdown;
        store = database;
        cards = store.Load();
        saveDelay.Tick += (_, _) => Save();
        layoutDelay.Tick += (_, _) =>
        {
            layoutDelay.Stop();
            foreach (var window in windows)
            {
                window.ApplyTheme();
                window.ApplyLayer();
            }
            Arrange();
            QueueSave();
        };
        clock.Tick += (_, _) => Tick();
    }

    protected override void OnStartup(StartupEventArgs args)
    {
        base.OnStartup(args);
        tray.Icon = TrayIcon();
        tray.Text = "Todo · 桌面待办";
        menu.Items.Add("显示全部", null, (_, _) => ShowAll());
        menu.Items.Add("隐藏全部", null, (_, _) => HideAll());
        menu.Items.Add(new Forms.ToolStripSeparator());
        menu.Items.Add("新建卡片", null, (_, _) => OpenSettings(true));
        menu.Items.Add("卡片设置", null, (_, _) => OpenSettings(false));
        menu.Items.Add(new Forms.ToolStripSeparator());
        menu.Items.Add("退出", null, (_, _) => Quit());
        tray.ContextMenuStrip = menu;
        tray.DoubleClick += (_, _) => ShowAll();
        tray.Visible = true;
        foreach (var card in cards) Create(card);
        Arrange();
        ShowAll();
        Save();
        clock.Start();
    }

    private static Drawing.Icon TrayIcon()
    {
        using var image = new Drawing.Bitmap(32, 32);
        using var graphics = Drawing.Graphics.FromImage(image);
        graphics.SmoothingMode = Drawing.Drawing2D.SmoothingMode.AntiAlias;
        graphics.FillEllipse(Drawing.Brushes.RoyalBlue, 0, 0, 31, 31);
        using var pen = new Drawing.Pen(Drawing.Color.White, 3.5f)
        {
            StartCap = Drawing.Drawing2D.LineCap.Round, EndCap = Drawing.Drawing2D.LineCap.Round,
            LineJoin = Drawing.Drawing2D.LineJoin.Round
        };
        graphics.DrawLines(pen, new Drawing.Point[] { new(7, 16), new(13, 22), new(24, 10) });
        nint handle = image.GetHicon();
        try { return (Drawing.Icon)Drawing.Icon.FromHandle(handle).Clone(); }
        finally { DestroyIcon(handle); }
    }

    [DllImport("user32")] private static extern bool DestroyIcon(nint icon);

    private CardWindow Create(Card model)
    {
        var window = new CardWindow(this, model);
        windows.Add(window);
        window.Activated += (_, _) => recent = window;
        return window;
    }

    internal void Add(Card model, CardWindow source)
    {
        var area = source.Area;
        int offset = area.Pixels(36);
        model.Left = source.Model.Left + offset;
        model.Top = source.Model.Top + offset;
        if (model.Left + area.Pixels(model.Width) > area.Right) model.Left = source.Model.Left - offset;
        if (model.Top + area.Pixels(model.Height) > area.Bottom) model.Top = source.Model.Top - offset;
        cards.Add(model);
        recent = Create(model);
        Arrange();
        recent.ShowCard();
        Save();
    }

    private void ShowAll()
    {
        foreach (var window in windows) window.ShowCard();
    }

    private void HideAll()
    {
        foreach (var tab in overflowTabs) tab.CloseMenu();
        foreach (var window in windows) window.Conceal();
    }

    private void OpenSettings(bool create)
    {
        var host = recent ?? windows[0];
        host.ShowCard();
        host.Activate();
        host.Settings(create);
    }

    internal void QueueLayout()
    {
        layoutDelay.Stop();
        layoutDelay.Start();
    }

    internal void Arrange()
    {
        foreach (var tab in overflowTabs) tab.Retire();
        overflowTabs.Clear();
        foreach (var window in windows.Where(window => !window.Docked)) window.Position(window.Area, null);
        var groups = windows.Where(window => window.Docked).GroupBy(window => (window.Area, window.Model.Edge));
        foreach (var group in groups)
        {
            var ordered = group.OrderBy(window => window.Model.Anchor).ToArray();
            var (area, edge) = group.Key;
            var slots = DockLayout.Arrange(area, edge, ordered.Select(window => window.Model.Anchor).ToArray());
            var overflow = DockLayout.OverflowGroups(ordered, slots.Length, window => window.Model.Pinned).ToArray();
            int singles = slots.Length - overflow.Length;
            for (int index = 0; index < singles; index++)
                ordered[index].Position(area, slots[index], overflow.Length > 0);

            int next = singles;
            foreach (var members in overflow)
            {
                var slot = slots[next++];
                if (members.Length == 1)
                {
                    members[0].Position(area, slot, true);
                    continue;
                }
                var tab = new OverflowTab(this, members, area, edge, slot);
                overflowTabs.Add(tab);
                foreach (var window in members) window.Position(area, slot, true, tab);
                tab.Refresh();
            }
        }
    }

    internal void QueueSave()
    {
        saveDelay.Stop();
        saveDelay.Start();
    }

    internal bool Save()
    {
        saveDelay.Stop();
        try
        {
            store.Save(cards);
            saveFailed = false;
            tray.Text = "Todo · 桌面待办";
            return true;
        }
        catch (IOException)
        {
            tray.Text = "Todo · 保存失败，将自动重试";
            if (!saveFailed) tray.ShowBalloonTip(5000, "Todo · 保存失败", "请检查本地存储空间，稍后将自动重试。", Forms.ToolTipIcon.Warning);
            saveFailed = true;
            return false;
        }
    }

    private void Tick()
    {
        ticks++;
        foreach (var window in windows) window.Pulse(ticks % 10 == 0);
        foreach (var tab in overflowTabs) Native.Restore(tab, tab.Topmost);
        if (saveFailed && ticks % 5 == 0) Save();
        if (Environment.TickCount64 < nextAlert) return;
        DateTime now = DateTime.Now;
        foreach (var card in cards)
        {
            var item = card.Items.FirstOrDefault(item => item.Ready(now));
            if (item == null) continue;
            tray.ShowBalloonTip(6000, "Todo · " + card.Name, item.Name + "\n" + item.Timing(), Forms.ToolTipIcon.Info);
            item.Sent = true;
            Save();
            nextAlert = Environment.TickCount64 + 7000;
            break;
        }
    }

    private void Quit()
    {
        if (!Save()) return;
        Exiting = true;
        Shutdown();
    }

    protected override void OnSessionEnding(SessionEndingCancelEventArgs args)
    {
        Save();
        Exiting = true;
        base.OnSessionEnding(args);
    }

    protected override void OnExit(ExitEventArgs args)
    {
        Exiting = true;
        clock.Stop();
        layoutDelay.Stop();
        saveDelay.Stop();
        tray.Visible = false;
        tray.Icon?.Dispose();
        tray.Dispose();
        menu.Dispose();
        base.OnExit(args);
    }
}
