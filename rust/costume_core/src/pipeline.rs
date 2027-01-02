use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use ayatsuri_core::{Puppet, automesh};
use ayatsuri_core::edit::{self, Child};
use ayatsuri_format::model::{
    AlphaBlend, ArtMesh, Binding, BindingAxis, Blend, ColorBlend, DeformerKind, Model, Parameter,
    Part, PhysicsGroup, PhysicsInput, PhysicsIo, PhysicsNode, PhysicsOutput, PhysicsRange,
    PhysicsRig, flags,
};
use ayatsuri_import::{ExportVersion, from_moc3, from_physics3, to_moc3, to_physics3};
use serde::Serialize;
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

use crate::CoreError;
use crate::atlas::{AtlasInput, decode_and_normalize_image, pack_atlas};
use crate::inspect::{
    is_non_motion_arm_param, normalize_id, resolve_anchor_with_custom, resolve_arm_chain,
    resolve_leg_chain,
};
use crate::project::{
    AttachTarget, CostumeItem, CostumeProject, DrawAnchorSide, ItemBlendMode, MeshPreset,
    PhysicsSwayPreset,
};

#[derive(Debug, Clone)]
pub struct ModifiedBundle {
    pub model: Model,
    pub base_texture_count: usize,
    pub atlas_pages_png: Vec<Vec<u8>>,
    pub custom_physics_groups: Vec<PhysicsGroup>,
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
    let min_side = w.min(h).max(1) as f32;
    let max_side = w.max(h).max(1) as f32;
    let area = (w as f32 * h as f32).max(1.0);

    let (base_spacing, target_min_div, target_max_div, max_verts_budget) = match preset {
        MeshPreset::Light => (72.0f32, 3.0f32, 6.0f32, 260.0f32),
        MeshPreset::Standard => (40.0f32, 5.0f32, 12.0f32, 520.0f32),
        MeshPreset::Dense => (22.0f32, 8.0f32, 20.0f32, 950.0f32),
    };

    let adaptive_cap = (min_side / target_min_div)
        .min(max_side / target_max_div)
        .max(8.0);
    let budget_floor = (area / max_verts_budget).sqrt().max(8.0);
    let spacing = base_spacing.min(adaptive_cap).max(budget_floor);
    let outline = spacing;
    let inner = spacing;

    let margin = (min_side * 0.06).clamp(3.0, 12.0);
    automesh::Params {
        outline_spacing: outline,
        inner_spacing: inner,
        margin,
        inner_margin: margin,
        min_margin: (margin * 0.35).max(2.0),
        min_points: 12,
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

struct ResolvedDrawOrder {
    draw_order: f32,
    beside: Option<String>,
    insert_before_beside: bool,
    anchored_to_mesh: bool,
}

fn find_mesh_draw_group_pos(model: &Model, mesh_idx: usize) -> Option<(usize, usize)> {
    let target = mesh_idx as u32;
    for (gi, g) in model.draw_groups.iter().enumerate() {
        for (ii, it) in g.items.iter().enumerate() {
            if !it.part && it.object == target {
                return Some((gi, ii));
            }
        }
    }
    None
}

fn move_mesh_before_beside_in_draw_groups(model: &mut Model, new_mesh_idx: usize, beside_id: &str) {
    let Some(beside_idx) = model.art_meshes.iter().position(|m| m.id == beside_id) else {
        return;
    };
    let new_obj = new_mesh_idx as u32;
    let beside_obj = beside_idx as u32;
    for g in &mut model.draw_groups {
        let new_pos = g
            .items
            .iter()
            .position(|it| !it.part && it.object == new_obj);
        let beside_pos = g
            .items
            .iter()
            .position(|it| !it.part && it.object == beside_obj);
        if let (Some(np), Some(bp)) = (new_pos, beside_pos)
            && np > bp
        {
            let item = g.items.remove(np);
            g.items.insert(bp, item);
            break;
        }
    }
}

fn build_draw_group_parents(model: &Model) -> Vec<Option<usize>> {
    let mut parent_group: Vec<Option<usize>> = vec![None; model.draw_groups.len()];
    for (gi, g) in model.draw_groups.iter().enumerate() {
        for it in &g.items {
            if let Some(cg) = it.child_group
                && let Some(slot) = parent_group.get_mut(cg as usize)
            {
                *slot = Some(gi);
            }
        }
    }
    parent_group
}

fn ensure_mesh_in_root_draw_group(model: &mut Model, new_mesh_idx: usize) {
    if model.draw_groups.is_empty() {
        return;
    }
    let parents = build_draw_group_parents(model);
    let Some(root_gi) = parents.iter().position(Option::is_none) else {
        return;
    };
    let Some((src_gi, src_pos)) = find_mesh_draw_group_pos(model, new_mesh_idx) else {
        return;
    };
    if src_gi == root_gi {
        return;
    }
    let Some(moved) = model
        .draw_groups
        .get_mut(src_gi)
        .and_then(|g| (src_pos < g.items.len()).then(|| g.items.remove(src_pos)))
    else {
        return;
    };

    let mut hit_root = false;
    let mut cur = Some(src_gi);
    let mut hops = 0usize;
    while let Some(gi) = cur
        && hops <= parents.len()
    {
        if gi == root_gi {
            hit_root = true;
            break;
        }
        if let Some(g) = model.draw_groups.get_mut(gi) {
            g.total = g.total.saturating_sub(1);
        }
        cur = parents.get(gi).copied().flatten();
        hops += 1;
    }

    if let Some(root) = model.draw_groups.get_mut(root_gi) {
        root.items.push(moved);
        if !hit_root {
            root.total = root.total.saturating_add(1);
        }
    }
}

fn move_mesh_after_custom_siblings_in_draw_groups(
    model: &mut Model,
    new_mesh_idx: usize,
    beside_id: &str,
    custom_part_idx: u32,
    new_rest_order: i32,
    custom_rest_orders: &HashMap<usize, i32>,
) {
    let Some(beside_idx) = model.art_meshes.iter().position(|m| m.id == beside_id) else {
        return;
    };
    let new_obj = new_mesh_idx as u32;
    let beside_obj = beside_idx as u32;
    for g in &mut model.draw_groups {
        let new_pos = g
            .items
            .iter()
            .position(|it| !it.part && it.object == new_obj);
        let beside_pos = g
            .items
            .iter()
            .position(|it| !it.part && it.object == beside_obj);
        if let (Some(np), Some(bp)) = (new_pos, beside_pos)
            && np == bp + 1
        {
            let mut dest = np + 1;
            while let Some(it) = g.items.get(dest) {
                if it.part {
                    break;
                }
                let mi = it.object as usize;
                let is_custom = model
                    .art_meshes
                    .get(mi)
                    .is_some_and(|m| m.parent_part == Some(custom_part_idx));
                let same_order = custom_rest_orders
                    .get(&mi)
                    .copied()
                    .is_some_and(|o| o == new_rest_order);
                if is_custom && same_order {
                    dest += 1;
                } else {
                    break;
                }
            }
            if dest > np + 1 && np < g.items.len() {
                let item = g.items.remove(np);
                let target = (dest - 1).min(g.items.len());
                g.items.insert(target, item);
            }
            break;
        }
    }
}

fn non_arm_arm_part_side(orig_model: &Model, item: &CostumeItem) -> Option<DrawAnchorSide> {
    let is_custom_def = item
        .target_deformer_id
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty());
    if is_custom_def
        || matches!(
            item.attach_target,
            AttachTarget::ArmL | AttachTarget::ArmR | AttachTarget::HandL | AttachTarget::HandR
        )
    {
        return None;
    }
    if item.draw_order_anchor.side == DrawAnchorSide::Exact {
        return None;
    }
    let part_id = item.draw_order_anchor.part_id.as_deref()?;
    if !orig_model.parts.iter().any(|p| p.id == part_id) {
        return None;
    }
    let norm = normalize_id(part_id);
    (matches_arm_side_part(&norm, false) || matches_arm_side_part(&norm, true))
        .then_some(item.draw_order_anchor.side)
}

fn part_peak_max_draw_order(model: &Model, part_idx: usize) -> Option<f32> {
    let part_u32 = part_idx as u32;
    let mut peak = f32::NEG_INFINITY;
    for m in &model.art_meshes {
        if m.parent_part == Some(part_u32) {
            for &o in &m.draw_orders {
                if o.is_finite() {
                    peak = peak.max(o);
                }
            }
        }
    }
    let mut cur_part = Some(part_idx);
    let mut hops = 0usize;
    while let Some(pi) = cur_part
        && hops < model.parts.len()
    {
        let Some(part) = model.parts.get(pi) else {
            break;
        };
        if slice_varies(&part.draw_orders, 5.0) {
            for &o in &part.draw_orders {
                if o.is_finite() {
                    peak = peak.max(o);
                }
            }
        }
        cur_part = part.parent_part.map(|p| p as usize);
        hops += 1;
    }
    peak.is_finite().then_some(peak)
}

fn hoist_mesh_around_arm_part_if_grouped(
    model: &mut Model,
    rest_puppet: &Puppet,
    new_mesh_idx: usize,
    arm_part_id: &str,
    insert_after: bool,
) -> Option<f32> {
    if model.draw_groups.is_empty() {
        return None;
    }
    let arm_part_idx = model.parts.iter().position(|p| p.id == arm_part_id)?;
    let arm_obj = arm_part_idx as u32;
    let parents = build_draw_group_parents(model);
    let (src_gi, src_pos) = find_mesh_draw_group_pos(model, new_mesh_idx)?;

    let mut cur_child = src_gi;
    let mut target_parent: Option<(usize, usize)> = None;
    let mut decrement_groups: Vec<usize> = Vec::new();
    let mut hops = 0usize;
    while hops <= parents.len() {
        let Some(pgi) = parents.get(cur_child).copied().flatten() else {
            break;
        };
        decrement_groups.push(cur_child);
        if let Some(part_pos) = model.draw_groups.get(pgi).and_then(|g| {
            g.items
                .iter()
                .position(|it| it.part && it.object == arm_obj && it.child_group == Some(cur_child as u32))
        }) {
            target_parent = Some((pgi, part_pos));
            break;
        }
        cur_child = pgi;
        hops += 1;
    }

    let (pgi, part_pos) = target_parent?;
    let moved = model
        .draw_groups
        .get_mut(src_gi)
        .and_then(|g| (src_pos < g.items.len()).then(|| g.items.remove(src_pos)))?;

    for dgi in decrement_groups {
        if let Some(g) = model.draw_groups.get_mut(dgi) {
            g.total = g.total.saturating_sub(1);
        }
    }

    if let Some(pg) = model.draw_groups.get_mut(pgi) {
        let insert_at = if insert_after {
            part_pos.saturating_add(1).min(pg.items.len())
        } else {
            part_pos.min(pg.items.len())
        };
        pg.items.insert(insert_at, moved);
    }

    let arm_rest_order = if arm_part_idx < rest_puppet.model().parts.len() {
        rest_puppet.part_draw_order_value(arm_part_idx)
    } else {
        model
            .parts
            .get(arm_part_idx)
            .and_then(|p| p.draw_orders.first().copied())
            .unwrap_or(500.0)
    }
    .clamp(0.0, 1000.0);

    let hoisted_order = if insert_after {
        let mut peak = arm_rest_order;
        if let Some(part) = model.parts.get(arm_part_idx) {
            for &o in &part.draw_orders {
                if o.is_finite() {
                    peak = peak.max(o);
                }
            }
        }
        peak.clamp(0.0, 1000.0)
    } else {
        arm_rest_order
    };

    if let Some(mesh_mut) = model.art_meshes.get_mut(new_mesh_idx) {
        mesh_mut.draw_orders = vec![hoisted_order];
    }
    Some(hoisted_order)
}

fn resolve_draw_order_and_beside(
    model: &Model,
    rest_puppet: &Puppet,
    item: &CostumeItem,
    fallback_order: f32,
) -> ResolvedDrawOrder {
    let anchor = &item.draw_order_anchor;
    if anchor.side == DrawAnchorSide::Exact {
        return ResolvedDrawOrder {
            draw_order: anchor.value.clamp(0.0, 1000.0),
            beside: None,
            insert_before_beside: false,
            anchored_to_mesh: false,
        };
    }
    let Some(target_id) = anchor.part_id.as_deref() else {
        return ResolvedDrawOrder {
            draw_order: anchor.value.clamp(0.0, 1000.0),
            beside: None,
            insert_before_beside: false,
            anchored_to_mesh: false,
        };
    };

    // 1. Match a Part ID (whole group min/max range)
    if let Some(part_idx) = model.parts.iter().position(|p| p.id == target_id) {
        let part_u32 = part_idx as u32;
        let mut min_order = f32::MAX;
        let mut max_order = f32::MIN;
        let mut first_mesh_id: Option<String> = None;
        let mut last_mesh_id: Option<String> = None;

        for (mi, m) in model.art_meshes.iter().enumerate() {
            if m.parent_part == Some(part_u32) {
                let o = if mi < rest_puppet.model().art_meshes.len() {
                    rest_puppet.mesh_draw_order_value(mi)
                } else {
                    m.draw_orders.first().copied().unwrap_or(500.0)
                };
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

        if min_order > max_order {
            return ResolvedDrawOrder {
                draw_order: fallback_order.clamp(0.0, 1000.0),
                beside: None,
                insert_before_beside: false,
                anchored_to_mesh: false,
            };
        }

        return match anchor.side {
            DrawAnchorSide::Before => ResolvedDrawOrder {
                draw_order: (min_order - 2.0).clamp(0.0, 1000.0),
                beside: first_mesh_id,
                insert_before_beside: true,
                anchored_to_mesh: false,
            },
            DrawAnchorSide::After => {
                let effective_max = if non_arm_arm_part_side(model, item)
                    == Some(DrawAnchorSide::After)
                {
                    part_peak_max_draw_order(model, part_idx)
                        .unwrap_or(max_order)
                        .max(max_order)
                } else {
                    max_order
                };
                ResolvedDrawOrder {
                    draw_order: (effective_max + 2.0).clamp(0.0, 1000.0),
                    beside: last_mesh_id,
                    insert_before_beside: false,
                    anchored_to_mesh: false,
                }
            }
            DrawAnchorSide::Exact => ResolvedDrawOrder {
                draw_order: anchor.value.clamp(0.0, 1000.0),
                beside: None,
                insert_before_beside: false,
                anchored_to_mesh: false,
            },
        };
    }

    // 2. Match an individual ArtMesh ID (gap-aware + same-bucket slot ordering)
    let Some(target_mi) = model.art_meshes.iter().position(|m| m.id == target_id) else {
        return ResolvedDrawOrder {
            draw_order: fallback_order.clamp(0.0, 1000.0),
            beside: None,
            insert_before_beside: false,
            anchored_to_mesh: false,
        };
    };

    let mesh_order = |mi: usize| -> f32 {
        if mi < rest_puppet.model().art_meshes.len() {
            rest_puppet.mesh_draw_order_value(mi)
        } else {
            model
                .art_meshes
                .get(mi)
                .and_then(|m| m.draw_orders.first().copied())
                .unwrap_or(500.0)
        }
    };

    let target_order = mesh_order(target_mi);
    let target_i = target_order.round() as i32;
    let target_id_owned = model
        .art_meshes
        .get(target_mi)
        .map(|m| m.id.clone())
        .unwrap_or_else(|| target_id.to_string());

    let has_groups = !model.draw_groups.is_empty();
    let target_group_pos = find_mesh_draw_group_pos(model, target_mi);

    let mut prev_i: Option<i32> = None;
    let mut next_i: Option<i32> = None;
    let mut has_tie_before = false;
    let mut has_tie_after = false;

    if let Some((tgi, tpos)) = target_group_pos
        && let Some(group) = model.draw_groups.get(tgi)
    {
        for (ii, it) in group.items.iter().enumerate() {
            if it.part {
                continue;
            }
            let mi = it.object as usize;
            if mi == target_mi {
                continue;
            }
            let oi = mesh_order(mi).round() as i32;
            if oi < target_i {
                prev_i = Some(prev_i.map_or(oi, |p| p.max(oi)));
            } else if oi > target_i {
                next_i = Some(next_i.map_or(oi, |n| n.min(oi)));
            } else if ii < tpos {
                has_tie_before = true;
            } else if ii > tpos {
                has_tie_after = true;
            }
        }
    } else {
        for (mi, _) in model.art_meshes.iter().enumerate() {
            if mi == target_mi {
                continue;
            }
            let oi = mesh_order(mi).round() as i32;
            if oi < target_i {
                prev_i = Some(prev_i.map_or(oi, |p| p.max(oi)));
            } else if oi > target_i {
                next_i = Some(next_i.map_or(oi, |n| n.min(oi)));
            } else if mi < target_mi {
                has_tie_before = true;
            } else {
                has_tie_after = true;
            }
        }
    }

    match anchor.side {
        DrawAnchorSide::After => {
            let gap = next_i.map(|n| n - target_i);
            let chosen = if has_tie_after || gap == Some(1) {
                target_i
            } else if gap == Some(2) {
                target_i + 1
            } else {
                target_i + 2
            };
            ResolvedDrawOrder {
                draw_order: (chosen as f32).clamp(0.0, 1000.0),
                beside: Some(target_id_owned),
                insert_before_beside: false,
                anchored_to_mesh: true,
            }
        }
        DrawAnchorSide::Before => {
            let gap = prev_i.map(|p| target_i - p);
            let chosen = if has_groups && (has_tie_before || gap == Some(1)) {
                target_i
            } else if gap == Some(1) || gap == Some(2) {
                target_i - 1
            } else {
                target_i - 2
            };
            ResolvedDrawOrder {
                draw_order: (chosen as f32).clamp(0.0, 1000.0),
                beside: Some(target_id_owned),
                insert_before_beside: true,
                anchored_to_mesh: true,
            }
        }
        DrawAnchorSide::Exact => ResolvedDrawOrder {
            draw_order: anchor.value.clamp(0.0, 1000.0),
            beside: None,
            insert_before_beside: false,
            anchored_to_mesh: false,
        },
    }
}

fn slice_varies(vals: &[f32], threshold: f32) -> bool {
    let Some(&first) = vals.first() else {
        return false;
    };
    let mut mn = first;
    let mut mx = first;
    for &v in vals.iter().skip(1) {
        if v.is_finite() {
            mn = mn.min(v);
            mx = mx.max(v);
        }
    }
    (mx - mn) > threshold
}

fn effective_mesh_order(puppet: &Puppet, model: &Model, mi: usize) -> f32 {
    if let Some(m) = model.art_meshes.get(mi) {
        if slice_varies(&m.draw_orders, 5.0) {
            return puppet.mesh_draw_order_value(mi);
        }
        let mut cur_part = m.parent_part.map(|p| p as usize);
        let mut hops = 0usize;
        while let Some(pi) = cur_part
            && hops < model.parts.len()
        {
            let Some(part) = model.parts.get(pi) else {
                break;
            };
            if slice_varies(&part.draw_orders, 5.0) {
                return puppet.part_draw_order_value(pi);
            }
            cur_part = part.parent_part.map(|p| p as usize);
            hops += 1;
        }
    }
    puppet.mesh_draw_order_value(mi)
}

fn median_f32(vals: &mut [f32]) -> f32 {
    if vals.is_empty() {
        return 500.0;
    }
    vals.sort_by(|a, b| a.total_cmp(b));
    let mid = vals.len() / 2;
    if vals.len() % 2 == 1 {
        vals.get(mid).copied().unwrap_or(500.0)
    } else {
        let a = vals.get(mid.saturating_sub(1)).copied().unwrap_or(500.0);
        let b = vals.get(mid).copied().unwrap_or(500.0);
        (a + b) * 0.5
    }
}

fn matches_arm_side_part(norm_part: &str, is_left: bool) -> bool {
    let side_tokens: &[&str] = if is_left {
        &["arml", "leftarm", "larm", "handl", "lefthand", "lhand"]
    } else {
        &["armr", "rightarm", "rarm", "handr", "righthand", "rhand"]
    };
    let opp_tokens: &[&str] = if is_left {
        &["armr", "rightarm", "rarm", "handr", "righthand", "rhand"]
    } else {
        &["arml", "leftarm", "larm", "handl", "lefthand", "lhand"]
    };
    side_tokens.iter().any(|t| norm_part.contains(t))
        && !opp_tokens.iter().any(|t| norm_part.contains(t))
}

fn collect_dynamic_order_ref_meshes(
    orig_model: &Model,
    item: &CostumeItem,
    resolved_deformer: Option<usize>,
) -> Vec<usize> {
    let is_custom_def = item
        .target_deformer_id
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty());

    // Priority 0: If anchored directly to a specific ArtMesh that varies dynamically (or whose part varies),
    // follow that exact ArtMesh so tight gaps between e.g. upper arm and forearm stay preserved.
    if item.draw_order_anchor.side != DrawAnchorSide::Exact
        && let Some(target_id) = item.draw_order_anchor.part_id.as_deref()
        && let Some(mi) = orig_model.art_meshes.iter().position(|m| m.id == target_id)
        && let Some(m) = orig_model.art_meshes.get(mi)
    {
        let mesh_varies = slice_varies(&m.draw_orders, 5.0);
        let part_varies = m
            .parent_part
            .and_then(|pi| orig_model.parts.get(pi as usize))
            .is_some_and(|p| slice_varies(&p.draw_orders, 5.0));
        if mesh_varies || part_varies {
            return vec![mi];
        }
    }

    // Priority A: ArmL / ArmR / HandL / HandR auto-attached items follow that arm/hand's dynamic draw-order switch.
    if !is_custom_def
        && matches!(
            item.attach_target,
            AttachTarget::ArmL | AttachTarget::ArmR | AttachTarget::HandL | AttachTarget::HandR
        )
    {
        let is_left = matches!(item.attach_target, AttachTarget::ArmL | AttachTarget::HandL);
        let meshes: Vec<usize> = orig_model
            .art_meshes
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                m.parent_part
                    .and_then(|pi| orig_model.parts.get(pi as usize))
                    .is_some_and(|p| matches_arm_side_part(&normalize_id(&p.id), is_left))
            })
            .map(|(mi, _)| mi)
            .collect();
        if !meshes.is_empty() {
            return meshes;
        }
    }

    // Priority B: Custom-deformer items follow meshes driven by that deformer subtree.
    if item.attach_target == AttachTarget::Custom
        && let Some(def_idx) = resolved_deformer
    {
        let meshes: Vec<usize> = orig_model
            .art_meshes
            .iter()
            .enumerate()
            .filter(|(_, m)| {
                let mut cur = m.parent_deformer.map(|d| d as usize);
                let mut hops = 0usize;
                while let Some(di) = cur
                    && hops < orig_model.deformers.len()
                {
                    if di == def_idx {
                        return true;
                    }
                    cur = orig_model
                        .deformers
                        .get(di)
                        .and_then(|d| d.parent_deformer.map(|p| p as usize));
                    hops += 1;
                }
                false
            })
            .map(|(mi, _)| mi)
            .collect();
        if !meshes.is_empty() {
            return meshes;
        }
    }

    // Priority C: Items anchored to a specific part follow dynamic draw-order on that part,
    // except non-arm items (e.g. Body capes/jackets/bags) anchored BEFORE or AFTER an arm part
    // so they stay statically layered instead of flipping behind the torso when an arm swings back.
    if item.draw_order_anchor.side != DrawAnchorSide::Exact
        && non_arm_arm_part_side(orig_model, item).is_none()
        && let Some(part_id) = item.draw_order_anchor.part_id.as_deref()
        && let Some(part_idx) = orig_model.parts.iter().position(|p| p.id == part_id)
    {
        let part_u32 = part_idx as u32;
        return orig_model
            .art_meshes
            .iter()
            .enumerate()
            .filter(|(_, m)| m.parent_part == Some(part_u32))
            .map(|(mi, _)| mi)
            .collect();
    }

    Vec::new()
}

fn detect_dynamic_draw_order(
    orig_model: &Model,
    rest_puppet: &Puppet,
    ref_meshes: &[usize],
    rest_item_order: f32,
    prefer_behind_ref: bool,
    preserve_exact_offset: bool,
) -> Option<(usize, Vec<f32>, Vec<f32>)> {
    if ref_meshes.is_empty() {
        return None;
    }

    let mut cand_params: HashMap<usize, Vec<f32>> = HashMap::new();
    for &mi in ref_meshes {
        let Some(m) = orig_model.art_meshes.get(mi) else {
            continue;
        };
        if slice_varies(&m.draw_orders, 5.0) {
            for ax in &m.binding.axes {
                cand_params
                    .entry(ax.parameter as usize)
                    .or_default()
                    .extend_from_slice(&ax.keys);
            }
        }
        let mut cur_part = m.parent_part.map(|p| p as usize);
        let mut hops = 0usize;
        while let Some(pi) = cur_part
            && hops < orig_model.parts.len()
        {
            let Some(part) = orig_model.parts.get(pi) else {
                break;
            };
            if slice_varies(&part.draw_orders, 5.0) {
                for ax in &part.binding.axes {
                    cand_params
                        .entry(ax.parameter as usize)
                        .or_default()
                        .extend_from_slice(&ax.keys);
                }
            }
            cur_part = part.parent_part.map(|p| p as usize);
            hops += 1;
        }
    }
    if cand_params.is_empty() {
        return None;
    }

    let mut probe_puppet = create_rest_puppet(orig_model);
    let mut best: Option<(f32, bool, usize, Vec<f32>, f32, Vec<f32>)> = None;

    let mut cand_list: Vec<(usize, Vec<f32>)> = cand_params.into_iter().collect();
    cand_list.sort_by_key(|(pi, _)| *pi);

    for (pi, raw_keys) in cand_list {
        let Some(param) = orig_model.parameters.get(pi) else {
            continue;
        };
        if param.blend_shape || (param.max - param.min).abs() <= 1e-4 {
            continue;
        }
        let keys = build_axis_keys(param.min, param.default, param.max, &raw_keys, 11);
        if keys.len() < 2 {
            continue;
        }

        let rest_orders: Vec<f32> = ref_meshes
            .iter()
            .map(|&mi| effective_mesh_order(rest_puppet, orig_model, mi))
            .collect();

        let mut per_key_orders: Vec<Vec<f32>> = Vec::with_capacity(keys.len());
        for &k in &keys {
            reset_puppet_to_defaults(&mut probe_puppet, orig_model);
            probe_puppet.set_value(pi, k);
            probe_puppet.update();
            let row: Vec<f32> = ref_meshes
                .iter()
                .map(|&mi| effective_mesh_order(&probe_puppet, orig_model, mi))
                .collect();
            per_key_orders.push(row);
        }

        let varying_indices: Vec<usize> = (0..ref_meshes.len())
            .filter(|&ri| {
                let r0 = rest_orders.get(ri).copied().unwrap_or(500.0);
                per_key_orders
                    .iter()
                    .any(|row| (row.get(ri).copied().unwrap_or(r0) - r0).abs() > 5.0)
            })
            .collect();
        if varying_indices.is_empty() {
            continue;
        }

        let mut base_vals: Vec<f32> = varying_indices
            .iter()
            .filter_map(|&ri| rest_orders.get(ri).copied())
            .collect();
        let base_ref_order = median_f32(&mut base_vals);

        let mut ref_per_key: Vec<f32> = Vec::with_capacity(keys.len());
        let mut max_swing = 0.0f32;
        for row in &per_key_orders {
            let mut kv: Vec<f32> = varying_indices
                .iter()
                .filter_map(|&ri| row.get(ri).copied())
                .collect();
            let med = median_f32(&mut kv);
            max_swing = max_swing.max((med - base_ref_order).abs());
            ref_per_key.push(med);
        }

        if max_swing <= 5.0 {
            continue;
        }

        let is_order_named = normalize_id(&param.id).contains("order");
        let is_better = match &best {
            None => true,
            Some((b_swing, b_named, b_pi, _, _, _)) => {
                if (max_swing - *b_swing).abs() <= 5.0 {
                    (is_order_named, std::cmp::Reverse(pi)) > (*b_named, std::cmp::Reverse(*b_pi))
                } else {
                    max_swing > *b_swing
                }
            }
        };
        if is_better {
            best = Some((max_swing, is_order_named, pi, keys, base_ref_order, ref_per_key));
        }
    }

    let (_, _, best_pi, best_keys, base_ref_order, ref_per_key) = best?;
    let target_orders: Vec<f32> = ref_per_key
        .iter()
        .map(|&ref_k| {
            let delta = ref_k - base_ref_order;
            if delta.abs() <= 1.0 {
                rest_item_order
            } else if preserve_exact_offset {
                (rest_item_order + delta).clamp(0.0, 1000.0)
            } else if delta < -30.0 {
                let rel = if prefer_behind_ref {
                    (rest_item_order - base_ref_order).clamp(-15.0, -2.0)
                } else {
                    (rest_item_order - base_ref_order).clamp(2.0, 15.0)
                };
                (ref_k + rel).clamp(0.0, 1000.0).min(rest_item_order)
            } else if delta > 30.0 {
                let rel = if prefer_behind_ref {
                    (rest_item_order - base_ref_order).clamp(-15.0, -2.0)
                } else {
                    (rest_item_order - base_ref_order).clamp(2.0, 15.0)
                };
                (ref_k + rel).clamp(0.0, 1000.0).max(rest_item_order)
            } else {
                (rest_item_order + delta).clamp(0.0, 1000.0)
            }
        })
        .collect();

    if !slice_varies(&target_orders, 1.0) {
        return None;
    }

    let (sharp_keys, sharp_orders) = sharpen_dynamic_draw_order_curve(best_keys, target_orders);
    Some((best_pi, sharp_keys, sharp_orders))
}

