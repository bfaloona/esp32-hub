use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use super::*;
use crate::fake::{MemStore, MemValue};

fn with(entries: &[(&str, MemValue)]) -> MemStore {
    let mut store = MemStore::default();
    for (key, value) in entries {
        store.map.insert(String::from(*key), value.clone());
    }
    store
}

fn good(store: &MemStore) -> Settings {
    Settings::load(Some(store), StoreState::Good)
}

/// A store at the current schema.
fn current() -> MemStore {
    with(&[("schema", MemValue::U32(SCHEMA))])
}

fn healthy_settings(store: &MemStore) -> Settings {
    let mut settings = good(store);
    settings.healthy();
    settings
}

// Step 1: the store and the checked reads.

#[test]
fn mem_store_round_trip() {
    let mut store = MemStore::default();
    store.set_u32("n", 7).unwrap();
    store.set_str("s", "text").unwrap();
    store.set_blob("b", &[1, 2, 3]).unwrap();
    assert_eq!(store.get_u32("n"), Ok(Some(7)));
    assert_eq!(store.get_str("s"), Ok(Some(String::from("text"))));
    assert_eq!(store.get_blob("b"), Ok(Some(vec![1, 2, 3])));
    assert_eq!(store.get_u32("missing"), Ok(None));
    assert_eq!(store.remove("n"), Ok(true));
    assert_eq!(store.get_u32("n"), Ok(None));
}

#[test]
fn mem_store_full_reports_full() {
    let mut store = MemStore {
        size_limit: Some(2),
        ..MemStore::default()
    };
    store.set_u32("a", 1).unwrap();
    store.set_u32("b", 2).unwrap();
    assert_eq!(store.set_u32("c", 3), Err(KvError::Full));
    // A rewrite of a present key fits.
    assert_eq!(store.set_u32("a", 9), Ok(()));
}

#[test]
fn raw_read_of_wrong_type_is_none() {
    let store = with(&[("k", MemValue::Str(String::from("x")))]);
    assert_eq!(store.raw_u32("k"), Ok(None));
}

#[test]
fn get_of_wrong_type_is_wrong_type() {
    let store = with(&[("k", MemValue::Str(String::from("x")))]);
    assert_eq!(store.get_u32("k"), Err(KvError::WrongType));
    assert_eq!(store.get_blob("k"), Err(KvError::WrongType));
}

// Step 2: the key table and the budget.

#[test]
fn key_names_fit_and_are_unique() {
    let mut names: Vec<&str> = Key::ALL.iter().map(|k| k.name()).collect();
    names.push(KEY_SCHEMA);
    names.push(KEY_AP_NAME);
    names.extend(SecretId::ALL.iter().map(|id| id.key()));
    names.extend([NS_SETTINGS, NS_SECRETS, NS_CRASH]);
    for name in &names {
        assert!(!name.is_empty() && name.len() <= 15, "{name}");
    }
    let mut sorted = names.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), names.len());
}

/// NVS entries of a string value of `len` bytes, its key included.
fn str_entries(len: usize) -> usize {
    MemValue::Str("x".repeat(len)).entries()
}

#[test]
fn budget_entries_within_limit() {
    // Each key at its largest size.
    let hub = Key::ALL.len() + 1 /* schema */ + str_entries(AP_NAME_MAX);
    let secrets = SecretId::ALL.len() * str_entries(SECRET_MAX);
    assert_eq!(hub, 9);
    assert_eq!(secrets, 6);
    // The budget table of RT-22 (settings store).
    let (hub_allowed, secrets_allowed, crash, reserve, namespaces) = (48, 12, 48, 96, 6);
    assert!(hub <= hub_allowed && secrets <= secrets_allowed);
    let live = hub_allowed + secrets_allowed + crash + reserve + namespaces;
    assert_eq!(live, 210);
    // Measured on the board: the first "full" at 378 live entries. The rule
    // keeps one page (126) and the largest value (a 512-byte blob) free.
    let largest = MemValue::Blob(vec![0; 512]).entries();
    assert_eq!(largest, 18);
    assert!(live <= 378 - 126 - largest);
}

// Step 3: the load.

#[test]
fn load_missing_gives_defaults_and_writes_nothing() {
    let store = MemStore::default();
    let settings = good(&store);
    for key in Key::ALL {
        assert_eq!(settings.get(key), key.default_value());
    }
    assert_eq!(settings.idle_config(), IdleConfig::DEFAULT);
    assert_eq!(store.writes, 0);
    assert!(!settings.status().read_only);
    assert_eq!(settings.status().schema_found, None);
}

