/// <reference path="../../../crates/umbrify-ext/umbrify.d.ts" />

const HISTORY_KEY = "recent_tracks";
const MAX_HISTORY = 50;

export function activate(ctx) {
  umbrify.log.info(`Activated ${ctx.extensionId}`);

  umbrify.events.on("trackChange", (track) => {
    if (!track) return;

    const entry = {
      uri: track.uri,
      name: track.name,
      artists: track.artists,
      album: track.album,
      loggedAt: Date.now(),
    };

    const existing = umbrify.storage.get(HISTORY_KEY);
    const history = Array.isArray(existing) ? existing : [];
    history.unshift(entry);
    if (history.length > MAX_HISTORY) {
      history.length = MAX_HISTORY;
    }

    umbrify.storage.set(HISTORY_KEY, history);
    umbrify.log.info(`Now playing: ${track.artists.join(", ")} - ${track.name}`);
  });

  umbrify.commands.register({
    id: "show-last-logged",
    title: "Show last logged track",
    button: "player",
    shortcut: "Ctrl+Alt+Shift+L",
    run() {
      const history = umbrify.storage.get(HISTORY_KEY);
      if (!Array.isArray(history) || history.length === 0) {
        umbrify.toasts.show({ message: "No tracks logged yet.", level: "info" });
        return;
      }
      const last = history[0];
      umbrify.toasts.show({
        message: `Last logged (${history.length} total): ${last.artists.join(", ")} - ${last.name}`,
        level: "info",
      });
    },
  });
}

export function deactivate() {
  umbrify.log.info("Track Logger deactivated");
}
