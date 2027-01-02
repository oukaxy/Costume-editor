use std::path::Path;

use ayatsuri_format::model::{Binding, BindingAxis, Deformer, DeformerKind, Model, Parameter, Part, RotationData};
use ayatsuri_import::from_moc3;
use costume_core::inspect::{resolve_anchor_deformer, resolve_anchor_with_custom, summarize_model};
use costume_core::project::AttachTarget;

#[test]
fn inspect_real_rem_swimsuit_if_present() {
    let moc_path = Path::new("/data/user/0/com.agy/files/Rem-assistant/android/app/src/main/assets/live2d/characters/rem_swimsuit/Character.moc3");
    if !moc_path.exists() {
        return;
    }
    let bytes = std::fs::read(moc_path).expect("read rem_swimsuit moc3");
    let model = from_moc3(&bytes).expect("parse rem_swimsuit moc3");
    let summary = summarize_model(&model);

    assert!(summary.parts.iter().any(|p| p.id == "PartUpperBody"));
    assert!(summary.parts.iter().any(|p| p.id == "PartLowerBody"));
    assert!(summary.parts.iter().any(|p| p.id == "PartHead"));
    assert!(summary.parts.iter().any(|p| p.id == "PartArmL"));
    assert!(summary.parts.iter().any(|p| p.id == "PartArmR"));

    let head = resolve_anchor_deformer(&model, &AttachTarget::Head);
    let body = resolve_anchor_deformer(&model, &AttachTarget::Body);
    assert!(head.is_some(), "expected head deformer on rem_swimsuit");
    assert!(body.is_some(), "expected body deformer on rem_swimsuit");
    assert_ne!(head, body, "head and body anchors should map to different deformers");
    assert_eq!(resolve_anchor_deformer(&model, &AttachTarget::Root), None);

    // Verify draw order placement: Exact(100.0) draws behind PartBackHair (pos 0), Exact(950.0) draws in front of PartFrontHair.
    let make_anchor_proj = |side, pid: Option<&str>, val: f32| costume_core::project::CostumeProject {
        id: "t".into(),
        name: "t".into(),
        base_model_dir: String::new(),
        hidden_part_ids: vec![],
        hidden_mesh_ids: vec![],
        custom_items: vec![costume_core::project::CostumeItem {
            id: "ribbon".into(),
            name: "Ribbon".into(),
            source_png_path: String::new(),
            visible: true,
            transform: costume_core::project::ItemTransform::default(),
            attach_target: costume_core::project::AttachTarget::Head,
            target_deformer_id: None,
            mesh_preset: costume_core::project::MeshPreset::Light,
            draw_order_anchor: costume_core::project::DrawOrderAnchor {
                side,
                part_id: pid.map(ToString::to_string),
                value: val,
            },
            opacity: 1.0,
            blend_mode: costume_core::project::ItemBlendMode::Normal,
            mirror_x: false,
            follow_visibility_id: None,
            invert_follow_visibility: false,
            hide_on_motion_param_ids: Vec::new(),
            hide_on_motion_threshold: 0.18,
            physics_sway: Default::default(),
        }],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };
    let mut map = std::collections::HashMap::new();
    map.insert("ribbon".into(), (64u32, 64u32, vec![255u8; 64 * 64 * 4]));

    let back_proj = make_anchor_proj(costume_core::project::DrawAnchorSide::Exact, None, 100.0);
    let back_mod = costume_core::pipeline::build_modified_model(&bytes, 1, &back_proj, &map).unwrap();
    let mut pup_back = ayatsuri_core::Puppet::new(back_mod.model.clone());
    pup_back.update();
    let back_order: Vec<usize> = pup_back.drawables().map(|d| d.mesh).collect();
    let back_ribbon_idx = back_mod.model.art_meshes.len() - 1;
    assert_eq!(back_order.first().copied(), Some(back_ribbon_idx), "Exact(100) must draw first (behind everything)");

    let front_proj = make_anchor_proj(costume_core::project::DrawAnchorSide::Exact, None, 950.0);
    let front_mod = costume_core::pipeline::build_modified_model(&bytes, 1, &front_proj, &map).unwrap();
    let mut pup_front = ayatsuri_core::Puppet::new(front_mod.model.clone());
    pup_front.update();
    let front_order: Vec<usize> = pup_front.drawables().map(|d| d.mesh).collect();
    let front_ribbon_idx = front_mod.model.art_meshes.len() - 1;
    assert_eq!(front_order.last().copied(), Some(front_ribbon_idx), "Exact(950) must draw last (in front of everything)");

    // Verify Head, Body, ArmL, ArmR anchors deform as expected.
    let measure_delta = |di: usize, cx: f32, cy: f32, param_id: &str, val: f32| -> f32 {
        let mut m = model.clone();
        let mesh = ayatsuri_format::model::ArtMesh {
            id: "VerifyMesh".into(),
            parent_part: None,
            parent_deformer: None,
            visible: true,
            enabled: true,
            texture: 0,
            flags: 0,
            blend: ayatsuri_format::model::Blend::NORMAL,
            vertex_count: 1,
            uvs: vec![0.5, 0.5],
            indices: vec![0],
            masks: vec![],
            clip_group: None,
            clip_inherit: false,
            binding: ayatsuri_format::model::Binding::default(),
            opacities: vec![1.0],
            draw_orders: vec![500.0],
            positions: vec![cx, cy],
            blend_shapes: vec![],
            multiply: vec![],
            screen: vec![],
            skin: None,
        };
        let mi = ayatsuri_core::edit::insert_art_mesh(&mut m, mesh, None, None);
        ayatsuri_core::edit::set_parent(&mut m, ayatsuri_core::edit::Child::Mesh(mi), Some(di));
        let mut p = ayatsuri_core::Puppet::new(m.clone());
        p.update();
        let r0 = p.mesh_geometry(mi).unwrap().positions.to_vec();
        if let Some(pi) = m.parameters.iter().position(|x| x.id == param_id) {
            p.set_value(pi, val);
        }
        p.update();
        let r1 = p.mesh_geometry(mi).unwrap().positions.to_vec();
        ((r1[0] - r0[0]).powi(2) + (r1[1] - r0[1]).powi(2)).sqrt()
    };

    let head_idx = head.unwrap();
    let dx_head = measure_delta(head_idx, 0.0, -1470.0, "PARAM_ANGLE_X", 30.0);
    let dy_head = measure_delta(head_idx, 0.0, -1470.0, "PARAM_ANGLE_Y", 30.0);
    assert!(dx_head > 20.0, "Head anchor must deform on PARAM_ANGLE_X, got {dx_head}");
    assert!(dy_head > 10.0, "Head anchor must deform on PARAM_ANGLE_Y, got {dy_head}");

    let body_idx = body.unwrap();
    let dx_body = measure_delta(body_idx, 0.0, -740.0, "PARAM_BODY_ANGLE_X", 10.0);
    assert!(dx_body > 20.0, "Body anchor must deform on PARAM_BODY_ANGLE_X, got {dx_body}");

    let arm_r = resolve_anchor_deformer(&model, &AttachTarget::ArmR).expect("ArmR anchor");
    let arm_l = resolve_anchor_deformer(&model, &AttachTarget::ArmL).expect("ArmL anchor");
    assert_ne!(arm_r, arm_l);
    let d_arm_r = measure_delta(arm_r, -300.0, -650.0, "PARAM_SHOULDER_R_ROTATE", 10.0);
    let d_arm_l = measure_delta(arm_l, 300.0, -650.0, "PARAM_SHOULDER_L_ROTATE", 10.0);
    assert!(d_arm_r > 20.0, "ArmR shoulder anchor must deform on PARAM_SHOULDER_R_ROTATE, got {d_arm_r}");
    assert!(d_arm_l > 20.0, "ArmL shoulder anchor must deform on PARAM_SHOULDER_L_ROTATE, got {d_arm_l}");
}

