use std::collections::{HashMap, HashSet};

use ayatsuri_format::model::{DeformerKind, Model};
use serde::Serialize;

use crate::project::AttachTarget;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CanvasSummary {
    pub width: f32,
    pub height: f32,
    pub origin_x: f32,
    pub origin_y: f32,
    pub pixels_per_unit: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PartInfo {
    pub index: usize,
    pub id: String,
    pub parent_part: Option<u32>,
    pub visible: bool,
    pub mesh_count: usize,
    pub min_draw_order: f32,
    pub max_draw_order: f32,
    pub center_x: f32,
    pub center_y: f32,
    pub width: f32,
    pub height: f32,
    pub opacity_params: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeformerInfo {
    pub index: usize,
    pub id: String,
    pub kind: &'static str,
    pub parent_deformer: Option<u32>,
    pub bound_params: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParamInfo {
    pub index: usize,
    pub id: String,
    pub min: f32,
    pub max: f32,
    pub default: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtMeshInfo {
    pub index: usize,
    pub id: String,
    pub parent_part: Option<u32>,
    pub draw_order: f32,
    pub visible: bool,
    pub opacity_params: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelSummary {
    pub canvas: CanvasSummary,
    pub parts: Vec<PartInfo>,
    pub meshes: Vec<ArtMeshInfo>,
    pub deformers: Vec<DeformerInfo>,
    pub parameters: Vec<ParamInfo>,
    pub resolved_anchors: HashMap<String, Option<usize>>,
    #[serde(default)]
    pub recolor_suggestions: crate::recolor::RecolorSuggestions,
    #[serde(default)]
    pub head_shape_capabilities: crate::head_shape::HeadShapeCapabilities,
}

pub fn summarize_model(model: &Model) -> ModelSummary {
    let mut part_mesh_count = vec![0usize; model.parts.len()];
    let mut part_min_order = vec![f32::MAX; model.parts.len()];
    let mut part_max_order = vec![f32::MIN; model.parts.len()];
    let mut part_bounds: Vec<(f32, f32, f32, f32)> =
        vec![(f32::MAX, f32::MAX, f32::MIN, f32::MIN); model.parts.len()];

    let mut puppet = ayatsuri_core::Puppet::new(model.clone());
    puppet.update();

    let slice_varies = |vals: &[f32], eps: f32| -> bool {
        let mut iter = vals.iter().copied().filter(|v| v.is_finite());
        let Some(first) = iter.next() else {
            return false;
        };
        let (mut mn, mut mx) = (first, first);
        for v in iter {
            mn = mn.min(v);
            mx = mx.max(v);
        }
        mx - mn > eps
    };

    fn deformer_opacities(def: &ayatsuri_format::model::Deformer) -> &[f32] {
        match &def.kind {
            DeformerKind::Warp(w) => &w.opacities,
            DeformerKind::Rotation(r) => &r.opacities,
            DeformerKind::Bone(b) => &b.rotation.opacities,
        }
    }

    let mut part_direct_op_params: Vec<Vec<String>> = Vec::with_capacity(model.parts.len());
    for p in &model.parts {
        let mut params = Vec::new();
        if let Some(off) = &p.offscreen
            && slice_varies(&off.opacities, 0.05)
        {
            for ax in &p.binding.axes {
                if let Some(param) = model.parameters.get(ax.parameter as usize)
                    && !params.contains(&param.id)
                {
                    params.push(param.id.clone());
                }
            }
        }
        part_direct_op_params.push(params);
    }

    let mut part_effective_op_params: Vec<Vec<String>> = Vec::with_capacity(model.parts.len());
    for idx in 0..model.parts.len() {
        let mut combined = Vec::new();
        let mut cur = Some(idx);
        let mut hops = 0usize;
        while let Some(pi) = cur
            && hops < model.parts.len()
        {
            if let Some(list) = part_direct_op_params.get(pi) {
                for pid in list {
                    if !combined.contains(pid) {
                        combined.push(pid.clone());
                    }
                }
            }
            cur = model
                .parts
                .get(pi)
                .and_then(|p| p.parent_part.map(|v| v as usize));
            hops += 1;
        }
        part_effective_op_params.push(combined);
    }

    let mut part_child_op_params: Vec<Vec<String>> = vec![Vec::new(); model.parts.len()];
    let mut meshes = Vec::with_capacity(model.art_meshes.len());
    for (mi, m) in model.art_meshes.iter().enumerate() {
        let order = puppet.mesh_draw_order_value(mi);
        let mut mesh_op_params = Vec::new();
        if slice_varies(&m.opacities, 0.05) {
            for ax in &m.binding.axes {
                if let Some(param) = model.parameters.get(ax.parameter as usize)
                    && !mesh_op_params.contains(&param.id)
                {
                    mesh_op_params.push(param.id.clone());
                }
            }
        }
        let mut def_cur = m.parent_deformer.map(|v| v as usize);
        let mut def_hops = 0usize;
        while let Some(di) = def_cur
            && def_hops < model.deformers.len()
        {
            if let Some(def) = model.deformers.get(di) {
                if slice_varies(deformer_opacities(def), 0.05) {
                    for ax in &def.binding.axes {
                        if let Some(param) = model.parameters.get(ax.parameter as usize)
                            && !mesh_op_params.contains(&param.id)
                        {
                            mesh_op_params.push(param.id.clone());
                        }
                    }
                }
                def_cur = def.parent_deformer.map(|v| v as usize);
            } else {
                break;
            }
            def_hops += 1;
        }
        if let Some(pi) = m.parent_part.map(|v| v as usize)
            && let Some(plist) = part_effective_op_params.get(pi)
        {
            for pid in plist {
                if !mesh_op_params.contains(pid) {
                    mesh_op_params.push(pid.clone());
                }
            }
        }
        if let Some(pi) = m.parent_part.map(|v| v as usize)
            && let Some(bucket) = part_child_op_params.get_mut(pi)
        {
            for pid in &mesh_op_params {
                if !bucket.contains(pid) {
                    bucket.push(pid.clone());
                }
            }
        }
        meshes.push(ArtMeshInfo {
            index: mi,
            id: m.id.clone(),
            parent_part: m.parent_part,
            draw_order: order,
            visible: m.visible && m.enabled && !m.indices.is_empty(),
            opacity_params: mesh_op_params,
        });
        let Some(pi) = m.parent_part.map(|v| v as usize) else {
            continue;
        };
        if let Some(c) = part_mesh_count.get_mut(pi) {
            *c += 1;
        }
        if let Some(mn) = part_min_order.get_mut(pi) {
            *mn = mn.min(order);
        }
        if let Some(mx) = part_max_order.get_mut(pi) {
            *mx = mx.max(order);
        }
        if let Some(geom) = puppet.mesh_geometry(mi)
            && let Some(b) = part_bounds.get_mut(pi)
        {
            for pair in geom.positions.chunks_exact(2) {
                let x = pair.first().copied().unwrap_or(0.0);
                let y = pair.get(1).copied().unwrap_or(0.0);
                b.0 = b.0.min(x);
                b.1 = b.1.min(y);
                b.2 = b.2.max(x);
                b.3 = b.3.max(y);
            }
        }
    }

    let parts = model
        .parts
        .iter()
        .enumerate()
        .map(|(index, p)| {
            let count = part_mesh_count.get(index).copied().unwrap_or(0);
            let min_order = if count > 0 {
                part_min_order.get(index).copied().unwrap_or(500.0)
            } else {
                500.0
            };
            let max_order = if count > 0 {
                part_max_order.get(index).copied().unwrap_or(500.0)
            } else {
                500.0
            };
            let (cx, cy, pw, ph) = match part_bounds.get(index).copied() {
                Some((x0, y0, x1, y1)) if x0 <= x1 && y0 <= y1 => {
                    ((x0 + x1) * 0.5, (y0 + y1) * 0.5, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
                }
                _ => (0.0, 0.0, 0.0, 0.0),
            };
            let mut op_params = part_effective_op_params
                .get(index)
                .cloned()
                .unwrap_or_default();
            if op_params.is_empty()
                && let Some(child_params) = part_child_op_params.get(index)
            {
                op_params = child_params.clone();
            }
            PartInfo {
                index,
                id: p.id.clone(),
                parent_part: p.parent_part,
                visible: p.visible && p.enabled,
                mesh_count: count,
                min_draw_order: min_order,
                max_draw_order: max_order,
                center_x: cx,
                center_y: cy,
                width: pw,
                height: ph,
                opacity_params: op_params,
            }
        })
        .collect();

    let deformers = model
        .deformers
        .iter()
        .enumerate()
        .map(|(index, d)| {
            let kind = match d.kind {
                DeformerKind::Warp(_) => "warp",
                DeformerKind::Rotation(_) => "rotation",
                DeformerKind::Bone(_) => "bone",
            };
            let bound_params = d
                .binding
                .axes
                .iter()
                .filter_map(|ax| model.parameters.get(ax.parameter as usize).map(|p| p.id.clone()))
                .collect();
            DeformerInfo {
                index,
                id: d.id.clone(),
                kind,
                parent_deformer: d.parent_deformer,
                bound_params,
            }
        })
        .collect();

    let parameters = model
        .parameters
        .iter()
        .enumerate()
        .map(|(index, p)| ParamInfo {
            index,
            id: p.id.clone(),
            min: p.min,
            max: p.max,
            default: p.default,
        })
        .collect();

    let mut resolved_anchors = HashMap::new();
    for (key, target) in [
        ("HEAD", AttachTarget::Head),
        ("HEAD_WITH_BODY", AttachTarget::HeadWithBody),
        ("BODY", AttachTarget::Body),
        ("BODY_WITH_ARMS", AttachTarget::BodyWithArms),
        ("NECK", AttachTarget::Neck),
        ("ARM_L", AttachTarget::ArmL),
        ("ARM_R", AttachTarget::ArmR),
        ("HAND_L", AttachTarget::HandL),
        ("HAND_R", AttachTarget::HandR),
        ("LEG", AttachTarget::Leg),
        ("LEG_L", AttachTarget::LegL),
        ("LEG_R", AttachTarget::LegR),
        ("ROOT", AttachTarget::Root),
    ] {
        resolved_anchors.insert(key.to_string(), resolve_anchor_deformer(model, &target));
    }

    ModelSummary {
        canvas: CanvasSummary {
            width: model.canvas.width,
            height: model.canvas.height,
            origin_x: model.canvas.origin_x,
            origin_y: model.canvas.origin_y,
            pixels_per_unit: model.canvas.pixels_per_unit,
        },
        parts,
        meshes,
        deformers,
        parameters,
        resolved_anchors,
        recolor_suggestions: crate::recolor::suggest_recolor_targets(model),
        head_shape_capabilities: crate::head_shape::detect_head_shape_capabilities(model),
    }
}

#[derive(Debug, Clone, Default)]
pub struct ArmRigChain {
    pub top_deformer: Option<usize>,
    pub joints: Vec<usize>,
    pub arm_part: Option<usize>,
}

#[derive(Debug, Clone, Default)]
pub struct LegRigChain {
    pub top_deformer: Option<usize>,
    pub joints: Vec<usize>,
    pub leg_parts: Vec<usize>,
    /// `Some(false)` = screen-left leg (`LegR`), `Some(true)` = screen-right leg (`LegL`), `None` = both (`Leg`).
    pub side_is_left: Option<bool>,
}

pub fn resolve_anchor_deformer(model: &Model, target: &AttachTarget) -> Option<usize> {
    resolve_anchor_with_custom(model, target, None)
}

pub fn resolve_anchor_with_custom(
    model: &Model,
    target: &AttachTarget,
    custom_deformer_id: Option<&str>,
) -> Option<usize> {
    if let Some(custom_id) = custom_deformer_id
        && !custom_id.trim().is_empty()
    {
        if let Some(idx) = model.deformers.iter().position(|d| d.id == custom_id) {
            return Some(idx);
        }
    }

    match target {
        AttachTarget::Root => None,
        AttachTarget::Custom => None,
        AttachTarget::Head | AttachTarget::HeadWithBody | AttachTarget::BrowL | AttachTarget::BrowR => find_best_deformer_opts(
            model,
            &FindDeformerOpts {
                param_tokens: &["paramanglex", "paramangley", "paramanglez"],
                prefer_part_tokens: &["head", "face", "fronthair", "hair"],
                avoid_part_tokens: &[
                    "body", "arm", "leg", "foot", "eye", "brow", "mouth", "cheek",
                ],
                require_param_hit: false,
                require_part_or_id_hit: false,
                prefer_rotation: false,
                prefer_wide_warp: true,
            },
        ),
        AttachTarget::Body | AttachTarget::BodyWithArms => find_best_deformer_opts(
            model,
            &FindDeformerOpts {
                param_tokens: &[
                    "parambodyanglex",
                    "parambodyangley",
                    "parambodyanglez",
                    "parambreath",
                ],
                prefer_part_tokens: &["upperbody", "body", "chest", "torso", "cloth", "dress"],
                avoid_part_tokens: &["arm", "hand", "head", "eye", "mouth"],
                require_param_hit: false,
                require_part_or_id_hit: false,
                prefer_rotation: false,
                prefer_wide_warp: false,
            },
        ),
        AttachTarget::Neck => find_best_deformer_opts(
            model,
            &FindDeformerOpts {
                param_tokens: &[
                    "parambodyanglex",
                    "parambodyangley",
                    "paramanglez",
                    "parambreath",
                ],
                prefer_part_tokens: &["neck", "collar", "choker"],
                avoid_part_tokens: &[
                    "arm",
                    "hand",
                    "foot",
                    "head",
                    "eye",
                    "brow",
                    "mouth",
                    "cheek",
                    "hair",
                    "expression",
                    "upperbody",
                    "lowerbody",
                ],
                require_param_hit: false,
                require_part_or_id_hit: true,
                prefer_rotation: false,
                prefer_wide_warp: false,
            },
        )
        .or_else(|| resolve_anchor_deformer(model, &AttachTarget::Body)),
        AttachTarget::ArmL => find_best_deformer_opts(
            model,
            &FindDeformerOpts {
                param_tokens: &["paramshoulderl", "paramshoulderlrotate"],
                prefer_part_tokens: &["arml", "leftarm", "shoulderl"],
                avoid_part_tokens: &["armr", "handr", "head", "body"],
                require_param_hit: true,
                require_part_or_id_hit: false,
                prefer_rotation: true,
                prefer_wide_warp: false,
            },
        )
        .or_else(|| {
            find_best_deformer_opts(
                model,
                &FindDeformerOpts {
                    param_tokens: &["paramarml", "paramarmlrotate", "paramarml1", "paramarml2"],
                    prefer_part_tokens: &["arml", "leftarm"],
                    avoid_part_tokens: &["armr", "handr", "head"],
                    require_param_hit: true,
                    require_part_or_id_hit: false,
                    prefer_rotation: true,
                    prefer_wide_warp: false,
                },
            )
        })
        .or_else(|| {
            find_best_deformer_opts(
                model,
                &FindDeformerOpts {
                    param_tokens: &[
                        "paramshoulderl",
                        "paramshoulderlrotate",
                        "paramarml",
                        "paramarmlrotate",
                    ],
                    prefer_part_tokens: &["arml", "leftarm", "shoulderl"],
                    avoid_part_tokens: &["armr", "handr", "head", "body"],
                    require_param_hit: false,
                    require_part_or_id_hit: false,
                    prefer_rotation: true,
                    prefer_wide_warp: false,
                },
            )
        }),
        AttachTarget::ArmR => find_best_deformer_opts(
            model,
            &FindDeformerOpts {
                param_tokens: &["paramshoulderr", "paramshoulderrrotate"],
                prefer_part_tokens: &["armr", "rightarm", "shoulderr"],
                avoid_part_tokens: &["arml", "handl", "head", "body"],
                require_param_hit: true,
                require_part_or_id_hit: false,
                prefer_rotation: true,
                prefer_wide_warp: false,
            },
        )
        .or_else(|| {
            find_best_deformer_opts(
                model,
                &FindDeformerOpts {
                    param_tokens: &["paramarmr", "paramarmrrotate", "paramarmr1", "paramarmr2"],
                    prefer_part_tokens: &["armr", "rightarm"],
                    avoid_part_tokens: &["arml", "handl", "head"],
                    require_param_hit: true,
                    require_part_or_id_hit: false,
                    prefer_rotation: true,
                    prefer_wide_warp: false,
                },
            )
        })
        .or_else(|| {
            find_best_deformer_opts(
                model,
                &FindDeformerOpts {
                    param_tokens: &[
                        "paramshoulderr",
                        "paramshoulderrrotate",
                        "paramarmr",
                        "paramarmrrotate",
                    ],
                    prefer_part_tokens: &["armr", "rightarm", "shoulderr"],
                    avoid_part_tokens: &["arml", "handl", "head", "body"],
                    require_param_hit: false,
                    require_part_or_id_hit: false,
                    prefer_rotation: true,
                    prefer_wide_warp: false,
                },
            )
        }),
        AttachTarget::HandL => resolve_arm_chain(model, &AttachTarget::ArmL)
            .joints
            .last()
            .copied()
            .or_else(|| resolve_anchor_deformer(model, &AttachTarget::ArmL)),
        AttachTarget::HandR => resolve_arm_chain(model, &AttachTarget::ArmR)
            .joints
            .last()
            .copied()
            .or_else(|| resolve_anchor_deformer(model, &AttachTarget::ArmR)),
        AttachTarget::Leg => find_best_deformer_opts(
            model,
            &FindDeformerOpts {
                param_tokens: &[
                    "paramleg",
                    "paramfoot",
                    "paramlowerbody",
                    "parambodyanglex",
                    "parambodyangley",
                    "parambodyanglez",
                    "paramstretch",
                    "parambreath",
                ],
                prefer_part_tokens: &[
                    "foot", "leg", "thigh", "calf", "knee", "ankle", "shoe", "sock",
                ],
                avoid_part_tokens: &[
                    "arm",
                    "hand",
                    "head",
                    "face",
                    "eye",
                    "brow",
                    "mouth",
                    "cheek",
                    "hair",
                    "neck",
                    "expression",
                    "upperbody",
                ],
                require_param_hit: false,
                require_part_or_id_hit: true,
                prefer_rotation: false,
                prefer_wide_warp: true,
            },
        )
        .or_else(|| {
            find_best_deformer_opts(
                model,
                &FindDeformerOpts {
                    param_tokens: &[
                        "paramlowerbody",
                        "parambodyanglex",
                        "parambodyangley",
                        "parambodyanglez",
                        "paramstretch",
                        "parambreath",
                    ],
                    prefer_part_tokens: &["lowerbody", "skirt", "waist", "hip"],
                    avoid_part_tokens: &[
                        "arm",
                        "hand",
                        "head",
                        "face",
                        "eye",
                        "brow",
                        "mouth",
                        "cheek",
                        "hair",
                        "neck",
                        "expression",
                        "upperbody",
                    ],
                    require_param_hit: false,
                    require_part_or_id_hit: true,
                    prefer_rotation: false,
                    prefer_wide_warp: true,
                },
            )
        })
        .or_else(|| resolve_anchor_deformer(model, &AttachTarget::Body)),
        AttachTarget::LegR => find_best_deformer_opts(
            model,
            &FindDeformerOpts {
                param_tokens: &[
                    "paramlegr",
                    "paramthighr",
                    "paramhipr",
                    "paramrightleg",
                ],
                prefer_part_tokens: &[
                    "legr",
                    "thighr",
                    "hipr",
                    "footr",
                    "rightleg",
                    "rleg",
                ],
                avoid_part_tokens: &[
                    "legl",
                    "footl",
                    "thighl",
                    "kneel",
                    "calfl",
                    "anklel",
                    "shoel",
                    "sockl",
                    "leftleg",
                    "leftfoot",
                    "lleg",
                    "lfoot",
                    "kneer",
                    "ankler",
                    "arm",
                    "hand",
                    "head",
                    "face",
                    "eye",
                    "brow",
                    "mouth",
                    "cheek",
                    "hair",
                    "neck",
                    "expression",
                    "upperbody",
                ],
                require_param_hit: true,
                require_part_or_id_hit: false,
                prefer_rotation: true,
                prefer_wide_warp: false,
            },
        )
        .or_else(|| {
            find_best_deformer_opts(
                model,
                &FindDeformerOpts {
                    param_tokens: &[
                        "paramlegr",
                        "paramfootr",
                        "paramthighr",
                        "paramkneer",
                        "paramcalfr",
                        "paramankler",
                        "paramrightleg",
                        "paramrightfoot",
                    ],
                    prefer_part_tokens: &[
                        "legr",
                        "footr",
                        "thighr",
                        "kneer",
                        "calfr",
                        "ankler",
                        "shoer",
                        "sockr",
                        "rightleg",
                        "rightfoot",
                        "rleg",
                        "rfoot",
                    ],
                    avoid_part_tokens: &[
                        "legl",
                        "footl",
                        "thighl",
                        "kneel",
                        "calfl",
                        "anklel",
                        "shoel",
                        "sockl",
                        "leftleg",
                        "leftfoot",
                        "lleg",
                        "lfoot",
                        "arm",
                        "hand",
                        "head",
                        "face",
                        "eye",
                        "brow",
                        "mouth",
                        "cheek",
                        "hair",
                        "neck",
                        "expression",
                        "upperbody",
                    ],
                    require_param_hit: false,
                    require_part_or_id_hit: true,
                    prefer_rotation: true,
                    prefer_wide_warp: false,
                },
            )
        })
        .or_else(|| resolve_anchor_deformer(model, &AttachTarget::Leg)),
        AttachTarget::LegL => find_best_deformer_opts(
            model,
            &FindDeformerOpts {
                param_tokens: &[
                    "paramlegl",
                    "paramthighl",
                    "paramhipl",
                    "paramleftleg",
                ],
                prefer_part_tokens: &[
                    "legl",
                    "thighl",
                    "hipl",
                    "footl",
                    "leftleg",
                    "lleg",
                ],
                avoid_part_tokens: &[
                    "legr",
                    "footr",
                    "thighr",
                    "kneer",
                    "calfr",
                    "ankler",
                    "shoer",
                    "sockr",
                    "rightleg",
                    "rightfoot",
                    "rleg",
                    "rfoot",
                    "kneel",
                    "anklel",
                    "arm",
                    "hand",
                    "head",
                    "face",
                    "eye",
                    "brow",
                    "mouth",
                    "cheek",
                    "hair",
                    "neck",
                    "expression",
                    "upperbody",
                ],
                require_param_hit: true,
                require_part_or_id_hit: false,
                prefer_rotation: true,
                prefer_wide_warp: false,
            },
        )
        .or_else(|| {
            find_best_deformer_opts(
                model,
                &FindDeformerOpts {
                    param_tokens: &[
                        "paramlegl",
                        "paramfootl",
                        "paramthighl",
                        "paramkneel",
                        "paramcalfl",
                        "paramanklel",
                        "paramleftleg",
                        "paramleftfoot",
                    ],
                    prefer_part_tokens: &[
                        "legl",
                        "footl",
                        "thighl",
                        "kneel",
                        "calfl",
                        "anklel",
                        "shoel",
                        "sockl",
                        "leftleg",
                        "leftfoot",
                        "lleg",
                        "lfoot",
                    ],
                    avoid_part_tokens: &[
                        "legr",
                        "footr",
                        "thighr",
                        "kneer",
                        "calfr",
                        "ankler",
                        "shoer",
                        "sockr",
                        "rightleg",
                        "rightfoot",
                        "rleg",
                        "rfoot",
                        "arm",
                        "hand",
                        "head",
                        "face",
                        "eye",
                        "brow",
                        "mouth",
                        "cheek",
                        "hair",
                        "neck",
                        "expression",
                        "upperbody",
                    ],
                    require_param_hit: false,
                    require_part_or_id_hit: true,
                    prefer_rotation: true,
                    prefer_wide_warp: false,
                },
            )
        })
        .or_else(|| resolve_anchor_deformer(model, &AttachTarget::Leg)),
    }
}

/// Returns true when a normalized parameter ID represents a discrete switch/order/variant
/// (e.g. `PARAM_ARM_R_ORDER`, `PARAM_HAND_R_01`..`11`) rather than continuous limb rotation/bend.
pub fn is_non_motion_arm_param(norm_pid: &str) -> bool {
    if [
        "order", "toggle", "switch", "display", "show", "hide", "visible", "opacity", "pose",
        "mode", "type", "variant", "cloth", "outfit", "item",
    ]
    .iter()
    .any(|tok| norm_pid.contains(tok))
    {
        return true;
    }
    for prefix in [
        "paramhandr",
        "paramhandl",
        "handr",
        "handl",
        "paramrighthand",
        "paramlefthand",
    ] {
        if let Some(rest) = norm_pid.strip_prefix(prefix)
            && !rest.is_empty()
            && rest.chars().all(|c| c.is_ascii_digit())
        {
            return true;
        }
    }
    false
}

pub fn resolve_arm_chain(model: &Model, target: &AttachTarget) -> ArmRigChain {
    let is_left = match target {
        AttachTarget::ArmL => true,
        AttachTarget::ArmR => false,
        _ => return ArmRigChain::default(),
    };

    let side_arm_tokens: &[&str] = if is_left {
        &[
            "arml",
            "leftarm",
            "larm",
            "shoulderl",
            "leftshoulder",
            "lshoulder",
            "forearml",
            "elbowl",
            "wristl",
            "sleevel",
        ]
    } else {
        &[
            "armr",
            "rightarm",
            "rarm",
            "shoulderr",
            "rightshoulder",
            "rshoulder",
            "forearmr",
            "elbowr",
            "wristr",
            "sleever",
        ]
    };

    let side_hand_tokens: &[&str] = if is_left {
        &["handl", "lefthand", "lhand"]
    } else {
        &["handr", "righthand", "rhand"]
    };

    let opp_tokens: &[&str] = if is_left {
        &[
            "armr",
            "rightarm",
            "rarm",
            "shoulderr",
            "rightshoulder",
            "rshoulder",
            "forearmr",
            "elbowr",
            "wristr",
            "sleever",
            "handr",
            "righthand",
            "rhand",
        ]
    } else {
        &[
            "arml",
            "leftarm",
            "larm",
            "shoulderl",
            "leftshoulder",
            "lshoulder",
            "forearml",
            "elbowl",
            "wristl",
            "sleevel",
            "handl",
            "lefthand",
            "lhand",
        ]
    };

    let side_param_tokens: &[&str] = if is_left {
        &[
            "paramshoulderl",
            "paramarml",
            "paramforearml",
            "paramelbowl",
            "paramwristl",
            "paramhandl",
        ]
    } else {
        &[
            "paramshoulderr",
            "paramarmr",
            "paramforearmr",
            "paramelbowr",
            "paramwristr",
            "paramhandr",
        ]
    };

    let mut part_mesh_counts = vec![0usize; model.parts.len()];
    for m in &model.art_meshes {
        if let Some(pi) = m.parent_part.map(|v| v as usize)
            && let Some(cnt) = part_mesh_counts.get_mut(pi)
        {
            *cnt += 1;
        }
    }

    let mut best_part: Option<(i32, usize)> = None;
    for (pi, part) in model.parts.iter().enumerate() {
        let pid = normalize_id(&part.id);
        if opp_tokens.iter().any(|t| pid.contains(t)) {
            continue;
        }
        let mut score = if side_arm_tokens.iter().any(|t| pid.contains(t)) {
            50
        } else if side_hand_tokens.iter().any(|t| pid.contains(t)) {
            20
        } else {
            continue;
        };
        if pid == if is_left { "partarml" } else { "partarmr" }
            || pid == if is_left { "arml" } else { "armr" }
        {
            score += 25;
        }
        if part.visible && part.enabled {
            score += 10;
        }
        if part_mesh_counts.get(pi).copied().unwrap_or(0) > 0 {
            score += 15;
        }
        if best_part.is_none_or(|(bscore, _)| score > bscore) {
            best_part = Some((score, pi));
        }
    }
    let arm_part = best_part.map(|(_, pi)| pi);

    let primary = resolve_anchor_deformer(model, target);
    if model.deformers.is_empty() {
        return ArmRigChain {
            top_deformer: primary,
            joints: Vec::new(),
            arm_part,
        };
    }

    let mut def_part_ids: Vec<HashSet<String>> = vec![HashSet::new(); model.deformers.len()];
    let mut def_part_indices: Vec<HashSet<usize>> = vec![HashSet::new(); model.deformers.len()];
    for m in &model.art_meshes {
        let Some(pi) = m.parent_part.map(|v| v as usize) else {
            continue;
        };
        let Some(part_name) = model.parts.get(pi).map(|p| normalize_id(&p.id)) else {
            continue;
        };
        let mut at = m.parent_deformer;
        let mut hops = 0usize;
        while let Some(di) = at
            && hops < model.deformers.len()
        {
            if let Some(set) = def_part_ids.get_mut(di as usize) {
                set.insert(part_name.clone());
            }
            if let Some(idx_set) = def_part_indices.get_mut(di as usize) {
                idx_set.insert(pi);
            }
            at = model
                .deformers
                .get(di as usize)
                .and_then(|d| d.parent_deformer);
            hops += 1;
        }
    }

    let param_norm: Vec<String> = model
        .parameters
        .iter()
        .map(|p| normalize_id(&p.id))
        .collect();

    let ancestors_root_to_self = |start: usize| -> Vec<usize> {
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
    };

    let mut depth = vec![0usize; model.deformers.len()];
    for (i, slot) in depth.iter_mut().enumerate() {
        *slot = ancestors_root_to_self(i).len().saturating_sub(1);
    }

    let mut candidates: Vec<usize> = Vec::new();
    for (di, def) in model.deformers.iter().enumerate() {
        if !def.visible || !def.enabled {
            continue;
        }
        let did = normalize_id(&def.id);
        let has_opp_param = def.binding.axes.iter().any(|ax| {
            param_norm
                .get(ax.parameter as usize)
                .is_some_and(|pid| opp_tokens.iter().any(|t| pid.contains(t)))
        });
        let subtree_has_opp = def_part_ids
            .get(di)
            .is_some_and(|set| set.iter().any(|p| opp_tokens.iter().any(|t| p.contains(t))));
        if has_opp_param || subtree_has_opp {
            continue;
        }

        let is_primary = Some(di) == primary;
        let has_motion_axis = def.binding.axes.iter().any(|ax| {
            let is_motion = model
                .parameters
                .get(ax.parameter as usize)
                .is_some_and(|p| !p.blend_shape);
            is_motion
                && param_norm
                    .get(ax.parameter as usize)
                    .is_some_and(|pid| !is_non_motion_arm_param(pid))
        });
        if !has_motion_axis && !is_primary {
            continue;
        }

        let has_side_param = def.binding.axes.iter().any(|ax| {
            let is_motion = model
                .parameters
                .get(ax.parameter as usize)
                .is_some_and(|p| !p.blend_shape);
            is_motion
                && param_norm.get(ax.parameter as usize).is_some_and(|pid| {
                    !is_non_motion_arm_param(pid)
                        && side_param_tokens
                            .iter()
                            .any(|tok| pid == tok || pid.starts_with(tok))
                })
        });
        let owns_this_arm = def_part_indices
            .get(di)
            .is_some_and(|s| arm_part.is_some_and(|ap| s.contains(&ap)))
            || def_part_ids.get(di).is_some_and(|s| {
                s.iter()
                    .any(|p| side_arm_tokens.iter().any(|t| p.contains(t)))
            });

        // Authoritative parameters and subtree parts override copy-pasted deformer IDs
        // (e.g. Live2D rigs where left-arm deformers are still named `B_ARM_R_71` / `B_ARM_R_72`).
        let has_opp_id = opp_tokens.iter().any(|t| did.contains(t));
        if has_opp_id && !has_side_param && !owns_this_arm && !is_primary {
            continue;
        }

        let anc_chain = ancestors_root_to_self(di);
        let under_primary = primary.is_some_and(|p| anc_chain.contains(&p));
        let has_side_name = !has_opp_id
            && (side_arm_tokens.iter().any(|t| did.contains(t))
                || side_hand_tokens.iter().any(|t| did.contains(t)));
        let subtree_has_non_arm = def_part_ids.get(di).is_some_and(|s| {
            s.iter().any(|p| {
                !side_arm_tokens.iter().any(|t| p.contains(t))
                    && !side_hand_tokens.iter().any(|t| p.contains(t))
            })
        });

        let keep = is_primary
            || (under_primary && (owns_this_arm || has_side_param || has_side_name))
            || (!subtree_has_non_arm && (owns_this_arm || has_side_param || has_side_name))
            || (has_side_param && !subtree_has_non_arm);
        if keep {
            candidates.push(di);
        }
    }

    if let Some(p) = primary {
        if !candidates.contains(&p) {
            candidates.push(p);
        }
        let p_ancs = ancestors_root_to_self(p);
        // Keep only `primary` and its descendants when `primary` already sits below body/core,
        // or its sibling chain if needed, without jumping up to unrelated core deformers.
        let has_descendant_joint = candidates
            .iter()
            .any(|&c| c != p && ancestors_root_to_self(c).contains(&p));
        if has_descendant_joint {
            candidates.retain(|&c| c == p || ancestors_root_to_self(c).contains(&p));
        } else if p_ancs.len() > 1 {
            candidates.retain(|&c| {
                if c == p {
                    return true;
                }
                let c_ancs = ancestors_root_to_self(c);
                c_ancs.contains(&p) || p_ancs.iter().any(|a| *a != c && c_ancs.contains(a))
            });
        }

        // When `primary` and its descendants form a clean Rotation skeleton (e.g. Shoulder -> Elbow -> Wrist),
        // drop sibling leaf Warp deformers (local skin-correction warps that do not parent any other joint)
        // so the bone chain stays monotonic and smooth.
        let rot_count = candidates
            .iter()
            .filter(|&&c| {
                model
                    .deformers
                    .get(c)
                    .is_some_and(|d| matches!(d.kind, DeformerKind::Rotation(_)))
            })
            .count();
        if rot_count >= 2 {
            let snapshot = candidates.clone();
            candidates.retain(|&c| {
                if c == p {
                    return true;
                }
                match model.deformers.get(c) {
                    Some(def) if !matches!(def.kind, DeformerKind::Warp(_)) => true,
                    Some(_) => snapshot
                        .iter()
                        .any(|&other| other != c && ancestors_root_to_self(other).contains(&c)),
                    None => false,
                }
            });
        }
    }

    candidates.sort_by_key(|&di| (depth.get(di).copied().unwrap_or(0), di));
    candidates.dedup();
    candidates.truncate(6);

    let top_deformer = if let Some(&first) = candidates.first() {
        let first_path = ancestors_root_to_self(first);
        let mut lca = None;
        for &anc in &first_path {
            if candidates
                .iter()
                .all(|&c| ancestors_root_to_self(c).contains(&anc))
            {
                lca = Some(anc);
            } else {
                break;
            }
        }
        lca.or(primary)
    } else {
        primary
    };

    ArmRigChain {
        top_deformer,
        joints: candidates,
        arm_part,
    }
}

pub fn resolve_leg_chain(model: &Model, target: &AttachTarget) -> LegRigChain {
    let side_is_left = match target {
        AttachTarget::LegL => Some(true),
        AttachTarget::LegR => Some(false),
        AttachTarget::Leg => None,
        _ => return LegRigChain::default(),
    };

    const LEG_R_TOKENS: &[&str] = &[
        "legr",
        "footr",
        "thighr",
        "kneer",
        "calfr",
        "ankler",
        "shoer",
        "sockr",
        "rightleg",
        "rightfoot",
        "rleg",
        "rfoot",
        "rthigh",
        "rknee",
    ];
    const LEG_L_TOKENS: &[&str] = &[
        "legl",
        "footl",
        "thighl",
        "kneel",
        "calfl",
        "anklel",
        "shoel",
        "sockl",
        "leftleg",
        "leftfoot",
        "lleg",
        "lfoot",
        "lthigh",
        "lknee",
    ];
    const SHARED_LEG_TOKENS: &[&str] = &[
        "foot", "leg", "thigh", "calf", "knee", "ankle", "shoe", "sock", "boot", "stocking",
    ];
    const LEG_R_PARAM_TOKENS: &[&str] = &[
        "paramlegr",
        "paramfootr",
        "paramthighr",
        "paramkneer",
        "paramcalfr",
        "paramankler",
        "paramrightleg",
        "paramrightfoot",
    ];
    const LEG_L_PARAM_TOKENS: &[&str] = &[
        "paramlegl",
        "paramfootl",
        "paramthighl",
        "paramkneel",
        "paramcalfl",
        "paramanklel",
        "paramleftleg",
        "paramleftfoot",
    ];
    const SHARED_LEG_PARAM_TOKENS: &[&str] = &[
        "paramleg",
        "paramfoot",
        "paramthigh",
        "paramknee",
        "paramcalf",
        "paramankle",
    ];

    let (side_tokens, opp_tokens, side_param_tokens): (&[&str], &[&str], &[&str]) =
        match side_is_left {
            Some(true) => (LEG_L_TOKENS, LEG_R_TOKENS, LEG_L_PARAM_TOKENS),
            Some(false) => (LEG_R_TOKENS, LEG_L_TOKENS, LEG_R_PARAM_TOKENS),
            None => (SHARED_LEG_TOKENS, &[], SHARED_LEG_PARAM_TOKENS),
        };

    let mut side_parts: Vec<usize> = Vec::new();
    let mut shared_parts: Vec<usize> = Vec::new();
    for (pi, part) in model.parts.iter().enumerate() {
        let pid = normalize_id(&part.id);
        if opp_tokens.iter().any(|t| pid.contains(t)) {
            continue;
        }
        if side_is_left.is_some() && side_tokens.iter().any(|t| pid.contains(t)) {
            side_parts.push(pi);
        } else if SHARED_LEG_TOKENS.iter().any(|t| pid.contains(t)) {
            shared_parts.push(pi);
        }
    }
    let leg_parts = if !side_parts.is_empty() {
        side_parts
    } else {
        shared_parts
    };

    let primary = resolve_anchor_deformer(model, target);
    if model.deformers.is_empty() {
        return LegRigChain {
            top_deformer: primary,
            joints: Vec::new(),
            leg_parts,
            side_is_left,
        };
    }

    let mut def_part_ids: Vec<HashSet<String>> = vec![HashSet::new(); model.deformers.len()];
    let mut def_part_indices: Vec<HashSet<usize>> = vec![HashSet::new(); model.deformers.len()];
    for m in &model.art_meshes {
        let Some(pi) = m.parent_part.map(|v| v as usize) else {
            continue;
        };
        let Some(part_name) = model.parts.get(pi).map(|p| normalize_id(&p.id)) else {
            continue;
        };
        let mut at = m.parent_deformer;
        let mut hops = 0usize;
        while let Some(di) = at
            && hops < model.deformers.len()
        {
            if let Some(set) = def_part_ids.get_mut(di as usize) {
                set.insert(part_name.clone());
            }
            if let Some(idx_set) = def_part_indices.get_mut(di as usize) {
                idx_set.insert(pi);
            }
            at = model
                .deformers
                .get(di as usize)
                .and_then(|d| d.parent_deformer);
            hops += 1;
        }
    }

    let param_norm: Vec<String> = model
        .parameters
        .iter()
        .map(|p| normalize_id(&p.id))
        .collect();

    let ancestors_root_to_self = |start: usize| -> Vec<usize> {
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
    };

    let mut depth = vec![0usize; model.deformers.len()];
    for (i, slot) in depth.iter_mut().enumerate() {
        *slot = ancestors_root_to_self(i).len().saturating_sub(1);
    }

    let mut candidates: Vec<usize> = Vec::new();
    for (di, def) in model.deformers.iter().enumerate() {
        if !def.visible || !def.enabled {
            continue;
        }
        let did = normalize_id(&def.id);
        let has_opp_param = def.binding.axes.iter().any(|ax| {
            param_norm
                .get(ax.parameter as usize)
                .is_some_and(|pid| opp_tokens.iter().any(|t| pid.contains(t)))
        });
        let subtree_has_opp = def_part_ids
            .get(di)
            .is_some_and(|set| set.iter().any(|p| opp_tokens.iter().any(|t| p.contains(t))));
        if has_opp_param || subtree_has_opp {
            continue;
        }

        let is_primary = Some(di) == primary;
        let has_motion_axis = def.binding.axes.iter().any(|ax| {
            let is_motion = model
                .parameters
                .get(ax.parameter as usize)
                .is_some_and(|p| !p.blend_shape);
            is_motion
                && param_norm
                    .get(ax.parameter as usize)
                    .is_some_and(|pid| !is_non_motion_arm_param(pid))
        });
        if !has_motion_axis && !is_primary {
            continue;
        }

        let has_side_param = def.binding.axes.iter().any(|ax| {
            let is_motion = model
                .parameters
                .get(ax.parameter as usize)
                .is_some_and(|p| !p.blend_shape);
            is_motion
                && param_norm.get(ax.parameter as usize).is_some_and(|pid| {
                    !is_non_motion_arm_param(pid)
                        && side_param_tokens
                            .iter()
                            .any(|tok| pid == tok || pid.starts_with(tok))
                })
        });
        let owns_this_leg = def_part_indices
            .get(di)
            .is_some_and(|s| leg_parts.iter().any(|lp| s.contains(lp)))
            || def_part_ids.get(di).is_some_and(|s| {
                s.iter()
                    .any(|p| side_tokens.iter().any(|t| p.contains(t)))
            });

        let has_opp_id = opp_tokens.iter().any(|t| did.contains(t));
        if has_opp_id && !has_side_param && !owns_this_leg && !is_primary {
            continue;
        }

        let anc_chain = ancestors_root_to_self(di);
        let under_primary = primary.is_some_and(|p| anc_chain.contains(&p));
        let has_side_name = !has_opp_id && side_tokens.iter().any(|t| did.contains(t));
        let subtree_has_non_leg = def_part_ids.get(di).is_some_and(|s| {
            s.iter()
                .any(|p| !SHARED_LEG_TOKENS.iter().any(|t| p.contains(t)))
        });

        let keep = is_primary
            || (under_primary && (owns_this_leg || has_side_param || has_side_name))
            || (!subtree_has_non_leg && (owns_this_leg || has_side_param || has_side_name))
            || (has_side_param && !subtree_has_non_leg);
        if keep {
            candidates.push(di);
        }
    }

    if let Some(p) = primary {
        if !candidates.contains(&p) {
            candidates.push(p);
        }
        let p_ancs = ancestors_root_to_self(p);
        let has_descendant_joint = candidates
            .iter()
            .any(|&c| c != p && ancestors_root_to_self(c).contains(&p));
        if has_descendant_joint {
            candidates.retain(|&c| c == p || ancestors_root_to_self(c).contains(&p));
        } else if p_ancs.len() > 1 {
            candidates.retain(|&c| {
                if c == p {
                    return true;
                }
                let c_ancs = ancestors_root_to_self(c);
                c_ancs.contains(&p) || p_ancs.iter().any(|a| *a != c && c_ancs.contains(a))
            });
        }

        let rot_count = candidates
            .iter()
            .filter(|&&c| {
                model
                    .deformers
                    .get(c)
                    .is_some_and(|d| matches!(d.kind, DeformerKind::Rotation(_)))
            })
            .count();
        if rot_count >= 2 {
            let snapshot = candidates.clone();
            candidates.retain(|&c| {
                if c == p {
                    return true;
                }
                match model.deformers.get(c) {
                    Some(def) if !matches!(def.kind, DeformerKind::Warp(_)) => true,
                    Some(_) => snapshot
                        .iter()
                        .any(|&other| other != c && ancestors_root_to_self(other).contains(&c)),
                    None => false,
                }
            });
        }
    }

    candidates.sort_by_key(|&di| (depth.get(di).copied().unwrap_or(0), di));
    candidates.dedup();
    candidates.truncate(6);

    let top_deformer = if let Some(&first) = candidates.first() {
        let first_path = ancestors_root_to_self(first);
        let mut lca = None;
        for &anc in &first_path {
            if candidates
                .iter()
                .all(|&c| ancestors_root_to_self(c).contains(&anc))
            {
                lca = Some(anc);
            } else {
                break;
            }
        }
        lca.or(primary)
    } else {
        primary
    };

    LegRigChain {
        top_deformer,
        joints: candidates,
        leg_parts,
        side_is_left,
    }
}

pub(crate) fn normalize_id(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

struct FindDeformerOpts<'a> {
    param_tokens: &'a [&'a str],
    prefer_part_tokens: &'a [&'a str],
    avoid_part_tokens: &'a [&'a str],
    require_param_hit: bool,
    require_part_or_id_hit: bool,
    prefer_rotation: bool,
    prefer_wide_warp: bool,
}

fn warp_rest_area(def: &ayatsuri_format::model::Deformer) -> Option<f32> {
    let DeformerKind::Warp(w) = &def.kind else {
        return None;
    };
    let pts = w.grid_points();
    let slice = w.positions.get(..pts.saturating_mul(2))?;
    if slice.is_empty() {
        return None;
    }
    let mut min_x = f32::MAX;
    let mut max_x = f32::MIN;
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    for pair in slice.chunks_exact(2) {
        if let (Some(&x), Some(&y)) = (pair.first(), pair.get(1))
            && x.is_finite()
            && y.is_finite()
        {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
    }
    if min_x <= max_x && min_y <= max_y {
        Some((max_x - min_x) * (max_y - min_y))
    } else {
        None
    }
}

fn find_best_deformer_opts(model: &Model, opts: &FindDeformerOpts<'_>) -> Option<usize> {
    if model.deformers.is_empty() {
        return None;
    }

    let param_norm: Vec<String> = model.parameters.iter().map(|p| normalize_id(&p.id)).collect();

    // Map each deformer -> set of part IDs (normalized) used by meshes directly or indirectly under it,
    // plus count of meshes directly parented to this deformer whose part matches prefer/avoid tokens.
    let mut def_parts: Vec<HashSet<String>> = vec![HashSet::new(); model.deformers.len()];
    let mut direct_pref_meshes = vec![0i32; model.deformers.len()];
    let mut direct_avoid_meshes = vec![0i32; model.deformers.len()];
    for m in &model.art_meshes {
        let Some(part_name) = m
            .parent_part
            .and_then(|pi| model.parts.get(pi as usize))
            .map(|p| normalize_id(&p.id))
        else {
            continue;
        };
        if let Some(di) = m.parent_deformer.map(|v| v as usize) {
            if opts.prefer_part_tokens.iter().any(|tok| part_name.contains(tok))
                && !opts.avoid_part_tokens.iter().any(|tok| part_name.contains(tok))
                && let Some(cnt) = direct_pref_meshes.get_mut(di)
            {
                *cnt += 1;
            }
            if opts.avoid_part_tokens.iter().any(|tok| part_name.contains(tok))
                && let Some(cnt) = direct_avoid_meshes.get_mut(di)
            {
                *cnt += 1;
            }
        }
        let mut at = m.parent_deformer;
        let mut hops = 0usize;
        while let Some(di) = at
            && hops < model.deformers.len()
        {
            if let Some(set) = def_parts.get_mut(di as usize) {
                set.insert(part_name.clone());
            }
            at = model.deformers.get(di as usize).and_then(|d| d.parent_deformer);
            hops += 1;
        }
    }

    // Compute depth in deformer tree (prefer shallower wrapper deformers when tied).
    let mut depth = vec![0usize; model.deformers.len()];
    for i in 0..model.deformers.len() {
        let mut d = 0usize;
        let mut at = model.deformers.get(i).and_then(|x| x.parent_deformer);
        while let Some(p) = at
            && d < model.deformers.len()
        {
            d += 1;
            at = model.deformers.get(p as usize).and_then(|x| x.parent_deformer);
        }
        if let Some(slot) = depth.get_mut(i) {
            *slot = d;
        }
    }

    const SUB_FEATURE_TOKENS: [&str; 8] =
        ["eye", "brow", "mouth", "nose", "ear", "cheek", "tear", "sweat"];

    let mut best: Option<(i32, usize)> = None;
    for (di, def) in model.deformers.iter().enumerate() {
        let mut score = 0i32;

        // Distinct matching target parameter tokens on self and across ancestor chain.
        let mut self_matched = vec![false; opts.param_tokens.len()];
        let mut chain_matched = vec![false; opts.param_tokens.len()];

        for ax in &def.binding.axes {
            if let Some(pid) = param_norm.get(ax.parameter as usize) {
                for (ti, tok) in opts.param_tokens.iter().enumerate() {
                    if pid == tok || pid.starts_with(tok) {
                        if let Some(slot) = self_matched.get_mut(ti) {
                            *slot = true;
                        }
                        if let Some(slot) = chain_matched.get_mut(ti) {
                            *slot = true;
                        }
                    }
                }
            }
        }

        let mut at = def.parent_deformer;
        let mut hops = 0usize;
        while let Some(pi) = at
            && hops < model.deformers.len()
        {
            if let Some(pdef) = model.deformers.get(pi as usize) {
                for ax in &pdef.binding.axes {
                    if let Some(pid) = param_norm.get(ax.parameter as usize) {
                        for (ti, tok) in opts.param_tokens.iter().enumerate() {
                            if (pid == tok || pid.starts_with(tok))
                                && let Some(slot) = chain_matched.get_mut(ti)
                            {
                                *slot = true;
                            }
                        }
                    }
                }
                at = pdef.parent_deformer;
            } else {
                break;
            }
            hops += 1;
        }

        let self_hits = self_matched.iter().filter(|&&b| b).count() as i32;
        let chain_hits = chain_matched.iter().filter(|&&b| b).count() as i32;
        score += chain_hits * 35 + self_hits * 15;

        let (pref_hits, avoid_hits) = if let Some(parts) = def_parts.get(di) {
            let ph = parts
                .iter()
                .filter(|p| opts.prefer_part_tokens.iter().any(|tok| p.contains(tok)))
                .count() as i32;
            let ah = parts
                .iter()
                .filter(|p| opts.avoid_part_tokens.iter().any(|tok| p.contains(tok)))
                .count() as i32;
            (ph, ah)
        } else {
            (0, 0)
        };

        // Deformer ID match (authoritative param/part matches override copy-pasted opposite IDs)
        let did = normalize_id(&def.id);
        let id_pref_hit = opts.prefer_part_tokens.iter().any(|tok| did.contains(tok));
        let authoritative_match = self_hits > 0 || (pref_hits > 0 && avoid_hits == 0);
        if id_pref_hit {
            score += 25;
        }
        if opts.avoid_part_tokens.iter().any(|tok| did.contains(tok)) && !authoritative_match {
            score -= 35;
        }
        if SUB_FEATURE_TOKENS
            .iter()
            .any(|tok| did.contains(tok) && !opts.prefer_part_tokens.iter().any(|pt| pt.contains(tok)))
        {
            score -= 40;
        }

        if opts.require_part_or_id_hit && pref_hits == 0 && !id_pref_hit {
            continue;
        }

        // Direct mesh ownership and subtree part IDs match
        let d_pref_raw = direct_pref_meshes.get(di).copied().unwrap_or(0);
        let d_avoid = direct_avoid_meshes.get(di).copied().unwrap_or(0).min(4);
        if opts.prefer_wide_warp {
            score += d_pref_raw.min(1) * 4 - d_avoid * 12;
        } else {
            score += d_pref_raw.min(6) * 8 - d_avoid * 12;
        }
        score += pref_hits * 14 - avoid_hits * 12;

        match &def.kind {
            DeformerKind::Rotation(_) => {
                score += if opts.prefer_rotation { 20 } else { 5 };
            }
            DeformerKind::Warp(_) => {
                score += 5;
                if opts.prefer_wide_warp
                    && let Some(area) = warp_rest_area(def)
                    && area > 100.0
                {
                    if area < 40_000.0 {
                        score -= 20;
                    } else {
                        score += ((area.sqrt() / 22.0) as i32).min(45);
                    }
                }
            }
            DeformerKind::Bone(_) => {}
        }

        let d = depth.get(di).copied().unwrap_or(0) as i32;
        score -= d * 2;

        let qualifies = if opts.require_param_hit {
            chain_hits > 0
        } else {
            chain_hits > 0
                || score >= 25
                || (opts.require_part_or_id_hit && (pref_hits > 0 || id_pref_hit) && avoid_hits == 0)
        };
        if qualifies && best.is_none_or(|(bscore, _)| score > bscore) {
            best = Some((score, di));
        }
    }

    best.map(|(_, idx)| idx)
}
