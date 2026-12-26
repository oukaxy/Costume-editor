use ayatsuri_core::Puppet;
use ayatsuri_format::model::{ArtMesh, Model};
use serde::{Deserialize, Serialize};

use crate::project::{EarShapePreset, HeadShapeAdjustments};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeadShapeCapabilities {
    #[serde(default)]
    pub ear_r_mesh_ids: Vec<String>,
    #[serde(default)]
    pub ear_l_mesh_ids: Vec<String>,
    #[serde(default)]
    pub brow_r_mesh_ids: Vec<String>,
    #[serde(default)]
    pub brow_l_mesh_ids: Vec<String>,
    #[serde(default)]
    pub hair_mesh_ids: Vec<String>,
    #[serde(default)]
    pub supports_ear_deform: bool,
    #[serde(default)]
    pub supports_brow_offset: bool,
}

pub(crate) fn split_tokens(raw: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut prev_lower_or_digit = false;
    let chars: Vec<char> = raw.chars().collect();
    for (i, &ch) in chars.iter().enumerate() {
        if !ch.is_ascii_alphanumeric() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            prev_lower_or_digit = false;
            continue;
        }
        let next_is_lower = chars.get(i + 1).is_some_and(|c| c.is_ascii_lowercase());
        if ch.is_ascii_uppercase() && !cur.is_empty() && (prev_lower_or_digit || next_is_lower) {
            out.push(std::mem::take(&mut cur));
        }
        cur.push(ch.to_ascii_lowercase());
        prev_lower_or_digit = ch.is_ascii_lowercase() || ch.is_ascii_digit();
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub(crate) fn has_token(tokens: &[String], needles: &[&str]) -> bool {
    tokens.iter().any(|t| needles.contains(&t.as_str()))
}

fn part_tokens(model: &Model, start_part: Option<u32>) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = start_part.map(|p| p as usize);
    let mut hops = 0usize;
    while let Some(pi) = cur
        && hops < 32
    {
        if let Some(p) = model.parts.get(pi) {
            out.extend(split_tokens(&p.id));
            cur = p.parent_part.map(|v| v as usize);
        } else {
            break;
        }
        hops += 1;
    }
    out
}

fn mesh_x_bounds(puppet: &Puppet, mi: usize) -> Option<(f32, f32)> {
    let geom = puppet.mesh_geometry(mi)?;
    let mut min_x = f32::MAX;
    let mut max_x = f32::MIN;
    let mut ok = false;
    for pair in geom.positions.chunks_exact(2) {
        if let Some(&x) = pair.first()
            && x.is_finite()
        {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            ok = true;
        }
    }
    ok.then_some((min_x, max_x))
}

fn compute_head_cx(model: &Model, puppet: &Puppet) -> f32 {
    let mut sum = 0.0f64;
    let mut count = 0usize;
    for (mi, mesh) in model.art_meshes.iter().enumerate() {
        let mt = split_tokens(&mesh.id);
        let pt = part_tokens(model, mesh.parent_part);
        let is_face = has_token(&mt, &["face"]) || has_token(&pt, &["face"]);
        if !is_face {
            continue;
        }
        if let Some(geom) = puppet.mesh_geometry(mi) {
            for pair in geom.positions.chunks_exact(2) {
                if let Some(&x) = pair.first()
                    && x.is_finite()
                {
                    sum += x as f64;
                    count += 1;
                }
            }
        }
    }
    if count > 0 {
        (sum / count as f64) as f32
    } else {
        0.0
    }
}

/// Side convention: R (character right) = screen-left; L (character left) = screen-right.
fn detect_side_is_left_rig(
    mesh_tokens: &[String],
    parent_tokens: &[String],
    puppet: &Puppet,
    mi: usize,
    head_cx: f32,
) -> Option<bool> {
    let has_r = has_token(mesh_tokens, &["r", "right", "earr", "browr", "eyebrowr"]);
    let has_l = has_token(mesh_tokens, &["l", "left", "earl", "browl", "eyebrowl"]);
    if has_l && !has_r {
        return Some(true);
    }
    if has_r && !has_l {
        return Some(false);
    }
    let pr = has_token(parent_tokens, &["r", "right", "earr", "browr"]);
    let pl = has_token(parent_tokens, &["l", "left", "earl", "browl"]);
    if pl && !pr {
        return Some(true);
    }
    if pr && !pl {
        return Some(false);
    }
    let (x0, x1) = mesh_x_bounds(puppet, mi)?;
    let mid = (x0 + x1) * 0.5;
    Some(mid >= head_cx)
}

