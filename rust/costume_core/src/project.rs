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
    #[serde(default = "default_atlas_max")]
    pub max_atlas_size: u32,
    #[serde(default)]
    pub updated_at_epoch_ms: u64,
}
