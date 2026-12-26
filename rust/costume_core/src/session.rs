use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use ayatsuri_core::Puppet;
use ayatsuri_format::model::{PhysicsRig, flags};
use ayatsuri_import::{from_moc3, from_physics3};
use serde::Serialize;

use crate::CoreError;
use crate::inspect::{ModelSummary, summarize_model};
use crate::pipeline::{
    build_modified_model, find_model3_json, load_project_items_rgba, merge_physics_rig,
    resolve_safe_rel_path,
};
use crate::project::CostumeProject;

#[derive(Debug, Clone)]
pub struct PreviewDrawable {
    pub mesh_index: u32,
    pub texture_index: u32,
    pub flags: u32,
    pub opacity: f32,
    pub vertex_count: u32,
    pub index_count: u32,
    pub mask_indices: Vec<u32>,
    pub positions_xy: Vec<f32>,
    pub uvs: Vec<f32>,
    pub indices: Vec<u16>,
}

#[derive(Debug, Clone)]
pub struct FramePacket {
    pub canvas_width: f32,
    pub canvas_height: f32,
    pub pixels_per_unit: f32,
    pub drawables: Vec<PreviewDrawable>,
    pub mask_geometries: Vec<PreviewDrawable>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionTexturesInfo {
    pub base_texture_paths: Vec<String>,
    pub custom_atlas_pngs: Vec<Vec<u8>>,
}

pub struct PreviewSession {
    base_dir: PathBuf,
    base_moc3: Vec<u8>,
    physics_rig: Option<PhysicsRig>,
    base_texture_paths: Vec<String>,
    base_rgba_full_cache: HashMap<usize, (u32, u32, Vec<u8>)>,
    base_rgba_proxy_cache: HashMap<(usize, u32), (u32, u32, Vec<u8>)>,
    recolored_base_cache: HashMap<usize, (u32, u32, Vec<u8>)>,
    last_rule_dominant_hsl: HashMap<String, (f32, f32, f32)>,
    last_recolor_sig: Option<u64>,
    last_geometry_sig: Option<u64>,
    last_recolor_project: Option<CostumeProject>,
    last_head_shape: Option<crate::project::HeadShapeAdjustments>,
    puppet: Puppet,
    param_index: HashMap<String, usize>,
    custom_atlas_pngs: Vec<Vec<u8>>,
    summary: ModelSummary,
}

impl PreviewSession {
    pub fn open(base_dir: &Path) -> Result<Self, CoreError> {
        let model3_path = find_model3_json(base_dir)?;
        let model3_raw = fs::read_to_string(&model3_path)?;
        let model3_json: serde_json::Value = serde_json::from_str(&model3_raw)?;

        let moc_rel = model3_json
            .get("FileReferences")
            .and_then(|fr| fr.get("Moc"))
            .and_then(|v| v.as_str())
            .unwrap_or("Character.moc3");
        let moc_path = resolve_safe_rel_path(base_dir, moc_rel)?;
        let moc_bytes = fs::read(&moc_path)?;

        let physics_rig = model3_json
            .get("FileReferences")
            .and_then(|fr| fr.get("Physics"))
            .and_then(|v| v.as_str())
            .and_then(|rel| resolve_safe_rel_path(base_dir, rel).ok())
            .and_then(|p| fs::read(p).ok())
            .and_then(|bytes| from_physics3(&bytes).ok());

        let texture_rels: Vec<String> = model3_json
            .get("FileReferences")
            .and_then(|fr| fr.get("Textures"))
            .and_then(|arr| arr.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(ToString::to_string))
                    .collect()
            })
            .unwrap_or_default();

        let mut base_texture_paths = Vec::with_capacity(texture_rels.len());
        for rel in &texture_rels {
            let resolved = resolve_safe_rel_path(base_dir, rel)?;
            base_texture_paths.push(resolved.to_string_lossy().to_string());
        }

        let mut model = from_moc3(&moc_bytes)?;
        model.physics = physics_rig.clone();
        let summary = summarize_model(&model);
        let param_index = model
            .parameters
            .iter()
            .enumerate()
            .map(|(i, p)| (p.id.clone(), i))
            .collect();
        let mut puppet = Puppet::new(model);
        puppet.update();

