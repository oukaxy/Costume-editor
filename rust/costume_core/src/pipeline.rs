use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use ayatsuri_core::automesh;
use ayatsuri_core::edit::{self, Child};
use ayatsuri_format::model::{
    AlphaBlend, ArtMesh, Binding, Blend, ColorBlend, Model, Part, flags,
};
use ayatsuri_import::{ExportVersion, from_moc3, to_moc3};
use serde::Serialize;
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

use crate::CoreError;
use crate::atlas::{AtlasInput, decode_and_normalize_image, pack_atlas};
use crate::inspect::resolve_anchor_with_custom;
use crate::project::{
    CostumeItem, CostumeProject, DrawAnchorSide, ItemBlendMode, MeshPreset,
};

#[derive(Debug, Clone)]
pub struct ModifiedBundle {
    pub model: Model,
    pub base_texture_count: usize,
    pub atlas_pages_png: Vec<Vec<u8>>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportReport {
    pub moc3_bytes: usize,
    pub texture_pages: Vec<String>,
    pub copied_motions: usize,
    pub custom_mesh_count: usize,
    pub warnings: Vec<String>,
}

fn automesh_params(preset: MeshPreset, w: u32, h: u32) -> automesh::Params {
    let (mut outline, mut inner) = match preset {
        MeshPreset::Light => (80.0f32, 80.0f32),
        MeshPreset::Standard => (50.0f32, 50.0f32),
        MeshPreset::Dense => (30.0f32, 30.0f32),
    };
    let min_side = w.min(h) as f32;
    if min_side < outline * 2.2 {
        let cap = (min_side * 0.4).max(8.0);
        outline = outline.min(cap);
        inner = inner.min(cap);
    }
    let margin = (min_side * 0.08).clamp(3.0, 14.0);
    automesh::Params {
        outline_spacing: outline,
        inner_spacing: inner,
        margin,
        inner_margin: margin,
        min_margin: (margin * 0.35).max(2.0),
        min_points: 10,
        threshold: 0,
        style: automesh::Style::Lattice,
    }
}

fn hide_parts_and_meshes(
    model: &mut Model,
    hidden_part_ids: &[String],
    hidden_mesh_ids: &[String],
) {
    let mut hidden_parts: HashSet<u32> = HashSet::new();
    let requested_parts: HashSet<&str> = hidden_part_ids.iter().map(String::as_str).collect();
    for (pi, part) in model.parts.iter().enumerate() {
        if requested_parts.contains(part.id.as_str()) {
            hidden_parts.insert(pi as u32);
        }
    }
    // Propagate part hiding down the part tree.
    let mut changed = true;
    while changed {
        changed = false;
        for (pi, part) in model.parts.iter().enumerate() {
            if let Some(parent) = part.parent_part
                && hidden_parts.contains(&parent)
                && hidden_parts.insert(pi as u32)
            {
                changed = true;
            }
        }
    }

    let requested_meshes: HashSet<&str> = hidden_mesh_ids.iter().map(String::as_str).collect();
    for mesh in &mut model.art_meshes {
        let in_hidden_part = mesh.parent_part.is_some_and(|p| hidden_parts.contains(&p));
        if in_hidden_part || requested_meshes.contains(mesh.id.as_str()) {
            mesh.visible = false;
            mesh.enabled = false;
            mesh.indices.clear();
            for op in &mut mesh.opacities {
                *op = 0.0;
            }
        }
    }
}

fn ensure_custom_part(model: &mut Model) -> u32 {
    if let Some(idx) = model.parts.iter().position(|p| p.id == "PartCustomCostume") {
        return idx as u32;
    }
    let idx = model.parts.len() as u32;
    model.parts.push(Part {
        id: "PartCustomCostume".to_string(),
        parent_part: None,
        visible: true,
        enabled: true,
        binding: Binding::default(),
        draw_orders: vec![500.0],
        offscreen: None,
        blend_shapes: Vec::new(),
    });
    idx
}

fn resolve_draw_order_and_beside(
    model: &Model,
    item: &CostumeItem,
    fallback_order: f32,
) -> (f32, Option<String>) {
    let anchor = &item.draw_order_anchor;
    if anchor.side == DrawAnchorSide::Exact {
        return (anchor.value.clamp(0.0, 1000.0), None);
    }
    let Some(part_id) = anchor.part_id.as_deref() else {
        return (anchor.value.clamp(0.0, 1000.0), None);
    };
    let Some(part_idx) = model.parts.iter().position(|p| p.id == part_id) else {
        return (fallback_order.clamp(0.0, 1000.0), None);
    };
    let part_u32 = part_idx as u32;

    let mut min_order = f32::MAX;
    let mut max_order = f32::MIN;
    let mut first_mesh_id: Option<String> = None;
    let mut last_mesh_id: Option<String> = None;

    for m in &model.art_meshes {
        if m.parent_part == Some(part_u32) {
            for &o in &m.draw_orders {
                if o < min_order {
                    min_order = o;
                    first_mesh_id = Some(m.id.clone());
                }
                if o > max_order {
                    max_order = o;
                    last_mesh_id = Some(m.id.clone());
                }
            }
        }
    }

    if min_order > max_order {
        return (fallback_order.clamp(0.0, 1000.0), None);
    }

    match anchor.side {
        DrawAnchorSide::Before => ((min_order - 2.0).clamp(0.0, 1000.0), first_mesh_id),
        DrawAnchorSide::After => ((max_order + 2.0).clamp(0.0, 1000.0), last_mesh_id),
        DrawAnchorSide::Exact => (anchor.value.clamp(0.0, 1000.0), None),
    }
}

fn sanitize_mesh_id(model: &Model, item_id: &str) -> String {
    let mut base: String = item_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    if base.is_empty() {
        base = "CustomItem".to_string();
    }
    let candidate = format!("ArtMesh_{base}");
    if !model.art_meshes.iter().any(|m| m.id == candidate) {
        return candidate;
    }
    edit::free_mesh_id(model)
}

pub fn build_modified_model(
    base_moc3: &[u8],
    base_texture_count: usize,
    project: &CostumeProject,
    item_rgba: &HashMap<String, (u32, u32, Vec<u8>)>,
) -> Result<ModifiedBundle, CoreError> {
    let mut model = from_moc3(base_moc3)?;
    hide_parts_and_meshes(&mut model, &project.hidden_part_ids, &project.hidden_mesh_ids);

    let inferred_base_tex = model
        .art_meshes
        .iter()
        .map(|m| m.texture as usize + 1)
        .max()
        .unwrap_or(1)
        .max(base_texture_count);

    let active_items: Vec<&CostumeItem> =
        project.custom_items.iter().filter(|it| it.visible).collect();

    if active_items.is_empty() {
        let warnings = ayatsuri_import::export_warnings(&model, ExportVersion::V4_02);
        return Ok(ModifiedBundle {
            model,
            base_texture_count: inferred_base_tex,
            atlas_pages_png: Vec::new(),
            warnings,
        });
    }

    let mut atlas_inputs: Vec<AtlasInput<'_>> = Vec::with_capacity(active_items.len());
    for item in &active_items {
        let (w, h, rgba) = item_rgba.get(&item.id).ok_or_else(|| {
            CoreError::InvalidState(format!("Missing RGBA buffer for item '{}'", item.id))
        })?;
        let has_alpha = rgba.chunks_exact(4).any(|px| px.get(3).copied().unwrap_or(0) > 0);
        if !has_alpha {
            return Err(CoreError::EmptyAlpha(item.name.clone()));
        }
        atlas_inputs.push(AtlasInput {
            id: &item.id,
            rgba,
            width: *w,
            height: *h,
        });
    }

    const CUSTOM_ATLAS_PADDING: u32 = 8;
    let max_atlas = project.max_atlas_size.clamp(512, 4096);
    let packed = pack_atlas(&atlas_inputs, max_atlas, CUSTOM_ATLAS_PADDING)?;
    let custom_part_idx = ensure_custom_part(&mut model);
    let ppu = if model.canvas.pixels_per_unit > 0.0 {
        model.canvas.pixels_per_unit
    } else {
        1.0
    };

    for (order_idx, (item, placement)) in
        active_items.iter().zip(packed.placements.iter()).enumerate()
    {
        let (w, h, rgba) = item_rgba
            .get(&item.id)
            .ok_or_else(|| CoreError::InvalidState("Missing RGBA during meshing".into()))?;
        let alpha: Vec<u8> =
            rgba.chunks_exact(4).map(|px| px.get(3).copied().unwrap_or(0)).collect();
        let params = automesh_params(item.mesh_preset, *w, *h);
        let generated = automesh::generate(&alpha, *w as usize, *h as usize, &params);

        let (points, indices_flat): (Vec<(f32, f32)>, Vec<u16>) =
            if generated.triangles.is_empty() || generated.points.len() >= u16::MAX as usize {
                (
                    vec![
                        (0.0, 0.0),
                        (*w as f32, 0.0),
                        (*w as f32, *h as f32),
                        (0.0, *h as f32),
                    ],
                    vec![0, 1, 2, 0, 2, 3],
                )
            } else {
                (
                    generated.points,
                    generated.triangles.into_iter().flat_map(|t| t.into_iter()).collect(),
                )
            };

        let mut positions = Vec::with_capacity(points.len() * 2);
        let mut uvs = Vec::with_capacity(points.len() * 2);

        let rad = item.transform.rotation_deg.to_radians();
        let (sin_r, cos_r) = rad.sin_cos();
        let half_w = *w as f32 * 0.5;
        let half_h = *h as f32 * 0.5;

        for (px, py) in points {
            let mut lx = (px - half_w) * item.transform.scale_x / ppu;
            if item.mirror_x {
                lx = -lx;
            }
            let ly = (py - half_h) * item.transform.scale_y / ppu;
            let mx = item.transform.center_x + lx * cos_r - ly * sin_r;
            let my = item.transform.center_y + lx * sin_r + ly * cos_r;
            positions.push(mx);
            positions.push(my);

            // Clamp within padded slot to stay safely inside transparent margin without neighbor bleed.
            let cpx = px.clamp(-2.0, *w as f32 + 2.0);
            let cpy = py.clamp(-2.0, *h as f32 + 2.0);
            let u = ((placement.x as f32 + cpx) / placement.page_width as f32).clamp(0.0, 1.0);
            let v = ((placement.y as f32 + cpy) / placement.page_height as f32).clamp(0.0, 1.0);
            uvs.push(u);
            uvs.push(v);
        }

        let (blend, legacy_flag) = match item.blend_mode {
            ItemBlendMode::Normal => (Blend::NORMAL, 0u8),
            ItemBlendMode::Add => (
                Blend {
                    color: ColorBlend::AddCompatible,
                    alpha: AlphaBlend::Over,
                },
                flags::BLEND_ADDITIVE,
            ),
            ItemBlendMode::Multiply => (
                Blend {
                    color: ColorBlend::MultiplyCompatible,
                    alpha: AlphaBlend::Over,
                },
                flags::BLEND_MULTIPLICATIVE,
            ),
        };

        let (draw_order, beside) =
            resolve_draw_order_and_beside(&model, item, 510.0 + order_idx as f32);

        let target_deformer = resolve_anchor_with_custom(
            &model,
            &item.attach_target,
            item.target_deformer_id.as_deref(),
        );

        let art_mesh = ArtMesh {
            id: sanitize_mesh_id(&model, &item.id),
            parent_part: Some(custom_part_idx),
            parent_deformer: None,
            visible: true,
            enabled: true,
            texture: (inferred_base_tex + placement.page_index) as u32,
            flags: legacy_flag | flags::DOUBLE_SIDED,
            blend,
            vertex_count: (positions.len() / 2) as u32,
            uvs,
            indices: indices_flat,
            masks: Vec::new(),
            clip_group: None,
            clip_inherit: false,
            binding: Binding::default(),
            opacities: vec![item.opacity.clamp(0.0, 1.0)],
            draw_orders: vec![draw_order],
            positions,
            blend_shapes: Vec::new(),
            multiply: Vec::new(),
            screen: Vec::new(),
            skin: None,
        };

        let new_mesh_idx = edit::insert_art_mesh(&mut model, art_mesh, None, beside.as_deref());
        let rounded = draw_order.round() as i32;
        for g in &mut model.draw_groups {
            g.min_order = g.min_order.min(rounded);
            g.max_order = g.max_order.max(rounded);
        }

        if let Some(def_idx) = target_deformer {
            edit::set_parent(&mut model, Child::Mesh(new_mesh_idx), Some(def_idx));
        }
    }

    let warnings = ayatsuri_import::export_warnings(&model, ExportVersion::V4_02);
    Ok(ModifiedBundle {
        model,
        base_texture_count: inferred_base_tex,
        atlas_pages_png: packed.pages_png,
        warnings,
    })
}

pub fn load_project_items_rgba(
    project: &CostumeProject,
) -> Result<HashMap<String, (u32, u32, Vec<u8>)>, CoreError> {
    let mut map = HashMap::new();
    let max_atlas = project.max_atlas_size.clamp(512, 4096);
    // Reserve 8px padding on each side so normalized items always fit on a page of size `max_atlas`.
    let max_item_side = max_atlas.saturating_sub(16).max(64);
    for item in &project.custom_items {
        if !item.visible {
            continue;
        }
        let bytes = fs::read(&item.source_png_path)?;
        let (w, h, rgba) = decode_and_normalize_image(&bytes, max_item_side)?;
        map.insert(item.id.clone(), (w, h, rgba));
    }
    Ok(map)
}

pub fn find_model3_json(base_dir: &Path) -> Result<PathBuf, CoreError> {
    let candidate = base_dir.join("Character.model3.json");
    if candidate.is_file() {
        return Ok(candidate);
    }
    for entry in fs::read_dir(base_dir)? {
        let entry = entry?;
        let p = entry.path();
        if p.is_file()
            && p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.ends_with(".model3.json"))
        {
            return Ok(p);
        }
    }
    Err(CoreError::InvalidState(format!(
        "No *.model3.json found in {}",
        base_dir.display()
    )))
}

