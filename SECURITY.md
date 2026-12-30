# 安全漏洞上报

## 报告安全漏洞

本仓库是**公开仓库**。**请不要在公开 Issue 中报告安全漏洞**：公开 Issue 对所有访问者可见，会提前暴露漏洞细节。

### 普通问题与安全漏洞的区别

- **普通问题**（功能缺陷、文档错误、使用问题、改进建议等）：使用公开 [GitHub Issues](https://github.com/aaro-n/yunge/issues) 报告。
- **安全漏洞**（认证绕过、权限越权、数据泄露、代码执行、拒绝服务等可被利用的安全风险）：使用 GitHub 私密漏洞报告（Private vulnerability reporting / Security Advisory）提交，不要在公开 Issue 中透露漏洞细节、复现步骤或受影响版本。

### 私密报告入口

优先通过 GitHub Security Advisory（Private vulnerability reporting）私密提交：

https://github.com/aaro-n/yunge/security/advisories/new

该入口依赖仓库启用 Private vulnerability reporting；本文件无法确认当前仓库设置是否已开启，以 GitHub 仓库的实际页面为准。如果入口不可用或未启用，请通过维护者在 GitHub 个人主页或仓库公开资料中列出的联系方式私密联系维护者，请其开启私密渠道或提供其他私密报告方式。

**不要通过公开 Issue 报告未修复的安全漏洞**，也不要在公开 Issue 中包含漏洞细节、复现步骤或受影响版本。

### 报告内容

请包含以下信息：

1. 漏洞描述（什么功能、什么情况下触发）
2. 复现步骤（越详细越好）
3. 影响范围（哪些版本或提交受影响）
4. 可能的修复建议（如果有）

### 处理

维护者收到私密报告后会评估影响并安排修复；修复后按实际需要发布安全通告或更新 `CHANGELOG.md`。本文件不承诺固定的响应时限。

### 奖励

目前本项目暂无漏洞赏金计划。

### 支持版本

| 版本 | 支持状态 |
|------|---------|
| 最新 `main` 分支 | ✅ 受支持 |
| 旧版本 | ❌ 请先升级到最新 `main` 或最新发布版本后再报告 |
