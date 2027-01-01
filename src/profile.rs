use serde::{Deserialize, Deserializer};
use std::time::Duration;
fn minutes<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Duration, D::Error> {
    let value = u32::deserialize(deserializer)?;
    if value == 0 {
        return Err(serde::de::Error::custom(
            "Duration must be at least one minute",
        ));
    }
    Ok(Duration::from_secs(u64::from(value) * 60))
}
#[derive(serde::Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    #[serde(rename = "focus_minutes", deserialize_with = "minutes")]
    pub focus: Duration,
    #[serde(rename = "short_break_minutes", deserialize_with = "minutes")]
    pub short: Duration,
    #[serde(rename = "long_break_minutes", deserialize_with = "minutes")]
    pub long: Duration,
    #[serde(rename = "short_breaks_before_long")]
    pub breaks: u32,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            name: "Default".into(),
            focus: Duration::from_secs(25 * 60),
            short: Duration::from_secs(5 * 60),
            long: Duration::from_secs(15 * 60),
            breaks: 3,
        }
    }
}