fn find_file_in_dir_ci(dir: &Path, target_name: &str, depth: usize) -> Option<PathBuf> {
    if depth == 0 {
        return None;
    }
    let entries = fs::read_dir(dir).ok()?;
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            if let Some(name) = path.file_name().and_then(|n| n.to_str())
                && name.eq_ignore_ascii_case(target_name)
            {
                return Some(path);
            }
        } else if path.is_dir() {
            subdirs.push(path);
        }
    }
    for sub in subdirs {
        if let Some(found) = find_file_in_dir_ci(&sub, target_name, depth - 1) {
            return Some(found);
        }
    }
    None
}

pub fn resolve_safe_rel_path(base_dir: &Path, rel: &str) -> Result<PathBuf, CoreError> {
    let norm = rel.replace('\\', "/");
    let joined = base_dir.join(&norm);
    if joined.is_file() {
        return Ok(joined);
    }
    // Fallback for flattened or re-zipped models where e.g. `textures/texture_00.png` sits in root.
    if !norm.contains("..")
        && let Some(fname) = Path::new(&norm).file_name().and_then(|n| n.to_str())
        && let Some(found) = find_file_in_dir_ci(base_dir, fname, 4)
    {
        return Ok(found);
    }
    Err(CoreError::InvalidState(format!(
        "Referenced file '{}' not found from {}",
        rel,
        base_dir.display()
    )))
}

