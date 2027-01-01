global using System.Globalization;

global using System;
global using System.Collections.Generic;
global using System.Linq;
global using System.Windows;
global using System.Windows.Controls;
global using System.Windows.Input;
global using System.Windows.Media;
global using System.Windows.Threading;

namespace Todo;

public enum Edge { None, Left, Right, Top }

public enum DockTabStyle { IconAndProgress, ProgressOnly }

public static class TaskDeadline
{
    public static bool TryParseTime(string? value, out TimeOnly time) =>
        TimeOnly.TryParseExact(value?.Trim() ?? "", ["H:mm", "HH:mm"], CultureInfo.InvariantCulture,
            DateTimeStyles.None, out time);

    public static DateTime NextFiveMinute(DateTime value)
    {
        int next = (value.Hour * 60 + value.Minute) / 5 * 5 + 5;
        return value.Date.AddMinutes(next);
    }

    public static TimeOnly? FromWheel(int hour, int minute) =>
        hour is >= 0 and < 24 && minute is >= 0 and < 60 ? new TimeOnly(hour, minute) : null;

    public static DateTime? Compose(bool enabled, DateTime? date, DateTime suggested, TimeOnly time) =>
        enabled ? Compose(date, suggested, time) : null;

    public static DateTime Compose(DateTime? date, DateTime suggested, TimeOnly time) =>
        (date ?? suggested.Date).Date + time.ToTimeSpan();
}

public sealed class Entry
{
    public string Name { get; set; } = "";
    public bool Done { get; set; }
    public bool Star { get; set; }
    public DateTime? Due { get; set; }
    public int? Minutes { get; set; }
    public bool Sent { get; set; }

    public void Update(string name, DateTime? due, int? minutes)
    {
        if (due == null) minutes = null;
        if (Due != due || Minutes != minutes) Sent = false;
        Name = name.Trim();
        Due = due;
        Minutes = minutes;
    }

    public bool Ready(DateTime now) => !Done && !Sent && Due is DateTime due &&
        Minutes is int minutes && (due - now).TotalMinutes <= minutes;

    public string Timing()
    {
        if (Due is not DateTime due) return "";
        string date = due.Date == DateTime.Today ? "今天" :
            due.Date == DateTime.Today.AddDays(1) ? "明天" : due.ToString("yyyy-MM-dd");
        string reminder = Minutes switch
        {
            null => "",
            0 => " · 到时提醒",
            _ => $" · 提前 {Minutes} 分钟"
        };
        return $"{date} {due:HH:mm}{reminder}";
    }
}

public readonly record struct Progress(int Completed, int Total, bool Overdue)
{
    public double Ratio => Total == 0 ? 0 : (double)Completed / Total;
    public bool Finished => Total > 0 && Completed == Total;
}

public sealed class Card
{
    public string Name { get; set; } = "待办";
    public string Draft { get; set; } = "";
    public int Icon { get; set; }
    public int Tone { get; set; }
    public int Theme { get; set; }
    public int Alpha { get; set; } = 75;
    public bool Pinned { get; set; } = true;
    public bool AutoHide { get; set; } = true;
    public bool ShowProgress { get; set; } = true;
    public DockTabStyle EdgeStyle { get; set; }
    public bool Expanded { get; set; }
    public int? Left { get; set; }
    public int? Top { get; set; }
    public double Width { get; set; } = 354;
    public double Height { get; set; } = 464;
    public Edge Edge { get; set; }
    public double Anchor { get; set; } = .5;
    public List<Entry> Items { get; set; } = [];

    public Progress Measure(DateTime now) => new(Items.Count(item => item.Done), Items.Count,
        Items.Any(item => !item.Done && item.Due < now));

    public bool AddDraft()
    {
        if (string.IsNullOrWhiteSpace(Draft)) return false;
        Items.Insert(0, new Entry { Name = Draft.Trim() });
        Draft = "";
        return true;
    }

    public void Move(Entry source, Entry target)
    {
        int index = Items.IndexOf(target);
        if (index >= 0 && source.Done == target.Done && Items.Remove(source))
            Items.Insert(index, source);
    }
}

public readonly record struct DockTabPresentation(bool ShowCapsule, bool ShowIcon, bool ShowTrack)
{
    public static DockTabPresentation Overflow => new(true, false, false);

    public static DockTabPresentation For(Card card)
    {
        bool progressOnly = card.EdgeStyle == DockTabStyle.ProgressOnly;
        return new(!progressOnly, !progressOnly, progressOnly || card.ShowProgress);
    }
}
