//! The heartbeat (#683): a private turn handed to each free seat at an
//! interval. It is the word ハートビート, followed by the account's own
//! instruction when the account has written one (#777). The seat that wakes
//! decides for itself whether to carry on with work it has or to end at once.
//!
//! One timer for the whole app. Each seat keeps its own next time; a tick hands
//! the heartbeat to the seats whose time has come. A time that comes while the
//! seat is working, stopped on its usage limit, or before the account's start
//! of day is skipped, not saved up: the seat's next time is one interval on,
//! and a seat that missed several times gets one heartbeat at most, later.
//!
//! The first time of a seat is one interval after it is first seen, plus a few
//! minutes that differ from seat to seat (`offset`), so seats seen together do
//! not all wake together. The spacing carries on from there.
//!
//! Pure part only: which seat is due when. Reading the account settings, which
//! seats are free, and the delivery are the app's
//! (`src-tauri/src/heartbeat.rs`).
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// Interval when the account names none (Muse's default).
pub const DEFAULT_MINUTES: u32 = 30;
/// Shortest interval honoured; a smaller saved value is read as this.
pub const MIN_MINUTES: u32 = 5;
/// Longest interval honoured: one day.
pub const MAX_MINUTES: u32 = 24 * 60;
/// Local time of day from which heartbeats are handed, when the account names
/// none: before it, none is (a Claude 5-hour window is not started at night).
/// Kept with the Li+ day boundary (Liplus-Project/liplus-language#2325).
pub const DEFAULT_START: &str = "07:00";
/// Width of the per-seat spread of first times.
pub const SPREAD: Duration = Duration::from_secs(5 * 60);

/// The word every heartbeat starts with.
pub const TEXT: &str = "ハートビート";

/// What is handed to the seat: the word, then the account's instruction on
/// the next line when it has one. A blank instruction hands the word alone.
pub fn text(instruction: &str) -> String {
    let instruction = instruction.trim();
    if instruction.is_empty() {
        TEXT.to_string()
    } else {
        format!("{TEXT}\n{instruction}")
    }
}

/// One account's heartbeat settings, as read now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub interval: Duration,
    /// Seconds after local midnight.
    pub start: u32,
}

impl Settings {
    /// Saved values as read: an interval outside the honoured range is
    /// clamped, a start that is not `HH:MM` is the default.
    pub fn new(minutes: u32, start: &str) -> Self {
        let minutes = minutes.clamp(MIN_MINUTES, MAX_MINUTES);
        Self {
            interval: Duration::from_secs(u64::from(minutes) * 60),
            start: start_seconds(start)
                .or_else(|| start_seconds(DEFAULT_START))
                .unwrap_or(0),
        }
    }
}

/// `HH:MM` as seconds after midnight; `None` when it is not one.
pub fn start_seconds(value: &str) -> Option<u32> {
    let (hours, minutes) = value.trim().split_once(':')?;
    let (hours, minutes): (u32, u32) = (hours.parse().ok()?, minutes.parse().ok()?);
    (hours < 24 && minutes < 60).then_some(hours * 3600 + minutes * 60)
}

/// This PC's local time of day, in seconds after midnight.
pub fn local_seconds_of_day() -> u32 {
    let time = jiff::Zoned::now().time();
    time.hour() as u32 * 3600 + time.minute() as u32 * 60 + time.second() as u32
}

/// A stable spread within `SPREAD` for one seat (FNV-1a of its key).
pub fn offset(topic: &str, account: &str) -> Duration {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in topic.bytes().chain([0]).chain(account.bytes()) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    Duration::from_secs(hash % SPREAD.as_secs())
}

/// One running seat as the tick sees it.
#[derive(Debug, Clone)]
pub struct Seat {
    pub topic: String,
    pub account: String,
    /// `None` when the account has the heartbeat off, or its seat is not one
    /// a heartbeat can be handed to.
    pub settings: Option<Settings>,
    /// Neither working nor stopped on its usage limit.
    pub free: bool,
}

/// What a due time came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Hand the heartbeat over now.
    Deliver,
    /// Skipped: the seat was working or on its usage limit.
    Busy,
    /// Skipped: before the account's start of day.
    Early,
}

/// Every seat's next time.
#[derive(Debug, Default)]
pub struct Schedule {
    next: HashMap<(String, String), (Instant, Settings)>,
}

