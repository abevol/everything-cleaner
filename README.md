# Everything Cleaner

基于 Rust + Everything SDK 的极客级垃圾文件清理工具，使用 Everything 搜索引擎实现极速全盘扫描。

## 架构

```
everything-cleaner/
├── assets/Everything64.dll          # 捆绑的 Everything SDK DLL
├── crates/
│   ├── cleaner-core/                # 核心库（FFI + 模型 + 删除）
│   ├── scanner/                     # 扫描器集合
│   │   └── vs.rs                    # Visual Studio 缓存清理
│   └── cleaner-ui/                  # egui 桌面 GUI
└── Cargo.toml
```

## 快速开始

**前置条件：** 确保 [Everything](https://www.voidtools.com) 桌面应用正在运行。

```bash
cargo run --release
```

## 内置扫描器

### Visual Studio 缓存

清理 `.vs/` 目录和 `obj/` 中间文件（C++ / C# 项目），**不清除 `bin/` 目录**。

扫描流程：
1. Everything 全盘搜索 `*.sln / *.slnx`，定位解决方案根目录
2. 在每个根目录下查找 `.vs/` 和 `obj/` 目录
3. 严格验证：`.vs/` 须包含 `.suo` 等 VS 特征文件；`obj/` 须同级有 `.csproj` / `.vcxproj`
4. 以项目为主节点，以树形表格展示结果

## 扩展

实现 `Cleaner` trait 即可新增扫描器：

```rust
pub trait Cleaner: Send + Sync {
    fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn scan(&self) -> Vec<ScanResult>;
}
```

在 `scanner/src/lib.rs` 中导出后，UI 自动发现。

## 技术栈

- **语言**: Rust 1.96+
- **GUI**: eframe 0.31 / egui
- **搜索引擎**: Everything SDK（C FFI，`extern "system"`）
- **Windows API**: `windows` 0.58 crate（`SHFileOperationW` / `DeleteFileW`）

## 许可

MIT
