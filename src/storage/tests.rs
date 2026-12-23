use super::*;
use crate::provider::Kind;
fn sandbox() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::at(dir.path().join("data"), dir.path().join("config"));
    (dir, store)
}
#[test]
fn first_launch_is_blank() {
    let (_d, store) = sandbox();
    let w = store.load().unwrap();
    assert_eq!(w.current().name, "新图片");
    assert!(w.assets.is_empty());
    assert!(w.current().draft.prompt.is_empty());
}
#[test]
fn two_sessions_receive_their_own_results() {
    let (_d, store) = sandbox();
    let mut w = Workspace::default();
    w.current_mut().draft.prompt = "first".into();
    let first = w.start_chat().unwrap();
    w.new_session();
    w.current_mut().draft.prompt = "second".into();
    let second = w.start_chat().unwrap();
    store.finish(&mut w, first, Ok(vec![sample()]), 10).unwrap();
    assert!(w.selected().is_none());
    assert_eq!(w.sessions[1].history[0].status, Status::Done);
    store
        .finish(&mut w, second, Ok(vec![sample()]), 11)
        .unwrap();
    assert_eq!(w.selected().unwrap().owner, w.current().id);
}
fn sample() -> Picture {
    Picture::parse(include_bytes!("../../assets/style0.png")).unwrap()
}
#[test]
fn provider_crud_and_default_survive_restart() {
    let (_dir, store) = sandbox();
    let mut all = store.providers().unwrap();
    for kind in [Kind::OpenAI, Kind::Grok] {
        let mut p = kind.preset();
        p.api_key = "placeholder".into();
        all.save(p, true).unwrap();
    }
    let mut p = all.items[0].clone();
    p.name = "本地".into();
    all.save(p, false).unwrap();
    store.save_providers(&all).unwrap();
    let mut copy = store.providers().unwrap();
    assert_eq!(copy.items.len(), 2);
    assert_eq!(copy.active().unwrap().kind, Kind::Grok);
    copy.remove(copy.items[1].id);
    assert_eq!(copy.active().unwrap().name, "本地");
    store.save_providers(&copy).unwrap();
    assert_eq!(store.providers().unwrap().items.len(), 1);
    assert!(!store.data.exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            store
                .config
                .join("providers.json")
                .metadata()
                .unwrap()
                .permissions()
                .mode()
                & 0o077,
            0
        );
    }
}
#[test]
fn legacy_provider_keeps_its_single_model_after_migration() {
    let (_dir, store) = sandbox();
    let id = Uuid::new_v4();
    let old = serde_json::json!({
        "default": id,
        "items": [{
            "id": id, "kind": "Compatible", "name": "本机",
            "base_url": "http://127.0.0.1:9000/v1", "api_key": "placeholder",
            "model": "  local-image  "
        }]
    });
    let path = store.config.join("providers.json");
    write(&path, &serde_json::to_vec(&old).unwrap()).unwrap();
    let providers = store.providers().unwrap();
    assert_eq!(providers.active().unwrap().model, "local-image");
    store.save_providers(&providers).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert_eq!(saved["items"][0]["model"], "local-image");
    assert_eq!(
        saved["items"][0]["models"],
        serde_json::json!(["local-image"])
    );
}

#[test]
fn provider_model_order_and_current_selection_survive_restart() {
    let (_dir, store) = sandbox();
    let mut all = Providers::default();
    let mut p = Kind::Compatible.preset();
    p.base_url = "http://127.0.0.1:9000".into();
    p.api_key = "placeholder".into();
    p.models = [" first ", "", "second", " first", "  ", "third"]
        .map(String::from)
        .to_vec();
    p.model = " second ".into();
    all.save(p, true).unwrap();
    store.save_providers(&all).unwrap();
    let saved = store.providers().unwrap();
    let current = saved.active().unwrap();
    assert_eq!(current.models, ["first", "second", "third"]);
    assert_eq!(current.model, "second");
    for missing in ["", "removed"] {
        let mut p = current.clone();
        p.model = missing.into();
        all.save(p, false).unwrap();
        assert_eq!(all.active().unwrap().model, "first");
    }
}

