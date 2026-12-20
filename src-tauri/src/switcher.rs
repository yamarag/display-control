//! Sends one command per press, one press at a time.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::monitor::{Model, MonitorLink, SwitchError, Target};

/// Presses of the same input within this time after it was sent are ignored. It is measured from
/// the later of the press and the end of the send, so presses that waited for a slow send are
/// ignored too.
pub const REPEAT_WINDOW: Duration = Duration::from_millis(1500);

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Sent,
    Ignored,
}

struct LastSent {
    key: String,
    /// The later of the press and the end of the send.
    at: Instant,
}

impl LastSent {
    /// The one rule for `is_repeat` and `switch`: a press of the same input, less than
    /// `REPEAT_WINDOW` after `at`. A press made before `at` counts as well.
    fn is_repeated_by(&self, key: &str, now: Instant) -> bool {
        self.key == key && now.saturating_duration_since(self.at) < REPEAT_WINDOW
    }
}

pub struct Switcher {
    link: Box<dyn MonitorLink>,
    /// Held while the link is in use, so only one caller talks to the monitors at a time.
    last_sent: Mutex<Option<LastSent>>,
}

impl Switcher {
    pub fn new(link: Box<dyn MonitorLink>) -> Self {
        Self {
            link,
            last_sent: Mutex::new(None),
        }
    }

