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
