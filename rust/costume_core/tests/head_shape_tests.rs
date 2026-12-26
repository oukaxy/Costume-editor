use ayatsuri_format::model::{ArtMesh, Blend, Canvas, Model, Part};
use costume_core::head_shape::detect_head_shape_capabilities;
use costume_core::project::{
    AttachTarget, CostumeProject, EarShapePreset, HeadShapeAdjustments,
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

fn add_quad(model: &mut Model, id: &str, part: u32, x0: f32, y0: f32, x1: f32, y1: f32) {
    model.art_meshes.push(ArtMesh {
        id: id.into(),
        parent_part: Some(part),
        parent_deformer: None,
        visible: true,
        enabled: true,
        texture: 0,
        flags: 0,
        blend: Blend::NORMAL,
        vertex_count: 4,
        uvs: vec![0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0],
        indices: vec![0, 1, 2, 0, 2, 3],
        masks: Vec::new(),
        clip_group: None,
        clip_inherit: false,
        binding: Default::default(),
        opacities: vec![1.0],
        draw_orders: vec![500.0],
        positions: vec![x0, y0, x1, y0, x1, y1, x0, y1],
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });
}

#[test]
fn legacy_project_json_without_head_shape_deserializes_none_and_roundtrips() {
    let legacy_raw = r#"{
        "id": "p_old",
        "name": "Old",
        "baseModelDir": "/tmp/m"
    }"#;
    let legacy: CostumeProject = serde_json::from_str(legacy_raw).unwrap();
    assert!(legacy.head_shape.is_none());

    let adj = HeadShapeAdjustments {
        ear_preset: EarShapePreset::ElfPointed,
        ear_scale_x: 1.15,
        ear_scale_y: 1.25,
        ear_tip_pull: 0.65,
        ear_angle_deg: -8.0,
        brow_offset_y: 12.0,
        brow_angle_deg: 6.0,
        brow_thickness_scale: 1.2,
    };
    let json = serde_json::to_string(&adj).unwrap();
    assert!(json.contains("\"earPreset\":\"ELF_POINTED\""));
    let back: HeadShapeAdjustments = serde_json::from_str(&json).unwrap();
    assert_eq!(back, adj);

    let target_json = serde_json::to_string(&AttachTarget::BrowR).unwrap();
    assert_eq!(target_json, "\"BROW_R\"");
    let target_json_l = serde_json::to_string(&AttachTarget::BrowL).unwrap();
    assert_eq!(target_json_l, "\"BROW_L\"");
}

#[test]
fn detect_capabilities_distinguishes_separate_ears_from_baked_face_ears() {
    // Model 1: separate ear meshes + brows + hair
    let mut m_sep = Model::new();
    m_sep.canvas = Canvas {
        pixels_per_unit: 1.0,
        origin_x: 128.0,
        origin_y: 128.0,
        width: 256.0,
        height: 256.0,
    };
    let p_head = add_part(&mut m_sep, "PartHead", None);
    let p_brow = add_part(&mut m_sep, "PartEyebrow", Some(p_head));
    let p_hair_b = add_part(&mut m_sep, "PartBackHair", Some(p_head));
    add_quad(&mut m_sep, "face_base", p_head, -40.0, -50.0, 40.0, 40.0);
    add_quad(&mut m_sep, "ear_r_mesh", p_head, -60.0, -10.0, -38.0, 20.0);
    add_quad(&mut m_sep, "ear_l_mesh", p_head, 38.0, -10.0, 60.0, 20.0);
    add_quad(&mut m_sep, "earring_r", p_head, -58.0, 18.0, -48.0, 32.0);
    add_quad(&mut m_sep, "brow_r_mesh", p_brow, -28.0, -32.0, -8.0, -26.0);
    add_quad(&mut m_sep, "brow_l_mesh", p_brow, 8.0, -32.0, 28.0, -26.0);
    add_quad(&mut m_sep, "hair_back_mesh", p_hair_b, -70.0, -60.0, 70.0, 90.0);

    let caps_sep = detect_head_shape_capabilities(&m_sep);
    assert!(caps_sep.supports_ear_deform);
    assert!(caps_sep.supports_brow_offset);
    assert_eq!(caps_sep.ear_r_mesh_ids, vec!["ear_r_mesh".to_string()]);
    assert_eq!(caps_sep.ear_l_mesh_ids, vec!["ear_l_mesh".to_string()]);
    assert_eq!(caps_sep.brow_r_mesh_ids, vec!["brow_r_mesh".to_string()]);
    assert_eq!(caps_sep.brow_l_mesh_ids, vec!["brow_l_mesh".to_string()]);
    assert_eq!(caps_sep.hair_mesh_ids, vec!["hair_back_mesh".to_string()]);

    // Model 2: ears baked into PartFace (no ear mesh) -> supports_ear_deform == false
    let mut m_baked = Model::new();
    m_baked.canvas = m_sep.canvas;
    let p_face = add_part(&mut m_baked, "PartFace", None);
    add_quad(&mut m_baked, "face_and_ears", p_face, -50.0, -50.0, 50.0, 40.0);
    add_quad(&mut m_baked, "earring_acc", p_face, -52.0, 10.0, -46.0, 24.0);

    let caps_baked = detect_head_shape_capabilities(&m_baked);
    assert!(!caps_baked.supports_ear_deform);
    assert!(!caps_baked.supports_brow_offset);
    assert!(caps_baked.ear_r_mesh_ids.is_empty());
    assert!(caps_baked.ear_l_mesh_ids.is_empty());
}

