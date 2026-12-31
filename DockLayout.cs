namespace Todo;

public readonly record struct Slot(int Offset, int Length);

public static class DockLayout
{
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
        int margin = area.Pixels(34);
        int step = Math.Max(1, (span - margin * 2) / anchors.Length);
        int gap = Math.Min(area.Pixels(14), step / 5);
        int length = Math.Min(area.Pixels(116), step - gap);
        int next = margin;
        var slots = new Slot[anchors.Length];
        for (int index = 0; index < anchors.Length; index++)
        {
            int last = span - margin - length - (anchors.Length - index - 1) * (length + gap);
            int offset = Math.Clamp((int)(anchors[index] * span) - length / 2, next, Math.Max(next, last));
            slots[index] = new(offset, length);
            next = offset + length + gap;
        }
        return slots;
    }
}