/// Converts a wide front<->back draw-order ramp (e.g. 520 -> 160 across torso/skirt/shadow layers)
/// into a crisp single-step transition at the exact midpoint crossing so a single long sleeve
/// never sweeps slowly behind intermediate clothing, strap, or shading layers and flickers.
fn sharpen_dynamic_draw_order_curve(keys: Vec<f32>, orders: Vec<f32>) -> (Vec<f32>, Vec<f32>) {
    let n = keys.len().min(orders.len());
    if n < 2 {
        return (keys, orders);
    }
    let mut min_ord = f32::INFINITY;
    let mut max_ord = f32::NEG_INFINITY;
    for &o in orders.iter().take(n) {
        if o.is_finite() {
            min_ord = min_ord.min(o);
            max_ord = max_ord.max(o);
        }
    }
    if !min_ord.is_finite() || !max_ord.is_finite() || (max_ord - min_ord) <= 60.0 {
        return (keys, orders);
    }

    let Some(&k_lo) = keys.first() else {
        return (keys, orders);
    };
    let Some(&k_hi) = keys.get(n - 1) else {
        return (keys, orders);
    };
    let domain = k_hi - k_lo;
    if !domain.is_finite() || domain <= 1e-4 {
        return (keys, orders);
    }

    let mid_ord = 0.5 * (min_ord + max_ord);
    let mut crossings: Vec<(f32, bool)> = Vec::new();
    let mut cur_high = orders.first().copied().unwrap_or(max_ord) >= mid_ord;
    for i in 0..(n - 1) {
        let (Some(&k0), Some(&k1), Some(&v0), Some(&v1)) = (
            keys.get(i),
            keys.get(i + 1),
            orders.get(i),
            orders.get(i + 1),
        ) else {
            continue;
        };
        let next_high = v1 >= mid_ord;
        if next_high != cur_high {
            let dv = v1 - v0;
            let t = if dv.abs() > 1e-6 {
                ((mid_ord - v0) / dv).clamp(0.0, 1.0)
            } else {
                0.5
            };
            let kc = (k0 + (k1 - k0) * t).clamp(k_lo, k_hi);
            crossings.push((kc, next_high));
            cur_high = next_high;
        }
    }

    if crossings.is_empty() || crossings.len() > 3 {
        return (keys, orders);
    }

    let base_eps = (domain * 0.001).max(1e-4);
    let val_of = |is_high: bool| if is_high { max_ord } else { min_ord };
    let mut start_high = orders.first().copied().unwrap_or(max_ord) >= mid_ord;
    let mut out_keys: Vec<f32> = Vec::with_capacity(crossings.len() * 2 + 2);
    let mut out_orders: Vec<f32> = Vec::with_capacity(crossings.len() * 2 + 2);
    out_keys.push(k_lo);
    out_orders.push(val_of(start_high));

    for (ci, &(kc, next_high)) in crossings.iter().enumerate() {
        let prev_limit = out_keys.last().copied().unwrap_or(k_lo);
        let next_limit = crossings
            .get(ci + 1)
            .map(|&(nk, _)| nk)
            .unwrap_or(k_hi);
        let left_room = (kc - prev_limit).max(0.0);
        let right_room = (next_limit - kc).max(0.0);
        let eps = base_eps.min(left_room * 0.4).min(right_room * 0.4);
        if eps > 1e-5 {
            let kl = kc - eps;
            let kr = kc + eps;
            if kl > prev_limit + 1e-5 && kr < next_limit - 1e-5 {
                out_keys.push(kl);
                out_orders.push(val_of(start_high));
                out_keys.push(kr);
                out_orders.push(val_of(next_high));
            }
        }
        start_high = next_high;
    }

    out_keys.push(k_hi);
    out_orders.push(val_of(start_high));

    if out_keys.len() < 2 {
        return (keys, orders);
    }
    (out_keys, out_orders)
}

fn sample_piecewise_linear(keys: &[f32], values: &[f32], x: f32) -> f32 {
    if keys.is_empty() || values.is_empty() {
        return 500.0;
    }
    if x <= keys.first().copied().unwrap_or(0.0) {
        return values.first().copied().unwrap_or(500.0);
    }
    let last_i = keys.len().min(values.len()).saturating_sub(1);
    if x >= keys.get(last_i).copied().unwrap_or(0.0) {
        return values.get(last_i).copied().unwrap_or(500.0);
    }
    for i in 0..last_i {
        let k0 = keys.get(i).copied().unwrap_or(0.0);
        let k1 = keys.get(i + 1).copied().unwrap_or(k0);
        if x >= k0 && x <= k1 {
            let v0 = values.get(i).copied().unwrap_or(500.0);
            let v1 = values.get(i + 1).copied().unwrap_or(v0);
            let span = k1 - k0;
            if span.abs() <= 1e-6 {
                return v1;
            }
            let t = ((x - k0) / span).clamp(0.0, 1.0);
            return v0 + (v1 - v0) * t;
        }
    }
    values.get(last_i).copied().unwrap_or(500.0)
}

fn apply_dynamic_draw_order_axis(
    mesh: &mut ArtMesh,
    param_idx: usize,
    keys: Vec<f32>,
    target_orders: Vec<f32>,
) {
    let k_len = keys.len();
    if k_len < 2 || target_orders.len() != k_len {
        return;
    }

    if let Some(existing_ax_idx) = mesh
        .binding
        .axes
        .iter()
        .position(|ax| ax.parameter as usize == param_idx)
    {
        let mut stride = 1usize;
        for ax in mesh.binding.axes.iter().take(existing_ax_idx) {
            stride = stride.saturating_mul(ax.keys.len().max(1));
        }
        let ax_keys = mesh
            .binding
            .axes
            .get(existing_ax_idx)
            .map(|ax| ax.keys.clone())
            .unwrap_or_default();
        let ax_len = ax_keys.len().max(1);
        for (kf, slot) in mesh.draw_orders.iter_mut().enumerate() {
            let ki = (kf / stride) % ax_len;
            let x = ax_keys.get(ki).copied().unwrap_or(0.0);
            *slot = sample_piecewise_linear(&keys, &target_orders, x);
        }
        return;
    }

    let old_kf = mesh.binding.keyform_count().max(1);
    if old_kf.saturating_mul(k_len) > 1024 {
        return;
    }

    mesh.binding.axes.push(BindingAxis {
        parameter: param_idx as u32,
        keys,
    });

    let old_pos = mesh.positions.clone();
    mesh.positions
        .reserve(old_pos.len().saturating_mul(k_len.saturating_sub(1)));
    for _ in 1..k_len {
        mesh.positions.extend_from_slice(&old_pos);
    }

    let old_op = mesh.opacities.clone();
    mesh.opacities
        .reserve(old_op.len().saturating_mul(k_len.saturating_sub(1)));
    for _ in 1..k_len {
        mesh.opacities.extend_from_slice(&old_op);
    }

    let mut new_orders = Vec::with_capacity(old_kf.saturating_mul(k_len));
    for &ord in &target_orders {
        for _ in 0..old_kf {
            new_orders.push(ord);
        }
    }
    mesh.draw_orders = new_orders;
}

fn bracket_axis_keys(keys: &[f32], x: f32) -> (usize, usize, f32) {
    let n = keys.len();
    if n <= 1 {
        return (0, 0, 0.0);
    }
    let first = keys.first().copied().unwrap_or(0.0);
    if x <= first {
        return (0, 0, 0.0);
    }
    let last_idx = n - 1;
    let last = keys.get(last_idx).copied().unwrap_or(first);
    if x >= last {
        return (last_idx, last_idx, 0.0);
    }
    for i in 0..last_idx {
        let k0 = keys.get(i).copied().unwrap_or(0.0);
        let k1 = keys.get(i + 1).copied().unwrap_or(k0);
        if x >= k0 && x <= k1 {
            let span = k1 - k0;
            if span.abs() <= 1e-6 {
                return (i + 1, i + 1, 0.0);
            }
            return (i, i + 1, ((x - k0) / span).clamp(0.0, 1.0));
        }
    }
    (last_idx, last_idx, 0.0)
}

fn eval_binding_scalar(
    axes: &[BindingAxis],
    values: &[f32],
    model: &Model,
    override_param: usize,
    override_val: f32,
) -> f32 {
    if values.is_empty() {
        return 1.0;
    }
    if axes.is_empty() {
        return values.first().copied().unwrap_or(1.0);
    }
    let mut cur: Vec<f32> = values.to_vec();
    for ax in axes {
        let klen = ax.keys.len().max(1);
        if cur.len() < klen {
            break;
        }
        let x = if ax.parameter as usize == override_param {
            override_val
        } else {
            model
                .parameters
                .get(ax.parameter as usize)
                .map(|p| p.default.clamp(p.min, p.max))
                .unwrap_or(0.0)
        };
        let (i0, i1, t) = bracket_axis_keys(&ax.keys, x);
        let mut next = Vec::with_capacity(cur.len() / klen);
        for chunk in cur.chunks_exact(klen) {
            let v0 = chunk.get(i0).copied().unwrap_or(1.0);
            let v1 = chunk.get(i1).copied().unwrap_or(v0);
            next.push(v0 + (v1 - v0) * t);
        }
        cur = next;
    }
    cur.first().copied().unwrap_or(1.0)
}

fn deformer_opacities_slice(def: &ayatsuri_format::model::Deformer) -> &[f32] {
    match &def.kind {
        DeformerKind::Warp(w) => &w.opacities,
        DeformerKind::Rotation(r) => &r.opacities,
        DeformerKind::Bone(b) => &b.rotation.opacities,
    }
}

fn eval_deformer_chain_opacity(
    model: &Model,
    start_deformer: Option<u32>,
    override_param: usize,
    override_val: f32,
) -> f32 {
    let mut acc = 1.0f32;
    let mut cur = start_deformer.map(|v| v as usize);
    let mut hops = 0usize;
    while let Some(di) = cur
        && hops < model.deformers.len()
    {
        let Some(def) = model.deformers.get(di) else {
            break;
        };
        let ops = deformer_opacities_slice(def);
        if !ops.is_empty() {
            let op = eval_binding_scalar(
                &def.binding.axes,
                ops,
                model,
                override_param,
                override_val,
            )
            .clamp(0.0, 1.0);
            acc *= op;
        }
        cur = def.parent_deformer.map(|v| v as usize);
        hops += 1;
    }
    acc.clamp(0.0, 1.0)
}

fn eval_part_chain_opacity(
    model: &Model,
    start_part: Option<u32>,
    override_param: usize,
    override_val: f32,
) -> f32 {
    let mut acc = 1.0f32;
    let mut cur = start_part.map(|v| v as usize);
    let mut hops = 0usize;
    while let Some(pi) = cur
        && hops < model.parts.len()
    {
        let Some(part) = model.parts.get(pi) else {
            break;
        };
        if let Some(off) = &part.offscreen
            && !off.opacities.is_empty()
        {
            let op = eval_binding_scalar(
                &part.binding.axes,
                &off.opacities,
                model,
                override_param,
                override_val,
            )
            .clamp(0.0, 1.0);
            acc *= op;
        }
        cur = part.parent_part.map(|v| v as usize);
        hops += 1;
    }
    acc.clamp(0.0, 1.0)
}

fn axis_max_table(axes: &[BindingAxis], values: &[f32], target_ax_idx: usize) -> Vec<f32> {
    let Some(target_ax) = axes.get(target_ax_idx) else {
        return Vec::new();
    };
    let klen = target_ax.keys.len();
    if klen == 0 || values.is_empty() {
        return Vec::new();
    }
    let mut stride = 1usize;
    for ax in axes.iter().take(target_ax_idx) {
        stride = stride.saturating_mul(ax.keys.len().max(1));
    }
    let mut max_vals = vec![0.0f32; klen];
    for (kf, &val) in values.iter().enumerate() {
        let ki = (kf / stride) % klen;
        if let Some(slot) = max_vals.get_mut(ki) {
            *slot = slot.max(val.clamp(0.0, 1.0));
        }
    }
    max_vals
}

fn is_part_or_ancestor_hidden(
    model: &Model,
    part_idx: usize,
    hidden_part_ids: &[String],
) -> bool {
    let mut cur = Some(part_idx);
    let mut hops = 0usize;
    while let Some(pi) = cur
        && hops < model.parts.len()
    {
        let Some(part) = model.parts.get(pi) else {
            break;
        };
        if hidden_part_ids.iter().any(|h| h == &part.id) {
            return true;
        }
        cur = part.parent_part.map(|v| v as usize);
        hops += 1;
    }
    false
}

fn is_part_or_descendant_of(model: &Model, part: Option<u32>, ancestor_idx: usize) -> bool {
    let mut cur = part.map(|v| v as usize);
    let mut hops = 0usize;
    while let Some(pi) = cur
        && hops < model.parts.len()
    {
        if pi == ancestor_idx {
            return true;
        }
        cur = model
            .parts
            .get(pi)
            .and_then(|p| p.parent_part.map(|v| v as usize));
        hops += 1;
    }
    false
}

fn apply_dynamic_opacity_axis(
    mesh: &mut ArtMesh,
    param_idx: usize,
    keys: Vec<f32>,
    opacity_factors: Vec<f32>,
) {
    let k_len = keys.len();
    if k_len < 2 || opacity_factors.len() != k_len {
        return;
    }

    if let Some(existing_ax_idx) = mesh
        .binding
        .axes
        .iter()
        .position(|ax| ax.parameter as usize == param_idx)
    {
        let mut stride = 1usize;
        for ax in mesh.binding.axes.iter().take(existing_ax_idx) {
            stride = stride.saturating_mul(ax.keys.len().max(1));
        }
        let ax_keys = mesh
            .binding
            .axes
            .get(existing_ax_idx)
            .map(|ax| ax.keys.clone())
            .unwrap_or_default();
        let ax_len = ax_keys.len().max(1);
        for (kf, slot) in mesh.opacities.iter_mut().enumerate() {
            let ki = (kf / stride) % ax_len;
            let x = ax_keys.get(ki).copied().unwrap_or(0.0);
            let factor = sample_piecewise_linear(&keys, &opacity_factors, x).clamp(0.0, 1.0);
            *slot = (*slot * factor).clamp(0.0, 1.0);
        }
        return;
    }

    let old_kf = mesh.binding.keyform_count().max(1);
    if old_kf.saturating_mul(k_len) > 512 {
        return;
    }

    mesh.binding.axes.push(BindingAxis {
        parameter: param_idx as u32,
        keys,
    });

    let old_pos = mesh.positions.clone();
    mesh.positions
        .reserve(old_pos.len().saturating_mul(k_len.saturating_sub(1)));
    for _ in 1..k_len {
        mesh.positions.extend_from_slice(&old_pos);
    }

    let old_orders = mesh.draw_orders.clone();
    mesh.draw_orders
        .reserve(old_orders.len().saturating_mul(k_len.saturating_sub(1)));
    for _ in 1..k_len {
        mesh.draw_orders.extend_from_slice(&old_orders);
    }

    let old_op = mesh.opacities.clone();
    let mut new_op = Vec::with_capacity(old_kf.saturating_mul(k_len));
    for &factor in &opacity_factors {
        let clamped = factor.clamp(0.0, 1.0);
        for &base_op in &old_op {
            new_op.push((base_op * clamped).clamp(0.0, 1.0));
        }
    }
    mesh.opacities = new_op;
}

fn apply_follow_visibility(
    orig_model: &Model,
    model: &mut Model,
    new_mesh_idx: usize,
    item: &CostumeItem,
    hidden_part_ids: &[String],
) {
    let Some(raw_id) = item.follow_visibility_id.as_deref() else {
        return;
    };
    let fid = raw_id.trim();
    if fid.is_empty() {
        return;
    }

    enum VisTarget {
        Mesh(usize),
        Part(usize),
    }

    let target = if let Some(mi) = orig_model.art_meshes.iter().position(|m| m.id == fid) {
        VisTarget::Mesh(mi)
    } else if let Some(pi) = orig_model.parts.iter().position(|p| p.id == fid) {
        VisTarget::Part(pi)
    } else {
        return;
    };

    let ref_part_opt: Option<usize> = match target {
        VisTarget::Mesh(mi) => orig_model
            .art_meshes
            .get(mi)
            .and_then(|m| m.parent_part.map(|v| v as usize)),
        VisTarget::Part(pi) => Some(pi),
    };

    let inherited_part = if !item.invert_follow_visibility
        && let Some(pi) = ref_part_opt
        && pi < model.parts.len()
        && !is_part_or_ancestor_hidden(orig_model, pi, hidden_part_ids)
    {
        Some(pi)
    } else {
        None
    };

    if let Some(pi) = inherited_part
        && let Some(mesh_mut) = model.art_meshes.get_mut(new_mesh_idx)
    {
        mesh_mut.parent_part = Some(pi as u32);
    }

    let include_part_opacities = inherited_part.is_none();

    let ref_meshes: Vec<usize> = match target {
        VisTarget::Mesh(mi) => vec![mi],
        VisTarget::Part(pi) => orig_model
            .art_meshes
            .iter()
            .enumerate()
            .filter(|(_, m)| is_part_or_descendant_of(orig_model, m.parent_part, pi))
            .map(|(mi, _)| mi)
            .collect(),
    };

    let mut cand_params: HashMap<usize, Vec<f32>> = HashMap::new();
    for &mi in &ref_meshes {
        let Some(m) = orig_model.art_meshes.get(mi) else {
            continue;
        };
        if slice_varies(&m.opacities, 0.05) {
            for ax in &m.binding.axes {
                cand_params
                    .entry(ax.parameter as usize)
                    .or_default()
                    .extend_from_slice(&ax.keys);
            }
        }
        let mut def_cur = m.parent_deformer.map(|v| v as usize);
        let mut def_hops = 0usize;
        while let Some(di) = def_cur
            && def_hops < orig_model.deformers.len()
        {
            if let Some(def) = orig_model.deformers.get(di) {
                if slice_varies(deformer_opacities_slice(def), 0.05) {
                    for ax in &def.binding.axes {
                        cand_params
                            .entry(ax.parameter as usize)
                            .or_default()
                            .extend_from_slice(&ax.keys);
                    }
                }
                def_cur = def.parent_deformer.map(|v| v as usize);
            } else {
                break;
            }
            def_hops += 1;
        }
    }

    if include_part_opacities {
        let mut cur = ref_part_opt;
        let mut hops = 0usize;
        while let Some(pi) = cur
            && hops < orig_model.parts.len()
        {
            if let Some(part) = orig_model.parts.get(pi) {
                if let Some(off) = &part.offscreen
                    && slice_varies(&off.opacities, 0.05)
                {
                    for ax in &part.binding.axes {
                        cand_params
                            .entry(ax.parameter as usize)
                            .or_default()
                            .extend_from_slice(&ax.keys);
                    }
                }
                cur = part.parent_part.map(|v| v as usize);
            } else {
                break;
            }
            hops += 1;
        }
    }

    let mut cand_list: Vec<(usize, Vec<f32>)> = cand_params.into_iter().collect();
    cand_list.sort_by_key(|(pi, _)| *pi);

    let mut detected: Vec<(f32, usize, Vec<f32>, Vec<f32>)> = Vec::new();
    for (pi, raw_keys) in cand_list {
        let Some(param) = orig_model.parameters.get(pi) else {
            continue;
        };
        if param.blend_shape || (param.max - param.min).abs() <= 1e-4 {
            continue;
        }
        let keys = build_axis_keys(param.min, param.default, param.max, &raw_keys, 5);
        if keys.len() < 2 {
            continue;
        }

        let mut ops: Vec<f32> = Vec::with_capacity(keys.len());
        match target {
            VisTarget::Mesh(mi) => {
                let Some(m) = orig_model.art_meshes.get(mi) else {
                    continue;
                };
                for &k in &keys {
                    let mesh_op =
                        eval_binding_scalar(&m.binding.axes, &m.opacities, orig_model, pi, k)
                            .clamp(0.0, 1.0);
                    let def_op =
                        eval_deformer_chain_opacity(orig_model, m.parent_deformer, pi, k);
                    let part_op = if include_part_opacities {
                        eval_part_chain_opacity(orig_model, m.parent_part, pi, k)
                    } else {
                        1.0
                    };
                    ops.push((mesh_op * def_op * part_op).clamp(0.0, 1.0));
                }
                if !slice_varies(&ops, 0.05)
                    && let Some(ax_idx) = m
                        .binding
                        .axes
                        .iter()
                        .position(|ax| ax.parameter as usize == pi)
                    && let Some(ax) = m.binding.axes.get(ax_idx)
                {
                    let max_profile = axis_max_table(&m.binding.axes, &m.opacities, ax_idx);
                    if slice_varies(&max_profile, 0.05) {
                        ops = keys
                            .iter()
                            .map(|&k| {
                                let mop = sample_piecewise_linear(&ax.keys, &max_profile, k)
                                    .clamp(0.0, 1.0);
                                let dop = eval_deformer_chain_opacity(
                                    orig_model,
                                    m.parent_deformer,
                                    pi,
                                    k,
                                );
                                let pop = if include_part_opacities {
                                    eval_part_chain_opacity(orig_model, m.parent_part, pi, k)
                                } else {
                                    1.0
                                };
                                (mop * dop * pop).clamp(0.0, 1.0)
                            })
                            .collect();
                    }
                }
            }
            VisTarget::Part(part_idx) => {
                let varying_children: Vec<usize> = ref_meshes
                    .iter()
                    .copied()
                    .filter(|&mi| {
                        orig_model.art_meshes.get(mi).is_some_and(|m| {
                            let mesh_hits = slice_varies(&m.opacities, 0.05)
                                && m.binding.axes.iter().any(|ax| ax.parameter as usize == pi);
                            if mesh_hits {
                                return true;
                            }
                            let mut cur = m.parent_deformer.map(|v| v as usize);
                            let mut hops = 0usize;
                            while let Some(di) = cur
                                && hops < orig_model.deformers.len()
                            {
                                if let Some(def) = orig_model.deformers.get(di) {
                                    if slice_varies(deformer_opacities_slice(def), 0.05)
                                        && def.binding.axes.iter().any(|ax| ax.parameter as usize == pi)
                                    {
                                        return true;
                                    }
                                    cur = def.parent_deformer.map(|v| v as usize);
                                } else {
                                    break;
                                }
                                hops += 1;
                            }
                            false
                        })
                    })
                    .collect();
                for &k in &keys {
                    let part_op = if include_part_opacities {
                        eval_part_chain_opacity(orig_model, Some(part_idx as u32), pi, k)
                    } else {
                        1.0
                    };
                    let child_op = if varying_children.is_empty() {
                        1.0
                    } else {
                        let mut vals: Vec<f32> = varying_children
                            .iter()
                            .filter_map(|&mi| orig_model.art_meshes.get(mi))
                            .map(|m| {
                                let mop = eval_binding_scalar(
                                    &m.binding.axes,
                                    &m.opacities,
                                    orig_model,
                                    pi,
                                    k,
                                )
                                .clamp(0.0, 1.0);
                                let dop = eval_deformer_chain_opacity(
                                    orig_model,
                                    m.parent_deformer,
                                    pi,
                                    k,
                                );
                                (mop * dop).clamp(0.0, 1.0)
                            })
                            .collect();
                        median_f32(&mut vals).clamp(0.0, 1.0)
                    };
                    ops.push((part_op * child_op).clamp(0.0, 1.0));
                }
            }
        }

        let mut mn = f32::MAX;
        let mut mx = f32::MIN;
        for &v in &ops {
            mn = mn.min(v);
            mx = mx.max(v);
        }
        let swing = mx - mn;
        if swing > 0.05 {
            detected.push((swing, pi, keys, ops));
        }
    }

    detected.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));

    if item.invert_follow_visibility {
        if let Some((_, pi, keys, ops)) = detected.into_iter().next()
            && let Some(mesh_mut) = model.art_meshes.get_mut(new_mesh_idx)
        {
            let inv_ops: Vec<f32> = ops.into_iter().map(|v| (1.0 - v).clamp(0.0, 1.0)).collect();
            let (sharp_keys, sharp_ops) = sharpen_binary_opacity_curve(keys, inv_ops);
            apply_dynamic_opacity_axis(mesh_mut, pi, sharp_keys, sharp_ops);
        }
    } else {
        for (_, pi, keys, ops) in detected.into_iter().take(2) {
            if let Some(mesh_mut) = model.art_meshes.get_mut(new_mesh_idx) {
                let (sharp_keys, sharp_ops) = sharpen_binary_opacity_curve(keys, ops);
                apply_dynamic_opacity_axis(mesh_mut, pi, sharp_keys, sharp_ops);
            }
        }
    }
}

/// Converts wide linear ramps between 0 and 1 (including multi-point samples such as
/// `[0, 0.5, 1] -> [1, 0.5, 0]`) into crisp steps around every `0.5` crossing so binary
/// arm/pose visibility switches never linger semi-transparent or flicker ghosting mid-motion.
/// Partial-opacity effects (e.g. `0 -> 0.5`) stay untouched.
fn sharpen_binary_opacity_curve(keys: Vec<f32>, ops: Vec<f32>) -> (Vec<f32>, Vec<f32>) {
    let n = keys.len();
    if n < 2 || ops.len() != n {
        return (keys, ops);
    }
    let mut mn = f32::MAX;
    let mut mx = f32::MIN;
    for &v in &ops {
        mn = mn.min(v);
        mx = mx.max(v);
    }
    if mn > 0.05 || mx < 0.95 {
        return (keys, ops);
    }
    let (Some(&min_k), Some(&max_k)) = (keys.first(), keys.last()) else {
        return (keys, ops);
    };
    let span = max_k - min_k;
    if !span.is_finite() || span <= 1e-3 {
        return (keys, ops);
    }
    let snap = (span * 0.02).max(1e-3);
    let eps = span * 1e-4;

    let first_state = if ops.first().copied().unwrap_or(0.0) >= 0.5 {
        1.0f32
    } else {
        0.0f32
    };
    let last_state = if ops.last().copied().unwrap_or(0.0) >= 0.5 {
        1.0f32
    } else {
        0.0f32
    };

    let mut raw: Vec<(f32, f32)> = Vec::with_capacity(8);
    raw.push((min_k, first_state));

    for i in 0..(n - 1) {
        let (Some(&k0), Some(&v0), Some(&k1), Some(&v1)) =
            (keys.get(i), ops.get(i), keys.get(i + 1), ops.get(i + 1))
        else {
            continue;
        };
        let d0 = v0 - 0.5;
        let d1 = v1 - 0.5;
        if (d0 < -1e-4 && d1 > 1e-4) || (d0 > 1e-4 && d1 < -1e-4) {
            let denom = v1 - v0;
            if denom.abs() > 1e-5 {
                let t = ((0.5 - v0) / denom).clamp(0.0, 1.0);
                let k_cross = k0 + t * (k1 - k0);
                let s0 = if v0 >= 0.5 { 1.0 } else { 0.0 };
                let s1 = if v1 >= 0.5 { 1.0 } else { 0.0 };
                let k_lo = (k_cross - snap).clamp(min_k, max_k);
                let k_hi = (k_cross + snap).clamp(min_k, max_k);
                raw.push((k_lo, s0));
                raw.push((k_hi, s1));
            }
        } else if d1.abs() <= 1e-4
            && let (Some(&prev_v), Some(&next_v)) = (ops.get(i), ops.get(i + 2))
            && (prev_v - 0.5).abs() > 1e-4
            && (next_v - 0.5).abs() > 1e-4
            && (prev_v >= 0.5) != (next_v >= 0.5)
        {
            let s0 = if prev_v >= 0.5 { 1.0 } else { 0.0 };
            let s1 = if next_v >= 0.5 { 1.0 } else { 0.0 };
            let k_lo = (k1 - snap).clamp(min_k, max_k);
            let k_hi = (k1 + snap).clamp(min_k, max_k);
            raw.push((k_lo, s0));
            raw.push((k_hi, s1));
        }
    }

    raw.push((max_k, last_state));
    raw.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut out_keys: Vec<f32> = Vec::with_capacity(raw.len());
    let mut out_ops: Vec<f32> = Vec::with_capacity(raw.len());
    for (k, op) in raw {
        if let (Some(&lk), Some(lop)) = (out_keys.last(), out_ops.last_mut())
            && (k - lk).abs() <= eps
        {
            *lop = op;
            continue;
        }
        out_keys.push(k);
        out_ops.push(op);
    }

    if out_keys.len() < 2 || out_keys.len() > 12 {
        return (keys, ops);
    }
    let has_vis = out_ops.iter().any(|&v| v > 0.5);
    let has_hid = out_ops.iter().any(|&v| v < 0.5);
    if !has_vis || !has_hid {
        return (keys, ops);
    }
    (out_keys, out_ops)
}

const MAX_HIDE_MOTION_KEYFORMS: usize = 256;

fn build_hide_on_motion_curve(
    min_val: f32,
    default_val: f32,
    max_val: f32,
    threshold_frac: f32,
    max_keys: usize,
) -> Option<(Vec<f32>, Vec<f32>)> {
    let span = max_val - min_val;
    if !min_val.is_finite() || !default_val.is_finite() || !max_val.is_finite() || span <= 1e-4 {
        return None;
    }
    if max_keys < 2 {
        return None;
    }

    let d = default_val.clamp(min_val, max_val);
    let threshold = (span * threshold_frac.clamp(0.05, 0.85)).max(span * 0.02);
    let eps = span * 1e-3;
    // Narrow snap margin right around the threshold so limbs/accessories snap cleanly
    // between 100% solid and 0% hidden instead of fading semi-transparent mid-motion.
    let snap = (span * 0.008).max(eps * 2.0).min(threshold * 0.25);

    let has_left = d - min_val > eps;
    let has_right = max_val - d > eps;

    let mut raw: Vec<(f32, f32)> = Vec::with_capacity(6);
    raw.push((min_val, if has_left { 0.0 } else { 1.0 }));

    if max_keys >= 6 && has_left && has_right {
        let l_out = (d - threshold - snap).clamp(min_val, d);
        let l_in = (d - threshold + snap).clamp(l_out, d);
        let r_in = (d + threshold - snap).clamp(d, max_val);
        let r_out = (d + threshold + snap).clamp(r_in, max_val);
        raw.push((l_out, 0.0));
        raw.push((l_in, 1.0));
        raw.push((r_in, 1.0));
        raw.push((r_out, 0.0));
    } else if max_keys >= 4 && has_left && has_right {
        let l_in = (d - threshold * 0.5).clamp(min_val, d);
        let r_in = (d + threshold * 0.5).clamp(d, max_val);
        raw.push((l_in, 1.0));
        raw.push((r_in, 1.0));
    } else if max_keys >= 3 && has_left && has_right {
        raw.push((d, 1.0));
    } else if !has_left && has_right {
        let r_in = (d + threshold - snap).clamp(d, max_val);
        let r_out = (d + threshold + snap).clamp(r_in, max_val);
        if max_keys >= 4 {
            raw.push((r_in, 1.0));
            raw.push((r_out, 0.0));
        } else if max_keys >= 3 {
            raw.push((r_out, 0.0));
        }
    } else if has_left && !has_right {
        let l_out = (d - threshold - snap).clamp(min_val, d);
        let l_in = (d - threshold + snap).clamp(l_out, d);
        if max_keys >= 4 {
            raw.push((l_out, 0.0));
            raw.push((l_in, 1.0));
        } else if max_keys >= 3 {
            raw.push((l_out, 0.0));
        }
    } else if has_left && has_right {
        return None;
    }

    raw.push((max_val, if has_right { 0.0 } else { 1.0 }));

    let mut keys: Vec<f32> = Vec::with_capacity(raw.len());
    let mut ops: Vec<f32> = Vec::with_capacity(raw.len());
    for (k, op) in raw {
        if let (Some(&last_k), Some(last_op)) = (keys.last(), ops.last_mut())
            && (k - last_k).abs() <= eps
        {
            if op > *last_op {
                *last_op = op;
            }
            continue;
        }
        keys.push(k);
        ops.push(op.clamp(0.0, 1.0));
    }

    if keys.len() < 2 || keys.len() > max_keys {
        return None;
    }
    let has_visible = ops.iter().any(|&v| v > 0.5);
    let has_hidden = ops.iter().any(|&v| v < 0.5);
    if !has_visible || !has_hidden {
        return None;
    }
    Some((keys, ops))
}

