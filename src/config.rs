use crate::profile::Profile;
use anyhow::{Context, Result, bail, ensure};
use serde::Deserialize;
use std::{
    collections::HashSet,
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::Duration,
};

pub const DEFAULT: &str = include_str!("default.yaml");
pub fn app_dir(variable: &str, fallback: &str) -> Result<PathBuf> {
    resolve_dir(
        std::env::var_os(variable).map(PathBuf::from),
        std::env::var_os("HOME").map(PathBuf::from),
        fallback,
    )
    .with_context(|| format!("Set HOME or {variable}"))
}
fn resolve_dir(xdg: Option<PathBuf>, home: Option<PathBuf>, fallback: &str) -> Option<PathBuf> {
    let base = xdg
        .filter(|p| p.is_absolute())
        .or_else(|| home.filter(|p| p.is_absolute()).map(|p| p.join(fallback)))?;
    Some(base.join("pomosprig"))
}
pub fn duration(value: &str) -> Result<Duration> {
    let (m, s) = value
        .split_once(':')
        .context("Use minutes:seconds, for example 03:30")?;
    ensure!(
        !m.is_empty()
            && m.bytes().all(|b| b.is_ascii_digit())
            && s.len() == 2
            && s.bytes().all(|b| b.is_ascii_digit()),
        "Use minutes:seconds, for example 03:30"
    );
    let seconds: u64 = s.parse()?;
    ensure!(seconds < 60, "Seconds must be between 00 and 59");
    let total = m
        .parse::<u64>()?
        .checked_mul(60)
        .and_then(|n| n.checked_add(seconds))
        .filter(|n| *n <= i64::MAX as u64)
        .context("Duration too large")?;
    ensure!(total > 0, "Enter a positive duration");
    Ok(Duration::from_secs(total))
}
pub fn display(seconds: u64) -> String {
    format!("{:02}:{:02}", seconds / 60, seconds % 60)
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Preset {
    pub name: String,
    #[serde(deserialize_with = "countdown_time")]
    pub time: Duration,
}
fn countdown_time<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Duration, D::Error> {
    duration(&String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
}
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Config {
    pub sound: bool,
    pub active_pomodoro_preset: String,
    pub pomodoro_presets: Vec<Profile>,
    pub timer_presets: Vec<Preset>,
}
impl Config {
    fn parse(source: &str) -> Result<Self> {
        let mut cfg: Self = serde_yaml::from_str(source)?;
        ensure!(
            !cfg.pomodoro_presets.is_empty() && !cfg.timer_presets.is_empty(),
            "Each preset list needs at least one entry"
        );
        for names in [
            cfg.pomodoro_presets
                .iter_mut()
                .map(|p| &mut p.name)
                .collect::<Vec<_>>(),
            cfg.timer_presets.iter_mut().map(|p| &mut p.name).collect(),
        ] {
            let mut seen = HashSet::new();
            for name in names {
                *name = name.trim().to_owned();
                ensure!(
                    !name.is_empty() && seen.insert(name.to_lowercase()),
                    "Blank or duplicate preset name: {name}"
                );
            }
        }
        let active = cfg
            .pomodoro_presets
            .iter()
            .find(|p| p.name.to_lowercase() == cfg.active_pomodoro_preset.trim().to_lowercase())
            .context("Unknown active_pomodoro_preset")?;
        cfg.active_pomodoro_preset = active.name.clone();
        Ok(cfg)
    }
    pub fn active(&self) -> &Profile {
        self.pomodoro_presets
            .iter()
            .find(|p| p.name == self.active_pomodoro_preset)
            .unwrap()
    }
}
pub struct Settings {
    pub config: Config,
    path: PathBuf,
    source: Option<String>,
}
impl Settings {
    pub fn open(path: PathBuf) -> (Self, Option<String>) {
        let mut settings = Self {
            config: Config::parse(DEFAULT).unwrap(),
            path,
            source: None,
        };
        let result = (|| -> Result<()> {
            if !settings.path.try_exists()? {
                let dir = settings.path.parent().context("Missing config directory")?;
                fs::create_dir_all(dir)?;
                let mut file = tempfile::NamedTempFile::new_in(dir)?;
                file.write_all(DEFAULT.as_bytes())?;
                file.persist_noclobber(&settings.path)?;
            }
            settings.reload()
        })();
        let error = result.err().map(|e| {
            format!(
                "{}: {e:#}. Using temporary defaults.",
                settings.path.display()
            )
        });
        (settings, error)
    }
    pub fn reload(&mut self) -> Result<()> {
        let source =
            fs::read_to_string(&self.path).with_context(|| self.path.display().to_string())?;
        let config = Config::parse(&source).with_context(|| self.path.display().to_string())?;
        self.source = Some(source);
        self.config = config;
        Ok(())
    }
    pub fn select(&mut self, name: &str) -> Result<()> {
        ensure!(
            self.config.pomodoro_presets.iter().any(|p| p.name == name),
            "Unknown Pomodoro preset"
        );
        let mut next = self.config.clone();
        next.active_pomodoro_preset = name.to_owned();
        self.save(
            "active_pomodoro_preset",
            &serde_json::to_string(name)?,
            next,
        )
    }
    pub fn sound(&mut self) -> Result<()> {
        let mut next = self.config.clone();
        next.sound = !next.sound;
        self.save("sound", &next.sound.to_string(), next)
    }
    fn save(&mut self, key: &str, value: &str, next: Config) -> Result<()> {
        let Some(old) = &self.source else {
            self.config = next;
            return Ok(());
        };
        let source = replace_setting(old, key, value)?;
        ensure!(
            Config::parse(&source)? == next,
            "Could not update {key} in {}",
            self.path.display()
        );
        let mut file =
            tempfile::NamedTempFile::new_in(self.path.parent().unwrap_or(Path::new(".")))?;
        file.write_all(source.as_bytes())?;
        file.as_file().sync_all()?;
        ensure!(
            fs::read_to_string(&self.path)? == *old,
            "Config changed on disk. Reload before saving."
        );
        file.persist(&self.path)?;
        self.source = Some(source);
        self.config = next;
        Ok(())
    }
}

// Locate a top-level scalar through YAML events. Replace only its source span
// so that layout, inline comments, nested keys and other user content survive.
fn replace_setting(source: &str, key: &str, value: &str) -> Result<String> {
    use saphyr_parser::{Event, Parser};
    let mut depth = 0;
    let mut expecting_key = true;
    let mut selected = false;
    for item in Parser::new_from_str(source) {
        let (event, span) = item?;
        match event {
            Event::MappingStart(..) | Event::SequenceStart(..) => {
                if depth == 1 {
                    expecting_key = !expecting_key;
                }
                depth += 1;
            }
            Event::MappingEnd | Event::SequenceEnd => depth -= 1,
            Event::Scalar(..) | Event::Alias(_) if depth == 1 => {
                if expecting_key {
                    selected = matches!(event,Event::Scalar(ref name,..) if name==key);
                } else if selected {
                    let mut chars = source.char_indices();
                    let start = chars
                        .nth(span.start.index())
                        .context("Missing setting value")?
                        .0;
                    let original = source[start..]
                        .chars()
                        .take(span.end.index() - span.start.index())
                        .collect::<String>();
                    let mut edited = source.to_owned();
                    edited.replace_range(start..start + original.trim_end().len(), value);
                    return Ok(edited);
                }
                expecting_key = !expecting_key;
            }
            _ => {}
        }
    }
    bail!("Missing config setting {key}")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn xdg_config_path() {
        let home = Some(PathBuf::from("/home/test"));
        for value in [None, Some(""), Some("relative")] {
            assert_eq!(
                resolve_dir(value.map(PathBuf::from), home.clone(), ".config"),
                Some(PathBuf::from("/home/test/.config/pomosprig"))
            );
        }
        assert_eq!(
            resolve_dir(Some("/custom".into()), None, ".config"),
            Some("/custom/pomosprig".into())
        );
    }
    #[test]
    fn changes_preserve_document_and_detect_external_edits() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("config.yaml");
        let original = format!(
            "# trà 🍅\n{}",
            DEFAULT
                .replace("sound: true", "'sound': true  # keep")
                .replace("Deep work", "\"Cà # phê\"")
        );
        fs::write(&path, &original)?;
        let (mut settings, error) = Settings::open(path.clone());
        assert!(error.is_none());
        settings.select("Cà # phê")?;
        settings.sound()?;
        let expected = original
            .replace("'sound': true", "'sound': false")
            .replace("preset: Default", "preset: \"Cà # phê\"");
        assert_eq!(fs::read_to_string(&path)?, expected);
        let (settings_again, error) = Settings::open(path.clone());
        assert!(error.is_none());
        assert!(!settings_again.config.sound);
        assert_eq!(settings_again.config.active().name, "Cà # phê");
        fs::write(&path, format!("# edited\n{expected}"))?;
        assert!(settings.sound().is_err());
        settings.reload()?;
        settings.sound()?;
        Ok(())
    }
    #[test]
    fn defaults_validation_and_fallback() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("nested/config.yaml");
        let (settings, error) = Settings::open(path.clone());
        assert!(error.is_none());
        assert_eq!(fs::read_to_string(&path)?, DEFAULT);
        assert_eq!(settings.config.active(), &Profile::default());
        for bad in [
            DEFAULT.replace("preset: Default", "preset: Missing"),
            DEFAULT.replace("Deep work", " default "),
            DEFAULT.replace("focus_minutes: 25", "focus_minutes: 0"),
            DEFAULT.replace("03:30", "03:99"),
            DEFAULT.replace("Stretch", "Tea"),
        ] {
            fs::write(&path, &bad)?;
            let (mut settings, error) = Settings::open(path.clone());
            assert!(error.unwrap().contains("config.yaml"));
            settings.sound()?;
            assert_eq!(fs::read_to_string(&path)?, bad);
        }
        for bad in [
            "00:00",
            "+1:02",
            "1:2",
            "1:60",
            ":00",
            "-3:01",
            "9223372036854775807:00",
            "1.5:00",
        ] {
            assert!(duration(bad).is_err(), "{bad}");
        }
        for (s, n) in [("0:01", 1), ("03:30", 210), ("120:00", 7200)] {
            assert_eq!(duration(s)?.as_secs(), n);
        }
        Ok(())
    }
}
