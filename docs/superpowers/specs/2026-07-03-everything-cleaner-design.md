# Everything Cleaner — 设计文档

## 概述

Everything Cleaner 是一款基于 Rust + Everything SDK 的极客级垃圾文件清理工具。以 Everything 搜索引擎为底座，提供极速的全盘扫描能力，并通过可扩展的清理器架构支持多种垃圾类型。

## 架构

```
everything-cleaner/                    # workspace 根
├── Cargo.toml                         # workspace 定义
├── assets/
│   └── Everything64.dll               # 捆绑的 SDK DLL
│
└── crates/
    ├── cleaner-core/                  # 核心库
    │   ├── src/
    │   │   ├── lib.rs                 # 公开 API
    │   │   ├── everything.rs          # Everything64.dll raw FFI + 安全封装
    │   │   ├── models.rs              # GarbageItem, ScanResult, Cleaner trait
    │   │   └── trash.rs               # 回收站/永久删除
    │   └── Cargo.toml
    │
    ├── scanner/                       # 扫描器集合
    │   ├── src/
    │   │   ├── lib.rs                 # 注册所有扫描器
    │   │   ├── vs.rs                  # Visual Studio 缓存清理器
    │   │   └── ...                    # 未来其他扫描器
    │   └── Cargo.toml
    │
    └── cleaner-ui/                    # egui 前端
        ├── src/
        │   ├── main.rs                # eframe 入口
        │   └── ui.rs                  # 主界面
        └── Cargo.toml
```

## Cleaner trait

```rust
pub struct GarbageItem {
    pub name: String,          // 文件/文件夹名
    pub path: PathBuf,         // 完整路径
    pub size: u64,             // 字节数
    pub is_dir: bool,          // 是否为文件夹
}

pub struct ScanResult {
    pub project_name: String,  // 项目显示名称
    pub project_root: PathBuf, // 项目根目录
    pub items: Vec<GarbageItem>,
}

pub trait Cleaner {
    fn name(&self) -> &'static str;
    fn description(&self) -> &'static str;
    fn scan(&self) -> Vec<ScanResult>;
}
```

- 每个 `ScanResult` 对应一个"项目"主节点
- `items` 是该项目的垃圾文件/文件夹列表
- UI 加载所有 `Box<dyn Cleaner>`，用户选择扫描器

## VsScanner 实现（scanner/vs.rs）

**扫描流程：**
1. Everything 搜索 `*.sln / *.slnx`，全盘查找
2. 每个解决方案的目录作为 `project_root`
3. 在每个 `project_root` 下查找：
   - `.vs/` 目录 — 整个标记为垃圾
   - `obj/` 目录（递归层级，如 `src/project/obj/`）— 整个标记为垃圾
4. 严格验证：
   - `.vs/` → 验证目录内存在 `.suo` 等 VS 特征文件
   - `obj/` → 验证同级目录有 `.csproj` 或 `.vcxproj`
5. 文件大小通过 Everything `Everything_GetResultSize` + 目录递归计算
6. 构建 `Vec<ScanResult>`

**不清理：**
- `bin/` 目录
- 源码文件
- 任何无法通过严格验证的目录

## Everything FFI（cleaner-core/everything.rs）

- 编译时链接 `Everything64.lib` + 运行时加载 `Everything64.dll`
- 封装核心函数：`Everything_SetSearchW`、`Everything_SetRequestFlags`、`Everything_QueryW`、`Everything_GetNumResults`、`Everything_GetResultFullPathNameW`、`Everything_GetResultSize`
- 提供 `EverythingSearch::new(query) -> Vec<SearchResult>` 安全接口

## UI 设计（cleaner-ui）

**布局（自上而下）：**
1. 顶部工具栏：扫描器下拉框 + [开始扫描] [清除选中] [全选/取消] 按钮
2. 统计栏：总大小 / 已选大小
3. 主区域：树形表格，每行含 checkbox
   - 项目主节点（可折叠展开）
   - 子节点（垃圾文件/文件夹）
   - 列：名称 | 大小（智能格式化） | 路径
4. 状态栏

**交互规则：**
- 父节点勾选 → 自动勾选所有子节点
- 全部子节点勾选 → 自动勾选父节点
- 取消父节点 → 取消所有子节点
- 删除确认弹窗 → 选择回收站或永久删除
- 大小格式化：B/KB/MB/GB/TB，两位小数

## 删除操作（cleaner-core/trash.rs）

- 默认使用回收站（`IFileOperation` Win32 API 或 `Shell32.SHFileOperationW`）
- 用户可在删除确认时选择"永久删除"
- 删除前检查文件是否存在，避免重复操作
- 返回每个文件的删除结果（成功/失败+原因）

## 依赖

```toml
# cleaner-core
[dependencies]
windows = { version = "0.58", features = ["Win32_Storage_FileSystem", "Win32_UI_Shell"] }

# scanner
[dependencies]
cleaner-core = { path = "../cleaner-core" }

# cleaner-ui
[dependencies]
eframe = "0.31"
cleaner-core = { path = "../cleaner-core" }
scanner = { path = "../scanner" }

[build-dependencies]
# 用于链接 Everything64.lib
```

## 不包含的范围（v1 不做）

- 扫描结果缓存/增量扫描
- 清除历史记录/日志
- 定时自动清理
- 排除路径配置（可考虑在配置文件中静态配置）
- 多线程/异步扫描（vs 扫描器已经是单线程 Everything 查询 + 文件系统确认，当前够用）
