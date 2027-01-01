# Watch feed

Short clips of an album, an artist or a playlist, one at a time over the page, and the viewer behind the Watch cards of
Home.

Evidence: modules `80752`, `49552`, `73617`, `35145`, `85637` and `61637`. The answer of `watchFeedEntity` was recorded on
30 December 2026. **Running client: `unconfirmed`.** The picture that opens the feed was seen, the feed itself never
was, so where things stand in it is umbrify's own arrangement.

## The entrance

`watchFeedEntrypoint` of a playlist, an album or an artist has a picture and the address of the feed. Without an address
umbrify shows no picture: a click would do nothing. Without a connection the picture is dimmed and cannot be pressed.

## The feed of an album, an artist or a playlist

`watchFeedEntity` answers 25 clips at a time, see [api-requests.md](api-requests.md#watch-feed). umbrify asks for the next
page five clips before the end of the last one.

| Input | Official client | umbrify |
| --- | --- | --- |
| Up, Down | Clip before, next clip | Same, also with the wheel, one clip for each turn |
| Left | Saves the song | Saves it, and removes it when it is saved already. Nothing happens before it is known which of the two applies |
| Right | Adds the song to the queue | Same |
| M | Sound of the preview on and off | Same, also with the button over the others |
| Escape | `unconfirmed` | Closes the feed |
| ? | `unconfirmed` | Shows these keys |

The keys belong to the feed only while nothing is typed, no menu and no window is open, and the focus is not in another
part of the window. A key that is held down saves or queues once. Shift, Ctrl and Alt turn the keys off.

**Sound.** It is the first of `previews.audioPreviews`, half a minute, and off whenever the feed opens. Turning it on pauses the
player, and as soon as the player goes on the sound of the clips is off again. It is heard on the chosen output at the volume
of the player, from a player of its own (`umbrify_engine::preview`), so the queue and its position stay as they are. It is
played once for each clip. A clip without one is silent. Live on 1 January 2027, 20 of 20 clips of an artist had one. Whether the official client begins with the sound on is
`unconfirmed`.

**Reduced motion**: the still picture of the clip, and no movement between clips.

## The viewer of the Watch cards on Home

It shows the cards of the section and nothing else. The official client loads more with `watchFeedView`, whose variables
hold the value of a cookie. There is no recording of it, so umbrify does not send it. Keys and wheel are as above. It has no sound: the cards come without one.

## How it opens

umbrify's own touch: the clip grows out of the picture that was clicked and goes back into it. The page below keeps its
place.
