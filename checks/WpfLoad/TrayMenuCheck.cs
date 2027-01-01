using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Threading;
using Todo;
using Drawing = System.Drawing;
using Forms = System.Windows.Forms;

internal static partial class WpfLoad
{
    private sealed record MenuText(Drawing.Rectangle Bounds, Forms.TextFormatFlags Flags, Drawing.Color Ink);

    private static void VerifyTrayMenu(Window window, Dispatcher dispatcher, string directory)
    {
        bool dark = false;
        bool contrast = false;
        var counts = new int[5];
        var menuType = typeof(Card).Assembly.GetType("Todo.TrayMenu", true)!;
        using var menu = (Forms.ContextMenuStrip)CreateInternal(menuType,
            (Action)(() => counts[0]++), (Action)(() => counts[1]++), (Action)(() => counts[2]++),
            (Action)(() => counts[3]++), (Action)(() => counts[4]++), (Func<bool>)(() => dark), (Func<bool>)(() => contrast));
        var commands = menu.Items.OfType<Forms.ToolStripMenuItem>().ToArray();
        Verify(commands.Select(item => item.Text).SequenceEqual(new[] { "显示全部", "隐藏全部", "新建卡片", "卡片设置", "退出" }) &&
            menu.Items.Count == 7 && menu.Items[2] is Forms.ToolStripSeparator && menu.Items[5] is Forms.ToolStripSeparator,
            "tray menu preserves all five commands and separator positions");
        var work = Forms.Screen.PrimaryScreen!.WorkingArea;
        var anchor = new Drawing.Point(work.Left + 50, work.Top + 50);
        menu.Show(anchor);
        int monitorDpi = menu.DeviceDpi;
        var systemFont = menu.Font;
        var glyphHeights = new Dictionary<int, int>();
        var samples = new Dictionary<Forms.ToolStripItem, MenuText>();
        menu.Renderer.RenderItemText += (_, args) =>
        {
            if (args.Text == args.Item.Text) samples[args.Item] = new(args.TextRectangle, args.TextFormat, args.TextColor);
        };
        menu.Close();
        foreach (bool theme in new[] { false, true })
        {
            dark = theme;
            foreach (int dpi in new[] { 120, 144, 192 })
            {
                foreach (string state in new[] { "normal", "selected", "disabled" })
                {
                    commands[1].Enabled = state != "disabled";
                    using var simulatedFont = new Drawing.Font(systemFont.FontFamily, systemFont.SizeInPoints * dpi / monitorDpi, systemFont.Style);
                    menu.Show(anchor);
                    SetMenuDpi(menu, dpi);
                    menu.Font = simulatedFont;
                    menu.PerformLayout();
                    if (state == "selected") commands[0].Select();
                    menu.Refresh();
                    Drain(dispatcher, window);
                    Console.WriteLine($"Menu {dpi} {state}: DPI={menu.DeviceDpi}, font={menu.Font.SizeInPoints}, popup={menu.Size}, rows={string.Join(",", commands.Select(item => item.Size))}");
                    Verify(menu.DeviceDpi == dpi && work.Contains(menu.Bounds), "real popup handles simulated DPI and remains within work area");
                    Verify(Math.Abs(menu.Font.SizeInPoints - systemFont.SizeInPoints * dpi / monitorDpi) < .01,
                        "simulated monitor font compensation is stable across themes, states and repeated openings");
                    Verify(menu.AutoClose && menu.DropShadowEnabled && commands.All(item => item.AutoSize &&
                        item.Height >= Math.Round(32 * dpi / 96d)), "menu keeps native dismissal and automatic DPI-aware row sizing");
                    Verify(commands.All(item => Math.Abs(item.Width - menu.ClientSize.Width) <= 2),
                        "each command hit rectangle spans the full popup width");
                    Verify(menu.AccessibilityObject.Role == Forms.AccessibleRole.MenuPopup &&
                        commands.All(item => item.AccessibilityObject.Role == Forms.AccessibleRole.MenuItem &&
                            item.AccessibilityObject.Name == item.Text), "menu retains framework accessibility roles and Chinese names");
                    using var bitmap = new Drawing.Bitmap(menu.Width, menu.Height);
                    using (var graphics = Drawing.Graphics.FromImage(bitmap))
                        graphics.CopyFromScreen(menu.Location, Drawing.Point.Empty, menu.Size);
                    string filename = $"tray-win11-{(theme ? "dark" : "light")}-{dpi}-{state}.png";
                    bitmap.Save(Path.Combine(directory, filename));
                    Verify(bitmap.GetPixel(menu.Width / 2, (int)Math.Round(4 * dpi / 96d)).ToArgb() == menu.BackColor.ToArgb(),
                        "actual popup pixels use the requested system-theme palette");
                    foreach (var command in commands)
                    {
                        var sample = samples[command];
                        Verify(sample.Bounds.Y == 0 && sample.Bounds.Height == command.Height &&
                            sample.Flags.HasFlag(Forms.TextFormatFlags.VerticalCenter),
                            "GDI text uses the full actual command height instead of the old font-height rectangle");
                        var glyphs = MenuGlyphBounds(bitmap, command.Bounds, sample);
                        int above = glyphs.Top - command.Bounds.Top;
                        int below = command.Bounds.Bottom - glyphs.Bottom;
                        if (state == "normal") glyphHeights[dpi] = glyphs.Height;
                        Console.WriteLine($"Tray {(theme ? "dark" : "light")} {dpi} {state} {command.Text}: row={command.Height}, glyph={glyphs.Height}, above={above}, below={below}, text={sample.Bounds}");
                        Verify(above > 0 && below > 0 && Math.Abs(above - below) <= Math.Ceiling(3 * dpi / 96d),
                            "actual Chinese ink is vertically centered within font-baseline tolerance of 3 DIP");
                        var required = Forms.TextRenderer.MeasureText(command.Text, menu.Font,
                            new Drawing.Size(int.MaxValue, command.Height), sample.Flags);
                        Verify(glyphs.Left > command.Bounds.Left && glyphs.Right < command.Bounds.Left + sample.Bounds.Right &&
                            required.Width <= sample.Bounds.Width,
                            "actual Chinese ink fits horizontally without clipping");
                        using var clipped = new Drawing.Region(command.Bounds);
                        clipped.Exclude(menu.Region!);
                        using var graphics = Drawing.Graphics.FromImage(bitmap);
                        Verify(clipped.IsEmpty(graphics), "panel rounding never clips any command hit rectangle");
                    }
                    var selected = commands[0].Bounds;
                    var fill = bitmap.GetPixel(selected.Left + (int)Math.Round(8 * dpi / 96d), selected.Top + selected.Height / 2);
                    Verify((fill.ToArgb() != menu.BackColor.ToArgb()) == (state == "selected"),
                        "selected command has a rounded fill and normal command retains panel color");
                    if (state == "disabled")
                    {
                        commands[1].PerformClick();
                        Verify(counts.All(count => count == 0), "disabled tray command never dispatches");
                    }
                    ProcessMenuKey(menu, Forms.Keys.Escape);
                    Verify(!menu.Visible, "programmatic Escape dismisses the real popup");
                    menu.Font = systemFont;
                }
            }
        }
        commands[1].Enabled = true;
        Verify(glyphHeights[192] > glyphHeights[144] && glyphHeights[144] > glyphHeights[120],
            "simulated DPI captures scale actual Chinese glyph pixels as well as menu rows");
        foreach (var corner in new[] { work.Location, new Drawing.Point(work.Right - 1, work.Top),
            new Drawing.Point(work.Left, work.Bottom - 1), new Drawing.Point(work.Right - 1, work.Bottom - 1) })
        {
            menu.Show(corner);
            SetMenuDpi(menu, monitorDpi);
            Drain(dispatcher, window);
            Verify(work.Contains(menu.Bounds), "Win11 styled popup remains reachable at all four work-area corners");
            menu.Close();
        }
        contrast = true;
        menu.Show(anchor);
        Verify(menu.Renderer.GetType() == typeof(Forms.ToolStripSystemRenderer) && menu.Region is null &&
            menu.BackColor == Drawing.SystemColors.Menu && menu.ForeColor == Drawing.SystemColors.MenuText,
            "injected high-contrast preference restores system renderer, system colors and unclipped outline");
        menu.Close();
        contrast = false;
        for (int index = 0; index < commands.Length; index++)
        {
            menu.Show(anchor);
            commands[index].PerformClick();
            Verify(counts[index] == 1 && counts.Sum() == index + 1, "each tray command invokes its fake action exactly once");
            Drain(dispatcher, window);
            Verify(!menu.Visible, "command dispatch closes the real popup");
        }
        menu.Show(anchor);
        commands[0].Select();
        ProcessMenuKey(menu, Forms.Keys.Down);
        Verify(commands[1].Selected, "framework Down navigation selects next command");
        ProcessMenuKey(menu, Forms.Keys.Up);
        Verify(commands[0].Selected, "framework Up navigation selects previous command");
        ProcessMenuKey(menu, Forms.Keys.Enter);
        Verify(counts[0] == 2 && counts.Sum() == 6 && !menu.Visible, "Enter invokes one fake action and dismisses popup");
        Console.WriteLine($"Tray monitor DPI={monitorDpi}; 120/144/192 use synthetic framework DPI messages plus font compensation on this monitor, not physical monitor changes.");
        Console.WriteLine("High-contrast branch uses an injected preference; OS contrast settings and physical mouse/keyboard were not changed or tested.");
    }

