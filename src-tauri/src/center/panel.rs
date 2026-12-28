//! What the Control Center's panel holds and does, apart from drawing it.

use std::time::{Duration, Instant};

/// What the player did, from a pad, the keyboard or the mouse.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Input {
    Up,
    Down,
    Left,
    Right,
    Ok,
    Back,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Item {
    Resume,
    Manual,
    Map,
    Screenshot,
    Volume,
    Mute,
    Quit,
}

/// What the panel asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Effect {
    None,
    Redraw,
    Close,
    QuitGame,
    Screenshot,
    /// Change the volume by this many points out of 100.
    Volume(i32),
    ToggleMute,
    /// Show the manual or the map.
    Open(Item),
    /// Show the next (1) or the previous (-1) page.
    Turn(i32),
    CloseDocument,
}

pub struct Panel {
    pub items: Vec<Item>,
    pub selected: usize,
    /// "Quit game" was pressed once.
    pub sure: bool,
    /// The manual or the map covers the panel.
    pub reading: bool,
}

impl Panel {
    pub fn new(has_manual: bool, has_map: bool) -> Panel {
        let mut items = vec![Item::Resume];
        if has_manual {
            items.push(Item::Manual);
        }
        if has_map {
            items.push(Item::Map);
        }
        items.extend([Item::Screenshot, Item::Volume, Item::Mute, Item::Quit]);
        Panel { items, selected: 0, sure: false, reading: false }
    }

    pub fn item(&self) -> Item {
        self.items[self.selected]
    }

    pub fn select(&mut self, index: usize) -> Effect {
        if index >= self.items.len() || index == self.selected {
            return Effect::None;
        }
        self.selected = index;
        self.sure = false;
        Effect::Redraw
    }

    pub fn input(&mut self, input: Input) -> Effect {
        if self.reading {
            return match input {
                Input::Back => {
                    self.reading = false;
                    Effect::CloseDocument
                }
                Input::Right | Input::Down | Input::Ok => Effect::Turn(1),
                Input::Left | Input::Up => Effect::Turn(-1),
            };
        }
        let n = self.items.len();
        match input {
            Input::Up => self.select((self.selected + n - 1) % n),
            Input::Down => self.select((self.selected + 1) % n),
            Input::Left if self.item() == Item::Volume => Effect::Volume(-5),
            Input::Right if self.item() == Item::Volume => Effect::Volume(5),
            Input::Left | Input::Right => Effect::None,
            Input::Back if self.sure => {
                self.sure = false;
                Effect::Redraw
            }
            Input::Back => Effect::Close,
            Input::Ok => match self.item() {
                Item::Resume => Effect::Close,
                item @ (Item::Manual | Item::Map) => {
                    self.reading = true;
                    Effect::Open(item)
                }
                Item::Screenshot => Effect::Screenshot,
                Item::Volume => Effect::None,
                Item::Mute => Effect::ToggleMute,
                Item::Quit if self.sure => Effect::QuitGame,
                Item::Quit => {
                    self.sure = true;
                    Effect::Redraw
                }
            },
        }
    }
}

/// Turns what a pad holds down into single presses, repeating a held
/// direction.
#[derive(Default)]
pub struct Presses {
    held: Vec<Input>,
    next: Option<Instant>,
}

impl Presses {
    /// Buttons already down when the panel opens don't count as presses.
    pub fn starting_with(held: Vec<Input>) -> Presses {
        Presses { held, next: None }
    }

    pub fn update(&mut self, held: Vec<Input>, now: Instant) -> Vec<Input> {
        let mut out: Vec<Input> = held.iter().copied().filter(|i| !self.held.contains(i)).collect();
        let direction = held.iter().copied().find(|i| !matches!(i, Input::Ok | Input::Back));
        if !out.is_empty() {
            self.next = Some(now + Duration::from_millis(400));
        } else if let (Some(d), Some(at)) = (direction, self.next) {
            if now >= at {
                out.push(d);
                self.next = Some(now + Duration::from_millis(90));
            }
        }
        if direction.is_none() {
            self.next = None;
        }
        self.held = held;
        out
    }
}

/// "1 h 05 min", "12 min", "under a minute".
pub fn play_time(played: Duration) -> String {
    let minutes = played.as_secs() / 60;
    match (minutes / 60, minutes % 60) {
        (0, 0) => "under a minute".into(),
        (0, m) => format!("{m} min"),
        (h, m) => format!("{h} h {m:02} min"),
    }
}

/// A game's name without the tags of its file: "Game [id] (1G)" is "Game".
pub fn title(name: &str) -> &str {
    let end = name.find(['[', '(']).unwrap_or(name.len());
    match name[..end].trim() {
        "" => name.trim(),
        short => short,
    }
}

/// A game's name as a file name: no path, no characters Windows refuses.
pub fn file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c })
        .take(80)
        .collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let clean = clean.trim_matches('.').trim();
    if clean.is_empty() { "game".into() } else { clean.into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quitting_takes_two_presses() {
        let mut p = Panel::new(false, false);
        assert_eq!(p.input(Input::Up), Effect::Redraw, "wraps to the last");
        assert_eq!(p.item(), Item::Quit);
        assert_eq!(p.input(Input::Ok), Effect::Redraw);
        assert_eq!(p.input(Input::Back), Effect::Redraw, "back only takes the question away");
        assert_eq!(p.input(Input::Ok), Effect::Redraw);
        assert_eq!(p.input(Input::Ok), Effect::QuitGame);
        p.input(Input::Down);
        assert!(!p.sure, "moving away forgets it");
    }

    #[test]
    fn shows_the_manual_only_when_there_is_one() {
        assert!(!Panel::new(false, true).items.contains(&Item::Manual));
        let mut p = Panel::new(true, false);
        p.input(Input::Down);
        assert_eq!(p.input(Input::Ok), Effect::Open(Item::Manual));
        assert_eq!(p.input(Input::Right), Effect::Turn(1));
        assert_eq!(p.input(Input::Back), Effect::CloseDocument);
        assert_eq!(p.input(Input::Back), Effect::Close);
    }

    #[test]
    fn a_held_direction_repeats_and_a_button_does_not() {
        let t = Instant::now();
        let ms = |n| t + Duration::from_millis(n);
        let mut p = Presses::starting_with(vec![Input::Back]);
        assert!(p.update(vec![Input::Back], ms(0)).is_empty(), "held since before");
        assert_eq!(p.update(vec![Input::Down], ms(10)), [Input::Down]);
        assert!(p.update(vec![Input::Down], ms(200)).is_empty());
        assert_eq!(p.update(vec![Input::Down], ms(420)), [Input::Down]);
        assert_eq!(p.update(vec![Input::Down], ms(520)), [Input::Down]);
        assert!(p.update(vec![], ms(530)).is_empty());
        assert_eq!(p.update(vec![Input::Ok], ms(540)), [Input::Ok]);
        assert!(p.update(vec![Input::Ok], ms(2000)).is_empty());
    }

    #[test]
    fn names() {
        assert_eq!(file_name("..\\Zelda: A/B?"), "Zelda A B");
        assert_eq!(file_name("///"), "game");
        assert_eq!(title("Pokemon Violet [0100] [v1] (1G+1U)"), "Pokemon Violet");
        assert_eq!(title("(hidden) thing"), "(hidden) thing");
        assert_eq!(play_time(Duration::from_secs(3900)), "1 h 05 min");
    }
}
