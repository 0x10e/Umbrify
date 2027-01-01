export function activate() {
  umbrify.commands.register({
    id: "hello",
    title: "Say hello",
    button: "navigation",
    run() {
      umbrify.toasts.show({ message: "Hello!" });
    }
  });
}