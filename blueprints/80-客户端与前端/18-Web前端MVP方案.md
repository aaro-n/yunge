# Web 前端 MVP 方案 — React + Vite + TypeScript + Tailwind（可选/最好有；不作为春节 P0 验收）

> **更新日期**：2026-12-30（补充 Web 部署策略：一体式优先、分离式预留；`55` D-44/D-55：服务端不要求网页，P0 不要求 Web）
> 🔴 **P0 / P1 边界**：春节 P0 = Windows 基础客户端 + 服务端 REST API（服务端不要求网页界面）；**P0 不要求实现 Web 网页端，不将网页列入验收**；有余力时再补齐基础网页，直接接同一 `/api/v1` + OpenAPI。本文为可选 Web 方案；未来部署策略见 §9.3。
>
> **设计原则**：AI 友好、单人体量、最小依赖、渐进增强。

---

## 一、三大项目前端方案调研结论

| | Kavita | Komga | Calibre-Web |
|---|---|---|---|
| **架构** | Angular 21 SPA | Vue 2 SPA | Flask SSR (Jinja2) |
| **UI 框架** | Bootstrap 5 + ng-bootstrap | Vuetify 2 (Material) | Bootstrap 3 + jQuery |
| **PDF 阅读** | ngx-extended-pdf-viewer (PDF.js) | Readium 引擎 | 原生 PDF.js |
| **EPUB 阅读** | 自研 EPUB.js 风格 | Readium 引擎 | EPUB.js |
| **漫画阅读** | 自研 Canvas 渲染器（6种模式） | v-carousel + 懒加载 | kthoom.js + Web Worker |
| **状态管理** | RxJS + Angular Signals | Vuex + persistedstate | 无（服务端 Session） |
| **实时通信** | SignalR WebSocket（30+ 事件） | SSE (EventSource) | AJAX (jQuery) |
| **构建工具** | Angular CLI (esbuild) | Vue CLI 5 (Webpack) | 无（传统 SSR） |

**关键发现**：
1. 阅读器是核心复杂度——三个项目都为 PDF/EPUB/漫画写了独立组件
2. Kavita 的 Canvas 自研太重，MVP 不需要；Komga 的 Vue 2 已过时
3. Calibre-Web 的 SSR 翻页整页刷新，2026 年不应该这么做
4. 实时通信不是必须的——Komga 用 SSE 做事件推送最轻量

---

## 二、技术选型

### 2.1 选型逻辑

> **核心理由**：React 是 AI 编程质量最高的前端框架。JSX 纯 JavaScript，AI 生成代码准确率远超 Angular 模板语法和 Vue SFC。

| | Angular | Vue | React ✅ |
|---|---|---|---|
| AI 生成准确率 | 低（装饰器 + 模板） | 中（SFC 多语法混合） | **高**（JSX = 纯 JS） |
| PDF 生态 | ngx-extended-pdf-viewer | 无成熟方案 | **react-pdf**（100万周下载） |
| 学习曲线 | 陡 | 平 | 平 |
| 包体积 | 大 | 中 | 小（Vite tree-shaking） |
| 本项目适合度 | 过度设计 | 可选 | **最合适** |

### 2.2 技术栈

```
React 19 + TypeScript 5.7
├── 构建: Vite 6
├── CSS: Tailwind CSS 4
├── UI 组件: shadcn/ui（复制源码，按需引入）★
│     📖 源码参考：[shadcn-ui/ui](https://github.com/shadcn-ui/ui) `apps/v4/`（Registry 系统）
│     组件实现位于 `packages/cli/src/`（CLI 工具源码）
├── 路由: react-router-dom v7
├── 服务端状态: @tanstack/react-query（TanStack Query v5）★ 异步缓存 + 自动重取
├── 客户端状态: zustand（仅 UI 状态：token、阅读器位置、缩放等）
├── HTTP + 类型: openapi-fetch（从 OpenAPI JSON 自动生成类型安全的 client）★
│     ^^^ 后端 utoipa → openapi-typescript → schema.ts → openapi-fetch 消费
│     不用手写类型——代码生成防低级错误，字段改名编译报错
│     📖 生成链参考：[openapi-ts/openapi-typescript](https://github.com/openapi-ts/openapi-typescript)
│     `packages/openapi-typescript/`（核心生成器）+ `packages/openapi-fetch/`（类型安全 client）
│     + `packages/openapi-react-query/`（TanStack Query 桥接，自动 throw error）
├── PDF 阅读: react-pdf（基于 PDF.js）
├── EPUB 阅读: epubjs
├── 虚拟滚动: @tanstack/react-virtual
├── SSE: @microsoft/fetch-event-source（支持 JWT Header 的 SSE）★
│     📖 来源：[Azure/fetch-event-source](https://github.com/Azure/fetch-event-source)
│     `src/index.ts` — `fetchEventSource(url, { headers, signal, onmessage })`
├── 拖拽上传: react-dropzone（零样式，仅 hooks；P1 内容包流程只收 `yunge` 内容包；P0 原始 PDF 上传走 Windows/CLI）
├── 表单: react-hook-form + zod
└── 搜索：当前仅元数据搜索；正文搜索提交原始查询，由服务端按三模式处理（`native` 默认 / `pgroonga_full` 可选 / `external` 第三方首选 SeekStorm，按 `55` D-63 暂缓启用，`55` D-37/D-62）。客户端不承担在线分词；正文搜索实现随 `60` v7.5 契约推进
```

### 2.3 为什么是这些？

| 选择 | 替代方案 | 理由 |
|------|---------|------|
| **TanStack Query** | 手写 fetch + zustand（把数据存客户端状态） | 自动缓存/去重/后台刷新/乐观更新——现成库，不用手写轮子 |
| **zustand** | Redux / Jotai | 最轻（1KB），仅用于本地 UI 状态，不存服务端数据 |
| **openapi-fetch** | 手写 fetch / axios | 后端 OpenAPI spec → 自动生成类型安全 client，字段改名编译报错，非开发人员也能放心改 API |
| **shadcn/ui** | MUI / Ant Design | 复制源码而非 npm 安装，打包体积最小 |
| **Tailwind** | CSS Modules | 原子化 CSS，AI 生成最准，零命名成本 |
| **react-pdf** | 直接 PDF.js | React 组件封装，省去 DOM 操作 |
| **@tanstack/react-virtual** | react-window | 支持动态高度（EPUB 章节不等高） |
| **react-hook-form** | Formik | 性能最好（非受控），zod 集成最简 |
| **zod** | yup | TypeScript-first，类型推导完美 |
| **react-dropzone** | 手写 drag/drop | 零样式，仅 hooks。拖拽上传无需额外 npm 包 |
| **fetch-event-source** | 原生 EventSource | 原生不支持自定义 Header（如 JWT Authorization），这个库支持 |

### 2.4 不装的依赖

| 不装 | 理由 |
|------|------|
| ❌ axios | `openapi-fetch` 类型安全替代 |
| ❌ Redux | TanStack Query + zustand 替代 |
| ❌ MUI / Ant Design | shadcn/ui 替代 |
| ❌ moment.js | `Intl.DateTimeFormat` 原生 |
| ❌ lodash | `Array.map/filter/reduce` 原生够用 |

> **React 19 兼容提醒**：`react-pdf` 等底层库的 peer dependencies 可能还锁在 React 18——遇到版本冲突时使用 `npm install --legacy-peer-deps`。核心阅读器组件做好 Error Boundary。

> **Phase 2 可选瘦身**：通过 `@preact/preset-vite` 编译期把 React 替换为 Preact（3KB 替代 100KB+），零代码改动。在 Vite 构建中测试通过后保留。

---

## 三、项目结构（特征目录，2 层）

> **架构原则**：按业务功能切片，而非按文件类型分目录。与后端 Cargo Workspace 的物理隔离一一对应。
>
> 不是标准 FSD 五层（shared/entities/features/widgets/pages）——那是 50 人团队用的。本项目 1 人, ~8 个 feature, 只需要 **`api/`（数据） + `features/`（业务）** 两层。