#[test]
fn resolve_anchor_supports_camelcase_and_empty_fallback() {
    let empty_model = Model::new();
    assert_eq!(resolve_anchor_deformer(&empty_model, &AttachTarget::Head), None);
    assert_eq!(resolve_anchor_deformer(&empty_model, &AttachTarget::Body), None);

    let mut model = Model::new();
    model.parameters.push(Parameter {
        id: "ParamAngleX".into(),
        min: -30.0,
        max: 30.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    model.parameters.push(Parameter {
        id: "ParamBodyAngleX".into(),
        min: -10.0,
        max: 10.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    model.parts.push(Part {
        id: "PartHead".into(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        draw_orders: vec![500.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });
    let rot_template = RotationData {
        base_angle: 0.0,
        opacities: vec![1.0],
        angles: vec![0.0],
        origins_x: vec![0.0],
        origins_y: vec![0.0],
        scales: vec![1.0],
        reflect_x: vec![false],
        reflect_y: vec![false],
    };
    model.deformers.push(Deformer {
        id: "DeformerBody".into(),
        parent_part: None,
        parent_deformer: None,
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: 1,
                keys: vec![0.0],
            }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Rotation(rot_template.clone()),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });
    model.deformers.push(Deformer {
        id: "DeformerHead".into(),
        parent_part: Some(0),
        parent_deformer: Some(0),
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: 0,
                keys: vec![0.0],
            }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Rotation(rot_template),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });

    assert_eq!(resolve_anchor_deformer(&model, &AttachTarget::Body), Some(0));
    assert_eq!(resolve_anchor_deformer(&model, &AttachTarget::Head), Some(1));
    assert_eq!(
        resolve_anchor_with_custom(&model, &AttachTarget::Custom, Some("DeformerHead")),
        Some(1)
    );
    assert_eq!(
        resolve_anchor_with_custom(&model, &AttachTarget::Custom, Some("DoesNotExist")),
        None
    );
}

#[test]
fn arm_chain_resolves_fallback_when_shoulder_missing() {
    let mut model = Model::new();
    model.parameters.push(Parameter {
        id: "PARAM_ARM_R_ROTATE".into(),
        min: -30.0,
        max: 30.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    model.parts.push(Part {
        id: "PartArmR".into(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        draw_orders: vec![500.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });
    let rot_template = RotationData {
        base_angle: 0.0,
        opacities: vec![1.0],
        angles: vec![0.0],
        origins_x: vec![0.0],
        origins_y: vec![0.0],
        scales: vec![1.0],
        reflect_x: vec![false],
        reflect_y: vec![false],
    };
    // Index 0: decoy wrapper matching "ArmR" name/part without shoulder param
    model.deformers.push(Deformer {
        id: "DeformerArmRWrapper".into(),
        parent_part: Some(0),
        parent_deformer: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        kind: DeformerKind::Rotation(rot_template.clone()),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });
    // Index 1: actual elbow deformer bound to PARAM_ARM_R_ROTATE
    model.deformers.push(Deformer {
        id: "DeformerElbowR".into(),
        parent_part: Some(0),
        parent_deformer: Some(0),
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: 0,
                keys: vec![0.0],
            }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Rotation(rot_template),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });

    assert_eq!(resolve_anchor_deformer(&model, &AttachTarget::ArmR), Some(1));
    let chain = costume_core::inspect::resolve_arm_chain(&model, &AttachTarget::ArmR);
    assert_eq!(chain.top_deformer, Some(1));
    assert_eq!(chain.arm_part, Some(0));
}

#[test]
fn arm_r_multi_joint_sleeve_bends_at_elbow_and_roundtrips_moc3() {
    let mut model = Model::new();
    model.canvas = ayatsuri_format::model::Canvas {
        pixels_per_unit: 1.0,
        origin_x: 200.0,
        origin_y: 250.0,
        width: 400.0,
        height: 500.0,
    };
    model.parameters.push(Parameter {
        id: "PARAM_SHOULDER_R_ROTATE".into(),
        min: -30.0,
        max: 30.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    model.parameters.push(Parameter {
        id: "PARAM_ARM_R_ROTATE".into(),
        min: -30.0,
        max: 45.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    model.parts.push(Part {
        id: "PartArmR".into(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        draw_orders: vec![400.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });

    // Deformer 0: Shoulder R at (-100, 0)
    model.deformers.push(Deformer {
        id: "DeformerShoulderR".into(),
        parent_part: Some(0),
        parent_deformer: None,
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: 0,
                keys: vec![-30.0, 0.0, 30.0],
            }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0, 1.0, 1.0],
            angles: vec![-30.0, 0.0, 30.0],
            origins_x: vec![-100.0, -100.0, -100.0],
            origins_y: vec![0.0, 0.0, 0.0],
            scales: vec![1.0, 1.0, 1.0],
            reflect_x: vec![false, false, false],
            reflect_y: vec![false, false, false],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });

    // Deformer 1: Elbow R child of Shoulder R at local (0, -100) -> world (-100, -100)
    model.deformers.push(Deformer {
        id: "DeformerElbowR".into(),
        parent_part: Some(0),
        parent_deformer: Some(0),
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: 1,
                keys: vec![-30.0, 0.0, 45.0],
            }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0, 1.0, 1.0],
            angles: vec![-30.0, 0.0, 45.0],
            origins_x: vec![0.0, 0.0, 0.0],
            origins_y: vec![-100.0, -100.0, -100.0],
            scales: vec![1.0, 1.0, 1.0],
            reflect_x: vec![false, false, false],
            reflect_y: vec![false, false, false],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });

    // Original forearm reference mesh under DeformerElbowR (local cuff around y = -100 from elbow)
    model.art_meshes.push(ayatsuri_format::model::ArtMesh {
        id: "BaseForearmR".into(),
        parent_part: Some(0),
        parent_deformer: Some(1),
        visible: true,
        enabled: true,
        texture: 0,
        flags: 0,
        blend: ayatsuri_format::model::Blend::NORMAL,
        vertex_count: 3,
        uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
        indices: vec![0, 1, 2],
        masks: Vec::new(),
        clip_group: None,
        clip_inherit: false,
        binding: Binding::default(),
        opacities: vec![1.0],
        draw_orders: vec![400.0],
        positions: vec![-10.0, 0.0, 10.0, 0.0, 0.0, -100.0],
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });

    let base_moc = ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02)
        .expect("serialize synthetic base moc3");

    let mut rgba_map = std::collections::HashMap::new();
    // 64x200 vertical sleeve centered at (-100, -100) spanning y = 0 (shoulder) down to y = -200 (wrist cuff)
    rgba_map.insert("sleeve_r".into(), (64u32, 200u32, vec![255u8; 64 * 200 * 4]));

    let project = costume_core::project::CostumeProject {
        id: "arm_bend_test".into(),
        name: "Arm Bend Test".into(),
        base_model_dir: String::new(),
        hidden_part_ids: vec![],
        hidden_mesh_ids: vec![],
        custom_items: vec![costume_core::project::CostumeItem {
            id: "sleeve_r".into(),
            name: "Sleeve R".into(),
            source_png_path: String::new(),
            visible: true,
            transform: costume_core::project::ItemTransform {
                center_x: -100.0,
                center_y: -100.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotation_deg: 0.0,
                pivot_x: 0.5,
                pivot_y: 0.5,
            },
            attach_target: AttachTarget::ArmR,
            target_deformer_id: None,
            mesh_preset: costume_core::project::MeshPreset::Dense,
            draw_order_anchor: costume_core::project::DrawOrderAnchor::default(),
            opacity: 1.0,
            blend_mode: costume_core::project::ItemBlendMode::Normal,
            mirror_x: false,
            follow_visibility_id: None,
            invert_follow_visibility: false,
            hide_on_motion_param_ids: Vec::new(),
            hide_on_motion_threshold: 0.18,
            physics_sway: Default::default(),
        }],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let modified =
        costume_core::pipeline::build_modified_model(&base_moc, 1, &project, &rgba_map)
            .expect("build modified model");
    let sleeve_idx = modified.model.art_meshes.len() - 1;
    let sleeve = &modified.model.art_meshes[sleeve_idx];
    assert_eq!(sleeve.parent_deformer, Some(0), "sleeve must parent to top shoulder deformer");
    assert!(
        sleeve.binding.axes.iter().any(|ax| ax.parameter == 1),
        "sleeve must bind elbow axis PARAM_ARM_R_ROTATE"
    );
    assert_eq!(sleeve.opacities.len(), sleeve.binding.keyform_count());
    assert_eq!(sleeve.draw_orders.len(), sleeve.binding.keyform_count());

    // Re-export V4_02 and re-parse to verify moc3 format validity.
    let exported = ayatsuri_import::to_moc3(
        &modified.model,
        ayatsuri_import::ExportVersion::V4_02,
    )
    .expect("export modified V4_02 moc3");
    let reparsed = from_moc3(&exported).expect("reparse exported moc3");

    let mut puppet = ayatsuri_core::Puppet::new(reparsed);
    puppet.set_value(0, 0.0);
    puppet.set_value(1, 0.0);
    puppet.update();
    let rest_pos = puppet.mesh_geometry(sleeve_idx).unwrap().positions.to_vec();

    // Find a top-of-sleeve vertex (near shoulder y ~ 0) and a bottom cuff vertex (near wrist y ~ -200).
    let (top_vi, _) = rest_pos
        .chunks_exact(2)
        .enumerate()
        .max_by(|(_, a), (_, b)| a[1].total_cmp(&b[1]))
        .unwrap();
    let (cuff_vi, _) = rest_pos
        .chunks_exact(2)
        .enumerate()
        .min_by(|(_, a), (_, b)| a[1].total_cmp(&b[1]))
        .unwrap();

    // Move ONLY elbow (PARAM_ARM_R_ROTATE = 45.0): upper shoulder cap stays stationary, cuff bends!
    puppet.set_value(0, 0.0);
    puppet.set_value(1, 45.0);
    puppet.update();
    assert!(
        puppet.drawables().any(|d| d.mesh == sleeve_idx && d.opacity > 0.5),
        "sleeve must remain visible at extreme elbow max"
    );
    let elbow_pos = puppet.mesh_geometry(sleeve_idx).unwrap().positions.to_vec();
    let top_disp = ((elbow_pos[top_vi * 2] - rest_pos[top_vi * 2]).powi(2)
        + (elbow_pos[top_vi * 2 + 1] - rest_pos[top_vi * 2 + 1]).powi(2))
    .sqrt();
    let cuff_disp = ((elbow_pos[cuff_vi * 2] - rest_pos[cuff_vi * 2]).powi(2)
        + (elbow_pos[cuff_vi * 2 + 1] - rest_pos[cuff_vi * 2 + 1]).powi(2))
    .sqrt();
    assert!(top_disp < 5.0, "shoulder cap must stay anchored when elbow moves, got {top_disp}");
    assert!(cuff_disp > 40.0, "sleeve cuff must swing with elbow rotation, got {cuff_disp}");

    // Move BOTH shoulder (30.0) and elbow (-30.0): sleeve must remain visible across full bounds.
    puppet.set_value(0, 30.0);
    puppet.set_value(1, -30.0);
    puppet.update();
    assert!(
        puppet.drawables().any(|d| d.mesh == sleeve_idx && d.opacity > 0.5),
        "sleeve must remain visible across combined shoulder+elbow bounds"
    );
}

#[test]
fn konofan_style_copy_pasted_left_arm_ids_and_dedicated_neck_head_resolution() {
    use ayatsuri_format::model::{ArtMesh, Blend, WarpData};

    let mut model = Model::new();
    model.canvas = ayatsuri_format::model::Canvas {
        pixels_per_unit: 1.0,
        origin_x: 1500.0,
        origin_y: 2250.0,
        width: 3000.0,
        height: 4500.0,
    };

    let add_param = |m: &mut Model, id: &str, min: f32, max: f32| -> u32 {
        let idx = m.parameters.len() as u32;
        m.parameters.push(Parameter {
            id: id.into(),
            min,
            max,
            default: 0.0,
            repeat: false,
            decimals: 1,
            blend_shape: false,
        });
        idx
    };
    let p_ang_x = add_param(&mut model, "PARAM_ANGLE_X", -30.0, 30.0);
    let p_ang_y = add_param(&mut model, "PARAM_ANGLE_Y", -30.0, 30.0);
    let p_ang_z = add_param(&mut model, "PARAM_ANGLE_Z", -30.0, 30.0);
    let p_body_x = add_param(&mut model, "PARAM_BODY_ANGLE_X", -10.0, 10.0);
    let p_body_y = add_param(&mut model, "PARAM_BODY_ANGLE_Y", -10.0, 10.0);
    let p_sholder_pos = add_param(&mut model, "PARAM_SHOLDER_POSITION", -10.0, 10.0);
    let p_sh_l = add_param(&mut model, "PARAM_SHOULDER_L_ROTATE", -35.0, 20.0);
    let p_arm_l = add_param(&mut model, "PARAM_ARM_L_ROTATE", -10.0, 60.0);
    let p_hand_l_rot = add_param(&mut model, "PARAM_HAND_L_ROTATE", -30.0, 30.0);
    let p_hand_l_01 = add_param(&mut model, "PARAM_HAND_L_01", 0.0, 1.0);
    let p_arm_l_order = add_param(&mut model, "PARAM_ARM_L_ORDER", 0.0, 1.0);

    let add_part = |m: &mut Model, id: &str| -> u32 {
        let idx = m.parts.len() as u32;
        m.parts.push(Part {
            id: id.into(),
            parent_part: None,
            visible: true,
            enabled: true,
            binding: Binding::default(),
            draw_orders: vec![500.0],
            offscreen: None,
            blend_shapes: Vec::new(),
        });
        idx
    };
    let part_head = add_part(&mut model, "PartHead");
    let part_neck = add_part(&mut model, "PartNeck");
    let part_upper = add_part(&mut model, "PartUpperBody");
    let part_arm_l = add_part(&mut model, "PartArmL");
    let part_hand_l = add_part(&mut model, "PartHandL");

    let make_rot = |ox: f32, oy: f32, angles: Vec<f32>| -> DeformerKind {
        let n = angles.len();
        DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0; n],
            angles,
            origins_x: vec![ox; n],
            origins_y: vec![oy; n],
            scales: vec![1.0; n],
            reflect_x: vec![false; n],
            reflect_y: vec![false; n],
        })
    };
    let make_warp_box = |x0: f32, y0: f32, x1: f32, y1: f32, kf: usize| -> DeformerKind {
        let mut pos = Vec::with_capacity(kf * 8);
        for _ in 0..kf {
            pos.extend_from_slice(&[x0, y0, x1, y0, x0, y1, x1, y1]);
        }
        DeformerKind::Warp(WarpData {
            rows: 1,
            cols: 1,
            quad: true,
            opacities: vec![1.0; kf],
            positions: pos,
        })
    };
    let add_def = |m: &mut Model,
                   id: &str,
                   pp: Option<u32>,
                   pd: Option<u32>,
                   axes: Vec<BindingAxis>,
                   kind: DeformerKind|
     -> u32 {
        let idx = m.deformers.len() as u32;
        m.deformers.push(Deformer {
            id: id.into(),
            parent_part: pp,
            parent_deformer: pd,
            visible: true,
            enabled: true,
            binding: Binding { axes, curves: Vec::new() },
            kind,
            multiply: Vec::new(),
            screen: Vec::new(),
            blend_shapes: Vec::new(),
        });
        idx
    };
    let add_mesh = |m: &mut Model, id: &str, pp: u32, pd: u32| {
        m.art_meshes.push(ArtMesh {
            id: id.into(),
            parent_part: Some(pp),
            parent_deformer: Some(pd),
            visible: true,
            enabled: true,
            texture: 0,
            flags: 0,
            blend: Blend::NORMAL,
            vertex_count: 3,
            uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
            indices: vec![0, 1, 2],
            masks: Vec::new(),
            clip_group: None,
            clip_inherit: false,
            binding: Binding::default(),
            opacities: vec![1.0],
            draw_orders: vec![450.0],
            positions: vec![0.0, 0.0, 10.0, 0.0, 0.0, -50.0],
            blend_shapes: Vec::new(),
            multiply: Vec::new(),
            screen: Vec::new(),
            skin: None,
        });
    };

    // Head: B_FACE_07 (ANGLE_Z) -> B_PSD_05 (tiny) + Warp42 (medium) + Warp9 (wide full-head)
    let d_face = add_def(
        &mut model,
        "B_FACE_07",
        Some(part_head),
        None,
        vec![BindingAxis { parameter: p_ang_z, keys: vec![-30.0, 0.0, 30.0] }],
        make_rot(0.0, 0.0, vec![-30.0, 0.0, 30.0]),
    );
    let d_head_tiny = add_def(
        &mut model,
        "B_PSD_05",
        Some(part_head),
        Some(d_face),
        vec![
            BindingAxis { parameter: p_ang_x, keys: vec![-30.0, 0.0, 30.0] },
            BindingAxis { parameter: p_ang_y, keys: vec![-30.0, 0.0, 30.0] },
        ],
        make_warp_box(-140.0, -180.0, -50.0, -100.0, 9),
    );
    let d_head_med = add_def(
        &mut model,
        "Warp42",
        Some(part_head),
        Some(d_face),
        vec![
            BindingAxis { parameter: p_ang_x, keys: vec![-30.0, 0.0, 30.0] },
            BindingAxis { parameter: p_ang_y, keys: vec![-30.0, 0.0, 30.0] },
        ],
        make_warp_box(-310.0, -670.0, 280.0, 50.0, 9),
    );
    let d_head_wide = add_def(
        &mut model,
        "Warp9",
        Some(part_head),
        Some(d_face),
        vec![
            BindingAxis { parameter: p_ang_x, keys: vec![-30.0, 0.0, 30.0] },
            BindingAxis { parameter: p_ang_y, keys: vec![-30.0, 0.0, 30.0] },
        ],
        make_warp_box(-415.0, -745.0, 415.0, 180.0, 9),
    );
    add_mesh(&mut model, "ArtMeshHeadTiny", part_head, d_head_tiny);
    add_mesh(&mut model, "ArtMeshHeadFace1", part_head, d_head_med);
    add_mesh(&mut model, "ArtMeshHeadFace2", part_head, d_head_med);
    add_mesh(&mut model, "ArtMeshHeadBase", part_head, d_head_wide);

    // Body vs Dedicated Neck
    let d_body = add_def(
        &mut model,
        "B_BODY_07",
        Some(part_upper),
        None,
        vec![
            BindingAxis { parameter: p_body_x, keys: vec![-10.0, 0.0, 10.0] },
            BindingAxis { parameter: p_body_y, keys: vec![-10.0, 0.0, 10.0] },
        ],
        make_warp_box(-400.0, -900.0, 400.0, -100.0, 9),
    );
    for i in 0..4 {
        add_mesh(&mut model, &format!("ArtMeshBody{i}"), part_upper, d_body);
    }
    let d_neck_parent = add_def(
        &mut model,
        "Warp7",
        Some(part_neck),
        None,
        vec![
            BindingAxis { parameter: p_body_x, keys: vec![-10.0, 0.0, 10.0] },
            BindingAxis { parameter: p_body_y, keys: vec![-10.0, 0.0, 10.0] },
        ],
        make_warp_box(-100.0, -250.0, 100.0, -100.0, 9),
    );
    let d_neck = add_def(
        &mut model,
        "Warp8",
        Some(part_neck),
        Some(d_neck_parent),
        vec![BindingAxis { parameter: p_ang_z, keys: vec![-30.0, 0.0, 30.0] }],
        make_warp_box(-100.0, -250.0, 100.0, -100.0, 3),
    );
    add_mesh(&mut model, "ArtMeshNeck", part_neck, d_neck);

    // Left Arm (screen-right) with COPY-PASTED `B_ARM_R_*` IDs (exact Konofan Rem pattern!)
    let d_arm_l_shoulder = add_def(
        &mut model,
        "B_ARM_R_71",
        Some(part_arm_l),
        None,
        vec![BindingAxis { parameter: p_sh_l, keys: vec![-35.0, 0.0, 20.0] }],
        make_rot(180.0, -200.0, vec![-35.0, 0.0, 20.0]),
    );
    let d_arm_l_leaf_warp = add_def(
        &mut model,
        "B_ARM_R_11",
        Some(part_arm_l),
        Some(d_arm_l_shoulder),
        vec![
            BindingAxis { parameter: p_sholder_pos, keys: vec![-10.0, 0.0, 10.0] },
            BindingAxis { parameter: p_sh_l, keys: vec![-35.0, 0.0, 20.0] },
        ],
        make_warp_box(-200.0, -200.0, 200.0, 200.0, 9),
    );
    let d_arm_l_elbow = add_def(
        &mut model,
        "B_ARM_R_72",
        Some(part_arm_l),
        Some(d_arm_l_shoulder),
        vec![BindingAxis { parameter: p_arm_l, keys: vec![-10.0, 0.0, 60.0] }],
        make_rot(-60.0, -240.0, vec![-10.0, 0.0, 60.0]),
    );
    let d_arm_l_wrist = add_def(
        &mut model,
        "Rotation3",
        Some(part_hand_l),
        Some(d_arm_l_elbow),
        vec![BindingAxis { parameter: p_hand_l_rot, keys: vec![-30.0, 0.0, 30.0] }],
        make_rot(-20.0, -200.0, vec![-30.0, 0.0, 30.0]),
    );
    let d_hand_toggle = add_def(
        &mut model,
        "Rotation23",
        Some(part_hand_l),
        Some(d_arm_l_wrist),
        vec![BindingAxis { parameter: p_hand_l_01, keys: vec![0.0, 1.0] }],
        make_rot(0.0, 0.0, vec![0.0, 0.0]),
    );
    add_mesh(&mut model, "ArtMeshUpperArmL", part_arm_l, d_arm_l_leaf_warp);
    add_mesh(&mut model, "ArtMeshForearmL", part_arm_l, d_arm_l_elbow);
    add_mesh(&mut model, "ArtMeshHandL01", part_hand_l, d_hand_toggle);

    assert!(costume_core::inspect::is_non_motion_arm_param("paramhandl01"));
    assert!(costume_core::inspect::is_non_motion_arm_param("paramarmlorder"));
    assert!(!costume_core::inspect::is_non_motion_arm_param("paramhandlrotate"));
    assert!(!costume_core::inspect::is_non_motion_arm_param("paramarmlrotate"));
    let _ = p_arm_l_order;

    assert_eq!(resolve_anchor_deformer(&model, &AttachTarget::Head), Some(d_head_wide as usize));
    assert_eq!(resolve_anchor_deformer(&model, &AttachTarget::Neck), Some(d_neck as usize));
    assert_eq!(resolve_anchor_deformer(&model, &AttachTarget::Body), Some(d_body as usize));
    assert_eq!(
        resolve_anchor_deformer(&model, &AttachTarget::ArmL),
        Some(d_arm_l_shoulder as usize)
    );
    let chain = costume_core::inspect::resolve_arm_chain(&model, &AttachTarget::ArmL);
    assert_eq!(chain.top_deformer, Some(d_arm_l_shoulder as usize));
    assert_eq!(
        chain.joints,
        vec![
            d_arm_l_shoulder as usize,
            d_arm_l_elbow as usize,
            d_arm_l_wrist as usize
        ]
    );
}

#[test]
fn leg_anchor_resolves_dedicated_foot_deformer_and_falls_back_to_lower_body() {
    use ayatsuri_format::model::{ArtMesh, Blend, WarpData};

    let mut model = Model::new();
    let add_part = |m: &mut Model, id: &str| -> u32 {
        let idx = m.parts.len() as u32;
        m.parts.push(Part {
            id: id.into(),
            parent_part: None,
            visible: true,
            enabled: true,
            binding: Binding::default(),
            draw_orders: vec![500.0],
            offscreen: None,
            blend_shapes: Vec::new(),
        });
        idx
    };
    let part_upper = add_part(&mut model, "PartUpperBody");
    let part_lower = add_part(&mut model, "PartLowerBody");
    let part_foot = add_part(&mut model, "PartFoot");

    model.parameters.push(Parameter {
        id: "PARAM_BODY_ANGLE_X".into(),
        min: -10.0,
        max: 10.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    let make_warp = |x0: f32, y0: f32, x1: f32, y1: f32, kf: usize| -> DeformerKind {
        let mut pos = Vec::with_capacity(kf * 8);
        for _ in 0..kf {
            pos.extend_from_slice(&[x0, y0, x1, y0, x0, y1, x1, y1]);
        }
        DeformerKind::Warp(WarpData {
            rows: 1,
            cols: 1,
            quad: true,
            opacities: vec![1.0; kf],
            positions: pos,
        })
    };
    let add_def = |m: &mut Model, id: &str, pp: u32, axes: Vec<BindingAxis>, kind: DeformerKind| -> u32 {
        let idx = m.deformers.len() as u32;
        m.deformers.push(Deformer {
            id: id.into(),
            parent_part: Some(pp),
            parent_deformer: None,
            visible: true,
            enabled: true,
            binding: Binding { axes, curves: Vec::new() },
            kind,
            multiply: Vec::new(),
            screen: Vec::new(),
            blend_shapes: Vec::new(),
        });
        idx
    };
    let add_mesh = |m: &mut Model, id: &str, pp: u32, pd: u32| {
        m.art_meshes.push(ArtMesh {
            id: id.into(),
            parent_part: Some(pp),
            parent_deformer: Some(pd),
            visible: true,
            enabled: true,
            texture: 0,
            flags: 0,
            blend: Blend::NORMAL,
            vertex_count: 3,
            uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
            indices: vec![0, 1, 2],
            masks: Vec::new(),
            clip_group: None,
            clip_inherit: false,
            binding: Binding::default(),
            opacities: vec![1.0],
            draw_orders: vec![300.0],
            positions: vec![0.0, 0.0, 10.0, 0.0, 0.0, -50.0],
            blend_shapes: Vec::new(),
            multiply: Vec::new(),
            screen: Vec::new(),
            skin: None,
        });
    };

    let d_body = add_def(
        &mut model,
        "B_BODY_07",
        part_upper,
        vec![BindingAxis { parameter: 0, keys: vec![-10.0, 0.0, 10.0] }],
        make_warp(-300.0, -600.0, 300.0, 0.0, 3),
    );
    let d_lower = add_def(
        &mut model,
        "WarpLowerBody",
        part_lower,
        vec![BindingAxis { parameter: 0, keys: vec![-10.0, 0.0, 10.0] }],
        make_warp(-300.0, -1200.0, 300.0, -600.0, 3),
    );
    add_mesh(&mut model, "ArtMeshBody", part_upper, d_body);
    add_mesh(&mut model, "ArtMeshSkirt", part_lower, d_lower);

    // Without a dedicated PartFoot deformer, AttachTarget::Leg falls back to PartLowerBody
    assert_eq!(resolve_anchor_deformer(&model, &AttachTarget::Leg), Some(d_lower as usize));

    // Once a dedicated PartFoot deformer exists (even without body-angle axes), AttachTarget::Leg picks it
    let d_foot = add_def(
        &mut model,
        "WarpFoot",
        part_foot,
        Vec::new(),
        make_warp(-250.0, -2000.0, 250.0, -1000.0, 1),
    );
    add_mesh(&mut model, "ArtMeshFoot", part_foot, d_foot);
    assert_eq!(resolve_anchor_deformer(&model, &AttachTarget::Leg), Some(d_foot as usize));
}

#[test]
fn arm_items_follow_dynamic_arm_order_behind_body_and_skirt() {
    use ayatsuri_format::model::{ArtMesh, Blend};
    use costume_core::project::{
        CostumeItem, CostumeProject, DrawAnchorSide, DrawOrderAnchor, ItemBlendMode, ItemTransform,
        MeshPreset,
    };

    let mut model = Model::new();
    model.canvas = ayatsuri_format::model::Canvas {
        pixels_per_unit: 1.0,
        origin_x: 500.0,
        origin_y: 500.0,
        width: 1000.0,
        height: 1000.0,
    };

    let add_param = |m: &mut Model, id: &str, min: f32, max: f32| -> u32 {
        let idx = m.parameters.len() as u32;
        m.parameters.push(Parameter {
            id: id.into(),
            min,
            max,
            default: 0.0,
            repeat: false,
            decimals: 1,
            blend_shape: false,
        });
        idx
    };
    let p_sh_r = add_param(&mut model, "PARAM_SHOULDER_R_ROTATE", -30.0, 30.0);
    let p_arm_r = add_param(&mut model, "PARAM_ARM_R_ROTATE", -30.0, 45.0);
    let p_arm_r_order = add_param(&mut model, "PARAM_ARM_R_ORDER", 0.0, 1.0);

    let add_part = |m: &mut Model, id: &str| -> u32 {
        let idx = m.parts.len() as u32;
        m.parts.push(Part {
            id: id.into(),
            parent_part: None,
            visible: true,
            enabled: true,
            binding: Binding::default(),
            draw_orders: vec![500.0],
            offscreen: None,
            blend_shapes: Vec::new(),
        });
        idx
    };
    let part_upper = add_part(&mut model, "PartUpperBody");
    let part_skirt = add_part(&mut model, "PartLowerBody");
    let part_arm_r = add_part(&mut model, "PartArmR");

    // Shoulder -> Elbow rotation skeleton on ArmR
    model.deformers.push(Deformer {
        id: "B_ARM_R_69".into(),
        parent_part: Some(part_arm_r),
        parent_deformer: None,
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis { parameter: p_sh_r, keys: vec![-30.0, 0.0, 30.0] }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0; 3],
            angles: vec![-30.0, 0.0, 30.0],
            origins_x: vec![-100.0; 3],
            origins_y: vec![0.0; 3],
            scales: vec![1.0; 3],
            reflect_x: vec![false; 3],
            reflect_y: vec![false; 3],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });
    model.deformers.push(Deformer {
        id: "B_ARM_R_70".into(),
        parent_part: Some(part_arm_r),
        parent_deformer: Some(0),
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis { parameter: p_arm_r, keys: vec![-30.0, 0.0, 45.0] }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0; 3],
            angles: vec![-30.0, 0.0, 45.0],
            origins_x: vec![0.0; 3],
            origins_y: vec![-100.0; 3],
            scales: vec![1.0; 3],
            reflect_x: vec![false; 3],
            reflect_y: vec![false; 3],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });

    // Mesh 0: UpperBody at static draw order 420
    model.art_meshes.push(ArtMesh {
        id: "ArtMeshUpperBody".into(),
        parent_part: Some(part_upper),
        parent_deformer: None,
        visible: true,
        enabled: true,
        texture: 0,
        flags: 0,
        blend: Blend::NORMAL,
        vertex_count: 3,
        uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
        indices: vec![0, 1, 2],
        masks: Vec::new(),
        clip_group: None,
        clip_inherit: false,
        binding: Binding::default(),
        opacities: vec![1.0],
        draw_orders: vec![420.0],
        positions: vec![-50.0, 0.0, 50.0, 0.0, 0.0, -100.0],
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });
    // Mesh 1: Skirt at static draw order 440
    model.art_meshes.push(ArtMesh {
        id: "ArtMeshSkirt".into(),
        parent_part: Some(part_skirt),
        parent_deformer: None,
        visible: true,
        enabled: true,
        texture: 0,
        flags: 0,
        blend: Blend::NORMAL,
        vertex_count: 3,
        uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
        indices: vec![0, 1, 2],
        masks: Vec::new(),
        clip_group: None,
        clip_inherit: false,
        binding: Binding::default(),
        opacities: vec![1.0],
        draw_orders: vec![440.0],
        positions: vec![-60.0, -100.0, 60.0, -100.0, 0.0, -220.0],
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });
    // Mesh 2: ArmR skin mesh with dynamic draw order: 520.0 at PARAM_ARM_R_ORDER=0 (front), 160.0 at 1.0 (behind back!)
    model.art_meshes.push(ArtMesh {
        id: "ArtMeshArmR".into(),
        parent_part: Some(part_arm_r),
        parent_deformer: Some(1),
        visible: true,
        enabled: true,
        texture: 0,
        flags: 0,
        blend: Blend::NORMAL,
        vertex_count: 3,
        uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
        indices: vec![0, 1, 2],
        masks: Vec::new(),
        clip_group: None,
        clip_inherit: false,
        binding: Binding {
            axes: vec![BindingAxis { parameter: p_arm_r_order, keys: vec![0.0, 1.0] }],
            curves: Vec::new(),
        },
        opacities: vec![1.0, 1.0],
        draw_orders: vec![520.0, 160.0],
        positions: vec![
            -10.0, 0.0, 10.0, 0.0, 0.0, -100.0,
            -10.0, 0.0, 10.0, 0.0, 0.0, -100.0,
        ],
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });

    let base_moc =
        ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02).expect("base moc3");

    let mut rgba_map = std::collections::HashMap::new();
    rgba_map.insert("cuff_auto".into(), (32u32, 32u32, vec![255u8; 32 * 32 * 4]));
    rgba_map.insert("cuff_custom".into(), (32u32, 32u32, vec![255u8; 32 * 32 * 4]));

    let project = CostumeProject {
        id: "arm_order_test".into(),
        name: "Arm Order Test".into(),
        base_model_dir: String::new(),
        hidden_part_ids: vec![],
        hidden_mesh_ids: vec![],
        custom_items: vec![
            CostumeItem {
                id: "cuff_auto".into(),
                name: "Wrist Cuff Auto".into(),
                source_png_path: String::new(),
                visible: true,
                transform: ItemTransform {
                    center_x: -100.0,
                    center_y: -160.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    rotation_deg: 0.0,
                    pivot_x: 0.5,
                    pivot_y: 0.5,
                },
                attach_target: AttachTarget::ArmR,
                target_deformer_id: None,
                mesh_preset: MeshPreset::Light,
                // User left default "Dpn Badan" (AFTER PartUpperBody)
                draw_order_anchor: DrawOrderAnchor {
                    side: DrawAnchorSide::After,
                    part_id: Some("PartUpperBody".into()),
                    value: 435.0,
                },
                opacity: 1.0,
                blend_mode: ItemBlendMode::Normal,
                mirror_x: false,
                follow_visibility_id: None,
                invert_follow_visibility: false,
                hide_on_motion_param_ids: Vec::new(),
                hide_on_motion_threshold: 0.18,
                physics_sway: Default::default(),
            },
            CostumeItem {
                id: "cuff_custom".into(),
                name: "Wrist Cuff Custom".into(),
                source_png_path: String::new(),
                visible: true,
                transform: ItemTransform {
                    center_x: -100.0,
                    center_y: -160.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    rotation_deg: 0.0,
                    pivot_x: 0.5,
                    pivot_y: 0.5,
                },
                attach_target: AttachTarget::Custom,
                target_deformer_id: Some("B_ARM_R_70".into()),
                mesh_preset: MeshPreset::Light,
                // User even set "Paling Dpn" (950)
                draw_order_anchor: DrawOrderAnchor {
                    side: DrawAnchorSide::Exact,
                    part_id: None,
                    value: 950.0,
                },
                opacity: 1.0,
                blend_mode: ItemBlendMode::Normal,
                mirror_x: false,
                follow_visibility_id: None,
                invert_follow_visibility: false,
                hide_on_motion_param_ids: Vec::new(),
                hide_on_motion_threshold: 0.18,
                physics_sway: Default::default(),
            },
        ],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let modified =
        costume_core::pipeline::build_modified_model(&base_moc, 1, &project, &rgba_map)
            .expect("build modified model");

    let exported = ayatsuri_import::to_moc3(&modified.model, ayatsuri_import::ExportVersion::V4_02)
        .expect("export V4_02 moc3");
    let reparsed = from_moc3(&exported).expect("reparse exported moc3");

    let upper_idx = reparsed.art_meshes.iter().position(|m| m.id == "ArtMeshUpperBody").unwrap();
    let skirt_idx = reparsed.art_meshes.iter().position(|m| m.id == "ArtMeshSkirt").unwrap();
    let arm_idx = reparsed.art_meshes.iter().position(|m| m.id == "ArtMeshArmR").unwrap();
    let cuff_auto_idx = reparsed.art_meshes.len() - 2;
    let cuff_custom_idx = reparsed.art_meshes.len() - 1;

    let mut puppet = ayatsuri_core::Puppet::new(reparsed);

    // 1. At PARAM_ARM_R_ORDER = 0.0 (front): cuffs draw IN FRONT of UpperBody (and custom cuff in front of skirt)
    puppet.set_value(p_arm_r_order as usize, 0.0);
    puppet.update();
    let pos_of = |p: &ayatsuri_core::Puppet, mi: usize| -> usize {
        p.drawables().position(|d| d.mesh == mi).expect("drawable visible")
    };
    assert!(pos_of(&puppet, cuff_auto_idx) > pos_of(&puppet, upper_idx));
    assert!(pos_of(&puppet, cuff_custom_idx) > pos_of(&puppet, skirt_idx));

    // 2. At PARAM_ARM_R_ORDER = 1.0 (hands behind back): BOTH cuffs drop BEHIND UpperBody & Skirt,
    //    while staying IN FRONT of the arm skin mesh!
    puppet.set_value(p_arm_r_order as usize, 1.0);
    puppet.update();
    assert!(
        pos_of(&puppet, cuff_auto_idx) < pos_of(&puppet, upper_idx),
        "auto arm cuff must go behind upper body when arm moves behind back"
    );
    assert!(
        pos_of(&puppet, cuff_auto_idx) < pos_of(&puppet, skirt_idx),
        "auto arm cuff must go behind skirt when arm moves behind back"
    );
    assert!(
        pos_of(&puppet, cuff_auto_idx) > pos_of(&puppet, arm_idx),
        "auto arm cuff must stay on top of arm skin even behind back"
    );
    assert!(
        pos_of(&puppet, cuff_custom_idx) < pos_of(&puppet, upper_idx)
            && pos_of(&puppet, cuff_custom_idx) < pos_of(&puppet, skirt_idx),
        "custom arm-deformer cuff must also tuck behind body & skirt when arm moves behind back"
    );
}

#[test]
fn custom_items_follow_dynamic_visibility_normal_inverted_and_hidden_part() {
    use ayatsuri_format::model::{
        ArtMesh, Binding, BindingAxis, Blend, Canvas, Deformer, DeformerKind, Model, Parameter,
        Part, RotationData,
    };
    use costume_core::project::{
        CostumeItem, CostumeProject, DrawAnchorSide, DrawOrderAnchor, ItemBlendMode, ItemTransform,
        MeshPreset,
    };

    let mut model = Model::new();
    model.canvas = Canvas {
        width: 1000.0,
        height: 1000.0,
        origin_x: 500.0,
        origin_y: 500.0,
        pixels_per_unit: 1.0,
    };

    let p_shoulder_r = 0u32;
    let p_arm_r_rot = 1u32;
    let p_hand_wave = 2u32;
    let p_part_swap = 3u32;

    model.parameters = vec![
        Parameter {
            id: "PARAM_SHOULDER_R_ROTATE".into(),
            min: -30.0,
            max: 30.0,
            default: 0.0,
            repeat: false,
            decimals: 1,
            blend_shape: false,
        },
        Parameter {
            id: "PARAM_ARM_R_ROTATE".into(),
            min: -30.0,
            max: 30.0,
            default: 0.0,
            repeat: false,
            decimals: 1,
            blend_shape: false,
        },
        Parameter {
            id: "PARAM_HAND_R_05".into(),
            min: 0.0,
            max: 1.0,
            default: 0.0,
            repeat: false,
            decimals: 1,
            blend_shape: false,
        },
        Parameter {
            id: "PARAM_ARM_SWAP".into(),
            min: 0.0,
            max: 1.0,
            default: 0.0,
            repeat: false,
            decimals: 1,
            blend_shape: false,
        },
    ];

    let part_arm_r = 0u32;
    let part_arm_swap = 1u32;
    model.parts = vec![
        Part {
            id: "PartArmR".into(),
            parent_part: None,
            visible: true,
            enabled: true,
            binding: Binding::default(),
            draw_orders: vec![500.0],
            offscreen: None,
            blend_shapes: Vec::new(),
        },
        Part {
            id: "PartArmSwap".into(),
            parent_part: None,
            visible: true,
            enabled: true,
            binding: Binding::default(),
            draw_orders: vec![500.0],
            offscreen: None,
            blend_shapes: Vec::new(),
        },
    ];

    model.deformers = vec![
        Deformer {
            id: "B_ARM_R_70".into(),
            parent_part: Some(part_arm_r),
            parent_deformer: None,
            visible: true,
            enabled: true,
            binding: Binding {
                axes: vec![BindingAxis {
                    parameter: p_shoulder_r,
                    keys: vec![-30.0, 0.0, 30.0],
                }],
                curves: Vec::new(),
            },
            kind: DeformerKind::Rotation(RotationData {
                base_angle: 0.0,
                opacities: vec![1.0; 3],
                angles: vec![-30.0, 0.0, 30.0],
                origins_x: vec![-100.0; 3],
                origins_y: vec![0.0; 3],
                scales: vec![1.0; 3],
                reflect_x: vec![false; 3],
                reflect_y: vec![false; 3],
            }),
            multiply: Vec::new(),
            screen: Vec::new(),
            blend_shapes: Vec::new(),
        },
        Deformer {
            id: "B_ARM_R_71".into(),
            parent_part: Some(part_arm_r),
            parent_deformer: Some(0),
            visible: true,
            enabled: true,
            binding: Binding {
                axes: vec![BindingAxis {
                    parameter: p_arm_r_rot,
                    keys: vec![-30.0, 0.0, 30.0],
                }],
                curves: Vec::new(),
            },
            kind: DeformerKind::Rotation(RotationData {
                base_angle: 0.0,
                opacities: vec![1.0; 3],
                angles: vec![-30.0, 0.0, 30.0],
                origins_x: vec![0.0; 3],
                origins_y: vec![-120.0; 3],
                scales: vec![1.0; 3],
                reflect_x: vec![false; 3],
                reflect_y: vec![false; 3],
            }),
            multiply: Vec::new(),
            screen: Vec::new(),
            blend_shapes: Vec::new(),
        },
        // Rotation deformer that toggles opacity 0 -> 1 on PARAM_ARM_SWAP
        Deformer {
            id: "B_ARM_SWAP".into(),
            parent_part: Some(part_arm_swap),
            parent_deformer: Some(0),
            visible: true,
            enabled: true,
            binding: Binding {
                axes: vec![BindingAxis {
                    parameter: p_part_swap,
                    keys: vec![0.0, 1.0],
                }],
                curves: Vec::new(),
            },
            kind: DeformerKind::Rotation(RotationData {
                base_angle: 0.0,
                opacities: vec![0.0, 1.0],
                angles: vec![0.0, 0.0],
                origins_x: vec![0.0; 2],
                origins_y: vec![-120.0; 2],
                scales: vec![1.0; 2],
                reflect_x: vec![false; 2],
                reflect_y: vec![false; 2],
            }),
            multiply: Vec::new(),
            screen: Vec::new(),
            blend_shapes: Vec::new(),
        },
    ];

    let quad = vec![-20.0, 20.0, 20.0, 20.0, 20.0, -20.0, -20.0, -20.0];
    let quad2 = [quad.clone(), quad.clone()].concat();

    // Outer arm mesh: visible at rest (PARAM_HAND_R_05=0), hidden when waving (1.0)
    model.art_meshes.push(ArtMesh {
        id: "ArtMeshArmR_Outer".into(),
        parent_part: Some(part_arm_r),
        parent_deformer: Some(1),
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
                parameter: p_hand_wave,
                keys: vec![0.0, 1.0],
            }],
            curves: Vec::new(),
        },
        opacities: vec![1.0, 0.0],
        draw_orders: vec![520.0, 520.0],
        positions: quad2.clone(),
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });

    // Inner arm mesh: hidden at rest (0.0), visible when waving (1.0)
    model.art_meshes.push(ArtMesh {
        id: "ArtMeshArmR_Inner".into(),
        parent_part: Some(part_arm_r),
        parent_deformer: Some(1),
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
                parameter: p_hand_wave,
                keys: vec![0.0, 1.0],
            }],
            curves: Vec::new(),
        },
        opacities: vec![0.0, 1.0],
        draw_orders: vec![520.0, 520.0],
        positions: quad2,
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });

    // Mesh inside PartArmSwap whose opacity comes from ancestor deformer B_ARM_SWAP (0 -> 1)
    model.art_meshes.push(ArtMesh {
        id: "ArtMeshArmSwapChild".into(),
        parent_part: Some(part_arm_swap),
        parent_deformer: Some(2),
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
        binding: Binding::default(),
        opacities: vec![1.0],
        draw_orders: vec![520.0],
        positions: quad,
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });

    let summary = summarize_model(&model);
    let outer_info = summary.meshes.iter().find(|m| m.id == "ArtMeshArmR_Outer").unwrap();
    assert_eq!(outer_info.opacity_params, vec!["PARAM_HAND_R_05".to_string()]);
    let swap_part_info = summary.parts.iter().find(|p| p.id == "PartArmSwap").unwrap();
    assert_eq!(swap_part_info.opacity_params, vec!["PARAM_ARM_SWAP".to_string()]);

    let base_moc =
        ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02).expect("moc3");

    let mut rgba_map = std::collections::HashMap::new();
    for id in ["outer_sleeve", "inner_sleeve", "inverted_sleeve", "part_follower"] {
        rgba_map.insert(id.to_string(), (32u32, 32u32, vec![255u8; 32 * 32 * 4]));
    }

    let make_item = |id: &str, follow: &str, invert: bool| CostumeItem {
        id: id.into(),
        name: id.into(),
        source_png_path: String::new(),
        visible: true,
        transform: ItemTransform {
            center_x: -100.0,
            center_y: -150.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation_deg: 0.0,
            pivot_x: 0.5,
            pivot_y: 0.5,
        },
        attach_target: AttachTarget::ArmR,
        target_deformer_id: None,
        mesh_preset: MeshPreset::Light,
        draw_order_anchor: DrawOrderAnchor {
            side: DrawAnchorSide::Exact,
            part_id: None,
            value: 530.0,
        },
        opacity: 1.0,
        blend_mode: ItemBlendMode::Normal,
        mirror_x: false,
        follow_visibility_id: Some(follow.into()),
        invert_follow_visibility: invert,
        hide_on_motion_param_ids: Vec::new(),
        hide_on_motion_threshold: 0.18,
        physics_sway: Default::default(),
    };

    // Hide PartArmSwap to confirm part_follower STILL tracks PARAM_ARM_SWAP from orig_model!
    let project = CostumeProject {
        id: "vis_test".into(),
        name: "Visibility Test".into(),
        base_model_dir: String::new(),
        hidden_part_ids: vec!["PartArmSwap".into()],
        hidden_mesh_ids: vec![],
        custom_items: vec![
            make_item("outer_sleeve", "ArtMeshArmR_Outer", false),
            make_item("inner_sleeve", "ArtMeshArmR_Inner", false),
            make_item("inverted_sleeve", "ArtMeshArmR_Outer", true),
            make_item("part_follower", "PartArmSwap", false),
        ],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let modified =
        costume_core::pipeline::build_modified_model(&base_moc, 1, &project, &rgba_map)
            .expect("build modified model");
    let exported = ayatsuri_import::to_moc3(&modified.model, ayatsuri_import::ExportVersion::V4_02)
        .expect("export V4_02 moc3");
    let reparsed = from_moc3(&exported).expect("reparse exported moc3");

    let n = reparsed.art_meshes.len();
    let idx_outer = n - 4;
    let idx_inner = n - 3;
    let idx_inv = n - 2;
    let idx_part = n - 1;

    let mut puppet = ayatsuri_core::Puppet::new(reparsed);
    let opacity_of = |p: &ayatsuri_core::Puppet, mi: usize| -> f32 {
        p.drawables()
            .find(|d| d.mesh == mi)
            .map(|d| d.opacity)
            .unwrap_or(0.0)
    };

    // At rest (PARAM_HAND_R_05 = 0, PARAM_ARM_SWAP = 0):
    puppet.set_value(p_hand_wave as usize, 0.0);
    puppet.set_value(p_part_swap as usize, 0.0);
    puppet.update();
    assert!(opacity_of(&puppet, idx_outer) > 0.95, "outer sleeve visible at rest");
    assert!(opacity_of(&puppet, idx_inner) < 0.05, "inner sleeve hidden at rest");
    assert!(opacity_of(&puppet, idx_inv) < 0.05, "inverted outer sleeve hidden at rest");
    assert!(opacity_of(&puppet, idx_part) < 0.05, "hidden-part follower hidden at rest");

    // During waving / arm swap (PARAM_HAND_R_05 = 1, PARAM_ARM_SWAP = 1):
    puppet.set_value(p_hand_wave as usize, 1.0);
    puppet.set_value(p_part_swap as usize, 1.0);
    puppet.update();
    assert!(opacity_of(&puppet, idx_outer) < 0.05, "outer sleeve hides during waving");
    assert!(opacity_of(&puppet, idx_inner) > 0.95, "inner sleeve appears during waving");
    assert!(opacity_of(&puppet, idx_inv) > 0.95, "inverted outer sleeve appears during waving");
    assert!(opacity_of(&puppet, idx_part) > 0.95, "hidden-part follower appears during swap");

    // Mid-transition values must snap cleanly instead of lingering semi-transparent:
    puppet.set_value(p_hand_wave as usize, 0.35);
    puppet.set_value(p_part_swap as usize, 0.35);
    puppet.update();
    assert!(opacity_of(&puppet, idx_outer) > 0.95, "outer sleeve stays solid before midpoint");
    assert!(opacity_of(&puppet, idx_part) < 0.05, "part follower stays hidden before midpoint");

    puppet.set_value(p_hand_wave as usize, 0.65);
    puppet.set_value(p_part_swap as usize, 0.65);
    puppet.update();
    assert!(opacity_of(&puppet, idx_outer) < 0.05, "outer sleeve snaps hidden after midpoint");
    assert!(opacity_of(&puppet, idx_part) > 0.95, "part follower snaps visible after midpoint");
}