        Ok(Self {
            base_dir: base_dir.to_path_buf(),
            base_moc3: moc_bytes,
            physics_rig,
            base_texture_paths,
            base_rgba_full_cache: HashMap::new(),
            base_rgba_proxy_cache: HashMap::new(),
            recolored_base_cache: HashMap::new(),
            last_rule_dominant_hsl: HashMap::new(),
            last_recolor_sig: None,
            last_geometry_sig: None,
            last_recolor_project: None,
            last_head_shape: None,
            puppet,
            param_index,
            custom_atlas_pngs: Vec::new(),
            summary,
        })
    }

    pub fn has_physics(&self) -> bool {
        self.puppet.has_physics()
    }

    pub fn summary(&self) -> &ModelSummary {
        &self.summary
    }

    pub fn base_dir(&self) -> &Path {
        &self.base_dir
    }

    pub fn base_texture_paths(&self) -> &[String] {
        &self.base_texture_paths
    }

    pub fn base_texture_count(&self) -> usize {
        self.base_texture_paths.len()
    }

    pub fn recolored_base_rgba(&self, slot: usize) -> Option<&(u32, u32, Vec<u8>)> {
        self.recolored_base_cache.get(&slot)
    }

    pub fn last_rule_dominant_hsl(&self, rule_id: &str) -> Option<(f32, f32, f32)> {
        self.last_rule_dominant_hsl.get(rule_id).copied()
    }

    pub fn custom_atlas_pngs(&self) -> &[Vec<u8>] {
        &self.custom_atlas_pngs
    }

    fn ensure_base_rgba_caches(
        &mut self,
        preview_max_side: Option<u32>,
    ) -> Result<(), CoreError> {
        for (slot, path) in self.base_texture_paths.iter().enumerate() {
            if !self.base_rgba_full_cache.contains_key(&slot) {
                let bytes = fs::read(path)?;
                let img = image::load_from_memory(&bytes)?.to_rgba8();
                let (w, h) = img.dimensions();
                self.base_rgba_full_cache
                    .insert(slot, (w, h, img.into_raw()));
            }
            if let Some(max_side) = preview_max_side.filter(|&m| m > 0) {
                let key = (slot, max_side);
                if !self.base_rgba_proxy_cache.contains_key(&key)
                    && let Some((w, h, raw)) = self.base_rgba_full_cache.get(&slot)
                {
                    if *w > max_side || *h > max_side {
                        if let Some(img) = image::RgbaImage::from_raw(*w, *h, raw.clone()) {
                            let scale =
                                (max_side as f32 / *w as f32).min(max_side as f32 / *h as f32);
                            let nw = ((*w as f32 * scale).round() as u32).max(1);
                            let nh = ((*h as f32 * scale).round() as u32).max(1);
                            let resized = image::imageops::resize(
                                &img,
                                nw,
                                nh,
                                image::imageops::FilterType::Lanczos3,
                            );
                            self.base_rgba_proxy_cache
                                .insert(key, (nw, nh, resized.into_raw()));
                        }
                    } else {
                        self.base_rgba_proxy_cache
                            .insert(key, (*w, *h, raw.clone()));
                    }
                }
            }
        }
        Ok(())
    }

    fn borrowed_base_map(
        &self,
        preview_max_side: Option<u32>,
    ) -> HashMap<usize, &(u32, u32, Vec<u8>)> {
        let mut out = HashMap::with_capacity(self.base_texture_paths.len());
        for slot in 0..self.base_texture_paths.len() {
            if let Some(max_side) = preview_max_side.filter(|&m| m > 0) {
                if let Some(buf) = self.base_rgba_proxy_cache.get(&(slot, max_side)) {
                    out.insert(slot, buf);
                }
            } else if let Some(buf) = self.base_rgba_full_cache.get(&slot) {
                out.insert(slot, buf);
            }
        }
        out
    }

    fn refresh_recolor_cache(
        &mut self,
        project: &CostumeProject,
        preview_max_side: Option<u32>,
    ) -> Result<(), CoreError> {
        let has_enabled = project.recolor_rules.iter().any(|r| r.enabled);
        let sig = crate::recolor::recolor_cache_signature(project, preview_max_side);
        if self.last_recolor_sig == Some(sig) {
            return Ok(());
        }
        if !has_enabled {
            self.recolored_base_cache.clear();
            self.last_rule_dominant_hsl.clear();
            self.last_recolor_sig = Some(sig);
            self.last_recolor_project = Some(project.clone());
            return Ok(());
        }
        self.ensure_base_rgba_caches(preview_max_side)?;
        let base_map = self.borrowed_base_map(preview_max_side);
        let base_model = from_moc3(&self.base_moc3)?;
        let (recolored, dominant) =
            crate::recolor::recolor_textures_rgba_with_stats(&base_model, project, &base_map);
        self.recolored_base_cache = recolored;
        self.last_rule_dominant_hsl = dominant;
        self.last_recolor_sig = Some(sig);
        self.last_recolor_project = Some(project.clone());
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_reference_template(
        &mut self,
        hidden_part_ids: &[String],
        hidden_mesh_ids: &[String],
        out_width: u32,
        out_height: u32,
        zone_width: u32,
        zone_height: u32,
        solid_white_bg: bool,
        use_a_pose: bool,
    ) -> Result<crate::template::RenderedReferenceTemplate, CoreError> {
        self.render_reference_template_with_mode(
            hidden_part_ids,
            hidden_mesh_ids,
            out_width,
            out_height,
            zone_width,
            zone_height,
            solid_white_bg,
            use_a_pose,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_reference_template_with_mode(
        &mut self,
        hidden_part_ids: &[String],
        hidden_mesh_ids: &[String],
        out_width: u32,
        out_height: u32,
        zone_width: u32,
        zone_height: u32,
        solid_white_bg: bool,
        use_a_pose: bool,
        head_only: bool,
    ) -> Result<crate::template::RenderedReferenceTemplate, CoreError> {
        let full_recolor_overrides = if let Some(proj) = self.last_recolor_project.clone()
            && proj.recolor_rules.iter().any(|r| r.enabled)
        {
            self.ensure_base_rgba_caches(None)?;
            let full_map = self.borrowed_base_map(None);
            let base_model = from_moc3(&self.base_moc3)?;
            let (recolored, _) =
                crate::recolor::recolor_textures_rgba_with_stats(&base_model, &proj, &full_map);
            (!recolored.is_empty()).then_some(recolored)
        } else {
            None
        };
        let mut base_model = from_moc3(&self.base_moc3)?;
        if let Some(ref adj) = self.last_head_shape {
            let caps = crate::head_shape::detect_head_shape_capabilities(&base_model);
            crate::head_shape::apply_ear_deformation_with_caps(&mut base_model, adj, &caps);
            crate::head_shape::apply_brow_vertex_offsets_with_caps(&mut base_model, adj, &caps);
        }
        crate::template::render_reference_template_from_model(
            base_model,
            &self.base_texture_paths,
            hidden_part_ids,
            hidden_mesh_ids,
            out_width,
            out_height,
            zone_width,
            zone_height,
            solid_white_bg,
            use_a_pose,
            head_only,
            full_recolor_overrides.as_ref(),
        )
    }

    pub fn apply_project(&mut self, project: &CostumeProject) -> Result<(), CoreError> {
        self.apply_project_with_preview_cap(project, None)
    }

    pub fn apply_project_with_preview_cap(
        &mut self,
        project: &CostumeProject,
        preview_max_side: Option<u32>,
    ) -> Result<(), CoreError> {
        self.last_head_shape = project.head_shape.clone();
        self.refresh_recolor_cache(project, preview_max_side)?;
        let geo_sig = crate::recolor::geometry_cache_signature(project);
        if self.last_geometry_sig == Some(geo_sig) {
            return Ok(());
        }
        let item_rgba = load_project_items_rgba(project)?;
        let mut modified = build_modified_model(
            &self.base_moc3,
            self.base_texture_paths.len().max(1),
            project,
            &item_rgba,
        )?;
        modified.model.physics = merge_physics_rig(
            self.physics_rig.as_ref(),
            &modified.custom_physics_groups,
        );
        self.custom_atlas_pngs = modified.atlas_pages_png;
        self.param_index = modified
            .model
            .parameters
            .iter()
            .enumerate()
            .map(|(i, p)| (p.id.clone(), i))
            .collect();
        self.puppet = Puppet::new(modified.model);
        self.puppet.update();
        self.last_geometry_sig = Some(geo_sig);
        Ok(())
    }

    pub fn evaluate_frame(
        &mut self,
        param_overrides: &HashMap<String, f32>,
        dt_seconds: f32,
    ) -> FramePacket {
        for (i, p) in self.summary.parameters.iter().enumerate() {
            self.puppet.set_value(i, p.default);
        }
        for (pid, &val) in param_overrides {
            if let Some(&idx) = self.param_index.get(pid) {
                self.puppet.set_value(idx, val);
            }
        }
        if dt_seconds > 0.0 && self.puppet.has_physics() {
            self.puppet.step_physics(dt_seconds.clamp(0.001, 0.05));
        }
        self.puppet.update();

        let model = self.puppet.model();
        let canvas = model.canvas;
        let mut drawables = Vec::new();
        let mut needed_masks: std::collections::HashSet<u32> = std::collections::HashSet::new();

        for d in self.puppet.drawables() {
            let Some(geom) = self.puppet.mesh_geometry(d.mesh) else {
                continue;
            };
            if geom.indices.is_empty() || d.opacity <= 0.001 {
                continue;
            }
            let Some(art) = model.art_meshes.get(d.mesh) else {
                continue;
            };
            for &m_idx in &art.masks {
                needed_masks.insert(m_idx);
            }
            let mut flag_bits = 0u32;
            if art.flags & flags::BLEND_ADDITIVE != 0 {
                flag_bits |= 1;
            }
            if art.flags & flags::BLEND_MULTIPLICATIVE != 0 {
                flag_bits |= 2;
            }
            if art.flags & flags::DOUBLE_SIDED != 0 {
                flag_bits |= 4;
            }
            if art.flags & flags::INVERTED_MASK != 0 {
                flag_bits |= 8;
            }
            drawables.push(PreviewDrawable {
                mesh_index: d.mesh as u32,
                texture_index: art.texture,
                flags: flag_bits,
                opacity: d.opacity,
                vertex_count: (geom.positions.len() / 2) as u32,
                index_count: geom.indices.len() as u32,
                mask_indices: art.masks.clone(),
                positions_xy: geom.positions.to_vec(),
                uvs: geom.uvs.to_vec(),
                indices: geom.indices.to_vec(),
            });
        }

        let mut mask_geometries = Vec::with_capacity(needed_masks.len());
        let mut mask_ids: Vec<u32> = needed_masks.into_iter().collect();
        mask_ids.sort_unstable();
        for m_idx in mask_ids {
            let Some(geom) = self.puppet.mesh_geometry(m_idx as usize) else {
                continue;
            };
            if geom.indices.is_empty() {
                continue;
            }
            let Some(art) = model.art_meshes.get(m_idx as usize) else {
                continue;
            };
            mask_geometries.push(PreviewDrawable {
                mesh_index: m_idx,
                texture_index: art.texture,
                flags: 0,
                opacity: 1.0,
                vertex_count: (geom.positions.len() / 2) as u32,
                index_count: geom.indices.len() as u32,
                mask_indices: Vec::new(),
                positions_xy: geom.positions.to_vec(),
                uvs: geom.uvs.to_vec(),
                indices: geom.indices.to_vec(),
            });
        }

        FramePacket {
            canvas_width: canvas.width,
            canvas_height: canvas.height,
            pixels_per_unit: if canvas.pixels_per_unit > 0.0 {
                canvas.pixels_per_unit
            } else {
                1.0
            },
            drawables,
            mask_geometries,
        }
    }
}