fn apply_hide_on_motion(
    orig_model: &Model,
    model: &mut Model,
    new_mesh_idx: usize,
    item: &CostumeItem,
) {
    if item.hide_on_motion_param_ids.is_empty() {
        return;
    }

    let mut target_params: Vec<usize> = Vec::new();
    for raw_id in &item.hide_on_motion_param_ids {
        let trimmed = raw_id.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(pi) = orig_model.parameters.iter().position(|p| p.id == trimmed)
            && orig_model
                .parameters
                .get(pi)
                .is_some_and(|p| !p.blend_shape && (p.max - p.min).abs() > 1e-4)
            && !target_params.contains(&pi)
        {
            target_params.push(pi);
            if target_params.len() >= 4 {
                break;
            }
        }
    }
    if target_params.is_empty() {
        return;
    }

    let threshold = item.hide_on_motion_threshold.clamp(0.05, 0.85);
    for (idx, &pi) in target_params.iter().enumerate() {
        let Some(param) = orig_model.parameters.get(pi) else {
            continue;
        };
        let (cur_kf, already_bound) = model
            .art_meshes
            .get(new_mesh_idx)
            .map(|m| {
                (
                    m.binding.keyform_count().max(1),
                    m.binding.axes.iter().any(|ax| ax.parameter as usize == pi),
                )
            })
            .unwrap_or((1, false));

        let remaining_after = target_params.len().saturating_sub(idx + 1);
        let max_keys = if already_bound {
            6
        } else {
            let mut chosen: Option<usize> = None;
            let mut k = 6usize;
            while k >= 3 {
                let mut proj = cur_kf.saturating_mul(k);
                for _ in 0..remaining_after {
                    proj = proj.saturating_mul(k.min(3));
                }
                if proj <= MAX_HIDE_MOTION_KEYFORMS {
                    chosen = Some(k);
                    break;
                }
                k -= 1;
            }
            let Some(k) = chosen else {
                continue;
            };
            k
        };

        let Some((keys, ops)) =
            build_hide_on_motion_curve(param.min, param.default, param.max, threshold, max_keys)
        else {
            continue;
        };

        if let Some(mesh_mut) = model.art_meshes.get_mut(new_mesh_idx) {
            apply_dynamic_opacity_axis(mesh_mut, pi, keys, ops);
        }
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

fn deformer_has_hidden_or_varying_opacity(def: &ayatsuri_format::model::Deformer) -> bool {
    if !def.enabled || !def.visible {
        return true;
    }
    let ops = deformer_opacities_slice(def);
    if ops.iter().any(|&o| o <= 0.05) || slice_varies(ops, 0.05) {
        return true;
    }
    if def
        .blend_shapes
        .iter()
        .any(|bs| bs.opacities.iter().any(|&o| o < 0.95))
    {
        return true;
    }
    false
}

fn sanitize_deformer_id(model: &Model, base_id: &str) -> String {
    let clean: String = base_id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    let trimmed = clean.trim_matches('_');
    let stem = if trimmed.is_empty() { "def" } else { trimmed };
    let mut candidate = format!("CustomNoFade_{stem}");
    if candidate.len() > 56 {
        candidate.truncate(56);
    }
    let mut n = 1usize;
    while model.deformers.iter().any(|d| d.id == candidate) {
        let suffix = format!("_{n}");
        let max_base = 56usize.saturating_sub(suffix.len());
        let mut c = format!("CustomNoFade_{stem}");
        if c.len() > max_base {
            c.truncate(max_base);
        }
        candidate = format!("{c}{suffix}");
        n += 1;
    }
    candidate
}

/// Ensures `start_def` and all of its ancestors have constant full opacity (1.0)
/// for custom costume meshes by cloning only the fading/hidden suffix of the chain
/// into motion-only shadow deformers appended in root-to-leaf order.
/// Original deformers and original model meshes are left completely untouched.
fn ensure_no_fade_deformer_chain(
    model: &mut Model,
    start_def: usize,
    custom_part_idx: u32,
    cache: &mut HashMap<usize, usize>,
) -> usize {
    if start_def >= model.deformers.len() {
        return start_def;
    }
    let mut chain: Vec<usize> = Vec::new();
    let mut cur = Some(start_def);
    let mut hops = 0usize;
    while let Some(di) = cur
        && hops <= model.deformers.len()
    {
        chain.push(di);
        cur = model
            .deformers
            .get(di)
            .and_then(|d| d.parent_deformer.map(|p| p as usize));
        hops += 1;
    }
    chain.reverse();

    let first_fading_pos = chain.iter().position(|&di| {
        model
            .deformers
            .get(di)
            .is_some_and(deformer_has_hidden_or_varying_opacity)
    });
    let Some(start_clone_pos) = first_fading_pos else {
        return start_def;
    };

    let mut parent_for_next: Option<u32> = if start_clone_pos > 0 {
        chain.get(start_clone_pos - 1).map(|&p| p as u32)
    } else {
        None
    };

    for &orig_di in chain.iter().skip(start_clone_pos) {
        if let Some(&cached_di) = cache.get(&orig_di) {
            parent_for_next = Some(cached_di as u32);
            continue;
        }
        let Some(orig_def) = model.deformers.get(orig_di).cloned() else {
            break;
        };
        let mut cloned = orig_def;
        cloned.id = sanitize_deformer_id(model, &cloned.id);
        cloned.parent_part = Some(custom_part_idx);
        cloned.parent_deformer = parent_for_next;
        cloned.visible = true;
        cloned.enabled = true;
        match &mut cloned.kind {
            DeformerKind::Warp(w) => w.opacities.fill(1.0),
            DeformerKind::Rotation(r) => r.opacities.fill(1.0),
            DeformerKind::Bone(b) => b.rotation.opacities.fill(1.0),
        }
        for bs in &mut cloned.blend_shapes {
            bs.opacities.clear();
        }
        let new_di = model.deformers.len();
        model.deformers.push(cloned);
        cache.insert(orig_di, new_di);
        parent_for_next = Some(new_di as u32);
    }

    parent_for_next.map_or(start_def, |p| p as usize)
}

struct BakedArmMesh {
    parent_deformer: Option<usize>,
    binding: Binding,
    positions: Vec<f32>,
    opacities: Vec<f32>,
    draw_orders: Vec<f32>,
    /// Optional `(origin_world, unit_dir_world)` proximal-to-distal limb axis used to sort
    /// triangles so the folded forearm/cuff always renders cleanly over the upper sleeve.
    sort_axis: Option<((f32, f32), (f32, f32))>,
}

fn to_local_deformer(
    puppet: &Puppet,
    deformer: Option<usize>,
    world: (f32, f32),
) -> (f32, f32) {
    let Some(d) = deformer else {
        return world;
    };
    let fwd = |x: f32, y: f32| puppet.deformer_point(d, x, y);
    let mut p = match puppet.model().deformers.get(d).map(|def| &def.kind) {
        Some(DeformerKind::Warp(_)) => (0.5, 0.5),
        _ => (0.0, 0.0),
    };
    for _ in 0..40 {
        let (fx, fy) = fwd(p.0, p.1);
        let (ex, ey) = (world.0 - fx, world.1 - fy);
        if ex.abs() + ey.abs() < 1e-6 {
            break;
        }
        let h = 1e-3;
        let (ax, ay) = fwd(p.0 + h, p.1);
        let (bx, by) = fwd(p.0, p.1 + h);
        let (j00, j10, j01, j11) =
            ((ax - fx) / h, (ay - fy) / h, (bx - fx) / h, (by - fy) / h);
        let det = j00 * j11 - j01 * j10;
        if det.abs() < 1e-12 || !det.is_finite() {
            break;
        }
        let dx = (j11 * ex - j01 * ey) / det;
        let dy = (-j10 * ex + j00 * ey) / det;
        p = (p.0 + dx, p.1 + dy);
    }
    if p.0.is_finite() && p.1.is_finite() {
        p
    } else {
        world
    }
}

fn create_rest_puppet(model: &Model) -> Puppet {
    let mut puppet = Puppet::new(model.clone());
    for (i, param) in model.parameters.iter().enumerate() {
        let def = param.default.clamp(param.min, param.max);
        puppet.set_value(i, def);
    }
    puppet.update();
    puppet
}

fn reset_puppet_to_defaults(puppet: &mut Puppet, model: &Model) {
    for (i, param) in model.parameters.iter().enumerate() {
        let def = param.default.clamp(param.min, param.max);
        puppet.set_value(i, def);
    }
}

fn joint_rest_world(puppet: &Puppet, model: &Model, di: usize) -> (f32, f32) {
    match model.deformers.get(di).map(|d| &d.kind) {
        Some(DeformerKind::Warp(_)) => puppet.deformer_point(di, 0.5, 0.5),
        _ => puppet.deformer_point(di, 0.0, 0.0),
    }
}

fn is_motion_arm_mesh_param(param_id: &str) -> bool {
    let norm = normalize_id(param_id);
    if is_non_motion_arm_param(&norm) {
        return false;
    }
    ["arm", "shoulder", "elbow", "wrist", "hand", "sleeve"]
        .iter()
        .any(|tok| norm.contains(tok))
}

fn build_axis_keys(
    min: f32,
    default: f32,
    max: f32,
    extra: &[f32],
    cap: usize,
) -> Vec<f32> {
    let lo = min.min(max);
    let hi = min.max(max);
    let mid = default.clamp(lo, hi);
    let mut keys = vec![lo, mid, hi];
    let sort_dedup = |list: &mut Vec<f32>| {
        list.sort_by(|a, b| a.total_cmp(b));
        list.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
    };
    sort_dedup(&mut keys);

    for &k in extra {
        if keys.len() >= cap {
            break;
        }
        let ck = k.clamp(lo, hi);
        if !keys.iter().any(|&ex| (ex - ck).abs() < 1e-4) {
            keys.push(ck);
            sort_dedup(&mut keys);
        }
    }

    let min_span = ((hi - lo) * 0.05).max(1e-3);
    while keys.len() < cap {
        let mut best_span: Option<(usize, f32)> = None;
        for (idx, win) in keys.windows(2).enumerate() {
            if let (Some(&a), Some(&b)) = (win.first(), win.get(1)) {
                let span = b - a;
                if span > min_span && best_span.is_none_or(|(_, bs)| span > bs) {
                    best_span = Some((idx, span));
                }
            }
        }
        let Some((idx, _)) = best_span else {
            break;
        };
        if let (Some(&a), Some(&b)) = (keys.get(idx), keys.get(idx + 1)) {
            keys.insert(idx + 1, (a + b) * 0.5);
        } else {
            break;
        }
    }

    // Guarantee exact boundary & default keys are present after dedup.
    if let Some(first) = keys.first_mut() {
        *first = lo;
    }
    if let Some(last) = keys.last_mut() {
        *last = hi;
    }
    keys
}

fn smootherstep01(t: f32) -> f32 {
    let s = t.clamp(0.0, 1.0);
    s * s * s * (s * (s * 6.0 - 15.0) + 10.0)
}

enum ShoulderDriver {
    Deformer {
        def_idx: usize,
        rest_locals: Vec<(f32, f32)>,
    },
    Idw {
        samples: Vec<(usize, usize)>,
        sample_rest_body: Vec<(f32, f32)>,
        neighbors: Vec<Vec<(usize, f32)>>,
    },
}

struct ShoulderSideRig {
    param_idx: usize,
    extra_keys: Vec<f32>,
    shoulder_pivot: (f32, f32),
    arm_mid: (f32, f32),
    driver: ShoulderDriver,
}

fn collect_body_ancestor_params(model: &Model, body_deformer: Option<usize>) -> HashSet<usize> {
    let mut set = HashSet::new();
    let mut cur = body_deformer;
    let mut hops = 0usize;
    while let Some(di) = cur
        && hops < model.deformers.len()
    {
        if let Some(def) = model.deformers.get(di) {
            for ax in &def.binding.axes {
                set.insert(ax.parameter as usize);
            }
            cur = def.parent_deformer.map(|p| p as usize);
        } else {
            break;
        }
        hops += 1;
    }
    set
}

fn resolve_shoulder_side_rig(
    base_model: &Model,
    rest_puppet: &Puppet,
    body_deformer: Option<usize>,
    body_ancestor_params: &HashSet<usize>,
    target: &AttachTarget,
    world_points: &[(f32, f32)],
    excluded_param: Option<usize>,
) -> Option<ShoulderSideRig> {
    let chain = resolve_arm_chain(base_model, target);
    if chain.top_deformer.is_none() && chain.joints.is_empty() && chain.arm_part.is_none() {
        return None;
    }

    let joint_pivots: Vec<(usize, (f32, f32))> = chain
        .joints
        .iter()
        .filter_map(|&di| {
            let p = joint_rest_world(rest_puppet, base_model, di);
            (p.0.is_finite() && p.1.is_finite()).then_some((di, p))
        })
        .collect();

    let arm_meshes: Vec<usize> = base_model
        .art_meshes
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            if !m.visible || !m.enabled || m.indices.is_empty() {
                return false;
            }
            if let Some(ap) = chain.arm_part {
                m.parent_part == Some(ap as u32)
            } else {
                m.parent_deformer
                    .is_some_and(|pd| chain.joints.contains(&(pd as usize)))
            }
        })
        .map(|(mi, _)| mi)
        .collect();

    let mut raw_samples: Vec<(usize, usize)> = Vec::new();
    for &mi in &arm_meshes {
        if rest_puppet.mesh_geometry(mi).is_none() {
            continue;
        }
        if let Some(m) = base_model.art_meshes.get(mi) {
            for vi in 0..(m.vertex_count as usize) {
                raw_samples.push((mi, vi));
            }
        }
    }
    let sample_stride = (raw_samples.len() / 160).max(1);
    let arm_samples: Vec<(usize, usize)> = raw_samples
        .into_iter()
        .step_by(sample_stride)
        .take(160)
        .collect();

    // Candidate deformer parameters ordered from proximal (shoulder) to distal (elbow).
    let mut param_extra_keys: HashMap<usize, Vec<f32>> = HashMap::new();
    let mut def_candidates: Vec<(usize, usize)> = Vec::new();
    for &di in chain.joints.iter().take(2) {
        if let Some(def) = base_model.deformers.get(di) {
            for ax in &def.binding.axes {
                let pi = ax.parameter as usize;
                if excluded_param == Some(pi) || body_ancestor_params.contains(&pi) {
                    continue;
                }
                let valid = base_model.parameters.get(pi).is_some_and(|p| {
                    !p.blend_shape
                        && (p.max - p.min).abs() > 1e-4
                        && !is_non_motion_arm_param(&normalize_id(&p.id))
                });
                if !valid {
                    continue;
                }
                if !def_candidates.iter().any(|&(existing_pi, _)| existing_pi == pi) {
                    def_candidates.push((pi, di));
                }
                param_extra_keys
                    .entry(pi)
                    .or_default()
                    .extend_from_slice(&ax.keys);
            }
        }
    }

    let mut mesh_candidates: Vec<usize> = Vec::new();
    if def_candidates.is_empty() {
        for &mi in &arm_meshes {
            let Some(mesh) = base_model.art_meshes.get(mi) else {
                continue;
            };
            let has_zero_opacity = mesh.opacities.iter().any(|&o| o <= 0.05);
            let has_visible_opacity = mesh.opacities.iter().any(|&o| o > 0.1);
            if has_zero_opacity && has_visible_opacity {
                continue;
            }
            for ax in &mesh.binding.axes {
                let pi = ax.parameter as usize;
                if excluded_param == Some(pi) || body_ancestor_params.contains(&pi) {
                    continue;
                }
                let Some(param) = base_model.parameters.get(pi) else {
                    continue;
                };
                if param.blend_shape
                    || (param.max - param.min).abs() <= 1e-4
                    || !is_motion_arm_mesh_param(&param.id)
                {
                    continue;
                }
                if !mesh_candidates.contains(&pi) {
                    mesh_candidates.push(pi);
                }
                param_extra_keys
                    .entry(pi)
                    .or_default()
                    .extend_from_slice(&ax.keys);
            }
        }
    }

    let mut probe_puppet = create_rest_puppet(base_model);

    // Measure actual displacement in world space to select the strongest shoulder driver.
    // Strictly prefer the proximal shoulder deformer (chain.joints[0]) whenever it moves
    // appreciably; only fall back to the elbow deformer if the shoulder has no moving axes.
    let mut best_def: Option<(usize, usize, bool, f32)> = None;
    for (pi, def_idx) in def_candidates {
        let Some(param) = base_model.parameters.get(pi) else {
            continue;
        };
        let mut max_disp = 0.0f32;
        for test_val in [param.min, param.max] {
            reset_puppet_to_defaults(&mut probe_puppet, base_model);
            probe_puppet.set_value(pi, test_val);
            probe_puppet.update();
            // Probe a synthetic lever arm point offset from the deformer pivot so pure rotations register strongly.
            let probe_offset = 100.0f32;
            let rest_p0 = joint_rest_world(rest_puppet, base_model, def_idx);
            let rest_px = match base_model.deformers.get(def_idx).map(|d| &d.kind) {
                Some(DeformerKind::Warp(_)) => rest_puppet.deformer_point(def_idx, 1.0, 0.5),
                _ => rest_puppet.deformer_point(def_idx, probe_offset, 0.0),
            };
            let rest_py = match base_model.deformers.get(def_idx).map(|d| &d.kind) {
                Some(DeformerKind::Warp(_)) => rest_puppet.deformer_point(def_idx, 0.5, 1.0),
                _ => rest_puppet.deformer_point(def_idx, 0.0, probe_offset),
            };
            let pose_p0 = joint_rest_world(&probe_puppet, base_model, def_idx);
            let pose_px = match base_model.deformers.get(def_idx).map(|d| &d.kind) {
                Some(DeformerKind::Warp(_)) => probe_puppet.deformer_point(def_idx, 1.0, 0.5),
                _ => probe_puppet.deformer_point(def_idx, probe_offset, 0.0),
            };
            let pose_py = match base_model.deformers.get(def_idx).map(|d| &d.kind) {
                Some(DeformerKind::Warp(_)) => probe_puppet.deformer_point(def_idx, 0.5, 1.0),
                _ => probe_puppet.deformer_point(def_idx, 0.0, probe_offset),
            };
            let d0 = (pose_p0.0 - rest_p0.0).hypot(pose_p0.1 - rest_p0.1);
            let dx = (pose_px.0 - rest_px.0).hypot(pose_px.1 - rest_px.1);
            let dy = (pose_py.0 - rest_py.0).hypot(pose_py.1 - rest_py.1);
            max_disp = max_disp.max(d0).max(dx).max(dy);
        }
        let is_top_joint = chain.joints.first() == Some(&def_idx);
        let better = match best_def {
            None => true,
            Some((_, _, prev_top, prev_disp)) => {
                (is_top_joint && !prev_top)
                    || (is_top_joint == prev_top && max_disp > prev_disp)
            }
        };
        if max_disp > 1.0 && better {
            best_def = Some((pi, def_idx, is_top_joint, max_disp));
        }
    }

    let mut chosen_mesh: Option<(usize, f32)> = None;
    if best_def.is_none() && !arm_samples.is_empty() {
        for pi in mesh_candidates {
            let Some(param) = base_model.parameters.get(pi) else {
                continue;
            };
            let mut max_disp = 0.0f32;
            for test_val in [param.min, param.max] {
                reset_puppet_to_defaults(&mut probe_puppet, base_model);
                probe_puppet.set_value(pi, test_val);
                probe_puppet.update();
                for &(mi, vi) in &arm_samples {
                    if let (Some(rg), Some(pg)) = (
                        rest_puppet.mesh_geometry(mi),
                        probe_puppet.mesh_geometry(mi),
                    ) && let (Some(&rx), Some(&ry), Some(&px), Some(&py)) = (
                        rg.positions.get(vi * 2),
                        rg.positions.get(vi * 2 + 1),
                        pg.positions.get(vi * 2),
                        pg.positions.get(vi * 2 + 1),
                    ) {
                        let d = (px - rx).hypot(py - ry);
                        if d > max_disp {
                            max_disp = d;
                        }
                    }
                }
            }
            if max_disp > 1.0 && chosen_mesh.is_none_or(|(_, bs)| max_disp > bs) {
                chosen_mesh = Some((pi, max_disp));
            }
        }
    }

    // Compute arm rest centroid for vertical taper & fallback pivot.
    let mut sum_x = 0.0f32;
    let mut sum_y = 0.0f32;
    let mut cnt = 0.0f32;
    let mut valid_samples: Vec<(usize, usize)> = Vec::new();
    let mut sample_rest_world: Vec<(f32, f32)> = Vec::new();
    for &(mi, vi) in &arm_samples {
        if let Some(g) = rest_puppet.mesh_geometry(mi)
            && let (Some(&x), Some(&y)) = (g.positions.get(vi * 2), g.positions.get(vi * 2 + 1))
            && x.is_finite()
            && y.is_finite()
        {
            sum_x += x;
            sum_y += y;
            cnt += 1.0;
            valid_samples.push((mi, vi));
            sample_rest_world.push((x, y));
        }
    }

    if let Some((pi, def_idx, _, _)) = best_def {
        let shoulder_pivot = joint_pivots
            .iter()
            .find(|&&(di, _)| di == def_idx)
            .map(|&(_, p)| p)
            .or_else(|| joint_pivots.first().map(|&(_, p)| p))
            .unwrap_or_else(|| {
                if cnt > 0.0 {
                    (sum_x / cnt, sum_y / cnt)
                } else {
                    (0.0, 0.0)
                }
            });
        let arm_mid = joint_pivots
            .get(1)
            .filter(|&&(di, _)| di != def_idx)
            .map(|&(_, p)| p)
            .or_else(|| {
                if cnt > 0.0 {
                    Some((sum_x / cnt, sum_y / cnt))
                } else {
                    None
                }
            })
            .unwrap_or((shoulder_pivot.0, shoulder_pivot.1 - 120.0));
        let rest_locals: Vec<(f32, f32)> = world_points
            .iter()
            .map(|&wp| to_local_deformer(rest_puppet, Some(def_idx), wp))
            .collect();
        let extra_keys = param_extra_keys.remove(&pi).unwrap_or_default();
        return Some(ShoulderSideRig {
            param_idx: pi,
            extra_keys,
            shoulder_pivot,
            arm_mid,
            driver: ShoulderDriver::Deformer {
                def_idx,
                rest_locals,
            },
        });
    }

    if let Some((pi, _)) = chosen_mesh
        && !valid_samples.is_empty()
    {
        let mut top_y = f32::NEG_INFINITY;
        let mut top_sum_x = 0.0f32;
        let mut top_cnt = 0.0f32;
        for &(_, sy) in &sample_rest_world {
            if sy > top_y {
                top_y = sy;
            }
        }
        let cutoff = top_y - 45.0;
        for &(sx, sy) in &sample_rest_world {
            if sy >= cutoff {
                top_sum_x += sx;
                top_cnt += 1.0;
            }
        }
        let shoulder_pivot = joint_pivots.first().map(|&(_, p)| p).unwrap_or_else(|| {
            if top_cnt > 0.0 {
                (top_sum_x / top_cnt, top_y)
            } else {
                (sum_x / cnt.max(1.0), sum_y / cnt.max(1.0))
            }
        });
        let arm_mid = (sum_x / cnt.max(1.0), sum_y / cnt.max(1.0));
        let sample_rest_body: Vec<(f32, f32)> = sample_rest_world
            .iter()
            .map(|&sw| to_local_deformer(rest_puppet, body_deformer, sw))
            .collect();

        const K_NEIGHBORS: usize = 8;
        const SIGMA_SQ: f32 = 40.0 * 40.0;
        let mut neighbors: Vec<Vec<(usize, f32)>> = Vec::with_capacity(world_points.len());
        for &wp in world_points {
            let mut dists: Vec<(usize, f32)> = sample_rest_world
                .iter()
                .enumerate()
                .map(|(si, &sp)| {
                    let dx = wp.0 - sp.0;
                    let dy = wp.1 - sp.1;
                    (si, dx * dx + dy * dy)
                })
                .collect();
            dists.sort_by(|a, b| a.1.total_cmp(&b.1));
            dists.truncate(K_NEIGHBORS);
            let mut weights: Vec<(usize, f32)> = dists
                .into_iter()
                .map(|(si, d2)| (si, 1.0 / (d2 + SIGMA_SQ)))
                .collect();
            let total_w: f32 = weights.iter().map(|x| x.1).sum();
            if total_w > 0.0 {
                for (_, w) in &mut weights {
                    *w /= total_w;
                }
            }
            neighbors.push(weights);
        }

        let extra_keys = param_extra_keys.remove(&pi).unwrap_or_default();
        return Some(ShoulderSideRig {
            param_idx: pi,
            extra_keys,
            shoulder_pivot,
            arm_mid,
            driver: ShoulderDriver::Idw {
                samples: valid_samples,
                sample_rest_body,
                neighbors,
            },
        });
    }

    None
}

/// Hybrid torso + shoulders binding (`AttachTarget::BodyWithArms`):
/// Parents the mesh directly under the BODY deformer (inheriting body angle/breath/sway for free),
/// then bakes smooth residual vertex deformations driven by the left and right shoulder axes.
/// Chest center and lower waist hem remain locked to BODY while outer shoulder caps flex smoothly.
fn try_bake_body_with_arms_binding(
    base_model: &Model,
    world_points: &[(f32, f32)],
    opacity: f32,
    draw_order: f32,
) -> Option<BakedArmMesh> {
    if world_points.is_empty() || base_model.parameters.is_empty() {
        return None;
    }

    let body_deformer = resolve_anchor_with_custom(base_model, &AttachTarget::Body, None);
    let body_ancestor_params = collect_body_ancestor_params(base_model, body_deformer);
    let rest_puppet = create_rest_puppet(base_model);

    let rig_r = resolve_shoulder_side_rig(
        base_model,
        &rest_puppet,
        body_deformer,
        &body_ancestor_params,
        &AttachTarget::ArmR,
        world_points,
        None,
    );
    let excluded = rig_r.as_ref().map(|r| r.param_idx);
    let rig_l = resolve_shoulder_side_rig(
        base_model,
        &rest_puppet,
        body_deformer,
        &body_ancestor_params,
        &AttachTarget::ArmL,
        world_points,
        excluded,
    );

    let mut active_sides: Vec<ShoulderSideRig> = Vec::with_capacity(2);
    if let Some(r) = rig_r {
        active_sides.push(r);
    }
    if let Some(l) = rig_l {
        active_sides.push(l);
    }
    if active_sides.is_empty() {
        return None;
    }

    let cap = if active_sides.len() == 1 { 9 } else { 7 };
    let mut axes: Vec<BindingAxis> = Vec::with_capacity(active_sides.len());
    for side in &active_sides {
        let Some(param) = base_model.parameters.get(side.param_idx) else {
            return None;
        };
        let keys = build_axis_keys(param.min, param.default, param.max, &side.extra_keys, cap);
        axes.push(BindingAxis {
            parameter: side.param_idx as u32,
            keys,
        });
    }
    let binding = Binding {
        axes,
        curves: Vec::new(),
    };
    let keyform_count = binding.keyform_count();
    if keyform_count <= 1 {
        return None;
    }

    // Compute torso midline from both shoulder pivots when available, else from mesh bounds.
    let (x_mid, fallback_half_span) = if let (Some(s0), Some(s1)) =
        (active_sides.first(), active_sides.get(1))
    {
        (
            (s0.shoulder_pivot.0 + s1.shoulder_pivot.0) * 0.5,
            ((s1.shoulder_pivot.0 - s0.shoulder_pivot.0).abs() * 0.5).max(30.0),
        )
    } else {
        let mut min_x = f32::INFINITY;
        let mut max_x = f32::NEG_INFINITY;
        for &(wx, _) in world_points {
            if wx < min_x {
                min_x = wx;
            }
            if wx > max_x {
                max_x = wx;
            }
        }
        let span = ((max_x - min_x) * 0.5).max(30.0);
        ((min_x + max_x) * 0.5, span)
    };

    // Per-side spatial blend weights: 0 on center chest/fitted waist, smooth quintic ramp to 1
    // on outer shoulder cap, plus a gentle soft cloth-drape tail on wide cape wings flaring
    // outside the ribcage (> 1.65 * shoulder half-span).
    let side_weights: Vec<Vec<f32>> = active_sides
        .iter()
        .map(|side| {
            let mut offset = side.shoulder_pivot.0 - x_mid;
            if offset.abs() < 10.0 {
                offset = fallback_half_span * if offset < 0.0 { -1.0 } else { 1.0 };
            }
            let half_span = offset.abs().max(fallback_half_span);
            let side_sign = if offset < 0.0 { -1.0 } else { 1.0 };
            let x_inner = x_mid + offset * 0.35;
            let x_outer = x_mid + offset * 1.25;
            let denom = x_outer - x_inner;
            let arm_len = (side.arm_mid.1 - side.shoulder_pivot.1).abs().max(40.0);
            let down_sign = if side.arm_mid.1 < side.shoulder_pivot.1 {
                -1.0
            } else {
                1.0
            };
            let fade_start = arm_len * 0.35;
            let fade_end = arm_len * 0.85;
            let vert_span = (fade_end - fade_start).max(1.0);
            let wing_vert_span = (arm_len * 2.1).max(1.0);

            world_points
                .iter()
                .map(|&wp| {
                    if denom.abs() < 1e-3 {
                        return 0.0;
                    }
                    let lat = smootherstep01((wp.0 - x_inner) / denom);
                    let below_sh = (wp.1 - side.shoulder_pivot.1) * down_sign;
                    let vert = if below_sh <= fade_start {
                        1.0
                    } else if below_sh >= fade_end {
                        0.0
                    } else {
                        1.0 - smootherstep01((below_sh - fade_start) / vert_span)
                    };
                    let cap_w = lat * vert;

                    let side_out = (wp.0 - x_mid) * side_sign;
                    let wing_lat = smootherstep01((side_out - half_span * 1.65) / (half_span * 0.70));
                    let wing_w = if wing_lat > 0.0 && below_sh > fade_start {
                        let wing_falloff =
                            1.0 - smootherstep01((below_sh - fade_start) / wing_vert_span);
                        wing_lat * wing_falloff * 0.24
                    } else {
                        0.0
                    };
                    cap_w.max(wing_w).clamp(0.0, 1.0)
                })
                .collect()
        })
        .collect();

    let rest_in_body: Vec<(f32, f32)> = world_points
        .iter()
        .map(|&wp| to_local_deformer(&rest_puppet, body_deformer, wp))
        .collect();

    let mut positions_flat = Vec::with_capacity(keyform_count * world_points.len() * 2);
    let mut pose_puppet = create_rest_puppet(base_model);

    for kf in 0..keyform_count {
        reset_puppet_to_defaults(&mut pose_puppet, base_model);
        let mut rem = kf;
        for ax in &binding.axes {
            let len = ax.keys.len().max(1);
            let ki = rem % len;
            rem /= len;
            if let Some(&val) = ax.keys.get(ki) {
                pose_puppet.set_value(ax.parameter as usize, val);
            }
        }
        pose_puppet.update();

        // Precompute IDW sample deltas in body_deformer local space once per keyform for any IDW side.
        let idw_deltas: Vec<Option<Vec<(f32, f32)>>> = active_sides
            .iter()
            .map(|side| match &side.driver {
                ShoulderDriver::Deformer { .. } => None,
                ShoulderDriver::Idw {
                    samples,
                    sample_rest_body,
                    ..
                } => {
                    let deltas = samples
                        .iter()
                        .zip(sample_rest_body.iter())
                        .map(|(&(mi, vi), &sr)| {
                            if let Some(g) = pose_puppet.mesh_geometry(mi)
                                && let (Some(&px), Some(&py)) =
                                    (g.positions.get(vi * 2), g.positions.get(vi * 2 + 1))
                                && px.is_finite()
                                && py.is_finite()
                            {
                                let moved_body =
                                    to_local_deformer(&pose_puppet, body_deformer, (px, py));
                                (moved_body.0 - sr.0, moved_body.1 - sr.1)
                            } else {
                                (0.0, 0.0)
                            }
                        })
                        .collect();
                    Some(deltas)
                }
            })
            .collect();

        for (vi, &rest_p) in rest_in_body.iter().enumerate() {
            let mut out_x = rest_p.0;
            let mut out_y = rest_p.1;
            let mut w_sum = 0.0f32;
            let mut acc_dx = 0.0f32;
            let mut acc_dy = 0.0f32;

            for (si, side) in active_sides.iter().enumerate() {
                let w = side_weights
                    .get(si)
                    .and_then(|arr| arr.get(vi).copied())
                    .unwrap_or(0.0);
                if w <= 1e-4 {
                    continue;
                }
                let (dx, dy) = match &side.driver {
                    ShoulderDriver::Deformer {
                        def_idx,
                        rest_locals,
                    } => {
                        if let Some(&loc) = rest_locals.get(vi) {
                            let moved_world = pose_puppet.deformer_point(*def_idx, loc.0, loc.1);
                            let moved_body =
                                to_local_deformer(&pose_puppet, body_deformer, moved_world);
                            (moved_body.0 - rest_p.0, moved_body.1 - rest_p.1)
                        } else {
                            (0.0, 0.0)
                        }
                    }
                    ShoulderDriver::Idw { neighbors, .. } => {
                        let mut sx = 0.0f32;
                        let mut sy = 0.0f32;
                        if let (Some(Some(deltas)), Some(nbrs)) =
                            (idw_deltas.get(si), neighbors.get(vi))
                        {
                            for &(sample_idx, nw) in nbrs {
                                if let Some(&(sdx, sdy)) = deltas.get(sample_idx) {
                                    sx += sdx * nw;
                                    sy += sdy * nw;
                                }
                            }
                        }
                        (sx, sy)
                    }
                };
                if dx.is_finite() && dy.is_finite() {
                    w_sum += w;
                    acc_dx += w * dx;
                    acc_dy += w * dy;
                }
            }

            if w_sum > 1.0 {
                let inv = 1.0 / w_sum;
                out_x += acc_dx * inv;
                out_y += acc_dy * inv;
            } else {
                out_x += acc_dx;
                out_y += acc_dy;
            }
            positions_flat.push(out_x);
            positions_flat.push(out_y);
        }
    }

    Some(BakedArmMesh {
        parent_deformer: body_deformer,
        binding,
        positions: positions_flat,
        opacities: vec![opacity.clamp(0.0, 1.0); keyform_count],
        draw_orders: vec![draw_order.clamp(0.0, 1000.0); keyform_count],
        sort_axis: None,
    })
}

