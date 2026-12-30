use std::collections::HashMap;

use windows::ApplicationModel::AppDisplayInfo;
use windows::Foundation::Size;
use windows::Storage::Streams::IRandomAccessStreamReference;
use windows::UI::Notifications::{KnownNotificationBindings, UserNotification};
use windows::core::Interface;

use super::{NOTIFICATION_ICON_SIZE, NotificationPayload};

const MAX_ICON_CACHE_ENTRIES: usize = 128;

/// Splits cleaned toast text elements into `(title, body)`.
///
/// Control characters are stripped, newlines/tabs become spaces, and repeated
/// whitespace is collapsed. The first non-empty line is the title; remaining
/// non-empty lines are joined with `" "` for the body.
#[must_use]
pub fn split_toast_texts(texts: &[String]) -> (String, String) {
    let mut title: Option<String> = None;
    let mut body = String::new();
    for raw in texts {
        let cleaned = clean_line(raw);
        if cleaned.is_empty() {
            continue;
        }
        if title.is_none() {
            title = Some(cleaned);
        } else {
            if !body.is_empty() {
                body.push(' ');
            }
            body.push_str(&cleaned);
        }
    }
    (title.unwrap_or_default(), body)
}

fn clean_line(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut pending_space = false;
    for ch in raw.chars() {
        let mapped = if ch == '\n' || ch == '\r' || ch == '\t' {
            ' '
        } else if ch.is_control() {
            continue;
        } else {
            ch
        };
        if mapped.is_whitespace() {
            pending_space = !out.is_empty();
            continue;
        }
        if pending_space {
            out.push(' ');
            pending_space = false;
        }
        out.push(mapped);
    }
    out
}

/// Extracts `(app_name, aumid, payload)` from a live OS notification.
pub(crate) fn extract_payload(
    notif: &UserNotification,
    icon_cache: &mut HashMap<String, Option<Vec<u8>>>,
) -> (String, String, NotificationPayload) {
    let os_id = notif.Id().unwrap_or(0);
    let (app_name, aumid, display) = read_app_identity(notif);
    let (mut title, body) = read_toast_texts(notif);
    if title.is_empty() {
        title = app_name.clone();
    }
    let icon_rgba_pm = load_icon(display.as_ref(), &aumid, icon_cache);
    let payload = NotificationPayload {
        os_id,
        app_name: app_name.clone(),
        title,
        body,
        icon_rgba_pm,
    };
    (app_name, aumid, payload)
}

fn read_app_identity(notif: &UserNotification) -> (String, String, Option<AppDisplayInfo>) {
    let Ok(app_info) = notif.AppInfo() else {
        return (String::new(), String::new(), None);
    };
    let aumid = app_info
        .AppUserModelId()
        .map(|value| value.to_string_lossy())
        .unwrap_or_default();
    let display = app_info
        .DisplayInfo()
        .inspect_err(|err| log::debug!("[notify] AppInfo::DisplayInfo failed: {err}"))
        .ok();
    let app_name = display
        .as_ref()
        .and_then(|info| {
            info.DisplayName()
                .inspect_err(|err| log::debug!("[notify] DisplayInfo::DisplayName failed: {err}"))
                .ok()
        })
        .map(|value| value.to_string_lossy())
        .unwrap_or_default();
    (app_name, aumid, display)
}

fn read_toast_texts(notif: &UserNotification) -> (String, String) {
    let Some(texts) = collect_texts(notif) else {
        return (String::new(), String::new());
    };
    split_toast_texts(&texts)
}

fn collect_texts(notif: &UserNotification) -> Option<Vec<String>> {
    match collect_texts_inner(notif) {
        Ok(texts) => Some(texts),
        Err(err) => {
            log::debug!("[notify] failed to collect toast text elements: {err}");
            None
        }
    }
}

fn collect_texts_inner(notif: &UserNotification) -> windows::core::Result<Vec<String>> {
    let template = KnownNotificationBindings::ToastGeneric()?;
    let notification = notif.Notification()?;
    let visual = notification.Visual()?;
    let binding = visual.GetBinding(&template)?;
    let elements = binding.GetTextElements()?;
    let count = elements.Size()?;
    let capacity = usize::try_from(count).unwrap_or(0).min(16);
    let mut texts = Vec::with_capacity(capacity);
    for index in 0..count {
        let Ok(element) = elements.GetAt(index) else {
            continue;
        };
        let text = element
            .Text()
            .map(|value| value.to_string_lossy())
            .unwrap_or_default();
        texts.push(text);
    }
    Ok(texts)
}

fn load_icon(
    display: Option<&AppDisplayInfo>,
    aumid: &str,
    icon_cache: &mut HashMap<String, Option<Vec<u8>>>,
) -> Option<Vec<u8>> {
    if !aumid.is_empty()
        && let Some(cached) = icon_cache.get(aumid)
    {
        return cached.clone();
    }
    let decoded = display
        .and_then(|info| {
            info.GetLogo(Size {
                Width: NOTIFICATION_ICON_SIZE as f32,
                Height: NOTIFICATION_ICON_SIZE as f32,
            })
            .inspect_err(|err| log::debug!("[notify] DisplayInfo::GetLogo failed: {err}"))
            .ok()
        })
        .and_then(|logo_ref| {
            let stream_ref = logo_ref
                .cast::<IRandomAccessStreamReference>()
                .inspect_err(|err| {
                    log::debug!("[notify] logo stream reference cast failed: {err}");
                })
                .ok()?;
            crate::wic::decode_stream_rgba_pm(&stream_ref, NOTIFICATION_ICON_SIZE)
        });
    if !aumid.is_empty() {
        if icon_cache.len() >= MAX_ICON_CACHE_ENTRIES {
            icon_cache.clear();
        }
        icon_cache.insert(aumid.to_owned(), decoded.clone());
    }
    decoded
}
