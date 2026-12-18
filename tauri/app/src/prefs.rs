//! The settings of the app, kept like the Swift app's `@AppStorage` (UserDefaults), under
//! the same keys, in the app's own domain (`com.mrjakesong.PwareCleaner`). The window
//! reads and writes them as JSON values.

use core_foundation::base::TCFType;
use core_foundation::data::CFData;
use core_foundation::propertylist::{create_data, create_with_data, kCFPropertyListImmutable, kCFPropertyListXMLFormat_v1_0};
use core_foundation::string::CFString;
use core_foundation_sys::preferences::{CFPreferencesAppSynchronize, CFPreferencesCopyAppValue, CFPreferencesSetAppValue};
use serde_json::Value;


fn read_plist(domain: &str, key: &str) -> Option<plist::Value> {
    let key = CFString::new(key);
    let domain = CFString::new(domain);
    let value = unsafe { CFPreferencesCopyAppValue(key.as_concrete_TypeRef(), domain.as_concrete_TypeRef()) };
    if value.is_null() {
        return None;
    }
    let data = create_data(value, kCFPropertyListXMLFormat_v1_0);
    unsafe { core_foundation_sys::base::CFRelease(value) };
    plist::Value::from_reader_xml(data.ok()?.bytes()).ok()
}

fn read(domain: &str, key: &str) -> Option<Value> {
    read_plist(domain, key).map(to_json)
}

/// The keys of a domain (`dictionaryRepresentation().keys` of that domain alone).
fn keys(domain: &str) -> Vec<String> {
    use core_foundation::array::CFArray;
    use core_foundation_sys::preferences::{kCFPreferencesAnyHost, kCFPreferencesCurrentUser, CFPreferencesCopyKeyList};
    let domain = CFString::new(domain);
    let list = unsafe { CFPreferencesCopyKeyList(domain.as_concrete_TypeRef(), kCFPreferencesCurrentUser, kCFPreferencesAnyHost) };
    if list.is_null() {
        return Vec::new();
    }
    let list: CFArray<CFString> = unsafe { CFArray::wrap_under_create_rule(list) };
    list.iter().map(|key| key.to_string()).collect()
}

/// Data (the Swift app keeps some settings as JSON or archives in Data) becomes an array of
/// bytes, a date its RFC 3339 text.
fn to_json(value: plist::Value) -> Value {
    match value {
        plist::Value::Array(items) => Value::Array(items.into_iter().map(to_json).collect()),
        plist::Value::Dictionary(dict) => Value::Object(dict.into_iter().map(|(k, v)| (k, to_json(v))).collect()),
        plist::Value::Boolean(b) => Value::Bool(b),
        plist::Value::Data(bytes) => Value::Array(bytes.into_iter().map(Value::from).collect()),
        plist::Value::Date(date) => Value::String(date.to_xml_format()),
        plist::Value::Real(r) => serde_json::Number::from_f64(r).map_or(Value::Null, Value::Number),
        plist::Value::Integer(i) => i.as_signed().map(Value::from).or_else(|| i.as_unsigned().map(Value::from)).unwrap_or(Value::Null),
        plist::Value::String(text) => Value::String(text),
        _ => Value::Null,
    }
}

fn to_plist(value: &Value) -> plist::Value {
    match value {
        Value::Bool(b) => plist::Value::Boolean(*b),
        Value::Number(n) => match n.as_i64() {
            Some(i) => plist::Value::Integer(i.into()),
            None => plist::Value::Real(n.as_f64().unwrap_or_default()),
        },
        Value::String(text) => plist::Value::String(text.clone()),
        Value::Array(items) => plist::Value::Array(items.iter().map(to_plist).collect()),
        Value::Object(map) => plist::Value::Dictionary(map.iter().map(|(k, v)| (k.clone(), to_plist(v))).collect()),
        Value::Null => plist::Value::String(String::new()),
    }
}

/// The value of a setting, or None (the window then uses its default, as `@AppStorage` does).
pub fn get(key: &str) -> Option<Value> {
    read(crate::services::OWN_IDENTIFIER, key)
}

/// The raw value of a setting.
fn get_plist(key: &str) -> Option<plist::Value> {
    read_plist(crate::services::OWN_IDENTIFIER, key)
}

/// The keys of the settings ("settings." and after).
fn settings_keys() -> std::collections::BTreeSet<String> {
    let mut found: std::collections::BTreeSet<String> = keys(crate::services::OWN_IDENTIFIER).into_iter().collect();
    found.retain(|key| key.starts_with("settings."));
    found
}

/// "Reset": every setting of this app removed. The windows hear of each, and go back to the
/// defaults.
pub fn reset_settings() -> Result<(), String> {
    let removed = settings_keys();
    for key in &removed {
        set_plist(key, None)?;
    }
    for key in removed {
        changed(&key, &Value::Null);
    }
    Ok(())
}

/// "Export": the settings as JSON, Data as `{"$data": "<hexadecimal>"}`. The Swift app gave
/// JSONSerialization the Data settings as they were, which it does not accept (Apple:
/// "NSData is not a valid JSON object"), so its export failed once one existed.
pub fn export_settings() -> Result<Vec<u8>, String> {
    let map: serde_json::Map<String, Value> =
        settings_keys().into_iter().filter_map(|key| get_plist(&key).map(|value| (key, export_json(value)))).collect();
    serde_json::to_vec_pretty(&Value::Object(map)).map_err(|e| e.to_string())
}