```
web/
├── index.html
├── package.json
├── tsconfig.json
├── vite.config.ts
├── tailwind.config.ts
│
├── public/
│   └── favicon.svg
│
└── src/
    ├── main.tsx                  # 入口
    ├── App.tsx                   # 根组件（路由 + 布局 + TanStack QueryProvider）
    │
    ├── api/                      # ★ 数据层：所有后端通信集中于此
    │   ├── client.ts             # fetch 封装：token 注入 + 401 拦截 + JSON 解析
    │   ├── schema.ts             # openapi-typescript 自动生成（~30KB，git add）
    │   └── queries/              # TanStack Query hooks
    │       ├── documents.ts      # useDocuments, useDocument, useUpload, useRename, useDelete
    │       ├── annotations.ts    # useAnnotations, useCreateAnnotation
    │       ├── search.ts         # useSearch（发送原始查询）
    │       ├── progression.ts    # useSaveProgression
    │       └── auth.ts           # useLogin, useRegister, useCurrentUser
    │
    ├── features/                 # ★ 业务层：每个目录 = 一个完整业务单元
    │   ├── reader/               # PDF 阅读器（路径 /read/:id）
    │   │   ├── ReaderPage.tsx    # 页面组件
    │   │   ├── PageRenderer.tsx  # 两层渲染（预览图 → react-pdf 替换）
    │   │   ├── AnnotationLayer.tsx # 高亮/笔记覆盖层
    │   │   ├── ThumbnailStrip.tsx # 底部缩略图导航
    │   │   └── readerStore.ts    # zustand: currentPage, scale, pageUrls
    │   ├── library/              # 书架（路径 /library）
    │   │   ├── LibraryPage.tsx
    │   │   ├── BookCard.tsx      # 书卡片（缩略图 + 标题 + 进度）
    │   │   ├── BookGrid.tsx      # 卡片网格
    │   │   └── UploadButton.tsx  # 上传按钮 + 进度条
    │   │                          # 📖 UI 交互参考：Hoarder（<https://github.com/hoarder-app/hoarder>）
    │   │                          #    瀑布流网格 / 批量选中删除 / 卡片 DropdownMenu 操作菜单
    │   ├── search/               # 搜索（路径 /search）
    │   │   ├── SearchPage.tsx
    │   │   ├── SearchBar.tsx     # 搜索框
    │   │   └── segment.ts        # 可选的搜索输入辅助（不得改写 API 契约）
    │   ├── book-detail/          # 书详情（路径 /books/:id）
    │   │   └── BookDetailPage.tsx # 元数据 + 页码 + 标注列表
    │   ├── annotation/           # 标注管理
    │   │   └── NotePopover.tsx   # 标注弹窗（创建/编辑/删除笔记）
    │   ├── auth/                 # 认证
    │   │   ├── LoginPage.tsx     # 路径 /login
    │   │   ├── RegisterPage.tsx  # 路径 /register
    │   │   ├── authStore.ts      # zustand: token + user（persist to localStorage）
    │   │   └── AuthGuard.tsx     # 路由守卫（未登录 → /login）
    │   ├── settings/             # 设置（路径 /settings）
    │   │   └── SettingsPage.tsx  # 密码/API Key/主题
    │   └── home/                 # 首页（路径 /）
    │       └── HomePage.tsx      # 最近阅读 + 快捷搜索
    │
    ├── shared/                   # ★ 跨 feature 共享
    │   ├── ui/                   # shadcn/ui 基础组件
    │   ├── layout/
    │   │   ├── Shell.tsx         # 全局布局（Navbar + Sidebar + 内容区）
    │   │   ├── Navbar.tsx
    │   │   └── Sidebar.tsx       # 书架侧边栏（react-complex-tree）
    │   └── lib/
    │       └── utils.ts
    │
    └── styles/
        ├── tokens.css            # Design Tokens (CSS 自定义属性)
        └── globals.css           # Tailwind 指令 + 自定义变量
```

> **对比**：旧版 FSD 五层 `shared/entities/features/widgets/pages` 适合 50 人团队、200+ feature。本项目 1 人、~8 个 feature，`entities/`/`widgets/`/`pages/` 三层只是空目录。**两层的特征目录**已达成同样目标：`api/` 集中管理数据流，`features/` 下每个目录独立自治——加「批量重命名」只需新建 `features/batch-rename/`。

> **与 shadcn-admin 骨架对齐**：`satnaing/shadcn-admin`（`news-ui/shadcn-admin/`，`53-技术吸收与溯源指南.md` #55）是 Vite 6 + React 19 + shadcn/ui 的开箱即用 Dashboard 模板。其 `src/components/layout/`（侧边栏/顶栏/响应式折叠）和 `src/stores/auth-store.ts`（Zustand persist）可直接改造为我们的 Shell/Navbar/Sidebar。差异点：
> - shadcn-admin 用 `TanStack Router`，我们选 `react-router-dom v7`（更广泛生态）
> - shadcn-admin 无 `api/` 数据层统一入口——我们额外加上的**
> - 建议用 `npx degit satnaing/shadcn-admin web/` 拉骨架，清空 `features/` 现有页面后再按本方案搭建

---

## 四、路由设计

```typescript
// src/App.tsx

const router = createBrowserRouter([
  {
    element: <Shell />,           // 带导航的布局
    children: [
      { path: "/",              element: <HomePage /> },
      { path: "/library",       element: <LibraryPage /> },
      { path: "/search",        element: <SearchPage /> },
      { path: "/books/:id",     element: <BookDetailPage /> },
      { path: "/read/:id",      element: <ReaderPage /> },
      { path: "/settings",      element: <SettingsPage /> },
      { path: "/admin",         element: <AdminPage /> },
    ],
  },
  {
    element: <AuthLayout />,      // 无导航的布局（登录页）
    children: [
      { path: "/login",         element: <LoginPage /> },
      { path: "/register",      element: <RegisterPage /> },
    ],
  },
]);
```

### 4.1 路由守卫

```typescript
// 认证守卫：未登录跳转 /login
function RequireAuth({ children }: { children: React.ReactNode }) {
  const token = useAuthStore(s => s.token);
  if (!token) return <Navigate to="/login" replace />;
  return children;
}

// Admin 守卫：非管理员跳首页
function RequireAdmin({ children }: { children: React.ReactNode }) {
  const user = useAuthStore(s => s.user);
  if (user?.role !== 'admin') return <Navigate to="/" replace />;
  return children;
}
```

### 4.2 页面功能清单（MVP）

| 路由 | 页面 | 核心功能 |
|------|------|---------|
| `/login` | 登录页 | 邮箱 + 密码登录，注册链接 |
| `/register` | 注册页 | 邮箱 + 用户名 + 密码 |
| `/` | 首页 | 最近阅读（封面 + 进度条）、快捷搜索、简单统计 |
| `/library` | 书架 | 分页网格（缩略图 + 标题）、排序、上传按钮 |
| `/search` | 搜索 | 提交原始查询；当前实现仅书名/作者检索，正文片段随正文搜索（`60` v7.5 三模式）落地 |
| `/books/:id` | 书详情 | 元数据、页码列表、标注列表 |
| `/read/:id` | 阅读器 | PDF 渲染、翻页、高亮/注释（详见 §六） |
| `/settings` | 设置 | 修改密码、API Key 管理、主题切换 |
| `/admin` | 管理 | 仅展示已经实现且经过权限保护的管理功能；未实现 tokenizer/backend 前不提供切换 UI |

---

## 五、状态管理（TanStack Query + zustand 分层）

> **核心原则**：**服务端状态**（文档列表、搜索结果、标注数据）全部交给 TanStack Query；**客户端 UI 状态**（token、当前页码、缩放比例）才用 zustand。

### 5.1 分工边界

```
┌─────────────────────────────────────────────────────┐
│                  TanStack Query                      │
│  • 文档列表 (useDocuments)                           │
│  • 搜索结果 (useSearch)                              │
│  • 标注 CRUD (useAnnotations, useCreateAnnotation)   │
│  • 文件上传 (useFileUpload)                          │
│  • 自动缓存 / 后台刷新 / 乐观更新                      │
└─────────────────────────────────────────────────────┘

┌─────────────────────────────────────────────────────┐
│                    zustand                           │
│  • auth (token, user) — 登录态，persist to localStorage│
│  • reader (currentPage, scale, pageUrls) — 阅读器 UI  │
│  • ui (sidebarOpen, theme) — 界面开关                │
└─────────────────────────────────────────────────────┘
```