#[test]
fn load_out_of_range_is_limited() {
    let store = with(&[
        ("schema", MemValue::U32(SCHEMA)),
        ("bright", MemValue::U32(5000)),
        ("dim_percent", MemValue::U32(0)),
    ]);
    let settings = good(&store);
    assert_eq!(settings.get(Key::Brightness), 100);
    assert_eq!(settings.get(Key::DimPercent), 1);
    assert_eq!(settings.status().defaults_used, 2);
    assert_eq!(store.writes, 0);
}

#[test]
fn load_wrong_type_gives_default() {
    let store = with(&[
        ("schema", MemValue::U32(SCHEMA)),
        ("dim_after_s", MemValue::Str(String::from("45"))),
        ("off_after_s", MemValue::U32(300)),
    ]);
    let settings = good(&store);
    assert_eq!(settings.get(Key::DimAfterS), 30);
    assert_eq!(settings.get(Key::OffAfterS), 300);
    assert_eq!(settings.status().defaults_used, 1);
}

#[test]
fn load_without_store_gives_defaults() {
    for state in [StoreState::Unavailable, StoreState::NewerFormat] {
        let settings = Settings::load(None, state);
        assert_eq!(settings.idle_config(), IdleConfig::DEFAULT);
        assert!(settings.status().read_only);
        assert!(settings.status().notice().is_some());
    }
    // A handle with a state that is not usable is not read.
    let store = with(&[("bright", MemValue::U32(40))]);
    let settings = Settings::load(Some(&store), StoreState::NewerFormat);
    assert_eq!(settings.get(Key::Brightness), 100);
}

// Step 4: the schema.

#[test]
fn schema_first_start_writes_version() {
    let store = MemStore::default();
    let mut settings = good(&store);
    settings.healthy();
    let batch = settings.due(40_000_000, false).expect("schema batch");
    assert_eq!(batch.settings, vec![Write::U32("schema", SCHEMA)]);
    assert!(settings.due(41_000_000, false).is_none());
}

#[test]
fn schema_write_waits_for_the_healthy_mark() {
    let store = MemStore::default();
    let mut settings = good(&store);
    assert!(settings.due(20_000_000, false).is_none());
    assert!(settings.take_all().is_none());
    settings.healthy();
    assert!(settings.take_all().is_some());
}

static TEST_STEPS: &[Step] = &[Step {
    from: 0,
    adds: &[("new_key", 5)],
}];

#[test]
fn schema_older_runs_steps_and_writes_schema_last() {
    let store = with(&[("schema", MemValue::U32(0))]);
    let mut settings = Settings::load_with_steps(Some(&store), StoreState::Good, TEST_STEPS);
    settings.set(Key::Brightness, 50, 0);
    settings.healthy();
    let batch = settings.take_all().unwrap();
    assert_eq!(
        batch.settings,
        vec![
            Write::U32("bright", 50),
            Write::U32("new_key", 5),
            Write::U32("schema", SCHEMA)
        ]
    );
    // At the current schema the step does not run.
    let store = current();
    let mut settings = Settings::load_with_steps(Some(&store), StoreState::Good, TEST_STEPS);
    settings.healthy();
    assert!(settings.take_all().is_none());
}

#[test]
fn schema_newer_runs_on_defaults_and_writes_nothing() {
    let store = with(&[
        ("schema", MemValue::U32(SCHEMA + 1)),
        ("bright", MemValue::U32(40)),
    ]);
    let mut sink = InlineSink::new(store, MemStore::default());
    let mut settings = good(&sink.settings);
    assert_eq!(settings.get(Key::Brightness), 100);
    assert!(settings.status().read_only);
    settings.healthy();
    settings.set(Key::Brightness, 70, 0);
    assert_eq!(settings.get(Key::Brightness), 70);
    for batch in [
        settings.due(30_000_000, false),
        settings.take_all(),
        settings.due(60_000_000, false),
    ]
    .into_iter()
    .flatten()
    {
        sink.send(batch);
    }
    assert_eq!(sink.settings.writes, 0);
    assert_eq!(settings.status().notice(), Some(NOTICE_NEWER));
}

