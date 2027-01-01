using System.IO;
using System.Text.Json;
using Todo;

int layouts = 0;
int checks = 0;
void Verify(bool valid, string reason)
{
    if (!valid) throw new Exception(reason);
    checks++;
}
foreach (double scale in new[] { 1, 1.25, 1.5, 2 })
foreach (var area in new[]
{
    new WorkArea(-1920, 10, 1920, 1040, scale),
    new WorkArea(30, -1500, (int)(1920 * scale), (int)(1040 * scale), scale)
})
foreach (var edge in new[] { Edge.Left, Edge.Right, Edge.Top })
foreach (int count in new[] { 1, 2, 5, 12, 17, 18, 30, 80 })
foreach (double anchor in new[] { 0, .5, 1 })
{
    var anchors = Enumerable.Repeat(anchor, count).ToArray();
    var slots = DockLayout.Arrange(area, edge, anchors);
    int span = edge == Edge.Top ? area.Width : area.Height;
    int margin = area.Pixels(34);
    int gap = area.Pixels(4);
    int capacity = (span - 2 * margin + gap) / (area.Pixels(52) + gap);
    void Check(bool valid, string reason)
    {
        if (!valid) throw new Exception($"{reason}: {area}, {edge}, count={count}, anchor={anchor}");
    }

    Check(slots.Length == Math.Min(count, capacity), "capacity");
    int next = margin;
    foreach (var slot in slots)
    {
        Check(slot.Length >= area.Pixels(52), "icon and progress");
        Check(slot.Offset >= next && slot.Offset + slot.Length <= span - margin, "overlap or bounds");
        next = slot.Offset + slot.Length + gap;
    }
    if (count <= 2) Check(slots.All(slot => slot.Length == area.Pixels(116)), "sparse size");

    var cards = Enumerable.Range(0, count).Select(index => new Card { Name = "同名", Edge = edge }).ToArray();
    foreach (int mode in new[] { 0, 1, 2, 3 })
    {
        for (int index = 0; index < count; index++)
            cards[index].Pinned = mode switch { 0 => false, 1 => true, 2 => index % 2 == 0, _ => index == count - 1 };
        var groups = DockLayout.OverflowGroups(cards, slots.Length, card => card.Pinned).ToArray();
        int singles = slots.Length - groups.Length;
        Check(groups.Length == (count <= capacity ? 0 : mode < 2 ? 1 : 2), "merge threshold");
        Check(groups.All(group => group.Length > 0 && group.All(card => card.Pinned == group[0].Pinned)), "layers");
        var accessible = cards.Take(singles).Concat(groups.SelectMany(group => group)).ToArray();
        Check(accessible.Length == count && accessible.ToHashSet().SetEquals(cards), "lost or duplicate card");
        var remaining = cards.TakeLast(capacity).ToArray();
        var restored = DockLayout.Arrange(area, edge, anchors.Take(remaining.Length).ToArray());
        Check(restored.Length == remaining.Length && !DockLayout.OverflowGroups(remaining, restored.Length, card => card.Pinned).Any(), "restore");
    }
    layouts++;
}
Console.WriteLine($"PASS {layouts} layouts, four layer patterns each");

var olderCard = JsonSerializer.Deserialize<Card>("{\"Name\":\"旧卡\"}")
    ?? throw new Exception("legacy card could not be loaded");
Verify(olderCard.EdgeStyle == DockTabStyle.IconAndProgress, "legacy edge style defaults to icon and progress");
var oldLook = DockTabPresentation.For(olderCard);
Verify(oldLook.ShowCapsule && oldLook.ShowIcon && oldLook.ShowTrack, "legacy card retains its tab");
var overflowLook = DockTabPresentation.Overflow;
Verify(overflowLook.ShowCapsule && !overflowLook.ShowIcon && !overflowLook.ShowTrack,
    "overflow tab requires its independent capsule-only presentation");

var progressOnly = new Card { EdgeStyle = DockTabStyle.ProgressOnly, ShowProgress = true };
var progressLook = DockTabPresentation.For(progressOnly);
Verify(!progressLook.ShowCapsule && !progressLook.ShowIcon && progressLook.ShowTrack, "progress-only tab drawing");
progressOnly.ShowProgress = false;
var accessibleEmpty = DockTabPresentation.For(progressOnly);
Verify(!accessibleEmpty.ShowCapsule && !accessibleEmpty.ShowIcon && accessibleEmpty.ShowTrack,
    "progress-only remains visibly reachable when progress is disabled");