#[test]
fn switched_model_survives_restart_and_applies_to_toolbar_edits() -> Result<()> {
    let (_dir, store) = sandbox();
    let mut providers = Providers::default();
    for name in ["one", "two"] {
        let mut p = Kind::Compatible.preset();
        p.name = name.into();
        p.base_url = format!("http://127.0.0.1:9000/{name}");
        p.api_key = "placeholder".into();
        p.add_model("base");
        p.add_model("ink");
        providers.save(p, false)?;
    }
    store.save_providers(&providers)?;
    let target = providers.items[1].id;
    store.switch_model(&mut providers, target, "ink")?;

    let mut restored = store.providers()?;
    assert_eq!(restored.default, Some(target));
    assert_eq!(restored.items[0].model, "base");
    let mut work = Workspace::default();
    store.add_pictures(&mut work, vec![("source".into(), sample())], false)?;
    let tool = Tool::LineArt;
    let job = store.prepare_job(&work, &restored, Some((tool, tool.prompt().into())))?;
    assert_eq!(job.provider.id, target);
    assert_eq!(job.provider.model, "ink");
    assert_eq!(job.draft.mode, Mode::ImageEdit);
    assert_eq!(job.draft.tool, Some(Tool::LineArt));

    store.switch_model(&mut restored, target, "base")?;
    let saved = store.providers()?;
    assert_eq!(saved.default, Some(target));
    assert_eq!(saved.active().unwrap().model, "base");
    Ok(())
}

#[test]
fn corrupt_config_is_not_overwritten() {
    let (_dir, store) = sandbox();
    let file = store.config.join("providers.json");
    write(&file, b"{").unwrap();
    assert!(store.providers().unwrap().items.is_empty());
    let backup = fs::read_dir(&store.config)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    assert_ne!(file, backup);
    assert_eq!(fs::read(backup).unwrap(), b"{");
}
#[test]
fn shared_asset_cannot_be_deleted_until_unused() {
    let (_dir, store) = sandbox();
    let mut w = Workspace::default();
    let p = Picture {
        bytes: vec![0],
        thumbnail: Some(vec![0]),
        width: 1,
        height: 1,
    };
    let id = store
        .add_pictures(&mut w, vec![("sample".into(), p)], false)
        .unwrap()[0];
    assert!(store.thumbnail_path(id).exists());
    w.new_session();
    w.current_mut().add_ref(id);
    w.current_mut().draft.prompt = "测试".into();
    store.save(&w).unwrap();
    let mut w = store.load().unwrap();
    assert_eq!(w.current().draft.prompt, "测试");
    assert_eq!(w.current().draft.refs, vec![id]);
    assert!(store.delete_picture(&mut w, id).is_err());
    assert!(store.path(id).exists());
    store.delete_session(&mut w).unwrap();
    store.delete_picture(&mut w, id).unwrap();
    assert!(!store.path(id).exists());
    assert!(!store.thumbnail_path(id).exists());
    assert!(
        w.sessions
            .iter()
            .all(|s| s.layers.is_empty() && s.selected.is_none() && s.draft.refs.is_empty())
    );
    store.delete_session(&mut w).unwrap();
    store.delete_session(&mut w).unwrap();
    assert_eq!(w.sessions.len(), 1);
}

#[test]
fn reopening_draft_restores_strokes_and_marks_interruption() {
    let (_dir, store) = sandbox();
    let mut w = Workspace::default();
    let picture = Picture::parse(include_bytes!("../../assets/style0.png")).unwrap();
    store
        .add_pictures(&mut w, vec![("sample".into(), picture)], false)
        .unwrap();
    let session = w.current_mut();
    session.selection.begin([14., 20.], 7.);
    session.history.push(Entry {
        request_id: Uuid::new_v4(),
        mode: crate::provider::Mode::ImageEdit,
        refs: vec![],
        elapsed_ms: 0,
        action: "消除".into(),
        prompt_tool: None,
        prompt: "test".into(),
        results: vec![],
        status: Status::Running,
    });
    store.save(&w).unwrap();
    let mut loaded = store.load().unwrap();
    assert!(matches!(
        loaded.current().history[0].status,
        Status::Failed(_)
    ));
    assert_eq!(loaded.current().selection.strokes[0].points[0], [14., 20.]);
    loaded.current_mut().select(None);
    assert!(loaded.current().selection.strokes.is_empty());
}

