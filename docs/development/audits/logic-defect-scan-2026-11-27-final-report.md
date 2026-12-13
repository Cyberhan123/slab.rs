# 逻辑缺陷扫描：最终报告（2026-11-27）

- **提交:** `225a9aa7`（`main`）。三个阶段的扫描、收尾复核与第五阶段都落在这个提交上，其后没有新提交。批次 0 的修复从它切出，2026-11-28 经 PR #294 合入 `main`（合并提交 `3d5691a3`）。批次 1 的修复在分支 `fix/logic-defects-batch-1` 上（基线 `a63cc482`），2026-12-05 完成，经 PR #295 合入 `main`（合并提交 `21eefc76`）。批次 2 的修复在分支 `fix/logic-defects-batch-2` 上（从 `21eefc76` 切出），2026-12-05 完成，经 PR #296 合入 `main`（合并提交 `013da535`）。批次 3 的修复在分支 `fix/logic-defects-batch-3` 上（从 `013da535` 切出），2026-12-06 完成，经 PR #297 合入 `main`（合并提交 `8d9fcd81`）。批次 3 的后续修复在分支 `fix/logic-defects-batch-3-followups` 上（从 `8d9fcd81` 切出），同日完成，经 PR #298 合入 `main`（合并提交 `1167b828`）。批次 4 的修复在分支 `fix/logic-defects-batch-4` 上（从 `1167b828` 切出），2026-12-07 完成，经 PR #299 合入 `main`（合并提交 `8106208d`）。批次 5 的修复在分支 `fix/logic-defects-batch-5` 上（从 `8106208d` 切出），2026-12-13 完成，经 PR #300 合入 `main`（合并提交 `8eee27a1`）。批次 6 的修复在分支 `fix/logic-defects-batch-6` 上（从 `8eee27a1` 切出），2026-12-13 完成，写到这里时还没有推送、没有开 PR。
- **性质:** 只读代码审计，2026-11-27 至 28 日完成。审计期间源码未改动，没有运行构建或测试。**所有结论都来自读代码，没有一条在运行时复现过。** 修复批次 0 时对其中 16 条做了运行时验证，范围见 3.3 的"批次 0 的验证结果"; 修复批次 1 时对其中 8 条也做了，范围见 3.3 的"批次 1 的验证结果"。修复批次 2 时只有这台 Windows 机器上能跑的路径做了运行时验证——Job-Only 驱动、纯逻辑、真实临时目录上的 DACL 单元测试——范围见 3.3 的"批次 2 的验证结果"; Linux 与 macOS 上的改动只做了类型检查，Windows 提权路径上的运行时行为按用户的要求完全没有验证。修复批次 3 时对其中 5 条做了运行时验证——在真实构建的 `slab-server` 上做修复前后的对照（RUN-04、RUN-05、RUN-06、RUN-14，以及 FE-01 的服务端一侧），范围见 3.3 的"批次 3 的验证结果"; 云模型的三条只对本地的假服务端验证，FE-01 在两个客户端界面上的表现没有验证。**这一批有一处要更正: RUN-05 修复前的实际表现与条目写的不同**，流没有被掐断。修复批次 3 的后续四条（明细第 5 节第 43–46 项）时，四条都在真实构建的 `slab-server` 上做了修复前后的对照，范围见 3.3 的"批次 3 后续修复的验证结果"。修复批次 4 时对其中 3 条（RUN-07、RUN-09、RUN-10）在真实构建的 `slab-server` 上做了修复前后的对照，范围见 3.3 的"批次 4 的验证结果"; **RUN-03 没有在真实的多模态模型上验证**（这台机器没有带 mmproj 的模型，按用户的决定只做了单元测试）。修复批次 5 时对其中 3 条（POL-01、SVC-02、CFG-02）在真实构建的 `slab-server` 上做了修复前后的对照，范围见 3.3 的"批次 5 的验证结果"; MB-02 的服务端部分只在真实构建上看了"等审批、没有在途输出"的一种情形，移动端只有 Dart 单元测试; **RUN-01 的前提在两个本地模型上都没有出现**，修复只在单元测试里验证。修复批次 6 时对七条都做了运行时验证——五条运行时条目在真实构建的 sidecar 上做修复前后的对照，两条桌面宿主条目在调试版桌面应用加 WebView2 的真机上做，范围见 3.3 的"批次 6 的验证结果"; macOS 与 Linux 上没有运行过。
- **证据:** [逻辑缺陷扫描明细](./logic-defect-scan-2026-11-27.md)。本报告只做归纳、排优先级和排路线，不引入明细之外的新发现。文中的 `[ID]` 链接指向明细的条目，条目里有逐行证据和核查过的调用方。
- **读者:** 接手修复、但没有读过明细的人。
- **严重度口径:** Critical = 安全边界绕过、数据丢失 / 损坏、核心路径崩溃或挂死；High = 常见路径行为错误且无绕过方式；Medium = 边界情况行为错误或功能降级；Low = 轻微。收尾复核按这把尺子把三个阶段的严重度统一重排过，变动见 1.3。

