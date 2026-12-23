//! What SkyEQ changes in an output's effect settings, worked out on plain
//! values (card R-17). Nothing here touches the registry, so every case is
//! tested on every system.
//!
//! Windows keeps each output's effects in the values of its `FxProperties`
//! key. SkyEQ takes the **mode effect**, which hears every app mixed
//! together. It keeps what was there: a driver's own mode effects run first,
//! inside SkyEQ's and in their order, so one that does not start cannot keep
//! SkyEQ out. A driver with effects of the old kind (before Windows 8.1)
//! gets them in the new places. Every value SkyEQ changes is stored beside
//! it, so [`detached`] gives back exactly what [`attached`] found.

use std::collections::BTreeMap;

/// SkyEQ's effect, as Windows registers it (card R-16).
pub const EFFECT: &str = "{9E60E31F-EDD7-4A10-859C-3B87590FA892}";

const ASSOCIATION: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},0";
const LOCAL: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},1";
const GLOBAL: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},2";
const STREAM: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},5";
const MODE: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},6";
const ENDPOINT: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},7";
const STREAM_LIST: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},13";
const MODE_LIST: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},14";
const ENDPOINT_LIST: &str = "{d04e05a6-594b-4fb6-a80d-01af5eed7d1d},15";
const STREAM_MODES: &str = "{d3993a3f-99c2-4402-b5ec-a92a0367664b},5";
const MODE_MODES: &str = "{d3993a3f-99c2-4402-b5ec-a92a0367664b},6";
const ENDPOINT_MODES: &str = "{d3993a3f-99c2-4402-b5ec-a92a0367664b},7";
const DISABLED: &str = "{1da5d803-d492-4edd-8c23-e0c0ffee7f0e},5";

const CHILD: &str = "{8173394b-2a84-4b2e-a99c-1ec400fea630},1";
const MARK_1_1: &str = "{8173394b-2a84-4b2e-a99c-1ec400fea630},2";
const LIST_1_1: &str = "{8173394b-2a84-4b2e-a99c-1ec400fea630},3";
const DISABLED_1_1: &str = "{8173394b-2a84-4b2e-a99c-1ec400fea630},4";

/// Each value SkyEQ may change, and where it keeps what was there.
const KEPT: [(&str, &str); 7] = [
    (ASSOCIATION, "{8173394b-2a84-4b2e-a99c-1ec400fea630},10"),
    (STREAM, "{8173394b-2a84-4b2e-a99c-1ec400fea630},11"),
    (MODE, "{8173394b-2a84-4b2e-a99c-1ec400fea630},12"),
    (MODE_MODES, "{8173394b-2a84-4b2e-a99c-1ec400fea630},13"),
    (DISABLED, "{8173394b-2a84-4b2e-a99c-1ec400fea630},14"),
    (MODE_LIST, "{8173394b-2a84-4b2e-a99c-1ec400fea630},15"),
    (STREAM_MODES, "{8173394b-2a84-4b2e-a99c-1ec400fea630},16"),
];

const EVERY_KIND: &str = "{00000000-0000-0000-0000-000000000000}";
const DEFAULT_MODE: &str = "{c18e2f7e-933d-4965-b7d1-1eef228d2af3}";

/// Kept where there was no value at all.
const ABSENT: Value = Value::Raw(0, Vec::new());

/// A registry value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    /// `REG_SZ`.
    Text(String),
    /// `REG_MULTI_SZ`.
    List(Vec<String>),
    /// `REG_DWORD`.
    Number(u32),
    /// Any other type, untouched.
    Raw(u32, Vec<u8>),
}

/// An output's effect settings by name, in lower case: Windows does not tell
/// the cases apart.
pub type Values = BTreeMap<String, Value>;

/// One change to an output's effect settings.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    /// Writes the value.
    Set(String, Value),
    /// Deletes the value.
    Delete(String),
}

fn is_ours(id: &str) -> bool {
    id.eq_ignore_ascii_case(EFFECT)
}

fn text<'a>(v: &'a Values, name: &str) -> Option<&'a str> {
    match v.get(name) {
        Some(Value::Text(t)) if !t.is_empty() => Some(t),
        _ => None,
    }
}

fn number(v: &Values, name: &str) -> Option<u32> {
    match v.get(name) {
        Some(Value::Number(n)) => Some(*n),
        _ => None,
    }
}

fn change(v: &mut Values, name: &str, to: Value) {
    if let Some((_, kept)) = KEPT.iter().find(|(n, _)| *n == name) {
        let before = v.insert(name.to_owned(), to).unwrap_or(ABSENT);
        v.insert((*kept).to_owned(), before);
    }
}

