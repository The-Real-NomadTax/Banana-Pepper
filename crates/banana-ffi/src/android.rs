//! JSON/JNI transport for the Kotlin frontend. All game policy comes from the registry.
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

fn required<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    v.get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("Missing {key}"))
}

fn directories(root: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let mut queue = std::collections::VecDeque::from([(root.to_path_buf(), depth)]);
    while let Some((path, remaining)) = queue.pop_front() {
        if out.len() >= 4096 {
            break;
        }
        if !path.is_dir() {
            continue;
        }
        out.push(path.clone());
        if remaining == 0 {
            continue;
        }
        if let Ok(entries) = fs::read_dir(&path) {
            let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
            entries.sort_by_key(|e| e.file_name());
            for entry in entries {
                if entry.file_type().is_ok_and(|t| t.is_dir()) {
                    queue.push_back((entry.path(), remaining - 1));
                }
            }
        }
    }
}

fn source(game: &dyn banana_api::GameCompat, request: &Value) -> Option<PathBuf> {
    game.android_profile()?;
    let recognized = |path: &Path| {
        banana_content::open(path)
            .ok()
            .and_then(|source| game.identify(source.as_ref()).ok())
            .is_some_and(|build| build.known)
    };
    if let Some(path) = request
        .get("sources")
        .and_then(|s| s.get(game.id()))
        .and_then(Value::as_str)
    {
        let path = PathBuf::from(path);
        if recognized(&path) {
            return Some(path);
        }
    }
    let mut dirs = Vec::new();
    for root in request
        .get("roots")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        let path = Path::new(root);
        if path.is_file() && recognized(path) {
            return Some(path.to_path_buf());
        }
        directories(path, 3, &mut dirs);
    }
    for dir in dirs {
        if recognized(&dir) {
            return Some(dir);
        }
        for entry in fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
        {
            if entry
                .path()
                .extension()
                .is_some_and(|s| s.eq_ignore_ascii_case("zar"))
                && recognized(&entry.path())
            {
                return Some(entry.path());
            }
        }
    }
    None
}

fn missing(game: &dyn banana_api::GameCompat, files: &Path) -> Vec<String> {
    let Some(profile) = game.android_profile() else {
        return vec!["Android backend".into()];
    };
    let mut missing: Vec<String> = profile
        .requirements
        .iter()
        .filter(|relative| {
            let host = if let Some(tool) = relative.strip_prefix("opt/arcade/") {
                files.join("opt").join(tool)
            } else {
                files.join("rootfs").join(relative)
            };
            !host.is_file()
        })
        .map(|s| (*s).into())
        .collect();
    missing.extend(banana_android::missing_runtime(files));
    missing
}

/// Canonical controls.cfg names are not always X11 keysym names.
fn x11_key(key: &str) -> String {
    let special = match key {
        "Enter" => "Return",
        "Space" => "space",
        "Backspace" => "BackSpace",
        "PageUp" => "Prior",
        "PageDown" => "Next",
        "LeftShift" => "Shift_L",
        "RightShift" => "Shift_R",
        "LeftCtrl" => "Control_L",
        "RightCtrl" => "Control_R",
        "LeftAlt" => "Alt_L",
        "RightAlt" => "Alt_R",
        "Quote" => "apostrophe",
        "Comma" => "comma",
        "Minus" => "minus",
        "Period" => "period",
        "Slash" => "slash",
        "Semicolon" => "semicolon",
        "Equals" => "equal",
        "LeftBracket" => "bracketleft",
        "RightBracket" => "bracketright",
        "Backslash" => "backslash",
        "Backquote" => "grave",
        "KeypadPeriod" => "KP_Decimal",
        "KeypadPlus" => "KP_Add",
        "KeypadMinus" => "KP_Subtract",
        other => {
            if let Some(suffix) = other.strip_prefix("Keypad") {
                return format!("KP_{suffix}");
            }
            return if other.len() == 1 {
                other.to_ascii_lowercase()
            } else {
                other.to_owned()
            };
        }
    };
    special.into()
}

