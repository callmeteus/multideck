# OBS control

MultiDeck can drive OBS Studio from the settings panel on both Windows and Linux. The integration speaks the obs-websocket v5 protocol, so no plugin-specific build is needed on either platform.

## Set up OBS

1. In OBS, open **Tools > WebSocket Server Settings**.
2. Enable the WebSocket server. The default port is `4455`.
3. If you set a password, keep it handy.

## Connect MultiDeck

1. Open **Settings** and find the **OBS Studio** card.
2. Enable OBS control.
3. Confirm the host and port. Use `127.0.0.1` when OBS runs on the same machine, or the machine's Tailscale IP when OBS runs elsewhere on your tailnet.
4. Enter the password only if OBS requires authentication.

The values are saved in `settings.toml` immediately. MultiDeck reads the OBS state every two seconds, so the scene list appears shortly after enabling the connection, and scenes switched inside OBS also show up as active in the panel.

## Control scenes and outputs

- Click a scene name to make it the active program scene.
- Use **Start stream** or **Stop stream** to control the stream output.
- Use **Start recording** or **Stop recording** to control the recording output.

A failed request is reported in the card and in the status bar. MultiDeck uses a short-lived connection per request, so restarting OBS does not leave a stale socket behind.

## Troubleshooting

- **No scenes found**: the WebSocket server is disabled in OBS, or the host and port are wrong.
- **OBS error: could not connect**: OBS is not running, the port is blocked, or the password is wrong.
- **OBS error: OBS did not answer in time**: the host is unreachable. Check the Tailscale ACL if using a remote address.
