//! The sound of a short clip, on a player of its own, so that the queue and its position stay as they are.

use crate::own::{gain, output_choice};
use crate::Playback;
use std::sync::Arc;
use umbrify_audio::stream::{Later, Notify};
use umbrify_audio::{Media, Player, Reader, Request};

/// A preview lasts half a minute. Whatever is much larger is something else.
const LARGEST: usize = 8 << 20;

/// What is heard, or nothing. Without a clip there is no player, and no device is open.
pub struct Preview {
    tokio: tokio::runtime::Handle,
    http: reqwest::Client,
    heard: Option<(Arc<str>, Player)>,
}

impl Preview {
    pub fn new(tokio: tokio::runtime::Handle) -> Option<Self> {
        let http = umbrify_api::proxy::client().build().ok()?;
        Some(Self { tokio, http, heard: None })
    }

    /// Plays the file at `url` once, and goes silent with `None`. Call it as often as you like.
    pub fn play(&mut self, url: Option<&Arc<str>>, volume: f32, playback: &Playback) {
        let Some(url) = url.filter(|url| url.starts_with("https://")) else {
            self.heard = None;
            return;
        };
        // "Full volume" belongs to a device that the player of the songs has for itself.
        let volume = gain(volume);
        if let Some((now, player)) = &self.heard {
            player.set_volume(volume);
            if now == url {
                return;
            }
        }
        self.heard = None;
        let output = |feed| -> std::io::Result<_> {
            let (output, selector) = crate::output(feed, |_| {})?;
            if let Some(selector) = selector {
                // Never for itself alone: the player of the songs may still hold the device.
                selector.choose(output_choice(playback, false));
            }
            Ok(output)
        };
        let rate = umbrify_audio::Silent::RATE;
        let Ok(player) = Player::try_start(self.tokio.clone(), rate, volume, output, Arc::new(|| {})) else { return };
        player.load(request(self.http.clone(), url.clone()), Default::default(), true);
        self.heard = Some((url.clone(), player));
    }
}

fn request(http: reqwest::Client, url: Arc<str>) -> Request {
    let id = url.clone();
    let open = Arc::new(move |_: Notify| -> Later<Result<Media, String>> {
        let (http, url) = (http.clone(), url.clone());
        Box::pin(async move { load(&http, &url).await.map(|data| Reader::memory(data).into()) })
    });
    Request { id, title: None, duration: None, spoken: false, costly: false, open }
}

/// The address is not in what a failure says, because that ends up in the log.
async fn load(http: &reqwest::Client, url: &str) -> Result<Vec<u8>, String> {
    let failed = |e: reqwest::Error| e.without_url().to_string();
    let mut answer = http.get(url).send().await.and_then(|a| a.error_for_status()).map_err(failed)?;
    let mut data = Vec::new();
    while let Some(piece) = answer.chunk().await.map_err(failed)? {
        if data.len() + piece.len() > LARGEST {
            return Err("too large for a preview".into());
        }
        data.extend_from_slice(&piece);
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn serve(head: &'static str, body: Vec<u8>) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/clip", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut to, _) = listener.accept().unwrap();
            let _ = to.read(&mut [0; 2048]);
            let _ = write!(to, "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            let _ = to.write_all(&body);
        });
        url
    }

    #[tokio::test]
    async fn only_a_small_file_that_is_there_is_loaded() {
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        assert_eq!(load(&http, &serve("200 OK", vec![7; 3000])).await.unwrap(), vec![7; 3000]);
        let large = load(&http, &serve("200 OK", vec![0; LARGEST + 1])).await;
        assert_eq!(large.unwrap_err(), "too large for a preview");
        let url = serve("404 Not Found", Vec::new());
        let gone = load(&http, &url).await.unwrap_err();
        assert!(gone.contains("404") && !gone.contains("127.0.0.1"), "{gone}");
    }

    #[tokio::test]
    async fn no_player_is_there_without_a_secure_address() {
        let mut preview = Preview::new(tokio::runtime::Handle::current()).unwrap();
        for url in [None, Some(Arc::from("http://example.invalid/a.mp3")), Some(Arc::from("file:///c:/a.mp3"))] {
            preview.play(url.as_ref(), 0.5, &Playback::default());
            assert!(preview.heard.is_none());
        }
    }
}
