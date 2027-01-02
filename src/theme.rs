use serde::{Deserialize, Deserializer, de::Error};

// Keep config parsing independent of the desktop color representation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Color(pub u32);

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let digits = text
            .strip_prefix('#')
            .filter(|s| s.len() == 6 && s.bytes().all(|c| c.is_ascii_hexdigit()))
            .ok_or_else(|| {
                D::Error::custom("expected a quoted six-digit RGB color such as \"#91E6B5\"")
            })?;
        Ok(Self(
            u32::from_str_radix(digits, 16).map_err(D::Error::custom)?,
        ))
    }
}

#[derive(Default, Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Base {
    #[default]
    Black,
}

#[derive(Default, Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Theme {
    pub base: Base,
    pub colors: Palette,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Palette {
    pub background: Color,
    pub surface: Color,
    pub text: Color,
    pub muted_text: Color,
    pub border: Color,
    pub control_background: Color,
    pub control_text: Color,
    pub control_hover: Color,
    pub primary_background: Color,
    pub primary_text: Color,
    pub primary_hover: Color,
    pub disabled_background: Color,
    pub disabled_text: Color,
    pub focus_ring: Color,
    pub error_text: Color,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            background: Color(0x000000),
            surface: Color(0x181818),
            text: Color(0xF5F5F5),
            muted_text: Color(0xB8B8B8),
            border: Color(0x808080),
            control_background: Color(0x282828),
            control_text: Color(0xF5F5F5),
            control_hover: Color(0x404040),
            primary_background: Color(0x91E6B5),
            primary_text: Color(0x102219),
            primary_hover: Color(0xABF2C9),
            disabled_background: Color(0x202020),
            disabled_text: Color(0x999999),
            focus_ring: Color(0x99CFFF),
            error_text: Color(0xFF9999),
        }
    }
}
