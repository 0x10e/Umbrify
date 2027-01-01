//! Tries what only the real service can answer: episodes, chapters and a Jam. Needs a sign-in of its own in
//! `UMBRIFY_LAB_ROOT`: `live_features login` waits for it, then `live_features spoken`, `live_features play` and `live_features jam`. Prints
//! which fields an answer has and never what stands in them. The Jam it starts is ended again.

use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use umbrify_api::{
    ApiError, LiveConfig, LiveTransport, SessionConfig, SessionManager, SpotifyClient, Transport, TransportRequest,
    TransportResponse, DEFAULT_DEVICE_SCOPES, LAB_MUTEX_NAME,
};
use umbrify_model::jam::{Reply, Request};
use umbrify_model::{PageCursor, SearchTab};

fn shape(v: &Value, deep: usize) -> String {
    match v {
        Value::Object(o) if deep > 0 => {
            format!(
                "{{{}}}",
                o.iter().map(|(k, v)| format!("{k}: {}", shape(v, deep - 1))).collect::<Vec<_>>().join(", ")
            )
        }
        Value::Object(_) => "{..}".into(),
        Value::Array(a) => format!("[{} x {}]", a.len(), a.first().map_or(String::new(), |v| shape(v, deep))),
        Value::String(_) => "text".into(),
        Value::Number(_) => "number".into(),
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".into(),
    }
}

/// Every "playability" in the order in which they stand there. They hold a flag and a fixed word.
fn reasons(v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(o) => o.iter().for_each(|(k, v)| match k.as_str() {
            "playability" | "restrictions" | "contentAccess" | "accessInfo" => out.push(format!("{k} {v}")),
            _ => reasons(v, out),
        }),
        Value::Array(a) => a.iter().for_each(|v| reasons(v, out)),
        _ => {}
    }
}

/// Tells what the answers about a Jam look like.
struct Told(LiveTransport);

#[async_trait::async_trait]
impl Transport for Told {
    async fn send(&self, request: TransportRequest) -> Result<TransportResponse, ApiError> {
        let jam = request.url.contains("/social-connect/");
        let what =
            request.url.split('?').next().unwrap_or_default().split("/social-connect/").nth(1).map(|path| {
                path.split('/').map(|p| if p.len() > 16 { "<id>" } else { p }).collect::<Vec<_>>().join("/")
            });
        let book = request.body.as_ref().is_some_and(|b| String::from_utf8_lossy(b).contains("queryBookChapters"));
        let answer = self.0.send(request).await;
        if let Some(v) =
            answer.as_ref().ok().filter(|_| book).and_then(|a| serde_json::from_slice::<Value>(&a.body).ok())
        {
            let mut found = Vec::new();
            reasons(&v, &mut found);
            found.dedup();
            println!("  why chapters can be played or not: {}", found.join(", "));
        }
        if jam {
            match &answer {
                Ok(a) => {
                    let body = serde_json::from_slice(&a.body).map_or("no JSON".into(), |v| shape(&v, 5));
                    println!("  {}: {}, {body}", what.unwrap_or_default(), a.status);
                }
                Err(e) => println!("  {}: {e:?}", what.unwrap_or_default()),
            }
        }
        answer
    }
}

async fn spoken(client: &SpotifyClient) -> Result<(), ApiError> {
    println!("Jam for this account: {:?}", client.account_settings().await.map(|s| s.jam));
    for (words, tab) in
        [("podcast", SearchTab::Episodes), ("video podcast", SearchTab::Episodes), ("haber", SearchTab::Episodes)]
    {
        let found = client.search(words, tab, PageCursor::first(8)).await?;
        let uris: Vec<_> = found.episodes.items.iter().map(|e| e.uri.clone()).take(8).collect();
        println!("episodes for {words:?}: {}", uris.len());
        for uri in uris {
            let about = client.episode(&uri).await;
            let offers = client.offers(std::slice::from_ref(&uri)).await;
            let files = offers.as_ref().map(|o| {
                let o = o.first();
                let formats: Vec<_> = o.iter().flat_map(|o| &o.files).map(|f| f.format.number()).collect();
                (formats, o.is_some_and(|o| o.address.is_some()))
            });
            println!(
                "  {:?}, files and own address {files:?}",
                about.map(|e| (e.playable, e.is_video, e.locked, e.duration_ms / 1000))
            );
        }
    }
    let books = client.search("harry", SearchTab::Audiobooks, PageCursor::first(4)).await?;
    for book in books.audiobooks.items.iter().take(4) {
        let page = client.audiobook(&book.uri, PageCursor::first(3)).await?;
        println!("book: playable {}, {} chapters", page.playable, page.chapters.len());
        for c in page.chapters.iter().take(2) {
            let offers = client.offers(std::slice::from_ref(&c.uri)).await;
            let files = offers.map(|o| o.first().map_or(0, |o| o.files.len()));
            println!("  {:?}, playable {}, locked {}, files {files:?}", c.uri.kind(), c.playable, c.locked);
        }
    }
    Ok(())
}

