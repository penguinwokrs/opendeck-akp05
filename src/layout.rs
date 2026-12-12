use mirajazz::types::{ImageMirroring, ImageMode, ImageRotation};
use openaction::OpenActionResult;
use serde::Serialize;

use crate::mappings::{COL_COUNT, DEVICE_TYPE, ENCODER_COUNT, Kind, ROW_COUNT};

pub const DEVICE_LAYOUT_VERSION: u8 = 1;

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLayout {
    pub canvas: DeviceLayoutCanvas,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub surfaces: Vec<DeviceLayoutSurface>,
    pub controls: Vec<DeviceLayoutControl>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLayoutCanvas {
    pub width: u16,
    pub height: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceLayoutSurface {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<DeviceLayoutSurfaceKind>,
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pixel_width: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pixel_height: Option<u16>,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub enum DeviceLayoutSurfaceKind {
    #[serde(rename = "display")]
    Display,
    #[serde(rename = "touchstrip")]
    TouchStrip,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "shape", rename_all = "camelCase")]
pub enum DeviceLayoutControl {
    #[serde(rename_all = "camelCase")]
    Rect {
        controller: String,
        position: u8,
        x: u16,
        y: u16,
        width: u16,
        height: u16,
        #[serde(skip_serializing_if = "Option::is_none")]
        pixel_width: Option<u16>,
        #[serde(skip_serializing_if = "Option::is_none")]
        pixel_height: Option<u16>,
        #[serde(skip_serializing_if = "Option::is_none")]
        surface: Option<String>,
    },
}

#[derive(Serialize)]
struct RegisterDeviceEvent<'a> {
    event: &'static str,
    payload: RegisterDevicePayload<'a>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCapabilities {
    pub batch_images: bool,
    pub binary_batch: bool,
    pub hardware_background_layer: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key_rotation: Option<u16>,
}

pub fn device_capabilities(kind: &Kind) -> DeviceCapabilities {
    let fmt = kind.image_format();
    let key_rotation =
        if matches!(fmt.mode, ImageMode::JPEG) && matches!(fmt.mirror, ImageMirroring::None) {
            Some(match fmt.rotation {
                ImageRotation::Rot0 => 0,
                ImageRotation::Rot90 => 90,
                ImageRotation::Rot180 => 180,
                ImageRotation::Rot270 => 270,
            })
        } else {
            None
        };
    DeviceCapabilities {
        batch_images: true,
        binary_batch: true,
        hardware_background_layer: matches!(kind, Kind::N4Pro | Kind::N4ProE),
        key_rotation,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RegisterDevicePayload<'a> {
    id: &'a str,
    name: &'a str,
    rows: u8,
    columns: u8,
    encoders: u8,
    r#type: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    layout_version: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    layout: Option<DeviceLayout>,
    #[serde(skip_serializing_if = "Option::is_none")]
    capabilities: Option<DeviceCapabilities>,
}

/// Builds the physical 800x480 panel layout for N4 / AKP05-family devices.
///
/// Panel geometry:
/// - Overall display canvas: 800x480 px
/// - Upper key grid surface: 800x320 px containing 2x5 112x112 LCD keys
///   (horizontal margin/gap = 40 px, vertical margin/gap = 32 px)
/// - Lower touch strip surface: 800x160 px starting at y = 320 px
///   (rows 320..479 are the 160-row strip area of the 800x480 panel)
///   divided into 4 contiguous 200x160 encoder display segments.
pub fn device_layout(kind: &Kind) -> DeviceLayout {
    let key_size = kind.image_format().size;
    let key_px_w = key_size.0 as u16;
    let key_px_h = key_size.1 as u16;
    let (strip_y, strip_h, enc_px_h) = match kind {
        Kind::VsdN4Pro | Kind::N4ProE | Kind::N4Pro => (320u16, 160u16, 160u16),
        _ => (344u16, 128u16, 128u16),
    };

    let mut controls = Vec::with_capacity(ROW_COUNT * COL_COUNT + ENCODER_COUNT);
    for row in 0..ROW_COUNT {
        for col in 0..COL_COUNT {
            controls.push(DeviceLayoutControl::Rect {
                controller: "Keypad".to_owned(),
                position: (row * COL_COUNT + col) as u8,
                x: 40 + (col as u16) * 152,
                y: 32 + (row as u16) * 144,
                width: 112,
                height: 112,
                pixel_width: Some(key_px_w),
                pixel_height: Some(key_px_h),
                surface: Some("keys".to_owned()),
            });
        }
    }

    for enc in 0..ENCODER_COUNT {
        controls.push(DeviceLayoutControl::Rect {
            controller: "Encoder".to_owned(),
            position: enc as u8,
            x: (enc as u16) * 200,
            y: strip_y,
            width: 200,
            height: strip_h,
            pixel_width: Some(200),
            pixel_height: Some(enc_px_h),
            surface: Some("touchstrip".to_owned()),
        });
    }

    DeviceLayout {
        canvas: DeviceLayoutCanvas {
            width: 800,
            height: 480,
            unit: Some("px".to_owned()),
        },
        surfaces: vec![
            DeviceLayoutSurface {
                id: "keys".to_owned(),
                kind: Some(DeviceLayoutSurfaceKind::Display),
                x: 0,
                y: 0,
                width: 800,
                height: 320,
                pixel_width: Some(800),
                pixel_height: Some(320),
            },
            DeviceLayoutSurface {
                id: "touchstrip".to_owned(),
                kind: Some(DeviceLayoutSurfaceKind::TouchStrip),
                x: 0,
                y: strip_y,
                width: 800,
                height: strip_h,
                pixel_width: Some(800),
                pixel_height: Some(strip_h),
            },
        ],
        controls,
    }
}

pub async fn register_device(id: &str, kind: &Kind) -> OpenActionResult<()> {
    let name = kind.human_name();
    let event = RegisterDeviceEvent {
        event: "registerDevice",
        payload: RegisterDevicePayload {
            id,
            name: &name,
            rows: ROW_COUNT as u8,
            columns: COL_COUNT as u8,
            encoders: ENCODER_COUNT as u8,
            r#type: DEVICE_TYPE,
            layout_version: Some(DEVICE_LAYOUT_VERSION),
            layout: Some(device_layout(kind)),
            capabilities: Some(device_capabilities(kind)),
        },
    };
    openaction::send_arbitrary_json(event).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn n4_pro_e_layout_fits_800x480_panel_symmetrically() {
        let layout = device_layout(&Kind::N4ProE);
        assert_eq!(layout.canvas.width, 800);
        assert_eq!(layout.canvas.height, 480);
        assert_eq!(layout.surfaces.len(), 2);
        assert_eq!(layout.controls.len(), 14);

        let keys: Vec<_> = layout
            .controls
            .iter()
            .filter(|c| matches!(c, DeviceLayoutControl::Rect { controller, .. } if controller == "Keypad"))
            .collect();
        assert_eq!(keys.len(), 10);

        // First key at (40, 32), last key bottom-right at (760, 288) -> 40px horizontal, 32px vertical symmetry.
        match keys[0] {
            DeviceLayoutControl::Rect {
                x,
                y,
                width,
                height,
                ..
            } => {
                assert_eq!((*x, *y, *width, *height), (40, 32, 112, 112));
            }
        }
        match keys[9] {
            DeviceLayoutControl::Rect {
                x,
                y,
                width,
                height,
                ..
            } => {
                assert_eq!((*x + *width, *y + *height), (760, 288));
            }
        }

        let encoders: Vec<_> = layout
            .controls
            .iter()
            .filter(|c| matches!(c, DeviceLayoutControl::Rect { controller, .. } if controller == "Encoder"))
            .collect();
        assert_eq!(encoders.len(), 4);
        match encoders[3] {
            DeviceLayoutControl::Rect {
                x,
                y,
                width,
                height,
                pixel_width,
                pixel_height,
                ..
            } => {
                assert_eq!((*x, *y, *width, *height), (600, 320, 200, 160));
                assert_eq!((*pixel_width, *pixel_height), (Some(200), Some(160)));
            }
        }
    }

    #[test]
    fn advertises_binary_batch_and_key_rotation_for_n4_pro_e() {
        let caps = device_capabilities(&Kind::N4ProE);
        assert!(caps.batch_images);
        assert!(caps.binary_batch);
        assert!(caps.hardware_background_layer);
        assert_eq!(caps.key_rotation, Some(180));
    }
}