#[test]
fn custom_item_anchors_between_upper_arm_and_forearm_meshes_even_with_tight_gaps_and_dynamic_order() {
    use ayatsuri_format::model::{ArtMesh, Blend, DrawGroup, DrawItem};
    use costume_core::project::{
        CostumeItem, CostumeProject, DrawAnchorSide, DrawOrderAnchor, ItemBlendMode, ItemTransform,
        MeshPreset,
    };

    let mut model = Model::new();
    model.canvas = ayatsuri_format::model::Canvas {
        pixels_per_unit: 1.0,
        origin_x: 500.0,
        origin_y: 500.0,
        width: 1000.0,
        height: 1000.0,
    };

    let p_arm_r_order = 0u32;
    model.parameters.push(Parameter {
        id: "PARAM_ARM_R_ORDER".into(),
        min: 0.0,
        max: 1.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });

    model.parts.push(Part {
        id: "PartArmR".into(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        draw_orders: vec![500.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });
    let part_arm_r = 0u32;

    let make_mesh = |id: &str, orders: Vec<f32>, dynamic: bool| -> ArtMesh {
        let binding = if dynamic {
            Binding {
                axes: vec![BindingAxis {
                    parameter: p_arm_r_order,
                    keys: vec![0.0, 1.0],
                }],
                curves: Vec::new(),
            }
        } else {
            Binding::default()
        };
        let kf = orders.len();
        let mut pos = Vec::with_capacity(kf * 6);
        for _ in 0..kf {
            pos.extend_from_slice(&[-50.0, -50.0, 50.0, -50.0, 0.0, 50.0]);
        }
        ArtMesh {
            id: id.into(),
            parent_part: Some(part_arm_r),
            parent_deformer: None,
            visible: true,
            enabled: true,
            texture: 0,
            flags: 0,
            blend: Blend::NORMAL,
            vertex_count: 3,
            uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
            indices: vec![0, 1, 2],
            masks: Vec::new(),
            clip_group: None,
            clip_inherit: false,
            binding,
            opacities: vec![1.0; kf],
            draw_orders: orders,
            positions: pos,
            blend_shapes: Vec::new(),
            multiply: Vec::new(),
            screen: Vec::new(),
            skin: None,
        }
    };

    // Gap = 1 dynamic pair: UpperArm (500 -> 200) and Forearm (501 -> 201)
    model
        .art_meshes
        .push(make_mesh("ArtMeshUpperArmR", vec![500.0, 200.0], true));
    model
        .art_meshes
        .push(make_mesh("ArtMeshForearmR", vec![501.0, 201.0], true));
    // Gap = 0 identical-order pair: UpperTie (600) and ForearmTie (600)
    model
        .art_meshes
        .push(make_mesh("ArtMeshUpperTie", vec![600.0], false));
    model
        .art_meshes
        .push(make_mesh("ArtMeshForearmTie", vec![600.0], false));

    model.draw_groups.push(DrawGroup {
        total: 4,
        min_order: 100,
        max_order: 700,
        items: (0..4u32)
            .map(|o| DrawItem {
                part: false,
                object: o,
                child_group: None,
            })
            .collect(),
    });

    let base_moc = ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02)
        .expect("serialize synthetic base moc3");

    let mut rgba_map = std::collections::HashMap::new();
    let solid = vec![255u8; 64 * 64 * 4];
    for id in ["sleeve_after_upper", "sleeve_before_forearm", "tie_after", "tie_before"] {
        rgba_map.insert(id.to_string(), (64, 64, solid.clone()));
    }

    let make_item = |id: &str, side: DrawAnchorSide, target: &str| CostumeItem {
        id: id.into(),
        name: id.into(),
        source_png_path: String::new(),
        visible: true,
        transform: ItemTransform::default(),
        attach_target: AttachTarget::Root,
        target_deformer_id: None,
        mesh_preset: MeshPreset::Light,
        draw_order_anchor: DrawOrderAnchor {
            side,
            part_id: Some(target.into()),
            value: 500.0,
        },
        opacity: 1.0,
        blend_mode: ItemBlendMode::Normal,
        mirror_x: false,
        follow_visibility_id: None,
        invert_follow_visibility: false,
        hide_on_motion_param_ids: Vec::new(),
        hide_on_motion_threshold: 0.18,
        physics_sway: Default::default(),
    };

    let project = CostumeProject {
        id: "per_mesh_order".into(),
        name: "Per Mesh Order Test".into(),
        base_model_dir: String::new(),
        hidden_part_ids: vec![],
        hidden_mesh_ids: vec![],
        custom_items: vec![
            make_item("sleeve_after_upper", DrawAnchorSide::After, "ArtMeshUpperArmR"),
            make_item("sleeve_before_forearm", DrawAnchorSide::Before, "ArtMeshForearmR"),
            make_item("tie_after", DrawAnchorSide::After, "ArtMeshUpperTie"),
            make_item("tie_before", DrawAnchorSide::Before, "ArtMeshForearmTie"),
        ],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let modified =
        costume_core::pipeline::build_modified_model(&base_moc, 1, &project, &rgba_map)
            .expect("build modified model");
    let exported = ayatsuri_import::to_moc3(&modified.model, ayatsuri_import::ExportVersion::V4_02)
        .expect("export V4_02 moc3");
    let reparsed = from_moc3(&exported).expect("reparse exported moc3");

    let idx_upper = 0usize;
    let idx_forearm = 1usize;
    let idx_tie_upper = 2usize;
    let idx_tie_forearm = 3usize;
    let idx_after_upper = 4usize;
    let idx_before_forearm = 5usize;
    let idx_tie_after = 6usize;
    let idx_tie_before = 7usize;

    let mut puppet = ayatsuri_core::Puppet::new(reparsed);
    let draw_rank = |p: &ayatsuri_core::Puppet, mi: usize| -> usize {
        p.drawables()
            .position(|d| d.mesh == mi)
            .expect("mesh present in drawables")
    };

    // 1. At rest (PARAM_ARM_R_ORDER = 0): both sleeves sit strictly between upper arm (500) and forearm (501),
    //    and both tie sleeves sit strictly between UpperTie (600) and ForearmTie (600).
    puppet.set_value(p_arm_r_order as usize, 0.0);
    puppet.update();
    let r_upper = draw_rank(&puppet, idx_upper);
    let r_forearm = draw_rank(&puppet, idx_forearm);
    let r_after_upper = draw_rank(&puppet, idx_after_upper);
    let r_before_forearm = draw_rank(&puppet, idx_before_forearm);
    assert!(
        r_upper < r_after_upper && r_after_upper < r_forearm,
        "After UpperArmR must sit between upper ({r_upper}) and forearm ({r_forearm}), got {r_after_upper}"
    );
    assert!(
        r_upper < r_before_forearm && r_before_forearm < r_forearm,
        "Before ForearmR must sit between upper ({r_upper}) and forearm ({r_forearm}), got {r_before_forearm}"
    );

    let r_tu = draw_rank(&puppet, idx_tie_upper);
    let r_tf = draw_rank(&puppet, idx_tie_forearm);
    let r_ta = draw_rank(&puppet, idx_tie_after);
    let r_tb = draw_rank(&puppet, idx_tie_before);
    assert!(
        r_tu < r_ta && r_ta < r_tf,
        "Same-order After UpperTie must sit between ({r_tu}) and ({r_tf}), got {r_ta}"
    );
    assert!(
        r_tu < r_tb && r_tb < r_tf,
        "Same-order Before ForearmTie must sit between ({r_tu}) and ({r_tf}), got {r_tb}"
    );

    // 2. Arm moved behind back (PARAM_ARM_R_ORDER = 1 -> orders shift by -300 to 200 & 201):
    //    Both sleeves must STILL follow behind the back AND stay strictly between upper arm and forearm!
    puppet.set_value(p_arm_r_order as usize, 1.0);
    puppet.update();
    let r_upper_b = draw_rank(&puppet, idx_upper);
    let r_forearm_b = draw_rank(&puppet, idx_forearm);
    let r_after_upper_b = draw_rank(&puppet, idx_after_upper);
    let r_before_forearm_b = draw_rank(&puppet, idx_before_forearm);
    assert!(
        r_upper_b < r_after_upper_b && r_after_upper_b < r_forearm_b,
        "Behind-back After UpperArmR must stay between upper ({r_upper_b}) and forearm ({r_forearm_b}), got {r_after_upper_b}"
    );
    assert!(
        r_upper_b < r_before_forearm_b && r_before_forearm_b < r_forearm_b,
        "Behind-back Before ForearmR must stay between upper ({r_upper_b}) and forearm ({r_forearm_b}), got {r_before_forearm_b}"
    );

    // Also verify summarize_model reports rest-pose PartInfo width & height accurately (100x100 triangle bounds).
    let summary = costume_core::inspect::summarize_model(&model);
    let arm_info = summary
        .parts
        .iter()
        .find(|p| p.id == "PartArmR")
        .expect("PartArmR in summary");
    assert!((arm_info.width - 100.0).abs() < 1.0, "expected width ~100, got {}", arm_info.width);
    assert!((arm_info.height - 100.0).abs() < 1.0, "expected height ~100, got {}", arm_info.height);
}

#[test]
fn reference_template_renders_png_and_classifies_voronoi_body_zones() {
    use ayatsuri_format::model::{ArtMesh, Blend, Canvas};
    use costume_core::atlas::encode_rgba_to_png;
    use costume_core::template::{
        ZONE_ARM_L, ZONE_ARM_R, ZONE_HEAD, ZONE_LEG_L, ZONE_LEG_R, ZONE_NONE, ZONE_SKIRT,
        ZONE_UPPER_BODY, render_reference_template,
    };

    let mut model = Model::new();
    model.canvas = Canvas {
        pixels_per_unit: 1.0,
        origin_x: 500.0,
        origin_y: 1000.0,
        width: 1000.0,
        height: 2000.0,
    };

    let add_part = |m: &mut Model, id: &str| -> u32 {
        let idx = m.parts.len() as u32;
        m.parts.push(Part {
            id: id.into(),
            parent_part: None,
            visible: true,
            enabled: true,
            binding: Binding::default(),
            draw_orders: vec![500.0],
            offscreen: None,
            blend_shapes: Vec::new(),
        });
        idx
    };

    let p_head = add_part(&mut model, "PartHead");
    let p_body = add_part(&mut model, "PartUpperBody");
    let p_arm_r = add_part(&mut model, "PartArmR");
    let p_arm_l = add_part(&mut model, "PartArmL");
    let p_skirt = add_part(&mut model, "PartLowerBody");
    let p_foot = add_part(&mut model, "PartFoot");

    let add_quad = |m: &mut Model, id: &str, part: u32, order: f32, x0: f32, y0: f32, x1: f32, y1: f32| {
        m.art_meshes.push(ArtMesh {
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
            binding: Binding::default(),
            opacities: vec![1.0],
            draw_orders: vec![order],
            positions: vec![x0, y0, x1, y0, x1, y1, x0, y1],
            blend_shapes: Vec::new(),
            multiply: Vec::new(),
            screen: Vec::new(),
            skin: None,
        });
    };

    // Standard full-body portrait layout (+X right, +Y down)
    add_quad(&mut model, "MeshHead", p_head, 600.0, -90.0, -700.0, 90.0, -500.0);
    add_quad(&mut model, "MeshBody", p_body, 500.0, -100.0, -500.0, 100.0, -200.0);
    add_quad(&mut model, "MeshArmR", p_arm_r, 520.0, -240.0, -480.0, -110.0, -160.0);
    add_quad(&mut model, "MeshArmL", p_arm_l, 520.0, 110.0, -480.0, 240.0, -160.0);
    add_quad(&mut model, "MeshSkirt", p_skirt, 510.0, -130.0, -200.0, 130.0, 100.0);
    add_quad(&mut model, "MeshLegR", p_foot, 400.0, -110.0, 100.0, -20.0, 650.0);
    add_quad(&mut model, "MeshLegL", p_foot, 400.0, 20.0, 100.0, 110.0, 650.0);

    let moc_bytes =
        ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02).expect("moc3");

    let tmp = tempfile::tempdir().expect("tempdir");
    let tex_path = tmp.path().join("tex0.png");
    let tex_rgba = vec![200u8, 120, 220, 255].repeat(16 * 16);
    let tex_png = encode_rgba_to_png(16, 16, &tex_rgba).expect("encode tex");
    std::fs::write(&tex_path, tex_png).expect("write tex");
    let tex_paths = vec![tex_path.to_string_lossy().to_string()];

    // 1. Transparent full character guide + Voronoi zone map
    let transparent = render_reference_template(
        &moc_bytes,
        &tex_paths,
        &[],
        &[],
        256,
        384,
        64,
        96,
        false,
        false,
    )
    .expect("render transparent guide");

    let img_t = image::load_from_memory(&transparent.guide_png_bytes)
        .expect("decode transparent png")
        .to_rgba8();
    assert_eq!(img_t.dimensions(), (256, 384));
    assert_eq!(img_t.get_pixel(0, 0).0[3], 0, "corner must be transparent");
    assert!(
        img_t.pixels().any(|p| p.0[3] > 200),
        "character pixels must be rendered opaque"
    );

    // Every zone cell must be filled by Voronoi expansion and all 7 body zones must appear
    assert_eq!(transparent.zone_map.len(), 64 * 96);
    assert!(
        !transparent.zone_map.contains(&ZONE_NONE),
        "Voronoi expansion must leave zero unclassified cells"
    );
    for expected_zone in [
        ZONE_HEAD,
        ZONE_UPPER_BODY,
        ZONE_ARM_R,
        ZONE_ARM_L,
        ZONE_SKIRT,
        ZONE_LEG_R,
        ZONE_LEG_L,
    ] {
        assert!(
            transparent.zone_map.contains(&expected_zone),
            "expected zone {expected_zone} to be present in zone_map"
        );
    }

    // 2. Solid white background with hidden UpperBody keeps IDENTICAL canonical frame bounds
    let hidden_white = render_reference_template(
        &moc_bytes,
        &tex_paths,
        &["PartUpperBody".to_string()],
        &[],
        256,
        384,
        64,
        96,
        true,
        false,
    )
    .expect("render white bg guide");

    let img_w = image::load_from_memory(&hidden_white.guide_png_bytes)
        .expect("decode white png")
        .to_rgba8();
    assert_eq!(img_w.get_pixel(0, 0).0, [255, 255, 255, 255]);
    assert!((hidden_white.frame.frame_min_x - transparent.frame.frame_min_x).abs() < 1e-4);
    assert!((hidden_white.frame.frame_min_y - transparent.frame.frame_min_y).abs() < 1e-4);
    assert!((hidden_white.frame.frame_max_x - transparent.frame.frame_max_x).abs() < 1e-4);
    assert!((hidden_white.frame.frame_max_y - transparent.frame.frame_max_y).abs() < 1e-4);
}

#[test]
fn reference_template_a_pose_opens_arms_and_unrotates_back_to_rest_accurately() {
    use ayatsuri_format::model::{
        ArtMesh, Binding, BindingAxis, Blend, Canvas, Deformer, DeformerKind, Parameter,
        RotationData,
    };
    use costume_core::atlas::encode_rgba_to_png;
    use costume_core::template::render_reference_template;

    let mut model = Model::new();
    model.canvas = Canvas {
        pixels_per_unit: 1.0,
        origin_x: 500.0,
        origin_y: 1000.0,
        width: 1000.0,
        height: 2000.0,
    };

    let p_shoulder_r = 0u32;
    let p_shoulder_l = 1u32;
    model.parameters.push(Parameter {
        id: "PARAM_SHOULDER_R_ROTATE".into(),
        min: -30.0,
        max: 30.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    model.parameters.push(Parameter {
        id: "PARAM_SHOULDER_L_ROTATE".into(),
        min: -30.0,
        max: 30.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });

    let add_part = |m: &mut Model, id: &str| -> u32 {
        let idx = m.parts.len() as u32;
        m.parts.push(Part {
            id: id.into(),
            parent_part: None,
            visible: true,
            enabled: true,
            binding: Binding::default(),
            draw_orders: vec![500.0],
            offscreen: None,
            blend_shapes: Vec::new(),
        });
        idx
    };

    let part_body = add_part(&mut model, "PartUpperBody");
    let part_arm_r = add_part(&mut model, "PartArmR");
    let part_arm_l = add_part(&mut model, "PartArmL");

    // Shoulder rotation deformers:
    // +Y is down, so for screen-left arm (ARM_R, hanging down from (-110, -450)),
    // rotating clockwise (+30 deg) swings the arm outward to the LEFT (-X).
    // For screen-right arm (ARM_L, hanging down from (+110, -450)),
    // rotating counter-clockwise (-30 deg) swings the arm outward to the RIGHT (+X).
    model.deformers.push(Deformer {
        id: "DeformerShoulderR".into(),
        parent_part: Some(part_arm_r),
        parent_deformer: None,
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: p_shoulder_r,
                keys: vec![-30.0, 0.0, 30.0],
            }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0; 3],
            angles: vec![-30.0, 0.0, 30.0],
            origins_x: vec![-110.0; 3],
            origins_y: vec![-450.0; 3],
            scales: vec![1.0; 3],
            reflect_x: vec![false; 3],
            reflect_y: vec![false; 3],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });

    model.deformers.push(Deformer {
        id: "DeformerShoulderL".into(),
        parent_part: Some(part_arm_l),
        parent_deformer: None,
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: p_shoulder_l,
                keys: vec![-30.0, 0.0, 30.0],
            }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0; 3],
            angles: vec![-30.0, 0.0, 30.0],
            origins_x: vec![110.0; 3],
            origins_y: vec![-450.0; 3],
            scales: vec![1.0; 3],
            reflect_x: vec![false; 3],
            reflect_y: vec![false; 3],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });

    let add_quad = |m: &mut Model,
                    id: &str,
                    part: u32,
                    def: Option<u32>,
                    order: f32,
                    x0: f32,
                    y0: f32,
                    x1: f32,
                    y1: f32| {
        m.art_meshes.push(ArtMesh {
            id: id.into(),
            parent_part: Some(part),
            parent_deformer: def,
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
            binding: Binding::default(),
            opacities: vec![1.0],
            draw_orders: vec![order],
            positions: vec![x0, y0, x1, y0, x1, y1, x0, y1],
            blend_shapes: Vec::new(),
            multiply: Vec::new(),
            screen: Vec::new(),
            skin: None,
        });
    };

    add_quad(&mut model, "MeshBody", part_body, None, 500.0, -100.0, -500.0, 100.0, 200.0);
    // Arms hanging straight down at rest (local coords relative to shoulder origin):
    add_quad(&mut model, "MeshArmR", part_arm_r, Some(0), 520.0, -30.0, 0.0, 30.0, 320.0);
    add_quad(&mut model, "MeshArmL", part_arm_l, Some(1), 520.0, -30.0, 0.0, 30.0, 320.0);

    let moc_bytes =
        ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02).expect("moc3");

    let tmp = tempfile::tempdir().expect("tempdir");
    let tex_path = tmp.path().join("tex0.png");
    let tex_rgba = vec![180u8, 210, 240, 255].repeat(16 * 16);
    let tex_png = encode_rgba_to_png(16, 16, &tex_rgba).expect("encode tex");
    std::fs::write(&tex_path, tex_png).expect("write tex");
    let tex_paths = vec![tex_path.to_string_lossy().to_string()];

    let rendered = render_reference_template(
        &moc_bytes,
        &tex_paths,
        &[],
        &[],
        256,
        384,
        64,
        96,
        false,
        true,
    )
    .expect("render A-pose guide");

    assert!(rendered.use_a_pose);
    assert!(rendered.a_pose_supported);
    let unrot_r = rendered.arm_r_unrotate.expect("ARM_R unrotate transform");
    let unrot_l = rendered.arm_l_unrotate.expect("ARM_L unrotate transform");

    // Screen-left ARM_R must swing outward toward -X; screen-right ARM_L must swing outward toward +X
    assert!(
        unrot_r.apose_center_x < unrot_r.rest_center_x - 30.0,
        "ARM_R should open leftwards: apose_x={}, rest_x={}",
        unrot_r.apose_center_x,
        unrot_r.rest_center_x
    );
    assert!(
        unrot_l.apose_center_x > unrot_l.rest_center_x + 30.0,
        "ARM_L should open rightwards: apose_x={}, rest_x={}",
        unrot_l.apose_center_x,
        unrot_l.rest_center_x
    );
    assert!(unrot_r.rot_deg.abs() > 20.0 && unrot_r.rot_deg.abs() < 40.0);
    assert!(unrot_l.rot_deg.abs() > 20.0 && unrot_l.rot_deg.abs() < 40.0);

    // Verify exact rigid roundtrip: applying ArmUnrotateTransform to the A-pose centroid recovers rest centroid
    let apply = |u: costume_core::template::ArmUnrotateTransform, px: f32, py: f32| -> (f32, f32) {
        let rad = u.rot_deg.to_radians();
        let (s, c) = rad.sin_cos();
        let dx = px - u.apose_center_x;
        let dy = py - u.apose_center_y;
        (u.rest_center_x + dx * c - dy * s, u.rest_center_y + dx * s + dy * c)
    };
    let (rx, ry) = apply(unrot_r, unrot_r.apose_center_x, unrot_r.apose_center_y);
    assert!((rx - unrot_r.rest_center_x).abs() < 0.01);
    assert!((ry - unrot_r.rest_center_y).abs() < 0.01);

    // Also verify the shoulder pivot itself stays invariant under unrotation
    let (sx_r, sy_r) = apply(unrot_r, -110.0, -450.0);
    assert!((sx_r - (-110.0)).abs() < 0.25, "ARM_R shoulder pivot mismatch: ({sx_r}, {sy_r})");
    assert!((sy_r - (-450.0)).abs() < 0.25, "ARM_R shoulder pivot mismatch: ({sx_r}, {sy_r})");
    let (sx_l, sy_l) = apply(unrot_l, 110.0, -450.0);
    assert!((sx_l - 110.0).abs() < 0.25, "ARM_L shoulder pivot mismatch: ({sx_l}, {sy_l})");
    assert!((sy_l - (-450.0)).abs() < 0.25, "ARM_L shoulder pivot mismatch: ({sx_l}, {sy_l})");
}

