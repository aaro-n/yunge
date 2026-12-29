# yunge 命令设计 — clap 子命令 + 错误码 + 退出语义（短别名 `yg`）

> **定位**：把 `14-导入CLI工具.md` 的“功能描述”落地为可执行的 `clap` 子命令树。
> **更新日期**：2026-12-29（`55` D-47/D-50 二批收敛；同日 D-53 定物理落位；命名最终口径）
> **权威口径**：客户端二进制统一 **`yunge`**（短别名 **`yg`**，`yunge -v` / `yg -v` 同一程序）；服务端二进制 **`yunge-server`**；`yunge-cli`、`book-import`、`yunge-pack`、`.bookpkg` 均为历史名/历史格式。
> **物理落位（D-53）**：单 Cargo 包多 binary：`src/main.rs` = 服务端 `yunge-server`，`src/bin/yunge.rs` = CLI `yunge`（短别名 `yg`）；不拆 Workspace，不新增独立 crate。
> **P0 / P1 边界（D-47）**：
> - **P0（春节）**：`login`、`upload`（只传原始 PDF）、`config`、`doctor`；认证为 JWT（服务端登录换 token）。
> - **P1**：`pack`（生成 `72` BagIt ZIP 内容包）、`ingest`/`enrich` 等再扩展；不提前实现。
> **通用 CLI 约定（clig.dev / clap 通用做法）**：单一短二进制名 + 子命令；stdout 只输出数据/结果，stderr 输出日志/进度；`--json` 机器可读；`--help/--version` 全局可用；错误非零退出并写 stderr；不得静默降级。
> **设计原则**：所有错误都用 `thiserror` + `ExitCode`，退出码 0/1/2/130 标准化。
> **参考基准**：[clig.dev](https://clig.dev/)、[fd](https://github.com/sharkdp/fd) / [ripgrep](https://github.com/BurntSushi/ripgrep) / [git](https://github.com/git/git) / [cargo](https://github.com/rust-lang/cargo) 的 CLI 设计风格。

---

## 〇、P0 现行命令树（D-47，春节 P0）

```text
yunge
├── login        登录服务端并保存 JWT（交互式或参数）
├── upload       上传原始 PDF 到服务端 inbox/（不提取、不打包）
│   └── <file.pdf>...   --json（可选）
├── config       配置管理（show/path/set）
└── doctor       检查配置、令牌、服务端连通性
```

| 属性 | P0 约定 |
|------|---------|
| 包名/二进制 | `yunge`（短别名 `yg`；服务端 `yunge-server`）；物理位置：`src/bin/yunge.rs`（单包多 binary，D-53） |
| 上传对象 | **仅原始 PDF**；不做提取/chunk/OCR/内容包（P1） |
| 网络协议 | `POST /api/v1/auth/login`、`/api/v1/documents` 上传取预签名 URL、写 `inbox/{drop_id}/original.pdf`、commit 归档（`16` S-4） |
| 错误输出 | stderr 输出 RFC 9457 风格错误（`type/title/status/detail`）；退出码非零 |
| 成功输出 | 默认人类可读；`--json` 输出 JSON（含 document_id、sha256、状态） |
| 禁止 | 不静默本地缓存/重试伪装成功；不写除 `inbox/` 外的 S3 路径 |

### P1 未来扩展（不在 P0 验收）

```text
yunge
├── pack         提取 PDF/EPUB → `72` BagIt ZIP 内容包（含 data/publication.json）
├── inspect      查看文件/内容包元数据
└── validate     校验内容包完整性
```

> `yunge ingest` / `enrich` 是更晚的演进方向（见 `14` 尾部）；重打包不改主包，不重提 PDF。

---

## 一、历史命令树总览（`book-import`，已废弃；不得作为 P0 实现依据）

> ⚠️ **以下 §二及后续章节为旧 `book-import` / `.bookpkg` 设计**：仅供历史参考与实现细节借鉴。现行 CLI 命令与职责以本文件 §〇与 `14` §零为准；旧 `.bookpkg`、拆页、`reupload`、TUS 上传不进入 P0。

```text
book-import
├── process     处理单本书（PDF/EPUB/MOBI/扫描件）
├── batch       批量处理目录
├── upload      上传 .bookpkg 到服务端
├── reupload    路径 A → B 升级：为已有文档补传分页文件
├── validate    校验 .bookpkg 完整性
├── inspect     查看 .bookpkg / 单文件元数据（不处理）
├── config      配置管理（init/show/path）
├── server      与服务端交互（list/info/delete）
└── completion  生成 shell 补全脚本
```

---

## 二、Cargo 依赖

```toml
[dependencies]
clap = { version = "4", features = ["derive", "wrap_help"] }
clap_complete = "4"     # shell 补全
indicatif = "0.17"      # 进度条
thiserror = "1"
anyhow = "1"
tokio = { version = "1", features = ["full"] }
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter", "json"] }
```

---

## 三、命令结构（clap derive）

### 3.1 入口

```rust
// src/main.rs

use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(name = "book-import", version, about, long_about = None)]
struct Cli {
    /// 配置文件路径，覆盖默认 ~/.config/book-import/config.toml
    #[arg(long, global = true)]
    config: Option<PathBuf>,

    /// 详细日志 (-v, -vv, -vvv)
    #[arg(short, long, action = clap::ArgAction::Count, global = true)]
    verbose: u8,

    /// JSON 格式输出（用于脚本消费）
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// 处理单本书并生成 .bookpkg
    Process(ProcessArgs),
    /// 批量处理目录下所有书籍
    Batch(BatchArgs),
    /// 上传 .bookpkg 到服务端
    Upload(UploadArgs),
    /// 校验 .bookpkg
    Validate(ValidateArgs),
    /// 查看元数据（不处理）
    Inspect(InspectArgs),
    /// 配置管理
    #[command(subcommand)]
    Config(ConfigCommands),
    /// 与服务端交互
    #[command(subcommand)]
    Server(ServerCommands),
    /// 生成 shell 补全
    Completion(CompletionArgs),
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    init_logger(cli.verbose);

    let result = match &cli.command {
        Commands::Process(args) => process::run(args, &cli),
        Commands::Batch(args)   => batch::run(args, &cli),
        Commands::Upload(args)  => upload::run(args, &cli),
        Commands::Validate(args) => validate::run(args, &cli),
        Commands::Inspect(args)  => inspect::run(args, &cli),
        Commands::Config(cmd)    => config::run(cmd, &cli),
        Commands::Server(cmd)    => server::run(cmd, &cli),
        Commands::Completion(args) => completion::run(args, &cli),
    };

    match result {
        Ok(code) => code,
        Err(e) => {
            if cli.json {
                eprintln!("{}", serde_json::to_string(&ErrorOutput::from(&e)).unwrap());
            } else {
                e.error();
            }
            e.exit_code()
        }
    }
}
```

### 3.2 process 子命令

```rust
// src/cmd/process.rs

use clap::Args;
use std::path::PathBuf;

#[derive(Args, Debug)]
#[command(about = "处理单本书并生成 .bookpkg")]
pub struct ProcessArgs {
    /// 输入文件路径（PDF/EPUB/MOBI/图片目录）
    pub input: PathBuf,

    /// 输出 .bookpkg 路径
    /// 默认：./{title}.bookpkg
    #[arg(short, long)]
    pub output: Option<PathBuf>,

    /// 处理后自动上传到服务端
    #[arg(long)]
    pub upload: bool,

    /// 强制重新处理（忽略缓存）
    #[arg(long)]
    pub force: bool,

    /// 仅处理特定格式（默认自动检测）
    #[arg(long, value_enum)]
    pub format: Option<DocumentFormat>,

    /// 文档语言（默认自动检测）
    #[arg(long)]
    pub language: Option<String>,

    /// OCR 语言包（仅扫描件，逗号分隔）
    #[arg(long)]
    pub ocr_languages: Option<String>,

    /// 跳过封面生成
    #[arg(long)]
    pub no_cover: bool,

    /// 跳过预览图生成
    #[arg(long)]
    pub no_preview: bool,

    /// 单页图片渲染 DPI（默认 150）
    #[arg(long, default_value = "150")]
    pub dpi: u32,

    /// 并行度（默认 CPU 核数）
    #[arg(long)]
    pub jobs: Option<usize>,

    /// 试运行（不写文件，只输出将做什么）
    #[arg(long)]
    pub dry_run: bool,
}

#[derive(clap::ValueEnum, Clone, Debug)]
pub enum DocumentFormat {
    Pdf,
    Epub,
    Mobi,
    Cbz,
    ScannedPdf,
}
```

### 3.3 batch 子命令

```rust
// src/cmd/batch.rs

#[derive(Args, Debug)]
#[command(about = "批量处理目录下的所有书籍")]
pub struct BatchArgs {
    /// 包含书籍的根目录
    pub input_dir: PathBuf,

    /// 输出目录
    #[arg(short, long, default_value = "./out")]
    pub output_dir: PathBuf,

    /// 递归处理子目录
    #[arg(long, short)]
    pub recursive: bool,

    /// 跳过已存在的 .bookpkg
    #[arg(long)]
    pub skip_existing: bool,

    /// 失败后继续处理其他
    #[arg(long, default_value = "true")]
    pub continue_on_error: bool,

    /// 包含 glob 模式（逗号分隔）
    #[arg(long, default_value = "*.pdf,*.epub,*.mobi")]
    pub include: String,

    /// 排除 glob 模式
    #[arg(long)]
    pub exclude: Option<String>,

    /// 处理后自动上传
    #[arg(long)]
    pub upload: bool,

    /// 并行度
    #[arg(long, default_value = "2")]
    pub jobs: usize,

    /// 进度条（默认开启，CI 环境用 --no-progress 关闭）
    #[arg(long)]
    pub no_progress: bool,
}
```

### 3.4 upload 子命令

```rust
// src/cmd/upload.rs

#[derive(Args, Debug)]
#[command(about = "上传 .bookpkg 到服务端")]
pub struct UploadArgs {
    /// .bookpkg 文件路径（可多个）
    #[arg(required = true)]
    pub files: Vec<PathBuf>,

    /// 服务端地址（覆盖配置）
    #[arg(long)]
    pub server: Option<String>,

    /// API Token（覆盖配置 / 环境变量）
    #[arg(long)]
    pub token: Option<String>,

    /// 上传目标用户名（管理员代上传时用）
    #[arg(long)]
    pub target_user: Option<String>,

    /// 上传完成后删除本地 .bookpkg
    #[arg(long)]
    pub cleanup: bool,

    /// 跳过已存在的文档（基于 sha256）
    #[arg(long, default_value = "true")]
    pub skip_existing: bool,

    /// 失败重试次数
    #[arg(long, default_value = "3")]
    pub retry: u32,
}
```

### 3.5 reupload 子命令（路径 A → B 升级）

> **场景**：用户先用路径 A（Web 直接上传）快速导入 PDF。之后想获得更好的阅读体验
> （单页 PDF + 预览图 + 缩略图），在本地 PC 用 CLI 补传分页文件。

```rust
// src/cmd/reupload.rs

#[derive(Args, Debug)]
#[command(
    about = "为已导入的文档生成分页文件并补传（路径 A → B 升级）",
    long_about = "对已通过 Web 上传的文档，在本地进行物理拆页/渲染预览图/生成缩略图，上传到已有文档下。\n服务端只需解析 .bookpkg 中的 pages/images/thumbs 部分，不重新创建文档记录。"
)]
pub struct ReuploadArgs {
    /// 原 PDF/EPUB 文件路径（本地文件）
    #[arg(required = true)]
    pub file: PathBuf,

    /// 服务端文档 ID（在 Web 界面的文档详情页查看）
    #[arg(long, required = true)]
    pub doc_id: i32,

    /// 服务端地址
    #[arg(long)]
    pub server: Option<String>,

    /// API Token
    #[arg(long)]
    pub token: Option<String>,
}
```

服务端 API：

```
PUT /api/v1/documents/{doc_id}/pages
Content-Type: multipart/form-data
Body: .bookpkg 文件（仅解析 pages/images/thumbs，忽略 package.json 中的元数据和 document_content 数据）

服务端操作：
  ├─ 验证 doc_id 存在且 import_source = 'A'
  ├─ 解包 → pages/*.pdf → S3
  ├─        images/*.webp → S3
  ├─        thumbs/*.jpg → S3
  ├─ UPDATE documents SET import_source = 'B', updated_at = NOW()
  └─ 返回 200
```

### 3.6 inspect 子命令

```rust
// src/cmd/inspect.rs

#[derive(Args, Debug)]
#[command(about = "查看文件或 .bookpkg 的元数据（不处理）")]
pub struct InspectArgs {
    /// 文件路径（.pdf/.epub/.bookpkg）
    pub file: PathBuf,
}
```

输出示例：
```
📖 三体.epub
   ID:        urn:uuid:...
   Title:     三体
   Authors:   刘慈欣
   Language:  zh
   Format:    application/epub+zip
   Chapters:  34
   Total:     285,000 chars
   Package:   2.3 MB
   Series:    地球往事三部曲 #1
```

### 3.6 validate 子命令

```rust
// src/cmd/validate.rs

#[derive(Args, Debug)]
#[command(about = "校验 .bookpkg 完整性")]
pub struct ValidateArgs {
    /// .bookpkg 文件
    pub file: PathBuf,

    /// 严格模式（检查 sha256）
    #[arg(long)]
    pub strict: bool,
}
```

### 3.7 config 子命令

```rust
// src/cmd/config.rs

#[derive(Subcommand, Debug)]
pub enum ConfigCommands {
    /// 初始化默认配置
    Init {
        /// 配置文件路径
        #[arg(long)]
        path: Option<PathBuf>,
        /// 强制覆盖
        #[arg(long)]
        force: bool,
    },
    /// 显示当前配置（脱敏）
    Show,
    /// 显示配置文件路径
    Path,
    /// 设置某项配置
    Set {
        /// key (如 "server.url" 或 "ocr.languages")
        key: String,
        /// value
        value: String,
    },
}
```

### 3.8 server 子命令

```rust
// src/cmd/server.rs

#[derive(Subcommand, Debug)]
pub enum ServerCommands {
    /// 测试连接
    Ping,
    /// 列出已上传的文档
    List {
        #[arg(long)]
        limit: Option<u32>,
        #[arg(long)]
        offset: Option<u32>,
    },
    /// 显示文档详情
    Info { id: i32 },
    /// 删除文档（管理员）
    Delete {
        id: i32,
        /// 跳过确认
        #[arg(long)]
        yes: bool,
    },
}
```

### 3.9 completion 子命令

```rust
// src/cmd/completion.rs

use clap::CommandFactory;

#[derive(Args, Debug)]
#[command(about = "生成 shell 补全脚本")]
pub struct CompletionArgs {
    /// Shell 类型
    #[arg(value_enum)]
    pub shell: Shell,
}

#[derive(clap::ValueEnum, Clone, Debug)]
pub enum Shell {
    Bash,
    Zsh,
    Fish,
    PowerShell,
    Elvish,
}

pub fn run(args: &CompletionArgs) -> Result<ExitCode, AppError> {
    let mut cmd = Cli::command();
    let name = cmd.get_name().to_string();
    let bin = cmd.get_bin_name().unwrap_or(&name).to_string();
    
    clap_complete::generate(args.shell, &mut cmd, bin, &mut std::io::stdout());
    Ok(ExitCode::SUCCESS)
}
```

---

## 四、输出格式

### 4.1 人类可读（默认）

```
📦 三体.bookpkg
   ✅ 解析：EPUB，34 章节
   ✅ 封面：2.3 MB
   ✅ 文本提取：285,000 字
    ✅ 提取原文与页/章节定位；不生成在线搜索分词结果
   ✅ 预览图：34 张，1.2 MB 总
   ⏱️  耗时：8.3 秒
   📁 输出：/out/三体.bookpkg (45 MB)
```

### 4.2 JSON（--json 模式）

```json
{
  "status": "ok",
  "result": {
    "input": "/books/三体.epub",
    "output": "/out/三体.bookpkg",
    "format": "epub",
    "chapters": 34,
    "total_chars": 285000,
    "cover_size": 2359296,
    "preview_size": 1258291,
    "package_size": 47185920,
    "duration_ms": 8300
  }
}
```

### 4.3 进度条

```
[00:00:03] ███████████████░░░░░░░░ 60%  章节 21/34  三体.epub
```

---

## 五、退出码（标准化）

```rust
// src/util/errors.rs

use std::process::ExitCode;

#[derive(thiserror::Error, Debug)]
pub enum CliError {
    /// 通用错误（默认 1）
    #[error("{0}")]
    General(String),

    /// 输入文件不存在
    #[error("文件不存在: {0}")]
    FileNotFound(PathBuf),

    /// 格式不支持
    #[error("不支持的格式: {0}")]
    UnsupportedFormat(String),

    /// 处理失败（OCR/解析/编码）
    #[error("处理失败: {0}")]
    Processing(String),

    /// 网络错误
    #[error("网络错误: {0}")]
    Network(String),

    /// 认证失败
    #[error("认证失败")]
    Auth,

    /// 用户中断 (Ctrl+C)
    #[error("用户中断")]
    Interrupted,

    /// 配置错误
    #[error("配置错误: {0}")]
    Config(String),
}

impl CliError {
    pub fn exit_code(&self) -> ExitCode {
        match self {
            Self::Interrupted => ExitCode::from(130),  // 128 + SIGINT
            Self::Auth => ExitCode::from(77),          // EX_NOPERM
            Self::FileNotFound(_) | Self::UnsupportedFormat(_) => ExitCode::from(2),
            _ => ExitCode::FAILURE,                    // 1
        }
    }
}
```

| 退出码 | 含义 |
|:---:|------|
| 0 | 成功 |
| 1 | 通用错误 |
| 2 | 输入参数错误 |
| 77 | 认证失败 |
| 130 | Ctrl+C 中断（与 Unix 约定一致） |

---

## 六、错误输出（与日志分离）

```
stdout → 正常输出（结果、进度）
stderr → 错误 + 日志
```

```rust
// 输出错误到 stderr
e.error();  // eprintln!("Error: {e}")
```

让 shell 脚本可以这样用：
```bash
output=$(book-import process book.pdf --json) || {
    echo "处理失败，详见 $output" >&2
    exit 1
}
```

---

## 七、配置加载

```rust
// src/config/app_config.rs

use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize, Default)]
pub struct CliConfig {
    pub server: ServerConfig,
    pub ocr: OcrConfig,
    pub pages: PagesConfig,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct ServerConfig {
    pub url: String,
    /// 可用环境变量 BOOK_TOKEN 覆盖
    pub token: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct OcrConfig {
    pub engine: String,           // "tesseract" | "none"
    pub languages: Vec<String>,   // ["chi_sim", "eng"]
    pub auto_language: bool,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct PagesConfig {
    pub image_dpi: u32,
    pub image_format: String,     // "webp" | "png" | "jpg"
    pub image_quality: u8,        // 1-100
    pub generate_pdf: bool,
    pub thumb_width: u32,
}

impl CliConfig {
    pub fn load(path: Option<&Path>) -> Result<Self, CliError> {
        let path = path
            .map(Path::to_path_buf)
            .or_else(default_config_path)
            .ok_or_else(|| CliError::Config("找不到配置文件".into()))?;

        let content = std::fs::read_to_string(&path)
            .map_err(|e| CliError::Config(format!("读取失败: {}", e)))?;
        let mut cfg: Self = toml::from_str(&content)
            .map_err(|e| CliError::Config(format!("解析失败: {}", e)))?;

        // 环境变量覆盖
        if let Ok(token) = std::env::var("BOOK_TOKEN") {
            cfg.server.token = token;
        }
        Ok(cfg)
    }
}

fn default_config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("book-import").join("config.toml"))
}
```

---

## 八、典型用例

### 8.1 单文件处理

```bash
# 处理 PDF → 本地 .bookpkg
$ book-import process 三体.pdf
📦 三体.bookpkg
   ✅ ...

# 处理 + 自动上传
$ book-import process 三体.pdf --upload
✅ 已上传到 https://my-books.example.com

# 试运行（不写文件）
$ book-import process 三体.pdf --dry-run --json
```

### 8.2 批量处理

```bash
# 处理目录下所有书
$ book-import batch ~/Books/ --output ~/pkg/ --recursive --upload --jobs 4

# 只处理 PDF
$ book-import batch ~/Books/ --include "*.pdf"
```

### 8.3 管道化（CI / 脚本）

```bash
# 处理 → 上传 → 删除本地
$ book-import process a.pdf --json | tee /tmp/a.json \
  && book-import upload a.bookpkg --cleanup
```

### 8.4 运维命令

```bash
# 检查服务端连接
$ book-import server ping
✅ 200 OK, 32 文档

# 查看已上传
$ book-import server list --limit 5

# 删除（带确认）
$ book-import server delete 42
确认删除 #42 (深入理解计算机系统)? [y/N] y
✅ 已删除
```

---

## 十三、与现有文档的关系（历史口径；现行目录见 `79`）

> ⚠️ 下表中的 `06`/Workspace/独立 crate 已过时（D-45/D-53：单 crate `src/base/` + `src/api/` + `src/features/`；CLI 位于 `src/bin/yunge.rs`，不拆 crate）。

| 文档 | 关系 | 备注 |
|------|------|------|
| `14-导入CLI工具.md` | 父文档，本文件是它的 clap 命令落地 | |
| `06-Rust项目结构.md` | 代码组织（Go 旧路径 `src/cmd/`） | `book-import` 为独立 Cargo crate，非服务端子模块 |
| `14-导入CLI工具.md` | 父文档 | book-import 独立项目的整体设计 |
| `38-发布与CI.md` | CI 环境中调用 `book-import` 的命令样例 | |
| `16-S3存储方案.md` | upload 子命令上传到 S3 | |

---

## 十一、TUS 断点续传上传

> **来源**：`53-技术吸收与溯源指南.md §51`。filebrowser 的 `http/tus_handlers.go` 实现了 TUS（Resumable Uploads）协议。

### 十一.1 为什么需要 TUS

| 场景 | 普通 HTTP PUT | TUS 协议 |
|------|:---:|:---:|
| PDF >500MB、网络不稳定 | ❌ 中断后重传全部 | ✅ **断点续传** |
| 并发上传多本书 | 串行等待 | ✅ 并行分块 |
| 上传进度可见 | 需自己实现 | ✅ `Upload-Metadata` + `Upload-Offset` 头 |
| 服务端校验 | 一次性 | ✅ 逐块校验 sha256 |

### 十一.2 新增子命令

```rust
// src/cmd/upload_tus.rs

#[derive(Args, Debug)]
#[command(about = "上传文件和可选分页内容到服务端（支持 TUS 断点续传）")]
pub struct UploadArgs {
    /// 文件路径（.bookpkg / .pdf / .epub）
    pub file: PathBuf,

    /// 目标方向（可选）
    #[arg(long)]
    pub direction: Option<Vec<String>>,

    /// 目标标签（可选）
    #[arg(long)]
    pub tags: Option<Vec<String>>,

    /// 服务端地址
    #[arg(long)]
    pub server: Option<String>,

    /// API Token
    #[arg(long)]
    pub token: Option<String>,

    // === 新增：TUS 断点续传标志 ===

    /// 启用 TUS 断点续传（>100MB 自动启用）
    #[arg(long)]
    pub tus: bool,

    /// TUS 分块大小（字节，默认 10MB）
    #[arg(long, default_value = "10485760")]
    pub chunk_size: u64,
}
```

### 十一.3 TUS 上传流程

```
Client (book-import CLI)              Server (book-server)
│                                        │
│ POST /api/v1/uploads                  │
│   Upload-Length: 524288000             │
│   Upload-Metadata: filename base64,... │
│ ──────────────────────────────────────→│
│ ← 201 Created                          │
│   Location: /api/v1/uploads/{id}       │
│                                         │
│ PATCH /api/v1/uploads/{id}             │
│   Upload-Offset: 0                     │
│   Content-Type: application/offset+oct │
│   [chunk 0: 0-10MB]                    │
│ ──────────────────────────────────────→│
│ ← 204 No Content                        │
│   Upload-Offset: 10485760              │
│                                         │
│ ... (网络中断，CLI 重启)                │
│                                         │
│ HEAD /api/v1/uploads/{id}              │
│ ──────────────────────────────────────→│
│ ← 200 OK                                │
│   Upload-Offset: 314572800             │
│                                         │
│ PATCH /api/v1/uploads/{id}             │  ← 从断点继续！
│   Upload-Offset: 314572800             │
│   [chunk 30: 300-310MB]                │
│ ──────────────────────────────────────→│
│ ← 204 / 200 (完成)                     │
```

### 十一.4 服务端实现要点

```rust
// crates/book-server-api/src/routes/upload_tus.rs

// 依赖 tus-server crate（或自实现轻量版）
// - POST /api/v1/uploads 创建上传会话
// - HEAD /api/v1/uploads/{id} 查询当前偏移量
// - PATCH /api/v1/uploads/{id} 接收分块
// - DELETE /api/v1/uploads/{id} 取消上传

// 每个上传会话对应一个临时目录：
// /tmp/tus/{upload_id}/chunk_0000, chunk_0001, ...
// 完成后合并 → S3 存储
```

> **依赖**：`Cargo.toml` 添加 `tus-async` (Rust TUS client crate)，服务端可参考 `axum` + `tower-http` 的 `Body::channel()` 流式读取。

---

## 2026-12 追加：命令形态演进指针

- 12 月讨论定稿的命令形态为 `yunge ingest` / `yunge enrich` 解耦（不重提 PDF、主包不变）；六阶段流水线、产物清单、探针隔离规则详见 `14-导入CLI工具.md` 尾部"2026-12 追加"节与 `99-归档/2026-12-29-春节前集中讨论/D`。本文件的 `book-import` 子命令树在 CLI 重写时向该形态靠拢，包契约以 `72` 为准。