#[test]
fn notice_text_for_each_state() {
    let status = |state, schema_found| StoreStatus {
        state,
        schema_found,
        read_only: false,
        defaults_used: 0,
        not_saved: false,
    };
    assert_eq!(status(StoreState::Good, Some(SCHEMA)).notice(), None);
    assert_eq!(status(StoreState::Good, None).notice(), None);
    assert_eq!(
        status(StoreState::Good, Some(SCHEMA + 1)).notice(),
        Some(NOTICE_NEWER)
    );
    assert_eq!(
        status(StoreState::NewerFormat, None).notice(),
        Some(NOTICE_NEWER)
    );
    assert_eq!(
        status(StoreState::ErasedAtStart, None).notice(),
        Some(NOTICE_ERASED)
    );
    assert_eq!(
        status(StoreState::Unavailable, None).notice(),
        Some(NOTICE_UNAVAILABLE)
    );
}

// Step 5: the rest rule.

#[test]
fn slider_drag_writes_once() {
    let mut sink = InlineSink::new(current(), MemStore::default());
    let mut settings = healthy_settings(&sink.settings);
    let base = sink.settings.writes;
    // 50 steps in 1 s, with the screen off (the rule's only window).
    for i in 0..50 {
        settings.set(Key::Brightness, 20 + i, i as i64 * 20_000);
        if let Some(batch) = settings.due(i as i64 * 20_000, false) {
            sink.send(batch);
        }
    }
    assert_eq!(sink.settings.writes, base);
    let batch = settings.due(1_000_000 + REST_US, false).unwrap();
    sink.send(batch);
    assert_eq!(sink.settings.writes, base + 1);
    assert_eq!(sink.settings.map.get("bright"), Some(&MemValue::U32(69)));
}

#[test]
fn nothing_is_due_while_the_screen_is_on() {
    let store = current();
    let mut settings = healthy_settings(&store);
    settings.set(Key::Brightness, 40, 0);
    assert!(settings.due(60_000_000, true).is_none());
    assert!(settings.due(60_000_000, false).is_some());
}

#[test]
fn max_wait_forces_a_write() {
    let store = current();
    let mut settings = healthy_settings(&store);
    let mut t = 0;
    let mut written = None;
    // A change every second never rests for 2 s.
    while t <= MAX_WAIT_US {
        settings.set(Key::DimAfterS, 40 + (t / 1_000_000) as u32, t);
        if let Some(batch) = settings.due(t, false) {
            written = Some((t, batch));
            break;
        }
        t += 1_000_000;
    }
    let (at, batch) = written.expect("written by the 10 s rule");
    assert_eq!(at, MAX_WAIT_US);
    assert_eq!(batch.settings.len(), 1);
}

#[test]
fn save_now_writes_at_once() {
    let mut sink = InlineSink::new(current(), MemStore::default());
    let mut settings = healthy_settings(&sink.settings);
    settings.set(Key::OffAfterS, 600, 0);
    // `save_now` takes everything at once, screen on or off.
    let batch = settings.take_all().unwrap();
    sink.send(batch);
    assert_eq!(
        sink.settings.map.get("off_after_s"),
        Some(&MemValue::U32(600))
    );
    assert!(settings.take_all().is_none());
}

#[test]
fn full_keeps_value_in_ram_and_sets_not_saved() {
    let mut store = current();
    store.full = true;
    let mut sink = InlineSink::new(store, MemStore::default());
    let mut settings = healthy_settings(&sink.settings);
    settings.set(Key::Brightness, 30, 0);
    sink.send(settings.take_all().unwrap());
    let report = sink.poll().unwrap();
    assert_eq!(report.failed, vec![("bright", KvError::Full)]);
    settings.report(&report);
    assert!(settings.status().not_saved);
    assert_eq!(settings.get(Key::Brightness), 30);
}

#[test]
fn a_failed_key_stops_the_batch_before_schema() {
    let mut store = MemStore {
        size_limit: Some(1),
        ..MemStore::default()
    };
    let mut secrets = MemStore::default();
    store.set_u32("dim_after_s", 30).unwrap();
    let batch = Batch {
        settings: vec![Write::U32("bright", 50), Write::U32("schema", SCHEMA)],
        ..Batch::default()
    };
    let report = batch.apply(&mut store, &mut secrets);
    assert_eq!(report.failed, vec![("bright", KvError::Full)]);
    assert_eq!(store.map.get("schema"), None);
}

// Step 6: brightness and idle.

