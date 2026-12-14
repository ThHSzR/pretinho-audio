use crate::model::{Inspection, http_url, id, normalize};
use anyhow::{Result, bail, ensure};
use std::collections::HashSet;

#[derive(Debug, PartialEq, Eq)]
pub enum Input {
    Links(Vec<String>),
    Search(String),
}

pub fn parse_input(raw: &str) -> Result<Input> {
    let input = raw.trim();
    ensure!(
        !input.is_empty(),
        "Cole um link ou digite o nome de uma música."
    );
    ensure!(input.len() <= 32768, "O texto informado é muito longo.");
    let words: Vec<&str> = input.split_whitespace().collect();
    let looks_like_link = |text: &str| {
        let lower = text.to_ascii_lowercase();
        lower.contains("://")
            || lower.starts_with("www.")
            || lower.starts_with("youtube.com/")
            || lower.starts_with("youtu.be/")
            || lower.starts_with("music.youtube.com/")
            || ["javascript:", "data:", "file:", "blob:"]
                .iter()
                .any(|prefix| lower.starts_with(prefix))
    };
    if words.iter().any(|word| looks_like_link(word)) {
        ensure!(words.len() <= 50, "Adicione até 50 links por vez.");
        let mut seen = HashSet::new();
        let mut urls = Vec::new();
        for word in words {
            ensure!(
                looks_like_link(word),
                "Use somente links no mesmo lote; pesquise nomes separadamente."
            );
            let text = if word.contains(":") {
                word.to_string()
            } else {
                format!("https://{word}")
            };
            let url = http_url(&text)?;
            if seen.insert(url.clone()) {
                urls.push(url);
            }
        }
        Ok(Input::Links(urls))
    } else {
        Ok(Input::Search(search_query(input)?))
    }
}

pub fn search_query(raw: &str) -> Result<String> {
    ensure!(
        !raw.chars().any(|c| c.is_control() && !c.is_whitespace()),
        "A pesquisa contém caracteres inválidos."
    );
    let query = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    ensure!(!query.is_empty(), "Digite o nome de uma música ou artista.");
    ensure!(
        query.chars().count() <= 200,
        "Use uma pesquisa de até 200 caracteres."
    );
    Ok(query)
}

pub fn thumbnail_url(raw: &str) -> bool {
    let Ok(url) = url::Url::parse(raw) else {
        return false;
    };
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port_or_known_default() == Some(443)
        && matches!(url.host_str(), Some("i.ytimg.com" | "img.youtube.com"))
}

pub fn search_results(value: &serde_json::Value, query: &str) -> Result<Inspection> {
    let Some(values) = value.get("entries").and_then(|v| v.as_array()) else {
        bail!("O YouTube não retornou uma lista válida de resultados.");
    };
    let mut seen = HashSet::new();
    let entries = values
        .iter()
        .filter_map(|value| {
            let mut entry = normalize(value, "", 0)?;
            if !entry.source.to_ascii_lowercase().contains("youtube")
                || entry.media_id.len() != 11
                || !entry
                    .media_id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
                || !seen.insert(entry.media_id.clone())
            {
                return None;
            }
            entry.url = format!("https://www.youtube.com/watch?v={}", entry.media_id);
            entry.index = 0;
            entry.playlist.clear();
            let thumbnail = value
                .get("thumbnails")
                .and_then(|v| v.as_array())
                .and_then(|items| {
                    items
                        .iter()
                        .filter(|item| {
                            item.get("url")
                                .and_then(|v| v.as_str())
                                .is_some_and(thumbnail_url)
                        })
                        .min_by_key(|item| {
                            item.get("width")
                                .and_then(|v| v.as_i64())
                                .unwrap_or(320)
                                .abs_diff(320)
                        })
                        .and_then(|item| item.get("url").and_then(|v| v.as_str()))
                });
            if let Some(url) = thumbnail {
                entry.thumbnail = url.to_string();
            }
            if !thumbnail_url(&entry.thumbnail) {
                entry.thumbnail.clear();
            }
            Some(entry)
        })
        .take(10)
        .collect();
    Ok(Inspection {
        id: id(),
        url: String::new(),
        title: query.to_string(),
        is_playlist: false,
        is_search: true,
        entries,
    })
}