fn catalog(request: &Value) -> Result<Value, String> {
    let files = Path::new(required(request, "files")?);
    let bindings = banana_input::controls::Bindings::load(&files.join("config/controls.cfg"))?;
    let games: Vec<_> = banana_api::games().iter().map(|game| {
        let source = source(*game,request);
        let profile = game.android_profile();
        let missing = missing(*game,files);
        let controls: Vec<_> = game.control_layout().into_iter().flat_map(|p|p.actions).filter_map(|a| {
            let key = bindings.keys(game.config_key(),a.id).iter().find(|s|!s.starts_with("Pad") && !s.starts_with("Mouse"))?;
            Some(json!({"id":a.id,"label":a.label,"key": x11_key(key)}))
        }).collect();
        json!({"id":game.id(),"title":game.title(),"source":source,"found":source.is_some(),
               "controls":controls,"kind":game.controls(), "android":profile.is_some(),
               "notes":game.compatibility_notes().unwrap_or_default(),
               "status":profile.as_ref().map(|p|p.status).unwrap_or("Android unavailable"),
               "verified":profile.as_ref().is_some_and(|p|p.verified),"missing":missing,
               "ready":source.is_some() && missing.is_empty(),"executable":profile.map(|p|p.executable)})
    }).collect();
    Ok(json!(games))
}

/// The frontend edits the same validated settings and bindings used by sessions.
fn settings(request: &Value) -> Result<Value, String> {
    use banana_settings::{AimMode, Crosshair, InputMethod, Renderer, Settings, VSync};
    let game = banana_api::game(required(request, "id")?).ok_or("Unknown game")?;
    let directory = Path::new(required(request, "files")?).join("config");
    if let Some(reset) = request.get("reset") {
        if !matches!(reset.as_str(), Some("settings" | "controls")) {
            return Err("Unknown reset operation".into());
        }
    }
    let path = directory.join("settings.cfg");
    let mut settings = Settings::load(&path)?;
    if let Some(profile) = game.settings_profile() {
        if request.get("reset").and_then(Value::as_str) == Some("settings") {
            settings.reset_game(profile.id);
            fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
            settings.save(&path)?;
        }
        if let Some(key) = request.get("key").and_then(Value::as_str) {
            // Android owns display placement, touch input and sound routing.
            if ![
                "resolution",
                "vsync",
                "renderer",
                "audio",
                "crosshair",
                "crosshair_size",
                "p1_aim",
                "p1_aim_sensitivity",
            ]
            .contains(&key)
            {
                return Err("This setting is not supported by Android sessions".into());
            }
            if matches!(key, "p1_aim" | "p1_aim_sensitivity") && !profile.input_methods.contains(&InputMethod::RawInput) {
                return Err("This game has no controller aiming mode".into());
            }
            let value = required(request, "value")?;
            if value.contains(['\n', '\r', '#', '[', ']']) {
                return Err("Invalid setting value".into());
            }
            // Parse a separate section with the shared validator, then replace just
            // this field in the complete file. Other titles retain their settings.
            let patch = format!("[{}]\n{key} = {value}\n", profile.id);
            Settings::parse(&patch)?;
            let mut text = settings.to_text();
            text.push_str(&patch);
            settings = Settings::parse(&text)?;
            fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
            settings.save(&path)?;
        }
    } else if request.get("key").is_some() || request.get("reset") == Some(&json!("settings")) {
        return Err("This game has no graphics or audio settings".into());
    }
    let control_path = directory.join("controls.cfg");
    let mut bindings = banana_input::controls::Bindings::load(&control_path)?;
    if let Some(action) = request.get("binding").and_then(Value::as_str) {
        let layout = game
            .control_layout()
            .ok_or("This game has no editable controls")?;
        let value = request
            .get("value")
            .and_then(Value::as_str)
            .ok_or("Missing value")?;
        let keys: Vec<_> = value
            .split(',')
            .map(str::trim)
            .filter(|k| !k.is_empty())
            .collect();
        bindings.set(layout.id, action, &keys)?;
        fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
        bindings.save(&control_path)?;
    }
    if request.get("reset").and_then(Value::as_str) == Some("controls") {
        let layout = game
            .control_layout()
            .ok_or("This game has no editable controls")?;
        bindings.reset_game(layout.id);
        fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
        bindings.save(&control_path)?;
    }
    let controls: Vec<_> = game
        .control_layout()
        .into_iter()
        .flat_map(|layout| {
            layout.actions.iter().map(|a| {
                json!({"id":a.id,"label":a.label,
            "value":bindings.keys(layout.id,a.id).join(", "),"pad_only":a.pad_only})
            })
        })
        .collect();
    let profile = game.settings_profile().map(|p| {
        let g = settings.game(p.id);
        json!({"resolution":g.resolution_text(),"resolution_note":p.resolution_note,
            "vsync":g.vsync.id(),"renderer":g.renderer.id(),"audio":g.audio,
            "crosshair":p.crosshair.as_ref().map(|_|g.crosshair.id()),"crosshair_size":g.crosshair_size,
            "summary":g.summary(),
            "stick_aim":p.input_methods.contains(&InputMethod::RawInput).then(||g.aim_modes[0].id()),
            "aim_sensitivity":g.aim_sensitivity[0],
            "sensitivity_min":banana_input::pad::AIM_SENSITIVITY_MIN,"sensitivity_max":banana_input::pad::AIM_SENSITIVITY_MAX,
            "aim_modes":([AimMode::Cursor,AimMode::Centered]).map(|mode|json!({"id":mode.id(),"label":mode.label()})),
            "resolutions":banana_settings::RESOLUTIONS.iter().map(|(w,h)|format!("{w}x{h}")).collect::<Vec<_>>(),
            "vsyncs":VSync::ALL.map(|v|json!({"id":v.id(),"label":v.label()})),
            "renderers":Renderer::ALL.map(|v|json!({"id":v.id(),"label":v.label()})),
            "crosshairs":Crosshair::all().iter().map(|v|json!({"id":v.id(),"label":v.label(),"png":banana_input::crosshair::png(v.id()).map(|bytes|bytes.to_vec())})).collect::<Vec<_>>(),
            "size_min":banana_input::crosshair::SIZE_MIN,"size_max":banana_input::crosshair::SIZE_MAX})
    });
    Ok(json!({"profile":profile,"controls":controls,
        "pad_buttons":banana_input::controls::PAD_BUTTONS.iter().map(|(name,mask,_)|json!({"name":name,"mask":mask})).collect::<Vec<_>>(),
        "control_note":game.control_layout().map(|g|g.note)}))
}