#[test]
fn start_brightness_prefers_deep_sleep_value() {
    let store = with(&[
        ("schema", MemValue::U32(SCHEMA)),
        ("bright", MemValue::U32(70)),
    ]);
    let settings = good(&store);
    assert_eq!(
        settings.start_brightness(Some(40)),
        (40, BrightnessFrom::DeepSleep)
    );
    assert_eq!(
        settings.start_brightness(None),
        (70, BrightnessFrom::Stored)
    );
    let settings = good(&MemStore::default());
    assert_eq!(
        settings.start_brightness(None),
        (100, BrightnessFrom::Default)
    );
}

#[test]
fn stored_brightness_never_below_10() {
    let store = with(&[
        ("schema", MemValue::U32(SCHEMA)),
        ("bright", MemValue::U32(0)),
    ]);
    assert_eq!(good(&store).start_brightness(None).0, 10);
    let mut settings = good(&current());
    assert_eq!(settings.set(Key::Brightness, 3, 0), 10);
}

#[test]
fn idle_config_comes_from_settings() {
    let store = with(&[
        ("schema", MemValue::U32(SCHEMA)),
        ("dim_after_s", MemValue::U32(45)),
        ("off_after_s", MemValue::U32(0)),
        ("low_after_s", MemValue::U32(20)),
        ("dim_percent", MemValue::U32(5)),
    ]);
    assert_eq!(
        good(&store).idle_config(),
        IdleConfig {
            dim_after_s: 45,
            off_after_s: 0,
            low_after_s: 20,
            dim_percent: 5
        }
    );
}

#[test]
fn the_start_line_names_its_sources() {
    let store = with(&[
        ("schema", MemValue::U32(SCHEMA)),
        ("bright", MemValue::U32(70)),
    ]);
    let settings = good(&store);
    assert_eq!(
        settings.start_line(settings.start_brightness(None)),
        "start: brightness 70 (stored), dim 30 s, off 120 s, low 10 s, state good, schema 1"
    );
    let settings = good(&MemStore::default());
    assert_eq!(
        settings.start_line(settings.start_brightness(None)),
        "start: brightness 100 (default), dim 30 s, off 120 s, low 10 s, state good, schema 1 (first start)"
    );
}

#[test]
fn hotspot_name_is_held_to_32_bytes() {
    let mut sink = InlineSink::new(current(), MemStore::default());
    let mut settings = healthy_settings(&sink.settings);
    assert!(!settings.set_hotspot_name(&"n".repeat(33), 0));
    assert!(settings.set_hotspot_name("hub-net", 0));
    sink.send(settings.take_all().unwrap());
    assert_eq!(
        sink.settings.map.get("ap_name"),
        Some(&MemValue::Str(String::from("hub-net")))
    );
    let settings = good(&sink.settings);
    assert_eq!(settings.hotspot_name().as_deref(), Some("hub-net"));
}

// Step 7: secrets and factory reset.

#[test]
fn secret_debug_hides_value() {
    let secret = Secret::new("hunter22-test-value").unwrap();
    let shown = format!("{secret:?}");
    assert_eq!(shown, "Secret(19 bytes)");
    assert!(!shown.contains("hunter"));
    let batch = Batch::secret(SecretId::AdminSecret, Some(secret));
    assert!(!format!("{batch:?}").contains("hunter"));
}

#[test]
fn secret_too_long_is_refused() {
    assert!(Secret::new(&"x".repeat(SECRET_MAX)).is_some());
    assert!(Secret::new(&"x".repeat(SECRET_MAX + 1)).is_none());
    assert!(Secret::new("").is_none());
}

#[test]
fn read_secret_of_wrong_type_is_unreadable() {
    let store = with(&[
        ("ap_pass", MemValue::U32(1234)),
        ("admin", MemValue::Str("y".repeat(SECRET_MAX + 1))),
    ]);
    assert_eq!(
        read_secret(&store, SecretId::HotspotPassword).unwrap_err(),
        SecretError::Unreadable
    );
    assert_eq!(
        read_secret(&store, SecretId::AdminSecret).unwrap_err(),
        SecretError::Unreadable
    );
    assert_eq!(
        read_secret(&MemStore::default(), SecretId::AdminSecret),
        Ok(None)
    );
}

