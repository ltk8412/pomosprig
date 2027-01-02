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
/// The name shown to the user. Debug builds differ so that both can run side by side.
pub const APP_NAME: &str = if cfg!(debug_assertions) {
    "PomoSprig Dev"
} else {
    "PomoSprig"
};
/// The desktop application and tray identifier.
pub const APP_ID: &str = if cfg!(debug_assertions) {
    "pomosprig-dev"
} else {
    "pomosprig"
};
/// The XDG directory for the app's files. Debug builds keep all of them in the repository,
/// whatever the environment says, so that they never touch real data.
pub fn app_dir(variable: &str, fallback: &str) -> Result<PathBuf> {
    if cfg!(debug_assertions) {
        return Ok(Path::new(env!("CARGO_MANIFEST_DIR")).join(".dev"));
    }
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
    #[serde(default)]
    pub theme: crate::theme::Theme,
    pub sound: bool,
    pub active_pomodoro_preset: String,
    pub pomodoro_presets: Vec<Profile>,
    pub timer_presets: Vec<Preset>,
}
impl Config {
    fn parse(source: &str) -> Result<Self> {
        let mut cfg: Self =
            serde_path_to_error::deserialize(serde_yaml::Deserializer::from_str(source))?;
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
        // Replace the file a symlink points to. Renaming over the link would detach it.
        let target = fs::canonicalize(&self.path)?;
        let mut file = tempfile::NamedTempFile::new_in(target.parent().unwrap_or(Path::new(".")))?;
        file.write_all(source.as_bytes())?;
        file.as_file().sync_all()?;
        ensure!(
            fs::read_to_string(&target)? == *old,
            "Config changed on disk. Reload before saving."
        );
        file.persist(&target)?;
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
    fn debug_builds_use_the_repository() -> Result<()> {
        let repository = Path::new(env!("CARGO_MANIFEST_DIR"));
        for (variable, fallback) in [
            ("XDG_DATA_HOME", ".local/share"),
            ("XDG_CONFIG_HOME", ".config"),
        ] {
            let dir = app_dir(variable, fallback)?;
            if cfg!(debug_assertions) {
                assert_eq!(dir, repository.join(".dev"));
            } else {
                assert!(dir.ends_with("pomosprig") && !dir.starts_with(repository));
            }
        }
        Ok(())
    }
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
    #[cfg(unix)]
    #[test]
    fn saving_keeps_symlinked_config() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let dotfiles = dir.path().join("dotfiles");
        let config = dir.path().join("config");
        fs::create_dir_all(&dotfiles)?;
        fs::create_dir_all(&config)?;
        let real = dotfiles.join("pomosprig.yaml");
        fs::write(&real, DEFAULT)?;
        let link = config.join("config.yaml");
        std::os::unix::fs::symlink("../dotfiles/pomosprig.yaml", &link)?;
        let (mut settings, error) = Settings::open(link.clone());
        assert!(error.is_none());
        settings.sound()?;
        settings.select("Deep work")?;
        assert!(link.is_symlink());
        assert_eq!(
            fs::read_to_string(&real)?,
            DEFAULT
                .replace("sound: true", "sound: false")
                .replace("preset: Default", "preset: \"Deep work\"")
        );
        fs::write(&real, DEFAULT)?;
        assert!(settings.sound().is_err());
        assert_eq!(fs::read_to_string(&real)?, DEFAULT);
        Ok(())
    }
    #[test]
    fn inaccessible_config_uses_temporary_defaults() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let file = dir.path().join("file");
        fs::write(&file, "keep")?;
        // The first parent cannot be created. The second path cannot be read as a file.
        for path in [file.join("config.yaml"), dir.path().to_owned()] {
            let (mut settings, error) = Settings::open(path.clone());
            let error = error.unwrap();
            assert!(error.contains(&path.display().to_string()), "{error}");
            assert!(error.contains("temporary defaults"), "{error}");
            assert_eq!(settings.config, Config::parse(DEFAULT)?);
            settings.sound()?;
            assert!(!settings.config.sound);
        }
        assert_eq!(fs::read_to_string(&file)?, "keep");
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

#[cfg(test)]
mod theme_tests {
    use super::*;
    use crate::theme::{Color, Palette};
    const BASE: &str = "theme: { base: black }";
    #[test]
    fn inherits_black_and_preserves_comments() -> Result<()> {
        let without = DEFAULT.replace(BASE, "");
        let black = Palette::default();
        assert_eq!(black.background, Color(0));
        assert_eq!(Config::parse(&without)?.theme.colors, black);
        assert_eq!(Config::parse(DEFAULT)?.theme.colors, black);
        let yaml = DEFAULT.replace(
            BASE,
            "theme:\n  colors:\n    primary_background: '#aAbBcC' # accent",
        );
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("config.yaml");
        fs::write(&path, &yaml)?;
        let (mut settings, error) = Settings::open(path.clone());
        assert!(error.is_none());
        let expected = Palette {
            primary_background: Color(0xaabbcc),
            ..black
        };
        assert_eq!(settings.config.theme.colors, expected);
        settings.sound()?;
        assert_eq!(
            fs::read_to_string(&path)?,
            yaml.replace("sound: true", "sound: false")
        );
        for (invalid, field) in [
            ("base: light", "base"),
            ("colors: { typo: '#121212' }", "typo"),
            ("colors: { text: '#abcd' }", "text"),
            ("colors: { surface: '#0011gg' }", "surface"),
        ] {
            fs::write(
                &path,
                DEFAULT.replace(BASE, &format!("theme: {{ {invalid} }}")),
            )?;
            let message = format!("{:#}", settings.reload().unwrap_err());
            assert!(
                message.contains("theme") && message.contains(field),
                "{message}"
            );
            assert_eq!(settings.config.theme.colors, expected);
        }
        Ok(())
    }
    #[test]
    fn enabled_text_contrast() {
        fn luminance(color: Color) -> f64 {
            let channel = |shift: u32| {
                let x = f64::from((color.0 >> shift) & 255) / 255.;
                if x <= 0.04045 {
                    x / 12.92
                } else {
                    ((x + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
        }
        let p = Palette::default();
        for (fg, bg) in [
            (p.text, p.background),
            (p.text, p.surface),
            (p.muted_text, p.background),
            (p.muted_text, p.surface),
            (p.control_text, p.control_background),
            (p.control_text, p.control_hover),
            (p.primary_text, p.primary_background),
            (p.primary_text, p.primary_hover),
            (p.error_text, p.background),
            // The focus ring is drawn outside a background-colored gap.
            (p.focus_ring, p.background),
        ] {
            let (a, b) = (luminance(fg), luminance(bg));
            assert!(
                (a.max(b) + 0.05) / (a.min(b) + 0.05) >= 4.5,
                "{fg:?} on {bg:?}"
            );
        }
    }
}
