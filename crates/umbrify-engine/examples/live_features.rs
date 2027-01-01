//! Tries what only the real service can answer: episodes, chapters and a Jam. Needs a sign-in of its own in
//! `UMBRIFY_LAB_ROOT`: `live_features login` waits for it, then `live_features spoken` and `live_features jam`. Prints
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
        let answer = self.0.send(request).await;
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

async fn jam(session: SessionManager, client: SpotifyClient, root: PathBuf) {
    let id = umbrify_engine::connect::publish::device_id(&root.join("jam"));
    let setup = umbrify_engine::Setup {
        session,
        client: client.clone(),
        tokio: tokio::runtime::Handle::current(),
        username: None,
        data_dir: root.join("data"),
        cache_dir: root.join("cache"),
        cache_bytes: 64 << 20,
        volume: 0.5,
        device_dir: Some(root.join("jam")),
        private_session: false,
        share_activity: false,
        local_files: Arc::new(()),
    };
    let engine = umbrify_engine::start(setup, |_| {}).expect("engine");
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
        "jam" => jam(session, client, root).await,
        _ => panic!("login, spoken or jam"),
    }
}
