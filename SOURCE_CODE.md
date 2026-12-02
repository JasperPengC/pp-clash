# 对应源码与重建

每个正式版本的 [Release 页面](https://github.com/JasperPengC/pp-clash/releases)都应在安装包旁提供以下三个免费附件：

| 附件 | 内容 |
| :--- | :--- |
| `PP_Clash-<版本>-corresponding-source.tar.gz` | 应用的 Git 快照；Mihomo、Sub-Store 和 Node 源码及本地补丁；锁定的 Go、npm、pnpm、Cargo 依赖与构建说明。 |
| `PP_Clash-<版本>-source-manifest.json` | 版本、源提交、依赖来源与锁、逐文件 SHA-256、内部链接目标和归档 SHA-256。 |
| `PP_Clash-<版本>-licenses.zip` | 各组件的许可证、版权和 NOTICE 文本，以及逐项校验清单。 |

项目按 GPLv3 第 6(d) 项在线提供安装包及对应源码，下载无需申请、注册或付费。源码材料须包含本地修改及必要的构建输入，上游仓库链接作为来源说明保留。

每次发布时，需按实际打包的组件及其许可证核对源码、补丁和许可材料。

## 校验与本地生成

在仓库根目录、使用 Python 3.9+、Node.js 24+、Go 1.26+、可处理当前 Cargo.lock 的 Rust/Cargo、npm、Git 和 patch：

```sh
python3 scripts/prepare-source-release.py --ref v0.2.6 --output artifacts --cache .cache/source-release
python3 scripts/prepare-source-release.py --verify \
  --archive artifacts/PP_Clash-0.2.6-corresponding-source.tar.gz \
  --manifest artifacts/PP_Clash-0.2.6-source-manifest.json \
  --version 0.2.6
```

`--ref` 指定要导出的 Git 提交，版本从该提交读取。构建器使用 `git archive`，不会复制工作区里的未提交修改、个人配置或构建缓存。版本冲突或源码、补丁、依赖锁的摘要不匹配时停止生成；缓存文件也会重新校验。

## 归档内容与校验

生成归档前会扫描本机路径，移除 pnpm 安装状态、项目路径索引和生成的命令垫片；这些内容可在离线安装时重新生成。原有路径示例按以下方式处理：

- 历史应用文件须与原提交逐字节一致。
- 锁定依赖中与当前用户目录重合的路径，须核对文件与已校验的上游原包一致。
- 本次临时目录和缓存路径一律拒绝；上游依赖中的本次工作区路径也会被拒绝。

保留的相对文件路径与类别记录在 `evidence/historical-paths.json`。

生成附件使用的构建器和 `scripts/source-release-lock.json` 单独保存在 `delivery-tools/`。补充历史版本源码时，应用仍取历史标签的确切提交。所选提交中的源码交付锁与当前工具使用的锁冲突时，构建器会停止。

| 依赖 | 收集方式 |
| :--- | :--- |
| npm | `npm ci --ignore-scripts`；保留生产、开发及锁中各平台可选依赖的已校验包源。 |
| Sub-Store / pnpm | 对固定上游应用本地补丁，使用固定 Corepack / pnpm 和冻结锁安装，关闭安装脚本并提供包源存储。 |
| Go | 提供 zip、`.mod`、`.info`、`go.sum` 校验依据及展开源码，可用作离线 GOPROXY。 |
| Cargo | 使用 `cargo vendor --locked` 收集所有目标的锁定依赖。 |

归档使用固定权限和时间戳，gzip 不记录本机文件名。清单和解压器会拒绝重复路径、路径穿越、逃逸链接、硬链接、特殊文件和超限条目；保留依赖需要的归档内部符号链接。

部分历史 npm 锁只有版本号，缺少下载地址或完整性摘要。这些条目从 npm 官方仓库补充精确版本元数据，并绑定原锁的 SHA-256。隔离安装使用补齐的 `source-package-lock.json`，原应用快照保持原样，清单中区分原锁与后补条目。

后补摘要只能校验本次提供的包源，无法证明历史安装包当时使用的依赖字节。来源不可信或与原锁已有字段冲突时，停止生成。

## 如何重建

解压后的 `REBUILD.md` 说明目录结构、离线依赖使用方式与各组件入口。应用的正常平台构建流程仍见归档内 `application/README.md`、`application/README.zh-CN.md` 及 `application/scripts/`。Mihomo 的 Android 生命周期修改、Go wrapper、Sub-Store 严格错误契约修改和 Node 的三份补丁均随源码提供；不要对已经适配的源码再次应用同一补丁。

开发者使用自己的证书和签名密钥构建、安装即可。官方签名私钥不随源码提供，重建结果可能与官方安装包字节不同。

以下构建依赖需要另行准备：

- 通用编译器、操作系统 SDK 和系统库。
- Android SDK / NDK、JDK、Gradle、Maven 构建插件及其平台库。
- 部分 npm 可选原生工具的官方包包含预编译文件。对应 C/C++ 源码、构建输入和许可要求仍需按实际分发范围核对，详见归档说明。

源码附件不包含完整的离线系统工具链。地理数据库作为数据资源单独锁定和署名，不属于程序源码重建结果。

## 历史版本与缺失材料

历史版本的补充源码和许可证附件放在各自的发布页，旧安装包及其摘要保持原样。自 0.2.6 起，安装包内也包含许可材料；发布页的对应源码附件另行提供。

如发现附件缺失、源码版本与安装包不一致，或遗漏了必要的修改、依赖和构建步骤，请[提交 Issue](https://github.com/JasperPengC/pp-clash/issues)并注明版本与缺失内容。维护者应补正材料并保留该版本的源码下载入口。