fn is_active_mesh(mesh: &ArtMesh) -> bool {
    mesh.enabled
        && !mesh.indices.is_empty()
        && (mesh.opacities.is_empty() || mesh.opacities.iter().any(|&o| o > 0.001))
}

pub fn detect_head_shape_capabilities(model: &Model) -> HeadShapeCapabilities {
    let mut puppet = Puppet::new(model.clone());
    puppet.update();
    let head_cx = compute_head_cx(model, &puppet);

    let mut caps = HeadShapeCapabilities::default();
    for (mi, mesh) in model.art_meshes.iter().enumerate() {
        if !is_active_mesh(mesh) {
            continue;
        }
        let mt = split_tokens(&mesh.id);
        let pt = part_tokens(model, mesh.parent_part);

        // Separate ears only (never match combined "face_and_ears", "earring", "tear", etc.)
        let ear_mesh = has_token(&mt, &["ear", "ears", "earr", "earl", "mimi"]);
        let ear_part_only = has_token(&pt, &["ear", "ears", "earr", "earl", "mimi"])
            && !has_token(&mt, &["face", "head", "cheek", "skin", "jaw"]);
        let ear_excluded = has_token(
            &mt,
            &[
                "face", "head", "earring", "earrings", "pierce", "acc", "ribbon", "clip", "pin",
                "shadow", "tear", "beard", "hair",
            ],
        );
        if (ear_mesh || ear_part_only) && !ear_excluded {
            match detect_side_is_left_rig(&mt, &pt, &puppet, mi, head_cx) {
                Some(true) => caps.ear_l_mesh_ids.push(mesh.id.clone()),
                Some(false) => caps.ear_r_mesh_ids.push(mesh.id.clone()),
                None => {}
            }
        }

        // Brows
        let brow_match = has_token(&mt, &["brow", "brows", "eyebrow", "eyebrows", "browr", "browl", "mayu"])
            || has_token(&pt, &["brow", "brows", "eyebrow", "eyebrows", "mayu"]);
        let brow_exc = has_token(&mt, &["lash", "iris", "pupil", "white", "hair", "face"]);
        if brow_match && !brow_exc {
            match detect_side_is_left_rig(&mt, &pt, &puppet, mi, head_cx) {
                Some(true) => caps.brow_l_mesh_ids.push(mesh.id.clone()),
                Some(false) => caps.brow_r_mesh_ids.push(mesh.id.clone()),
                None => {}
            }
        }

        // Hair (for quick auto-hide during hair swap)
        let hair_match = has_token(
            &mt,
            &["hair", "kami", "bang", "bangs", "poni", "ahoge", "fronthair", "sidehair", "backhair"],
        ) || has_token(&pt, &["hair", "fronthair", "sidehair", "backhair"]);
        let hair_exc = has_token(
            &mt,
            &["ribbon", "pin", "clip", "band", "acc", "hat", "ornament", "flower", "star", "bow"],
        );
        if hair_match && !hair_exc {
            caps.hair_mesh_ids.push(mesh.id.clone());
        }
    }

    caps.supports_ear_deform = !caps.ear_r_mesh_ids.is_empty() || !caps.ear_l_mesh_ids.is_empty();
    caps.supports_brow_offset = !caps.brow_r_mesh_ids.is_empty() || !caps.brow_l_mesh_ids.is_empty();
    caps
}

/// Returns `true` for Y-down models (smaller Y = screen UP, matching Konofan & Live2DPreviewRenderer)
/// and `false` for Y-up models (larger Y = screen UP, standard Cubism orientation).
/// Defaults to `true` when body/leg geometry is unavailable.
fn detect_y_down(model: &Model, puppet: &Puppet) -> bool {
    let mut head_sum = 0.0f64;
    let mut head_cnt = 0usize;
    let mut body_sum = 0.0f64;
    let mut body_cnt = 0usize;

    for (mi, mesh) in model.art_meshes.iter().enumerate() {
        if !is_active_mesh(mesh) {
            continue;
        }
        let mt = split_tokens(&mesh.id);
        let pt = part_tokens(model, mesh.parent_part);
        let is_head = has_token(&mt, &["head", "face", "eye", "brow", "eyebrow", "ear", "hair"])
            || has_token(&pt, &["head", "face", "eye", "brow", "eyebrow", "ear", "hair"]);
        let is_body = has_token(&mt, &["body", "upperbody", "lowerbody", "torso", "skirt", "leg", "foot", "hip"])
            || has_token(&pt, &["body", "upperbody", "lowerbody", "torso", "skirt", "leg", "foot", "hip"]);
        if !is_head && !is_body {
            continue;
        }
        if let Some(geom) = puppet.mesh_geometry(mi) {
            for pair in geom.positions.chunks_exact(2) {
                if let Some(&y) = pair.get(1)
                    && y.is_finite()
                {
                    if is_head && !is_body {
                        head_sum += y as f64;
                        head_cnt += 1;
                    } else if is_body && !is_head {
                        body_sum += y as f64;
                        body_cnt += 1;
                    }
                }
            }
        }
    }
    if head_cnt > 0 && body_cnt > 0 {
        let head_y = head_sum / head_cnt as f64;
        let body_y = body_sum / body_cnt as f64;
        body_y >= head_y
    } else {
        true
    }
}

