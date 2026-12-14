use pretinho_audio::discovery::{self, Input};

#[test]
fn names_are_queries_and_links_keep_order_without_duplicates() {
    assert_eq!(
        discovery::parse_input("  João  Gilberto\nWave ").unwrap(),
        Input::Search("João Gilberto Wave".into())
    );
    assert_eq!(
        discovery::parse_input("AC/DC: live 1991").unwrap(),
        Input::Search("AC/DC: live 1991".into())
    );
    assert_eq!(
        discovery::parse_input(
            "https://youtu.be/aqz-KE-bpKQ\nhttps://example.com/a\nhttps://youtu.be/aqz-KE-bpKQ"
        )
        .unwrap(),
        Input::Links(vec![
            "https://youtu.be/aqz-KE-bpKQ".into(),
            "https://example.com/a".into()
        ])
    );
    assert_eq!(
        discovery::parse_input("youtu.be/aqz-KE-bpKQ").unwrap(),
        Input::Links(vec!["https://youtu.be/aqz-KE-bpKQ".into()])
    );
}

#[test]
fn invalid_links_are_not_silently_sent_to_search() {
    for input in [
        "",
        "file:///secret",
        "javascript:alert(1)",
        "https://user:pass@example.com/a",
        "ftp://example.com/a",
        "https://example.com/a extra words",
    ] {
        assert!(discovery::parse_input(input).is_err(), "{input}");
    }
    assert!(discovery::parse_input(&"a".repeat(201)).is_err());
    assert!(discovery::parse_input("test\0query").is_err());
    assert_eq!(
        discovery::parse_input("--exec calc").unwrap(),
        Input::Search("--exec calc".into())
    );
}

#[test]
fn search_keeps_video_identity_and_display_metadata_without_playlist_settings() {
    let value = serde_json::json!({"entries":[
        {"id":"aqz-KE-bpKQ","ie_key":"Youtube","url":"https://untrusted.invalid/media","title":"Artista - Música ao vivo","channel":"Canal oficial","duration":238,"playlist_index":7,
         "thumbnails":[{"url":"https://i.ytimg.com/vi/aqz-KE-bpKQ/small.jpg","width":320},{"url":"https://i.ytimg.com/vi/aqz-KE-bpKQ/large.jpg","width":1280}]},
        {"id":"aqz-KE-bpKQ","ie_key":"Youtube","title":"Duplicado"},
        {"id":"xxxxxxxxxxx","ie_key":"Youtube","title":"[Private video]"},
        {"id":"not-a-video","ie_key":"Generic","title":"Outro site","url":"https://example.com/a"}
    ]});
    let found = discovery::search_results(&value, "Música ao vivo").unwrap();
    assert!(found.is_search && !found.is_playlist && found.url.is_empty());
    assert_eq!(found.entries.len(), 1);
    let entry = &found.entries[0];
    assert_eq!(entry.url, "https://www.youtube.com/watch?v=aqz-KE-bpKQ");
    assert_eq!(entry.display_title, "Artista - Música ao vivo");
    assert_eq!(entry.channel, "Canal oficial");
    assert_eq!(entry.artist, "Artista");
    assert_eq!(entry.duration, 238.);
    assert!(entry.thumbnail.ends_with("small.jpg"));
    assert!(entry.playlist.is_empty() && entry.album.is_empty());
    assert_eq!(entry.index, 0);
}

#[test]
fn empty_results_and_result_limit_are_handled() {
    let found = discovery::search_results(&serde_json::json!({"entries":[]}), "unknown").unwrap();
    assert!(found.entries.is_empty());
    assert!(discovery::search_results(&serde_json::json!({"error":"bad"}), "query").is_err());
    let entries:Vec<_>=(0..15).map(|index|serde_json::json!({"id":format!("video{index:06}"),"ie_key":"Youtube","title":format!("Music {index}")})).collect();
    let found =
        discovery::search_results(&serde_json::json!({"entries":entries}), "query").unwrap();
    assert_eq!(found.entries.len(), 10);
}

#[test]
fn thumbnails_only_use_expected_https_hosts() {
    assert!(discovery::thumbnail_url(
        "https://i.ytimg.com/vi/id/image.jpg"
    ));
    assert!(discovery::thumbnail_url(
        "https://img.youtube.com/vi/id/0.jpg"
    ));
    for input in [
        "http://i.ytimg.com/a",
        "file:///a",
        "https://i.ytimg.com.evil.test/a",
        "https://user:pass@i.ytimg.com/a",
        "https://i.ytimg.com:444/a",
        "https://127.0.0.1/a",
    ] {
        assert!(!discovery::thumbnail_url(input), "{input}");
    }
}
