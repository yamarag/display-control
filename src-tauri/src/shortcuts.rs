use crate::monitor::models::{Model, Target};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::str::FromStr;
use tauri_plugin_global_shortcut::{Modifiers, Shortcut};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ShortcutError {
    Invalid,
    NeedsModifier,
    Duplicate,
    InUse,
    SaveFailed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortcutState {
    pub target: String,
    pub accelerator: Option<String>,
    pub error: Option<ShortcutError>,
}

/// Registers one combination with the OS. `register` is false when the OS refuses it
/// (for example another app holds it).
pub trait Registrar {
    fn register(&self, accelerator: &str) -> bool;
    fn unregister(&self, accelerator: &str);
}

struct Entry {
    target: Target,
    accelerator: Option<String>,
    parsed: Option<Shortcut>,
}

/// What this book did with the OS for one combination: the text it registered, and
/// whether the OS accepted it.
struct Live {
    text: String,
    accepted: bool,
}

pub struct ShortcutBook<R: Registrar> {
    registrar: R,
    entries: Vec<Entry>,
    live: HashMap<Shortcut, Live>,
    paused: bool,
}

/// Parses with the plugin's own rules, so `Ctrl+Alt+1` equals `Control+Alt+Digit1`.
/// A combination needs Control, Alt or Super so it does not get in the way of typing.
fn parse(accelerator: &str) -> Result<Shortcut, ShortcutError> {
    let shortcut = Shortcut::from_str(accelerator).map_err(|_| ShortcutError::Invalid)?;
    let needed = Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER;
    if shortcut.mods.intersects(needed) {
        Ok(shortcut)
    } else {
        Err(ShortcutError::NeedsModifier)
    }
}

impl<R: Registrar> ShortcutBook<R> {
    /// Never fails: values that cannot be used (unknown keys, unparsable or clashing
    /// combinations) are left empty and the rest still work.
    pub fn start(
        registrar: R,
        models: &'static [Model],
        saved: &BTreeMap<String, Option<String>>,
    ) -> Self {
        let mut entries = Vec::new();
        for model in models {
            let mut used: HashSet<Shortcut> = HashSet::new();
            let mut slots: Vec<(Target, Option<String>)> = Vec::new();
            for input in model.inputs {
                slots.push((Target { model, input }, None));
            }
            // Saved values first, so they win over defaults.
            let mut decided = vec![false; slots.len()];
            for (i, (target, slot)) in slots.iter_mut().enumerate() {
                if let Some(value) = saved.get(&target.key()) {
                    decided[i] = true;
                    if let Some(text) = value
                        && let Ok(p) = parse(text)
                        && used.insert(p)
                    {
                        *slot = Some(text.clone());
                    }
                }
            }
            for (i, (_, slot)) in slots.iter_mut().enumerate() {
                if !decided[i]
                    && let Some(text) = Model::default_shortcut(i)
                    && let Ok(p) = parse(&text)
                    && used.insert(p)
                {
                    *slot = Some(text);
                }
            }
            for (target, accelerator) in slots {
                let parsed = accelerator.as_deref().and_then(|t| parse(t).ok());
                entries.push(Entry {
                    target,
                    accelerator,
                    parsed,
                });
            }
        }
        let mut book = ShortcutBook {
            registrar,
            entries,
            live: HashMap::new(),
            paused: false,
        };
        book.reconcile();
        book
    }

    pub fn states(&self) -> Vec<ShortcutState> {
        self.entries
            .iter()
            .map(|e| ShortcutState {
                target: e.target.key(),
                accelerator: e.accelerator.clone(),
                error: e
                    .parsed
                    .and_then(|p| self.live.get(&p))
                    .filter(|live| !live.accepted)
                    .map(|_| ShortcutError::InUse),
            })
            .collect()
    }

    pub fn set(
        &mut self,
        target: Target,
        accelerator: Option<String>,
    ) -> Result<(), ShortcutError> {
        let key = target.key();
        let index = self
            .entries
            .iter()
            .position(|e| e.target.key() == key)
            .ok_or(ShortcutError::Invalid)?;
        let parsed = match &accelerator {
            None => None,
            Some(text) => {
                let p = parse(text)?;
                let clash = self.entries.iter().enumerate().any(|(i, e)| {
                    i != index && e.target.model.id == target.model.id && e.parsed == Some(p)
                });
                if clash {
                    return Err(ShortcutError::Duplicate);
                }
                self.claim(p, text)?;
                Some(p)
            }
        };
        self.entries[index].accelerator = accelerator;
        self.entries[index].parsed = parsed;
        self.reconcile();
        Ok(())
    }

    /// Makes sure the OS accepts `shortcut`. While not paused, a new registration is kept
    /// (and `reconcile` later drops it if nobody ends up using it).
    fn claim(&mut self, shortcut: Shortcut, text: &str) -> Result<(), ShortcutError> {
        if self.live.get(&shortcut).is_some_and(|l| l.accepted) {
            return Ok(());
        }
        if !self.registrar.register(text) {
            return Err(ShortcutError::InUse);
        }
        if self.paused {
            self.registrar.unregister(text);
        } else {
            self.live.insert(
                shortcut,
                Live {
                    text: text.to_string(),
                    accepted: true,
                },
            );
        }
        Ok(())
    }

    pub fn pause(&mut self) {
        self.paused = true;
        self.reconcile();
    }

    pub fn resume(&mut self) {
        self.paused = false;
        self.reconcile();
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Puts back what `target` had before a `set`. Unlike `set` it never refuses: a combination
    /// that another app holds comes back with its `InUse` error.
    pub fn restore(&mut self, target: Target, accelerator: Option<String>) {
        let key = target.key();
        if let Some(entry) = self.entries.iter_mut().find(|e| e.target.key() == key) {
            entry.parsed = accelerator.as_deref().and_then(|text| parse(text).ok());
            entry.accelerator = accelerator;
            self.reconcile();
        }
    }

    /// Inputs of every model that use this combination.
    pub fn targets_for(&self, accelerator: &str) -> Vec<Target> {
        let Ok(p) = parse(accelerator) else {
            return Vec::new();
        };
        self.entries
            .iter()
            .filter(|e| e.parsed == Some(p))
            .map(|e| e.target)
            .collect()
    }

    /// Every input is written out, including defaults and cleared ones, so that
    /// `start(.., &book.to_saved())` gives the same states even if the defaults change.
    pub fn to_saved(&self) -> BTreeMap<String, Option<String>> {
        self.entries
            .iter()
            .map(|e| (e.target.key(), e.accelerator.clone()))
            .collect()
    }

    /// Brings the OS registrations in line with the entries: one per combination in use,
    /// none while paused.
    fn reconcile(&mut self) {
        let mut wanted: HashMap<Shortcut, String> = HashMap::new();
        if !self.paused {
            for e in &self.entries {
                if let (Some(p), Some(text)) = (e.parsed, &e.accelerator) {
                    wanted.entry(p).or_insert_with(|| text.clone());
                }
            }
        }
        let gone: Vec<Shortcut> = self
            .live
            .keys()
            .filter(|p| !wanted.contains_key(p))
            .copied()
            .collect();
        for p in gone {
            if let Some(live) = self.live.remove(&p)
                && live.accepted
            {
                self.registrar.unregister(&live.text);
            }
        }
        for (p, text) in wanted {
            if !self.live.contains_key(&p) {
                let accepted = self.registrar.register(&text);
                self.live.insert(p, Live { text, accepted });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::monitor::models::{Connector, Method, Model, ModelInput};
    use std::cell::RefCell;
    use std::collections::{BTreeMap, BTreeSet};
    use std::rc::Rc;

    const fn input(id: &'static str, name: &'static str, connector: Connector) -> ModelInput {
        ModelInput {
            id,
            name,
            connector,
            value: 0,
        }
    }

    static TEST_MODELS: &[Model] = &[
        Model {
            id: "alpha",
            name: "Alpha",
            method: Method::EizoUsb { product_id: 1 },
            inputs: &[
                input("usbC", "USB-C", Connector::UsbC),
                input("displayPort", "DisplayPort", Connector::DisplayPort),
                input("hdmi1", "HDMI 1", Connector::Hdmi),
                input("hdmi2", "HDMI 2", Connector::Hdmi),
            ],
        },
        Model {
            id: "beta",
            name: "Beta",
            method: Method::EizoUsb { product_id: 2 },
            inputs: &[
                input("usbC", "USB-C", Connector::UsbC),
                input("displayPort", "DisplayPort", Connector::DisplayPort),
            ],
        },
    ];

    #[derive(Default)]
    struct Fake {
        registered: BTreeSet<String>,
        refuse: BTreeSet<String>,
        calls: Vec<String>,
    }

    #[derive(Clone, Default)]
    struct FakeRegistrar(Rc<RefCell<Fake>>);

    impl Registrar for FakeRegistrar {
        fn register(&self, accelerator: &str) -> bool {
            let mut f = self.0.borrow_mut();
            f.calls.push(format!("+{accelerator}"));
            if f.refuse.contains(accelerator) {
                return false;
            }
            f.registered.insert(accelerator.to_string())
        }
        fn unregister(&self, accelerator: &str) {
            let mut f = self.0.borrow_mut();
            f.calls.push(format!("-{accelerator}"));
            f.registered.remove(accelerator);
        }
    }

    impl FakeRegistrar {
        fn registered(&self) -> Vec<String> {
            self.0.borrow().registered.iter().cloned().collect()
        }
        fn refuse(&self, accelerator: &str) {
            self.0.borrow_mut().refuse.insert(accelerator.to_string());
        }
        fn count(&self, call: &str) -> usize {
            self.0.borrow().calls.iter().filter(|c| *c == call).count()
        }
    }

    fn book(saved: &[(&str, Option<&str>)]) -> (ShortcutBook<FakeRegistrar>, FakeRegistrar) {
        let fake = FakeRegistrar::default();
        let saved: BTreeMap<_, _> = saved
            .iter()
            .map(|(k, v)| (k.to_string(), v.map(str::to_string)))
            .collect();
        (ShortcutBook::start(fake.clone(), TEST_MODELS, &saved), fake)
    }

    fn target(key: &str) -> Target {
        Target::parse(TEST_MODELS, key).unwrap()
    }

    fn state(b: &ShortcutBook<FakeRegistrar>, key: &str) -> ShortcutState {
        b.states().into_iter().find(|s| s.target == key).unwrap()
    }

    fn accel(b: &ShortcutBook<FakeRegistrar>, key: &str) -> Option<String> {
        state(b, key).accelerator
    }

    #[test]
    fn defaults_follow_the_table_order_per_model() {
        let (b, fake) = book(&[]);
        assert_eq!(
            accel(&b, "alpha/usbC").as_deref(),
            Some("Control+Alt+Digit1")
        );
        assert_eq!(
            accel(&b, "alpha/hdmi2").as_deref(),
            Some("Control+Alt+Digit4")
        );
        assert_eq!(
            accel(&b, "beta/usbC").as_deref(),
            Some("Control+Alt+Digit1")
        );
        assert_eq!(b.states().len(), 6);
        assert_eq!(b.states()[0].target, "alpha/usbC");
        assert_eq!(fake.registered().len(), 4);
    }

    #[test]
    fn saved_values_are_merged_with_the_table() {
        let (b, fake) = book(&[
            ("alpha/displayPort", None),
            ("alpha/hdmi1", Some("Ctrl+Alt+7")),
            ("vga/x", Some("Control+Alt+Digit9")),
        ]);
        assert_eq!(
            accel(&b, "alpha/usbC").as_deref(),
            Some("Control+Alt+Digit1")
        );
        assert_eq!(accel(&b, "alpha/displayPort"), None);
        assert_eq!(accel(&b, "alpha/hdmi1").as_deref(), Some("Ctrl+Alt+7"));
        // alpha cleared Digit2 but beta still uses it
        assert_eq!(b.targets_for("Control+Alt+Digit2").len(), 1);
        assert!(
            fake.registered()
                .contains(&"Control+Alt+Digit2".to_string())
        );
        assert_eq!(b.states().len(), 6);
    }

    #[test]
    fn a_saved_value_wins_over_a_clashing_default_in_the_same_model() {
        // alpha/displayPort would default to Digit2; hdmi1 saved Digit2 (written another way).
        let (b, _) = book(&[("alpha/hdmi1", Some("Ctrl+Alt+2"))]);
        assert_eq!(accel(&b, "alpha/hdmi1").as_deref(), Some("Ctrl+Alt+2"));
        assert_eq!(accel(&b, "alpha/displayPort"), None);
        assert_eq!(state(&b, "alpha/displayPort").error, None);
    }

    #[test]
    fn unusable_saved_values_do_not_stop_startup() {
        let (b, _) = book(&[
            ("alpha/usbC", Some("Control+Nope")),
            ("alpha/displayPort", Some("Digit1")),
        ]);
        assert_eq!(accel(&b, "alpha/usbC"), None);
        assert_eq!(accel(&b, "alpha/displayPort"), None);
        assert_eq!(
            accel(&b, "alpha/hdmi1").as_deref(),
            Some("Control+Alt+Digit3")
        );
    }

    #[test]
    fn one_conflict_does_not_stop_the_others() {
        let fake = FakeRegistrar::default();
        fake.refuse("Control+Alt+Digit2");
        let b = ShortcutBook::start(fake.clone(), TEST_MODELS, &BTreeMap::new());
        assert_eq!(
            state(&b, "alpha/displayPort").error,
            Some(ShortcutError::InUse)
        );
        assert_eq!(
            state(&b, "beta/displayPort").error,
            Some(ShortcutError::InUse)
        );
        assert_eq!(state(&b, "alpha/usbC").error, None);
        assert_eq!(state(&b, "alpha/hdmi1").error, None);
        assert_eq!(state(&b, "alpha/hdmi2").error, None);
        assert_eq!(fake.registered().len(), 3);
    }

    #[test]
    fn models_can_share_a_shortcut() {
        let (mut b, fake) = book(&[]);
        assert_eq!(fake.count("+Control+Alt+Digit1"), 1);
        assert_eq!(b.targets_for("Ctrl+Alt+1").len(), 2);
        b.set(target("alpha/usbC"), None).unwrap();
        assert!(
            fake.registered()
                .contains(&"Control+Alt+Digit1".to_string())
        );
        assert_eq!(b.targets_for("Control+Alt+Digit1").len(), 1);
        b.set(target("beta/usbC"), None).unwrap();
        assert!(
            !fake
                .registered()
                .contains(&"Control+Alt+Digit1".to_string())
        );
        assert!(b.targets_for("Control+Alt+Digit1").is_empty());
    }

    #[test]
    fn rejects_bad_combinations_and_keeps_the_old_one() {
        let (mut b, fake) = book(&[]);
        let t = target("alpha/usbC");
        assert_eq!(
            b.set(t, Some("Digit1".into())),
            Err(ShortcutError::NeedsModifier)
        );
        assert_eq!(
            b.set(t, Some("Shift+KeyA".into())),
            Err(ShortcutError::NeedsModifier)
        );
        assert_eq!(
            b.set(t, Some("Control+Nope".into())),
            Err(ShortcutError::Invalid)
        );
        assert_eq!(
            b.set(t, Some("Ctrl+Alt+2".into())),
            Err(ShortcutError::Duplicate)
        );
        fake.refuse("Control+Alt+KeyZ");
        assert_eq!(
            b.set(t, Some("Control+Alt+KeyZ".into())),
            Err(ShortcutError::InUse)
        );
        assert_eq!(
            accel(&b, "alpha/usbC").as_deref(),
            Some("Control+Alt+Digit1")
        );
        assert!(
            fake.registered()
                .contains(&"Control+Alt+Digit1".to_string())
        );
        assert!(!fake.registered().contains(&"Control+Alt+KeyZ".to_string()));
        assert_eq!(state(&b, "alpha/usbC").error, None);
    }

    #[test]
    fn a_successful_set_moves_the_registration() {
        let (mut b, fake) = book(&[]);
        b.set(target("beta/usbC"), None).unwrap();
        b.set(target("alpha/usbC"), Some("Ctrl+Alt+KeyZ".into()))
            .unwrap();
        assert!(fake.registered().contains(&"Ctrl+Alt+KeyZ".to_string()));
        assert!(
            !fake
                .registered()
                .contains(&"Control+Alt+Digit1".to_string())
        );
        // setting the same combination again is not a duplicate of itself
        b.set(target("alpha/usbC"), Some("Control+Alt+KeyZ".into()))
            .unwrap();
    }

    #[test]
    fn paused_shortcuts_are_unregistered_and_come_back() {
        let (mut b, fake) = book(&[]);
        b.pause();
        assert!(fake.registered().is_empty());
        b.set(target("alpha/usbC"), Some("Control+Alt+KeyZ".into()))
            .unwrap();
        assert!(fake.registered().is_empty());
        fake.refuse("Control+Alt+KeyY");
        assert_eq!(
            b.set(target("alpha/displayPort"), Some("Control+Alt+KeyY".into())),
            Err(ShortcutError::InUse)
        );
        b.resume();
        b.resume();
        // Z, Digit1 (beta), Digit2, Digit3, Digit4
        assert_eq!(fake.registered().len(), 5);
        assert!(fake.registered().contains(&"Control+Alt+KeyZ".to_string()));
        assert_eq!(accel(&b, "alpha/usbC").as_deref(), Some("Control+Alt+KeyZ"));
    }

    #[test]
    fn restore_brings_back_a_combination_that_is_in_use_elsewhere() {
        let fake = FakeRegistrar::default();
        fake.refuse("Control+Alt+Digit4");
        let mut b = ShortcutBook::start(fake.clone(), TEST_MODELS, &BTreeMap::new());
        let before = b.states();
        b.set(target("alpha/hdmi2"), Some("Control+Alt+KeyZ".into()))
            .unwrap();
        b.restore(
            target("alpha/hdmi2"),
            Some("Control+Alt+Digit4".to_string()),
        );
        assert_eq!(b.states(), before);
        assert_eq!(state(&b, "alpha/hdmi2").error, Some(ShortcutError::InUse));
        assert!(!fake.registered().contains(&"Control+Alt+KeyZ".to_string()));
    }

    #[test]
    fn the_text_of_a_pressed_shortcut_finds_its_targets() {
        // The handler gets a `Shortcut`, not the text that was registered.
        let (b, _) = book(&[("alpha/hdmi2", Some("Shift+Super+ArrowUp"))]);
        for (text, count) in [("Control+Alt+Digit1", 2), ("Shift+Super+ArrowUp", 1)] {
            let pressed: Shortcut = text.parse().unwrap();
            assert_eq!(b.targets_for(&pressed.into_string()).len(), count);
        }
    }

    #[test]
    fn clearing_removes_the_registration() {
        let (mut b, fake) = book(&[]);
        b.set(target("alpha/hdmi2"), None).unwrap();
        assert!(
            !fake
                .registered()
                .contains(&"Control+Alt+Digit4".to_string())
        );
        assert_eq!(b.to_saved().get("alpha/hdmi2"), Some(&None));
    }

    #[test]
    fn to_saved_round_trips() {
        let (mut b, _) = book(&[("alpha/hdmi1", Some("Ctrl+Alt+2"))]);
        b.set(target("beta/usbC"), None).unwrap();
        let saved = b.to_saved();
        assert_eq!(saved.len(), 6);
        let fake = FakeRegistrar::default();
        let again = ShortcutBook::start(fake, TEST_MODELS, &saved);
        assert_eq!(again.states(), b.states());
    }
}