pub fn export_costume_zip(
    base_dir: &Path,
    project: &CostumeProject,
    out_zip_path: &Path,
) -> Result<ExportReport, CoreError> {
    let model3_path = find_model3_json(base_dir)?;
    let model3_raw = fs::read_to_string(&model3_path)?;
    let mut model3_json: serde_json::Value = serde_json::from_str(&model3_raw)?;

    let moc_rel = model3_json
        .get("FileReferences")
        .and_then(|fr| fr.get("Moc"))
        .and_then(|v| v.as_str())
        .unwrap_or("Character.moc3")
        .to_string();
    let moc_path = resolve_safe_rel_path(base_dir, &moc_rel)?;
    let base_moc_bytes = fs::read(&moc_path)?;

    let base_tex_rels: Vec<String> = model3_json
        .get("FileReferences")
        .and_then(|fr| fr.get("Textures"))
        .and_then(|arr| arr.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default();

    let item_rgba = load_project_items_rgba(project)?;
    let modified =
        build_modified_model(&base_moc_bytes, base_tex_rels.len().max(1), project, &item_rgba)?;
    let exported_moc3 = to_moc3(&modified.model, ExportVersion::V4_02)?;

    if let Some(parent) = out_zip_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }

    let file = fs::File::create(out_zip_path)?;
    let mut zip = zip::ZipWriter::new(file);
    let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let stored_opts = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);

    // 1. Write Character.moc3 (uncompressed for fast mmap/load)
    zip.start_file("Character.moc3", stored_opts)?;
    zip.write_all(&exported_moc3)?;
    if let Some(fr) = model3_json.get_mut("FileReferences").and_then(|v| v.as_object_mut()) {
        fr.insert("Moc".to_string(), serde_json::Value::String("Character.moc3".to_string()));
    }

    // 2. Copy base physics3.json if present
    let physics_rel = model3_json
        .get("FileReferences")
        .and_then(|fr| fr.get("Physics"))
        .and_then(|v| v.as_str())
        .map(ToString::to_string);
    if let Some(phys_rel) = physics_rel
        && let Ok(phys_path) = resolve_safe_rel_path(base_dir, &phys_rel)
    {
        let phys_bytes = fs::read(phys_path)?;
        zip.start_file("Character.physics3.json", opts)?;
        zip.write_all(&phys_bytes)?;
        if let Some(fr) = model3_json.get_mut("FileReferences").and_then(|v| v.as_object_mut()) {
            fr.insert(
                "Physics".to_string(),
                serde_json::Value::String("Character.physics3.json".to_string()),
            );
        }
    }

    // 3. Copy original textures verbatim + write new atlas pages
    let mut out_textures: Vec<String> = Vec::new();
    for (idx, tex_rel) in base_tex_rels.iter().enumerate() {
        let src_tex = resolve_safe_rel_path(base_dir, tex_rel)?;
        let tex_bytes = fs::read(&src_tex)?;
        let file_name = Path::new(tex_rel)
            .file_name()
            .and_then(|n| n.to_str())
            .map(ToString::to_string)
            .unwrap_or_else(|| format!("texture_{idx:02}.png"));
        let zip_rel = format!("textures/{file_name}");
        zip.start_file(&zip_rel, stored_opts)?;
        zip.write_all(&tex_bytes)?;
        out_textures.push(zip_rel);
    }

    for (page_idx, png_bytes) in modified.atlas_pages_png.iter().enumerate() {
        let slot = modified.base_texture_count + page_idx;
        let zip_rel = format!("textures/texture_{slot:02}.png");
        zip.start_file(&zip_rel, stored_opts)?;
        zip.write_all(png_bytes)?;
        out_textures.push(zip_rel);
    }

    if let Some(fr) = model3_json.get_mut("FileReferences").and_then(|v| v.as_object_mut()) {
        fr.insert(
            "Textures".to_string(),
            serde_json::Value::Array(
                out_textures.iter().cloned().map(serde_json::Value::String).collect(),
            ),
        );
    }

    // 4. Copy referenced motions into motions/ and rewrite paths to make ZIP self-contained
    let mut written_motions: HashSet<String> = HashSet::new();
    let mut copied_motions = 0usize;
    if let Some(motions_obj) = model3_json
        .get_mut("FileReferences")
        .and_then(|fr| fr.get_mut("Motions"))
        .and_then(|m| m.as_object_mut())
    {
        for (_group, list_val) in motions_obj.iter_mut() {
            let Some(entries) = list_val.as_array_mut() else {
                continue;
            };
            for entry in entries.iter_mut() {
                let Some(file_str) =
                    entry.get("File").and_then(|v| v.as_str()).map(ToString::to_string)
                else {
                    continue;
                };
                if let Ok(src_motion) = resolve_safe_rel_path(base_dir, &file_str) {
                    let fname = src_motion
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("motion.motion3.json")
                        .to_string();
                    let dest_rel = format!("motions/{fname}");
                    if written_motions.insert(dest_rel.clone()) {
                        let mbytes = fs::read(&src_motion)?;
                        zip.start_file(&dest_rel, opts)?;
                        zip.write_all(&mbytes)?;
                        copied_motions += 1;
                    }
                    if let Some(obj) = entry.as_object_mut() {
                        obj.insert("File".to_string(), serde_json::Value::String(dest_rel));
                    }
                }
            }
        }
    }

    // 5. Write updated Character.model3.json
    let updated_model3 = serde_json::to_string_pretty(&model3_json)?;
    zip.start_file("Character.model3.json", opts)?;
    zip.write_all(updated_model3.as_bytes())?;
    zip.finish()?;

    Ok(ExportReport {
        moc3_bytes: exported_moc3.len(),
        texture_pages: out_textures,
        copied_motions,
        custom_mesh_count: project.custom_items.iter().filter(|i| i.visible).count(),
        warnings: modified.warnings,
    })
}