#[cfg(target_os = "android")]
struct Running {
    session: Option<banana_runtime::Session>,
    exit: Option<i32>,
}
#[cfg(target_os = "android")]
fn sessions() -> &'static std::sync::Mutex<std::collections::BTreeMap<u64, Running>> {
    static S: std::sync::OnceLock<std::sync::Mutex<std::collections::BTreeMap<u64, Running>>> =
        std::sync::OnceLock::new();
    S.get_or_init(Default::default)
}
fn start(request: &Value) -> Result<Value, String> {
    let game = banana_api::game(required(request, "id")?).ok_or("Unknown game")?;
    let source = Path::new(required(request, "source")?);
    let content = banana_content::open(source).map_err(|e| e.to_string())?;
    let build = game.identify(content.as_ref())?;
    if !build.known {
        return Err("Unrecognized Android game build; no transforms applied".into());
    }
    let files = Path::new(required(request, "files")?);
    let absent = missing(game, files);
    if !absent.is_empty() {
        return Err(format!("Missing runtime components: {}", absent.join(", ")));
    }
    #[cfg(not(target_os = "android"))]
    {
        Err("Android execution is available only in the Android application".into())
    }
    #[cfg(target_os = "android")]
    {
        let tag = request
            .get("session_tag")
            .and_then(Value::as_str)
            .unwrap_or("default");
        if tag.is_empty()
            || tag.len() > 64
            || !tag.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return Err("Invalid session tag".into());
        }
        let paths = banana_runtime::storage::Paths {
            config: files.join("config"),
            data: files.join("data"),
            state: files.join("state"),
            cache: request
                .get("cache")
                .and_then(Value::as_str)
                .map(PathBuf::from)
                .unwrap_or_else(|| files.join("cache")),
        };
        let run = files.join("run").join(tag);
        let mut env = std::collections::BTreeMap::from([(
            "BANANA_ANDROID_RUN".into(),
            run.to_string_lossy().into_owned(),
        )]);
        for key in ["AF_INPUT_SOCKET", "AF_AUDIO_SOCKET"] {
            if let Some(value) = request.get(key).and_then(Value::as_str) {
                if value.len() > 100
                    || !value
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
                {
                    return Err("Invalid Android transport socket".into());
                }
                env.insert(key.into(), value.into());
            }
        }
        let sound = request
            .get("sound")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let session = banana_runtime::start_with_env(
            game.id(),
            source,
            banana_api::ActionRequest::new("launch"),
            paths,
            files.join("opt"),
            |settings| {
                settings.players = 1;
                settings.inputs[0] = banana_input::pad::Method::KeyboardMouse;
                settings.fullscreen = false;
                settings.audio &= sound;
            },
            env,
        )?;
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        sessions()
            .lock()
            .map_err(|_| "Session registry unavailable")?
            .insert(
                id,
                Running {
                    session: Some(session),
                    exit: None,
                },
            );
        Ok(json!({"session":id,"run":run}))
    }
}
fn poll(request: &Value) -> Result<Value, String> {
    let id = request
        .get("session")
        .and_then(Value::as_u64)
        .ok_or("Missing session")?;
    #[cfg(not(target_os = "android"))]
    {
        let _ = id;
        Err("Android session unavailable on this host".into())
    }
    #[cfg(target_os = "android")]
    {
        let mut all = sessions()
            .lock()
            .map_err(|_| "Session registry unavailable")?;
        let record = all.get_mut(&id).ok_or("Unknown session")?;
        let mut events = Vec::new();
        if let Some(session) = &mut record.session {
            while let Some(event) = session.next_event()? {
                if let banana_api::SessionEvent::Exited(code) = event {
                    record.exit = Some(code);
                }
                events.push(event);
            }
        }
        if record.exit.is_some() {
            record.session.take();
        }
        Ok(
            json!({"running":record.exit.is_none(),"exit_code":record.exit.unwrap_or(-1),"events":events}),
        )
    }
}
fn stop(request: &Value) -> Result<Value, String> {
    let id = request
        .get("session")
        .and_then(Value::as_u64)
        .ok_or("Missing session")?;
    #[cfg(target_os = "android")]
    {
        sessions()
            .lock()
            .map_err(|_| "Session registry unavailable")?
            .remove(&id);
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = id;
    }
    Ok(json!({"stopped":true}))
}

