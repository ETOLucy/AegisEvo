<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/brand/aegisevo-lockup-dark.svg">
    <img src="docs/brand/aegisevo-lockup.svg" width="480" alt="AegisEvo paired-wing seed logo and wordmark">
  </picture>
</p>

<h1 align="center">AegisEvo</h1>

<p align="center">
  <a href="https://github.com/ETOLucy/AegisEvo/actions/workflows/ci.yml"><img src="https://github.com/ETOLucy/AegisEvo/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/rust-1.97-245dcc.svg" alt="Rust 1.97"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-Apache--2.0-177245.svg" alt="License: Apache-2.0"></a>
</p>

<p align="center">
  <strong>AegisEvo：面向 Agent Harness、技能与评测器的受治理共同进化平台</strong>
</p>

<p align="center">
  一个受治理的平台：通过沙箱化、基准门禁的搜索，进化 agent harness、技能、代码与评测器。
</p>

## Phase 1B

当前发布把确定性进化内核与持久化的本地控制面结合。它新增 PostgreSQL 持久化、严格 Axum API、
租户与角色强制、幂等命令、带 fencing 的本地 worker、不可变事实、事务性 outbox 与有界遥测。
内核提供内容寻址候选基因组、受 schema 限制的变异与交叉、不可变 lineage DAG、带门禁的语义
质量-多样性归档、配对统计比较与受治理的晋升迁移。

已入库的 fixture 评测 **8 个用例** 中的 **12 个候选**，填充 **4 个病理 niche**，拒绝一个
高分不安全候选，并记录统计门禁的 challenger→canary→active→rollback 生命周期。这些是确定性
fixture 结果。Phase 1B 不衡量模型质量提升、不调用在线模型、不进化评测器种群、不修改模型权重、
也不声称生产就绪。

当前分支还包含 provider 中立在线模型网关、结构化单 Agent harness、严格的本地 Multi-SWE-bench
清单、等预算实验臂、冻结 final 访问控制与确定性对比报告。仓库没有提交真实基准分数，因为
检出既没有足够的基准清单，也没有匹配的固定源码检出。详见
[真实评测教程](docs/operations/real-evaluation.md)，它覆盖本地数据集布局、gold 校验、
等预算校准与开发、自动冻结准备、结构化候选池、配对逐次减半、隐藏验证、最终授权、报告、重跑
与隐私安全发布。

## 运行演示

原始 fixture 需要 Rust 1.97.1 与 Cargo。持久化流程还需要 PostgreSQL 17；见
[本地运维指南](docs/operations/phase-1b-local.md)。

```powershell
cargo run -p aegisevo-cli -- demo --seed 17 --output demo.json
```

除非提供 `--force`，命令拒绝覆盖已有文件。生成版本化 JSON 契约：

```powershell
cargo run -p aegisevo-cli -- contracts export --output generated-contracts
```

## 架构

Phase 1A 把 Rust 决策内核与 Python 评测器契约分离：

- `aegisevo-domain` 拥有候选身份、结构化补丁、lineage、归档准入、统计、晋升与确定性实验。
- `aegisevo-protocol` 为跨语言契约导出严格 JSON Schema。
- `aegisevo-cli` 暴露无凭据演示、契约导出与本地报告命令。
- `aegisevo-control` 拥有身份、命令、授权与遥测策略。
- `aegisevo-storage` 拥有 PostgreSQL 迁移与租户范围持久化事务。
- `aegisevo-api` 拥有 HTTP 认证、限额、类型化问题与路由适配。
- `aegisevo-worker` 拥有确定性 fixture 评测与带 fencing 租约的有界在线 harness。
- `aegisevo_evaluator` 用严格 Pydantic 模型验证同一线上契约。

所有权边界、数据流与显式未实现组件见[架构指南](docs/architecture.md)。

## 可复现性证据

规范报告已提交到 [docs/evidence/phase-1a-demo.json](docs/evidence/phase-1a-demo.json)。