#[test]
fn local_secrets_round_trip() {
    let secrets = LocalSecrets::new(MemStore::default(), true);
    let value = Secret::new("test-pass-1").unwrap();
    secrets.set(SecretId::HotspotPassword, &value).unwrap();
    assert_eq!(secrets.get(SecretId::HotspotPassword), Ok(Some(value)));
    assert_eq!(secrets.get(SecretId::AdminSecret), Ok(None));
    let closed = LocalSecrets::new(MemStore::default(), false);
    assert_eq!(
        closed.get(SecretId::AdminSecret),
        Err(SecretError::Unavailable)
    );
}

#[test]
fn factory_reset_erases_settings_and_secrets_not_crash() {
    let mut hub = with(&[
        ("schema", MemValue::U32(SCHEMA)),
        ("bright", MemValue::U32(40)),
    ]);
    let mut secrets = with(&[("ap_pass", MemValue::Str(String::from("test-pass")))]);
    let crash = with(&[("probe", MemValue::U32(1))]);
    let report = Batch::factory_reset().apply(&mut hub, &mut secrets);
    assert!(report.ok() && report.factory_reset);
    assert!(hub.map.is_empty() && secrets.map.is_empty());
    assert_eq!(crash.map.get("probe"), Some(&MemValue::U32(1)));
}

#[test]
fn factory_reset_works_with_newer_schema() {
    let hub = with(&[("schema", MemValue::U32(SCHEMA + 1))]);
    let mut sink = InlineSink::new(hub, MemStore::default());
    let mut settings = good(&sink.settings);
    assert!(settings.status().read_only);
    settings.discard();
    sink.send(Batch::factory_reset());
    assert!(sink.poll().unwrap().ok());
    assert!(sink.settings.map.is_empty());
    // The next start is a first start.
    let settings = good(&sink.settings);
    assert!(!settings.status().read_only);
    assert_eq!(settings.status().schema_found, None);
}

#[test]
fn no_sink_reports_every_write_as_not_saved() {
    let mut sink = NoSink::default();
    sink.send(Batch {
        settings: vec![Write::U32("bright", 50)],
        ..Batch::default()
    });
    let report = sink.poll().unwrap();
    assert_eq!(report.failed, vec![("bright", KvError::Unavailable)]);
    assert!(sink.drain(0));
}

#[test]
fn secret_set_on_a_newer_store_is_refused() {
    let store = with(&[("ap_pass", MemValue::Str(String::from("old-pass")))]);
    // The board's rule: a newer schema makes the secrets unreadable and closed.
    let secrets = LocalSecrets::new(store, false);
    let value = Secret::new("new-pass").unwrap();
    assert_eq!(
        secrets.set(SecretId::HotspotPassword, &value),
        Err(SecretError::Unavailable)
    );
    assert!(!Batch::secret(SecretId::AdminSecret, Some(value)).allowed(true));
    assert!(Batch::factory_reset().allowed(true));
    assert!(Batch::default().allowed(false));
}

#[test]
fn a_set_during_a_flush_is_skipped_not_a_panic() {
    let shared = SharedSettings::new(good(&current()), || 0);
    let held = shared.inner.borrow_mut();
    assert_eq!(shared.set(Key::Brightness, 5), 10);
    drop(held);
    assert_eq!(shared.get(Key::Brightness), 100);
}

#[test]
fn a_failed_write_is_tried_again() {
    let mut store = MemStore::default();
    store.set_u32("schema", SCHEMA).unwrap();
    let mut settings = good(&store);
    settings.set(Key::Brightness, 50, 0);
    settings.set(Key::DimAfterS, 40, 0);
    let batch = settings.take_all().unwrap();
    store.full = true;
    let mut secrets = MemStore::default();
    let report = batch.apply(&mut store, &mut secrets);
    assert_eq!(report.failed.len(), 1);
    assert_eq!(report.skipped, vec!["dim_after_s"]);
    settings.report(&report);
    store.full = false;
    let again = settings.take_all().unwrap();
    let report = again.apply(&mut store, &mut secrets);
    assert!(report.ok());
    assert_eq!(store.map.get("bright"), Some(&MemValue::U32(50)));
    assert_eq!(store.map.get("dim_after_s"), Some(&MemValue::U32(40)));
}

#[test]
fn an_unreadable_schema_shows_a_notice() {
    let store = with(&[("schema", MemValue::Str(String::from("1")))]);
    let settings = good(&store);
    let status = settings.status();
    assert!(status.read_only);
    assert_eq!(status.notice(), Some(NOTICE_UNREADABLE));
    assert!(
        settings
            .start_line((100, BrightnessFrom::Default))
            .ends_with("(store unreadable)")
    );
}