/// One transport entrypoint, also exercised by host tests.
pub fn dispatch(operation: &str, payload: &str) -> String {
    let result = std::panic::catch_unwind(|| -> Result<Value, String> {
        crate::initialize();
        let request: Value = serde_json::from_str(payload).map_err(|e| e.to_string())?;
        match operation {
            "catalog" => catalog(&request),
            "settings" => settings(&request),
            "inspect" => {
                let game = banana_api::game(required(&request, "id")?).ok_or("Unknown game")?;
                Ok(json!(banana_core::report(
                    game,
                    Path::new(required(&request, "source")?)
                )))
            }
            "prepare" | "start" => start(&request),
            "poll" => poll(&request),
            "stop" => stop(&request),
            _ => Err("Unknown backend operation".into()),
        }
    })
    .unwrap_or_else(|_| Err("The Rust backend could not complete the request".into()));
    match result {
        Ok(value) => json!({"ok":true,"value":value}),
        Err(error) => json!({"ok":false,"error":error}),
    }
    .to_string()
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_bananapepper_RustBackend_request(
    mut env: jni::JNIEnv,
    _class: jni::objects::JClass,
    operation: jni::objects::JString,
    payload: jni::objects::JString,
) -> jni::sys::jstring {
    let result = (|| {
        let op: String = env.get_string(&operation).ok()?.into();
        let payload: String = env.get_string(&payload).ok()?.into();
        env.new_string(dispatch(&op, &payload))
            .ok()
            .map(|s| s.into_raw())
    })();
    result.unwrap_or(std::ptr::null_mut())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_covers_registry_without_advertising_missing_runtimes() {
        let v: Value =
            serde_json::from_str(&dispatch("catalog", r#"{"files":"/missing","roots":[]}"#))
                .unwrap();
        let games = v["value"].as_array().unwrap();
        assert_eq!(games.len(), banana_api::games().len());
        assert!(
            games
                .iter()
                .all(|g| g["ready"] == false && !g["missing"].as_array().unwrap().is_empty())
        );
        assert!(
            games
                .iter()
                .filter(|g| g["android"] == false)
                .all(|g| g["ready"] == false)
        );
    }
    #[test]
    fn android_settings_persist_validate_and_keep_other_titles() {
        crate::initialize();
        let directory =
            std::env::temp_dir().join(format!("banana-android-settings-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        fs::create_dir_all(&directory).unwrap();
        let games: Vec<_> = banana_api::games()
            .iter()
            .filter(|g| g.android_profile().is_some() && g.settings_profile().is_some())
            .collect();
        assert!(games.len() >= 2);
        let request = |game: &dyn banana_api::GameCompat| json!({"files":directory,"id":game.id()});
        let first = *games[0];
        let second = *games[1];
        let original = settings(&request(second)).unwrap();
        let mut change = request(first);
        change["key"] = json!("resolution");
        change["value"] = json!("1280x720");
        assert_eq!(
            settings(&change).unwrap()["profile"]["resolution"],
            "1280x720"
        );
        change["key"] = json!("audio");
        change["value"] = json!("false");
        assert_eq!(settings(&change).unwrap()["profile"]["audio"], false);
        assert_eq!(settings(&request(second)).unwrap(), original);
        change["key"] = json!("p1_aim");
        change["value"] = json!("centered");
        assert_eq!(settings(&change).unwrap()["profile"]["stick_aim"], "centered");
        assert_eq!(settings(&request(first)).unwrap()["profile"]["stick_aim"], "centered");
        assert_eq!(settings(&request(second)).unwrap(), original);
        let stored = banana_settings::Settings::load(&directory.join("config/settings.cfg")).unwrap();
        assert!(stored.game(first.config_key()).guest_env().iter().any(|(key,value)| *key == "ARCADE_AIM_MODES" && value.starts_with("centered,")));
        change["key"] = json!("p1_aim_sensitivity");
        change["value"] = json!("50");
        assert_eq!(settings(&change).unwrap()["profile"]["aim_sensitivity"], 50);
        assert_eq!(settings(&request(first)).unwrap()["profile"]["aim_sensitivity"], 50);
        assert_eq!(settings(&request(second)).unwrap(), original);
        let stored = banana_settings::Settings::load(&directory.join("config/settings.cfg")).unwrap();
        assert!(stored.game(first.config_key()).guest_env().iter().any(|(key,value)| *key == "ARCADE_AIM_SENSITIVITY" && value == "50,100"));
        let path = directory.join("config/settings.cfg");
        let before = fs::read(&path).unwrap();
        for (key, value) in [
            ("resolution", "10x10"),
            ("audio", "true\nrenderer=software"),
            ("backend", "water"),
            ("players", "2"),
            ("p1_aim", "invalid"),
            ("p1_aim_sensitivity", "9"),
            ("p1_aim_sensitivity", "201"),
        ] {
            change["key"] = json!(key);
            change["value"] = json!(value);
            assert!(settings(&change).is_err(), "{key}={value}");
            assert_eq!(fs::read(&path).unwrap(), before);
        }
        let no_aim = banana_api::games().iter().find(|game| {
            game.settings_profile().is_some_and(|p| !p.input_methods.contains(&banana_settings::InputMethod::RawInput))
        }).unwrap();
        let mut unsupported = request(*no_aim);
        assert!(settings(&unsupported).unwrap()["profile"]["stick_aim"].is_null());
        unsupported["key"] = json!("p1_aim");
        unsupported["value"] = json!("centered");
        assert!(settings(&unsupported).is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
        let mut reset = request(first);
        reset["reset"] = json!("settings");
        let restored = settings(&reset).unwrap();
        assert_eq!(restored["profile"]["audio"], true);
        assert_eq!(restored["profile"]["stick_aim"], "cursor");
        assert_eq!(restored["profile"]["aim_sensitivity"], 100);
        let layout = first.control_layout().unwrap();
        let action = layout.actions.iter().find(|a| !a.pad_only).unwrap();
        let mut binding = request(first);
        binding["binding"] = json!(action.id);
        binding["value"] = json!("Escape");
        assert!(settings(&binding).is_err());
        assert!(!directory.join("config/controls.cfg").exists());
        binding["value"] = json!(action.default.join(", "));
        settings(&binding).unwrap();
        assert!(directory.join("config/controls.cfg").is_file());
        reset["reset"] = json!("controls");
        settings(&reset).unwrap();
        fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn edited_cabinet_keys_use_x11_names() {
        for (canonical, symbol) in [
            ("A", "a"),
            ("Keypad5", "KP_5"),
            ("LeftCtrl", "Control_L"),
            ("KeypadPlus", "KP_Add"),
            ("LeftBracket", "bracketleft"),
        ] {
            assert_eq!(x11_key(canonical), symbol);
        }
    }
    #[test]
    fn unknown_and_malformed_requests_are_errors() {
        for (op, payload) in [
            ("prepare", "{}"),
            ("catalog", "broken"),
            ("unknown", "{}"),
            ("prepare", r#"{"id":"absent","files":"/tmp"}"#),
        ] {
            let value: Value = serde_json::from_str(&dispatch(op, payload)).unwrap();
            assert_eq!(value["ok"], false);
        }
    }
}
