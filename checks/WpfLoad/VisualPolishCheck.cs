using System;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Todo;
using Drawing = System.Drawing;
using Forms = System.Windows.Forms;

internal static partial class WpfLoad
{
    private static void VerifyVisualPolish(Window window, Card card, Dispatcher dispatcher, Store store, string directory)
    {
        int savedTheme = card.Theme;
        int savedAlpha = card.Alpha;
        foreach (int theme in new[] { 1, 2 })
        {
            card.Theme = theme;
            Invoke(window, "ApplyTheme", true);
            Invoke(window, "Settings", true);
            Drain(dispatcher, window);
            var slider = Control<Slider>(window, "Alpha");
            var percent = Control<TextBlock>(window, "AlphaPercent");
            slider.BringIntoView();
            Wait(dispatcher, 240);
            var track = (Track)slider.Template.FindName("PART_Track", slider);
            Verify(ReferenceEquals(slider.Style, window.Resources["OpacitySlider"]) && track.Thumb.ActualWidth >= 24 &&
                track.Thumb.ActualHeight >= 29, "opacity slider uses the actual styled track with a generous thumb hit area");
            double percentWidth = percent.ActualWidth;
            foreach (int value in new[] { 40, 69, 98 })
            {
                slider.Value = value;
                Drain(dispatcher, window);
                Verify(percent.Text == $"{value}%" && Math.Abs(percent.ActualWidth - percentWidth) < .1,
                    "opacity percentage updates immediately in a fixed-width column");
                double ratio = (value - slider.Minimum) / (slider.Maximum - slider.Minimum);
                double fill = track.DecreaseRepeatButton.ActualWidth;
                double empty = track.IncreaseRepeatButton.ActualWidth;
                Verify(Math.Abs(fill - (fill + empty) * ratio) < 1.5, "opacity fill and thumb reflect minimum, middle and maximum values");
                double center = track.Thumb.TransformToAncestor(slider).Transform(new Point(track.Thumb.ActualWidth / 2, 0)).X;
                Console.WriteLine($"Opacity {value}: track={track.ActualWidth:F1}, slider={slider.ActualWidth:F1}, fill={fill:F1}, thumb-center={center:F1}");
                Verify(Math.Abs(center - fill - track.Thumb.ActualWidth / 2) < 1, "opacity thumb actual visual position matches progress fill");
                var visual = new DrawingVisual();
                using (DrawingContext drawing = visual.RenderOpen())
                    drawing.DrawRectangle(new VisualBrush(slider), null, new Rect(0, 0, slider.ActualWidth, slider.ActualHeight));
                foreach (int dpi in new[] { 96, 144, 192 })
                {
                    var bitmap = new RenderTargetBitmap((int)Math.Ceiling(slider.ActualWidth * dpi / 96d),
                        (int)Math.Ceiling(slider.ActualHeight * dpi / 96d), dpi, dpi, PixelFormats.Pbgra32);
                    bitmap.Render(visual);
                    Verify(bitmap.PixelWidth > 0 && bitmap.PixelHeight >= 32 * dpi / 96,
                        "opacity template renders at 100, 150 and 200 percent raster DPI");
                    if (value == 69 || dpi == 96)
                    {
                        var encoder = new PngBitmapEncoder();
                        encoder.Frames.Add(BitmapFrame.Create(bitmap));
                        string filename = dpi == 96 ? $"alpha-theme-{theme}-{value}.png" : $"alpha-theme-{theme}-{dpi}dpi.png";
                        using var output = File.Create(Path.Combine(directory, filename));
                        encoder.Save(output);
                    }
                }
                if (value == 69) Render(window, Path.Combine(directory, $"alpha-settings-theme-{theme}.png"));
            }
            window.Activate();
            slider.Focus();
            Drain(dispatcher, window);
            Verify(((Border)track.Thumb.Template.FindName("FocusRing", track.Thumb)).IsVisible, "keyboard focus has a visible opacity thumb ring");
            slider.Value = 69;
            slider.RaiseEvent(new KeyEventArgs(Keyboard.PrimaryDevice, PresentationSource.FromVisual(window), Environment.TickCount, Key.Right)
                { RoutedEvent = Keyboard.KeyDownEvent });
            Drain(dispatcher, window);
            Verify(slider.Value == 70 && percent.Text == "70%", "opacity arrow key changes value and percentage by one");
            Slider.IncreaseLarge.Execute(null, slider);
            Verify(slider.Value > 70, "opacity track paging command still changes value");
            slider.Value = 69;
            track.Thumb.RaiseEvent(new DragStartedEventArgs(0, 0) { RoutedEvent = Thumb.DragStartedEvent });
            track.Thumb.RaiseEvent(new DragDeltaEventArgs(12, 0) { RoutedEvent = Thumb.DragDeltaEvent });
            track.Thumb.RaiseEvent(new DragCompletedEventArgs(12, 0, false) { RoutedEvent = Thumb.DragCompletedEvent });
            Drain(dispatcher, window);
            Verify(slider.Value > 69 && percent.Text == $"{slider.Value:0}%", "opacity thumb routed drag updates value and text");
            slider.Value = 40;
            Slider.DecreaseSmall.Execute(null, slider);
            Verify(slider.Value == 40, "opacity minimum boundary is enforced");
            slider.Value = 98;
            Slider.IncreaseSmall.Execute(null, slider);
            Verify(slider.Value == 98, "opacity maximum boundary is enforced");
            Invoke(window, "Cancel", window, new RoutedEventArgs());
            Verify(card.Alpha == savedAlpha, "canceling opacity edit preserves saved card alpha");
        }
        card.Theme = savedTheme;
        Invoke(window, "Settings", true);
        window.GetType().GetField("creatingCard", BindingFlags.Instance | BindingFlags.NonPublic)!.SetValue(window, false);
        Control<TextBox>(window, "NameField").Text = card.Name;
        Control<Slider>(window, "Alpha").Value = 63;
        Invoke(window, "SaveClick", window, new RoutedEventArgs());
        Verify(card.Alpha == 63 && store.Load().Single(saved => saved.Name == card.Name).Alpha == 63,
            "opacity save preserves existing SQLite persistence path");
        card.Alpha = savedAlpha;
        VerifyTrayMenu(window, dispatcher, directory);
        Invoke(window, "ApplyTheme", true);
    }

