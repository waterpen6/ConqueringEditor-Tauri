# 世界征服者 2 可视化编辑器

**ConqueringEditor** 是面向《世界征服者 2》MOD 创作者的 Windows 桌面编辑器。它将剧本编排、地图配置、素材管理和 Android 工程构建整合到同一工作区，支持在已有工程上继续创作。

界面使用 Vue 3、TypeScript 和 PixiJS，桌面应用基于 Tauri 2，工程读写、数据校验和构建任务由 Rust 实现。

## 主要功能

- **剧本与事件**：编辑战役、国家、外交关系、部队初始部署及事件触发条件。
- **地图与地块**：配置地块归属、建筑、收益、通行方向和行动力消耗，与地图编辑器交换地图。
- **兵种与素材**：管理兵种、将领、卡牌、旗帜、界面图像和音频资源。
- **工程管理**：支持编辑历史、工作副本恢复、工程导出和旧工程迁移。

## 从源码运行

### 开发环境

| 依赖 | 要求 |
| --- | --- |
| 操作系统 | Windows x64 |
| Node.js / npm | Node.js 22.16.0、npm 10.9.2，见 [package.json](package.json) |
| Rust | 使用 [rustup](https://rustup.rs/) 安装，版本及编译目标由 [rust-toolchain.toml](rust-toolchain.toml) 指定 |
| C++ 工具链 | Visual Studio 2022 Build Tools，包含“使用 C++ 的桌面开发”、MSVC x64 工具和 Windows SDK |
| 桌面运行时 | Microsoft Edge WebView2 Runtime，参见 [Tauri 环境配置](https://v2.tauri.app/start/prerequisites/) |

### 准备源码

本仓库通过 npm 本地路径引用 [WC2-Map-Editor](https://github.com/waterpen6/WC2-Map-Editor) 中的地图编解码、校验和渲染模块。在同一工作目录中克隆两个仓库：

```sh
git clone https://github.com/waterpen6/ConqueringEditor-Tauri.git
git clone https://github.com/waterpen6/WC2-Map-Editor.git
```

目录结构如下：

```text
workspace/
├── ConqueringEditor-Tauri/
│   ├── src/
│   └── src-tauri/
└── WC2-Map-Editor/
    └── packages/
```

从 `workspace/` 开始执行：

```sh
cd WC2-Map-Editor
npm ci
cd ../ConqueringEditor-Tauri
npm ci
npm run tauri -- dev
```

Tauri 会自动启动前端开发服务器。仅运行 `npm run dev` 时，浏览器无法调用桌面端的文件、工程和构建命令。

### 打包 Windows 应用

在 `ConqueringEditor-Tauri/` 根目录执行：

```sh
npm run build:windows
```

默认的 NSIS 安装包输出到 `src-tauri/target/release/bundle/nsis/`。其他开发命令：

| 命令 | 用途 |
| --- | --- |
| `npm run build` | 检查前端类型并生成 `dist/` |
| `npm run check:rust` | 检查 Rust 工作区及各编译目标 |
| `npm run lint:rust` | 使用 Clippy 检查 Rust 代码 |

## 使用游戏工程

启动编辑器后，选择已有的兼容游戏工程根目录。需要重绘边界或分割合并地块时，可在 `WC2-Map-Editor` 中编辑地图，再回到本工具配置剧本和驻军。

构建编辑器安装包与构建游戏 APK 是两个独立流程。构建 APK 需要另行准备有权使用的游戏工程、与其构建配置匹配的 JDK、Android SDK 和 NDK。已有应用的签名资料由工程持有者管理。

## 代码结构

| 目录 | 职责 |
| --- | --- |
| [src/](src/) | 编辑界面、工作区状态、地图渲染与交互 |
| [src-tauri/src/](src-tauri/src/) | 桌面应用入口、系统集成与命令注册 |
| [src-tauri/crates/](src-tauri/crates/) | 数据适配、存储、历史记录、模拟与构建 |
| [protocol/](protocol/) | 工程、地图和跨编辑器交换格式的版本化定义 |

## 参与贡献

提交问题时，请注明编辑器版本、操作系统、复现步骤和预期结果。涉及工程读写或地图交换的改动，请在 Pull Request 中说明旧工程如何读取、保存和恢复，以及对另一编辑器的影响。请勿在公开附件中包含签名文件、密码或私人工程数据。

## 许可证

本项目为独立的社区工具，与 EasyTech 无隶属关系。编辑器自有代码采用 [MIT 许可证](LICENSE)。第三方组件遵循各自的许可，详见 [音频工具声明](src-tauri/resources/audio-tools/NOTICE.txt) 和 [APK 校验工具声明](src-tauri/crates/remake-build/tools/apk-verifier/NOTICE)。游戏本体、商标及第三方素材的权利归各自权利人所有。