use ayatsuri_core::Puppet;
use ayatsuri_format::model::{Binding, BindingAxis, Parameter};
use ayatsuri_import::{ExportVersion, to_moc3};
use costume_core::head_shape::{apply_brow_vertex_offsets, apply_ear_deformation};
use costume_core::pipeline::build_modified_model;
use costume_core::project::{CostumeItem, ItemTransform};
use std::collections::HashMap;

fn make_brow_motion_model() -> Model {
    let mut m = Model::new();
    m.canvas = Canvas {
        pixels_per_unit: 1.0,
        origin_x: 128.0,
        origin_y: 128.0,
        width: 256.0,
        height: 256.0,
    };
    m.parameters.push(Parameter {
        id: "PARAM_BROW_R_Y".into(),
        min: -1.0,
        max: 1.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    let p_head = add_part(&mut m, "PartHead", None);
    let p_brow = add_part(&mut m, "PartEyebrow", Some(p_head));
    add_quad(&mut m, "face_base", p_head, -40.0, -50.0, 40.0, 40.0);
    add_quad(&mut m, "ear_r_mesh", p_head, -60.0, -10.0, -38.0, 20.0);
    add_quad(&mut m, "ear_l_mesh", p_head, 38.0, -10.0, 60.0, 20.0);

    // Brow R moves vertically by -15 (at -1) to +15 (at +1)
    let mut pos = Vec::new();
    for dy in [-15.0f32, 0.0, 15.0] {
        pos.extend_from_slice(&[
            -28.0, -32.0 + dy, -8.0, -32.0 + dy, -8.0, -26.0 + dy, -28.0, -26.0 + dy,
        ]);
    }
    m.art_meshes.push(ArtMesh {
        id: "brow_r_mesh".into(),
        parent_part: Some(p_brow),
        parent_deformer: None,
        visible: true,
        enabled: true,
        texture: 0,
        flags: 0,
        blend: Blend::NORMAL,
        vertex_count: 4,
        uvs: vec![0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, 1.0],
        indices: vec![0, 1, 2, 0, 2, 3],
        masks: Vec::new(),
        clip_group: None,
        clip_inherit: false,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: 0,
                keys: vec![-1.0, 0.0, 1.0],
            }],
            curves: Vec::new(),
        },
        opacities: vec![1.0; 3],
        draw_orders: vec![500.0; 3],
        positions: pos,
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });
    m
}

#[test]
fn ear_deformation_pulls_outer_tip_while_keeping_inner_base_anchored() {
    let mut model = make_brow_motion_model();
    let orig_ear_r = model.art_meshes.iter().find(|m| m.id == "ear_r_mesh").unwrap().positions.clone();
    let adj = HeadShapeAdjustments {
        ear_preset: EarShapePreset::ElfPointed,
        ear_tip_pull: 0.4,
        ..Default::default()
    };
    apply_ear_deformation(&mut model, &adj);
    let def_ear_r = &model.art_meshes.iter().find(|m| m.id == "ear_r_mesh").unwrap().positions;

    // Vertex 0 is top-outer (-60, -10); Vertex 1 is inner base (-38, -10)
    let tip_disp = ((def_ear_r[0] - orig_ear_r[0]).powi(2) + (def_ear_r[1] - orig_ear_r[1]).powi(2)).sqrt();
    let base_disp = ((def_ear_r[2] - orig_ear_r[2]).powi(2) + (def_ear_r[3] - orig_ear_r[3]).powi(2)).sqrt();
    assert!(tip_disp > 10.0, "elf ear outer tip must extend significantly, got {tip_disp}");
    assert!(base_disp < 1.0, "inner ear base must stay pinned to head, got {base_disp}");
}