/// Hybrid head + torso binding (`AttachTarget::HeadWithBody`):
/// Parents the mesh under `LCA(head_deformer, body_deformer)` so sibling torso warps
/// (like `B_BODY_07` on Konofan/Rem rigs) never extrapolate above the neck.
/// Bakes HEAD axes (Angle X/Y/Z) plus any torso lean below the LCA (e.g. Body Angle X),
/// blending smoothly across the anatomical chin-to-collarbone zone with quintic smootherstep.
fn try_bake_head_with_body_binding(
    base_model: &Model,
    world_points: &[(f32, f32)],
    opacity: f32,
    draw_order: f32,
) -> Option<BakedArmMesh> {
    if world_points.is_empty() || base_model.parameters.is_empty() {
        return None;
    }

    let body_deformer = resolve_anchor_with_custom(base_model, &AttachTarget::Body, None);
    let fallback_head = resolve_anchor_with_custom(base_model, &AttachTarget::Head, None)?;
    let rest_puppet = create_rest_puppet(base_model);

    // Helper: check if a deformer descends from `ancestor`.
    let descends_from = |start: Option<usize>, ancestor: usize| -> bool {
        let mut c = start;
        let mut h = 0usize;
        while let Some(di) = c
            && h < base_model.deformers.len()
        {
            if di == ancestor {
                return true;
            }
            c = base_model
                .deformers
                .get(di)
                .and_then(|d| d.parent_deformer.map(|p| p as usize));
            h += 1;
        }
        false
    };

    // Helper: collect deformer chain from `start` up to root.
    let ancestor_chain = |start: usize| -> Vec<usize> {
        let mut out = Vec::new();
        let mut c = Some(start);
        let mut h = 0usize;
        while let Some(di) = c
            && h < base_model.deformers.len()
        {
            out.push(di);
            c = base_model
                .deformers
                .get(di)
                .and_then(|d| d.parent_deformer.map(|p| p as usize));
            h += 1;
        }
        out
    };

    // Prefer the deformer under PartHead that actually owns the widest face/head meshes
    // (avoids empty wide hair warps like Warp9 when Warp42 drives the real head skin).
    let mut head_deformer = fallback_head;
    let mut best_area = 0.0f32;
    let mut head_def_counts: HashMap<usize, (usize, f32, f32, f32, f32)> = HashMap::new();
    for (mi, mesh) in base_model.art_meshes.iter().enumerate() {
        let is_head_part = mesh
            .parent_part
            .and_then(|pi| base_model.parts.get(pi as usize))
            .is_some_and(|p| {
                let low = p.id.to_ascii_lowercase();
                (low.contains("head") || low.contains("face"))
                    && !low.contains("hair")
                    && !low.contains("eye")
                    && !low.contains("brow")
                    && !low.contains("mouth")
                    && !low.contains("cheek")
            });
        if !is_head_part {
            continue;
        }
        let Some(di) = mesh.parent_deformer.map(|d| d as usize) else {
            continue;
        };
        let Some(def) = base_model.deformers.get(di) else {
            continue;
        };
        let has_angle_xy = def.binding.axes.iter().any(|ax| {
            base_model
                .parameters
                .get(ax.parameter as usize)
                .is_some_and(|par| {
                    let low = par.id.to_ascii_lowercase().replace('_', "");
                    low.contains("anglex") || low.contains("angley")
                })
        });
        if !has_angle_xy {
            continue;
        }
        let Some(geom) = rest_puppet.mesh_geometry(mi) else {
            continue;
        };
        let entry = head_def_counts
            .entry(di)
            .or_insert((0, f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY));
        entry.0 += 1;
        for pair in geom.positions.chunks_exact(2) {
            let px = pair.first().copied().unwrap_or(0.0);
            let py = pair.get(1).copied().unwrap_or(0.0);
            if px.is_finite() && py.is_finite() {
                entry.1 = entry.1.min(px);
                entry.2 = entry.2.min(py);
                entry.3 = entry.3.max(px);
                entry.4 = entry.4.max(py);
            }
        }
    }
    for (di, (cnt, minx, miny, maxx, maxy)) in head_def_counts {
        if cnt > 0 && maxx > minx && maxy > miny {
            let area = (maxx - minx) * (maxy - miny);
            if area > best_area {
                best_area = area;
                head_deformer = di;
            }
        }
    }

    if Some(head_deformer) == body_deformer {
        return None;
    }

    // Parent under LCA(head_deformer, body_deformer) so sibling torso warps
    // never get extrapolated above the neck.
    let head_ancestors = ancestor_chain(head_deformer);
    let parent_deformer = body_deformer.and_then(|bd| {
        let body_ancestors: HashSet<usize> = ancestor_chain(bd).into_iter().collect();
        head_ancestors
            .iter()
            .copied()
            .find(|di| body_ancestors.contains(di))
    });
    let body_is_ancestor_of_head = body_deformer.is_some() && parent_deformer == body_deformer;
    let parent_ancestor_params = collect_body_ancestor_params(base_model, parent_deformer);

    let is_face_detail_param = |id: &str| -> bool {
        let low = id.to_ascii_lowercase();
        [
            "eye", "brow", "mouth", "cheek", "tear", "blush", "smile", "open", "form", "lip",
            "pupil", "ball", "hair", "fluffy", "flour", "hand", "arm", "leg", "foot", "skirt",
            "bast", "sholder", "shoulder",
        ]
        .iter()
        .any(|tok| low.contains(tok))
    };
    let head_axis_priority = |id: &str| -> u8 {
        let low = id.to_ascii_lowercase().replace('_', "");
        if low.contains("anglez") && !low.contains("body") {
            0
        } else if low.contains("anglex") && !low.contains("body") {
            1
        } else if low.contains("angley") && !low.contains("body") {
            2
        } else if low.contains("bodyanglex") {
            3
        } else if low.contains("bodyangley") {
            4
        } else if low.contains("bodyanglez") {
            5
        } else if low.contains("head") {
            6
        } else {
            7
        }
    };

    // Collect candidate parameters from head_deformer -> parent_deformer AND body_deformer -> parent_deformer.
    let mut param_extra_keys: HashMap<usize, Vec<f32>> = HashMap::new();
    let mut candidate_order: Vec<(u8, usize)> = Vec::new();
    let mut seen_params: HashSet<usize> = HashSet::new();

    let mut branches: Vec<usize> = vec![head_deformer];
    if let Some(bd) = body_deformer
        && !body_is_ancestor_of_head
    {
        branches.push(bd);
    }
    for branch_start in branches {
        let mut cur = Some(branch_start);
        let mut hops = 0usize;
        while let Some(di) = cur
            && hops < base_model.deformers.len()
        {
            if Some(di) == parent_deformer {
                break;
            }
            if let Some(def) = base_model.deformers.get(di) {
                for ax in &def.binding.axes {
                    let pi = ax.parameter as usize;
                    if parent_ancestor_params.contains(&pi) {
                        continue;
                    }
                    let Some(param) = base_model.parameters.get(pi) else {
                        continue;
                    };
                    if param.blend_shape
                        || (param.max - param.min).abs() <= 1e-4
                        || is_face_detail_param(&param.id)
                    {
                        continue;
                    }
                    param_extra_keys
                        .entry(pi)
                        .or_default()
                        .extend_from_slice(&ax.keys);
                    if seen_params.insert(pi) {
                        candidate_order.push((head_axis_priority(&param.id), pi));
                    }
                }
                cur = def.parent_deformer.map(|p| p as usize);
            } else {
                break;
            }
            hops += 1;
        }
    }

    if candidate_order.is_empty() {
        return None;
    }

    // Probe actual world-space motion of head_deformer / body_deformer for each candidate parameter.
    let mut probe_puppet = create_rest_puppet(base_model);
    let mut moving: Vec<(u8, usize, f32)> = Vec::new();
    let measure_def_disp = |def_idx: usize, p_rest: &Puppet, p_pose: &Puppet| -> f32 {
        let is_warp = matches!(
            base_model.deformers.get(def_idx).map(|d| &d.kind),
            Some(DeformerKind::Warp(_))
        );
        let samples: [(f32, f32); 3] = if is_warp {
            [(0.5, 0.5), (1.0, 0.5), (0.5, 1.0)]
        } else {
            [(0.0, 0.0), (100.0, 0.0), (0.0, 100.0)]
        };
        let mut mx = 0.0f32;
        for (sx, sy) in samples {
            let r = p_rest.deformer_point(def_idx, sx, sy);
            let p = p_pose.deformer_point(def_idx, sx, sy);
            let d = ((p.0 - r.0).powi(2) + (p.1 - r.1).powi(2)).sqrt();
            if d.is_finite() && d > mx {
                mx = d;
            }
        }
        mx
    };

    for (prio, pi) in candidate_order {
        let Some(param) = base_model.parameters.get(pi) else {
            continue;
        };
        let mut max_disp = 0.0f32;
        for test_val in [param.min, param.max] {
            reset_puppet_to_defaults(&mut probe_puppet, base_model);
            probe_puppet.set_value(pi, test_val);
            probe_puppet.update();
            max_disp = max_disp.max(measure_def_disp(head_deformer, &rest_puppet, &probe_puppet));
            if let Some(bd) = body_deformer
                && !body_is_ancestor_of_head
            {
                max_disp = max_disp.max(measure_def_disp(bd, &rest_puppet, &probe_puppet));
            }
        }
        if max_disp > 0.5 {
            moving.push((prio, pi, max_disp));
        }
    }

    if moving.is_empty() {
        return None;
    }

    moving.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| b.2.total_cmp(&a.2)));
    let max_axes = if body_is_ancestor_of_head { 3 } else { 4 };
    moving.truncate(max_axes);

    let axis_count = moving.len();
    let mut axes: Vec<BindingAxis> = Vec::with_capacity(axis_count);
    for (idx, &(prio, pi, _)) in moving.iter().enumerate() {
        let Some(param) = base_model.parameters.get(pi) else {
            return None;
        };
        let cap = match (axis_count, idx) {
            (1, _) => 9,
            (2, _) => 5,
            (3, 0) => 5,
            (3, _) => 3,
            // 4 axes: give Angle Z (prio 0) 5 keys so tilt arcs stay circular & accurate
            (_, _) if prio == 0 => 5,
            _ => 3,
        };
        let extras = param_extra_keys.get(&pi).map(Vec::as_slice).unwrap_or(&[]);
        let keys = build_axis_keys(param.min, param.default, param.max, extras, cap);
        axes.push(BindingAxis {
            parameter: pi as u32,
            keys,
        });
    }

    let binding = Binding {
        axes,
        curves: Vec::new(),
    };
    let keyform_count = binding.keyform_count();
    if keyform_count <= 1 {
        return None;
    }

    // Estimate head and body vertical bounds using PartHead meshes (fallback to deformer descendants).
    let mut head_min_y = f32::INFINITY;
    let mut head_max_y = f32::NEG_INFINITY;
    let mut body_sum_y = 0.0f32;
    let mut body_cnt = 0usize;
    for (mi, mesh) in base_model.art_meshes.iter().enumerate() {
        let part_low = mesh
            .parent_part
            .and_then(|pi| base_model.parts.get(pi as usize))
            .map(|p| p.id.to_ascii_lowercase());
        let pdef = mesh.parent_deformer.map(|d| d as usize);
        let in_head = part_low.as_deref().is_some_and(|low| {
            (low.contains("head") || low.contains("face")) && !low.contains("hair")
        }) || descends_from(pdef, head_deformer);
        let in_body = !in_head
            && (part_low
                .as_deref()
                .is_some_and(|low| low.contains("upperbody") || low.contains("body"))
                || body_deformer.is_some_and(|bd| descends_from(pdef, bd)));
        if !in_head && !in_body {
            continue;
        }
        let Some(geom) = rest_puppet.mesh_geometry(mi) else {
            continue;
        };
        for pair in geom.positions.chunks_exact(2) {
            let py = pair.get(1).copied().unwrap_or(0.0);
            if !py.is_finite() {
                continue;
            }
            if in_head {
                if py < head_min_y {
                    head_min_y = py;
                }
                if py > head_max_y {
                    head_max_y = py;
                }
            } else if in_body {
                body_sum_y += py;
                body_cnt += 1;
            }
        }
    }

    let up_sign = if head_min_y <= head_max_y && body_cnt > 0 {
        let head_mid_y = (head_min_y + head_max_y) * 0.5;
        let body_mid_y = body_sum_y / body_cnt as f32;
        if head_mid_y < body_mid_y {
            -1.0
        } else {
            1.0
        }
    } else {
        1.0
    };

    let (u_neck_bottom, u_chin_top) = if head_min_y.is_finite()
        && head_max_y.is_finite()
        && (head_max_y - head_min_y) > 10.0
    {
        let h_min_u = (head_min_y * up_sign).min(head_max_y * up_sign);
        let h_max_u = (head_min_y * up_sign).max(head_max_y * up_sign);
        let span = (h_max_u - h_min_u).max(20.0);
        (h_min_u - span * 0.35, h_min_u + span * 0.18)
    } else {
        let mut min_u = f32::INFINITY;
        let mut max_u = f32::NEG_INFINITY;
        for &(_, wy) in world_points {
            let u = wy * up_sign;
            if u < min_u {
                min_u = u;
            }
            if u > max_u {
                max_u = u;
            }
        }
        let span = (max_u - min_u).max(20.0);
        (min_u + span * 0.05, min_u + span * 0.50)
    };
    let trans_span = (u_chin_top - u_neck_bottom).max(1.0);

    let head_weights: Vec<f32> = world_points
        .iter()
        .map(|&(_, wy)| smootherstep01((wy * up_sign - u_neck_bottom) / trans_span))
        .collect();

    let rest_in_parent: Vec<(f32, f32)> = world_points
        .iter()
        .map(|&wp| to_local_deformer(&rest_puppet, parent_deformer, wp))
        .collect();
    let rest_in_head: Vec<(f32, f32)> = world_points
        .iter()
        .map(|&wp| to_local_deformer(&rest_puppet, Some(head_deformer), wp))
        .collect();
    let rest_in_body: Option<Vec<(f32, f32)>> = if !body_is_ancestor_of_head {
        body_deformer.map(|bd| {
            world_points
                .iter()
                .map(|&wp| to_local_deformer(&rest_puppet, Some(bd), wp))
                .collect()
        })
    } else {
        None
    };

    let mut positions_flat = Vec::with_capacity(keyform_count * world_points.len() * 2);
    let mut pose_puppet = create_rest_puppet(base_model);

    for kf in 0..keyform_count {
        reset_puppet_to_defaults(&mut pose_puppet, base_model);
        let mut rem = kf;
        for ax in &binding.axes {
            let len = ax.keys.len().max(1);
            let ki = rem % len;
            rem /= len;
            if let Some(&val) = ax.keys.get(ki) {
                pose_puppet.set_value(ax.parameter as usize, val);
            }
        }
        pose_puppet.update();

        for (vi, &rest_p) in rest_in_parent.iter().enumerate() {
            let w = head_weights.get(vi).copied().unwrap_or(0.0);

            let body_p = if w < 1.0 - 1e-4
                && let (Some(bd), Some(b_locals)) = (body_deformer, rest_in_body.as_ref())
                && let Some(&bloc) = b_locals.get(vi)
            {
                let moved_w = pose_puppet.deformer_point(bd, bloc.0, bloc.1);
                let moved_l = to_local_deformer(&pose_puppet, parent_deformer, moved_w);
                if moved_l.0.is_finite() && moved_l.1.is_finite() {
                    moved_l
                } else {
                    rest_p
                }
            } else {
                rest_p
            };

            let head_p = if w > 1e-4
                && let Some(&hloc) = rest_in_head.get(vi)
            {
                let moved_w = pose_puppet.deformer_point(head_deformer, hloc.0, hloc.1);
                let moved_l = to_local_deformer(&pose_puppet, parent_deformer, moved_w);
                if moved_l.0.is_finite() && moved_l.1.is_finite() {
                    moved_l
                } else {
                    rest_p
                }
            } else {
                rest_p
            };

            let out_x = body_p.0 * (1.0 - w) + head_p.0 * w;
            let out_y = body_p.1 * (1.0 - w) + head_p.1 * w;
            positions_flat.push(out_x);
            positions_flat.push(out_y);
        }
    }

    Some(BakedArmMesh {
        parent_deformer,
        binding,
        positions: positions_flat,
        opacities: vec![opacity.clamp(0.0, 1.0); keyform_count],
        draw_orders: vec![draw_order.clamp(0.0, 1000.0); keyform_count],
        sort_axis: None,
    })
}

fn try_bake_arm_binding(
    base_model: &Model,
    target: &AttachTarget,
    world_points: &[(f32, f32)],
    opacity: f32,
    draw_order: f32,
) -> Option<BakedArmMesh> {
    if world_points.is_empty() || base_model.parameters.is_empty() {
        return None;
    }
    let chain = resolve_arm_chain(base_model, target);
    if chain.top_deformer.is_none() && chain.joints.is_empty() && chain.arm_part.is_none() {
        return None;
    }

    let mut top_only_params: HashSet<usize> = HashSet::new();
    let mut ancestor_params: HashSet<usize> = HashSet::new();
    let mut cur = chain.top_deformer;
    let mut hops = 0usize;
    while let Some(di) = cur
        && hops < base_model.deformers.len()
    {
        if let Some(def) = base_model.deformers.get(di) {
            let target_set = if Some(di) == chain.top_deformer {
                &mut top_only_params
            } else {
                &mut ancestor_params
            };
            for ax in &def.binding.axes {
                target_set.insert(ax.parameter as usize);
            }
            cur = def.parent_deformer.map(|p| p as usize);
        } else {
            break;
        }
        hops += 1;
    }

    let rest_puppet = create_rest_puppet(base_model);
    let joint_pivots: Vec<(usize, (f32, f32))> = chain
        .joints
        .iter()
        .filter_map(|&di| {
            let p = joint_rest_world(&rest_puppet, base_model, di);
            (p.0.is_finite() && p.1.is_finite()).then_some((di, p))
        })
        .collect();

    // Detect whether this sleeve reaches the shoulder socket / upper deltoid region
    // (including wide sleeves cut right across `along == 0`, not only caps extending far
    // above the pivot). When true, we also bake the top shoulder deformer's rotation so
    // the upper shoulder seam stays stitched to the torso/root socket frame instead of
    // tilting ±40° off the torso and opening a triangular gap on inward arm swings.
    let has_proximal_shoulder_cap = if chain.top_deformer.is_some()
        && let (Some(&(_, p_sh)), Some(&(_, p_el))) = (joint_pivots.first(), joint_pivots.get(1))
    {
        let ulen = (p_el.0 - p_sh.0).hypot(p_el.1 - p_sh.1);
        if ulen > 15.0 {
            let ux = (p_el.0 - p_sh.0) / ulen;
            let uy = (p_el.1 - p_sh.1) / ulen;
            let threshold = (ulen * 0.25).clamp(24.0, 80.0);
            world_points
                .iter()
                .any(|&wp| ((wp.0 - p_sh.0) * ux + (wp.1 - p_sh.1) * uy) < threshold)
        } else {
            false
        }
    } else {
        false
    };

    let mut param_extra_keys: HashMap<usize, Vec<f32>> = HashMap::new();
    let mut deformer_params: Vec<usize> = Vec::new();
    for &di in &chain.joints {
        let is_top = Some(di) == chain.top_deformer;
        if is_top && !has_proximal_shoulder_cap {
            continue;
        }
        if let Some(def) = base_model.deformers.get(di) {
            for ax in &def.binding.axes {
                let pi = ax.parameter as usize;
                let valid = base_model.parameters.get(pi).is_some_and(|p| {
                    !p.blend_shape
                        && (p.max - p.min).abs() > 1e-4
                        && !is_non_motion_arm_param(&normalize_id(&p.id))
                });
                let blocked_by_parent = ancestor_params.contains(&pi)
                    || (!has_proximal_shoulder_cap && top_only_params.contains(&pi));
                if !valid || blocked_by_parent {
                    continue;
                }
                if !deformer_params.contains(&pi) {
                    deformer_params.push(pi);
                }
                param_extra_keys
                    .entry(pi)
                    .or_default()
                    .extend_from_slice(&ax.keys);
            }
        }
    }

    let arm_meshes: Vec<usize> = base_model
        .art_meshes
        .iter()
        .enumerate()
        .filter(|(_, m)| {
            if !m.visible || !m.enabled || m.indices.is_empty() {
                return false;
            }
            if let Some(ap) = chain.arm_part {
                m.parent_part == Some(ap as u32)
            } else {
                m.parent_deformer
                    .is_some_and(|pd| chain.joints.contains(&(pd as usize)))
            }
        })
        .map(|(mi, _)| mi)
        .collect();

    let mut mesh_params: Vec<usize> = Vec::new();
    for &mi in &arm_meshes {
        let Some(mesh) = base_model.art_meshes.get(mi) else {
            continue;
        };
        let has_zero_opacity = mesh.opacities.iter().any(|&o| o <= 0.05);
        let has_visible_opacity = mesh.opacities.iter().any(|&o| o > 0.1);
        if has_zero_opacity && has_visible_opacity {
            continue;
        }
        for ax in &mesh.binding.axes {
            let pi = ax.parameter as usize;
            let Some(param) = base_model.parameters.get(pi) else {
                continue;
            };
            if param.blend_shape
                || (param.max - param.min).abs() <= 1e-4
                || ancestor_params.contains(&pi)
                || top_only_params.contains(&pi)
                || deformer_params.contains(&pi)
            {
                continue;
            }
            if !is_motion_arm_mesh_param(&param.id) {
                continue;
            }
            if !mesh_params.contains(&pi) {
                mesh_params.push(pi);
            }
            param_extra_keys
                .entry(pi)
                .or_default()
                .extend_from_slice(&ax.keys);
        }
    }

    if deformer_params.is_empty() && mesh_params.is_empty() {
        return None;
    }

    // Sample visible rest arm vertices (for mesh-driven fallback & parameter displacement probing).
    let mut raw_samples: Vec<(usize, usize)> = Vec::new();
    for &mi in &arm_meshes {
        if rest_puppet.mesh_geometry(mi).is_none() {
            continue;
        }
        if let Some(m) = base_model.art_meshes.get(mi) {
            for vi in 0..(m.vertex_count as usize) {
                raw_samples.push((mi, vi));
            }
        }
    }
    let sample_stride = (raw_samples.len() / 200).max(1);
    let arm_samples: Vec<(usize, usize)> = raw_samples
        .into_iter()
        .step_by(sample_stride)
        .take(200)
        .collect();

    // Score candidate parameters by actual spatial displacement.
    let mut probe_puppet = create_rest_puppet(base_model);
    let mut scored_params: Vec<(usize, bool, f32)> = Vec::new();
    for (&pi, is_def) in deformer_params
        .iter()
        .map(|p| (p, true))
        .chain(mesh_params.iter().map(|p| (p, false)))
    {
        let Some(param) = base_model.parameters.get(pi) else {
            continue;
        };
        let mut max_disp = 0.0f32;
        for test_val in [param.min, param.max] {
            reset_puppet_to_defaults(&mut probe_puppet, base_model);
            probe_puppet.set_value(pi, test_val);
            probe_puppet.update();

            if is_def {
                for &(di, rest_p) in &joint_pivots {
                    if Some(di) == chain.top_deformer && !has_proximal_shoulder_cap {
                        continue;
                    }
                    let probe_offsets = [(0.0f32, 0.0f32), (0.0, -80.0), (80.0, 0.0)];
                    for (ox, oy) in probe_offsets {
                        let w0 = (rest_p.0 + ox, rest_p.1 + oy);
                        let loc = to_local_deformer(&rest_puppet, Some(di), w0);
                        let w1 = probe_puppet.deformer_point(di, loc.0, loc.1);
                        let d = ((w1.0 - w0.0).powi(2) + (w1.1 - w0.1).powi(2)).sqrt();
                        if d.is_finite() {
                            max_disp = max_disp.max(d);
                        }
                    }
                }
            }
            for &(mi, vi) in &arm_samples {
                if let (Some(g0), Some(g1)) =
                    (rest_puppet.mesh_geometry(mi), probe_puppet.mesh_geometry(mi))
                {
                    let off = vi * 2;
                    if let (Some(&x0), Some(&y0), Some(&x1), Some(&y1)) = (
                        g0.positions.get(off),
                        g0.positions.get(off + 1),
                        g1.positions.get(off),
                        g1.positions.get(off + 1),
                    ) {
                        let d = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
                        if d.is_finite() {
                            max_disp = max_disp.max(d);
                        }
                    }
                }
            }
        }
        if max_disp > 1.0 {
            scored_params.push((pi, is_def, max_disp));
        }
    }

    if scored_params.is_empty() {
        return None;
    }

    scored_params.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| b.2.total_cmp(&a.2))
            .then_with(|| a.0.cmp(&b.0))
    });
    if scored_params.len() > 2 {
        let keep_third = scored_params.get(2).is_some_and(|x| x.2 > 5.0);
        let cap = if keep_third { 3 } else { 2 };
        if has_proximal_shoulder_cap
            && !scored_params
                .iter()
                .take(cap)
                .any(|x| x.1 && top_only_params.contains(&x.0))
            && let Some(sh_pos) = scored_params
                .iter()
                .position(|x| x.1 && top_only_params.contains(&x.0))
        {
            let sh_entry = scored_params.remove(sh_pos);
            let insert_at = cap.min(scored_params.len()).saturating_sub(1);
            scored_params.insert(insert_at, sh_entry);
        }
        scored_params.truncate(cap);
    }

    // 15 keys on the dominant elbow/arm axis keeps step spacing small enough (~20-25 deg)
    // to prevent ~40-unit chord shortening at deep bends (e.g. 00_Bow_01 / 00_Wave_01) while
    // staying well within the 1024-keyform dynamic draw-order budget (15*3*3*4 = 540).
    let axis_caps: &[usize] = match scored_params.len() {
        1 => &[15],
        2 => &[15, 5],
        _ => &[15, 3, 3],
    };

    let mut axes = Vec::with_capacity(scored_params.len());
    for (idx, &(pi, _, _)) in scored_params.iter().enumerate() {
        let Some(param) = base_model.parameters.get(pi) else {
            continue;
        };
        let cap = axis_caps.get(idx).copied().unwrap_or(4);
        let extra = param_extra_keys.get(&pi).map(Vec::as_slice).unwrap_or(&[]);
        let keys = build_axis_keys(param.min, param.default, param.max, extra, cap);
        axes.push(BindingAxis {
            parameter: pi as u32,
            keys,
        });
    }

    let binding = Binding {
        axes,
        curves: Vec::new(),
    };
    let keyform_count = binding.keyform_count();
    if keyform_count <= 1 {
        return None;
    }

    // Build monotonic bone-segment chain along the arm when all chosen axes come from deformers.
    let all_axes_from_deformers = scored_params.iter().all(|x| x.1);
    let mut active_joints: Vec<(usize, (f32, f32))> = Vec::new();
    if let (Some(&(_, p_first)), Some(&(_, p_last))) = (joint_pivots.first(), joint_pivots.last()) {
        let dx = p_last.0 - p_first.0;
        let dy = p_last.1 - p_first.1;
        let len = (dx * dx + dy * dy).sqrt();
        let arm_dir = if len > 10.0 {
            (dx / len, dy / len)
        } else if !arm_samples.is_empty() {
            let mut sum_x = 0.0f32;
            let mut sum_y = 0.0f32;
            let mut cnt = 0.0f32;
            for &(mi, vi) in &arm_samples {
                if let Some(g) = rest_puppet.mesh_geometry(mi)
                    && let (Some(&x), Some(&y)) = (g.positions.get(vi * 2), g.positions.get(vi * 2 + 1))
                {
                    sum_x += x;
                    sum_y += y;
                    cnt += 1.0;
                }
            }
            if cnt > 0.0 {
                let vx = sum_x / cnt - p_first.0;
                let vy = sum_y / cnt - p_first.1;
                let vlen = (vx * vx + vy * vy).sqrt();
                if vlen > 10.0 {
                    (vx / vlen, vy / vlen)
                } else {
                    (0.0, -1.0)
                }
            } else {
                (0.0, -1.0)
            }
        } else {
            (0.0, -1.0)
        };

        for &(di, pj) in &joint_pivots {
            if let Some(&(_, prev_p)) = active_joints.last() {
                let proj = (pj.0 - prev_p.0) * arm_dir.0 + (pj.1 - prev_p.1) * arm_dir.1;
                let dist = ((pj.0 - prev_p.0).powi(2) + (pj.1 - prev_p.1).powi(2)).sqrt();
                let is_last = Some(&(di, pj)) == joint_pivots.last();
                if proj > 15.0 || (is_last && dist > 15.0) {
                    active_joints.push((di, pj));
                }
            } else {
                active_joints.push((di, pj));
            }
        }
    }

    let use_lbs = all_axes_from_deformers && active_joints.len() >= 2;
    if !use_lbs && arm_samples.is_empty() {
        return None;
    }

    let top_deformer = chain.top_deformer;
    let rest_in_top: Vec<(f32, f32)> = world_points
        .iter()
        .map(|&wp| to_local_deformer(&rest_puppet, top_deformer, wp))
        .collect();

    let positions_flat = if use_lbs {
        bake_spherical_joint_skinning(
            base_model,
            &rest_puppet,
            top_deformer,
            &active_joints,
            world_points,
            &rest_in_top,
            &binding,
            true,
        )
    } else {
        let mut positions_flat = Vec::with_capacity(keyform_count * world_points.len() * 2);
        let mut pose_puppet = create_rest_puppet(base_model);
        // IDW deformation transfer from original arm meshes in `top_deformer` local space.
        let mut sample_rest_world: Vec<(f32, f32)> = Vec::with_capacity(arm_samples.len());
        let mut valid_samples: Vec<(usize, usize)> = Vec::with_capacity(arm_samples.len());
        for &(mi, vi) in &arm_samples {
            if let Some(g) = rest_puppet.mesh_geometry(mi)
                && let (Some(&x), Some(&y)) = (g.positions.get(vi * 2), g.positions.get(vi * 2 + 1))
                && x.is_finite()
                && y.is_finite()
            {
                valid_samples.push((mi, vi));
                sample_rest_world.push((x, y));
            }
        }
        if valid_samples.is_empty() {
            return None;
        }
        let sample_rest_top: Vec<(f32, f32)> = sample_rest_world
            .iter()
            .map(|&sw| to_local_deformer(&rest_puppet, top_deformer, sw))
            .collect();

        const K_NEIGHBORS: usize = 8;
        const SIGMA_SQ: f32 = 40.0 * 40.0;
        let mut vertex_neighbors: Vec<Vec<(usize, f32)>> = Vec::with_capacity(world_points.len());
        for &wp in world_points {
            let mut dists: Vec<(usize, f32)> = sample_rest_world
                .iter()
                .enumerate()
                .map(|(si, &sp)| {
                    let dx = wp.0 - sp.0;
                    let dy = wp.1 - sp.1;
                    (si, dx * dx + dy * dy)
                })
                .collect();
            dists.sort_by(|a, b| a.1.total_cmp(&b.1));
            dists.truncate(K_NEIGHBORS);
            let mut weights: Vec<(usize, f32)> = dists
                .into_iter()
                .map(|(si, d2)| (si, 1.0 / (d2 + SIGMA_SQ)))
                .collect();
            let total_w: f32 = weights.iter().map(|x| x.1).sum();
            if total_w > 0.0 {
                for (_, w) in &mut weights {
                    *w /= total_w;
                }
            }
            vertex_neighbors.push(weights);
        }

        let idw_shoulder_weights: Vec<f32> = if active_joints.len() >= 2 {
            compute_shoulder_anchor_weights(&active_joints, world_points)
        } else {
            vec![0.0; world_points.len()]
        };
        let idw_socket_deformer: Option<usize> = if let Some(td) = top_deformer
            && active_joints.first().is_some_and(|&(ji, _)| ji == td)
        {
            base_model
                .deformers
                .get(td)
                .and_then(|d| d.parent_deformer.map(|p| p as usize))
        } else {
            top_deformer
        };
        let idw_rest_in_socket: Vec<(f32, f32)> =
            if idw_socket_deformer != top_deformer && !idw_shoulder_weights.is_empty() {
                world_points
                    .iter()
                    .map(|&wp| to_local_deformer(&rest_puppet, idw_socket_deformer, wp))
                    .collect()
            } else {
                Vec::new()
            };

        for kf in 0..keyform_count {
            reset_puppet_to_defaults(&mut pose_puppet, base_model);
            let mut rem = kf;
            for ax in &binding.axes {
                let len = ax.keys.len().max(1);
                let ki = rem % len;
                rem /= len;
                if let Some(&val) = ax.keys.get(ki) {
                    pose_puppet.set_value(ax.parameter as usize, val);
                }
            }
            pose_puppet.update();

            let mut sample_deltas: Vec<(f32, f32)> = Vec::with_capacity(valid_samples.len());
            for (si, &(mi, vi)) in valid_samples.iter().enumerate() {
                let rest_top = sample_rest_top.get(si).copied().unwrap_or((0.0, 0.0));
                let delta = if let Some(g) = pose_puppet.mesh_geometry(mi)
                    && let (Some(&x), Some(&y)) =
                        (g.positions.get(vi * 2), g.positions.get(vi * 2 + 1))
                {
                    let pose_top = to_local_deformer(&pose_puppet, top_deformer, (x, y));
                    (pose_top.0 - rest_top.0, pose_top.1 - rest_top.1)
                } else {
                    (0.0, 0.0)
                };
                sample_deltas.push(delta);
            }

            for (vi, neighbors) in vertex_neighbors.iter().enumerate() {
                let base_top = rest_in_top.get(vi).copied().unwrap_or((0.0, 0.0));
                let mut dx = 0.0f32;
                let mut dy = 0.0f32;
                for &(si, w) in neighbors {
                    if let Some(&(sdx, sdy)) = sample_deltas.get(si) {
                        dx += w * sdx;
                        dy += w * sdy;
                    }
                }
                let skinned_p = (base_top.0 + dx, base_top.1 + dy);
                let hold_w = idw_shoulder_weights.get(vi).copied().unwrap_or(0.0);
                let final_p = if hold_w > 1e-6 {
                    let anchor_p = if let Some(&rs) = idw_rest_in_socket.get(vi) {
                        let socket_world = match idw_socket_deformer {
                            Some(sd) => pose_puppet.deformer_point(sd, rs.0, rs.1),
                            None => rs,
                        };
                        let loc = to_local_deformer(&pose_puppet, top_deformer, socket_world);
                        if loc.0.is_finite() && loc.1.is_finite() {
                            loc
                        } else {
                            base_top
                        }
                    } else {
                        base_top
                    };
                    if anchor_p.0.is_finite() && anchor_p.1.is_finite() {
                        (
                            (1.0 - hold_w) * skinned_p.0 + hold_w * anchor_p.0,
                            (1.0 - hold_w) * skinned_p.1 + hold_w * anchor_p.1,
                        )
                    } else {
                        skinned_p
                    }
                } else {
                    skinned_p
                };
                positions_flat.push(final_p.0);
                positions_flat.push(final_p.1);
            }
        }
        positions_flat
    };

    if positions_flat.len() != keyform_count.saturating_mul(world_points.len() * 2) {
        return None;
    }

    let sort_axis = if active_joints.len() >= 2 {
        let p0 = active_joints[0].1;
        let p_last = active_joints[active_joints.len() - 1].1;
        let dx = p_last.0 - p0.0;
        let dy = p_last.1 - p0.1;
        let len = dx.hypot(dy);
        (len > 10.0).then_some((p0, (dx / len, dy / len)))
    } else {
        None
    };

    Some(BakedArmMesh {
        parent_deformer: top_deformer,
        binding,
        positions: positions_flat,
        opacities: vec![opacity.clamp(0.0, 1.0); keyform_count],
        draw_orders: vec![draw_order; keyform_count],
        sort_axis,
    })
}

