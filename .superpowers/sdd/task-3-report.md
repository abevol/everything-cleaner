# Task 3: cleaner-core — Everything FFI

## 实现内容

在 `crates/cleaner-core/src/everything.rs` 中编写了 Everything64.dll 的 FFI 绑定：

- **FFI 声明**：11 个 `extern "system"` 函数（`__stdcall` 调用约定），对应 Everything SDK 核心 API
- **`EverythingSearch` struct**：提供安全的 `search()` 方法，封装了 reset → set flags → set query → query → iterate results 的完整流程
- **`SearchResult`**：返回结果，包含 `path`（PathBuf）、`size`（u64）、`is_folder`（bool）
- **`lib.rs`**：添加 `pub use everything::EverythingSearch;`

## 测试结果

```
cargo check -p cleaner-core
Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.39s
```

✅ 编译通过

## 变更文件

| 文件 | 操作 |
|------|------|
| `crates/cleaner-core/src/everything.rs` | 覆盖写入（原为空文件） |
| `crates/cleaner-core/src/lib.rs` | 添加 `pub use everything::EverythingSearch;` |

## 自查发现

- Everything64.dll 必须在运行时可用（通过 build.rs 编译期链接），且 Everything 桌面应用需正在运行
- 查询语法使用 Everything 原生语法（如 `*.sln | *.slnx`）
- `Everything_GetResultSize` 使用 `LARGE_INTEGER`（x64 下即 i64）

## 问题

无