fn setup(
    session: SessionManager,
    client: SpotifyClient,
    root: &std::path::Path,
    connects: bool,
) -> umbrify_engine::Setup {
    umbrify_engine::Setup {
        session,
        client,
        tokio: tokio::runtime::Handle::current(),
        username: None,
        data_dir: root.join("data"),
        cache_dir: root.join("cache"),
        cache_bytes: 64 << 20,
        volume: 0.5,
        device_dir: connects.then(|| root.join("jam")),
        private_session: !connects,
        share_activity: false,
        local_files: Arc::new(()),
    }
}

/// Plays an episode and a video episode for some seconds each, without sound.
async fn play(session: SessionManager, client: SpotifyClient, root: PathBuf) {
    let first = PageCursor::first(8);
    let found =
        client.search("video podcast", SearchTab::Episodes, first.clone()).await.expect("episodes").episodes.items;
    let mut things = Vec::new();
    for card in &found {
        let what = match client.episode(&card.uri).await {
            Ok(e) if e.is_video => "video episode",
            Ok(_) => "episode",
            Err(_) => continue,
        };
        if things.iter().all(|(w, _)| *w != what) {
            things.push((what, card.uri.clone()));
        }
    }
    let (to, news) = std::sync::mpsc::channel();
    let engine =
        umbrify_engine::start(setup(session, client, &root, false), move |e| drop(to.send(e))).expect("engine");
    tokio::time::sleep(Duration::from_secs(2)).await;
    for (what, uri) in things {
        let items = Arc::from([uri.clone()]);
        engine.command(umbrify_state::player::Command::PlayItems { context: None, items, start: 0 });
        let (mut plays, mut lasts, mut loudest, mut failed) = (false, 0, 0.0f32, false);
        for _ in 0..80 {
            tokio::time::sleep(Duration::from_millis(100)).await;
            for event in news.try_iter() {
                match event {
                    umbrify_state::Event::Player(r) if r.playing.as_ref().is_some_and(|p| *p.item.uri() == uri) => {
                        (plays, lasts) = (r.is_playing, r.duration_ms);
                    }
                    umbrify_state::Event::PlayerFailed => failed = true,
                    _ => {}
                }
            }
            loudest = loudest.max(engine.loudness());
        }
        println!("{what}: plays {plays}, lasts {lasts} ms, loudest {loudest}, failed {failed}");
    }
}

async fn jam(session: SessionManager, client: SpotifyClient, root: PathBuf) {
    let id = umbrify_engine::connect::publish::device_id(&root.join("jam"));
    let engine = umbrify_engine::start(setup(session, client.clone(), &root, true), |_| {}).expect("engine");
    tokio::time::sleep(Duration::from_secs(4)).await;
    println!("status: {:?}", client.jam(&Request::Status(id.as_str().into())).await.map(|_| "read"));
    let started = client.jam(&Request::Start(id.as_str().into())).await;
    println!("start: {:?}", started.as_ref().map(|_| "read"));
    tokio::time::sleep(Duration::from_secs(2)).await;
    println!("status: {:?}", client.jam(&Request::Status(id.as_str().into())).await.map(|_| "read"));
    if let Ok(Reply::Session(session)) = started {
        println!("end: {:?}", client.jam(&Request::End(session.id.clone())).await.map(|_| "read"));
    }
    drop(engine);
}

