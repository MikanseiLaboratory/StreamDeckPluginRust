# Getting started

StreamDeckPluginRust is a Rust SDK for **Stream Deck WebSocket plugins**. It does not talk to Stream Deck hardware over USB HID.

## 1. Add the crate

```toml
[dependencies]
streamdeck-plugin = "0.1"
tokio = { version = "1", features = ["rt-multi-thread", "macros"] }
```

## 2. Define an action

```rust
use streamdeck_plugin::{streamdeck_action, ActionContext, ActionPayload, KeypadAction, Result};

#[derive(Default)]
struct CounterAction;

#[streamdeck_action(
    uuid = "dev.example.myplugin.counter",
    settings = CounterSettings,
    state = AppState,
)]
impl KeypadAction for CounterAction {
    async fn on_key_down(
        &mut self,
        _payload: &ActionPayload,
        ctx: &ActionContext<'_, Self::Settings, Self::State>,
    ) -> Result<()> {
        ctx.update_settings(|settings| settings.count += 1)?;
        ctx.set_title(ctx.settings().count.to_string())
    }
}
```

Settings are kept in sync automatically. When the Property Inspector changes a field, `on_settings_changed` runs. When the plugin updates settings, call `ctx.update_settings` so Stream Deck and the inspector both receive the new values.

The same handlers live on `Action` if you want one trait for every event. Register a handwritten impl with `.add_action::<CounterAction>()`.

## 3. Start the host

```rust
streamdeck_plugin::Plugin::builder(std::env::args())
    .state(AppState::default())
    .add_registered_actions()
    .run()
    .await?;
```

Stream Deck launches your executable with `-port`, `-pluginUUID`, `-registerEvent`, and `-info`. The host connects to `ws://127.0.0.1:{port}` and registers itself.

## 4. Share connections

Put shared clients on `AppState`. Every action sees the same instance through `ctx.state()`. Implement `PluginService` on that state to start and stop the remote socket with the process. The `sender` argument is the plugin-wide Stream Deck channel, so a background task can update titles without going through an action.

```rust
#[async_trait]
impl PluginService for AppState {
    async fn start(&self, sender: CommandSender) -> Result<()> {
        self.obs.connect().await?;
        let _ = sender;
        Ok(())
    }

    async fn stop(&self) -> Result<()> {
        self.obs.disconnect().await
    }
}
```

`.service(...)` is for extra start/stop hooks that are not part of `AppState`.

## 5. Package for Windows and macOS

Your `manifest.json` should include both platforms. See `samples/counter-sample/publish.ps1`.

## 6. Marketplace DRM

Marketplace encrypts plugins that declare `SDKVersion: 3` and `Software.MinimumVersion` 6.9 or
later, and two rules come with it: the files you ship are immutable, and `manifest.json` is a
protected asset that must not be read at runtime.

The host never reads the manifest. Keep the two in step from a test instead:

```rust
#[test]
fn manifest_matches_actions() {
    let mut registry = streamdeck_plugin::Registry::new();
    registry.add_registered();
    streamdeck_plugin::verify_manifest(
        &registry,
        "../plugin/dev.example.plugin.sdPlugin/manifest.json",
    )
    .expect("manifest and code disagree");
}
```

Write anything the plugin needs at runtime (logs, caches) to the platform's data directory, not
next to the plugin.