    private static void VerifyTrayMenu(Window window, Dispatcher dispatcher, string directory)
    {
        var counts = new int[5];
        var menuType = typeof(Card).Assembly.GetType("Todo.TrayMenu", true)!;
        using var menu = (Forms.ContextMenuStrip)CreateInternal(menuType,
            (Action)(() => counts[0]++), (Action)(() => counts[1]++), (Action)(() => counts[2]++),
            (Action)(() => counts[3]++), (Action)(() => counts[4]++));
        using var defaults = new Forms.ContextMenuStrip();
        foreach (Forms.ToolStripItem item in menu.Items)
        {
            if (item is Forms.ToolStripSeparator) defaults.Items.Add(new Forms.ToolStripSeparator());
            else defaults.Items.Add(item.Text);
        }
        var commands = menu.Items.OfType<Forms.ToolStripMenuItem>().ToArray();
        Verify(commands.Select(item => item.Text).SequenceEqual(new[] { "显示全部", "隐藏全部", "新建卡片", "卡片设置", "退出" }) &&
            menu.Items.Count == 7 && menu.Items[2] is Forms.ToolStripSeparator && menu.Items[5] is Forms.ToolStripSeparator,
            "tray menu preserves all five commands and separator positions");
        Verify(menu.RenderMode == defaults.RenderMode && menu.Renderer.GetType() == defaults.Renderer.GetType() &&
            menu.Font.Equals(defaults.Font) && menu.BackColor == defaults.BackColor && menu.ForeColor == defaults.ForeColor &&
            menu.Padding == defaults.Padding && menu.MinimumSize == defaults.MinimumSize &&
            menu.ShowImageMargin == defaults.ShowImageMargin && menu.ShowCheckMargin == defaults.ShowCheckMargin &&
            menu.AutoClose == defaults.AutoClose && menu.DropShadowEnabled == defaults.DropShadowEnabled,
            "tray menu retains framework renderer, font, colors, spacing and dismissal defaults");
        var work = Forms.Screen.PrimaryScreen!.WorkingArea;
        foreach (var anchor in new[] { work.Location, new Drawing.Point(work.Right - 1, work.Top),
            new Drawing.Point(work.Left, work.Bottom - 1), new Drawing.Point(work.Right - 1, work.Bottom - 1) })
        {
            defaults.Show(anchor);
            Drain(dispatcher, window);
            var defaultSize = defaults.Size;
            defaults.Close();
            menu.Show(anchor);
            Drain(dispatcher, window);
            Verify(menu.Visible && work.Contains(menu.Bounds), "opened tray menu uses framework working-area placement");
            Verify(menu.Size == defaultSize && menu.Items.Cast<Forms.ToolStripItem>().Zip(defaults.Items.Cast<Forms.ToolStripItem>())
                .All(pair => pair.First.Bounds == pair.Second.Bounds && pair.First.AutoSize == pair.Second.AutoSize &&
                    pair.First.Padding == pair.Second.Padding && pair.First.Margin == pair.Second.Margin),
                "opened tray layout matches an unmodified ContextMenuStrip at the actual DPI");
            Verify(commands.All(item => item.Bounds.Right <= menu.ClientSize.Width && item.Bounds.Bottom <= menu.ClientSize.Height),
                "opened tray menu contains complete command row bounds without clipping");
            menu.Close();
        }
        foreach (bool disabled in new[] { false, true })
        {
            menu.Show(new Drawing.Point(work.Left + 50, work.Top + 50));
            if (disabled) commands[0].Select();
            commands[1].Enabled = !disabled;
            menu.Refresh();
            Drain(dispatcher, window);
            using (var bitmap = new Drawing.Bitmap(menu.Width, menu.Height))
            {
                using var graphics = Drawing.Graphics.FromImage(bitmap);
                graphics.CopyFromScreen(menu.Location, Drawing.Point.Empty, menu.Size);
                bitmap.Save(Path.Combine(directory, $"tray-menu-default-{(disabled ? "disabled-selected" : "normal")}.png"));
            }
            if (disabled)
            {
                commands[1].PerformClick();
                Verify(counts.All(count => count == 0), "disabled tray command does not dispatch");
            }
            commands[1].Enabled = true;
            var dialogKey = menuType.GetMethod("ProcessDialogKey", BindingFlags.Instance | BindingFlags.NonPublic)!;
            dialogKey.Invoke(menu, [Forms.Keys.Escape]);
            Verify(!menu.Visible, "tray menu Escape programmatic key closes the real popup");
        }
        for (int index = 0; index < commands.Length; index++)
        {
            menu.Show(new Drawing.Point(work.Left + 50, work.Top + 50));
            commands[index].PerformClick();
            Verify(counts[index] == 1 && counts.Sum() == index + 1, "tray command dispatches its isolated fake action exactly once");
            Drain(dispatcher, window);
            Verify(!menu.Visible, "tray command click closes native popup after dispatch");
            menu.Close();
        }
        menu.Show(new Drawing.Point(work.Left + 50, work.Top + 50));
        commands[0].Select();
        var processKey = menuType.GetMethod("ProcessDialogKey", BindingFlags.Instance | BindingFlags.NonPublic)!;
        processKey.Invoke(menu, [Forms.Keys.Down]);
        Verify(commands[1].Selected, "tray keyboard navigation moves to next command");
        processKey.Invoke(menu, [Forms.Keys.Enter]);
        Verify(counts[1] == 2 && counts.Sum() == 6 && !menu.Visible, "tray keyboard Enter dispatches one fake action and closes popup");
        menu.Close();
        Console.WriteLine($"Tray native popup DPI: {menu.DeviceDpi}; slider raster DPI 96/144/192; physical input not tested.");
    }
}