/// Whether the clips of some artists have a sound that our player can read. Nothing is heard.
async fn clips(client: &SpotifyClient) {
    let found = client.search("queen", SearchTab::Artists, PageCursor::first(5)).await.map(|f| f.artists.items);
    for card in found.unwrap_or_default() {
        let feed = client.artist(&card.uri).await.ok().and_then(|a| a.feed_uri);
        let Some(feed) = feed else { continue };
        let Ok(page) = client.watch_feed_entity(&feed, PageCursor::first(25)).await else { continue };
        let urls: Vec<_> = page.items.iter().filter_map(|i| i.audio_preview_url.clone()).collect();
        let secure = urls.iter().filter(|u| u.starts_with("https://")).count();
        println!("clips: {}, with sound {}, secure {secure}", page.items.len(), urls.len());
        let Some(url) = urls.first() else { continue };
        let Ok(data) = reqwest::get(&**url).await.and_then(|a| a.error_for_status()) else { continue };
        let data = data.bytes().await.map(|b| b.to_vec()).unwrap_or_default();
        let bytes = data.len();
        let decoder = umbrify_audio::decode::Decoder::open(&umbrify_audio::Reader::memory(data));
        let Ok(Some(mut decoder)) = decoder else { return println!("  {bytes} bytes that cannot be read") };
        let (mut block, mut frames, mut loudest) = (Vec::new(), 0, 0.0f32);
        while let umbrify_audio::decode::Step::Done = decoder.next(&mut block) {
            frames += block.len() / 2;
            loudest = block.iter().fold(loudest, |l, s| l.max(s.abs()));
            block.clear();
        }
        return println!("  {bytes} bytes, {} s, loudest {loudest:.2}", frames as u32 / decoder.rate());
    }
}

/// Similar albums, a link to a Blend, and who may leave a playlist. Nobody is invited and nothing is left.
async fn more(client: &SpotifyClient) {
    let songs = client.search("queen", SearchTab::Tracks, PageCursor::first(3)).await.map(|f| f.tracks.items);
    for song in songs.unwrap_or_default() {
        let found = client.similar_albums(&song.uri).await;
        let whole =
            |a: &umbrify_model::AlbumSummary| !a.name.is_empty() && !a.artists.is_empty() && !a.images.is_empty();
        println!("similar albums: {:?}", found.map(|f| (f.len(), f.iter().filter(|a| whole(a)).count())));
    }
    clips(client).await;
    let link = client.blend_invitation().await;
    println!("blend: {:?}", link.map(|l| l.split('/').nth(2).map(String::from)));
    let me = client.account_profile().await.map(|a| a.username).unwrap_or_default();
    let rows = client.rootlist(&me).await.unwrap_or_default();
    let lists = rows.iter().filter(|r| r.uri.kind() == umbrify_model::UriKind::Playlist);
    let (mut asked, mut can_leave) = (0, 0);
    for row in lists.take(40) {
        if let Ok(list) = client.playlist(&row.uri, PageCursor::first(1)).await {
            asked += 1;
            can_leave += usize::from(list.can_leave == Some(true));
        }
    }
    println!("playlists: {asked} asked, {can_leave} can be left");
}

#[tokio::main]
async fn main() {
    let root = PathBuf::from(std::env::var("UMBRIFY_LAB_ROOT").expect("UMBRIFY_LAB_ROOT"));
    let config = SessionConfig::new(root.join("session"), LAB_MUTEX_NAME);
    let task = std::env::args().nth(1).unwrap_or_default();
    if task == "login" {
        for _ in 0..6 {
            let told = |auth: &umbrify_api::DeviceAuthorization| {
                println!("{} (code {}, {} s)", auth.verification_uri_complete, auth.user_code, auth.expires_in)
            };
            match umbrify_api::complete_device_login(config.clone(), DEFAULT_DEVICE_SCOPES, told).await {
                Ok(_) => return println!("signed in"),
                Err(e) => println!("not signed in: {e:?}"),
            }
        }
        std::process::exit(1);
    }
    let session = SessionManager::open(config).await.expect("session");
    let transport = LiveTransport::new(LiveConfig::default(), Some(session.clone())).expect("transport");
    let client = SpotifyClient::new(Arc::new(Told(transport)));
    match &*task {
        "spoken" => println!("{:?}", spoken(&client).await),
        "play" => play(session, client, root).await,
        "jam" => jam(session, client, root).await,
        "more" => more(&client).await,
        _ => panic!("login, spoken, play, jam or more"),
    }
}
