# Third-party notices

PP Clash is licensed under AGPL-3.0-only. It bundles or depends on the following third-party components:

- **mihomo** — GPL-3.0. Desktop packages bundle the kernel binary; Android embeds the core in its native library. The version and desktop binary checksums are recorded in [scripts/resources.lock.json](scripts/resources.lock.json). Android source checksums and lifecycle adaptations are recorded in [scripts/android-core-patches/source-lock.json](scripts/android-core-patches/source-lock.json) and [server-lifecycle.patch](scripts/android-core-patches/server-lifecycle.patch).
  Source: [MetaCubeX/mihomo](https://github.com/MetaCubeX/mihomo). License text: [licenses/mihomo.txt](licenses/mihomo.txt). The desktop upstream version and the Android adaptations must both be covered by the corresponding source delivery described in [SOURCE_CODE.md](SOURCE_CODE.md).
- **Sub-Store** — AGPL-3.0. The local service bundles the complete engine from [2.44.16](https://github.com/sub-store-org/Sub-Store/tree/2.44.16), with error reporting and execution tracing adaptations recorded in `scripts/sub-store/strict-errors.patch`. The subscription processor also includes the unmodified upstream browser module `proxy-utils.esm.mjs`; SHA-256: `b4fb781f727c282be2ef204097b664b4d63ee6e39d48f0e74d39da09dbdd0a7f`. Source and dependency lock checksums: `scripts/sub-store/upstream-lock.json`. License: `licenses/sub-store.txt`.
- **Node.js 24.18.0** — MIT and bundled third-party licenses. The Sub-Store service uses the complete Node.js runtime. Desktop distribution checksums are recorded in `scripts/sub-store/runtime-lock.json`; Android source, NDK, and patch checksums are recorded in `scripts/sub-store/android-runtime-lock.json`. License: `licenses/node.txt`; platform runtime packages also include their `LICENSE`, with Android toolchain notices where applicable. https://github.com/nodejs/node
- **MetaCubeX/meta-rules-dat** — Source of the bundled GeoIP, GeoSite, and related routing databases. Exact resource URLs and checksums are recorded in [scripts/resources.lock.json](scripts/resources.lock.json). See the [upstream repository](https://github.com/MetaCubeX/meta-rules-dat) for its data sources and notices; the databases remain subject to their respective upstream terms.
- **Tauri** — MIT OR Apache-2.0. https://github.com/tauri-apps/tauri
- **React / React DOM** — MIT. https://github.com/react/react
- **Vite** — MIT. https://github.com/vitejs/vite
- **Zustand** — MIT. https://github.com/pmndrs/zustand
- **Phosphor Icons** — MIT. Selected Regular icons, vendored at commit `2b75f3ad12b420c9504ef05df8d2564a28f8500e`; license: `licenses/phosphor-icons.txt`. https://github.com/phosphor-icons/core
- **js-yaml** — MIT. https://github.com/nodeca/js-yaml

Dependency versions and license metadata are recorded in `package-lock.json`, `src-tauri/Cargo.lock`, `src-tauri/android-core/go.mod`, `src-tauri/android-core/go.sum`, and the upstream Sub-Store lock. Metadata and acknowledgments do not replace license texts or corresponding source obligations. Source deliveries include the dependencies and their notices as described in [SOURCE_CODE.md](SOURCE_CODE.md).

New installers include project and third-party license texts, source download information, project policy and privacy information in `legal/` on desktop and `assets/ppclash-legal/` on Android. This packaging change is not retroactive: previously published 0.2.5 installers retain their original bytes; supplementary source and notices must be made available separately with that release.
