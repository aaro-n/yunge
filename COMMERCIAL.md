# 云阁 Yunge — 商业化说明

> 本文档解释云阁 Yunge 的开源协议如何支持多种商业模式。
> 法律条款以 LICENSE-MIT / LICENSE-APACHE / CONTRIBUTING.md 为准，本文档为非法律性概述。

---

## 协议基础

云阁 Yunge 采用 **MIT + Apache-2.0 双协议**。两个协议都明确允许商用、闭源、分发、销售。

---

## 允许的商业行为

### 1. 开源版直接打包发售

```
GitHub 开源代码 (MIT/Apache)
    ↓ 原样打包
上架销售（用户花钱买省事，免费也能自己编译）
```

**法律依据**：MIT "and/or sell copies of the Software"。

### 2. 上架应用商店

| 应用商店 | 兼容性 | 说明 |
|---------|:--:|------|
| Google Play | ✅ | MIT/Apache 无障碍 |
| Apple App Store | ✅ | MIT/Apache 不冲突（GPL 有冲突） |
| F-Droid | ✅ | 完全开源，天然兼容 |

> ⚠️ **重要**：代码可以上架，但**名称受商标保护**。第三方上架**必须改名**（不能叫"云阁 Yunge"），防止用户混淆和冒名。详见 [TRADEMARK.md](TRADEMARK.md)。

### 3. 官方闭源企业版

```
开源社区版 (MIT/Apache)
    ↓ 基于同一份代码
官方闭源企业版（额外功能 / 优先支持 / SLA）
```

**前提**：CONTRIBUTING.md §5——贡献者事前同意项目维护者可重授权。社区版永远开源。

### 4. 第三方闭源客户端（无需授权）

```
云阁 Yunge 服务端 (MIT/Apache)
    ↑ HTTP REST API（网络边界，协议不传染）
第三方客户端（可以闭源、收费、任何协议）
```

**为什么不需要授权？**
- 客户端和服务端是**独立程序**，通过网络 API 通信
- 调用 HTTP API 不构成"衍生作品"（derivative work）
- 任何人都能为任何 HTTP 服务写客户端，不需要服务端作者授权

### 5. 第三方闭源 SaaS

```
云阁 Yunge 开源版 (MIT/Apache)
    ↓ fork + 修改 + 闭源
某公司部署为付费云服务
```

**完全合法**。MIT/Apache 明确允许闭源商用。唯一要求：保留版权声明。

### 6. 商标限制

Apache-2.0 §6：代码可以用，但 **"云阁 Yunge" 名称和 logo 是商标**，不能未经许可用于自己的产品命名或宣传。你可以说"基于云阁 Yunge"，不能说"我就是云阁 Yunge"。

---

## 快速对照

| 行为 | 需要授权？ | 依据 |
|------|:--:|------|
| 自建服务自己用 | 不需要 | MIT |
| 打包原版卖钱 | 不需要 | MIT `sell` |
| Fork 后闭源修改 | 不需要 | MIT/Apache |
| 上架 App Store/Google Play | 不需要 | MIT/Apache（非 GPL） |
| 写个客户端连服务端 | 不需要 | API 边界不传染 |
| 做闭源 SaaS 收费 | 不需要 | MIT/Apache |
| 官方做闭源企业版 | 需要 CONTRIBUTING §5 | CLA 事前同意 |
| 用"云阁 Yunge"做产品名 | 需要商标许可 | Apache-2.0 §6 |

---

## 一句话总结

**MIT + Apache-2.0 = 最大商业自由度。代码随你用，名字不能抢。**
