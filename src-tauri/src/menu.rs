//! Tray icon + menu and the widget's right-click menu.

use crate::apply::{toggle_mode, update_settings};
use crate::state::{lock, AppState, UsageCmd};
use crate::tray_icon;
use crate::windows::open_dashboard;
use agentmeter_core::settings::CAN_DOCK;
use serde_json::json;
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, Menu, MenuBuilder, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};

const TRAY_ID: &str = "agentmeter";

fn item(app: &AppHandle, id: &str, label: &str) -> tauri::Result<MenuItem<Wry>> {
    MenuItem::with_id(app, id, label, true, None::<&str>)
}

fn check(
    app: &AppHandle,
    id: &str,
    label: &str,
    checked: bool,
) -> tauri::Result<CheckMenuItem<Wry>> {
    CheckMenuItem::with_id(app, id, label, true, checked, None::<&str>)
}

fn hotkey_hint(accel: &str) -> String {
    if accel.trim().is_empty() {
        String::new()
    } else {
        format!("\t{accel}")
    }
}

pub fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let s = app.state::<AppState>().settings();
    let mut b = MenuBuilder::new(app)
        .item(&item(
            app,
            "page:overview",
            "Open dashboard",
        )?)
        .separator()
        .item(&check(
            app,
            "mode:taskbar",
            "Strip",
            s.is_strip(),
        )?)
        .item(&check(
            app,
            "mode:floating",
            "Card",
            !s.is_strip(),
        )?);
    if s.is_strip() && CAN_DOCK {
        b = b.item(&check(
            app,
            "toggle:docked",
            "Dock to taskbar",
            s.docked,
        )?);
    }
    b.separator()
        .item(&check(
            app,
            "toggle:widgetVisible",
            "Show widget",
            s.widget_visible,
        )?)
        .separator()
        .item(&item(app, "refresh", "Refresh now")?)
        .item(&item(app, "quit", "Quit")?)
        .build()
}

pub fn widget_menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let s = app.state::<AppState>().settings();
    let mode_label = if s.is_strip() {
        "Switch to card"
    } else {
        "Switch to strip"
    };
    let mut b = MenuBuilder::new(app)
        .item(&item(app, "page:overview", "Dashboard")?)
        .item(&item(
            app,
            "page:display",
            "Widget settings",
        )?)
        .separator()
        .item(&item(
            app,
            "mode:toggle",
            &format!("{mode_label}{}", hotkey_hint(&s.hotkey_mode)),
        )?)
        .item(&check(
            app,
            "toggle:lockPosition",
            "Lock position",
            s.lock_position,
        )?);
    if s.is_strip() && CAN_DOCK {
        b = b.item(&check(
            app,
            "toggle:docked",
            "Dock to taskbar",
            s.docked,
        )?);
    }
    if !s.is_docked() {
        b = b.item(&check(
            app,
            "toggle:alwaysOnTop",
            "Always on top",
            s.always_on_top,
        )?);
    }
    b.item(&check(
        app,
        "value:remaining",
        "Show remaining",
        s.value_mode == "remaining",
    )?)
    .item(&item(app, "refresh", "Refresh now")?)
    .separator()
    .item(&item(
        app,
        "hide",
        &format!(
            "{}{}",
            "Hide widget",
            hotkey_hint(&s.hotkey_visible)
        ),
    )?)
    .item(&item(app, "quit", "Quit")?)
    .build()
}

pub fn handle_menu(app: &AppHandle, id: &str) {
    let st = app.state::<AppState>();
    if let Some(page) = id.strip_prefix("page:") {
        open_dashboard(app, Some(page.to_string()));
        return;
    }
    if let Some(key) = id.strip_prefix("toggle:") {
        let s = serde_json::to_value(st.settings()).unwrap_or_default();
        let cur = s.get(key).and_then(|v| v.as_bool()).unwrap_or(false);
        update_settings(app, json!({ key: !cur }));
        return;
    }
    match id {
        "mode:toggle" => toggle_mode(app),
        "mode:taskbar" => {
            update_settings(app, json!({ "mode": "taskbar", "widgetVisible": true }));
        }
        "mode:floating" => {
            update_settings(app, json!({ "mode": "floating", "widgetVisible": true }));
        }
        "value:remaining" => {
            let next = if st.settings().value_mode == "remaining" {
                "used"
            } else {
                "remaining"
            };
            update_settings(app, json!({ "valueMode": next }));
        }
        "refresh" => st.send_usage(UsageCmd::Refresh { force: true }),
        "hide" => {
            update_settings(app, json!({ "widgetVisible": false }));
        }
        "quit" => crate::quit(app),
        _ => {}
    }
}

fn app_icon(app: &AppHandle) -> Image<'static> {
    Image::from_bytes(include_bytes!("../icons/tray@2x.png"))
        .ok()
        .or_else(|| app.default_window_icon().cloned().map(|i| i.to_owned()))
        .expect("tray icon")
}

pub fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    TrayIconBuilder::with_id(TRAY_ID)
        .icon(app_icon(app))
        .tooltip("AgentMeter")
        .menu(&tray_menu(app)?)
        // menu bar items open their menu on a click
        .show_menu_on_left_click(true)
        .on_menu_event(|app, e| handle_menu(app, e.id().as_ref()))
        .build(app)?;
    Ok(())
}

/// Rebuild the tray menu, the usage tooltip and the gauge icon.
pub fn refresh_tray(app: &AppHandle) {
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    if let Ok(m) = tray_menu(app) {
        let _ = tray.set_menu(Some(m));
    }
    let st = app.state::<AppState>();
    let s = st.settings();
    let usage = lock(&st.last_usage).clone();
    let mut max: Option<f64> = None;
    let mut lines = vec!["AgentMeter".to_string()];
    let mut title = vec![];
    if let Some(u) = usage.as_ref() {
        for p in u
            .providers
            .iter()
            .filter(|p| p.enabled && !p.windows.is_empty())
        {
            let ws: Vec<String> = p
                .windows
                .iter()
                .filter(|w| !w.minor)
                .map(|w| {
                    max = Some(max.unwrap_or(0.0).max(w.used_percent));
                    let v = if s.value_mode == "remaining" {
                        100.0 - w.used_percent
                    } else {
                        w.used_percent
                    };
                    format!("{} {}%", w.label, v.round())
                })
                .collect();
            lines.push(format!("{} {}", p.name, ws.join(" · ")));
            let main = p.windows.iter().filter(|w| !w.minor && !w.stale);
            let top = main.map(|w| w.used_percent).fold(None, |a: Option<f64>, v| {
                Some(a.map_or(v, |a| a.max(v)))
            });
            if let Some(v) = top.filter(|_| s.provider(&p.id).visible) {
                let v = if s.value_mode == "remaining" { 100.0 - v } else { v };
                title.push(format!("{} {}%", p.name, v.round()));
            }
        }
    }
    let text: String = lines.join("\n").chars().take(127).collect();
    let _ = tray.set_tooltip(Some(text));
    // an empty title takes the text away again; no title at all would leave the old one
    let title = if s.tray_text { title.join("  ") } else { String::new() };
    let _ = tray.set_title(Some(title));
    let warn = s.alert_thresholds.first().copied().unwrap_or(80.0);
    let crit = s.alert_thresholds.get(1).copied().unwrap_or(95.0);
    let icon = if s.tray_gauge {
        tray_icon::gauge(max, warn, crit)
    } else {
        app_icon(app)
    };
    let _ = tray.set_icon(Some(icon));
}
