using Todo;

int layouts = 0;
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
