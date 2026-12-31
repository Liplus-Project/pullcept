//! Process and reservation ownership shared by the Tauri adapter and tests.
use parking_lot::Mutex;
use std::{
    collections::{HashMap, HashSet},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

/// What the pool must know of a server before it may replace it (#836).
pub trait Owner {
    /// `Err` once the server has ended on its own; it is then never replaced.
    fn check(&self) -> Result<(), String>;
    /// Whether any conversation is still open on the server, a phone's
    /// included. `Err` = it could not be told. Bounded by the implementation.
    fn open_threads(&self) -> Result<bool, String>;
    /// End the server and return once it has ended. `Err` = it may still run.
    fn stop(&self) -> Result<(), String>;
}

/// How long a start whose settings differ waits before it is refused.
#[derive(Clone, Copy)]
pub struct Waits {
    /// For the seats being stopped to have left (a restart's own among them).
    pub leave: Duration,
    /// For the server to unload the conversations no one holds any more.
    pub unload: Duration,
}

pub const OTHER_SEATS: &str = "この席の起動の設定か環境変数が、共通の Codex 接続と一致しません。ほかの席がこの接続を使っているため、接続を作り直さず、起動を止めました。設定を揃えるか、同じ接続を使うほかの席をすべて止めてから起動してください。";
pub const SEAT_LEAVING: &str = "この席の起動の設定か環境変数が、共通の Codex 接続と一致しません。止めた席の後始末がまだ終わっていないため、接続を作り直さず、起動を止めました。少し待ってから起動してください。";
pub const OPEN_THREADS: &str = "この席の起動の設定か環境変数が、共通の Codex 接続と一致しません。スマホなどで会話が開いたままか、まだ処理中のため、接続を作り直さず、起動を止めました。スマホなどで会話を閉じ、少し待ってから起動してください。それでも変わらなければ Pullcept を再起動してください。";
pub const USE_UNKNOWN: &str = "この席の起動の設定か環境変数が、共通の Codex 接続と一致しません。スマホなどで会話が開いたままかを確かめられないため、接続を作り直さず、起動を止めました。少し待ってから起動してください。それでも変わらなければ Pullcept を再起動してください。";
pub const RESTART_REFUSED: &str = "この席の起動の設定か環境変数が、共通の Codex 接続と一致しません。ほかの席がこの接続を使っているため、今の席を止めずに、再起動をやめました。設定を揃えるか、同じ接続を使うほかの席をすべて止めてから再起動してください。";
const CLOSING: &str = "Pullcept は終了処理中です。";

#[derive(Default)]
struct Count {
    staying: usize,
    leaving: usize,
}
/// The seats on one server: from the start that took it, before any thread
/// exists, until the stopped seat's observer has left.
#[derive(Default)]
struct Seats(Mutex<Count>);
/// One seat's use of its server. Dropping it never waits for the pool.
pub struct Use {
    seats: Arc<Seats>,
    leaving: AtomicBool,
}
impl Use {
    fn new(seats: &Arc<Seats>) -> Self {
        seats.0.lock().staying += 1;
        Self {
            seats: seats.clone(),
            leaving: AtomicBool::new(false),
        }
    }
    /// The seat is being stopped. It still counts, but a start may wait for it.
    pub fn leave(&self) {
        let mut count = self.seats.0.lock();
        if !self.leaving.swap(true, Ordering::AcqRel) {
            count.staying -= 1;
            count.leaving += 1;
        }
    }
}
impl Drop for Use {
    fn drop(&mut self) {
        let mut count = self.seats.0.lock();
        if self.leaving.load(Ordering::Acquire) {
            count.leaving -= 1;
        } else {
            count.staying -= 1;
        }
    }
}

struct Entry<T> {
    identity: String,
    config: String,
    owner: Arc<T>,
    seats: Arc<Seats>,
}
/// One authentication home. Its lock is held while its server is created,
/// inspected or replaced, so no seat joins a server being replaced; other
/// homes are not held up.
struct Slot<T> {
    live: Option<Entry<T>>,
    /// The server stopped for a replacement that has not come up yet: what the
    /// next one takes over from it survives a failed start.
    replaced: Option<Arc<T>>,
}
struct State<T> {
    slots: HashMap<String, Arc<Mutex<Slot<T>>>>,
    closed: bool,
}
/// Lock order: a slot, then the state. The state is never held while waiting.
pub struct Pool<T> {
    state: Mutex<State<T>>,
}
impl<T> Default for Pool<T> {
    fn default() -> Self {
        Self {
            state: Mutex::new(State {
                slots: HashMap::new(),
                closed: false,
            }),
        }
    }
}
impl<T> Pool<T> {
    fn slot(&self, home: &str) -> Arc<Mutex<Slot<T>>> {
        let new = || {
            Arc::new(Mutex::new(Slot {
                live: None,
                replaced: None,
            }))
        };
        self.state
            .lock()
            .slots
            .entry(home.into())
            .or_insert_with(new)
            .clone()
    }
    fn check_open(&self) -> Result<(), String> {
        if self.state.lock().closed {
            return Err(CLOSING.into());
        }
        Ok(())
    }
    /// The app owns teardown. Draining twice cannot stop an owner twice.
    pub fn close(&self) -> Vec<Arc<T>> {
        let slots: Vec<_> = {
            let mut state = self.state.lock();
            state.closed = true;
            state.slots.drain().map(|(_, slot)| slot).collect()
        };
        // A start holding its slot saw the pool open; its server is waited for.
        slots
            .iter()
            .filter_map(|slot| slot.lock().live.take())
            .map(|entry| entry.owner)
            .collect()
    }
}
impl<T: Owner> Pool<T> {
    /// The home's server and this seat's use of it. A server with other
    /// settings is replaced only when no seat uses it and no conversation is
    /// open on it (#836). `create` is handed the server it replaces.
    pub fn acquire(
        &self,
        home: &str,
        identity: &str,
        config: &str,
        waits: Waits,
        create: impl FnOnce(Option<&T>) -> Result<T, String>,
    ) -> Result<(Arc<T>, Use), String> {
        let slot = self.slot(home);
        let leave_by = Instant::now() + waits.leave;
        let mut unload_by = None;
        loop {
            let mut held = slot.lock();
            self.check_open()?;
            if let Some(entry) = &held.live {
                if entry.identity != identity {
                    return Err("同じ認証 HOME のログインが変わりました。既存席を保護するため、Pullcept を再起動してから接続してください。".into());
                }
                if entry.config == config {
                    return Ok((entry.owner.clone(), Use::new(&entry.seats)));
                }
                entry.owner.check()?;
                let (staying, leaving) = {
                    let count = entry.seats.0.lock();
                    (count.staying, count.leaving)
                };
                if staying > 0 {
                    return Err(OTHER_SEATS.into());
                }
                if leaving > 0 {
                    if Instant::now() >= leave_by {
                        return Err(SEAT_LEAVING.into());
                    }
                    drop(held);
                    std::thread::sleep(Duration::from_millis(50));
                    continue;
                }
                if entry.owner.open_threads().map_err(|_| USE_UNKNOWN)? {
                    if Instant::now() >= *unload_by.get_or_insert_with(|| Instant::now() + waits.unload) {
                        return Err(OPEN_THREADS.into());
                    }
                    drop(held);
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                }
                // No seat can join while the slot is held, so nothing but a
                // phone could have come since the look just above.
                entry.owner.stop()?;
                held.replaced = held.live.take().map(|entry| entry.owner);
                self.check_open()?;
            }
            let owner = Arc::new(create(held.replaced.as_deref())?);
            let seats = Arc::new(Seats::default());
            let used = Use::new(&seats);
            held.replaced = None;
            held.live = Some(Entry {
                identity: identity.into(),
                config: config.into(),
                owner: owner.clone(),
                seats,
            });
            return Ok((owner, used));
        }
    }
    /// Asked before a restart stops its own seat (`own`): refuse one whose new
    /// settings differ while another seat stays on the server. Everything else
    /// is left to the start.
    pub fn check_restart(
        &self,
        home: &str,
        identity: &str,
        config: &str,
        own: Option<&Use>,
    ) -> Result<(), String> {
        let Some(slot) = self.state.lock().slots.get(home).cloned() else {
            return Ok(());
        };
        let held = slot.lock();
        let Some(entry) = &held.live else {
            return Ok(());
        };
        if entry.identity != identity || entry.config == config {
            return Ok(());
        }
        let count = entry.seats.0.lock();
        let own = own.is_some_and(|own| {
            Arc::ptr_eq(&own.seats, &entry.seats) && !own.leaving.load(Ordering::Acquire)
        });
        if count.staying > usize::from(own) {
            entry.owner.check()?;
            return Err(RESTART_REFUSED.into());
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Threads(Mutex<HashSet<String>>);
pub struct ThreadLease {
    registry: Arc<Threads>,
    id: String,
}
impl ThreadLease {
    pub fn claim(registry: &Arc<Threads>, id: &str) -> Result<Self, String> {
        if !registry.0.lock().insert(id.into()) {
            return Err("この会話は別の席で利用中です。".into());
        }
        Ok(Self {
            registry: registry.clone(),
            id: id.into(),
        })
    }
    /// A seat being stopped holds its lease until its observer has left the
    /// thread (#586); a restart started right after waits for that, within
    /// `within`, instead of failing on the seat it replaces.
    pub fn claim_within(registry: &Arc<Threads>, id: &str, within: Duration) -> Result<Self, String> {
        let deadline = Instant::now() + within;
        loop {
            match Self::claim(registry, id) {
                Err(_) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(50)),
                result => return result,
            }
        }
    }
}
impl Drop for ThreadLease {
    fn drop(&mut self) {
        self.registry.0.lock().remove(&self.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::{atomic::AtomicUsize, mpsc},
        thread,
    };
    const NOW: Waits = Waits {
        leave: Duration::ZERO,
        unload: Duration::ZERO,
    };
    const SOON: Waits = Waits {
        leave: Duration::from_secs(5),
        unload: Duration::from_secs(5),
    };
    /// A server whose state each test sets.
    #[derive(Default)]
    struct Fake {
        name: i32,
        ended: AtomicBool,
        open: AtomicBool,
        silent: AtomicBool,
        unstoppable: AtomicBool,
        stops: AtomicUsize,
        looks: AtomicUsize,
    }
    fn fake(name: i32) -> Fake {
        Fake {
            name,
            ..Default::default()
        }
    }
    impl Owner for Fake {
        fn check(&self) -> Result<(), String> {
            if self.ended.load(Ordering::SeqCst) {
                return Err("ended".into());
            }
            Ok(())
        }
        fn open_threads(&self) -> Result<bool, String> {
            self.looks.fetch_add(1, Ordering::SeqCst);
            if self.silent.load(Ordering::SeqCst) {
                return Err("private detail".into());
            }
            Ok(self.open.load(Ordering::SeqCst))
        }
        fn stop(&self) -> Result<(), String> {
            self.stops.fetch_add(1, Ordering::SeqCst);
            if self.unstoppable.load(Ordering::SeqCst) {
                return Err("still running".into());
            }
            Ok(())
        }
    }
    fn refused(pool: &Pool<Fake>, waits: Waits) -> String {
        pool.acquire("h", "a", "new", waits, |_| panic!("must not start a second server"))
            .err()
            .unwrap()
    }
    #[test]
    fn unused_server_with_other_settings_is_stopped_before_its_replacement_starts() {
        let pool = Pool::default();
        let (old, used) = pool.acquire("h", "a", "old", NOW, |_| Ok(fake(1))).unwrap();
        drop(used);
        let (new, _used) = pool
            .acquire("h", "a", "new", NOW, |replaced| {
                assert_eq!(replaced.unwrap().stops.load(Ordering::SeqCst), 1);
                Ok(fake(2))
            })
            .unwrap();
        assert_eq!(new.name, 2);
        assert_eq!(old.stops.load(Ordering::SeqCst), 1);
        let (joined, _used) = pool.acquire("h", "a", "new", NOW, |_| panic!()).unwrap();
        assert!(Arc::ptr_eq(&new, &joined));
        assert_eq!(pool.close().len(), 1);
    }
    #[test]
    fn a_seat_that_stays_refuses_the_replacement_at_once() {
        let pool = Pool::default();
        // Held from the start itself, before the seat has any thread.
        let (old, _starting) = pool.acquire("h", "a", "old", NOW, |_| Ok(fake(1))).unwrap();
        let begun = Instant::now();
        assert_eq!(refused(&pool, SOON), OTHER_SEATS);
        assert!(begun.elapsed() < Duration::from_secs(2));
        assert_eq!(old.stops.load(Ordering::SeqCst), 0);
        assert_eq!(old.looks.load(Ordering::SeqCst), 0);
    }
    #[test]
    fn a_leaving_seat_is_waited_for_and_still_counts_until_it_has_left() {
        let pool = Pool::default();
        let (old, used) = pool.acquire("h", "a", "old", NOW, |_| Ok(fake(1))).unwrap();
        used.leave();
        used.leave();
        assert_eq!(refused(&pool, NOW), SEAT_LEAVING);
        assert_eq!(old.stops.load(Ordering::SeqCst), 0);
        let left = Arc::new(AtomicBool::new(false));
        let gone = left.clone();
        let leaving = thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            gone.store(true, Ordering::SeqCst);
            drop(used);
        });
        let (new, _used) = pool
            .acquire("h", "a", "new", SOON, |_| {
                assert!(left.load(Ordering::SeqCst));
                Ok(fake(2))
            })
            .unwrap();
        assert_eq!(new.name, 2);
        leaving.join().unwrap();
    }
    #[test]
    fn an_open_or_unreadable_conversation_keeps_the_server() {
        let pool = Pool::default();
        let (old, used) = pool.acquire("h", "a", "old", NOW, |_| Ok(fake(1))).unwrap();
        drop(used);
        old.open.store(true, Ordering::SeqCst);
        assert_eq!(refused(&pool, NOW), OPEN_THREADS);
        old.silent.store(true, Ordering::SeqCst);
        assert_eq!(refused(&pool, SOON), USE_UNKNOWN);
        assert_eq!(old.stops.load(Ordering::SeqCst), 0);
        old.silent.store(false, Ordering::SeqCst);
        // The last unsubscribe unloads a conversation a moment later.
        let unloading = old.clone();
        let unload = thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            unloading.open.store(false, Ordering::SeqCst);
        });
        assert!(pool.acquire("h", "a", "new", SOON, |_| Ok(fake(2))).is_ok());
        unload.join().unwrap();
    }
    #[test]
    fn an_ended_or_unstoppable_server_is_not_followed_by_a_second() {
        let pool = Pool::default();
        let (old, used) = pool.acquire("h", "a", "old", NOW, |_| Ok(fake(1))).unwrap();
        drop(used);
        old.unstoppable.store(true, Ordering::SeqCst);
        assert_eq!(refused(&pool, NOW), "still running");
        old.ended.store(true, Ordering::SeqCst);
        assert_eq!(refused(&pool, NOW), "ended");
        assert_eq!(old.stops.load(Ordering::SeqCst), 1);
        assert_eq!(pool.close().len(), 1);
    }
    #[test]
    fn a_failed_replacement_hands_the_stopped_server_to_the_next_start() {
        let pool = Pool::default();
        let (_, used) = pool.acquire("h", "a", "old", NOW, |_| Ok(fake(1))).unwrap();
        drop(used);
        assert!(pool.acquire("h", "a", "new", NOW, |_| Err("no".into())).is_err());
        let (_, used) = pool
            .acquire("h", "a", "newer", NOW, |replaced| {
                assert_eq!(replaced.unwrap().name, 1);
                Ok(fake(2))
            })
            .unwrap();
        drop(used);
        assert!(pool
            .acquire("h", "a", "newest", NOW, |replaced| {
                assert_eq!(replaced.unwrap().name, 2);
                Ok(fake(3))
            })
            .is_ok());
    }
    #[test]
    fn a_start_during_the_replacement_waits_and_never_joins_the_old_server() {
        let pool = Arc::new(Pool::default());
        let (_, used) = pool.acquire("h", "a", "old", NOW, |_| Ok(fake(1))).unwrap();
        drop(used);
        let (creating, created) = mpsc::channel();
        let (release, released) = mpsc::channel::<()>();
        let replacing = {
            let pool = pool.clone();
            thread::spawn(move || {
                pool.acquire("h", "a", "new", NOW, |_| {
                    creating.send(()).unwrap();
                    released.recv().unwrap();
                    Ok(fake(2))
                })
                .unwrap()
            })
        };
        created.recv_timeout(Duration::from_secs(5)).unwrap();
        let second = {
            let pool = pool.clone();
            thread::spawn(move || pool.acquire("h", "a", "old", NOW, |_| panic!()).err())
        };
        // Another home is not held up by this one.
        let (done, other) = mpsc::channel();
        {
            let pool = pool.clone();
            thread::spawn(move || {
                done.send(pool.acquire("other", "b", "p", NOW, |_| Ok(fake(3))).is_ok())
            });
        }
        assert!(other.recv_timeout(Duration::from_secs(5)).unwrap());
        assert!(!second.is_finished());
        release.send(()).unwrap();
        let (new, _used) = replacing.join().unwrap();
        assert_eq!(new.name, 2);
        assert_eq!(second.join().unwrap().unwrap(), OTHER_SEATS);
    }
    #[test]
    fn restart_is_refused_before_its_stop_only_while_another_seat_stays() {
        let pool = Pool::default();
        assert!(pool.check_restart("h", "a", "new", None).is_ok());
        let (old, own) = pool.acquire("h", "a", "old", NOW, |_| Ok(fake(1))).unwrap();
        assert!(pool.check_restart("h", "a", "new", Some(&own)).is_ok());
        let (_, other) = pool.acquire("h", "a", "old", NOW, |_| panic!()).unwrap();
        assert_eq!(
            pool.check_restart("h", "a", "new", Some(&own)).unwrap_err(),
            RESTART_REFUSED
        );
        assert!(pool.check_restart("h", "a", "old", Some(&own)).is_ok());
        assert!(pool.check_restart("h", "b", "new", Some(&own)).is_ok());
        // A seat moving here from another server has no use of this one.
        let (_, elsewhere) = pool.acquire("h2", "a", "p", NOW, |_| Ok(fake(2))).unwrap();
        other.leave();
        assert!(pool.check_restart("h", "a", "new", Some(&own)).is_ok());
        assert!(pool.check_restart("h", "a", "new", Some(&elsewhere)).is_err());
        assert_eq!(old.stops.load(Ordering::SeqCst), 0);
    }
    #[test]
    fn first_start_race_last_lease_and_app_shutdown_have_one_owner() {
        let pool = Arc::new(Pool::default());
        let creates = Arc::new(AtomicUsize::new(0));
        let workers: Vec<_> = (0..8)
            .map(|_| {
                let p = pool.clone();
                let n = creates.clone();
                thread::spawn(move || {
                    p.acquire("home", "account", "process", NOW, |_| {
                        n.fetch_add(1, Ordering::SeqCst);
                        Ok(fake(7))
                    })
                    .unwrap()
                    .0
                })
            })
            .collect();
        let owners: Vec<_> = workers.into_iter().map(|w| w.join().unwrap()).collect();
        assert!(owners.iter().all(|o| Arc::ptr_eq(o, &owners[0])));
        assert_eq!(creates.load(Ordering::SeqCst), 1);
        let weak = Arc::downgrade(&owners[0]);
        drop(owners);
        assert!(weak.upgrade().is_some());
        let drained = pool.close();
        assert_eq!(drained.len(), 1);
        assert!(pool.close().is_empty());
        drop(drained);
        assert!(weak.upgrade().is_none());
        assert!(pool
            .acquire("home", "account", "process", NOW, |_| Ok(fake(8)))
            .is_err());
    }
    #[test]
    fn login_and_configuration_mismatch_do_not_replace_a_server_in_use() {
        let pool = Pool::default();
        let (a, used) = pool.acquire("home-A", "account-A", "p", NOW, |_| Ok(fake(1))).unwrap();
        let (same, _used) = pool.acquire("home-A", "account-A", "p", NOW, |_| panic!()).unwrap();
        assert!(Arc::ptr_eq(&a, &same));
        drop(used);
        assert!(pool.acquire("home-A", "account-A", "changed", NOW, |_| panic!()).is_err());
        let (b, _b) = pool.acquire("home-B", "account-B", "p", NOW, |_| Ok(fake(2))).unwrap();
        assert!(!Arc::ptr_eq(&a, &b));
        drop(_used);
        // Another login never replaces the server, not even an unused one.
        assert!(pool.acquire("home-A", "account-B", "changed", NOW, |_| panic!()).is_err());
        assert_eq!(a.stops.load(Ordering::SeqCst), 0);
        assert_eq!(pool.close().len(), 2);
    }
    #[test]
    fn failed_start_can_retry_and_failed_claim_cannot_release_another_seat() {
        let pool = Pool::default();
        assert!(pool
            .acquire("h", "a", "p", NOW, |_| Err("fixture failure".into()))
            .is_err());
        assert_eq!(pool.acquire("h", "a", "p", NOW, |_| Ok(fake(1))).unwrap().0.name, 1);
        let registry = Arc::new(Threads::default());
        let lease = ThreadLease::claim(&registry, "A").unwrap();
        assert!(ThreadLease::claim(&registry, "A").is_err());
        assert!(ThreadLease::claim(&registry, "A").is_err());
        drop(lease);
        assert!(ThreadLease::claim(&registry, "A").is_ok());
    }
    #[test]
    fn claim_within_waits_for_the_leaving_seat_and_still_refuses_a_held_one() {
        let registry = Arc::new(Threads::default());
        let leaving = ThreadLease::claim(&registry, "A").unwrap();
        let release = thread::spawn(move || {
            thread::sleep(Duration::from_millis(200));
            drop(leaving);
        });
        assert!(ThreadLease::claim_within(&registry, "A", Duration::from_secs(5)).is_ok());
        release.join().unwrap();
        let _held = ThreadLease::claim(&registry, "B").unwrap();
        let started = Instant::now();
        assert!(ThreadLease::claim_within(&registry, "B", Duration::from_millis(200)).is_err());
        assert!(started.elapsed() >= Duration::from_millis(200));
    }
}
