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

}