impl Schedule {
    /// One tick over the seats running now. Seats not among them, or with the
    /// heartbeat off, are forgotten: turned on again, or launched again, they
    /// start over from their first time. A seat whose settings changed starts
    /// over too.
    pub fn tick(&mut self, now: Instant, local_secs: u32, seats: &[Seat]) -> Vec<(Seat, Outcome)> {
        let mut seen = HashSet::new();
        let mut due = Vec::new();
        for seat in seats {
            let Some(settings) = seat.settings else { continue };
            let key = (seat.topic.clone(), seat.account.clone());
            seen.insert(key.clone());
            let first = now + settings.interval + offset(&seat.topic, &seat.account);
            let entry = self.next.entry(key).or_insert((first, settings));
            if entry.1 != settings {
                *entry = (first, settings);
                continue;
            }
            if now < entry.0 {
                continue;
            }
            // Never caught up: a time missed while the PC slept is one time.
            let mut next = entry.0 + settings.interval;
            if next <= now {
                next = now + settings.interval;
            }
            entry.0 = next;
            let outcome = if local_secs < settings.start {
                Outcome::Early
            } else if !seat.free {
                Outcome::Busy
            } else {
                Outcome::Deliver
            };
            due.push((seat.clone(), outcome));
        }
        self.next.retain(|key, _| seen.contains(key));
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: Duration = Duration::from_secs(60);
    const NOON: u32 = 12 * 3600;

    fn seat(account: &str, free: bool) -> Seat {
        Seat {
            topic: "t".into(),
            account: account.into(),
            settings: Some(Settings::new(30, "07:00")),
            free,
        }
    }

    fn delivered(out: &[(Seat, Outcome)]) -> Vec<String> {
        out.iter()
            .filter(|(_, o)| *o == Outcome::Deliver)
            .map(|(s, _)| s.account.clone())
            .collect()
    }

    #[test]
    fn a_free_seat_gets_one_heartbeat_per_interval() {
        let mut schedule = Schedule::default();
        let t0 = Instant::now();
        let a = seat("a", true);
        let first = 30 * MIN + offset("t", "a");
        assert!(schedule.tick(t0, NOON, &[a.clone()]).is_empty());
        assert!(schedule.tick(t0 + first - MIN, NOON, &[a.clone()]).is_empty());
        assert_eq!(delivered(&schedule.tick(t0 + first, NOON, &[a.clone()])), ["a"]);
        assert!(schedule.tick(t0 + first + MIN, NOON, &[a.clone()]).is_empty());
        assert_eq!(delivered(&schedule.tick(t0 + first + 30 * MIN, NOON, &[a])), ["a"]);
    }

    #[test]
    fn a_busy_seat_is_skipped_and_nothing_is_saved_up() {
        let mut schedule = Schedule::default();
        let t0 = Instant::now();
        let first = 30 * MIN + offset("t", "a");
        schedule.tick(t0, NOON, &[seat("a", false)]);
        let out = schedule.tick(t0 + first, NOON, &[seat("a", false)]);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].1, Outcome::Busy);
        // Free again soon after: still nothing until the next time.
        assert!(schedule.tick(t0 + first + MIN, NOON, &[seat("a", true)]).is_empty());
        // A long gap (the PC slept) yields one heartbeat, not several.
        let late = t0 + first + 5 * 30 * MIN;
        assert_eq!(delivered(&schedule.tick(late, NOON, &[seat("a", true)])), ["a"]);
        assert!(schedule.tick(late + MIN, NOON, &[seat("a", true)]).is_empty());
    }

    #[test]
    fn nothing_is_handed_before_the_start_of_day() {
        let mut schedule = Schedule::default();
        let t0 = Instant::now();
        let first = 30 * MIN + offset("t", "a");
        schedule.tick(t0, 3 * 3600, &[seat("a", true)]);
        let out = schedule.tick(t0 + first, 6 * 3600 + 59 * 60, &[seat("a", true)]);
        assert_eq!(out[0].1, Outcome::Early);
        let out = schedule.tick(t0 + first + 30 * MIN, 7 * 3600, &[seat("a", true)]);
        assert_eq!(out[0].1, Outcome::Deliver);
    }

    #[test]
    fn off_or_gone_seats_are_forgotten_and_start_over() {
        let mut schedule = Schedule::default();
        let t0 = Instant::now();
        let first = 30 * MIN + offset("t", "a");
        schedule.tick(t0, NOON, &[seat("a", true)]);
        let off = Seat { settings: None, ..seat("a", true) };
        assert!(schedule.tick(t0 + MIN, NOON, &[off]).is_empty());
        // On again: its first time counts from now, not from t0.
        schedule.tick(t0 + 2 * MIN, NOON, &[seat("a", true)]);
        assert!(schedule.tick(t0 + first, NOON, &[seat("a", true)]).is_empty());
        assert_eq!(delivered(&schedule.tick(t0 + first + 2 * MIN, NOON, &[seat("a", true)])), ["a"]);
    }

    #[test]
    fn changed_settings_start_the_seat_over() {
        let mut schedule = Schedule::default();
        let t0 = Instant::now();
        schedule.tick(t0, NOON, &[seat("a", true)]);
        let shorter = Seat { settings: Some(Settings::new(10, "07:00")), ..seat("a", true) };
        assert!(schedule.tick(t0 + MIN, NOON, &[shorter.clone()]).is_empty());
        let first = MIN + 10 * MIN + offset("t", "a");
        assert_eq!(delivered(&schedule.tick(t0 + first, NOON, &[shorter])), ["a"]);
    }

    #[test]
    fn seats_seen_together_have_different_first_times() {
        let accounts = ["lin", "lay", "luna", "muse", "nova", "sora"];
        let offsets: HashSet<_> = accounts.iter().map(|a| offset("topic-1", a)).collect();
        assert!(offsets.len() > 1);
        assert!(offsets.iter().all(|o| *o < SPREAD));
        assert_eq!(offset("topic-1", "lin"), offset("topic-1", "lin"));
    }

    #[test]
    fn the_instruction_follows_the_word_and_blank_is_the_word_alone() {
        assert_eq!(text(""), "ハートビート");
        assert_eq!(text("  \n "), "ハートビート");
        assert_eq!(text("GitHub の受信箱も見て"), "ハートビート\nGitHub の受信箱も見て");
        assert_eq!(text("\n一行目\n二行目\n"), "ハートビート\n一行目\n二行目");
    }

    #[test]
    fn saved_values_are_read_within_range() {
        assert_eq!(Settings::new(0, "07:00").interval, MIN_MINUTES * MIN);
        assert_eq!(Settings::new(30, "07:00").interval, 30 * MIN);
        assert_eq!(Settings::new(99_999, "07:00").interval, MAX_MINUTES * MIN);
        assert_eq!(Settings::new(30, "06:30").start, 6 * 3600 + 30 * 60);
        assert_eq!(Settings::new(30, "25:00").start, 7 * 3600);
        assert_eq!(Settings::new(30, "").start, 7 * 3600);
        assert_eq!(start_seconds("0:05"), Some(300));
        assert_eq!(start_seconds("07:60"), None);
    }
}