#[inline]
fn rotate_2d(v: (f32, f32), rad: f32) -> (f32, f32) {
    let (s, c) = rad.sin_cos();
    (v.0 * c - v.1 * s, v.0 * s + v.1 * c)
}

fn extract_2d_rotation_angle(
    rest_vx: (f32, f32),
    rest_vy: (f32, f32),
    pose_vx: (f32, f32),
    pose_vy: (f32, f32),
) -> Option<f32> {
    let det_r = rest_vx.0 * rest_vy.1 - rest_vx.1 * rest_vy.0;
    if !det_r.is_finite() || det_r.abs() < 1e-6 {
        return None;
    }
    let inv_det = 1.0 / det_r;
    let ir00 = rest_vy.1 * inv_det;
    let ir01 = -rest_vy.0 * inv_det;
    let ir10 = -rest_vx.1 * inv_det;
    let ir11 = rest_vx.0 * inv_det;

    let m00 = pose_vx.0 * ir00 + pose_vy.0 * ir10;
    let m01 = pose_vx.0 * ir01 + pose_vy.0 * ir11;
    let m10 = pose_vx.1 * ir00 + pose_vy.1 * ir10;
    let m11 = pose_vx.1 * ir01 + pose_vy.1 * ir11;

    let det_m = m00 * m11 - m01 * m10;
    if !det_m.is_finite() || det_m <= 1e-5 {
        return None;
    }
    let c = m00 + m11;
    let s = m10 - m01;
    if !(c.is_finite() && s.is_finite()) || (c * c + s * s) < 1e-8 {
        return None;
    }
    Some(s.atan2(c))
}

/// Computes smooth C^2 anchor weights along the upper-arm bone so the entire top shoulder
/// seam (including wide sleeve edges sitting right at `along == 0`) stays stitched to the
/// torso socket while the bicep, elbow, forearm, and cuff swing 100% freely.
fn compute_shoulder_anchor_weights(
    active_joints: &[(usize, (f32, f32))],
    world_points: &[(f32, f32)],
) -> Vec<f32> {
    if let (Some(&(_, p_sh)), Some(&(_, p_el))) = (active_joints.first(), active_joints.get(1)) {
        let ulen = (p_el.0 - p_sh.0).hypot(p_el.1 - p_sh.1).max(1.0);
        let ux = (p_el.0 - p_sh.0) / ulen;
        let uy = (p_el.1 - p_sh.1) / ulen;
        let pin_at = (ulen * 0.04).clamp(0.0, 14.0);
        let fade_below = (ulen * 0.38).clamp(36.0, 130.0);
        let band = (fade_below - pin_at).max(1.0);
        world_points
            .iter()
            .map(|&wp| {
                let along = (wp.0 - p_sh.0) * ux + (wp.1 - p_sh.1) * uy;
                if along >= fade_below {
                    0.0
                } else {
                    let s = ((fade_below - along) / band).clamp(0.0, 1.0);
                    let smooth = s * s * s * (s * (s * 6.0 - 15.0) + 10.0);
                    smooth * 0.90
                }
            })
            .collect()
    } else {
        vec![0.0; world_points.len()]
    }
}

/// Volume-preserving 2D spherical pivot skinning along an ordered limb joint chain.
/// Prevents classic Linear Blend Skinning pinching/collapsing at bent elbows and knees,
/// especially on wide/baggy sleeves, while staying 100% exact on non-rigid warp deformers
/// outside the blend zone.
fn bake_spherical_joint_skinning(
    base_model: &Model,
    rest_puppet: &Puppet,
    top_deformer: Option<usize>,
    active_joints: &[(usize, (f32, f32))],
    world_points: &[(f32, f32)],
    rest_in_top: &[(f32, f32)],
    binding: &Binding,
    anchor_proximal_shoulder: bool,
) -> Vec<f32> {
    let keyform_count = binding.keyform_count();
    let joint_count = active_joints.len();
    let mut positions_flat = Vec::with_capacity(keyform_count * world_points.len() * 2);

    let seg_lens: Vec<f32> = (1..joint_count)
        .map(|k| {
            let p_prev = active_joints[k - 1].1;
            let p_curr = active_joints[k].1;
            ((p_curr.0 - p_prev.0).powi(2) + (p_curr.1 - p_prev.1).powi(2))
                .sqrt()
                .max(1e-3)
        })
        .collect();

    let mut vertex_weights: Vec<Vec<f32>> = Vec::with_capacity(world_points.len());
    let mut vertex_rest_locals: Vec<Vec<(f32, f32)>> = Vec::with_capacity(world_points.len());

    for &wp in world_points {
        let mut w = vec![0.0f32; joint_count];
        if let Some(first_w) = w.first_mut() {
            *first_w = 1.0;
        }
        for k in 1..joint_count {
            if let (Some(&(_, p_prev)), Some(&(_, p_curr))) =
                (active_joints.get(k - 1), active_joints.get(k))
            {
                let sx = p_curr.0 - p_prev.0;
                let sy = p_curr.1 - p_prev.1;
                let seg_len = seg_lens.get(k - 1).copied().unwrap_or(1.0);
                let next_len = seg_lens.get(k).copied().unwrap_or(seg_len);
                let ux = sx / seg_len;
                let uy = sy / seg_len;
                let dx = wp.0 - p_curr.0;
                let dy = wp.1 - p_curr.1;
                let along = dx * ux + dy * uy;
                let perp = (dx * (-uy) + dy * ux).abs();

                // Crisp anatomical blend zone around the elbow/knee so the upper sleeve
                // stays anchored over the elbow bone instead of pulling away at steep folds,
                // while gently widening for loose outer cloth.
                let base_radius = (seg_len * 0.24).clamp(14.0, 62.0);
                let max_radius = (seg_len.min(next_len) * 0.38).clamp(20.0, 95.0);
                let radius = (base_radius + perp * 0.20).min(max_radius);

                let s = ((along + radius) / (2.0 * radius)).clamp(0.0, 1.0);
                // C^2 quintic smootherstep removes crease discontinuities at bend boundaries.
                let blend = s * s * s * (s * (s * 6.0 - 15.0) + 10.0);
                let prev_w = w.get(k - 1).copied().unwrap_or(0.0);
                let transfer = prev_w * blend;
                if let Some(pw) = w.get_mut(k - 1) {
                    *pw -= transfer;
                }
                if let Some(cw) = w.get_mut(k) {
                    *cw += transfer;
                }
            }
        }
        vertex_weights.push(w);

        let locals: Vec<(f32, f32)> = active_joints
            .iter()
            .map(|&(ji, _)| to_local_deformer(rest_puppet, Some(ji), wp))
            .collect();
        vertex_rest_locals.push(locals);
    }

    // Softly anchor sleeve vertices across the shoulder seam and upper deltoid toward their
    // rest position in the parent torso/root socket frame (transformed back into
    // `top_deformer` local space so it cancels out rigid shoulder rotation even when the
    // mesh is parented directly to the shoulder deformer). Bicep, elbow, forearm, and
    // cuff stay 100% untouched.
    let shoulder_hold_w: Vec<f32> = if anchor_proximal_shoulder && joint_count >= 2 {
        compute_shoulder_anchor_weights(active_joints, world_points)
    } else {
        vec![0.0; world_points.len()]
    };
    let socket_deformer: Option<usize> = if anchor_proximal_shoulder
        && let Some(td) = top_deformer
        && active_joints.first().is_some_and(|&(ji, _)| ji == td)
    {
        base_model
            .deformers
            .get(td)
            .and_then(|d| d.parent_deformer.map(|p| p as usize))
    } else {
        top_deformer
    };
    let rest_in_socket: Vec<(f32, f32)> = if anchor_proximal_shoulder && socket_deformer != top_deformer
    {
        world_points
            .iter()
            .map(|&wp| to_local_deformer(rest_puppet, socket_deformer, wp))
            .collect()
    } else {
        Vec::new()
    };

    // Precompute rest-pose local basis probes per joint and pivot locations between adjacent joints.
    const PROBE_EPS: f32 = 16.0;
    struct JointRestProbe {
        ji: usize,
        loc_o: (f32, f32),
        loc_x: (f32, f32),
        loc_y: (f32, f32),
        rest_o: (f32, f32),
        rest_vx: (f32, f32),
        rest_vy: (f32, f32),
    }
    let joint_probes: Vec<JointRestProbe> = active_joints
        .iter()
        .map(|&(ji, p0)| {
            let px = (p0.0 + PROBE_EPS, p0.1);
            let py = (p0.0, p0.1 + PROBE_EPS);
            let loc_o = to_local_deformer(rest_puppet, Some(ji), p0);
            let loc_x = to_local_deformer(rest_puppet, Some(ji), px);
            let loc_y = to_local_deformer(rest_puppet, Some(ji), py);
            let rest_o = to_local_deformer(rest_puppet, top_deformer, p0);
            let rest_x = to_local_deformer(rest_puppet, top_deformer, px);
            let rest_y = to_local_deformer(rest_puppet, top_deformer, py);
            JointRestProbe {
                ji,
                loc_o,
                loc_x,
                loc_y,
                rest_o,
                rest_vx: (rest_x.0 - rest_o.0, rest_x.1 - rest_o.1),
                rest_vy: (rest_y.0 - rest_o.0, rest_y.1 - rest_o.1),
            }
        })
        .collect();

    // Unit bone axis and tuck width in `top_deformer` rest space for each joint transition `k >= 1`.
    let seg_top_axes: Vec<((f32, f32), f32)> = (0..joint_count)
        .map(|k| {
            if k == 0 {
                ((0.0, 1.0), 20.0)
            } else {
                let a = joint_probes[k - 1].rest_o;
                let b = joint_probes[k].rest_o;
                let dx = b.0 - a.0;
                let dy = b.1 - a.1;
                let len = dx.hypot(dy).max(1e-4);
                let tuck_width = (len * 0.12).clamp(10.0, 28.0);
                ((dx / len, dy / len), tuck_width)
            }
        })
        .collect();

    // For each transition k (1..joint_count), store the rest pivot active_joints[k].1
    // in joint (k-1) local space.
    let pivot_prev_locals: Vec<(f32, f32)> = (0..joint_count)
        .map(|k| {
            if k == 0 {
                (0.0, 0.0)
            } else {
                to_local_deformer(rest_puppet, Some(active_joints[k - 1].0), active_joints[k].1)
            }
        })
        .collect();

    let unwrap_near = |angle: f32, reference: f32| -> f32 {
        let mut a = angle;
        let mut guard = 0usize;
        while a - reference > std::f32::consts::PI && guard < 8 {
            a -= std::f32::consts::TAU;
            guard += 1;
        }
        while a - reference < -std::f32::consts::PI && guard < 8 {
            a += std::f32::consts::TAU;
            guard += 1;
        }
        a
    };

    let mut axis_strides: Vec<usize> = Vec::with_capacity(binding.axes.len());
    let mut running_stride = 1usize;
    for ax in &binding.axes {
        axis_strides.push(running_stride);
        running_stride = running_stride.saturating_mul(ax.keys.len().max(1));
    }

    let mut pose_puppet = create_rest_puppet(base_model);
    let mut joint_thetas: Vec<Option<f32>> = vec![None; joint_count];
    let mut saved_thetas: Vec<Vec<Option<f32>>> = Vec::with_capacity(keyform_count);
    let mut joint_pose_o: Vec<(f32, f32)> = vec![(0.0, 0.0); joint_count];
    let mut pivot_prev_pose: Vec<(f32, f32)> = vec![(0.0, 0.0); joint_count];

    for kf in 0..keyform_count {
        reset_puppet_to_defaults(&mut pose_puppet, base_model);
        let mut rem = kf;
        let mut prev_kf: Option<usize> = None;
        for (ax_idx, ax) in binding.axes.iter().enumerate() {
            let len = ax.keys.len().max(1);
            let ki = rem % len;
            rem /= len;
            if prev_kf.is_none()
                && ki > 0
                && let Some(&stride) = axis_strides.get(ax_idx)
            {
                prev_kf = kf.checked_sub(stride);
            }
            if let Some(&val) = ax.keys.get(ki) {
                pose_puppet.set_value(ax.parameter as usize, val);
            }
        }
        pose_puppet.update();

        for (k, probe) in joint_probes.iter().enumerate() {
            let po = to_local_deformer(
                &pose_puppet,
                top_deformer,
                pose_puppet.deformer_point(probe.ji, probe.loc_o.0, probe.loc_o.1),
            );
            let px = to_local_deformer(
                &pose_puppet,
                top_deformer,
                pose_puppet.deformer_point(probe.ji, probe.loc_x.0, probe.loc_x.1),
            );
            let py = to_local_deformer(
                &pose_puppet,
                top_deformer,
                pose_puppet.deformer_point(probe.ji, probe.loc_y.0, probe.loc_y.1),
            );
            joint_pose_o[k] = po;
            let raw_theta = extract_2d_rotation_angle(
                probe.rest_vx,
                probe.rest_vy,
                (px.0 - po.0, px.1 - po.1),
                (py.0 - po.0, py.1 - po.1),
            );
            let ref_theta = prev_kf
                .and_then(|pkf| saved_thetas.get(pkf))
                .and_then(|row| row.get(k).copied().flatten())
                .unwrap_or(0.0);
            joint_thetas[k] = raw_theta.map(|t| unwrap_near(t, ref_theta));
            if k > 0 {
                let prev_ji = active_joints[k - 1].0;
                let pl = pivot_prev_locals[k];
                pivot_prev_pose[k] = to_local_deformer(
                    &pose_puppet,
                    top_deformer,
                    pose_puppet.deformer_point(prev_ji, pl.0, pl.1),
                );
            }
        }
        saved_thetas.push(joint_thetas.clone());

        for (vi, (weights, locals)) in vertex_weights
            .iter()
            .zip(vertex_rest_locals.iter())
            .enumerate()
        {
            let rest_v = rest_in_top.get(vi).copied().unwrap_or((0.0, 0.0));
            let mut cur_pos: Option<(f32, f32)> = None;
            let mut cur_theta: Option<f32> = None;
            let mut acc_w = 0.0f32;

            for k in 0..joint_count {
                let w = weights.get(k).copied().unwrap_or(0.0);
                if w <= 1e-6 {
                    continue;
                }
                let ji = active_joints[k].0;
                let loc = locals[k];
                let world_pose = pose_puppet.deformer_point(ji, loc.0, loc.1);
                let p_k = to_local_deformer(&pose_puppet, top_deformer, world_pose);
                if !(p_k.0.is_finite() && p_k.1.is_finite()) {
                    continue;
                }

                if let Some(prev_pos) = cur_pos {
                    let denom = acc_w + w;
                    let alpha = (w / denom).clamp(0.0, 1.0);
                    let c_prev = pivot_prev_pose[k];
                    let c_curr = joint_pose_o[k];
                    let pivots_ok = c_prev.0.is_finite()
                        && c_prev.1.is_finite()
                        && c_curr.0.is_finite()
                        && c_curr.1.is_finite();

                    let p_lin = (
                        (1.0 - alpha) * prev_pos.0 + alpha * p_k.0,
                        (1.0 - alpha) * prev_pos.1 + alpha * p_k.1,
                    );

                    if let (Some(t_a), Some(t_b)) = (cur_theta, joint_thetas[k])
                        && pivots_ok
                    {
                        let dtheta = t_b - t_a;
                        let r_a = (prev_pos.0 - c_prev.0, prev_pos.1 - c_prev.1);
                        let r_b = (p_k.0 - c_curr.0, p_k.1 - c_curr.1);
                        let r_from_a = rotate_2d(r_a, alpha * dtheta);
                        let r_from_b = rotate_2d(r_b, -(1.0 - alpha) * dtheta);
                        let c_blend = (
                            (1.0 - alpha) * c_prev.0 + alpha * c_curr.0,
                            (1.0 - alpha) * c_prev.1 + alpha * c_curr.1,
                        );
                        let r_blend = (
                            (1.0 - alpha) * r_from_a.0 + alpha * r_from_b.0,
                            (1.0 - alpha) * r_from_a.1 + alpha * r_from_b.1,
                        );
                        let p_sph = (c_blend.0 + r_blend.0, c_blend.1 + r_blend.1);

                        // Asymmetric crease-aware hybrid:
                        // - Outer elbow/knee (`inner_dist <= 0`): 100% spherical (full volume, no pinch).
                        // - Inner crease (`inner_dist > 0`): smoothly tuck inward on deep folds so wide
                        //   sleeves never balloon backward or invert triangles at 120–160° bends.
                        let (u_top, tuck_width) = seg_top_axes[k];
                        let dsign = if dtheta >= 0.0 { 1.0f32 } else { -1.0f32 };
                        let n_inner = (-u_top.1 * dsign, u_top.0 * dsign);
                        let rest_pivot = joint_probes[k].rest_o;
                        let inner_dist = (rest_v.0 - rest_pivot.0) * n_inner.0
                            + (rest_v.1 - rest_pivot.1) * n_inner.1;
                        let t_tuck = if inner_dist > 0.0 && dtheta.abs() > 0.15 {
                            let inner_t = (inner_dist / tuck_width).clamp(0.0, 1.0);
                            let inner_smooth = inner_t * inner_t * (3.0 - 2.0 * inner_t);
                            let bend_factor = ((dtheta.abs() - 0.15) / 0.65).clamp(0.0, 1.0);
                            inner_smooth * bend_factor
                        } else {
                            0.0
                        };

                        cur_pos = Some((
                            (1.0 - t_tuck) * p_sph.0 + t_tuck * p_lin.0,
                            (1.0 - t_tuck) * p_sph.1 + t_tuck * p_lin.1,
                        ));
                        cur_theta = Some(t_a + alpha * dtheta);
                    } else {
                        cur_pos = Some(p_lin);
                        cur_theta = None;
                    }
                    acc_w = denom;
                } else {
                    cur_pos = Some(p_k);
                    cur_theta = joint_thetas[k];
                    acc_w = w;
                }
            }

            let skinned_p = cur_pos.unwrap_or(rest_v);
            let hold_w = shoulder_hold_w.get(vi).copied().unwrap_or(0.0);
            let final_p = if hold_w > 1e-6 {
                let anchor_p = if let Some(&rs) = rest_in_socket.get(vi) {
                    let socket_world = match socket_deformer {
                        Some(sd) => pose_puppet.deformer_point(sd, rs.0, rs.1),
                        None => rs,
                    };
                    let loc = to_local_deformer(&pose_puppet, top_deformer, socket_world);
                    if loc.0.is_finite() && loc.1.is_finite() {
                        loc
                    } else {
                        rest_v
                    }
                } else {
                    rest_v
                };
                if anchor_p.0.is_finite() && anchor_p.1.is_finite() {
                    (
                        (1.0 - hold_w) * skinned_p.0 + hold_w * anchor_p.0,
                        (1.0 - hold_w) * skinned_p.1 + hold_w * anchor_p.1,
                    )
                } else {
                    skinned_p
                }
            } else {
                skinned_p
            };
            positions_flat.push(final_p.0);
            positions_flat.push(final_p.1);
        }
    }

    positions_flat
}

fn is_excluded_leg_param(param_id: &str, side_is_left: Option<bool>) -> bool {
    let norm = normalize_id(param_id);
    if ["order", "opacity", "visible", "hide", "show"]
        .iter()
        .any(|tok| norm.contains(tok))
    {
        return true;
    }
    let opp_tokens: &[&str] = match side_is_left {
        Some(true) => &[
            "legr", "footr", "thighr", "kneer", "calfr", "ankler", "rightleg", "rightfoot",
            "armr", "handr", "shoulderr",
        ],
        Some(false) => &[
            "legl", "footl", "thighl", "kneel", "calfl", "anklel", "leftleg", "leftfoot",
            "arml", "handl", "shoulderl",
        ],
        None => &[],
    };
    opp_tokens.iter().any(|tok| norm.contains(tok))
}

fn deformer_ancestors_root_to_self(model: &Model, start: usize) -> Vec<usize> {
    let mut chain = Vec::new();
    let mut cur = Some(start);
    let mut hops = 0usize;
    while let Some(di) = cur
        && hops < model.deformers.len()
    {
        chain.push(di);
        cur = model
            .deformers
            .get(di)
            .and_then(|d| d.parent_deformer.map(|p| p as usize));
        hops += 1;
    }
    chain.reverse();
    chain
}

fn deformer_lca(model: &Model, deformers: &[Option<usize>]) -> Option<usize> {
    let first = (*deformers.first()?)?;
    if deformers.iter().any(Option::is_none) {
        return None;
    }
    let first_path = deformer_ancestors_root_to_self(model, first);
    let mut lca = None;
    for &anc in &first_path {
        let all_contain = deformers.iter().all(|opt| {
            opt.is_some_and(|di| deformer_ancestors_root_to_self(model, di).contains(&anc))
        });
        if all_contain {
            lca = Some(anc);
        } else {
            break;
        }
    }
    lca
}