    private static Drawing.Rectangle MenuGlyphBounds(Drawing.Bitmap bitmap, Drawing.Rectangle row, MenuText sample)
    {
        int left = bitmap.Width, top = bitmap.Height, right = -1, bottom = -1;
        for (int pixelY = row.Top; pixelY < row.Bottom; pixelY++)
        {
            for (int pixelX = row.Left + sample.Bounds.Left; pixelX < Math.Min(row.Right, row.Left + sample.Bounds.Right); pixelX++)
            {
                var color = bitmap.GetPixel(pixelX, pixelY);
                if (Math.Abs(color.R - sample.Ink.R) + Math.Abs(color.G - sample.Ink.G) + Math.Abs(color.B - sample.Ink.B) > 45) continue;
                left = Math.Min(left, pixelX);
                top = Math.Min(top, pixelY);
                right = Math.Max(right, pixelX);
                bottom = Math.Max(bottom, pixelY);
            }
        }
        if (right < left || bottom < top) throw new InvalidOperationException("No actual text ink found in popup screenshot");
        return Drawing.Rectangle.FromLTRB(left, top, right + 1, bottom + 1);
    }

    private static void ProcessMenuKey(Forms.ContextMenuStrip menu, Forms.Keys key) =>
        menu.GetType().GetMethod("ProcessDialogKey", BindingFlags.Instance | BindingFlags.NonPublic)!.Invoke(menu, [key]);

    private static void SetMenuDpi(Forms.ContextMenuStrip menu, int dpi)
    {
        SendMenuMessage(menu.Handle, 0x2e2, dpi, 0);
        SendMenuMessage(menu.Handle, 0x2e3, 0, 0);
    }

    [DllImport("user32.dll", EntryPoint = "SendMessageW")]
    private static extern nint SendMenuMessage(nint handle, uint message, nint parameter, nint data);
}
