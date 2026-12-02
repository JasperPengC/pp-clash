<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/readme/logo-dark.svg">
    <img src="assets/readme/logo-light.svg" width="76" height="76" alt="PP Clash">
  </picture>
</p>

<h1 align="center">PP Clash</h1>

<p align="center">A cross-platform mihomo client for macOS, Windows, Linux, and Android.</p>
<p align="center"><a href="README.md">English</a> · <a href="README.zh-CN.md">简体中文</a></p>

<p align="center">
  <a href="https://github.com/JasperPengC/pp-clash/releases/latest"><img src="https://img.shields.io/github/v/release/JasperPengC/pp-clash?display_name=tag&style=flat-square&label=latest%20release" alt="Latest release"></a>
  <a href="https://github.com/JasperPengC/pp-clash/actions/workflows/release.yml"><img src="https://img.shields.io/github/actions/workflow/status/JasperPengC/pp-clash/release.yml?style=flat-square&label=release%20build" alt="Release build status"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/JasperPengC/pp-clash?style=flat-square" alt="AGPL-3.0-only license"></a>
</p>

<p align="center"><a href="#downloads"><strong>Download</strong></a> · <a href="#features">Features</a> · <a href="#android">Android</a> · <a href="#feedback-and-docs">Feedback &amp; docs</a> · <a href="#build-and-release">Build</a></p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/readme/showcase-dark.webp">
    <img src="assets/readme/showcase-light.webp" width="1120" alt="PP Clash 0.2.4 desktop and Android overview, showing the Sub-Store entry, current node, and traffic charts">
  </picture>
</p>

<p align="center"><sub>Desktop and Android · 0.2.4 development preview with demo data and illustrated device frames.</sub></p>

## Downloads