### 5.2 TanStack Query — 文档列表

```typescript
// src/api/queries/documents.ts
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { api } from '@/api/client';

export function useDocuments(page: number) {
  return useQuery({
    queryKey: ['documents', page],
    queryFn: () => api.GET('/api/v1/documents', { params: { query: { page, limit: 24 } } }),
    staleTime: 30_000,
    placeholderData: keepPreviousData, // 翻页时保留旧数据，无缝切换
  });
}

export function useSearch(query: string) {
  return useQuery({
    queryKey: ['search', query],
    queryFn: () => api.GET('/api/v1/search', { params: { query: { q: query } } }),
    enabled: query.length > 0,
    staleTime: 10_000,
  });
}
```

> **参考代码实现**: [`../reference/reference-code/frontend_api_hooks.ts`](../../reference/reference-code/frontend_api_hooks.ts)

### 5.3 TanStack Query — 文件操作

```typescript
// src/api/queries/documents.ts (续)

export function useUploadFile() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (file: File) => { const f = new FormData(); f.append('file', file); return api.POST('/api/v1/documents/upload', { body: f }); },
    onSuccess: () => qc.invalidateQueries({ queryKey: ['documents'] }),
  });
}

// 乐观更新的重命名
export function useRenameFile() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: ({ id, name }: { id: string; name: string }) =>
      api.PATCH('/api/v1/documents/{id}', { params: { path: { id } }, body: { name } }),
    onMutate: async ({ id, name }) => {
      await qc.cancelQueries({ queryKey: ['documents'] });
      const prev = qc.getQueryData(['documents']);
      qc.setQueryData(['documents'], (old: any) =>
        ({ ...old, items: old.items.map((d: any) => d.id === id ? { ...d, name } : d) }));
      return { prev };
    },
    onError: (_e, _v, ctx) => qc.setQueryData(['documents'], ctx?.prev),
    onSettled: () => qc.invalidateQueries({ queryKey: ['documents'] }),
  });
}
```

