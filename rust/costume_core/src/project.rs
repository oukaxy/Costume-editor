use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AttachTarget {
    Head,
    HeadWithBody,
    Body,
    BodyWithArms,
    Neck,
    ArmL,
    ArmR,
    HandL,
    HandR,
    Leg,
    LegL,
    LegR,
    BrowL,
    BrowR,
    Root,
    Custom,
}

impl Default for AttachTarget {
    fn default() -> Self {
        Self::Body
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MeshPreset {
    Light,
    Standard,
    Dense,
}

impl Default for MeshPreset {
    fn default() -> Self {
        Self::Standard
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ItemBlendMode {
    Normal,
    Add,
    Multiply,
}

impl Default for ItemBlendMode {
    fn default() -> Self {
        Self::Normal
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum DrawAnchorSide {
    Before,
    After,
    Exact,
}

impl Default for DrawAnchorSide {
    fn default() -> Self {
        Self::After
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DrawOrderAnchor {
    pub side: DrawAnchorSide,
    #[serde(default)]
    pub part_id: Option<String>,
    #[serde(default = "default_draw_order")]
    pub value: f32,
}

impl Default for DrawOrderAnchor {
    fn default() -> Self {
        Self {
            side: DrawAnchorSide::After,
            part_id: Some("PartUpperBody".to_string()),
            value: 520.0,
        }
    }
}

fn default_draw_order() -> f32 {
    500.0
}

fn default_half() -> f32 {
    0.5
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemTransform {
    #[serde(default)]
    pub center_x: f32,
    #[serde(default)]
    pub center_y: f32,
    #[serde(default = "default_one")]
    pub scale_x: f32,
    #[serde(default = "default_one")]
    pub scale_y: f32,
    #[serde(default)]
    pub rotation_deg: f32,
    #[serde(default = "default_half")]
    pub pivot_x: f32,
    #[serde(default = "default_half")]
    pub pivot_y: f32,
}

impl Default for ItemTransform {
    fn default() -> Self {
        Self {
            center_x: 0.0,
            center_y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation_deg: 0.0,
            pivot_x: 0.5,
            pivot_y: 0.5,
        }
    }
}

fn default_one() -> f32 {
    1.0
}

fn default_true() -> bool {
    true
}

fn default_atlas_max() -> u32 {
    2048
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PhysicsSwayPreset {
    None,
    Light,
    Medium,
    Strong,
}

impl Default for PhysicsSwayPreset {
    fn default() -> Self {
        Self::None
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CostumeItem {
    pub id: String,
    pub name: String,
    pub source_png_path: String,
    #[serde(default = "default_true")]
    pub visible: bool,
    #[serde(default)]
    pub transform: ItemTransform,
    #[serde(default)]
    pub attach_target: AttachTarget,
    #[serde(default)]
    pub target_deformer_id: Option<String>,
    #[serde(default)]
    pub mesh_preset: MeshPreset,
    #[serde(default)]
    pub draw_order_anchor: DrawOrderAnchor,
    #[serde(default = "default_one")]
    pub opacity: f32,
    #[serde(default)]
    pub blend_mode: ItemBlendMode,
    #[serde(default)]
    pub mirror_x: bool,
    #[serde(default)]
    pub follow_visibility_id: Option<String>,
    #[serde(default)]
    pub invert_follow_visibility: bool,
    #[serde(default)]
    pub hide_on_motion_param_ids: Vec<String>,
    #[serde(default = "default_hide_motion_threshold")]
    pub hide_on_motion_threshold: f32,
    #[serde(default)]
    pub physics_sway: PhysicsSwayPreset,
}

fn default_hide_motion_threshold() -> f32 {
    0.18
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RecolorPresetKind {
    Hair,
    EyesBoth,
    EyeLeftScreen,
    EyeRightScreen,
    Brows,
    Skin,
    Custom,
}

impl Default for RecolorPresetKind {
    fn default() -> Self {
        Self::Custom
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RecolorMode {
    Shift,
    Colorize,
}

impl Default for RecolorMode {
    fn default() -> Self {
        Self::Shift
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ScreenSide {
    LeftScreen,
    RightScreen,
}

fn default_one_u32() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecolorRule {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub preset_kind: RecolorPresetKind,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub target_part_ids: Vec<String>,
    #[serde(default)]
    pub target_mesh_ids: Vec<String>,
    #[serde(default)]
    pub excluded_mesh_ids: Vec<String>,
    #[serde(default)]
    pub side_filter: Option<ScreenSide>,
    #[serde(default)]
    pub mode: RecolorMode,
    #[serde(default)]
    pub hue_shift_deg: f32,
    #[serde(default)]
    pub target_hue_deg: f32,
    #[serde(default = "default_half")]
    pub target_saturation: f32,
    #[serde(default = "default_one")]
    pub saturation_scale: f32,
    #[serde(default)]
    pub lightness_shift: f32,
    #[serde(default)]
    pub min_saturation: f32,
    #[serde(default)]
    pub min_lightness: f32,
    #[serde(default = "default_one")]
    pub max_lightness: f32,
    #[serde(default = "default_one_u32")]
    pub edge_expand_px: u32,
    #[serde(default = "default_true")]
    pub protect_shared_uv: bool,
    #[serde(default)]
    pub linked_to_rule_id: Option<String>,
}

impl RecolorRule {
    pub fn preset_defaults(kind: RecolorPresetKind) -> Self {
        let (id, label, mode, min_sat, min_light, max_light) = match kind {
            RecolorPresetKind::Hair => ("hair", "Rambut", RecolorMode::Shift, 0.05, 0.08, 0.94),
            RecolorPresetKind::EyesBoth => {
                ("eyes_both", "Mata", RecolorMode::Shift, 0.14, 0.06, 0.92)
            }
            RecolorPresetKind::EyeLeftScreen => (
                "eye_left_screen",
                "Mata Kiri Layar",
                RecolorMode::Shift,
                0.14,
                0.06,
                0.92,
            ),
            RecolorPresetKind::EyeRightScreen => (
                "eye_right_screen",
                "Mata Kanan Layar",
                RecolorMode::Shift,
                0.14,
                0.06,
                0.92,
            ),
            RecolorPresetKind::Brows => ("brows", "Alis", RecolorMode::Shift, 0.0, 0.0, 0.95),
            RecolorPresetKind::Skin => ("skin", "Kulit", RecolorMode::Shift, 0.04, 0.12, 0.97),
            RecolorPresetKind::Custom => ("custom", "Kustom", RecolorMode::Shift, 0.0, 0.0, 1.0),
        };
        Self {
            id: id.to_string(),
            label: label.to_string(),
            preset_kind: kind,
            enabled: true,
            target_part_ids: Vec::new(),
            target_mesh_ids: Vec::new(),
            excluded_mesh_ids: Vec::new(),
            side_filter: None,
            mode,
            hue_shift_deg: 0.0,
            target_hue_deg: 0.0,
            target_saturation: 0.5,
            saturation_scale: 1.0,
            lightness_shift: 0.0,
            min_saturation: min_sat,
            min_lightness: min_light,
            max_lightness: max_light,
            edge_expand_px: 1,
            protect_shared_uv: true,
            linked_to_rule_id: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EarShapePreset {
    #[default]
    None,
    ElfPointed,
    LongElf,
    RoundSmall,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HeadShapeAdjustments {
    #[serde(default)]
    pub ear_preset: EarShapePreset,
    #[serde(default = "default_one")]
    pub ear_scale_x: f32,
    #[serde(default = "default_one")]
    pub ear_scale_y: f32,
    #[serde(default)]
    pub ear_tip_pull: f32,
    #[serde(default)]
    pub ear_angle_deg: f32,
    #[serde(default)]
    pub brow_offset_y: f32,
    #[serde(default)]
    pub brow_angle_deg: f32,
    #[serde(default = "default_one")]
    pub brow_thickness_scale: f32,
}

impl Default for HeadShapeAdjustments {
    fn default() -> Self {
        Self {
            ear_preset: EarShapePreset::None,
            ear_scale_x: 1.0,
            ear_scale_y: 1.0,
            ear_tip_pull: 0.0,
            ear_angle_deg: 0.0,
            brow_offset_y: 0.0,
            brow_angle_deg: 0.0,
            brow_thickness_scale: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CostumeProject {
    pub id: String,
    pub name: String,
    pub base_model_dir: String,
    #[serde(default)]
    pub hidden_part_ids: Vec<String>,
    #[serde(default)]
    pub hidden_mesh_ids: Vec<String>,
    #[serde(default)]
    pub custom_items: Vec<CostumeItem>,
    #[serde(default)]
    pub recolor_rules: Vec<RecolorRule>,
    #[serde(default)]
    pub head_shape: Option<HeadShapeAdjustments>,
    #[serde(default = "default_atlas_max")]
    pub max_atlas_size: u32,
    #[serde(default)]
    pub updated_at_epoch_ms: u64,
}
