use std::time::{Duration, SystemTime};

use skyeq_core::processor::{Fault, Report};
use skyeq_core::units::{LinearGain, Unit};
use skyeq_engine::builtin;
use skyeq_engine::preset::Preset;

use super::*;

fn report(generation: u64) -> Report<2> {
    Report::quiet(generation)
}

fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + seconds)
}

#[test]
fn closing_never_leaves_skyeq_invisible() {
    let keep = TraySettings::default();
    assert_eq!(
        TraySettings::on_close(&keep, true),
        CloseOutcome::HideToTray
    );
    assert_eq!(TraySettings::on_close(&keep, false), CloseOutcome::Minimise);
    let hidden_icon = TraySettings {
        show_icon: false,
        ..keep
    };
    assert_eq!(
        TraySettings::on_close(&hidden_icon, true),
        CloseOutcome::Minimise
    );
    let quits = TraySettings {
        close_keeps_running: false,
        ..keep
    };
    assert_eq!(TraySettings::on_close(&quits, true), CloseOutcome::Quit);
    assert_eq!(TraySettings::on_close(&quits, false), CloseOutcome::Quit);
    assert!(!keep.start_at_login);
}

#[test]
fn the_bypass_shows_only_once_it_is_heard() {
    let mut watch = TrayWatch::new(Notices::default());
    let _ = watch.output(true, at(0));
    watch.sent(5, true);
    let _ = watch.heard(&report(4), None, at(1));
    assert_eq!(watch.icon(true, at(1)), TrayIcon::On);
    let _ = watch.heard(&report(5), None, at(2));
    assert_eq!(watch.icon(true, at(2)), TrayIcon::Bypassed);
    watch.sent(6, false);
    let _ = watch.heard(&report(7), None, at(3));
    assert_eq!(watch.icon(true, at(3)), TrayIcon::On);
    assert_eq!(watch.icon(false, at(3)), TrayIcon::Fault);
}

#[test]
fn a_pass_through_shows_for_a_minute_and_notifies_once_a_minute() {
    let mut watch = TrayWatch::new(Notices::default());
    let _ = watch.output(true, at(0));
    let first = watch.heard(&report(1), Some(Fault::NonFinite), at(10));
    assert!(first.is_some_and(|n| n.body.contains("invalid numbers")));
    assert_eq!(watch.icon(true, at(10)), TrayIcon::Fault);
    assert_eq!(watch.heard(&report(1), Some(Fault::Denormal), at(40)), None);
    let mut through = report(1);
    through.passthrough = true;
    assert_eq!(watch.heard(&through, None, at(50)), None);
    assert_eq!(watch.protect(), ProtectStatus::Fault);
    assert_eq!(watch.icon(true, at(109)), TrayIcon::Fault);
    let _ = watch.heard(&report(1), None, at(111));
    assert_eq!(watch.icon(true, at(111)), TrayIcon::On);
    assert!(
        watch
            .heard(&report(1), Some(Fault::RateMismatch), at(120))
            .is_some()
    );
}

#[test]
fn losing_the_output_notifies_once_until_it_comes_back() {
    let mut watch = TrayWatch::new(Notices::default());
    assert_eq!(watch.output(false, at(0)), None);
    assert_eq!(watch.icon(true, at(0)), TrayIcon::On);
    let _ = watch.output(true, at(1));
    let lost = watch.output(false, at(100));
    assert!(lost.is_some_and(|n| n.title == "SkyEQ lost its output"));
    assert_eq!(watch.output(false, at(300)), None);
    assert_eq!(watch.icon(true, at(300)), TrayIcon::Fault);
    let _ = watch.output(true, at(301));
    assert_eq!(watch.icon(true, at(301)), TrayIcon::On);
    assert!(watch.output(false, at(400)).is_some());
}

#[test]
fn the_first_close_notice_shows_once_ever() {
    let mut watch = TrayWatch::new(Notices::default());
    assert!(watch.closed_to_tray(at(0)).is_some());
    assert_eq!(watch.closed_to_tray(at(500)), None);
    assert!(watch.notices().first_close_shown());
    let mut later = TrayWatch::new(Notices::new(true));
    assert_eq!(later.closed_to_tray(at(0)), None);
}

#[test]
fn protect_reports_its_deepest_stage() {
    let mut r = report(1);
    assert_eq!(ProtectStatus::of(&r), ProtectStatus::Idle);
    r.ceiling = LinearGain::try_new(0.99).unwrap();
    assert_eq!(ProtectStatus::of(&r), ProtectStatus::Idle);
    r.ceiling = LinearGain::try_new(0.9).unwrap();
    r.limiter = LinearGain::try_new(0.7).unwrap();
    assert_eq!(ProtectStatus::of(&r), ProtectStatus::Limiting);
    r.long_term = LinearGain::try_new(0.5).unwrap();
    assert_eq!(ProtectStatus::of(&r), ProtectStatus::LongTerm);
    let model = TrayModel::new(
        TrayIcon::On,
        true,
        Some("Club".to_owned()),
        "Headphones".to_owned(),
        ProtectStatus::Idle,
    );
    assert_eq!(model.tooltip, "SkyEQ · Club · On · Protect idle");
}

fn context<'a>(all: &'a [Preset], current: Option<&'a str>) -> TrayContext<'a> {
    TrayContext {
        presets: all.iter().collect(),
        current,
        bypassed: false,
    }
}

#[test]
fn the_arrows_step_through_every_preset_and_wrap() {
    let all = builtin::presets();
    let names: Vec<&str> = all.iter().map(|p| p.name.as_str()).collect();
    let last = names.len() - 1;
    let (first, end) = (Some(names[0]), Some(names[last]));
    let step = |current, step| context(&all, current).neighbour(step).unwrap().name.clone();
    assert_eq!(step(None, Step::Next), names[0]);
    assert_eq!(step(None, Step::Previous), names[last]);
    assert_eq!(step(first, Step::Next), names[1]);
    assert_eq!(step(first, Step::Previous), names[last]);
    assert_eq!(step(end, Step::Next), names[0]);
    assert_eq!(step(Some("not a preset"), Step::Next), names[0]);
    let empty = TrayContext {
        presets: Vec::new(),
        current: None,
        bypassed: true,
    };
    assert_eq!(
        empty.resolve(TrayAction::StepPreset(Step::Next)),
        Route::Nothing
    );
    assert_eq!(
        empty.resolve(TrayAction::Toggle),
        Route::Sound(Command::Bypass(false))
    );
    assert_eq!(
        empty.resolve(TrayAction::App(AppAction::Quit)),
        Route::App(AppAction::Quit)
    );
    let applied = context(&all, first).resolve(TrayAction::StepPreset(Step::Next));
    assert!(matches!(applied, Route::Sound(Command::ApplyPreset(p)) if p.name == names[1]));
}
