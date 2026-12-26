use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

use ayatsuri_core::Puppet;
use ayatsuri_format::model::{ArtMesh, Model};
use serde::{Deserialize, Serialize};

use crate::CoreError;
use crate::atlas::encode_rgba_to_png;
use crate::project::{CostumeProject, RecolorMode, RecolorPresetKind, RecolorRule, ScreenSide};

const NO_RULE: u32 = u32::MAX;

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

/// Splits identifiers on non-alphanumeric separators and camelCase boundaries (e.g. `PartEyeLayer` -> `["part", "eye", "layer"]`).
fn split_ident_tokens(raw: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut prev_is_lower_or_digit = false;
    let chars: Vec<char> = raw.chars().collect();
    for (idx, &ch) in chars.iter().enumerate() {
        if !ch.is_ascii_alphanumeric() {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
            prev_is_lower_or_digit = false;
            continue;
        }
        let next_is_lower = chars.get(idx + 1).is_some_and(|c| c.is_ascii_lowercase());
        if ch.is_ascii_uppercase()
            && !current.is_empty()
            && (prev_is_lower_or_digit || next_is_lower)
        {
            tokens.push(std::mem::take(&mut current));
        }
        current.push(ch.to_ascii_lowercase());
        prev_is_lower_or_digit = ch.is_ascii_lowercase() || ch.is_ascii_digit();
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn has_any(text: &str, tokens: &[&str]) -> bool {
    tokens.iter().any(|t| text.contains(t))
}

fn has_any_token(tokens: &[String], needles: &[&str]) -> bool {
    tokens.iter().any(|tok| needles.contains(&tok.as_str()))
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

fn part_ancestor_tokens(model: &Model, start_part: Option<u32>) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = start_part.map(|p| p as usize);
    let mut hops = 0usize;
    while let Some(pi) = cur
        && hops < 32
    {
        if let Some(p) = model.parts.get(pi) {
            out.extend(split_ident_tokens(&p.id));
            cur = p.parent_part.map(|v| v as usize);
        } else {
            break;
        }
        hops += 1;
    }
    out
}

fn detect_side_token(raw: &str) -> Option<ScreenSide> {
    let tokens = split_ident_tokens(raw);
    let has_r = has_any_token(&tokens, &["r", "right", "eyer", "righteye", "rightiris"]);
    let has_l = has_any_token(&tokens, &["l", "left", "eyel", "lefteye", "leftiris"]);
    if has_r && !has_l {
        // Live2D rig convention: R (character right) = LEFT_SCREEN.
        return Some(ScreenSide::LeftScreen);
    }
    if has_l && !has_r {
        // Live2D rig convention: L (character left) = RIGHT_SCREEN.
        return Some(ScreenSide::RightScreen);
    }
    let norm = norm_id(raw);
    let has_pair_r = has_any(&norm, &["righteye", "rightiris"]);
    let has_pair_l = has_any(&norm, &["lefteye", "leftiris"]);
    if has_pair_r && !has_pair_l {
        return Some(ScreenSide::LeftScreen);
    }
    if has_pair_l && !has_pair_r {
        return Some(ScreenSide::RightScreen);
    }
    None
}

fn compute_head_center_x(model: &Model, puppet: &Puppet) -> f32 {
    let mut primary_sum = 0.0f64;
    let mut primary_count = 0usize;
    let mut fallback_sum = 0.0f64;
    let mut fallback_count = 0usize;
    for (mi, mesh) in model.art_meshes.iter().enumerate() {
        let chain = part_ancestor_chain_norm(model, mesh.parent_part);
        let mn = norm_id(&mesh.id);
        let is_asymmetric_hair_acc =
            has_any(&mn, &["hair", "ponytail", "ahoge", "ribbon", "acc", "pin", "flower"])
                || chain
                    .iter()
                    .any(|p| has_any(p, &["hair", "ponytail", "ribbon", "acc"]));
        if is_asymmetric_hair_acc {
            continue;
        }
        let is_primary = has_any(&mn, &["face", "eye", "brow"])
            || chain.iter().any(|p| has_any(p, &["face", "eye", "brow"]));
        let is_fallback = has_any(&mn, &["head"]) || chain.iter().any(|p| has_any(p, &["head"]));
        if !is_primary && !is_fallback {
            continue;
        }
        if let Some(geom) = puppet.mesh_geometry(mi) {
            for pair in geom.positions.chunks_exact(2) {
                if let Some(&x) = pair.first()
                    && x.is_finite()
                {
                    if is_primary {
                        primary_sum += x as f64;
                        primary_count += 1;
                    }
                    fallback_sum += x as f64;
                    fallback_count += 1;
                }
            }
        }
    }
    if primary_count > 0 {
        (primary_sum / primary_count as f64) as f32
    } else if fallback_count > 0 {
        (fallback_sum / fallback_count as f64) as f32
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
    let hair_exc_substr = ["ribbon", "ornament", "flower", "hairpin", "hairclip", "hairband"];
    let hair_exc_tokens = ["pin", "clip", "band", "acc", "hat", "star", "bow"];
    let eye_mesh_inc = ["iris", "pupil", "eyeball", "hitomi", "doukou"];
    let eye_part_inc_tokens = [
        "eye", "eyes", "eyer", "eyel", "lefteye", "righteye", "eyeball", "iris", "pupil", "hitomi",
    ];
    let eye_part_exc_tokens = [
        "brow",
        "brows",
        "eyebrow",
        "eyebrows",
        "mayu",
        "lash",
        "lashes",
        "eyelash",
        "eyelashes",
        "matsuge",
        "white",
        "sclera",
        "shirome",
        "highlight",
        "kira",
        "shine",
        "glint",
        "eyewear",
        "lid",
        "eyelid",
        "mabuta",
        "tear",
        "eyetear",
        "namida",
        "eyeshadow",
    ];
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
        "tear", "sweat", "nail", "acc", "hat", "bag", "outfit", "coat", "jacket", "pant",
        "glove", "collar", "tie", "button", "boot", "stocking", "tight", "sandal", "apron",
        "frill", "lace", "bow", "necklace", "choker", "earring", "earphone", "earmuff", "headphone",
        "pierce", "headgear", "headband",
    ];
    let skin_exc_tokens = ["pin", "clip", "beard"];
    let head_non_skin_part_tokens = [
        "eye", "eyes", "brow", "brows", "eyebrow", "eyebrows", "mouth", "cheek", "blush", "hair",
        "fronthair", "sidehair", "backhair", "kami", "bang", "bangs", "poni", "ahoge", "ribbon",
        "hat", "acc", "expression", "tear", "sweat", "earring", "earrings", "earphone", "earmuff",
        "headgear", "headband", "headphone", "pin", "clip", "flower", "ornament", "lip", "teeth",
        "tongue",
    ];

    let mut out = RecolorSuggestions::default();
    let mut combined_eye_seen = false;

    for (mi, mesh) in model.art_meshes.iter().enumerate() {
        if !is_mesh_active_in_any_keyform(mesh) {
            continue;
        }
        let mn = norm_id(&mesh.id);
        let mesh_tokens = split_ident_tokens(&mesh.id);
        let chain = part_ancestor_chain_norm(model, mesh.parent_part);
        let chain_tokens = part_ancestor_tokens(model, mesh.parent_part);
        let in_part = |tokens: &[&str]| chain.iter().any(|p| has_any(p, tokens));

        // HAIR
        let is_hair_exc =
            has_any(&mn, &hair_exc_substr) || has_any_token(&mesh_tokens, &hair_exc_tokens);
        if (has_any(&mn, &hair_inc) || in_part(&hair_inc)) && !is_hair_exc {
            out.hair.mesh_ids.push(mesh.id.clone());
        }

        // BROWS
        if has_any(&mn, &brow_inc) || in_part(&brow_inc) {
            out.brows.mesh_ids.push(mesh.id.clone());
        }

        // EYES (iris/pupil only, excluding sclera, lashes, highlights, shadows, brows)
        let matches_eye = (has_any(&mn, &eye_mesh_inc)
            || has_any_token(&chain_tokens, &eye_part_inc_tokens))
            && !has_any_token(&chain_tokens, &eye_part_exc_tokens);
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
                    out.eye_left_screen.mesh_ids.push(mesh.id.clone());
                    out.eye_right_screen.mesh_ids.push(mesh.id.clone());
                    combined_eye_seen = true;
                }
            }
        }

        // SKIN (includes PartHead face/ears/forehead shadow and separate PartEar* when not nested under eyes/hair/cheek/gear)
        let explicit_skin = has_any(&mn, &["skin", "hada"]);
        let in_head_skin = has_any_token(&chain_tokens, &["head"])
            && !has_any_token(&chain_tokens, &head_non_skin_part_tokens);
        let in_ear_skin = has_any_token(&chain_tokens, &["ear", "ears", "earr", "earl", "mimi"])
            && !has_any_token(&chain_tokens, &head_non_skin_part_tokens);
        let is_skin_exc =
            has_any(&mn, &skin_exc) || has_any_token(&mesh_tokens, &skin_exc_tokens);
        if (explicit_skin || in_part(&skin_part_inc) || in_head_skin || in_ear_skin) && !is_skin_exc {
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

/// O(1)-memory streaming accumulator for order-independent circular hue mean and median S/L.
struct HslHistogram {
    sin_sum: f64,
    cos_sum: f64,
    sat_bins: [u64; 256],
    light_bins: [u64; 256],
    count: u64,
}

impl Default for HslHistogram {
    fn default() -> Self {
        Self {
            sin_sum: 0.0,
            cos_sum: 0.0,
            sat_bins: [0u64; 256],
            light_bins: [0u64; 256],
            count: 0,
        }
    }
}

impl HslHistogram {
    fn push_rgb(&mut self, r: u8, g: u8, b: u8) {
        let (h, s, l) = rgb_to_hsl(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
        let weight = (s as f64).max(0.05);
        let rad = (h as f64).to_radians();
        self.sin_sum += rad.sin() * weight;
        self.cos_sum += rad.cos() * weight;
        let sb = (s * 255.0).round().clamp(0.0, 255.0) as usize;
        let lb = (l * 255.0).round().clamp(0.0, 255.0) as usize;
        if let Some(cell) = self.sat_bins.get_mut(sb) {
            *cell += 1;
        }
        if let Some(cell) = self.light_bins.get_mut(lb) {
            *cell += 1;
        }
        self.count += 1;
    }

    fn median_of(bins: &[u64; 256], total: u64) -> f32 {
        let target = total / 2;
        let mut acc = 0u64;
        for (i, &c) in bins.iter().enumerate() {
            acc += c;
            if acc > target {
                return i as f32 / 255.0;
            }
        }
        0.5
    }

    fn finalize(&self) -> Option<(f32, f32, f32)> {
        if self.count == 0 {
            return None;
        }
        let hue = if self.sin_sum.abs() <= 1e-9 && self.cos_sum.abs() <= 1e-9 {
            0.0
        } else {
            (self.sin_sum.atan2(self.cos_sum).to_degrees() as f32).rem_euclid(360.0)
        };
        let sat = Self::median_of(&self.sat_bins, self.count);
        let light = Self::median_of(&self.light_bins, self.count);
        Some((hue, sat, light))
    }
}

/// Estimate dominant HSL using circular mean for hue and median for saturation/lightness.
pub fn sample_dominant_hsl(pixels: &[(u8, u8, u8)]) -> Option<(f32, f32, f32)> {
    let mut hist = HslHistogram::default();
    for &(r, g, b) in pixels {
        hist.push_rgb(r, g, b);
    }
    hist.finalize()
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
/// Returns only texture slots where at least one pixel actually changed.
pub fn recolor_textures_rgba(
    model: &Model,
    project: &CostumeProject,
    base_textures: &HashMap<usize, (u32, u32, Vec<u8>)>,
) -> HashMap<usize, (u32, u32, Vec<u8>)> {
    let borrowed: HashMap<usize, &(u32, u32, Vec<u8>)> =
        base_textures.iter().map(|(&k, v)| (k, v)).collect();
    recolor_textures_rgba_with_stats(model, project, &borrowed).0
}

/// Same as `recolor_textures_rgba`, borrowing base texture buffers (avoiding full-atlas clones)
/// and returning each rule's deterministic dominant HSL across all covered pixels.
pub fn recolor_textures_rgba_with_stats(
    model: &Model,
    project: &CostumeProject,
    base_textures: &HashMap<usize, &(u32, u32, Vec<u8>)>,
) -> (
    HashMap<usize, (u32, u32, Vec<u8>)>,
    HashMap<String, (f32, f32, f32)>,
) {
    let active_rules: Vec<&RecolorRule> = project
        .recolor_rules
        .iter()
        .filter(|r| r.enabled)
        .collect();
    if active_rules.is_empty() || base_textures.is_empty() {
        return (HashMap::new(), HashMap::new());
    }

    let mut puppet = Puppet::new(model.clone());
    puppet.update();
    let head_cx = compute_head_center_x(model, &puppet);
    let (_hidden_parts, hidden_meshes) =
        collect_hidden_sets(model, &project.hidden_part_ids, &project.hidden_mesh_ids);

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
        return (HashMap::new(), HashMap::new());
    }

    // Compact 4 bytes/px ownership buffer (NO_RULE sentinel) to keep peak RAM bounded on 4096x4096 atlases.
    struct SlotPlan {
        width: u32,
        height: u32,
        winner: Vec<u32>,
        protected: Vec<bool>,
    }

    let mut slot_plans: HashMap<usize, SlotPlan> = HashMap::new();
    for &slot in &active_slots {
        let Some(&(w, h, _)) = base_textures.get(&slot) else {
            continue;
        };
        let total = (*w as usize).saturating_mul(*h as usize);
        if total == 0 {
            continue;
        }
        let mut winner: Vec<u32> = vec![NO_RULE; total];
        let mut protected: Vec<bool> = vec![false; total];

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

        for (ri, rule) in active_rules.iter().enumerate() {
            let Some(mesh_indices) = rule_meshes.get(ri) else {
                continue;
            };
            let ri_u32 = ri as u32;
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
                        *cell = ri_u32;
                    }
                });
            }
        }

        let max_expand = active_rules
            .iter()
            .map(|r| r.edge_expand_px.min(2))
            .max()
            .unwrap_or(0);
        if max_expand > 0 {
            let w_usize = *w as usize;
            let h_usize = *h as usize;
            let mut snapshot = vec![NO_RULE; total];
            for step in 1..=max_expand {
                snapshot.copy_from_slice(&winner);
                for y in 0..h_usize {
                    for x in 0..w_usize {
                        let px = y * w_usize + x;
                        if snapshot.get(px).copied().unwrap_or(NO_RULE) != NO_RULE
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
                        let mut chosen: Option<u32> = None;
                        for n in neighbors.into_iter().flatten() {
                            if let Some(&ri_u32) = snapshot.get(n)
                                && ri_u32 != NO_RULE
                                && active_rules
                                    .get(ri_u32 as usize)
                                    .is_some_and(|r| r.edge_expand_px.min(2) >= step)
                            {
                                chosen = Some(match chosen {
                                    Some(prev) => prev.max(ri_u32),
                                    None => ri_u32,
                                });
                            }
                        }
                        if let Some(ri_u32) = chosen
                            && let Some(cell) = winner.get_mut(px)
                        {
                            *cell = ri_u32;
                        }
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
    let mut slot_changed: HashMap<usize, bool> = HashMap::new();
    for (&slot, plan) in &slot_plans {
        if let Some(&(_, _, orig)) = base_textures.get(&slot) {
            output_buffers.insert(slot, (plan.width, plan.height, orig.clone()));
            slot_changed.insert(slot, false);
        }
    }

    // Pass 1: apply non-linked rules and accumulate exact streaming dominant HSL per rule.
    let mut rule_histograms: Vec<HslHistogram> =
        (0..active_rules.len()).map(|_| HslHistogram::default()).collect();
    for (&slot, plan) in &slot_plans {
        let Some(&(_, _, orig)) = base_textures.get(&slot) else {
            continue;
        };
        let Some((_, _, dst)) = output_buffers.get_mut(&slot) else {
            continue;
        };
        let mut changed_any = false;
        let total = plan.winner.len();
        for px in 0..total {
            let Some(&ri_u32) = plan.winner.get(px) else {
                continue;
            };
            if ri_u32 == NO_RULE {
                continue;
            }
            let ri = ri_u32 as usize;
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
                if (nr, ng, nb) != (r, g, b) {
                    changed_any = true;
                    if let Some(out_px) = dst.get_mut(off..off + 3) {
                        out_px.copy_from_slice(&[nr, ng, nb]);
                    }
                }
                if let Some(hist) = rule_histograms.get_mut(ri) {
                    hist.push_rgb(nr, ng, nb);
                }
            }
        }
        if changed_any {
            slot_changed.insert(slot, true);
        }
    }

    let mut dominant_by_id: HashMap<String, (f32, f32, f32)> = HashMap::new();
    for (ri, rule) in active_rules.iter().enumerate() {
        if let Some(hist) = rule_histograms.get(ri)
            && let Some(hsl) = hist.finalize()
        {
            dominant_by_id.insert(rule.id.clone(), hsl);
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
                    if let Some(&(dh, ds, _)) = rule_histograms.get(pi).and_then(|_| dominant_by_id.get(&parent.id)) {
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
            let Some(&(_, _, orig)) = base_textures.get(&slot) else {
                continue;
            };
            let Some((_, _, dst)) = output_buffers.get_mut(&slot) else {
                continue;
            };
            let mut changed_any = false;
            let total = plan.winner.len();
            for px in 0..total {
                let Some(&ri_u32) = plan.winner.get(px) else {
                    continue;
                };
                if ri_u32 == NO_RULE {
                    continue;
                }
                let ri = ri_u32 as usize;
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
                    && (nr, ng, nb) != (r, g, b)
                {
                    changed_any = true;
                    if let Some(out_px) = dst.get_mut(off..off + 3) {
                        out_px.copy_from_slice(&[nr, ng, nb]);
                    }
                }
            }
            if changed_any {
                slot_changed.insert(slot, true);
            }
        }
    }

    // Drop slots with 0 changed pixels so exports copy untouched textures verbatim.
    output_buffers.retain(|slot, _| slot_changed.get(slot).copied().unwrap_or(false));
    (output_buffers, dominant_by_id)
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

/// Stable cache key for geometry, hidden parts, custom items, and atlas size (excludes `recolor_rules`).
pub fn geometry_cache_signature(project: &CostumeProject) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let payload = serde_json::to_string(&(
        &project.hidden_part_ids,
        &project.hidden_mesh_ids,
        &project.custom_items,
        &project.head_shape,
        project.max_atlas_size,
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
