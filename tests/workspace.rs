use shadewisp::{
    image::Picture,
    provider::Mode,
    storage::{Status, Store, Ticket, Workspace},
    tools::Tool,
};
use std::fs;
use tempfile::TempDir;
fn setup() -> (TempDir, Store, Workspace) {
    let root = tempfile::tempdir().unwrap();
    let store = Store::at(root.path().join("data"), root.path().join("config"));
    (root, store, Workspace::default())
}
fn image() -> Picture {
    Picture::parse(include_bytes!("../assets/style1.png")).unwrap()
}
fn add(store: &Store, w: &mut Workspace) -> uuid::Uuid {
    store
        .add_pictures(w, vec![("source".into(), image())], false)
        .unwrap()[0]
}
fn start(w: &mut Workspace) -> Ticket {
    w.current_mut().draft.prompt = "一二三四五六七八九十甲乙丙丁戊".into();
    w.start_chat().unwrap()
}
#[test]
fn chat_chooses_context_without_a_mode_switch() {
    let (_d, s, mut w) = setup();
    assert_eq!(w.chat_draft().mode, Mode::TextToImage);
    let id = add(&s, &mut w);
    assert!(w.current().include_current_canvas);
    assert_eq!(w.chat_draft().mode, Mode::ImageToImage);
    assert_eq!(w.chat_draft().refs, [id]);
    w.current_mut().include_current_canvas = false;
    assert_eq!(w.chat_draft().mode, Mode::TextToImage);
    w.current_mut().add_ref(id);
    assert_eq!(w.chat_draft().mode, Mode::ImageToImage);
    w.current_mut().include_current_canvas = true;
    assert_eq!(w.chat_draft().refs, [id]);
}
#[test]
fn removing_canvas_chip_survives_refresh_until_selection_changes() {
    let (_d, s, mut w) = setup();
    let first = add(&s, &mut w);
    let l = w.current().selected;
    w.current_mut().include_current_canvas = false;
    w.current_mut().select(l);
    s.save(&w).unwrap();
    let mut w = s.load().unwrap();
    assert!(!w.current().include_current_canvas);
    add(&s, &mut w);
    w.current_mut().select(l);
    assert_eq!(w.chat_draft().refs, [first]);
}
#[test]
fn hidden_and_removed_layers_cannot_be_submitted() {
    let (_d, s, mut w) = setup();
    let first = add(&s, &mut w);
    add(&s, &mut w);
    let second = w.current().selected.unwrap();
    w.current_mut().toggle_visibility(second);
    assert_eq!(w.selected().unwrap().id, first);
    let layer = w.current().selected.unwrap();
    w.current_mut().remove_layer(layer);
    assert!(!w.current().include_current_canvas);
    assert!(w.current().selected.is_none());
    assert!(w.start_tool(Tool::Enhance, "test".into()).is_err());
}
#[test]
fn cancelled_reply_and_late_failure_cannot_settle_replacement_request() {
    let (_d, s, mut w) = setup();
    let old = start(&mut w);
    assert!(w.cancel(old));
    let new = start(&mut w);
    assert!(!s.finish(&mut w, old, Ok(vec![image()]), 5).unwrap());
    assert!(
        !s.finish(&mut w, old, Err(anyhow::anyhow!("late")), 6)
            .unwrap()
    );
    assert!(w.assets.is_empty());
    assert_eq!(w.current().history[0].status, Status::Cancelled);
    assert_eq!(w.current().running(), Some(new.request_id));
}
#[test]
fn deleted_session_cannot_receive_even_a_success() {
    let (d, s, mut w) = setup();
    let t = start(&mut w);
    s.delete_session(&mut w).unwrap();
    assert!(!s.finish(&mut w, t, Ok(vec![image()]), 1).unwrap());
    assert!(!d.path().join("data/images").exists());
    assert!(s.load().unwrap().current().history.is_empty());
}
#[test]
fn duplicate_submit_is_rejected_and_limit_is_five() {
    let (_, _, mut w) = setup();
    let first = start(&mut w);
    assert_eq!(w.current().name, "一二三四五六七八九十甲乙丙丁");
    w.current_mut().draft.prompt = "duplicate".into();
    assert!(w.start_chat().is_err());
    for _ in 1..5 {
        w.new_session();
        start(&mut w);
    }
    w.new_session();
    w.current_mut().draft.prompt = "six".into();
    assert!(w.start_chat().is_err());
    assert!(w.cancel(first));
    assert!(w.start_chat().is_ok());
}
#[test]
fn tool_edits_original_layer_across_selection_and_session_switch() {
    let (_d, s, mut w) = setup();
    let original = add(&s, &mut w);
    let target = w.current().selected.unwrap();
    w.current_mut().selected_mut().unwrap().offset = [23., -5.];
    let t = w.start_tool(Tool::Enhance, "enhance".into()).unwrap();
    let other = add(&s, &mut w);
    w.new_session();
    assert!(s.finish(&mut w, t, Ok(vec![image()]), 142).unwrap());
    let mut w = s.load().unwrap();
    assert!(w.current().history.is_empty());
    w.active = 1;
    assert_eq!(w.selected().unwrap().id, other);
    assert_eq!(w.current().layers.len(), 2);
    w.current_mut().select(Some(target));
    let edited = w.selected().unwrap().id;
    assert_ne!(edited, original);
    w.current_mut().step_layer(false);
    assert_eq!(w.selected().unwrap().id, original);
    assert_eq!(w.current().selected_layer().unwrap().offset, [23., -5.]);
    w.current_mut().step_layer(true);
    assert_eq!(w.selected().unwrap().id, edited);
    assert_eq!(w.current().history[0].elapsed_ms, 142);
}
#[test]
fn removed_target_never_revived_by_edit() {
    let (_d, s, mut w) = setup();
    add(&s, &mut w);
    let t = w.start_tool(Tool::Enhance, "test".into()).unwrap();
    w.current_mut().remove_layer(t.target_layer_id.unwrap());
    assert!(!s.finish(&mut w, t, Ok(vec![image()]), 1).unwrap());
    assert_eq!(w.assets.len(), 1);
    assert!(w.current().layers.is_empty());
    assert!(matches!(w.current().history[0].status, Status::Failed(_)));
}
#[test]
fn chat_focus_preserves_library_and_exactly_one_visible_result() {
    let (_d, s, mut w) = setup();
    add(&s, &mut w);
    let t = start(&mut w);
    s.finish(&mut w, t, Ok(vec![image(), image()]), 1).unwrap();
    assert_eq!(w.assets.len(), 3);
    assert_eq!(w.current().layers.iter().filter(|l| l.visible).count(), 1);
    assert_eq!(w.selected().unwrap().id, w.current().history[0].results[0]);
    assert!(!s.finish(&mut w, t, Ok(vec![image()]), 2).unwrap());
}
#[test]
fn deleting_owner_keeps_shared_asset_until_last_session_is_removed() {
    let (_d, s, mut w) = setup();
    let shared = add(&s, &mut w);
    let private = add(&s, &mut w);
    w.new_session();
    w.current_mut().add_ref(shared);
    w.active = 1;
    s.delete_session(&mut w).unwrap();
    assert!(!s.path(private).exists());
    assert!(s.path(shared).exists());
    s.delete_session(&mut w).unwrap();
    assert!(!s.path(shared).exists());
    assert!(s.load().unwrap().assets.is_empty());
}
#[test]
fn undo_stack_in_another_session_protects_both_image_and_thumbnail() {
    let (_d, s, mut w) = setup();
    let p = Picture::icon(&image().bytes).unwrap();
    let id = s
        .add_pictures(&mut w, vec![("big".into(), p)], false)
        .unwrap()[0];
    let thumb = s.preview(id);
    assert_ne!(thumb, s.path(id));
    w.new_session();
    w.current_mut().open(id);
    let t = w.start_tool(Tool::Enhance, "test".into()).unwrap();
    s.finish(&mut w, t, Ok(vec![image()]), 1).unwrap();
    w.current_mut().history.clear();
    w.active = 1;
    s.delete_session(&mut w).unwrap();
    assert!(thumb.exists() && s.path(id).exists());
    s.delete_session(&mut w).unwrap();
    assert!(!thumb.exists() && !s.path(id).exists());
}
#[test]
fn truncated_or_invalid_workspace_is_backed_up_before_reset() {
    let (d, s, w) = setup();
    for raw in [
        b"{\"active\":".as_slice(),
        br#"{"active":0,"assets":[],"sessions":[]}"#,
    ] {
        s.save(&w).unwrap();
        let data = d.path().join("data");
        fs::write(data.join("workspace.json"), raw).unwrap();
        assert_eq!(s.load().unwrap().current().name, "新图片");
        assert!(fs::read_dir(data).unwrap().flatten().any(|f| {
            f.file_name()
                .to_string_lossy()
                .starts_with("workspace.json.corrupt.")
                && fs::read(f.path()).unwrap() == raw
        }));
    }
}
#[cfg(unix)]
#[test]
fn both_indexes_are_private_after_replacement() {
    use std::os::unix::fs::PermissionsExt;
    let (d, s, w) = setup();
    for _ in 0..2 {
        s.save(&w).unwrap();
        s.save_providers(&Default::default()).unwrap();
    }
    for path in ["data/workspace.json", "config/providers.json"] {
        let p = d.path().join(path);
        assert_eq!(
            fs::metadata(&p).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(fs::read_dir(p.parent().unwrap()).unwrap().count(), 1);
    }
}

#[test]
fn cancelled_or_changed_layout_rejects_late_composite() {
    let (_d, s, mut w) = setup();
    add(&s, &mut w);
    w.current_mut().begin_collage().unwrap();
    let job = s.collage(w.current()).unwrap();
    w.current_mut().selected_mut().unwrap().offset = [41., 3.];
    assert!(s.finish_collage(&mut w, &job, image(), 721).is_err());
    w.current_mut().cancel_collage();
    assert!(!s.finish_collage(&mut w, &job, image(), 721).unwrap());
    assert_eq!(w.assets.len(), 1);
    assert_eq!(w.current().selected_layer().unwrap().offset, [0., 0.]);
}

#[test]
fn last_borrowed_reference_is_collected_after_chip_removal() {
    let (_d, s, mut w) = setup();
    let id = add(&s, &mut w);
    w.new_session();
    w.current_mut().add_ref(id);
    w.active = 1;
    s.delete_session(&mut w).unwrap();
    w.current_mut().draft.refs.clear();
    s.checkpoint(&mut w).unwrap();
    assert!(!s.path(id).exists());
    assert!(s.load().unwrap().assets.is_empty());
}

#[test]
fn prior_workspace_migrates_asset_layer_and_interrupted_generation() {
    let (d, s, mut w) = setup();
    let a = add(&s, &mut w);
    let t = start(&mut w);
    let mut json = serde_json::to_value(&w).unwrap();
    let session = &mut json["sessions"][0];
    session
        .as_object_mut()
        .unwrap()
        .remove("include_current_canvas");
    let layer = &mut session["layers"][0];
    layer["id"] = a.to_string().into();
    for f in ["asset", "scale", "undo", "redo"] {
        layer.as_object_mut().unwrap().remove(f);
    }
    session["selected"] = a.to_string().into();
    let entry = &mut session["history"][0];
    entry["status"] = "generating".into();
    for f in ["request_id", "elapsed_ms", "mode", "refs"] {
        entry.as_object_mut().unwrap().remove(f);
    }
    fs::write(
        d.path().join("data/workspace.json"),
        serde_json::to_vec(&json).unwrap(),
    )
    .unwrap();
    let mut w = s.load().unwrap();
    assert_eq!(w.selected().unwrap().id, a);
    assert!(w.current().include_current_canvas);
    assert_eq!(w.current().selected_layer().unwrap().scale, 1.);
    assert!(
        matches!(&w.current().history[0].status,Status::Failed(reason) if reason.contains("中断"))
    );
    assert!(!s.finish(&mut w, t, Ok(vec![image()]), 0).unwrap());
    start(&mut w);
}

#[test]
fn stale_undo_target_protects_the_users_new_version() {
    let (_d, s, mut w) = setup();
    let source = add(&s, &mut w);
    let t = w.start_tool(Tool::Enhance, "first".into()).unwrap();
    s.finish(&mut w, t, Ok(vec![image()]), 23).unwrap();
    let t = w.start_tool(Tool::Enhance, "next".into()).unwrap();
    w.current_mut().step_layer(false);
    assert!(!s.finish(&mut w, t, Ok(vec![image()]), 5).unwrap());
    assert_eq!(w.selected().unwrap().id, source);
    assert_eq!(w.assets.len(), 2);
    let t = w.start_tool(Tool::Cutout, "third".into()).unwrap();
    s.finish(&mut w, t, Ok(vec![image()]), 1).unwrap();
    assert!(w.current().selected_layer().unwrap().redo.is_empty());
}

#[test]
fn restored_collage_keeps_original_layers_on_cancel() {
    let (_d, s, mut w) = setup();
    let a = add(&s, &mut w);
    w.current_mut().include_current_canvas = false;
    w.current_mut().begin_collage().unwrap();
    add(&s, &mut w);
    w.current_mut().reorder(-1);
    let mut w = s.load().unwrap();
    assert!(w.current().layout.is_some());
    w.current_mut().cancel_collage();
    assert_eq!(w.current().layers.len(), 1);
    assert_eq!(w.selected().unwrap().id, a);
    assert!(!w.current().include_current_canvas);
}

#[test]
fn collage_lands_in_its_own_session_even_after_switch() {
    let (_d, s, mut w) = setup();
    let a = add(&s, &mut w);
    let id = w.current().selected;
    w.current_mut().begin_collage().unwrap();
    assert!(w.start_tool(Tool::Collage, "test".into()).is_err());
    let job = s.collage(w.current()).unwrap();
    w.new_session();
    assert!(s.finish_collage(&mut w, &job, image(), 721).unwrap());
    assert!(w.selected().is_none());
    w.active = 1;
    assert_eq!(w.current().selected, id);
    assert!(w.current().layout.is_none());
    assert_eq!(w.current().history[0].refs, [a]);
    assert_eq!(w.current().history[0].elapsed_ms, 721);
    w.current_mut().step_layer(false);
    assert_eq!(w.selected().unwrap().id, a);
}

#[test]
fn deleted_or_zero_sized_asset_is_never_selected_on_restart() {
    let (_d, s, mut w) = setup();
    let id = add(&s, &mut w);
    w.current_mut().add_ref(id);
    fs::remove_file(s.path(id)).unwrap();
    let mut w = s.load().unwrap();
    assert!(w.chat_draft().refs.is_empty());
    assert!(!w.current().include_current_canvas);
    add(&s, &mut w);
    w.assets[0].w = 0;
    s.save(&w).unwrap();
    assert!(s.load().unwrap().selected().is_none());
}

#[test]
fn first_chat_prompt_names_a_session_even_after_local_and_tool_edits() {
    let (_d, s, mut w) = setup();
    add(&s, &mut w);
    let t = w.start_tool(Tool::Enhance, "enhance".into()).unwrap();
    s.finish(&mut w, t, Ok(vec![image()]), 3).unwrap();
    start(&mut w);
    assert_eq!(w.current().name, "一二三四五六七八九十甲乙丙丁");
    w.new_session();
    w.current_mut().name = "自定义标题".into();
    start(&mut w);
    assert_eq!(w.current().name, "自定义标题");
}

#[test]
fn corrupt_expansion_ratio_cannot_shrink_the_frame_below_its_source() {
    let (_d, s, mut w) = setup();
    add(&s, &mut w);
    w.current_mut().draft.expansion.ratio = [0, 0];
    s.save(&w).unwrap();
    let w = s.load().unwrap();
    let a = w.selected().unwrap();
    let expansion = w.current().draft.expansion;
    assert_eq!(expansion.ratio, [16, 9]);
    let [width, height, ..] = expansion.frame(a.w, a.h);
    assert!(width >= a.w && height >= a.h);
}

#[test]
fn deleting_a_different_session_never_collects_unrelated_legacy_gallery_assets() {
    let (_d, s, mut w) = setup();
    let id = add(&s, &mut w);
    w.current_mut().layers.clear();
    w.assets[0].owner = uuid::Uuid::new_v4();
    w.new_session();
    s.delete_session(&mut w).unwrap();
    assert!(s.path(id).exists());
    assert!(w.asset(id).is_some());
}
#[test]
fn another_sessions_active_layer_cannot_be_removed_from_the_global_library() {
    let (_d, s, mut w) = setup();
    let id = add(&s, &mut w);
    w.new_session();
    assert!(s.delete_picture(&mut w, id).is_err());
    assert!(s.path(id).exists());
    assert_eq!(w.sessions[1].selected_layer().unwrap().asset, id);
}