#[inline]
fn smoothstep(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Deforms only separate ear ArtMeshes (all keyforms) anchored around each ear's inner base.
pub fn apply_ear_deformation(model: &mut Model, adj: &HeadShapeAdjustments) {
    let caps = detect_head_shape_capabilities(model);
    apply_ear_deformation_with_caps(model, adj, &caps);
}

pub fn apply_ear_deformation_with_caps(
    model: &mut Model,
    adj: &HeadShapeAdjustments,
    caps: &HeadShapeCapabilities,
) {
    let is_identity = adj.ear_preset == EarShapePreset::None
        && (adj.ear_scale_x - 1.0).abs() <= 1e-4
        && (adj.ear_scale_y - 1.0).abs() <= 1e-4
        && adj.ear_tip_pull.abs() <= 1e-4
        && adj.ear_angle_deg.abs() <= 1e-4;
    if is_identity || !caps.supports_ear_deform {
        return;
    }

    let mut puppet = Puppet::new(model.clone());
    puppet.update();
    let y_down = detect_y_down(model, &puppet);
    let y_up_sign = if y_down { -1.0f32 } else { 1.0f32 };

    let (preset_sx, preset_sy, preset_tip, preset_angle_deg) = match adj.ear_preset {
        EarShapePreset::None => (1.0f32, 1.0f32, 0.0f32, 0.0f32),
        EarShapePreset::ElfPointed => (1.12, 1.18, 0.55, -8.0),
        EarShapePreset::LongElf => (1.28, 1.38, 0.95, -14.0),
        EarShapePreset::RoundSmall => (0.86, 0.88, -0.10, 4.0),
    };
    let eff_sx = (preset_sx * adj.ear_scale_x).clamp(0.5, 2.0);
    let eff_sy = (preset_sy * adj.ear_scale_y).clamp(0.5, 2.0);
    let eff_tip = (preset_tip + adj.ear_tip_pull).clamp(-0.5, 2.0);
    let eff_angle_deg = (preset_angle_deg + adj.ear_angle_deg).clamp(-45.0, 45.0);

    let deform_side = |model: &mut Model, mesh_ids: &[String], is_left_rig: bool| {
        let out_dir = if is_left_rig { 1.0f32 } else { -1.0f32 };
        // Keep elf upward tilt pointing upward in both Y-down and Y-up coordinate frames.
        let rad = (eff_angle_deg * out_dir * (-y_up_sign)).to_radians();
        let (sin_a, cos_a) = rad.sin_cos();

        for mesh in &mut model.art_meshes {
            if !mesh_ids.iter().any(|id| id == &mesh.id) {
                continue;
            }
            let vc = mesh.vertex_count as usize;
            if vc == 0 {
                continue;
            }
            let stride = vc.saturating_mul(2);
            let kf_count = if stride > 0 {
                mesh.positions.len() / stride
            } else {
                0
            };
            for kf in 0..kf_count {
                let start = kf * stride;
                let Some(slice) = mesh.positions.get_mut(start..start + stride) else {
                    continue;
                };
                let mut min_x = f32::MAX;
                let mut max_x = f32::MIN;
                let mut min_y = f32::MAX;
                let mut max_y = f32::MIN;
                for pair in slice.chunks_exact(2) {
                    if let (Some(&x), Some(&y)) = (pair.first(), pair.get(1)) {
                        min_x = min_x.min(x);
                        max_x = max_x.max(x);
                        min_y = min_y.min(y);
                        max_y = max_y.max(y);
                    }
                }
                let span_x = (max_x - min_x).max(1e-3);
                let span_y = (max_y - min_y).max(1e-3);
                // Inner edge attached to the head stays pinned.
                let anchor_x = if is_left_rig { min_x } else { max_x };
                let anchor_y = (min_y + max_y) * 0.5;

                for pair in slice.chunks_exact_mut(2) {
                    let (Some(px), Some(py)) = (pair.first().copied(), pair.get(1).copied()) else {
                        continue;
                    };
                    let dx = px - anchor_x;
                    let dy = py - anchor_y;
                    let outer_t = ((px - anchor_x) * out_dir) / span_x;
                    let base_w = smoothstep(outer_t);
                    // y_norm == 1 at the upper ear tip, 0 at the bottom earlobe.
                    let y_norm = if y_down {
                        (max_y - py) / span_y
                    } else {
                        (py - min_y) / span_y
                    };
                    let tip_w = base_w * smoothstep(y_norm);

                    let sx = dx * eff_sx;
                    let sy = dy * eff_sy;
                    let rx = sx * cos_a - sy * sin_a;
                    let ry = sx * sin_a + sy * cos_a;

                    // Keep inner ear edge welded to the head seam (zero gap at outer_t == 0).
                    let bx = dx + (rx - dx) * base_w;
                    let by = dy + (ry - dy) * base_w;

                    let tx = bx + out_dir * tip_w * eff_tip * span_x * 0.85;
                    let ty = by + y_up_sign * tip_w * eff_tip * span_y * 0.35;
                    pair.copy_from_slice(&[anchor_x + tx, anchor_y + ty]);
                }
            }
        }
    };

    deform_side(model, &caps.ear_r_mesh_ids, false);
    deform_side(model, &caps.ear_l_mesh_ids, true);
}

/// Bakes eyebrow vertical offset, tilt angle, and thickness scale directly into ALL keyforms
/// so `.motion3.json` clips keying `PARAM_BROW_*` never overwrite the user's customization.
pub fn apply_brow_vertex_offsets(model: &mut Model, adj: &HeadShapeAdjustments) {
    let caps = detect_head_shape_capabilities(model);
    apply_brow_vertex_offsets_with_caps(model, adj, &caps);
}

pub fn apply_brow_vertex_offsets_with_caps(
    model: &mut Model,
    adj: &HeadShapeAdjustments,
    caps: &HeadShapeCapabilities,
) {
    let is_identity = adj.brow_offset_y.abs() <= 1e-4
        && adj.brow_angle_deg.abs() <= 1e-4
        && (adj.brow_thickness_scale - 1.0).abs() <= 1e-4;
    if is_identity || !caps.supports_brow_offset {
        return;
    }

    let mut puppet = Puppet::new(model.clone());
    puppet.update();
    let y_up_sign = if detect_y_down(model, &puppet) {
        -1.0f32
    } else {
        1.0f32
    };

    let thick = adj.brow_thickness_scale.clamp(0.4, 2.5);
    let offset_side = |model: &mut Model, mesh_ids: &[String], is_left_rig: bool| {
        // Mirror angle symmetrically across screen-left (R) and screen-right (L).
        let sign = if is_left_rig { 1.0f32 } else { -1.0f32 };
        let rad = (adj.brow_angle_deg * sign).to_radians();
        let (sin_a, cos_a) = rad.sin_cos();

        for mesh in &mut model.art_meshes {
            if !mesh_ids.iter().any(|id| id == &mesh.id) {
                continue;
            }
            let vc = mesh.vertex_count as usize;
            if vc == 0 {
                continue;
            }
            let stride = vc.saturating_mul(2);
            let kf_count = mesh.positions.len() / stride;
            for kf in 0..kf_count {
                let start = kf * stride;
                let Some(slice) = mesh.positions.get_mut(start..start + stride) else {
                    continue;
                };
                let mut sum_x = 0.0f64;
                let mut sum_y = 0.0f64;
                let mut cnt = 0usize;
                for pair in slice.chunks_exact(2) {
                    if let (Some(&x), Some(&y)) = (pair.first(), pair.get(1)) {
                        sum_x += x as f64;
                        sum_y += y as f64;
                        cnt += 1;
                    }
                }
                if cnt == 0 {
                    continue;
                }
                let cx = (sum_x / cnt as f64) as f32;
                let cy = (sum_y / cnt as f64) as f32;

                for pair in slice.chunks_exact_mut(2) {
                    let (Some(px), Some(py)) = (pair.first().copied(), pair.get(1).copied()) else {
                        continue;
                    };
                    let dx = px - cx;
                    let dy = (py - cy) * thick;
                    let rx = dx * cos_a - dy * sin_a;
                    let ry = dx * sin_a + dy * cos_a;
                    pair.copy_from_slice(&[cx + rx, cy + ry + y_up_sign * adj.brow_offset_y]);
                }
            }
        }
    };

    offset_side(model, &caps.brow_r_mesh_ids, false);
    offset_side(model, &caps.brow_l_mesh_ids, true);
}