fn try_bake_leg_binding(
    base_model: &Model,
    target: &AttachTarget,
    world_points: &[(f32, f32)],
    opacity: f32,
    draw_order: f32,
) -> Option<BakedArmMesh> {
    if world_points.is_empty() || base_model.parameters.is_empty() {
        return None;
    }
    let chain = resolve_leg_chain(base_model, target);
    let rest_puppet = create_rest_puppet(base_model);

    let mut item_min_x = f32::MAX;
    let mut item_max_x = f32::MIN;
    let mut item_min_y = f32::MAX;
    let mut item_max_y = f32::MIN;
    for &(wx, wy) in world_points {
        if wx.is_finite() && wy.is_finite() {
            item_min_x = item_min_x.min(wx);
            item_max_x = item_max_x.max(wx);
            item_min_y = item_min_y.min(wy);
            item_max_y = item_max_y.max(wy);
        }
    }
    if !(item_min_x <= item_max_x && item_min_y <= item_max_y) {
        return None;
    }
    let item_cx = (item_min_x + item_max_x) * 0.5;
    let item_cy = (item_min_y + item_max_y) * 0.5;

    let mut min_x = f32::MAX;
    let mut max_x = f32::MIN;
    let mut rest_visible_meshes: std::collections::HashSet<usize> =
        std::collections::HashSet::new();
    for d in rest_puppet.drawables() {
        if d.opacity <= 0.05 {
            continue;
        }
        rest_visible_meshes.insert(d.mesh);
        if let Some(geom) = rest_puppet.mesh_geometry(d.mesh) {
            for pair in geom.positions.chunks_exact(2) {
                if let Some(&x) = pair.first()
                    && x.is_finite()
                {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                }
            }
        }
    }
    let model_center_x = if min_x < max_x {
        (min_x + max_x) * 0.5
    } else {
        0.0
    };

    // Infer spatial side even when legacy `AttachTarget::Leg` is used on a single-leg boot/sock.
    let inferred_side_is_left = chain.side_is_left.or_else(|| {
        if item_max_x < model_center_x + 25.0 {
            Some(false)
        } else if item_min_x > model_center_x - 25.0 {
            Some(true)
        } else {
            None
        }
    });

    let opp_tokens: &[&str] = match inferred_side_is_left {
        Some(true) => &[
            "legr", "footr", "thighr", "kneer", "calfr", "ankler", "shoer", "sockr", "rightleg",
            "rightfoot",
        ],
        Some(false) => &[
            "legl", "footl", "thighl", "kneel", "calfl", "anklel", "shoel", "sockl", "leftleg",
            "leftfoot",
        ],
        None => &[],
    };
    let side_tokens: &[&str] = match inferred_side_is_left {
        Some(true) => &[
            "legl", "footl", "thighl", "kneel", "calfl", "anklel", "shoel", "sockl", "leftleg",
            "leftfoot",
        ],
        Some(false) => &[
            "legr", "footr", "thighr", "kneer", "calfr", "ankler", "shoer", "sockr", "rightleg",
            "rightfoot",
        ],
        None => &[],
    };
    const SHARED_LEG_TOKENS: &[&str] = &[
        "foot", "leg", "thigh", "calf", "knee", "ankle", "shoe", "sock", "boot", "stocking",
        "ashi",
    ];
    const NON_LEG_PART_TOKENS: &[&str] = &[
        "head", "face", "eye", "brow", "mouth", "cheek", "hair", "neck", "arm", "hand",
        "shoulder", "bg", "background", "expression", "upperbody",
    ];

    let is_under_any_joint = |start_def: Option<u32>| -> bool {
        let mut cur = start_def.map(|v| v as usize);
        let mut hops = 0usize;
        while let Some(di) = cur
            && hops < base_model.deformers.len()
        {
            if chain.joints.contains(&di) {
                return true;
            }
            cur = base_model
                .deformers
                .get(di)
                .and_then(|d| d.parent_deformer.map(|p| p as usize));
            hops += 1;
        }
        false
    };

    let candidate_leg_meshes: Vec<usize> = base_model
        .art_meshes
        .iter()
        .enumerate()
        .filter(|(mi, m)| {
            if !m.visible
                || !m.enabled
                || m.indices.is_empty()
                || !rest_visible_meshes.contains(mi)
            {
                return false;
            }
            let mid = normalize_id(&m.id);
            let pid_str = m
                .parent_part
                .and_then(|pi| base_model.parts.get(pi as usize))
                .map(|p| normalize_id(&p.id))
                .unwrap_or_default();
            if opp_tokens
                .iter()
                .any(|t| mid.contains(t) || pid_str.contains(t))
            {
                return false;
            }
            let in_leg_part = m
                .parent_part
                .is_some_and(|pi| chain.leg_parts.contains(&(pi as usize)));
            let in_leg_joint = !chain.joints.is_empty() && is_under_any_joint(m.parent_deformer);
            let name_is_leg = SHARED_LEG_TOKENS
                .iter()
                .any(|t| mid.contains(t) || pid_str.contains(t));
            in_leg_part || in_leg_joint || name_is_leg
        })
        .map(|(mi, _)| mi)
        .collect();

    let score_mesh_overlap = |mi: usize, pad: f32| -> (usize, f32) {
        let Some(geom) = rest_puppet.mesh_geometry(mi) else {
            return (0, f32::MAX);
        };
        let mut overlap = 0usize;
        let mut min_d2 = f32::MAX;
        for pair in geom.positions.chunks_exact(2) {
            if let (Some(&x), Some(&y)) = (pair.first(), pair.get(1))
                && x.is_finite()
                && y.is_finite()
            {
                let side_ok = match inferred_side_is_left {
                    None => true,
                    Some(false) => x <= model_center_x + 20.0,
                    Some(true) => x >= model_center_x - 20.0,
                };
                if side_ok
                    && x >= item_min_x - pad
                    && x <= item_max_x + pad
                    && y >= item_min_y - pad
                    && y <= item_max_y + pad
                {
                    overlap += 1;
                }
                let d2 = (x - item_cx).powi(2) + (y - item_cy).powi(2);
                min_d2 = min_d2.min(d2);
            }
        }
        (overlap, min_d2)
    };

    // Spatially match the actual original leg mesh(es) directly behind this item.
    let mut spatial_meshes: Vec<usize> = candidate_leg_meshes
        .iter()
        .copied()
        .filter(|&mi| score_mesh_overlap(mi, 45.0).0 > 0)
        .collect();

    if spatial_meshes.is_empty() && !candidate_leg_meshes.is_empty() {
        let mut scored: Vec<(usize, f32)> = candidate_leg_meshes
            .iter()
            .copied()
            .map(|mi| (mi, score_mesh_overlap(mi, 45.0).1))
            .filter(|&(_, d2)| d2 <= 160.0 * 160.0)
            .collect();
        scored.sort_by(|a, b| a.1.total_cmp(&b.1));
        scored.truncate(3);
        spatial_meshes = scored.into_iter().map(|(mi, _)| mi).collect();
    }

    // Fallback for non-English / cryptic part IDs: find any visible lower-body/leg mesh overlapping the item.
    if spatial_meshes.is_empty() {
        for (mi, m) in base_model.art_meshes.iter().enumerate() {
            if !m.visible
                || !m.enabled
                || m.indices.is_empty()
                || !rest_visible_meshes.contains(&mi)
            {
                continue;
            }
            let mid = normalize_id(&m.id);
            let pid_str = m
                .parent_part
                .and_then(|pi| base_model.parts.get(pi as usize))
                .map(|p| normalize_id(&p.id))
                .unwrap_or_default();
            if opp_tokens
                .iter()
                .any(|t| mid.contains(t) || pid_str.contains(t))
                || NON_LEG_PART_TOKENS
                    .iter()
                    .any(|t| mid.contains(t) || pid_str.contains(t))
            {
                continue;
            }
            if score_mesh_overlap(mi, 30.0).0 > 0 {
                spatial_meshes.push(mi);
            }
        }
    }

    let leg_meshes = if !spatial_meshes.is_empty() {
        spatial_meshes.clone()
    } else {
        candidate_leg_meshes
    };
    if leg_meshes.is_empty() && chain.top_deformer.is_none() && chain.joints.is_empty() {
        return None;
    }

    let spatial_parent_defs: Vec<Option<usize>> = spatial_meshes
        .iter()
        .filter_map(|&mi| base_model.art_meshes.get(mi))
        .map(|m| m.parent_deformer.map(|d| d as usize))
        .collect();
    let spatial_lca = deformer_lca(base_model, &spatial_parent_defs);

    let chain_top_covers_spatial = chain.joints.len() >= 2
        && chain.top_deformer.is_some_and(|ct| {
            !spatial_parent_defs.is_empty()
                && spatial_parent_defs.iter().all(|opt| {
                    opt.is_some_and(|sd| {
                        deformer_ancestors_root_to_self(base_model, sd).contains(&ct)
                    })
                })
        });

    let (top_deformer, effective_joints): (Option<usize>, Vec<usize>) = if chain_top_covers_spatial
    {
        (chain.top_deformer, chain.joints.clone())
    } else if !spatial_meshes.is_empty() {
        let mut joints: Vec<usize> = Vec::new();
        for &opt_def in &spatial_parent_defs {
            let mut cur = opt_def;
            let mut hops = 0usize;
            while let Some(di) = cur
                && hops < base_model.deformers.len()
            {
                if !joints.contains(&di) {
                    joints.push(di);
                }
                if Some(di) == spatial_lca {
                    break;
                }
                cur = base_model
                    .deformers
                    .get(di)
                    .and_then(|d| d.parent_deformer.map(|p| p as usize));
                hops += 1;
            }
        }
        for &j in &chain.joints {
            let under_lca = match spatial_lca {
                Some(lca) => deformer_ancestors_root_to_self(base_model, j).contains(&lca),
                None => true,
            };
            if under_lca && !joints.contains(&j) {
                joints.push(j);
            }
        }
        joints.sort_by_key(|&di| {
            (
                deformer_ancestors_root_to_self(base_model, di)
                    .len()
                    .saturating_sub(1),
                di,
            )
        });
        (spatial_lca, joints)
    } else {
        (chain.top_deformer, chain.joints.clone())
    };

    // Sample vertices from the matched leg meshes (tightly prioritizing the area behind this item).
    let mut near_side_samples: Vec<(usize, usize)> = Vec::new();
    let mut side_raw_samples: Vec<(usize, usize)> = Vec::new();
    let mut all_raw_samples: Vec<(usize, usize)> = Vec::new();
    for &mi in &leg_meshes {
        let Some(geom) = rest_puppet.mesh_geometry(mi) else {
            continue;
        };
        let Some(m) = base_model.art_meshes.get(mi) else {
            continue;
        };
        let mid = normalize_id(&m.id);
        let pid_str = m
            .parent_part
            .and_then(|pi| base_model.parts.get(pi as usize))
            .map(|p| normalize_id(&p.id))
            .unwrap_or_default();
        let mesh_matches_side_explicit = side_tokens
            .iter()
            .any(|t| mid.contains(t) || pid_str.contains(t));

        for vi in 0..(m.vertex_count as usize) {
            if let (Some(&x), Some(&y)) =
                (geom.positions.get(vi * 2), geom.positions.get(vi * 2 + 1))
                && x.is_finite()
                && y.is_finite()
            {
                all_raw_samples.push((mi, vi));
                let matches_side = match inferred_side_is_left {
                    None => true,
                    Some(false) => mesh_matches_side_explicit || x <= model_center_x + 15.0,
                    Some(true) => mesh_matches_side_explicit || x >= model_center_x - 15.0,
                };
                if matches_side {
                    side_raw_samples.push((mi, vi));
                    if x >= item_min_x - 85.0
                        && x <= item_max_x + 85.0
                        && y >= item_min_y - 85.0
                        && y <= item_max_y + 85.0
                    {
                        near_side_samples.push((mi, vi));
                    }
                }
            }
        }
    }
    let chosen_raw = if near_side_samples.len() >= 8 {
        near_side_samples
    } else if !side_raw_samples.is_empty() {
        side_raw_samples
    } else {
        all_raw_samples
    };
    let sample_stride = (chosen_raw.len() / 220).max(1);
    let leg_samples: Vec<(usize, usize)> = chosen_raw
        .into_iter()
        .step_by(sample_stride)
        .take(220)
        .collect();

    // Collect explicit key values from joints, matched leg meshes, intermediate deformers, and bones.
    let mut param_extra_keys: HashMap<usize, Vec<f32>> = HashMap::new();
    let mut deformer_params: Vec<usize> = Vec::new();
    for &di in &effective_joints {
        if Some(di) == top_deformer {
            continue;
        }
        if let Some(def) = base_model.deformers.get(di) {
            for ax in &def.binding.axes {
                let pi = ax.parameter as usize;
                let valid = base_model.parameters.get(pi).is_some_and(|p| {
                    !p.blend_shape
                        && (p.max - p.min).abs() > 1e-4
                        && !is_excluded_leg_param(&p.id, inferred_side_is_left)
                });
                if !valid {
                    continue;
                }
                if !deformer_params.contains(&pi) {
                    deformer_params.push(pi);
                }
                param_extra_keys
                    .entry(pi)
                    .or_default()
                    .extend_from_slice(&ax.keys);
            }
        }
    }

    for &mi in &leg_meshes {
        let Some(mesh) = base_model.art_meshes.get(mi) else {
            continue;
        };
        for ax in &mesh.binding.axes {
            let pi = ax.parameter as usize;
            param_extra_keys
                .entry(pi)
                .or_default()
                .extend_from_slice(&ax.keys);
        }
        let mut cur = mesh.parent_deformer.map(|v| v as usize);
        let mut hops = 0usize;
        while let Some(di) = cur
            && hops < base_model.deformers.len()
        {
            if Some(di) == top_deformer {
                break;
            }
            if let Some(def) = base_model.deformers.get(di) {
                for ax in &def.binding.axes {
                    let pi = ax.parameter as usize;
                    param_extra_keys
                        .entry(pi)
                        .or_default()
                        .extend_from_slice(&ax.keys);
                }
                cur = def.parent_deformer.map(|p| p as usize);
            } else {
                break;
            }
            hops += 1;
        }
    }
    for def in &base_model.deformers {
        if matches!(def.kind, DeformerKind::Bone(_)) {
            for ax in &def.binding.axes {
                let pi = ax.parameter as usize;
                param_extra_keys
                    .entry(pi)
                    .or_default()
                    .extend_from_slice(&ax.keys);
            }
        }
    }

    // Universally probe all remaining non-blendshape parameters (zero fragile English name whitelist!).
    // Any parameter that does not actually move these leg vertices relative to `top_deformer` scores 0.0.
    let mut other_params: Vec<usize> = Vec::new();
    for (pi, param) in base_model.parameters.iter().enumerate() {
        if param.blend_shape
            || (param.max - param.min).abs() <= 1e-4
            || deformer_params.contains(&pi)
            || is_excluded_leg_param(&param.id, inferred_side_is_left)
        {
            continue;
        }
        other_params.push(pi);
    }

    let joint_pivots: Vec<(usize, (f32, f32))> = effective_joints
        .iter()
        .filter_map(|&di| {
            let p = joint_rest_world(&rest_puppet, base_model, di);
            (p.0.is_finite() && p.1.is_finite()).then_some((di, p))
        })
        .collect();

    let sample_rest_top_probe: Vec<(usize, usize, (f32, f32))> = leg_samples
        .iter()
        .filter_map(|&(mi, vi)| {
            let g0 = rest_puppet.mesh_geometry(mi)?;
            let x0 = *g0.positions.get(vi * 2)?;
            let y0 = *g0.positions.get(vi * 2 + 1)?;
            if !(x0.is_finite() && y0.is_finite()) {
                return None;
            }
            let rt = to_local_deformer(&rest_puppet, top_deformer, (x0, y0));
            Some((mi, vi, rt))
        })
        .collect();

    let mut probe_puppet = create_rest_puppet(base_model);
    let mut scored_params: Vec<(usize, bool, f32)> = Vec::new();
    let mut visible_probe: std::collections::HashSet<usize> = std::collections::HashSet::new();

    for (&pi, is_def) in deformer_params
        .iter()
        .map(|p| (p, true))
        .chain(other_params.iter().map(|p| (p, false)))
    {
        let Some(param) = base_model.parameters.get(pi) else {
            continue;
        };
        let lo = param.min.min(param.max);
        let hi = param.min.max(param.max);
        let def_val = param.default.clamp(lo, hi);

        let mut test_vals: Vec<f32> = vec![lo, hi];
        if let Some(extras) = param_extra_keys.get(&pi) {
            for &ek in extras {
                if ek.is_finite() {
                    let c = ek.clamp(lo, hi);
                    if (c - def_val).abs() > 1e-4
                        && !test_vals.iter().any(|&v| (v - c).abs() < 1e-4)
                    {
                        test_vals.push(c);
                    }
                }
            }
        }
        test_vals.retain(|&v| (v - def_val).abs() > 1e-4);
        test_vals.truncate(7);

        let mut max_residual = 0.0f32;
        for test_val in test_vals {
            reset_puppet_to_defaults(&mut probe_puppet, base_model);
            probe_puppet.set_value(pi, test_val);
            probe_puppet.update();

            visible_probe.clear();
            for d in probe_puppet.drawables() {
                if d.opacity > 0.05 {
                    visible_probe.insert(d.mesh);
                }
            }

            if is_def {
                for &(di, rest_p) in &joint_pivots {
                    if Some(di) == top_deformer {
                        continue;
                    }
                    let probe_offsets = [(0.0f32, 0.0f32), (0.0, 80.0), (80.0, 0.0)];
                    for (ox, oy) in probe_offsets {
                        let w0 = (rest_p.0 + ox, rest_p.1 + oy);
                        let loc_j = to_local_deformer(&rest_puppet, Some(di), w0);
                        let w1 = probe_puppet.deformer_point(di, loc_j.0, loc_j.1);
                        let predicted = match top_deformer {
                            Some(td) => {
                                let loc_t = to_local_deformer(&rest_puppet, Some(td), w0);
                                probe_puppet.deformer_point(td, loc_t.0, loc_t.1)
                            }
                            None => w0,
                        };
                        let d = ((w1.0 - predicted.0).powi(2) + (w1.1 - predicted.1).powi(2))
                            .sqrt();
                        if d.is_finite() {
                            max_residual = max_residual.max(d);
                        }
                    }
                }
            }
            for &(mi, vi, rest_top) in &sample_rest_top_probe {
                if !visible_probe.contains(&mi) {
                    continue;
                }
                if let Some(g1) = probe_puppet.mesh_geometry(mi)
                    && let (Some(&x1), Some(&y1)) =
                        (g1.positions.get(vi * 2), g1.positions.get(vi * 2 + 1))
                {
                    let predicted = match top_deformer {
                        Some(td) => probe_puppet.deformer_point(td, rest_top.0, rest_top.1),
                        None => rest_top,
                    };
                    let d = ((x1 - predicted.0).powi(2) + (y1 - predicted.1).powi(2)).sqrt();
                    if d.is_finite() {
                        max_residual = max_residual.max(d);
                    }
                }
            }
        }
        if max_residual > 1.5 {
            scored_params.push((pi, is_def, max_residual));
        }
    }

    let rest_in_top: Vec<(f32, f32)> = world_points
        .iter()
        .map(|&wp| to_local_deformer(&rest_puppet, top_deformer, wp))
        .collect();

    if scored_params.is_empty() {
        // Even with zero residual motion below `top_deformer`, directly attach to the
        // spatially-discovered leg deformer instead of falling back to a generic lower-body deformer.
        if top_deformer.is_some() && !spatial_meshes.is_empty() {
            let mut flat = Vec::with_capacity(rest_in_top.len() * 2);
            for &(lx, ly) in &rest_in_top {
                flat.push(lx);
                flat.push(ly);
            }
            return Some(BakedArmMesh {
                parent_deformer: top_deformer,
                binding: Binding::default(),
                positions: flat,
                opacities: vec![opacity.clamp(0.0, 1.0)],
                draw_orders: vec![draw_order],
                sort_axis: None,
            });
        }
        return None;
    }

    scored_params.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    if scored_params.len() > 2 {
        let keep_fourth = scored_params.get(3).is_some_and(|x| x.2 > 4.0);
        let keep_third = scored_params.get(2).is_some_and(|x| x.2 > 4.0);
        scored_params.truncate(if keep_fourth {
            4
        } else if keep_third {
            3
        } else {
            2
        });
    }

    let axis_caps: &[usize] = match scored_params.len() {
        1 => &[11],
        2 => &[9, 5],
        3 => &[7, 3, 3],
        _ => &[4, 3, 3, 2],
    };

    let mut axes = Vec::with_capacity(scored_params.len());
    for (idx, &(pi, _, _)) in scored_params.iter().enumerate() {
        let Some(param) = base_model.parameters.get(pi) else {
            continue;
        };
        let cap = axis_caps.get(idx).copied().unwrap_or(3);
        let extra = param_extra_keys.get(&pi).map(Vec::as_slice).unwrap_or(&[]);
        let keys = build_axis_keys(param.min, param.default, param.max, extra, cap);
        axes.push(BindingAxis {
            parameter: pi as u32,
            keys,
        });
    }

    let binding = Binding {
        axes,
        curves: Vec::new(),
    };
    let keyform_count = binding.keyform_count();
    if keyform_count <= 1 {
        return None;
    }

    let all_axes_from_deformers = scored_params.iter().all(|x| x.1);
    let mut active_joints: Vec<(usize, (f32, f32))> = Vec::new();
    if let (Some(&(_, p_first)), Some(&(_, p_last))) = (joint_pivots.first(), joint_pivots.last()) {
        let dx = p_last.0 - p_first.0;
        let dy = p_last.1 - p_first.1;
        let len = (dx * dx + dy * dy).sqrt();
        let leg_dir = if len > 10.0 {
            (dx / len, dy / len)
        } else {
            (0.0, 1.0)
        };
        for &(di, pj) in &joint_pivots {
            if let Some(&(_, prev_p)) = active_joints.last() {
                let proj = (pj.0 - prev_p.0) * leg_dir.0 + (pj.1 - prev_p.1) * leg_dir.1;
                let dist = ((pj.0 - prev_p.0).powi(2) + (pj.1 - prev_p.1).powi(2)).sqrt();
                let is_last = Some(&(di, pj)) == joint_pivots.last();
                if proj > 15.0 || (is_last && dist > 15.0) {
                    active_joints.push((di, pj));
                }
            } else {
                active_joints.push((di, pj));
            }
        }
    }

    let use_lbs = all_axes_from_deformers && active_joints.len() >= 2;
    if !use_lbs && leg_samples.is_empty() {
        return None;
    }

    let positions_flat = if use_lbs {
        bake_spherical_joint_skinning(
            base_model,
            &rest_puppet,
            top_deformer,
            &active_joints,
            world_points,
            &rest_in_top,
            &binding,
            false,
        )
    } else {
        let mut positions_flat = Vec::with_capacity(keyform_count * world_points.len() * 2);
        let mut pose_puppet = create_rest_puppet(base_model);
        // IDW deformation transfer from spatially-matched original leg meshes in `top_deformer` local space.
        let mut sample_rest_world: Vec<(f32, f32)> = Vec::with_capacity(leg_samples.len());
        let mut valid_samples: Vec<(usize, usize)> = Vec::with_capacity(leg_samples.len());
        for &(mi, vi) in &leg_samples {
            if let Some(g) = rest_puppet.mesh_geometry(mi)
                && let (Some(&x), Some(&y)) = (g.positions.get(vi * 2), g.positions.get(vi * 2 + 1))
                && x.is_finite()
                && y.is_finite()
            {
                valid_samples.push((mi, vi));
                sample_rest_world.push((x, y));
            }
        }
        if valid_samples.is_empty() {
            return None;
        }
        let sample_rest_top: Vec<(f32, f32)> = sample_rest_world
            .iter()
            .map(|&sw| to_local_deformer(&rest_puppet, top_deformer, sw))
            .collect();

        const K_NEIGHBORS: usize = 8;
        const SIGMA_SQ: f32 = 25.0 * 25.0;
        let mut vertex_neighbors: Vec<Vec<(usize, f32)>> = Vec::with_capacity(world_points.len());
        for &wp in world_points {
            let mut dists: Vec<(usize, f32)> = sample_rest_world
                .iter()
                .enumerate()
                .map(|(si, &sp)| {
                    let dx = wp.0 - sp.0;
                    let dy = wp.1 - sp.1;
                    (si, dx * dx + dy * dy)
                })
                .collect();
            dists.sort_by(|a, b| a.1.total_cmp(&b.1));
            dists.truncate(K_NEIGHBORS);
            let mut weights: Vec<(usize, f32)> = dists
                .into_iter()
                .map(|(si, d2)| (si, 1.0 / (d2 + SIGMA_SQ)))
                .collect();
            let total_w: f32 = weights.iter().map(|x| x.1).sum();
            if total_w > 0.0 {
                for (_, w) in &mut weights {
                    *w /= total_w;
                }
            }
            vertex_neighbors.push(weights);
        }

        let mut visible_at_kf: std::collections::HashSet<usize> = std::collections::HashSet::new();
        for kf in 0..keyform_count {
            reset_puppet_to_defaults(&mut pose_puppet, base_model);
            let mut rem = kf;
            for ax in &binding.axes {
                let len = ax.keys.len().max(1);
                let ki = rem % len;
                rem /= len;
                if let Some(&val) = ax.keys.get(ki) {
                    pose_puppet.set_value(ax.parameter as usize, val);
                }
            }
            pose_puppet.update();

            visible_at_kf.clear();
            for d in pose_puppet.drawables() {
                if d.opacity > 0.05 {
                    visible_at_kf.insert(d.mesh);
                }
            }

            let mut sample_deltas: Vec<Option<(f32, f32)>> =
                Vec::with_capacity(valid_samples.len());
            for (si, &(mi, vi)) in valid_samples.iter().enumerate() {
                if !visible_at_kf.contains(&mi) {
                    sample_deltas.push(None);
                    continue;
                }
                let rest_top = sample_rest_top.get(si).copied().unwrap_or((0.0, 0.0));
                let delta = if let Some(g) = pose_puppet.mesh_geometry(mi)
                    && let (Some(&x), Some(&y)) =
                        (g.positions.get(vi * 2), g.positions.get(vi * 2 + 1))
                {
                    let pose_top = to_local_deformer(&pose_puppet, top_deformer, (x, y));
                    if pose_top.0.is_finite() && pose_top.1.is_finite() {
                        Some((pose_top.0 - rest_top.0, pose_top.1 - rest_top.1))
                    } else {
                        None
                    }
                } else {
                    None
                };
                sample_deltas.push(delta);
            }

            for (vi, neighbors) in vertex_neighbors.iter().enumerate() {
                let base_top = rest_in_top.get(vi).copied().unwrap_or((0.0, 0.0));
                let mut dx = 0.0f32;
                let mut dy = 0.0f32;
                let mut vis_w = 0.0f32;
                for &(si, w) in neighbors {
                    if let Some(Some((sdx, sdy))) = sample_deltas.get(si) {
                        dx += w * sdx;
                        dy += w * sdy;
                        vis_w += w;
                    }
                }
                if vis_w > 1e-5 {
                    positions_flat.push(base_top.0 + dx / vis_w);
                    positions_flat.push(base_top.1 + dy / vis_w);
                } else {
                    positions_flat.push(base_top.0);
                    positions_flat.push(base_top.1);
                }
            }
        }
        positions_flat
    };

    if positions_flat.len() != keyform_count.saturating_mul(world_points.len() * 2) {
        return None;
    }

    let sort_axis = if active_joints.len() >= 2 {
        let p0 = active_joints[0].1;
        let p_last = active_joints[active_joints.len() - 1].1;
        let dx = p_last.0 - p0.0;
        let dy = p_last.1 - p0.1;
        let len = dx.hypot(dy);
        (len > 10.0).then_some((p0, (dx / len, dy / len)))
    } else {
        None
    };

    Some(BakedArmMesh {
        parent_deformer: top_deformer,
        binding,
        positions: positions_flat,
        opacities: vec![opacity.clamp(0.0, 1.0); keyform_count],
        draw_orders: vec![draw_order; keyform_count],
        sort_axis,
    })
}

/// Merges optional base character physics with custom item sway pendulums.
/// Preserves all original hair/skirt settings intact and synthesizes sensible
/// gravity/fps defaults if the base model had no `physics3.json`.
pub fn merge_physics_rig(
    base_rig: Option<&PhysicsRig>,
    custom_groups: &[PhysicsGroup],
) -> Option<PhysicsRig> {
    if custom_groups.is_empty() {
        return base_rig.cloned();
    }
    let mut rig = base_rig.cloned().unwrap_or(PhysicsRig {
        fps: 60.0,
        gravity_x: 0.0,
        gravity_y: -1.0,
        wind_x: 0.0,
        wind_y: 0.0,
        groups: Vec::new(),
    });
    if rig.fps <= 0.0 {
        rig.fps = 60.0;
    }
    if rig.gravity_x.abs() < 1e-4 && rig.gravity_y.abs() < 1e-4 {
        rig.gravity_y = -1.0;
    }
    rig.groups.extend(custom_groups.iter().cloned());
    Some(rig)
}

fn resolve_sway_inputs(model: &Model, target: &AttachTarget) -> Vec<PhysicsInput> {
    let preferred: &[(&str, PhysicsIo, bool)] = match target {
        AttachTarget::Head => &[
            ("paramanglex", PhysicsIo::X, false),
            ("paramanglez", PhysicsIo::Angle, false),
            ("parambodyanglez", PhysicsIo::Angle, false),
            ("parambodyanglex", PhysicsIo::X, false),
        ],
        AttachTarget::ArmR | AttachTarget::HandR => &[
            ("paramshoulderr", PhysicsIo::Angle, false),
            ("paramarmr", PhysicsIo::Angle, false),
            ("parambodyanglez", PhysicsIo::Angle, false),
            ("parambodyanglex", PhysicsIo::X, false),
        ],
        AttachTarget::ArmL | AttachTarget::HandL => &[
            ("paramshoulderl", PhysicsIo::Angle, false),
            ("paramarml", PhysicsIo::Angle, false),
            ("parambodyanglez", PhysicsIo::Angle, false),
            ("parambodyanglex", PhysicsIo::X, false),
        ],
        AttachTarget::BodyWithArms => &[
            ("parambodyanglex", PhysicsIo::X, false),
            ("parambodyanglez", PhysicsIo::Angle, false),
            ("paramshoulderr", PhysicsIo::Angle, false),
            ("paramshoulderl", PhysicsIo::Angle, true),
        ],
        _ => &[
            ("parambodyanglex", PhysicsIo::X, false),
            ("parambodyanglez", PhysicsIo::Angle, false),
            ("paramanglez", PhysicsIo::Angle, false),
            ("parambreath", PhysicsIo::X, false),
        ],
    };

    let max_inputs = if matches!(target, AttachTarget::BodyWithArms) {
        4
    } else {
        2
    };
    let mut matched: Vec<(String, PhysicsIo, bool)> = Vec::new();
    for &(tok, kind, reflect) in preferred {
        if matched.len() >= max_inputs {
            break;
        }
        if let Some(p) = model.parameters.iter().find(|p| {
            !p.blend_shape
                && (p.max - p.min).abs() > 1e-4
                && normalize_id(&p.id).contains(tok)
                && !matched.iter().any(|(existing, _, _)| existing == &p.id)
        }) {
            matched.push((p.id.clone(), kind, reflect));
        }
    }

    if matched.is_empty()
        && let Some(fallback) = model
            .parameters
            .iter()
            .find(|p| !p.blend_shape && (p.max - p.min).abs() > 1e-4)
    {
        matched.push((fallback.id.clone(), PhysicsIo::Angle, false));
    }

    let weights: &[f32] = match matched.len() {
        1 => &[100.0],
        2 => &[60.0, 40.0],
        3 => &[50.0, 25.0, 25.0],
        _ => &[40.0, 24.0, 18.0, 18.0],
    };
    matched
        .into_iter()
        .zip(weights.iter().copied())
        .map(|((param, kind, reflect), weight)| PhysicsInput {
            param,
            weight,
            kind,
            reflect,
        })
        .collect()
}

fn free_param_id(model: &Model, base: &str) -> String {
    if !model.parameters.iter().any(|p| p.id == base) {
        return base.to_string();
    }
    let mut n = 2usize;
    loop {
        let cand = format!("{base}_{n}");
        if !model.parameters.iter().any(|p| p.id == cand) {
            return cand;
        }
        n += 1;
    }
}

