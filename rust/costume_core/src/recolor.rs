use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

use ayatsuri_core::Puppet;
use ayatsuri_format::model::{ArtMesh, Model};
use serde::{Deserialize, Serialize};

use crate::CoreError;
use crate::atlas::encode_rgba_to_png;
use crate::project::{CostumeProject, RecolorMode, RecolorPresetKind, RecolorRule, ScreenSide};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecolorTargetSuggestion {
    #[serde(default)]
    pub part_ids: Vec<String>,
    #[serde(default)]
    pub mesh_ids: Vec<String>,
    #[serde(default)]
    pub side_filter: Option<ScreenSide>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecolorSuggestions {
    #[serde(default)]
    pub hair: RecolorTargetSuggestion,
    #[serde(default)]
    pub eyes_both: RecolorTargetSuggestion,
    #[serde(default)]
    pub eye_left_screen: RecolorTargetSuggestion,
    #[serde(default)]
    pub eye_right_screen: RecolorTargetSuggestion,
    #[serde(default)]
    pub brows: RecolorTargetSuggestion,
    #[serde(default)]
    pub skin: RecolorTargetSuggestion,
}

fn norm_id(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn has_any(text: &str, tokens: &[&str]) -> bool {
    tokens.iter().any(|t| text.contains(t))
}

fn part_ancestor_chain_norm(model: &Model, start_part: Option<u32>) -> Vec<String> {
    let mut chain = Vec::new();
    let mut cur = start_part.map(|p| p as usize);
    let mut hops = 0usize;
    while let Some(pi) = cur
        && hops < 32
    {
        if let Some(p) = model.parts.get(pi) {
            chain.push(norm_id(&p.id));
            cur = p.parent_part.map(|v| v as usize);
        } else {
            break;
        }
        hops += 1;
    }
    chain
}

fn detect_side_token(raw: &str) -> Option<ScreenSide> {
    let lower = raw.to_ascii_lowercase();
    let parts: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    // Live2D rig convention: R (character right) = LEFT_SCREEN, L (character left) = RIGHT_SCREEN.
    if parts.contains(&"r") || lower.ends_with("eyer") || lower.contains("eyer") {
        if !parts.contains(&"l") && !lower.contains("eyel") {
            return Some(ScreenSide::LeftScreen);
        }
    }
    if parts.contains(&"l") || lower.ends_with("eyel") || lower.contains("eyel") {
        if !parts.contains(&"r") && !lower.contains("eyer") {
            return Some(ScreenSide::RightScreen);
        }
    }
    let norm = norm_id(raw);
    if has_any(&norm, &["righteye", "rightiris", "eyer"]) && !has_any(&norm, &["lefteye", "eyel"]) {
        return Some(ScreenSide::LeftScreen);
    }
    if has_any(&norm, &["lefteye", "leftiris", "eyel"]) && !has_any(&norm, &["righteye", "eyer"]) {
        return Some(ScreenSide::RightScreen);
    }
    None
}

fn compute_head_center_x(model: &Model, puppet: &Puppet) -> f32 {
    let mut sum_x = 0.0f64;
    let mut count = 0usize;
    for (mi, mesh) in model.art_meshes.iter().enumerate() {
        let chain = part_ancestor_chain_norm(model, mesh.parent_part);
        let mn = norm_id(&mesh.id);
        let is_head = has_any(&mn, &["face", "head", "eye", "brow"])
            || chain.iter().any(|p| has_any(p, &["face", "head"]));
        if !is_head {
            continue;
        }
        if let Some(geom) = puppet.mesh_geometry(mi) {
            for pair in geom.positions.chunks_exact(2) {
                if let Some(&x) = pair.first()
                    && x.is_finite()
                {
                    sum_x += x as f64;
                    count += 1;
                }
            }
        }
    }
    if count > 0 {
        (sum_x / count as f64) as f32
    } else {
        0.0
    }
}

fn mesh_world_x_bounds(puppet: &Puppet, mesh_index: usize) -> Option<(f32, f32)> {
    let geom = puppet.mesh_geometry(mesh_index)?;
    let mut min_x = f32::MAX;
    let mut max_x = f32::MIN;
    let mut found = false;
    for pair in geom.positions.chunks_exact(2) {
        if let Some(&x) = pair.first()
            && x.is_finite()
        {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            found = true;
        }
    }
    found.then_some((min_x, max_x))
}

fn is_mesh_active_in_any_keyform(mesh: &ArtMesh) -> bool {
    if !mesh.enabled || mesh.indices.is_empty() {
        return false;
    }
    mesh.opacities.is_empty() || mesh.opacities.iter().any(|&o| o > 0.001)
}

pub fn suggest_recolor_targets(model: &Model) -> RecolorSuggestions {
    let mut puppet = Puppet::new(model.clone());
    puppet.update();
    let head_cx = compute_head_center_x(model, &puppet);

    let hair_inc = [
        "hair",
        "kami",
        "bang",
        "poni",
        "ahoge",
        "fronthair",
        "sidehair",
        "backhair",
    ];
    let hair_exc = [
        "ribbon", "pin", "clip", "band", "acc", "hat", "ornament", "star", "flower",
    ];
    let eye_mesh_inc = ["iris", "pupil", "eyeball", "hitomi", "doukou"];
    let eye_part_inc = ["eyer", "eyel", "eye"];
    let eye_exc = [
        "white",
        "sclera",
        "shirome",
        "lash",
        "matsuge",
        "highlight",
        "kira",
        "shine",
        "glint",
        "light",
        "shadow",
        "kage",
        "tear",
        "namida",
        "line",
        "fold",
        "lid",
        "mabuta",
        "brow",
        "mayu",
    ];
    let brow_inc = ["eyebrow", "brow", "mayu"];
    let skin_part_inc = [
        "face", "neck", "body", "arm", "hand", "leg", "foot", "skin", "hada",
    ];
    let skin_exc = [
        "cloth", "shirt", "dress", "skirt", "sleeve", "sock", "shoe", "suit", "ribbon", "belt",
        "eye", "brow", "mouth", "teeth", "tongue", "hair", "cheek", "blush", "shadow", "line",
        "tear", "sweat", "nail", "acc", "pin", "hat", "bag", "outfit", "coat", "jacket", "pant",
        "glove", "collar", "tie", "button",
    ];

    let mut out = RecolorSuggestions::default();
    let mut combined_eye_seen = false;

    for (mi, mesh) in model.art_meshes.iter().enumerate() {
        if !is_mesh_active_in_any_keyform(mesh) {
            continue;
        }
        let mn = norm_id(&mesh.id);
        let chain = part_ancestor_chain_norm(model, mesh.parent_part);
        let in_part = |tokens: &[&str]| chain.iter().any(|p| has_any(p, tokens));

        // HAIR
        if (has_any(&mn, &hair_inc) || in_part(&hair_inc)) && !has_any(&mn, &hair_exc) {
            out.hair.mesh_ids.push(mesh.id.clone());
        }

        // BROWS
        if has_any(&mn, &brow_inc) || in_part(&brow_inc) {
            out.brows.mesh_ids.push(mesh.id.clone());
        }

        // EYES (iris/pupil only, excluding sclera, lashes, highlights, shadows, brows)
        let matches_eye = has_any(&mn, &eye_mesh_inc) || in_part(&eye_part_inc);
        if matches_eye && !has_any(&mn, &eye_exc) {
            out.eyes_both.mesh_ids.push(mesh.id.clone());
            let side_by_name = detect_side_token(&mesh.id).or_else(|| {
                let mut cur = mesh.parent_part.map(|p| p as usize);
                let mut hops = 0usize;
                while let Some(pi) = cur
                    && hops < 16
                {
                    let p = model.parts.get(pi)?;
                    if let Some(side) = detect_side_token(&p.id) {
                        return Some(side);
                    }
                    cur = p.parent_part.map(|v| v as usize);
                    hops += 1;
                }
                None
            });

            if let Some(side) = side_by_name {
                match side {
                    ScreenSide::LeftScreen => out.eye_left_screen.mesh_ids.push(mesh.id.clone()),
                    ScreenSide::RightScreen => out.eye_right_screen.mesh_ids.push(mesh.id.clone()),
                }
            } else if let Some((x0, x1)) = mesh_world_x_bounds(&puppet, mi) {
                let eps = 1.0f32;
                if x1 <= head_cx + eps {
                    out.eye_left_screen.mesh_ids.push(mesh.id.clone());
                } else if x0 >= head_cx - eps {
                    out.eye_right_screen.mesh_ids.push(mesh.id.clone());
                } else {
                    // Single mesh spanning both eyes across head_cx.
                    out.eye_left_screen.mesh_ids.push(mesh.id.clone());
                    out.eye_right_screen.mesh_ids.push(mesh.id.clone());
                    combined_eye_seen = true;
                }
            }
        }

        // SKIN
        let explicit_skin = has_any(&mn, &["skin", "hada"]);
        if (explicit_skin || in_part(&skin_part_inc)) && !has_any(&mn, &skin_exc) {
            out.skin.mesh_ids.push(mesh.id.clone());
        }
    }

    if combined_eye_seen {
        out.eye_left_screen.side_filter = Some(ScreenSide::LeftScreen);
        out.eye_right_screen.side_filter = Some(ScreenSide::RightScreen);
    }

    out
}

/// Convert sRGB (0..1) to HSL: hue in 0..360, saturation in 0..1, lightness in 0..1.
pub fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let r = r.clamp(0.0, 1.0);
    let g = g.clamp(0.0, 1.0);
    let b = b.clamp(0.0, 1.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) * 0.5;
    let d = max - min;
    if d <= 1e-6 {
        return (0.0, 0.0, l);
    }
    let s = if l > 0.5 {
        d / (2.0 - max - min).max(1e-6)
    } else {
        d / (max + min).max(1e-6)
    };
    let mut h = if (max - r).abs() <= 1e-6 {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() <= 1e-6 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h *= 60.0;
    if h < 0.0 {
        h += 360.0;
    } else if h >= 360.0 {
        h -= 360.0;
    }
    (h, s.clamp(0.0, 1.0), l.clamp(0.0, 1.0))
}

fn hue_to_rgb(p: f32, q: f32, mut t: f32) -> f32 {
    if t < 0.0 {
        t += 1.0;
    }
    if t > 1.0 {
        t -= 1.0;
    }
    if t < 1.0 / 6.0 {
        return p + (q - p) * 6.0 * t;
    }
    if t < 0.5 {
        return q;
    }
    if t < 2.0 / 3.0 {
        return p + (q - p) * (2.0 / 3.0 - t) * 6.0;
    }
    p
}

/// Convert HSL (hue 0..360, sat 0..1, light 0..1) to sRGB (0..1).
pub fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    let h = h.rem_euclid(360.0) / 360.0;
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    if s <= 1e-6 {
        return (l, l, l);
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l + s - l * s
    };
    let p = 2.0 * l - q;
    (
        hue_to_rgb(p, q, h + 1.0 / 3.0).clamp(0.0, 1.0),
        hue_to_rgb(p, q, h).clamp(0.0, 1.0),
        hue_to_rgb(p, q, h - 1.0 / 3.0).clamp(0.0, 1.0),
    )
}

/// Estimate dominant HSL using circular mean for hue and median for saturation/lightness.
pub fn sample_dominant_hsl(pixels: &[(u8, u8, u8)]) -> Option<(f32, f32, f32)> {
    if pixels.is_empty() {
        return None;
    }
    let mut sin_sum = 0.0f64;
    let mut cos_sum = 0.0f64;
    let mut sats = Vec::with_capacity(pixels.len());
    let mut lights = Vec::with_capacity(pixels.len());
    for &(r, g, b) in pixels {
        let (h, s, l) = rgb_to_hsl(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
        let weight = (s as f64).max(0.05);
        let rad = (h as f64).to_radians();
        sin_sum += rad.sin() * weight;
        cos_sum += rad.cos() * weight;
        sats.push(s);
        lights.push(l);
    }
    let hue = if sin_sum.abs() <= 1e-9 && cos_sum.abs() <= 1e-9 {
        0.0
    } else {
        (sin_sum.atan2(cos_sum).to_degrees() as f32).rem_euclid(360.0)
    };
    sats.sort_by(|a, b| a.total_cmp(b));
    lights.sort_by(|a, b| a.total_cmp(b));
    let mid = sats.len() / 2;
    let sat = sats.get(mid).copied().unwrap_or(0.5);
    let light = lights.get(mid).copied().unwrap_or(0.5);
    Some((hue, sat, light))
}

#[derive(Clone, Copy)]
struct ResolvedParams {
    mode: RecolorMode,
    hue_shift_deg: f32,
    target_hue_deg: f32,
    target_saturation: f32,
    saturation_scale: f32,
    lightness_shift: f32,
    min_saturation: f32,
    min_lightness: f32,
    max_lightness: f32,
    protect_lineart_brows: bool,
}

fn rule_params(rule: &RecolorRule) -> ResolvedParams {
    ResolvedParams {
        mode: rule.mode,
        hue_shift_deg: rule.hue_shift_deg,
        target_hue_deg: rule.target_hue_deg,
        target_saturation: rule.target_saturation,
        saturation_scale: rule.saturation_scale,
        lightness_shift: rule.lightness_shift,
        min_saturation: rule.min_saturation,
        min_lightness: rule.min_lightness,
        max_lightness: rule.max_lightness,
        protect_lineart_brows: rule.preset_kind == RecolorPresetKind::Brows,
    }
}

fn apply_hsl_pixel(r: u8, g: u8, b: u8, p: ResolvedParams) -> Option<(u8, u8, u8)> {
    let (h, s, l) = rgb_to_hsl(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    if s < p.min_saturation || l < p.min_lightness || l > p.max_lightness {
        return None;
    }
    if p.protect_lineart_brows && l <= 0.03 {
        return None;
    }
    let light_delta = if p.protect_lineart_brows && p.lightness_shift > 0.0 {
        // Attenuate upward lightness shift near dark brow outlines so they stay crisp.
        p.lightness_shift * ((l - 0.03) / 0.07).clamp(0.0, 1.0)
    } else {
        p.lightness_shift
    };
    let (nh, ns, nl) = match p.mode {
        RecolorMode::Shift => (
            (h + p.hue_shift_deg).rem_euclid(360.0),
            (s * p.saturation_scale).clamp(0.0, 1.0),
            (l + light_delta).clamp(0.0, 1.0),
        ),
        RecolorMode::Colorize => (
            p.target_hue_deg.rem_euclid(360.0),
            p.target_saturation.clamp(0.0, 1.0),
            (l + light_delta).clamp(0.0, 1.0),
        ),
    };
    let (rr, gg, bb) = hsl_to_rgb(nh, ns, nl);
    Some((
        (rr * 255.0).round().clamp(0.0, 255.0) as u8,
        (gg * 255.0).round().clamp(0.0, 255.0) as u8,
        (bb * 255.0).round().clamp(0.0, 255.0) as u8,
    ))
}

fn collect_hidden_sets(
    model: &Model,
    hidden_part_ids: &[String],
    hidden_mesh_ids: &[String],
) -> (HashSet<usize>, HashSet<usize>) {
    let part_id_set: HashSet<&str> = hidden_part_ids.iter().map(String::as_str).collect();
    let mesh_id_set: HashSet<&str> = hidden_mesh_ids.iter().map(String::as_str).collect();

    let mut hidden_parts = HashSet::new();
    let mut stack = Vec::new();
    for (pi, part) in model.parts.iter().enumerate() {
        if part_id_set.contains(part.id.as_str()) {
            hidden_parts.insert(pi);
            stack.push(pi);
        }
    }
    while let Some(parent_idx) = stack.pop() {
        for (pi, part) in model.parts.iter().enumerate() {
            if part.parent_part == Some(parent_idx as u32) && hidden_parts.insert(pi) {
                stack.push(pi);
            }
        }
    }

    let mut hidden_meshes = HashSet::new();
    for (mi, mesh) in model.art_meshes.iter().enumerate() {
        if mesh_id_set.contains(mesh.id.as_str())
            || mesh
                .parent_part
                .is_some_and(|p| hidden_parts.contains(&(p as usize)))
        {
            hidden_meshes.insert(mi);
        }
    }
    (hidden_parts, hidden_meshes)
}

fn mesh_matches_rule(model: &Model, mesh: &ArtMesh, rule: &RecolorRule) -> bool {
    if rule.excluded_mesh_ids.iter().any(|id| id == &mesh.id) {
        return false;
    }
    if rule.target_mesh_ids.iter().any(|id| id == &mesh.id) {
        return true;
    }
    if !rule.target_part_ids.is_empty() {
        let mut cur = mesh.parent_part.map(|p| p as usize);
        let mut hops = 0usize;
        while let Some(pi) = cur
            && hops < 32
        {
            if let Some(p) = model.parts.get(pi) {
                if rule.target_part_ids.iter().any(|id| id == &p.id) {
                    return true;
                }
                cur = p.parent_part.map(|v| v as usize);
            } else {
                break;
            }
            hops += 1;
        }
    }
    false
}

fn rasterize_mesh_uv_mask(
    mesh: &ArtMesh,
    world_positions: Option<&[f32]>,
    width: u32,
    height: u32,
    side_filter: Option<ScreenSide>,
    head_cx: f32,
    mut mark: impl FnMut(usize),
) {
    if width == 0 || height == 0 {
        return;
    }
    let wf = (width.saturating_sub(1)) as f32;
    let hf = (height.saturating_sub(1)) as f32;
    let w_usize = width as usize;

    let uv_at = |vi: usize| -> Option<(f32, f32)> {
        let base = vi.checked_mul(2)?;
        let u = mesh.uvs.get(base)?.clamp(0.0, 1.0) * wf;
        let v = mesh.uvs.get(base + 1)?.clamp(0.0, 1.0) * hf;
        Some((u, v))
    };
    let wx_at = |vi: usize| -> f32 {
        let Some(pos) = world_positions else {
            return head_cx;
        };
        vi.checked_mul(2)
            .and_then(|base| pos.get(base).copied())
            .unwrap_or(head_cx)
    };

    for tri in mesh.indices.chunks_exact(3) {
        let (Some(&i0), Some(&i1), Some(&i2)) = (tri.first(), tri.get(1), tri.get(2)) else {
            continue;
        };
        let (Some((x0, y0)), Some((x1, y1)), Some((x2, y2))) =
            (uv_at(i0 as usize), uv_at(i1 as usize), uv_at(i2 as usize))
        else {
            continue;
        };
        let area = (x1 - x0) * (y2 - y0) - (y1 - y0) * (x2 - x0);
        if area.abs() <= 1e-6 {
            continue;
        }
        let inv_area = 1.0 / area;

        let min_x = x0.min(x1).min(x2).floor().clamp(0.0, wf) as u32;
        let max_x = x0.max(x1).max(x2).ceil().clamp(0.0, wf) as u32;
        let min_y = y0.min(y1).min(y2).floor().clamp(0.0, hf) as u32;
        let max_y = y0.max(y1).max(y2).ceil().clamp(0.0, hf) as u32;

        let wx0 = wx_at(i0 as usize);
        let wx1 = wx_at(i1 as usize);
        let wx2 = wx_at(i2 as usize);

        for y in min_y..=max_y {
            let py = y as f32;
            for x in min_x..=max_x {
                let px = x as f32;
                let w0 = ((x1 - px) * (y2 - py) - (y1 - py) * (x2 - px)) * inv_area;
                let w1 = ((x2 - px) * (y0 - py) - (y2 - py) * (x0 - px)) * inv_area;
                let w2 = 1.0 - w0 - w1;
                if w0 < -1e-4 || w1 < -1e-4 || w2 < -1e-4 {
                    continue;
                }
                if let Some(side) = side_filter {
                    let wx = w0 * wx0 + w1 * wx1 + w2 * wx2;
                    let ok = match side {
                        ScreenSide::LeftScreen => wx <= head_cx,
                        ScreenSide::RightScreen => wx > head_cx,
                    };
                    if !ok {
                        continue;
                    }
                }
                mark(y as usize * w_usize + x as usize);
            }
        }
    }
}

/// Apply all enabled `project.recolor_rules` non-destructively against original RGBA8 base textures.
/// Returns only texture slots that had at least one pixel covered by an enabled rule.
pub fn recolor_textures_rgba(
    model: &Model,
    project: &CostumeProject,
    base_textures: &HashMap<usize, (u32, u32, Vec<u8>)>,
) -> HashMap<usize, (u32, u32, Vec<u8>)> {
    let active_rules: Vec<&RecolorRule> = project
        .recolor_rules
        .iter()
        .filter(|r| r.enabled)
        .collect();
    if active_rules.is_empty() || base_textures.is_empty() {
        return HashMap::new();
    }

    let mut puppet = Puppet::new(model.clone());
    puppet.update();
    let head_cx = compute_head_center_x(model, &puppet);
    let (_hidden_parts, hidden_meshes) =
        collect_hidden_sets(model, &project.hidden_part_ids, &project.hidden_mesh_ids);

    // Precompute which texture slots have at least one targeted active mesh.
    let mut active_slots = HashSet::new();
    let mut rule_meshes: Vec<Vec<usize>> = vec![Vec::new(); active_rules.len()];
    let mut targeted_mesh_set = HashSet::new();
    for (mi, mesh) in model.art_meshes.iter().enumerate() {
        if hidden_meshes.contains(&mi) || !is_mesh_active_in_any_keyform(mesh) {
            continue;
        }
        let mut any_match = false;
        for (ri, rule) in active_rules.iter().enumerate() {
            if mesh_matches_rule(model, mesh, rule) {
                if let Some(bucket) = rule_meshes.get_mut(ri) {
                    bucket.push(mi);
                }
                active_slots.insert(mesh.texture as usize);
                any_match = true;
            }
        }
        if any_match {
            targeted_mesh_set.insert(mi);
        }
    }

    if active_slots.is_empty() {
        return HashMap::new();
    }

    // Build per-slot winner (last rule wins) + protected (active non-targeted mesh) maps.
    struct SlotPlan {
        width: u32,
        height: u32,
        winner: Vec<Option<usize>>,
        protected: Vec<bool>,
    }

    let mut slot_plans: HashMap<usize, SlotPlan> = HashMap::new();
    for &slot in &active_slots {
        let Some((w, h, _)) = base_textures.get(&slot) else {
            continue;
        };
        let total = (*w as usize).saturating_mul(*h as usize);
        if total == 0 {
            continue;
        }
        let mut winner: Vec<Option<usize>> = vec![None; total];
        let mut protected: Vec<bool> = vec![false; total];

        // Mark pixels belonging to non-targeted visible original meshes as protected.
        for (mi, mesh) in model.art_meshes.iter().enumerate() {
            if mesh.texture as usize != slot
                || hidden_meshes.contains(&mi)
                || !is_mesh_active_in_any_keyform(mesh)
                || targeted_mesh_set.contains(&mi)
            {
                continue;
            }
            let world_pos = puppet.mesh_geometry(mi).map(|g| g.positions);
            rasterize_mesh_uv_mask(mesh, world_pos, *w, *h, None, head_cx, |px| {
                if let Some(flag) = protected.get_mut(px) {
                    *flag = true;
                }
            });
        }

        // Mark targeted rules in list order so later rules win overlapping pixels cleanly.
        for (ri, rule) in active_rules.iter().enumerate() {
            let Some(mesh_indices) = rule_meshes.get(ri) else {
                continue;
            };
            for &mi in mesh_indices {
                let Some(mesh) = model.art_meshes.get(mi) else {
                    continue;
                };
                if mesh.texture as usize != slot {
                    continue;
                }
                let world_pos = puppet.mesh_geometry(mi).map(|g| g.positions);
                rasterize_mesh_uv_mask(mesh, world_pos, *w, *h, rule.side_filter, head_cx, |px| {
                    if let Some(cell) = winner.get_mut(px) {
                        *cell = Some(ri);
                    }
                });
            }
        }

        // Safe edge dilation: expand into unowned, unprotected neighboring pixels only.
        let max_expand = active_rules
            .iter()
            .map(|r| r.edge_expand_px.min(2))
            .max()
            .unwrap_or(0);
        let w_usize = *w as usize;
        let h_usize = *h as usize;
        for step in 1..=max_expand {
            let snapshot = winner.clone();
            for y in 0..h_usize {
                for x in 0..w_usize {
                    let px = y * w_usize + x;
                    if snapshot.get(px).copied().flatten().is_some()
                        || protected.get(px).copied().unwrap_or(false)
                    {
                        continue;
                    }
                    let neighbors = [
                        (y > 0).then(|| (y - 1) * w_usize + x),
                        (y + 1 < h_usize).then(|| (y + 1) * w_usize + x),
                        (x > 0).then(|| y * w_usize + (x - 1)),
                        (x + 1 < w_usize).then(|| y * w_usize + (x + 1)),
                    ];
                    let mut chosen: Option<usize> = None;
                    for n in neighbors.into_iter().flatten() {
                        if let Some(ri) = snapshot.get(n).copied().flatten()
                            && active_rules
                                .get(ri)
                                .is_some_and(|r| r.edge_expand_px.min(2) >= step)
                        {
                            chosen = Some(match chosen {
                                Some(prev) => prev.max(ri),
                                None => ri,
                            });
                        }
                    }
                    if let Some(ri) = chosen
                        && let Some(cell) = winner.get_mut(px)
                    {
                        *cell = Some(ri);
                    }
                }
            }
        }

        slot_plans.insert(
            slot,
            SlotPlan {
                width: *w,
                height: *h,
                winner,
                protected,
            },
        );
    }

    let id_to_idx: HashMap<&str, usize> = active_rules
        .iter()
        .enumerate()
        .map(|(i, r)| (r.id.as_str(), i))
        .collect();

    let mut is_linked_to_valid_parent = vec![false; active_rules.len()];
    for (ri, rule) in active_rules.iter().enumerate() {
        if let Some(parent_id) = rule.linked_to_rule_id.as_deref()
            && let Some(&pi) = id_to_idx.get(parent_id)
            && pi != ri
        {
            // Ignore links whose parent is itself linked (prevents cycles without recursion).
            let parent_linked = active_rules
                .get(pi)
                .and_then(|p| p.linked_to_rule_id.as_deref())
                .is_some();
            if !parent_linked
                && let Some(flag) = is_linked_to_valid_parent.get_mut(ri)
            {
                *flag = true;
            }
        }
    }

    let mut output_buffers: HashMap<usize, (u32, u32, Vec<u8>)> = HashMap::new();
    for (&slot, plan) in &slot_plans {
        if let Some((_, _, orig)) = base_textures.get(&slot) {
            output_buffers.insert(slot, (plan.width, plan.height, orig.clone()));
        }
    }

    // Pass 1: apply non-linked rules (and any cyclic/dangling rules using their own params).
    let mut parent_samples: HashMap<usize, Vec<(u8, u8, u8)>> = HashMap::new();
    for (&slot, plan) in &slot_plans {
        let Some((_, _, orig)) = base_textures.get(&slot) else {
            continue;
        };
        let Some((_, _, dst)) = output_buffers.get_mut(&slot) else {
            continue;
        };
        let total = plan.winner.len();
        for px in 0..total {
            let Some(ri) = plan.winner.get(px).copied().flatten() else {
                continue;
            };
            if is_linked_to_valid_parent.get(ri).copied().unwrap_or(false) {
                continue;
            }
            let Some(rule) = active_rules.get(ri) else {
                continue;
            };
            if rule.protect_shared_uv && plan.protected.get(px).copied().unwrap_or(false) {
                continue;
            }
            let off = px * 4;
            let (Some(&r), Some(&g), Some(&b), Some(&a)) = (
                orig.get(off),
                orig.get(off + 1),
                orig.get(off + 2),
                orig.get(off + 3),
            ) else {
                continue;
            };
            if a == 0 {
                continue;
            }
            if let Some((nr, ng, nb)) = apply_hsl_pixel(r, g, b, rule_params(rule)) {
                if let Some(out_px) = dst.get_mut(off..off + 3) {
                    out_px.copy_from_slice(&[nr, ng, nb]);
                }
                let bucket = parent_samples.entry(ri).or_default();
                if bucket.len() < 4096 {
                    bucket.push((nr, ng, nb));
                }
            }
        }
    }

    // Pass 2: resolve linked rules (e.g. BROWS -> HAIR) and apply.
    let mut resolved_linked_params: HashMap<usize, ResolvedParams> = HashMap::new();
    for (ri, rule) in active_rules.iter().enumerate() {
        if !is_linked_to_valid_parent.get(ri).copied().unwrap_or(false) {
            continue;
        }
        let mut p = rule_params(rule);
        if let Some(parent_id) = rule.linked_to_rule_id.as_deref()
            && let Some(&pi) = id_to_idx.get(parent_id)
            && let Some(parent) = active_rules.get(pi)
        {
            match parent.mode {
                RecolorMode::Colorize => {
                    p.mode = RecolorMode::Colorize;
                    p.target_hue_deg = parent.target_hue_deg;
                    p.target_saturation = parent.target_saturation;
                }
                RecolorMode::Shift => {
                    if let Some(samples) = parent_samples.get(&pi)
                        && let Some((dh, ds, _)) = sample_dominant_hsl(samples)
                    {
                        p.mode = RecolorMode::Colorize;
                        p.target_hue_deg = dh;
                        p.target_saturation = ds;
                    }
                }
            }
        }
        resolved_linked_params.insert(ri, p);
    }

    if !resolved_linked_params.is_empty() {
        for (&slot, plan) in &slot_plans {
            let Some((_, _, orig)) = base_textures.get(&slot) else {
                continue;
            };
            let Some((_, _, dst)) = output_buffers.get_mut(&slot) else {
                continue;
            };
            let total = plan.winner.len();
            for px in 0..total {
                let Some(ri) = plan.winner.get(px).copied().flatten() else {
                    continue;
                };
                let Some(&p) = resolved_linked_params.get(&ri) else {
                    continue;
                };
                let Some(rule) = active_rules.get(ri) else {
                    continue;
                };
                if rule.protect_shared_uv && plan.protected.get(px).copied().unwrap_or(false) {
                    continue;
                }
                let off = px * 4;
                let (Some(&r), Some(&g), Some(&b), Some(&a)) = (
                    orig.get(off),
                    orig.get(off + 1),
                    orig.get(off + 2),
                    orig.get(off + 3),
                ) else {
                    continue;
                };
                if a == 0 {
                    continue;
                }
                if let Some((nr, ng, nb)) = apply_hsl_pixel(r, g, b, p)
                    && let Some(out_px) = dst.get_mut(off..off + 3)
                {
                    out_px.copy_from_slice(&[nr, ng, nb]);
                }
            }
        }
    }

    output_buffers
}

/// Stable cache key covering only state that affects base-texture recoloring.
/// Deliberately excludes `custom_items` so dragging outfits never invalidates recolor buffers.
pub fn recolor_cache_signature(project: &CostumeProject, preview_max_side: Option<u32>) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let payload = serde_json::to_string(&(
        &project.recolor_rules,
        &project.hidden_part_ids,
        &project.hidden_mesh_ids,
        preview_max_side,
    ))
    .unwrap_or_default();
    payload.hash(&mut hasher);
    hasher.finish()
}

pub fn encode_recolored_pngs(
    recolored: &HashMap<usize, (u32, u32, Vec<u8>)>,
) -> Result<HashMap<usize, Vec<u8>>, CoreError> {
    let mut out = HashMap::with_capacity(recolored.len());
    for (&slot, (w, h, rgba)) in recolored {
        let png = encode_rgba_to_png(*w, *h, rgba)?;
        out.insert(slot, png);
    }
    Ok(out)
}