#[test]
fn brow_offset_persists_across_motion_parameter_and_swapped_brow_png_follows_brow_motion() {
    let mut model = make_brow_motion_model();
    let adj = HeadShapeAdjustments {
        brow_offset_y: 12.0,
        ..Default::default()
    };
    apply_brow_vertex_offsets(&mut model, &adj);

    let mut puppet = Puppet::new(model.clone());
    puppet.set_value(0, 1.0); // PARAM_BROW_R_Y = +1.0
    puppet.update();
    let brow_idx = model.art_meshes.iter().position(|m| m.id == "brow_r_mesh").unwrap();
    let y0 = puppet.mesh_geometry(brow_idx).unwrap().positions[1];
    // Original at +1 was -32 + 15 = -17; with baked +12 offset -> -5
    assert!((y0 - (-5.0)).abs() < 0.5, "brow offset must survive motion param, got y0={y0}");

    // Test swapped BrowR PNG tracks PARAM_BROW_R_Y through build_modified_model
    let base_moc = to_moc3(&make_brow_motion_model(), ExportVersion::V4_02).unwrap();
    let project = CostumeProject {
        id: "brow_swap".into(),
        name: "Brow Swap".into(),
        base_model_dir: String::new(),
        hidden_part_ids: Vec::new(),
        hidden_mesh_ids: vec!["brow_r_mesh".into()],
        custom_items: vec![CostumeItem {
            id: "new_brow_r".into(),
            name: "Alis Kiri".into(),
            source_png_path: String::new(),
            visible: true,
            transform: ItemTransform {
                center_x: -18.0,
                center_y: -29.0,
                scale_x: 0.5,
                scale_y: 0.5,
                rotation_deg: 0.0,
                pivot_x: 0.5,
                pivot_y: 0.5,
            },
            attach_target: AttachTarget::BrowR,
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
        }],
        recolor_rules: Vec::new(),
        head_shape: Some(adj),
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };
    let mut rgba_map = HashMap::new();
    rgba_map.insert("new_brow_r".into(), (32u32, 16u32, vec![255u8; 32 * 16 * 4]));
    let modified = build_modified_model(&base_moc, 1, &project, &rgba_map).unwrap();
    let custom_idx = modified.model.art_meshes.len() - 1;

    let mut mp = Puppet::new(modified.model.clone());
    mp.set_value(0, -1.0);
    mp.update();
    let cy_low = mp.mesh_geometry(custom_idx).unwrap().positions[1];
    mp.set_value(0, 1.0);
    mp.update();
    let cy_high = mp.mesh_geometry(custom_idx).unwrap().positions[1];
    assert!((cy_high - cy_low) > 20.0, "swapped brow PNG must track PARAM_BROW_R_Y motion, delta={}", cy_high - cy_low);
}

use costume_core::template::{
    compute_canonical_template_frame, compute_head_only_template_frame,
};

#[test]
fn head_only_template_frame_zooms_tightly_around_head_and_neck() {
    let mut m = Model::new();
    m.canvas = Canvas {
        pixels_per_unit: 1.0,
        origin_x: 200.0,
        origin_y: 400.0,
        width: 400.0,
        height: 800.0,
    };
    let p_head = add_part(&mut m, "PartHead", None);
    let p_hair = add_part(&mut m, "PartFrontHair", Some(p_head));
    let p_neck = add_part(&mut m, "PartNeck", None);
    let p_body = add_part(&mut m, "PartUpperBody", None);
    let p_legs = add_part(&mut m, "PartLowerBody", None);

    add_quad(&mut m, "face_mesh", p_head, -60.0, -340.0, 60.0, -200.0);
    add_quad(&mut m, "hair_mesh", p_hair, -80.0, -370.0, 80.0, -170.0);
    add_quad(&mut m, "neck_mesh", p_neck, -25.0, -200.0, 25.0, -150.0);
    add_quad(&mut m, "torso_mesh", p_body, -90.0, -150.0, 90.0, 120.0);
    add_quad(&mut m, "legs_mesh", p_legs, -80.0, 120.0, 80.0, 380.0);

    let full = compute_canonical_template_frame(&m, 512, 768);
    let head = compute_head_only_template_frame(&m, 512, 512);

    let full_h = full.frame_max_y - full.frame_min_y;
    let head_h = head.frame_max_y - head.frame_min_y;
    assert!(
        head_h < full_h * 0.55,
        "head-only frame height ({head_h}) must zoom tightly compared to full body ({full_h})"
    );
    assert!(head.frame_min_y <= -370.0 && head.frame_max_y >= -150.0);
}
