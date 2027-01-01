use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Entry {
    pub name: String,
    pub done: bool,
    pub star: bool,
    pub due_seconds: Option<i64>,
    pub minutes: Option<u32>,
    pub sent: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Card {
    pub name: String,
    pub draft: String,
    pub items: Vec<Entry>,
    pub dark: bool,
    pub alpha: u32,
    pub progress_mode: u8,
}

impl Default for Card {
    fn default() -> Self {
        Self {
            name: "待办 · Rust 原型".into(),
            draft: String::new(),
            items: Vec::new(),
            dark: false,
            alpha: 75,
            progress_mode: 0,
        }
    }
}

impl Card {
    pub fn submit(&mut self, text: &str) -> bool {
        if text.trim().is_empty() {
            return false;
        }
        self.items.insert(
            0,
            Entry {
                name: text.trim().into(),
                ..Entry::default()
            },
        );
        self.draft.clear();
        true
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
pub struct Snapshot {
    pub version: u32,
    pub cards: Vec<Card>,
}

impl Default for Snapshot {
    fn default() -> Self {
        Self {
            version: 1,
            cards: vec![Card::default()],
        }
    }
}

impl Snapshot {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != 1 || self.cards.is_empty() || self.cards.len() > 1000 {
            return Err("不支持的数据版本或卡片数量".into());
        }
        if self
            .cards
            .iter()
            .any(|card| !(40..=98).contains(&card.alpha) || card.progress_mode > 3)
        {
            return Err("不透明度超出范围".into());
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct FakeServices {
    pub notifications: Vec<String>,
    pub startup_requests: Vec<bool>,
    pub fail_notification: bool,
    pub next_alert: i64,
}

impl FakeServices {
    pub fn tick(&mut self, cards: &mut [Card], now: i64) {
        if now < self.next_alert {
            return;
        }
        for entry in cards.iter_mut().flat_map(|card| &mut card.items) {
            let ready = !entry.done
                && !entry.sent
                && entry
                    .due_seconds
                    .zip(entry.minutes)
                    .is_some_and(|(due, minutes)| {
                        due.saturating_sub(i64::from(minutes) * 60) <= now
                    });
            if ready {
                if !self.fail_notification {
                    self.notifications.push(entry.name.clone());
                    entry.sent = true;
                }
                self.next_alert = now.saturating_add(7);
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_and_defaults() {
        let mut card: Card = serde_json::from_str("{}").unwrap();
        assert_eq!(card.alpha, 75);
        assert!(!card.submit("  \r\n"));
        assert!(card.submit("  中文𠮷🙂  "));
        assert!(card.submit("第二条"));
        assert_eq!(card.items[1].name, "中文𠮷🙂");
        assert!(card.draft.is_empty());
        assert!(serde_json::from_str::<Snapshot>("{}").is_err());
        assert!(Snapshot {
            version: 2,
            ..Snapshot::default()
        }
        .validate()
        .is_err());
    }

    #[test]
    fn fake_reminders_retry_and_spacing() {
        let mut cards = vec![Card::default()];
        cards[0].items = vec![
            Entry {
                name: "一".into(),
                due_seconds: Some(300),
                minutes: Some(5),
                ..Entry::default()
            };
            2
        ];
        let mut services = FakeServices {
            fail_notification: true,
            ..FakeServices::default()
        };
        services.tick(&mut cards, 0);
        assert!(!cards[0].items[0].sent);
        services.fail_notification = false;
        services.tick(&mut cards, 6);
        assert!(services.notifications.is_empty());
        services.tick(&mut cards, 7);
        services.tick(&mut cards, 13);
        assert_eq!(services.notifications.len(), 1);
        services.tick(&mut cards, 14);
        services.tick(&mut cards, 100);
        assert_eq!(services.notifications.len(), 2);
    }
}