/// "Import": the settings of a file made by "Export" (of this app or the Swift app's). Only
/// keys of settings are read; the Swift app wrote any key of the file into its defaults.
pub fn import_settings(json: &[u8]) -> Result<usize, String> {
    let Value::Object(map) = serde_json::from_slice(json).map_err(|e| e.to_string())? else {
        return Err("not a settings file".into());
    };
    let mut count = 0;
    for (key, value) in map.into_iter().filter(|(key, _)| key.starts_with("settings.")) {
        let value = import_plist(&value);
        set_plist(&key, Some(value.clone()))?;
        changed(&key, &to_json(value));
        count += 1;
    }
    Ok(count)
}

fn export_json(value: plist::Value) -> Value {
    match value {
        plist::Value::Data(bytes) => {
            let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
            serde_json::json!({ "$data": hex })
        }
        plist::Value::Array(items) => Value::Array(items.into_iter().map(export_json).collect()),
        plist::Value::Dictionary(dict) => Value::Object(dict.into_iter().map(|(k, v)| (k, export_json(v))).collect()),
        other => to_json(other),
    }
}

fn import_plist(value: &Value) -> plist::Value {
    if let Value::Object(map) = value {
        if let (1, Some(Value::String(hex))) = (map.len(), map.get("$data")) {
            let bytes: Option<Vec<u8>> = (0..hex.len())
                .step_by(2)
                .map(|i| hex.get(i..i + 2).and_then(|pair| u8::from_str_radix(pair, 16).ok()))
                .collect();
            if let Some(bytes) = bytes.filter(|_| hex.len() % 2 == 0) {
                return plist::Value::Data(bytes);
            }
        }
        return plist::Value::Dictionary(map.iter().map(|(k, v)| (k.clone(), import_plist(v))).collect());
    }
    match value {
        Value::Array(items) => plist::Value::Array(items.iter().map(import_plist).collect()),
        other => to_plist(other),
    }
}

/// The app, once its windows exist: every window hears of each setting written ("pref-changed"),
/// as every view of the Swift app followed its `@AppStorage`.
static APP: std::sync::OnceLock<tauri::AppHandle> = std::sync::OnceLock::new();

pub fn notify_windows(app: &tauri::AppHandle) {
    let _ = APP.set(app.clone());
}

/// The app, once its windows exist (for the events of other modules).
pub fn app_handle() -> Option<&'static tauri::AppHandle> {
    APP.get()
}

#[derive(Clone, serde::Serialize)]
struct Changed<'a> {
    key: &'a str,
    value: &'a Value,
}

fn changed(key: &str, value: &Value) {
    use tauri::Emitter;
    if let Some(app) = APP.get() {
        let _ = app.emit("pref-changed", Changed { key, value });
    }
}

/// Writes a setting of this app; `null` removes it.
pub fn set(key: &str, value: &Value) -> Result<(), String> {
    set_plist(key, (!value.is_null()).then(|| to_plist(value)))?;
    changed(key, value);
    Ok(())
}

/// Writes a setting the Swift app kept as Data (JSON inside), such as the files tied to an app.
pub fn set_data(key: &str, bytes: Vec<u8>) -> Result<(), String> {
    let value = Value::Array(bytes.iter().map(|b| Value::from(*b)).collect());
    set_plist(key, Some(plist::Value::Data(bytes)))?;
    changed(key, &value);
    Ok(())
}

fn set_plist(key: &str, value: Option<plist::Value>) -> Result<(), String> {
    let cf_key = CFString::new(key);
    let domain = CFString::new(crate::services::OWN_IDENTIFIER);
    match value {
        None => unsafe { CFPreferencesSetAppValue(cf_key.as_concrete_TypeRef(), std::ptr::null(), domain.as_concrete_TypeRef()) },
        Some(value) => {
            let mut xml = Vec::new();
            value.to_writer_xml(&mut xml).map_err(|e| format!("{key}: {e}"))?;
            let (list, _) = create_with_data(CFData::from_buffer(&xml), kCFPropertyListImmutable).map_err(|e| format!("{key}: {e}"))?;
            unsafe {
                CFPreferencesSetAppValue(cf_key.as_concrete_TypeRef(), list, domain.as_concrete_TypeRef());
                core_foundation_sys::base::CFRelease(list);
            }
        }
    }
    if unsafe { CFPreferencesAppSynchronize(domain.as_concrete_TypeRef()) } == 0 {
        return Err(format!("{key}: the settings could not be saved"));
    }
    Ok(())
}

/// The settings the window asks for, at once: `{ key: value }`, missing keys left out.
#[tauri::command]
pub fn prefs_get(keys: Vec<String>) -> serde_json::Map<String, Value> {
    keys.into_iter().filter_map(|key| get(&key).map(|value| (key, value))).collect()
}

#[tauri::command]
pub fn prefs_set(key: String, value: Value) -> Result<(), String> {
    set(&key, &value)
}

/// Writes a setting the Swift app keeps as Data holding JSON (`value` encoded here).
#[tauri::command]
pub fn prefs_set_json_data(key: String, value: Value) -> Result<(), String> {
    set_data(&key, serde_json::to_vec(&value).map_err(|e| e.to_string())?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_goes_through_export_and_import() {
        let data = plist::Value::Data(br#"[1,5]"#.to_vec());
        let exported = export_json(data.clone());
        assert_eq!(exported, serde_json::json!({ "$data": "5b312c355d" }));
        assert_eq!(import_plist(&exported), data);
        let nested = plist::Value::Array(vec![data.clone(), plist::Value::String("x".into()), plist::Value::Boolean(true)]);
        assert_eq!(import_plist(&export_json(nested.clone())), nested);
    }

    #[test]
    fn a_dictionary_that_only_looks_like_data_stays_a_dictionary() {
        let odd = serde_json::json!({ "$data": "abc" });
        assert!(matches!(import_plist(&odd), plist::Value::Dictionary(_)));
        let two = serde_json::json!({ "$data": "00", "other": 1 });
        assert!(matches!(import_plist(&two), plist::Value::Dictionary(_)));
    }
}
