use std::collections::HashMap;
use std::path::Path;

use costume_core::project::CostumeProject;
use costume_core::psd::{extract_psd_layers_to_png, list_psd_layers};
use costume_core::session::PreviewSession;

/// Minimal valid 8-bit raw RGBA PSD builder with 2 pixel layers ("Hoodie", "Glasses").
fn build_two_layer_test_psd() -> Vec<u8> {
    fn encode_layer(
        name: &str,
        top: i32,
        left: i32,
        bottom: i32,
        right: i32,
        rgba: &[u8],
    ) -> (Vec<u8>, Vec<u8>) {
        let mut planes = Vec::new();
        let mut plane_meta = Vec::new();
        for (id, ch) in [(-1i16, 3usize), (0, 0), (1, 1), (2, 2)] {
            let mut p = vec![0u8, 0u8]; // raw compression = 0
            p.extend(rgba.chunks_exact(4).map(|px| px[ch]));
            plane_meta.push((id, p.len() as u32));
            planes.extend_from_slice(&p);
        }

        let mut rec = Vec::new();
        for v in [top, left, bottom, right] {
            rec.extend_from_slice(&v.to_be_bytes());
        }
        rec.extend_from_slice(&(plane_meta.len() as u16).to_be_bytes());
        for (id, len) in plane_meta {
            rec.extend_from_slice(&id.to_be_bytes());
            rec.extend_from_slice(&len.to_be_bytes());
        }
        rec.extend_from_slice(b"8BIMnorm");
        rec.push(255); // opacity
        rec.push(0); // clipping
        rec.push(0); // visible flags
        rec.push(0); // filler

        let mut extra = Vec::new();
        extra.extend_from_slice(&0u32.to_be_bytes()); // mask
        extra.extend_from_slice(&0u32.to_be_bytes()); // blending ranges
        let nb = name.as_bytes();
        extra.push(nb.len() as u8);
        extra.extend_from_slice(nb);
        while (extra.len() - 8) % 4 != 0 {
            extra.push(0);
        }
        rec.extend_from_slice(&(extra.len() as u32).to_be_bytes());
        rec.extend_from_slice(&extra);
        (rec, planes)
    }

    let (w, h) = (32u32, 32u32);
    let hoodie_px = [40u8, 120, 240, 255].repeat(8 * 8);
    let glasses_px = [250u8, 220, 50, 255].repeat(4 * 4);
    let l1 = encode_layer("Hoodie", 8, 8, 16, 16, &hoodie_px);
    let l2 = encode_layer("Glasses", 2, 10, 6, 14, &glasses_px);

    let mut info = 2i16.to_be_bytes().to_vec();
    info.extend_from_slice(&l1.0);
    info.extend_from_slice(&l2.0);
    info.extend_from_slice(&l1.1);
    info.extend_from_slice(&l2.1);
    if info.len() % 2 == 1 {
        info.push(0);
    }

    let mut lmi = (info.len() as u32).to_be_bytes().to_vec();
    lmi.extend_from_slice(&info);

    let mut out = b"8BPS".to_vec();
    out.extend_from_slice(&[0, 1]); // version 1
    out.extend_from_slice(&[0; 6]);
    out.extend_from_slice(&[0, 3]); // channels
    out.extend_from_slice(&h.to_be_bytes());
    out.extend_from_slice(&w.to_be_bytes());
    out.extend_from_slice(&8u16.to_be_bytes()); // depth
    out.extend_from_slice(&3u16.to_be_bytes()); // RGB mode
    out.extend_from_slice(&0u32.to_be_bytes()); // color mode
    out.extend_from_slice(&0u32.to_be_bytes()); // image resources
    out.extend_from_slice(&(lmi.len() as u32).to_be_bytes());
    out.extend_from_slice(&lmi);
    out.extend_from_slice(&[0, 0]); // merged image compression raw
    out.extend(std::iter::repeat_n(0u8, (w * h * 3) as usize));
    out
}

#[test]
fn psd_lists_and_extracts_selected_layers_to_png() {
    let psd = build_two_layer_test_psd();
    let layers = list_psd_layers(&psd).expect("list psd layers");
    assert_eq!(layers.len(), 2);
    assert_eq!(layers[0].name, "Hoodie");
    assert_eq!(layers[1].name, "Glasses");

    let tmp = tempfile::tempdir().expect("tempdir");
    let extracted =
        extract_psd_layers_to_png(&psd, &[1], tmp.path(), 2048, 3000.0, 4500.0).expect("extract");
    assert_eq!(extracted.len(), 1);
    assert_eq!(extracted[0].name, "Glasses");
    assert_eq!(extracted[0].width, 4);
    assert_eq!(extracted[0].height, 4);
    assert!(Path::new(&extracted[0].png_path).is_file());
    // Glasses is near the top (y=2..6 of 32), so suggested_center_y should be negative (-Y up)
    assert!(extracted[0].suggested_center_y < -1000.0);
}

