#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Edge {
    #[default]
    None,
    Left,
    Right,
    Top,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub offset: i32,
    pub length: i32,
}

pub fn pixels(dip: i32, dpi: u32) -> i32 {
    (f64::from(dip) * f64::from(dpi) / 96.0).round() as i32
}

pub fn snap(work: [i32; 4], rect: [i32; 4], dpi: u32) -> Edge {
    let range = pixels(12, dpi);
    if rect[0] <= work[0] + range {
        Edge::Left
    } else if rect[2] >= work[2] - range {
        Edge::Right
    } else if rect[1] <= work[1] + range {
        Edge::Top
    } else {
        Edge::None
    }
}

pub fn arrange(span: i32, dpi: u32, count: usize) -> Vec<Slot> {
    if span <= 0 || count == 0 {
        return Vec::new();
    }
    let minimum = pixels(52, dpi).min(span).max(1);
    let margin = pixels(34, dpi).min((span - minimum) / 2);
    let available = span - 2 * margin;
    let gap = pixels(4, dpi);
    let capacity = ((available + gap) / (minimum + gap)).max(1) as usize;
    let visible = count.min(capacity);
    let step = available / visible as i32;
    let length = (step - gap).clamp(minimum, pixels(116, dpi).max(minimum));
    (0..visible)
        .map(|index| Slot {
            offset: margin + index as i32 * step,
            length,
        })
        .collect()
}

#[derive(Default)]
pub struct HoverDelay {
    since: Option<u64>,
}

impl HoverDelay {
    pub fn ready(&mut self, now: u64, active: bool, delay: u64) -> bool {
        if !active {
            self.since = None;
            return false;
        }
        now.saturating_sub(*self.since.get_or_insert(now)) >= delay
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_dpi_overflow_negative_workarea() {
        for dpi in [96, 120, 144, 192] {
            for span in [1, 50, 300, 1080, 2160] {
                for count in [0, 1, 2, 30, 80] {
                    let slots = arrange(span, dpi, count);
                    assert!(slots.len() <= count);
                    for slot in &slots {
                        assert!(slot.offset >= 0 && slot.offset + slot.length <= span);
                    }
                    for adjacent in slots.windows(2) {
                        assert!(adjacent[0].offset + adjacent[0].length <= adjacent[1].offset);
                    }
                    if count > 0 {
                        assert!(!slots.is_empty());
                    }
                }
            }
            assert_eq!(
                snap([-1920, -100, 0, 980], [-1920, 20, -1500, 400], dpi),
                Edge::Left
            );
            assert_eq!(
                snap([-1920, -100, 0, 980], [-400, 20, 0, 400], dpi),
                Edge::Right
            );
            assert_eq!(
                snap([-1920, -100, 0, 980], [-1400, -100, -1000, 400], dpi),
                Edge::Top
            );
        }
    }
    #[test]
    fn delay_resets_when_busy() {
        let mut delay = HoverDelay::default();
        assert!(!delay.ready(0, true, 500));
        assert!(!delay.ready(499, true, 500));
        assert!(!delay.ready(500, false, 500));
        assert!(!delay.ready(501, true, 500));
        assert!(delay.ready(1001, true, 500));
        assert!(!delay.ready(1002, false, 150));
        assert!(!delay.ready(1003, true, 150));
        assert!(delay.ready(1153, true, 150));
    }
}