fn apply_physics_sway(
    model: &mut Model,
    rest_puppet: &Puppet,
    mesh_idx: usize,
    item: &CostumeItem,
) -> Option<PhysicsGroup> {
    let (max_angle_deg, mobility, acceleration, out_scale) = match item.physics_sway {
        PhysicsSwayPreset::None => return None,
        PhysicsSwayPreset::Light => (8.0f32, 0.88f32, 0.90f32, 100.0f32),
        PhysicsSwayPreset::Medium => (15.0f32, 0.92f32, 1.15f32, 140.0f32),
        PhysicsSwayPreset::Strong => (24.0f32, 0.95f32, 1.40f32, 180.0f32),
    };

    let inputs = resolve_sway_inputs(model, &item.attach_target);
    if inputs.is_empty() {
        return None;
    }

    let (old_kf, vc, parent_def) = {
        let mesh = model.art_meshes.get(mesh_idx)?;
        (
            mesh.binding.keyform_count().max(1),
            mesh.vertex_count as usize,
            mesh.parent_deformer.map(|d| d as usize),
        )
    };
    if vc == 0 {
        return None;
    }

    let sway_keys: &[f32] = if old_kf == 1 {
        &[-30.0, -15.0, 0.0, 15.0, 30.0]
    } else if old_kf.saturating_mul(3) <= MAX_HIDE_MOTION_KEYFORMS {
        &[-30.0, 0.0, 30.0]
    } else {
        return None;
    };

    let sanitized: String = item
        .id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let param_id = free_param_id(model, &format!("PARAM_SWAY_{sanitized}"));
    let param_idx = model.parameters.len() as u32;
    model.parameters.push(Parameter {
        id: param_id.clone(),
        min: -30.0,
        max: 30.0,
        default: 0.0,
        repeat: false,
        decimals: 1,
        blend_shape: false,
    });

    // If the mesh was reparented onto a newly cloned no-fade deformer, evaluate against a puppet built from `model`.
    let needs_fresh_puppet =
        parent_def.is_some_and(|pd| pd >= rest_puppet.model().deformers.len());
    let fresh_puppet = needs_fresh_puppet.then(|| create_rest_puppet(model));
    let eval_puppet = fresh_puppet.as_ref().unwrap_or(rest_puppet);

    let pivot_world = (item.transform.center_x, item.transform.center_y);
    let pivot_in_parent = to_local_deformer(eval_puppet, parent_def, pivot_world);
    let pivot_world_check = match parent_def {
        Some(pd) => eval_puppet.deformer_point(pd, pivot_in_parent.0, pivot_in_parent.1),
        None => pivot_in_parent,
    };
    let effective_pivot_w = if pivot_world_check.0.is_finite() && pivot_world_check.1.is_finite() {
        pivot_world_check
    } else {
        pivot_world
    };

    let mesh = model.art_meshes.get_mut(mesh_idx)?;
    let old_positions = mesh.positions.clone();
    let old_opacities = mesh.opacities.clone();
    let old_draw_orders = mesh.draw_orders.clone();
    let stride = vc * 2;
    if old_positions.len() < old_kf * stride {
        return None;
    }

    let mut max_pos_dy = 0.0f32;
    let mut max_neg_dy = 0.0f32;
    for vi in 0..vc {
        let lx = old_positions.get(vi * 2).copied().unwrap_or(0.0);
        let ly = old_positions.get(vi * 2 + 1).copied().unwrap_or(0.0);
        let wp = match parent_def {
            Some(pd) => eval_puppet.deformer_point(pd, lx, ly),
            None => (lx, ly),
        };
        let dy = wp.1 - effective_pivot_w.1;
        if dy.is_finite() {
            if dy > max_pos_dy {
                max_pos_dy = dy;
            }
            if -dy > max_neg_dy {
                max_neg_dy = -dy;
            }
        }
    }
    let hang_sign = if max_pos_dy >= max_neg_dy { 1.0f32 } else { -1.0f32 };
    let hang_len = max_pos_dy.max(max_neg_dy);
    // Top-anchored hanging garments (capes, skirts, hair, ribbons, bags with pivot at top)
    // bend progressively along their length so the collar/shoulders stay pinned without ripping.
    let use_soft_cloth_bend = item.transform.pivot_y <= 0.35 && hang_len > 10.0;

    let mut new_positions = Vec::with_capacity(sway_keys.len() * old_kf * stride);
    let mut new_opacities = Vec::with_capacity(sway_keys.len() * old_kf);
    let mut new_draw_orders = Vec::with_capacity(sway_keys.len() * old_kf);

    for &sk in sway_keys {
        let angle_rad = (max_angle_deg * (sk / 30.0)).to_radians();
        let (sin_a, cos_a) = angle_rad.sin_cos();
        let is_zero = angle_rad.abs() < 1e-6;

        for kf in 0..old_kf {
            let base_off = kf * stride;
            for vi in 0..vc {
                let lx = old_positions.get(base_off + vi * 2).copied().unwrap_or(0.0);
                let ly = old_positions
                    .get(base_off + vi * 2 + 1)
                    .copied()
                    .unwrap_or(0.0);
                if is_zero {
                    new_positions.push(lx);
                    new_positions.push(ly);
                } else {
                    let wp = match parent_def {
                        Some(pd) => eval_puppet.deformer_point(pd, lx, ly),
                        None => (lx, ly),
                    };
                    let dx = wp.0 - effective_pivot_w.0;
                    let dy = wp.1 - effective_pivot_w.1;
                    if use_soft_cloth_bend {
                        const ANCHOR_BAND: f32 = 0.14;
                        let s = ((dy * hang_sign) / hang_len).clamp(0.0, 1.0);
                        let u = ((s - ANCHOR_BAND) / (1.0 - ANCHOR_BAND)).clamp(0.0, 1.0);
                        if u <= 1e-5 {
                            new_positions.push(lx);
                            new_positions.push(ly);
                        } else {
                            let u2 = u * u;
                            let sway_curve = u2 * (0.65 + 0.35 * u);
                            let shift_x = -hang_sign * hang_len * sin_a * sway_curve;
                            let shift_y = -hang_sign * hang_len * (1.0 - cos_a) * 0.45 * u2;
                            let local_a = angle_rad * 0.35 * u2;
                            let (ls, lc) = local_a.sin_cos();
                            let rot_w = (
                                effective_pivot_w.0 + shift_x + dx * lc,
                                wp.1 + shift_y + dx * ls,
                            );
                            let loc = to_local_deformer(eval_puppet, parent_def, rot_w);
                            new_positions.push(loc.0);
                            new_positions.push(loc.1);
                        }
                    } else {
                        let rot_w = (
                            effective_pivot_w.0 + dx * cos_a - dy * sin_a,
                            effective_pivot_w.1 + dx * sin_a + dy * cos_a,
                        );
                        let loc = to_local_deformer(eval_puppet, parent_def, rot_w);
                        new_positions.push(loc.0);
                        new_positions.push(loc.1);
                    }
                }
            }
            new_opacities.push(old_opacities.get(kf).copied().unwrap_or(1.0));
            new_draw_orders.push(old_draw_orders.get(kf).copied().unwrap_or(500.0));
        }
    }

    mesh.binding.axes.push(BindingAxis {
        parameter: param_idx,
        keys: sway_keys.to_vec(),
    });
    mesh.positions = new_positions;
    mesh.opacities = new_opacities;
    mesh.draw_orders = new_draw_orders;

    Some(PhysicsGroup {
        id: format!("PhysicsSway_{sanitized}"),
        name: format!("Ayunan {}", item.name),
        inputs,
        outputs: vec![PhysicsOutput {
            param: param_id,
            vertex: 1,
            scale: out_scale,
            weight: 100.0,
            kind: PhysicsIo::Angle,
            reflect: false,
        }],
        nodes: vec![
            PhysicsNode {
                x: 0.0,
                y: 0.0,
                mobility: 0.95,
                delay: 0.95,
                acceleration: 1.0,
                radius: 0.0,
            },
            PhysicsNode {
                x: 0.0,
                y: 10.0,
                mobility,
                delay: 0.90,
                acceleration,
                radius: 10.0,
            },
        ],
        norm_position: PhysicsRange {
            min: -10.0,
            default: 0.0,
            max: 10.0,
        },
        norm_angle: PhysicsRange {
            min: -10.0,
            default: 0.0,
            max: 10.0,
        },
    })
}

fn try_bake_brow_swap_binding(
    base_model: &Model,
    caps: &crate::head_shape::HeadShapeCapabilities,
    is_left_rig: bool,
    world_points: &[(f32, f32)],
    opacity: f32,
    draw_order: f32,
) -> Option<BakedArmMesh> {
    if world_points.is_empty() || base_model.parameters.is_empty() {
        return None;
    }
    let brow_ids = if is_left_rig {
        &caps.brow_l_mesh_ids
    } else {
        &caps.brow_r_mesh_ids
    };
    let brow_indices: Vec<usize> = base_model
        .art_meshes
        .iter()
        .enumerate()
        .filter(|(_, m)| brow_ids.iter().any(|id| id == &m.id))
        .map(|(i, _)| i)
        .collect();
    if brow_indices.is_empty() {
        return None;
    }
    let parent_deformer = brow_indices
        .first()
        .and_then(|&mi| base_model.art_meshes.get(mi))
        .and_then(|m| m.parent_deformer.map(|d| d as usize))
        .or_else(|| resolve_anchor_with_custom(base_model, &AttachTarget::Head, None));

    let rest_puppet = create_rest_puppet(base_model);
    let sample_indexed = |p: &Puppet| -> Vec<((usize, usize), (f32, f32))> {
        let mut pts = Vec::new();
        for &mi in &brow_indices {
            if let Some(geom) = p.mesh_geometry(mi) {
                for (vi, pair) in geom.positions.chunks_exact(2).enumerate() {
                    if let (Some(&x), Some(&y)) = (pair.first(), pair.get(1))
                        && x.is_finite()
                        && y.is_finite()
                    {
                        pts.push(((mi, vi), (x, y)));
                    }
                }
            }
        }
        pts
    };
    let rest_pts = sample_indexed(&rest_puppet);
    if rest_pts.is_empty() {
        return None;
    }
    let rest_map: HashMap<(usize, usize), (f32, f32)> = rest_pts.iter().copied().collect();

    // Scale displacement threshold relative to head/brow span so normalized Cubism rigs (ppu=1000) work too.
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    let mut min_x = f32::MAX;
    let mut max_x = f32::MIN;
    for &(_, (x, y)) in &rest_pts {
        min_x = min_x.min(x);
        max_x = max_x.max(x);
        min_y = min_y.min(y);
        max_y = max_y.max(y);
    }
    let brow_span = (max_x - min_x).max(max_y - min_y).max(1e-4);
    let min_disp = (brow_span * 0.015).max(1e-4);
    let idw_sigma = (brow_span * 0.18).max(1e-3);
    let idw_sigma_sq = idw_sigma * idw_sigma;

    // Collect distinct parameter indices bound on the brow meshes themselves and their ancestor brow deformers.
    let mut param_candidates: Vec<u32> = Vec::new();
    for &mi in &brow_indices {
        let Some(mesh) = base_model.art_meshes.get(mi) else {
            continue;
        };
        for ax in &mesh.binding.axes {
            if !param_candidates.contains(&ax.parameter) {
                param_candidates.push(ax.parameter);
            }
        }
        let mut cur_def = mesh.parent_deformer.map(|d| d as usize);
        let mut hops = 0usize;
        while let Some(di) = cur_def
            && hops < 8
        {
            let Some(def) = base_model.deformers.get(di) else {
                break;
            };
            for ax in &def.binding.axes {
                if let Some(param) = base_model.parameters.get(ax.parameter as usize) {
                    let pt = crate::head_shape::split_tokens(&param.id);
                    let is_brow_param = crate::head_shape::has_token(
                        &pt,
                        &["brow", "brows", "eyebrow", "eyebrows", "browr", "browl", "mayu"],
                    );
                    if is_brow_param && !param_candidates.contains(&ax.parameter) {
                        param_candidates.push(ax.parameter);
                    }
                }
            }
            cur_def = def.parent_deformer.map(|p| p as usize);
            hops += 1;
        }
    }

    // Score parameters by max per-vertex displacement relative to rest.
    let mut scored: Vec<(f32, u32)> = Vec::new();
    for pid in param_candidates {
        let Some(param) = base_model.parameters.get(pid as usize) else {
            continue;
        };
        let mut max_disp = 0.0f32;
        for &val in &[param.min, param.max] {
            let mut p = create_rest_puppet(base_model);
            p.set_value(pid as usize, val);
            p.update();
            for (key, (bx, by)) in sample_indexed(&p) {
                if let Some(&(ax, ay)) = rest_map.get(&key) {
                    let d = (bx - ax).hypot(by - ay);
                    max_disp = max_disp.max(d);
                }
            }
        }
        if max_disp > min_disp {
            scored.push((max_disp, pid));
        }
    }
    if scored.is_empty() {
        return None;
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    let axes_count = scored.len().min(2);
    let mut axes = Vec::with_capacity(axes_count);
    for (_, pid) in scored.into_iter().take(axes_count) {
        let Some(param) = base_model.parameters.get(pid as usize) else {
            continue;
        };
        let max_keys = if axes_count == 1 { 5 } else { 3 };
        let mut keys = vec![param.min, param.default, param.max];
        if max_keys >= 5 {
            keys.push((param.min + param.default) * 0.5);
            keys.push((param.default + param.max) * 0.5);
        }
        keys.sort_by(|a, b| a.total_cmp(b));
        keys.dedup_by(|a, b| (*a - *b).abs() < 1e-4);
        axes.push(BindingAxis {
            parameter: pid,
            keys,
        });
    }
    let binding = Binding {
        axes,
        curves: Vec::new(),
    };
    let kf_count: usize = binding
        .axes
        .iter()
        .map(|a| a.keys.len().max(1))
        .fold(1usize, |acc, n| acc.saturating_mul(n));

    let local_rest_pts: Vec<(f32, f32)> = rest_pts
        .iter()
        .map(|&(_, wp)| to_local_deformer(&rest_puppet, parent_deformer, wp))
        .collect();
    let local_world_pts: Vec<(f32, f32)> = world_points
        .iter()
        .map(|&wp| to_local_deformer(&rest_puppet, parent_deformer, wp))
        .collect();

    let mut positions = Vec::with_capacity(kf_count * world_points.len() * 2);
    let mut combo = vec![0usize; binding.axes.len()];
    for _ in 0..kf_count {
        let mut p = create_rest_puppet(base_model);
        for (ai, ax) in binding.axes.iter().enumerate() {
            if let Some(&ki) = combo.get(ai)
                && let Some(&val) = ax.keys.get(ki)
            {
                p.set_value(ax.parameter as usize, val);
            }
        }
        p.update();
        let cur_map: HashMap<(usize, usize), (f32, f32)> = sample_indexed(&p).into_iter().collect();

        // Compute per-sample residual delta in parent_deformer local space to preserve brow tilt/rotation.
        let mut sample_deltas: Vec<((f32, f32), (f32, f32))> = Vec::with_capacity(rest_pts.len());
        for (&(key, _), &l_rest) in rest_pts.iter().zip(local_rest_pts.iter()) {
            if let Some(&cur_w) = cur_map.get(&key) {
                let l_cur = to_local_deformer(&p, parent_deformer, cur_w);
                sample_deltas.push((l_rest, (l_cur.0 - l_rest.0, l_cur.1 - l_rest.1)));
            }
        }

        for &lp in &local_world_pts {
            let mut wsum = 0.0f64;
            let mut dx_sum = 0.0f64;
            let mut dy_sum = 0.0f64;
            for &(sp, (sdx, sdy)) in &sample_deltas {
                let dist_sq = (lp.0 - sp.0).powi(2) + (lp.1 - sp.1).powi(2);
                let w = 1.0f64 / (dist_sq as f64 + idw_sigma_sq as f64);
                wsum += w;
                dx_sum += w * sdx as f64;
                dy_sum += w * sdy as f64;
            }
            let (dx, dy) = if wsum > 1e-12 {
                ((dx_sum / wsum) as f32, (dy_sum / wsum) as f32)
            } else {
                (0.0, 0.0)
            };
            positions.push(lp.0 + dx);
            positions.push(lp.1 + dy);
        }

        for (ai, ax) in binding.axes.iter().enumerate() {
            if let Some(c) = combo.get_mut(ai) {
                *c += 1;
                if *c < ax.keys.len() {
                    break;
                }
                *c = 0;
            }
        }
    }

    Some(BakedArmMesh {
        parent_deformer,
        binding,
        positions,
        opacities: vec![opacity.clamp(0.0, 1.0); kf_count],
        draw_orders: vec![draw_order; kf_count],
        sort_axis: None,
    })
}

struct ArmElbowDepthSplit {
    elbow_di: usize,
    elbow_origin: (f32, f32),
    cap_lower_origin: (f32, f32),
    cap_upper_origin: (f32, f32),
    distal_normal: (f32, f32),
    seg_len: f32,
    upper_order: f32,
    upper_beside_id: String,
    cap_mask_meshes: Vec<u32>,
    span_threshold: f32,
}

struct SlicedMeshHalf {
    uvs: Vec<f32>,
    indices: Vec<u16>,
    positions: Vec<f32>,
    world_points: Vec<(f32, f32)>,
}

fn is_body_order_part(part_id: &str) -> bool {
    let n = normalize_id(part_id);
    let includes = ["upperbody", "lowerbody", "skirt", "dress", "torso", "body"];
    let excludes = [
        "arm", "hand", "leg", "foot", "head", "hair", "face", "eye", "mouth", "brow", "neck",
    ];
    includes.iter().any(|t| n.contains(t)) && excludes.iter().all(|t| !n.contains(t))
}

fn resolve_arm_elbow_depth_split(
    orig_model: &Model,
    rest_puppet: &Puppet,
    item: &CostumeItem,
) -> Option<ArmElbowDepthSplit> {
    if !matches!(item.attach_target, AttachTarget::ArmL | AttachTarget::ArmR) {
        return None;
    }
    if item
        .target_deformer_id
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty())
    {
        return None;
    }
    if item.physics_sway != PhysicsSwayPreset::None {
        return None;
    }
    if item.draw_order_anchor.side != DrawAnchorSide::After {
        return None;
    }

    let chain = resolve_arm_chain(orig_model, &item.attach_target);
    let arm_part_idx = chain.arm_part?;
    let arm_part_id = orig_model.parts.get(arm_part_idx)?.id.as_str();
    if item.draw_order_anchor.part_id.as_deref() != Some(arm_part_id) {
        return None;
    }
    if chain.joints.len() < 2 {
        return None;
    }

    // If any part in the arm's ancestor chain dynamically switches draw order,
    // no mesh inside the part stays statically behind the torso.
    let mut cur_part = Some(arm_part_idx);
    let mut hops = 0usize;
    while let Some(pi) = cur_part
        && hops < orig_model.parts.len()
    {
        let p = orig_model.parts.get(pi)?;
        if slice_varies(&p.draw_orders, 5.0) {
            return None;
        }
        cur_part = p.parent_part.map(|pp| pp as usize);
        hops += 1;
    }

    let mut min_body_order = f32::INFINITY;
    for (mi, m) in orig_model.art_meshes.iter().enumerate() {
        if !m.visible || !m.enabled || m.indices.is_empty() {
            continue;
        }
        let is_body = m
            .parent_part
            .and_then(|pi| orig_model.parts.get(pi as usize))
            .is_some_and(|p| is_body_order_part(&p.id));
        if is_body {
            let ord = if mi < rest_puppet.model().art_meshes.len() {
                rest_puppet.mesh_draw_order_value(mi)
            } else {
                m.draw_orders.first().copied().unwrap_or(500.0)
            };
            if ord.is_finite() {
                min_body_order = min_body_order.min(ord);
            }
        }
    }
    if !min_body_order.is_finite() {
        return None;
    }

    let mut static_upper: Vec<(usize, f32)> = Vec::new();
    let mut dynamic_forearm: Vec<usize> = Vec::new();
    let arm_part_u32 = arm_part_idx as u32;
    for (mi, m) in orig_model.art_meshes.iter().enumerate() {
        if m.parent_part != Some(arm_part_u32) || !m.visible || !m.enabled || m.indices.is_empty() {
            continue;
        }
        let mut min_o = f32::INFINITY;
        let mut max_o = f32::NEG_INFINITY;
        for &o in &m.draw_orders {
            if o.is_finite() {
                min_o = min_o.min(o);
                max_o = max_o.max(o);
            }
        }
        if !min_o.is_finite() || !max_o.is_finite() {
            continue;
        }
        let rest_o = if mi < rest_puppet.model().art_meshes.len() {
            rest_puppet.mesh_draw_order_value(mi)
        } else {
            m.draw_orders.first().copied().unwrap_or(min_o)
        };
        if (max_o - min_o) > 30.0 && max_o > min_body_order {
            dynamic_forearm.push(mi);
        } else if (max_o - min_o) <= 5.0 && rest_o < min_body_order {
            static_upper.push((mi, rest_o));
        }
    }
    if static_upper.is_empty() || dynamic_forearm.is_empty() {
        return None;
    }

    let shoulder_di = *chain.joints.first()?;
    let elbow_di = *chain.joints.get(1)?;
    let shoulder = joint_rest_world(rest_puppet, orig_model, shoulder_di);
    let elbow = joint_rest_world(rest_puppet, orig_model, elbow_di);
    let dx1 = elbow.0 - shoulder.0;
    let dy1 = elbow.1 - shoulder.1;
    let seg_len = dx1.hypot(dy1);
    if !seg_len.is_finite() || seg_len <= 1e-3 {
        return None;
    }
    let u1 = (dx1 / seg_len, dy1 / seg_len);
    let distal_normal = if let Some(&wrist_di) = chain.joints.get(2) {
        let wrist = joint_rest_world(rest_puppet, orig_model, wrist_di);
        let dx2 = wrist.0 - elbow.0;
        let dy2 = wrist.1 - elbow.1;
        let len2 = dx2.hypot(dy2);
        if len2.is_finite() && len2 > 1e-3 {
            let u2 = (dx2 / len2, dy2 / len2);
            let bx = u1.0 + u2.0;
            let by = u1.1 + u2.1;
            let blen = bx.hypot(by);
            if blen > 1e-3 {
                (bx / blen, by / blen)
            } else {
                u1
            }
        } else {
            u1
        }
    } else {
        u1
    };

    let mesh_signed_centroid = |mi: usize| -> Option<f32> {
        let geom = rest_puppet.mesh_geometry(mi)?;
        let mut sum = 0.0f32;
        let mut count = 0usize;
        for c in geom.positions.chunks_exact(2) {
            if let (Some(&x), Some(&y)) = (c.first(), c.get(1))
                && x.is_finite()
                && y.is_finite()
            {
                sum += (x - elbow.0) * distal_normal.0 + (y - elbow.1) * distal_normal.1;
                count += 1;
            }
        }
        (count > 0).then_some(sum / count as f32)
    };

    let mut upper_ds: Vec<f32> = static_upper
        .iter()
        .filter_map(|&(mi, _)| mesh_signed_centroid(mi))
        .collect();
    let mut lower_ds: Vec<f32> = dynamic_forearm
        .iter()
        .filter_map(|&mi| mesh_signed_centroid(mi))
        .collect();
    if upper_ds.is_empty() || lower_ds.is_empty() {
        return None;
    }
    if median_f32(&mut upper_ds) >= median_f32(&mut lower_ds) {
        return None;
    }

    let (upper_beside_mi, max_static_upper) = static_upper
        .iter()
        .copied()
        .max_by(|a, b| a.1.total_cmp(&b.1).then_with(|| a.0.cmp(&b.0)))?;
    let upper_beside_id = orig_model.art_meshes.get(upper_beside_mi)?.id.clone();
    let upper_order = if min_body_order > max_static_upper + 2.0 {
        max_static_upper + 2.0
    } else if min_body_order > max_static_upper {
        0.5 * (max_static_upper + min_body_order)
    } else {
        max_static_upper
    }
    .clamp(0.0, 1000.0);

    let descends_from = |di_opt: Option<usize>, anc: usize| -> bool {
        di_opt.is_some_and(|di| deformer_ancestors_root_to_self(orig_model, di).contains(&anc))
    };
    let upper_matches_bone = static_upper.iter().all(|&(mi, _)| {
        orig_model.art_meshes.get(mi).is_some_and(|m| {
            let pd = m.parent_deformer.map(|d| d as usize);
            descends_from(pd, shoulder_di) && !descends_from(pd, elbow_di)
        })
    });
    let lower_matches_bone = dynamic_forearm.iter().any(|&mi| {
        orig_model
            .art_meshes
            .get(mi)
            .is_some_and(|m| descends_from(m.parent_deformer.map(|d| d as usize), elbow_di))
    });
    if !upper_matches_bone || !lower_matches_bone {
        return None;
    }

    let mut cap_mask_meshes: Vec<u32> = Vec::new();
    let mut min_dynamic_d = f32::INFINITY;
    for &mi in &dynamic_forearm {
        let Some(m) = orig_model.art_meshes.get(mi) else {
            continue;
        };
        if !descends_from(m.parent_deformer.map(|d| d as usize), elbow_di) {
            continue;
        }
        let Some(g) = rest_puppet.mesh_geometry(mi) else {
            continue;
        };
        let mut mesh_min_d = f32::INFINITY;
        for c in g.positions.chunks_exact(2) {
            if let (Some(&x), Some(&y)) = (c.first(), c.get(1))
                && x.is_finite()
                && y.is_finite()
            {
                let d = (x - elbow.0) * distal_normal.0 + (y - elbow.1) * distal_normal.1;
                mesh_min_d = mesh_min_d.min(d);
            }
        }
        if mesh_min_d.is_finite() && mesh_min_d < 0.0 {
            cap_mask_meshes.push(mi as u32);
            min_dynamic_d = min_dynamic_d.min(mesh_min_d);
        }
    }
    if cap_mask_meshes.is_empty() {
        return None;
    }

    // Cover the proximal skin elbow cap (e.g. ArtMesh172 extending ~60 units above elbow)
    // and the LBS blend ramp (~62 units below elbow) strictly inside cap_mask_meshes.
    let lower_shift = if min_dynamic_d.is_finite() && min_dynamic_d < 0.0 {
        (min_dynamic_d - 4.0).clamp(-seg_len * 0.25, 0.0)
    } else {
        0.0
    };
    let upper_shift = (seg_len * 0.16).clamp(50.0, 100.0);
    let cap_lower_origin = (
        elbow.0 + distal_normal.0 * lower_shift,
        elbow.1 + distal_normal.1 * lower_shift,
    );
    let cap_upper_origin = (
        elbow.0 + distal_normal.0 * upper_shift,
        elbow.1 + distal_normal.1 * upper_shift,
    );

    let span_threshold = (seg_len * 0.08).clamp(15.0, 50.0);
    Some(ArmElbowDepthSplit {
        elbow_di,
        elbow_origin: elbow,
        cap_lower_origin,
        cap_upper_origin,
        distal_normal,
        seg_len,
        upper_order,
        upper_beside_id,
        cap_mask_meshes,
        span_threshold,
    })
}

fn sort_tris_along_axis(
    indices_flat: Vec<u16>,
    world_points: &[(f32, f32)],
    origin: (f32, f32),
    dir: (f32, f32),
) -> Vec<u16> {
    let mut tris: Vec<[u16; 3]> = indices_flat
        .chunks_exact(3)
        .filter_map(|t| {
            let (Some(&a), Some(&b), Some(&c)) = (t.first(), t.get(1), t.get(2)) else {
                return None;
            };
            Some([a, b, c])
        })
        .collect();
    tris.sort_by(|a, b| {
        let proj = |tri: &[u16; 3]| -> f32 {
            let mut sum = 0.0f32;
            for &vi in tri {
                if let Some(&(wx, wy)) = world_points.get(vi as usize) {
                    sum += (wx - origin.0) * dir.0 + (wy - origin.1) * dir.1;
                }
            }
            sum / 3.0
        };
        proj(a).total_cmp(&proj(b))
    });
    tris.into_iter().flatten().collect()
}

fn slice_mesh_by_plane(
    world_points: &[(f32, f32)],
    uvs: &[f32],
    indices: &[u16],
    positions: &[f32],
    keyform_count: usize,
    origin: (f32, f32),
    normal: (f32, f32),
) -> Option<(SlicedMeshHalf, SlicedMeshHalf)> {
    let dists: Vec<f32> = world_points
        .iter()
        .map(|&(x, y)| (x - origin.0) * normal.0 + (y - origin.1) * normal.1)
        .collect();
    slice_mesh_by_signed_dist(world_points, uvs, indices, positions, keyform_count, &dists)
}

