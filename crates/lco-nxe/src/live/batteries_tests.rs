//! Tests of the console's side of the batteries: the members it writes, and where a notice goes.
use super::*;
use crate::live::captures::tests::rig_on;

fn toast(l: &Live) -> Option<(String, String)> {
    let Value::Model(m) = l.get("Toasts", "items") else {
        return None;
    };
    let t = m.row_data(0)?;
    Some((text(&field(&t, "text")), text(&field(&t, "kind"))))
}

#[test]
fn a_battery_has_its_four_members() {
    let v: Vec<Value> = fields(Some(Battery {
        charging: true,
        ..Battery::at(40)
    }))
    .map(|f| f.1)
    .into();
    assert_eq!(v, [n(40.0), n(2.0), s("40 %"), b(true)]);
    let none: Vec<Value> = fields(None).map(|f| f.1).into();
    assert_eq!(none, [n(-1.0), n(-1.0), s(""), b(false)]);
}

#[test]
fn the_pad_in_use_is_written_with_its_battery() {
    let r = rig_on("_golden-api144");
    r.live.pad_show(Some(Battery::at(12)), "dualsense");
    assert_eq!(text(&r.live.get("Input", "pad-model")), "dualsense");
    assert_eq!(num(&r.live.get("Input", "pad-battery")), 12.0);
    assert_eq!(num(&r.live.get("Input", "pad-battery-bars")), 1.0);
    assert_eq!(text(&r.live.get("Input", "pad-battery-text")), "12 %");
    r.live.pad_show(None, "");
    assert_eq!(text(&r.live.get("Input", "pad-model")), "");
    assert_eq!(num(&r.live.get("Input", "pad-battery")), -1.0);
    assert_eq!(text(&r.live.get("Input", "pad-battery-text")), "");
}

#[test]
fn the_picture_beside_a_layout_follows_the_pad_in_use() {
    let r = rig_on("_golden-api144");
    let pad = |key: &str| lco_desktop::inputplumber::Pad {
        key: key.into(),
        path: format!("/{key}"),
        ..Default::default()
    };
    r.live.pads.family.borrow_mut().pads = vec![pad("045e:0b12@x"), pad("054c:0ce6@d")];
    let form = |style: &str| {
        let f = with(
            &r.live.get("Forms", "current"),
            &[("style", s(style)), ("pad-model", s("xbox"))],
        );
        r.live.put("Forms", "current", f);
    };
    let shown = || text(&field(&r.live.get("Forms", "current"), "pad-model"));
    form("layout");
    r.live.pad_used(Some("/054c:0ce6@d".into()));
    assert_eq!(text(&r.live.get("Input", "pad-model")), "dualsense");
    assert_eq!(shown(), "dualsense");
    r.live.pad_used(Some("/045e:0b12@x".into()));
    assert_eq!(shown(), "xbox");
    // another form has no controller of its own to follow
    form("");
    r.live.pad_used(Some("/054c:0ce6@d".into()));
    assert_eq!(shown(), "xbox");
}

#[test]
fn a_notice_is_a_toast_of_its_kind() {
    let r = rig_on("_golden-api143");
    let said = |t: &str, warn| Said {
        text: t.into(),
        warn,
        battery: None,
    };
    r.live.pad_said(said("DualSense connected", false));
    assert_eq!(
        toast(&r.live),
        Some(("DualSense connected".into(), "pad".into()))
    );
    // behind another window with no overlay there: the console still has it
    r.live.focused.set(false);
    r.live.pad_said(said("DualSense battery low", true));
    assert_eq!(
        toast(&r.live),
        Some(("DualSense battery low".into(), "warn".into()))
    );
}
