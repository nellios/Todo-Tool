namespace Todo;

public readonly record struct Slot(int Offset, int Length);

public static class DockLayout
{
    internal const int Thickness = 30;
    internal const int MinimumLength = 52;

    internal static IEnumerable<T[]> OverflowGroups<T>(T[] ordered, int capacity, Func<T, bool> pinned)
    {
        if (ordered.Length <= capacity) yield break;
        int first = capacity - 1;
        var tail = ordered[first..];
        if (first == 0 || tail.All(item => pinned(item) == pinned(tail[0])))
        {
            yield return tail;
            yield break;
        }
        foreach (var layer in ordered.Skip(first - 1).GroupBy(pinned))
            yield return layer.ToArray();
    }

    public static Edge Snap(WorkArea area, int left, int top, int right)
    {
        int range = area.Pixels(12);
        if (left <= area.Left + range) return Edge.Left;
        if (right >= area.Right - range) return Edge.Right;
        if (top <= area.Top + range) return Edge.Top;
        return Edge.None;
    }

    public static Slot[] Arrange(WorkArea area, Edge edge, double[] anchors)
    {
        if (anchors.Length == 0) return [];
        int span = edge == Edge.Top ? area.Width : area.Height;
        int minimum = Math.Min(span, area.Pixels(MinimumLength));
        int margin = Math.Min(area.Pixels(34), (span - minimum) / 2);
        int available = span - margin * 2;
        int minGap = area.Pixels(4);
        int count = Math.Min(anchors.Length, (available + minGap) / (minimum + minGap));
        int step = available / count;
        int gap = Math.Clamp(step / 5, minGap, area.Pixels(14));
        int length = Math.Clamp(step - gap, minimum, area.Pixels(116));
        if (count > 1) gap = Math.Min(gap, (available - count * length) / (count - 1));
        int next = margin;
        var slots = new Slot[count];
        for (int index = 0; index < count; index++)
        {
            int last = span - margin - length - (count - index - 1) * (length + gap);
            int offset = Math.Clamp((int)(anchors[index] * span) - length / 2, next, Math.Max(next, last));
            slots[index] = new(offset, length);
            next = offset + length + gap;
        }
        return slots;
    }
}
