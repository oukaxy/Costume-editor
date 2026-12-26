use costume_core::project::{
    CostumeProject, RecolorMode, RecolorPresetKind, RecolorRule, ScreenSide,
};

#[test]
fn legacy_project_json_without_recolor_rules_deserializes_empty() {
    let raw = r#"{
        "id": "p1",
        "name": "Legacy",
        "baseModelDir": "/tmp/model"
    }"#;
    let project: CostumeProject = serde_json::from_str(raw).unwrap();
    assert!(project.recolor_rules.is_empty());
}

#[test]
fn recolor_rule_roundtrips_camel_case_and_preset_defaults_match_spec() {
    let hair = RecolorRule::preset_defaults(RecolorPresetKind::Hair);
    assert_eq!(hair.mode, RecolorMode::Shift);
    assert_eq!(hair.min_saturation, 0.05);
    assert_eq!(hair.min_lightness, 0.08);
    assert_eq!(hair.max_lightness, 0.94);

    let brows = RecolorRule::preset_defaults(RecolorPresetKind::Brows);
    assert_eq!(brows.mode, RecolorMode::Shift);
    assert_eq!(brows.min_saturation, 0.0);
    assert_eq!(brows.max_lightness, 0.95);

    let mut eye_l = RecolorRule::preset_defaults(RecolorPresetKind::EyeLeftScreen);
    eye_l.side_filter = Some(ScreenSide::LeftScreen);
    eye_l.linked_to_rule_id = Some("hair_1".to_string());
    assert_eq!(eye_l.min_saturation, 0.14);
    assert_eq!(eye_l.max_lightness, 0.92);

    let skin = RecolorRule::preset_defaults(RecolorPresetKind::Skin);
    assert_eq!(skin.min_saturation, 0.04);
    assert_eq!(skin.min_lightness, 0.12);
    assert_eq!(skin.max_lightness, 0.97);

    let json = serde_json::to_string(&eye_l).unwrap();
    assert!(json.contains("\"presetKind\":\"EYE_LEFT_SCREEN\""));
    assert!(json.contains("\"sideFilter\":\"LEFT_SCREEN\""));
    assert!(json.contains("\"linkedToRuleId\":\"hair_1\""));
    let back: RecolorRule = serde_json::from_str(&json).unwrap();
    assert_eq!(back, eye_l);
}

use std::collections::HashMap;

use ayatsuri_format::model::{ArtMesh, Blend, Canvas, Model, Part};
use costume_core::recolor::{
    hsl_to_rgb, recolor_cache_signature, recolor_textures_rgba, rgb_to_hsl, suggest_recolor_targets,
};

