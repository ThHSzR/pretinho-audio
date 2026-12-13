use crate::model::Job;
pub fn csv(jobs: &[Job]) -> String {
    fn cell(value: &str) -> String {
        let mut value = value.to_string();
        if value.starts_with(['=', '+', '-', '@', '\t', '\r']) {
            value.insert(0, '\'');
        }
        format!("\"{}\"", value.replace('"', "\"\""))
    }
    let mut out = "\u{feff}Título;Artista;Álbum;URL;Estado;Arquivo\r\n".to_string();
    for j in jobs {
        out.push_str(
            &[
                &j.entry.title,
                &j.entry.artist,
                &j.entry.album,
                &j.entry.url,
                j.status.label(),
                &j.output_path.to_string_lossy(),
            ]
            .map(|v| cell(v))
            .join(";"),
        );
        out.push_str("\r\n");
    }
    out
}
pub fn m3u(jobs: &[Job]) -> String {
    let mut out = "#EXTM3U\n".to_string();
    for j in jobs.iter().filter(|j| j.output_path.is_file()) {
        out.push_str(&format!(
            "#EXTINF:{},{} - {}\n{}\n",
            j.entry.duration as u64,
            j.entry.artist.replace(['\r', '\n'], " "),
            j.entry.title.replace(['\r', '\n'], " "),
            j.output_path.display()
        ));
    }
    out
}