/// SkyEQ's effect alone holds this place.
fn holds_ours(v: &Values, name: &str) -> bool {
    match v.get(name) {
        Some(Value::Text(id)) => is_ours(id),
        Some(Value::List(ids)) => matches!(ids.as_slice(), [id] if is_ours(id)),
        _ => false,
    }
}

fn leave_list(v: &mut Values, name: &str) {
    if let Some(Value::List(list)) = v.get_mut(name) {
        list.retain(|id| !is_ours(id));
    }
}

/// Undoes what SkyEQ 1.1 wrote: it took the endpoint effect.
fn undo_1_1(v: &mut Values) {
    let mark = number(v, MARK_1_1);
    let list = v.remove(LIST_1_1);
    let disabled = v.remove(DISABLED_1_1);
    v.remove(MARK_1_1);
    let Some(mark) = mark else {
        return;
    };
    if list.is_some() {
        leave_list(v, ENDPOINT_LIST);
    } else if text(v, ENDPOINT).is_some_and(is_ours) {
        let child = v.get(CHILD).cloned();
        match child {
            Some(child) => v.insert(ENDPOINT.to_owned(), child),
            None => v.remove(ENDPOINT),
        };
    }
    if mark & 2 != 0 {
        v.remove(ASSOCIATION);
    }
    if mark & 4 != 0 {
        v.remove(ENDPOINT_MODES);
    }
    match disabled {
        Some(before) => v.insert(DISABLED.to_owned(), before),
        None => v.remove(DISABLED),
    };
}

/// `now` without SkyEQ: every value as it was before.
#[must_use]
pub fn detached(now: &Values) -> Values {
    let mut v = now.clone();
    undo_1_1(&mut v);
    for (name, kept) in KEPT {
        let Some(before) = v.remove(kept) else {
            continue;
        };
        let written = match name {
            MODE | MODE_LIST => holds_ours(&v, name),
            STREAM => v.get(STREAM) == v.get(LOCAL),
            _ => true,
        };
        if !written {
            continue;
        }
        if before == ABSENT {
            v.remove(name);
        } else {
            v.insert(name.to_owned(), before);
        }
    }
    leave_list(&mut v, MODE_LIST);
    v.remove(CHILD);
    v
}

/// `now` with SkyEQ's effect on the output, whatever was there before: an
/// older SkyEQ's settings are undone first.
#[must_use]
pub fn attached(now: &Values) -> Values {
    let mut v = detached(now);
    let only_old = [
        STREAM,
        MODE,
        ENDPOINT,
        STREAM_LIST,
        MODE_LIST,
        ENDPOINT_LIST,
    ]
    .iter()
    .all(|name| !v.contains_key(*name))
        && (text(&v, LOCAL).is_some() || text(&v, GLOBAL).is_some());
    let default = || Value::List(vec![DEFAULT_MODE.to_owned()]);
    if only_old && let Some(local) = v.get(LOCAL).cloned() {
        change(&mut v, STREAM, local);
        change(&mut v, STREAM_MODES, default());
    }
    let single = if only_old { GLOBAL } else { MODE };
    let theirs = match text(&v, single) {
        Some(one) => Some(Value::Text(one.to_owned())),
        None => v.get(MODE_LIST).cloned(),
    };
    if let Some(theirs) = theirs.filter(|t| *t != Value::List(Vec::new())) {
        v.insert(CHILD.to_owned(), theirs);
    }
    change(&mut v, MODE, Value::Text(EFFECT.to_owned()));
    if v.contains_key(MODE_LIST) {
        change(&mut v, MODE_LIST, Value::List(vec![EFFECT.to_owned()]));
    }
    if !v.contains_key(MODE_MODES) {
        let modes = [STREAM_MODES, ENDPOINT_MODES]
            .iter()
            .find_map(|name| v.get(*name).cloned())
            .unwrap_or_else(default);
        change(&mut v, MODE_MODES, modes);
    }
    if !v.contains_key(ASSOCIATION) {
        change(&mut v, ASSOCIATION, Value::Text(EVERY_KIND.to_owned()));
    }
    if number(&v, DISABLED).is_some_and(|n| n != 0) {
        change(&mut v, DISABLED, Value::Number(0));
    }
    v
}

/// SkyEQ's effect is on this output, set as this version sets it.
#[must_use]
pub fn is_attached(now: &Values) -> bool {
    attached(now) == *now
}

