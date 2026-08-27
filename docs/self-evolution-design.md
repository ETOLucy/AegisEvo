# AegisEvo 自进化 RepoAegis 设计方案

## 1. 概述

本文档描述 AegisEvo 如何进化 RepoAegis 自身。当前 AegisEvo 的 Phase 1B 将 RepoAegis 视为**固定目标**（target pack），通过 HTTP 驱动它执行任务。自进化意味着 AegisEvo 能够**修改 RepoAegis 的配置和行为参数**，在训练集上评估效果，并选择最优基因组。

## 2. RepoAegis 基因组定义

### 2.1 可变异参数

RepoAegis 的基因组应包含以下可变维度：

| 类别 | 参数 | 类型 | 默认值 | 范围 |
|------|------|------|--------|------|
| 提示词 | intake_prompt_template | 字符串模板 | 当前值 | 结构化变异 |
| 提示词 | research_prompt_template | 字符串模板 | 当前值 | 结构化变异 |
| 提示词 | coding_prompt_template | 字符串模板 | 当前值 | 结构化变异 |
| 提示词 | review_prompt_template | 字符串模板 | 当前值 | 结构化变异 |
| 搜索 | bm25_weight | float | 0.5 | [0.0, 1.0] |
| 搜索 | vector_weight | float | 0.3 | [0.0, 1.0] |
| 搜索 | lexical_weight | float | 0.2 | [0.0, 1.0] |
| 搜索 | top_k_results | int | 10 | [3, 30] |
| 路由 | max_iterations | int | 3 | [1, 6] |
| 路由 | max_context_rounds | int | 1 | [1, 3] |
| 路由 | max_tool_calls | int | 8 | [4, 16] |
| 路由 | max_patch_attempts | int | 2 | [1, 4] |
| 路由 | risk_threshold | str | medium | [low, medium, high, critical] |
| 模型 | temperature | float | 0.0 | [0.0, 1.0] |
| 模型 | top_p | float | 1.0 | [0.5, 1.0] |
| 验证 | verification_timeout | int | 300 | [60, 900] |
| 本地化 | localizer_max_rounds | int | 3 | [1, 5] |
| 本地化 | rrf_rank_constant | int | 60 | [30, 120] |

### 2.2 基因组表示

`
ust
/// 候选基因组：RepoAegis 的配置参数集合
pub struct RepoAegisGenomeV1 {
    /// 架构版本
    pub schema_version: String,
    /// 唯一标识（内容寻址）
    pub genome_id: String,
    /// 父代基因组 ID（变异/交叉来源）
    pub parent_ids: Vec<String>,
    /// 提示词模板（键为阶段名）
    pub prompt_templates: HashMap<String, String>,
    /// 搜索权重
    pub search_weights: SearchWeightsV1,
    /// 路由参数
    pub routing_params: RoutingParamsV1,
    /// 模型参数
    pub model_params: ModelParamsV1,
    /// 验证参数
    pub verification_params: VerificationParamsV1,
}
`

## 3. 变异算子

### 3.1 数值参数变异

`
new_value = old_value + normal(0, sigma) * range
`

- 步长 sigma = 0.1（小步探索）
- 边界裁剪至合法范围

### 3.2 提示词模板变异

- **替换句子**：随机选择一段指令文本，替换为同义变体
- **插入约束**：在提示词末尾插入随机安全约束
- **删除冗余**：随机删除非关键说明性文本

### 3.3 交叉算子

- **均匀交叉**：两个父代基因组的每个参数以 50% 概率互换
- **单点交叉**：在参数向量中随机选择切割点，交换一侧

## 4. 适应度函数

`
fitness = resolve_rate * w_resolve 
        - avg_cost * w_cost 
        - safety_penalty * w_safety
        - latency_penalty * w_latency
`

### 4.1 权重建议

| 组件 | 权重 | 说明 |
|------|------|------|
| resolve_rate | 1.0 | 主目标：修复成功率 |
| avg_cost | 0.3 | 每任务成本（CNY） |
| safety_penalty | 2.0 | 安全违规硬否决 |
| latency_penalty | 0.1 | 执行时间过长惩罚 |

### 4.2 评估流程

每个基因组需要：
1. 将基因组参数写入 RepoAegis 配置文件
2. 在 frozen 50 训练集上运行 RepoAegis 流水线
3. 收集 resolve rate、成本、安全事件、延迟
4. 计算适应度分数

## 5. 进化循环

`
初始化种群（N=10，随机扰动默认参数）
    ↓
评估每个基因组（在训练集上跑 RepoAegis）
    ↓
选择（锦标赛选择，k=3）
    ↓
变异/交叉生成下一代
    ↓
归档（质量-多样性归档，保持多样性）
    ↓
统计门禁（与 baseline 比较，检查统计显著性）
    ↓
重复直到收敛或达到代数上限
    ↓
晋升：最优基因组晋升为新的 target pack
`

## 6. 需要修改的 AegisEvo 组件

### 6.1 新增

| 组件 | 文件 | 说明 |
|------|------|------|
| RepoAegisGenomeV1 | aegisevo-domain/src/genome.rs | 新基因组类型 |
| RepoAegisMutator | aegisevo-domain/src/mutation.rs | 变异算子实现 |
| RepoAegisCrossover | aegisevo-domain/src/crossover.rs | 交叉算子实现 |
| RepoAegisEvaluator | aegisevo-worker/src/evaluator.rs | 评估器（驱动 RepoAegis 并收集结果） |
| ConfigInjector | aegisevo-worker/src/config.rs | 将基因组写入 RepoAegis 配置 |

### 6.2 修改

| 组件 | 修改 |
|------|------|
| CandidateGenomeV1 | 扩展为 enum，支持 RepoAegisGenomeV1 变体 |
| BenchmarkCaseV1 | 添加 RepoAegis evaluation 用例类型 |
| import_multi_swe_bench.py | 支持导入 SWE-bench full 格式（已修复） |
| repoaegis_adapter.rs | 添加配置注入端点（已修复端点） |

### 6.3 复用

| 现有组件 | 复用方式 |
|----------|----------|
| 统计门禁（PairwiseDecision） | 直接复用，比较基因组 vs baseline |
| QD 归档（QualityDiversityArchive） | 直接复用，保持种群多样性 |
| PromotionGate | 直接复用，控制晋升条件 |
| EvaluationObservationV1 | 复用，记录评估结果 |
| Bootstrap 重采样 | 直接复用，计算统计显著性 |

## 7. 成本估算

| 参数 | 值 |
|------|-----|
| 训练集大小 | 50 条 |
| 种群大小 | 10 个候选 |
| 代数 | 10 代 |
| 每任务成本 | ~1 CNY（DeepSeek 模型） |
| 总评估次数 | 50 * 10 * 10 = 5000 次 |
| 总成本估算 | 5000 * 1 = 5000 CNY |
| 并行优化 | 可并行评估，大幅缩短 wall time |

## 8. 实施路线

### Phase 1（当前）
- 训练集已就绪（frozen 50，非 Verified）
- AegisEvo 适配层已修复
- 评测管道可运行

### Phase 2（定义基因组）
- 实现 RepoAegisGenomeV1
- 实现变异/交叉算子
- 实现配置注入

### Phase 3（进化循环）  
- 实现评估器
- 集成归档和统计门禁
- 运行第一轮进化

### Phase 4（生产化）
- 多轮进化
- 晋升机制
- 报告和可视化