    pub fn connected(&self) -> Result<Vec<&'static Model>, SwitchError> {
        let _guard = self.lock();
        self.link.connected()
    }

    /// Whether `switch` would ignore this press. It does not look at the monitors.
    pub fn is_repeat(&self, target: Target, now: Instant) -> bool {
        self.lock()
            .as_ref()
            .is_some_and(|last| last.is_repeated_by(&target.key(), now))
    }

    /// Sends the command once. `now` is the time of the press. The repeat window starts at the end
    /// of a successful send if that is later than the press: looking for the monitors can take
    /// longer than the window, and a press made meanwhile must not send a second time.
    pub fn switch(&self, target: Target, now: Instant) -> Result<Outcome, SwitchError> {
        let mut last_sent = self.lock();
        let key = target.key();
        if let Some(last) = &*last_sent
            && last.is_repeated_by(&key, now)
        {
            return Ok(Outcome::Ignored);
        }
        self.link.switch(target)?;
        *last_sent = Some(LastSent {
            key,
            at: now.max(Instant::now()),
        });
        Ok(Outcome::Sent)
    }

    fn lock(&self) -> MutexGuard<'_, Option<LastSent>> {
        // The value is only replaced after a send, so it is valid even if the link panicked.
        self.last_sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Barrier};
    use std::thread;

    use crate::monitor::{Connector, Method, ModelInput};

    static INPUTS: &[ModelInput] = &[
        ModelInput {
            id: "usbC",
            name: "USB-C",
            connector: Connector::UsbC,
            value: 1,
        },
        ModelInput {
            id: "displayPort",
            name: "DisplayPort",
            connector: Connector::DisplayPort,
            value: 2,
        },
    ];

    static TEST_MODELS: &[Model] = &[
        Model {
            id: "first",
            name: "First",
            method: Method::EizoUsb { product_id: 1 },
            inputs: INPUTS,
        },
        Model {
            id: "second",
            name: "Second",
            method: Method::EizoUsb { product_id: 2 },
            inputs: INPUTS,
        },
    ];

    /// Records the keys it was asked to send and returns the queued results, then `Ok`.
    #[derive(Clone, Default)]
    struct FakeLink {
        sent: Arc<Mutex<Vec<String>>>,
        results: Arc<Mutex<VecDeque<Result<(), SwitchError>>>>,
    }

    impl FakeLink {
        fn sent(&self) -> Vec<String> {
            self.sent.lock().unwrap().clone()
        }
    }

    impl MonitorLink for FakeLink {
        fn connected(&self) -> Result<Vec<&'static Model>, SwitchError> {
            Ok(TEST_MODELS.iter().collect())
        }

        fn switch(&self, target: Target) -> Result<(), SwitchError> {
            self.sent.lock().unwrap().push(target.key());
            self.results.lock().unwrap().pop_front().unwrap_or(Ok(()))
        }
    }

    /// Presses the keys at the given milliseconds and returns the outcomes.
    fn press(link: &FakeLink, presses: &[(u64, &str)]) -> Vec<Result<Outcome, SwitchError>> {
        let switcher = Switcher::new(Box::new(link.clone()));
        let start = Instant::now();
        presses
            .iter()
            .map(|(ms, key)| {
                let target = Target::parse(TEST_MODELS, key).unwrap();
                switcher.switch(target, start + Duration::from_millis(*ms))
            })
            .collect()
    }

    #[test]
    fn repeated_press_sends_once() {
        let link = FakeLink::default();
        let outcomes = press(
            &link,
            &[(0, "first/usbC"), (100, "first/usbC"), (1400, "first/usbC")],
        );
        assert_eq!(
            outcomes,
            [
                Ok(Outcome::Sent),
                Ok(Outcome::Ignored),
                Ok(Outcome::Ignored)
            ]
        );
        assert_eq!(link.sent(), ["first/usbC"]);
    }

    #[test]
    fn is_repeat_answers_like_switch() {
        let link = FakeLink::default();
        let switcher = Switcher::new(Box::new(link.clone()));
        let start = Instant::now();
        let after = |ms| start + Duration::from_millis(ms);
        let [first, other] =
            ["first/usbC", "first/displayPort"].map(|key| Target::parse(TEST_MODELS, key).unwrap());

        link.results
            .lock()
            .unwrap()
            .push_back(Err(SwitchError::SendFailed));
        assert!(!switcher.is_repeat(first, start));
        switcher.switch(first, start).unwrap_err();
        assert!(!switcher.is_repeat(first, start), "a failed send counts");

        switcher.switch(first, start).unwrap();
        // The window starts when the send ended, a moment after `start`: keep away from the edge.
        assert!(switcher.is_repeat(first, after(1400)));
        assert!(!switcher.is_repeat(first, after(1600)));
        assert!(!switcher.is_repeat(other, after(100)));
        // Asking sends nothing: only the failed send and the good one.
        assert_eq!(link.sent().len(), 2);
    }

    #[test]
    fn same_input_is_sent_again_after_the_window() {
        let link = FakeLink::default();
        // The ignored press at 1000 ms does not extend the window.
        let outcomes = press(
            &link,
            &[
                (0, "first/usbC"),
                (1000, "first/usbC"),
                (1600, "first/usbC"),
            ],
        );
        assert_eq!(
            outcomes,
            [Ok(Outcome::Sent), Ok(Outcome::Ignored), Ok(Outcome::Sent)]
        );
        assert_eq!(link.sent(), ["first/usbC", "first/usbC"]);
    }

    #[test]
    fn the_window_is_exactly_the_repeat_window_after_the_time_it_starts_at() {
        let at = Instant::now();
        let last = LastSent {
            key: "first/usbC".into(),
            at,
        };
        let just_before = at + REPEAT_WINDOW - Duration::from_nanos(1);
        assert!(last.is_repeated_by("first/usbC", just_before));
        assert!(!last.is_repeated_by("first/usbC", at + REPEAT_WINDOW));
        assert!(last.is_repeated_by("first/usbC", at));
        assert!(!last.is_repeated_by("first/displayPort", at));
    }

    /// Takes `SLOW` to send.
    struct SlowLink(FakeLink);

    const SLOW: Duration = Duration::from_millis(100);

    impl MonitorLink for SlowLink {
        fn connected(&self) -> Result<Vec<&'static Model>, SwitchError> {
            self.0.connected()
        }

        fn switch(&self, target: Target) -> Result<(), SwitchError> {
            thread::sleep(SLOW);
            self.0.switch(target)
        }
    }

    #[test]
    fn the_window_starts_when_the_send_ends() {
        let link = FakeLink::default();
        let switcher = Switcher::new(Box::new(SlowLink(link.clone())));
        let start = Instant::now();
        let first = Target::parse(TEST_MODELS, "first/usbC").unwrap();
        let after = |ms| start + Duration::from_millis(ms);

        assert_eq!(switcher.switch(first, start), Ok(Outcome::Sent));
        // Pressed while the send was going on: a repeat, however the window is measured.
        assert_eq!(switcher.switch(first, after(50)), Ok(Outcome::Ignored));
        assert!(switcher.is_repeat(first, after(50)));
        // 1550 ms after the press is past the window, but only about 1450 ms after the send.
        assert_eq!(switcher.switch(first, after(1550)), Ok(Outcome::Ignored));
        assert!(switcher.is_repeat(first, after(1550)));
        assert_eq!(link.sent(), ["first/usbC"]);
    }

    #[test]
    fn different_input_is_sent_immediately() {
        let link = FakeLink::default();
        let outcomes = press(&link, &[(0, "first/usbC"), (100, "first/displayPort")]);
        assert_eq!(outcomes, [Ok(Outcome::Sent), Ok(Outcome::Sent)]);
        assert_eq!(link.sent(), ["first/usbC", "first/displayPort"]);
    }

    #[test]
    fn same_connector_on_another_model_is_sent_immediately() {
        let link = FakeLink::default();
        let outcomes = press(&link, &[(0, "first/usbC"), (100, "second/usbC")]);
        assert_eq!(outcomes, [Ok(Outcome::Sent), Ok(Outcome::Sent)]);
        assert_eq!(link.sent(), ["first/usbC", "second/usbC"]);
    }

    #[test]
    fn failed_press_does_not_block_the_retry() {
        let link = FakeLink::default();
        link.results
            .lock()
            .unwrap()
            .push_back(Err(SwitchError::MonitorNotFound));
        let outcomes = press(&link, &[(0, "first/usbC"), (100, "first/usbC")]);
        assert_eq!(
            outcomes,
            [Err(SwitchError::MonitorNotFound), Ok(Outcome::Sent)]
        );
        assert_eq!(link.sent(), ["first/usbC", "first/usbC"]);
    }

    #[test]
    fn connected_returns_the_models_of_the_link() {
        let switcher = Switcher::new(Box::new(FakeLink::default()));
        let ids: Vec<_> = switcher.connected().unwrap().iter().map(|m| m.id).collect();
        assert_eq!(ids, ["first", "second"]);
    }

    /// Fails the test when two calls overlap.
    #[derive(Default)]
    struct OneAtATimeLink {
        busy: AtomicBool,
    }

    impl OneAtATimeLink {
        fn work(&self) {
            assert!(!self.busy.swap(true, Ordering::SeqCst), "calls overlap");
            thread::sleep(Duration::from_millis(20));
            self.busy.store(false, Ordering::SeqCst);
        }
    }

    impl MonitorLink for OneAtATimeLink {
        fn connected(&self) -> Result<Vec<&'static Model>, SwitchError> {
            self.work();
            Ok(Vec::new())
        }

        fn switch(&self, _target: Target) -> Result<(), SwitchError> {
            self.work();
            Ok(())
        }
    }

    #[test]
    fn presses_at_the_same_time_go_one_by_one() {
        let switcher = Switcher::new(Box::new(OneAtATimeLink::default()));
        let barrier = Barrier::new(4);
        let now = Instant::now();
        let mut outcomes = thread::scope(|scope| {
            let press = |key| {
                let (switcher, barrier) = (&switcher, &barrier);
                scope.spawn(move || {
                    barrier.wait();
                    switcher.switch(Target::parse(TEST_MODELS, key).unwrap(), now)
                })
            };
            let same = [press("first/usbC"), press("first/usbC")];
            scope.spawn(|| {
                barrier.wait();
                switcher.connected()
            });
            barrier.wait();
            same.map(|handle| handle.join().unwrap().unwrap())
        });
        outcomes.sort_by_key(|outcome| *outcome == Outcome::Ignored);
        assert_eq!(outcomes, [Outcome::Sent, Outcome::Ignored]);
    }
}