fn slice_mesh_by_signed_dist(
    world_points: &[(f32, f32)],
    uvs: &[f32],
    indices: &[u16],
    positions: &[f32],
    keyform_count: usize,
    dists: &[f32],
) -> Option<(SlicedMeshHalf, SlicedMeshHalf)> {
    let orig_vcount = world_points.len();
    if orig_vcount == 0
        || keyform_count == 0
        || dists.len() < orig_vcount
        || uvs.len() < orig_vcount.saturating_mul(2)
        || positions.len() < keyform_count.saturating_mul(orig_vcount).saturating_mul(2)
    {
        return None;
    }

    let mut pool_wp: Vec<(f32, f32)> = world_points.to_vec();
    let mut pool_uv: Vec<(f32, f32)> = (0..orig_vcount)
        .map(|vi| {
            let u = uvs.get(vi * 2).copied().unwrap_or(0.0);
            let v = uvs.get(vi * 2 + 1).copied().unwrap_or(0.0);
            (u, v)
        })
        .collect();
    // Vertex-major scratch pool for newly created seam vertices: extra_pos[new_idx - orig_vcount][kf]
    let mut extra_pos: Vec<Vec<(f32, f32)>> = Vec::new();
    let mut edge_cache: HashMap<(usize, usize), usize> = HashMap::new();

    let read_orig_pos = |kf: usize, vi: usize| -> (f32, f32) {
        let base = (kf * orig_vcount + vi) * 2;
        let x = positions.get(base).copied().unwrap_or(0.0);
        let y = positions.get(base + 1).copied().unwrap_or(0.0);
        (x, y)
    };

    let mut get_or_split = |a: usize, b: usize| -> Option<usize> {
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        if let Some(&cached) = edge_cache.get(&(lo, hi)) {
            return Some(cached);
        }
        let d_lo = dists.get(lo).copied()?;
        let d_hi = dists.get(hi).copied()?;
        let denom = d_hi - d_lo;
        let t = if denom.abs() > 1e-6 {
            (-d_lo / denom).clamp(0.0, 1.0)
        } else {
            0.5
        };
        let wp_lo = pool_wp.get(lo).copied()?;
        let wp_hi = pool_wp.get(hi).copied()?;
        let uv_lo = pool_uv.get(lo).copied()?;
        let uv_hi = pool_uv.get(hi).copied()?;
        let idx = pool_wp.len();
        pool_wp.push((wp_lo.0 + (wp_hi.0 - wp_lo.0) * t, wp_lo.1 + (wp_hi.1 - wp_lo.1) * t));
        pool_uv.push((uv_lo.0 + (uv_hi.0 - uv_lo.0) * t, uv_lo.1 + (uv_hi.1 - uv_lo.1) * t));
        let mut kf_pos = Vec::with_capacity(keyform_count);
        for kf in 0..keyform_count {
            let p_lo = read_orig_pos(kf, lo);
            let p_hi = read_orig_pos(kf, hi);
            kf_pos.push((p_lo.0 + (p_hi.0 - p_lo.0) * t, p_lo.1 + (p_hi.1 - p_lo.1) * t));
        }
        extra_pos.push(kf_pos);
        edge_cache.insert((lo, hi), idx);
        Some(idx)
    };

    let mut upper_tris: Vec<[usize; 3]> = Vec::new();
    let mut lower_tris: Vec<[usize; 3]> = Vec::new();
    let push_tri = |dst: &mut Vec<[usize; 3]>, a: usize, b: usize, c: usize| {
        if a != b && b != c && a != c {
            dst.push([a, b, c]);
        }
    };

    for tri in indices.chunks_exact(3) {
        let (Some(&i0), Some(&i1), Some(&i2)) = (tri.first(), tri.get(1), tri.get(2)) else {
            continue;
        };
        let (a, b, c) = (i0 as usize, i1 as usize, i2 as usize);
        let (Some(&da), Some(&db), Some(&dc)) = (dists.get(a), dists.get(b), dists.get(c)) else {
            continue;
        };
        let la = da >= 0.0;
        let lb = db >= 0.0;
        let lc = dc >= 0.0;
        let lower_count = usize::from(la) + usize::from(lb) + usize::from(lc);
        match lower_count {
            0 => push_tri(&mut upper_tris, a, b, c),
            3 => push_tri(&mut lower_tris, a, b, c),
            _ => {
                let lone_is_lower = lower_count == 1;
                let (v0, v1, v2) = if la == lone_is_lower {
                    (a, b, c)
                } else if lb == lone_is_lower {
                    (b, c, a)
                } else {
                    (c, a, b)
                };
                let m01 = get_or_split(v0, v1)?;
                let m02 = get_or_split(v0, v2)?;
                if lone_is_lower {
                    push_tri(&mut lower_tris, v0, m01, m02);
                    push_tri(&mut upper_tris, m01, v1, v2);
                    push_tri(&mut upper_tris, m01, v2, m02);
                } else {
                    push_tri(&mut upper_tris, v0, m01, m02);
                    push_tri(&mut lower_tris, m01, v1, v2);
                    push_tri(&mut lower_tris, m01, v2, m02);
                }
            }
        }
    }

    if upper_tris.is_empty() || lower_tris.is_empty() {
        return None;
    }

    let compact = |tris: &[[usize; 3]]| -> Option<SlicedMeshHalf> {
        let mut remap: HashMap<usize, u16> = HashMap::new();
        let mut used: Vec<usize> = Vec::new();
        let mut out_indices: Vec<u16> = Vec::with_capacity(tris.len().saturating_mul(3));
        for tri in tris {
            for &vi in tri {
                let mapped = if let Some(&existing) = remap.get(&vi) {
                    existing
                } else {
                    let next = u16::try_from(used.len()).ok()?;
                    if next == u16::MAX {
                        return None;
                    }
                    remap.insert(vi, next);
                    used.push(vi);
                    next
                };
                out_indices.push(mapped);
            }
        }
        let new_vcount = used.len();
        let mut out_wp = Vec::with_capacity(new_vcount);
        let mut out_uvs = Vec::with_capacity(new_vcount.saturating_mul(2));
        for &old_v in &used {
            out_wp.push(pool_wp.get(old_v).copied()?);
            let uv = pool_uv.get(old_v).copied()?;
            out_uvs.push(uv.0);
            out_uvs.push(uv.1);
        }
        let mut out_positions =
            Vec::with_capacity(keyform_count.saturating_mul(new_vcount).saturating_mul(2));
        for kf in 0..keyform_count {
            for &old_v in &used {
                let p = if old_v < orig_vcount {
                    read_orig_pos(kf, old_v)
                } else {
                    extra_pos
                        .get(old_v - orig_vcount)
                        .and_then(|kfs| kfs.get(kf))
                        .copied()?
                };
                out_positions.push(p.0);
                out_positions.push(p.1);
            }
        }
        Some(SlicedMeshHalf {
            uvs: out_uvs,
            indices: out_indices,
            positions: out_positions,
            world_points: out_wp,
        })
    };

    Some((compact(&upper_tris)?, compact(&lower_tris)?))
}

fn clip_keep_side(
    world_points: &[(f32, f32)],
    uvs: &[f32],
    indices: &[u16],
    positions: &[f32],
    origin: (f32, f32),
    normal: (f32, f32),
    keep_upper: bool,
) -> Option<SlicedMeshHalf> {
    let mut has_upper = false;
    let mut has_lower = false;
    for &(x, y) in world_points {
        let d = (x - origin.0) * normal.0 + (y - origin.1) * normal.1;
        if d >= 0.0 {
            has_lower = true;
        } else {
            has_upper = true;
        }
    }
    if keep_upper && !has_lower {
        return Some(SlicedMeshHalf {
            uvs: uvs.to_vec(),
            indices: indices.to_vec(),
            positions: positions.to_vec(),
            world_points: world_points.to_vec(),
        });
    }
    if !keep_upper && !has_upper {
        return Some(SlicedMeshHalf {
            uvs: uvs.to_vec(),
            indices: indices.to_vec(),
            positions: positions.to_vec(),
            world_points: world_points.to_vec(),
        });
    }
    let (upper, lower) = slice_mesh_by_plane(world_points, uvs, indices, positions, 1, origin, normal)?;
    Some(if keep_upper { upper } else { lower })
}

pub fn build_modified_model(
    base_moc3: &[u8],
    base_texture_count: usize,
    project: &CostumeProject,
    item_rgba: &HashMap<String, (u32, u32, Vec<u8>)>,
) -> Result<ModifiedBundle, CoreError> {
    let mut model = from_moc3(base_moc3)?;
    let has_head_shape = project.head_shape.is_some();
    let has_brow_swap = project.custom_items.iter().any(|it| {
        it.visible && matches!(it.attach_target, AttachTarget::BrowL | AttachTarget::BrowR)
    });
    let head_caps = (has_head_shape || has_brow_swap)
        .then(|| crate::head_shape::detect_head_shape_capabilities(&model));
    if let (Some(adj), Some(caps)) = (project.head_shape.as_ref(), head_caps.as_ref()) {
        crate::head_shape::apply_ear_deformation_with_caps(&mut model, adj, caps);
        crate::head_shape::apply_brow_vertex_offsets_with_caps(&mut model, adj, caps);
    }
    let active_items: Vec<&CostumeItem> =
        project.custom_items.iter().filter(|it| it.visible).collect();
    let orig_model = (!active_items.is_empty()).then(|| model.clone());
    hide_parts_and_meshes(&mut model, &project.hidden_part_ids, &project.hidden_mesh_ids);

    let inferred_base_tex = model
        .art_meshes
        .iter()
        .map(|m| m.texture as usize + 1)
        .max()
        .unwrap_or(1)
        .max(base_texture_count);

    if active_items.is_empty() {
        let warnings = ayatsuri_import::export_warnings(&model, ExportVersion::V4_02);
        return Ok(ModifiedBundle {
            model,
            base_texture_count: inferred_base_tex,
            atlas_pages_png: Vec::new(),
            custom_physics_groups: Vec::new(),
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
    let rest_puppet = orig_model
        .as_ref()
        .map(create_rest_puppet)
        .unwrap_or_else(|| create_rest_puppet(&model));

    let mut custom_rest_orders: HashMap<usize, i32> = HashMap::new();
    let mut no_fade_def_cache: HashMap<usize, usize> = HashMap::new();
    let mut custom_physics_groups: Vec<PhysicsGroup> = Vec::new();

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
        let mut world_points = Vec::with_capacity(points.len());
        let mut uvs = Vec::with_capacity(points.len() * 2);

        let rad = item.transform.rotation_deg.to_radians();
        let (sin_r, cos_r) = rad.sin_cos();
        let half_w = *w as f32 * 0.5;
        let half_h = *h as f32 * 0.5;
        let piv_x = item.transform.pivot_x.clamp(0.0, 1.0);
        let piv_y = item.transform.pivot_y.clamp(0.0, 1.0);
        let shift_x = (0.5 - piv_x) * (*w as f32) * item.transform.scale_x / ppu;
        let shift_y = (0.5 - piv_y) * (*h as f32) * item.transform.scale_y / ppu;

        for (px, py) in points {
            let mut lx = (px - half_w) * item.transform.scale_x / ppu;
            if item.mirror_x {
                lx = -lx;
            }
            lx += shift_x;
            let ly = (py - half_h) * item.transform.scale_y / ppu + shift_y;
            let mx = item.transform.center_x + lx * cos_r - ly * sin_r;
            let my = item.transform.center_y + lx * sin_r + ly * cos_r;
            positions.push(mx);
            positions.push(my);
            world_points.push((mx, my));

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

        let resolved_order = resolve_draw_order_and_beside(
            &model,
            &rest_puppet,
            item,
            510.0 + order_idx as f32,
        );
        let draw_order = resolved_order.draw_order;
        let beside = resolved_order.beside;

        let is_auto_arm = matches!(item.attach_target, AttachTarget::ArmL | AttachTarget::ArmR)
            && item
                .target_deformer_id
                .as_deref()
                .is_none_or(|s| s.trim().is_empty());

        let is_auto_leg = matches!(
            item.attach_target,
            AttachTarget::Leg | AttachTarget::LegL | AttachTarget::LegR
        ) && item
            .target_deformer_id
            .as_deref()
            .is_none_or(|s| s.trim().is_empty());

        let is_auto_body_with_arms = matches!(item.attach_target, AttachTarget::BodyWithArms)
            && item
                .target_deformer_id
                .as_deref()
                .is_none_or(|s| s.trim().is_empty());

        let is_auto_head_with_body = matches!(item.attach_target, AttachTarget::HeadWithBody)
            && item
                .target_deformer_id
                .as_deref()
                .is_none_or(|s| s.trim().is_empty());

        let is_auto_brow = matches!(item.attach_target, AttachTarget::BrowL | AttachTarget::BrowR)
            && item
                .target_deformer_id
                .as_deref()
                .is_none_or(|s| s.trim().is_empty());

        let mut effective_draw_order = draw_order;
        let mut effective_beside = beside;
        let mut effective_insert_before = resolved_order.insert_before_beside;
        let mut skip_dynamic_draw_order = false;
        let mut pending_upper_mesh: Option<(ArtMesh, f32, String)> = None;
        let mut pending_cap_mesh: Option<(ArtMesh, f32)> = None;

        let baked_arm = if let Some(orig) = orig_model.as_ref() {
            if is_auto_arm {
                try_bake_arm_binding(
                    orig,
                    &item.attach_target,
                    &world_points,
                    item.opacity,
                    draw_order,
                )
            } else if is_auto_leg {
                try_bake_leg_binding(
                    orig,
                    &item.attach_target,
                    &world_points,
                    item.opacity,
                    draw_order,
                )
            } else if is_auto_body_with_arms {
                try_bake_body_with_arms_binding(
                    orig,
                    &world_points,
                    item.opacity,
                    draw_order,
                )
            } else if is_auto_head_with_body {
                try_bake_head_with_body_binding(
                    orig,
                    &world_points,
                    item.opacity,
                    draw_order,
                )
            } else if is_auto_brow {
                let caps_ref = head_caps.as_ref();
                caps_ref.and_then(|caps| {
                    try_bake_brow_swap_binding(
                        orig,
                        caps,
                        item.attach_target == AttachTarget::BrowL,
                        &world_points,
                        item.opacity,
                        draw_order,
                    )
                })
            } else {
                None
            }
        } else {
            None
        };

        let (art_mesh, post_parent_deformer) = if let Some(mut baked) = baked_arm {
            let valid_parent = baked
                .parent_deformer
                .filter(|&d| d < model.deformers.len())
                .map(|d| d as u32);
            let kf_count = baked.binding.keyform_count().max(1);
            let elbow_split = if is_auto_arm {
                orig_model
                    .as_ref()
                    .and_then(|orig| resolve_arm_elbow_depth_split(orig, &rest_puppet, item))
            } else {
                None
            };

            let mut final_wp = world_points;
            let mut final_uvs = uvs;
            let mut final_indices = indices_flat;
            let mut final_positions = baked.positions;

            if let Some(split) = elbow_split {
                let mut min_d = f32::INFINITY;
                let mut max_d = f32::NEG_INFINITY;
                for &(wx, wy) in &final_wp {
                    let d = (wx - split.elbow_origin.0) * split.distal_normal.0
                        + (wy - split.elbow_origin.1) * split.distal_normal.1;
                    if d.is_finite() {
                        min_d = min_d.min(d);
                        max_d = max_d.max(d);
                    }
                }
                if min_d.is_finite() && max_d.is_finite() {
                    if min_d < -split.span_threshold && max_d <= split.span_threshold {
                        // Entirely on upper arm/shoulder: keep static behind body, in front of upper-arm skin.
                        effective_draw_order = split.upper_order;
                        effective_beside = Some(split.upper_beside_id);
                        effective_insert_before = false;
                        baked.draw_orders = vec![split.upper_order; kf_count];
                        skip_dynamic_draw_order = true;
                    } else if min_d < -split.span_threshold && max_d > split.span_threshold {
                        // Round the elbow boundary distally as |perp| moves away from the elbow bone
                        // centerline (matching ArtMesh138/ArtMesh172 rounded elbow caps) so outer
                        // puffy corners do not poke out as flat triangles over a cape/shawl.
                        let arch_radius = (split.seg_len * 0.13).clamp(42.0, 80.0);
                        let max_drop = (split.seg_len * 0.34).clamp(80.0, 190.0);
                        let seam_dists: Vec<f32> = final_wp
                            .iter()
                            .map(|&(x, y)| {
                                let dx = x - split.elbow_origin.0;
                                let dy = y - split.elbow_origin.1;
                                let along =
                                    dx * split.distal_normal.0 + dy * split.distal_normal.1;
                                let perp =
                                    dx * (-split.distal_normal.1) + dy * split.distal_normal.0;
                                let curve_shift =
                                    ((perp * perp) / (2.0 * arch_radius)).min(max_drop);
                                along - curve_shift
                            })
                            .collect();
                        if let Some((upper_half, lower_half)) = slice_mesh_by_signed_dist(
                            &final_wp,
                            &final_uvs,
                            &final_indices,
                            &final_positions,
                            kf_count,
                            &seam_dists,
                        ) {
                        // Build the ArtMesh172-masked elbow cap from the original rest mesh so it
                        // rotates strictly with elbow_di without creating any unmasked flap outside skin.
                        if let Some(cap_band) = clip_keep_side(
                            &final_wp,
                            &final_uvs,
                            &final_indices,
                            &positions,
                            split.cap_lower_origin,
                            split.distal_normal,
                            false,
                        )
                        .and_then(|after_low| {
                            clip_keep_side(
                                &after_low.world_points,
                                &after_low.uvs,
                                &after_low.indices,
                                &after_low.positions,
                                split.cap_upper_origin,
                                split.distal_normal,
                                true,
                            )
                        }) {
                            let mut cap_positions =
                                Vec::with_capacity(cap_band.world_points.len() * 2);
                            for &wp in &cap_band.world_points {
                                let lp = to_local_deformer(&rest_puppet, Some(split.elbow_di), wp);
                                cap_positions.push(lp.0);
                                cap_positions.push(lp.1);
                            }
                            let cap_order = (effective_draw_order - 1.0).max(0.0);
                            let cap_mesh = ArtMesh {
                                id: sanitize_mesh_id(&model, &format!("{}_cap", item.id)),
                                parent_part: Some(custom_part_idx),
                                parent_deformer: (split.elbow_di < model.deformers.len())
                                    .then_some(split.elbow_di as u32),
                                visible: true,
                                enabled: true,
                                texture: (inferred_base_tex + placement.page_index) as u32,
                                flags: legacy_flag | flags::DOUBLE_SIDED,
                                blend,
                                vertex_count: cap_band.world_points.len() as u32,
                                uvs: cap_band.uvs,
                                indices: cap_band.indices,
                                masks: split.cap_mask_meshes,
                                clip_group: None,
                                clip_inherit: false,
                                binding: Binding::default(),
                                opacities: vec![item.opacity.clamp(0.0, 1.0)],
                                draw_orders: vec![cap_order],
                                positions: cap_positions,
                                blend_shapes: Vec::new(),
                                multiply: Vec::new(),
                                screen: Vec::new(),
                                skin: None,
                            };
                            pending_cap_mesh = Some((cap_mesh, cap_order));
                        }

                        let upper_indices = if let Some((origin, dir)) = baked.sort_axis {
                            sort_tris_along_axis(
                                upper_half.indices,
                                &upper_half.world_points,
                                origin,
                                dir,
                            )
                        } else {
                            upper_half.indices
                        };
                        let upper_mesh = ArtMesh {
                            id: sanitize_mesh_id(&model, &format!("{}_upper", item.id)),
                            parent_part: Some(custom_part_idx),
                            parent_deformer: valid_parent,
                            visible: true,
                            enabled: true,
                            texture: (inferred_base_tex + placement.page_index) as u32,
                            flags: legacy_flag | flags::DOUBLE_SIDED,
                            blend,
                            vertex_count: upper_half.world_points.len() as u32,
                            uvs: upper_half.uvs,
                            indices: upper_indices,
                            masks: Vec::new(),
                            clip_group: None,
                            clip_inherit: false,
                            binding: baked.binding.clone(),
                            opacities: baked.opacities.clone(),
                            draw_orders: vec![split.upper_order; kf_count],
                            positions: upper_half.positions,
                            blend_shapes: Vec::new(),
                            multiply: Vec::new(),
                            screen: Vec::new(),
                            skin: None,
                        };
                        pending_upper_mesh =
                            Some((upper_mesh, split.upper_order, split.upper_beside_id));
                        final_wp = lower_half.world_points;
                        final_uvs = lower_half.uvs;
                        final_indices = lower_half.indices;
                            final_positions = lower_half.positions;
                        }
                    }
                }
            }

            let sorted_indices = if let Some((origin, dir)) = baked.sort_axis {
                sort_tris_along_axis(final_indices, &final_wp, origin, dir)
            } else {
                final_indices
            };
            (
                ArtMesh {
                    id: sanitize_mesh_id(&model, &item.id),
                    parent_part: Some(custom_part_idx),
                    parent_deformer: valid_parent,
                    visible: true,
                    enabled: true,
                    texture: (inferred_base_tex + placement.page_index) as u32,
                    flags: legacy_flag | flags::DOUBLE_SIDED,
                    blend,
                    vertex_count: final_wp.len() as u32,
                    uvs: final_uvs,
                    indices: sorted_indices,
                    masks: Vec::new(),
                    clip_group: None,
                    clip_inherit: false,
                    binding: baked.binding,
                    opacities: baked.opacities,
                    draw_orders: baked.draw_orders,
                    positions: final_positions,
                    blend_shapes: Vec::new(),
                    multiply: Vec::new(),
                    screen: Vec::new(),
                    skin: None,
                },
                None,
            )
        } else {
            let target_deformer = resolve_anchor_with_custom(
                &model,
                &item.attach_target,
                item.target_deformer_id.as_deref(),
            );
            (
                ArtMesh {
                    id: sanitize_mesh_id(&model, &item.id),
                    parent_part: Some(custom_part_idx),
                    parent_deformer: None,
                    visible: true,
                    enabled: true,
                    texture: (inferred_base_tex + placement.page_index) as u32,
                    flags: legacy_flag | flags::DOUBLE_SIDED,
                    blend,
                    vertex_count: world_points.len() as u32,
                    uvs,
                    indices: indices_flat,
                    masks: Vec::new(),
                    clip_group: None,
                    clip_inherit: false,
                    binding: Binding::default(),
                    opacities: vec![item.opacity.clamp(0.0, 1.0)],
                    draw_orders: vec![effective_draw_order],
                    positions,
                    blend_shapes: Vec::new(),
                    multiply: Vec::new(),
                    screen: Vec::new(),
                    skin: None,
                },
                target_deformer,
            )
        };

        let upper_mesh_idx = pending_upper_mesh.map(|(upper_mesh, upper_order, upper_beside)| {
            let idx = edit::insert_art_mesh(&mut model, upper_mesh, None, Some(upper_beside.as_str()));
            move_mesh_after_custom_siblings_in_draw_groups(
                &mut model,
                idx,
                upper_beside.as_str(),
                custom_part_idx,
                upper_order.round() as i32,
                &custom_rest_orders,
            );
            (idx, upper_order)
        });

        let cap_mesh_idx = pending_cap_mesh.map(|(cap_mesh, cap_order)| {
            let idx = edit::insert_art_mesh(&mut model, cap_mesh, None, effective_beside.as_deref());
            if let Some(beside_id) = effective_beside.as_deref() {
                move_mesh_after_custom_siblings_in_draw_groups(
                    &mut model,
                    idx,
                    beside_id,
                    custom_part_idx,
                    cap_order.round() as i32,
                    &custom_rest_orders,
                );
            } else {
                ensure_mesh_in_root_draw_group(&mut model, idx);
            }
            (idx, cap_order)
        });

        let new_mesh_idx =
            edit::insert_art_mesh(&mut model, art_mesh, None, effective_beside.as_deref());
        let mut effective_rest_order = effective_draw_order;
        if effective_insert_before
            && let Some(beside_id) = effective_beside.as_deref()
        {
            move_mesh_before_beside_in_draw_groups(&mut model, new_mesh_idx, beside_id);
        } else if let Some(beside_id) = effective_beside.as_deref() {
            move_mesh_after_custom_siblings_in_draw_groups(
                &mut model,
                new_mesh_idx,
                beside_id,
                custom_part_idx,
                effective_draw_order.round() as i32,
                &custom_rest_orders,
            );
        } else {
            ensure_mesh_in_root_draw_group(&mut model, new_mesh_idx);
        }
        if let Some(def_idx) = post_parent_deformer {
            edit::set_parent(&mut model, Child::Mesh(new_mesh_idx), Some(def_idx));
        }

        if let Some(orig) = orig_model.as_ref() {
            if let Some(arm_side) = non_arm_arm_part_side(orig, item)
                && let Some(arm_part_id) = item.draw_order_anchor.part_id.as_deref()
                && let Some(hoisted_order) = hoist_mesh_around_arm_part_if_grouped(
                    &mut model,
                    &rest_puppet,
                    new_mesh_idx,
                    arm_part_id,
                    arm_side == DrawAnchorSide::After,
                )
            {
                effective_rest_order = hoisted_order;
            }
            if !skip_dynamic_draw_order {
                let ref_meshes = collect_dynamic_order_ref_meshes(orig, item, post_parent_deformer);
                let prefer_behind_ref = item.draw_order_anchor.side == DrawAnchorSide::Before
                    && item.draw_order_anchor.part_id.as_deref().is_some_and(|pid| {
                        let norm = normalize_id(pid);
                        matches_arm_side_part(&norm, false) || matches_arm_side_part(&norm, true)
                    });
                if let Some((order_param, order_keys, order_vals)) = detect_dynamic_draw_order(
                    orig,
                    &rest_puppet,
                    &ref_meshes,
                    effective_rest_order,
                    prefer_behind_ref,
                    resolved_order.anchored_to_mesh,
                ) {
                    let min_gap = order_keys
                        .windows(2)
                        .filter_map(|w| match (w.first(), w.get(1)) {
                            (Some(&a), Some(&b)) if b > a + 1e-6 => Some(b - a),
                            _ => None,
                        })
                        .fold(f32::INFINITY, f32::min);
                    if let Some((cap_idx, _)) = cap_mesh_idx
                        && let Some(cap_mut) = model.art_meshes.get_mut(cap_idx)
                    {
                        let cap_vals: Vec<f32> =
                            order_vals.iter().map(|&v| (v - 1.0).max(0.0)).collect();
                        apply_dynamic_draw_order_axis(
                            cap_mut,
                            order_param,
                            order_keys.clone(),
                            cap_vals,
                        );
                    }
                    if let Some(mesh_mut) = model.art_meshes.get_mut(new_mesh_idx) {
                        apply_dynamic_draw_order_axis(mesh_mut, order_param, order_keys, order_vals);
                    }
                    if min_gap.is_finite()
                        && min_gap > 1e-5
                        && let Some(param_mut) = model.parameters.get_mut(order_param)
                    {
                        let mut needed = param_mut.decimals.clamp(0, 4);
                        while needed < 4 && 0.1f32.powi(needed) > min_gap * 0.5 {
                            needed += 1;
                        }
                        if needed > param_mut.decimals {
                            param_mut.decimals = needed;
                        }
                    }
                }
            }
            for extra_idx in upper_mesh_idx
                .map(|(idx, _)| idx)
                .into_iter()
                .chain(cap_mesh_idx.map(|(idx, _)| idx))
                .chain(std::iter::once(new_mesh_idx))
            {
                apply_follow_visibility(
                    orig,
                    &mut model,
                    extra_idx,
                    item,
                    &project.hidden_part_ids,
                );
                apply_hide_on_motion(orig, &mut model, extra_idx, item);
            }
        }

        for mesh_idx in upper_mesh_idx
            .map(|(idx, _)| idx)
            .into_iter()
            .chain(cap_mesh_idx.map(|(idx, _)| idx))
            .chain(std::iter::once(new_mesh_idx))
        {
            if let Some(orig_pd) = model
                .art_meshes
                .get(mesh_idx)
                .and_then(|m| m.parent_deformer)
            {
                let safe_pd = ensure_no_fade_deformer_chain(
                    &mut model,
                    orig_pd as usize,
                    custom_part_idx,
                    &mut no_fade_def_cache,
                );
                if safe_pd != orig_pd as usize
                    && let Some(mesh_mut) = model.art_meshes.get_mut(mesh_idx)
                {
                    mesh_mut.parent_deformer = Some(safe_pd as u32);
                }
            }
        }

        if let Some(group) = apply_physics_sway(&mut model, &rest_puppet, new_mesh_idx, item) {
            custom_physics_groups.push(group);
        }

        if let Some((upper_idx, upper_order)) = upper_mesh_idx {
            custom_rest_orders.insert(upper_idx, upper_order.round() as i32);
        }
        if let Some((cap_idx, cap_order)) = cap_mesh_idx {
            custom_rest_orders.insert(cap_idx, cap_order.round() as i32);
        }
        custom_rest_orders.insert(new_mesh_idx, effective_rest_order.round() as i32);

        for mesh_idx in upper_mesh_idx
            .map(|(idx, _)| idx)
            .into_iter()
            .chain(cap_mesh_idx.map(|(idx, _)| idx))
            .chain(std::iter::once(new_mesh_idx))
        {
            if let Some(m) = model.art_meshes.get(mesh_idx) {
                for &ord in &m.draw_orders {
                    let rounded = ord.round() as i32;
                    for g in &mut model.draw_groups {
                        g.min_order = g.min_order.min(rounded);
                        g.max_order = g.max_order.max(rounded);
                    }
                }
            }
        }
    }

    let warnings = ayatsuri_import::export_warnings(&model, ExportVersion::V4_02);
    Ok(ModifiedBundle {
        model,
        base_texture_count: inferred_base_tex,
        atlas_pages_png: packed.pages_png,
        custom_physics_groups,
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

    // 2. Copy base physics3.json verbatim or merge custom item sway pendulums
    let physics_rel = model3_json
        .get("FileReferences")
        .and_then(|fr| fr.get("Physics"))
        .and_then(|v| v.as_str())
        .map(ToString::to_string);
    let base_phys_bytes: Option<Vec<u8>> = physics_rel
        .as_deref()
        .and_then(|rel| resolve_safe_rel_path(base_dir, rel).ok())
        .and_then(|p| fs::read(p).ok());

    let exported_phys_bytes: Option<Vec<u8>> = if !modified.custom_physics_groups.is_empty() {
        let base_rig = base_phys_bytes
            .as_deref()
            .and_then(|b| from_physics3(b).ok());
        merge_physics_rig(base_rig.as_ref(), &modified.custom_physics_groups)
            .map(|merged| to_physics3(&merged))
    } else {
        base_phys_bytes
    };

    if let Some(phys_bytes) = exported_phys_bytes {
        zip.start_file("Character.physics3.json", opts)?;
        zip.write_all(&phys_bytes)?;
        if let Some(fr) = model3_json.get_mut("FileReferences").and_then(|v| v.as_object_mut()) {
            fr.insert(
                "Physics".to_string(),
                serde_json::Value::String("Character.physics3.json".to_string()),
            );
        }
    }

    // 3. Copy original textures verbatim (or write recolored PNGs for targeted slots) + write new atlas pages
    let mut base_tex_bytes_list: Vec<Vec<u8>> = Vec::with_capacity(base_tex_rels.len());
    for tex_rel in &base_tex_rels {
        let src_tex = resolve_safe_rel_path(base_dir, tex_rel)?;
        base_tex_bytes_list.push(fs::read(&src_tex)?);
    }

    let recolored_pngs: HashMap<usize, Vec<u8>> =
        if project.recolor_rules.iter().any(|r| r.enabled) && !base_tex_bytes_list.is_empty() {
            let base_model = from_moc3(&base_moc_bytes)?;
            let mut decoded_map: HashMap<usize, (u32, u32, Vec<u8>)> = HashMap::new();
            for (idx, bytes) in base_tex_bytes_list.iter().enumerate() {
                let img = image::load_from_memory(bytes)?.to_rgba8();
                let (w, h) = img.dimensions();
                decoded_map.insert(idx, (w, h, img.into_raw()));
            }
            let recolored_rgba =
                crate::recolor::recolor_textures_rgba(&base_model, project, &decoded_map);
            crate::recolor::encode_recolored_pngs(&recolored_rgba)?
        } else {
            HashMap::new()
        };

    let mut out_textures: Vec<String> = Vec::new();
    for (idx, tex_rel) in base_tex_rels.iter().enumerate() {
        let Some(orig_bytes) = base_tex_bytes_list.get(idx) else {
            continue;
        };
        let tex_bytes = recolored_pngs
            .get(&idx)
            .map(Vec::as_slice)
            .unwrap_or(orig_bytes.as_slice());
        let file_name = Path::new(tex_rel)
            .file_name()
            .and_then(|n| n.to_str())
            .map(ToString::to_string)
            .unwrap_or_else(|| format!("texture_{idx:02}.png"));
        let zip_rel = format!("textures/{file_name}");
        zip.start_file(&zip_rel, stored_opts)?;
        zip.write_all(tex_bytes)?;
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