/// The changes that turn `before` into `after`.
#[must_use]
pub fn edits(before: &Values, after: &Values) -> Vec<Edit> {
    let set = after
        .iter()
        .filter(|(name, value)| before.get(*name) != Some(*value))
        .map(|(name, value)| Edit::Set(name.clone(), value.clone()));
    let delete = before
        .keys()
        .filter(|name| !after.contains_key(*name))
        .map(|name| Edit::Delete(name.clone()));
    set.chain(delete).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const DRIVER: &str = "{637c490d-eee3-4c0a-973f-371958802da2}";
    const OTHER: &str = "{62dc1a93-ae24-464c-a43e-452f824c4250}";
    const MEDIA_MODE: &str = "{4780004e-7133-41d8-8c74-660dadd2c0ee}";

    fn t(id: &str) -> Value {
        Value::Text(id.to_owned())
    }

    fn list(ids: &[&str]) -> Value {
        Value::List(ids.iter().map(|&id| id.to_owned()).collect())
    }

    fn values(of: &[(&str, Value)]) -> Values {
        of.iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect()
    }

    fn outputs() -> Vec<Values> {
        vec![
            values(&[]),
            values(&[(DISABLED, Value::Number(1))]),
            values(&[(DISABLED, Value::Number(0)), (ASSOCIATION, t(OTHER))]),
            values(&[(MODE, t(DRIVER)), (MODE_MODES, list(&[DEFAULT_MODE]))]),
            values(&[
                (STREAM, t(OTHER)),
                (STREAM_MODES, list(&[DEFAULT_MODE, MEDIA_MODE])),
            ]),
            values(&[
                (ENDPOINT, t(DRIVER)),
                (ENDPOINT_MODES, list(&[DEFAULT_MODE])),
            ]),
            values(&[
                (MODE, t(DRIVER)),
                (MODE_LIST, list(&[DRIVER, OTHER])),
                (MODE_MODES, list(&[MEDIA_MODE])),
            ]),
            values(&[(LOCAL, t(OTHER)), (GLOBAL, t(DRIVER))]),
            values(&[(LOCAL, t(OTHER))]),
            values(&[(GLOBAL, t(DRIVER))]),
            values(&[(MODE_LIST, list(&[]))]),
            values(&[(
                "{b725f130-47ef-101a-a5f1-02608c9eebac},10",
                Value::Raw(3, vec![1, 2]),
            )]),
        ]
    }

    #[test]
    fn taking_skyeq_off_gives_back_exactly_what_was_there() {
        for before in outputs() {
            assert_eq!(detached(&attached(&before)), before);
        }
    }

    #[test]
    fn putting_skyeq_on_twice_changes_nothing_more() {
        for before in outputs() {
            let once = attached(&before);
            assert!(is_attached(&once), "{before:?}");
            assert!(!is_attached(&before), "{before:?}");
            assert_eq!(edits(&once, &attached(&once)), []);
        }
    }

    #[test]
    fn a_plain_output_gets_the_mode_effect_in_the_default_mode() {
        let on = attached(&values(&[]));
        assert_eq!(on.get(MODE), Some(&t(EFFECT)));
        assert_eq!(on.get(MODE_MODES), Some(&list(&[DEFAULT_MODE])));
        assert_eq!(on.get(ASSOCIATION), Some(&t(EVERY_KIND)));
        assert_eq!(on.get(ENDPOINT), None);
        assert_eq!(on.get(DISABLED), None);
    }

    #[test]
    fn a_drivers_mode_effect_runs_inside_skyeqs() {
        let on = attached(&values(&[(MODE, t(DRIVER))]));
        assert_eq!(on.get(MODE), Some(&t(EFFECT)));
        assert_eq!(on.get(CHILD), Some(&t(DRIVER)));
    }

    #[test]
    fn a_drivers_list_runs_inside_skyeqs_in_its_order() {
        let on = attached(&values(&[(MODE_LIST, list(&[DRIVER, OTHER]))]));
        assert_eq!(on.get(MODE_LIST), Some(&list(&[EFFECT])));
        assert_eq!(on.get(CHILD), Some(&list(&[DRIVER, OTHER])));
        assert_eq!(on.get(MODE), Some(&t(EFFECT)));
    }

    #[test]
    fn a_new_list_from_the_driver_wins_over_what_skyeq_kept() {
        let mut on = attached(&values(&[(MODE_LIST, list(&[DRIVER]))]));
        on.insert(MODE_LIST.to_owned(), list(&[OTHER]));
        assert!(!is_attached(&on));
        assert_eq!(detached(&on).get(MODE_LIST), Some(&list(&[OTHER])));
        assert_eq!(attached(&on).get(CHILD), Some(&list(&[OTHER])));
    }

    #[test]
    fn a_driver_with_a_list_and_one_effect_gets_skyeq_in_both() {
        let on = attached(&values(&[
            (MODE, t(DRIVER)),
            (MODE_LIST, list(&[DRIVER, OTHER])),
        ]));
        assert_eq!(on.get(MODE), Some(&t(EFFECT)));
        assert_eq!(on.get(MODE_LIST), Some(&list(&[EFFECT])));
        assert_eq!(on.get(CHILD), Some(&t(DRIVER)));
    }

    #[test]
    fn effects_of_the_old_kind_move_to_the_new_places() {
        let on = attached(&values(&[(LOCAL, t(OTHER)), (GLOBAL, t(DRIVER))]));
        assert_eq!(on.get(LOCAL), Some(&t(OTHER)));
        assert_eq!(on.get(GLOBAL), Some(&t(DRIVER)));
        assert_eq!(on.get(STREAM), Some(&t(OTHER)));
        assert_eq!(on.get(STREAM_MODES), Some(&list(&[DEFAULT_MODE])));
        assert_eq!(on.get(MODE), Some(&t(EFFECT)));
        assert_eq!(on.get(CHILD), Some(&t(DRIVER)));
    }

    #[test]
    fn skyeq_follows_every_mode_the_driver_offers() {
        let modes = list(&[DEFAULT_MODE, MEDIA_MODE]);
        let on = attached(&values(&[
            (STREAM, t(OTHER)),
            (STREAM_MODES, modes.clone()),
        ]));
        assert_eq!(on.get(MODE_MODES), Some(&modes));
    }

    #[test]
    fn enhancements_turned_off_later_need_setting_up_again() {
        let mut on = attached(&values(&[]));
        on.insert(DISABLED.to_owned(), Value::Number(1));
        assert!(!is_attached(&on));
        let again = attached(&on);
        assert_eq!(again.get(DISABLED), Some(&Value::Number(0)));
        assert!(is_attached(&again));
    }

    #[test]
    fn a_driver_update_wins_over_what_skyeq_kept() {
        let mut on = attached(&values(&[(MODE, t(DRIVER))]));
        on.insert(MODE.to_owned(), t(OTHER));
        assert!(!is_attached(&on));
        assert_eq!(detached(&on).get(MODE), Some(&t(OTHER)));
        assert_eq!(attached(&on).get(CHILD), Some(&t(OTHER)));
    }

    #[test]
    fn what_skyeq_1_1_wrote_is_undone() {
        let plain = values(&[
            (ENDPOINT, t(EFFECT)),
            (ENDPOINT_MODES, list(&[DEFAULT_MODE])),
            (ASSOCIATION, t(EVERY_KIND)),
            (DISABLED, Value::Number(0)),
            (MARK_1_1, Value::Number(7)),
        ]);
        assert_eq!(detached(&plain), values(&[]));
        let driver = values(&[
            (ENDPOINT, t(EFFECT)),
            (CHILD, t(DRIVER)),
            (DISABLED, Value::Number(0)),
            (DISABLED_1_1, Value::Number(1)),
            (MARK_1_1, Value::Number(1)),
        ]);
        let before = values(&[(ENDPOINT, t(DRIVER)), (DISABLED, Value::Number(1))]);
        assert_eq!(detached(&driver), before);
        assert_eq!(attached(&driver), attached(&before));
        let listed = values(&[
            (ENDPOINT_LIST, list(&[DRIVER, EFFECT])),
            (LIST_1_1, list(&[DRIVER])),
            (MARK_1_1, Value::Number(1)),
        ]);
        assert_eq!(
            detached(&listed),
            values(&[(ENDPOINT_LIST, list(&[DRIVER]))])
        );
    }

    #[test]
    fn edits_turn_one_into_the_other() {
        let before = values(&[(MODE, t(DRIVER)), (GLOBAL, t(OTHER))]);
        let after = values(&[(MODE, t(EFFECT)), (LOCAL, t(OTHER))]);
        let mut now = before.clone();
        for edit in edits(&before, &after) {
            match edit {
                Edit::Set(name, value) => now.insert(name, value),
                Edit::Delete(name) => now.remove(&name),
            };
        }
        assert_eq!(now, after);
        assert_eq!(edits(&after, &after), []);
    }
}
