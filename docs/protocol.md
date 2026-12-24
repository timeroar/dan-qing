# DanQing protocol URL (`trdanqing://`)

Browsers and other apps can open a `trdanqing://` link to offer a relay / provider
configuration to the DanQing desktop app. **Nothing is written until the user
confirms** in the app.

## Format

```
trdanqing://import?base_url=<urlencoded>&api_key=<urlencoded>&name=<urlencoded>&model=<urlencoded>&kind=<openai|grok|compatible>
```

| Query        | Required | Notes |
|--------------|----------|-------|
| `base_url`   | yes      | Validated with the same rules as Settings (HTTPS, or HTTP on loopback; no credentials / query / fragment). |
| `api_key`    | yes      | Shown masked in the confirmation dialog; never logged in full. |
| `name`       | no       | Defaults to `Relay` / `OpenAI` / `Grok (xAI)` from `kind`. |
| `model`      | no       | Added as the active image model. Defaults to the kind preset, or `default` for Compatible. |
| `kind`       | no       | `openai`, `grok`, or `compatible` (default). |

Example:

```
trdanqing://import?base_url=https%3A%2F%2Frelay.example%2Fv1&api_key=sk-example&name=My%20Relay&model=flux&kind=compatible
```

## Platform registration

- **Windows NSIS installer**: registers `trdanqing` under `HKLM\Software\Classes` and removes it on uninstall.
- **macOS .app**: `CFBundleURLTypes` in `Info.plist`.
- **Linux .deb**: `MimeType=x-scheme-handler/trdanqing;` on the desktop entry; `Exec` includes `%u`.
- **Portable packages**:
  - Windows / Linux: on startup the app best-effort registers the scheme for the **current user** (HKCU / `~/.local/share/applications`) without admin rights.
  - macOS portable **.app**: relies on `CFBundleURLTypes`. A raw binary without an `.app` bundle does **not** get protocol registration.

## Single-instance handoff

If a primary instance is already running and a second process is started with a
`trdanqing://` URL, the URL is written to the legacy ShadeWisp config directory
as a pending file and the second process exits. The primary instance polls that
file and shows the same confirmation dialog. On macOS, `Application::on_open_urls`
is also wired for URLs delivered to a running app.

If the app is launched a second time **without** a protocol URL while another
copy is running, a second window may still open (same as before).
