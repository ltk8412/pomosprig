use anyhow::{Result, ensure};
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub id: Option<i64>,
    pub name: String,
    pub focus: u32,
    pub short: u32,
    pub long: u32,
    pub breaks: u32,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            id: None,
            name: "Default".into(),
            focus: 25,
            short: 5,
            long: 15,
            breaks: 3,
        }
    }
}
impl Profile {
    pub fn validate(&self) -> Result<()> {
        ensure!(!self.name.trim().is_empty(), "Enter a profile name");
        ensure!(self.focus > 0, "Focus must be at least one minute");
        ensure!(self.short > 0, "Short break must be at least one minute");
        ensure!(self.long > 0, "Long break must be at least one minute");
        Ok(())
    }
}