> 📖 **乐观更新模式参考**：[Dub.co](https://github.com/dubinc/dub)（`news-ui/dub/`，53-指南 #57）。Dub 用 Vercel SWR（`useSWR`），我们选 TanStack Query（`useQuery`），但乐观更新三步骤完全相同：`cancelQueries` → `setQueryData` 快照 → `onError` 回滚 → `onSettled` 失效。Dub 的 `apps/web/lib/swr/` 和 `apps/web/ui/` 是学习该模式的最佳样板。

### 5.4 TanStack Query — 标注

```typescript
// src/api/queries/annotations.ts
export function useAnnotations(docId: string, page: number) {
  return useQuery({
    queryKey: ['annotations', docId, page],
    queryFn: () => api.GET('/api/v1/annotations', { params: { query: { doc_id: docId, page } } }),
  });
}

export function useCreateAnnotation() {
  const qc = useQueryClient();
  return useMutation({
    mutationFn: (a: NewAnnotation) => api.POST('/api/v1/annotations', { body: a }),
    onSuccess: (_, vars) => qc.invalidateQueries({ queryKey: ['annotations', vars.doc_id] }),
  });
}
```

### 5.5 zustand — 仅客户端 UI 状态

```typescript
// src/features/auth/authStore.ts
import { create } from 'zustand';
import { persist } from 'zustand/middleware';

interface AuthState { token: string | null; user: User | null; setAuth: (t: string, u: User) => void; logout: () => void; }

export const useAuthStore = create<AuthState>()(
  persist(
    (set) => ({ token: null, user: null, setAuth: (t, u) => set({ token: t, user: u }), logout: () => set({ token: null, user: null }) }),
    { name: 'auth', partialize: (s) => ({ token: s.token }) }
  )
);

// src/features/reader/readerStore.ts
export const useReaderStore = create<ReaderState>((set, get) => ({
  currentPage: 1, totalPages: 0, pageUrls: [], scale: 1.0,
  goToPage: (p) => p >= 1 && p <= get().totalPages && set({ currentPage: p }),
  setScale: (s) => set({ scale: s }),
  loadBook: async (docId) => {
    const res = await api.GET('/api/v1/documents/{id}/pages', { params: { path: { id: docId }, query: { format: 'url' } } });
    set({ totalPages: res.data!.page_count, pageUrls: res.data!.pages, currentPage: 1 });
  },
}));
```

---

## 六、API 调用方案：openapi-fetch 自动生成

> **核心价值**：后端 `utoipa` 生成 OpenAPI JSON → 前端 `openapi-typescript` 转 TypeScript 类型 → `openapi-fetch` 消费。不是手写类型——非开发人员改 API 时，字段漏写或类型写错全部编译报错，比手写安全。

### 6.1 为什么自动生成而非手写

| 风险 | 手写 `api/types.ts` | openapi-fetch 自动生成 |
|------|-------------------|----------------------|
| 漏写字段 | 运行时 `undefined is not a property` | 编译报错：`Property 'xxx' does not exist` |
| 拼错类型 | 运行时才发现 | 编译报错 |
| 后端加字段 | 前端不感知 | `npm run codegen` 自动同步 |
| 后端正则/枚举约束 | 无 | OpenAPI `pattern`/`enum` → TypeScript union |

### 6.2 精简方案

只用 `openapi-typescript` 生成**类型文件**（`schema.ts`），不用它生成 fetch 封装。fetch 封装自己写——因为要注入 token、处理 401、格式化错误。这样两全其美：
- 类型自动同步（不会写错）
- 网络层完全可控（token、错误处理、上传进度）

```bash
npm add -D openapi-typescript
npm add openapi-fetch
```

```json
// package.json
{
  "scripts": {
    "codegen": "openapi-typescript http://localhost:8080/api/openapi.json -o src/api/schema.ts",
    "dev": "npm run codegen && vite",
    "build": "npm run codegen && tsc -b && vite build"
  }
}
```

### 6.3 API client（类型安全）

```typescript
// src/api/client.ts
import createClient from 'openapi-fetch';
import type { paths } from './schema';   // ← openapi-typescript 自动生成！

const BASE = import.meta.env.VITE_API_BASE || '';

export const api = createClient<paths>({ baseUrl: BASE });

// 使用 openapi-fetch 的 onRequest/onResponse 钩子自动注入 token + 处理 401
// ★ 不需要手写 request() 函数——openapi-fetch 用 middleware 机制完成
```

### 6.4 openapi-fetch → TanStack Query 桥接 ★

> **关键对接**：`openapi-fetch` 不会在 HTTP 错误时 throw——它返回 `{ data, error }`。但 `TanStack Query` 依赖 throw 来触发 `isError` 和自动重试。有两种方案：

**方案 A（手写桥接，当前推荐）**：自己写 `queryFn` wrapper，最大控制力。

**方案 B（官方包）**：使用 `@openapi-react-query`（`news-ui/openapi-typescript/packages/openapi-react-query/`），它提供了 `createQuery`/`createMutation` wrapper，自动处理 `{ data, error }` → throw。如果官方包稳定则切换，减少样板代码。

```bash
npm add @openapi-react-query  # 方案 B 额外依赖（待评估）
```

当前按方案 A 执行：

```typescript
// src/api/client.ts 中封装
async function queryFn<T>(fn: () => Promise<{ data?: T; error?: unknown }>): Promise<T> {
  const { data, error } = await fn();
  if (error) throw error;  // ★ 必须 throw，TanStack Query 才能接管错误
  return data!;
}
```

### 6.5 使用示例

```typescript
// 完全类型安全——参数、返回值自动推导
const { data, error } = await api.GET('/api/v1/documents', {
  params: { query: { page: 1, limit: 24 } }
});
// data.items[0].name  ← 类型安全！

// 创建标注
await api.POST('/api/v1/annotations', {
  body: {
    target: { source: docId, selector: { ... } },
    body: { type: 'TextualBody', value: '重要段落' },
    motivation: 'highlighting',
  }
});
```

### 6.5 精简技巧

生成的 `schema.ts` 可能很大（`paths` 类型展开 200KB+）。用 `openapi-typescript` 的 `--export-type` 只导出类型（不导出 runtime），再加 `--immutable-types` 生成 `readonly`。如果还是太大，用 `openapi-ts.config.ts` 过滤不需要的端点：

```typescript
// openapi-ts.config.ts
export default {
  transform(schema, { path }) {
    // 只生成前端用到的端点（缩减 60% 体积）
    if (!path.startsWith('/api/v1/documents') &&
        !path.startsWith('/api/v1/annotations') &&
        !path.startsWith('/api/v1/search') &&
        !path.startsWith('/api/v1/auth') &&
        !path.startsWith('/api/v1/progression')) {
      return false; // 跳过
    }
  }
};
```

> **排雷**：CI 中 `npm run codegen` 必须在 `tsc` 之前执行。`schema.ts` 加入 `git add`——不用每次 CI 重新生成，只在改 API 后手动跑一次。

---

## 七、阅读器方案

### 7.1 对页渲染流程

> 架构见 `03-技术架构.md`，页面分为三层：缩略图（Layer 1）→ 预览图（Layer 2）→ 单页 PDF（Layer 3）。

```
翻到第 42 页：
  ① 立即显示 Layer 2 预览图: <img src="pageUrls[41].image_url" />   (秒开)
  ② 后台懒加载 Layer 3 单页 PDF: react-pdf <Document file={pageUrls[41].pdf_url} />
  ③ PDF 加载完成后，无缝替换预览图（透明度过渡）
```

> **字体膨胀陷阱** ★：拆页时如果源 PDF 内含嵌字体（中文字体可到 20MB），常规工具会把字体复制到每一页 → 总大小膨胀到几个 GB。解决方法：拆页时开启字体子集化（`pdf-extract --subset-fonts`），只保留该页实际用到的字形。

### 7.2 ReaderPage 组件骨架

```tsx
// src/pages/ReaderPage.tsx

export function ReaderPage() {
  const { id } = useParams<{ id: string }>();
  const { currentPage, totalPages, pageUrls, scale, fitting, loadBook, goToPage } = useReaderStore();
  const { annotations, fetchAnnotations } = useAnnotations();

  useEffect(() => {
    if (id) loadBook(id);
  }, [id]);

  useEffect(() => {
    if (id) fetchAnnotations(id, currentPage);
  }, [id, currentPage]);

  if (!pageUrls.length) return <Loading />;

  const current = pageUrls[currentPage - 1];

  return (
    <div className="h-screen flex flex-col bg-gray-900">
      {/* 顶部工具栏 */}
      <ReaderToolbar
        page={currentPage}
        total={totalPages}
        onPageChange={goToPage}
        scale={scale}
        onScaleChange={setScale}
      />

      {/* 页面渲染区 */}
      <div className="flex-1 overflow-hidden flex items-center justify-center">
        <PageRenderer
          imageUrl={current.image_url}      // Layer 2: 预览图（秒开）
          pdfUrl={current.pdf_url}           // Layer 3: 单页 PDF（懒加载替换）
          scale={scale}
          fitting={fitting}
        />
        <AnnotationLayer annotations={annotations} scale={scale} />
      </div>

      {/* 底部缩略图导航 */}
      <ThumbnailStrip
        pages={pageUrls}
        current={currentPage}
        onSelect={goToPage}
      />
    </div>
  );
}
```

### 7.3 PageRenderer — 两层渲染

```tsx
// src/components/PageRenderer.tsx

import { useState } from 'react';
import { Document, Page } from 'react-pdf';

export function PageRenderer({ imageUrl, pdfUrl, scale, fitting }: Props) {
  const [pdfReady, setPdfReady] = useState(false);

  return (
    <div className="relative" style={{ transform: `scale(${scale})` }}>
      {/* Layer 2: 预览图 — PDF 加载完成前禁止交互，防止用户尝试选中图片"文字" */}
      <img
        src={imageUrl}
        alt=""
        className={pdfReady ? 'opacity-0 pointer-events-none' : 'opacity-100'}
      />
      {/* PDF 加载中提示 */}
      {!pdfReady && (
        <div className="absolute top-2 right-2 text-xs text-gray-400 bg-black/50 px-2 py-1 rounded">
          加载中...
        </div>
      )}

      {/* Layer 3: 单页 PDF — 加载完成后 pointer-events-auto 恢复交互 */}
      <Document
        file={pdfUrl}
        onLoadSuccess={() => setPdfReady(true)}
        className={pdfReady ? 'absolute inset-0 opacity-100' : 'absolute inset-0 opacity-0 pointer-events-none'}
      >
        <Page
          pageNumber={1}
          width={fitting === 'width' ? containerWidth : undefined}
          renderTextLayer={true}
          renderAnnotationLayer={false}
        />
      </Document>
    </div>
  );
}
```

### 7.4 AnnotationLayer — 高亮/注释覆盖层

```tsx
// src/components/AnnotationLayer.tsx

export function AnnotationLayer({ annotations, scale }: Props) {
  return (
    <div className="absolute inset-0 pointer-events-none">
      {annotations.map(a => (
        <div
          key={a.id}
          className="absolute pointer-events-auto cursor-pointer"
          style={{
            left: a.bbox.x * scale,
            top: a.bbox.y * scale,
            width: a.bbox.w * scale,
            height: a.bbox.h * scale,
            backgroundColor: a.color,
            opacity: a.annotation_type === 'highlight' ? 0.3 : undefined,
            borderBottom: a.annotation_type === 'underline' ? `2px solid ${a.color}` : undefined,
          }}
          onClick={() => showNotePopover(a)}
        >
          {a.annotation_type === 'note' && <NotePin color={a.color} />}
        </div>
      ))}
    </div>
  );
}
```

### 7.5 翻页逻辑

```typescript
// 键盘翻页
useEffect(() => {
  const handler = (e: KeyboardEvent) => {
    if (e.key === 'ArrowRight' || e.key === 'ArrowDown') goToPage(currentPage + 1);
    if (e.key === 'ArrowLeft' || e.key === 'ArrowUp') goToPage(currentPage - 1);
  };
  window.addEventListener('keydown', handler);
  return () => window.removeEventListener('keydown', handler);
}, [currentPage]);

// 触屏滑动翻页
const { onTouchStart, onTouchEnd } = useSwipeGesture({
  onSwipeLeft: () => goToPage(currentPage + 1),
  onSwipeRight: () => goToPage(currentPage - 1),
});
```

### 7.6 阅读进度自动保存

```typescript
// src/hooks/useProgression.ts

export function useProgression(docId: string, currentPage: number) {
  const lastSaved = useRef(currentPage);

  useEffect(() => {
    const timer = setInterval(async () => {
      if (currentPage !== lastSaved.current) {
        lastSaved.current = currentPage;
        await api.put(`/api/v1/progression/${docId}`, {
          progression: currentPage / totalPages,
          references: [`#page=${currentPage}`],
          device: { id: deviceId, name: 'PDF Manager Web' },
        });
      }
    }, 5000); // 每 5 秒保存一次

    return () => clearInterval(timer);
  }, [docId, currentPage]);

  // 页面卸载时保存 ★ keepalive: true 是关键——移动端 Safari/Chrome 的 beforeunload
  // 中普通 fetch 100% 被 abort。keepalive 确保浏览器关闭后请求依然发完。
  useEffect(() => {
    const handleUnload = () => {
      navigator.sendBeacon(
        `/api/v1/progression/${docId}`,
        JSON.stringify({ progression: currentPage / totalPages })
      );
    };
    window.addEventListener('beforeunload', handleUnload);
    return () => window.removeEventListener('beforeunload', handleUnload);
  }, []);
}
```

---

### 7.7 EPUB 阅读器方案（MVP Phase 2）

> **参考项目**：[Koodo Reader](https://github.com/troyeguo/koodo-reader)（`news-ui/koodo-reader/`）是开源界最成熟的 React 电子书阅读器。`53-技术吸收与溯源指南.md` #54 记录了其组件树。

**MVP 策略**：Phase 1 只做 PDF 阅读器（§7.1-7.6）。EPUB 阅读器在 Phase 2 实现，原因：
- PDF 是本项目的核心差异化（标注、定位）
- EPUB 需要 iframe 沙箱渲染 + Reflow 分页，复杂度独立
- Koodo Reader 的组件可直接参照实现，不需要从零设计

**关键组件参照 Koodo Reader**：

```
Koodo Reader src/components/             本项目对应位置
  readerSettings/   → 字体/字号/主题/间距    features/reader/ReaderSettings.tsx
  dialogs/          → 目录/标注/搜索弹窗     features/reader/Dialogs/
  noteTag/          → 笔记/高亮标签          features/annotation/NoteTag.tsx
  textToSpeech/     → TTS 朗读（未来）       features/reader/TTS.tsx
  searchBox/        → 全书搜索               features/search/SearchBox.tsx
  background/       → 阅读背景色切换         features/reader/ThemeSwitch.tsx