fn add_part(model: &mut Model, id: &str, parent_part: Option<u32>) -> u32 {
    let idx = model.parts.len() as u32;
    model.parts.push(Part {
        id: id.into(),
        parent_part,
        visible: true,
        enabled: true,
        binding: Default::default(),
        draw_orders: vec![500.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });
    idx
}

#[allow(clippy::too_many_arguments)]
fn add_uv_quad(
    model: &mut Model,
    id: &str,
    part: u32,
    texture: u32,
    world_rect: (f32, f32, f32, f32),
    uv_rect: (f32, f32, f32, f32),
    opacities: Vec<f32>,
) {
    let (wx0, wy0, wx1, wy1) = world_rect;
    let (u0, v0, u1, v1) = uv_rect;
    let kfs = opacities.len().max(1);
    let mut positions = Vec::with_capacity(kfs * 8);
    for _ in 0..kfs {
        positions.extend_from_slice(&[wx0, wy0, wx1, wy0, wx1, wy1, wx0, wy1]);
    }
    model.art_meshes.push(ArtMesh {
        id: id.into(),
        parent_part: Some(part),
        parent_deformer: None,
        visible: true,
        enabled: true,
        texture,
        flags: 0,
        blend: Blend::NORMAL,
        vertex_count: 4,
        uvs: vec![u0, v0, u1, v0, u1, v1, u0, v1],
        indices: vec![0, 1, 2, 0, 2, 3],
        masks: Vec::new(),
        clip_group: None,
        clip_inherit: false,
        binding: Default::default(),
        opacities,
        draw_orders: vec![500.0; kfs],
        positions,
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });
}

fn empty_project(recolor_rules: Vec<RecolorRule>) -> CostumeProject {
    CostumeProject {
        id: "proj_recolor".into(),
        name: "Recolor Test".into(),
        base_model_dir: String::new(),
        hidden_part_ids: Vec::new(),
        hidden_mesh_ids: Vec::new(),
        custom_items: Vec::new(),
        recolor_rules,
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    }
}

fn fill_rect_px(rgba: &mut [u8], w: u32, x0: u32, y0: u32, x1: u32, y1: u32, c: [u8; 4]) {
    for y in y0..=y1 {
        for x in x0..=x1 {
            let off = ((y * w + x) * 4) as usize;
            rgba[off..off + 4].copy_from_slice(&c);
        }
    }
}

fn get_px(rgba: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let off = ((y * w + x) * 4) as usize;
    [rgba[off], rgba[off + 1], rgba[off + 2], rgba[off + 3]]
}

fn hue_dist(a: f32, b: f32) -> f32 {
    let d = (a - b).abs() % 360.0;
    d.min(360.0 - d)
}

fn make_synthetic_head_model() -> Model {
    let mut model = Model::new();
    model.canvas = Canvas {
        pixels_per_unit: 1.0,
        origin_x: 128.0,
        origin_y: 128.0,
        width: 256.0,
        height: 256.0,
    };
    let p_head = add_part(&mut model, "PartHead", None);
    let p_front_hair = add_part(&mut model, "PartFrontHair", Some(p_head));
    let p_eye_r = add_part(&mut model, "PartEyeR", Some(p_head));
    let p_eye_l = add_part(&mut model, "PartEyeL", Some(p_head));
    let p_brow = add_part(&mut model, "PartEyebrow", Some(p_head));
    let p_face = add_part(&mut model, "PartFace", Some(p_head));
    let p_upper = add_part(&mut model, "PartUpperBody", None);

    // 64x64 texture layout (uv = px / 63.0):
    // hair_front: x 0..15, y 0..15
    // hair_hidden_alt: x 16..31, y 0..15 (rest opacity 0.0, alt keyform 1.0)
    // hair_ribbon: x 32..47, y 0..15 (must be excluded from hair)
    // eye_iris_r: x 0..15, y 16..31
    // eye_white_r: x 16..31, y 16..31
    // eye_iris_l: x 32..47, y 16..31
    // eye_highlight_l: x 48..63, y 16..31
    // brow_r: x 0..15, y 32..47
    // skin_face: x 16..39, y 32..55
    // outfit_shirt: overlaps x 28..39, y 32..55 (shared UV overlap test)
    let u = |px: u32| px as f32 / 63.0;
    add_uv_quad(&mut model, "hair_front", p_front_hair, 0, (-40.0, -60.0, 40.0, 0.0), (u(0), u(0), u(15), u(15)), vec![1.0]);
    add_uv_quad(&mut model, "hair_hidden_alt", p_front_hair, 0, (-40.0, -60.0, 40.0, 0.0), (u(16), u(0), u(31), u(15)), vec![0.0, 1.0]);
    add_uv_quad(&mut model, "hair_ribbon", p_front_hair, 0, (10.0, -60.0, 30.0, -40.0), (u(32), u(0), u(47), u(15)), vec![1.0]);
    add_uv_quad(&mut model, "eye_iris_r", p_eye_r, 0, (-30.0, -10.0, -10.0, 10.0), (u(0), u(16), u(15), u(31)), vec![1.0]);
    add_uv_quad(&mut model, "eye_white_r", p_eye_r, 0, (-32.0, -12.0, -8.0, 12.0), (u(16), u(16), u(31), u(31)), vec![1.0]);
    add_uv_quad(&mut model, "eye_iris_l", p_eye_l, 0, (10.0, -10.0, 30.0, 10.0), (u(32), u(16), u(47), u(31)), vec![1.0]);
    add_uv_quad(&mut model, "eye_highlight_l", p_eye_l, 0, (14.0, -8.0, 20.0, -2.0), (u(48), u(16), u(63), u(31)), vec![1.0]);
    add_uv_quad(&mut model, "brow_r", p_brow, 0, (-30.0, -24.0, -10.0, -18.0), (u(0), u(32), u(15), u(47)), vec![1.0]);
    add_uv_quad(&mut model, "skin_face", p_face, 0, (-40.0, -30.0, 40.0, 40.0), (u(16), u(32), u(39), u(55)), vec![1.0]);
    add_uv_quad(&mut model, "outfit_shirt", p_upper, 0, (-50.0, 40.0, 50.0, 110.0), (u(28), u(32), u(39), u(55)), vec![1.0]);
    model
}

#[test]
fn hsl_roundtrip_and_vivid_anime_colors_pass_lightness_gate() {
    for [r, g, b] in [
        [0u8, 102, 255],
        [255, 238, 34],
        [255, 255, 255],
        [17, 17, 17],
    ] {
        let (h, s, l) = rgb_to_hsl(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
        let (rr, gg, bb) = hsl_to_rgb(h, s, l);
        assert!((rr - r as f32 / 255.0).abs() < 0.01);
        assert!((gg - g as f32 / 255.0).abs() < 0.01);
        assert!((bb - b as f32 / 255.0).abs() < 0.01);
    }

    let model = make_synthetic_head_model();
    let w = 64u32;
    let mut rgba = vec![0u8; (w * w * 4) as usize];
    // vivid blue & yellow inside eye_iris_r (x 0..15, y 16..31)
    fill_rect_px(&mut rgba, w, 0, 16, 7, 23, [0, 102, 255, 255]);
    fill_rect_px(&mut rgba, w, 8, 16, 15, 23, [255, 238, 34, 255]);
    // white sclera, soft off-white highlight, near-black pupil
    fill_rect_px(&mut rgba, w, 0, 24, 5, 31, [255, 255, 255, 255]);
    fill_rect_px(&mut rgba, w, 6, 24, 10, 31, [242, 244, 248, 255]);
    fill_rect_px(&mut rgba, w, 11, 24, 15, 31, [5, 5, 5, 255]);

    let mut rule = RecolorRule::preset_defaults(RecolorPresetKind::EyesBoth);
    rule.target_mesh_ids = vec!["eye_iris_r".into()];
    rule.mode = RecolorMode::Colorize;
    rule.target_hue_deg = 120.0;
    rule.target_saturation = 0.8;

    let mut base = HashMap::new();
    base.insert(0usize, (w, w, rgba));
    let out = recolor_textures_rgba(&model, &empty_project(vec![rule]), &base);
    let buf = &out[&0].2;

    let px_blue = get_px(buf, w, 3, 19);
    let (h_b, _, _) = rgb_to_hsl(px_blue[0] as f32 / 255.0, px_blue[1] as f32 / 255.0, px_blue[2] as f32 / 255.0);
    assert!(hue_dist(h_b, 120.0) < 4.0, "vivid blue must recolor to green, got {px_blue:?}");

    let px_yellow = get_px(buf, w, 11, 19);
    let (h_y, _, _) = rgb_to_hsl(px_yellow[0] as f32 / 255.0, px_yellow[1] as f32 / 255.0, px_yellow[2] as f32 / 255.0);
    assert!(hue_dist(h_y, 120.0) < 4.0, "vivid yellow must recolor to green, got {px_yellow:?}");

    assert_eq!(get_px(buf, w, 2, 28), [255, 255, 255, 255]);
    assert_eq!(get_px(buf, w, 8, 28), [242, 244, 248, 255]);
    assert_eq!(get_px(buf, w, 13, 28), [5, 5, 5, 255]);
}

#[test]
fn suggest_recolor_targets_excludes_ribbons_sclera_highlights_and_respects_screen_sides() {
    let model = make_synthetic_head_model();
    let s = suggest_recolor_targets(&model);

    assert!(s.hair.mesh_ids.contains(&"hair_front".to_string()));
    assert!(s.hair.mesh_ids.contains(&"hair_hidden_alt".to_string()));
    assert!(!s.hair.mesh_ids.contains(&"hair_ribbon".to_string()));

    assert!(s.eye_left_screen.mesh_ids.contains(&"eye_iris_r".to_string()));
    assert!(!s.eye_left_screen.mesh_ids.contains(&"eye_white_r".to_string()));
    assert!(s.eye_right_screen.mesh_ids.contains(&"eye_iris_l".to_string()));
    assert!(!s.eye_right_screen.mesh_ids.contains(&"eye_highlight_l".to_string()));

    assert!(s.brows.mesh_ids.contains(&"brow_r".to_string()));
    assert!(s.skin.mesh_ids.contains(&"skin_face".to_string()));
    assert!(!s.skin.mesh_ids.contains(&"outfit_shirt".to_string()));
}

#[test]
fn non_rest_pose_mesh_is_recolored_and_hidden_outfit_does_not_block_skin() {
    let model = make_synthetic_head_model();
    let w = 64u32;
    let mut rgba = vec![0u8; (w * w * 4) as usize];
    // hair_hidden_alt (x 16..31, y 0..15): blue
    fill_rect_px(&mut rgba, w, 16, 0, 31, 15, [80, 140, 240, 255]);
    // skin_face (x 16..39, y 32..55), with outfit_shirt overlapping x 28..39
    fill_rect_px(&mut rgba, w, 16, 32, 39, 55, [245, 205, 180, 255]);

    let mut hair_rule = RecolorRule::preset_defaults(RecolorPresetKind::Hair);
    hair_rule.target_mesh_ids = vec!["hair_hidden_alt".into()];
    hair_rule.mode = RecolorMode::Colorize;
    hair_rule.target_hue_deg = 0.0;
    hair_rule.target_saturation = 0.75;

    let mut skin_rule = RecolorRule::preset_defaults(RecolorPresetKind::Skin);
    skin_rule.target_mesh_ids = vec!["skin_face".into()];
    skin_rule.mode = RecolorMode::Colorize;
    skin_rule.target_hue_deg = 180.0;
    skin_rule.target_saturation = 0.5;
    skin_rule.protect_shared_uv = true;

    let mut base = HashMap::new();
    base.insert(0usize, (w, w, rgba));

    // Outfit visible -> overlapping pixels protected
    let proj_visible = empty_project(vec![hair_rule.clone(), skin_rule.clone()]);
    let out_v = recolor_textures_rgba(&model, &proj_visible, &base);
    let buf_v = &out_v[&0].2;

    let alt_px = get_px(buf_v, w, 22, 8);
    let (h_alt, _, _) = rgb_to_hsl(alt_px[0] as f32 / 255.0, alt_px[1] as f32 / 255.0, alt_px[2] as f32 / 255.0);
    assert!(hue_dist(h_alt, 0.0) < 4.0, "non-rest-pose hair must be recolored, got {alt_px:?}");
    assert_eq!(get_px(buf_v, w, 34, 42), [245, 205, 180, 255], "visible outfit must protect shared UV");

    // Outfit hidden -> overlapping pixels become recolorable
    let mut proj_hidden = empty_project(vec![hair_rule, skin_rule]);
    proj_hidden.hidden_mesh_ids = vec!["outfit_shirt".into()];
    let out_h = recolor_textures_rgba(&model, &proj_hidden, &base);
    let buf_h = &out_h[&0].2;
    let ov_px = get_px(buf_h, w, 34, 42);
    let (h_ov, _, _) = rgb_to_hsl(ov_px[0] as f32 / 255.0, ov_px[1] as f32 / 255.0, ov_px[2] as f32 / 255.0);
    assert!(hue_dist(h_ov, 180.0) < 4.0, "hidden outfit must not block skin UV, got {ov_px:?}");
}

#[test]
fn last_rule_wins_without_double_shift_and_edge_expand_respects_protected_pixels() {
    let mut model = Model::new();
    model.canvas = Canvas {
        pixels_per_unit: 1.0,
        origin_x: 64.0,
        origin_y: 64.0,
        width: 128.0,
        height: 128.0,
    };
    let p_hair = add_part(&mut model, "PartHair", None);
    let p_acc = add_part(&mut model, "PartAcc", None);
    let u = |px: u32| px as f32 / 63.0;
    // hair_main: x 10..20, y 10..20; custom_sub: x 14..20, y 10..20; protected_adj: x 21..25, y 10..20
    add_uv_quad(&mut model, "hair_main", p_hair, 0, (-20.0, -20.0, 20.0, 20.0), (u(10), u(10), u(20), u(20)), vec![1.0]);
    add_uv_quad(&mut model, "custom_sub", p_hair, 0, (0.0, -20.0, 20.0, 20.0), (u(14), u(10), u(20), u(20)), vec![1.0]);
    add_uv_quad(&mut model, "protected_adj", p_acc, 0, (30.0, -20.0, 50.0, 20.0), (u(21), u(10), u(25), u(20)), vec![1.0]);

    let w = 64u32;
    let mut rgba = vec![0u8; (w * w * 4) as usize];
    // Include 2px empty-owner border at x 8..9 (alpha 255) for dilation check
    fill_rect_px(&mut rgba, w, 8, 10, 25, 20, [60, 120, 240, 255]);

    let mut r_hair = RecolorRule::preset_defaults(RecolorPresetKind::Hair);
    r_hair.target_mesh_ids = vec!["hair_main".into()];
    r_hair.mode = RecolorMode::Shift;
    r_hair.hue_shift_deg = 90.0;
    r_hair.edge_expand_px = 2;

    let mut r_custom = RecolorRule::preset_defaults(RecolorPresetKind::Custom);
    r_custom.target_mesh_ids = vec!["custom_sub".into()];
    r_custom.mode = RecolorMode::Colorize;
    r_custom.target_hue_deg = 12.0;
    r_custom.target_saturation = 0.8;
    r_custom.edge_expand_px = 0;

    let mut base = HashMap::new();
    base.insert(0usize, (w, w, rgba));
    let out = recolor_textures_rgba(&model, &empty_project(vec![r_hair, r_custom]), &base);
    let buf = &out[&0].2;

    let ov = get_px(buf, w, 17, 15);
    let (h_ov, _, _) = rgb_to_hsl(ov[0] as f32 / 255.0, ov[1] as f32 / 255.0, ov[2] as f32 / 255.0);
    assert!(hue_dist(h_ov, 12.0) < 4.0, "last rule must win cleanly without double shift, got h={h_ov}");

    let expanded = get_px(buf, w, 9, 15);
    assert_ne!(expanded, [60, 120, 240, 255], "edge_expand_px=2 must paint adjacent unowned pixel");

    let prot = get_px(buf, w, 21, 15);
    assert_eq!(prot, [60, 120, 240, 255], "edge_expand must never overwrite OWNER_PROTECTED pixel");
}

#[test]
fn linked_brows_follow_hair_in_colorize_and_shift_modes_and_ignore_cycles() {
    let model = make_synthetic_head_model();
    let w = 64u32;
    let mut rgba = vec![0u8; (w * w * 4) as usize];
    // hair_front blue (~216 deg)
    fill_rect_px(&mut rgba, w, 0, 0, 15, 15, [40, 115, 225, 255]);
    // brow_r dark neutral gray + pure black lineart pixel
    fill_rect_px(&mut rgba, w, 0, 32, 10, 47, [85, 85, 85, 255]);
    fill_rect_px(&mut rgba, w, 11, 32, 15, 47, [5, 5, 5, 255]);

    let mut base = HashMap::new();
    base.insert(0usize, (w, w, rgba));

    // Case 1: COLORIZE parent + lightness_shift protection on pure black brow lineart
    let mut hair_c = RecolorRule::preset_defaults(RecolorPresetKind::Hair);
    hair_c.target_mesh_ids = vec!["hair_front".into()];
    hair_c.mode = RecolorMode::Colorize;
    hair_c.target_hue_deg = 30.0;
    hair_c.target_saturation = 0.7;

    let mut brow_c = RecolorRule::preset_defaults(RecolorPresetKind::Brows);
    brow_c.target_mesh_ids = vec!["brow_r".into()];
    brow_c.linked_to_rule_id = Some("hair".into());
    brow_c.lightness_shift = 0.25;

    let out_c = recolor_textures_rgba(&model, &empty_project(vec![hair_c, brow_c]), &base);
    let bpx = get_px(&out_c[&0].2, w, 5, 40);
    let (h_b, _, _) = rgb_to_hsl(bpx[0] as f32 / 255.0, bpx[1] as f32 / 255.0, bpx[2] as f32 / 255.0);
    assert!(hue_dist(h_b, 30.0) < 5.0, "linked brow must follow colorize hair hue 30, got {h_b}");
    let line_px = get_px(&out_c[&0].2, w, 13, 40);
    assert!(line_px[0] < 30 && line_px[1] < 30 && line_px[2] < 30, "pure black brow lineart must stay dark, got {line_px:?}");

    // Case 2: SHIFT parent (216 + 120 = 336 deg)
    let mut hair_s = RecolorRule::preset_defaults(RecolorPresetKind::Hair);
    hair_s.target_mesh_ids = vec!["hair_front".into()];
    hair_s.mode = RecolorMode::Shift;
    hair_s.hue_shift_deg = 120.0;

    let mut brow_s = RecolorRule::preset_defaults(RecolorPresetKind::Brows);
    brow_s.target_mesh_ids = vec!["brow_r".into()];
    brow_s.linked_to_rule_id = Some("hair".into());

    let out_s = recolor_textures_rgba(&model, &empty_project(vec![hair_s, brow_s]), &base);
    let bpx_s = get_px(&out_s[&0].2, w, 5, 40);
    let (h_bs, _, _) = rgb_to_hsl(bpx_s[0] as f32 / 255.0, bpx_s[1] as f32 / 255.0, bpx_s[2] as f32 / 255.0);
    assert!(hue_dist(h_bs, 336.0) < 8.0, "linked brow must follow shifted dominant hair hue ~336, got {h_bs}");

    // Case 3: cycle & dangling link must not panic or hang
    let mut cyc_a = RecolorRule::preset_defaults(RecolorPresetKind::Custom);
    cyc_a.id = "a".into();
    cyc_a.target_mesh_ids = vec!["hair_front".into()];
    cyc_a.linked_to_rule_id = Some("b".into());
    let mut cyc_b = RecolorRule::preset_defaults(RecolorPresetKind::Custom);
    cyc_b.id = "b".into();
    cyc_b.target_mesh_ids = vec!["brow_r".into()];
    cyc_b.linked_to_rule_id = Some("a".into());
    let mut dangling = RecolorRule::preset_defaults(RecolorPresetKind::Skin);
    dangling.linked_to_rule_id = Some("missing".into());
    let _ = recolor_textures_rgba(&model, &empty_project(vec![cyc_a, cyc_b, dangling]), &base);
}

#[test]
fn heterochromia_geometric_split_splits_single_combined_eye_mesh() {
    let mut model = Model::new();
    model.canvas = Canvas {
        pixels_per_unit: 1.0,
        origin_x: 128.0,
        origin_y: 128.0,
        width: 256.0,
        height: 256.0,
    };
    let p_head = add_part(&mut model, "PartHead", None);
    let u = |px: u32| px as f32 / 63.0;
    // Single combined iris mesh spanning x = -100..+100 across head_cx=0
    add_uv_quad(&mut model, "eye_iris_combined", p_head, 0, (-100.0, -10.0, 100.0, 10.0), (u(0), u(0), u(63), u(20)), vec![1.0]);

    let s = suggest_recolor_targets(&model);
    assert_eq!(s.eye_left_screen.mesh_ids, vec!["eye_iris_combined".to_string()]);
    assert_eq!(s.eye_left_screen.side_filter, Some(ScreenSide::LeftScreen));
    assert_eq!(s.eye_right_screen.mesh_ids, vec!["eye_iris_combined".to_string()]);
    assert_eq!(s.eye_right_screen.side_filter, Some(ScreenSide::RightScreen));

    let w = 64u32;
    let mut rgba = vec![0u8; (w * w * 4) as usize];
    fill_rect_px(&mut rgba, w, 0, 0, 63, 20, [50, 120, 230, 255]);

    let mut left_rule = RecolorRule::preset_defaults(RecolorPresetKind::EyeLeftScreen);
    left_rule.target_mesh_ids = s.eye_left_screen.mesh_ids;
    left_rule.side_filter = s.eye_left_screen.side_filter;
    left_rule.mode = RecolorMode::Colorize;
    left_rule.target_hue_deg = 0.0;
    left_rule.target_saturation = 0.8;

    let mut base = HashMap::new();
    base.insert(0usize, (w, w, rgba));
    let out = recolor_textures_rgba(&model, &empty_project(vec![left_rule]), &base);
    let buf = &out[&0].2;

    let left_px = get_px(buf, w, 10, 10);
    let (h_l, _, _) = rgb_to_hsl(left_px[0] as f32 / 255.0, left_px[1] as f32 / 255.0, left_px[2] as f32 / 255.0);
    assert!(hue_dist(h_l, 0.0) < 4.0, "left screen side must turn red, got {left_px:?}");
    assert_eq!(get_px(buf, w, 54, 10), [50, 120, 230, 255], "right screen side must stay blue");
}

#[test]
fn recolor_cache_signature_ignores_custom_items_and_changes_on_hidden_or_rules() {
    let mut p = empty_project(vec![RecolorRule::preset_defaults(RecolorPresetKind::Hair)]);
    let sig_base = recolor_cache_signature(&p, Some(1024));

    p.custom_items.push(costume_core::project::CostumeItem {
        id: "shirt".into(),
        name: "Shirt".into(),
        source_png_path: String::new(),
        visible: true,
        transform: Default::default(),
        attach_target: costume_core::project::AttachTarget::Body,
        target_deformer_id: None,
        mesh_preset: Default::default(),
        draw_order_anchor: Default::default(),
        opacity: 1.0,
        blend_mode: Default::default(),
        mirror_x: false,
        follow_visibility_id: None,
        invert_follow_visibility: false,
        hide_on_motion_param_ids: Vec::new(),
        hide_on_motion_threshold: 0.18,
        physics_sway: Default::default(),
    });
    assert_eq!(recolor_cache_signature(&p, Some(1024)), sig_base);

    let mut p_hidden = p.clone();
    p_hidden.hidden_mesh_ids.push("outfit_shirt".into());
    assert_ne!(recolor_cache_signature(&p_hidden, Some(1024)), sig_base);

    let mut p_rule = p.clone();
    p_rule.recolor_rules[0].hue_shift_deg = 45.0;
    assert_ne!(recolor_cache_signature(&p_rule, Some(1024)), sig_base);

    assert_ne!(recolor_cache_signature(&p, None), sig_base);
}

use ayatsuri_import::{ExportVersion, to_moc3};
use costume_core::atlas::encode_rgba_to_png;
use costume_core::pipeline::export_costume_zip;
use costume_core::session::PreviewSession;
use std::io::Read;
use zip::ZipArchive;

fn write_temp_two_tex_model(dir: &std::path::Path) -> (Vec<u8>, Vec<u8>) {
    let mut model = Model::new();
    model.canvas = Canvas {
        pixels_per_unit: 1.0,
        origin_x: 64.0,
        origin_y: 64.0,
        width: 128.0,
        height: 128.0,
    };
    let p_hair = add_part(&mut model, "PartFrontHair", None);
    let p_body = add_part(&mut model, "PartUpperBody", None);
    let u = |px: u32| px as f32 / 127.0;
    add_uv_quad(
        &mut model,
        "hair_bangs",
        p_hair,
        0,
        (-40.0, -50.0, 40.0, 10.0),
        (u(10), u(10), u(110), u(110)),
        vec![1.0],
    );
    add_uv_quad(
        &mut model,
        "body_shirt",
        p_body,
        1,
        (-40.0, 10.0, 40.0, 60.0),
        (u(10), u(10), u(110), u(110)),
        vec![1.0],
    );
    let moc_bytes = to_moc3(&model, ExportVersion::V4_02).unwrap();

    let w = 128u32;
    let mut tex0 = vec![0u8; (w * w * 4) as usize];
    fill_rect_px(&mut tex0, w, 10, 10, 110, 110, [40, 120, 240, 255]);
    let tex0_png = encode_rgba_to_png(w, w, &tex0).unwrap();

    let mut tex1 = vec![0u8; (w * w * 4) as usize];
    fill_rect_px(&mut tex1, w, 10, 10, 110, 110, [220, 60, 60, 255]);
    let tex1_png = encode_rgba_to_png(w, w, &tex1).unwrap();

    std::fs::create_dir_all(dir.join("textures")).unwrap();
    std::fs::write(dir.join("Character.moc3"), &moc_bytes).unwrap();
    std::fs::write(dir.join("textures/texture_00.png"), &tex0_png).unwrap();
    std::fs::write(dir.join("textures/texture_01.png"), &tex1_png).unwrap();
    std::fs::write(
        dir.join("Character.model3.json"),
        r#"{
            "Version": 3,
            "FileReferences": {
                "Moc": "Character.moc3",
                "Textures": ["textures/texture_00.png", "textures/texture_01.png"]
            }
        }"#,
    )
    .unwrap();
    (tex0_png, tex1_png)
}

fn read_zip_entry(zip_path: &std::path::Path, name: &str) -> Vec<u8> {
    let f = std::fs::File::open(zip_path).unwrap();
    let mut archive = ZipArchive::new(f).unwrap();
    let mut entry = archive.by_name(name).unwrap();
    let mut out = Vec::new();
    entry.read_to_end(&mut out).unwrap();
    out
}

#[test]
fn export_costume_zip_recolors_targeted_slot_and_copies_untouched_slot_verbatim() {
    let tmp = tempfile::tempdir().unwrap();
    let model_dir = tmp.path().join("model");
    let (orig_t0, orig_t1) = write_temp_two_tex_model(&model_dir);

    // Without rules: both textures copied verbatim
    let out_none = tmp.path().join("none.zip");
    export_costume_zip(&model_dir, &empty_project(vec![]), &out_none).unwrap();
    assert_eq!(read_zip_entry(&out_none, "textures/texture_00.png"), orig_t0);
    assert_eq!(read_zip_entry(&out_none, "textures/texture_01.png"), orig_t1);

    // With hair rule (slot 0 only): slot 0 changed, slot 1 byte-identical
    let mut hair = RecolorRule::preset_defaults(RecolorPresetKind::Hair);
    hair.target_mesh_ids = vec!["hair_bangs".into()];
    hair.mode = RecolorMode::Colorize;
    hair.target_hue_deg = 120.0;
    hair.target_saturation = 0.8;

    let out_recolored = tmp.path().join("recolored.zip");
    export_costume_zip(&model_dir, &empty_project(vec![hair]), &out_recolored).unwrap();
    let z0 = read_zip_entry(&out_recolored, "textures/texture_00.png");
    let z1 = read_zip_entry(&out_recolored, "textures/texture_01.png");
    assert_ne!(z0, orig_t0, "targeted texture_00 must be recolored");
    assert_eq!(z1, orig_t1, "untouched texture_01 must remain byte-identical");

    let decoded = image::load_from_memory(&z0).unwrap().to_rgba8();
    let px = decoded.get_pixel(60, 60).0;
    let (h, _, _) = rgb_to_hsl(px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0);
    assert!(hue_dist(h, 120.0) < 4.0, "exported hair must be green, got {px:?}");
}

#[test]
fn session_lazy_recolor_proxy_and_reference_template_reflect_active_color() {
    let tmp = tempfile::tempdir().unwrap();
    let model_dir = tmp.path().join("model");
    write_temp_two_tex_model(&model_dir);

    let mut session = PreviewSession::open(&model_dir).unwrap();
    assert_eq!(session.base_texture_count(), 2);
    assert!(session.recolored_base_rgba(0).is_none());

    let mut hair = RecolorRule::preset_defaults(RecolorPresetKind::Hair);
    hair.target_mesh_ids = vec!["hair_bangs".into()];
    hair.mode = RecolorMode::Colorize;
    hair.target_hue_deg = 120.0;
    hair.target_saturation = 0.8;
    let proj = empty_project(vec![hair]);

    // Proxy preview cap
    session.apply_project_with_preview_cap(&proj, Some(64)).unwrap();
    let (pw, ph, _) = session.recolored_base_rgba(0).expect("slot 0 proxy must exist");
    assert!(*pw <= 64 && *ph <= 64);
    assert!(session.recolored_base_rgba(1).is_none());

    // Reference template must reflect full-res recolor even right after proxy drag
    let rendered = session
        .render_reference_template(&[], &[], 256, 256, 64, 64, false, false)
        .unwrap();
    let guide_img = image::load_from_memory(&rendered.guide_png_bytes).unwrap().to_rgba8();
    let found_green = guide_img.pixels().any(|p| {
        if p.0[3] < 200 {
            return false;
        }
        let (h, s, _) = rgb_to_hsl(p.0[0] as f32 / 255.0, p.0[1] as f32 / 255.0, p.0[2] as f32 / 255.0);
        s > 0.3 && hue_dist(h, 120.0) < 12.0
    });
    assert!(found_green, "reference guide must render recolored green hair");

    // Full-res commit
    session.apply_project_with_preview_cap(&proj, None).unwrap();
    let (fw, fh, _) = session.recolored_base_rgba(0).expect("slot 0 full-res must exist");
    assert_eq!((*fw, *fh), (128, 128));

    // Clearing rules reverts to None
    session.apply_project_with_preview_cap(&empty_project(vec![]), None).unwrap();
    assert!(session.recolored_base_rgba(0).is_none());
}

#[test]
fn review_dominant_hsl_uses_all_pixels_not_first_4096_rows() {
    let mut model = Model::new();
    model.canvas = Canvas {
        pixels_per_unit: 1.0,
        origin_x: 64.0,
        origin_y: 64.0,
        width: 128.0,
        height: 128.0,
    };
    let p_hair = add_part(&mut model, "PartFrontHair", None);
    let p_brow = add_part(&mut model, "PartEyebrow", None);
    let u = |px: u32| px as f32 / 127.0;
    add_uv_quad(
        &mut model,
        "hair_big",
        p_hair,
        0,
        (-40.0, -40.0, 40.0, 0.0),
        (u(0), u(0), u(127), u(100)),
        vec![1.0],
    );
    add_uv_quad(
        &mut model,
        "brow_follow",
        p_brow,
        0,
        (-20.0, -10.0, 20.0, 0.0),
        (u(0), u(105), u(40), u(125)),
        vec![1.0],
    );

    let w = 128u32;
    let mut rgba = vec![0u8; (w * w * 4) as usize];
    // Top 40 rows (5120 px) are a red highlight strip (~0 deg); remaining 61 rows (7808 px) are blue (~216 deg).
    fill_rect_px(&mut rgba, w, 0, 0, 127, 39, [235, 50, 50, 255]);
    fill_rect_px(&mut rgba, w, 0, 40, 127, 100, [40, 120, 235, 255]);
    fill_rect_px(&mut rgba, w, 0, 105, 40, 125, [90, 90, 90, 255]);

    let mut hair = RecolorRule::preset_defaults(RecolorPresetKind::Hair);
    hair.target_mesh_ids = vec!["hair_big".into()];
    hair.mode = RecolorMode::Shift;
    hair.hue_shift_deg = 0.01; // tiny non-zero shift so all hair pixels register as changed

    let mut brow = RecolorRule::preset_defaults(RecolorPresetKind::Brows);
    brow.target_mesh_ids = vec!["brow_follow".into()];
    brow.linked_to_rule_id = Some("hair".into());

    let mut base = HashMap::new();
    base.insert(0usize, (w, w, rgba));
    let out = recolor_textures_rgba(&model, &empty_project(vec![hair, brow]), &base);
    let bpx = get_px(&out[&0].2, w, 20, 115);
    let (h_b, _, _) = rgb_to_hsl(bpx[0] as f32 / 255.0, bpx[1] as f32 / 255.0, bpx[2] as f32 / 255.0);
    // Circular mean of 5120 red px (0 deg) + 7808 blue px (216 deg) is ~255 deg (not 0 deg from top-4096 truncation).
    assert!(
        hue_dist(h_b, 255.0) < 8.0 && hue_dist(h_b, 216.0) < hue_dist(h_b, 0.0),
        "dominant hair hue must reflect all 12928 px (~255 deg), not top-row red strip (0 deg); got {h_b}"
    );
}

#[test]
fn review_auto_suggest_avoids_substring_false_positives_and_skewed_head_center() {
    let mut model = Model::new();
    model.canvas = Canvas {
        pixels_per_unit: 1.0,
        origin_x: 128.0,
        origin_y: 128.0,
        width: 256.0,
        height: 256.0,
    };
    let p_head = add_part(&mut model, "PartHead", None);
    let p_hair = add_part(&mut model, "PartHair", Some(p_head));
    let p_eye_layer = add_part(&mut model, "PartEyeLayer", Some(p_head));
    let p_body = add_part(&mut model, "PartUpperBody", None);
    let u = |px: u32| px as f32 / 63.0;

    // Centered face (-20..20), asymmetric side hair ponytail (+40..+200) must not skew head_cx
    add_uv_quad(&mut model, "face_skin", p_head, 0, (-20.0, -20.0, 20.0, 20.0), (u(0), u(0), u(10), u(10)), vec![1.0]);
    add_uv_quad(&mut model, "pink_hair_main", p_hair, 0, (40.0, -20.0, 200.0, 20.0), (u(12), u(0), u(22), u(10)), vec![1.0]);
    // Eye mesh inside PartEyeLayer (contains substring "eyel"!) spanning x = -30..+30
    add_uv_quad(&mut model, "eye_iris_pair", p_eye_layer, 0, (-30.0, -5.0, 30.0, 5.0), (u(24), u(0), u(34), u(10)), vec![1.0]);
    // Garments / accessories that must be excluded from skin
    for (i, bad_id) in ["leg_boot_l", "sock_stocking", "skirt_apron", "neck_choker", "head_ear_acc"].iter().enumerate() {
        let x0 = (i as u32 * 5) % 50;
        add_uv_quad(&mut model, bad_id, p_body, 0, (-10.0, 30.0, 10.0, 50.0), (u(x0), u(20), u(x0 + 4), u(24)), vec![1.0]);
    }

    let s = suggest_recolor_targets(&model);
    assert!(s.hair.mesh_ids.contains(&"pink_hair_main".to_string()), "pink_hair_main must NOT be excluded by 'pin'");
    assert_eq!(s.eye_left_screen.side_filter, Some(ScreenSide::LeftScreen), "PartEyeLayer must NOT match 'eyel'");
    assert_eq!(s.eye_right_screen.side_filter, Some(ScreenSide::RightScreen), "PartEyeLayer must split geometrically");
    for bad in ["leg_boot_l", "sock_stocking", "skirt_apron", "neck_choker", "head_ear_acc"] {
        assert!(!s.skin.mesh_ids.contains(&bad.to_string()), "{bad} must be excluded from skin");
    }
}

#[test]
fn review_unchanged_slot_stays_verbatim_on_export_and_session_exposes_dominant_hsl() {
    let tmp = tempfile::tempdir().unwrap();
    let model_dir = tmp.path().join("model");
    let (orig_t0, orig_t1) = write_temp_two_tex_model(&model_dir);

    // No-op rule (hue_shift_deg = 0, sat = 1, light = 0) must keep texture_00 verbatim on export
    let mut noop = RecolorRule::preset_defaults(RecolorPresetKind::Hair);
    noop.target_mesh_ids = vec!["hair_bangs".into()];
    let out_noop = tmp.path().join("noop.zip");
    export_costume_zip(&model_dir, &empty_project(vec![noop]), &out_noop).unwrap();
    assert_eq!(read_zip_entry(&out_noop, "textures/texture_00.png"), orig_t0, "0-pixel-change recolor must copy texture_00 verbatim");
    assert_eq!(read_zip_entry(&out_noop, "textures/texture_01.png"), orig_t1);

    // Session exposes dominant HSL of shifted hair rule for clean unlink color preservation
    let mut session = PreviewSession::open(&model_dir).unwrap();
    let mut shifted = RecolorRule::preset_defaults(RecolorPresetKind::Hair);
    shifted.target_mesh_ids = vec!["hair_bangs".into()];
    shifted.mode = RecolorMode::Shift;
    shifted.hue_shift_deg = 120.0;
    let proj = empty_project(vec![shifted]);
    session.apply_project_with_preview_cap(&proj, Some(64)).unwrap();
    let dom = session.last_rule_dominant_hsl("hair").expect("dominant HSL must be recorded");
    assert!(hue_dist(dom.0, 336.0) < 10.0, "shifted hair dominant hue must be ~336, got {dom:?}");
    assert!(dom.1 > 0.3);
}

#[test]
fn skin_suggest_includes_part_head_and_ears_without_nested_eyes_or_gear() {
    let mut model = Model::new();
    let p_head = add_part(&mut model, "PartHead", None);
    let p_eye_under_head = add_part(&mut model, "PartEyeR", Some(p_head));
    let p_ear_r = add_part(&mut model, "PartEarR", None);
    let p_headgear = add_part(&mut model, "PartHeadgear", None);
    let p_cheek = add_part(&mut model, "PartCheek", None);
    let p_hair = add_part(&mut model, "PartFrontHair", Some(p_head));

    // Konofan-style numeric mesh IDs inside PartHead & PartEarR
    add_uv_quad(&mut model, "ArtMesh152", p_head, 0, (-20.0, -20.0, 20.0, 20.0), (0.0, 0.0, 0.2, 0.2), vec![1.0]);
    add_uv_quad(&mut model, "ear_r_mesh", p_ear_r, 0, (-30.0, -5.0, -20.0, 10.0), (0.2, 0.0, 0.3, 0.2), vec![1.0]);
    add_uv_quad(&mut model, "ArtMeshEye", p_eye_under_head, 0, (-10.0, -5.0, -2.0, 5.0), (0.3, 0.0, 0.4, 0.1), vec![1.0]);
    add_uv_quad(&mut model, "ArtMeshGear", p_headgear, 0, (-20.0, -30.0, 20.0, -20.0), (0.4, 0.0, 0.5, 0.1), vec![1.0]);
    add_uv_quad(&mut model, "ArtMeshCheek", p_cheek, 0, (-15.0, 0.0, 15.0, 8.0), (0.5, 0.0, 0.6, 0.1), vec![1.0]);
    add_uv_quad(&mut model, "ArtMeshHair", p_hair, 0, (-25.0, -30.0, 25.0, 0.0), (0.6, 0.0, 0.7, 0.2), vec![1.0]);
    add_uv_quad(&mut model, "earring_r", p_head, 0, (-32.0, 10.0, -26.0, 18.0), (0.7, 0.0, 0.8, 0.1), vec![1.0]);
    add_uv_quad(&mut model, "head_ear_acc", p_head, 0, (-32.0, -10.0, -26.0, 0.0), (0.8, 0.0, 0.9, 0.1), vec![1.0]);

    let s = suggest_recolor_targets(&model);
    assert!(s.skin.mesh_ids.contains(&"ArtMesh152".to_string()), "PartHead face mesh must be included in skin");
    assert!(s.skin.mesh_ids.contains(&"ear_r_mesh".to_string()), "separate ear mesh must be included in skin");
    for excluded in ["ArtMeshEye", "ArtMeshGear", "ArtMeshCheek", "ArtMeshHair", "earring_r", "head_ear_acc"] {
        assert!(!s.skin.mesh_ids.contains(&excluded.to_string()), "{excluded} must be excluded from skin");
    }

    // Real Konofan Rem check when local asset exists
    let rem_moc = std::path::Path::new(
        "/data/user/0/com.agy/files/Rem-assistant/android/app/src/main/assets/live2d/characters/rem_swimsuit/Character.moc3",
    );
    if rem_moc.exists() {
        let bytes = std::fs::read(rem_moc).unwrap();
        let rem = ayatsuri_import::from_moc3(&bytes).unwrap();
        let rs = suggest_recolor_targets(&rem);
        for face_id in ["ArtMesh152", "ArtMesh28", "ArtMesh23", "ArtMesh18"] {
            assert!(
                rs.skin.mesh_ids.contains(&face_id.to_string()),
                "rem_swimsuit {face_id} (face/ears/forehead) must be included in skin"
            );
        }
        assert!(rs.skin.mesh_ids.iter().all(|id| !rs.eyes_both.mesh_ids.contains(id)));
        assert!(rs.skin.mesh_ids.iter().all(|id| !rs.hair.mesh_ids.contains(id)));
        assert!(rs.skin.mesh_ids.iter().all(|id| !rs.brows.mesh_ids.contains(id)));
    }
}

#[test]
fn eyes_suggest_excludes_part_eyebrow_and_eyelash_even_with_numeric_mesh_ids() {
    let mut model = Model::new();
    let p_head = add_part(&mut model, "PartHead", None);
    let p_eye_r = add_part(&mut model, "PartEyeR", Some(p_head));
    let p_eye_l = add_part(&mut model, "PartEyeL", Some(p_head));
    let p_brow = add_part(&mut model, "PartEyebrow", Some(p_head));
    let p_lash = add_part(&mut model, "PartEyelash", Some(p_head));

    add_uv_quad(&mut model, "ArtMesh41", p_eye_r, 0, (-20.0, -5.0, -8.0, 5.0), (0.0, 0.0, 0.1, 0.1), vec![1.0]);
    add_uv_quad(&mut model, "ArtMesh76", p_eye_l, 0, (8.0, -5.0, 20.0, 5.0), (0.1, 0.0, 0.2, 0.1), vec![1.0]);
    add_uv_quad(&mut model, "ArtMesh68", p_brow, 0, (-22.0, -14.0, -6.0, -10.0), (0.2, 0.0, 0.3, 0.1), vec![1.0]);
    add_uv_quad(&mut model, "ArtMesh99", p_lash, 0, (-22.0, -8.0, -6.0, -5.0), (0.3, 0.0, 0.4, 0.1), vec![1.0]);

    let s = suggest_recolor_targets(&model);
    assert!(s.eyes_both.mesh_ids.contains(&"ArtMesh41".to_string()));
    assert!(s.eyes_both.mesh_ids.contains(&"ArtMesh76".to_string()));
    assert!(!s.eyes_both.mesh_ids.contains(&"ArtMesh68".to_string()), "PartEyebrow mesh must NOT match eyes");
    assert!(!s.eyes_both.mesh_ids.contains(&"ArtMesh99".to_string()), "PartEyelash mesh must NOT match eyes");
    assert!(s.brows.mesh_ids.contains(&"ArtMesh68".to_string()));

    let rem_moc = std::path::Path::new(
        "/data/user/0/com.agy/files/Rem-assistant/android/app/src/main/assets/live2d/characters/rem_swimsuit/Character.moc3",
    );
    if rem_moc.exists() {
        let bytes = std::fs::read(rem_moc).unwrap();
        let rem = ayatsuri_import::from_moc3(&bytes).unwrap();
        let rs = suggest_recolor_targets(&rem);
        assert!(
            rs.eyes_both.mesh_ids.iter().all(|id| !rs.brows.mesh_ids.contains(id)),
            "rem_swimsuit eyes_both must not include any PartEyebrow meshes"
        );
        assert_eq!(rs.eyes_both.mesh_ids.len(), 42);
    }
}
