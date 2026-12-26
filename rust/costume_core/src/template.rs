use std::collections::{HashMap, VecDeque};
use std::fs;

use ayatsuri_core::Puppet;
use ayatsuri_format::model::{Model, flags};
use ayatsuri_import::from_moc3;
use serde::Serialize;

use crate::CoreError;
use crate::atlas::encode_rgba_to_png;
use crate::inspect::{is_non_motion_arm_param, normalize_id, resolve_arm_chain};
use crate::project::AttachTarget;

pub const ZONE_NONE: u8 = 0;
pub const ZONE_HEAD: u8 = 1;
pub const ZONE_UPPER_BODY: u8 = 2;
pub const ZONE_ARM_R: u8 = 3; // Screen-left arm on Live2D front-facing model
pub const ZONE_ARM_L: u8 = 4; // Screen-right arm on Live2D front-facing model
pub const ZONE_SKIRT: u8 = 5;
pub const ZONE_LEG_R: u8 = 6; // Screen-left leg
pub const ZONE_LEG_L: u8 = 7; // Screen-right leg

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArmUnrotateTransform {
    pub apose_center_x: f32,
    pub apose_center_y: f32,
    pub rest_center_x: f32,
    pub rest_center_y: f32,
    pub rot_deg: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct CanonicalTemplateFrame {
    pub image_width: u32,
    pub image_height: u32,
    pub frame_min_x: f32,
    pub frame_min_y: f32,
    pub frame_max_x: f32,
    pub frame_max_y: f32,
    pub model_center_x: f32,
    pub model_min_y: f32,
    pub model_max_y: f32,
    pub pixels_per_unit: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateRenderMeta {
    pub image_width: u32,
    pub image_height: u32,
    pub zone_width: u32,
    pub zone_height: u32,
    pub frame_min_x: f32,
    pub frame_min_y: f32,
    pub frame_max_x: f32,
    pub frame_max_y: f32,
    pub pixels_per_unit: f32,
    pub guide_png_path: String,
    pub zone_map_path: String,
    pub use_a_pose: bool,
    pub a_pose_supported: bool,
    pub arm_r_unrotate: Option<ArmUnrotateTransform>,
    pub arm_l_unrotate: Option<ArmUnrotateTransform>,
}

pub struct RenderedReferenceTemplate {
    pub guide_png_bytes: Vec<u8>,
    pub zone_map: Vec<u8>,
    pub frame: CanonicalTemplateFrame,
    pub zone_width: u32,
    pub zone_height: u32,
    pub use_a_pose: bool,
    pub a_pose_supported: bool,
    pub arm_r_unrotate: Option<ArmUnrotateTransform>,
    pub arm_l_unrotate: Option<ArmUnrotateTransform>,
}

struct LoadedTexture {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl LoadedTexture {
    fn sample_bilinear(&self, u: f32, v: f32) -> [f32; 4] {
        if self.width == 0 || self.height == 0 {
            return [0.0, 0.0, 0.0, 0.0];
        }
        let uc = u.clamp(0.0, 1.0);
        let vc = v.clamp(0.0, 1.0);
        let fx = uc * (self.width.saturating_sub(1)) as f32;
        let fy = vc * (self.height.saturating_sub(1)) as f32;
        let x0 = (fx.floor() as u32).min(self.width.saturating_sub(1));
        let y0 = (fy.floor() as u32).min(self.height.saturating_sub(1));
        let x1 = (x0 + 1).min(self.width.saturating_sub(1));
        let y1 = (y0 + 1).min(self.height.saturating_sub(1));
        let tx = fx - x0 as f32;
        let ty = fy - y0 as f32;

        let p00 = self.pixel_f32(x0, y0);
        let p10 = self.pixel_f32(x1, y0);
        let p01 = self.pixel_f32(x0, y1);
        let p11 = self.pixel_f32(x1, y1);

        let w00 = (1.0 - tx) * (1.0 - ty);
        let w10 = tx * (1.0 - ty);
        let w01 = (1.0 - tx) * ty;
        let w11 = tx * ty;

        [
            p00[0] * w00 + p10[0] * w10 + p01[0] * w01 + p11[0] * w11,
            p00[1] * w00 + p10[1] * w10 + p01[1] * w01 + p11[1] * w11,
            p00[2] * w00 + p10[2] * w10 + p01[2] * w01 + p11[2] * w11,
            p00[3] * w00 + p10[3] * w10 + p01[3] * w01 + p11[3] * w11,
        ]
    }

    fn sample_alpha_nearest(&self, u: f32, v: f32) -> u8 {
        if self.width == 0 || self.height == 0 {
            return 0;
        }
        let x = ((u.clamp(0.0, 1.0) * (self.width.saturating_sub(1)) as f32).round() as u32)
            .min(self.width.saturating_sub(1));
        let y = ((v.clamp(0.0, 1.0) * (self.height.saturating_sub(1)) as f32).round() as u32)
            .min(self.height.saturating_sub(1));
        let off = ((y * self.width + x) * 4 + 3) as usize;
        self.rgba.get(off).copied().unwrap_or(0)
    }

    fn pixel_f32(&self, x: u32, y: u32) -> [f32; 4] {
        let off = ((y * self.width + x) * 4) as usize;
        let r = self.rgba.get(off).copied().unwrap_or(0) as f32 / 255.0;
        let g = self.rgba.get(off + 1).copied().unwrap_or(0) as f32 / 255.0;
        let b = self.rgba.get(off + 2).copied().unwrap_or(0) as f32 / 255.0;
        let a = self.rgba.get(off + 3).copied().unwrap_or(0) as f32 / 255.0;
        [r, g, b, a]
    }
}

struct APosePlan {
    param_overrides: Vec<(usize, f32)>,
    arm_r_unrotate: Option<ArmUnrotateTransform>,
    arm_l_unrotate: Option<ArmUnrotateTransform>,
}

fn deformer_descends_from(model: &Model, start: usize, ancestor: usize) -> bool {
    let mut cur = Some(start);
    for _ in 0..=model.deformers.len() {
        let Some(di) = cur else {
            return false;
        };
        if di == ancestor {
            return true;
        }
        cur = model
            .deformers
            .get(di)
            .and_then(|d| d.parent_deformer.map(|p| p as usize));
    }
    false
}

fn collect_visible_arm_meshes(
    model: &Model,
    rest_puppet: &Puppet,
    top_def: usize,
    arm_part: Option<usize>,
) -> Vec<usize> {
    let mut visible_set = vec![false; model.art_meshes.len()];
    for d in rest_puppet.drawables() {
        if d.opacity > 0.05
            && let Some(slot) = visible_set.get_mut(d.mesh)
        {
            *slot = true;
        }
    }

    let mut meshes = Vec::new();
    for (mi, mesh) in model.art_meshes.iter().enumerate() {
        if !visible_set.get(mi).copied().unwrap_or(false) {
            continue;
        }
        let under_def = mesh
            .parent_deformer
            .is_some_and(|pd| deformer_descends_from(model, pd as usize, top_def));
        let under_part = arm_part.is_some_and(|ap| mesh.parent_part == Some(ap as u32));
        if under_def || under_part {
            meshes.push(mi);
        }
    }
    meshes
}

fn collect_mesh_points(puppet: &Puppet, mesh_indices: &[usize]) -> Vec<(f32, f32)> {
    let mut pts = Vec::new();
    for &mi in mesh_indices {
        let Some(geom) = puppet.mesh_geometry(mi) else {
            continue;
        };
        for pair in geom.positions.chunks_exact(2) {
            if let (Some(&x), Some(&y)) = (pair.first(), pair.get(1)) {
                pts.push((x, y));
            }
        }
    }
    pts
}

fn compute_rigid_2d_apose_to_rest(
    apose_pts: &[(f32, f32)],
    rest_pts: &[(f32, f32)],
) -> Option<ArmUnrotateTransform> {
    let n = apose_pts.len().min(rest_pts.len());
    if n < 3 {
        return None;
    }

    let mut ap_sx = 0.0f64;
    let mut ap_sy = 0.0f64;
    let mut rs_sx = 0.0f64;
    let mut rs_sy = 0.0f64;
    let mut valid_cnt = 0usize;

    for (ap, rs) in apose_pts.iter().zip(rest_pts.iter()) {
        if ap.0.is_finite() && ap.1.is_finite() && rs.0.is_finite() && rs.1.is_finite() {
            ap_sx += ap.0 as f64;
            ap_sy += ap.1 as f64;
            rs_sx += rs.0 as f64;
            rs_sy += rs.1 as f64;
            valid_cnt += 1;
        }
    }
    if valid_cnt < 3 {
        return None;
    }

    let inv_n = 1.0 / valid_cnt as f64;
    let ap_cx = ap_sx * inv_n;
    let ap_cy = ap_sy * inv_n;
    let rs_cx = rs_sx * inv_n;
    let rs_cy = rs_sy * inv_n;

    let mut c = 0.0f64;
    let mut s = 0.0f64;
    for (ap, rs) in apose_pts.iter().zip(rest_pts.iter()) {
        if !(ap.0.is_finite() && ap.1.is_finite() && rs.0.is_finite() && rs.1.is_finite()) {
            continue;
        }
        let ux = ap.0 as f64 - ap_cx;
        let uy = ap.1 as f64 - ap_cy;
        let vx = rs.0 as f64 - rs_cx;
        let vy = rs.1 as f64 - rs_cy;
        c += ux * vx + uy * vy;
        s += ux * vy - uy * vx;
    }

    if c.hypot(s) < 1e-4 {
        return None;
    }

    let rot_deg = s.atan2(c).to_degrees() as f32;
    Some(ArmUnrotateTransform {
        apose_center_x: ap_cx as f32,
        apose_center_y: ap_cy as f32,
        rest_center_x: rs_cx as f32,
        rest_center_y: rs_cy as f32,
        rot_deg,
    })
}

fn solve_single_arm_a_pose(
    model: &Model,
    rest_puppet: &Puppet,
    target: &AttachTarget,
) -> Option<(usize, f32, ArmUnrotateTransform)> {
    let chain = resolve_arm_chain(model, target);
    let top_def = chain.top_deformer?;
    let arm_meshes = collect_visible_arm_meshes(model, rest_puppet, top_def, chain.arm_part);
    if arm_meshes.is_empty() {
        return None;
    }
    let rest_pts = collect_mesh_points(rest_puppet, &arm_meshes);
    if rest_pts.len() < 3 {
        return None;
    }

    let mut candidate_params: Vec<usize> = Vec::new();
    if let Some(def) = model.deformers.get(top_def) {
        for ax in &def.binding.axes {
            let pi = ax.parameter as usize;
            if let Some(param) = model.parameters.get(pi) {
                let norm = normalize_id(&param.id);
                if !is_non_motion_arm_param(&norm)
                    && !norm.contains("position")
                    && !candidate_params.contains(&pi)
                {
                    candidate_params.push(pi);
                }
            }
        }
    }

    // Fallback scan for shoulder rotate parameter if top_def had no direct non-position axis
    if candidate_params.is_empty() {
        let side_tokens: &[&str] = match target {
            AttachTarget::ArmR => &["paramshoulderr", "shoulderr", "paramarmr"],
            AttachTarget::ArmL => &["paramshoulderl", "shoulderl", "paramarml"],
            _ => &[],
        };
        for (pi, param) in model.parameters.iter().enumerate() {
            let norm = normalize_id(&param.id);
            if !is_non_motion_arm_param(&norm)
                && !norm.contains("position")
                && side_tokens.iter().any(|t| norm.contains(t))
                && !candidate_params.contains(&pi)
            {
                candidate_params.push(pi);
            }
        }
    }

    let is_screen_left = matches!(target, AttachTarget::ArmR);
    let mut best: Option<(f32, usize, f32, ArmUnrotateTransform)> = None;

    for pi in candidate_params {
        let Some(param) = model.parameters.get(pi) else {
            continue;
        };
        for extreme in [param.min, param.max] {
            if (extreme - param.default).abs() < 1e-4 {
                continue;
            }
            let mut probe = Puppet::new(model.clone());
            probe.set_value(pi, extreme);
            probe.update();
            let cand_pts = collect_mesh_points(&probe, &arm_meshes);
            let Some(unrot) = compute_rigid_2d_apose_to_rest(&cand_pts, &rest_pts) else {
                continue;
            };
            let dx = unrot.apose_center_x - unrot.rest_center_x;
            let dy = unrot.apose_center_y - unrot.rest_center_y;
            let outward_score = if is_screen_left {
                -dx + 0.35 * -dy
            } else {
                dx + 0.35 * -dy
            };
            let abs_deg = unrot.rot_deg.abs();
            if outward_score <= 1.5 || abs_deg < 3.0 {
                continue;
            }

            // Cap extreme overhead swings to a natural ~42 degree A-pose for clean cloth draping
            let (final_val, final_unrot) = if abs_deg > 48.0 {
                let frac = (42.0 / abs_deg).clamp(0.1, 1.0);
                let dialed = param.default + (extreme - param.default) * frac;
                let mut dialed_probe = Puppet::new(model.clone());
                dialed_probe.set_value(pi, dialed);
                dialed_probe.update();
                let dialed_pts = collect_mesh_points(&dialed_probe, &arm_meshes);
                if let Some(du) = compute_rigid_2d_apose_to_rest(&dialed_pts, &rest_pts) {
                    (dialed, du)
                } else {
                    (extreme, unrot)
                }
            } else {
                (extreme, unrot)
            };

            let replace = match &best {
                None => true,
                Some((prev_score, _, _, _)) => outward_score > *prev_score,
            };
            if replace {
                best = Some((outward_score, pi, final_val, final_unrot));
            }
        }
    }

    best.map(|(_, pi, val, unrot)| (pi, val, unrot))
}

fn compute_a_pose_plan(model: &Model) -> APosePlan {
    let mut rest_puppet = Puppet::new(model.clone());
    rest_puppet.update();

    let mut overrides = Vec::new();
    let arm_r = solve_single_arm_a_pose(model, &rest_puppet, &AttachTarget::ArmR);
    let arm_l = solve_single_arm_a_pose(model, &rest_puppet, &AttachTarget::ArmL);

    if let Some((pi, val, _)) = &arm_r {
        overrides.push((*pi, *val));
    }
    if let Some((pi, val, _)) = &arm_l {
        if !overrides.iter().any(|(existing, _)| existing == pi) {
            overrides.push((*pi, *val));
        }
    }

    APosePlan {
        param_overrides: overrides,
        arm_r_unrotate: arm_r.map(|(_, _, u)| u),
        arm_l_unrotate: arm_l.map(|(_, _, u)| u),
    }
}

pub fn compute_canonical_template_frame_with_params(
    model: &Model,
    param_overrides: &[(usize, f32)],
    out_width: u32,
    out_height: u32,
) -> CanonicalTemplateFrame {
    let safe_w = out_width.clamp(64, 4096);
    let safe_h = out_height.clamp(64, 4096);
    let ppu = if model.canvas.pixels_per_unit > 1e-4 {
        model.canvas.pixels_per_unit
    } else {
        1.0
    };

    let mut puppet = Puppet::new(model.clone());
    for &(pi, val) in param_overrides {
        puppet.set_value(pi, val);
    }
    puppet.update();

    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;
    let mut found_any = false;

    for d in puppet.drawables() {
        if d.opacity <= 0.001 {
            continue;
        }
        let Some(geom) = puppet.mesh_geometry(d.mesh) else {
            continue;
        };
        if geom.indices.is_empty() {
            continue;
        }
        for pair in geom.positions.chunks_exact(2) {
            if let (Some(&x), Some(&y)) = (pair.first(), pair.get(1))
                && x.is_finite()
                && y.is_finite()
            {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
                found_any = true;
            }
        }
    }

    if !found_any || min_x >= max_x || min_y >= max_y {
        let cw = (model.canvas.width / ppu).max(1.0);
        let ch = (model.canvas.height / ppu).max(1.0);
        min_x = -cw * 0.5;
        max_x = cw * 0.5;
        min_y = -ch * 0.5;
        max_y = ch * 0.5;
    }

    let bw = (max_x - min_x).max(1e-3);
    let bh = (max_y - min_y).max(1e-3);
    let cx = (min_x + max_x) * 0.5;
    let cy = (min_y + max_y) * 0.5;

    // Leave generous margins (14% left/right, 7% top/bottom) so hats, wide sleeves,
    // flared skirts, and boots have comfortable room inside the locked template frame.
    let scale_x = (safe_w as f32 * 0.72) / bw;
    let scale_y = (safe_h as f32 * 0.86) / bh;
    let scale = scale_x.min(scale_y).max(1e-4);

    let frame_w = safe_w as f32 / scale;
    let frame_h = safe_h as f32 / scale;

    CanonicalTemplateFrame {
        image_width: safe_w,
        image_height: safe_h,
        frame_min_x: cx - frame_w * 0.5,
        frame_min_y: cy - frame_h * 0.5,
        frame_max_x: cx + frame_w * 0.5,
        frame_max_y: cy + frame_h * 0.5,
        model_center_x: cx,
        model_min_y: min_y,
        model_max_y: max_y,
        pixels_per_unit: ppu,
    }
}

pub fn compute_canonical_template_frame(
    model: &Model,
    out_width: u32,
    out_height: u32,
) -> CanonicalTemplateFrame {
    compute_canonical_template_frame_with_params(model, &[], out_width, out_height)
}

pub fn compute_head_only_template_frame(
    model: &Model,
    out_width: u32,
    out_height: u32,
) -> CanonicalTemplateFrame {
    let safe_w = out_width.clamp(64, 4096);
    let safe_h = out_height.clamp(64, 4096);
    let ppu = if model.canvas.pixels_per_unit > 1e-4 {
        model.canvas.pixels_per_unit
    } else {
        1.0
    };
    let mut puppet = Puppet::new(model.clone());
    puppet.update();

    let head_tokens = [
        "head", "face", "eye", "eyes", "brow", "brows", "eyebrow", "eyebrows", "ear", "ears",
        "earr", "earl", "hair", "fronthair", "sidehair", "backhair", "kami", "bang", "bangs",
        "poni", "ahoge", "neck", "cheek", "mouth", "nose", "mimi", "mayu",
    ];
    let head_excludes = [
        "footwear", "heart", "spear", "gear", "wear", "tear", "beard", "eyewear", "necklace",
    ];
    let mut min_x = f32::MAX;
    let mut min_y = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_y = f32::MIN;
    let mut found_any = false;

    for d in puppet.drawables() {
        if d.opacity <= 0.001 {
            continue;
        }
        let Some(mesh) = model.art_meshes.get(d.mesh) else {
            continue;
        };
        let mt = crate::head_shape::split_tokens(&mesh.id);
        let mut pt = Vec::new();
        let mut cur = mesh.parent_part.map(|p| p as usize);
        let mut hops = 0usize;
        while let Some(pi) = cur
            && hops < 32
        {
            if let Some(p) = model.parts.get(pi) {
                pt.extend(crate::head_shape::split_tokens(&p.id));
                cur = p.parent_part.map(|v| v as usize);
            } else {
                break;
            }
            hops += 1;
        }
        if crate::head_shape::has_token(&mt, &head_excludes)
            || crate::head_shape::has_token(&pt, &head_excludes)
        {
            continue;
        }
        let part_hit = crate::head_shape::has_token(&pt, &head_tokens);
        let mesh_hit = crate::head_shape::has_token(&mt, &head_tokens);
        if !part_hit && !mesh_hit {
            continue;
        }
        let Some(geom) = puppet.mesh_geometry(d.mesh) else {
            continue;
        };
        if geom.indices.is_empty() {
            continue;
        }
        for pair in geom.positions.chunks_exact(2) {
            if let (Some(&x), Some(&y)) = (pair.first(), pair.get(1))
                && x.is_finite()
                && y.is_finite()
            {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
                found_any = true;
            }
        }
    }

    if !found_any || min_x >= max_x || min_y >= max_y {
        return compute_canonical_template_frame(model, out_width, out_height);
    }

    let bw = (max_x - min_x).max(1e-3);
    let bh = (max_y - min_y).max(1e-3);
    let cx = (min_x + max_x) * 0.5;
    let cy = (min_y + max_y) * 0.5;

    // Leave ~14% horizontal and ~10% vertical padding for tall hats, elf ears, and hair buns.
    let scale_x = (safe_w as f32 * 0.72) / bw;
    let scale_y = (safe_h as f32 * 0.80) / bh;
    let scale = scale_x.min(scale_y).max(1e-4);
    let frame_w = safe_w as f32 / scale;
    let frame_h = safe_h as f32 / scale;

    CanonicalTemplateFrame {
        image_width: safe_w,
        image_height: safe_h,
        frame_min_x: cx - frame_w * 0.5,
        frame_min_y: cy - frame_h * 0.5,
        frame_max_x: cx + frame_w * 0.5,
        frame_max_y: cy + frame_h * 0.5,
        model_center_x: cx,
        model_min_y: min_y,
        model_max_y: max_y,
        pixels_per_unit: ppu,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ClassifiedZone {
    Fixed(u8),
    SplitLegByX,
}

fn classify_mesh_zone(
    part_id: Option<&str>,
    mesh_id: &str,
    mesh_cy: f32,
    model_min_y: f32,
    model_max_y: f32,
) -> ClassifiedZone {
    let p_norm = part_id.map(normalize_id).unwrap_or_default();
    let m_norm = normalize_id(mesh_id);
    let combined = format!("{p_norm} {m_norm}");

    let has_any = |s: &str, tokens: &[&str]| tokens.iter().any(|t| s.contains(t));

    let arm_r_tokens = ["armr", "handr", "shoulderr", "rightarm", "righthand", "forearmr", "elbowr", "wristr"];
    let arm_l_tokens = ["arml", "handl", "shoulderl", "leftarm", "lefthand", "forearml", "elbowl", "wristl"];
    let head_tokens = [
        "head", "face", "hair", "eye", "brow", "mouth", "nose", "cheek", "ear", "ahoge",
        "expression", "bang", "ponytail", "hat", "ribbonhead",
    ];
    let leg_tokens = ["foot", "leg", "thigh", "calf", "knee", "ankle", "shoe", "sock", "boot"];
    let skirt_tokens = ["lowerbody", "skirt", "waist", "hip", "pant", "short", "apron"];
    let upper_tokens = [
        "upperbody", "neck", "body", "chest", "torso", "cloth", "dress", "shirt", "vest",
        "collar", "jacket", "coat", "tie",
    ];

    // Check explicit part ID first (most authoritative on Live2D rigs)
    if !p_norm.is_empty() {
        if has_any(&p_norm, &arm_r_tokens) && !has_any(&p_norm, &arm_l_tokens) {
            return ClassifiedZone::Fixed(ZONE_ARM_R);
        }
        if has_any(&p_norm, &arm_l_tokens) && !has_any(&p_norm, &arm_r_tokens) {
            return ClassifiedZone::Fixed(ZONE_ARM_L);
        }
        if has_any(&p_norm, &head_tokens) {
            return ClassifiedZone::Fixed(ZONE_HEAD);
        }
        if has_any(&p_norm, &leg_tokens) {
            return ClassifiedZone::SplitLegByX;
        }
        if has_any(&p_norm, &skirt_tokens) {
            return ClassifiedZone::Fixed(ZONE_SKIRT);
        }
        if has_any(&p_norm, &upper_tokens) {
            return ClassifiedZone::Fixed(ZONE_UPPER_BODY);
        }
    }

    // Fallback to mesh ID tokens
    if has_any(&combined, &arm_r_tokens) && !has_any(&combined, &arm_l_tokens) {
        return ClassifiedZone::Fixed(ZONE_ARM_R);
    }
    if has_any(&combined, &arm_l_tokens) && !has_any(&combined, &arm_r_tokens) {
        return ClassifiedZone::Fixed(ZONE_ARM_L);
    }
    if has_any(&combined, &head_tokens) {
        return ClassifiedZone::Fixed(ZONE_HEAD);
    }
    if has_any(&combined, &leg_tokens) {
        return ClassifiedZone::SplitLegByX;
    }
    if has_any(&combined, &skirt_tokens) {
        return ClassifiedZone::Fixed(ZONE_SKIRT);
    }
    if has_any(&combined, &upper_tokens) {
        return ClassifiedZone::Fixed(ZONE_UPPER_BODY);
    }

    // Geometric vertical fallback when part/mesh names are opaque
    let span = (model_max_y - model_min_y).max(1e-3);
    let ny = ((mesh_cy - model_min_y) / span).clamp(0.0, 1.0);
    if ny < 0.27 {
        ClassifiedZone::Fixed(ZONE_HEAD)
    } else if ny < 0.48 {
        ClassifiedZone::Fixed(ZONE_UPPER_BODY)
    } else if ny < 0.66 {
        ClassifiedZone::Fixed(ZONE_SKIRT)
    } else {
        ClassifiedZone::SplitLegByX
    }
}

fn load_textures(paths: &[String]) -> Vec<Option<LoadedTexture>> {
    paths
        .iter()
        .map(|p| {
            let bytes = fs::read(p).ok()?;
            let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
            let (w, h) = img.dimensions();
            Some(LoadedTexture {
                width: w,
                height: h,
                rgba: img.into_raw(),
            })
        })
        .collect()
}

#[inline]
fn edge_fn(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
    (px - ax) * (by - ay) - (py - ay) * (bx - ax)
}

fn rasterize_mask_triangle(
    mask_buf: &mut [f32],
    width: u32,
    height: u32,
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    uv0: (f32, f32),
    uv1: (f32, f32),
    uv2: (f32, f32),
    tex: &LoadedTexture,
) {
    let area = edge_fn(p0.0, p0.1, p1.0, p1.1, p2.0, p2.1);
    if area.abs() < 1e-4 {
        return;
    }
    let inv_area = 1.0 / area;

    let min_x = p0.0.min(p1.0).min(p2.0).floor().max(0.0) as u32;
    let max_x = p0.0.max(p1.0).max(p2.0).ceil().min(width.saturating_sub(1) as f32) as u32;
    let min_y = p0.1.min(p1.1).min(p2.1).floor().max(0.0) as u32;
    let max_y = p0.1.max(p1.1).max(p2.1).ceil().min(height.saturating_sub(1) as f32) as u32;

    if min_x > max_x || min_y > max_y {
        return;
    }

    let ccw = area > 0.0;
    for y in min_y..=max_y {
        let py = y as f32 + 0.5;
        let row = (y * width) as usize;
        for x in min_x..=max_x {
            let px = x as f32 + 0.5;
            let w0 = edge_fn(p1.0, p1.1, p2.0, p2.1, px, py);
            let w1 = edge_fn(p2.0, p2.1, p0.0, p0.1, px, py);
            let w2 = edge_fn(p0.0, p0.1, p1.0, p1.1, px, py);
            let inside = if ccw {
                w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0
            } else {
                w0 <= 0.0 && w1 <= 0.0 && w2 <= 0.0
            };
            if !inside {
                continue;
            }
            let b0 = w0 * inv_area;
            let b1 = w1 * inv_area;
            let b2 = w2 * inv_area;
            let u = uv0.0 * b0 + uv1.0 * b1 + uv2.0 * b2;
            let v = uv0.1 * b0 + uv1.1 * b1 + uv2.1 * b2;
            let sample = tex.sample_bilinear(u, v);
            let idx = row + x as usize;
            if let Some(dst) = mask_buf.get_mut(idx) {
                *dst = (*dst + sample[3]).clamp(0.0, 1.0);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn rasterize_color_triangle(
    fb: &mut [f32],
    width: u32,
    height: u32,
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    uv0: (f32, f32),
    uv1: (f32, f32),
    uv2: (f32, f32),
    tex: &LoadedTexture,
    opacity: f32,
    blend_mode: u8,
    mask_buf: Option<&[f32]>,
    invert_mask: bool,
) {
    let area = edge_fn(p0.0, p0.1, p1.0, p1.1, p2.0, p2.1);
    if area.abs() < 1e-4 {
        return;
    }
    let inv_area = 1.0 / area;

    let min_x = p0.0.min(p1.0).min(p2.0).floor().max(0.0) as u32;
    let max_x = p0.0.max(p1.0).max(p2.0).ceil().min(width.saturating_sub(1) as f32) as u32;
    let min_y = p0.1.min(p1.1).min(p2.1).floor().max(0.0) as u32;
    let max_y = p0.1.max(p1.1).max(p2.1).ceil().min(height.saturating_sub(1) as f32) as u32;

    if min_x > max_x || min_y > max_y {
        return;
    }

    let ccw = area > 0.0;
    for y in min_y..=max_y {
        let py = y as f32 + 0.5;
        let row = (y * width) as usize;
        for x in min_x..=max_x {
            let px = x as f32 + 0.5;
            let w0 = edge_fn(p1.0, p1.1, p2.0, p2.1, px, py);
            let w1 = edge_fn(p2.0, p2.1, p0.0, p0.1, px, py);
            let w2 = edge_fn(p0.0, p0.1, p1.0, p1.1, px, py);
            let inside = if ccw {
                w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0
            } else {
                w0 <= 0.0 && w1 <= 0.0 && w2 <= 0.0
            };
            if !inside {
                continue;
            }
            let b0 = w0 * inv_area;
            let b1 = w1 * inv_area;
            let b2 = w2 * inv_area;
            let u = uv0.0 * b0 + uv1.0 * b1 + uv2.0 * b2;
            let v = uv0.1 * b0 + uv1.1 * b1 + uv2.1 * b2;
            let sample = tex.sample_bilinear(u, v);

            let pix_idx = row + x as usize;
            let mask_val = match mask_buf {
                Some(mb) => {
                    let m = mb.get(pix_idx).copied().unwrap_or(0.0);
                    if invert_mask { 1.0 - m } else { m }
                }
                None => 1.0,
            };
            let out_a = (sample[3] * opacity * mask_val).clamp(0.0, 1.0);
            if out_a <= 1e-4 {
                continue;
            }

            let fb_off = pix_idx * 4;
            let Some(dst) = fb.get_mut(fb_off..fb_off + 4) else {
                continue;
            };
            let dr = dst.first().copied().unwrap_or(0.0);
            let dg = dst.get(1).copied().unwrap_or(0.0);
            let db = dst.get(2).copied().unwrap_or(0.0);
            let da = dst.get(3).copied().unwrap_or(0.0);

            let (nr, ng, nb, na) = match blend_mode {
                1 => (
                    (dr + sample[0] * out_a).min(1.0),
                    (dg + sample[1] * out_a).min(1.0),
                    (db + sample[2] * out_a).min(1.0),
                    da,
                ),
                2 => {
                    let mr = 1.0 - out_a + sample[0] * out_a;
                    let mg = 1.0 - out_a + sample[1] * out_a;
                    let mb = 1.0 - out_a + sample[2] * out_a;
                    (
                        (dr * mr).clamp(0.0, 1.0),
                        (dg * mg).clamp(0.0, 1.0),
                        (db * mb).clamp(0.0, 1.0),
                        da,
                    )
                }
                _ => {
                    let inv_a = 1.0 - out_a;
                    (
                        sample[0] * out_a + dr * inv_a,
                        sample[1] * out_a + dg * inv_a,
                        sample[2] * out_a + db * inv_a,
                        out_a + da * inv_a,
                    )
                }
            };
            if let Some(slot) = dst.get_mut(0) {
                *slot = nr;
            }
            if let Some(slot) = dst.get_mut(1) {
                *slot = ng;
            }
            if let Some(slot) = dst.get_mut(2) {
                *slot = nb;
            }
            if let Some(slot) = dst.get_mut(3) {
                *slot = na;
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn rasterize_zone_triangle(
    zone_grid: &mut [u8],
    width: u32,
    height: u32,
    p0: (f32, f32),
    p1: (f32, f32),
    p2: (f32, f32),
    uv0: (f32, f32),
    uv1: (f32, f32),
    uv2: (f32, f32),
    tex: Option<&LoadedTexture>,
    zone_rule: ClassifiedZone,
    center_px_x: f32,
) {
    let area = edge_fn(p0.0, p0.1, p1.0, p1.1, p2.0, p2.1);
    if area.abs() < 1e-4 {
        return;
    }
    let inv_area = 1.0 / area;

    let min_x = p0.0.min(p1.0).min(p2.0).floor().max(0.0) as u32;
    let max_x = p0.0.max(p1.0).max(p2.0).ceil().min(width.saturating_sub(1) as f32) as u32;
    let min_y = p0.1.min(p1.1).min(p2.1).floor().max(0.0) as u32;
    let max_y = p0.1.max(p1.1).max(p2.1).ceil().min(height.saturating_sub(1) as f32) as u32;

    if min_x > max_x || min_y > max_y {
        return;
    }

    let ccw = area > 0.0;
    for y in min_y..=max_y {
        let py = y as f32 + 0.5;
        let row = (y * width) as usize;
        for x in min_x..=max_x {
            let px = x as f32 + 0.5;
            let w0 = edge_fn(p1.0, p1.1, p2.0, p2.1, px, py);
            let w1 = edge_fn(p2.0, p2.1, p0.0, p0.1, px, py);
            let w2 = edge_fn(p0.0, p0.1, p1.0, p1.1, px, py);
            let inside = if ccw {
                w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0
            } else {
                w0 <= 0.0 && w1 <= 0.0 && w2 <= 0.0
            };
            if !inside {
                continue;
            }
            if let Some(t) = tex {
                let b0 = w0 * inv_area;
                let b1 = w1 * inv_area;
                let b2 = w2 * inv_area;
                let u = uv0.0 * b0 + uv1.0 * b1 + uv2.0 * b2;
                let v = uv0.1 * b0 + uv1.1 * b1 + uv2.1 * b2;
                if t.sample_alpha_nearest(u, v) < 40 {
                    continue;
                }
            }
            let z = match zone_rule {
                ClassifiedZone::Fixed(v) => v,
                ClassifiedZone::SplitLegByX => {
                    if px < center_px_x {
                        ZONE_LEG_R
                    } else {
                        ZONE_LEG_L
                    }
                }
            };
            let idx = row + x as usize;
            if let Some(slot) = zone_grid.get_mut(idx) {
                *slot = z;
            }
        }
    }
}

/// Multi-source BFS Voronoi expansion so loose clothing outside the base silhouette
/// (hats, wide sleeves, flared skirts, boots) inherits the nearest body-part zone.
pub fn expand_zone_map_voronoi(zone_grid: &mut [u8], width: u32, height: u32) {
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || zone_grid.len() < w * h {
        return;
    }

    let mut queue: VecDeque<(usize, usize, u8)> = VecDeque::new();
    for y in 0..h {
        let row = y * w;
        for x in 0..w {
            let z = zone_grid.get(row + x).copied().unwrap_or(ZONE_NONE);
            if z != ZONE_NONE {
                queue.push_back((x, y, z));
            }
        }
    }

    let dirs: [(isize, isize); 4] = [(-1, 0), (1, 0), (0, -1), (0, 1)];
    while let Some((x, y, z)) = queue.pop_front() {
        for (dx, dy) in dirs {
            let nx = x as isize + dx;
            let ny = y as isize + dy;
            if nx < 0 || ny < 0 || nx >= w as isize || ny >= h as isize {
                continue;
            }
            let ux = nx as usize;
            let uy = ny as usize;
            let idx = uy * w + ux;
            if zone_grid.get(idx).copied().unwrap_or(ZONE_NONE) == ZONE_NONE
                && let Some(slot) = zone_grid.get_mut(idx)
            {
                *slot = z;
                queue.push_back((ux, uy, z));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_reference_template(
    base_moc3: &[u8],
    base_texture_paths: &[String],
    hidden_part_ids: &[String],
    hidden_mesh_ids: &[String],
    out_width: u32,
    out_height: u32,
    zone_width: u32,
    zone_height: u32,
    solid_white_bg: bool,
    use_a_pose: bool,
) -> Result<RenderedReferenceTemplate, CoreError> {
    render_reference_template_with_overrides(
        base_moc3,
        base_texture_paths,
        hidden_part_ids,
        hidden_mesh_ids,
        out_width,
        out_height,
        zone_width,
        zone_height,
        solid_white_bg,
        use_a_pose,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn render_reference_template_with_overrides(
    base_moc3: &[u8],
    base_texture_paths: &[String],
    hidden_part_ids: &[String],
    hidden_mesh_ids: &[String],
    out_width: u32,
    out_height: u32,
    zone_width: u32,
    zone_height: u32,
    solid_white_bg: bool,
    use_a_pose: bool,
    base_texture_overrides: Option<&HashMap<usize, (u32, u32, Vec<u8>)>>,
) -> Result<RenderedReferenceTemplate, CoreError> {
    render_reference_template_with_mode(
        base_moc3,
        base_texture_paths,
        hidden_part_ids,
        hidden_mesh_ids,
        out_width,
        out_height,
        zone_width,
        zone_height,
        solid_white_bg,
        use_a_pose,
        false,
        base_texture_overrides,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn render_reference_template_with_mode(
    base_moc3: &[u8],
    base_texture_paths: &[String],
    hidden_part_ids: &[String],
    hidden_mesh_ids: &[String],
    out_width: u32,
    out_height: u32,
    zone_width: u32,
    zone_height: u32,
    solid_white_bg: bool,
    use_a_pose: bool,
    head_only: bool,
    base_texture_overrides: Option<&HashMap<usize, (u32, u32, Vec<u8>)>>,
) -> Result<RenderedReferenceTemplate, CoreError> {
    let base_model = from_moc3(base_moc3)?;
    render_reference_template_from_model(
        base_model,
        base_texture_paths,
        hidden_part_ids,
        hidden_mesh_ids,
        out_width,
        out_height,
        zone_width,
        zone_height,
        solid_white_bg,
        use_a_pose,
        head_only,
        base_texture_overrides,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn render_reference_template_from_model(
    base_model: Model,
    base_texture_paths: &[String],
    hidden_part_ids: &[String],
    hidden_mesh_ids: &[String],
    out_width: u32,
    out_height: u32,
    zone_width: u32,
    zone_height: u32,
    solid_white_bg: bool,
    use_a_pose: bool,
    head_only: bool,
    base_texture_overrides: Option<&HashMap<usize, (u32, u32, Vec<u8>)>>,
) -> Result<RenderedReferenceTemplate, CoreError> {
    let effective_a_pose = use_a_pose && !head_only;
    let a_pose_plan = if effective_a_pose {
        compute_a_pose_plan(&base_model)
    } else {
        APosePlan {
            param_overrides: Vec::new(),
            arm_r_unrotate: None,
            arm_l_unrotate: None,
        }
    };
    let a_pose_supported = if effective_a_pose {
        a_pose_plan.arm_r_unrotate.is_some() || a_pose_plan.arm_l_unrotate.is_some()
    } else {
        resolve_arm_chain(&base_model, &AttachTarget::ArmR).top_deformer.is_some()
            || resolve_arm_chain(&base_model, &AttachTarget::ArmL).top_deformer.is_some()
    };

    let frame = if head_only {
        compute_head_only_template_frame(&base_model, out_width, out_height)
    } else {
        compute_canonical_template_frame_with_params(
            &base_model,
            &a_pose_plan.param_overrides,
            out_width,
            out_height,
        )
    };
    let safe_w = frame.image_width;
    let safe_h = frame.image_height;
    let safe_zw = zone_width.clamp(64, 512);
    let safe_zh = zone_height.clamp(64, 512);

    let textures: Vec<Option<LoadedTexture>> = match base_texture_overrides {
        Some(overrides) => base_texture_paths
            .iter()
            .enumerate()
            .map(|(slot, p)| {
                if let Some((w, h, raw)) = overrides.get(&slot) {
                    Some(LoadedTexture {
                        width: *w,
                        height: *h,
                        rgba: raw.clone(),
                    })
                } else {
                    let bytes = fs::read(p).ok()?;
                    let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
                    let (w, h) = img.dimensions();
                    Some(LoadedTexture {
                        width: w,
                        height: h,
                        rgba: img.into_raw(),
                    })
                }
            })
            .collect(),
        None => load_textures(base_texture_paths),
    };

    // 1. Render visual reference guide PNG (optionally applying user's hidden parts/meshes and A-pose)
    let mut display_model = base_model.clone();
    if !hidden_part_ids.is_empty() || !hidden_mesh_ids.is_empty() {
        for part in &mut display_model.parts {
            if hidden_part_ids.iter().any(|h| h == &part.id) {
                part.visible = false;
                part.enabled = false;
            }
        }
        for mesh in &mut display_model.art_meshes {
            let parent_hidden = mesh
                .parent_part
                .and_then(|pi| display_model.parts.get(pi as usize))
                .is_some_and(|p| !p.visible || !p.enabled);
            if parent_hidden || hidden_mesh_ids.iter().any(|h| h == &mesh.id) {
                mesh.visible = false;
                mesh.enabled = false;
            }
        }
    }

    let mut display_puppet = Puppet::new(display_model);
    for &(pi, val) in &a_pose_plan.param_overrides {
        display_puppet.set_value(pi, val);
    }
    display_puppet.update();

    let frame_w = (frame.frame_max_x - frame.frame_min_x).max(1e-4);
    let frame_h = (frame.frame_max_y - frame.frame_min_y).max(1e-4);
    let to_guide_px = |mx: f32, my: f32| -> (f32, f32) {
        (
            (mx - frame.frame_min_x) / frame_w * safe_w as f32,
            (my - frame.frame_min_y) / frame_h * safe_h as f32,
        )
    };

    let mut fb = vec![0.0f32; (safe_w * safe_h * 4) as usize];
    let mut mask_buf: Vec<f32> = Vec::new();
    let mut last_mask_key: Vec<u32> = Vec::new();

    let disp_ref = display_puppet.model();
    let drawables: Vec<(usize, f32)> = display_puppet
        .drawables()
        .map(|d| (d.mesh, d.opacity))
        .collect();

    for (mesh_idx, opacity) in drawables {
        if opacity <= 0.001 {
            continue;
        }
        let Some(art) = disp_ref.art_meshes.get(mesh_idx) else {
            continue;
        };
        let Some(tex) = textures.get(art.texture as usize).and_then(|t| t.as_ref()) else {
            continue;
        };
        let Some(geom) = display_puppet.mesh_geometry(mesh_idx) else {
            continue;
        };
        if geom.indices.len() < 3 {
            continue;
        }

        let use_mask = !art.masks.is_empty();
        if use_mask {
            if mask_buf.len() != (safe_w * safe_h) as usize {
                mask_buf.resize((safe_w * safe_h) as usize, 0.0);
            }
            if last_mask_key != art.masks {
                mask_buf.fill(0.0);
                for &m_idx in &art.masks {
                    let Some(m_art) = disp_ref.art_meshes.get(m_idx as usize) else {
                        continue;
                    };
                    let Some(m_tex) = textures.get(m_art.texture as usize).and_then(|t| t.as_ref())
                    else {
                        continue;
                    };
                    let Some(m_geom) = display_puppet.mesh_geometry(m_idx as usize) else {
                        continue;
                    };
                    for tri in m_geom.indices.chunks_exact(3) {
                        let i0 = tri.first().copied().unwrap_or(0) as usize;
                        let i1 = tri.get(1).copied().unwrap_or(0) as usize;
                        let i2 = tri.get(2).copied().unwrap_or(0) as usize;
                        let (Some(&x0), Some(&y0)) =
                            (m_geom.positions.get(i0 * 2), m_geom.positions.get(i0 * 2 + 1))
                        else {
                            continue;
                        };
                        let (Some(&x1), Some(&y1)) =
                            (m_geom.positions.get(i1 * 2), m_geom.positions.get(i1 * 2 + 1))
                        else {
                            continue;
                        };
                        let (Some(&x2), Some(&y2)) =
                            (m_geom.positions.get(i2 * 2), m_geom.positions.get(i2 * 2 + 1))
                        else {
                            continue;
                        };
                        let uv0 = (
                            m_geom.uvs.get(i0 * 2).copied().unwrap_or(0.0),
                            m_geom.uvs.get(i0 * 2 + 1).copied().unwrap_or(0.0),
                        );
                        let uv1 = (
                            m_geom.uvs.get(i1 * 2).copied().unwrap_or(0.0),
                            m_geom.uvs.get(i1 * 2 + 1).copied().unwrap_or(0.0),
                        );
                        let uv2 = (
                            m_geom.uvs.get(i2 * 2).copied().unwrap_or(0.0),
                            m_geom.uvs.get(i2 * 2 + 1).copied().unwrap_or(0.0),
                        );
                        rasterize_mask_triangle(
                            &mut mask_buf,
                            safe_w,
                            safe_h,
                            to_guide_px(x0, y0),
                            to_guide_px(x1, y1),
                            to_guide_px(x2, y2),
                            uv0,
                            uv1,
                            uv2,
                            m_tex,
                        );
                    }
                }
                last_mask_key = art.masks.clone();
            }
        }

        let blend_mode = if art.flags & flags::BLEND_ADDITIVE != 0 {
            1
        } else if art.flags & flags::BLEND_MULTIPLICATIVE != 0 {
            2
        } else {
            0
        };
        let invert_mask = art.flags & flags::INVERTED_MASK != 0;
        let active_mask = if use_mask {
            Some(mask_buf.as_slice())
        } else {
            None
        };

        for tri in geom.indices.chunks_exact(3) {
            let i0 = tri.first().copied().unwrap_or(0) as usize;
            let i1 = tri.get(1).copied().unwrap_or(0) as usize;
            let i2 = tri.get(2).copied().unwrap_or(0) as usize;
            let (Some(&x0), Some(&y0)) =
                (geom.positions.get(i0 * 2), geom.positions.get(i0 * 2 + 1))
            else {
                continue;
            };
            let (Some(&x1), Some(&y1)) =
                (geom.positions.get(i1 * 2), geom.positions.get(i1 * 2 + 1))
            else {
                continue;
            };
            let (Some(&x2), Some(&y2)) =
                (geom.positions.get(i2 * 2), geom.positions.get(i2 * 2 + 1))
            else {
                continue;
            };
            let uv0 = (
                geom.uvs.get(i0 * 2).copied().unwrap_or(0.0),
                geom.uvs.get(i0 * 2 + 1).copied().unwrap_or(0.0),
            );
            let uv1 = (
                geom.uvs.get(i1 * 2).copied().unwrap_or(0.0),
                geom.uvs.get(i1 * 2 + 1).copied().unwrap_or(0.0),
            );
            let uv2 = (
                geom.uvs.get(i2 * 2).copied().unwrap_or(0.0),
                geom.uvs.get(i2 * 2 + 1).copied().unwrap_or(0.0),
            );
            rasterize_color_triangle(
                &mut fb,
                safe_w,
                safe_h,
                to_guide_px(x0, y0),
                to_guide_px(x1, y1),
                to_guide_px(x2, y2),
                uv0,
                uv1,
                uv2,
                tex,
                opacity.clamp(0.0, 1.0),
                blend_mode,
                active_mask,
                invert_mask,
            );
        }
    }

    let mut out_rgba = vec![0u8; (safe_w * safe_h * 4) as usize];
    for (src, dst) in fb.chunks_exact(4).zip(out_rgba.chunks_exact_mut(4)) {
        let r_p = src.first().copied().unwrap_or(0.0).clamp(0.0, 1.0);
        let g_p = src.get(1).copied().unwrap_or(0.0).clamp(0.0, 1.0);
        let b_p = src.get(2).copied().unwrap_or(0.0).clamp(0.0, 1.0);
        let a = src.get(3).copied().unwrap_or(0.0).clamp(0.0, 1.0);
        let (r_out, g_out, b_out, a_out) = if solid_white_bg {
            let inv = 1.0 - a;
            (r_p + inv, g_p + inv, b_p + inv, 1.0)
        } else if a > 1e-4 {
            ((r_p / a).clamp(0.0, 1.0), (g_p / a).clamp(0.0, 1.0), (b_p / a).clamp(0.0, 1.0), a)
        } else {
            (0.0, 0.0, 0.0, 0.0)
        };
        if let Some(s) = dst.get_mut(0) {
            *s = (r_out * 255.0).round() as u8;
        }
        if let Some(s) = dst.get_mut(1) {
            *s = (g_out * 255.0).round() as u8;
        }
        if let Some(s) = dst.get_mut(2) {
            *s = (b_out * 255.0).round() as u8;
        }
        if let Some(s) = dst.get_mut(3) {
            *s = (a_out * 255.0).round() as u8;
        }
    }

    let guide_png_bytes = encode_rgba_to_png(safe_w, safe_h, &out_rgba)?;

    // 2. Rasterize body-part zone map from the FULL unmodified base model (in matching pose!)
    let mut base_puppet = Puppet::new(base_model);
    for &(pi, val) in &a_pose_plan.param_overrides {
        base_puppet.set_value(pi, val);
    }
    base_puppet.update();
    let base_ref = base_puppet.model();
    let to_zone_px = |mx: f32, my: f32| -> (f32, f32) {
        (
            (mx - frame.frame_min_x) / frame_w * safe_zw as f32,
            (my - frame.frame_min_y) / frame_h * safe_zh as f32,
        )
    };
    let center_px_x = (frame.model_center_x - frame.frame_min_x) / frame_w * safe_zw as f32;

    let mut zone_map = vec![ZONE_NONE; (safe_zw * safe_zh) as usize];
    let base_drawables: Vec<(usize, f32)> = base_puppet
        .drawables()
        .map(|d| (d.mesh, d.opacity))
        .collect();

    for (mesh_idx, opacity) in base_drawables {
        if opacity <= 0.05 {
            continue;
        }
        let Some(art) = base_ref.art_meshes.get(mesh_idx) else {
            continue;
        };
        let Some(geom) = base_puppet.mesh_geometry(mesh_idx) else {
            continue;
        };
        if geom.indices.len() < 3 {
            continue;
        }
        let mut sum_y = 0.0f32;
        let mut cnt = 0usize;
        for pair in geom.positions.chunks_exact(2) {
            if let Some(&y) = pair.get(1)
                && y.is_finite()
            {
                sum_y += y;
                cnt += 1;
            }
        }
        let mesh_cy = if cnt > 0 { sum_y / cnt as f32 } else { 0.0 };
        let part_id = art
            .parent_part
            .and_then(|pi| base_ref.parts.get(pi as usize))
            .map(|p| p.id.as_str());
        let zone_rule = classify_mesh_zone(
            part_id,
            &art.id,
            mesh_cy,
            frame.model_min_y,
            frame.model_max_y,
        );
        let tex = textures.get(art.texture as usize).and_then(|t| t.as_ref());

        for tri in geom.indices.chunks_exact(3) {
            let i0 = tri.first().copied().unwrap_or(0) as usize;
            let i1 = tri.get(1).copied().unwrap_or(0) as usize;
            let i2 = tri.get(2).copied().unwrap_or(0) as usize;
            let (Some(&x0), Some(&y0)) =
                (geom.positions.get(i0 * 2), geom.positions.get(i0 * 2 + 1))
            else {
                continue;
            };
            let (Some(&x1), Some(&y1)) =
                (geom.positions.get(i1 * 2), geom.positions.get(i1 * 2 + 1))
            else {
                continue;
            };
            let (Some(&x2), Some(&y2)) =
                (geom.positions.get(i2 * 2), geom.positions.get(i2 * 2 + 1))
            else {
                continue;
            };
            let uv0 = (
                geom.uvs.get(i0 * 2).copied().unwrap_or(0.0),
                geom.uvs.get(i0 * 2 + 1).copied().unwrap_or(0.0),
            );
            let uv1 = (
                geom.uvs.get(i1 * 2).copied().unwrap_or(0.0),
                geom.uvs.get(i1 * 2 + 1).copied().unwrap_or(0.0),
            );
            let uv2 = (
                geom.uvs.get(i2 * 2).copied().unwrap_or(0.0),
                geom.uvs.get(i2 * 2 + 1).copied().unwrap_or(0.0),
            );
            rasterize_zone_triangle(
                &mut zone_map,
                safe_zw,
                safe_zh,
                to_zone_px(x0, y0),
                to_zone_px(x1, y1),
                to_zone_px(x2, y2),
                uv0,
                uv1,
                uv2,
                tex,
                zone_rule,
                center_px_x,
            );
        }
    }

    expand_zone_map_voronoi(&mut zone_map, safe_zw, safe_zh);

    Ok(RenderedReferenceTemplate {
        guide_png_bytes,
        zone_map,
        frame,
        zone_width: safe_zw,
        zone_height: safe_zh,
        use_a_pose: effective_a_pose && a_pose_supported,
        a_pose_supported,
        arm_r_unrotate: a_pose_plan.arm_r_unrotate,
        arm_l_unrotate: a_pose_plan.arm_l_unrotate,
    })
}