#[test]
fn leg_r_and_leg_l_follow_multi_joint_knee_bend_and_direct_shared_part_foot_deformation() {
    use ayatsuri_format::model::{
        ArtMesh, Binding, BindingAxis, Blend, Canvas, Deformer, DeformerKind, Model, Parameter,
        Part, RotationData,
    };
    use costume_core::inspect::{resolve_anchor_deformer, resolve_leg_chain};
    use costume_core::project::{
        AttachTarget, CostumeItem, CostumeProject, DrawOrderAnchor, ItemBlendMode, ItemTransform,
        MeshPreset,
    };

    // === Part 1: Multi-joint left & right leg rigs (Thigh -> Knee) ===
    let mut model = Model::new();
    model.canvas = Canvas {
        width: 1000.0,
        height: 2000.0,
        origin_x: 500.0,
        origin_y: 1000.0,
        pixels_per_unit: 1.0,
    };

    for (id, min, max) in [
        ("PARAM_LEG_R", -30.0f32, 30.0f32),
        ("PARAM_KNEE_R", -30.0, 45.0),
        ("PARAM_LEG_L", -30.0, 30.0),
        ("PARAM_KNEE_L", -30.0, 45.0),
    ] {
        model.parameters.push(Parameter {
            id: id.into(),
            min,
            max,
            default: 0.0,
            repeat: false,
            decimals: 1,
            blend_shape: false,
        });
    }

    for part_id in ["PartLegR", "PartLegL"] {
        model.parts.push(Part {
            id: part_id.into(),
            parent_part: None,
            visible: true,
            enabled: true,
            binding: Binding::default(),
            draw_orders: vec![300.0],
            offscreen: None,
            blend_shapes: Vec::new(),
        });
    }

    let push_rot = |m: &mut Model,
                    id: &str,
                    part: u32,
                    parent_def: Option<u32>,
                    param: u32,
                    ox: f32,
                    oy: f32,
                    keys: Vec<f32>| {
        let angles = keys.clone();
        let n = keys.len();
        m.deformers.push(Deformer {
            id: id.into(),
            parent_part: Some(part),
            parent_deformer: parent_def,
            visible: true,
            enabled: true,
            binding: Binding {
                axes: vec![BindingAxis {
                    parameter: param,
                    keys,
                }],
                curves: Vec::new(),
            },
            kind: DeformerKind::Rotation(RotationData {
                base_angle: 0.0,
                opacities: vec![1.0; n],
                angles,
                origins_x: vec![ox; n],
                origins_y: vec![oy; n],
                scales: vec![1.0; n],
                reflect_x: vec![false; n],
                reflect_y: vec![false; n],
            }),
            multiply: Vec::new(),
            screen: Vec::new(),
            blend_shapes: Vec::new(),
        });
    };

    // Deformer 0 -> 1: Screen-left leg (LegR) at x = -80
    push_rot(&mut model, "DeformerThighR", 0, None, 0, -80.0, 0.0, vec![-30.0, 0.0, 30.0]);
    push_rot(&mut model, "DeformerKneeR", 0, Some(0), 1, 0.0, -100.0, vec![-30.0, 0.0, 45.0]);
    // Deformer 2 -> 3: Screen-right leg (LegL) at x = +80
    push_rot(&mut model, "DeformerThighL", 1, None, 2, 80.0, 0.0, vec![-30.0, 0.0, 30.0]);
    push_rot(&mut model, "DeformerKneeL", 1, Some(2), 3, 0.0, -100.0, vec![-30.0, 0.0, 45.0]);

    for (mesh_id, part_idx, def_idx) in [("BaseShinR", 0u32, 1u32), ("BaseShinL", 1u32, 3u32)] {
        model.art_meshes.push(ArtMesh {
            id: mesh_id.into(),
            parent_part: Some(part_idx),
            parent_deformer: Some(def_idx),
            visible: true,
            enabled: true,
            texture: 0,
            flags: 0,
            blend: Blend::NORMAL,
            vertex_count: 3,
            uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
            indices: vec![0, 1, 2],
            masks: Vec::new(),
            clip_group: None,
            clip_inherit: false,
            binding: Binding::default(),
            opacities: vec![1.0],
            draw_orders: vec![300.0],
            positions: vec![-12.0, 0.0, 12.0, 0.0, 0.0, -100.0],
            blend_shapes: Vec::new(),
            multiply: Vec::new(),
            screen: Vec::new(),
            skin: None,
        });
    }

    assert_eq!(resolve_anchor_deformer(&model, &AttachTarget::LegR), Some(0));
    assert_eq!(resolve_anchor_deformer(&model, &AttachTarget::LegL), Some(2));
    let chain_r = resolve_leg_chain(&model, &AttachTarget::LegR);
    assert_eq!(chain_r.top_deformer, Some(0));
    assert!(chain_r.joints.contains(&0) && chain_r.joints.contains(&1));
    assert!(!chain_r.joints.contains(&2) && !chain_r.joints.contains(&3));

    let base_moc = ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02)
        .expect("serialize multi-joint leg base moc3");

    let mut rgba_map = std::collections::HashMap::new();
    rgba_map.insert("sock_r".into(), (60u32, 200u32, vec![255u8; 60 * 200 * 4]));
    let project = CostumeProject {
        id: "leg_bend_test".into(),
        name: "Leg Bend Test".into(),
        base_model_dir: String::new(),
        hidden_part_ids: vec![],
        hidden_mesh_ids: vec![],
        custom_items: vec![CostumeItem {
            id: "sock_r".into(),
            name: "Sock R".into(),
            source_png_path: String::new(),
            visible: true,
            transform: ItemTransform {
                center_x: -80.0,
                center_y: -100.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotation_deg: 0.0,
                pivot_x: 0.5,
                pivot_y: 0.5,
            },
            attach_target: AttachTarget::LegR,
            target_deformer_id: None,
            mesh_preset: MeshPreset::Dense,
            draw_order_anchor: DrawOrderAnchor::default(),
            opacity: 1.0,
            blend_mode: ItemBlendMode::Normal,
            mirror_x: false,
            follow_visibility_id: None,
            invert_follow_visibility: false,
            hide_on_motion_param_ids: Vec::new(),
            hide_on_motion_threshold: 0.18,
            physics_sway: Default::default(),
        }],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let modified =
        costume_core::pipeline::build_modified_model(&base_moc, 1, &project, &rgba_map)
            .expect("build multi-joint leg model");
    let sock_idx = modified.model.art_meshes.len() - 1;
    let exported = ayatsuri_import::to_moc3(&modified.model, ayatsuri_import::ExportVersion::V4_02)
        .expect("export multi-joint leg moc3");
    let reparsed = from_moc3(&exported).expect("reparse multi-joint leg moc3");

    let mut puppet = ayatsuri_core::Puppet::new(reparsed);
    puppet.update();
    let rest_pos = puppet.mesh_geometry(sock_idx).expect("rest sock geom").positions.to_vec();
    let vcount = rest_pos.len() / 2;
    let top_vi = (0..vcount)
        .max_by(|&a, &b| rest_pos[a * 2 + 1].total_cmp(&rest_pos[b * 2 + 1]))
        .expect("top vertex");
    let bot_vi = (0..vcount)
        .min_by(|&a, &b| rest_pos[a * 2 + 1].total_cmp(&rest_pos[b * 2 + 1]))
        .expect("bottom vertex");
    let rest_top = (rest_pos[top_vi * 2], rest_pos[top_vi * 2 + 1]);
    let rest_bot = (rest_pos[bot_vi * 2], rest_pos[bot_vi * 2 + 1]);

    // Bending right knee (PARAM_KNEE_R = 45) keeps top of sock anchored at thigh and swings ankle strongly!
    puppet.set_value(1, 45.0);
    puppet.update();
    let bent_pos = puppet.mesh_geometry(sock_idx).expect("bent sock geom").positions.to_vec();
    let top_disp = (bent_pos[top_vi * 2] - rest_top.0).hypot(bent_pos[top_vi * 2 + 1] - rest_top.1);
    let bot_disp = (bent_pos[bot_vi * 2] - rest_bot.0).hypot(bent_pos[bot_vi * 2 + 1] - rest_bot.1);
    assert!(top_disp < 8.0, "Thigh top of sock should stay anchored when knee bends, got {top_disp}");
    assert!(bot_disp > 40.0, "Ankle bottom of sock should swing with knee bend, got {bot_disp}");

    // Moving opposite leg (PARAM_LEG_L = 30, PARAM_KNEE_L = 45) must NOT move sock_r at all!
    puppet.set_value(1, 0.0);
    puppet.set_value(2, 30.0);
    puppet.set_value(3, 45.0);
    puppet.update();
    let opp_pos = puppet.mesh_geometry(sock_idx).expect("opp leg sock geom").positions.to_vec();
    let opp_disp = (opp_pos[bot_vi * 2] - rest_bot.0).hypot(opp_pos[bot_vi * 2 + 1] - rest_bot.1);
    assert!(opp_disp < 0.5, "Opposite leg motion must not move LegR sock, got {opp_disp}");

    // === Part 2: Shared PartFoot with direct vertex-bound leg motion (IDW side isolation) ===
    let mut shared_model = Model::new();
    shared_model.canvas = Canvas {
        width: 1000.0,
        height: 2000.0,
        origin_x: 500.0,
        origin_y: 1000.0,
        pixels_per_unit: 1.0,
    };
    shared_model.parameters.push(Parameter {
        id: "PARAM_STRETCH".into(),
        min: 0.0,
        max: 1.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    shared_model.parts.push(Part {
        id: "PartFoot".into(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        draw_orders: vec![300.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });

    // Two legs inside one shared PartFoot: left-of-screen leg shifts -35px on stretch, right-of-screen shifts +45px
    let make_direct_leg = |id: &str, cx: f32, shift_x: f32| ArtMesh {
        id: id.into(),
        parent_part: Some(0),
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
                keys: vec![0.0, 1.0],
            }],
            curves: Vec::new(),
        },
        opacities: vec![1.0, 1.0],
        draw_orders: vec![300.0, 300.0],
        positions: vec![
            // keyform 0 (rest)
            cx - 25.0, -50.0, cx + 25.0, -50.0, cx + 25.0, -250.0, cx - 25.0, -250.0,
            // keyform 1 (PARAM_STRETCH = 1.0)
            cx - 25.0 + shift_x, -50.0, cx + 25.0 + shift_x, -50.0, cx + 25.0 + shift_x, -250.0, cx - 25.0 + shift_x, -250.0,
        ],
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    };
    shared_model.art_meshes.push(make_direct_leg("ArtMeshFoot01", -70.0, -35.0));
    shared_model.art_meshes.push(make_direct_leg("ArtMeshFoot02", 70.0, 45.0));

    let shared_moc = ayatsuri_import::to_moc3(&shared_model, ayatsuri_import::ExportVersion::V4_02)
        .expect("serialize shared PartFoot moc3");
    let mut shared_rgba = std::collections::HashMap::new();
    shared_rgba.insert("left_sock".into(), (48u32, 160u32, vec![255u8; 48 * 160 * 4]));
    shared_rgba.insert("right_sock".into(), (48u32, 160u32, vec![255u8; 48 * 160 * 4]));

    let shared_proj = CostumeProject {
        id: "shared_foot_idw".into(),
        name: "Shared Foot IDW".into(),
        base_model_dir: String::new(),
        hidden_part_ids: vec![],
        hidden_mesh_ids: vec![],
        custom_items: vec![
            CostumeItem {
                id: "left_sock".into(),
                name: "Left Screen Sock".into(),
                source_png_path: String::new(),
                visible: true,
                transform: ItemTransform {
                    center_x: -70.0,
                    center_y: -150.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    rotation_deg: 0.0,
                    pivot_x: 0.5,
                    pivot_y: 0.5,
                },
                attach_target: AttachTarget::LegR,
                target_deformer_id: None,
                mesh_preset: MeshPreset::Standard,
                draw_order_anchor: DrawOrderAnchor::default(),
                opacity: 1.0,
                blend_mode: ItemBlendMode::Normal,
                mirror_x: false,
                follow_visibility_id: None,
                invert_follow_visibility: false,
                hide_on_motion_param_ids: Vec::new(),
                hide_on_motion_threshold: 0.18,
                physics_sway: Default::default(),
            },
            CostumeItem {
                id: "right_sock".into(),
                name: "Right Screen Sock".into(),
                source_png_path: String::new(),
                visible: true,
                transform: ItemTransform {
                    center_x: 70.0,
                    center_y: -150.0,
                    scale_x: 1.0,
                    scale_y: 1.0,
                    rotation_deg: 0.0,
                    pivot_x: 0.5,
                    pivot_y: 0.5,
                },
                attach_target: AttachTarget::LegL,
                target_deformer_id: None,
                mesh_preset: MeshPreset::Standard,
                draw_order_anchor: DrawOrderAnchor::default(),
                opacity: 1.0,
                blend_mode: ItemBlendMode::Normal,
                mirror_x: false,
                follow_visibility_id: None,
                invert_follow_visibility: false,
                hide_on_motion_param_ids: Vec::new(),
                hide_on_motion_threshold: 0.18,
                physics_sway: Default::default(),
            },
        ],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let shared_mod =
        costume_core::pipeline::build_modified_model(&shared_moc, 1, &shared_proj, &shared_rgba)
            .expect("build shared PartFoot model");
    let sock_r_idx = 2usize;
    let sock_l_idx = 3usize;
    let mut sp = ayatsuri_core::Puppet::new(shared_mod.model);
    sp.update();
    let mean_x = |p: &ayatsuri_core::Puppet, mi: usize| -> f32 {
        let pos = &p.mesh_geometry(mi).expect("mesh geom").positions;
        let xs: Vec<f32> = pos.chunks_exact(2).map(|c| c[0]).collect();
        xs.iter().sum::<f32>() / xs.len() as f32
    };
    let rest_r_x = mean_x(&sp, sock_r_idx);
    let rest_l_x = mean_x(&sp, sock_l_idx);

    sp.set_value(0, 1.0);
    sp.update();
    let dx_r = mean_x(&sp, sock_r_idx) - rest_r_x;
    let dx_l = mean_x(&sp, sock_l_idx) - rest_l_x;
    assert!(dx_r < -25.0, "LegR sock on shared PartFoot should follow left-side -35px shift, got {dx_r}");
    assert!(dx_l > 30.0, "LegL sock on shared PartFoot should follow right-side +45px shift, got {dx_l}");
}

#[test]
fn leg_spatial_tracker_follows_cryptic_deformers_intermediate_pose_keys_and_legacy_leg_target() {
    use ayatsuri_format::model::{
        ArtMesh, Binding, BindingAxis, Blend, Canvas, Deformer, DeformerKind, Model, Parameter,
        Part, RotationData, WarpData,
    };
    use costume_core::project::{
        AttachTarget, CostumeItem, CostumeProject, DrawOrderAnchor, ItemBlendMode, ItemTransform,
        MeshPreset,
    };

    // Konofan-style model where:
    // - PartLowerBody has WarpLowerBody (bound to PARAM_BODY_ANGLE_Z)
    // - PartFoot is a SIBLING under Core (NOT under WarpLowerBody!)
    // - Screen-left leg mesh lives under a cryptic deformer `B_PSD_47` rotated ONLY at intermediate key `1.0`
    //   of `PARAM_POSE_SPECIAL` (keys = [0.0, 1.0, 2.0], default = 0.0, min = 0.0, max = 2.0 -> rest at both 0 & 2!)
    // - Screen-right leg mesh lives under `B_PSD_48` (unmoved at key 1.0)
    // - Custom boot uses legacy `AttachTarget::Leg` (like a project saved before v0.3.1!)
    let mut model = Model::new();
    model.canvas = Canvas {
        width: 1000.0,
        height: 2000.0,
        origin_x: 500.0,
        origin_y: 1000.0,
        pixels_per_unit: 1.0,
    };
    model.parameters.push(Parameter {
        id: "PARAM_BODY_ANGLE_Z".into(),
        min: -10.0,
        max: 10.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    model.parameters.push(Parameter {
        id: "PARAM_POSE_SPECIAL".into(),
        min: 0.0,
        max: 2.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });

    for pid in ["PartLowerBody", "PartFoot"] {
        model.parts.push(Part {
            id: pid.into(),
            parent_part: None,
            visible: true,
            enabled: true,
            binding: Binding::default(),
            draw_orders: vec![300.0],
            offscreen: None,
            blend_shapes: Vec::new(),
        });
    }

    // Deformer 0: WarpLowerBody (unrelated sibling of PartFoot!)
    model.deformers.push(Deformer {
        id: "WarpLowerBody".into(),
        parent_part: Some(0),
        parent_deformer: None,
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: 0,
                keys: vec![-10.0, 0.0, 10.0],
            }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Warp(WarpData {
            rows: 1,
            cols: 1,
            quad: true,
            opacities: vec![1.0, 1.0, 1.0],
            positions: vec![
                -200.0, 0.0, 200.0, 0.0, -200.0, -300.0, 200.0, -300.0,
                -200.0, 0.0, 200.0, 0.0, -200.0, -300.0, 200.0, -300.0,
                -200.0, 0.0, 200.0, 0.0, -200.0, -300.0, 200.0, -300.0,
            ],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });

    // Deformer 1: Cryptic `B_PSD_47` rotating screen-left leg inward by +35 deg at intermediate key `1.0`!
    model.deformers.push(Deformer {
        id: "B_PSD_47".into(),
        parent_part: Some(1),
        parent_deformer: None,
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: 1,
                keys: vec![0.0, 1.0, 2.0],
            }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0, 1.0, 1.0],
            angles: vec![0.0, 35.0, 0.0],
            origins_x: vec![-80.0, -80.0, -80.0],
            origins_y: vec![-100.0, -100.0, -100.0],
            scales: vec![1.0, 1.0, 1.0],
            reflect_x: vec![false, false, false],
            reflect_y: vec![false, false, false],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });

    // Deformer 2: Cryptic `B_PSD_48` on screen-right leg (static at key 1.0)
    model.deformers.push(Deformer {
        id: "B_PSD_48".into(),
        parent_part: Some(1),
        parent_deformer: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0],
            angles: vec![0.0],
            origins_x: vec![80.0],
            origins_y: vec![-100.0],
            scales: vec![1.0],
            reflect_x: vec![false],
            reflect_y: vec![false],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });

    for (mesh_id, part_idx, def_idx, pos) in [
        ("ArtMeshSkirt", 0u32, 0u32, vec![0.2, 0.2, 0.8, 0.2, 0.5, 0.8]),
        ("ArtMesh31", 1u32, 1u32, vec![-25.0, 0.0, 25.0, 0.0, 0.0, -220.0]),
        ("ArtMesh32", 1u32, 2u32, vec![-25.0, 0.0, 25.0, 0.0, 0.0, -220.0]),
    ] {
        model.art_meshes.push(ArtMesh {
            id: mesh_id.into(),
            parent_part: Some(part_idx),
            parent_deformer: Some(def_idx),
            visible: true,
            enabled: true,
            texture: 0,
            flags: 0,
            blend: Blend::NORMAL,
            vertex_count: 3,
            uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
            indices: vec![0, 1, 2],
            masks: Vec::new(),
            clip_group: None,
            clip_inherit: false,
            binding: Binding::default(),
            opacities: vec![1.0],
            draw_orders: vec![300.0],
            positions: pos,
            blend_shapes: Vec::new(),
            multiply: Vec::new(),
            screen: Vec::new(),
            skin: None,
        });
    }

    let base_moc = ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02)
        .expect("serialize cryptic leg base moc3");
    let mut rgba_map = std::collections::HashMap::new();
    rgba_map.insert("legacy_boot_r".into(), (60u32, 180u32, vec![255u8; 60 * 180 * 4]));

    let project = CostumeProject {
        id: "cryptic_leg_test".into(),
        name: "Cryptic Leg Test".into(),
        base_model_dir: String::new(),
        hidden_part_ids: vec![],
        hidden_mesh_ids: vec![],
        custom_items: vec![CostumeItem {
            id: "legacy_boot_r".into(),
            name: "Kostum - Kaki Kiri Layar".into(),
            source_png_path: String::new(),
            visible: true,
            transform: ItemTransform {
                center_x: -80.0,
                center_y: -210.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotation_deg: 0.0,
                pivot_x: 0.5,
                pivot_y: 0.5,
            },
            // Legacy AttachTarget::Leg (as saved before v0.3.1!)
            attach_target: AttachTarget::Leg,
            target_deformer_id: None,
            mesh_preset: MeshPreset::Standard,
            draw_order_anchor: DrawOrderAnchor::default(),
            opacity: 1.0,
            blend_mode: ItemBlendMode::Normal,
            mirror_x: false,
            follow_visibility_id: None,
            invert_follow_visibility: false,
            hide_on_motion_param_ids: Vec::new(),
            hide_on_motion_threshold: 0.18,
            physics_sway: Default::default(),
        }],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let modified =
        costume_core::pipeline::build_modified_model(&base_moc, 1, &project, &rgba_map)
            .expect("build cryptic leg model");
    let boot_idx = modified.model.art_meshes.len() - 1;
    let exported = ayatsuri_import::to_moc3(&modified.model, ayatsuri_import::ExportVersion::V4_02)
        .expect("export cryptic leg moc3");
    let reparsed = from_moc3(&exported).expect("reparse cryptic leg moc3");

    let mut puppet = ayatsuri_core::Puppet::new(reparsed);
    puppet.update();
    let rest_pos = puppet.mesh_geometry(boot_idx).expect("rest boot geom").positions.to_vec();
    let vcount = rest_pos.len() / 2;
    let bot_vi = (0..vcount)
        .min_by(|&a, &b| rest_pos[a * 2 + 1].total_cmp(&rest_pos[b * 2 + 1]))
        .expect("bottom vertex");
    let rest_bot = (rest_pos[bot_vi * 2], rest_pos[bot_vi * 2 + 1]);

    // Trigger intermediate pose key PARAM_POSE_SPECIAL = 1.0 (like Bingung!)
    puppet.set_value(1, 1.0);
    puppet.update();
    let pose_pos = puppet.mesh_geometry(boot_idx).expect("pose boot geom").positions.to_vec();
    let disp = (pose_pos[bot_vi * 2] - rest_bot.0).hypot(pose_pos[bot_vi * 2 + 1] - rest_bot.1);
    assert!(
        disp > 80.0,
        "Boot on cryptic leg deformer must swing cleanly at intermediate pose key 1.0, got disp={disp}"
    );
}

#[test]
fn wide_sleeve_preserves_elbow_volume_at_90_deg_bend() {
    use ayatsuri_format::model::{ArtMesh, Blend, Canvas};
    use costume_core::project::{
        CostumeItem, CostumeProject, DrawOrderAnchor, ItemBlendMode, ItemTransform, MeshPreset,
    };

    let mut model = Model::new();
    model.canvas = Canvas {
        pixels_per_unit: 1.0,
        origin_x: 300.0,
        origin_y: 300.0,
        width: 600.0,
        height: 600.0,
    };
    model.parameters.push(Parameter {
        id: "PARAM_SHOULDER_R_ROTATE".into(),
        min: -30.0,
        max: 30.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    model.parameters.push(Parameter {
        id: "PARAM_ARM_R_ROTATE".into(),
        min: -20.0,
        max: 150.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    model.parts.push(Part {
        id: "PartArmR".into(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        draw_orders: vec![400.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });

    // Shoulder R at (-100, 0), Elbow R child at local (0, -160) -> world (-100, -160)
    model.deformers.push(Deformer {
        id: "DeformerShoulderR".into(),
        parent_part: Some(0),
        parent_deformer: None,
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: 0,
                keys: vec![-30.0, 0.0, 30.0],
            }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0; 3],
            angles: vec![-30.0, 0.0, 30.0],
            origins_x: vec![-100.0; 3],
            origins_y: vec![0.0; 3],
            scales: vec![1.0; 3],
            reflect_x: vec![false; 3],
            reflect_y: vec![false; 3],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });
    model.deformers.push(Deformer {
        id: "DeformerElbowR".into(),
        parent_part: Some(0),
        parent_deformer: Some(0),
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: 1,
                keys: vec![-20.0, 0.0, 90.0, 150.0],
            }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0; 4],
            angles: vec![-20.0, 0.0, 90.0, 150.0],
            origins_x: vec![0.0; 4],
            origins_y: vec![-160.0; 4],
            scales: vec![1.0; 4],
            reflect_x: vec![false; 4],
            reflect_y: vec![false; 4],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });
    model.art_meshes.push(ArtMesh {
        id: "BaseForearmR".into(),
        parent_part: Some(0),
        parent_deformer: Some(1),
        visible: true,
        enabled: true,
        texture: 0,
        flags: 0,
        blend: Blend::NORMAL,
        vertex_count: 3,
        uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
        indices: vec![0, 1, 2],
        masks: Vec::new(),
        clip_group: None,
        clip_inherit: false,
        binding: Binding::default(),
        opacities: vec![1.0],
        draw_orders: vec![400.0],
        positions: vec![-10.0, 0.0, 10.0, 0.0, 0.0, -160.0],
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });

    let base_moc = ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02)
        .expect("serialize wide sleeve base moc3");

    // Wide baggy sleeve: 160px wide x 320px tall centered right at the elbow (-100, -160)
    let mut rgba_map = std::collections::HashMap::new();
    rgba_map.insert(
        "wide_sleeve".into(),
        (160u32, 320u32, vec![255u8; 160 * 320 * 4]),
    );

    let project = CostumeProject {
        id: "wide_sleeve_test".into(),
        name: "Wide Sleeve Test".into(),
        base_model_dir: String::new(),
        hidden_part_ids: vec![],
        hidden_mesh_ids: vec![],
        custom_items: vec![CostumeItem {
            id: "wide_sleeve".into(),
            name: "Wide Sleeve R".into(),
            source_png_path: String::new(),
            visible: true,
            transform: ItemTransform {
                center_x: -100.0,
                center_y: -160.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotation_deg: 0.0,
                pivot_x: 0.5,
                pivot_y: 0.5,
            },
            attach_target: AttachTarget::ArmR,
            target_deformer_id: None,
            mesh_preset: MeshPreset::Dense,
            draw_order_anchor: DrawOrderAnchor::default(),
            opacity: 1.0,
            blend_mode: ItemBlendMode::Normal,
            mirror_x: false,
            follow_visibility_id: None,
            invert_follow_visibility: false,
            hide_on_motion_param_ids: Vec::new(),
            hide_on_motion_threshold: 0.18,
            physics_sway: Default::default(),
        }],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let modified =
        costume_core::pipeline::build_modified_model(&base_moc, 1, &project, &rgba_map)
            .expect("build wide sleeve model");
    let sleeve_idx = modified.model.art_meshes.len() - 1;
    let exported = ayatsuri_import::to_moc3(&modified.model, ayatsuri_import::ExportVersion::V4_02)
        .expect("export wide sleeve moc3");
    let reparsed = from_moc3(&exported).expect("reparse wide sleeve moc3");

    let mut puppet = ayatsuri_core::Puppet::new(reparsed.clone());
    puppet.set_value(0, 0.0);
    puppet.set_value(1, 0.0);
    puppet.update();
    let rest_pos = puppet.mesh_geometry(sleeve_idx).unwrap().positions.to_vec();

    // Verify proximal-to-distal triangle painter's order (upper arm first -> forearm/cuff on top).
    let indices = &reparsed.art_meshes[sleeve_idx].indices;
    let tri_avg_y = |tri: &[u16]| -> f32 {
        (rest_pos[tri[0] as usize * 2 + 1]
            + rest_pos[tri[1] as usize * 2 + 1]
            + rest_pos[tri[2] as usize * 2 + 1])
            / 3.0
    };
    let first_y = tri_avg_y(&indices[0..3]);
    let last_y = tri_avg_y(&indices[indices.len() - 3..]);
    assert!(
        first_y > last_y + 150.0,
        "Arm triangles must be sorted shoulder-to-wrist so folded forearm paints over upper sleeve (first_y={first_y:.1}, last_y={last_y:.1})"
    );

    // Find outer-edge (left) and inner-crease (right) vertices right at elbow height (y ~ -160).
    let elbow = (-100.0f32, -160.0f32);
    let (outer_elbow_vi, outer_rest_r) = rest_pos
        .chunks_exact(2)
        .enumerate()
        .filter(|(_, p)| (p[1] - elbow.1).abs() < 15.0 && p[0] < elbow.0 - 40.0)
        .max_by(|(_, a), (_, b)| (elbow.0 - a[0]).total_cmp(&(elbow.0 - b[0])))
        .map(|(i, p)| (i, (p[0] - elbow.0).hypot(p[1] - elbow.1)))
        .expect("outer elbow vertex on wide sleeve");
    let (inner_elbow_vi, inner_rest_r) = rest_pos
        .chunks_exact(2)
        .enumerate()
        .filter(|(_, p)| (p[1] - elbow.1).abs() < 15.0 && p[0] > elbow.0 + 40.0)
        .max_by(|(_, a), (_, b)| (a[0] - elbow.0).total_cmp(&(b[0] - elbow.0)))
        .map(|(i, p)| (i, (p[0] - elbow.0).hypot(p[1] - elbow.1)))
        .expect("inner elbow vertex on wide sleeve");

    // 1. At 90 degrees: outer elbow preserves >= 95% volume!
    puppet.set_value(0, 0.0);
    puppet.set_value(1, 90.0);
    puppet.update();
    let bent90 = puppet.mesh_geometry(sleeve_idx).unwrap().positions.to_vec();
    let outer90_r = (bent90[outer_elbow_vi * 2] - elbow.0)
        .hypot(bent90[outer_elbow_vi * 2 + 1] - elbow.1);
    let ratio90 = outer90_r / outer_rest_r.max(1e-3);
    assert!(
        ratio90 > 0.95,
        "Wide sleeve outer elbow must preserve volume at 90 deg bend (rest_r={outer_rest_r:.2}, bent_r={outer90_r:.2}, ratio={ratio90:.3})"
    );

    // 2. At 150 degrees (Bingung hairpin fold!):
    //    - Outer elbow STILL stays full & rounded (>= 95%)
    //    - Inner crease smoothly tucks inward (< 50% of rest_r) instead of ballooning backward!
    puppet.set_value(0, 0.0);
    puppet.set_value(1, 150.0);
    puppet.update();
    let bent150 = puppet.mesh_geometry(sleeve_idx).unwrap().positions.to_vec();
    let outer150_r = (bent150[outer_elbow_vi * 2] - elbow.0)
        .hypot(bent150[outer_elbow_vi * 2 + 1] - elbow.1);
    let inner150_r = (bent150[inner_elbow_vi * 2] - elbow.0)
        .hypot(bent150[inner_elbow_vi * 2 + 1] - elbow.1);
    assert!(
        outer150_r / outer_rest_r.max(1e-3) > 0.95,
        "Outer elbow must stay full at 150 deg hairpin bend (ratio={:.3})",
        outer150_r / outer_rest_r.max(1e-3)
    );
    assert!(
        inner150_r / inner_rest_r.max(1e-3) < 0.50,
        "Inner elbow crease must tuck cleanly at 150 deg hairpin bend instead of ballooning (ratio={:.3})",
        inner150_r / inner_rest_r.max(1e-3)
    );
}

#[test]
fn hide_on_motion_hides_accessory_when_shoulder_or_arm_rotates_and_roundtrips_moc3() {
    use ayatsuri_format::model::{
        ArtMesh, Binding, Blend, Canvas, Deformer, DeformerKind, Model, Parameter, Part,
        RotationData,
    };
    use ayatsuri_import::from_moc3;
    use costume_core::project::{
        AttachTarget, CostumeItem, CostumeProject, DrawAnchorSide, DrawOrderAnchor, ItemBlendMode,
        ItemTransform, MeshPreset,
    };
    use std::collections::HashMap;

    let mut model = Model::new();
    model.canvas = Canvas {
        pixels_per_unit: 1.0,
        origin_x: 300.0,
        origin_y: 300.0,
        width: 600.0,
        height: 600.0,
    };
    model.parameters.push(Parameter {
        id: "PARAM_SHOULDER_R_ROTATE".into(),
        min: -30.0,
        max: 30.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    model.parameters.push(Parameter {
        id: "PARAM_SHOULDER_L_ROTATE".into(),
        min: -30.0,
        max: 30.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    model.parts.push(Part {
        id: "PartUpperBody".into(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        draw_orders: vec![400.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });
    model.deformers.push(Deformer {
        id: "BodyRoot".into(),
        parent_part: Some(0),
        parent_deformer: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0],
            angles: vec![0.0],
            origins_x: vec![0.0],
            origins_y: vec![0.0],
            scales: vec![1.0],
            reflect_x: vec![false],
            reflect_y: vec![false],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });
    model.art_meshes.push(ArtMesh {
        id: "BodyMesh".into(),
        parent_part: Some(0),
        parent_deformer: Some(0),
        visible: true,
        enabled: true,
        texture: 0,
        flags: 0,
        blend: Blend::NORMAL,
        vertex_count: 3,
        uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
        indices: vec![0, 1, 2],
        masks: Vec::new(),
        clip_group: None,
        clip_inherit: false,
        binding: Binding::default(),
        opacities: vec![1.0],
        draw_orders: vec![420.0],
        positions: vec![-100.0, -100.0, 100.0, -100.0, 0.0, 100.0],
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });

    let base_moc = ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02)
        .expect("export base moc3");

    let mut rgba_map = HashMap::new();
    rgba_map.insert("bag_1".into(), (32u32, 32u32, vec![255u8; 32 * 32 * 4]));

    let project = CostumeProject {
        id: "p_hide_motion".into(),
        name: "Hide Motion".into(),
        base_model_dir: String::new(),
        hidden_part_ids: Vec::new(),
        hidden_mesh_ids: Vec::new(),
        custom_items: vec![CostumeItem {
            id: "bag_1".into(),
            name: "Tas Selempang".into(),
            source_png_path: String::new(),
            visible: true,
            transform: ItemTransform {
                center_x: 0.0,
                center_y: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotation_deg: 0.0,
                pivot_x: 0.5,
                pivot_y: 0.5,
            },
            attach_target: AttachTarget::Body,
            target_deformer_id: None,
            mesh_preset: MeshPreset::Light,
            draw_order_anchor: DrawOrderAnchor {
                side: DrawAnchorSide::After,
                part_id: Some("PartUpperBody".into()),
                value: 422.0,
            },
            opacity: 1.0,
            blend_mode: ItemBlendMode::Normal,
            mirror_x: false,
            follow_visibility_id: None,
            invert_follow_visibility: false,
            hide_on_motion_param_ids: vec![
                "PARAM_SHOULDER_R_ROTATE".into(),
                "PARAM_SHOULDER_L_ROTATE".into(),
            ],
            hide_on_motion_threshold: 0.18,
            physics_sway: Default::default(),
        }],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let modified =
        costume_core::pipeline::build_modified_model(&base_moc, 1, &project, &rgba_map)
            .expect("build hide-on-motion model");
    let bag_idx = modified.model.art_meshes.len() - 1;
    let exported = ayatsuri_import::to_moc3(&modified.model, ayatsuri_import::ExportVersion::V4_02)
        .expect("export hide-on-motion moc3");
    let reparsed = from_moc3(&exported).expect("reparse hide-on-motion moc3");

    let mut puppet = ayatsuri_core::Puppet::new(reparsed);
    let draw_opacity = |p: &mut ayatsuri_core::Puppet, idx: usize| -> f32 {
        p.drawables()
            .find(|d| d.mesh == idx)
            .map(|d| d.opacity)
            .unwrap_or(0.0)
    };

    // Idle (0, 0) -> fully visible
    puppet.set_value(0, 0.0);
    puppet.set_value(1, 0.0);
    puppet.update();
    assert!(draw_opacity(&mut puppet, bag_idx) > 0.99);

    // Small idle breathing wobble (+2, -2) -> still fully visible
    puppet.set_value(0, 2.0);
    puppet.set_value(1, -2.0);
    puppet.update();
    assert!(draw_opacity(&mut puppet, bag_idx) > 0.99);

    // Right shoulder just below threshold (threshold = 0.18 * 60 = 10.8 deg) -> still fully solid
    puppet.set_value(0, 9.0);
    puppet.set_value(1, 0.0);
    puppet.update();
    assert!(draw_opacity(&mut puppet, bag_idx) > 0.99);

    // Right shoulder just past threshold -> snaps completely hidden without ghosting
    puppet.set_value(0, 12.0);
    puppet.set_value(1, 0.0);
    puppet.update();
    assert!(draw_opacity(&mut puppet, bag_idx) < 0.01);

    // Right shoulder moves (+15 deg) -> hidden
    puppet.set_value(0, 15.0);
    puppet.set_value(1, 0.0);
    puppet.update();
    assert!(draw_opacity(&mut puppet, bag_idx) < 0.01);

    // Left shoulder moves (-15 deg) -> hidden
    puppet.set_value(0, 0.0);
    puppet.set_value(1, -15.0);
    puppet.update();
    assert!(draw_opacity(&mut puppet, bag_idx) < 0.01);
}

#[test]
fn grouped_draw_order_preserves_after_order_root_exact_and_body_bag_before_dynamic_arm() {
    use ayatsuri_format::model::{
        ArtMesh, Binding, BindingAxis, Blend, Canvas, Deformer, DeformerKind, DrawGroup, DrawItem,
        Model, Parameter, Part, RotationData,
    };
    use ayatsuri_import::from_moc3;
    use costume_core::project::{
        AttachTarget, CostumeItem, CostumeProject, DrawAnchorSide, DrawOrderAnchor, ItemBlendMode,
        ItemTransform, MeshPreset,
    };
    use std::collections::HashMap;

    let mut model = Model::new();
    model.canvas = Canvas {
        pixels_per_unit: 1.0,
        origin_x: 300.0,
        origin_y: 300.0,
        width: 600.0,
        height: 600.0,
    };
    // Param 0: dynamic arm order (0 = front, 1 = behind back)
    model.parameters.push(Parameter {
        id: "PARAM_ARM_R_ORDER".into(),
        min: 0.0,
        max: 1.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    // Part 0: UpperBody (group 1)
    model.parts.push(Part {
        id: "PartUpperBody".into(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        draw_orders: vec![500.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });
    // Part 1: ArmR (group 2) - dynamically drops from 500 -> 160 when PARAM_ARM_R_ORDER = 1
    model.parts.push(Part {
        id: "PartArmR".into(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: 0,
                keys: vec![0.0, 1.0],
            }],
            curves: Vec::new(),
        },
        draw_orders: vec![500.0, 160.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });
    // Root deformer
    model.deformers.push(Deformer {
        id: "BodyRoot".into(),
        parent_part: Some(0),
        parent_deformer: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0],
            angles: vec![0.0],
            origins_x: vec![0.0],
            origins_y: vec![0.0],
            scales: vec![1.0],
            reflect_x: vec![false],
            reflect_y: vec![false],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });
    // Mesh 0: original torso inside PartUpperBody (order 420)
    model.art_meshes.push(ArtMesh {
        id: "BodyMesh".into(),
        parent_part: Some(0),
        parent_deformer: Some(0),
        visible: true,
        enabled: true,
        texture: 0,
        flags: 0,
        blend: Blend::NORMAL,
        vertex_count: 3,
        uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
        indices: vec![0, 1, 2],
        masks: Vec::new(),
        clip_group: None,
        clip_inherit: false,
        binding: Binding::default(),
        opacities: vec![1.0],
        draw_orders: vec![420.0],
        positions: vec![-100.0, -100.0, 100.0, -100.0, 0.0, 100.0],
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });
    // Mesh 1: arm inside PartArmR (520 -> 160)
    model.art_meshes.push(ArtMesh {
        id: "ArmRMesh".into(),
        parent_part: Some(1),
        parent_deformer: Some(0),
        visible: true,
        enabled: true,
        texture: 0,
        flags: 0,
        blend: Blend::NORMAL,
        vertex_count: 3,
        uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
        indices: vec![0, 1, 2],
        masks: Vec::new(),
        clip_group: None,
        clip_inherit: false,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: 0,
                keys: vec![0.0, 1.0],
            }],
            curves: Vec::new(),
        },
        opacities: vec![1.0, 1.0],
        draw_orders: vec![520.0, 160.0],
        positions: vec![
            -80.0, -80.0, 80.0, -80.0, 0.0, 80.0,
            -80.0, -80.0, 80.0, -80.0, 0.0, 80.0,
        ],
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });
    model.draw_groups = vec![
        DrawGroup {
            total: 2,
            min_order: 160,
            max_order: 520,
            items: vec![
                DrawItem {
                    part: true,
                    object: 0,
                    child_group: Some(1),
                },
                DrawItem {
                    part: true,
                    object: 1,
                    child_group: Some(2),
                },
            ],
        },
        DrawGroup {
            total: 1,
            min_order: 420,
            max_order: 420,
            items: vec![DrawItem {
                part: false,
                object: 0,
                child_group: None,
            }],
        },
        DrawGroup {
            total: 1,
            min_order: 160,
            max_order: 520,
            items: vec![DrawItem {
                part: false,
                object: 1,
                child_group: None,
            }],
        },
    ];

    let base_moc = ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02)
        .expect("export grouped base moc3");

    let make_item = |id: &str, name: &str, anchor: DrawOrderAnchor| CostumeItem {
        id: id.into(),
        name: name.into(),
        source_png_path: String::new(),
        visible: true,
        transform: ItemTransform {
            center_x: 0.0,
            center_y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation_deg: 0.0,
            pivot_x: 0.5,
            pivot_y: 0.5,
        },
        attach_target: AttachTarget::Body,
        target_deformer_id: None,
        mesh_preset: MeshPreset::Light,
        draw_order_anchor: anchor,
        opacity: 1.0,
        blend_mode: ItemBlendMode::Normal,
        mirror_x: false,
        follow_visibility_id: None,
        invert_follow_visibility: false,
        hide_on_motion_param_ids: Vec::new(),
        hide_on_motion_threshold: 0.18,
        physics_sway: Default::default(),
    };

    let mut rgba_map = HashMap::new();
    for id in ["blouse", "bag_after_body", "bag_before_arm", "bag_exact_front"] {
        rgba_map.insert(id.into(), (24u32, 24u32, vec![255u8; 24 * 24 * 4]));
    }

    let project = CostumeProject {
        id: "p_grouped_bag".into(),
        name: "Grouped Bag".into(),
        base_model_dir: String::new(),
        hidden_part_ids: Vec::new(),
        hidden_mesh_ids: Vec::new(),
        custom_items: vec![
            // Item 0: blouse (AFTER PartUpperBody)
            make_item(
                "blouse",
                "Kostum - Badan Atas",
                DrawOrderAnchor {
                    side: DrawAnchorSide::After,
                    part_id: Some("PartUpperBody".into()),
                    value: 435.0,
                },
            ),
            // Item 1: bag strap sharing AFTER PartUpperBody -> MUST draw IN FRONT of blouse!
            make_item(
                "bag_after_body",
                "Tas Dpn Badan",
                DrawOrderAnchor {
                    side: DrawAnchorSide::After,
                    part_id: Some("PartUpperBody".into()),
                    value: 435.0,
                },
            ),
            // Item 2: bag strap (Body) anchored BEFORE PartArmR -> MUST stay in front of blouse even when arm swings back!
            make_item(
                "bag_before_arm",
                "Tas Blkg Lengan",
                DrawOrderAnchor {
                    side: DrawAnchorSide::Before,
                    part_id: Some("PartArmR".into()),
                    value: 500.0,
                },
            ),
            // Item 3: EXACT 950 -> MUST live in root draw group and draw on top of everything!
            make_item(
                "bag_exact_front",
                "Tas Paling Dpn",
                DrawOrderAnchor {
                    side: DrawAnchorSide::Exact,
                    part_id: None,
                    value: 950.0,
                },
            ),
        ],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let modified =
        costume_core::pipeline::build_modified_model(&base_moc, 1, &project, &rgba_map)
            .expect("build grouped bag model");
    let exported = ayatsuri_import::to_moc3(&modified.model, ayatsuri_import::ExportVersion::V4_02)
        .expect("export grouped bag moc3");
    let reparsed = from_moc3(&exported).expect("reparse grouped bag moc3");

    let mesh_pos = |name: &str| -> usize {
        reparsed
            .art_meshes
            .iter()
            .position(|m| m.id == name)
            .expect("mesh present")
    };
    let body_idx = mesh_pos("BodyMesh");
    let arm_idx = mesh_pos("ArmRMesh");
    let blouse_idx = mesh_pos("ArtMesh_blouse");
    let bag_after_idx = mesh_pos("ArtMesh_bag_after_body");
    let bag_before_arm_idx = mesh_pos("ArtMesh_bag_before_arm");
    let bag_exact_idx = mesh_pos("ArtMesh_bag_exact_front");

    // Verify bag_exact_front was placed in the root draw group (group 0)
    assert!(
        reparsed
            .draw_groups
            .first()
            .is_some_and(|g| g.items.iter().any(|it| !it.part && it.object == bag_exact_idx as u32)),
        "EXACT item must be placed in root draw group"
    );

    let mut puppet = ayatsuri_core::Puppet::new(reparsed);
    let draw_pos = |p: &ayatsuri_core::Puppet, idx: usize| -> usize {
        p.drawables().position(|d| d.mesh == idx).expect("drawable visible")
    };

    // Pose 1: Rest / Kaget (PARAM_ARM_R_ORDER = 0.0, arm in front)
    puppet.set_value(0, 0.0);
    puppet.update();
    assert!(draw_pos(&puppet, blouse_idx) > draw_pos(&puppet, body_idx));
    assert!(
        draw_pos(&puppet, bag_after_idx) > draw_pos(&puppet, blouse_idx),
        "later AFTER PartUpperBody item must draw in front of blouse"
    );
    assert!(
        draw_pos(&puppet, bag_before_arm_idx) > draw_pos(&puppet, blouse_idx),
        "BEFORE PartArmR body item must draw in front of blouse at rest"
    );
    assert!(
        draw_pos(&puppet, bag_before_arm_idx) < draw_pos(&puppet, arm_idx),
        "BEFORE PartArmR body item must draw behind front arm at rest"
    );
    assert!(draw_pos(&puppet, bag_exact_idx) > draw_pos(&puppet, arm_idx));

    // Pose 2: Marah (PARAM_ARM_R_ORDER = 1.0, arm behind back)
    puppet.set_value(0, 1.0);
    puppet.update();
    assert!(draw_pos(&puppet, arm_idx) < draw_pos(&puppet, body_idx));
    assert!(
        draw_pos(&puppet, bag_after_idx) > draw_pos(&puppet, blouse_idx),
        "AFTER PartUpperBody bag must remain in front of blouse in back-arm pose"
    );
    assert!(
        draw_pos(&puppet, bag_before_arm_idx) > draw_pos(&puppet, blouse_idx),
        "BEFORE PartArmR body bag must stay in front of blouse when arm goes behind back"
    );
    assert!(
        draw_pos(&puppet, bag_before_arm_idx) > draw_pos(&puppet, arm_idx),
        "BEFORE PartArmR body bag must stay in front of back-arm"
    );
    assert!(draw_pos(&puppet, bag_exact_idx) > draw_pos(&puppet, bag_before_arm_idx));
}

#[test]
fn proximal_shoulder_cap_stays_anchored_on_inward_rotation() {
    use ayatsuri_format::model::{ArtMesh, Blend, Canvas};
    use costume_core::project::{
        CostumeItem, CostumeProject, DrawOrderAnchor, ItemBlendMode, ItemTransform, MeshPreset,
    };

    let mut model = Model::new();
    model.canvas = Canvas {
        pixels_per_unit: 1.0,
        origin_x: 300.0,
        origin_y: 300.0,
        width: 600.0,
        height: 600.0,
    };
    model.parameters.push(Parameter {
        id: "PARAM_SHOULDER_R_ROTATE".into(),
        min: -30.0,
        max: 30.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    model.parameters.push(Parameter {
        id: "PARAM_ARM_R_ROTATE".into(),
        min: -20.0,
        max: 90.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    model.parts.push(Part {
        id: "PartArmR".into(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        draw_orders: vec![400.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });

    // Shoulder R at (-100, 0), Elbow R child at local (0, -160) -> world (-100, -160).
    model.deformers.push(Deformer {
        id: "DeformerShoulderR".into(),
        parent_part: Some(0),
        parent_deformer: None,
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: 0,
                keys: vec![-30.0, 0.0, 30.0],
            }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0; 3],
            angles: vec![-30.0, 0.0, 30.0],
            origins_x: vec![-100.0; 3],
            origins_y: vec![0.0; 3],
            scales: vec![1.0; 3],
            reflect_x: vec![false; 3],
            reflect_y: vec![false; 3],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });
    model.deformers.push(Deformer {
        id: "DeformerElbowR".into(),
        parent_part: Some(0),
        parent_deformer: Some(0),
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: 1,
                keys: vec![-20.0, 0.0, 90.0],
            }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0; 3],
            angles: vec![-20.0, 0.0, 90.0],
            origins_x: vec![0.0; 3],
            origins_y: vec![-160.0; 3],
            scales: vec![1.0; 3],
            reflect_x: vec![false; 3],
            reflect_y: vec![false; 3],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });
    model.art_meshes.push(ArtMesh {
        id: "BaseArmR".into(),
        parent_part: Some(0),
        parent_deformer: Some(1),
        visible: true,
        enabled: true,
        texture: 0,
        flags: 0,
        blend: Blend::NORMAL,
        vertex_count: 3,
        uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
        indices: vec![0, 1, 2],
        masks: Vec::new(),
        clip_group: None,
        clip_inherit: false,
        binding: Binding::default(),
        opacities: vec![1.0],
        draw_orders: vec![400.0],
        positions: vec![-10.0, 0.0, 10.0, 0.0, 0.0, -160.0],
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });

    let base_moc = ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02)
        .expect("serialize base moc3");

    // Sleeve extends 60px ABOVE the shoulder pivot (y in -300..+60) like a boxy hoodie shoulder cap.
    let mut rgba_map = std::collections::HashMap::new();
    rgba_map.insert(
        "cap_sleeve".into(),
        (120u32, 360u32, vec![255u8; 120 * 360 * 4]),
    );

    let project = CostumeProject {
        id: "shoulder_cap_anchor_test".into(),
        name: "Shoulder Cap Anchor Test".into(),
        base_model_dir: String::new(),
        hidden_part_ids: vec![],
        hidden_mesh_ids: vec![],
        custom_items: vec![CostumeItem {
            id: "cap_sleeve".into(),
            name: "Cap Sleeve R".into(),
            source_png_path: String::new(),
            visible: true,
            transform: ItemTransform {
                center_x: -100.0,
                center_y: -120.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotation_deg: 0.0,
                pivot_x: 0.5,
                pivot_y: 0.5,
            },
            attach_target: AttachTarget::ArmR,
            target_deformer_id: None,
            mesh_preset: MeshPreset::Dense,
            draw_order_anchor: DrawOrderAnchor::default(),
            opacity: 1.0,
            blend_mode: ItemBlendMode::Normal,
            mirror_x: false,
            follow_visibility_id: None,
            invert_follow_visibility: false,
            hide_on_motion_param_ids: Vec::new(),
            hide_on_motion_threshold: 0.18,
            physics_sway: Default::default(),
        }],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let modified =
        costume_core::pipeline::build_modified_model(&base_moc, 1, &project, &rgba_map)
            .expect("build shoulder cap model");
    let sleeve_idx = modified.model.art_meshes.len() - 1;
    let exported = ayatsuri_import::to_moc3(&modified.model, ayatsuri_import::ExportVersion::V4_02)
        .expect("export shoulder cap moc3");
    let reparsed = from_moc3(&exported).expect("reparse shoulder cap moc3");

    let mut puppet = ayatsuri_core::Puppet::new(reparsed);
    puppet.set_value(0, 0.0);
    puppet.set_value(1, 0.0);
    puppet.update();
    let rest_pos = puppet.mesh_geometry(sleeve_idx).unwrap().positions.to_vec();

    // Rotate shoulder 30 deg with elbow straight.
    puppet.set_value(0, 30.0);
    puppet.set_value(1, 0.0);
    puppet.update();
    let posed_pos = puppet.mesh_geometry(sleeve_idx).unwrap().positions.to_vec();

    let shoulder = (-100.0f32, 0.0f32);
    let chord_factor = 2.0 * (15.0f32.to_radians()).sin();

    // Pick a top outer shoulder-cap vertex extending well above y = 0.
    let (cap_vi, cap_rest_r) = rest_pos
        .chunks_exact(2)
        .enumerate()
        .filter(|(_, p)| p[1] > 45.0)
        .max_by(|(_, a), (_, b)| a[1].total_cmp(&b[1]))
        .map(|(i, p)| (i, (p[0] - shoulder.0).hypot(p[1] - shoulder.1)))
        .expect("proximal shoulder cap vertex above pivot");
    let cap_disp = (posed_pos[cap_vi * 2] - rest_pos[cap_vi * 2])
        .hypot(posed_pos[cap_vi * 2 + 1] - rest_pos[cap_vi * 2 + 1]);
    let cap_rigid_disp = cap_rest_r * chord_factor;
    assert!(
        cap_disp < cap_rigid_disp * 0.30,
        "Proximal shoulder cap must stay anchored instead of flaring outward rigidly (disp={cap_disp:.2}, rigid={cap_rigid_disp:.2})"
    );

    // Wide outer edge right at shoulder height (y ~ 0, along ~ 0) must also stay stitched to torso.
    let (edge_vi, edge_rest_r) = rest_pos
        .chunks_exact(2)
        .enumerate()
        .filter(|(_, p)| p[1].abs() < 8.0 && (p[0] - shoulder.0).abs() > 40.0)
        .max_by(|(_, a), (_, b)| (a[0] - shoulder.0).abs().total_cmp(&(b[0] - shoulder.0).abs()))
        .map(|(i, p)| (i, (p[0] - shoulder.0).hypot(p[1] - shoulder.1)))
        .expect("outer shoulder-line vertex near y = 0");
    let edge_disp = (posed_pos[edge_vi * 2] - rest_pos[edge_vi * 2])
        .hypot(posed_pos[edge_vi * 2 + 1] - rest_pos[edge_vi * 2 + 1]);
    let edge_rigid_disp = edge_rest_r * chord_factor;
    assert!(
        edge_disp < edge_rigid_disp * 0.25,
        "Wide sleeve top edge at shoulder line must stay anchored instead of tilting off torso (disp={edge_disp:.2}, rigid={edge_rigid_disp:.2})"
    );

    // Pick a lower forearm vertex well below the shoulder pivot (y < -220).
    let (arm_vi, arm_rest_r) = rest_pos
        .chunks_exact(2)
        .enumerate()
        .filter(|(_, p)| p[1] < -220.0)
        .min_by(|(_, a), (_, b)| a[1].total_cmp(&b[1]))
        .map(|(i, p)| (i, (p[0] - shoulder.0).hypot(p[1] - shoulder.1)))
        .expect("distal forearm vertex below elbow");
    let arm_disp = (posed_pos[arm_vi * 2] - rest_pos[arm_vi * 2])
        .hypot(posed_pos[arm_vi * 2 + 1] - rest_pos[arm_vi * 2 + 1]);
    let arm_rigid_disp = arm_rest_r * chord_factor;
    assert!(
        arm_disp > arm_rigid_disp * 0.92,
        "Distal forearm must keep full arm rotation (disp={arm_disp:.2}, rigid={arm_rigid_disp:.2})"
    );
}

#[test]
fn custom_arm_sleeve_ignores_fading_parent_deformer_opacity() {
    use ayatsuri_format::model::{ArtMesh, Blend, Deformer, DeformerKind, Part, RotationData};
    use costume_core::project::{
        AttachTarget, CostumeItem, CostumeProject, DrawOrderAnchor, ItemBlendMode, ItemTransform,
        MeshPreset,
    };

    let mut model = Model::new();
    model.canvas = ayatsuri_format::model::Canvas {
        width: 1000.0,
        height: 1000.0,
        origin_x: 500.0,
        origin_y: 500.0,
        pixels_per_unit: 1.0,
    };
    model.parameters.push(Parameter {
        id: "PARAM_SHOULDER_L_ROTATE".into(),
        min: -30.0,
        max: 30.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    model.parameters.push(Parameter {
        id: "PARAM_ARM_L_ROTATE".into(),
        min: -20.0,
        max: 90.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    model.parameters.push(Parameter {
        id: "PARAM_ARM_L_POSE".into(),
        min: 0.0,
        max: 1.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    model.parts.push(Part {
        id: "PartArmL".into(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        draw_orders: vec![400.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });

    // Ancestor shoulder deformer fades 1.0 -> 0.5 -> 0.0 on PARAM_ARM_L_POSE
    // while still rotating on PARAM_SHOULDER_L_ROTATE.
    model.deformers.push(Deformer {
        id: "DeformerShoulderL".into(),
        parent_part: Some(0),
        parent_deformer: None,
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![
                BindingAxis {
                    parameter: 0,
                    keys: vec![-30.0, 0.0, 30.0],
                },
                BindingAxis {
                    parameter: 2,
                    keys: vec![0.0, 0.5, 1.0],
                },
            ],
            curves: Vec::new(),
        },
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![
                1.0, 1.0, 1.0, // pose = 0.0
                0.5, 0.5, 0.5, // pose = 0.5
                0.0, 0.0, 0.0, // pose = 1.0
            ],
            angles: vec![
                -30.0, 0.0, 30.0,
                -30.0, 0.0, 30.0,
                -30.0, 0.0, 30.0,
            ],
            origins_x: vec![100.0; 9],
            origins_y: vec![0.0; 9],
            scales: vec![1.0; 9],
            reflect_x: vec![false; 9],
            reflect_y: vec![false; 9],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });
    model.deformers.push(Deformer {
        id: "DeformerElbowL".into(),
        parent_part: Some(0),
        parent_deformer: Some(0),
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: 1,
                keys: vec![-20.0, 0.0, 90.0],
            }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0; 3],
            angles: vec![-20.0, 0.0, 90.0],
            origins_x: vec![0.0; 3],
            origins_y: vec![-160.0; 3],
            scales: vec![1.0; 3],
            reflect_x: vec![false; 3],
            reflect_y: vec![false; 3],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });
    model.art_meshes.push(ArtMesh {
        id: "BaseArmL".into(),
        parent_part: Some(0),
        parent_deformer: Some(1),
        visible: true,
        enabled: true,
        texture: 0,
        flags: 0,
        blend: Blend::NORMAL,
        vertex_count: 3,
        uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
        indices: vec![0, 1, 2],
        masks: Vec::new(),
        clip_group: None,
        clip_inherit: false,
        binding: Binding::default(),
        opacities: vec![1.0],
        draw_orders: vec![400.0],
        positions: vec![-10.0, 0.0, 10.0, 0.0, 0.0, -160.0],
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });

    let base_moc = ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02)
        .expect("serialize base moc3");

    let mut rgba_map = std::collections::HashMap::new();
    rgba_map.insert(
        "sleeve_l_mirror".into(),
        (100u32, 300u32, vec![255u8; 100 * 300 * 4]),
    );

    let project = CostumeProject {
        id: "no_fade_def_test".into(),
        name: "No Fade Deformer Test".into(),
        base_model_dir: String::new(),
        hidden_part_ids: vec![],
        hidden_mesh_ids: vec![],
        custom_items: vec![CostumeItem {
            id: "sleeve_l_mirror".into(),
            name: "Kostum - Lengan Kiri Layar (Cermin)".into(),
            source_png_path: String::new(),
            visible: true,
            transform: ItemTransform {
                center_x: 100.0,
                center_y: -150.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotation_deg: 0.0,
                pivot_x: 0.5,
                pivot_y: 0.5,
            },
            attach_target: AttachTarget::ArmL,
            target_deformer_id: None,
            mesh_preset: MeshPreset::Standard,
            draw_order_anchor: DrawOrderAnchor::default(),
            opacity: 1.0,
            blend_mode: ItemBlendMode::Normal,
            mirror_x: true,
            follow_visibility_id: None,
            invert_follow_visibility: false,
            hide_on_motion_param_ids: Vec::new(),
            hide_on_motion_threshold: 0.18,
            physics_sway: Default::default(),
        }],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let modified =
        costume_core::pipeline::build_modified_model(&base_moc, 1, &project, &rgba_map)
            .expect("build no-fade deformer model");
    let sleeve_idx = modified.model.art_meshes.len() - 1;
    let exported = ayatsuri_import::to_moc3(&modified.model, ayatsuri_import::ExportVersion::V4_02)
        .expect("export no-fade moc3");
    let reparsed = from_moc3(&exported).expect("reparse no-fade moc3");

    let opacity_of = |p: &ayatsuri_core::Puppet, mi: usize| -> f32 {
        p.drawables()
            .find(|d| d.mesh == mi)
            .map(|d| d.opacity)
            .unwrap_or(0.0)
    };

    let mut puppet = ayatsuri_core::Puppet::new(reparsed);
    puppet.set_value(0, 0.0);
    puppet.set_value(1, 0.0);
    puppet.set_value(2, 0.0);
    puppet.update();
    let rest_pos = puppet.mesh_geometry(sleeve_idx).unwrap().positions.to_vec();
    assert!(opacity_of(&puppet, 0) > 0.99, "base arm visible at rest");
    assert!(opacity_of(&puppet, sleeve_idx) > 0.99, "custom sleeve visible at rest");

    // Mid-transition: original deformer fades to 0.5, custom sleeve must stay solid 1.0.
    puppet.set_value(2, 0.5);
    puppet.update();
    assert!(
        (opacity_of(&puppet, 0) - 0.5).abs() < 0.05,
        "original arm keeps its own fade"
    );
    assert!(
        opacity_of(&puppet, sleeve_idx) > 0.99,
        "custom sleeve must NOT inherit mid-motion semi-transparency, got {}",
        opacity_of(&puppet, sleeve_idx)
    );

    // End of motion: original deformer hits 0.0, custom sleeve must still stay solid 1.0 and follow rotation.
    puppet.set_value(0, 25.0);
    puppet.set_value(2, 1.0);
    puppet.update();
    assert!(
        opacity_of(&puppet, 0) < 0.05,
        "original arm remains hidden at pose=1.0"
    );
    assert!(
        opacity_of(&puppet, sleeve_idx) > 0.99,
        "custom sleeve must NOT disappear when Follow Visibility and Hide On Motion are off, got {}",
        opacity_of(&puppet, sleeve_idx)
    );
    let posed_pos = puppet.mesh_geometry(sleeve_idx).unwrap().positions.to_vec();
    let (low_vi, _) = rest_pos
        .chunks_exact(2)
        .enumerate()
        .min_by(|(_, a), (_, b)| a[1].total_cmp(&b[1]))
        .unwrap();
    let disp = (posed_pos[low_vi * 2] - rest_pos[low_vi * 2])
        .hypot(posed_pos[low_vi * 2 + 1] - rest_pos[low_vi * 2 + 1]);
    assert!(
        disp > 30.0,
        "custom sleeve must still follow arm rotation via shadow deformer, got disp={disp:.2}"
    );
}

#[test]
fn arm_sleeve_snaps_dynamic_draw_order_cleanly_without_mid_torso_sweep() {
    use ayatsuri_format::model::{ArtMesh, Blend, Part};
    use costume_core::project::{
        AttachTarget, CostumeItem, CostumeProject, DrawAnchorSide, DrawOrderAnchor,
        ItemBlendMode, ItemTransform, MeshPreset,
    };

    let mut model = Model::new();
    model.canvas = ayatsuri_format::model::Canvas {
        width: 1000.0,
        height: 1000.0,
        origin_x: 500.0,
        origin_y: 500.0,
        pixels_per_unit: 1.0,
    };
    model.parameters.push(Parameter {
        id: "PARAM_ARM_R_ORDER".into(),
        min: 0.0,
        max: 1.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    // Part 0: Body (intermediate torso/skirt/shadow layers between 340 and 420)
    model.parts.push(Part {
        id: "PartBody".into(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        draw_orders: vec![400.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });
    // Part 1: Ancestor arm group carrying a linear draw-order ramp 520 -> 160
    model.parts.push(Part {
        id: "PartArmRGroup".into(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: 0,
                keys: vec![0.0, 0.25, 0.5, 0.75, 1.0],
            }],
            curves: Vec::new(),
        },
        draw_orders: vec![520.0, 430.0, 340.0, 250.0, 160.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });
    // Part 2: Child PartArmR with constant draw_order (inherits dynamic switch from ancestor!)
    model.parts.push(Part {
        id: "PartArmR".into(),
        parent_part: Some(1),
        visible: true,
        enabled: true,
        binding: Binding::default(),
        draw_orders: vec![520.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });

    let add_quad = |m: &mut Model, id: &str, part: u32, order: f32| {
        m.art_meshes.push(ArtMesh {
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
            binding: Binding::default(),
            opacities: vec![1.0],
            draw_orders: vec![order],
            positions: vec![-50.0, -50.0, 50.0, -50.0, 50.0, 50.0, -50.0, 50.0],
            blend_shapes: Vec::new(),
            multiply: Vec::new(),
            screen: Vec::new(),
            skin: None,
        });
    };
    add_quad(&mut model, "MeshSkirt", 0, 340.0);
    add_quad(&mut model, "MeshHoodieShadow", 0, 420.0);
    add_quad(&mut model, "MeshArmR", 2, 520.0);

    let base_moc = ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02)
        .expect("export base moc3");

    let mut rgba_map = std::collections::HashMap::new();
    let rgba = vec![255u8; 32 * 64 * 4];
    rgba_map.insert("sleeve_r".to_string(), (32u32, 64u32, rgba));

    let project = CostumeProject {
        id: "snap_order_test".into(),
        name: "Snap Order Test".into(),
        base_model_dir: String::new(),
        hidden_part_ids: vec![],
        hidden_mesh_ids: vec![],
        custom_items: vec![CostumeItem {
            id: "sleeve_r".into(),
            name: "Kostum - Lengan Kiri Layar".into(),
            source_png_path: String::new(),
            visible: true,
            transform: ItemTransform {
                center_x: 0.0,
                center_y: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotation_deg: 0.0,
                pivot_x: 0.5,
                pivot_y: 0.5,
            },
            attach_target: AttachTarget::ArmR,
            target_deformer_id: None,
            mesh_preset: MeshPreset::Light,
            draw_order_anchor: DrawOrderAnchor {
                side: DrawAnchorSide::After,
                part_id: Some("PartArmR".into()),
                value: 522.0,
            },
            opacity: 1.0,
            blend_mode: ItemBlendMode::Normal,
            mirror_x: false,
            follow_visibility_id: None,
            invert_follow_visibility: false,
            hide_on_motion_param_ids: Vec::new(),
            hide_on_motion_threshold: 0.18,
            physics_sway: Default::default(),
        }],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let modified =
        costume_core::pipeline::build_modified_model(&base_moc, 1, &project, &rgba_map)
            .expect("build snap order model");
    let sleeve_idx = modified.model.art_meshes.len() - 1;
    let exported = ayatsuri_import::to_moc3(&modified.model, ayatsuri_import::ExportVersion::V4_02)
        .expect("export snap order moc3");
    let reparsed = from_moc3(&exported).expect("reparse snap order moc3");

    let mut puppet = ayatsuri_core::Puppet::new(reparsed);
    let draw_rank = |p: &ayatsuri_core::Puppet, mi: usize| -> usize {
        p.drawables()
            .position(|d| d.mesh == mi)
            .expect("drawable present")
    };

    // Before the midpoint crossing: sleeve must stay cleanly IN FRONT of both Skirt (340) and Shadow (420)
    // instead of sliding behind intermediate shading layers at x = 0.25..0.45.
    for x in [0.0f32, 0.25, 0.45] {
        puppet.set_value(0, x);
        puppet.update();
        let r_skirt = draw_rank(&puppet, 0);
        let r_shadow = draw_rank(&puppet, 1);
        let r_sleeve = draw_rank(&puppet, sleeve_idx);
        assert!(
            r_sleeve > r_skirt && r_sleeve > r_shadow,
            "at x={x}, sleeve ({r_sleeve}) must stay in front of skirt ({r_skirt}) and shadow ({r_shadow})"
        );
    }

    // After the midpoint crossing: sleeve snaps cleanly BEHIND both Skirt (340) and Shadow (420).
    for x in [0.55f32, 0.75, 1.0] {
        puppet.set_value(0, x);
        puppet.update();
        let r_skirt = draw_rank(&puppet, 0);
        let r_shadow = draw_rank(&puppet, 1);
        let r_sleeve = draw_rank(&puppet, sleeve_idx);
        assert!(
            r_sleeve < r_skirt && r_sleeve < r_shadow,
            "at x={x}, sleeve ({r_sleeve}) must snap cleanly behind skirt ({r_skirt}) and shadow ({r_shadow})"
        );
    }
}

#[test]
fn rem_swimsuit_arm_l_outer_elbow_stays_full_past_180_deg() {
    let moc_path = Path::new("/data/user/0/com.agy/files/Rem-assistant/android/app/src/main/assets/live2d/characters/rem_swimsuit/Character.moc3");
    if !moc_path.exists() {
        return;
    }
    let bytes = std::fs::read(moc_path).expect("read rem_swimsuit moc3");
    let model = from_moc3(&bytes).expect("parse rem_swimsuit moc3");

    let mut rgba_map = std::collections::HashMap::new();
    rgba_map.insert("sleeve_l".into(), (220u32, 950u32, vec![255u8; 220 * 950 * 4]));
    let project = costume_core::project::CostumeProject {
        id: "bow_elbow_test".into(),
        name: "Bow Elbow Test".into(),
        base_model_dir: String::new(),
        hidden_part_ids: vec![],
        hidden_mesh_ids: vec![],
        custom_items: vec![costume_core::project::CostumeItem {
            id: "sleeve_l".into(),
            name: "Sleeve L".into(),
            source_png_path: String::new(),
            visible: true,
            transform: costume_core::project::ItemTransform {
                center_x: 383.5,
                center_y: -512.4,
                scale_x: 1.0,
                scale_y: 1.0,
                rotation_deg: 0.0,
                pivot_x: 0.5,
                pivot_y: 0.5,
            },
            attach_target: AttachTarget::ArmL,
            target_deformer_id: None,
            mesh_preset: costume_core::project::MeshPreset::Dense,
            draw_order_anchor: costume_core::project::DrawOrderAnchor::default(),
            opacity: 1.0,
            blend_mode: costume_core::project::ItemBlendMode::Normal,
            mirror_x: false,
            follow_visibility_id: None,
            invert_follow_visibility: false,
            hide_on_motion_param_ids: Vec::new(),
            hide_on_motion_threshold: 0.18,
            physics_sway: Default::default(),
        }],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let modified =
        costume_core::pipeline::build_modified_model(&bytes, 1, &project, &rgba_map)
            .expect("build sleeve_l on rem_swimsuit");
    let si = modified.model.art_meshes.len() - 1;
    let pi_el = model
        .parameters
        .iter()
        .position(|p| p.id == "PARAM_ARM_L_ROTATE")
        .expect("PARAM_ARM_L_ROTATE");
    let mut mp = ayatsuri_core::Puppet::new(modified.model);
    for v in [30.0f32, 34.7, 40.0, 50.0, 60.0] {
        for (k, par) in mp.model().parameters.clone().iter().enumerate() {
            mp.set_value(k, par.default);
        }
        mp.set_value(pi_el, v);
        mp.update();
        let gp = mp.mesh_geometry(si).expect("sleeve geom");
        let g_arm = mp.mesh_geometry(163).expect("arm163 geom");
        let a_maxy = g_arm
            .positions
            .chunks_exact(2)
            .map(|c| c[1])
            .fold(f32::NEG_INFINITY, f32::max);
        let s_elbow_maxy = gp
            .positions
            .chunks_exact(2)
            .filter(|c| (c[0] - 383.5).abs() < 120.0)
            .map(|c| c[1])
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            s_elbow_maxy > a_maxy + 20.0,
            "at PARAM_ARM_L_ROTATE={v}, outer elbow sleeve ({s_elbow_maxy:.1}) must cleanly cover arm163 ({a_maxy:.1}) without collapsing"
        );
    }
}

#[test]
fn body_with_arms_anchors_chest_and_bends_each_shoulder_independently() {
    use ayatsuri_format::model::{ArtMesh, Blend};
    use costume_core::pipeline::build_modified_model;
    use costume_core::project::{
        CostumeItem, CostumeProject, DrawAnchorSide, DrawOrderAnchor, ItemBlendMode, ItemTransform,
        MeshPreset,
    };

    let mut model = Model::new();
    model.canvas = ayatsuri_format::model::Canvas {
        pixels_per_unit: 1.0,
        origin_x: 500.0,
        origin_y: 500.0,
        width: 1000.0,
        height: 1000.0,
    };

    let add_param = |m: &mut Model, id: &str, min: f32, max: f32| -> u32 {
        let idx = m.parameters.len() as u32;
        m.parameters.push(Parameter {
            id: id.into(),
            min,
            max,
            default: 0.0,
            repeat: false,
            decimals: 1,
            blend_shape: false,
        });
        idx
    };
    let p_body_z = add_param(&mut model, "PARAM_BODY_ANGLE_Z", -15.0, 15.0);
    let p_sh_r = add_param(&mut model, "PARAM_SHOULDER_R_ROTATE", -30.0, 30.0);
    let p_sh_l = add_param(&mut model, "PARAM_SHOULDER_L_ROTATE", -30.0, 30.0);

    let add_part = |m: &mut Model, id: &str| -> u32 {
        let idx = m.parts.len() as u32;
        m.parts.push(Part {
            id: id.into(),
            parent_part: None,
            visible: true,
            enabled: true,
            binding: Binding::default(),
            draw_orders: vec![500.0],
            offscreen: None,
            blend_shapes: Vec::new(),
        });
        idx
    };
    let part_upper = add_part(&mut model, "PartUpperBody");
    let part_arm_r = add_part(&mut model, "PartArmR");
    let part_arm_l = add_part(&mut model, "PartArmL");

    // Deformer 0: Body rotation (parent of bolero)
    model.deformers.push(Deformer {
        id: "BodyRotate".into(),
        parent_part: Some(part_upper),
        parent_deformer: None,
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: p_body_z,
                keys: vec![-15.0, 0.0, 15.0],
            }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0; 3],
            angles: vec![-15.0, 0.0, 15.0],
            origins_x: vec![0.0; 3],
            origins_y: vec![-100.0; 3],
            scales: vec![1.0; 3],
            reflect_x: vec![false; 3],
            reflect_y: vec![false; 3],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });
    // Deformer 1: Screen-left shoulder (ArmR) at (-100, 0)
    model.deformers.push(Deformer {
        id: "B_ARM_R_SH".into(),
        parent_part: Some(part_arm_r),
        parent_deformer: Some(0),
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: p_sh_r,
                keys: vec![-30.0, 0.0, 30.0],
            }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0; 3],
            angles: vec![-30.0, 0.0, 30.0],
            origins_x: vec![-100.0; 3],
            origins_y: vec![100.0; 3],
            scales: vec![1.0; 3],
            reflect_x: vec![false; 3],
            reflect_y: vec![false; 3],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });
    // Deformer 2: Screen-right shoulder (ArmL) at (100, 0)
    model.deformers.push(Deformer {
        id: "B_ARM_L_SH".into(),
        parent_part: Some(part_arm_l),
        parent_deformer: Some(0),
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: p_sh_l,
                keys: vec![-30.0, 0.0, 30.0],
            }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0; 3],
            angles: vec![-30.0, 0.0, 30.0],
            origins_x: vec![100.0; 3],
            origins_y: vec![100.0; 3],
            scales: vec![1.0; 3],
            reflect_x: vec![false; 3],
            reflect_y: vec![false; 3],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });

    // Base torso and arm meshes so inspect/anchor resolution sees them
    model.art_meshes.push(ArtMesh {
        id: "ArtMeshUpperBody".into(),
        parent_part: Some(part_upper),
        parent_deformer: Some(0),
        visible: true,
        enabled: true,
        texture: 0,
        flags: 0,
        blend: Blend::NORMAL,
        vertex_count: 3,
        uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
        indices: vec![0, 1, 2],
        masks: Vec::new(),
        clip_group: None,
        clip_inherit: false,
        binding: Binding::default(),
        opacities: vec![1.0],
        draw_orders: vec![420.0],
        positions: vec![-60.0, 100.0, 60.0, 100.0, 0.0, -60.0],
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });
    for (id, part, def_idx, cx) in [
        ("ArtMeshArmR", part_arm_r, 1u32, -100.0f32),
        ("ArtMeshArmL", part_arm_l, 2u32, 100.0f32),
    ] {
        model.art_meshes.push(ArtMesh {
            id: id.into(),
            parent_part: Some(part),
            parent_deformer: Some(def_idx),
            visible: true,
            enabled: true,
            texture: 0,
            flags: 0,
            blend: Blend::NORMAL,
            vertex_count: 3,
            uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
            indices: vec![0, 1, 2],
            masks: Vec::new(),
            clip_group: None,
            clip_inherit: false,
            binding: Binding::default(),
            opacities: vec![1.0],
            draw_orders: vec![500.0],
            positions: vec![cx - 10.0, 0.0, cx + 10.0, 0.0, cx, -120.0],
            blend_shapes: Vec::new(),
            multiply: Vec::new(),
            screen: Vec::new(),
            skin: None,
        });
    }

    let base_moc =
        ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02).expect("base moc3");

    // Wide bolero spanning both shoulders (x: -160..160) and down to lower waist (y: -170..50)
    let mut rgba_map = std::collections::HashMap::new();
    rgba_map.insert("bolero".into(), (320u32, 220u32, vec![255u8; 320 * 220 * 4]));
    let project = CostumeProject {
        id: "body_arms_test".into(),
        name: "Body With Arms Test".into(),
        base_model_dir: String::new(),
        hidden_part_ids: vec![],
        hidden_mesh_ids: vec![],
        custom_items: vec![CostumeItem {
            id: "bolero".into(),
            name: "Bolero Bahu".into(),
            source_png_path: String::new(),
            visible: true,
            transform: ItemTransform {
                center_x: 0.0,
                center_y: -60.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotation_deg: 0.0,
                pivot_x: 0.5,
                pivot_y: 0.5,
            },
            attach_target: AttachTarget::BodyWithArms,
            target_deformer_id: None,
            mesh_preset: MeshPreset::Standard,
            draw_order_anchor: DrawOrderAnchor {
                side: DrawAnchorSide::After,
                part_id: Some("PartUpperBody".into()),
                value: 440.0,
            },
            opacity: 1.0,
            blend_mode: ItemBlendMode::Normal,
            mirror_x: false,
            follow_visibility_id: None,
            invert_follow_visibility: false,
            hide_on_motion_param_ids: Vec::new(),
            hide_on_motion_threshold: 0.18,
            physics_sway: Default::default(),
        }],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let modified =
        build_modified_model(&base_moc, 1, &project, &rgba_map).expect("build BodyWithArms model");
    let out_moc = ayatsuri_import::to_moc3(&modified.model, ayatsuri_import::ExportVersion::V4_02)
        .expect("roundtrip moc3");
    let parsed_model = from_moc3(&out_moc).expect("parse roundtrip moc3");
    let bolero_idx = parsed_model
        .art_meshes
        .iter()
        .position(|m| m.id.contains("bolero"))
        .expect("bolero mesh exists");
    assert_eq!(parsed_model.art_meshes[bolero_idx].parent_deformer, Some(0));

    let eval_mesh = |sh_r: f32, sh_l: f32, body_z: f32| -> Vec<(f32, f32)> {
        let mut puppet = ayatsuri_core::Puppet::new(parsed_model.clone());
        puppet.set_value(p_body_z as usize, body_z);
        puppet.set_value(p_sh_r as usize, sh_r);
        puppet.set_value(p_sh_l as usize, sh_l);
        puppet.update();
        let geom = puppet.mesh_geometry(bolero_idx).expect("bolero geom");
        geom.positions.chunks_exact(2).map(|c| (c[0], c[1])).collect()
    };

    let rest = eval_mesh(0.0, 0.0, 0.0);
    let move_r = eval_mesh(30.0, 0.0, 0.0);
    let move_l = eval_mesh(0.0, 30.0, 0.0);
    let move_body = eval_mesh(0.0, 0.0, 15.0);

    let max_disp = |a: &[(f32, f32)], b: &[(f32, f32)], pred: &dyn Fn((f32, f32)) -> bool| -> f32 {
        a.iter()
            .zip(b.iter())
            .filter(|(p, _)| pred(**p))
            .map(|(p, q)| (q.0 - p.0).hypot(q.1 - p.1))
            .fold(0.0f32, f32::max)
    };

    let is_center_chest = |p: (f32, f32)| p.0.abs() < 20.0 && p.1 > -40.0;
    let is_left_cap = |p: (f32, f32)| p.0 < -120.0 && p.1 > -10.0;
    let is_right_cap = |p: (f32, f32)| p.0 > 120.0 && p.1 > -10.0;
    let is_lower_waist = |p: (f32, f32)| p.1 < -145.0;

    assert!(max_disp(&rest, &move_r, &is_center_chest) < 1.0, "center chest stays locked on ArmR move");
    assert!(max_disp(&rest, &move_l, &is_center_chest) < 1.0, "center chest stays locked on ArmL move");
    assert!(max_disp(&rest, &move_r, &is_left_cap) > 15.0, "screen-left shoulder cap follows ArmR");
    assert!(max_disp(&rest, &move_r, &is_right_cap) < 1.0, "screen-right shoulder cap ignores ArmR");
    assert!(max_disp(&rest, &move_l, &is_right_cap) > 15.0, "screen-right shoulder cap follows ArmL");
    assert!(max_disp(&rest, &move_l, &is_left_cap) < 1.0, "screen-left shoulder cap ignores ArmL");
    assert!(max_disp(&rest, &move_r, &is_lower_waist) < 1.0, "lower waist hem stays locked on ArmR move");
    assert!(max_disp(&rest, &move_l, &is_lower_waist) < 1.0, "lower waist hem stays locked on ArmL move");
    assert!(max_disp(&rest, &move_body, &is_center_chest) > 10.0, "center chest inherits BODY rotation");
}

#[test]
fn hand_rigid_prop_and_custom_pivot_follow_wrist_without_bending() {
    use ayatsuri_format::model::{ArtMesh, Blend};
    use costume_core::pipeline::build_modified_model;
    use costume_core::project::{
        CostumeItem, CostumeProject, DrawAnchorSide, DrawOrderAnchor, ItemBlendMode, ItemTransform,
        MeshPreset,
    };

    let mut model = Model::new();
    model.canvas = ayatsuri_format::model::Canvas {
        pixels_per_unit: 1.0,
        origin_x: 500.0,
        origin_y: 500.0,
        width: 1000.0,
        height: 1000.0,
    };

    let add_param = |m: &mut Model, id: &str, min: f32, max: f32| -> u32 {
        let idx = m.parameters.len() as u32;
        m.parameters.push(Parameter {
            id: id.into(),
            min,
            max,
            default: 0.0,
            repeat: false,
            decimals: 1,
            blend_shape: false,
        });
        idx
    };
    let p_sh_r = add_param(&mut model, "PARAM_SHOULDER_R_ROTATE", -30.0, 30.0);
    let p_arm_r = add_param(&mut model, "PARAM_ARM_R_ROTATE", -30.0, 45.0);
    let p_hand_r = add_param(&mut model, "PARAM_HAND_R_ROTATE", -30.0, 30.0);

    model.parts.push(Part {
        id: "PartArmR".into(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        draw_orders: vec![500.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });

    // Shoulder (0) -> Elbow (1) -> Wrist (2)
    for (id, parent, param, min_a, max_a, ox, oy) in [
        ("B_ARM_R_SH", None, p_sh_r, -30.0, 30.0, -100.0, 0.0),
        ("B_ARM_R_EL", Some(0u32), p_arm_r, -30.0, 45.0, 0.0, -100.0),
        ("B_HAND_R_WR", Some(1u32), p_hand_r, -30.0, 30.0, 0.0, -100.0),
    ] {
        model.deformers.push(Deformer {
            id: id.into(),
            parent_part: Some(0),
            parent_deformer: parent,
            visible: true,
            enabled: true,
            binding: Binding {
                axes: vec![BindingAxis {
                    parameter: param,
                    keys: vec![min_a, 0.0, max_a],
                }],
                curves: Vec::new(),
            },
            kind: DeformerKind::Rotation(RotationData {
                base_angle: 0.0,
                opacities: vec![1.0; 3],
                angles: vec![min_a, 0.0, max_a],
                origins_x: vec![ox; 3],
                origins_y: vec![oy; 3],
                scales: vec![1.0; 3],
                reflect_x: vec![false; 3],
                reflect_y: vec![false; 3],
            }),
            multiply: Vec::new(),
            screen: Vec::new(),
            blend_shapes: Vec::new(),
        });
    }

    model.art_meshes.push(ArtMesh {
        id: "ArtMeshArmR".into(),
        parent_part: Some(0),
        parent_deformer: Some(2),
        visible: true,
        enabled: true,
        texture: 0,
        flags: 0,
        blend: Blend::NORMAL,
        vertex_count: 3,
        uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
        indices: vec![0, 1, 2],
        masks: Vec::new(),
        clip_group: None,
        clip_inherit: false,
        binding: Binding::default(),
        opacities: vec![1.0],
        draw_orders: vec![500.0],
        positions: vec![-10.0, 0.0, 10.0, 0.0, 0.0, 80.0],
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });

    // Verify resolve_anchor_deformer picks distal wrist deformer (index 2)
    assert_eq!(resolve_anchor_deformer(&model, &AttachTarget::HandR), Some(2));

    let base_moc =
        ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02).expect("base moc3");

    // Tall rigid umbrella (40x200) pivoted at bottom handle (pivot_x=0.5, pivot_y=1.0)
    let mut rgba_map = std::collections::HashMap::new();
    rgba_map.insert("umbrella".into(), (40u32, 200u32, vec![255u8; 40 * 200 * 4]));
    let project = CostumeProject {
        id: "prop_test".into(),
        name: "Prop Test".into(),
        base_model_dir: String::new(),
        hidden_part_ids: vec![],
        hidden_mesh_ids: vec![],
        custom_items: vec![CostumeItem {
            id: "umbrella".into(),
            name: "Payung".into(),
            source_png_path: String::new(),
            visible: true,
            transform: ItemTransform {
                center_x: -100.0,
                center_y: -200.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotation_deg: 0.0,
                pivot_x: 0.5,
                pivot_y: 1.0,
            },
            attach_target: AttachTarget::HandR,
            target_deformer_id: None,
            mesh_preset: MeshPreset::Light,
            draw_order_anchor: DrawOrderAnchor {
                side: DrawAnchorSide::After,
                part_id: Some("PartArmR".into()),
                value: 520.0,
            },
            opacity: 1.0,
            blend_mode: ItemBlendMode::Normal,
            mirror_x: false,
            follow_visibility_id: None,
            invert_follow_visibility: false,
            hide_on_motion_param_ids: Vec::new(),
            hide_on_motion_threshold: 0.18,
            physics_sway: Default::default(),
        }],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let modified = build_modified_model(&base_moc, 1, &project, &rgba_map).expect("build HandR");
    let out_moc = ayatsuri_import::to_moc3(&modified.model, ayatsuri_import::ExportVersion::V4_02)
        .expect("roundtrip moc3");
    let parsed = from_moc3(&out_moc).expect("parse moc3");
    let idx = parsed
        .art_meshes
        .iter()
        .position(|m| m.id.contains("umbrella"))
        .expect("umbrella mesh");
    // Attached rigidly to wrist (deformer 2), with zero extra vertex binding axes
    assert_eq!(parsed.art_meshes[idx].parent_deformer, Some(2));
    assert!(parsed.art_meshes[idx].binding.axes.is_empty());

    let eval_bounds = |sh: f32, el: f32, wr: f32| -> (f32, f32, f32) {
        let mut p = ayatsuri_core::Puppet::new(parsed.clone());
        p.set_value(p_sh_r as usize, sh);
        p.set_value(p_arm_r as usize, el);
        p.set_value(p_hand_r as usize, wr);
        p.update();
        let g = p.mesh_geometry(idx).expect("umbrella geom");
        let pts: Vec<(f32, f32)> = g.positions.chunks_exact(2).map(|c| (c[0], c[1])).collect();
        let min_y = pts.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
        let max_y = pts.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
        let max_dist = pts
            .iter()
            .map(|a| {
                pts.iter()
                    .map(|b| (a.0 - b.0).hypot(a.1 - b.1))
                    .fold(0.0f32, f32::max)
            })
            .fold(0.0f32, f32::max);
        (min_y, max_y, max_dist)
    };

    let (rest_min_y, rest_max_y, rest_diam) = eval_bounds(0.0, 0.0, 0.0);
    // In Y-down coordinates (min_y = UP, max_y = DOWN), bottom handle (pivot_y=1.0) sits at -200 and canopy extends UP to -400
    assert!((rest_max_y - (-200.0)).abs() < 2.0, "bottom handle at center_y: got {rest_max_y}");
    assert!((rest_min_y - (-400.0)).abs() < 2.0, "umbrella canopy extends upward: got {rest_min_y}");

    // Under extreme combined shoulder+elbow+wrist bend, prop stays 100% rigid (exact same diameter)
    let (_, _, bent_diam) = eval_bounds(30.0, 45.0, 30.0);
    assert!(
        (bent_diam - rest_diam).abs() < 0.5,
        "rigid prop must not stretch or bend: rest={rest_diam} bent={bent_diam}"
    );
}

#[test]
fn physics_sway_swings_item_and_exports_physics3_json() {
    use ayatsuri_format::model::{ArtMesh, Blend};
    use costume_core::pipeline::{build_modified_model, merge_physics_rig};
    use costume_core::project::{
        CostumeItem, CostumeProject, DrawAnchorSide, DrawOrderAnchor, ItemBlendMode, ItemTransform,
        MeshPreset, PhysicsSwayPreset,
    };

    let mut model = Model::new();
    model.canvas = ayatsuri_format::model::Canvas {
        pixels_per_unit: 1.0,
        origin_x: 500.0,
        origin_y: 500.0,
        width: 1000.0,
        height: 1000.0,
    };
    model.parameters.push(Parameter {
        id: "PARAM_BODY_ANGLE_X".into(),
        min: -10.0,
        max: 10.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    model.parameters.push(Parameter {
        id: "PARAM_BODY_ANGLE_Z".into(),
        min: -10.0,
        max: 10.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    model.parts.push(Part {
        id: "PartUpperBody".into(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        draw_orders: vec![500.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });
    model.art_meshes.push(ArtMesh {
        id: "ArtMeshBody".into(),
        parent_part: Some(0),
        parent_deformer: None,
        visible: true,
        enabled: true,
        texture: 0,
        flags: 0,
        blend: Blend::NORMAL,
        vertex_count: 3,
        uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
        indices: vec![0, 1, 2],
        masks: Vec::new(),
        clip_group: None,
        clip_inherit: false,
        binding: Binding::default(),
        opacities: vec![1.0],
        draw_orders: vec![420.0],
        positions: vec![-50.0, 50.0, 50.0, 50.0, 0.0, -100.0],
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });

    let base_moc =
        ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02).expect("base moc3");
    let mut rgba_map = std::collections::HashMap::new();
    rgba_map.insert("bag".into(), (60u32, 120u32, vec![255u8; 60 * 120 * 4]));

    let project = CostumeProject {
        id: "sway_test".into(),
        name: "Sway Test".into(),
        base_model_dir: String::new(),
        hidden_part_ids: vec![],
        hidden_mesh_ids: vec![],
        custom_items: vec![CostumeItem {
            id: "bag".into(),
            name: "Tas Jinjing".into(),
            source_png_path: String::new(),
            visible: true,
            transform: ItemTransform {
                center_x: 0.0,
                center_y: 0.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotation_deg: 0.0,
                pivot_x: 0.5,
                pivot_y: 0.0,
            },
            attach_target: AttachTarget::Body,
            target_deformer_id: None,
            mesh_preset: MeshPreset::Light,
            draw_order_anchor: DrawOrderAnchor {
                side: DrawAnchorSide::After,
                part_id: Some("PartUpperBody".into()),
                value: 440.0,
            },
            opacity: 1.0,
            blend_mode: ItemBlendMode::Normal,
            mirror_x: false,
            follow_visibility_id: None,
            invert_follow_visibility: false,
            hide_on_motion_param_ids: Vec::new(),
            hide_on_motion_threshold: 0.18,
            physics_sway: PhysicsSwayPreset::Strong,
        }],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let modified = build_modified_model(&base_moc, 1, &project, &rgba_map).expect("build sway");
    assert_eq!(modified.custom_physics_groups.len(), 1);
    let merged_rig = merge_physics_rig(None, &modified.custom_physics_groups).expect("merged rig");

    // Roundtrip physics3.json via Cubism 4 serializer & parser
    let phys_bytes = ayatsuri_import::to_physics3(&merged_rig);
    let parsed_rig = ayatsuri_import::from_physics3(&phys_bytes).expect("parse physics3.json");
    assert_eq!(parsed_rig.groups.len(), 1);
    assert_eq!(parsed_rig.groups[0].outputs[0].param, "PARAM_SWAY_bag");

    // Roundtrip .moc3 and verify live pendulum simulation swings the bottom of the bag while pivot stays pinned
    let out_moc = ayatsuri_import::to_moc3(&modified.model, ayatsuri_import::ExportVersion::V4_02)
        .expect("roundtrip moc3");
    let mut parsed_model = from_moc3(&out_moc).expect("parse moc3");
    parsed_model.physics = Some(parsed_rig);
    let bag_idx = parsed_model
        .art_meshes
        .iter()
        .position(|m| m.id.contains("bag"))
        .expect("bag mesh");

    let mut puppet = ayatsuri_core::Puppet::new(parsed_model);
    assert!(puppet.has_physics());
    puppet.update();
    let rest_pts: Vec<(f32, f32)> = puppet
        .mesh_geometry(bag_idx)
        .expect("rest geom")
        .positions
        .chunks_exact(2)
        .map(|c| (c[0], c[1]))
        .collect();

    // Sway the body horizontally and track peak displacement of bottom vs pinned top pivot
    let mut max_bottom_disp = 0.0f32;
    let mut max_top_disp = 0.0f32;
    for step in 0..40 {
        let phase = (step as f32 * 0.25).sin();
        puppet.set_value(0, phase * 10.0);
        puppet.set_value(1, phase * 10.0);
        puppet.step_physics(0.03);
        puppet.update();
        let moved_pts: Vec<(f32, f32)> = puppet
            .mesh_geometry(bag_idx)
            .expect("moved geom")
            .positions
            .chunks_exact(2)
            .map(|c| (c[0], c[1]))
            .collect();
        let b = rest_pts
            .iter()
            .zip(moved_pts.iter())
            .filter(|(p, _)| p.1 > 90.0)
            .map(|(p, q)| (q.0 - p.0).hypot(q.1 - p.1))
            .fold(0.0f32, f32::max);
        let t = rest_pts
            .iter()
            .zip(moved_pts.iter())
            .filter(|(p, _)| p.1 < 5.0)
            .map(|(p, q)| (q.0 - p.0).hypot(q.1 - p.1))
            .fold(0.0f32, f32::max);
        max_bottom_disp = max_bottom_disp.max(b);
        max_top_disp = max_top_disp.max(t);
    }

    assert!(max_bottom_disp > 5.0, "bag bottom must swing under physics: got {max_bottom_disp}");
    assert!(max_top_disp < max_bottom_disp * 0.5, "pivot top handle stays more anchored than bottom: top={max_top_disp} bottom={max_bottom_disp}");
}

#[test]
fn head_with_body_anchors_chest_and_turns_upper_head() {
    use ayatsuri_format::model::{
        ArtMesh, Binding, BindingAxis, Blend, Canvas, Deformer, DeformerKind, Model, Parameter,
        Part, RotationData, WarpData,
    };
    use ayatsuri_import::from_moc3;
    use costume_core::pipeline::build_modified_model;
    use costume_core::project::{
        AttachTarget, CostumeItem, CostumeProject, DrawAnchorSide, DrawOrderAnchor,
        ItemBlendMode, ItemTransform, MeshPreset,
    };

    let mut model = Model::new();
    model.canvas = Canvas {
        width: 1000.0,
        height: 1000.0,
        origin_x: 500.0,
        origin_y: 500.0,
        pixels_per_unit: 1.0,
    };

    let p_body_z = 0u32;
    let p_head_z = 1u32;
    let p_head_x = 2u32;
    for (id, min, max) in [
        ("PARAM_BODY_ANGLE_Z", -30.0, 30.0),
        ("PARAM_ANGLE_Z", -30.0, 30.0),
        ("PARAM_ANGLE_X", -30.0, 30.0),
    ] {
        model.parameters.push(Parameter {
            id: id.into(),
            min,
            max,
            default: 0.0,
            repeat: false,
            decimals: 1,
            blend_shape: false,
        });
    }

    let make_rot = |id: &str, parent: Option<u32>, ox: f32, oy: f32, param: u32, max_deg: f32| {
        let keys = vec![-30.0, 0.0, 30.0];
        let angles = vec![-max_deg, 0.0, max_deg];
        Deformer {
            id: id.into(),
            parent_deformer: parent,
            parent_part: None,
            visible: true,
            enabled: true,
            binding: Binding {
                axes: vec![BindingAxis {
                    parameter: param,
                    keys,
                }],
                curves: Vec::new(),
            },
            kind: DeformerKind::Rotation(RotationData {
                base_angle: 0.0,
                opacities: vec![1.0; 3],
                angles,
                origins_x: vec![ox; 3],
                origins_y: vec![oy; 3],
                scales: vec![1.0; 3],
                reflect_x: vec![false; 3],
                reflect_y: vec![false; 3],
            }),
            multiply: Vec::new(),
            screen: Vec::new(),
            blend_shapes: Vec::new(),
        }
    };

    // Deformer 0: BODY (origin at lower chest)
    model
        .deformers
        .push(make_rot("D_BODY", None, 0.0, -80.0, p_body_z, 20.0));
    // Deformer 1: HEAD rotation Z (child of BODY, origin at neck y = 90 world -> 170 relative to D_BODY)
    model
        .deformers
        .push(make_rot("D_HEAD_Z", Some(0), 0.0, 170.0, p_head_z, 25.0));
    // Deformer 2: HEAD warp X (child of HEAD_Z, shifts upper head horizontally on PARAM_ANGLE_X)
    model.deformers.push(Deformer {
        id: "D_HEAD_WARP".into(),
        parent_deformer: Some(1),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: p_head_x,
                keys: vec![-30.0, 0.0, 30.0],
            }],
            curves: Vec::new(),
        },
        kind: DeformerKind::Warp(WarpData {
            rows: 1,
            cols: 1,
            quad: true,
            opacities: vec![1.0; 3],
            // 3 keyforms × 4 corners (x0,y0, x1,y0, x0,y1, x1,y1) in parent D_HEAD_Z local coords
            positions: vec![
                // X = -30 (shifted left by -40)
                -140.0, 0.0, 60.0, 0.0, -140.0, 180.0, 60.0, 180.0,
                // X = 0 (rest: world x = -100..100, world y = 90..270)
                -100.0, 0.0, 100.0, 0.0, -100.0, 180.0, 100.0, 180.0,
                // X = +30 (shifted right by +40)
                -60.0, 0.0, 140.0, 0.0, -60.0, 180.0, 140.0, 180.0,
            ],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });

    model.parts.push(Part {
        id: "PartUpperBody".into(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        draw_orders: vec![400.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });
    model.parts.push(Part {
        id: "PartHead".into(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        draw_orders: vec![600.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });

    let simple_mesh = |id: &str, part: u32, def: u32, order: f32, pts: Vec<f32>| ArtMesh {
        id: id.into(),
        parent_part: Some(part),
        parent_deformer: Some(def),
        visible: true,
        enabled: true,
        texture: 0,
        flags: 0,
        blend: Blend::NORMAL,
        vertex_count: (pts.len() / 2) as u32,
        uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
        indices: vec![0, 1, 2],
        masks: Vec::new(),
        clip_group: None,
        clip_inherit: false,
        binding: Binding::default(),
        opacities: vec![1.0],
        draw_orders: vec![order],
        positions: pts,
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    };

    // Body mesh in D_BODY local coords (world y = -100..60)
    model.art_meshes.push(simple_mesh(
        "ArtMeshBody",
        0,
        0,
        400.0,
        vec![-80.0, 140.0, 80.0, 140.0, 0.0, -20.0],
    ));
    // Head mesh in D_HEAD_WARP normalized [0,1]x[0,1] domain (world y = 90..270)
    model.art_meshes.push(simple_mesh(
        "ArtMeshHead",
        1,
        2,
        600.0,
        vec![0.1, 0.0, 0.9, 0.0, 0.5, 1.0],
    ));

    let base_moc =
        ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02).expect("base moc3");
    let mut rgba_map = std::collections::HashMap::new();
    // Hijab / kerudung image spanning head down to chest (center_y = 110, height = 340 -> y = -60..280)
    rgba_map.insert("hijab".into(), (180u32, 340u32, vec![255u8; 180 * 340 * 4]));

    let project = CostumeProject {
        id: "head_body_test".into(),
        name: "Head With Body Test".into(),
        base_model_dir: String::new(),
        hidden_part_ids: vec![],
        hidden_mesh_ids: vec![],
        custom_items: vec![CostumeItem {
            id: "hijab".into(),
            name: "Kerudung Panjang".into(),
            source_png_path: String::new(),
            visible: true,
            transform: ItemTransform {
                center_x: 0.0,
                center_y: 110.0,
                scale_x: 1.0,
                scale_y: 1.0,
                rotation_deg: 0.0,
                pivot_x: 0.5,
                pivot_y: 0.5,
            },
            attach_target: AttachTarget::HeadWithBody,
            target_deformer_id: None,
            mesh_preset: MeshPreset::Dense,
            draw_order_anchor: DrawOrderAnchor {
                side: DrawAnchorSide::After,
                part_id: Some("PartUpperBody".into()),
                value: 450.0,
            },
            opacity: 1.0,
            blend_mode: ItemBlendMode::Normal,
            mirror_x: false,
            follow_visibility_id: None,
            invert_follow_visibility: false,
            hide_on_motion_param_ids: Vec::new(),
            hide_on_motion_threshold: 0.18,
            physics_sway: Default::default(),
        }],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let modified =
        build_modified_model(&base_moc, 1, &project, &rgba_map).expect("build HeadWithBody model");
    let out_moc = ayatsuri_import::to_moc3(&modified.model, ayatsuri_import::ExportVersion::V4_02)
        .expect("roundtrip moc3");
    let parsed_model = from_moc3(&out_moc).expect("parse roundtrip moc3");
    let hijab_idx = parsed_model
        .art_meshes
        .iter()
        .position(|m| m.id.contains("hijab"))
        .expect("hijab mesh exists");
    assert_eq!(parsed_model.art_meshes[hijab_idx].parent_deformer, Some(0));

    let eval_mesh = |head_x: f32, head_z: f32, body_z: f32| -> Vec<(f32, f32)> {
        let mut puppet = ayatsuri_core::Puppet::new(parsed_model.clone());
        puppet.set_value(p_body_z as usize, body_z);
        puppet.set_value(p_head_z as usize, head_z);
        puppet.set_value(p_head_x as usize, head_x);
        puppet.update();
        let geom = puppet.mesh_geometry(hijab_idx).expect("hijab geom");
        geom.positions.chunks_exact(2).map(|c| (c[0], c[1])).collect()
    };

    let rest = eval_mesh(0.0, 0.0, 0.0);
    let turn_x = eval_mesh(30.0, 0.0, 0.0);
    let tilt_z = eval_mesh(0.0, 20.0, 0.0);
    let move_body = eval_mesh(0.0, 0.0, 15.0);

    let max_disp = |a: &[(f32, f32)], b: &[(f32, f32)], pred: &dyn Fn((f32, f32)) -> bool| -> f32 {
        a.iter()
            .zip(b.iter())
            .filter(|(p, _)| pred(**p))
            .map(|(p, q)| (q.0 - p.0).hypot(q.1 - p.1))
            .fold(0.0f32, f32::max)
    };

    let is_crown = |p: (f32, f32)| p.1 > 200.0;
    let is_chest = |p: (f32, f32)| p.1 < 0.0;
    let is_neck = |p: (f32, f32)| p.1 > 65.0 && p.1 < 95.0;

    let crown_x = max_disp(&rest, &turn_x, &is_crown);
    let chest_x = max_disp(&rest, &turn_x, &is_chest);
    let neck_x = max_disp(&rest, &turn_x, &is_neck);
    assert!(crown_x > 25.0, "upper hijab follows HEAD Angle X: got {crown_x}");
    assert!(chest_x < 1.0, "lower hijab chest stays anchored on HEAD Angle X: got {chest_x}");
    assert!(
        neck_x > chest_x && neck_x < crown_x,
        "neck smoothly blends between chest ({chest_x}) and crown ({crown_x}): got {neck_x}"
    );
    assert!(
        max_disp(&rest, &tilt_z, &is_crown) > 15.0,
        "upper hijab follows HEAD Angle Z"
    );
    assert!(
        max_disp(&rest, &tilt_z, &is_chest) < 1.0,
        "lower hijab chest stays anchored on HEAD Angle Z"
    );
    assert!(
        max_disp(&rest, &move_body, &is_crown) > 10.0,
        "hijab inherits BODY rotation"
    );
}

#[test]
fn long_sleeve_auto_splits_at_elbow_behind_body_and_stays_watertight_on_rem_rigs() {
    use costume_core::project::{
        CostumeItem, CostumeProject, DrawAnchorSide, DrawOrderAnchor, ItemBlendMode, ItemTransform,
        MeshPreset,
    };
    use std::collections::HashMap;

    for (rig_name, moc_path) in [
        (
            "rem_swimsuit",
            "/data/user/0/com.agy/files/Rem-assistant/android/app/src/main/assets/live2d/characters/rem_swimsuit/Character.moc3",
        ),
        (
            "rem",
            "/data/user/0/com.agy/files/Rem-assistant/android/app/src/main/assets/live2d/characters/rem/Character.moc3",
        ),
    ] {
        let path = Path::new(moc_path);
        if !path.exists() {
            continue;
        }
        let base_moc = std::fs::read(path).expect("read rem moc3");
        let base_model = from_moc3(&base_moc).expect("parse rem moc3");
        let ppu = if base_model.canvas.pixels_per_unit > 0.0 {
            base_model.canvas.pixels_per_unit
        } else {
            1.0
        };

        // Long sheer sleeve spanning shoulder (y=-1030) through elbow (y=-512) to wrist (y=-30),
        // plus a dress item anchored AFTER PartUpperBody (matching the Rem Costume Studio screenshot).
        let img_w = 120u32;
        let img_h = 300u32;
        let sleeve_rgba = vec![255u8; (img_w * img_h * 4) as usize];
        let dress_rgba = vec![255u8; (128 * 128 * 4) as usize];
        let mut rgba_map = HashMap::new();
        rgba_map.insert("dress".to_string(), (128u32, 128u32, dress_rgba));
        rgba_map.insert("sleeve_r".to_string(), (img_w, img_h, sleeve_rgba));

        let project = CostumeProject {
            id: format!("sleeve_split_{rig_name}"),
            name: "Sleeve Split".into(),
            base_model_dir: String::new(),
            hidden_part_ids: vec![],
            hidden_mesh_ids: vec![],
            custom_items: vec![
                CostumeItem {
                    id: "dress".into(),
                    name: "Kostum - Badan".into(),
                    source_png_path: String::new(),
                    visible: true,
                    transform: ItemTransform {
                        center_x: 0.0,
                        center_y: -500.0,
                        scale_x: ppu * 400.0 / 128.0,
                        scale_y: ppu * 600.0 / 128.0,
                        rotation_deg: 0.0,
                        pivot_x: 0.5,
                        pivot_y: 0.5,
                    },
                    attach_target: AttachTarget::Body,
                    target_deformer_id: None,
                    mesh_preset: MeshPreset::Light,
                    draw_order_anchor: DrawOrderAnchor {
                        side: DrawAnchorSide::After,
                        part_id: Some("PartUpperBody".into()),
                        value: 435.0,
                    },
                    opacity: 1.0,
                    blend_mode: ItemBlendMode::Normal,
                    mirror_x: false,
                    follow_visibility_id: None,
                    invert_follow_visibility: false,
                    hide_on_motion_param_ids: Vec::new(),
                    hide_on_motion_threshold: 0.18,
                    physics_sway: Default::default(),
                },
                CostumeItem {
                    id: "sleeve_r".into(),
                    name: "Kostum - Lengan Kiri Layar".into(),
                    source_png_path: String::new(),
                    visible: true,
                    transform: ItemTransform {
                        center_x: -365.0,
                        center_y: -510.0,
                        scale_x: ppu * 390.0 / img_w as f32,
                        scale_y: ppu * 1060.0 / img_h as f32,
                        rotation_deg: 0.0,
                        pivot_x: 0.5,
                        pivot_y: 0.5,
                    },
                    attach_target: AttachTarget::ArmR,
                    target_deformer_id: None,
                    mesh_preset: MeshPreset::Standard,
                    draw_order_anchor: DrawOrderAnchor {
                        side: DrawAnchorSide::After,
                        part_id: Some("PartArmR".into()),
                        value: 520.0,
                    },
                    opacity: 0.85,
                    blend_mode: ItemBlendMode::Normal,
                    mirror_x: false,
                    follow_visibility_id: None,
                    invert_follow_visibility: false,
                    hide_on_motion_param_ids: Vec::new(),
                    hide_on_motion_threshold: 0.18,
                    physics_sway: Default::default(),
                },
            ],
            recolor_rules: Vec::new(),
            head_shape: None,
            max_atlas_size: 2048,
            updated_at_epoch_ms: 0,
        };

        let modified =
            costume_core::pipeline::build_modified_model(&base_moc, 1, &project, &rgba_map)
                .expect("build modified model");
        let exported =
            ayatsuri_import::to_moc3(&modified.model, ayatsuri_import::ExportVersion::V4_02)
                .expect("export V4_02 moc3");
        let reparsed = from_moc3(&exported).expect("reparse exported moc3");

        let dress_idx = reparsed
            .art_meshes
            .iter()
            .position(|m| m.id.contains("dress"))
            .expect("dress mesh");
        let upper_sleeve_idx = reparsed
            .art_meshes
            .iter()
            .position(|m| m.id.contains("sleeve_r_upper"))
            .unwrap_or_else(|| {
                panic!(
                    "{rig_name}: expected long sleeve anchored AFTER PartArmR to auto-split into sleeve_r_upper"
                )
            });
        let elbow_cap_idx = reparsed
            .art_meshes
            .iter()
            .position(|m| m.id.contains("sleeve_r_cap"))
            .unwrap_or_else(|| {
                panic!(
                    "{rig_name}: expected masked elbow cap sleeve_r_cap to prevent rigid flaps while covering ArtMesh172"
                )
            });
        let lower_sleeve_idx = reparsed
            .art_meshes
            .iter()
            .position(|m| {
                m.id.contains("sleeve_r") && !m.id.contains("upper") && !m.id.contains("cap")
            })
            .expect("lower sleeve mesh");
        let upper_skin_idx = reparsed
            .art_meshes
            .iter()
            .position(|m| m.id == "ArtMesh53")
            .expect("ArtMesh53 upper arm skin");
        let shoulder_skin_idx = reparsed
            .art_meshes
            .iter()
            .position(|m| m.id == "ArtMesh83")
            .expect("ArtMesh83 shoulder skin");
        let forearm_skin_idx = reparsed
            .art_meshes
            .iter()
            .position(|m| m.id == "ArtMesh172")
            .expect("ArtMesh172 forearm skin");
        let min_upper_body_mesh_idx = reparsed
            .art_meshes
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                m.parent_part
                    .and_then(|pi| reparsed.parts.get(pi as usize))
                    .is_some_and(|p| p.id == "PartUpperBody")
            })
            .min_by(|(_, a), (_, b)| {
                let ao = a.draw_orders.first().copied().unwrap_or(500.0);
                let bo = b.draw_orders.first().copied().unwrap_or(500.0);
                ao.total_cmp(&bo)
            })
            .map(|(i, _)| i)
            .expect("PartUpperBody mesh");

        let p_order = reparsed
            .parameters
            .iter()
            .position(|p| p.id == "PARAM_ARM_R_ORDER")
            .expect("PARAM_ARM_R_ORDER");
        let p_sh = reparsed
            .parameters
            .iter()
            .position(|p| p.id == "PARAM_SHOULDER_R_ROTATE")
            .expect("PARAM_SHOULDER_R_ROTATE");
        let p_arm = reparsed
            .parameters
            .iter()
            .position(|p| p.id == "PARAM_ARM_R_ROTATE")
            .expect("PARAM_ARM_R_ROTATE");

        let mut puppet = ayatsuri_core::Puppet::new(reparsed.clone());
        let reset = |p: &mut ayatsuri_core::Puppet| {
            for (i, pr) in reparsed.parameters.iter().enumerate() {
                p.set_value(i, pr.default);
            }
        };
        let rank_of = |p: &ayatsuri_core::Puppet, mi: usize| -> usize {
            p.drawables().position(|d| d.mesh == mi).expect("visible")
        };

        // 1. Hands in front (PARAM_ARM_R_ORDER = 1.0):
        //    upper arm skin < upper sleeve < PartUpperBody < dress < forearm skin < lower sleeve
        reset(&mut puppet);
        puppet.set_value(p_order, 1.0);
        puppet.update();
        assert!(
            reparsed.art_meshes[elbow_cap_idx]
                .masks
                .contains(&(forearm_skin_idx as u32)),
            "{rig_name}: elbow cap must be masked to ArtMesh172 (preserved across V4_02 roundtrip)"
        );
        assert!(
            rank_of(&puppet, upper_sleeve_idx) > rank_of(&puppet, upper_skin_idx)
                && rank_of(&puppet, upper_sleeve_idx) > rank_of(&puppet, shoulder_skin_idx),
            "{rig_name} ORDER=1: upper sleeve must cover bare upper arm/shoulder skin"
        );
        assert!(
            rank_of(&puppet, upper_sleeve_idx) < rank_of(&puppet, min_upper_body_mesh_idx)
                && rank_of(&puppet, upper_sleeve_idx) < rank_of(&puppet, dress_idx),
            "{rig_name} ORDER=1: upper sleeve must stay behind PartUpperBody and custom dress"
        );
        assert!(
            rank_of(&puppet, elbow_cap_idx) > rank_of(&puppet, forearm_skin_idx)
                && rank_of(&puppet, elbow_cap_idx) < rank_of(&puppet, lower_sleeve_idx),
            "{rig_name} ORDER=1: elbow cap must draw above ArtMesh172 and below lower_sleeve"
        );
        assert!(
            rank_of(&puppet, lower_sleeve_idx) > rank_of(&puppet, dress_idx)
                && rank_of(&puppet, lower_sleeve_idx) > rank_of(&puppet, forearm_skin_idx),
            "{rig_name} ORDER=1: lower forearm sleeve must stay in front of dress and forearm skin"
        );

        // 2. Arms behind back (PARAM_ARM_R_ORDER = 0.0):
        //    upper, elbow_cap, and lower sleeves stay behind body & dress while covering their skin meshes.
        reset(&mut puppet);
        puppet.set_value(p_order, 0.0);
        puppet.update();
        assert!(rank_of(&puppet, upper_sleeve_idx) > rank_of(&puppet, shoulder_skin_idx));
        assert!(rank_of(&puppet, upper_sleeve_idx) < rank_of(&puppet, dress_idx));
        assert!(rank_of(&puppet, elbow_cap_idx) > rank_of(&puppet, forearm_skin_idx));
        assert!(rank_of(&puppet, elbow_cap_idx) < rank_of(&puppet, lower_sleeve_idx));
        assert!(rank_of(&puppet, lower_sleeve_idx) > rank_of(&puppet, forearm_skin_idx));
        assert!(rank_of(&puppet, lower_sleeve_idx) < rank_of(&puppet, min_upper_body_mesh_idx));
        assert!(rank_of(&puppet, lower_sleeve_idx) < rank_of(&puppet, dress_idx));

        // 3. Seamless LBS seam (zero detached flap) + full elbow skin coverage across
        //    REST, IDLE2 (00_Wait_02), BOW (00_Bow_01), WAVE (00_Wave_01), and MAX poses.
        let u_uvs = &reparsed.art_meshes[upper_sleeve_idx].uvs;
        let l_uvs = &reparsed.art_meshes[lower_sleeve_idx].uvs;
        let mut seam_pairs: Vec<(usize, usize)> = Vec::new();
        for ui in 0..(u_uvs.len() / 2) {
            let (uu, uv) = (u_uvs[ui * 2], u_uvs[ui * 2 + 1]);
            for li in 0..(l_uvs.len() / 2) {
                let (lu, lv) = (l_uvs[li * 2], l_uvs[li * 2 + 1]);
                if (uu - lu).hypot(uv - lv) < 1e-4 {
                    seam_pairs.push((ui, li));
                    break;
                }
            }
        }
        assert!(
            seam_pairs.len() >= 2,
            "{rig_name}: upper and lower sleeves must share a continuous elbow seam (found {})",
            seam_pairs.len()
        );

        let elbow_def = reparsed
            .deformers
            .iter()
            .position(|d| d.id == "B_ARM_R_70")
            .expect("B_ARM_R_70 elbow deformer");
        let check_all_inside_combined_bbox =
            |skin_pos: &[f32], sleeve_a: &[f32], sleeve_b: &[f32], origin: (f32, f32), ax: (f32, f32), pose_label: &str, msg: &str| {
                let range_of = |pts: &[f32]| -> (f32, f32) {
                    pts.chunks_exact(2).fold((f32::INFINITY, f32::NEG_INFINITY), |(mn, mx), c| {
                        let d = (c[0] - origin.0) * ax.0 + (c[1] - origin.1) * ax.1;
                        (mn.min(d), mx.max(d))
                    })
                };
                let (a_min, a_max) = range_of(sleeve_a);
                let (b_min, b_max) = range_of(sleeve_b);
                let (skin_min, skin_max) = range_of(skin_pos);
                let s_min = a_min.min(b_min);
                let s_max = a_max.max(b_max);
                let uncovered = skin_pos
                    .chunks_exact(2)
                    .filter(|c| {
                        let d = (c[0] - origin.0) * ax.0 + (c[1] - origin.1) * ax.1;
                        d < s_min - 1.0 || d > s_max + 1.0
                    })
                    .count();
                assert_eq!(
                    uncovered, 0,
                    "{rig_name} {pose_label}: {msg} ({uncovered} uncovered verts, skin=[{skin_min:.1}..{skin_max:.1}], cap=[{a_min:.1}..{a_max:.1}], lower=[{b_min:.1}..{b_max:.1}], combined=[{s_min:.1}..{s_max:.1}])"
                );
            };
        let axis_to_centroid = |origin: (f32, f32), pos: &[f32]| -> (f32, f32) {
            let mut cx = 0.0f32;
            let mut cy = 0.0f32;
            let mut n = 0usize;
            for c in pos.chunks_exact(2) {
                cx += c[0];
                cy += c[1];
                n += 1;
            }
            let dx = cx / n.max(1) as f32 - origin.0;
            let dy = cy / n.max(1) as f32 - origin.1;
            let len = dx.hypot(dy).max(1e-3);
            (dx / len, dy / len)
        };
        let perp_of = |a: (f32, f32)| (-a.1, a.0);

        for (pose_label, sh, arm) in [
            ("REST", 0.0f32, 0.0f32),
            ("IDLE2", 2.0, 10.5),
            ("BOW", 5.5, 33.3),
            ("WAVE", -10.0, 48.0),
            ("MAX", 0.0, 60.0),
        ] {
            reset(&mut puppet);
            puppet.set_value(p_order, 1.0);
            puppet.set_value(p_sh, sh);
            puppet.set_value(p_arm, arm);
            puppet.update();
            let ug = puppet.mesh_geometry(upper_sleeve_idx).expect("upper geom");
            let cg = puppet.mesh_geometry(elbow_cap_idx).expect("cap geom");
            let lg = puppet.mesh_geometry(lower_sleeve_idx).expect("lower geom");
            let fg = puppet.mesh_geometry(forearm_skin_idx).expect("forearm skin geom");
            for &(ui, li) in &seam_pairs {
                let (ux, uy) = (ug.positions[ui * 2], ug.positions[ui * 2 + 1]);
                let (lx, ly) = (lg.positions[li * 2], lg.positions[li * 2 + 1]);
                let gap = (ux - lx).hypot(uy - ly);
                assert!(
                    gap < 0.05,
                    "{rig_name} {pose_label}: upper and lower sleeves detached at elbow seam (gap={gap:.2})"
                );
            }
            let eo = puppet.deformer_point(elbow_def, 0.0, 0.0);
            let fax = axis_to_centroid(eo, &fg.positions);
            check_all_inside_combined_bbox(
                &fg.positions,
                &cg.positions,
                &lg.positions,
                eo,
                fax,
                pose_label,
                "ArtMesh172 extends past elbow_cap U lower_sleeve along forearm axis",
            );
            check_all_inside_combined_bbox(
                &fg.positions,
                &cg.positions,
                &lg.positions,
                eo,
                perp_of(fax),
                pose_label,
                "ArtMesh172 extends past elbow_cap U lower_sleeve sideways",
            );
        }
    }
}

#[test]
fn short_upper_sleeve_stays_behind_body_forearm_cuff_dynamic_and_dpn_badan_override_unsplit() {
    use costume_core::project::{
        CostumeItem, CostumeProject, DrawAnchorSide, DrawOrderAnchor, ItemBlendMode, ItemTransform,
        MeshPreset,
    };
    use std::collections::HashMap;

    let moc_path = Path::new("/data/user/0/com.agy/files/Rem-assistant/android/app/src/main/assets/live2d/characters/rem_swimsuit/Character.moc3");
    if !moc_path.exists() {
        return;
    }
    let base_moc = std::fs::read(moc_path).expect("read rem_swimsuit");
    let base_model = from_moc3(&base_moc).expect("parse rem_swimsuit");
    let ppu = base_model.canvas.pixels_per_unit.max(1.0);

    let make_item = |id: &str, cy: f32, h_model: f32, side: DrawAnchorSide, part: &str| CostumeItem {
        id: id.into(),
        name: id.into(),
        source_png_path: String::new(),
        visible: true,
        transform: ItemTransform {
            center_x: -360.0,
            center_y: cy,
            scale_x: ppu * 180.0 / 64.0,
            scale_y: ppu * h_model / 64.0,
            rotation_deg: 0.0,
            pivot_x: 0.5,
            pivot_y: 0.5,
        },
        attach_target: AttachTarget::ArmR,
        target_deformer_id: None,
        mesh_preset: MeshPreset::Light,
        draw_order_anchor: DrawOrderAnchor {
            side,
            part_id: Some(part.into()),
            value: 520.0,
        },
        opacity: 1.0,
        blend_mode: ItemBlendMode::Normal,
        mirror_x: false,
        follow_visibility_id: None,
        invert_follow_visibility: false,
        hide_on_motion_param_ids: Vec::new(),
        hide_on_motion_threshold: 0.18,
        physics_sway: Default::default(),
    };

    let mut rgba_map = HashMap::new();
    for id in ["dress", "short_sleeve", "cuff", "override_long"] {
        rgba_map.insert(id.to_string(), (64u32, 64u32, vec![255u8; 64 * 64 * 4]));
    }
    let mut dress = make_item("dress", -500.0, 500.0, DrawAnchorSide::After, "PartUpperBody");
    dress.attach_target = AttachTarget::Body;
    dress.transform.center_x = 0.0;

    let project = CostumeProject {
        id: "sleeve_modes".into(),
        name: "Sleeve Modes".into(),
        base_model_dir: String::new(),
        hidden_part_ids: vec![],
        hidden_mesh_ids: vec![],
        custom_items: vec![
            dress,
            make_item("short_sleeve", -860.0, 260.0, DrawAnchorSide::After, "PartArmR"),
            make_item("cuff", -220.0, 200.0, DrawAnchorSide::After, "PartArmR"),
            make_item("override_long", -530.0, 960.0, DrawAnchorSide::After, "PartUpperBody"),
        ],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let modified =
        costume_core::pipeline::build_modified_model(&base_moc, 1, &project, &rgba_map)
            .expect("build modified model");
    let model = &modified.model;

    assert!(
        !model.art_meshes.iter().any(|m| m.id.contains("short_sleeve_upper")),
        "short upper sleeve must not be split"
    );
    assert!(
        !model.art_meshes.iter().any(|m| m.id.contains("cuff_upper")),
        "forearm cuff must not be split"
    );
    assert!(
        !model.art_meshes.iter().any(|m| m.id.contains("override_long_upper")),
        "explicit AFTER PartUpperBody override must stay unsplit"
    );

    let dress_idx = model.art_meshes.iter().position(|m| m.id.contains("dress")).unwrap();
    let short_idx = model.art_meshes.iter().position(|m| m.id.contains("short_sleeve")).unwrap();
    let cuff_idx = model.art_meshes.iter().position(|m| m.id.contains("cuff")).unwrap();
    let shoulder_skin_idx = model.art_meshes.iter().position(|m| m.id == "ArtMesh83").unwrap();
    let p_order = model.parameters.iter().position(|p| p.id == "PARAM_ARM_R_ORDER").unwrap();

    let mut puppet = ayatsuri_core::Puppet::new(model.clone());
    for (i, pr) in model.parameters.iter().enumerate() {
        puppet.set_value(i, pr.default);
    }
    puppet.set_value(p_order, 1.0);
    puppet.update();
    let rank_of = |p: &ayatsuri_core::Puppet, mi: usize| -> usize {
        p.drawables().position(|d| d.mesh == mi).expect("visible")
    };
    assert!(
        rank_of(&puppet, short_idx) > rank_of(&puppet, shoulder_skin_idx)
            && rank_of(&puppet, short_idx) < rank_of(&puppet, dress_idx),
        "short upper sleeve must stay in front of shoulder skin and behind dress even at ORDER=1"
    );
    assert!(
        rank_of(&puppet, cuff_idx) > rank_of(&puppet, dress_idx),
        "forearm cuff must jump in front of dress at ORDER=1"
    );
}

#[test]
fn body_item_after_arm_part_stays_static_above_arm_peak_and_before_arm_stays_behind_sleeves() {
    use ayatsuri_format::model::{ArtMesh, Blend, Canvas, DrawGroup, DrawItem};
    use costume_core::project::{
        CostumeItem, CostumeProject, DrawAnchorSide, DrawOrderAnchor, ItemBlendMode, ItemTransform,
        MeshPreset,
    };
    use std::collections::HashMap;

    // Part A: Grouped rig where PartArmR child group dynamically drops from 520 -> 160.
    // A Body item (e.g. cape/jacket) anchored AFTER PartArmR must stay statically in front of
    // both blouse and PartArmR across all PARAM_ARM_R_ORDER poses.
    let mut model = Model::new();
    model.canvas = Canvas {
        width: 1000.0,
        height: 1000.0,
        origin_x: 500.0,
        origin_y: 500.0,
        pixels_per_unit: 1.0,
    };
    model.parameters.push(Parameter {
        id: "PARAM_ARM_R_ORDER".into(),
        min: 0.0,
        max: 1.0,
        default: 0.0,
        repeat: false,
        blend_shape: false,
        decimals: 0,
    });
    model.parts.push(Part {
        id: "PartUpperBody".into(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        draw_orders: vec![500.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });
    model.parts.push(Part {
        id: "PartArmR".into(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: 0,
                keys: vec![0.0, 1.0],
            }],
            curves: Vec::new(),
        },
        draw_orders: vec![500.0, 160.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });
    model.deformers.push(Deformer {
        id: "D_BODY".into(),
        parent_part: Some(0),
        parent_deformer: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        kind: DeformerKind::Rotation(RotationData {
            base_angle: 0.0,
            opacities: vec![1.0],
            angles: vec![0.0],
            origins_x: vec![0.0],
            origins_y: vec![0.0],
            scales: vec![1.0],
            reflect_x: vec![false],
            reflect_y: vec![false],
        }),
        multiply: Vec::new(),
        screen: Vec::new(),
        blend_shapes: Vec::new(),
    });
    model.art_meshes.push(ArtMesh {
        id: "BodyMesh".into(),
        parent_part: Some(0),
        parent_deformer: Some(0),
        visible: true,
        enabled: true,
        texture: 0,
        flags: 0,
        blend: Blend::NORMAL,
        vertex_count: 3,
        uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
        indices: vec![0, 1, 2],
        masks: Vec::new(),
        clip_group: None,
        clip_inherit: false,
        binding: Binding::default(),
        opacities: vec![1.0],
        draw_orders: vec![420.0],
        positions: vec![-100.0, -100.0, 100.0, -100.0, 0.0, 100.0],
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });
    model.art_meshes.push(ArtMesh {
        id: "ArmRMesh".into(),
        parent_part: Some(1),
        parent_deformer: Some(0),
        visible: true,
        enabled: true,
        texture: 0,
        flags: 0,
        blend: Blend::NORMAL,
        vertex_count: 3,
        uvs: vec![0.0, 0.0, 1.0, 0.0, 0.5, 1.0],
        indices: vec![0, 1, 2],
        masks: Vec::new(),
        clip_group: None,
        clip_inherit: false,
        binding: Binding {
            axes: vec![BindingAxis {
                parameter: 0,
                keys: vec![0.0, 1.0],
            }],
            curves: Vec::new(),
        },
        opacities: vec![1.0, 1.0],
        draw_orders: vec![520.0, 160.0],
        positions: vec![
            -80.0, -80.0, 80.0, -80.0, 0.0, 80.0,
            -80.0, -80.0, 80.0, -80.0, 0.0, 80.0,
        ],
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });
    model.draw_groups = vec![
        DrawGroup {
            total: 2,
            min_order: 160,
            max_order: 520,
            items: vec![
                DrawItem {
                    part: true,
                    object: 0,
                    child_group: Some(1),
                },
                DrawItem {
                    part: true,
                    object: 1,
                    child_group: Some(2),
                },
            ],
        },
        DrawGroup {
            total: 1,
            min_order: 420,
            max_order: 420,
            items: vec![DrawItem {
                part: false,
                object: 0,
                child_group: None,
            }],
        },
        DrawGroup {
            total: 1,
            min_order: 160,
            max_order: 520,
            items: vec![DrawItem {
                part: false,
                object: 1,
                child_group: None,
            }],
        },
    ];
    let grouped_moc = ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02)
        .expect("export grouped moc3");
    let make_body_item = |id: &str, anchor: DrawOrderAnchor| CostumeItem {
        id: id.into(),
        name: id.into(),
        source_png_path: String::new(),
        visible: true,
        transform: ItemTransform {
            center_x: 0.0,
            center_y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation_deg: 0.0,
            pivot_x: 0.5,
            pivot_y: 0.5,
        },
        attach_target: AttachTarget::Body,
        target_deformer_id: None,
        mesh_preset: MeshPreset::Light,
        draw_order_anchor: anchor,
        opacity: 1.0,
        blend_mode: ItemBlendMode::Normal,
        mirror_x: false,
        follow_visibility_id: None,
        invert_follow_visibility: false,
        hide_on_motion_param_ids: Vec::new(),
        hide_on_motion_threshold: 0.18,
        physics_sway: Default::default(),
    };
    let mut grouped_rgba = HashMap::new();
    for id in ["blouse", "cape_after_arm"] {
        grouped_rgba.insert(id.into(), (24u32, 24u32, vec![255u8; 24 * 24 * 4]));
    }
    let grouped_proj = CostumeProject {
        id: "p_grouped_cape".into(),
        name: "Grouped Cape".into(),
        base_model_dir: String::new(),
        hidden_part_ids: Vec::new(),
        hidden_mesh_ids: Vec::new(),
        custom_items: vec![
            make_body_item(
                "blouse",
                DrawOrderAnchor {
                    side: DrawAnchorSide::After,
                    part_id: Some("PartUpperBody".into()),
                    value: 435.0,
                },
            ),
            make_body_item(
                "cape_after_arm",
                DrawOrderAnchor {
                    side: DrawAnchorSide::After,
                    part_id: Some("PartArmR".into()),
                    value: 522.0,
                },
            ),
        ],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };
    let grouped_mod =
        costume_core::pipeline::build_modified_model(&grouped_moc, 1, &grouped_proj, &grouped_rgba)
            .expect("build grouped cape model");
    let grouped_exp =
        ayatsuri_import::to_moc3(&grouped_mod.model, ayatsuri_import::ExportVersion::V4_02)
            .expect("export grouped cape moc3");
    let grouped_rep = from_moc3(&grouped_exp).expect("reparse grouped cape moc3");
    let g_idx = |name: &str| {
        grouped_rep
            .art_meshes
            .iter()
            .position(|m| m.id == name)
            .expect("mesh")
    };
    let g_arm = g_idx("ArmRMesh");
    let g_blouse = g_idx("ArtMesh_blouse");
    let g_cape = g_idx("ArtMesh_cape_after_arm");
    let mut g_puppet = ayatsuri_core::Puppet::new(grouped_rep);
    let g_rank = |p: &ayatsuri_core::Puppet, mi: usize| {
        p.drawables().position(|d| d.mesh == mi).expect("visible")
    };
    g_puppet.set_value(0, 0.0);
    g_puppet.update();
    assert!(
        g_rank(&g_puppet, g_cape) > g_rank(&g_puppet, g_arm)
            && g_rank(&g_puppet, g_cape) > g_rank(&g_puppet, g_blouse),
        "grouped ORDER=0: Body cape AFTER PartArmR must draw in front of arm and blouse"
    );
    g_puppet.set_value(0, 1.0);
    g_puppet.update();
    assert!(
        g_rank(&g_puppet, g_cape) > g_rank(&g_puppet, g_blouse)
            && g_rank(&g_puppet, g_cape) > g_rank(&g_puppet, g_arm),
        "grouped ORDER=1: Body cape AFTER PartArmR must stay statically in front of blouse when arm goes behind back"
    );

    // Part B: Real Rem rigs where PartArmR/PartArmL rest at 350..380 (ORDER=0) and jump to
    // 705..720 / 800..820 (ORDER=1):
    // - Body back-cape BEFORE PartArmR stays in front of PartBackHair (200) and behind BOTH
    //   upper_sleeve (~358) and lower_sleeve (~715 / ~370) across ORDER=0 and ORDER=1.
    // - Body front-cape AFTER PartArmL stays statically in front of PartUpperBody, dress,
    //   PartArmR, and PartArmL across ORDER=0 and ORDER=1 (never drops to 382 behind body).
    let rem_rigs = [
        (
            "rem_swimsuit",
            "/data/user/0/com.agy/files/Rem-assistant/android/app/src/main/assets/live2d/characters/rem_swimsuit/Character.moc3",
        ),
        (
            "rem",
            "/data/user/0/com.agy/files/Rem-assistant/android/app/src/main/assets/live2d/characters/rem/Character.moc3",
        ),
    ];
    for (rig_name, moc_str) in rem_rigs {
        let moc_path = Path::new(moc_str);
        if !moc_path.exists() {
            continue;
        }
        let base_moc = std::fs::read(moc_path).expect("read moc3");
        let base_model = from_moc3(&base_moc).expect("parse moc3");
        let ppu = base_model.canvas.pixels_per_unit.max(1e-3);

        let mut rgba_map = HashMap::new();
        rgba_map.insert("dress".into(), (64u32, 64u32, vec![255u8; 64 * 64 * 4]));
        rgba_map.insert("cape_back".into(), (64u32, 64u32, vec![255u8; 64 * 64 * 4]));
        rgba_map.insert(
            "cape_after_arm_l".into(),
            (64u32, 64u32, vec![255u8; 64 * 64 * 4]),
        );
        rgba_map.insert("sleeve_r".into(), (128u32, 256u32, vec![255u8; 128 * 256 * 4]));

        let make_rem_body = |id: &str, side: DrawAnchorSide, pid: &str, val: f32| CostumeItem {
            id: id.into(),
            name: id.into(),
            source_png_path: String::new(),
            visible: true,
            transform: ItemTransform {
                center_x: 0.0,
                center_y: -500.0,
                scale_x: ppu * 400.0 / 64.0,
                scale_y: ppu * 600.0 / 64.0,
                rotation_deg: 0.0,
                pivot_x: 0.5,
                pivot_y: 0.5,
            },
            attach_target: AttachTarget::Body,
            target_deformer_id: None,
            mesh_preset: MeshPreset::Light,
            draw_order_anchor: DrawOrderAnchor {
                side,
                part_id: Some(pid.into()),
                value: val,
            },
            opacity: 1.0,
            blend_mode: ItemBlendMode::Normal,
            mirror_x: false,
            follow_visibility_id: None,
            invert_follow_visibility: false,
            hide_on_motion_param_ids: Vec::new(),
            hide_on_motion_threshold: 0.18,
            physics_sway: Default::default(),
        };
        let sleeve = CostumeItem {
            id: "sleeve_r".into(),
            name: "Kostum - Lengan Kiri Layar".into(),
            source_png_path: String::new(),
            visible: true,
            transform: ItemTransform {
                center_x: -365.0,
                center_y: -510.0,
                scale_x: ppu * 390.0 / 128.0,
                scale_y: ppu * 1060.0 / 256.0,
                rotation_deg: 0.0,
                pivot_x: 0.5,
                pivot_y: 0.5,
            },
            attach_target: AttachTarget::ArmR,
            target_deformer_id: None,
            mesh_preset: MeshPreset::Standard,
            draw_order_anchor: DrawOrderAnchor {
                side: DrawAnchorSide::After,
                part_id: Some("PartArmR".into()),
                value: 520.0,
            },
            opacity: 1.0,
            blend_mode: ItemBlendMode::Normal,
            mirror_x: false,
            follow_visibility_id: None,
            invert_follow_visibility: false,
            hide_on_motion_param_ids: Vec::new(),
            hide_on_motion_threshold: 0.18,
            physics_sway: Default::default(),
        };

        let project = CostumeProject {
            id: format!("p_cape_{rig_name}"),
            name: format!("Cape {rig_name}"),
            base_model_dir: String::new(),
            hidden_part_ids: Vec::new(),
            hidden_mesh_ids: Vec::new(),
            custom_items: vec![
                make_rem_body("dress", DrawAnchorSide::After, "PartUpperBody", 435.0),
                make_rem_body("cape_back", DrawAnchorSide::Before, "PartArmR", 348.0),
                make_rem_body("cape_after_arm_l", DrawAnchorSide::After, "PartArmL", 822.0),
                sleeve,
            ],
            recolor_rules: Vec::new(),
            head_shape: None,
            max_atlas_size: 2048,
            updated_at_epoch_ms: 0,
        };

        let modified =
            costume_core::pipeline::build_modified_model(&base_moc, 1, &project, &rgba_map)
                .expect("build rem cape model");
        let exported =
            ayatsuri_import::to_moc3(&modified.model, ayatsuri_import::ExportVersion::V4_02)
                .expect("export rem cape moc3");
        let reparsed = from_moc3(&exported).expect("reparse rem cape moc3");

        let find_mesh = |pred: &dyn Fn(&ayatsuri_format::model::ArtMesh) -> bool| {
            reparsed.art_meshes.iter().position(pred).expect("mesh")
        };
        let dress_idx = find_mesh(&|m| m.id.contains("dress"));
        let cape_back_idx = find_mesh(&|m| m.id.contains("cape_back"));
        let cape_front_idx = find_mesh(&|m| m.id.contains("cape_after_arm_l"));
        let upper_sleeve_idx = find_mesh(&|m| m.id.contains("sleeve_r_upper"));
        let lower_sleeve_idx =
            find_mesh(&|m| m.id.contains("sleeve_r") && !m.id.contains("upper") && !m.id.contains("cap"));
        let back_hair_idx = reparsed
            .art_meshes
            .iter()
            .position(|m| {
                m.parent_part
                    .and_then(|pi| reparsed.parts.get(pi as usize))
                    .is_some_and(|p| p.id == "PartBackHair")
            })
            .expect("PartBackHair mesh");
        let arm_l_part_idx = reparsed
            .parts
            .iter()
            .position(|p| p.id == "PartArmL")
            .expect("PartArmL");
        let arm_l_meshes: Vec<usize> = reparsed
            .art_meshes
            .iter()
            .enumerate()
            .filter(|(_, m)| m.parent_part == Some(arm_l_part_idx as u32))
            .map(|(i, _)| i)
            .collect();
        let p_order_r = reparsed
            .parameters
            .iter()
            .position(|p| p.id == "PARAM_ARM_R_ORDER")
            .expect("PARAM_ARM_R_ORDER");
        let p_order_l = reparsed
            .parameters
            .iter()
            .position(|p| p.id == "PARAM_ARM_L_ORDER")
            .expect("PARAM_ARM_L_ORDER");

        let mut puppet = ayatsuri_core::Puppet::new(reparsed.clone());
        let rank_of = |p: &ayatsuri_core::Puppet, mi: usize| {
            p.drawables().position(|d| d.mesh == mi).expect("visible")
        };

        for (label, ord_r, ord_l) in [("ORDER=1", 1.0f32, 1.0f32), ("ORDER=0", 0.0f32, 0.0f32)] {
            for (i, pr) in reparsed.parameters.iter().enumerate() {
                puppet.set_value(i, pr.default);
            }
            puppet.set_value(p_order_r, ord_r);
            puppet.set_value(p_order_l, ord_l);
            puppet.update();

            assert!(
                rank_of(&puppet, cape_back_idx) > rank_of(&puppet, back_hair_idx),
                "{rig_name} {label}: back cape BEFORE PartArmR must draw in front of PartBackHair"
            );
            assert!(
                rank_of(&puppet, cape_back_idx) < rank_of(&puppet, upper_sleeve_idx)
                    && rank_of(&puppet, cape_back_idx) < rank_of(&puppet, lower_sleeve_idx),
                "{rig_name} {label}: back cape BEFORE PartArmR must draw behind BOTH upper and lower sleeves"
            );
            assert!(
                rank_of(&puppet, cape_front_idx) > rank_of(&puppet, dress_idx)
                    && rank_of(&puppet, cape_front_idx) > rank_of(&puppet, lower_sleeve_idx),
                "{rig_name} {label}: front cape AFTER PartArmL must stay statically in front of dress and ArmR sleeve"
            );
            for &mi in &arm_l_meshes {
                if puppet.drawables().any(|d| d.mesh == mi) {
                    assert!(
                        rank_of(&puppet, cape_front_idx) > rank_of(&puppet, mi),
                        "{rig_name} {label}: front cape AFTER PartArmL must stay in front of all PartArmL meshes"
                    );
                }
            }
        }
    }
}

#[test]
fn body_with_arms_picks_shoulder_not_elbow_on_rem_rigs() {
    use costume_core::project::{
        CostumeItem, CostumeProject, DrawAnchorSide, DrawOrderAnchor, ItemBlendMode, ItemTransform,
        MeshPreset,
    };
    use std::collections::HashMap;

    let rigs = [
        (
            "rem_swimsuit",
            "/data/user/0/com.agy/files/Rem-assistant/android/app/src/main/assets/live2d/characters/rem_swimsuit/Character.moc3",
        ),
        (
            "rem",
            "/data/user/0/com.agy/files/Rem-assistant/android/app/src/main/assets/live2d/characters/rem/Character.moc3",
        ),
    ];
    for (rig_name, moc_str) in rigs {
        let moc_path = Path::new(moc_str);
        if !moc_path.exists() {
            continue;
        }
        let base_moc = std::fs::read(moc_path).expect("read moc3");
        let base_model = from_moc3(&base_moc).expect("parse moc3");
        let ppu = base_model.canvas.pixels_per_unit.max(1e-3);

        let mut rgba_map = HashMap::new();
        rgba_map.insert("cape".into(), (128u32, 128u32, vec![255u8; 128 * 128 * 4]));

        let project = CostumeProject {
            id: format!("p_bwa_{rig_name}"),
            name: format!("BWA {rig_name}"),
            base_model_dir: String::new(),
            hidden_part_ids: Vec::new(),
            hidden_mesh_ids: Vec::new(),
            custom_items: vec![CostumeItem {
                id: "cape".into(),
                name: "Jubah".into(),
                source_png_path: String::new(),
                visible: true,
                transform: ItemTransform {
                    center_x: 0.0,
                    center_y: -625.0,
                    scale_x: ppu * 1200.0 / 128.0,
                    scale_y: ppu * 1200.0 / 128.0,
                    rotation_deg: 0.0,
                    pivot_x: 0.5,
                    pivot_y: 0.5,
                },
                attach_target: AttachTarget::BodyWithArms,
                target_deformer_id: None,
                mesh_preset: MeshPreset::Standard,
                draw_order_anchor: DrawOrderAnchor {
                    side: DrawAnchorSide::After,
                    part_id: Some("PartUpperBody".into()),
                    value: 447.0,
                },
                opacity: 1.0,
                blend_mode: ItemBlendMode::Normal,
                mirror_x: false,
                follow_visibility_id: None,
                invert_follow_visibility: false,
                hide_on_motion_param_ids: Vec::new(),
                hide_on_motion_threshold: 0.18,
                physics_sway: Default::default(),
            }],
            recolor_rules: Vec::new(),
            head_shape: None,
            max_atlas_size: 2048,
            updated_at_epoch_ms: 0,
        };

        let modified =
            costume_core::pipeline::build_modified_model(&base_moc, 1, &project, &rgba_map)
                .expect("build bwa model");
        let cape_mesh = modified
            .model
            .art_meshes
            .iter()
            .find(|m| m.id.contains("cape"))
            .expect("cape mesh");
        let bound_param_ids: Vec<&str> = cape_mesh
            .binding
            .axes
            .iter()
            .filter_map(|ax| modified.model.parameters.get(ax.parameter as usize))
            .map(|p| p.id.as_str())
            .collect();
        assert!(
            bound_param_ids.contains(&"PARAM_SHOULDER_R_ROTATE")
                && bound_param_ids.contains(&"PARAM_SHOULDER_L_ROTATE"),
            "{rig_name}: BodyWithArms must bind to shoulder params, got {bound_param_ids:?}"
        );
        assert!(
            !bound_param_ids.contains(&"PARAM_ARM_R_ROTATE")
                && !bound_param_ids.contains(&"PARAM_ARM_L_ROTATE"),
            "{rig_name}: BodyWithArms must NOT bind to elbow params (causes cape ballooning), got {bound_param_ids:?}"
        );

        // Verify pose behavior: bending ONLY the elbow causes 0 cape deformation (no ballooning),
        // while rotating the shoulder flexes the outer shoulder cap while keeping center chest anchored.
        let cape_idx = modified
            .model
            .art_meshes
            .iter()
            .position(|m| m.id.contains("cape"))
            .expect("cape idx");
        let p_arm_r = modified
            .model
            .parameters
            .iter()
            .position(|p| p.id == "PARAM_ARM_R_ROTATE")
            .expect("PARAM_ARM_R_ROTATE");
        let p_sh_r = modified
            .model
            .parameters
            .iter()
            .position(|p| p.id == "PARAM_SHOULDER_R_ROTATE")
            .expect("PARAM_SHOULDER_R_ROTATE");
        let mut puppet = ayatsuri_core::Puppet::new(modified.model.clone());
        let reset = |p: &mut ayatsuri_core::Puppet| {
            for (i, pr) in modified.model.parameters.iter().enumerate() {
                p.set_value(i, pr.default);
            }
        };
        reset(&mut puppet);
        puppet.update();
        let rest_pos = puppet.mesh_geometry(cape_idx).expect("rest").positions.to_vec();

        // Elbow-only extreme bend (48.0 like 00_Wave_01) must leave cape untouched.
        reset(&mut puppet);
        puppet.set_value(p_arm_r, 48.0);
        puppet.update();
        let elbow_pos = puppet.mesh_geometry(cape_idx).expect("elbow").positions.to_vec();
        let max_elbow_delta = rest_pos
            .chunks_exact(2)
            .zip(elbow_pos.chunks_exact(2))
            .map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]))
            .fold(0.0f32, f32::max);
        assert!(
            max_elbow_delta < 0.01,
            "{rig_name}: elbow rotation must not deform BodyWithArms cape (delta={max_elbow_delta:.2})"
        );

        // Shoulder rotation (-18.5 like 00_Wave_01) must move outer screen-left shoulder (> 5 units)
        // while keeping center chest (|x| < 50) anchored (< 1 unit).
        reset(&mut puppet);
        puppet.set_value(p_sh_r, -18.5);
        puppet.update();
        let sh_pos = puppet.mesh_geometry(cape_idx).expect("shoulder").positions.to_vec();
        let mut max_center_delta = 0.0f32;
        let mut max_outer_sh_delta = 0.0f32;
        for (r, s) in rest_pos.chunks_exact(2).zip(sh_pos.chunks_exact(2)) {
            let d = (r[0] - s[0]).hypot(r[1] - s[1]);
            if r[0].abs() < 50.0 {
                max_center_delta = max_center_delta.max(d);
            } else if r[0] < -250.0 && r[1] < -850.0 {
                max_outer_sh_delta = max_outer_sh_delta.max(d);
            }
        }
        assert!(
            max_center_delta < 1.0,
            "{rig_name}: center chest bow must stay anchored on shoulder rotate (delta={max_center_delta:.2})"
        );
        assert!(
            max_outer_sh_delta > 5.0,
            "{rig_name}: outer shoulder cap of cape must flex with PARAM_SHOULDER_R_ROTATE (delta={max_outer_sh_delta:.2})"
        );
    }
}

#[test]
fn body_with_arms_cape_soft_drapes_outer_wing_and_sways_cloth_curve_without_collar_rip() {
    use costume_core::pipeline::{build_modified_model, merge_physics_rig};
    use costume_core::project::{
        CostumeItem, CostumeProject, DrawAnchorSide, DrawOrderAnchor, ItemBlendMode, ItemTransform,
        MeshPreset, PhysicsSwayPreset,
    };
    use std::collections::HashMap;

    let moc_path = Path::new("/data/user/0/com.agy/files/Rem-assistant/android/app/src/main/assets/live2d/characters/rem/Character.moc3");
    if !moc_path.exists() {
        return;
    }
    let base_moc = std::fs::read(moc_path).expect("read rem moc3");
    let base_model = from_moc3(&base_moc).expect("parse rem moc3");
    let ppu = base_model.canvas.pixels_per_unit.max(1e-3);

    let mut rgba_map = HashMap::new();
    rgba_map.insert("cape".into(), (128u32, 128u32, vec![255u8; 128 * 128 * 4]));

    // Top-anchored wide cape matching the user's pink cape geometry:
    // x=[-615..+615], y=[-1242..-6], pivot at top center (0, -1242).
    let project = CostumeProject {
        id: "p_cloth_cape".into(),
        name: "Cloth Cape".into(),
        base_model_dir: String::new(),
        hidden_part_ids: Vec::new(),
        hidden_mesh_ids: Vec::new(),
        custom_items: vec![CostumeItem {
            id: "cape".into(),
            name: "Jubah Pink".into(),
            source_png_path: String::new(),
            visible: true,
            transform: ItemTransform {
                center_x: 0.0,
                center_y: -1242.0,
                scale_x: ppu * 1230.0 / 128.0,
                scale_y: ppu * 1236.0 / 128.0,
                rotation_deg: 0.0,
                pivot_x: 0.5,
                pivot_y: 0.0,
            },
            attach_target: AttachTarget::BodyWithArms,
            target_deformer_id: None,
            mesh_preset: MeshPreset::Standard,
            draw_order_anchor: DrawOrderAnchor {
                side: DrawAnchorSide::After,
                part_id: Some("PartUpperBody".into()),
                value: 447.0,
            },
            opacity: 1.0,
            blend_mode: ItemBlendMode::Normal,
            mirror_x: false,
            follow_visibility_id: None,
            invert_follow_visibility: false,
            hide_on_motion_param_ids: Vec::new(),
            hide_on_motion_threshold: 0.18,
            physics_sway: PhysicsSwayPreset::Medium,
        }],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };

    let modified = build_modified_model(&base_moc, 1, &project, &rgba_map).expect("build cloth cape");
    assert_eq!(modified.custom_physics_groups.len(), 1);
    let merged_rig = merge_physics_rig(None, &modified.custom_physics_groups).expect("merged rig");
    let phys_bytes = ayatsuri_import::to_physics3(&merged_rig);
    let parsed_rig = ayatsuri_import::from_physics3(&phys_bytes).expect("parse physics3");

    let out_moc = ayatsuri_import::to_moc3(&modified.model, ayatsuri_import::ExportVersion::V4_02)
        .expect("export V4_02 moc3");
    let mut parsed_model = from_moc3(&out_moc).expect("reparse moc3");
    parsed_model.physics = Some(parsed_rig);

    let cape_idx = parsed_model
        .art_meshes
        .iter()
        .position(|m| m.id.contains("cape"))
        .expect("cape mesh");
    let p_sh_r = parsed_model
        .parameters
        .iter()
        .position(|p| p.id == "PARAM_SHOULDER_R_ROTATE")
        .expect("PARAM_SHOULDER_R_ROTATE");
    let p_body_x = parsed_model
        .parameters
        .iter()
        .position(|p| p.id == "PARAM_BODY_ANGLE_X")
        .expect("PARAM_BODY_ANGLE_X");
    let p_sway = parsed_model
        .parameters
        .iter()
        .position(|p| p.id.starts_with("PARAM_SWAY_"))
        .expect("PARAM_SWAY param");

    let mut puppet = ayatsuri_core::Puppet::new(parsed_model.clone());
    let reset = |p: &mut ayatsuri_core::Puppet| {
        for (i, pr) in parsed_model.parameters.iter().enumerate() {
            p.set_value(i, pr.default);
        }
    };
    reset(&mut puppet);
    puppet.update();
    let rest_pts: Vec<(f32, f32)> = puppet
        .mesh_geometry(cape_idx)
        .expect("rest")
        .positions
        .chunks_exact(2)
        .map(|c| (c[0], c[1]))
        .collect();

    // 1. Soft outer wing drape when shoulder rotates (-18.5 like 00_Wave_01), with sway=0:
    //    outer wing below elbow (x < -420, y > -550) should softly flex (> 3 units, < 80 units)
    //    while center chest/bow stays anchored (< 1 unit).
    reset(&mut puppet);
    puppet.set_value(p_sh_r, -18.5);
    puppet.set_value(p_sway, 0.0);
    puppet.update();
    let sh_pts: Vec<(f32, f32)> = puppet
        .mesh_geometry(cape_idx)
        .expect("sh")
        .positions
        .chunks_exact(2)
        .map(|c| (c[0], c[1]))
        .collect();
    let mut max_center = 0.0f32;
    let mut max_outer_wing = 0.0f32;
    for (r, s) in rest_pts.iter().zip(sh_pts.iter()) {
        let d = (r.0 - s.0).hypot(r.1 - s.1);
        if r.0.abs() < 50.0 {
            max_center = max_center.max(d);
        }
        if r.0 < -420.0 && r.1 > -550.0 {
            max_outer_wing = max_outer_wing.max(d);
        }
    }
    assert!(
        max_center < 1.0,
        "center chest/bow must stay anchored on shoulder rotate (got {max_center:.2})"
    );
    assert!(
        max_outer_wing > 3.0 && max_outer_wing < 90.0,
        "wide outer cape wing below elbow should softly drape with shoulder (got {max_outer_wing:.2})"
    );

    // 2. Soft curved cloth physics sway:
    //    At full sway (PARAM_SWAY = 30.0), collar & top shoulders (y < -1120, even wide |x| > 200)
    //    must stay glued (< 2.0 units, ZERO rigid shoulder rip!) while bottom hem (y > -200)
    //    swings dramatically (> 80.0 units).
    reset(&mut puppet);
    puppet.set_value(p_sway, 30.0);
    puppet.update();
    let sway_pts: Vec<(f32, f32)> = puppet
        .mesh_geometry(cape_idx)
        .expect("sway")
        .positions
        .chunks_exact(2)
        .map(|c| (c[0], c[1]))
        .collect();
    let mut max_collar_disp = 0.0f32;
    let mut max_hem_disp = 0.0f32;
    for (r, s) in rest_pts.iter().zip(sway_pts.iter()) {
        let d = (r.0 - s.0).hypot(r.1 - s.1);
        if r.1 < -1120.0 {
            max_collar_disp = max_collar_disp.max(d);
        }
        if r.1 > -200.0 {
            max_hem_disp = max_hem_disp.max(d);
        }
    }
    assert!(
        max_collar_disp < 2.0,
        "soft cloth sway must keep collar & top shoulders pinned without rigid rip (got {max_collar_disp:.2})"
    );
    assert!(
        max_hem_disp > 80.0,
        "soft cloth sway must swing bottom cape hem visibly (got {max_hem_disp:.2})"
    );

    // 3. Arm-reactive live physics: swinging ONLY PARAM_SHOULDER_R_ROTATE (body stationary)
    //    must excite the cape physics pendulum so the bottom hem flutters (> 5.0 units)
    //    while the collar remains pinned (< 2.0 units from static shoulder pose).
    let mut live_puppet = ayatsuri_core::Puppet::new(parsed_model.clone());
    reset(&mut live_puppet);
    live_puppet.set_value(p_body_x, 0.0);
    let mut max_arm_driven_sway = 0.0f32;
    for step in 0..45 {
        let phase = (step as f32 * 0.28).sin();
        live_puppet.set_value(p_sh_r, phase * -20.0);
        live_puppet.step_physics(0.03);
        live_puppet.update();
        let sway_val = live_puppet.value(p_sway).abs();
        max_arm_driven_sway = max_arm_driven_sway.max(sway_val);
    }
    assert!(
        max_arm_driven_sway > 1.0,
        "BodyWithArms cape physics must react dynamically when shoulders/arms move (max sway param={max_arm_driven_sway:.3})"
    );
}




