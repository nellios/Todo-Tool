using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text.Json;
using System.Threading;
using System.Windows.Media.Imaging;
using Forms = System.Windows.Forms;

namespace Todo;

internal sealed partial class Desktop
{
    private static int RunBundleSmoke(string[] args)
    {
        if (args.Length != 3 || !Guid.TryParseExact(args[1], "N", out var identifier) ||
            args[2] is not ("write" or "read")) return 2;
        string phase = args[2];
        string directory = Path.Combine(Path.GetTempPath(), "Todo-BundleSmoke-" + identifier.ToString("N"));
        string marker = Path.Combine(directory, "smoke-owner.txt");
        string report = Path.Combine(directory, phase + ".json");
        try
        {
            using var single = new Mutex(true, @"Local\TodoTool.BundleSmoke." + identifier.ToString("N"), out bool first);
            if (!first) return 3;
            if (phase == "write")
            {
                if (Directory.Exists(directory)) return 4;
                Directory.CreateDirectory(directory);
                File.WriteAllText(marker, identifier.ToString("N"));
            }
            if (!File.Exists(marker) || File.ReadAllText(marker) != identifier.ToString("N") ||
                (File.GetAttributes(directory) & FileAttributes.ReparsePoint) != 0) return 4;
            string database = Path.Combine(directory, "smoke.db");
            if (phase == "read" && !File.Exists(database)) return 4;
            using var store = new Store(database);
            if (phase == "write") store.Save([new Card { Name = "单文件隔离卡片", Theme = 1, Pinned = false }]);
            var desktop = new Desktop(store) { isolatedSmoke = true };
            var timer = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(600) };
            void Fail(Exception error)
            {
                File.WriteAllText(report, JsonSerializer.Serialize(new { ok = false, phase, error = error.ToString() }));
                timer.Stop();
                desktop.Exiting = true;
                desktop.Shutdown(1);
            }
            timer.Tick += (_, _) =>
            {
                timer.Stop();
                try
                {
                    var card = desktop.cards.Single();
                    var window = desktop.windows.Single();
                    if (!window.IsVisible || !window.IsLoaded) throw new InvalidOperationException("WPF card did not load");
                    var quick = (TextBox)window.FindName("Quick");
                    if (phase == "write")
                    {
                        card.Name = "单文件重启验证";
                        card.Items.Add(new Entry { Name = "隔离持久化任务", Star = true });
                        quick.Text = "隔离持久化草稿";
                        window.ApplyTheme(true);
                    }
                    if (card.Name != "单文件重启验证" || card.Draft != "隔离持久化草稿" ||
                        quick.Text != card.Draft || card.Items.Count != 1 || card.Items[0].Name != "隔离持久化任务" ||
                        !card.Items[0].Star || card.Items[0].Due != null)
                        throw new InvalidDataException("Isolated card, draft or task did not survive normal save/restart");
                    window.UpdateLayout();
                    if (((StackPanel)window.FindName("Rows")).Children.Count != 1)
                        throw new InvalidOperationException("Persisted task did not render");
                    var bitmap = new RenderTargetBitmap((int)Math.Ceiling(window.ActualWidth),
                        (int)Math.Ceiling(window.ActualHeight), 96, 96, System.Windows.Media.PixelFormats.Pbgra32);
                    bitmap.Render(window);
                    int commands = 0;
                    using (var popup = new TrayMenu(() => commands++, () => commands++, () => commands++,
                        () => commands++, () => commands++))
                    {
                        var work = Forms.Screen.PrimaryScreen!.WorkingArea;
                        popup.Show(new System.Drawing.Point(work.Left + 50, work.Top + 50));
                        popup.Refresh();
                        ((Forms.ToolStripMenuItem)popup.Items[0]).PerformClick();
                        if (commands != 1 || popup.Visible) throw new InvalidOperationException("Bundled WinForms menu failed");
                    }
                    using var process = Process.GetCurrentProcess();
                    var modules = process.Modules.Cast<ProcessModule>().ToArray();
                    string? coreClr = modules.FirstOrDefault(module =>
                        string.Equals(module.ModuleName, "coreclr.dll", StringComparison.OrdinalIgnoreCase))?.FileName;
                    string ModulePath(string name) => modules.FirstOrDefault(module =>
                        string.Equals(module.ModuleName, name, StringComparison.OrdinalIgnoreCase))?.FileName
                        ?? throw new InvalidOperationException("Native module did not load: " + name);
                    File.WriteAllText(report, JsonSerializer.Serialize(new
                    {
                        ok = true, phase, executable = Environment.ProcessPath, workingDirectory = Environment.CurrentDirectory,
                        database, framework = RuntimeInformation.FrameworkDescription,
                        coreClr, runtimeHost = process.MainModule!.FileName, coreClrInHost = coreClr == null,
                        wpfNative = ModulePath("wpfgfx_cor3.dll"),
                        sqlite = ModulePath("winsqlite3.dll"), forms = typeof(Forms.ContextMenuStrip).Assembly.GetName().Name,
                        renderedTasks = 1, commands, isolatedMutex = true, notificationsEnabled = false
                    }));
                    desktop.Quit();
                    if (!desktop.Exiting) throw new IOException("Normal exit could not save isolated state");
                }
                catch (Exception error) { Fail(error); }
            };
            desktop.Startup += (_, _) => timer.Start();
            desktop.DispatcherUnhandledException += (_, eventArgs) =>
            {
                eventArgs.Handled = true;
                Fail(eventArgs.Exception);
            };
            return desktop.Run();
        }
        catch (Exception error)
        {
            if (File.Exists(marker) && (File.GetAttributes(directory) & FileAttributes.ReparsePoint) == 0)
                File.WriteAllText(report, JsonSerializer.Serialize(new { ok = false, phase, error = error.ToString() }));
            return 1;
        }
    }
}