progressOnly.EdgeStyle = DockTabStyle.IconAndProgress;
var disabledDefault = DockTabPresentation.For(progressOnly);
Verify(disabledDefault.ShowCapsule && disabledDefault.ShowIcon && !disabledDefault.ShowTrack,
    "progress-off retains the original card icon");

var nextDefault = TaskDeadline.NextFiveMinute(new DateTime(2026, 12, 31, 10, 1, 59));
Verify(nextDefault == new DateTime(2026, 12, 31, 10, 5, 0), "five-minute time rounds up");
Verify(TaskDeadline.NextFiveMinute(new DateTime(2026, 12, 31, 10, 0, 0)) == new DateTime(2026, 12, 31, 10, 5, 0),
    "aligned default advances to the next step");
var midnight = TaskDeadline.NextFiveMinute(new DateTime(2026, 12, 31, 23, 58, 40));
Verify(midnight == new DateTime(2027, 1, 1), "rounding crosses midnight");
Verify(TaskDeadline.FromWheel(14, 29) == new TimeOnly(14, 29), "minute wheel preserves single-minute selection");
Verify(TaskDeadline.FromWheel(14, 30) == new TimeOnly(14, 30), "minute wheel does not quantize to five minutes");
Verify(TaskDeadline.FromWheel(24, 0) is null, "hour wheel rejects invalid values");
Verify(TaskDeadline.TryParseTime("9:07", out var typedTime) && typedTime == new TimeOnly(9, 7),
    "keyboard time accepts one-digit hours");
Verify(TaskDeadline.TryParseTime("14:09", out typedTime) && typedTime == new TimeOnly(14, 9),
    "keyboard time preserves minute precision");
Verify(!TaskDeadline.TryParseTime("24:00", out _), "keyboard time rejects invalid values");
Verify(TaskDeadline.Compose(false, new DateTime(2026, 12, 31), midnight, new TimeOnly(0, 0)) is null,
    "unchecked date does not create a deadline");
Verify(TaskDeadline.Compose(true, null, midnight, new TimeOnly(0, 0)) == midnight,
    "first valid time edit uses the rounded default date");

var unchangedReminder = new Entry
{
    Name = "原提醒", Due = new DateTime(2027, 1, 2, 9, 30, 0), Minutes = 15, Sent = true
};
unchangedReminder.Update("仅修改标题", unchangedReminder.Due, unchangedReminder.Minutes);
Verify(unchangedReminder.Sent, "title-only save does not reschedule a sent reminder");
unchangedReminder.Update("修改时间", unchangedReminder.Due.Value.AddMinutes(1), unchangedReminder.Minutes);
Verify(!unchangedReminder.Sent, "time edit resets reminder delivery state");
unchangedReminder.Update("清除截止", null, null);
Verify(unchangedReminder.Due is null && unchangedReminder.Minutes is null && !unchangedReminder.Sent,
    "clearing date removes the reminder");

string testFolder = Path.Combine(Path.GetTempPath(), "Todo-DockCheck-" + Guid.NewGuid().ToString("N"));
string testDatabase = Path.Combine(testFolder, "state.db");
var savedCards = new List<Card>
{
    new() { Name = olderCard.Name, Edge = Edge.Right },
    new()
    {
        Name = "仅进度", Edge = Edge.Top, EdgeStyle = DockTabStyle.ProgressOnly, ShowProgress = true,
        Items = [new Entry { Name = "隔离任务", Due = new DateTime(2027, 1, 2, 9, 30, 0), Minutes = 15, Sent = true }]
    }
};
using (var store = new Store(testDatabase)) store.Save(savedCards);
using (var store = new Store(testDatabase))
{
    var reopened = store.Load();
    Verify(reopened.Count == 2 && reopened[0].EdgeStyle == DockTabStyle.IconAndProgress,
        "SQLite restores the legacy tab default");
    Verify(reopened[1].EdgeStyle == DockTabStyle.ProgressOnly && reopened[1].ShowProgress &&
        reopened[1].Items.Single().Sent, "SQLite restores tab style and reminder state");
}
Console.WriteLine($"PASS {checks} feature checks");