```

**EPUB 渲染核心依赖**（Phase 2 新增）：

```json
{
  "dependencies": {
    "epubjs": "^0.3.93",        // EPUB 解析 + iframe 渲染
    "epubjs-react": "^2.0.0"    // React 封装（可选，或直接操作 epubjs API）
  }
}
```

> **排雷**：EPUB 阅读器用 `iframe` 隔离 CSS（防止书内 CSS 污染工具条），且需要 `sandbox="allow-scripts allow-same-origin"` 属性。

---

## 八、搜索方案

### 8.1 搜索请求契约

Web 在线搜索直接发送原始查询文本，由服务端按实例级三模式规范化及查询：`native`（PG 原生 FTS，默认）/ `pgroonga_full`（用户自装 PGroonga 后全库启用）/ `external`（第三方首选候选 SeekStorm，按 `55` D-63 暂缓启用；Tantivy/Groonga 历史/备选；`55` D-37/D-62 / `60` v7.5）。Web 不加载分词 WASM 作为必需依赖；任何客户端侧分词只允许作为不改变 API 查询语义的可选输入辅助。

```typescript
// 将用户输入原样提交；后端负责权限过滤、规范化、搜索和稳定分页。
export async function searchDocuments(rawQuery: string) {
  const params = new URLSearchParams({ q: rawQuery });
  return api.get(`/api/v1/search?${params.toString()}`);
}
```

> 当前项目实际仅有书名/作者搜索 `GET /api/v1/documents/search`，正文搜索路由未实现（实现随 `60` v7.5 / `55` D-37 推进）；上例是未来正文搜索契约，不应视为现有 endpoint。

> 搜索 API 接收原始查询；历史 WASM worker 示例不作为当前实现要求。

### 8.2 SearchBar 组件

```tsx
// src/components/SearchBar.tsx

export function SearchBar() {
  const [query, setQuery] = useState('');
  const navigate = useNavigate();

  function handleSearch() {
    navigate(`/search?q=${encodeURIComponent(query)}`);
  }

  return (
    <div className="flex gap-2">
      <Input
        value={query}
        onChange={e => setQuery(e.target.value)}
        onKeyDown={e => e.key === 'Enter' && handleSearch()}
        placeholder="搜索书名或内容..."
      />
      <Button onClick={handleSearch}>搜索</Button>
    </div>
  );
}
```

---

## 九、构建配置



### 9.1 package.json

```json
{
  "name": "book-server-web",
  "private": true,
  "type": "module",
  "scripts": {
    "dev": "npm run codegen && vite",
    "build": "npm run codegen && tsc -b && vite build",
    "preview": "vite preview",
    "codegen": "openapi-typescript http://localhost:8080/api/openapi.json -o src/shared/api/schema.ts"
  },
  "dependencies": {
    "react": "^19.0.0",
    "react-dom": "^19.0.0",
    "react-router-dom": "^7.0.0",
    "react-pdf": "^9.0.0",
    "pdfjs-dist": "^4.0.0",
    "react-hook-form": "^7.0.0",
    "@hookform/resolvers": "^3.0.0",
    "zod": "^3.0.0",
    "zustand": "^5.0.0",
    "react-dropzone": "^14.2.0",
    "@microsoft/fetch-event-source": "^2.0.1",
    "@tanstack/react-query": "^5.0.0",
    "@tanstack/react-virtual": "^3.0.0",
    "openapi-fetch": "^0.13.0",
    "lucide-react": "^0.400.0"
  },
  "devDependencies": {
    "@types/react": "^19.0.0",
    "@types/react-dom": "^19.0.0",
    "typescript": "~5.7.0",
    "vite": "^6.0.0",
    "@vitejs/plugin-react": "^4.0.0",
    "tailwindcss": "^4.0.0",
    "@tailwindcss/vite": "^4.0.0",
    "openapi-typescript": "^7.0.0"
  }
}
```

### 9.2 vite.config.ts

> **排雷二十一已确认修复** ✅：Vite proxy 将 `/api`、`/opds`、`/files` 全部代理到 `localhost:8080`，前端页面和 API 请求通过代理同源（都在 `5173` 端口）；认证使用 `Authorization: Bearer <jwt>`（`55` D-04、`15` §零），不依赖同源 Cookie。

```typescript
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';

export default defineConfig({
  plugins: [react(), tailwindcss()],
  server: {
    port: 5173,
    proxy: {
      '/api': 'http://localhost:8080',   // API 代理到 Rust 后端
      '/opds': 'http://localhost:8080',
      '/files': 'http://localhost:8080',
    },
  },
  build: {
    outDir: 'dist',
    rollupOptions: {
      output: {
        manualChunks: {
          'pdf': ['react-pdf', 'pdfjs-dist'],      // PDF 渲染单独分片，按需加载
        },
      },
    },
  },
});
```

### 9.3 部署策略：一体式优先，分离式预留（现行，2026-12-30）

> **状态**：未来 Web 部署口径；春节 P0 不要求实现 Web 网页端，也不要求提供 Web 静态文件服务。当前不实现双部署模式，不增加相关配置、构建流程或部署测试。详细 P0 范围见 `78` §2。

**当前策略：一体式优先。**

未来 Web 实现时，优先支持：

- Axum 提供 `/api/v1`。
- Axum 同时提供 Web 构建产物 `dist/`。
- Web 与 API 同地址访问。
- Web 使用独立的 Vite 构建流程。
- 不将 Web 构建产物拼接到 Rust ELF 二进制。

**未来可选：前后端分离部署。**

当实际需要时：

- 同一份 Web 构建产物可部署到 Cloudflare Pages、GitHub Pages 或其他静态托管服务。
- Web 通过配置的 API Base URL 访问 Rust API。
- 根据实际部署需要补充 CORS 白名单及跨域访问验收。
- 继续使用现有 JWT Bearer 认证契约。

**明确暂缓：**

- 暂不实现 Pages 自动部署流程。
- 暂不实现双模式配置开关。
- 暂不实现专门的跨域部署测试。
- 暂不要求春节 P0 提供 Web 静态文件服务。
- 不为未来可能的拆分提前增加抽象层。

**兼容性边界（未来拆分时保留，不代表现在都要实现）：**

- API 路径固定为 `/api/v1`。
- Web API Base URL 集中配置，不散落硬编码。
- API 契约以项目现行 OpenAPI 规范为准。
- 认证继续使用现行 JWT Bearer，不依赖同源 Cookie。
- Web 独立构建，不与 Rust ELF 二进制捆绑。
- PDF Range、S3 预签名 URL、CORS 等问题，在真正启用外置 Web 部署时验证。

### 9.4 历史方案：ELF 尾部追加 + 启动时解压到磁盘（已废弃）

> 🗄 **历史方案（已废弃，2026-12-30）**：本节保留用于追溯早期方案，禁止按此实现。现行部署策略见 §9.3：不将 Web 构建产物拼接到 Rust ELF 二进制；春节 P0 不要求 Web 静态文件服务。
>
> **设计目标**：一个二进制解决一切——`cargo build --release` 产出包含前端的单文件，`:8080` 端口同时 serve 前端静态文件 + 后端 API。前端文件不占内存，版本永远一致。

**整体流程**：

```
npm run build                   → web/dist/
cargo build --release           → book-server (ELF + 尾部追加 dist.tar.gz)

