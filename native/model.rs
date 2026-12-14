use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

pub const FORMATS: [&str; 8] = [
    "mp3", "m4a", "aac", "opus", "ogg", "flac", "wav", "original",
];
pub fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}
pub fn id() -> String {
    uuid::Uuid::new_v4().to_string()
}
pub fn default_output() -> PathBuf {
    dirs::audio_dir()
        .or_else(dirs::download_dir)
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/")))
        .join("Pretinho Audio")
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub output_dir: PathBuf,
    pub format: String,
    pub bitrate: u32,
    pub concurrency: usize,
    pub retries: u32,
    pub speed_limit: u32,
    pub cover: bool,
    pub playlist_folders: bool,
    pub numbering: bool,
    pub naming: String,
    pub auto_start: bool,
    pub clipboard: bool,
    pub notifications: bool,
    pub close_to_tray: bool,
    pub subscription_minutes: u32,
    pub theme: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            output_dir: default_output(),
            format: "mp3".into(),
            bitrate: 320,
            concurrency: 1,
            retries: 3,
            speed_limit: 0,
            cover: true,
            playlist_folders: true,
            numbering: true,
            naming: "artist-title".into(),
            auto_start: false,
            clipboard: false,
            notifications: true,
            close_to_tray: true,
            subscription_minutes: 60,
            theme: "dark".into(),
        }
    }
}
impl Settings {
    pub fn validate(&self) -> Result<()> {
        if !FORMATS.contains(&self.format.as_str()) {
            bail!("Formato inválido.");
        }
        if !self.output_dir.is_absolute() {
            bail!("Escolha uma pasta de destino absoluta.");
        }
        if !(64..=320).contains(&self.bitrate)
            || !(1..=4).contains(&self.concurrency)
            || self.retries > 10
            || self.speed_limit > 102400
            || !(15..=10080).contains(&self.subscription_minutes)
        {
            bail!("Confira os limites das preferências.");
        }
        if !["artist-title", "title", "index-title"].contains(&self.naming.as_str())
            || !["dark", "light"].contains(&self.theme.as_str())
        {
            bail!("Preferência inválida.");
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Entry {
    pub media_id: String,
    pub url: String,
    pub local_path: Option<PathBuf>,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playlist: String,
    pub index: u32,
    pub duration: f64,
    pub thumbnail: String,
    pub source: String,
    pub display_title: String,
    pub channel: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Paused,
    Queued,
    Downloading,
    Converting,
    Completed,
    Failed,
    Cancelled,
}
impl Status {
    pub fn active(&self) -> bool {
        matches!(self, Self::Downloading | Self::Converting)
    }
    pub fn label(&self) -> &'static str {
        match self {
            Self::Paused => "Pausada",
            Self::Queued => "Na fila",
            Self::Downloading => "Baixando",
            Self::Converting => "Convertendo",
            Self::Completed => "Concluída",
            Self::Failed => "Falhou",
            Self::Cancelled => "Cancelada",
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Job {
    #[serde(flatten)]
    pub entry: Entry,
    pub id: String,
    pub key: String,
    pub options: Settings,
    pub status: Status,
    pub progress: f32,
    pub message: String,
    pub created_at: String,
    pub completed_at: String,
    pub output_path: PathBuf,
    pub bytes: u64,
    pub downloaded: u64,
    pub speed: f64,
    pub eta: f64,
    pub logs: Vec<String>,
    pub tags: BTreeMap<String, String>,
    pub cover_path: Option<PathBuf>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Subscription {
    pub id: String,
    pub url: String,
    pub title: String,
    pub enabled: bool,
    pub seen: Vec<String>,
    pub checked_at: String,
    pub next_at: String,
    pub error: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct State {
    pub schema: u32,
    pub settings: Settings,
    pub jobs: Vec<Job>,
    pub subscriptions: Vec<Subscription>,
    pub onboarded: bool,
}
impl Default for State {
    fn default() -> Self {
        Self {
            schema: 2,
            settings: Settings::default(),
            jobs: vec![],
            subscriptions: vec![],
            onboarded: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Inspection {
    pub id: String,
    pub url: String,
    pub title: String,
    pub is_playlist: bool,
    pub is_search: bool,
    pub entries: Vec<Entry>,
}

pub fn http_url(raw: &str) -> Result<String> {
    let u = url::Url::parse(raw.trim())
        .map_err(|_| anyhow::anyhow!("Cole um endereço HTTP ou HTTPS válido."))?;
    if !["http", "https"].contains(&u.scheme())
        || !u.username().is_empty()
        || u.password().is_some()
        || u.host_str().is_none()
    {
        bail!("O link deve usar HTTP/HTTPS e não conter credenciais.");
    }
    Ok(u.to_string())
}
pub fn safe_name(value: &str) -> String {
    let mut s: String = value
        .chars()
        .take(110)
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    s = s.trim().trim_end_matches(['.', ' ']).to_string();
    let head = s.split('.').next().unwrap_or("").to_uppercase();
    if ["CON", "PRN", "AUX", "NUL"].contains(&head.as_str())
        || ((head.starts_with("COM") || head.starts_with("LPT"))
            && head.len() == 4
            && head.chars().last().unwrap().is_ascii_digit())
    {
        s.insert(0, '_');
    }
    if s.is_empty() {
        "Sem título".into()
    } else {
        s
    }
}
pub fn local_entry(file: &Path) -> Result<Entry> {
    let ext = file
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if !file.is_absolute()
        || !file.is_file()
        || ![
            "mp3", "mp4", "m4a", "aac", "wav", "flac", "ogg", "opus", "webm", "mkv", "mov", "wma",
            "aiff", "aif", "m4v",
        ]
        .contains(&ext.as_str())
    {
        bail!("Arquivo de áudio/vídeo inválido: {}", file.display());
    }
    Ok(Entry {
        local_path: Some(file.to_path_buf()),
        title: file
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        source: "Arquivo local".into(),
        ..Default::default()
    })
}
pub fn entry_key(entry: &Entry, format: &str) -> String {
    let source = if let Some(p) = &entry.local_path {
        p.to_string_lossy().to_string()
    } else if entry.source.to_lowercase().contains("youtube") && !entry.media_id.is_empty() {
        format!("youtube:{}", entry.media_id)
    } else {
        entry.url.clone()
    };
    format!("{source}|{format}")
}
pub fn normalize(value: &serde_json::Value, playlist: &str, index: usize) -> Option<Entry> {
    let get = |key: &str| {
        value
            .get(key)
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    };
    let source = ["extractor_key", "ie_key", "extractor"]
        .iter()
        .map(|k| get(k))
        .find(|s| !s.is_empty())
        .unwrap_or_else(|| "Web".into());
    let media_id = get("id");
    let mut url = get("webpage_url");
    if url.is_empty() {
        url = get("url");
    }
    if !url.starts_with("http") && source.to_lowercase().contains("youtube") {
        url = format!("https://www.youtube.com/watch?v={media_id}");
    }
    let url = http_url(&url).ok()?;
    let mut title = get("track");
    if title.is_empty() {
        title = get("title");
    }
    if ["[Private video]", "[Deleted video]"].contains(&title.as_str()) {
        return None;
    }
    let mut artist = ["artist", "creator", "uploader", "channel"]
        .iter()
        .map(|k| get(k))
        .find(|s| !s.is_empty())
        .unwrap_or_default();
    if get("track").is_empty()
        && get("artist").is_empty()
        && let Some((a, t)) = title.split_once(" - ")
    {
        artist = a.to_string();
        title = t.to_string();
    }
    if title.is_empty() {
        title = media_id.clone();
    }
    let mut album = get("album");
    if album.is_empty() {
        album = playlist.into();
    }
    Some(Entry {
        media_id,
        url,
        title,
        artist,
        album,
        playlist: playlist.into(),
        index: value
            .get("playlist_index")
            .and_then(|v| v.as_u64())
            .unwrap_or(index as u64) as u32,
        duration: value.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.),
        thumbnail: get("thumbnail"),
        source,
        display_title: get("title"),
        channel: if get("channel").is_empty() {
            get("uploader")
        } else {
            get("channel")
        },
        ..Default::default()
    })
}