#[test]
fn index_failure_rolls_back_images() {
    let (_dir, store) = sandbox();
    fs::create_dir_all(store.data.join("workspace.json")).unwrap();
    let mut w = Workspace::default();
    let picture = Picture::parse(include_bytes!("../../assets/style0.png")).unwrap();
    assert!(
        store
            .add_pictures(&mut w, vec![("test".into(), picture)], false)
            .is_err()
    );
    assert!(w.assets.is_empty());
    assert_eq!(fs::read_dir(store.data.join("images")).unwrap().count(), 0);
}

#[test]
fn language_preference_is_separate_and_atomic() {
    use crate::i18n::Language;
    let (_dir, store) = sandbox();
    assert_eq!(store.language(), Language::system());
    assert!(!store.config.exists());
    for language in [Language::Zh, Language::En] {
        store.save_language(language).unwrap();
        let reopened = Store::at(store.data.clone(), store.config.clone());
        assert_eq!(reopened.language(), language);
        assert!(!store.data.exists() && !store.config.join("providers.json").exists());
    }
    let file = store.config.join("language.json");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    std::fs::write(file, b"invalid preference").unwrap();
    assert_eq!(store.language(), Language::system());
}

#[test]
fn automatic_and_manual_names_survive_restart() {
    use crate::i18n::Language;
    let (_dir, store) = sandbox();
    let mut work = Workspace::default();
    let en = Language::En.text();
    assert_eq!(en.session_name(work.current()), "New image");
    work.current_mut().rename("未命名会话".into());
    store
        .add_pictures(&mut work, vec![("图层 1".into(), sample())], false)
        .unwrap();
    let mut work = store.load().unwrap();
    assert_eq!(en.session_name(work.current()), "未命名会话");
    assert_eq!(en.asset_name(work.selected().unwrap()), "图层 1");
    work.new_session();
    work.current_mut().rename("新图片".into());
    work.current_mut().draft.prompt = "sunrise".into();
    let ticket = work.start_chat().unwrap();
    store
        .finish(&mut work, ticket, Ok(vec![sample()]), 25)
        .unwrap();
    let work = store.load().unwrap();
    assert_eq!(en.session_name(work.current()), "新图片");
    assert_eq!(en.asset_name(work.selected().unwrap()), "Text to image 01");
    assert_eq!(
        Language::Zh.text().asset_name(work.selected().unwrap()),
        "文生图 01"
    );
}

#[test]
fn old_history_and_reused_instructions_keep_their_original_payload() {
    use crate::{i18n::Language, tools::Tool};
    let (_dir, store) = sandbox();
    let en = Language::En.text();
    let mut work = Workspace::default();
    work.current_mut().draft.prompt = "图层 1".into();
    let ticket = work.start_chat().unwrap();
    store
        .finish(&mut work, ticket, Ok(vec![sample()]), 25)
        .unwrap();
    let raw = Tool::LineArt.prompt();
    let ticket = work.start_tool(Tool::LineArt, raw.into()).unwrap();
    store
        .finish(&mut work, ticket, Err(anyhow::anyhow!("生成超时")), 30)
        .unwrap();
    let mut legacy = serde_json::to_value(work).unwrap();
    let session = &mut legacy["sessions"][0];
    session.as_object_mut().unwrap().remove("custom_name");
    session["history"][1]
        .as_object_mut()
        .unwrap()
        .remove("prompt_tool");
    legacy["assets"][0]
        .as_object_mut()
        .unwrap()
        .remove("imported");
    let mut work: Workspace = serde_json::from_value(legacy).unwrap();
    assert_eq!(en.session_name(work.current()), "图层 1");
    let entry = &work.current().history[1];
    assert_eq!(entry.source_tool(), Some(Tool::LineArt));
    assert_eq!(en.history_prompt(entry), en.description(Tool::LineArt));
    let Status::Failed(message) = &entry.status else {
        panic!()
    };
    assert_eq!(en.message(message), "Generation timed out.");
    work.current_mut().draft.prompt_tool = entry.source_tool();
    work.current_mut().draft.prompt = raw.into();
    store.save(&work).unwrap();
    let mut work = store.load().unwrap();
    assert_eq!(work.chat_draft().prompt, raw);
    work.start_chat().unwrap();
    assert_eq!(work.current().history[2].prompt, raw);
    assert_eq!(
        en.history_prompt(&work.current().history[2]),
        en.description(Tool::LineArt)
    );
    assert!(work.current().draft.prompt_tool.is_none());
}