部署:
  scp book-server user@vps:/opt/book-server/
  ssh user@vps "systemctl restart book-server"

启动时 book-server:
  ① 读自身二进制尾部 4 字节 → 获取 ELF 段长度
  ② 从 ELF 段之后读取 dist.tar.gz（流式，不全部读入内存）
  ③ 解压到 /var/www/book-server/dist/
  ④ .version 文件比对 → 版本相同则跳过步骤 ①②③
  ⑤ Axum 启动: ServeDir("/var/www/book-server/dist") + /api 路由
```

**二进制布局**：

```
┌──────────────────────────────┐
│  ELF header + segments        │  ← OS 加载到内存
│  .text / .rodata / .data      │
│  ...                          │
├──────────────────────────────┤
│  dist.tar.gz                  │  ← 尾部追加，不属于任何 ELF 段
│                               │     OS 不加载到内存 — 0 额外内存占用
├──────────────────────────────┤
│  4 字节: elf_len (u32 LE)     │  ← 尾部元数据
└──────────────────────────────┘
```

**build.rs — 编译期把 web/dist/ 打包追加到二进制尾部**：

```rust
// book-server-main/build.rs

use std::{fs, io::Write, process::Command};

fn main() {
    // 1. 打包 web/dist/ 为 tar.gz
    let out_dir = std::env::var("OUT_DIR").unwrap();
    let tar_path = format!("{out_dir}/dist.tar.gz");
    let project_root = std::env::var("CARGO_MANIFEST_DIR").unwrap();

    let status = Command::new("tar")
        .args(["-czf", &tar_path, "-C", &format!("{project_root}/../web"), "dist"])
        .status()
        .expect("tar not found — 请确保 tar 在 PATH 中");
    assert!(status.success(), "tar 命令失败");

    // 2. 读取 tar.gz
    let tar_data = fs::read(&tar_path).unwrap();

    // 3. 追加到编译产物尾部（ELF 段之后）
    let exe = std::env::var("CARGO_BIN_EXE_book-server")
        .or_else(|_| {
            // debug 模式下 CARGO_BIN_EXE 前缀可能不同
            let profile = std::env::var("PROFILE").unwrap();
            Ok(format!("{out_dir}/../../../{profile}/book-server"))
        })
        .unwrap();

    let original_len = fs::metadata(&exe).unwrap().len();

    let mut f = fs::OpenOptions::new().append(true).open(&exe).unwrap();
    f.write_all(&tar_data).unwrap();
    // 尾部元数据：ELF 段的原始长度（4 字节小端）
    f.write_all(&(original_len as u32).to_le_bytes()).unwrap();

    println!("cargo:rerun-if-changed=../web/dist");
    println!("cargo:rerun-if-changed=build.rs");
}
```

**main.rs — 启动时解压到磁盘**：

```rust
// book-server-main/src/main.rs

use std::{
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::Path,
};
use flate2::read::GzDecoder;
use tar::Archive;
use tower_http::services::ServeDir;

const STATIC_DIR: &str = "/var/www/book-server/dist";
const VERSION_FILE: &str = "/var/www/book-server/.version";