Get the package for your device from the [latest release](https://github.com/JasperPengC/pp-clash/releases/latest), or browse the [release history](https://github.com/JasperPengC/pp-clash/releases).

| Platform | Package |
| :--- | :--- |
| macOS · Intel | `.dmg` · x86_64 |
| macOS · Apple silicon | `.dmg` · aarch64 |
| Windows | `.exe` · amd64 / arm64 |
| Linux | `.deb`, `.rpm`, `.AppImage` |
| Android | `.apk` · arm64-v8a / x86_64 |

Requires macOS 13.5+ or Android 7.0+ on a 64-bit device. Windows and Linux packages are available for x64 and ARM64.

### Getting started

1. Install the app and import your subscription or local configuration.
2. Select a node and test its latency if needed.
3. On desktop, enable System Proxy or TUN. On Android, tap Connect and allow the system VPN request.

<details>
<summary>Platform installation notes</summary>

- **macOS:** Packages use a local signature and are not notarized by Apple. If macOS blocks the app, go to System Settings → Privacy & Security and choose “Open Anyway” for PP Clash.
- **Linux:** WebKitGTK 4.1 and Ayatana AppIndicator are required. AppImage packages also use the system's GTK and WebKitGTK libraries.
- **Android:** Updates must use the same signing certificate. Local test APKs and official releases use different certificates; back up subscriptions and settings before switching.

</details>

<details>
<summary>Tested environments and compatibility</summary>

These are the available runtime and upgrade checks. A successful build alone does not verify operation on every target device.

| Environment | Verified |
| :--- | :--- |
| macOS Intel, Linux x64 | Application launch with 0.2.5 packages |
| Windows x64, Linux x64 / ARM64 | Bundled Node.js / Sub-Store service in 0.2.5; Linux ARM64 used QEMU |
| Android ARM64 | Android 13 phone with 4 KiB memory pages |
| Android x86_64 | Android 15 emulator with 4 KiB pages; official 0.2.4 → 0.2.5 upgrade through the system installer, preserving subscriptions and settings |

Full Windows application UI checks, runtime tests on Apple silicon and Windows ARM64, and physical Linux ARM64 device tests remain pending. Android 7.0 and 16 KiB page devices have build and alignment checks, but no runtime validation yet.

</details>

## Features

| Feature | Details |
| :--- | :--- |
| Subscriptions and nodes | Import subscriptions or configs, view usage, expiry dates and latency, and remember the selected node. |
| Sub-Store | Combine subscriptions, filter and rename nodes, run processing scripts, then preview, export or apply the result. |
| Connections and routing | View live traffic, connections, rules, DNS and logs. Switch between Rule, Global and Direct modes. |
| WebDAV backup | Encrypt subscriptions, node selections, overrides and Sub-Store data; preview backups before restoring. |
| Desktop controls | Tray shortcuts, mihomo version management, and YAML / JavaScript override editing. |
| App updates | Read release notes and track downloads and verification. Desktop packages match your architecture, and downloads continue with the window collapsed. |

Desktop and Android support light, dark and system themes, plus routing resource management. In Sub-Store, select “Batch operations” to enable multiple selection.

WebDAV passwords and backup passphrases are separate. Keep your backup passphrase; it is required to restore an encrypted backup.

## Android

The mobile app includes node switching, latency tests, traffic monitoring and subscription management, along with Sub-Store, encrypted WebDAV backups and routing resource updates. Routing databases are bundled, and credentials are stored through Android Keystore.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/readme/android-dark.webp">
    <img src="assets/readme/android-light.webp" width="520" alt="PP Clash 0.2.4 Android overview and subscription management">
  </picture>
</p>

<p align="center"><sub>Android overview and subscriptions · 0.2.4 development preview with demo data.</sub></p>

<a id="security"></a>

## Network and privacy

- **DNS and STUN:** Defaults include encrypted DNS, rule-aware resolution, Fake-IP and disabled IPv6. Bootstrap DNS may use plaintext. Rule mode blocks selected STUN ports. Overrides can change the final configuration; the desktop Security page shows the active settings.
- **Traffic capture:** Desktop System Proxy does not capture UDP; use TUN for that traffic. Android uses the system VPN service. STUN port rules do not disable WebRTC in other apps, and in-app diagnostics only cover their own test scope.
- **Diagnostics:** Since 0.2.6, automatic desktop diagnostics are off by default, with an explanation of third-party requests before the first test. Startup update checks can be turned off in Settings. See the [privacy notice](PRIVACY.md) for recipients and data use.
- **Processing scripts:** Sub-Store scripts run in a local Node.js service with file and network access. Only run scripts you trust.

<a id="project-scope-and-feedback"></a>

## Feedback and docs

For bugs or feature requests, [open an issue](https://github.com/JasperPengC/pp-clash/issues) with your app version, operating system and steps to reproduce. Report vulnerabilities privately using the [security reporting guide](SECURITY.md).

Before sharing logs, screenshots or diagnostic bundles, remove subscription URLs, tokens, account details and browsing records. Diagnostic bundles are exported locally and still need review after automatic redaction.

[Project policy](PROJECT_POLICY.md) · [Privacy](PRIVACY.md) · [Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) · [Source and rebuilding](SOURCE_CODE.md)

<a id="build-and-release-checks"></a>

## Build and release

Toolchain: Node.js 24.18.0, Go 1.27.4, Rust 1.100.0, and JDK 17.

Run the release checks:

```sh
bash scripts/ci.sh preflight
```

Merge changes into `main`, then push a matching `vX.Y.Z` version tag. GitHub Actions builds, verifies and publishes the installers, corresponding source and licenses together. See the [release procedure](CONTRIBUTING.md#release-process).

<details>
<summary>Build dependencies and validation</summary>

Preflight covers versions, public files, secrets, workflows and offline build tests. CI rebuilds Sub-Store from pinned source and locked dependencies, and prepares Node.js for each desktop test and installer target.

Android builds download verified ARM64 and x86_64 Node.js runtimes from the [artifact lock](scripts/sub-store/android-runtime-artifacts-lock.json). Downloads and restored caches are checked for build inputs, resource hashes, ELF, API level and 16 KiB alignment. Official packages also require signing certificate verification.

Use the separate [Android Node runtime workflow](.github/workflows/android-runtime.yml) to rebuild the runtimes from pinned source when updating this dependency. Runtime artifacts are distributed as prereleases, keeping the latest stable release entry pointed at the app.

</details>

## Open-source projects

PP Clash is built with Tauri, Rust, React and TypeScript. Thanks to the authors and contributors of these projects.

| Project | Used in PP Clash for |
| :--- | :--- |
| [mihomo](https://github.com/MetaCubeX/mihomo) | Proxy core, routing, DNS, and TUN networking |
| [Sub-Store](https://github.com/sub-store-org/Sub-Store) | Local subscription processing, collections, and conversion |
| [MetaCubeX/meta-rules-dat](https://github.com/MetaCubeX/meta-rules-dat) | Bundled GeoIP, GeoSite, and other routing databases |
| [Node.js](https://github.com/nodejs/node) | Runtime for the local Sub-Store service on desktop and Android |
| [Tauri](https://github.com/tauri-apps/tauri) | Native application framework and platform integration |
| [React](https://github.com/react/react) | Application UI |
| [Phosphor Icons](https://github.com/phosphor-icons/core) | Interface icons |

## License

Licensed under [AGPL-3.0-only](LICENSE). See the [third-party notices](THIRD_PARTY_NOTICES.md) for component licenses and adaptations, and the [source guide](SOURCE_CODE.md) for release sources and rebuilding instructions.