#[test]
fn preview_session_evaluates_and_hides_parts() {
    let base_dir = Path::new("/data/user/0/com.agy/files/Rem-assistant/android/app/src/main/assets/live2d/characters/rem_swimsuit");
    if !base_dir.exists() {
        return;
    }
    let mut session = PreviewSession::open(base_dir).expect("open preview session");
    let full_frame = session.evaluate_frame(&HashMap::new(), 0.0);
    assert!(!full_frame.drawables.is_empty());
    assert!(!full_frame.mask_geometries.is_empty());

    let project = CostumeProject {
        id: "preview_hide".into(),
        name: "Hide Test".into(),
        base_model_dir: base_dir.to_string_lossy().to_string(),
        hidden_part_ids: vec!["PartUpperBody".into()],
        hidden_mesh_ids: vec![],
        custom_items: vec![],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };
    session.apply_project(&project).expect("apply project");
    let hidden_frame = session.evaluate_frame(&HashMap::new(), 0.016);
    assert!(hidden_frame.drawables.len() < full_frame.drawables.len());

    let mut params = HashMap::new();
    params.insert("PARAM_ANGLE_X".to_string(), 25.0);
    let turned_frame = session.evaluate_frame(&params, 0.016);
    assert_eq!(turned_frame.drawables.len(), hidden_frame.drawables.len());
    assert_ne!(
        turned_frame.drawables[0].positions_xy,
        hidden_frame.drawables[0].positions_xy
    );
}

#[test]
fn preview_session_loads_and_preserves_physics_across_project_updates() {
    use ayatsuri_format::model::{
        ArtMesh, Binding, Blend, Canvas, Model, Parameter, Part,
    };

    let mut model = Model::new();
    model.canvas = Canvas {
        pixels_per_unit: 1.0,
        origin_x: 256.0,
        origin_y: 256.0,
        width: 512.0,
        height: 512.0,
    };
    model.parameters.push(Parameter {
        id: "PARAM_ANGLE_X".into(),
        min: -30.0,
        max: 30.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });
    model.parameters.push(Parameter {
        id: "PARAM_HAIR_FRONT".into(),
        min: -1.0,
        max: 1.0,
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
    model.art_meshes.push(ArtMesh {
        id: "ArtMeshHair".into(),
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
        draw_orders: vec![500.0],
        positions: vec![0.0, 0.0, 50.0, 0.0, 25.0, 50.0],
        blend_shapes: Vec::new(),
        multiply: Vec::new(),
        screen: Vec::new(),
        skin: None,
    });

    let moc_bytes =
        ayatsuri_import::to_moc3(&model, ayatsuri_import::ExportVersion::V4_02).expect("moc3");

    let tmp = tempfile::tempdir().expect("tempdir");
    let tex_dir = tmp.path().join("textures");
    std::fs::create_dir_all(&tex_dir).expect("mkdir textures");
    let img = image::RgbaImage::from_pixel(4, 4, image::Rgba([255, 255, 255, 255]));
    img.save(tex_dir.join("texture_00.png")).expect("save png");

    std::fs::write(tmp.path().join("Character.moc3"), &moc_bytes).expect("write moc3");
    std::fs::write(
        tmp.path().join("Character.model3.json"),
        r#"{
          "Version": 3,
          "FileReferences": {
            "Moc": "Character.moc3",
            "Textures": ["textures/texture_00.png"],
            "Physics": "Character.physics3.json"
          }
        }"#,
    )
    .expect("write model3");
    std::fs::write(
        tmp.path().join("Character.physics3.json"),
        r#"{
          "Version": 3,
          "Meta": {
            "Fps": 30,
            "EffectiveForces": {
              "Gravity": {"X": 0, "Y": -1},
              "Wind": {"X": 0, "Y": 0}
            },
            "PhysicsDictionary": [
              {"Id": "PhysicsSetting1", "Name": "HairFront"}
            ]
          },
          "PhysicsSettings": [
            {
              "Id": "PhysicsSetting1",
              "Input": [
                {"Source": {"Target": "Parameter", "Id": "PARAM_ANGLE_X"}, "Weight": 100, "Type": "X", "Reflect": false}
              ],
              "Output": [
                {"Destination": {"Target": "Parameter", "Id": "PARAM_HAIR_FRONT"}, "VertexIndex": 1, "Scale": 1.0, "Weight": 100, "Type": "Angle", "Reflect": false}
              ],
              "Vertices": [
                {"Position": {"X": 0, "Y": 0}, "Mobility": 1, "Delay": 1, "Acceleration": 1, "Radius": 0},
                {"Position": {"X": 0, "Y": 10}, "Mobility": 0.9, "Delay": 0.8, "Acceleration": 1.2, "Radius": 10}
              ],
              "Normalization": {
                "Position": {"Minimum": -10, "Default": 0, "Maximum": 10},
                "Angle": {"Minimum": -10, "Default": 0, "Maximum": 10}
              }
            }
          ]
        }"#,
    )
    .expect("write physics3");

    let mut session = PreviewSession::open(tmp.path()).expect("open session with physics");
    assert!(session.has_physics(), "PreviewSession must load Character.physics3.json");

    let project = CostumeProject {
        id: "phys_test".into(),
        name: "Physics Test".into(),
        base_model_dir: tmp.path().to_string_lossy().to_string(),
        hidden_part_ids: vec![],
        hidden_mesh_ids: vec![],
        custom_items: vec![],
        recolor_rules: Vec::new(),
        head_shape: None,
        max_atlas_size: 2048,
        updated_at_epoch_ms: 0,
    };
    session.apply_project(&project).expect("apply project");
    assert!(
        session.has_physics(),
        "PreviewSession must preserve physics rig after apply_project"
    );

    let mut params = HashMap::new();
    params.insert("PARAM_ANGLE_X".to_string(), 25.0);
    let frame = session.evaluate_frame(&params, 0.016);
    assert_eq!(frame.drawables.len(), 1);
}