/// 从自身二进制尾部读取内嵌的 dist.tar.gz 并解压到磁盘
///
/// dist.tar.gz 数据位于 ELF 有效段之后——操作系统不会把它加载到内存（0 额外内存）。
/// 通过 .version 文件比对实现幂等——相同版本跳过解压。
fn extract_static_files() {
    let current_version = env!("CARGO_PKG_VERSION");

    // 版本没变 → 跳过解压（幂等）
    if Path::new(VERSION_FILE).exists() {
        if let Ok(v) = fs::read_to_string(VERSION_FILE) {
            if v.trim() == current_version {
                tracing::info!("静态文件版本 {} 已存在，跳过解压", current_version);
                return;
            }
        }
    }

    // 打开自身二进制
    let exe = std::env::current_exe().expect("无法获取自身二进制路径");
    let mut f = File::open(&exe).expect("无法打开自身二进制");

    // 读取尾部 4 字节 → ELF 段原始长度
    f.seek(SeekFrom::End(-4)).unwrap();
    let mut buf = [0u8; 4];
    f.read_exact(&mut buf).unwrap();
    let elf_len = u32::from_le_bytes(buf) as u64;

    // tar.gz 数据定位：ELF 段之后 → 最后 4 字节之前
    let tar_start = elf_len;
    let file_len = f.metadata().unwrap().len();
    let tar_len = file_len - tar_start - 4; // 减去尾部 4 字节元数据

    // 流式读取 + 解压（不把整个 tar.gz 读进内存）
    f.seek(SeekFrom::Start(tar_start)).unwrap();
    let limited = f.take(tar_len); // 只读 tar.gz 部分
    let gz = GzDecoder::new(limited);
    let mut archive = Archive::new(gz);

    // 清理旧文件 + 解压新文件
    if Path::new(STATIC_DIR).exists() {
        fs::remove_dir_all(STATIC_DIR).unwrap();
    }
    fs::create_dir_all(STATIC_DIR).unwrap();
    archive.unpack(STATIC_DIR).unwrap();

    // 写入版本号
    fs::write(VERSION_FILE, current_version).unwrap();
    tracing::info!("静态文件已解压到 {}", STATIC_DIR);
}
```

**启动入口**：

```rust
#[tokio::main]
async fn main() {
    // 1. 释放内嵌前端文件到磁盘
    extract_static_files();

    // 2. 构建路由
    let api_routes = book_server_api::routes();
    let app = Router::new()
        .nest("/api", api_routes)
        // SPA fallback：非 /api 路径全部回退到 index.html
        .fallback_service(ServeDir::new(STATIC_DIR));

    // 3. 单端口启动
    let listener = tokio::net::TcpListener::bind("0.0.0.0:8080").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
```

**新增依赖**（`book-server-main/Cargo.toml`）：

```toml
[dependencies]
flate2 = { version = "0.2", default-features = false, features = ["rust_backend"] }
tar = "0.4"
tower-http = { version = "0.6", features = ["fs"] }
```

**最终效果对比**：

| 维度 | Cloudflare Pages | Rust 内嵌 ServeDir | **ELF 尾部 + 磁盘 ServeDir** |
|------|:---:|:---:|:---:|
| **额外服务** | Cloudflare 账号 + DNS | 无 | **无** |
| **占用端口** | 两个（CDN + :8080） | 一个 :8080 | **一个 :8080** |
| **CORS** | 需要配置 | 不需要 | **不需要** |
| **静态文件内存** | — | 2-5MB（`include_dir!`） | **0**（不在 ELF 段内） |
| **版本一致性** | 前后端可能错位 | ✅ 同一二进制 | ✅ 同一二进制 |
| **更新前端** | 上传 CDN | `cargo build --release` | `cargo build --release` |
| **重复解压** | — | — | **幂等**（.version 比对） |

> **开发阶段不变**：`npm run dev` → Vite `:5173` + proxy `/api` → `:8080`。改 CSS 秒级热更新。

---

## 十、分阶段实施

### Phase 1（MVP，2 周）

| 功能 | 页面 |
|------|------|
| 登录/注册 | LoginPage, RegisterPage |
| 书架展示 | LibraryPage（缩略图网格 + 分页） |
| PDF 阅读器 | ReaderPage（预览图 + react-pdf 替换） |
| 简单搜索 | SearchPage（原始查询；当前仅元数据搜索） |
| 书详情 | BookDetailPage |
| 文件上传 | LibraryPage 上传按钮（P1；内容包只收 `yunge` 产物；P0 原始 PDF 由 Windows/CLI 上传） |

### Phase 2（1 周）

| 功能 | 页面 |
|------|------|
| 高亮 + 笔记 | AnnotationLayer + 选中文字弹窗 |
| 阅读进度同步 | useProgression + SSE |
| 书签 | 阅读器内书签按钮 |
| 设置 | SettingsPage（密码修改） |

### Phase 3（1 周）

| 功能 | 页面 |
|------|------|
| EPUB 阅读器 | epubjs 集成 |
| API Key 管理 | SettingsPage |
| 管理面板 | AdminPage（词典） |
| 虚拟滚动 | LibraryPage 大书库性能优化 |

---

## 十一、性能目标

| 指标 | 目标 | 方案 |
|------|------|------|
| 首页加载 | <2s | Vite code-split，PDF 阅读器按需加载 |
| 翻页响应 | <200ms | 预览图秒开，PDF 后台替换 |
| 书架 1000 本书 | <100ms 渲染 | @tanstack/virtual 虚拟滚动 |
| 搜索响应 | 目标值，需基准验证 | 原始查询 API；默认 `native` PG FTS（`55` D-37），正文搜索未实现 |
| 打包体积 | <500KB（首屏） | shadcn/ui 按需引入，不装大型 UI 库 |

---

## 十二、与现有文档的衔接

| 文档 | 相关内容 | 本文档补充 |
|------|---------|-----------|
| `03-技术架构.md` | React Web 客户端层 | 完整技术栈 + 项目结构 |
| `05-分词搜索方案.md` | 客户端提交原始查询 | 正文搜索按三模式（`55` D-37 / `60` v7.5），实现随契约推进；不要求 SearchBar 分词 |
| `07-API接口定义.md` | 所有 API 端点 | fetch 封装 + useApi hook |
| `15-认证与安全.md` | **JWT Bearer（现行）；API Key 为 P1 后续能力，尚不属于当前 P0 实现要求；Session/CSRF Cookie 为历史方案** | authStore + `Authorization: Bearer`（不依赖同源 Cookie/CSRF token） |
| `16-S3存储方案.md` | 签名 URL + /files 代理 | ReaderPage 两层渲染 + 302 处理 |
| `17-缓存与安全策略.md` | CORS 白名单 | Vite proxy 开发配置 |

---

## 十三、PWA 与离线支持（Workbox）

> **来源**：`53-技术吸收与溯源指南.md §50`。GoogleChrome/workbox v7.4.1 — PWA Service Worker 工具集。

### 13.1 为什么需要 PWA

| 场景 | 无 PWA | 有 PWA |
|------|--------|--------|
| 网络断开 | 白屏/Chrome 恐龙 | **完整阅读器 UI** |
| 慢速 3G | 每页等 5 秒加载 | **秒开缓存** |
| 离线标注 | 标注丢失 | **本地暂存 → 上线同步** |
| 重复访问 | 重拉全部 JS/CSS | **SW 命中，零网络请求** |

### 13.2 Workbox 策略配置

```js
// src/service-worker.ts (Vite PWA plugin + workbox)
import { precacheAndRoute } from 'workbox-precaching';
import { registerRoute } from 'workbox-routing';
import { NetworkFirst, CacheFirst, StaleWhileRevalidate } from 'workbox-strategies';
import { Queue } from 'workbox-background-sync';

// 1. 预缓存：SW 安装时缓存关键 UI 资源
precacheAndRoute(self.__WB_MANIFEST);

// 2. 书籍内容页：StaleWhileRevalidate（缓存优先，后台更新）
registerRoute(
  ({ url }) => url.pathname.startsWith('/api/books/'),
  new StaleWhileRevalidate({ cacheName: 'book-content' })
);

// 3. 封面/图片：CacheFirst（不变资源）
registerRoute(
  ({ url }) => url.pathname.startsWith('/api/covers/'),
  new CacheFirst({ cacheName: 'covers' })
);

// 4. API 数据：NetworkFirst（在线优先，离线走缓存）
registerRoute(
  ({ url }) => url.pathname.startsWith('/api/'),
  new NetworkFirst({ cacheName: 'api-responses', networkTimeoutSeconds: 3 })
);

// 5. 离线标注队列：上线后自动同步
const annotationQueue = new Queue('offline-annotations');
self.addEventListener('fetch', (event) => {
  if (event.request.url.includes('/api/annotations') && event.request.method === 'POST') {
    event.respondWith(
      fetch(event.request.clone()).catch(() =>
        annotationQueue.pushRequest({ request: event.request })
          .then(() => new Response(JSON.stringify({ queued: true }), { status: 202 }))
      )
    );
  }
});
```

### 13.3 Vite PWA 插件（一行集成）

```bash
npm add -D vite-plugin-pwa workbox-precaching workbox-routing workbox-strategies workbox-background-sync
```

```ts
// vite.config.ts
import { VitePWA } from 'vite-plugin-pwa';

export default defineConfig({
  plugins: [
    react(),
    VitePWA({
      registerType: 'autoUpdate',
      workbox: { globPatterns: ['**/*.{html,js,css,png,svg,woff2}'] },
      manifest: { name: 'Book Server', short_name: 'Books', theme_color: '#0f172a' }
    })
  ]
});
```

### 13.4 离线标注流程

```mermaid
flowchart LR
    A[用户标注] --> B{在线?}
    B -->|是| C[POST /api/annotations]
    B -->|否| D[BackgroundSync Queue]
    D --> E[SW 等待网络恢复]
    E --> C
    C --> F[更新 zustand store]
```

---

## 十四、目录树组件（react-complex-tree）

> **来源**：`53-技术吸收与溯源指南.md §48`。lukasbach/react-complex-tree v2.6.2 — 零依赖 React 树组件。

### 14.1 为什么用它

| 需求 | 简易方案 | react-complex-tree |
|------|----------|:---:|
| 文件浏览（多级目录） | 手写递归 `<ul>` | ✅ `TreeDataProvider` 数据源解耦 |
| 分类标签管理 | 扁平列表 | ✅ 拖拽移动、多选 |
| TOC 侧边栏 | 静态列表 | ✅ 受控模式 + 外部状态同步 |
| 键盘无障碍 | 需手写 | ✅ 内置完整 W3C 可访问树规范 |

### 14.2 集成示例

```tsx
// src/components/Sidebar/TocTree.tsx
import { ControlledTreeEnvironment, Tree, StaticTreeDataProvider } from 'react-complex-tree';
import 'react-complex-tree/lib/style-modern.css';

interface TocItem { id: string; name: string; children?: TocItem[]; href: string }

function buildTree(toc: TocItem[]): TreeData {
  // 转换为 react-complex-tree 的 TreeItem 格式
}

export function TocTree({ toc, onNavigate }: Props) {
  return (
    <ControlledTreeEnvironment items={buildTree(toc)}>
      <Tree treeId="toc" rootItemId="root" />
    </ControlledTreeEnvironment>
  );
}
```

> **注意**：react-complex-tree 核心包 **零依赖**（仅 peerDependencies: react），不会引入额外包体积。

---

## 十五、Design Token 主题系统

> **来源**：`53-技术吸收与溯源指南.md §49`。借鉴 react-ui 的 Design Tokens 优先模式。

### 15.1 Token 定义

```css
/* src/styles/tokens.css */
:root {
  /* 颜色 */
  --color-primary: #3b82f6;
  --color-primary-hover: #2563eb;
  --color-surface: #ffffff;
  --color-surface-alt: #f8fafc;
  --color-text: #0f172a;
  --color-text-muted: #64748b;
  --color-border: #e2e8f0;

  /* 间距 */
  --space-xs: 4px;
  --space-sm: 8px;
  --space-md: 16px;
  --space-lg: 24px;
  --space-xl: 32px;

  /* 字体 */
  --font-sans: 'Inter', system-ui, sans-serif;
  --font-mono: 'JetBrains Mono', monospace;
  --font-size-sm: 0.875rem;
  --font-size-base: 1rem;
  --font-size-lg: 1.25rem;

  /* 圆角 */
  --radius-sm: 4px;
  --radius-md: 8px;
  --radius-lg: 12px;

  /* 阴影 */
  --shadow-sm: 0 1px 2px rgba(0, 0, 0, 0.05);
  --shadow-md: 0 4px 6px rgba(0, 0, 0, 0.07);
}

/* 暗色主题 */
[data-theme="dark"] {
  --color-surface: #0f172a;
  --color-surface-alt: #1e293b;
  --color-text: #f1f5f9;
  --color-text-muted: #94a3b8;
  --color-border: #334155;
}
```

### 15.2 与 Tailwind CSS 4 对齐

```css
/* 在 Tailwind @theme 中引用 Design Tokens */
@theme {
  --color-primary: var(--color-primary);
  --color-surface: var(--color-surface);
  /* ... */
}
```

> **原则**：Design Tokens 是**单一真相来源**。CSS 自定义属性定义 → Tailwind @theme 消费 → 所有组件引用 tokens → 换主题只需改 tokens 文件。

### 15.3 Readium `--USER__` CSS 变量前缀规范（吸收 Readium Architecture）

> 参考: https://readium.org/architecture/navigator/  — Readium 规定了阅读器应如何注入自定义 CSS，使用 `--USER__` 前缀的 CSS 变量作为官方推荐的自定义接口
> 参考: [53-技术吸收与溯源指南.md](../95-参考与研究/53-技术吸收与溯源指南.md) §4 优点3

**应用**：前端阅读器实现夜间模式、字体切换等主题化功能时，所有自定义 CSS 变量必须以 `--USER__` 为前缀：

```css
/* EPUB 阅读器主题化（遵循 Readium 规范） */
:root {
  --USER__bg-color: #ffffff;
  --USER__text-color: #1a1a1a;
  --USER__font-family: 'Serif', Georgia, serif;
  --USER__line-height: 1.6;
  --USER__font-size: 16px;
}

[data-theme="dark"] {
  --USER__bg-color: #1a1a1a;
  --USER__text-color: #e0e0e0;
}
```

---

## 十六、前端工程化规范（吸收 shadcn/ui + Dub.co + openapi-typescript）

### 16.1 组件变体系统（吸收 shadcn/ui `cva`）

> 参考: https://github.com/shadcn-ui/ui  `apps/v4/` — `cva` (Class Variance Authority) 管理组件变体
> 参考: [53-技术吸收与溯源指南.md](../95-参考与研究/53-技术吸收与溯源指南.md) §47 优点1

```bash
npm add class-variance-authority
```

```ts
// lib/cva.ts — 核心组件变体定义
import { cva } from 'class-variance-authority';

export const buttonVariants = cva(
  'inline-flex items-center justify-center rounded-md font-medium transition-colors',
  {
    variants: {
      variant: {
        default: 'bg-primary text-white hover:bg-primary/90',
        destructive: 'bg-red-600 text-white hover:bg-red-700',
        outline: 'border border-input bg-transparent hover:bg-accent',
        ghost: 'hover:bg-accent hover:text-accent-foreground',
        link: 'text-primary underline-offset-4 hover:underline',
      },
      size: {
        sm: 'h-8 px-3 text-xs',
        md: 'h-10 px-4 text-sm',
        lg: 'h-12 px-6 text-base',
      },
    },
    defaultVariants: { variant: 'default', size: 'md' },
  }
);
```

### 16.2 安全样式合并（吸收 shadcn/ui `clsx` + `tailwind-merge`）

> 参考: https://github.com/shadcn-ui/ui  `apps/v4/` — 所有组件使用 `clsx` + `tailwind-merge` 合并和去重 CSS 类
> 参考: [53-技术吸收与溯源指南.md](../95-参考与研究/53-技术吸收与溯源指南.md) §47 优点2

```bash
npm add clsx tailwind-merge
```

```ts
// lib/utils.ts
import { clsx, type ClassValue } from 'clsx';
import { twMerge } from 'tailwind-merge';

export function cn(...inputs: ClassValue[]) {
  return twMerge(clsx(inputs));
}
```

### 16.3 Zod Schema 复用 + 环境变量验证（吸收 Dub.co 模式）

> 参考: https://github.com/dubinc/dub  `apps/web/lib/zod/` — Zod schema 定义为独立可复用单元，`z.infer<T>` 生成 TypeScript 类型
> 参考: https://github.com/dubinc/dub  `apps/web/env.mjs` — 使用 Zod 验证环境变量
> 参考: [53-技术吸收与溯源指南.md](../95-参考与研究/53-技术吸收与溯源指南.md) §57 优点1+2

```bash
npm add zod @hookform/resolvers react-hook-form
```

```ts
// shared/schemas/auth.ts — Zod schema 即类型来源
import { z } from 'zod';

export const loginSchema = z.object({
  email: z.string().email('请输入有效邮箱'),
  password: z.string().min(8, '密码不能少于8位'),
});
export type LoginInput = z.infer<typeof loginSchema>;

// env.ts — 环境变量启动时验证
const envSchema = z.object({
  VITE_API_BASE_URL: z.string().url().default('http://localhost:3000'),
  VITE_SENTRY_DSN: z.string().url().optional(),
});
export const env = envSchema.parse(import.meta.env);
```

### 16.4 WAI-ARIA 无障碍规范（吸收 react-complex-tree）

> 参考: https://www.w3.org/WAI/ARIA/apg/patterns/treeview/  — ARIA Treeview 规范
> 参考: https://github.com/lukasbach/react-complex-tree  `src/` — 完整实现了 ARIA Treeview，包括 `role`, `aria-*` 属性和键盘交互
> 参考: [53-技术吸收与溯源指南.md](../95-参考与研究/53-技术吸收与溯源指南.md) §48 优点1

**开发规范**：所有前端交互组件必须遵循 WAI-ARIA 规范：
- 树形组件：`role="tree"`, `role="treeitem"`, `aria-expanded`, `aria-selected`
- 对话框：`role="dialog"`, `aria-modal`, `aria-labelledby`
- 下拉菜单：`role="menu"`, `role="menuitem"`, `aria-haspopup`
- 键盘导航：支持 `Tab`, `Arrow`, `Enter`, `Escape` 等标准键位

### 16.5 @openapi-react-query 桥接（吸收 openapi-typescript 官方集成）

> 参考: https://github.com/openapi-ts/openapi-typescript  `packages/openapi-react-query/` — 官方 `createQuery()` / `createMutation()` wrapper
> 参考: [53-技术吸收与溯源指南.md](../95-参考与研究/53-技术吸收与溯源指南.md) §56 优点

```bash
npm add openapi-fetch openapi-react-query
```

```ts
// api/client.ts — 替代手写 useApi
import createClient from 'openapi-fetch';
import { createQuery, createMutation } from 'openapi-react-query';
import type { paths } from './schema'; // 自动生成

export const apiClient = createClient<paths>({
  baseUrl: '/api/v1',
  headers: { Authorization: () => `Bearer ${getToken()}` },
});

// 自动类型安全的数据获取
export const useBooks = (page: number) =>
  createQuery(apiClient, 'GET /books', { params: { query: { page } } });
```

---

## 十七、PWA 增强（吸收 Workbox 高级特性）

> 参考: https://github.com/GoogleChrome/workbox  `packages/workbox-navigation-preload/` + `packages/workbox-broadcast-update/` + `packages/workbox-expiration/`
> 参考: [53-技术吸收与溯源指南.md](../95-参考与研究/53-技术吸收与溯源指南.md) §50 优点1+2+3

```ts
// src/service-worker.ts 增强配置
import { NavigationPreloadManager } from 'workbox-navigation-preload';
import { BroadcastUpdatePlugin } from 'workbox-broadcast-update';
import { ExpirationPlugin } from 'workbox-expiration';

// 1. 导航预加载：Service Worker 启动同时发送网络请求，消除 PWA 启动延迟
self.addEventListener('activate', () => {
  if (self.registration.navigationPreload) {
    self.registration.navigationPreload.enable();
  }
});

// 2. 缓存过期策略：封面缓存 500 张 / 30 天，防止无限膨胀
registerRoute(
  ({ url }) => url.pathname.startsWith('/api/covers/'),
  new CacheFirst({
    cacheName: 'covers',
    plugins: [
      new ExpirationPlugin({
        maxEntries: 500,       // 最多 500 张
        maxAgeSeconds: 30 * 24 * 60 * 60, // 30 天
      }),
    ],
  })
);

// 3. 广播更新：缓存更新时通知页面刷新
registerRoute(
  ({ url }) => url.pathname === '/api/books',
  new StaleWhileRevalidate({
    cacheName: 'book-list',
    plugins: [
      new BroadcastUpdatePlugin({ channelName: 'book-list-updates' }),
    ],
  })
);

// 页面监听：提示用户刷新
const channel = new BroadcastChannel('book-list-updates');
channel.addEventListener('message', () => {
  // 显示 "内容已更新，点击刷新" 提示
  showUpdateToast();
});
```