| 属性 | 证据 |
| --- | --- |
| Seed | `17` |
| 候选 | `12` |
| 开发用例 | `8` |
| 病理 niche | `4` |
| Bootstrap 重采样 | `10,000` |
| 报告 SHA-256 | `C380D398B435B123E83AD0CC6B9DF0A85B2A9A924040DB0E4E93D9E42901C7BD` |

CLI 集成测试在空环境中重新生成报告两次，并与已提交工件逐字节比较。Rust 与 Python fixture
也断言同一规范候选摘要。

## 开发

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
python -m ruff check python scripts
python -m mypy python/aegisevo_evaluator scripts/check_docs.py
python -m pytest python/tests -q
python scripts/check_docs.py
```

CI 在 Ubuntu 与 Windows 上运行便携门禁，在 Ubuntu 上运行 PostgreSQL 集成门禁。仓库不包含隐藏
或密封测试载荷。

## 路线图

- **Phase 1C：** Temporal 与 Ray 适配器、密封测试挂载、持久化实验报告、运维视图与部署加固。
- **Phase 2：** 技能、上下文、协调协议与固定 epoch 的评测器-挑战者进化。
- **Phase 3：** 可选 Agentic RL、模型权重适配器、GPU 调度与迁移研究。

这些路线图项目在 Phase 1B 中未实现。

## 与 RepoAegis 的联合治理流程

AegisEvo 与 RepoAegis 构成一条受治理的流水线。RepoAegis 是仓库维护控制面；AegisEvo 是其搜索、
评测与晋升平台。AegisEvo 绝不维护第二套编码 Agent——它通过版本化、内容寻址的 target pack
驱动固定版本的 RepoAegis 运行时。

```mermaid
flowchart LR
    RA[RepoAegis runtime] -->|exports immutable| TP[Target pack / v2]
    TP --> AE[AegisEvo search + evaluation]
    AE -->|equal-budget candidate runs| RA
    RA -->|resolution + evidence| AE
    AE -->|aggregate + gates| Report[Report]
    Report -->|human approval| Promotion[Controlled Promotion]
```

- **RepoAegis** 执行真实仓库任务：物化固定 commit -> 计划 -> 审批 -> 补丁 -> 容器验证 -> 审查 ->
  commit/push -> 草稿 PR。
- **Target pack** 冻结 RepoAegis commit、运行时契约、候选映射、基线基因组、镜像、评测器、基准、
  工具与策略摘要（`repoaegis-target-pack/v2`）。
- **AegisEvo** 通过版本化 `repoaegis-http-v1` 适配器消费 target pack，运行等预算的 baseline /
  random / evolution 搜索，并报告 resolution、安全、成本与延迟证据（`evaluation-observation/v1`）。
- **受控晋升** 要求绝对质量、统计显著、零安全回归、预算合规与人工审批。新的 RepoAegis 发布创建
  新的 target pack，而不是覆盖旧包。

### 版本兼容

| RepoAegis | Target pack | AegisEvo | 契约 |
|---|---|---|---|
| `0.1.0`（当前 main） | `repoaegis-target-pack/v2`（`repoaegis-v2`） | `0.1.0`（当前 main） | `repoaegis-http-v1` 适配器 + `evaluation-observation/v1` |

跨语言摘要校验与真实联合演示（AegisEvo 驱动真实 RepoAegis 任务到 `completed`、`resolution=true`）
验证该兼容性。控制面见 [RepoAegis](https://github.com/ETOLucy/RepoAegis)。

## 安全与许可

候选补丁受白名单限制，不安全证据是硬否决，晋升要求统计与审批门禁，演示无需凭据或目标仓库写入。
RepoAegis 是外部固定目标描述符；其源码、私有文档与品牌资产不会被复制进本仓库。

残余风险与门禁证据见[威胁模型](docs/threat-model.md)。

基于 [Apache License 2.0](LICENSE) 许可。