- **第五阶段（2026-11-28）:** 审查前四个阶段"只覆盖一部分"的区域里没读过的部分，新增 12 条（[SEC-07](./logic-defect-scan-2026-11-27.md#sec-07)、[SEC-08](./logic-defect-scan-2026-11-27.md#sec-08) 为 High，[RUN-17](./logic-defect-scan-2026-11-27.md#run-17)、[RUN-18](./logic-defect-scan-2026-11-27.md#run-18)、[SVC-04](./logic-defect-scan-2026-11-27.md#svc-04) 为 Medium，[RUN-19](./logic-defect-scan-2026-11-27.md#run-19)、[RUN-20](./logic-defect-scan-2026-11-27.md#run-20)、[SVC-03](./logic-defect-scan-2026-11-27.md#svc-03)、[SVC-05](./logic-defect-scan-2026-11-27.md#svc-05)、[DB-03](./logic-defect-scan-2026-11-27.md#db-03)、[UI-03](./logic-defect-scan-2026-11-27.md#ui-03)、[UI-04](./logic-defect-scan-2026-11-27.md#ui-04) 为 Low），另有 6 处补充并入已有条目（CFG-01、PLG-08、SEC-01、SEC-04、SEC-06、FE-01）。合计 **71 条**，本报告的数字、分组与批次都已同步。页面层与数据层这一轮仍只读完了一部分，媒体后端只扫描了一遍，范围见 1.2 与明细第 6 节。
- **修复·批次 0（2026-11-28）:** 批次 0 的 16 条已修复，经 PR #294 合入 `main`（合并提交 `3d5691a3`）。现在是**已修复 16 条、未修复 55 条**（未修复里 Critical 2、High 9、Medium 22、Low 22）。怎么修的、跑了哪些验证、哪条没验证到见 3.3 的"批次 0 的验证结果"，逐条的改动见明细各条目开头的"修复"一行。本报告第 1.4、2 节里对这 16 条的描述是修复前的状况，保留作证据。
- **修复·批次 1（2026-12-05）:** 批次 1 的 8 条已修复（SEC-02、SEC-07、SEC-01、SEC-06、HOST-02、SBX-01、POL-02、SEC-08），经 PR #295 合入 `main`（合并提交 `21eefc76`）。合入之后是**已修复 24 条、未修复 47 条**（未修复里 Critical 0、High 6、Medium 20、Low 21）。怎么修的、跑了哪些验证、哪条没验证到见 3.3 的"批次 1 的验证结果"，逐条的改动见明细各条目开头的"修复"一行。合入时没有定的两处——打包版桌面应用的来源不在 SEC-02 来源闸门的名单里（明细第 5 节第 22 项）、SBX-01 在 FullAccess 基线下即使平台沙盒不可用也照常执行命令——都在批次 2 里处理了（见下一行）。本报告第 1.4、2 节里对这 8 条的描述同样是修复前的状况。
- **修复·批次 2（2026-12-05）:** 批次 2 的 7 条已修复（SBX-08、SBX-07、SBX-03、SBX-02、SBX-05、SBX-06、POL-03），另加批次 1 留下的三件尾巴: 提权沙盒的 spawn 标签（明细第 5 节第 30 项）、打包版桌面应用的来源不在 SEC-02 来源闸门的名单里（第 22 项; 修之前在真实构建的打包版上复现了——80 秒里 142 次来源拒绝，界面起不来，修之后重新构建再跑一次是 0 次）、FullAccess 下用户显式要求的沙盒没有到位时不再退到直通。在分支 `fix/logic-defects-batch-2` 上（从 `21eefc76` 切出），经 PR #296 合入 `main`（合并提交 `013da535`）。现在是**已修复 31 条、未修复 40 条**（未修复里 Critical 0、High 3、Medium 17、Low 20）。按用户的决定没有做的: SBX-03 的 bwrap 占位（第 33 项）、Windows 提权路径在 FullAccess 下仍然断网（第 37 项）。怎么修的、跑了哪些验证、哪条没验证到见 3.3 的"批次 2 的验证结果"，逐条的改动见明细各条目开头的"修复"一行。这台机器只有 Windows: Linux 与 macOS 的改动只做了类型检查，Windows 提权路径上的运行时行为完全没有验证。本报告第 1.4、2 节里对这 7 条的描述同样是修复前的状况。
- **修复·批次 3（2026-12-06）:** 批次 3 的 11 条已修复（RUN-06、RUN-15、RUN-14、RUN-05、FE-01、RUN-17、RUN-18、RUN-20、RUN-02、RUN-04、RUN-16），在分支 `fix/logic-defects-batch-3` 上（从 `013da535` 切出，12 个提交），经 PR #297 合入 `main`（合并提交 `8d9fcd81`）。现在是**已修复 42 条、未修复 29 条**（未修复里 Critical 0、High 2、Medium 12、Low 15）。怎么修的、跑了哪些验证、哪条没验证到见 3.3 的"批次 3 的验证结果"，逐条的改动见明细各条目开头的"修复"一行。需要留意的一处: RUN-05 在真实构建上的修复前表现与第 1.4、2 节里写的不同——流没有被掐断，而是两个模型的上下文并存、旧会话关不掉（见明细该条与 4.4）。云模型的三条（RUN-17、RUN-18、RUN-20）只对本地的假服务端验证; FE-01 在两个客户端界面上的表现没有验证（没有手机）。本报告第 1.4、2 节里对这 11 条的描述同样是修复前的状况。这一批发现、没有修的七件记在明细第 5 节第 40–46 项，其中第 43–46 项已在后续修复里处理（见下一行）; 各条"修复"一行里标出的字面实现副作用，用户看过之后答复没有要改的。
- **修复·批次 3 的后续（2026-12-06）:** 明细第 5 节的第 43–46 项已修复（量化结果判反、本地聊天接口不加载也不核对请求的模型、harness 接受不存在的会话 id、提示词放不下时错误读不懂），在分支 `fix/logic-defects-batch-3-followups` 上（从 `8d9fcd81` 切出，四个修复提交加两个收尾时的后续提交，另有文档提交 `bdfa6804`），经 PR #298 合入 `main`（合并提交 `1167b828`）。这四条不在上面 71 条里，已修复 / 未修复的数字不变。四条都在真实构建的 `slab-server` 上做了修复前后的对照，范围见 3.3 的"批次 3 后续修复的验证结果"; 逐条的改动见明细各项末尾的"已处理"。需要用户确认的副作用在第 44、45 项: 请求另一个模型会换掉后端上已有的模型、模型没加载时请求要等加载完、后端忙时得到 409; harness 握手被拒时客户端看不到原因、不带 `?session=` 的连接与已删除会话的重连都连不上。这一轮顺带发现、没有修的四件记在明细第 5 节第 47–50 项。
- **修复·批次 4（2026-12-07）:** 批次 4 的 4 条已修复（RUN-03、RUN-07、RUN-09、RUN-10），在分支 `fix/logic-defects-batch-4` 上（从 `1167b828` 切出，四个修复提交，另有文档提交），经 PR #299 合入 `main`（合并提交 `8106208d`）。现在是**已修复 46 条、未修复 25 条**（未修复里 Critical 0、High 1、Medium 11、Low 13）。怎么修的、跑了哪些验证、哪条没验证到见 3.3 的"批次 4 的验证结果"，逐条的改动见明细各条目开头的"修复"一行。需要留意: RUN-03 没有在真实的多模态模型上验证; 两个新上限是写死的常量（内存 1 GiB、磁盘 8 GiB），取值留给用户确认; 新的磁盘上限第一次生效时会把 kv-cache 目录里超出 8 GiB 的最旧快照删掉。这一批发现、没有修的六件记在明细第 5 节第 51–56 项，其中第 52、53 项已在真实构建上复现。下一批是批次 5。本报告第 1.4、2 节里对这 4 条的描述同样是修复前的状况。
- **修复·批次 5（2026-12-13）:** 批次 5 的 5 条已修复（POL-01、SVC-02、CFG-02、RUN-01、MB-02），在分支 `fix/logic-defects-batch-5` 上（从 `8106208d` 切出，五个修复提交，另有文档提交），经 PR #300 合入 `main`（合并提交 `8eee27a1`）。现在是**已修复 51 条、未修复 20 条**（未修复里 Critical 0、High 0、Medium 7、Low 13）。怎么修的、跑了哪些验证、哪条没验证到见 3.3 的"批次 5 的验证结果"，逐条的改动见明细各条目开头的"修复"一行。需要留意: RUN-01 的前提（模型重复使用同一个 `call_id`）在两个本地模型上都没有出现，修复建立在读代码与脚本化输出的测试上; MB-02 没有在真机上看过，服务端"有在途输出"的那种情形只有单元测试; 各条标出的字面实现副作用还需要用户确认——其中两处是行为变化（工作区里批准的 allow 从此排在 `default.rules` 手写的 block 前面; 覆盖层模式下切走工作区后，上一个工作区里改过的设置不再生效），一处是桌面宿主读管理令牌的文件与服务端不再一致（明细第 5 节第 59 项，只读了代码）。这一批顺带发现、没有修的八件记在明细第 5 节第 57–64 项。下一批是批次 6（插件隔离模型）。本报告第 1.4、2 节里对这 5 条的描述同样是修复前的状况。
- **修复·批次 6（2026-12-13）:** 批次 6 的 7 条已修复（PLG-03、PLG-04、PLG-05、PLG-06、PLG-07、HOST-03、HOST-04），在分支 `fix/logic-defects-batch-6` 上（从 `8eee27a1` 切出，七个修复提交加两个补充提交，另有文档提交; 收尾之后应用户的要求补修了明细第 5 节的第 65 项，`c1b44447`）。现在是**已修复 58 条、未修复 13 条**（未修复里 Critical 0、High 0、Medium 3、Low 10）。怎么修的、跑了哪些验证、哪条没验证到见 3.3 的"批次 6 的验证结果"，逐条的改动见明细各条目开头的"修复"一行。需要留意: 真机对照抓到两处第一个提交没做对的地方——HOST-04 之后插件页面在 Windows 上失去全部命令、HOST-03 的定向投递拦不住别的插件收事件——各补了一个提交，改法是问过用户之后定的; PLG-07 的 (a)（宿主签发文件 grant）与 PLG-03 的 OS 级隔离只改了文档; macOS 与 Linux 上没有运行过; 各条标出的字面实现副作用还需要用户确认，其中几处是行为变化（Python 每次调用起一个进程，调试版上中位延迟从 138 毫秒变成 365 毫秒; 同一个插件的回调不再保证顺序; `Slab.api.request` 的上限从 60 秒降到 25 秒; 插件事件改经 SDK 派发的 DOM 事件，页面不再能用 Tauri 的 `listen` 直接订阅; 旧地址下的插件存储读不到了; `localhost` 这类形状的 id 不再挂载）。这一批顺带发现、没有修的十件记在明细第 5 节第 65–74 项，其中第 65 项（Tauri 宿主的导航名单不认条目里的端口）随后补修。下一批是批次 7。本报告第 1.4、2 节里对这 7 条的描述同样是修复前的状况。

## 1. 一页结论

### 1.1 数字

| 严重度 | 条数 | 已修复（批次 0: 2026-11-28; 批次 1、批次 2: 2026-12-05; 批次 3: 2026-12-06; 批次 4: 2026-12-07; 批次 5、批次 6: 2026-12-13） | 未修复 |
|---|---|---|---|
| Critical | 4 | 2 + 2 + 0 + 0 + 0 + 0 + 0 | 0 |
| High | 12 | 3 + 3 + 3 + 1 + 1 + 1 + 0 | 0 |
| Medium | 29 | 7 + 2 + 3 + 5 + 1 + 4 + 4 | 3 |
| Low | 26 | 4 + 1 + 1 + 5 + 2 + 0 + 3 | 10 |
| 合计 | 71 | 16 + 8 + 7 + 11 + 4 + 5 + 7 | 13 |

批次 6 修复之后（2026-12-13，分支上）: 已修复 58 条，其余 13 条未修复（High 0、Medium 3、Low 10）。批次 5 修复之后（2026-12-13，已合入）: 已修复 51 条，其余 20 条未修复（High 0、Medium 7、Low 13）。批次 4 修复之后（2026-12-07，已合入）: 已修复 46 条，其余 25 条未修复（High 1、Medium 11、Low 13）。批次 3 修复之后（2026-12-06，已合入; 同日的后续修复只处理明细第 5 节的待确认项，数字不变）: 已修复 42 条，其余 29 条未修复（High 2、Medium 12、Low 15）。批次 2 修复之后（2026-12-05，分支上）: 已修复 31 条，其余 40 条未修复（High 3、Medium 17、Low 20）。批次 1 修复之后: 已修复 24 条，其余 47 条未修复，其中已经没有 Critical。批次 0 修复之后: 已修复 16 条，其余 55 条未修复。相对三个阶段累计的 53 条: 撤销 1 条，新增 7 条，上调 4 条，没有降级。第五阶段（11-28）在此基础上又新增 12 条（High 2、Medium 3、Low 7），另有 6 处补充并入已有条目，没有调整已有条目的严重度。

### 1.2 覆盖到哪里

- **逐行读过:** HTTP 网关与全部中间件；沙盒内核（`slab-sandboxing`、`slab-windows-sandbox`、`slab-linux-sandbox`、`slab-sandbox-helper`）；插件运行时权限层（Python 运行时全部手写代码、JS 运行时的插件执行路径、`slab-jsonrpc`、安装流程）；推理运行时主体（`slab-runtime-core` 的调度与准入、`slab-runtime` 的编排与 llama 引擎、`slab-llama` 主体、app-core 的对话与模型加载状态机）；权限策略引擎；桌面宿主的主要文件。第五阶段又读完了: 推理运行时的云模型路径、`infra/rpc` 的 `runtime_protocol.rs` / `codec.rs` / `gateway.rs`、slab-llama 的采样器与模型加载、`bin/slab-runtime` 的 contracts / dtos / cli / config、`domain/services/agent/` 的 `response/*`、`compact.rs`、`harness.rs`、`mod.rs`，以及 `workspace/lsp.rs`、`cloud_activation.rs`、媒体任务的仓储与音频 / 视频 / 字幕服务、安装流程的主体、`slab-core` 里没读过的部分。
- **只覆盖一部分:** 页面层（第五阶段之后: `slab-core` 读完了; `slab-ui` 读了设置页的两个编辑器与工作区 / 助手 / hub / 插件 / 任务页的主要 hook，约占三分之一; Flutter 读了网络、设置、会话这几层。工作区的 LSP / 语言客户端与全部组件、助手页的入口与全部消息组件、hub / 插件 / 任务 / 音频 / 视频 / 图片页的组件、Flutter 的聊天界面与输入框都还没有读）；数据层（读了媒体任务的仓储、音频 / 视频 / 字幕服务、安装流程的主体、云模型目录、工作区 LSP; 各仓储主体、模型包与配置文档、下载与加载的后半、`workspace/file_system.rs` 没有读）；媒体后端（只扫描了一遍）。
- **完全没有审:** Agent 的其余部分（`turn_tool_call` 主体、压缩、记忆、上下文、tracing 各 crate）；`packages/slab-desktop` / `slab-web` / `slab-components` / `slab-plugin-*`；`plugins/*` 源码；rustyscript `Runtime`。

这份报告不是全项目清单，它只说明列出的这些地方有问题。逐文件的清单见第 4 节和明细第 6 节。

### 1.3 收尾复核改了什么

| 变化 | 条目 | 原因 |
|---|---|---|
| 撤销 | [POL-04](./logic-defect-scan-2026-11-27.md#pol-04) | 工具没有给出根时，描述符会被线程的工作区回填，判定用的根与执行用的根其实一致 |
| 新增 | [SEC-06](./logic-defect-scan-2026-11-27.md#sec-06) | 不鉴权的 `/v1/chat/completions` 可以让服务端读出本机图片 |
| 新增 | [HOST-04](./logic-defect-scan-2026-11-27.md#host-04) | 所有插件的页面同源，存储互通 |
| 新增 | [PLG-08](./logic-defect-scan-2026-11-27.md#plg-08) | 插件安装来源不限制 scheme、主机与体积 |
| 新增 | [PLG-09](./logic-defect-scan-2026-11-27.md#plg-09) | 插件响应的 1MB 上限在整体读入之后才检查 |
| 新增 | [RUN-14](./logic-defect-scan-2026-11-27.md#run-14) | 空闲卸载进行期间到达的请求会失败 |
| 新增 | [RUN-15](./logic-defect-scan-2026-11-27.md#run-15) | 自动重载没有单飞保护 |
| 新增 | [RUN-16](./logic-defect-scan-2026-11-27.md#run-16) | 模型自带的 chat template 同步渲染且没有步数上限 |
| 上调到 Critical | [SEC-03](./logic-defect-scan-2026-11-27.md#sec-03)、[RUN-11](./logic-defect-scan-2026-11-27.md#run-11) | 一个未鉴权请求就能让整个服务进程不可用，按口径属于"核心路径崩溃或挂死" |
| 上调到 High | [SBX-05](./logic-defect-scan-2026-11-27.md#sbx-05)、[RUN-03](./logic-defect-scan-2026-11-27.md#run-03) | 一个让 FullAccess 也无法联网且无配置可放行，一个让多模态对话只能用一轮；都是常见路径上的行为错误且无绕过方式 |

新增的 7 条全部来自之前的待确认项和未核实线索，靠读代码定论。仍然定不了的有 7 项（需要 macOS、Linux、Windows 真机或真实模型），留在明细第 5 节并补了验证步骤。

**第五阶段（11-28）新增的 12 条与并入的 6 处:**

| 条目 | 内容 |
|---|---|
| [SEC-07](./logic-defect-scan-2026-11-27.md#sec-07) | 管理令牌对官方客户端不可用: 桌面 / 网页的 REST 不带令牌，所有 WebSocket 都带不了; 移动端真机在两种配置下都连不上 |
| [SEC-08](./logic-defect-scan-2026-11-27.md#sec-08) | 工作区打开文件时，原生语言服务器优先从被打开仓库的 `node_modules/.bin` 解析并直接执行 |
| [RUN-17](./logic-defect-scan-2026-11-27.md#run-17)、[RUN-18](./logic-defect-scan-2026-11-27.md#run-18)、[RUN-19](./logic-defect-scan-2026-11-27.md#run-19)、[RUN-20](./logic-defect-scan-2026-11-27.md#run-20) | 云模型路径: 流被提前结束时当成完成; 调用没有任何超时; GBNF 初始化失败时静默降级; 探测缓存不随 `api_base` 失效 |
| [SVC-04](./logic-defect-scan-2026-11-27.md#svc-04)、[SVC-05](./logic-defect-scan-2026-11-27.md#svc-05)、[DB-03](./logic-defect-scan-2026-11-27.md#db-03) | 安装向导没有单飞保护、缓存损坏后不自愈; 自动激活的云模型行上的修改被回滚; 媒体任务的取消只是标记、视频宽高不校验偶数 |
| [UI-03](./logic-defect-scan-2026-11-27.md#ui-03)、[UI-04](./logic-defect-scan-2026-11-27.md#ui-04)、[SVC-03](./logic-defect-scan-2026-11-27.md#svc-03) | 助手输入框接受任意附件但只发图片; hub 页下载跟踪误报、新对话切工作区失败清掉消息; `/responses` 的恢复合并整条链、流式用量恒为零 |
| 并入已有条目 | CFG-01（触发形态更正）、PLG-08（更新流程从不带哈希）、SEC-01（字幕渲染可向任意路径写入调用方给的内容）、SEC-04（图生图 / 图生视频的参考图同样受 2MB 限制）、SEC-06（音频转写接口的 `path`）、FE-01（移动端 REST 的模型加载也是 30 秒超时） |

待确认项从 7 项增加到 11 项，新增的 4 项同样要真机才能定论: 主 GPU 占用率与压缩门、关闭或切换工作区时的未保存编辑、git 面板的 diff 编辑器是否复用旧内容、删除已加载模型后显存何时释放。

### 1.4 最该先处理的事（前八件来自收尾复核，后两件来自第五阶段）

**批次 0 之后（2026-11-28）的状态:** 第 2 件（SEC-03、RUN-11）已修复; 第 7 件里的 SBX-04 已修复（运行时行为待 Linux 验证），SBX-03、SBX-05 仍在; 第 8 件里的 PLG-01、PLG-02 已修复。其余各件都还没有动，下一批是第 1 件，连同第 9、10 件（批次 1）。下面的正文是修复前的描述。

**批次 1 之后（2026-12-05）的状态:** 第 1 件（SEC-02、SEC-01、SEC-06）、第 3 件里的 SBX-01 与 POL-02、第 9 件 SEC-07、第 10 件 SEC-08 已修复（经 PR #295 合入 `main`）; 第 3 件当时剩下的 SBX-02、SBX-03 在批次 2 修掉了，见下一段。

**批次 2 之后（2026-12-05）的状态:** 第 3 件剩下的 SBX-02 与第 7 件剩下的 SBX-03、SBX-05 已在批次 2 修复（经 PR #296 合入 `main`; SBX-03 的 bwrap 占位按用户的决定没有做）。

**批次 3 之后（2026-12-06）的状态:** 第 5 件（RUN-05、RUN-06、FE-01）已在分支 `fix/logic-defects-batch-3` 上修复，经 PR #297 合入（合并提交 `8d9fcd81`）。其中 RUN-05 修复前在真实构建上的表现与下面的描述不同: 流没有被掐断，而是两个模型的上下文并存、旧会话关不掉（见明细该条）。十件事里还没有动的只剩第 4、6 件，分别排在批次 4、批次 5。下一批是批次 4。下面的正文是修复前的描述。

**批次 4 之后（2026-12-07）的状态:** 第 4 件（RUN-03）已在分支 `fix/logic-defects-batch-4` 上修复（经 PR #299 合入 `main`，合并提交 `8106208d`），但没有在真实的多模态模型上验证。十件事里还没有动的只剩第 6 件，排在批次 5; 下一批是批次 5。下面的正文是修复前的描述。

**批次 5 之后（2026-12-13）的状态:** 第 6 件（POL-01、SVC-02）已在分支 `fix/logic-defects-batch-5` 上修复（经 PR #300 合入 `main`，合并提交 `8eee27a1`）: 切换工作区时规则集与设置覆盖层都跟着换了（SVC-02 只对以覆盖层模式启动的进程生效）。十件事到此都在某个批次里处理过了，按用户决定留下的几处写在明细第 5 节。清单之外剩下的 20 条排在批次 6 与批次 7，下一批是批次 6（插件隔离模型）。下面的正文是修复前的描述。

**批次 6 之后（2026-12-13）的状态:** 批次 6 的 7 条（PLG-03 到 PLG-07、HOST-03、HOST-04）已在分支 `fix/logic-defects-batch-6` 上修复，其中两条桌面宿主条目在真机对照之后各补了一个提交。清单之外剩下的 13 条排在批次 7，下一批是批次 7。下面的正文是修复前的描述。

1. **网关不校验请求来自谁，管理令牌只盖住一小半路由。** 默认配置（回环、无令牌）下任意网页可以连上工作区终端、驱动 Agent 并自行批准工具调用；配置令牌并对局域网开放后，插件安装、模型删除、推理接口等 13 组路由仍然不鉴权，其中推理接口还能让服务端读出本机图片。这是所有远程利用的总入口，PLG-01、PLG-08、RUN-11、SEC-06 的实际影响面都由它决定。证据: [`auth.rs:45`](../../../bin/slab-server/src/api/middleware/auth.rs#L45)、[`api/mod.rs:35-37`](../../../bin/slab-server/src/api/mod.rs#L35-L37)、[`harness/mod.rs:53-61`](../../../bin/slab-server/src/api/v1/agent/harness/mod.rs#L53-L61)、[`chat/local.rs:108-129`](../../../crates/slab-app-core/src/domain/services/chat/local.rs#L108-L129)。条目: [SEC-02](./logic-defect-scan-2026-11-27.md#sec-02)、[SEC-01](./logic-defect-scan-2026-11-27.md#sec-01)、[SEC-06](./logic-defect-scan-2026-11-27.md#sec-06)。
2. **两个请求就能让整个服务不可用的点。** trace 中间件把任何请求体整体读进内存，任意网页不用预检就能打；结构化输出的 schema 编译器没有复杂度上限，一个几十字节的请求让进程栈溢出退出。桌面端不会自动重启 slab-server，所以后果是重启应用。两处都是局部修改。证据: [`trace.rs:121`](../../../bin/slab-server/src/api/middleware/trace.rs#L121)、[`gbnf.rs:561-597`](../../../crates/slab-app-core/src/domain/services/chat/gbnf.rs#L561-L597)。条目: [SEC-03](./logic-defect-scan-2026-11-27.md#sec-03)、[RUN-11](./logic-defect-scan-2026-11-27.md#run-11)。
3. **沙盒的 fail-closed 闸门实际是 fail-open。** 不带目录启动、关闭工作区、Linux 没有可用机制、Windows 提权被拒，这四种情况下 Agent 的 shell 命令以服务进程的完整权限直接执行，连词法门禁都不经过。"替我审批"模式对 shell 命令的自动放行又是一份黑名单，两者叠加意味着被提示注入的 Agent 可以不弹审批、不经沙盒地执行联网命令。必须一起修。证据: [`bootstrap.rs:657-685`](../../../crates/slab-app-core/src/infra/agent/bootstrap.rs#L657-L685)、[`slab-shell-command/src/lib.rs:135-136`](../../../crates/slab-shell-command/src/lib.rs#L135-L136)、[`safety.rs:141-158`](../../../crates/slab-exec-policy/src/safety.rs#L141-L158)。条目: [SBX-01](./logic-defect-scan-2026-11-27.md#sbx-01)、[POL-02](./logic-defect-scan-2026-11-27.md#pol-02)。
4. **多模态对话只能用一轮。** 会话里发过一张图之后，每一次后续调用都因为 marker 数与 bitmap 数不等而失败，重载模型、重启应用都恢复不了。证据: [`engine.rs:262-281`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L262-L281)、[`engine.rs:1731-1735`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L1731-L1735)。条目: [RUN-03](./logic-defect-scan-2026-11-27.md#run-03)。
5. **模型加载路径不看在途请求，失败时也不更新状态。** 加载或切换模型会掐断正在进行的生成，截断的内容被当成完整回复；切换失败后原模型已被卸载，上一层仍记为"已加载"，之后每一轮都失败；`turn/start` 要等模型下载加载完才应答，界面 30 秒就判超时。这几条共用同一套状态，适合一次改完。证据: [`orchestrator.rs:180-211`](../../../bin/slab-runtime/src/domain/runtime/orchestrator.rs#L180-L211)、[`engine.rs:1122-1125`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L1122-L1125)、[`ggml_llama_service.rs:23-41`](../../../bin/slab-runtime/src/application/services/ggml_llama_service.rs#L23-L41)、[`harness-client.ts:77-78`](../../../packages/slab-core/src/harness/harness-client.ts#L77-L78)。条目: [RUN-05](./logic-defect-scan-2026-11-27.md#run-05)、[RUN-06](./logic-defect-scan-2026-11-27.md#run-06)、[FE-01](./logic-defect-scan-2026-11-27.md#fe-01)。
6. **工作区切换只换了一把锁。** "仅在此工作区始终允许"的规则实际跨工作区生效，重启后也不加载；设置覆盖层同样停在启动时的工作区。同一个根因。证据: [`runtime.rs:207-279`](../../../crates/slab-app-core/src/infra/agent/runtime.rs#L207-L279)、[`exec_policy.rs:128-157`](../../../crates/slab-app-core/src/infra/agent/exec_policy.rs#L128-L157)。条目: [POL-01](./logic-defect-scan-2026-11-27.md#pol-01)、[SVC-02](./logic-defect-scan-2026-11-27.md#svc-02)。
7. **沙盒在各个平台上没有真正落实。** `.git` 等受保护目录只有 macOS 强制，经 git hook 可以在沙盒外执行代码；Landlock 回退把只读基线当成可写；网络在 Linux / macOS 上写死阻断，FullAccess 也无法联网。证据: [`platform/windows.rs:206-257`](../../../crates/slab-sandboxing/src/platform/windows.rs#L206-L257)、[`landlock.rs:149-162`](../../../crates/slab-linux-sandbox/src/landlock.rs#L149-L162)、[`guard.rs:146-167`](../../../crates/slab-sandboxing/src/guard.rs#L146-L167)。条目: [SBX-03](./logic-defect-scan-2026-11-27.md#sbx-03)、[SBX-04](./logic-defect-scan-2026-11-27.md#sbx-04)、[SBX-05](./logic-defect-scan-2026-11-27.md#sbx-05)。
8. **安装插件即可执行脚本，插件的网络白名单可被重定向绕过。** `bun install` 以用户权限运行，不看清单权限；`fetch` 只校验首个 URL。证据: [`plugin.rs:253-255`](../../../crates/slab-app-core/src/domain/services/plugin.rs#L253-L255)、[`plugin/package.rs:52-71`](../../../crates/slab-app-core/src/domain/services/plugin/package.rs#L52-L71)、[`deno/mod.rs:912-929`](../../../bin/slab-js-runtime/src/infra/deno/mod.rs#L912-L929)。条目: [PLG-01](./logic-defect-scan-2026-11-27.md#plg-01)、[PLG-02](./logic-defect-scan-2026-11-27.md#plg-02)。

第五阶段之后，这张清单要加两条，都应该排进前面的批次:

9. **配置了管理令牌，官方客户端反而用不了。** 桌面 / 网页的 REST 从不带 `Authorization`，所有 WebSocket 也带不了; 用户在设置页填上令牌的那一刻，助手、设置、工作区就全部 401，应用内没有恢复的办法。移动端真机在不配令牌（绑定局域网地址时四个鉴权组对所有人 401）和配了令牌（REST 通、harness WebSocket 不通）两种配置下都连不上。这等于把用户推向"不配令牌"，也就是 [SEC-02](./logic-defect-scan-2026-11-27.md#sec-02) 的那个默认状态。证据: [`auth.rs:32-47`](../../../bin/slab-server/src/api/middleware/auth.rs#L32-L47)、[`index.ts:66`](../../../packages/api/src/index.ts#L66)、[`harness_client.dart:72-77`](../../../flutter/slab-mobile/lib/data/harness/harness_client.dart#L72-L77)。条目: [SEC-07](./logic-defect-scan-2026-11-27.md#sec-07)。
10. **编辑器自己拉起的进程不在沙盒里。** 打开一个别人的仓库再打开一个 Rust / Go / C / Python 文件，内置的语言服务器会优先从这个仓库的 `node_modules/.bin` 解析并直接执行，没有信任提示，继承服务进程的环境变量。沙盒与审批只盖住 Agent 的工具调用。证据: [`lsp.rs:435-468`](../../../crates/slab-app-core/src/domain/services/workspace/lsp.rs#L435-L468)、[`lsp.rs:331-355`](../../../crates/slab-app-core/src/domain/services/workspace/lsp.rs#L331-L355)。条目: [SEC-08](./logic-defect-scan-2026-11-27.md#sec-08)。

## 2. 风险全景

71 条按根因分成七组，另有三条单列。第五阶段新增的 12 条已经并进这张表。每条只归最贴切的一组；跨组的关联在正文里点出。批次 0、1、2、3、4、5、6 修掉的 58 条仍留在各组里，用来解释根因。各组剩余的未修复条数（批次 6 之后）: 2.1 剩 0 条（PLG-01、PLG-02、PLG-08 批次 0 已修，SEC-02、SEC-01、SEC-06、HOST-02、SEC-08 批次 1 已修，SBX-07 批次 2 已修，HOST-03、HOST-04、PLG-04、PLG-06 批次 6 已修）、2.2 剩 1 条（SBX-04 批次 0 已修，SBX-01、POL-02 批次 1 已修，SBX-02、SBX-03、SBX-05、SBX-06、POL-03 批次 2 已修，CFG-02、MB-02 批次 5 已修，PLG-03、PLG-05 批次 6 已修; 剩下的是 RUN-19）、2.3 剩 3 条（SEC-05、CFG-01、RUN-12 批次 0 已修，SEC-07 批次 1 已修，SBX-08 批次 2 已修，FE-01、RUN-04、RUN-02、RUN-18 批次 3 已修，RUN-03、RUN-07 批次 4 已修，RUN-01 批次 5 已修，PLG-07 批次 6 已修）、2.4 剩 4 条（RUN-08、DB-01、MB-01、HOST-01 已修，RUN-05、RUN-06、RUN-17、RUN-20 批次 3 已修）、2.5 剩 1 条（SEC-03、RUN-11、EVT-01、PLG-09 已修，RUN-16 批次 3 已修，RUN-09、RUN-10 批次 4 已修）、2.6 剩 1 条（DB-02 已修，RUN-14、RUN-15 批次 3 已修）、2.7 的两条都在批次 5 修掉了，2.8 没有动。输入没有上限这一组修掉了一半，其中两个 Critical 都在这里; 剩下的两个 Critical（SEC-02、SBX-01）都在批次 1，已于 2026-12-05 修复。批次 2 修掉的 7 条里有 5 条在"一层的承诺由另一层实现"这一组，这一组从 13 条降到 5 条，剩下的五条里四条是插件、配置与移动端的。批次 3 修掉的 11 条分布在 2.3（FE-01、RUN-04、RUN-02、RUN-18）、2.4（RUN-05、RUN-06、RUN-17、RUN-20）、2.5（RUN-16）与 2.6（RUN-14、RUN-15）; "状态镜像"这一组从 12 条降到 4 条，"先检查后执行"这一组只剩 SVC-04。批次 4 修掉的 4 条在 2.3（RUN-03、RUN-07）与 2.5（RUN-09、RUN-10）。批次 5 修掉的 5 条在 2.2（CFG-02、MB-02）、2.3（RUN-01）与 2.7（POL-01、SVC-02）;"工作区切换只换了根"这一组（2.7）到此清空。批次 6 修掉的 7 条在 2.1（HOST-03、HOST-04、PLG-04、PLG-06）、2.2（PLG-03、PLG-05）与 2.3（PLG-07）; "权限与隔离缺口"这一组（2.1）到此清空。（批次 5 之后那一次写的 2.2"剩 5 条"按表数是 3 条，这里一并更正。）

| 组 | 条数 | 其中 Critical / High |
|---|---|---|
| 2.1 权限与隔离缺口 | 13 | 1 / 4 |
| 2.2 一层的承诺由另一层实现 | 13 | 1 / 4 |
| 2.3 跨层契约错配 | 16 | 0 / 3 |
| 2.4 状态镜像没有跟着真实状态更新 | 12 | 0 / 0 |
| 2.5 输入没有上限 | 8 | 2 / 0 |
| 2.6 先检查后执行，中间不复核 | 4 | 0 / 0 |
| 2.7 工作区切换只换了根 | 2 | 0 / 1 |
| 2.8 单列 | 3 | 0 / 0 |

### 2.1 权限与隔离缺口（13 条）

**共同机制。** 系统里有明确的"谁可以做什么"的约定（管理令牌、插件清单、插件各自的 WebView），但某个入口没有执行它。缺口往往只是一两行——少挂一层中间件、少校验一个头、少分一个目录——却决定了其它缺陷能不能被远程触达。

| 条目 | 严重度 | 缺的是哪一道检查 |
|---|---|---|
| [SEC-02](./logic-defect-scan-2026-11-27.md#sec-02) | Critical | WebSocket 入口不校验 Origin，HTTP 不校验 Host |
| [SEC-01](./logic-defect-scan-2026-11-27.md#sec-01) | High | 鉴权中间件只挂在 4 个路由组上，其余 13 组没有 |
| [SEC-06](./logic-defect-scan-2026-11-27.md#sec-06) | Medium | 为桌面端设计的本地图片路径，经不鉴权的推理接口对外开放 |
| [HOST-02](./logic-defect-scan-2026-11-27.md#host-02) | Low | 插件页面的 CSP 用字面回环地址判断"本地 API" |
| [HOST-03](./logic-defect-scan-2026-11-27.md#host-03) | Low | 插件事件用全局广播，任何插件都能订阅别的插件的事件 |
| [HOST-04](./logic-defect-scan-2026-11-27.md#host-04) | Low | 所有插件的页面同源，`localStorage` 等存储互通 |
| [SBX-07](./logic-defect-scan-2026-11-27.md#sbx-07) | Medium | Windows 提权沙盒的写授权按包 SID 发放，跨工作区累积且不回收 |
| [PLG-01](./logic-defect-scan-2026-11-27.md#plg-01) | High | 安装时执行 `bun install`，不看清单权限，不在沙盒里 |
| [PLG-02](./logic-defect-scan-2026-11-27.md#plg-02) | High | 插件 `fetch` 只校验首个 URL，重定向后的每一跳不再校验 |
| [PLG-04](./logic-defect-scan-2026-11-27.md#plg-04) | Medium | 插件与宿主共用 stdout 上的协议流，可以伪造应答 |
| [PLG-06](./logic-defect-scan-2026-11-27.md#plg-06) | Medium | 所有 Python 插件共用一个解释器 |
| [PLG-08](./logic-defect-scan-2026-11-27.md#plg-08) | Low | 插件安装来源不限制 scheme、主机与体积; 更新流程从不带哈希 |
| [SEC-08](./logic-defect-scan-2026-11-27.md#sec-08) | High | 没有"工作区信任"这一道检查: 被打开仓库的 `node_modules/.bin` 排在语言服务器搜索顺序的最前，不经沙盒、不提示 |

**统一修法。** 把"谁在调用"的判断放到入口处统一做，而不是在每个功能点各做一遍: 在 `api::build` 上对整个 `/v1` 挂鉴权，用显式白名单豁免少数启动期端点；WebSocket 升级处校验 Origin；为桌面端开的便利（本地图片路径）只在受信任的通道上生效。插件一侧先堵两个可以直接利用的点（安装脚本、重定向），隔离模型（协议通道、解释器、页面 origin）放到后面的批次。

### 2.2 一层的承诺由另一层实现（13 条）

**共同机制。** 上一层写下一个承诺——注释说"shell 被挡住"、README 说"已被阻断"、设置说明说"仅此工作区"——而负责兑现的那一层并不知情，它用另一种语义理解同一个信号。`None` 在闸门那里是"拒绝"，到了执行器那里是"不隔离"；`Blocked` 在配置里是"断网"，到了各个平台变成了强度不同的检查。

| 条目 | 严重度 | 承诺 | 实际 |
|---|---|---|---|
| [SBX-01](./logic-defect-scan-2026-11-27.md#sbx-01) | Critical | 驱动为 `None` 时 shell 被挡住 | 回退到不隔离的直通执行 |
| [SBX-02](./logic-defect-scan-2026-11-27.md#sbx-02) | High | Windows 沙盒 | 只有 Job Object 和一份黑名单式的词法门禁 |
| [SBX-03](./logic-defect-scan-2026-11-27.md#sbx-03) | High | `.git` 等元数据只读 | 只有 macOS 强制 |
| [SBX-04](./logic-defect-scan-2026-11-27.md#sbx-04) | High | 只读基线 | Landlock 回退下工作区可写 |
| [SBX-05](./logic-defect-scan-2026-11-27.md#sbx-05) | High | 网络已阻断 | FullAccess 也断网；判定靠两个子串 |
| [SBX-06](./logic-defect-scan-2026-11-27.md#sbx-06) | Medium | bwrap 不可用时回退到 Landlock | 只在 bwrap 二进制缺失时才回退 |
| [POL-02](./logic-defect-scan-2026-11-27.md#pol-02) | Medium | "替我审批"只自动放行安全的 shell 命令 | 判定是黑名单，加引号即可绕过 |
| [POL-03](./logic-defect-scan-2026-11-27.md#pol-03) | Medium | 前缀规则 | 路径和 URL 没有分隔符边界 |
| [PLG-03](./logic-defect-scan-2026-11-27.md#plg-03) | Medium | README: Python 插件的文件、网络、子进程访问已被阻断 | 审计钩子黑名单，漏掉多条路径 |
| [PLG-05](./logic-defect-scan-2026-11-27.md#plg-05) | Medium | 30 秒执行超时 | 拦不住同步死循环；Python 侧在任何平台都不生效 |
| [CFG-02](./logic-defect-scan-2026-11-27.md#cfg-02) | Medium | `.slab/.gitignore` 的标题是"Local Slab workspace state" | 没有任何规则，密钥会被提交进仓库 |
| [MB-02](./logic-defect-scan-2026-11-27.md#mb-02) | Medium | 客户端注释: 重连时服务端会重新请求挂着的审批 | 服务端不重发，卡片消失后等到超时被拒 |
| [RUN-19](./logic-defect-scan-2026-11-27.md#run-19) | Low | 采样链保证按请求的结构化输出 | 语法初始化一失败就退回无约束采样，照样返回 200 |

**统一修法。** 这一组的通病是用黑名单、子串匹配和"文档里写一句"代替真正的执行。两个方向: 让承诺落到 OS 层或真正的命令解析上——仓库里已有 `slab-shell-command`，POL-02、SBX-02、SBX-05 的第三点都应该先取到被调用的程序和参数再判断；兑现不了的承诺改成如实描述，并在界面与审批卡片上标明当前会话有没有沙盒。SBX-06 需要在启动时实际探测一次 bwrap 能不能用。

### 2.3 跨层契约错配（16 条）

**共同机制。** 边界两侧各自成立、合起来出错。最集中的两种形态是"一层的超时或上限先于另一层的完成"和"一份实现有两份拷贝，只改了一份"。

| 条目 | 严重度 | 错配的两端 |
|---|---|---|
| [FE-01](./logic-defect-scan-2026-11-27.md#fe-01) | High | 客户端统一 30 秒超时，服务端 `turn/start` 却等模型下载加载完才应答 |
| [RUN-03](./logic-defect-scan-2026-11-27.md#run-03) | High | 复用计划只比较文本前缀，多模态输入却要求 marker 数与 bitmap 数相等 |
| [SEC-04](./logic-defect-scan-2026-11-27.md#sec-04) | Medium | handler 假定上限是 1GB / 10GB，提取器默认 2MB，而且是整体读入之后才比上限 |
| [SEC-05](./logic-defect-scan-2026-11-27.md#sec-05) | Medium | 日志脱敏只认 `token=…` 形状，设置更新的请求体是 `{"op":"set","value":…}` |
| [CFG-01](./logic-defect-scan-2026-11-27.md#cfg-01) | Medium | 数组元素按 id 对应，匹配不上时却按数组下标回填密钥 |
| [RUN-01](./logic-defect-scan-2026-11-27.md#run-01) | Medium | 审批表以 `call_id` 为键，id 却由模型给出、不保证唯一 |
| [RUN-04](./logic-defect-scan-2026-11-27.md#run-04) | Medium | 运行时 300 秒上限，app-core 给的是 30 分钟，量化本身要更久 |
| [RUN-12](./logic-defect-scan-2026-11-27.md#run-12) | Medium | 运行时已修好的 UTF-8 切片，app-core 里那份拷贝没有同步 |
| [RUN-02](./logic-defect-scan-2026-11-27.md#run-02) | Low | 传入的超时只约束拿名额这前半步 |
| [RUN-07](./logic-defect-scan-2026-11-27.md#run-07) | Low | stop 命中算完成、要提交快照，取消标志却让会话不满足空闲条件 |
| [RUN-13](./logic-defect-scan-2026-11-27.md#run-13) | Low | 用"消息数是否大于 1"猜客户端是否自带历史，重试与续写都会中招 |
| [SBX-08](./logic-defect-scan-2026-11-27.md#sbx-08) | Low | Job-Only 路径的 `env` 是追加覆盖，提权路径是整体替换 |
| [PLG-07](./logic-defect-scan-2026-11-27.md#plg-07) | Low | 插件权限层的四处不一致 |
| [SEC-07](./logic-defect-scan-2026-11-27.md#sec-07) | High | 鉴权中间件只认 `Authorization` 头; 浏览器与 Flutter 的 WebSocket 都不带，桌面 / 网页的 REST 也不带 |
| [RUN-18](./logic-defect-scan-2026-11-27.md#run-18) | Medium | 重试分类把 `timeout` 当瞬时错误; 云模型路径上没有任何一层会产生超时，压缩路径的调用又不在取消的保护之内 |
| [UI-04](./logic-defect-scan-2026-11-27.md#ui-04) | Low | hub 页给下载跟踪定了 30 分钟; 服务端的下载以小时计，一次轮询失败也被当成任务失败 |

**统一修法。** 逐条对齐，多数是单点修改: 让长耗时 RPC 立即应答或放宽超时；让上限在读取过程中生效；让校验层知道约束会变成什么；两份相同的函数合并成一份。RUN-03 例外——它要改会话绑定的结构，和 2.5 节的 KV 缓存问题一起做。

### 2.4 状态镜像没有跟着真实状态更新（12 条）

**共同机制。** 上一层维护着一份关于下一层状态的记录（"模型已加载""任务在运行""连接可用"），只在成功路径上更新。失败、超时、截断发生时记录不动，之后的每个判断都建立在这份过期的记录上。页面层是同一类问题的另一面: 异步操作返回后不看期间发生了什么就写回状态。

| 条目 | 严重度 | 没被更新的状态 |
|---|---|---|
| [RUN-05](./logic-defect-scan-2026-11-27.md#run-05) | Medium | 引擎被替换、流被静默关闭，却按正常完成收尾 |
| [RUN-06](./logic-defect-scan-2026-11-27.md#run-06) | Medium | 切换失败后原模型已卸载，仍记为已加载 |
| [RUN-08](./logic-defect-scan-2026-11-27.md#run-08) | Medium | 快照恢复失败后既不回退也不清除，下一次又装回同一份 |
| [DB-01](./logic-defect-scan-2026-11-27.md#db-01) | Medium | 进程被杀后任务永远停在 running，同一模型无法再下载 |
| [MB-01](./logic-defect-scan-2026-11-27.md#mb-01) | Medium | 拨号超时后重连链断掉，状态停在"连接中" |
| [HOST-01](./logic-defect-scan-2026-11-27.md#host-01) | Medium | 传输错误后坏连接不重置，直到重启应用 |
| [UI-02](./logic-defect-scan-2026-11-27.md#ui-02) | Medium | 把一次瞬时断开当成永久失败，关掉监听后不再重建 |
| [UI-01](./logic-defect-scan-2026-11-27.md#ui-01) | Low | 恢复默认成功后无条件删除期间输入的新草稿 |
| [AGT-01](./logic-defect-scan-2026-11-27.md#agt-01) | Low | `shutdown` 在收尾窗口先移除条目再报错，任务被脱钩 |
| [RUN-17](./logic-defect-scan-2026-11-27.md#run-17) | Medium | 云模型的流被对端提前结束时既没有 `End` 也没有错误，截断的内容按"完成"落库，进行到一半的工具调用整个消失 |
| [SVC-05](./logic-defect-scan-2026-11-27.md#svc-05) | Low | 自动激活的云模型行: 对账把"用户改过"当成"目录漂移"，整行回写时把采样预设一并清空 |
| [RUN-20](./logic-defect-scan-2026-11-27.md#run-20) | Low | `/responses` 能力探测的缓存只按厂商 id 记，`api_base` 改了之后一小时内沿用旧结论 |

**统一修法。** 给每个状态机补上失败分支: 失败时复位或回滚、瞬时错误与永久错误分开处理、异步回调写回之前比对快照。RUN-05、RUN-06 与 2.6 节的 RUN-14、RUN-15 同在模型加载这一处，应当一起改。

### 2.5 输入没有上限（8 条）

**共同机制。** 来自请求、模型文件或网络响应的输入，其大小或复杂度在某一层没有对应的限制: 请求体在提取器的上限生效之前就被读完；schema 里的数组长度变成了递归深度；通道和快照只增不减。

| 条目 | 严重度 | 没有上限的是什么 |
|---|---|---|
| [SEC-03](./logic-defect-scan-2026-11-27.md#sec-03) | Critical | 中间件读入的请求体与响应体 |
| [RUN-11](./logic-defect-scan-2026-11-27.md#run-11) | Critical | schema 的 `maxItems` / `minItems` 与对象字段数，变成递归深度和指数级规则 |
| [RUN-09](./logic-defect-scan-2026-11-27.md#run-09) | Medium | 同一上下文上并发会话的 KV 总量，容量检查却按单会话算 |
| [RUN-10](./logic-defect-scan-2026-11-27.md#run-10) | Low | 内存里的会话 KV 快照；磁盘只按个数淘汰 |
| [EVT-01](./logic-defect-scan-2026-11-27.md#evt-01) | Low | 事件中心每线程通道，永不回收 |
| [PLG-09](./logic-defect-scan-2026-11-27.md#plg-09) | Low | 插件收到的 HTTP 响应体，1MB 上限在整体读入之后才检查 |
| [RUN-16](./logic-defect-scan-2026-11-27.md#run-16) | Low | chat template 的渲染步数 |
| [UI-03](./logic-defect-scan-2026-11-27.md#ui-03) | Low | 助手输入框里的附件: 类型与体积都不限，整张图片以 base64 塞进一条 WebSocket 消息，超过服务端默认的帧上限时连接被关闭 |

**统一修法。** 三类: 读取过程按累计量提前中止（SEC-03、PLG-09，以及 SEC-04 的 zip 解包）；给会变成递归或循环次数的数值设上限（RUN-11、RUN-16）；给常驻集合设字节或条数上限并淘汰（RUN-10、EVT-01）。RUN-09 是准入问题，按同一上下文上所有活跃会话之和判断。

### 2.6 先检查后执行，中间不复核（4 条）

**共同机制。** 检查和动作之间有等待，等待期间状态变了，动作照做。

| 条目 | 严重度 | 检查与动作 |
|---|---|---|
| [RUN-14](./logic-defect-scan-2026-11-27.md#run-14) | Low | 空闲卸载: 确认空闲之后到卸载完成之前到达的请求会失败 |
| [RUN-15](./logic-defect-scan-2026-11-27.md#run-15) | Low | 自动重载: 读到"需要重载"后直接加载，并发时各加载一遍 |
| [DB-02](./logic-defect-scan-2026-11-27.md#db-02) | Low | 取消任务: 先判断可取消，再无条件写入 |
| [SVC-04](./logic-defect-scan-2026-11-27.md#svc-04) | Medium | 安装向导的 provision: 提交前不看有没有同类任务在跑; 缓存的 CAB 只看文件在不在，损坏后不会重新下载 |

**统一修法。** 让检查和动作在同一把锁内完成（DB-02 用仓储里已有的条件更新）；给模型生命周期加一个"正在卸载 / 正在加载"的状态，让后来的请求等待或复用结果。

### 2.7 工作区切换只换了根（2 条）

**共同机制。** 策略规则集和设置提供方都是按工作区初始化的，但只在进程启动时初始化一次；界面切换工作区只更新了 `workspace_root`。

| 条目 | 严重度 | 没有跟着切换的状态 |
|---|---|---|
| [POL-01](./logic-defect-scan-2026-11-27.md#pol-01) | High | 规则集: 工作区规则跨工作区生效，重启后不加载 |
| [SVC-02](./logic-defect-scan-2026-11-27.md#svc-02) | Medium | 设置覆盖层: 继续读写上一个工作区，或完全失效 |

**统一修法。** `refresh_workspace_tools` 已经为沙盒驱动做了同类重建，把规则集与设置提供方并进去；或者约定切换工作区必须由宿主带新参数重启服务进程。

### 2.8 单列（3 条）

[SVC-01](./logic-defect-scan-2026-11-27.md#svc-01)（Low）汇总了三处互不相关的小缺口——"最近工作区"恒空、归档线程无法列出、工作区监听线程滞留——各自单点修改即可。[SVC-03](./logic-defect-scan-2026-11-27.md#svc-03)（Low）是 `/v1/agents/responses` 的三处小缺口——恢复时把整条链的回复拼成一个响应、恢复事件恒为 `completed`、流式用量恒为零——改在 `single_shot.rs` 与 `response/stream.rs` 一处。[DB-03](./logic-defect-scan-2026-11-27.md#db-03)（Low）汇总了媒体任务的三处——取消只是标记、视频的宽高不校验偶数、结果字段有两份——其中的"取消不中止"与 RUN-18 里压缩路径不可取消是同一类，可以一起看。

## 3. 修复路线图

批次按"先堵入口、再补落实、最后清尾"排。每一批都可以独立合入；有依赖的在表里写明。明细第 7 节指向这里。

### 3.1 批次总表

| 批次 | 目标 | 条目 | 依赖 |
|---|---|---|---|
| 0 | 单点止血，改动都很小且互相独立（**已修复**，2026-11-28 经 PR #294 合入） | [SEC-03](./logic-defect-scan-2026-11-27.md#sec-03)、[SEC-05](./logic-defect-scan-2026-11-27.md#sec-05)、[RUN-11](./logic-defect-scan-2026-11-27.md#run-11)、[RUN-12](./logic-defect-scan-2026-11-27.md#run-12)、[RUN-08](./logic-defect-scan-2026-11-27.md#run-08)、[DB-01](./logic-defect-scan-2026-11-27.md#db-01)、[DB-02](./logic-defect-scan-2026-11-27.md#db-02)、[SBX-04](./logic-defect-scan-2026-11-27.md#sbx-04)、[PLG-01](./logic-defect-scan-2026-11-27.md#plg-01)、[PLG-02](./logic-defect-scan-2026-11-27.md#plg-02)、[PLG-08](./logic-defect-scan-2026-11-27.md#plg-08)、[PLG-09](./logic-defect-scan-2026-11-27.md#plg-09)、[HOST-01](./logic-defect-scan-2026-11-27.md#host-01)、[MB-01](./logic-defect-scan-2026-11-27.md#mb-01)、[CFG-01](./logic-defect-scan-2026-11-27.md#cfg-01)、[EVT-01](./logic-defect-scan-2026-11-27.md#evt-01) | 无。已合入；合入时 `lint:rust` 是红的，收尾提交是 `b7a72c3f`，见 3.3 |
| 1 | 网关的信任边界与沙盒闸门（**已修复**，2026-12-05，经 PR #295 合入 `main`，合并提交 `21eefc76`） | [SEC-02](./logic-defect-scan-2026-11-27.md#sec-02)、[SEC-01](./logic-defect-scan-2026-11-27.md#sec-01)、[SEC-06](./logic-defect-scan-2026-11-27.md#sec-06)、[HOST-02](./logic-defect-scan-2026-11-27.md#host-02)、[SBX-01](./logic-defect-scan-2026-11-27.md#sbx-01)、[POL-02](./logic-defect-scan-2026-11-27.md#pol-02)、[SEC-07](./logic-defect-scan-2026-11-27.md#sec-07)、[SEC-08](./logic-defect-scan-2026-11-27.md#sec-08) | 无。批次 2 与批次 6 以它为前提; SEC-07 的 WebSocket 令牌走子协议（已实现）; 合入时没有定的两处（明细第 5 节第 22、30 项）已在批次 2 处理 |
| 2 | 沙盒在各平台落实（**已修复**，2026-12-05，经 PR #296 合入 `main`，合并提交 `013da535`; SBX-03 的 bwrap 占位与 Windows 提权路径在 FullAccess 下的网络按用户的决定没有做） | [SBX-02](./logic-defect-scan-2026-11-27.md#sbx-02)、[SBX-03](./logic-defect-scan-2026-11-27.md#sbx-03)、[SBX-05](./logic-defect-scan-2026-11-27.md#sbx-05)、[SBX-06](./logic-defect-scan-2026-11-27.md#sbx-06)、[SBX-07](./logic-defect-scan-2026-11-27.md#sbx-07)、[SBX-08](./logic-defect-scan-2026-11-27.md#sbx-08)、[POL-03](./logic-defect-scan-2026-11-27.md#pol-03) | 批次 1 的 SBX-01: "被挡住"先得真的挡住 |
| 3 | 模型生命周期状态机（**已修复**，2026-12-06，分支 `fix/logic-defects-batch-3`，已合入 `8d9fcd81`） | [RUN-05](./logic-defect-scan-2026-11-27.md#run-05)、[RUN-06](./logic-defect-scan-2026-11-27.md#run-06)、[RUN-14](./logic-defect-scan-2026-11-27.md#run-14)、[RUN-15](./logic-defect-scan-2026-11-27.md#run-15)、[FE-01](./logic-defect-scan-2026-11-27.md#fe-01)、[RUN-04](./logic-defect-scan-2026-11-27.md#run-04)、[RUN-02](./logic-defect-scan-2026-11-27.md#run-02)、[RUN-16](./logic-defect-scan-2026-11-27.md#run-16)、[RUN-17](./logic-defect-scan-2026-11-27.md#run-17)、[RUN-18](./logic-defect-scan-2026-11-27.md#run-18)、[RUN-20](./logic-defect-scan-2026-11-27.md#run-20) | 无硬依赖；与批次 4 改同一个 `engine.rs`，先做; RUN-17、RUN-18、RUN-20 改的是云模型路径（`llm/cloud.rs`、`chat/cloud.rs`、`agent/compact.rs`），RUN-17 的收尾规则要和 RUN-05 一起定 |
| 4 | 会话 KV 复用（**已修复**，2026-12-07，经 PR #299 合入 `main`，合并提交 `8106208d`; RUN-03 没有在真实的多模态模型上验证） | [RUN-03](./logic-defect-scan-2026-11-27.md#run-03)、[RUN-07](./logic-defect-scan-2026-11-27.md#run-07)、[RUN-09](./logic-defect-scan-2026-11-27.md#run-09)、[RUN-10](./logic-defect-scan-2026-11-27.md#run-10) | 批次 3（同文件） |
| 5 | 工作区切换、审批规则与审批恢复（**已修复**，2026-12-13，经 PR #300 合入 `main`，合并提交 `8eee27a1`; RUN-01 的前提没有在真实模型上出现，MB-02 没有在真机上验证） | [POL-01](./logic-defect-scan-2026-11-27.md#pol-01)、[SVC-02](./logic-defect-scan-2026-11-27.md#svc-02)、[CFG-02](./logic-defect-scan-2026-11-27.md#cfg-02)、[RUN-01](./logic-defect-scan-2026-11-27.md#run-01)、[MB-02](./logic-defect-scan-2026-11-27.md#mb-02) | 无。RUN-01 与 MB-02 的服务端部分改同一张审批表 |
| 6 | 插件隔离模型（**已修复**，2026-12-13，分支 `fix/logic-defects-batch-6`; macOS / Linux 没有验证） | [PLG-03](./logic-defect-scan-2026-11-27.md#plg-03)、[PLG-04](./logic-defect-scan-2026-11-27.md#plg-04)、[PLG-05](./logic-defect-scan-2026-11-27.md#plg-05)、[PLG-06](./logic-defect-scan-2026-11-27.md#plg-06)、[PLG-07](./logic-defect-scan-2026-11-27.md#plg-07)、[HOST-03](./logic-defect-scan-2026-11-27.md#host-03)、[HOST-04](./logic-defect-scan-2026-11-27.md#host-04) | 批次 1；设计改动较大，建议单独评审 |
| 7 | 其余收尾 | [SEC-04](./logic-defect-scan-2026-11-27.md#sec-04)、[AGT-01](./logic-defect-scan-2026-11-27.md#agt-01)、[UI-01](./logic-defect-scan-2026-11-27.md#ui-01)、[UI-02](./logic-defect-scan-2026-11-27.md#ui-02)、[RUN-13](./logic-defect-scan-2026-11-27.md#run-13)、[SVC-01](./logic-defect-scan-2026-11-27.md#svc-01)、[RUN-19](./logic-defect-scan-2026-11-27.md#run-19)、[SVC-03](./logic-defect-scan-2026-11-27.md#svc-03)、[SVC-04](./logic-defect-scan-2026-11-27.md#svc-04)、[SVC-05](./logic-defect-scan-2026-11-27.md#svc-05)、[DB-03](./logic-defect-scan-2026-11-27.md#db-03)、[UI-03](./logic-defect-scan-2026-11-27.md#ui-03)、[UI-04](./logic-defect-scan-2026-11-27.md#ui-04) | 无 |

POL-04 已撤销，不需要处理。前八件事的对应关系: 第 1 件是批次 1，第 2 件在批次 0，第 3 件跨批次 1 与 2，第 4 件是批次 4，第 5 件是批次 3，第 6 件是批次 5，第 7 件跨批次 0 与 2，第 8 件在批次 0。第五阶段加的两件（第 9 件 SEC-07、第 10 件 SEC-08）都在批次 1。批次 0 已于 2026-11-28 合入 `main`; 批次 1 已于 2026-12-05 修完并经 PR #295 合入; 批次 2 已于 2026-12-05 修完并经 PR #296 合入; 批次 3 已于 2026-12-06 修完并经 PR #297 合入，同日的后续修复处理了明细第 5 节的第 43–46 项（经 PR #298 合入）; 批次 4 已于 2026-12-07 修完并经 PR #299 合入; 批次 5 已于 2026-12-13 修完并经 PR #300 合入; 批次 6 已于 2026-12-13 修完; 下一批是批次 7。

### 3.2 通用验证

每一批合入前都跑一遍与改动相关的部分。命令都是仓库根目录的脚本:

- **Rust:** `bun run lint:rust`（格式检查加 clippy，全 workspace、all-targets、警告即错误）、`bun run check:rust`、`bun run test:rust:cargo`（`cargo test --workspace`）。只动了少数 crate 时可以先跑 `cargo test -p <crate>` 缩小范围。每修完一条就对涉及的 crate 跑一次 `cargo clippy -p <crate> --all-targets -- -D warnings`，不要把 `lint:rust` 留到收尾: 批次 0 的测试代码里有 9 处 clippy 报错，直到收尾才暴露，合入时这一项是红的。
- **网关:** `bun run test:server`（会先构建 slab-server）。
- **前端:** `bun run test:frontend`、`bun run check:frontend`。
- **移动端:** `bun run check:mobile`、`bun run test:mobile`。
- **端到端:** `bun run test:e2e:core`（脚本自己构建 sidecar）。
- **改到 utoipa 注解里的请求或响应定义时**（例如给批次 1 的路由补 401，或改批次 7 里 SEC-04 的导入上限）跑 `bun run gen:api`，刷新 `packages/api/src/v1.d.ts`。
- 动手之前先在基线上跑一遍相关测试，记下本来就失败的用例，免得把存量的红当成自己引入的。

### 3.3 各批次的改动位置与手动验证

**批次 0 · 单点止血**

| 条目 | 改动集中在 | 怎么验证 |
|---|---|---|
| SEC-03、SEC-05 | [`api/middleware/trace.rs`](../../../bin/slab-server/src/api/middleware/trace.rs) | `curl -X POST http://127.0.0.1:3000/health --data-binary @<大文件>` 应在读完之前被拒；更新设置后日志里没有请求体 |
| RUN-11 | [`chat/gbnf.rs`](../../../crates/slab-app-core/src/domain/services/chat/gbnf.rs)、[`schemas/chat.rs`](../../../crates/slab-app-core/src/schemas/chat.rs) | 对本地模型发 `response_format` 为 `{"type":"array","items":true,"maxItems":1000000}` 的请求应得到 400，进程仍在 |
| RUN-12 | [`chat/local/reasoning.rs`](../../../crates/slab-app-core/src/domain/services/chat/local/reasoning.rs) | 流式请求带 `stop: ["回答："]`，连接不再断开 |
| RUN-08 | [`llama/engine.rs`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs)、[`kv_cache_store.rs`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/kv_cache_store.rs) | 单元测试覆盖"恢复失败后退回新建会话" |
| DB-01、DB-02 | [`main.rs`](../../../bin/slab-server/src/main.rs)、[`task/mod.rs`](../../../crates/slab-app-core/src/domain/services/task/mod.rs) | 下载进行中结束进程再启动，任务显示中断且同一模型能再次下载；对已完成的任务发取消，结果不被清空 |
| SBX-04 | [`landlock.rs`](../../../crates/slab-linux-sandbox/src/landlock.rs) | 需要 Linux 且无 bwrap: 只读基线下 `touch x` 被内核拒绝 |
| PLG-01、PLG-02、PLG-08、PLG-09 | [`plugin.rs`](../../../crates/slab-app-core/src/domain/services/plugin.rs)、[`plugin/package.rs`](../../../crates/slab-app-core/src/domain/services/plugin/package.rs)、[`deno/mod.rs`](../../../bin/slab-js-runtime/src/infra/deno/mod.rs)、[`host_api.rs`](../../../crates/slab-app-core/src/infra/plugin_runtime/host_api.rs) | 安装带 `postinstall` 脚本的插件，脚本不执行；插件 `fetch` 收到 302 时不跟随；`packageUrl` 为 `file://` 时被拒 |
| HOST-01 | [`plugins/ws_client.rs`](../../../bin/slab-app/src-tauri/src/plugins/ws_client.rs) | 结束 slab-server 进程再启动，插件调用自动恢复 |
| MB-01 | [`harness_client.dart`](../../../flutter/slab-mobile/lib/data/harness/harness_client.dart) | 单元测试: 拨号超时后仍会再次重连；旧套接字关闭不影响新套接字 |
| CFG-01 | [`pmid_service.rs`](../../../crates/slab-config/src/pmid_service.rs) | 向 `providers.registry` 粘贴一条 id 全新、密钥为占位符的条目，保存后该条目得不到别的厂商的密钥 |
| EVT-01 | [`event_hub.rs`](../../../crates/slab-app-core/src/infra/agent/event_hub.rs) | 长会话反复派发子代理后，通道数不再单调增长 |

**批次 0 的验证结果（2026-11-28）**

16 条的改动都在分支 `fix/logic-defects-batch-0` 上，2026-11-28 经 PR #294 合入 `main`（合并提交 `3d5691a3`）。合入前在分支上跑过的:

| 命令 | 结果 |
|---|---|
| `cargo test -p <crate>`（逐条修完后） | slab-server 123 过、slab-app-core 674 过、slab-config 82 过、slab-runtime 80 过、slab-js-runtime 68 过、slab-app 35 过，都没有失败 |
| `bun run test:rust:cargo` | 2768 过、0 败、14 忽略（120 个测试二进制） |
| `bun run check:rust` | 通过 |
| `bun run lint:rust` | **失败**: 批次 0 新增的测试代码触发 clippy 9 处（`missing_panics_doc` 1、`large_stack_arrays` 1、`err_expect` 7）。合入之后才修，见本节末尾 |
| `bun run test:sandbox` | 32 过 |
| `bun run test:server` | 14 过、1 败。失败的是 `smoke/server-api.smoke.test.ts` 的 "serves health, OpenAPI docs, and a complete smoke coverage map"，基线上就失败（覆盖表比 OpenAPI 的路由少一条） |
| `bun run test:e2e:core` | 13 过、1 败。失败的是 `agent.test.ts` 的 "completes a shell turn that backgrounds a long-lived child"，基线上就失败（153 秒，上限 150 秒） |
| `bun run check:mobile` | 分析器输出与基线逐行相同（36 条存量提示） |
| `bun run test:mobile` | 150 过（基线 148 过，多出来的 2 个是 MB-01 的回归测试） |

在真实构建的 `slab-server` 上做过的手动对照（就是上面"批次 0"那张表里的手动步骤，由脚本发起）: DB-01——被结束的进程留下的 `running` 任务在下次启动后变成 `interrupted`; SEC-03——向 `POST /health` 发 256 MiB 的请求体，立即得到 405、实际上传 0 字节，向不存在的路径发无限长的请求体，8 MiB 时得到 404; SEC-05——设置更新里的令牌和对话里的问题都不在日志里，请求行照常记录; RUN-11——`maxItems: 1000000` 得到 400，30 个可选属性的对象不再报错，进程始终存活。

没有验证到的: SBX-04 的运行时行为（这台机器是 Windows，只做了类型检查）; HOST-01 的手动步骤（没有在真实桌面应用里结束再启动 slab-server）; RUN-08 与 RUN-12 在真实模型上的触发（只有单元测试）; MB-01 没有在真机上跑; PLG-01 / 02 / 08 / 09 只有单元测试。

`lint:rust` 的收尾（2026-12-04）: 分支 `fix/logic-defects-batch-0-followups` 的提交 `b7a72c3f` 改掉那 9 处（都是测试代码，不改行为），之后 `bun run lint:rust` 通过，slab-js-runtime、slab-app、slab-app-core 的 `cargo test` 重跑无失败。

**批次 1 · 网关的信任边界与沙盒闸门**

| 条目 | 改动集中在 | 怎么验证 |
|---|---|---|
| SEC-02、SEC-01 | [`api/mod.rs`](../../../bin/slab-server/src/api/mod.rs)、[`api/middleware/auth.rs`](../../../bin/slab-server/src/api/middleware/auth.rs)、[`api/middleware/cors.rs`](../../../bin/slab-server/src/api/middleware/cors.rs)，五个 WebSocket 入口（harness、agents responses、终端、插件 rpc 与 events、LSP） | 浏览器控制台执行 `new WebSocket("ws://127.0.0.1:3000/v1/workspace/terminal")` 被拒；配置令牌后不带 `Authorization` 访问 `/v1/models`、`/v1/plugins` 得到 401（推理接口是否保持开放由实现决定，但要显式）；桌面端与移动端照常可用（浏览器不能给 WebSocket 设请求头，现有实现把会话 id 放在查询参数里） |
| SEC-06 | [`chat/local.rs`](../../../crates/slab-app-core/src/domain/services/chat/local.rs) 与 harness 层 | 经 `/v1/chat/completions` 提交本地路径的 `image_url` 被拒；桌面端选图发图仍可用 |
| SBX-01 | [`slab-shell-command/src/lib.rs`](../../../crates/slab-shell-command/src/lib.rs)、[`spawn.rs`](../../../crates/slab-sandboxing/src/spawn.rs)；若要全局会话仍能跑命令，还要改 [`bootstrap.rs`](../../../crates/slab-app-core/src/infra/agent/bootstrap.rs) 按线程工作区构建驱动 | 不打开工作区时让 Agent 执行一条 shell 命令，应得到明确的拒绝而不是执行 |
| POL-02 | [`safety.rs`](../../../crates/slab-exec-policy/src/safety.rs)，必要时接入 `slab-shell-command` 的解析 | "替我审批"下 `bash -c "curl http://x"`、`cat .env` 弹出审批 |
| HOST-02 | [`plugins/protocol.rs`](../../../bin/slab-app/src-tauri/src/plugins/protocol.rs) | 前两条修好后它只是纵深防御，可以最后处理 |
| SEC-07 | [`auth.rs`](../../../bin/slab-server/src/api/middleware/auth.rs)、[`packages/api/src/index.ts`](../../../packages/api/src/index.ts)、[`harness-client.ts`](../../../packages/slab-core/src/harness/harness-client.ts)、[`harness_client.dart`](../../../flutter/slab-mobile/lib/data/harness/harness_client.dart) | 配置令牌之后桌面端的助手、设置、工作区照常可用; 真机上的移动助手能连上 harness; 绑定到 `0.0.0.0` 而没配令牌时在启动期就被拦下，而不是运行中 401 |
| SEC-08 | [`lsp.rs`](../../../crates/slab-app-core/src/domain/services/workspace/lsp.rs) | 准备一个带 `node_modules/.bin/rust-analyzer` 的目录，打开它再打开一个 `.rs` 文件，这个文件不被执行，或者先弹出信任提示; 受信任的工作区里语言服务器照常启动 |

**批次 1 的验证结果（2026-12-05）**

8 条的改动都在分支 `fix/logic-defects-batch-1` 上（从 `a63cc482` 切出），2026-12-05 经 PR #295 合入 `main`（合并提交 `21eefc76`）; 下面表里的数字是合入前在分支上跑的。另有三个提交不单独对应某一条: `1a589084`（第 0 项，插件的 URL 安装对话框要求填 SHA256）、`22f3ffa4`（e2e 基座把自己的来源写进设置文档）、`ea2c907b`（重新生成插件 SDK 的浏览器包——它是纳入版本库的构建产物，打包了 `@slab/api`，不重新生成的话每次跑 `check:frontend` 都会留下一个改动的文件）。Rust 与 e2e 的验证在 `703663f4` 上跑，其后只多了 `ea2c907b` 这一个提交; 前端的验证在它之后跑。

| 命令 | 结果 |
|---|---|
| `cargo test -p <crate>`（逐条修完后） | slab-server 143 过、slab-app-core 678 过、slab-agent-tools 181 过、slab-git 12 过、slab-shell-command 14 过、slab-sandboxing 32 过、slab-exec-policy 70 过、slab-app 42 过，都没有失败 |
| `bun run lint:rust` | 通过 |
| `bun run check:rust` | 通过 |
| `bun run test:rust:cargo` | **失败一次**: `slab-windows-sandbox` 的 `spawn_tag_is_independent_of_env_map_iteration_order`，与批次 1 无关，是随机的（明细第 5 节第 30 项）。随后用仓库的包装脚本跑 `cargo test --workspace --no-fail-fast`: 2807 过、0 败、14 忽略（120 个测试二进制） |
| `bun run test:sandbox` | 32 过 |
| `bun run test:server` | 21 过、1 败、1 跳过、16 todo。失败的仍是基线上的那一条（覆盖表比 OpenAPI 的路由少 `GET /v1/system/diagnostics/memories`）; 多出来的 7 个是令牌闸门、WebSocket 子协议与来源闸门的冒烟测试 |
| `bun run test:e2e:core` | 两次全过: `22f3ffa4` 上 14 过（596 秒）、`703663f4` 上 14 过（625 秒），基线上偶发失败的那一条（后台子进程的 shell 轮次）两次都过。再往前一次是在 `edd3b20a` 上跑的，agent 相关的用例全部超时，原因是 e2e 基座的问题，见 SEC-02 的"修复"一行 |
| `bun run test:frontend` | 1312 过（166 个文件） |
| `bun run check:frontend` | **失败**，与基线相同: `packages/slab-core/src/harness/__tests__/conversation-controller.test.ts(263,7)` 的 TS2554，在 `slab-core` 的构建这一步就停了。oxlint 本身 0 警告 0 错误 |
| `bun x tsc --noEmit -p packages/<包>`（逐包） | api、slab-ui、slab-desktop、slab-web 都是 0 个错误; slab-core 只有基线上那一个; slab-i18n 报 7 个，都在本分支没有动过的测试文件里（`locale-parity`、`unused-keys`），也不属于任何仓库检查 |
| `bun run check:mobile` | 36 条存量提示，与基线逐条相同 |
| `bun run test:mobile` | 151 过（基线 150 过，多出来的 1 个是 SEC-07 的子协议测试） |

`pubspec.lock` 这次没有被改写。

上面表里"怎么验证"一列的手动步骤，这一轮**都没有做**（需要真机、打包版或浏览器）:
- 浏览器控制台里 `new WebSocket("ws://127.0.0.1:3000/v1/workspace/terminal")` 被拒: 只有单元测试与冒烟测试（`gateway-origin.ts`）覆盖，没有在浏览器里试。
- 配置令牌之后桌面端的助手、设置、工作区照常可用; 真机上的移动助手能连上 harness; 绑定到 `0.0.0.0` 而没配令牌时在启动期被拦下: 都只有单元测试，Flutter 也只有单元测试。
- 不打开工作区时让 Agent 执行一条 shell 命令得到明确的拒绝: 只有单元测试。e2e 的服务端日志里没有出现拒绝，说明开着工作区时没有被误伤。
- "替我审批"下 `bash -c "curl http://x"`、`cat .env` 弹出审批: 只有策略引擎的单元测试，没有在界面上试。
- 经 `/v1/chat/completions` 提交本地路径的 `image_url` 被拒、桌面端选图发图仍可用: 只有单元测试。
- 带 `node_modules/.bin/rust-analyzer` 的目录被打开后那个文件不执行: 只有单元测试; 受信任的工作区里语言服务器照常启动，没有在界面上试。
- HOST-02: 只有 `slab-app` 的单元测试。

**批次 2 · 沙盒在各平台落实**（需要 macOS、Linux、Windows 三种主机验证）

- 改动集中在 [`guard.rs`](../../../crates/slab-sandboxing/src/guard.rs)、[`platform/windows.rs`](../../../crates/slab-sandboxing/src/platform/windows.rs)、[`platform/macos.rs`](../../../crates/slab-sandboxing/src/platform/macos.rs)、[`slab-windows-sandbox/src/acl.rs`](../../../crates/slab-windows-sandbox/src/acl.rs) 与 [`daemon.rs`](../../../crates/slab-windows-sandbox/src/daemon.rs)、[`bwrap.rs`](../../../crates/slab-linux-sandbox/src/bwrap.rs)、[`landlock.rs`](../../../crates/slab-linux-sandbox/src/landlock.rs)、[`executor.rs`](../../../crates/slab-linux-sandbox/src/executor.rs)、[`workspace/mod.rs`](../../../crates/slab-app-core/src/domain/services/workspace/mod.rs)、[`rule.rs`](../../../crates/slab-exec-policy/src/rule.rs)。
- 验证: Windows 默认配置下只读基线拒绝 `rm -rf src`；工作区根下没有 `.git` 时执行 `git init` 后仍写不进 `.git`；在工作区页点提交不会运行仓库里的 hook；bwrap 装了但用户命名空间不可用的主机上会退到 Landlock；FullAccess 下 `git clone` 能联网，而 `git commit -m "fix https://…"` 不再被误拒。
- 仓库脚本 `bun run test:sandbox` 跑 `slab-sandboxing` 的测试；明细第 5 节里几条仍待确认的平台行为（macOS 的 `/dev/null`、bwrap 的硬链接、Windows 的 ACL 传播耗时）可以在这一批里顺手验证，步骤已经写在那里。

**批次 2 的验证结果（2026-12-05）**

7 条与第 0 项三件尾巴的改动都在分支 `fix/logic-defects-batch-2` 上（从 `21eefc76` 切出），共 14 个提交，经 PR #296 合入 `main`（合并提交 `013da535`）。这台机器只有 Windows，没有 Linux 与 macOS 主机; 用户要求完全不跑提权测试。所以下面的数字只说明 Windows 上不提权的路径。

| 命令 | 结果 |
|---|---|
| `cargo test -p <crate>`（逐条修完后） | 都没有失败。最终树上 workspace 全量运行里按 crate 拆出来: slab-sandboxing 53 过（41 单元、12 集成）、slab-exec-policy 68 过、slab-windows-sandbox 64 过、8 条提权测试忽略、slab-git 14 过、slab-app-core 680 过、1 忽略、slab-server 144 过、1 忽略、slab-types 36 过、slab-utils 174 过; slab-linux-sandbox 在 Windows 上没有可运行的测试 |
| `bun run lint:rust` | 通过 |
| `bun run check:rust` | 通过 |
| `cargo test --workspace --no-fail-fast`（经仓库的包装脚本） | 2848 过、0 败、14 忽略（120 个测试二进制） |
| `bun run test:sandbox` | 53 过 |
| `bun run test:server` | 21 过、1 败、1 跳过、16 todo。失败的仍是基线上的那一条（覆盖表比 OpenAPI 的路由少 `GET /v1/system/diagnostics/memories`） |
| `bun run test:e2e:core` | **13 过、1 败**（735 秒）。败的是 `agent.test.ts` 的 "completes a shell turn that backgrounds a long-lived child": 耗时 222 秒，超过 150 秒的上限; 行为本身的断言（输出里有 marker、退出码 0、轮次没有挂住）都过了。同一条在批次 0 的基线上败过（153 秒），批次 1 两次都过。随后单独重跑这一条: 通过，78 秒 |
| 沙盒 e2e（`SLAB_SANDBOX_E2E=1` 下的 `sandbox.test.ts`，真模型） | 3 过（274.83 秒）。第三个用例按新行为改写; 改写前的基线运行里它没有收敛（明细第 5 节第 39 项） |
| Linux（目标 `x86_64-unknown-linux-gnu`） | **只做了类型检查**（`slab-linux-sandbox` 的库与单元测试），没有运行 |
| macOS（目标 `x86_64-apple-darwin`） | **只做了类型检查**（`slab-sandboxing` 的库与单元测试），没有运行。这个编译目标是这一轮为类型检查加的（`rustup target add x86_64-apple-darwin`） |
| Windows 提权路径（`tests/os_isolation.rs`，要管理员终端） | **按用户的要求没有跑** |
| 打包版桌面应用（`bun run build:desktop:debug` 之后运行 exe，各 80 秒） | 修复前的构建（`21eefc76`）: 142 次来源拒绝，全部是 `http://tauri.localhost`，界面起不来。修复后的构建（`7ce6c889`，构建 6 分 26 秒）: **0 次**; 日志增量里 22 个请求都是 200、两个 WebSocket 升级成功（101），界面的读写正常到达服务端 |

`test:frontend`、`check:frontend`、`check:mobile`、`test:mobile` 这一轮没有跑（这一批没有改前端源码、生成物与 Flutter 代码; e2e 用例的改动由沙盒 e2e 覆盖）。

没有验证到的:
- Linux 上的一切运行时行为: SBX-03（bwrap 的只读挂载、Landlock）、SBX-05（FullAccess 下网络放行）、SBX-06（bwrap 探测在真实受阻环境里的表现与耗时）。
- macOS 上的一切运行时行为: seatbelt 下的 SBX-03 与 SBX-05; 关掉 `sandbox-exec` 时真正执行命令的那一段（选哪一档门禁的逻辑有单元测试，在 Windows 上跑过）。
- Windows 提权路径: SBX-03 的拒绝 ACE、SBX-07 的授予与收回、SBX-08 的环境合并、第 0 项的 spawn 标签，都只有不提权的单元测试或读代码。
- 上面"验证"一条里的三件事只有测试、没有在界面上做: 工作区页点提交不运行仓库里的 hook; FullAccess 下 `git clone` 能联网; `git commit -m "fix https://…"` 不再被误拒。"bwrap 装了但用户命名空间不可用的主机上会退到 Landlock"连测试也没有运行过。

**批次 3 · 模型生命周期状态机**

- 改动集中在 [`model_auto_unload.rs`](../../../crates/slab-app-core/src/model_auto_unload.rs)、[`model/runtime.rs`](../../../crates/slab-app-core/src/domain/services/model/runtime.rs)、[`model/load_progress.rs`](../../../crates/slab-app-core/src/domain/services/model/load_progress.rs)、[`application/services/ggml_llama_service.rs`](../../../bin/slab-runtime/src/application/services/ggml_llama_service.rs)、[`orchestrator.rs`](../../../bin/slab-runtime/src/domain/runtime/orchestrator.rs)、[`admission.rs`](../../../crates/slab-runtime-core/src/internal/scheduler/backend/admission.rs)、[`harness/body.rs`](../../../bin/slab-server/src/api/v1/agent/harness/body.rs)、[`harness-client.ts`](../../../packages/slab-core/src/harness/harness-client.ts)、[`chat/template.rs`](../../../crates/slab-app-core/src/domain/services/chat/template.rs) 与根 [`Cargo.toml`](../../../Cargo.toml)。云模型路径的三条（RUN-17、RUN-18、RUN-20）另改 [`llm/cloud.rs`](../../../crates/slab-app-core/src/domain/services/llm/cloud.rs)、[`chat/cloud.rs`](../../../crates/slab-app-core/src/domain/services/chat/cloud.rs) 与 [`agent/compact.rs`](../../../crates/slab-app-core/src/domain/services/agent/compact.rs)。
- 验证: 生成进行中切换模型，当前流以错误结束或等它结束，而不是被当成完整回复；让一次加载失败（选显存放不下的模型），之后用原模型对话能恢复；选一个未下载的模型直接发送，界面显示加载进度而不是 30 秒后报超时；空闲卸载到点的同时发消息不报 `ModelNotLoaded`；大模型量化期间同时聊天不超时。云模型路径: 经一个会在中途断开连接的代理发消息，回答以错误结束而不是被当成完整回复; 让云模型的请求挂住，按停止之后这一轮在一分钟内结束; 改掉 `openai_compatible` 厂商的 `api_base` 之后，请求立即按新地址重新探测。

**批次 3 的验证结果（2026-12-06）**

11 条的改动都在分支 `fix/logic-defects-batch-3` 上（从 `013da535` 切出），12 个提交，已合并进 `main`（PR #297，合并提交 `8d9fcd81`; 合并后的树与分支末尾 `e82e7f47` 相同，表里的数字仍然有效）。提交依次是: `cb01f34b`（RUN-06）、`bb68ccd5`（RUN-15）、`ff9e47de`（RUN-14）、`450c2bda`（RUN-05）、`c971fbfa`（FE-01）、`36c852ff`（RUN-17）、`e9048dc2`（RUN-17 里我自己引入的"报错之后继续读流"）、`40cbe26a`（RUN-18）、`8fcdfdb4`（RUN-20）、`a6cf613d`（RUN-02）、`1a41b1ce`（RUN-04）、`44e2819d`（RUN-16）。下面表里的数字是在 `44e2819d` 上跑的。实际改到的文件与上面"改动集中在"一行不完全一样: 云模型的三条改的是 `llm/cloud.rs` 与 `infra/agent/adapter.rs`，压缩的取消放在 `slab-agent` 的 `turn.rs`、`thread.rs` 里（没有改 `chat/cloud.rs` 与 `agent/compact.rs`）; FE-01 另外改了 harness 的 `session.rs`、`host.rs`、`transform.rs` 与桌面、移动两端; RUN-04 改的是 `worker.rs` 与 `domain/services/ggml_llama_service.rs`。这一批没有改 REST 的形状，也没有改 harness 的消息类型，所以没有跑 `gen:api` 与 `gen:harness`。

| 命令 | 结果 |
|---|---|
| `cargo test -p <crate>`（逐条修完后） | 都没有失败。最终树上 workspace 全量运行里按 crate 拆出来: slab-app-core 714 过、1 忽略，slab-server 152 过、1 忽略，slab-runtime 88 过（两个测试二进制）、1 忽略，slab-runtime-core 36 过，slab-agent 290 过，slab-agent-tools 181 过 |
| `bun run lint:rust` | 通过 |
| `bun run check:rust` | 通过 |
| `cargo test --workspace --no-fail-fast`（经仓库的包装脚本） | 2903 过、0 败、14 忽略（120 个测试二进制） |
| `bun run test:server` | 21 过、1 败、1 跳过、16 todo。失败的仍是基线上的那一条（覆盖表比 OpenAPI 的路由少 `GET /v1/system/diagnostics/memories`） |
| `bun run test:e2e:core` | **13 过、1 败**（648 秒）。败的是 `agent.test.ts` 的 "completes a shell turn that backgrounds a long-lived child": 耗时 163 秒，超过 150 秒的上限; 行为本身的断言（输出里有 marker、退出码 0、轮次没有挂住）都过了。同一条在基线 `013da535` 上也败过（退出码 124 而不是 0），是已知偶发的一条。随后单独重跑: 通过，113 秒 |
| `bun run test:frontend` | 1318 过（166 个文件） |
| `bun run check:frontend` | **失败**，与基线相同: `packages/slab-core/src/harness/__tests__/conversation-controller.test.ts(263,7)` 的 TS2554，在 `slab-core` 的构建这一步就停了。它照例把 `packages/slab-plugin-sdk/browser/slab-plugin-sdk.js` 的行尾改写（内容没有变化），已还原 |
| `bun x tsc --noEmit -p packages/<包>`（逐包） | api、slab-components、slab-desktop、slab-plugin-cli、slab-plugin-sdk、slab-plugin-ui、slab-ui、slab-web 都是 0 个错误; slab-core 只有基线上那一个; slab-i18n 仍是那 7 个; vitest-rust-reporter 2 个（找不到 `bun`、`node` 的类型定义），同样是基线上的 |
| `bun run check:mobile` | 36 条存量提示，与基线逐条相同 |
| `bun run test:mobile` | 157 过（基线 151 过，多出来的 6 个是 FE-01 的回归测试） |

`pubspec.lock` 这次没有被改写。

在真实构建的 `slab-server` 上做过的手动对照（修复前 `013da535`、修复后 `44e2819d`，两个构建各自用独立的进程、数据库与设置; 只用 Qwen2.5-0.5B——显存有限，不同时加载两个大模型; 第二个模型 Y 是它经 slab 自己的量化接口得到的 Q4 副本; 损坏的 GGUF 是截断到 60% 的副本，放在临时目录里，用完删除; 由脚本发起）:
- RUN-04——量化进行中发起的聊天: 修复前首个分片要等量化结束（1752 毫秒）; 修复后 69 毫秒，量化还在跑，输出文件照常完整写出。
- RUN-06——X 已加载时加载损坏的 GGUF，之后在助手里用 X 发消息（harness 的 `turn/start`）: 修复前之后 3 轮都在约 40 毫秒内失败 "model is not loaded"，状态仍是已加载; 修复后状态复位，下一轮自动重新加载并完成。
- RUN-14——空闲等待设为最短的 0 分钟，上一条回答一到就发下一条，背靠背 100 次: 修复前 2 次 500 "model is not loaded"; 修复后 0 次。按固定偏移发的 10 次修复前也没有失败。
- RUN-05——X 生成 900 个 token 的长回答时经 `POST /v1/models/switch` 切到 Y，各 4 次: 修复前切换都返回 200，**X 的流没有被掐断**（900 个分片全部到达、finish 原因是 length; 运行时日志显示两个模型的上下文并存约 11 秒、旧会话结束时关不掉）——与这一条原先的描述不同; 修复后 4 次都被拒绝（409，后端忙），流完整。助手路径（线程 A 的模型调用在途时线程 B 选了 Y）: 修复后 B 的加载被拒，B 这一轮不启动; 修复前 Y 在 A 的调用期间加载进去，A 的回复没有被截断的迹象。
- FE-01（只有服务端一侧）——需要加载的 `turn/start`: 修复前被加载占住 0.63–0.66 秒; 修复后 1–2 毫秒应答 `queued`，随后是 `model/load/delta` 与 `model/load/completed`。

没有验证到的:
- FE-01 在桌面端与移动端界面上的表现（加载进度、失败后草稿回填、超时后的 `turn/interrupt`、手动压缩的 10 分钟等待）: 没有手机，桌面端也没有在界面上试; 只有单元测试。
- 云模型的三条（RUN-17、RUN-18、RUN-20）没有对真实厂商验证，只有本地的假服务端; 上面"验证"一条里写给这一批的云模型步骤（经中途断开的代理发消息、让请求挂住后按停止、改 `api_base`）都没有做。
- RUN-05 在运行时那一半的闸（worker 通道先关时以错误结束流）没有在真实模型上触发; "两次 LLM 调用之间得到 ModelNotLoaded" 也没有单独验证。加载超过 5 分钟的量化（RUN-04 的 30 分钟上限）没有条件构造，0.5B 的量化只要 1.8 秒。
- RUN-15 的并发重载、RUN-02 的等锁超时、RUN-16 的真实模型文件: 只有单元测试。

**批次 3 后续修复的验证结果（2026-12-06）**

这一分支后来经 PR #298 合入 `main`（合并提交 `1167b828`）。四条的修复提交依次是: `c1afb05f`（第 43 项）、`499c2881`（第 44 项）、`a5e8eaba`（第 45 项）、`c3f2e492`（第 46 项）。收尾时另有两个后续提交: `9d267b59`（第 45 项打红了 `test:server` 里的三条握手冒烟测试——提交那一条时只跑了 Rust 测试——改成握手前先建会话）、`dfb3aa19`（第 43 项依赖的 llama.cpp 日志钩子原先只在进程里装一次，库被卸载再加载之后就丢了，新加的 live 测试因此在整套测试里串行跑会失败; 改成每次加载都装）。下面表里的数字是在 `dfb3aa19` 上跑的。REST 的形状变了一处（`agent_harness` 多了 404），所以跑了 `bun run gen:api`，只提交了相关的两处（`packages/api/src/v1.d.ts` 里这个响应、Python 客户端的 `agent_harness.py`），生成器的其余输出与仓库不一致、已还原（明细第 5 节第 48 项）; harness 的消息类型没有变，没有跑 `gen:harness`。

| 命令 | 结果 |
|---|---|
| `cargo test -p <crate>`（逐条修完后） | 都没有失败。最终树上 workspace 全量运行里按 crate 拆出来: slab-app-core 717 过、1 忽略，slab-server 153 过、1 忽略，slab-runtime 88 过（两个测试二进制）、1 忽略，slab-runtime-core 36 过，slab-agent 291 过，slab-agent-tools 181 过，slab-llama 29 过，slab-proto 150 过 |
| `bun run lint:rust` | 通过 |
| `bun run check:rust` | 通过 |
| `cargo test --workspace --no-fail-fast`（经仓库的包装脚本） | 2910 过、0 败、14 忽略（120 个测试二进制） |
| `bun run test:server` | 21 过、1 败、1 跳过、16 todo。失败的仍是基线上的那一条（覆盖表比 OpenAPI 的路由少 `GET /v1/system/diagnostics/memories`）。第一遍收尾时这里另有三条失败（第 45 项打红了握手冒烟测试），已修，见上 |
| `bun run test:e2e:core` | 14 过（597 秒），包括平时偶发超时的 `agent.test.ts` 里 `completes a shell turn that backgrounds a long-lived child` 那一条（117 秒） |
| `bun run test:frontend` | 1318 过（166 个文件） |
| `bun run check:frontend` | **失败**，与基线相同: `packages/slab-core/src/harness/__tests__/conversation-controller.test.ts(263,7)` 的 TS2554，在 `slab-core` 的构建这一步就停了 |
| `bun x tsc --noEmit -p packages/<包>`（逐包） | api、slab-components、slab-desktop、slab-plugin-cli、slab-plugin-sdk、slab-plugin-ui、slab-ui、slab-web 都是 0 个错误; slab-core 只有基线上那一个; slab-i18n 仍是那 7 个; vitest-rust-reporter 2 个（找不到 `bun`、`node` 的类型定义），同样是基线上的 |
| `bun run check:mobile` | 36 条存量提示，与基线相同 |
| `bun run test:mobile` | 157 过 |

`pubspec.lock` 这次没有被改写。`check:frontend` 照例把 `packages/slab-plugin-sdk/browser/slab-plugin-sdk.js` 的行尾改写（内容没有变化），已还原。

在真实构建的 `slab-server` 上做的手动对照（修复前 `44e2819d`，修复后先在 `c3f2e492` 上看、再在最终代码 `dfb3aa19` 的构建上重跑一遍，结果相同; 其余条件与批次 3 相同）:
- 第 43 项——量化: 成功的量化修复前任务 `failed`（输出文件却完整，797,703,744 字节），修复后 `succeeded`; 输入是截断的 GGUF 时修复前任务 `succeeded`、没有输出文件，修复后 `failed`，错误里带着 llama.cpp 的原因（"tensor 'blk.18.ffn_up.weight' data is not within the file bounds, model is corrupted or incomplete"）。
- 第 44 项——本地聊天接口: 什么都没加载时请求 X，修复前 500 `runtime_model_not_loaded`（14 毫秒），修复后 200（约 1.5–1.7 秒，含加载）; X 已加载时用 Y 的 id 请求，修复前 190 毫秒由 X 作答、Y 仍是未加载，修复后约 1 秒由 Y 作答、X 被换下; X 正在生成长回答时请求 Y，修复前 274 毫秒由 X 作答，修复后 409（"model backend 'ggml.llama' is busy with 1 active inference request(s)"），X 的流完整结束。
- 第 45 项——harness 握手: 不存在的会话 id 修复前握手成功、第一轮照常回答、第二轮才报 "agent thread not found"，修复后握手就是 404; 不带 `?session=` 的连接修复前 101、修复后 404; 先建过的会话两边都是 101。
- 第 46 项——上下文设 4096，在助手里发第一句话: 修复前的错误是 "context capacity exceeded: needed 512 tokens, 4096 already in cache, context_length=4096"，修复后是 "the prompt has 7168 tokens but the model's context window holds only 4096; load the model with a larger context or shorten the prompt"（另一次运行是 7170），并且走了"溢出后强制压缩"的恢复路径——没有东西可压，这一轮随即结束（823–839 毫秒，修复前 806 毫秒）。

没有验证到的:
- 第 44 项: `/responses` 的单轮路径只在 e2e 里走过（`assistant.test.ts` 的界面用例），`/v1/completions` 没有单独在真实构建上跑（与聊天共用同一段代码）; 模型包落到别的后端、未下载的模型这两种拒绝只有单元测试; 大模型加载期间界面上的表现没有看。
- 第 45 项: 界面上的表现没有看; 会话在别处删掉之后移动端的重连（按代码会一直重试）没有在真机上看过; `/v1/agents/responses` 没有动（明细第 5 节第 50 项）。
- 第 46 项: "历史里有东西可压、压缩之后重试成功"的那一半没有在真实构建上单独验证; 只有 0.5B 一个模型、4096 一个上下文长度。
- 第 43 项: 磁盘空间不足、输出目录没有写权限这类失败时的日志文本没有看（只看到文件损坏这一种）。
- `crates/slab-llama` 其余要加载模型的 live 测试仍然失败（明细第 5 节第 47 项），与这一轮的改动无关。

**批次 4 · 会话 KV 复用**（RUN-03 的验证需要带 mmproj 的真实模型）

- 改动集中在 [`llama/engine.rs`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs) 的会话绑定与预填、[`kv_cache_store.rs`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/kv_cache_store.rs)、[`slab-llama/src/runtime.rs`](../../../crates/slab-llama/src/runtime.rs)。
- 还没有做的手动验证: RUN-03 的三步——发一张图后追问纯文字、再发第二张图、工具调用之后的下一次模型调用。三步都需要带 mmproj 的真实模型，这一批按用户的决定只做了单元测试。

**批次 4 的验证结果（2026-12-07）**

四条的修复提交依次是: `b7bf8a4c`（RUN-03）、`1b64733a`（RUN-07）、`28f952ee`（RUN-09）、`e0a219fc`（RUN-10，同一个提交里给 `bin/slab-runtime/README.md` 加了一节）。下面表里的数字是在 `e0a219fc` 上跑的。REST 的形状与 harness 的消息类型都没有变，没有跑 `gen:api`、`gen:harness`。有两处与以前不同，要说明: workspace 全量测试加了 `-j 4`——默认并行度下这台机器内存不足（os error 1455），这一批没有改任何测试的并行行为，只是少开了几个编译进程; `test:server` 与 e2e 启动运行时的方式和应用一样，会把 KV 快照写进真实的 app home（明细第 5 节第 55 项），这一轮跑之前把那个目录改名挪开，跑完原样改回——用户已有的快照没有动（改回之后清点与挪开之前一致: 55 份、12.64 GiB），这两个测试写出来的 6 份（1.74 GiB）没有并回去。

| 命令 | 结果 |
|---|---|
| `cargo test -p <crate>`（逐条修完后） | 都没有失败。每一条修改前都留了一份失败的测试（行为层面的断言，不是编译失败; 逐条见明细各条目的"修复"一行）。最终树上 workspace 全量运行里按 crate 拆出来: slab-runtime 99 过、1 忽略，slab-llama 33 过（另有 1 个 doctest），slab-agent 292 过 |
| `cargo clippy -p <crate> --all-targets -- -D warnings` | slab-runtime、slab-llama、slab-agent 都通过 |
| `bun run lint:rust` | 通过 |
| `bun run check:rust` | 通过 |
| `cargo test --workspace --no-fail-fast -j 4`（经仓库的包装脚本） | 2926 过、0 败、14 忽略（120 个测试二进制） |
| `bun run test:server` | 21 过、1 败、1 跳过、16 todo。失败的仍是基线上的那一条（覆盖表比 OpenAPI 的路由少 `GET /v1/system/diagnostics/memories`） |
| `bun run test:e2e:core` | 14 过（646 秒），包括平时偶发超时的 `agent.test.ts` 里 `completes a shell turn that backgrounds a long-lived child` 那一条（134 秒） |
| `bun run test:frontend` | 1318 过（166 个文件） |
| `bun run check:frontend` | **失败**，与基线相同: `packages/slab-core/src/harness/__tests__/conversation-controller.test.ts(263,7)` 的 TS2554，在 `slab-core` 的构建这一步就停了 |
| `bun x tsc --noEmit -p packages/<包>`（逐包） | 与基线相同: api、slab-components、slab-desktop、slab-plugin-cli、slab-plugin-sdk、slab-plugin-ui、slab-ui、slab-web 都是 0 个错误; slab-core 只有基线上那一个; slab-i18n 仍是那 7 个; vitest-rust-reporter 2 个（找不到 `bun`、`node` 的类型定义） |
| `bun run check:mobile` | 36 条存量提示，与基线相同 |
| `bun run test:mobile` | 157 过 |

`pubspec.lock` 这次没有被改写。`check:frontend` 照例把 `packages/slab-plugin-sdk/browser/slab-plugin-sdk.js` 的行尾改写（内容没有变化），已还原。

上面批次 4 的手动验证里做掉的是最后一条（同一个模型连续使用多个长线程时运行时内存不再单调增长）。其余三条是在真实构建的 `slab-server` 上用脚本做的修复前后对照（只用 Qwen2.5-0.5B-Instruct Q8; 运行时由脚本单独启动并传 `--kv-cache-dir` 指向临时目录，不经过真实的 app home; 修复前是批次 3 后续修复的构建 `dfb3aa19`，与 `1167b828` 只差两份审计文档; RUN-07、RUN-09 修复后先在还没有 RUN-10 的构建 `28f952ee` 上看，再在最终代码 `e0a219fc` 的构建上重跑一遍，结果相同，RUN-10 只在最终代码的构建上看）:
- RUN-07（上下文 16384，带会话 id，stop 设为 `"."`）: 流式——修复前命中 stop 的那一轮之后日志里有一条 warn（`Session 0 is not idle and cannot be snapshotted`），这一轮没有留下快照; 修复后没有 warn，只有一条 debug，后续两轮都正常回答。非流式——修复前这一轮等了约 5 秒（模型生成到上限）才返回，提交的快照 `n_past` 是 450 而回复只有 28 个 token，下一轮的提示词整段算作已缓存（101 / 101）; 修复后这一轮不提交快照，下一轮从头预填，第三轮重新复用（146 / 166）。
- RUN-09（上下文 1024，1 个 worker，两个会话同时发）: 修复前两边一起报 "llama decode could not find a KV slot for the current batch"（各约 700 个 token 时 `batch_tokens=512`，600 加 259 个 token 时 `batch_tokens=2`），运行时日志里 `n_ctx` 与 `n_ctx_seq` 都是 1024、`kv_unified = true`; 修复后先到的会话跑完，后到的 61 毫秒就失败，错误里写着别的会话占了多少、这一条要多少，合计放得下的那一对都以 `length` 干净结束、没有报错。助手里同样（上下文 10240）: 修复前两个线程都是 `interrupted`，修复后后到的线程拿到新错误（走了"强制压缩"那一步，只有一条消息、压不动），先到的线程照常完成。
- RUN-10（上下文 16384）: 连开 12 个约 8900 个 token 的会话，修复前运行时进程的私有内存从 1293 MB 涨到 2597 MB、磁盘上 1256 MB 没有任何淘汰，修复后第 9 个会话之后停在 2280 MB，被淘汰的会话下一轮从磁盘读回（12 个后续轮次都复用成功，耗时相同）; 同一个模型用 5 个上下文长度加载、各开 16 个会话，修复前磁盘上 80 份、8.166 GiB，修复后越线的那一轮删掉最旧的两份，78 份、7.962 GiB。

没有做的手动验证、没有验证到的:
- RUN-03 的三步（发一张图后追问纯文字、再发第二张图、工具调用之后的下一次模型调用）都没有做——都需要带 mmproj 的真实模型，按用户的决定只做了单元测试。
- 两个上限（内存 1 GiB、磁盘 8 GiB）只在 Qwen2.5-0.5B 上看过; 9B 一类快照大的模型（约 39 KB/token）上能留下几个线程是按实测推算的。
- 多 worker（每个上下文各自记账）没有在真实构建上跑，只用了 1 个 worker。
- RUN-09 里"历史中有东西可压、压缩之后重试成功"的那一半没有在真实构建上看到: 并发场景里后到的线程只有一条消息，压不动; 这一半只有单元测试。
- 这几条在界面上的表现没有看。

**批次 5 · 工作区切换、审批规则与审批恢复**

- 改动集中在 [`infra/agent/runtime.rs`](../../../crates/slab-app-core/src/infra/agent/runtime.rs)、[`exec_policy.rs`](../../../crates/slab-app-core/src/infra/agent/exec_policy.rs)、[`slab-exec-policy/src/engine.rs`](../../../crates/slab-exec-policy/src/engine.rs)、[`provider.rs`](../../../crates/slab-config/src/provider.rs)、[`health.rs`](../../../bin/slab-app/src-tauri/src/health.rs)、[`llm_output.rs`](../../../crates/slab-agent/src/llm_output.rs)、[`event_hub.rs`](../../../crates/slab-app-core/src/infra/agent/event_hub.rs)、[`harness/body.rs`](../../../bin/slab-server/src/api/v1/agent/harness/body.rs)、[`conversation_controller.dart`](../../../flutter/slab-mobile/lib/domain/conversation/conversation_controller.dart)。
- 验证: 在工作区 A 选"始终允许（此工作区）"后切到 B，同样的命令仍会询问；重启应用再打开 A，规则生效；带目录启动后切到别的工作区，设置写入新的工作区；移动端在审批挂起时断网重连，审批卡片还在并且能批准；新开一个窗口能接上正在等待的审批。

**批次 5 的验证结果（2026-12-13）**

五条的修复提交依次是: `23e3adb2`（POL-01）、`a13bb1b5`（SVC-02）、`ff302df3`（CFG-02）、`bfe5ecab`（RUN-01）、`4a24eade`（MB-02）。下面表里的数字是在 `4a24eade` 上跑的。REST 的形状与 harness 的消息类型都没有变，没有跑 `gen:api`、`gen:harness`。`test:server` 与 e2e 照例先把真实的 kv-cache 目录改名挪开、跑完原样改回（收尾那一遍与单独重跑那一遍各一次）: 用户已有的快照没有动（两次改回之后清点都与挪开之前一致: 55 份、12.64 GiB），写出来的 7 份快照（约 2.03 GiB; 收尾那一遍 6 份、单独重跑那一条 1 份）没有并回去。`cargo test -p slab-app` 只跑了一次（CFG-02 动了 `bin/slab-app/src-tauri` 的代码; 这个测试二进制光链接就要十分钟以上）。

| 命令 | 结果 |
|---|---|
| `cargo test -p <crate>`（逐条修完后） | 都没有失败。每一条都留了行为层面的失败测试（不是编译失败; 用到新接口的那些测试没有修改前的记录，逐条见明细各条目的"修复"一行）。最终树上 workspace 全量运行里按 crate 拆出来: slab-exec-policy 73 过，slab-config 89 过，slab-agent 295 过，slab-app-core 726 过、1 忽略，slab-server 158 过、1 忽略，slab-app 43 过 |
| `cargo clippy -p <crate> --all-targets -- -D warnings` | 逐条修完后对涉及的 crate 跑了; 日志留到现在的只有 SVC-02（slab-config、slab-app-core、slab-server）与 CFG-02（slab-app-core、slab-app）的，都通过。最终树上 `bun run lint:rust`（格式检查加全 workspace、all-targets 的 clippy）通过，覆盖这一批动过的全部 crate |
| `bun run lint:rust` | 通过 |
| `bun run check:rust` | 通过 |
| `cargo test --workspace --no-fail-fast -j 4`（经仓库的包装脚本） | 2956 过、0 败、14 忽略（120 个测试二进制） |
| `bun run test:server` | 21 过、1 败、1 跳过、16 todo。失败的仍是基线上的那一条（覆盖表比 OpenAPI 的路由少 `GET /v1/system/diagnostics/memories`） |
| `bun run test:e2e:core` | 13 过 1 败（604 秒; 连构建 696 秒）。败的是平时偶发的 `agent.test.ts` 里 `completes a shell turn that backgrounds a long-lived child` 那一条，这次败在 `exit_code` 的断言上而不是耗时断言: 真模型（Qwen3.5-9B）这一遍没有照抄命令，把结尾的 `&` 丢了（服务端日志里工具调用的参数是 `echo <marker>; sleep 300`），`sleep 300` 在前台跑到 30 秒超时、退出码 124; 单独重跑这一条通过（测试本身 110 秒，模型这次照抄了，退出码 0）。同一条在 12-06 的基线上也以退出码 124 败过一次 |
| `bun run test:frontend` | 1318 过（166 个文件） |
| `bun x tsc --noEmit -p packages/<包>`（逐包） | 与基线相同: api、slab-components、slab-desktop、slab-plugin-cli、slab-plugin-sdk、slab-plugin-ui、slab-ui、slab-web 都是 0 个错误; slab-core 只有基线上那一个; slab-i18n 仍是那 7 个; vitest-rust-reporter 2 个（找不到 `bun`、`node` 的类型定义） |
| `bun run check:mobile` | 36 条存量提示，与基线逐条相同 |
| `bun run test:mobile` | 160 过（基线 157 过，多出来的 3 个是 MB-02 的回归测试） |

`pubspec.lock` 这次没有被改写; 收尾之后工作区里只有原本就在的未跟踪目录 `flutter/slab-mobile/android/build/`。

`bun run check:frontend` 没有跑（它不在这一轮的收尾清单里; 基线上它在 slab-core 的构建这一步就失败），前端以逐包 tsc 与 `test:frontend` 为准。

上面批次 5 的手动验证里写的五步，做到的情况:
- 在工作区 A 选"始终允许（此工作区）"后切到 B，同样的命令仍会询问; 重启应用再打开 A，规则生效——没有在界面上点，由脚本在真实构建的 `slab-server` 上做（`POST /v1/workspace/open` 切换，harness 的 `approval/resolve` 带 `always_in_workspace` 批准; 修复前 `8106208d`、修复后 `4a24eade`）: 切到 B——修复前不询问、修复后询问; 重启进程再开 A——修复前询问、修复后不询问。
- 带目录启动后切到别的工作区，设置写入新的工作区——同上，脚本做的: 修复前第二个值仍写进 A 的文件，修复后写进 B 的文件，`GET /v1/workspace` 报的覆盖层也跟着换。
- 移动端在审批挂起时断网重连，审批卡片还在并且能批准——**没有做**: 没有手机，只有 Dart 单元测试（重连后仍然挂着的审批保留、恢复到别的线程时丢下原来线程的、回合结束时把遗留的标成 denied）。
- 新开一个窗口能接上正在等待的审批——协议层用脚本做了: 第二条连接 `thread/resume` 之后收到审批通知，从它批准能送达，回合正常结束; 修复前后一样（修复前靠的是没有在途输出时的全量重放）。**"有在途输出、同时挂着审批"的那一种情形没有在真实构建上看到**（脚本化的夹具构造不出这种状态），只有单元测试; 桌面端刷新页面后新窗口里的表现没有在界面上看。
- CFG-02 那一步（真实构建上打开一个工作区，看 `.slab/.gitignore`）与 RUN-01 的观察不在这份清单里，也做了，结果见明细各条。

没有做的手动验证、没有验证到的:
- RUN-01 的前提（模型重复使用同一个 `call_id`）在这台机器的两个本地模型上都没有出现; 别的小模型、云模型的原生流式 tool call 缺 id 时的兜底 id 没有看过。修复只在单元测试里用脚本化的模型输出验证过。
- MB-02 在真机上的表现; 服务端"有在途输出"时的补发在真实构建上的表现; 问卷的补发在服务端与两端界面上（只有 hub 的单元测试）。
- SVC-02 在真实桌面应用里的表现: 带目录参数启动的桌面上切换工作区之后，设置页显示的路径、保存的位置、宿主出示令牌的那份文件（明细第 5 节第 59 项）都没有看。
- POL-01、CFG-02 在界面上的表现没有看; `git` 是否真的按新的忽略规则跳过 `.slab/settings.json` 没有在仓库里试（只看了规则文本）。
- 多个窗口同时挂着同一个线程的审批时，补发的通知在各个窗口里的去重没有看。

**批次 6 · 插件隔离模型**

- 改动集中在 [`slab-python-runtime/src/security.rs`](../../../bin/slab-python-runtime/src/security.rs)、[`worker.rs`](../../../bin/slab-python-runtime/src/worker.rs)、[`lib.rs`](../../../bin/slab-python-runtime/src/lib.rs)、[`deno/mod.rs`](../../../bin/slab-js-runtime/src/infra/deno/mod.rs)、[`sidecar.rs`](../../../crates/slab-app-core/src/infra/plugin_runtime/sidecar.rs)、[`plugins/view.rs`](../../../bin/slab-app/src-tauri/src/plugins/view.rs)、[`plugins/protocol.rs`](../../../bin/slab-app/src-tauri/src/plugins/protocol.rs)、[`plugin-webview.json`](../../../bin/slab-app/src-tauri/capabilities/plugin-webview.json)。
- PLG-04、PLG-05、PLG-06 同源于"插件与宿主共用一条流、所有插件共用一个进程"，改传输与隔离模型时一并处理；HOST-04 需要在 WebView2 上实际确认存储已分开。
- 验证: 一个带死循环的插件函数超时后不再占用线程，别的插件不受影响；先加载的插件改不了后加载插件的入参与返回值；插件 B 收不到插件 A 的事件；插件 A 读不到插件 B 的 `localStorage`。

**批次 6 的验证结果（2026-12-13）**

七条的修复提交依次是: `0d558507`（PLG-03）、`8e46a1f4`（PLG-04）、`19a9ab83`（PLG-06，带 PLG-05 的 Python 一半）、`ef018105`（PLG-05）、`bc729295`（PLG-07）、`22ad2ac5`（HOST-03）、`512104e6`（HOST-04），另有真机对照之后补的两个: `dcc8ec89`（HOST-03，插件事件只在该插件自己的 WebView 里派发）与 `9135e886`（HOST-04，能力文件加远程名单）。下面表里的数字是在 `9135e886` 上跑的。REST 的形状与 harness 的消息类型都没有变，没有跑 `gen:api`、`gen:harness`; 宿主与 sidecar 之间的帧也没有变，没有新增协议方法。真实的 kv-cache 目录这次没有挪开（用户的决定）: `test:server` 与 e2e 照常往真实的 app home 里写、删快照，跑之前与跑之后各清点了一次，跑之前是 0 份，跑之后 6 份、1.74 GiB（都是这次测试写出来的; 目录本来是空的，用户已有的快照没有动）。`cargo test -p slab-app` 跑了三次，每次两三分钟（不是担心的十分钟以上）: `512104e6` 上 47 过; 两个补充提交进了工作区、能力文件还没改的时候 50 过 2 败——败的是新加的能力守卫测试（要的就是这个红）和一条我自己把期望值写错的脚本测试; 改完再跑 50 过。批次 6 收尾之后应用户的要求补修了明细第 5 节的第 65 项（`c1b44447`，Tauri 宿主导航名单里的端口，只动了 `protocol.rs` 与它的测试）: `cargo test -p slab-app` 51 过，`bun run lint:rust` 与 `bun run check:rust` 通过，真机对照见明细该项的"已处理"; 表里其余的数字是 `9135e886` 上的，没有重跑。

| 命令 | 结果 |
|---|---|
| `cargo test -p <crate>`（逐条修完后） | 都没有失败。每一条都留了行为层面的失败测试（不是编译失败; 用到新接口的那些测试没有修改前的记录，逐条见明细各条目的"修复"一行）。最终树上 workspace 全量运行里按 crate 拆出来: slab-python-runtime lib 7 过、main 4 过、集成 12 过，slab-js-runtime lib 69 过、集成 2 过，slab-jsonrpc 43 过，slab-app-core 731 过、1 忽略，slab-server 158 过、1 忽略，slab-app lib 50 过 |
| `cargo clippy -p <crate> --all-targets -- -D warnings` | 逐条修完后对涉及的 crate 跑过; 日志留到现在的只有两个补充提交之后 `slab-app` 的那一次，通过。最终树上 `bun run lint:rust`（格式检查加全 workspace、all-targets 的 clippy）通过，覆盖这一批动过的全部 crate |
| `bun run lint:rust` | 通过（149 秒） |
| `bun run check:rust` | 通过（40 秒） |
| `cargo test --workspace --no-fail-fast -j 4`（经仓库的包装脚本） | 2982 过、0 败、14 忽略（121 个测试二进制; 657 秒） |
| `bun run test:server` | 21 过、1 败、1 跳过、16 todo。失败的仍是基线上的那一条（覆盖表比 OpenAPI 的路由少 `GET /v1/system/diagnostics/memories`） |
| `bun run test:e2e:core` | 13 过 1 败（测试 860 秒，连构建 929 秒）。败的是平时偶发的 `agent.test.ts` 里 `completes a shell turn that backgrounds a long-lived child (tree-kill hang fix)` 那一条，这次败在耗时断言上: 整轮 269 秒，上限 150 秒。单独重跑这一条通过（测试本身 144 秒） |
| `bun run test:frontend` | 1319 过（166 个文件; 基线 1318，多出来的 1 个是 SDK 的事件测试拆成了两条） |
| `bun x tsc --noEmit -p packages/<包>`（逐包） | 与基线相同: api、slab-components、slab-desktop、slab-plugin-cli、slab-plugin-sdk、slab-plugin-ui、slab-ui、slab-web 都是 0 个错误; slab-core 只有基线上那一个; slab-i18n 仍是那 7 个; vitest-rust-reporter 2 个 |
| `bun run check:mobile` | 36 条存量提示（基线也是 36 条） |
| `bun run test:mobile` | 160 过（与基线相同） |

`pubspec.lock` 这次没有被改写; 收尾之后工作区里只有原本就在的未跟踪目录 `flutter/slab-mobile/android/build/`。跑完之后进程列表里没有残留的 `slab-*` 进程。

`bun run check:frontend` 没有跑（不在这一轮的收尾清单里），前端以逐包 tsc 与 `test:frontend` 为准。

上面批次 6 的手动验证里写的四步，做到的情况:
- 一个带死循环的插件函数超时后不再占用线程，别的插件不受影响——脚本在真实构建的 sidecar 上做的: JS 三轮死循环都在 30 秒得到超时应答，线程数回到原样; Python 排在死循环后面的调用 0.3 秒就到。
- 先加载的插件改不了后加载插件的入参与返回值——同上: 修复前 B 的返回值被 A 换掉，修复后原样。
- 插件 B 收不到插件 A 的事件——调试版桌面应用加 WebView2 的真机上做的（两个临时插件）: 最终代码上 A 的页面两种监听都注册了，B 的后端发事件时 A 什么都没收到，B 自己的页面经 SDK 的 `events.listen` 收到了。
- 插件 A 读不到插件 B 的 `localStorage`——同上: A 读 B 的键是 `null`，取 B 的入口页是 403，导航到 B 的页面被拦，重启应用后 B 自己的键还在; 插件页面的五条命令都被能力放行（`plugin_call`、`listen`、`unlisten`、`theme_snapshot` 调用过，`plugin_pick_file` 走到了清单检查）。

没有做的手动验证、没有验证到的:
- macOS 与 Linux 上的插件页面（存储是否按 origin 分开、命令是否可用）: 没有这两个平台的机器，只读了 Tauri 与 wry 的源码。
- 条目里 PLG-05 的 Python 那一段"各等满 300 秒后失败、占满 16 个并发名额后新调用直接被拒": 修复前没有等到底（脚本只等了 20 秒）。
- `plugin_pick_file` 在真机上弹出的文件选择框: 只做到一半——`plugin_pick_file` 在真机上被能力放行、走到了清单检查（探针插件没有声明 `files.read`，命令在弹窗之前就返回了错误），真正弹出文件选择框的那一步没有看。
- release 构建下 Python 每次调用起进程的延迟; 一个 sidecar 下同时 16 个 worker 时的内存占用。
- 配置了管理令牌、带目录启动这些真实使用形态下的桌面应用; 打包版桌面应用（只在调试版上做过）。

**批次 7 · 其余收尾**

- SEC-04（[`models/handler.rs`](../../../bin/slab-server/src/api/v1/models/handler.rs)、[`plugins/handler.rs`](../../../bin/slab-server/src/api/v1/plugins/handler.rs)、[`archive.rs`](../../../crates/slab-app-core/src/infra/model_packs/archive.rs)）、AGT-01（[`control.rs`](../../../crates/slab-agent/src/control.rs)）、UI-01（[`use-settings-autosave.ts`](../../../packages/slab-ui/src/pages/settings/hooks/use-settings-autosave.ts)）、UI-02（[`workspace-file-system-provider.ts`](../../../packages/slab-ui/src/pages/workspace/lib/workspace-file-system-provider.ts)、[`bridge.ts`](../../../packages/slab-core/src/workspace/bridge.ts)）、RUN-13（[`chat/session.rs`](../../../crates/slab-app-core/src/domain/services/chat/session.rs)）、SVC-01。第五阶段并入与新增的: SEC-04 的补充（图生图 / 图生视频的参考图同样受 2MB 限制）、RUN-19（[`llama_sampler.rs`](../../../crates/slab-llama/src/llama_sampler.rs)）、SVC-03（[`single_shot.rs`](../../../crates/slab-app-core/src/domain/services/agent/response/single_shot.rs)、[`response/stream.rs`](../../../crates/slab-app-core/src/domain/services/agent/response/stream.rs)）、SVC-04（[`setup.rs`](../../../crates/slab-app-core/src/domain/services/setup.rs)）、SVC-05（[`cloud_activation.rs`](../../../crates/slab-app-core/src/domain/services/cloud_activation.rs)）、DB-03（[`audio.rs`](../../../crates/slab-app-core/src/domain/services/audio.rs)、[`video.rs`](../../../crates/slab-app-core/src/domain/services/video.rs)）、UI-03（[`sender.tsx`](../../../packages/slab-ui/src/pages/assistant/components/sender.tsx)、[`turn-input.ts`](../../../packages/slab-core/src/harness/turn-input.ts)）、UI-04（[`use-hub-model-catalog.ts`](../../../packages/slab-ui/src/pages/hub/hooks/use-hub-model-catalog.ts)、[`use-assistant-new-chat.tsx`](../../../packages/slab-ui/src/pages/assistant/hooks/use-assistant-new-chat.tsx)）。
- 验证: 导入一个超过 2MB 的插件包成功，zip 炸弹被拒；点"恢复默认"后立刻继续输入，新草稿不丢；工作区打开期间重启 slab-server，编辑器重新收到磁盘变化。第五阶段的几条: 图生图换一张超过 2MB 的参考图不再得到 413; 拖一个 PDF 进助手输入框，要么加不进去，要么明确提示不会发给模型; 下载一个超过 30 分钟的模型，hub 页不再报超时; 安装向导下载期间刷新页面再点开始，只跑一个任务; 带工具调用的 `/responses` 流式响应里 `usage` 不再是零。

## 4. 覆盖与置信度声明

### 4.1 读过什么

逐行读过、只覆盖一部分、完全没有审的清单见 1.2；逐文件的"读过 / 没读"清单在明细第 6 节，那里是权威版本。要点:

- 沙盒内核、插件运行时权限层、推理运行时主体、HTTP 网关、权限策略引擎是逐行读的，这三块的结论可以当作完整。
- 推理运行时的云模型路径在第五阶段读完了。页面层与数据层仍然只读了一部分，**这些区域里很可能还有同样级别的问题没有被发现**: 第五阶段从页面层读到 3 条（其中 [SEC-07](./logic-defect-scan-2026-11-27.md#sec-07) 是 High），从数据层读到 4 条（其中 [SEC-08](./logic-defect-scan-2026-11-27.md#sec-08) 是 High），加上前几个阶段读到的几处（工作区文件监听、移动端重连、模型下载与加载），密度不低。
- 第五阶段之后仍然一行都没有看的: 工作区的 LSP 与语言客户端、页面层的各个组件（workspace、assistant、hub、plugins 的界面部分，以及 audio / video / image 页）、各仓储主体、模型包与配置文档、各媒体后端（只扫描了一遍）、Flutter 的聊天界面与输入框。

这几块的剩余部分已经逐文件盘点，列为下一轮审查的范围，清单在明细第 6 节末尾。盘点时发现明细原来的"没读"名单有遗漏: `domain/services/agent/response/*`、`agent/compact.rs`、`setup.rs`、`cloud_activation.rs`、`model/catalog.rs` 等文件此前既没读过、也没被记成没读，这次一并补进范围。第五阶段做了一部分: 漏记的那几个文件已经读过; 剩下的仍在同一份清单里，带删除线的是读过的，没有删除线的是还没读的。

### 4.2 置信度

- 明细里的 `CONFIRMED` 指路径上每一行都读过、结论由代码直接给出；`PLAUSIBLE` 指有强证据但有一环没有证实，条目里写明是哪一环。
- 整体为 `PLAUSIBLE` 的 4 条: RUN-01、RUN-08、RUN-09、RUN-10。其余 67 条为 `CONFIRMED`。第五阶段新增的 12 条全部是 `CONFIRMED`，但其中 SEC-07、SEC-08、SVC-04、UI-03 的实际表现同样没有在运行时看过。批次 0 修复的 16 条里，RUN-08 的触发条件（引擎拒绝装载快照）在真实模型上没有出现过，修复只在单元测试里用构造出来的失败验证过。批次 4 之后: RUN-09、RUN-10 原先没有证实的那一环在真实构建上看到了——统一 KV 下 `n_ctx_seq` 与 `n_ctx` 相等（1024，`kv_unified` 开着），两个会话合计约 1410 个 token 时整批 decode 失败; Qwen2.5-0.5B 的快照实测约 12.3 KB/token。RUN-03 仍然没有在运行时看过。批次 5 之后: RUN-01 原先没有证实的那一环在两个本地模型上看了——Qwen2.5-0.5B 六轮都没有调用工具，Qwen3.5-9B 六轮都调用了 shell、item id 都是 UUID，重复的 `call_id` 在这两个模型上没有出现; 它的修复只在单元测试里用脚本化的模型输出验证过，整体仍是 `PLAUSIBLE`。
- 即便是 `CONFIRMED`，也有相当一部分含有一环依赖真机行为而未实测: POL-02、SBX-06、SBX-07、DB-01 各有一个子点；SBX-03、SBX-05、PLG-03、PLG-04、PLG-05、FE-01、HOST-02 的实际表现没有在运行时看过；收尾复核新增的 6 条（除 PLG-09）同样如此。批次 3 之后: FE-01 的服务端一侧与 RUN-06、RUN-14 的修复前表现已在真实构建上看到; RUN-05 的修复前表现与条目描述不同（见明细该条）; RUN-17、RUN-18、RUN-20 仍然没有在运行时看过。; 后续修复的四条（明细第 5 节第 43–46 项）修复前的表现都已复现，修复后的表现也在真实构建上看过; 批次 4 的 RUN-07、RUN-09、RUN-10 修复前的表现已复现，修复后的表现也在真实构建上看过（RUN-09 的 agent 一侧另看了一次单独运行），RUN-03 没有
- "没有守卫"这类否定结论的可靠程度以读过的范围为界。

### 4.3 仍待确认

下面这些没有定论，明细第 5 节末尾给了具体的验证步骤:

| 需要 | 事项 |
|---|---|
| macOS | seatbelt 下 `/dev/null` 可能不可写 |
| Linux | bwrap 的只读 bind mount 可能被硬链接绕过；沙盒内可能经 AF_UNIX 到达用户会话总线 |
| Linux | SBX-04 修复后的运行时行为: 没有 bwrap 的主机上，只读基线下 `touch x` 是否被内核拒绝（批次 0 只做了类型检查，那三个测试没有运行过） |
| Windows 真机 | 提权 provisioning 在大目录上可能超过 30 秒 |
| 真实云模型 | 原生流式 tool call 缺 id 时的兜底 id 会跨轮重复 |
| 真实本地模型 | RUN-01 的前提——模型是否输出固定的 `call_id`（2026-12-13 看过这台机器上的两个: 0.5B 不调工具，9B 调工具但不写 `call_id`，都没有出现; 别的模型没有看） |
| 真实多模态模型 | mtmd 续写时是否重复加 BOS、位置是否正确 |
| 真实 GPU | 主 GPU 占用率不低于 0.90 时，压缩是否每一轮都触发 |
| 真机 | 关闭或切换工作区时，未保存的编辑是否不提示就丢掉 |
| 真机 | git 面板再次点同一个文件时，diff 编辑器是否复用旧内容 |
| 真机 | 删除已加载的模型之后，显存何时释放 |
| Windows 打包版 | 已了结: 桌面应用的来源被 SEC-02 的来源闸门拒掉一事（明细第 5 节第 22 项）已在批次 2 修复（`014dee53`），并在真实构建的打包版上验证过——修复前 80 秒 142 次拒绝，修复后 0 次 |
| Windows 提权（管理员终端） | 提权沙盒的 spawn 标签在修复后（`f0a93640`）是否通过校验（第 30 项）; 受保护目录的拒绝 ACE 与上一个工作区授予的收回（第 34 项）; FullAccess 下仍然断网（第 37 项，按用户的决定这一批不动） |
| Linux | 批次 2 修复后的运行时行为: FullAccess 下网络放行（SBX-05）; 起不了沙盒的 bwrap 被跳过并退到 Landlock（SBX-06）; 给还不存在的受保护名字挂占位的做法与副作用（第 33 项）; `linux_allow_landlock_fallback` 并不控制回退（第 36 项） |
| macOS | 关掉 `sandbox-exec` 时词法门禁是唯一屏障（SBX-02，`7ce6c889`），没有在 macOS 上运行过; seatbelt 下 FullAccess 放行网络（SBX-05） |
| 真机 | 配置令牌之后: 移动端助手能否连上 harness; `<img>` / `<video>` 的媒体预览与插件 WebView 直连 API 的调用是否得到 401（第 23、24 项） |
| 真机（桌面与手机） | FE-01 修复后在界面上的表现: 选一个未下载的模型直接发送时显示加载进度而不是 30 秒后报超时; 加载失败后草稿回到输入框; 加载期间按停止; 手动压缩超过 30 秒时不再报超时 |
| 真实云模型 | RUN-17、RUN-18、RUN-20 只对本地的假服务端验证过; 真实厂商上流被提前结束、请求挂住、改地址后的探测没有看过; 首个分片 300 秒、分片之间 120 秒的上限对长时间不吐字的推理模型是否过紧 |
| 真实本地模型 | RUN-05 修复前"流被掐断"的触发条件在这台机器上没有出现（0.5B、经 REST 的流）; 更大的模型、两次 LLM 调用之间的窗口、助手线程正在输出工具调用时的情况没有验证 |
| 真实本地模型（9B 一类快照大的） | 第 51 项: 同一会话紧挨着的两轮，磁盘上的 `snapshot.bin` 与 `sidecar.json` 是否对得上; 应用在一轮结束后立刻退出时这一轮的快照是否丢了 |
| 真实多模态模型 | RUN-03 修复后的三步（发图后追问纯文字、再发一张图、工具调用之后的下一次模型调用）; 第 56 项 mtmd 预填被挤占时的表现 |
| 真机（手机） | MB-02 修复后在界面上的表现: 审批挂起时断网重连，卡片还在并且能批准; 回合结束后遗留的审批标成拒绝; 服务端"有在途输出"时补发的通知（真实构建上没有构造出来，只有单元测试） |
| 真实桌面应用 | SVC-02 修复后: 带目录参数启动、切换工作区之后设置页显示的路径与保存的位置; 宿主出示管理令牌读的文件与服务端不是同一份时的表现（明细第 5 节第 59 项）; 助手页缓存着的设置查询（第 63 项） |
| 真实云模型 | RUN-01 的另一半: 原生流式 tool call 缺 id 时的兜底 id、同一轮里重复的厂商 id |
| macOS / Linux | HOST-03、HOST-04 修复后在真实桌面应用上的表现: 插件页面按 origin 分开存储、只收到自己的事件、命令可用（只读了 Tauri 与 wry 的源码，没有在这两个平台上运行过; 见明细这两条的"修复"一行） |
| Windows 真机 | release 构建下 Python 插件每次调用起一个进程的延迟（调试版是 138 → 365 毫秒）; 一个 sidecar 下同时 16 个 worker 时的内存占用（第 70 项） |

后四项是第五阶段新增的，验证步骤在明细第 5 节的第 16–19 项。Linux 一栏的第二行是批次 0 留下的，"Windows 打包版"那一行（已了结）与最后一行是批次 1 留下的（明细第 5 节的第 22–24、30 项）。批次 2 新留下三行: Windows 提权、Linux 一栏的第三行、macOS（明细第 5 节的第 33、34、36、37 项）。批次 3 新留下三行: 真机、真实云模型、真实本地模型（FE-01 的界面表现; RUN-17、RUN-18、RUN-20; RUN-05 的触发条件）。 批次 3 的后续修复处理了明细第 5 节的第 43–46 项，另留下第 47–50 项; 它们都不需要真机（第 47 项要改 `crates/slab-llama` 的测试初始化，第 48 项要整理生成文件，第 49、50 项只读了代码），所以表里没有新增行。批次 4 另留下第 51–56 项: 第 51 项与 RUN-03 的手动验证要真实模型，表里新增两行; 第 52、53 项已在真实构建上复现，是等用户决定要不要处理的缺陷，不是待确认的事实; 第 54、55、56 项只读了代码，或者只是操作上的提醒。批次 5 另留下第 57–64 项: 第 59 项（宿主读令牌的文件）与第 61 项（敏感路径清单）要真实桌面应用 / 真实 agent 才能看，表里新增了两行; 第 57、58、60、62、63、64 项只读了代码，或者是测试基座的提醒。批次 6 另留下第 65–74 项: 第 65、67、68、69 项只读了代码（第 65 项随后补修，在真机上做了对照，不涉及这张表里的场景），第 70、71、74 项在真机上看到过其中一部分，第 72、73 项是提醒; 表里新增两行。

另外有一项没有计入发现，但会影响上面几条的后果: 桌面宿主在 slab-server 异常退出时只打一条日志，不重启（[`setup/sidecar.rs:154-162`](../../../bin/slab-app/src-tauri/src/setup/sidecar.rs#L154-L162)）。SEC-03 与 RUN-11 修完后，建议把"崩溃后自动重启或给出明确提示"作为加固项一起做。（这两条已在批次 0 修复，这项加固还没有做。）

### 4.4 复核怎么做的

- 复核提交是 `225a9aa7`，与第二、三阶段相同，其后没有新提交，所以没有因为提交造成的行号漂移；第一阶段到第二阶段之间改动过的文件里有 5 处漂移，已改准。
- 11 条 Critical / High 与第三阶段的 13 条，每一个位置链接都点开重读过；其余 29 条复核了主证据。
- 整个过程只读代码。本次会话不能运行 git、构建与测试，提交号是从 `.git` 的引用文件读出来的，"工作区没有未提交的源码改动"依据的是会话开始时的状态。
- 待确认项与遗留线索的定论同样只靠读代码；需要 wry、minijinja 这类第三方行为的地方，读的是本机 cargo registry 里的对应版本源码（wry 0.57.0、minijinja 2.24.0）。
- 第五阶段（11-28）同样只读代码，提交仍是 `225a9aa7`，没有行号漂移。那个会话里 Bash 可用，但只跑了 `grep` / `wc` / `find` 这类只读命令，没有跑构建与测试; 第三方行为核对的是 genai 0.6.5、tungstenite 0.28.0 / 0.29.0、axum 0.8.9、tonic 0.14.6 的源码。
- 批次 0 的修复（2026-11-28）不再是只读: 改了源码，运行了构建与测试。明细里写"修改前的复现"的，是在未修改的代码上实际跑出的失败; 在真实构建的 `slab-server` 上做过的对照和全量验证的数字见 3.3。没有在运行时验证过的: SBX-04（这台机器是 Windows）、HOST-01 的手动步骤、MB-01 在真机上的表现、RUN-08 与 RUN-12 在真实模型上的触发。
- 批次 1 的修复（2026-12-05）同样改了源码并跑了构建与测试。各条"修改前的失败"见明细各条目开头的"修复"一行（SEC-06 只到编译错误）; 全量验证的数字见 3.3。第三方行为核对的是本机 cargo registry 里的 tauri 2.12.1 源码（打包版 WebView 的来源）。没有在运行时验证过的: 真机上的移动助手、打包版桌面应用（明细第 5 节第 22 项）、浏览器里的 Swagger 与媒体预览（第 23、28 项）、SBX-01 在 Linux / macOS 与 Windows 提权路径上的表现。
- 批次 2 的修复（2026-12-05）同样改了源码并跑了构建与测试，但这一批跨三个平台，而这台机器只有 Windows。各条"修改前的失败"见明细各条目开头的"修复"一行: SBX-06 与 SBX-07 的新测试在修改前只到编译失败（新函数），SBX-03 里 Windows 提权路径的 DACL 与 macOS 关掉 `sandbox-exec` 的一侧没有留下修改前的失败记录，其余都是实际跑出的失败。运行时验证只覆盖 Windows 上不提权的路径，外加几段不依赖平台的纯逻辑（POL-03 的匹配、SBX-05 的网络策略、macOS 驱动在关掉 `sandbox-exec` 时选哪一档门禁、seatbelt profile 的文本）; Linux 与 macOS 的驱动代码只做了类型检查（以 `x86_64-unknown-linux-gnu`、`x86_64-apple-darwin` 为目标编译到元数据，各用一个故意写错的副本确认检查覆盖到了改动的文件），Windows 提权路径上的测试按要求完全没有跑。第三方行为核对的是本机 git（2.55）: `core.hooksPath` 指向空目录时 pre-commit 与 pre-push 都不运行并覆盖仓库自己的配置，`--no-textconv` 与 `--no-ext-diff` 生效; fsmonitor 钩子在本机没有被触发过。打包版桌面应用这次运行过（修复前与修复后各一次，见明细第 5 节第 22 项）。全量验证的数字见 3.3。没有在运行时验证过的: Linux 与 macOS 上的驱动（SBX-03、SBX-05、SBX-06 以及 macOS 关掉 `sandbox-exec` 时真正执行命令的那一段）、Windows 提权路径（SBX-03 的拒绝 ACE、SBX-07 的授予与收回、SBX-08 的环境合并）。
- 批次 3 的修复（2026-12-06）同样改了源码并跑了构建与测试。各条"修改前的失败"见明细各条目开头的"修复"一行: RUN-05 在运行时那一半的新测试在修改前只到编译失败（新的终止事件类型），其余都是实际跑出的失败。这一批第一次在真实构建的 `slab-server` 上对模型生命周期的几条做了修复前后的对照（两个构建、只用 Qwen2.5-0.5B、由脚本发起，范围见 3.3）: RUN-04、RUN-06、RUN-14 的修复前失败都复现了; **RUN-05 的修复前表现与审计写的不同**——读代码时推断的"旧引擎的会话被丢弃、流静默截断"没有发生，转发任务持着旧引擎的 `Arc`，旧上下文一直活到流结束。这一条按"已复现"的口径应当打折: 修复（拒绝这类加载）仍然消除了两个模型的上下文并存与关不掉的旧会话，但原先写的后果没有在运行时看到。第三方行为核对的是本机 cargo registry 里的 minijinja 2.24.0 与 genai 0.6.5 源码，以及随附的 llama.cpp 头文件（`vendor/llama/include/llama.h`）。没有在运行时验证过的: FE-01 在两个客户端界面上的表现、云模型的三条对真实厂商、RUN-15 的并发重载、RUN-02 的等锁超时、RUN-16 的真实模型文件。
- 批次 3 的后续修复（2026-12-06，明细第 5 节第 43–46 项）做法相同: 四条都先写了会失败的测试，其中第 43 项的两条红跑在真实的 llama.cpp 上，第 45 项的红跑是网关层面的行为失败（426 而不是 404）; 两个新函数的单测在修改前只到编译失败。四条都在真实构建的 `slab-server` 上做了修复前后的对照，修复前的表现与明细里写的一致（第 46 项的提示词实测 7168–7170 个 token，比原先估的 8.1k 小）。**收尾时抓到两处我自己留下的问题**: 第 45 项打红了 `test:server` 里的三条冒烟测试（提交那一条时只跑了 Rust 测试），第 43 项新加的 live 测试在整套 live 测试里串行跑会失败（llama.cpp的日志钩子随库的重新加载丢失）。两处都已修（`9d267b59`、`dfb3aa19`）。没有在运行时验证过的见 3.3。
- 批次 4 的修复（2026-12-07）做法相同: 四条都先写了会失败的测试，修改前的失败都是行为层面的（RUN-03、RUN-07、RUN-10 的接缝与测试是同一次提交加的; RUN-09 的错误文案那一条没有修改前的记录）。RUN-09 按用户的要求先复现再改: 修复前的构建上 `n_ctx_seq` 与 `n_ctx` 相等、整批 decode 失败都看到了。RUN-07、RUN-09、RUN-10 都在真实构建的 `slab-server` 上做了修复前后的对照（修复前是批次 3 后续修复的构建，修复后是最终代码; 只用 Qwen2.5-0.5B，运行时由脚本单独启动、指向临时目录，不经过真实的 app home）。第三方行为核对的是随附的 llama.cpp（b10159）的 `llama-kv-cache.cpp` 与 `mtmd.h` 的约定。没有在运行时验证过的: RUN-03（没有带 mmproj 的模型）、9B 一类模型的两个上限、多 worker 下每个上下文各自的记账、思考预算注入遇到共享检查的那一处。
- 批次 5 的修复（2026-12-13）做法相同: 五条都先写了会失败的测试，留下失败记录的都是行为层面的（SVC-02 的两条路由测试例外一半——留下记录的那一版按子串断言，提交的版本改成解析后比较，见明细该条; 用到新接口的测试没有修改前的记录）。运行时对照在真实构建的 `slab-server` 上做（修复前 `8106208d`，修复后 `4a24eade`; 审批由脚本化的模型输出驱动，运行时由脚本单独启动、指向临时目录，不经过真实的 app home）: POL-01、SVC-02、CFG-02 修复前的表现都复现了; MB-02 只看到了"等审批、没有在途输出"的一种情形，修复前后一致; RUN-01 按规则先做了观察，两个本地模型上都没有出现重复的 `call_id`，如实记下。这一批有两处是读代码时撞见的，没有改: 没有在途输出时 `thread/resume` 的"全量重放"其实漏掉线程的第一条事件（对补发没有影响），以及宿主读管理令牌的文件不跟着覆盖层走（明细第 5 节第 59 项）。只看了文本、没有实际去试的: `.slab/.gitignore` 的规则（没有在仓库里跑 `git status`）。没有在运行时验证过的: RUN-01 的前提与真实云模型、MB-02 在真机上与"有在途输出"时的补发、SVC-02 在真实桌面应用里（包括宿主读令牌的那份文件）、两端界面上的表现。
- 批次 6 的修复（2026-12-13）做法相同: 七条都先写了会失败的测试，留下失败记录的都是行为层面的（PLG-04 在 `slab-jsonrpc` 里的两条、PLG-05 宿主那一条、PLG-07 回调上限那一条，以及 HOST-03、HOST-04 里用到新函数与新签名的测试，没有修改前的记录）。运行时对照分两路: 五条运行时条目在真实构建的 sidecar 上做（修复前 `8eee27a1`），宿主那 300 秒的一半另经 `slab-server` 做; 两条桌面宿主条目在调试版桌面应用加 WebView2 的真机上做，用两个临时插件。**真机对照抓到两处第一个提交没做对的地方**: HOST-04 把 id 放进主机名之后，Tauri 不再把插件页面当作本地页面（五条命令全被拒）; HOST-03 的 `emit_to` 会送到所有没有指定 target 的监听器。两处都停下来问了用户，各补了一个提交（`9135e886`、`dcc8ec89`），补完重新构建再跑了一遍真机对照。**PLG-06 的触发场景要更正**: 条目写的"替换 `json.loads`"在修改前的构建上复现不出来（每次调用都清 `sys.modules`），换成替换 `builtins.__import__` 才复现。**我自己留下又改掉的一处**: HOST-03 补充提交里有一条脚本测试的期望值写错了，跑出来才改对（产品代码没有问题）。第三方行为核对的是本机 cargo registry 里的 tauri 2.12.1、tauri-utils 2.10.1、wry 0.57.0 与 urlpattern 0.6.0 源码（`emit_to` 对 `Any` 监听器的放行、Windows 上"本地页面"的判定、URLPattern 里主机名通配符的范围），其中 URLPattern 的匹配范围另用一个小程序对着真实地址跑过。没有在运行时验证过的: macOS 与 Linux 上的插件页面; 条目里 Python 那一段"各等满 300 秒、占满 16 个名额"的后半句; release 构建下 Python 的调用延迟; 真机上弹出文件选择框的 `plugin_pick_file`（只确认了能力放行，见 3.3）。

## 5. 已排除的线索

这些线索查过之后决定不收，写在这里免得以后再查一遍。每条的细节在明细第 4、5 节。

| 线索 | 为什么不收 |
|---|---|
| 策略引擎描述符的注册根与有效根不一致（原 POL-04） | 工具没有给出根时描述符会被线程的工作区回填，两个根一致；已撤销 |
| 宿主不重启崩溃的 slab-server | 代码属实，但这是恢复能力缺失而不是逻辑错误；作为 SEC-03 / RUN-11 的加固项处理 |
| 移动端没有问卷处理 | 功能没有移植，不是逻辑缺陷；修 MB-02 时一并考虑 |
| 运行时监管循环在命令通道关闭后不退出 | 此时不会再有控制命令到来，重启与关机信号照常生效 |
| 设置页同一字段的两次 PUT 并发在途 | 并发可能发生，但新草稿由快照比对保留，没有找到会出错的路径 |
| `/v1/plugins/rpc` 每连接串行且无逐条超时 | 与唯一的生产客户端一致，每次调用受 300 秒上限约束 |
| rollout 查看器假定轮次序号连续 | 下一轮序号取最大值加一，回滚后从回滚点续编，没有找到出现空洞的路径 |
| `ExecPolicy::from_sandbox_policy` | 没有调用方，是死代码 |
| `linux_allow_landlock_fallback` 的后果 | 就是 SBX-01 描述的那一种，已归入 |
| `is_oom_message` 命中偏宽 | 调用方另限定了状态码，只驱逐没有在途请求的模型，次数有上限；误判只多一次重试 |
| 插件注册表跟随符号链接 | 安装包解包只落普通文件，只有开发态目录受影响 |
| runtime-core 的三个全局控制命令 | 死路径 |
| 会话键忙的窗口 | app-core 有 5 次指数退避重试，窗口被兜住 |
| `snapshot.bin` 与 `sidecar.json` 写入错配 | 恢复时位置取自 sidecar，多出来的 KV 不会被用到 |
| unary 任务记录不删除 | 每次约百字节，量级太小 |
| 云模型的 HTTP trace 把完整请求体写进 info 日志（第五阶段） | 默认关闭（`server.cloud_http_trace`），显式打开才有 |
| `/responses` 能力探测会真的发一次请求 | 每个厂商每小时最多一次、几个 token，量级太小 |
| 设置页结构化编辑器的数字输入框会吞掉小数点和负号 | 现有的数组 / 对象型设置里没有小数或负数的叶子，目前踩不到; 以后加这类字段要先改它 |
| 移动端恢复默认期间继续输入 | 定时器回调捕获了文本，不会丢草稿，与桌面端的 UI-01 不同 |
| 每次云模型请求新建一个 reqwest 客户端 | 没有连接复用，是性能问题，不是逻辑缺陷 |
| genai 的 OpenAI streamer 只取每个分片里的第一个工具调用 | 第三方实现; 标准提供方每个分片只有一个，没有找到触发实例 |
| 运行时 gRPC 端点在 HTTP 传输下用固定端口 | 默认传输是 IPC，名字带父进程 pid; HTTP 传输下端口被占用时怎么处理没有看 |
| 运行时错误统一映射成 500 | busy / timeout / unavailable 与永久错误同为 500，只影响客户端的重试判断，没有找到因此出错的路径 |
| `auto` 上下文的 512 回退、审批投递的归属校验、文件工具的路径约束、工作区路由的鉴权、令牌比较、模型包完整性等 | 逐项检查过，实现是对的，清单见明细第 4 节 |

`is_allowed_navigation` 放行任意 `slab-plugin:` 地址这条没有排除，它并入了 [HOST-04](./logic-defect-scan-2026-11-27.md#host-04)。
