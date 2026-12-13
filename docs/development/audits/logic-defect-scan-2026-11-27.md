# 逻辑缺陷扫描审计 (Logic Defect Scan)

- **审计日期:** 2026-11-27
- **基线提交:** `e19ebdfb` (`main`)
- **第二阶段:** 同日续做于 `225a9aa7`，新增 20 条（SBX / PLG / DB / RUN / UI 前缀）。沙盒内核与插件运行时权限层基本读完，数据层、推理运行时与页面层只覆盖了一部分，详见第 6 节。
- **第三阶段:** 同日续做于同一提交，推理运行时主体读完，页面层与数据层各抽查了一部分，新增 13 条（RUN / UI / MB 前缀）。实际覆盖范围见第 6 节。
- **审计性质:** 只读代码审计。未改动任何源码，未运行构建或测试。
- **收尾复核（第四阶段）:** **最终复核于 `225a9aa7`**（与第二、三阶段是同一提交，其后没有新提交）。11-27 夜至 28 日完成对账与清算: Critical、High 与第三阶段 13 条逐个位置链接复核，其余条目复核主证据；第 5 节的待确认项与交接记忆里的未核实线索逐条定论；按上面的严重度口径统一重排。结果是 **59 条**: 撤销 1 条（POL-04），新增 7 条（SEC-06、HOST-04、PLG-08、PLG-09、RUN-14、RUN-15、RUN-16），上调 4 条（SEC-03、RUN-11 到 Critical，SBX-05、RUN-03 到 High）。面向修复的统一版本见[最终报告](logic-defect-scan-2026-11-27-final-report.md)，本文件保留为证据。
- **第五阶段:** 2026-11-28 续做于同一提交（仍是 `225a9aa7`），审查前四个阶段"只覆盖一部分"的区域里没读过的部分。做到哪里、新增了多少条见本行后面的更新与第 6 节的"第五阶段的实际覆盖"。目前已写入: 推理运行时与 Agent 服务层的尾巴（新增 5 条: RUN-17、RUN-18、RUN-19、RUN-20、SVC-03）; 页面层（新增 3 条: SEC-07、UI-03、UI-04，另有 5 条并入已有条目）; 数据层与媒体任务、网关与桌面宿主的小尾巴（新增 4 条: SEC-08、SVC-04、SVC-05、DB-03，另有 1 处并入 SEC-01）。**第五阶段到此收尾**: 页面层、数据层都只读完了一部分，媒体后端只做了扫描，没读的逐文件清单同样在第 6 节。
- **修复·批次 0（2026-11-28）:** 在分支 `fix/logic-defects-batch-0` 上修了批次 0 的 16 条（SEC-03、SEC-05、RUN-11、RUN-12、RUN-08、DB-01、DB-02、SBX-04、PLG-01、PLG-02、PLG-08、PLG-09、HOST-01、MB-01、CFG-01、EVT-01），经 PR #294 合入 `main`（合并提交 `3d5691a3`），各条的提交见条目开头的"修复"一行。这一轮不再只是读代码: 能写回归测试的条目都按"先写一个会失败的测试、再修到通过"来做，其中 HOST-01 没有留下修改前的失败记录; SEC-03 / SEC-05、RUN-11、DB-01 另在真实构建的 `slab-server` 上做了修复前后的对照。仍未能验证的只有 SBX-04 的运行时行为（这台机器是 Windows）。其余 55 条未修复。合入时带进去两样与修复无关的东西: 一是提交 `df9e8522`（提交说明是"Refactor code structure for improved readability and maintainability"，不是逐条修复的提交）里有本文件、最终报告、`docs/development/index.md` 和 `flutter/slab-mobile/pubspec.lock` 的改动，最后那个是 `flutter pub get` 在这台机器上的副产物; 二是合入时 `lint:rust` 是红的（批次 0 新增的测试代码触发 clippy），在之后的收尾提交里修掉，见第 6 节末尾。
- **修复·批次 1（2026-12-05）:** 在分支 `fix/logic-defects-batch-1` 上修了批次 1 的 8 条（SEC-02、SEC-07、SEC-01、SEC-06、HOST-02、SBX-01、POL-02、SEC-08），逐条的提交见条目开头的"修复"一行; 经 PR #295 合入 `main`（合并提交 `21eefc76`）。做法与批次 0 相同: 先写一个会失败的测试、再修到通过，每条修完都对涉及的 crate 跑 `cargo test` 与 clippy; SEC-06 的失败记录只到编译错误（新参数还不存在），没有行为层面的失败记录。全量验证的数字见最终报告 3.3 的"批次 1 的验证结果"。**合入时没有定的两件事**——打包版桌面应用的来源 `http://tauri.localhost` 不在 SEC-02 来源闸门的名单里（第 5 节第 22 项）; SBX-01 在 FullAccess 基线下即使平台沙盒不可用也照常执行命令——都在批次 2 里处理了，见下一行。
- **修复·批次 2（2026-12-05）:** 在分支 `fix/logic-defects-batch-2` 上修了批次 2 的 7 条（SBX-08、SBX-07、SBX-03、SBX-02、SBX-05、SBX-06、POL-03），另加批次 1 留下的三件尾巴: 提权沙盒的 spawn 标签（第 5 节第 30 项，`f0a93640`）、打包版桌面应用的来源（第 22 项，`014dee53`; 修之前在真实构建的打包版上复现了: 80 秒里 142 次来源拒绝，界面起不来; 修之后重新构建再跑一次，80 秒里 0 次，界面正常）、FullAccess 下用户显式要求的沙盒没有到位时不再退到直通（`f9ec020d`）。macOS 关掉 `sandbox-exec` 的一侧放在最后做（`7ce6c889`）。按用户的决定没有做的: SBX-03 的 bwrap 占位（第 5 节第 33 项）、Windows 提权路径在 FullAccess 下仍然断网（第 37 项）、界面上标注"未启用 OS 隔离"（第 38 项）。这台机器只有 Windows: 提权测试按用户的要求完全没有跑，Linux 与 macOS 的改动只做了类型检查（Linux 的目标本来就装着; macOS 的目标是这一轮为了类型检查用 `rustup target add x86_64-apple-darwin` 加的，可用 `rustup target remove` 撤掉）。全量验证的数字见最终报告 3.3 的"批次 2 的验证结果"。经 PR #296 合入 `main`（合并提交 `013da535`）。合入之后其余 40 条未修复，下一轮是批次 3（模型生命周期状态机）。
- **修复·批次 3（2026-12-06）:** 在分支 `fix/logic-defects-batch-3` 上（从 `013da535` 切出）修了批次 3 的 11 条（RUN-06、RUN-15、RUN-14、RUN-05、FE-01、RUN-17、RUN-18、RUN-20、RUN-02、RUN-04、RUN-16），逐条的提交见条目开头的"修复"一行。做法与前几批相同: 先写一个会失败的测试、再修到通过，每条修完都对涉及的 crate 跑 `cargo test` 与 clippy;红跑只到编译失败的只有 RUN-05 在运行时那一半的新测试（新的终止事件类型在修改前还不存在），其余各条都留下了行为层面的失败记录。运行时验证在真实构建的 `slab-server` 上做（修复前 `013da535`、修复后 `44e2819d`，只用 Qwen2.5-0.5B; 第二个模型是它经 slab 自己的量化接口得到的 Q4 副本，坏的 GGUF 是截断到 60% 的副本，放在临时目录里，用完删除）: RUN-04、RUN-06、RUN-14 修复前的失败都复现了，**RUN-05 修复前的表现与条目原先写的不一样**——流没有被掐断（两个模型的上下文并存、旧会话关不掉），详见条目; FE-01 只在服务端一侧看过，两个客户端界面上的表现没有验证（没有手机，桌面端也没有在界面上试）。云模型的三条（RUN-17、RUN-18、RUN-20）只对本地的假服务端验证，没有对真实厂商发过请求。全量验证的数字见最终报告 3.3 的"批次 3 的验证结果"。这一批发现、没有修的七件记在第 5 节第 40–46 项，其中 43–46 四条已在后续修复里处理（见下一行）。各条"修复"一行里标出的字面实现副作用，用户看过之后答复没有要改的。经 PR #297 合入 `main`（合并提交 `8d9fcd81`）。合入之后正式发现里其余 29 条未修复，下一轮是批次 4（会话 KV 复用）。
- **修复·批次 3 的后续（2026-12-06）:** 在分支 `fix/logic-defects-batch-3-followups` 上（从 `8d9fcd81` 切出）修了第 5 节里批次 3 留下的四条: 第 43 项量化结果判反（`c1afb05f`）、第 44 项本地聊天接口不加载也不核对请求的模型（`499c2881`）、第 45 项 harness 接受不存在的会话 id（`a5e8eaba`）、第 46 项提示词放不下时错误读不懂（`c3f2e492`）; 收尾时另有两个后续提交（`9d267b59` 冒烟测试先建会话、`dfb3aa19` 日志钩子每次加载库都装）。做法与前几批相同（先写一个会失败的测试、再修到通过），四条都有行为层面的失败记录——第 43 项的两条红跑用的是真实的 llama.cpp;另有两个新函数的单测在修改前只到编译失败。四条都在真实构建的 `slab-server` 上做了修复前后的对照（修复前 `44e2819d`，修复后在最终代码 `dfb3aa19` 的构建上又跑了一遍，结果相同; 只用 Qwen2.5-0.5B 与它经量化接口得到的 Q4 副本），修复前的表现都复现了，修复后的表现见各项末尾的"已处理"。按字面实现带来的副作用单独写在各项里，其中第 44、45 项的几处还需要用户确认。全量验证的数字见最终报告 3.3 的"批次 3 后续修复的验证结果"。这一轮顺带发现、没有修的四件记在第 5 节第 47–50 项。经 PR #298 合入 `main`（合并提交 `1167b828`）。
- **修复·批次 4（2026-12-07）:** 在分支 `fix/logic-defects-batch-4` 上（从 `1167b828` 切出）修了批次 4 的 4 条（RUN-03、RUN-07、RUN-09、RUN-10），逐条的提交见条目开头的"修复"一行。做法与前几批相同（先写一个会失败的测试、再修到通过），四条都有行为层面的失败记录; RUN-03 的接缝与测试是同一次提交加的（旧代码里没有可以注入的地方），RUN-09 的错误文案那一条没有修改前的记录。运行时验证在真实构建上做: 修复前用批次 3 后续修复的构建 `dfb3aa19`（与 `1167b828` 只差两份审计文档），修复后用最终代码 `e0a219fc` 的构建; 只用 Qwen2.5-0.5B，运行时由脚本单独启动、指向临时目录里的 kv-cache，不经过真实的 app home。RUN-07、RUN-09、RUN-10 修复前的表现都复现了，修复后的表现见各条;**RUN-03 没有在真实的多模态模型上验证**（这台机器没有带 mmproj 的模型，按用户的决定只做了单元测试）。全量验证的数字见最终报告 3.3 的"批次 4 的验证结果"。这一轮顺带发现、没有修的六件记在第 5 节第 51–56 项。各条"修复"一行里标出的字面实现行为与两个常量（内存 1 GiB、磁盘 8 GiB）还需要用户确认。经 PR #299 合入 `main`（合并提交 `8106208d`）; 这两个常量与各条标出的字面实现行为，用户合入时没有在 PR 上表态。
- **修复·批次 5（2026-12-13）:** 在分支 `fix/logic-defects-batch-5` 上（从 `8106208d` 切出）修了批次 5 的 5 条（POL-01、SVC-02、CFG-02、RUN-01、MB-02），经 PR #300 合入 `main`（合并提交 `8eee27a1`），逐条的提交见条目开头的"修复"一行。做法与前几批相同（先写一个会失败的测试、再修到通过），五条都有行为层面的失败记录（用到新接口的那些测试没有修改前的记录，逐条见各条目）。运行时验证在真实构建上做: 修复前用 `8106208d` 的构建，修复后用最终代码 `4a24eade` 的构建; 审批由脚本化的模型输出驱动，RUN-01 的观察另用 Qwen2.5-0.5B 与 Qwen3.5-9B，运行时由脚本单独启动、指向临时目录里的 kv-cache，不经过真实的 app home。POL-01、SVC-02、CFG-02 修复前的表现都复现了，修复后的表现见各条;**MB-02 在真实构建上只看了"等审批、没有在途输出"这一种情形**——修复前后第二条连接都收到了审批通知、都能批准（修复前靠的是全量重放的副作用），"有在途输出"的那一种用脚本化的夹具构造不出来，只有单元测试，移动端也只有 Dart 单元测试;**RUN-01 的前提在两个本地模型上都没有出现**（0.5B 不调工具，9B 调工具但不写 `call_id`），修复建立在读代码与脚本化输出的测试上。全量验证的数字见最终报告 3.3 的"批次 5 的验证结果"（`test:e2e:core` 在最终代码上 13 过 1 败，败的那一条是真模型没照抄命令的偶发，单独重跑通过）。这一轮顺带发现、没有修的八件记在第 5 节第 57–64 项。各条"修复"一行里标出的字面实现副作用还需要用户确认，其中两处是行为变化（工作区里批准的 allow 从此排在 `default.rules` 手写的 block 前面; 覆盖层模式下切走工作区后，上一个工作区里改过的设置不再生效），另有一处是桌面宿主读管理令牌的文件与服务端不再一致（第 5 节第 59 项）。
- **修复·批次 6（2026-12-13）:** 在分支 `fix/logic-defects-batch-6` 上（从 `8eee27a1` 切出）修了批次 6 的 7 条（PLG-03、PLG-04、PLG-05、PLG-06、PLG-07、HOST-03、HOST-04），逐条的提交见条目开头的"修复"一行。做法与前几批相同（先写一个会失败的测试、再修到通过），七条都有行为层面的失败记录（用到新接口的那些测试没有修改前的记录，逐条见各条目）。运行时验证分两路: 五条运行时条目（PLG-03 到 PLG-07）在真实构建的 sidecar 上做修复前后的对照，修复前用 `8eee27a1` 的构建，宿主那一半另经 `slab-server` 做了一次 300 秒的对照; 两条桌面宿主条目（HOST-03、HOST-04）在调试版桌面应用加 WebView2 的真机上做，用两个临时插件 `probe-a`、`probe_b`，设置、插件目录与 WebView2 的用户数据目录都指到临时目录，不碰真实的 app home 与仓库的 `plugins/`。**真机对照抓到两处第一个提交没做对的地方，各补了一个提交:** HOST-04 把 id 放进主机名之后，Tauri 在 Windows 上不再把插件页面当作本地页面，页面失去了全部命令（`9135e886`）; HOST-03 的 `emit_to` 拦不住别的插件收事件（`dcc8ec89`）。两处的改法都是问过用户之后定的。PLG-03 的 OS 级隔离与 PLG-07 的 (a)（宿主签发文件 grant）只改了文档，留作待定设计。全量验证的数字见最终报告 3.3 的"批次 6 的验证结果"。这一轮顺带发现、没有修的十件记在第 5 节第 65–74 项（第 65 项在收尾之后应用户的要求补上了，`c1b44447`）。各条"修复"一行里标出的字面实现副作用还需要用户确认，其中几处是行为变化（Python 每次调用起一个进程; 同一个插件的回调不再保证顺序; `Slab.api.request` 的上限从 60 秒降到 25 秒; 插件事件改经 SDK 派发的 DOM 事件; 旧地址下的插件存储读不到了; `localhost` 这类形状的 id 不再挂载）。
- **收录标准:** 只收录**能在当前代码中指出确切触发条件与错误后果**的逻辑缺陷。风格、命名、缺文档、缺测试、重构建议一律不收。每条给出 `file:line` 证据、核查过的调用方/守卫、以及置信度。
- **置信度含义:** `CONFIRMED` = 路径上每一行都已读过且结论确定；`PLAUSIBLE` = 有强证据但有一环未证实（会指明是哪一环）。所有结论都来自读代码，**没有一条在运行时复现过**（批次 0 修复的 16 条、批次 1 修复的 8 条、批次 2 修复的 7 条、批次 3 修复的 11 条、批次 3 后续修复的第 5 节第 43–46 项、批次 4 修复的 4 条（RUN-03 除外，它只在单元测试里验证过）、批次 5 修复的 5 条（RUN-01 与 MB-02 除外，这两条只在单元测试里验证过）与批次 6 修复的 7 条（PLG-07 的 (a) 除外，那一条只改了文档）除外，哪些在运行时验证过、怎么验证的、哪些没有验证到，见各条目开头的"修复"一行）。
- **严重度口径:** Critical = 安全边界绕过、数据丢失 / 损坏、核心路径崩溃或挂死；High = 常见路径行为错误且无绕过方式；Medium = 边界情况行为错误或功能降级；Low = 轻微。

---

## 1. 执行摘要

共 **71 条**：Critical 4、High 12、Medium 29、Low 26（第五阶段收尾后的数字；收尾复核后为 59 条，Critical 4、High 10、Medium 26、Low 19；复核前为 53 条，Critical 2、High 9、Medium 28、Low 14）。其中第一阶段 20 条（Critical 1、High 4、Medium 9、Low 6），第二阶段新增 20 条（Critical 1、High 5、Medium 9、Low 5），第三阶段新增 13 条（Medium 10、Low 3；推理运行时 11 条，页面层与移动端各 1 条），括号里是各阶段当时的数字，严重度的变动见下面的"收尾复核后的变化"；各条的归属见第 6 节。

**批次 0 修复（2026-11-28）:** 上面 71 条里的 16 条已修复——Critical 2 条（SEC-03、RUN-11）、High 3 条（SBX-04、PLG-01、PLG-02）、Medium 7 条（SEC-05、RUN-12、RUN-08、DB-01、HOST-01、MB-01、CFG-01）、Low 4 条（DB-02、PLG-08、PLG-09、EVT-01）。其余 55 条未修复: Critical 2 条（SEC-02、SBX-01）、High 9 条、Medium 22 条、Low 22 条。

**批次 1 修复（2026-12-05）:** 上面 71 条里再有 8 条已修复——Critical 2 条（SEC-02、SBX-01）、High 3 条（SEC-01、SEC-07、SEC-08）、Medium 2 条（SEC-06、POL-02）、Low 1 条（HOST-02）。至此已修复 24 条，其余 47 条未修复: Critical 0、High 6、Medium 20、Low 21。批次 1 留的两处（SEC-02 的来源名单里没有打包版桌面应用的来源，第 5 节第 22 项; SBX-01 在 FullAccess 基线下即使平台沙盒不可用也照常执行命令）已在批次 2 处理。

**批次 2 修复（2026-12-05）:** 上面 71 条里再有 7 条已修复——High 3 条（SBX-02、SBX-03、SBX-05）、Medium 3 条（SBX-06、SBX-07、POL-03）、Low 1 条（SBX-08）。其中 SBX-03 的 bwrap 占位、SBX-05 在 Windows 提权路径上的网络，按用户的决定这一轮没有做，写在各条的"修复"一行里。至此已修复 31 条，其余 40 条未修复: High 3、Medium 17、Low 20。

**批次 3 修复（2026-12-06）:** 上面 71 条里再有 11 条已修复——High 1 条（FE-01）、Medium 5 条（RUN-04、RUN-05、RUN-06、RUN-17、RUN-18）、Low 5 条（RUN-02、RUN-14、RUN-15、RUN-16、RUN-20）。至此已修复 42 条，其余 29 条未修复: High 2、Medium 12、Low 15。RUN-05 修复前在真实构建上的表现与条目原先写的不同（流没有被掐断），见该条的"修复"一行。批次 3 合入之后（PR #297，合并提交 `8d9fcd81`），另在分支 `fix/logic-defects-batch-3-followups` 上修了第 5 节的第 43–46 项（经 PR #298 合入 `main`，合并提交 `1167b828`）; 它们不在上面 71 条里，这两个数字不变。

**批次 4 修复（2026-12-07）:** 上面 71 条里再有 4 条已修复——High 1 条（RUN-03）、Medium 1 条（RUN-09）、Low 2 条（RUN-07、RUN-10）。至此已修复 46 条，其余 25 条未修复: High 1、Medium 11、Low 13。RUN-03 只在单元测试里验证过，见该条的"修复"一行。

**批次 5 修复（2026-12-13）:** 上面 71 条里再有 5 条已修复——High 1 条（POL-01）、Medium 4 条（SVC-02、CFG-02、RUN-01、MB-02）。至此已修复 51 条，其余 20 条未修复: High 0、Medium 7、Low 13。RUN-01 的前提与 MB-02 在真机上的表现没有在运行时看过，见各条的"修复"一行。

**批次 6 修复（2026-12-13）:** 上面 71 条里再有 7 条已修复——Medium 4 条（PLG-03、PLG-04、PLG-05、PLG-06）、Low 3 条（PLG-07、HOST-03、HOST-04）。至此已修复 58 条，其余 13 条未修复: High 0、Medium 3、Low 10。PLG-07 的 (a)（宿主签发文件 grant）与 PLG-03 的 OS 级隔离只是写进了文档、留作待定设计; HOST-03、HOST-04 各有一个真机对照之后补的提交，见各条的"修复"一行。

三个阶段各自认定的最需要先处理的事项如下，按发现时的顺序与严重度列出（第 2 条为第二阶段新增，其余沿自第一阶段）；收尾复核后的统一处理顺序见第 7 节与最终报告:

1. **任意网页可劫持本机的 Agent 与工作区终端**（SEC-02）。所有 WebSocket 入口都不校验 `Origin`，HTTP 不校验 `Host`。默认的"回环 + 无令牌"配置下，用户浏览恶意页面时，该页面可以直接连上工作区终端拿到用户权限的 shell，也可以驱动 Agent 并自行批准工具调用。
2. **沙盒的 fail-closed 闸门实际是 fail-open**（SBX-01，第二阶段）。闸门用 `None` 表示"shell 应被挡住"，但 shell / verify / git 工具都把 `None` 当成"不隔离直接执行"。不带目录启动、关闭工作区、Linux 没有可用机制、Windows 提权被拒，这四种情况下命令都以服务进程的完整权限运行，连词法门禁都不经过。
3. **管理令牌只保护 4 个路由组**（SEC-01）。配置了令牌、绑定到 `0.0.0.0` 之后，插件安装/删除、模型删除/下载、LSP 进程拉起、会话历史读取、ffmpeg 任意路径读写等 13 组路由仍然不鉴权。
4. **trace 中间件把每个请求体无上限读入内存**（SEC-03）。对任意路径（包括 404）发一个超大请求体即可让服务进程内存耗尽，无需鉴权。
5. **"仅在此工作区始终允许"的审批规则实际跨工作区生效**，且界面打开的工作区在重启后根本不加载自己的规则（POL-01）。
6. **`turn/start` 的 30 秒客户端超时与服务端"先下载并加载完模型再应答"冲突**（FE-01）。选一个未下载的模型直接发送，界面会报超时并丢弃这一轮，而服务端随后照常跑完。

这五条有一个共同点：两端各自的假设在另一端不成立（令牌"保护管理端点" vs 哪些算管理端点；CORS 存在 vs WS 不受 CORS 约束；请求体上限 vs 上限生效的时机；规则按工作区分片 vs 引擎无工作区维度；RPC 应答时机 vs 客户端超时）。跨层的契约值得专门过一遍。
第二阶段新增的 20 条里，除 SBX-01 之外优先级最高的是: **Windows 默认配置的沙盒没有 OS 隔离，只读基线下仍能删除 / 移动文件**（SBX-02）；**`.git` 的只读保护在 Windows 与 Landlock 回退上不成立，在 bwrap 上只对已存在的目录成立，经 git hook 可以在沙盒外执行代码**（SBX-03）；**安装带 `package.json` 的插件即以用户权限执行 `bun install`**（PLG-01）；**插件 `fetch` 的主机白名单可被重定向绕过**（PLG-02）。这几条同属一个模式: 一层的承诺由另一层实现，而实现并不知道这个承诺——闸门的 `None`、README 的"已阻断"、只查首个 URL 的授权、清单里的 `protected_path_names`，到了下一层都没有对应的执行。
第三阶段新增的 13 条里，优先级最高的是: **发过图片的会话之后每次调用都失败**（RUN-03）；**加载 / 切换模型会掐断进行中的生成，且被当成正常完成**（RUN-05）；**切换失败后原模型仍被记为"已加载"，此后每一轮都失败**（RUN-06）；**量化超过 5 分钟被判失败而运行时照常跑完，期间聊天全部超时**（RUN-04）。RUN-04 与 FE-01 是同一种错配——一层的超时先于另一层的完成；RUN-05 / RUN-06 是另一种: 运行时的状态已经变了，上一层的记录没有跟着失败路径更新，之后所有判断都建立在这份过期的记录上。另有一条与它们类别不同、但一个请求就能触发的: **本地结构化输出的 schema 编译器没有复杂度上限，几十字节的请求能让服务进程栈溢出退出**（RUN-11）。页面层与移动端各有一条 Medium: **工作区文件监听断一次就不再恢复，之后的磁盘变化不再同步到编辑器**（UI-02）；**移动端重连后待审批的请求消失，最后被超时拒绝**（MB-02）。

**收尾复核后的变化（2026-11-27 夜至 11-28）:**

1. **撤销 1 条。** [POL-04](#pol-04)（描述符的注册根与有效根不一致）不成立: 工具没有给出根时，[`turn_tool_call.rs:1081-1090`](../../../crates/slab-agent/src/turn_tool_call.rs#L1081-L1090) 会用线程的工作区回填描述符，执行侧回退到的也是同一个根。详见条目内的撤销说明。
2. **新增 7 条。** 都来自第 5 节的待确认项与交接线索，靠读代码定论: **不鉴权的 `/v1/chat/completions` 可以让服务端读出本机任意图片**（[SEC-06](#sec-06)，Medium）；**所有插件页面同源、存储互通**（[HOST-04](#host-04)）；**插件安装来源不受约束**（[PLG-08](#plg-08)）；**插件响应的 1MB 上限在整体读入之后才检查**（[PLG-09](#plg-09)）；**空闲卸载进行期间到达的请求会失败**（[RUN-14](#run-14)）；**自动重载没有单飞保护**（[RUN-15](#run-15)）；**模型自带的 chat template 同步渲染且没有步数上限**（[RUN-16](#run-16)）。后六条为 Low。
3. **上调 4 条。** [SEC-03](#sec-03) 与 [RUN-11](#run-11) 到 Critical: 两者都是一个未鉴权请求就能让整个 slab-server 不可用，按口径属于"核心路径崩溃或挂死"。[SBX-05](#sbx-05) 与 [RUN-03](#run-03) 到 High: 前者在 Linux / macOS 上让 FullAccess 也断网且无配置可放行，后者让发过图片的会话之后每次调用都失败，都是"常见路径行为错误且无绕过方式"。
4. **行号修正。** `e19ebdfb..225a9aa7` 之间改动过的文件里有 5 处漂移（[FE-01](#fe-01) 的 4 个链接、[SVC-01](#svc-01) 的 1 个），已改准；[SBX-01](#sbx-01) 的一处措辞改准（Windows 上回退路径带一个仅用于树杀的 Job Object）。

复核之后最该先处理的八件事，按顺序是: 网关的来源与鉴权校验（SEC-02、SEC-01，连带 SEC-06）；两个"一个请求打挂服务"的点（SEC-03、RUN-11）；沙盒闸门（SBX-01，与 POL-02 一起）；多模态多轮对话（RUN-03）；模型加载路径（RUN-05、RUN-06、FE-01）；工作区级审批规则与设置覆盖层（POL-01、SVC-02）；沙盒在各平台的落实（SBX-03、SBX-04、SBX-05）；插件安装脚本与 fetch 重定向（PLG-01、PLG-02）。分组、批次与验证方法见[最终报告](logic-defect-scan-2026-11-27-final-report.md)。

**第五阶段新增（2026-11-28，按块追加）:**

- **推理运行时与 Agent 服务层的尾巴**（5 条）: 优先级最高的是 **云模型的流在终止事件之前断开时被当成正常完成**（RUN-17）——截断的回答入库，进行到一半的工具调用整个消失; **云模型调用没有任何超时**（RUN-18）——压缩摘要这条路径还不在取消的保护之内，连接卡住后这一轮无法结束。另有 GBNF 语法有误时静默退回无约束采样（RUN-19）、改了云厂商地址后一小时内沿用旧的探测结论（RUN-20），以及 `/v1/agents/responses` 的三处小缺口（SVC-03）。
- **页面层**（3 条新增，5 条并入已有条目）: 最重要的是 **管理令牌对官方客户端不可用**（[SEC-07](#sec-07)，High）——桌面 / 网页端的 REST 从不带 `Authorization`，所有 WebSocket 也带不了，配置令牌之后助手、设置、工作区全部 401; 移动端的 REST 带令牌但 harness WebSocket 不带，而不配令牌绑定到局域网地址时四个鉴权路由组又对所有客户端 401，真机上的移动助手在两种配置下都连不上。另有 **助手输入框接受任意类型的附件，但只有图片会发给模型**（[UI-03](#ui-03)）和两条页面状态问题（[UI-04](#ui-04)）。并入已有条目的五处: CFG-01（两个官方客户端对 `providers.registry` 用的是表单，触发形态要改）、PLG-08（更新流程从不带哈希）、SEC-04（2MB 上限同样卡住图生图 / 图生视频的参考图）、SEC-06（`/v1/audio/transcriptions` 的 `path` 是同一类问题）、FE-01（移动端 REST 的模型加载 / 切换也是 30 秒超时）。
- **数据层与媒体任务、网关与桌面宿主的小尾巴**（4 条新增，1 条并入）: 最重要的是 **工作区页面打开文件时，内置的原生语言服务器优先从被打开仓库的 `node_modules/.bin` 解析并直接执行**（[SEC-08](#sec-08)，High）——没有信任提示，不经沙盒，继承服务进程的环境。另有 **setup 的 provision 没有单飞保护，缓存的 CAB 只看文件在不在，损坏后不会重新下载**（[SVC-04](#svc-04)），以及两条 Low: [SVC-05](#svc-05)（自动激活的云模型行上的修改会被下一次读取回滚）、[DB-03](#db-03)（媒体任务的取消只是标记; 视频的宽高不校验偶数）。并入 [SEC-01](#sec-01) 的一处: `/v1/subtitles/render` 不鉴权，写入路径与内容由请求决定。

## 2. 发现一览

| ID | 严重度 | 标题 | 区域 |
|---|---|---|---|
| [SEC-02](#sec-02) | **Critical** | WS 升级不校验 Origin、HTTP 不校验 Host（已修复 `930c9729`；打包版桌面应用的来源 `014dee53`，见第 5 节第 22 项） | 网关 |
| [SEC-01](#sec-01) | **High** | 管理令牌鉴权只覆盖 4 个路由组（已修复 `024ac5bb`） | 网关 |
| [SEC-03](#sec-03) | **Critical** | trace 中间件无上限缓冲请求体与响应体（已修复 `67818956`） | 网关 |
| [POL-01](#pol-01) | **High** | 工作区级审批规则跨工作区生效，重启后不加载（已修复 `23e3adb2`） | 权限引擎 |
| [FE-01](#fe-01) | **High** | 30 秒统一请求超时与两个长耗时 RPC 冲突（已修复 `c971fbfa`；界面表现未在真机验证） | 前端 / 移动端 |
| [POL-02](#pol-02) | Medium | "替我审批"的 Shell 自动放行依赖可绕过的黑名单（已修复 `7d3621cb`） | 权限引擎 |
| [POL-03](#pol-03) | Medium | 非 Shell 类别的前缀规则没有分隔符边界（已修复 `d97d0e4d`） | 权限引擎 |
| [HOST-01](#host-01) | Medium | 插件 RPC 客户端：全局锁跨越整个请求、死连接不重置（已修复 `f2da2112`） | 桌面宿主 |
| [CFG-01](#cfg-01) | Medium | 密钥占位符按数组下标回填到新条目（已修复 `3e46570d`） | 配置 |
| [CFG-02](#cfg-02) | Medium | 覆盖层模式下密钥写入项目目录且无 git 忽略规则（已修复 `ff302df3`） | 配置 |
| [SVC-02](#svc-02) | Medium | 运行期切换工作区不切换设置覆盖层（已修复 `a13bb1b5`） | 配置 / 工作区 |
| [SEC-04](#sec-04) | Medium | 导入端点的 1GB / 10GB 上限不可达；zip 解包无上限 | 网关 |
| [SEC-05](#sec-05) | Medium | JSON 请求体进 info 日志，密钥脱敏失效（已修复 `67818956`） | 网关 |
| [SEC-06](#sec-06) | Medium | `image_url` 接受服务端本地路径，不鉴权的 `/v1/chat/completions` 可让服务端读出本机图片（已修复 `c0da0169`） | 网关 / 本地推理 |
| [SEC-07](#sec-07) | **High** | 管理令牌对官方客户端不可用：REST 不带令牌、WebSocket 带不了；真机上的移动助手两种配置都连不上（已修复 `0264517a`；真机未验证） | 网关 / 页面层 / 移动端 |
| [SEC-08](#sec-08) | **High** | 工作区打开文件时，原生语言服务器优先从被打开仓库的 `node_modules/.bin` 解析并直接执行（已修复 `703663f4`） | 数据层 / 工作区 LSP |
| [MB-01](#mb-01) | Medium | 移动端重连循环在拨号超时后终止（已修复 `922bb937`） | 移动端 |
| [POL-04](#pol-04) | 已撤销 | （收尾复核后撤销，不计入）策略描述符携带的根与实际执行根不一致 | 权限引擎 |
| [AGT-01](#agt-01) | Low | `shutdown` 在收尾窗口脱钩运行任务 | Agent 核心 |
| [HOST-02](#host-02) | Low | 插件 CSP 对"本地 API"的判定可被回环域名绕过（已修复 `edd3b20a`） | 桌面宿主 |
| [HOST-03](#host-03) | Low | 插件事件全局广播（已修复 `22ad2ac5` `dcc8ec89`） | 桌面宿主 |
| [HOST-04](#host-04) | Low | 所有插件页面共享同一 origin，存储互通且可互相导航（已修复 `512104e6` `9135e886`） | 桌面宿主 |
| [EVT-01](#evt-01) | Low | 事件中心每线程通道永不回收（已修复 `838c0c0e`） | Agent 基础设施 |
| [SVC-01](#svc-01) | Low | 汇总：`recent` 恒空、归档线程无法列出、监听线程滞留 | 网关 |
| [SBX-01](#sbx-01) | **Critical** | 沙盒 fail-closed 闸门实际 fail-open：驱动为 `None` 时回退到 `PassThroughDriver`（已修复 `12ad744b`） | 沙盒内核 |
| [SBX-02](#sbx-02) | **High** | Windows 默认只有 Job Object + 词法门禁；ReadOnly 拦不住删除 / 移动 / 复制（已修复 `88527410`） | 沙盒内核 |
| [SBX-03](#sbx-03) | **High** | `.git` / `.slab` / `.agents` 只读保护只有 macOS 强制；git hook 可在沙盒外执行（已修复 `b92a8aeb` `e746471b` `cfec9221`；bwrap 占位这一轮不做，见条目） | 沙盒内核 |
| [SBX-04](#sbx-04) | **High** | Landlock 回退把 ReadOnly 当 WorkspaceWrite，只读基线下工作区可写（已修复 `df9e8522`，运行时行为待 Linux 验证） | 沙盒内核 |
| [SBX-05](#sbx-05) | **High** | 网络写死 Blocked：FullAccess 在 Linux / macOS 仍断网；`http://` 子串误伤（已修复 `3a524bd0`；Windows 提权路径仍断网，见条目） | 沙盒内核 |
| [SBX-06](#sbx-06) | Medium | Linux 执行器选择只探测 bwrap 是否存在，命名空间不可用时不回退（已修复 `a9a00104`，运行时行为待 Linux 验证） | 沙盒内核 |
| [SBX-07](#sbx-07) | Medium | Windows 提权沙盒写授权跨工作区累积且永不回收（已修复 `19f7411f` `7d39580f`，提权路径未实测） | 沙盒内核 |
| [SBX-08](#sbx-08) | Low | Windows 提权路径把 shell 的 `env` 变成整体替换（已修复 `bd371b58`，提权路径未实测） | 沙盒内核 |
| [PLG-01](#plg-01) | **High** | 安装带 `package.json` 的插件即以用户权限执行 `bun install`（已修复 `135b6a69`） | 插件运行时 |
| [PLG-02](#plg-02) | **High** | JS 插件 `fetch` 的主机白名单与本地 API 禁令可被重定向绕过（已修复 `96d50c28`） | 插件运行时 |
| [PLG-03](#plg-03) | Medium | Python 沙盒是审计钩子黑名单，漏掉进程执行与文件变更；清单权限不读（已修复 `0d558507`） | 插件运行时 |
| [PLG-04](#plg-04) | Medium | 插件可向 stdout 写伪造的 JSON-RPC 帧，冒充其它调用的应答（已修复 `8e46a1f4`） | 插件运行时 |
| [PLG-05](#plg-05) | Medium | 执行超时拦不住同步死循环；Python 一次卡死拖垮全部调用（已修复 `19a9ab83` `ef018105`） | 插件运行时 |
| [PLG-06](#plg-06) | Medium | 所有 Python 插件共用一个解释器，可互相读取 / 篡改入参与返回值（已修复 `19a9ab83`） | 插件运行时 |
| [PLG-07](#plg-07) | Low | 汇总：文件权限永不生效、`allowHosts` 带端口条目失效、回调串行、超时上限不一致（已修复 `bc729295`; (a) 只改了文档，见条目） | 插件运行时 |
| [PLG-08](#plg-08) | Low | `/v1/plugins/install` 的 `packageUrl` 不受约束：接受 `file://`、本地与 UNC 路径，下载无体积上限（已修复 `5f19df8a`） | 插件运行时 |
| [PLG-09](#plg-09) | Low | 插件 `fetch` 与 `Slab.api.request` 的 1MB 响应上限在整体读入之后才检查（已修复 `d4ff2601`） | 插件运行时 |
| [DB-01](#db-01) | Medium | 运行中任务只在优雅关机后才标记中断；被杀后永久 running，同一模型无法再下载（已修复 `626f43ec`） | 仓储 / 任务 |
| [DB-02](#db-02) | Low | `cancel_task` 检查与写入不原子，会覆盖已完成的任务并清空结果（已修复 `504293fb`） | 仓储 / 任务 |
| [RUN-01](#run-01) | Medium | 审批表与已应答集合以模型给的 `call_id` 为键，模型重复 id 时会串（已修复 `bfe5ecab`，前提没有在真实模型上出现） | 推理 / Agent |
| [RUN-02](#run-02) | Low | 推理租约拿到名额后无限期等管理读锁，超时只约束前半步（已修复 `a6cf613d`） | 推理运行时 |
| [UI-01](#ui-01) | Low | 设置页"恢复默认"期间输入的新草稿被静默丢弃 | 页面层 |
| [UI-02](#ui-02) | Medium | 工作区文件监听断一次就不再恢复，之后的磁盘变化不再同步到编辑器 | 页面层 |
| [RUN-03](#run-03) | **High** | 发过图片的会话，之后每次调用都因 marker 数与 bitmap 数不等而失败（已修复 `b7bf8a4c`; 没有在真实的多模态模型上验证） | 推理运行时 |
| [RUN-04](#run-04) | Medium | 量化超过 5 分钟被判失败而运行时照常跑完；期间同一后端的聊天全部超时（已修复 `1a41b1ce`） | 推理运行时 |
| [RUN-05](#run-05) | Medium | 加载 / 切换模型掐断进行中的生成，流被当成正常完成（已修复 `450c2bda`；修复前在真实构建上流没有被掐断，见条目） | 推理运行时 / 模型加载 |
| [RUN-06](#run-06) | Medium | 切换模型失败后原模型已被卸载，app-core 仍记为"已加载"（已修复 `cb01f34b`） | 模型加载 |
| [RUN-07](#run-07) | Low | 流式生成命中 stop 序列后，会话快照必然提交失败（已修复 `1b64733a`） | 推理运行时 |
| [RUN-08](#run-08) | Medium | 快照恢复失败后既不回退也不清除，同一会话此后每次调用都重复失败（已修复 `519c8af0`） | 推理运行时 |
| [RUN-09](#run-09) | Medium | 并发会话共用一份 n_ctx，容量检查按单会话算，超限时一起报错（已修复 `28f952ee`） | 推理运行时 |
| [RUN-10](#run-10) | Low | 会话 KV 快照在内存里没有上限，磁盘上只按个数限量（已修复 `e0a219fc`） | 推理运行时 |
| [RUN-11](#run-11) | **Critical** | schema → GBNF 编译器没有复杂度上限，小请求即可让服务进程栈溢出退出（已修复 `5fc37c08`） | 推理运行时 / 网关 |
| [RUN-12](#run-12) | Medium | 本地流式补全遇到含非 ASCII 字符的 stop 序列会 panic（已修复 `13ab0954`） | 推理运行时 |
| [RUN-13](#run-13) | Low | 带会话 id 的 chat completions：重试与续写在历史里留下重复消息 | 推理 / Agent |
| [RUN-14](#run-14) | Low | 空闲卸载在检查之后不再复核，卸载期间到达的请求以 `ModelNotLoaded` 失败（已修复 `ff9e47de`） | 模型加载 |
| [RUN-15](#run-15) | Low | 自动重载没有单飞保护，并发请求各加载一遍，第二次会掐断第一次（已修复 `bb68ccd5`） | 模型加载 |
| [RUN-16](#run-16) | Low | 模型自带的 chat template 在请求路径里同步渲染，没有步数上限（已修复 `44e2819d`） | 推理运行时 |
| [MB-02](#mb-02) | Medium | 移动端重连后待审批的请求消失，最后被超时拒绝（已修复 `4a24eade`，真机未验证） | 移动端 |
| [RUN-17](#run-17) | Medium | 云模型的流在终止事件之前断开时被当成正常完成（已修复 `36c852ff` `e9048dc2`，未对真实厂商验证） | 推理运行时 / 云模型 |
| [RUN-18](#run-18) | Medium | 云模型调用没有任何超时；压缩摘要路径卡住后无法中断（已修复 `40cbe26a`，未对真实厂商验证） | 推理运行时 / 云模型 |
| [RUN-19](#run-19) | Low | GBNF 语法有误时静默退回无约束采样 | 推理运行时 |
| [RUN-20](#run-20) | Low | `/responses` 探测缓存只按厂商 id 记，改了 `api_base` 后一小时内不自愈（已修复 `8fcdfdb4`，未对真实厂商验证） | 推理运行时 / 云模型 |
| [SVC-03](#svc-03) | Low | 汇总：`/responses` 恢复时合并整条链、恢复事件恒为 completed、流式用量恒为零 | 网关 |
| [UI-03](#ui-03) | Low | 助手输入框接受任意类型的附件，但只有图片会发给模型；附件没有体积上限 | 页面层 |
| [UI-04](#ui-04) | Low | 汇总：hub 页下载跟踪 30 分钟就判超时、一次轮询失败就判失败；新建对话时工作区打开失败会清掉消息 | 页面层 |
| [SVC-04](#svc-04) | Medium | setup 的 provision 没有单飞保护；缓存的 CAB 只看文件在不在，损坏后不会重新下载 | 数据层 / 安装向导 |
| [SVC-05](#svc-05) | Low | 自动激活的云模型行：用户改过的显示名、上下文窗口会被下一次读取回滚，采样预设一并清空 | 数据层 / 云模型 |
| [DB-03](#db-03) | Low | 汇总：媒体任务的取消只是标记，不中止运行时里的生成；视频的宽高不校验偶数 | 仓储 / 任务 |

---

## 3. 详细发现

### 安全边界与 HTTP 网关

<a id="sec-02"></a>
#### SEC-02 · WebSocket 升级不校验 Origin、HTTP 不校验 Host：默认配置下任意网页可劫持工作区终端与 Agent

- **修复（2026-12-05，`930c9729`；e2e 基座 `22f3ffa4`）:** 网关最外层加了一道闸门（[`api/middleware/origin.rs`](../../../bin/slab-server/src/api/middleware/origin.rs)），先于所有路由和 WebSocket 升级: 带 `Origin` 的请求必须名列 Slab 应用的来源——两个开发壳的内置来源，加上 `server.cors.allowed_origins`（在这里是并入而不是替换）; `Host` 必须是 `localhost` 或 IP 字面量，DNS 名一律拒绝，没有做反向代理配置; 不带 `Origin` 的非浏览器客户端（桌面宿主、Flutter、curl）不受影响。5 个回归测试在修改前失败: 陌生 Origin 与 `"null"` 被拒、配置的来源被接受、DNS 名 Host 被拒、`/v1/agents/harness` 的 WebSocket 升级带陌生 Origin 得到 403。e2e 基座把前端架在随机端口的 `127.0.0.1` 上，这道闸门一提交 e2e 就全红——基座自己先写 `settings.json`，而 `SLAB_CORS_ORIGINS` 只在文件不存在时才播种，这个变量在 e2e 里一直是空转，以前没暴露是因为 HTTP 走 Vite 代理、浏览器又不拿 CORS 约束 WebSocket 握手; `22f3ffa4` 让基座把来源写进 `server.cors.allowed_origins`，之后 `test:e2e:core` 全过。**留了一个尾巴待定:** 打包版桌面应用的 WebView 来源是 `http://tauri.localhost`，不在这份名单里，按现在的实现打包版的 WebSocket 会被拒（第 5 节第 22 项）。

- **严重度:** Critical
- **置信度:** CONFIRMED
- **位置:**
  - 无令牌时的放行条件只看绑定地址 [`bin/slab-server/src/api/middleware/auth.rs:45`](../../../bin/slab-server/src/api/middleware/auth.rs#L45)（默认绑定 `127.0.0.1:3000`）
  - 所有 WS 入口直接 `on_upgrade`，不读 `Origin`: [`agent/harness/mod.rs:53-61`](../../../bin/slab-server/src/api/v1/agent/harness/mod.rs#L53-L61)、[`agent/handler.rs:263-274`](../../../bin/slab-server/src/api/v1/agent/handler.rs#L263-L274)、[`workspace/terminal.rs:56-64`](../../../bin/slab-server/src/api/v1/workspace/terminal.rs#L56-L64)、[`plugins/handler.rs:124-142`](../../../bin/slab-server/src/api/v1/plugins/handler.rs#L124-L142)、[`workspace_lsp/handler.rs:24-30`](../../../bin/slab-server/src/api/v1/workspace_lsp/handler.rs#L24-L30)
  - 终端以完整用户权限启动未沙盒的 shell，并继承服务进程全部环境变量 [`workspace/terminal.rs:77-96`](../../../bin/slab-server/src/api/v1/workspace/terminal.rs#L77-L96)
  - 路由装配处没有任何 Host / Origin 校验层 [`api/mod.rs:35-37`](../../../bin/slab-server/src/api/mod.rs#L35-L37)
- **现象:** 浏览器的同源策略不约束 WebSocket，页面可以连任意 `ws://` 地址，服务端必须自己核对 `Origin`。这里所有入口都不核对。
- **触发场景:** 用户运行桌面端（默认回环、无令牌），同时打开了任意恶意网页。该页面执行:
  1. `new WebSocket("ws://127.0.0.1:3000/v1/workspace/terminal")` → 拿到用户权限下的交互式 PowerShell / bash（不是 Agent 的沙盒 shell），发 `{"type":"input","data":"…"}` 即任意命令执行。
  2. `new WebSocket("ws://127.0.0.1:3000/v1/agents/harness?session=x")` → `initialize` → `thread/start` → `turn/start` 驱动 Agent；工具调用的审批请求发回同一条连接，页面自己回 `approval/resolve {approved:true}` 即可自动放行。
  3. `new WebSocket("ws://127.0.0.1:3000/v1/plugins/rpc")` → 以宿主身份调用任意插件函数。
  4. HTTP 侧没有 Host 校验，可被 DNS 重绑定绕过，读写全部 `/v1` 接口。
- **为何无守卫:** 在 `bin/slab-server` 与 `crates/slab-jsonrpc` 中检索不到任何 Origin / Host 校验。CORS 层拦不住: tower-http 0.7.1 对所有非 `OPTIONS` 请求无条件调用内层服务（`tower-http-0.7.1/src/cors/mod.rs:699-741`），Origin 是否在白名单只决定响应带不带 CORS 头；仓库里的 CORS 测试 [`cors.rs:104-108`](../../../bin/slab-server/src/api/middleware/cors.rs#L104-L108) 也只断言头不存在。鉴权中间件回答的是"带没带令牌 / 是否回环绑定"，不回答"是谁发起的连接"。较新的浏览器开始对公网页面访问本地网络弹提示，这能降低但不能消除风险。
- **修复方向:** WS 升级处校验 `Origin`（允许列表复用 `desktop_dev_allowed_origins()`；无 `Origin` 的非浏览器客户端放行，有则必须在列表内）；HTTP 侧加 Host 头校验（只允许 localhost / 回环 IP 与显式配置的对外地址）。

<a id="sec-01"></a>
#### SEC-01 · 管理令牌鉴权只覆盖 4 个路由组，其余 13 组在配置了令牌时仍然完全敞开

- **修复（2026-12-05，`024ac5bb`）:** 令牌闸门改为挂在整棵 `/v1` 树上的一层（[`api/mod.rs`](../../../bin/slab-server/src/api/mod.rs)），原来四个路由组各自挂的那层删掉，以后新增的路由默认在闸门后面。唯一的出口是 `auth::TOKENLESS_ROUTES`，只列 `/v1/setup/status`，按路由模板匹配，请求路径的任何拼法都带不出别的路由; `/health` 不在 `/v1` 下。推理接口一并要求令牌。回归测试从 OpenAPI 文档枚举全部 `/v1` 操作（外加文档漏掉的两条 WebSocket 路由），在修改前运行时有 65 个操作不带令牌也能应答，修改后全部 401; 没配令牌的回环绑定照常开放。设置项的说明不再把令牌称作"管理端点"的令牌。

- **严重度:** High
- **置信度:** CONFIRMED
- **位置:**
  - 全局装配 [`api/mod.rs:25-38`](../../../bin/slab-server/src/api/mod.rs#L25-L38) 只挂了 CORS 与 trace 两层
  - 鉴权判断 [`auth.rs:32-47`](../../../bin/slab-server/src/api/middleware/auth.rs#L32-L47)
  - 挂了鉴权的 4 组: [`agent/handler.rs:64-67`](../../../bin/slab-server/src/api/v1/agent/handler.rs#L64-L67)、[`backend/handler.rs:28`](../../../bin/slab-server/src/api/v1/backend/handler.rs#L28)、[`settings/handler.rs:53`](../../../bin/slab-server/src/api/v1/settings/handler.rs#L53)、[`workspace/handler.rs:153`](../../../bin/slab-server/src/api/v1/workspace/handler.rs#L153)
- **现象:** `auth_middleware` 从未在 `api::build` 上全局挂载，只被 4 个路由函数各自 `route_layer` 一次。以下路由组没有任何鉴权层:

  | 路由组 | 暴露的写 / 执行能力 | 证据 |
  |---|---|---|
  | `/v1/plugins/*` | 从 URL 安装插件、导入插件包、启停 / 删除插件；`/v1/plugins/rpc` 以宿主身份调用任意插件函数 | [`plugins/handler.rs:61-75`](../../../bin/slab-server/src/api/v1/plugins/handler.rs#L61-L75)、[`plugins/rpc.rs:8-29`](../../../bin/slab-server/src/api/v1/plugins/rpc.rs#L8-L29) |
  | `/v1/models/*` | 删除模型、按仓库下载、加载 / 卸载 / 切换、导入包 | [`models/handler.rs:74-87`](../../../bin/slab-server/src/api/v1/models/handler.rs#L74-L87) |
  | `/v1/workspace/lsp/{language}` | 为活动工作区拉起语言服务器进程并透传原始 LSP 消息 | [`workspace_lsp/handler.rs:20-22`](../../../bin/slab-server/src/api/v1/workspace_lsp/handler.rs#L20-L22) |
  | `/v1/sessions/*` | 读取全部会话及消息历史、删除 / 改名会话 | [`session/handler.rs:40-46`](../../../bin/slab-server/src/api/v1/session/handler.rs#L40-L46) |
  | `/v1/chat/completions`、`/v1/completions` | 无限制调用本地 / 云模型推理 | [`chat/handler.rs:63-68`](../../../bin/slab-server/src/api/v1/chat/handler.rs#L63-L68) |
  | `/v1/ffmpeg/convert` | 以服务进程权限读任意 `source_path`、写任意 `output_path` | [`ffmpeg/handler.rs:35-48`](../../../bin/slab-server/src/api/v1/ffmpeg/handler.rs#L35-L48) |
  | `/v1/tasks/*`、`/v1/ui-state/*`、`/v1/system/diagnostics*`、`/v1/images/*`、`/v1/video/*`、`/v1/audio/*`、`/v1/setup/*`、`/v1/subtitles/*` | 取消 / 重启任务、读写 UI 状态、读取诊断与失败工具调用统计、触发生成任务 | 各自 `router()` 均无 `route_layer` |

  另外，经 Agent 的推理入口 `/v1/agents/responses` 受令牌保护，而直接推理入口 `/v1/chat/completions` 不受保护，两者也不一致。
- **触发场景:** 用户把 `server.address` 设为 `0.0.0.0:3000` 并配置 `server.admin.token`（移动端经局域网接入的典型配置），理所当然认为整个 API 受令牌保护。此时局域网内任何设备不带 `Authorization` 直接 `DELETE /v1/models/{id}`、`POST /v1/plugins/install` 或打开 `/v1/workspace/lsp/typescript` 都会被执行。设置项的说明写的是"保护管理端点"，而插件安装 / 删除、模型删除、LSP 进程拉起、会话删除很难说不是管理类操作。
- **为何无守卫:** 全仓库 `auth_middleware` 只有定义加 4 处引用。`/v1/plugins/api-request` 已改成恒返回 403，但真正承载调用的 `/v1/plugins/rpc` 没有任何调用方身份校验。
- **修复方向:** 在 `api::build` 上对整个 `/v1` 树统一挂 `auth_middleware`，启动期必需的端点（`/health`、`/v1/setup/status`）用显式白名单豁免，而不是逐路由组手工挂。若个别推理端点确实要对标 OpenAI 保持开放，也应由显式配置决定。
- **第五阶段补充（2026-11-28）:** 表里"各自 `router()` 均无 `route_layer`"那一行中的 `/v1/subtitles/render`，后果比"触发生成任务"重。输出路径由请求给（绝对路径，或相对于服务进程的当前目录），带上 `overwrite` 就能覆盖已有文件，还会顺手 `create_dir_all`，而文件内容是调用方给的文本行（[`crates/slab-app-core/src/domain/services/subtitle.rs:15-68`](../../../crates/slab-app-core/src/domain/services/subtitle.rs#L15-L68)、[`subtitle.rs:70-92`](../../../crates/slab-app-core/src/domain/services/subtitle.rs#L70-L92)）。SRT 的序号行和时间轴行对多数脚本与配置解析器只是可忽略的噪音，往启动目录写一个 `.bat` 这类脚本是做得到的。同表的 `/v1/ffmpeg/convert` 写不出可执行内容，这一条可以。它与 [SEC-07](#sec-07) 是同一枚硬币的两面: 该鉴权的没鉴权，鉴权了的官方客户端又用不了。

<a id="sec-03"></a>
#### SEC-03 · trace 中间件把每个请求体与每个非 SSE 响应体无上限读入内存

- **修复（2026-11-28，`67818956`）:** 请求体与响应体都改为透传，不再整体读入。只有同时满足"路径在白名单里（`/v1/models/download`、`/v1/models/load`、`/v1/models/switch`、`/v1/models/unload`）、是 JSON、声明的 `Content-Length` 小于 1KB"的请求体才会被读出来写日志，读取本身再用 `Limited` 兜底; 响应体用一个只计数的流包一层，流结束时记录字节数。回归测试在 `trace/tests.rs`（8 个，修改前 6 个失败）: 闸门式的请求体与响应体在读完之前路由就必须应答、非白名单路径的请求体不被读取、小请求体逐字节到达路由。真实服务上的对照: 256 MiB 请求体打到 `POST /health` 立刻得到 405，curl 实际上传 0 字节; 无限请求体打到不存在的路径，客户端才产出 8 MiB 就收到 404。

- **严重度:** Critical
- **置信度:** CONFIRMED
<!-- 收尾复核前的原值，保留备查（不计入渲染）

- **严重度:** High
- **置信度:** CONFIRMED
-->
- **位置:** [`trace.rs:48-57`](../../../bin/slab-server/src/api/middleware/trace.rs#L48-L57)（请求体）、[`trace.rs:66-90`](../../../bin/slab-server/src/api/middleware/trace.rs#L66-L90)（响应体）、[`trace.rs:110-124`](../../../bin/slab-server/src/api/middleware/trace.rs#L110-L124)
- **代码:**
  ```rust
  54:  let req_bytes =
  55:      buffer_and_log("request", &trace_id.to_string(), &parts.headers, body, skip_logging)
  56:          .await;
  57:  let mut req = Request::from_parts(parts, Body::from(req_bytes));
  ...
  121:  let bytes = match body.collect().await {
  ```
- **现象:** 该中间件挂在整个 app 上（[`api/mod.rs:35-37`](../../../bin/slab-server/src/api/mod.rs#L35-L37)），对所有请求先 `body.collect()` 再交给下游；对所有 `Content-Type` 不含 `text/event-stream` 的响应同样先收完再返回。
  1. **未鉴权即可打的内存耗尽。** `collect()` 直接作用在 `Body` 上，不经过 axum 的请求体上限。axum 0.8.9 的 2MB 默认上限是在提取器调用 `with_limited_body()` 时才包上去的（`axum-core-0.5.6/src/ext_traits/request.rs:316-328`），那时请求体早已被本中间件整体读完。对任意路径（包括 404 路径和 `POST /health`）发送几十 GB 的请求体，服务进程会一直读到内存耗尽。回环默认配置下，任意网页用 `fetch(url, {method:"POST", mode:"no-cors", body: hugeBlob})` 循环即可触发，无需预检。
  2. **非 SSE 的流式响应被改成先全量缓冲再一次性吐出。** 产物下载端点（如 [`images/handler.rs:118-124`](../../../bin/slab-server/src/api/v1/images/handler.rs#L118-L124) 的字节响应）在大文件时额外占一份完整内存。
- **为何无守卫:** 全仓库没有配置 `DefaultBodyLimit` / `RequestBodyLimit`；中间件自身也没有按 `Content-Length` 或累计字节数设上限。
- **修复方向:** 只对已知的小 JSON 请求体（有 `Content-Length` 且低于阈值、路径在白名单内）做缓冲，其余透传；响应侧透传，流结束时记录字节数。
- **收尾复核:** 严重度由 High 上调为 Critical。按文档头部的口径，"核心路径崩溃或挂死"属于 Critical: 任意路径、无需预检、无需鉴权的一个请求就能让整个服务进程内存耗尽，桌面端也不会自动重启它（[`setup/sidecar.rs:154-162`](../../../bin/slab-app/src-tauri/src/setup/sidecar.rs#L154-L162) 只打一条日志）。与 [RUN-11](#run-11) 是同一类后果，区别是这一条从任意网页就能触发（请求体不需要 JSON 内容类型，不经过预检）。

<a id="sec-04"></a>
#### SEC-04 · 导入端点的 1GB / 10GB 上限永远达不到，实际上限是 2MB；zip 解包没有解压后大小上限

- **严重度:** Medium
- **置信度:** CONFIRMED
- **位置:**
  - [`models/handler.rs:9`](../../../bin/slab-server/src/api/v1/models/handler.rs#L9)（`MAX_MODEL_PACK_SIZE = 10GB`）、[`models/handler.rs:142-156`](../../../bin/slab-server/src/api/v1/models/handler.rs#L142-L156)
  - [`plugins/handler.rs:12`](../../../bin/slab-server/src/api/v1/plugins/handler.rs#L12)（`MAX_PLUGIN_PACK_SIZE = 1GB`）、[`plugins/handler.rs:251-265`](../../../bin/slab-server/src/api/v1/plugins/handler.rs#L251-L265)
  - 解包 [`crates/slab-app-core/src/infra/model_packs/archive.rs:64-91`](../../../crates/slab-app-core/src/infra/model_packs/archive.rs#L64-L91)
- **代码:**
  ```rust
  142:  let bytes = field.bytes().await.map_err(|error| {
  143:      ServerError::BadRequest(format!("failed to read model pack bytes: {error}"))
  144:  })?;
  ...
  150:  if bytes.len() > MAX_MODEL_PACK_SIZE {
  ```
- **现象:** 两个端点都是先 `field.bytes().await` 把整个字段读进内存再比对上限。但 `Multipart` 提取器会调用 `with_limited_body()`（`axum-0.8.9/src/extract/multipart.rs:78`），没有配置 `DefaultBodyLimit` 时上限就是 2MB。因此:
  - 任何超过 2MB 的模型包 / 插件包都会在 `field.bytes()` 处失败，返回 400 `failed to read … pack bytes`。两个常量及其错误分支是不可达代码。前端确实在用这两个端点上传真实文件（[`use-hub-model-catalog.ts:76`](../../../packages/slab-ui/src/pages/hub/hooks/use-hub-model-catalog.ts#L76)、[`use-plugins-page.ts:32`](../../../packages/slab-ui/src/pages/plugins/hooks/use-plugins-page.ts#L32)），所以体积稍大的包会导入失败，而错误信息指向"读取失败"而非"超过上限"。模型包多为清单、体积小，插件包带前端产物时更容易踩到。
  - 即使放开上限，"整体读入 `Vec<u8>` 再逐条 `read_to_end` 解包"会让一个 10GB 包在内存里出现两到三份。
  - `collect_pack_entries` 对每个 zip 条目无上限 `read_to_end`：一个压缩后不到 2MB 的 zip 炸弹可以膨胀到数 GB。
- **修复方向:** 流式落盘到临时文件后再解包校验（按 `Content-Length` 与累计解压字节数双上限提前失败）；删除不可达的常量或让它们真正生效。
- **第五阶段补充（2026-11-28）:** 同一个 2MB 上限还卡着两条用户路径。图生图与图生视频的参考图以 base64 data URL 放在 JSON 请求体里（[`crates/slab-app-core/src/schemas/images.rs:135`](../../../crates/slab-app-core/src/schemas/images.rs#L135)、[`crates/slab-app-core/src/schemas/video.rs:110`](../../../crates/slab-app-core/src/schemas/video.rs#L110)），界面读文件时不做任何压缩（[`use-image-generation.ts:31-37`](../../../packages/slab-ui/src/pages/image/hooks/use-image-generation.ts#L31-L37)），而这两个端点用的 `ValidatedJson` 内部就是 axum 的 `Json` 提取器（[`bin/slab-server/src/api/validation.rs:17-26`](../../../bin/slab-server/src/api/validation.rs#L17-L26)、[`images/handler.rs:65`](../../../bin/slab-server/src/api/v1/images/handler.rs#L65)）。原图超过约 1.5MB 的照片做参考图就会得到 413。带 base64 图片的 `/v1/chat/completions` 与 `/v1/agents/responses` 同理。

<a id="sec-05"></a>
#### SEC-05 · 小于 1KB 的 JSON 请求体被整段写入 info 日志，密钥类设置更新的脱敏失效

- **修复（2026-11-28，`67818956`，与 [SEC-03](#sec-03) 同一次提交）:** 请求体内容降到 `debug` 级，而且只对 SEC-03 里那四个路径记录; `/v1/settings/*`、对话类端点和其它一切路径的请求体不再进日志。测试用捕获订阅器验证: `PUT /v1/settings/server.admin.token` 与对话请求体在 `debug` 级下也不出现在日志里，白名单路径的请求体在 `info` 级下不出现、`debug` 级下出现; 响应体内容不再记录。真实服务上的对照: 更新管理令牌后日志里没有令牌值，提问内容也没有，而这两条请求本身仍有记录。

- **严重度:** Medium
- **置信度:** CONFIRMED
- **位置:** [`trace.rs:126-133`](../../../bin/slab-server/src/api/middleware/trace.rs#L126-L133)；脱敏规则 [`crates/slab-utils/src/log/redaction.rs:9-36`](../../../crates/slab-utils/src/log/redaction.rs#L9-L36)
- **代码:**
  ```rust
  127:  if is_json && bytes.len() < 1024 {
  128:      if let Ok(text) = std::str::from_utf8(&bytes) {
  129:          info!(id = %trace_id, "{} Body: {}", direction, text);
  ```
- **现象:** 所有 `application/json` 请求体只要小于 1KB 就原文进 info 级日志。日志脱敏只认四种形状: `Bearer …`、`sk-…`、`secret://…`、以及紧跟在 `token | api_key | secret | password` 键名后面的值。而设置更新的请求体是 `{"op":"set","value":"<密钥>"}`（[`settings/handler.rs:104-111`](../../../bin/slab-server/src/api/v1/settings/handler.rs#L104-L111)，密钥的语义在 URL 路径的 pmid 里，不在请求体里）。于是:
  - `PUT /v1/settings/server.admin.token` 把新的管理令牌明文写进日志；
  - GLM、Gemini 等 OpenAI 形状之外的云厂商 API Key 同样明文落盘；
  - `POST /v1/chat/completions` 的用户提问内容被原样记录。
- **为何无守卫:** 文件日志走 `redacted_fmt_layer`，但脱敏正则对 `{"value":"…"}` 不命中；控制台层 [`main.rs:289-300`](../../../bin/slab-server/src/main.rs#L289-L300) 根本不脱敏。
- **修复方向:** 请求体只在 `debug` / `trace` 级记录；对 `/v1/settings/*` 与对话类端点跳过请求体记录。

<a id="sec-06"></a>
#### SEC-06 · 本地推理接口的 `image_url` 接受服务端本地路径：为桌面端设计的"路径优化"经不鉴权的 `/v1/chat/completions` 暴露给任何调用方

- **修复（2026-12-05，`c0da0169`）:** 权限跟着命令走。`LocalChatParams` 多了 `allow_local_image_paths`，只有 agent 运行时从线程历史构造命令时才置为真; 接 HTTP 请求体的两个构造处（`/v1/chat/completions` 的转换与 `/v1/agents/responses`）不置。此时指向本地文件的图片部分得到与取不到的 http(s) 图片相同的 `[image]` 占位，服务端不再读文件。单元测试覆盖两条路径; 修改前的失败记录只到编译错误（新参数还不存在），没有行为层面的失败记录。`/v1/audio/transcriptions` 仍然接受服务端的本地 `path`，现在至少在令牌闸门后面（第 5 节第 25 项）。

- **严重度:** Medium
- **置信度:** CONFIRMED（解码、校验与路由的代码路径）；能否读出内容取决于所加载多模态模型的能力，没有在真实模型上验证
- **位置:**
  - 解码 [`crates/slab-app-core/src/domain/services/chat/local.rs:108-129`](../../../crates/slab-app-core/src/domain/services/chat/local.rs#L108-L129)（第 128 行对既不是 data URI、不是 http(s)、也解不出 base64 的字符串直接 `std::fs::read`）；遍历全部历史图片 [`local.rs:137-165`](../../../crates/slab-app-core/src/domain/services/chat/local.rs#L137-L165)；请求校验只要求 `image_url` 非空 [`crates/slab-app-core/src/schemas/chat.rs:149-150`](../../../crates/slab-app-core/src/schemas/chat.rs#L149-L150)
  - 设计意图是桌面端专用: 用户选中的图片以本地路径经 harness 传入 [`bin/slab-server/src/api/v1/agent/harness/mod.rs:615-624`](../../../bin/slab-server/src/api/v1/agent/harness/mod.rs#L615-L624)、[`harness/mod.rs:671-677`](../../../bin/slab-server/src/api/v1/agent/harness/mod.rs#L671-L677)（`UserInput::LocalImage`，注释写的是 "decode_image_url reads them from disk server-side (the Tauri path optimization)"）
  - 同一个解码器也被 HTTP 接口使用，而该接口的 `router()` 没有鉴权层 [`bin/slab-server/src/api/v1/chat/handler.rs:63-68`](../../../bin/slab-server/src/api/v1/chat/handler.rs#L63-L68)、[`chat/handler.rs:109-125`](../../../bin/slab-server/src/api/v1/chat/handler.rs#L109-L125)（属于 [SEC-01](#sec-01) 表里"不鉴权"的一组）
- **现象:** `decode_image_url` 是本地模型路径上所有 `image_url` 的统一入口。它把"看起来像路径的字符串"当作服务端本机上的文件读取，没有根目录限制，也不区分请求来自受信任的桌面端还是外部调用方。harness 那条路在 agent 路由的鉴权层后面，`/v1/chat/completions` 不在。
- **触发场景:** 加载了带 mmproj 的本地多模态模型后，任何能访问 `/v1/chat/completions` 的客户端（绑定到局域网时的同网段设备、经 DNS 重绑定的网页、本机任意进程）发一条 `messages`，内容部分是 `{"type":"image_url","image_url":{"url":"C:\\Users\\<用户>\\Pictures\\xxx.png"}}` 加一句"逐字转写图中的文字"。服务端读出文件交给模型，回答里就是图片内容。能泄露的限于能被解码成位图的文件（截图、照片、扫描件），不是任意文件；没有加载 mmproj 时图片被当作文字（[`engine.rs:1550-1554`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L1550-L1554)），不受影响。
- **为何无守卫:** 第三阶段把它记为待确认时留的那一环（这个接口属于鉴权内的哪一组）现在核实了——属于不鉴权的一组；路径本身没有任何白名单。
- **修复方向:** 本地路径只在 harness 路径上生效（由 harness 层把路径解析成字节后再往下传，或给请求带上只有内部才会设置的标记），`/v1/chat/completions` 只接受 data URI。与 SEC-01 一起修才能彻底关闭。
- **来源:** 第 5 节待确认项第 11 项，收尾复核时转为正式条目。
- **第五阶段补充（2026-11-28）:** 同一类的还有一处。`POST /v1/audio/transcriptions` 接受服务端本机的绝对路径（[`crates/slab-app-core/src/schemas/audio.rs:23-28`](../../../crates/slab-app-core/src/schemas/audio.rs#L23-L28)），校验只有"是绝对路径且不含 `..`"（[`crates/slab-app-core/src/schemas/validation.rs:24-36`](../../../crates/slab-app-core/src/schemas/validation.rs#L24-L36)），服务原样交给任务（[`crates/slab-app-core/src/domain/services/audio.rs:69-79`](../../../crates/slab-app-core/src/domain/services/audio.rs#L69-L79)）。这个端点属于 [SEC-01](#sec-01) 表里不鉴权的一组，能访问到它的调用方可以让服务端读出本机任意音频文件，再从 `/v1/audio/transcriptions/{id}` 取回转写文本。

<a id="svc-01"></a>
#### SVC-01 · 汇总：`recent` 恒为空、归档线程无法列出、工作区监听线程滞留

- **严重度:** Low
- **置信度:** CONFIRMED
- **内容:**
  - **`recent` 字段恒为空:** [`workspace/handler.rs:841-846`](../../../bin/slab-server/src/api/v1/workspace/handler.rs#L841-L846) 固定返回 `recent: Vec::new()`，前端类型里却声明了 `recent?: RecentWorkspace[]`（[`packages/slab-core/src/workspace/bridge.ts:33`](../../../packages/slab-core/src/workspace/bridge.ts#L33)）。"最近工作区"没有任何服务端来源。
  - **归档线程无法列出:** [`harness/body.rs:391-401`](../../../bin/slab-server/src/api/v1/agent/harness/body.rs#L391-L401) 的注释写着"调用方通过 `include_archived` 选择加入"，代码却把它硬编码为 `false`，归档后的线程没有途径被列出或恢复。
  - **工作区监听线程滞留:** [`workspace/handler.rs:658-680`](../../../bin/slab-server/src/api/v1/workspace/handler.rs#L658-L680) 的 `spawn_blocking` 线程只在收到下一条文件系统事件时才检查 `tx.is_closed()`。连接断开后若工作区没有再变化，该线程与递归 watcher 句柄会一直留到下一次事件。

---

### 权限策略引擎

<a id="pol-01"></a>
#### POL-01 · "仅在此工作区始终允许"的规则实际跨工作区生效；界面打开的工作区在重启后不加载自己的规则

- **修复（2026-12-13，`23e3adb2`）:** 按取舍 A、B、C 做: 引擎不重建，切换工作区时整体替换它的规则。[`engine.rs`](../../../crates/slab-exec-policy/src/engine.rs) 里的 `ExecPolicyEngine` 把用户可写的规则分成两个分区（`RulePartitions`）——当前打开的工作区的（`hash-<工作区>.rules`）与全局的（`default.rules`），评估时先看工作区、再看全局，与 slab-exec-policy 的 README 写的优先级（policy > workspace > global，先命中者赢）一致;`policy.rules` 仍是单独的不可变分区，排在最前。换分区的入口是 `ExecPolicyPort::replace_rules`: [`runtime.rs`](../../../crates/slab-app-core/src/infra/agent/runtime.rs) 的 `refresh_workspace_tools` 一进来就按新根重新读两个分区并替换（读取在 [`exec_policy.rs`](../../../crates/slab-app-core/src/infra/agent/exec_policy.rs) 的 `load_rule_partitions`，启动时用的也是它; 文件不存在当空、解析不了跳过并告警，与原来启动时一样），然后才重建沙盒驱动与工具; 关闭工作区（根为 `None`）时工作区分区是空的，只剩 `default.rules`。引擎本身、每线程的模式与挂起的审批都不动（`runtime.rs` 里那条"不在跑的时候重建引擎"的注释保留）。`remember` 按 scope 把规则放进它所在文件的分区，不再追加到末尾: `Always` 进全局分区;`AlwaysInWorkspace` 按 descriptor 的工作区算出规则文件名，当前打开的正是这个工作区（或当前没有打开任何工作区）时进工作区分区，否则只留在磁盘上，等那个工作区被打开时生效。README 同步改了。**条目没写的两处（同一个根因，这一条没有修）:** 记忆的项目目录键（[`memory.rs:104-105`](../../../crates/slab-app-core/src/infra/agent/memory.rs#L104-L105)）与上下文 hook 的工作区（[`context.rs:247`](../../../crates/slab-app-core/src/infra/agent/context.rs#L247)）读的都是启动时定下、之后不变的那份配置，切换之后记忆的读写仍落在启动时的工作区——见第 5 节第 57 项。回归测试: `slab-app-core` 的 `runtime.rs` 里三条（启动根为 `None` 建引擎），修改前都失败在判定上——`refresh_workspace_tools_loads_the_rules_of_the_opened_workspace`: 打开 A 之后 A 的规则文件里写好的 `shell allow prefix cargo test` 没有加载，`cargo test -p x` 仍是 `RequireApproval`（应当 `Allow`）; `closing_the_workspace_leaves_only_the_global_rules`: 修改前同样失败在判定上（`RequireApproval`，应当 `Allow`）; `rules_of_a_workspace_stop_applying_after_switching_away`: 在 A 里记住一条规则之后切到 B，同一条命令仍然 `Allow`（应当 `RequireApproval`）。`slab-exec-policy` 的 `engine.rs` 里五条——`workspace_rules_are_consulted_before_global_rules`、`remembered_rules_join_the_partition_of_their_scope`、`workspace_rule_of_another_workspace_stays_out_of_the_open_one`、`replace_rules_swaps_both_partitions`、`replace_rules_is_a_no_op_without_rule_partitions`——用到了新接口（`replace_rules`、`with_workspace_rules`），修改前没有留下失败记录。运行时对照（真实构建的 `slab-server`，修复前 `8106208d`、修复后 `4a24eade`; 不带 `--workspace-root` 启动，启动根为 `None`; 审批由脚本化的模型输出驱动，运行时由脚本单独启动、指向临时目录里的 kv-cache）: 开工作区 A，触发 `sleep 1`——两边都询问; 用 `always_in_workspace` 批准，规则写进 A 的 `hash-<…>.rules`，内容是 `shell allow prefix sleep 1`; 在 A 里再触发一次——两边都不询问;**切到工作区 B 再触发同一条命令——修复前不询问，修复后询问**; 重启进程、再开 A、触发同一条命令——**修复前询问（A 的规则文件没有被读），修复后不询问**。没有在界面上看。**按字面实现带来的副作用（请确认）:** ① 这是一次行为变化——在 `default.rules` 里手写过 `block` 的用户，在工作区里批准的 `allow` 从此排在前面（工作区分区先看，先命中者赢）。② 不给在跑的线程做规则快照: 在跑的线程持的是启动时冻结的上下文，切走之后它原先工作区的规则随分区一起换掉，按新工作区的规则评估（上面第三条测试里钉了这一半; 迁移路径本来就先中断了旧工作区的线程）。

- **严重度:** High
- **置信度:** CONFIRMED
- **位置:**
  - 引擎只在进程启动时构建一次 [`crates/slab-app-core/src/infra/agent/bootstrap.rs:347-352`](../../../crates/slab-app-core/src/infra/agent/bootstrap.rs#L347-L352)，启动根来自命令行配置 [`bootstrap.rs:232`](../../../crates/slab-app-core/src/infra/agent/bootstrap.rs#L232)
  - 规则只按这一个根加载 [`crates/slab-app-core/src/infra/agent/exec_policy.rs:128-157`](../../../crates/slab-app-core/src/infra/agent/exec_policy.rs#L128-L157)
  - 工作区切换只重建沙盒驱动与工具注册，不碰策略引擎 [`crates/slab-app-core/src/infra/agent/runtime.rs:210-279`](../../../crates/slab-app-core/src/infra/agent/runtime.rs#L210-L279)
  - 记住的规则被追加进唯一的内存规则集 [`crates/slab-exec-policy/src/engine.rs:220-252`](../../../crates/slab-exec-policy/src/engine.rs#L220-L252)
- **代码:**
  ```rust
  236:  self.store.store(descriptor.workspace_root.as_deref(), &rule, scope).await
  ...
  250:  self.rules.write().await.append(rule);
  ```
- **现象:** 规则文件按工作区分片（`hash-<工作区>.rules`），持久化时也按线程所在的工作区写对了文件；但引擎评估用的内存 `RuleSet` 没有任何工作区维度:
  1. **常规启动**（不带目录参数，启动根为 `None`）后通过界面打开工作区 A，用户选择"始终允许（此工作区）"→ 规则写入 `hash-A.rules` 并进入内存。重启应用后启动根仍是 `None`，只加载 `default.rules`，A 的规则文件永远不会被读取。"此工作区"的授权在重启后一律失效，回到逐次询问。
  2. **同一进程内**从 A 切到工作区 B（例如一个刚克隆下来的外部仓库），在 A 里批准过的 `allow prefix …` 规则仍在内存里并继续命中，B 里同样的命令被自动放行。
  3. **带目录参数启动**时，启动目录的规则在切换到别的工作区后仍然生效。
- **为何无守卫:** `refresh_workspace_tools` 明确重建了沙盒驱动（注释写着要让"两个护栏系统保持一致"），却漏掉了同一轮重建里的策略规则；`RuleStore::load` 只有启动路径调用。
- **修复方向:** 在 `refresh_workspace_tools` 里按新根重新 `load` 规则集（或让引擎按 `descriptor.workspace_root` 分片缓存），并把工作区规则与全局规则在内存里分开。

<a id="pol-02"></a>
#### POL-02 · "替我审批"模式下的 Shell 自动放行依赖两个黑名单，包装一下即可绕过；敏感路径检查不覆盖 Shell

- **修复（2026-12-05，`7d3621cb`）:** 自动放行改成白名单（[`safety.rs`](../../../crates/slab-exec-policy/src/safety.rs) 的 `is_read_only_shell_command`），不解析内层命令。一条命令自动执行，要同时满足: 程序是清单里的只读程序或只读的 `git` 调用，并且写成裸名字（由 shell 在 `PATH` 上解析，带路径的一律不放行）; 完全不含 shell 语法——管道、重定向、并列、变量展开、引号、通配符都没有，所以除了这个程序没有别的能跑; 每个操作数都是工作树里的非敏感文件（相对路径、不含 `..`、不是 PowerShell 的 `env:` 一类驱动器，并按 `is_sensitive_path` 检查，bash 的反斜杠转义与 PowerShell 的逗号列表都算进去），`cat .env` 由此得到 `read_file(".env")` 一直有的审批。`git` 只放行只读子命令，并拒绝会执行仓库里配置的程序或写出文件的选项（`--ext-diff`、`--textconv`、`--filters`、`--no-index`、`--output`、`-O`）; `branch`、`tag`、`remote` 只在不带操作数时放行。用户记住的 Allow 规则照样对它命中的命令生效，所以不在清单上的命令批准一次之后就不再问; 那一步保留原来的黑名单复核。3 个引擎测试在修改前失败（`bash -c "curl …"`、`cat .env`、`cargo build` 都被自动放行），修改后 70 个测试全过。**仍然留着的:** 仓库自己的 `.git/config` 仍可能让只读子命令执行程序——`core.fsmonitor` 指定的命令对每个 git 命令都生效，这一条没有处理（别名遮不住内置子命令，不构成绕过）。

- **严重度:** Medium
- **置信度:** CONFIRMED（判定逻辑与调用路径）；Windows 文件名一条为 PLAUSIBLE
- **位置:** [`engine.rs:308-314`](../../../crates/slab-exec-policy/src/engine.rs#L308-L314)（自动放行入口）、[`engine.rs:139-153`](../../../crates/slab-exec-policy/src/engine.rs#L139-L153)（敏感路径只查文件类）、[`safety.rs:87-93`](../../../crates/slab-exec-policy/src/safety.rs#L87-L93)（破坏性判定）、[`safety.rs:141-158`](../../../crates/slab-exec-policy/src/safety.rs#L141-L158)（联网判定）
- **代码:**
  ```rust
  142:  let tokens: Vec<&str> = lower.split_whitespace().collect();
  ...
  147:  let base = token.rsplit(['/', '\\']).next().unwrap_or(token);
  149:  if NET_TOOLS.contains(&base) { return true; }
  ```
- **现象:** 在 `ApproveForMe` 加 `WorkspaceWrite` 基线下，Shell 命令只要 `is_shell_autorun_safe` 为真就直接 `Allow`——不弹审批，也不经过模型审查器（审查器只处理已经需要审批的请求）。而该判定是:
  - **联网工具按"空白切分后的整词相等"比对。** 任何引号或包装都会让 token 不再等于工具名: `bash -c "curl -s http://x"` 的第三个 token 是 `"curl`；`powershell -Command "Invoke-WebRequest http://x"` 里是 `"invoke-webrequest`；`(curl …)`、`'wget'` 同理。清单本身也不含 `python` / `node` / `go` / `apt` / `brew` / `certutil -urlcache` / `bitsadmin` 等大量可联网途径。
  - **破坏性判定是 4 个子串:** `rm `、`remove-item`、`git reset`、`del `。`rmdir /s /q src`、`git clean -fdx`、`git checkout -- .`、`git restore .`、`> src/main.rs`、`truncate`、`find . -delete` 都判定为"非破坏性"并被自动执行；反过来 `transform value` 这类无害命令却因包含 `rm ` 被判为破坏性。
  - **敏感路径强制审批只对 `FileEdit` / `ReadOnly` 类别生效。** `read_file(".env")` 必弹审批（连 FullControl 也不例外），但同一份文件用 `cat .env` / `Get-Content .env` / `type .env` 走 Shell 类别，在 `ApproveForMe` 下被自动放行。
  - 附带一条（Windows 特有，PLAUSIBLE）: 文件工具侧的敏感文件名判定 [`safety.rs:182-193`](../../../crates/slab-exec-policy/src/safety.rs#L182-L193) 是字符串比较，`.env `（结尾空格）或 `.env::$DATA` 不等于 `.env`，而 Win32 路径规范化会把它们解析回同一个文件。
- **为何无守卫:** 第 6 步"已有 Allow 规则"同样只重跑 `is_shell_autorun_safe`（[`engine.rs:201-213`](../../../crates/slab-exec-policy/src/engine.rs#L201-L213)），没有别的命令解析层。`safety.rs` 的注释自述"误报只会多一次审批，绝不会形成漏洞"，这只对误报成立，漏报直接变成无人审批的自动执行。
- **修复方向:** 用真正的命令解析器（仓库里已有 `slab-shell-command`）取到被调用程序及其 `-c` / `-Command` / `-e` 内层命令后再判定，或改为"白名单自动放行 + 其余一律审批"；敏感路径检查扩展到 Shell 类别里可识别的文件参数。
- **第二阶段补充:** 第一阶段把沙盒当作这些绕过之后的兜底，核实后这个假设不成立——驱动缺失时命令完全不经沙盒（SBX-01），Windows 默认配置下沙盒只有同一类黑名单式的词法门禁（SBX-02）。两条一起修才有意义。

<a id="pol-03"></a>
#### POL-03 · 非 Shell 类别的前缀规则没有分隔符边界

- **修复（2026-12-05，`d97d0e4d`）:** 非 Shell 类别的 `Prefix` 不再是裸 `starts_with`（[`rule.rs`](../../../crates/slab-exec-policy/src/rule.rs) 的 `matches`）。路径类类别（`FileEdit`、`ReadOnly`）的前缀后面必须是结尾或路径分隔符（`/` 与 `\` 都算），所以 `/home/me/app` 不再连带放行 `/home/me/apple` 与 `/home/me/app-secrets`。`Network` 类别按模式的形状区分——动手时发现生产里 Network 的 subject 是网页搜索的查询词或 MCP 工具名，不是 URL（`turn_tool_call.rs` 的 `infer_descriptor`、`web_search.rs`），一律要求分隔符会让针对查询词的 Block 规则失效，这一点停下来问过用户: 模式里含 `://` 时后面必须是结尾、`/`、`?` 或 `#`（`https://api.foo.com` 不再连带放行 `https://api.foo.com.evil.tld/`，也不匹配另一个端口），其余模式后面必须是结尾或空白。比修复前收窄的两处: 不像 URL 的 `network` 模式只匹配整条相等或后接空白的 subject（README 里的示例因此改成完整的 origin）; `read_only` 的 subject 不全是路径（工具名、`task_status: <id>`、`<path>:<pattern>`），这类规则要写整条，给工具划范围用 `tool=`。回归测试: `path_and_url_prefixes_stop_at_the_next_name`、`network_prefixes_on_queries_stop_at_the_next_word`（修改前失败: `allow prefix /home/me/app` 匹配了 `/home/me/apple/y`，`block prefix internal` 匹配了 `internally fine`）; 原有的 `category_scoped_evaluation` 把模式从 `https` 改成了查询词。没验证到的: 无——规则只写在 `.rules` 文件里，界面没有管理规则的页面; `slab-exec-policy` 的 README 已同步。

- **严重度:** Medium
- **置信度:** CONFIRMED
- **位置:** [`crates/slab-exec-policy/src/rule.rs:224-235`](../../../crates/slab-exec-policy/src/rule.rs#L224-L235)
- **代码:**
  ```rust
  229:  RuleMatcher::Prefix => match self.category {
  230:      OperationCategory::Shell => prefix_matches(subject, &self.pattern),
  231:      _ => subject.starts_with(self.pattern.as_str()),
  232:  },
  ```
- **现象:** Shell 类别专门做了 token 边界与控制字符检查，路径 / URL 类别却是裸 `starts_with`。用户规则 `file_edit allow prefix /home/me/app` 会同时放行 `/home/me/app-secrets/x` 与 `/home/me/apple/y`；`network allow prefix https://api.foo.com` 会放行 `https://api.foo.com.evil.tld/`。"记住的审批"对只读 / 网络类也用 Prefix 匹配器（[`engine.rs:362-367`](../../../crates/slab-exec-policy/src/engine.rs#L362-L367)），所以"始终允许读取 `.env.local`"这类规则会连带放行同前缀的其他文件。
- **修复方向:** 路径类前缀要求下一字符是分隔符或到达结尾；URL 类要求前缀以 `/` 结尾，或比较 `scheme://host[:port]`。

<a id="pol-04"></a>

#### POL-04（已撤销）· 提交给策略引擎的描述符带的是工具的"注册根"，而执行用的是"有效根"

- **结论:** 收尾复核时撤销，不计入正式发现。
- **撤销理由:** 原结论说"常规桌面启动下注册根是 `None`，于是 `in_workspace(descriptor)` 恒为假"。复核发现 [`crates/slab-agent/src/turn_tool_call.rs:1081-1090`](../../../crates/slab-agent/src/turn_tool_call.rs#L1081-L1090) 在工具没有给出根时会用线程的工作区回填描述符（注释写明这是为了 acceptEdits 的包含检查，也为了避免"此工作区"规则漏进全局文件）；[`turn_tool_call.rs:786-792`](../../../crates/slab-agent/src/turn_tool_call.rs#L786-L792) 构造 `ToolContext` 用的是同一个根；文件工具的注册根为空时，`effective_workspace_root` 回退到的也是它（[`fs.rs:470-475`](../../../crates/slab-agent-tools/src/fs.rs#L470-L475)）。注册根不为空时，描述符与执行用的都是注册根。所以两种情况下判定用的根与执行用的根都一致，原结论的两个现象都不成立。本次不能运行 git，无法确认这段回填是何时加入的，以 HEAD 为准。

<!-- 复核前的原文，保留备查（不计入渲染）
#### POL-04 · 提交给策略引擎的描述符带的是工具的"注册根"，而执行用的是"有效根"

- **严重度:** Low
- **置信度:** CONFIRMED
- **位置:** [`crates/slab-agent-tools/src/fs.rs:99-104`](../../../crates/slab-agent-tools/src/fs.rs#L99-L104)、[`fs.rs:470-475`](../../../crates/slab-agent-tools/src/fs.rs#L470-L475)；消费方 [`engine.rs:324-332`](../../../crates/slab-exec-policy/src/engine.rs#L324-L332)
- **现象:** `describe_operation` 固定上报 `self.workspace_root`（工具注册时的根），`execute` 却用 `effective_workspace_root`（注册根为 `None` 时回退到线程自己的工作区）。常规桌面启动下注册根是 `None`，于是 `in_workspace(descriptor)` 恒为假，`ApproveForMe` 对工作区内文件编辑永远给出"需要审批"——"替我审批"对文件修改这一最主要的场景形同虚设。反过来，带目录启动后，自动放行的判定针对的是启动目录而不是线程实际所在目录。
- **修复方向:** `describe_operation` 需要拿到 `ToolContext`，用与 `execute` 相同的有效根构造描述符。
-->

---

### 桌面宿主与插件

<a id="host-01"></a>
#### HOST-01 · 插件 RPC 客户端：一把全局锁跨越整个请求周期、无超时、传输错误后不重置死连接

- **修复（2026-11-28，`f2da2112`）:** `ws_client.rs` 的连接管理重写。锁只覆盖"取连接或建立连接"，请求 id → oneshot 的分发交给一个独立的读循环，一个慢调用不再挡住其它调用; 每次调用有 310 秒上限（服务端单次调用上限 300 秒加 10 秒余量），建连有 10 秒上限; 读循环遇到错误或对端关闭时把连接置空，并让在途的调用以错误结束，下一次调用自动重连。回归测试 3 个（`cargo test -p slab-app`）: 连接在没有 Close 握手的情况下断开后再次调用会重拨、慢调用不阻塞另一个调用、服务端不应答时按时放弃。修改前的失败运行没有留下记录。报告 3.3 的手动步骤（结束 slab-server 进程再启动，插件调用自动恢复）没有在真实桌面应用里做过，只由第一个单元测试覆盖同一情形。

- **严重度:** Medium
- **置信度:** CONFIRMED
- **位置:** [`bin/slab-app/src-tauri/src/plugins/ws_client.rs:80-122`](../../../bin/slab-app/src-tauri/src/plugins/ws_client.rs#L80-L122)
- **代码:**
  ```rust
  80:  let mut connection = self.connection.lock().await;
  81:  let socket = if let Some(socket) = connection.as_mut() { socket } else { /* connect */ };
  ...
  90:  socket.send(Message::Text(payload.into())).await.map_err(...)?;
  95:  while let Some(frame) = socket.next().await {
  96:      let frame = frame.map_err(|error| format!("failed to read plugin RPC frame: {error}"))?;
  ...
  121:  *connection = None;
  ```
- **现象:** 所有插件、所有 WebView 的 `plugin_call` 共用一条 WS 连接，并在整个"发送 → 等到本请求 id 的响应"期间持有唯一的 `Mutex`。
  1. **队头阻塞:** 任一插件函数只要慢，其他插件的调用、同一插件的第二个调用、主窗口的 `plugin_call` 都排在锁后面。客户端自身没有超时，只受服务端每次调用 300 秒的上限约束（[`sidecar.rs:33`](../../../crates/slab-app-core/src/infra/plugin_runtime/sidecar.rs#L33)），所以一次卡住的调用最多让所有插件调用等 5 分钟。
  2. **一次异常就永久失效:** 第 96 行用 `?` 提前返回时不会执行第 121 行的 `*connection = None`；第 90 行 `send` 失败时同样如此。坏掉的连接被继续缓存，后续每次调用在 `send` 处立即失败返回，而重连只发生在缓存为 `None` 时——直到重启应用为止插件 RPC 都不可用。触发条件是没有 Close 握手的断连，例如服务端进程被异常终止后重启。
- **为何无守卫:** `PluginRpcWsClient` 只有这一处连接管理；调用方 [`plugins/mod.rs:109-119`](../../../bin/slab-app/src-tauri/src/plugins/mod.rs#L109-L119) 直接 `?` 透传错误。
- **修复方向:** 锁只用于"取连接或建立连接"，请求 id → oneshot 的分发交给一个独立读循环；加超时；任何 `Err` 分支先把连接置 `None` 再返回。

<a id="host-02"></a>
#### HOST-02 · 插件页面的 CSP 把"本地 API"判定为字面回环地址，可被解析到回环的主机名绕过

- **修复（2026-12-05，`edd3b20a`）:** 在 API 的端口上不再信任主机名（[`plugins/protocol.rs`](../../../bin/slab-app/src-tauri/src/plugins/protocol.rs)）: 任何名字都可能指向本机，所以落在这个端口上的 `allowHosts` 条目全部剔除。80 与 443 是网页自己的端口，不能整体拒绝，那里仍然只能比对主机名。`slab-app` 的 2 个测试在修改前失败（`127.0.0.1.nip.io` 与 `[::ffff:127.0.0.1]` 留在 CSP 里），修改后 42 个全过。代价: 清单里落在 API 端口上的其他主机条目现在也被剔除。

- **严重度:** Low
- **置信度:** CONFIRMED（代码逻辑）；实际利用还取决于浏览器对回环请求的处理
- **位置:** [`bin/slab-app/src-tauri/src/plugins/protocol.rs:249-286`](../../../bin/slab-app/src-tauri/src/plugins/protocol.rs#L249-L286)
- **现象:** `build_plugin_csp` 专门把指向本地 API 端点的条目从插件 `connect-src` 里剔除，判定依据是"主机名等于 API 主机名，或是字面回环地址 / `localhost`"。插件在 `allowHosts` 里声明一个解析到 `127.0.0.1` 的域名（如 `127.0.0.1.nip.io:3000`）就不满足任一条件，被原样写入 CSP；配合 SEC-01、SEC-02，插件页面即可直接调用本地 API。
- **修复方向:** 该过滤只是纵深防御的一环，根治靠 SEC-01 / SEC-02。如要保留，应按解析后的地址判定，或直接禁止一切指向 API 端口的出站连接。

<a id="host-03"></a>
#### HOST-03 · 插件事件全局广播，任一插件 WebView 都能订阅其他插件的事件

- **修复（2026-12-13，`22ad2ac5`、`dcc8ec89`）:** 按取舍 K、L 做，分两次提交。**第一个提交（`22ad2ac5`）:** [`ws_client.rs`](../../../bin/slab-app/src-tauri/src/plugins/ws_client.rs) 从 `app_handle.emit(...)` 全局广播改成 `emit_to("plugin-<id>", ...)`; [`plugin-webview.json`](../../../bin/slab-app/src-tauri/capabilities/plugin-webview.json) 的事件能力从 `core:event:default`（可 `listen`、`unlisten`、`emit`、`emit_to`）收窄成 `core:event:allow-listen` 与 `core:event:allow-unlisten`。**条目没写的一处:** 原来的能力还让插件页面能 `emit` / `emit_to`，也就是能伪造别的事件（冒别的插件的名、发给宿主主窗口）。主题快照 `plugin://host/theme` 照旧发给所有插件页面（取舍 K）。守卫测试 `plugin_webview_cannot_emit_events` 读能力文件。**真机对照证明定向投递这一半没有生效，第二个提交（`dcc8ec89`）改了做法（用户选的）:** Tauri 2.12.1 把事件交给"没有指定 target 的监听器"，不管这次 `emit_to` 指向谁（`emit_filter` 对 target 为 `Any` 的监听器一律放行），而两个官方 API 的 `listen` 默认 target 就是 `Any`——SDK 的 `events.listen` 正是这样注册的。所以宿主不再经 Tauri 的事件系统投递插件事件，而是只在该插件自己的 WebView 里执行一段脚本，派发一个以插件命名的 DOM 事件（`plugin://<id>/event`，`detail` 是负载; 事件名与负载都是 JSON 编码，负载里带什么都截不断脚本）; [SDK](../../../packages/slab-plugin-sdk/src/index.ts) 的 `events.listen` 改成监听这个 DOM 事件，签名不变，浏览器包重建了。别的插件的 WebView 里什么都不执行，所以收不到。回归测试: `slab-app` 的 `a_plugin_event_becomes_a_dom_event_named_after_its_plugin` 与 `nothing_in_a_plugin_event_can_end_the_script_early`（新函数，没有修改前的记录）; SDK 的 "takes a plugin's events from a DOM event on its own page, not from Tauri's event system"，修改前失败在 `listen` 被调用（`plugin://demo/event`）。**真机对照（调试版桌面应用 + WebView2，两个临时插件 `probe-a`、`probe_b`）:** A 的页面监听 `plugin://probe_b/event`，B 的后端发一个 `ping`——基线 `8eee27a1`: A 与 B 都收到，A 用 `emit` 伪造的事件 B 也收到了; `22ad2ac5` + `512104e6` 的构建: 插件页面失去全部命令（见 HOST-04），监听注册不上，看不出事件这一面; `512104e6` 加远程名单（未提交的原型）: 命令恢复了，A 仍然收到 B 的事件——这就是第二个提交的修改前记录; 最终代码 `9135e886`: A 什么都没收到（Tauri 的 `listen` 与 DOM 监听都注册了），B 自己的页面经 SDK 的 `events.listen` 收到了。页面用 `emit` 伪造事件在 `22ad2ac5` 之后一直被拒。**行为变化:** 插件页面要收自己的事件必须经 SDK 的 `events.listen`（或自己去 `addEventListener`）; 直接用 Tauri 的 `listen('plugin://<id>/event')` 的页面从此收不到——仓库里没有这种用法。主窗口的 `pluginOnEvent` 没有调用方，现在也永远收不到（第 5 节第 72 项）。**没有自动化测试能抓到这一处**（第 5 节第 73 项）。

- **严重度:** Low
- **置信度:** CONFIRMED
- **位置:** [`ws_client.rs:37-43`](../../../bin/slab-app/src-tauri/src/plugins/ws_client.rs#L37-L43)；能力配置 [`capabilities/plugin-webview.json:9`](../../../bin/slab-app/src-tauri/capabilities/plugin-webview.json#L9)
- **现象:** 事件监听任务用 `app_handle.emit("plugin://{id}/event", payload)` 广播给所有 WebView，而插件 WebView 的能力里带 `core:event:default`（可 `listen` 任意事件名）。插件 B 只需 `listen("plugin://A/event")` 就能收到插件 A 的事件负载。
- **修复方向:** 改用 `emit_to(label, …)` 定向投递到对应插件的 WebView 与主窗口。

<a id="host-04"></a>
#### HOST-04 · 所有插件的页面共享同一个 origin：localStorage 等存储互通，插件之间可以互相导航

- **修复（2026-12-13，`512104e6`、`9135e886`）:** 按取舍 M 做，分两次提交。**第一个提交（`512104e6`）:** [`protocol.rs`](../../../bin/slab-app/src-tauri/src/plugins/protocol.rs) 里插件页面的地址从 `slab-plugin://localhost/<id>/<entry>` 改成 `slab-plugin://<id>/<entry>`，WebView2 加载时是 `http://slab-plugin.<id>/<entry>`——每个插件一个 origin。协议处理器从地址的主机名取插件 id，不带 id 的旧地址（主机名是 `localhost` 或没有）一律 400，不再提供任何东西。导航只放行自己的 origin（两种写法都认）和清单 `allow_hosts` 里的主机。id 当不了主机名的插件不挂载: `localhost`，以及除了小写字母、数字、`-`、`_` 之外还带别的字符的——app-core 对装好的插件 id 本来就是这个要求，别的形状在各个平台上不一定能同样地区分开。**真机对照抓到一个问题，第二个提交（`9135e886`）补上（用户选的）:** Tauri 在 Windows 上只把 `http://<已注册的协议名>.localhost/` 当作本地页面，能力文件只对本地页面生效; id 进了主机名之后，插件页面成了 `http://slab-plugin.<id>/`，被当成远程页面，`plugin_call`、`listen`、`unlisten`、`plugin_pick_file`、`plugin_theme_snapshot` 五条全部被拒。[能力文件](../../../bin/slab-app/src-tauri/capabilities/plugin-webview.json) 加了 `remote.urls`（`http://slab-plugin.:id`，Tauri 用的 URLPattern，`:id` 是主机名里不含点的一段，正是 `plugin_page_host` 允许 id 取的形状）; 本地页面那一半不变，所以按 Tauri 的源码，macOS / Linux 上仍是本地页面（没有在这两个平台上运行过）。守卫测试 `plugin_webview_capability_reaches_the_windows_page_address`——修改前失败在能力文件里没有 `remote`（`[]` 对 `["http://slab-plugin.:id"]`）。其它回归测试: `a_plugins_page_is_on_a_host_of_its_own`、`a_plugins_page_stays_on_its_own_origin_and_the_manifests_hosts`、`an_id_that_cannot_be_a_host_gets_no_page_address`（签名改了，修改前只到编译失败; 修改前的记录是真机对照）。**真机对照（调试版桌面应用 + WebView2，两个临时插件 `probe-a`、`probe_b`，另有一个 64 个字符的 id）:** 基线 `8eee27a1`——两个页面都在 `http://slab-plugin.localhost`，A 读到了 B 写的 `localStorage` 键，A `fetch` B 的入口页得到 200，A 导航到 B 的页面成功（地址变成 B 的）; `512104e6`——隔离生效（下面几项），但插件页面的五条命令全部被拒; 最终代码 `9135e886`——两个页面分别在 `http://slab-plugin.probe-a` 与 `http://slab-plugin.probe_b`，A 读 B 的键是 `null`，`fetch` 得到 403，导航被拦（A 还在自己页面上），重启应用之后 B 自己的键还在，五条命令都被放行（`plugin_call`、`listen`、`unlisten`、`theme_snapshot` 在页面上调用过，`unlisten` 停掉的监听之后没有再收到事件; `plugin_pick_file` 走到了清单检查——探针插件没有声明 `files.read`，在弹窗之前返回了错误，文件选择框本身没有看），B 调 A 的函数被拒; 带下划线的 id 与 64 个字符的 id 都挂上了、各在自己的 origin 下。**代价与行为变化（需要用户确认）:** ① 插件在旧地址下存的 `localStorage` / IndexedDB 留在磁盘上，插件读不到，也没有删（第 5 节第 74 项）; ② id 是 `localhost` 或带别的字符的插件从此不挂载; ③ Windows 上插件页面在 Tauri 的权限判定里算远程页面，页面地址的形式以后要是变了（比如启用 https 形式），能力文件的名单要跟着改——守卫测试只钉着现在这一条; ④ WebView2 上页面脚本直接把地址换成 `slab-plugin://…` 加载不出来，只有改写后的 `http://slab-plugin.<id>/…` 能加载，宿主两种写法都认。**没有验证到的:** macOS / Linux 上的存储隔离，以及配置了管理令牌、带目录启动这些真实使用形态下的表现。

- **严重度:** Low
- **置信度:** CONFIRMED（Windows 上的地址改写来自 wry 源码，slab 侧没有分数据目录）；WebView2 上两个 WebView 实际共用存储这一点没有实测；macOS / Linux 没有核实
- **位置:**
  - 插件页面地址形如 `slab-plugin://localhost/<id>/<entry>` [`bin/slab-app/src-tauri/src/plugins/protocol.rs:122-124`](../../../bin/slab-app/src-tauri/src/plugins/protocol.rs#L122-L124)
  - Windows 上 wry 把自定义协议地址改写成 `http(s)://<协议名>.localhost/…`（`wry-0.57.0/src/custom_protocol_workaround.rs:21-27`、`webview2/mod.rs:584-591`）；slab 自己的代码也认这个形式 [`protocol.rs:138-147`](../../../bin/slab-app/src-tauri/src/plugins/protocol.rs#L138-L147)
  - 每个插件的 WebView 是主窗口的子 WebView，创建时没有指定独立的数据目录或隐身模式 [`bin/slab-app/src-tauri/src/plugins/view.rs:78-86`](../../../bin/slab-app/src-tauri/src/plugins/view.rs#L78-L86)
  - 导航放行任意 `slab-plugin:` 地址 [`protocol.rs:138-141`](../../../bin/slab-app/src-tauri/src/plugins/protocol.rs#L138-L141)
- **现象:** origin 由协议、主机、端口决定，插件 id 只出现在路径里。Windows 上所有插件页面的 origin 都是 `http://slab-plugin.localhost`（启用 https 形式时是 `https://`），又共用同一个用户数据目录，所以 `localStorage`、IndexedDB、Cookie 在所有插件之间是同一份。任何插件都能读出、改写别的插件存在里面的内容（令牌、偏好）。另外 `is_allowed_navigation` 对所有 `slab-plugin:` 地址放行，插件 A 的 WebView 可以导航到插件 B 的入口页。
- **触发场景:** 先安装并打开过一个在 `localStorage` 里存了令牌的插件 B，再安装任意插件 A。A 的脚本执行 `localStorage.getItem(…)` 就能读到 B 的令牌。
- **为何无守卫:** 权限清单逐项授权了网络、文件与本地 API，页面存储却没有按插件划分。导航到别的插件页面本身不会带来额外权限: 命令归属仍按 WebView 标签算（[`plugins/mod.rs:194-212`](../../../bin/slab-app/src-tauri/src/plugins/mod.rs#L194-L212)），在 A 的 WebView 里打开的 B 页面拿不到 B 的身份；读取别的插件的资源文件也会被插件页面 CSP 的 `connect-src` 拦住。问题在存储互通。
- **修复方向:** 让每个插件成为不同的 origin（例如把插件 id 放进主机名 `slab-plugin://<id>/`，wry 的改写会得到 `http://slab-plugin.<id>/`），或者给每个插件的 WebView 指定独立的数据目录；导航只放行本插件自己的前缀。
- **来源:** 第 5 节待确认项第 3 项，收尾复核时转为正式条目；第一阶段遗留的线索"`is_allowed_navigation` 放行任意 `slab-plugin:` URL"并入本条。

---

### 配置与工作区

<a id="cfg-01"></a>
#### CFG-01 · 更新 `providers.registry` 时密钥占位符按"数组下标"兜底回填，会把其他厂商的真实密钥复制进新条目

- **修复（2026-11-28，`3e46570d`）:** 去掉下标兜底，数组元素只按 `id` 对应。占位符找不到对应条目时不再悄悄存成空值，而是拒绝保存（400），提示给新建或改过 id 的条目重新输入密钥。修改前的复现: "新增一条"与"把第一条改成另一个 id 与地址、密钥框不动"这两种保存在旧代码上都成功。修改后两次都被拒绝，文件里仍是原来那一条、密钥未变; "改显示名、密钥框不动"的正常保存照旧成功。

- **严重度:** Medium
- **置信度:** CONFIRMED
- **位置:** [`crates/slab-config/src/pmid_service.rs:1368-1380`](../../../crates/slab-config/src/pmid_service.rs#L1368-L1380)，调用点 [`pmid_service.rs:1298-1317`](../../../crates/slab-config/src/pmid_service.rs#L1298-L1317)
- **代码:**
  ```rust
  1377:  setting_object_string(requested, "id")
  1378:      .and_then(|id| values.iter().find(|value| setting_object_string(value, "id") == Some(id)))
  1379:      .or_else(|| values.get(index))
  ```
- **现象:** 设置接口对密钥只返回占位符 `[REDACTED_SECRET]`，更新时再按 schema 用当前真实值把占位符换回去。数组元素的匹配规则是"先按 `id` 找，找不到就取同下标的现有元素"。`providers.registry` 在界面上是一个可直接编辑的多行 JSON 文本框。用户照着外部说明粘贴一条新厂商配置（`id` 是新的、`api_key` 保留了占位符）时，新条目会被填入当前同下标那个厂商的真实密钥；随后服务端用这个密钥向新条目的 `api_base` 发请求。
- **触发场景:** 用户在设置里粘贴一段"添加 XX 模型服务"的 JSON，其中 `api_base` 指向第三方或被篡改的地址、`api_key` 为占位符 → 请求真实发出时携带的是用户另一家厂商的密钥。
- **为何无守卫:** `restore_secret_leaf` 只判断"请求值是否等于占位符"，不校验条目身份；下标兜底没有"仅当 `id` 相同"的限制。
- **修复方向:** 删除下标兜底——`id` 匹配不上时保留占位符并拒绝保存，提示该条目需要重新输入密钥。
- **第五阶段补充（2026-11-28）:** 触发描述要改。两个官方客户端对 `providers.registry` 用的都是表单式编辑器，不是多行 JSON 文本框: 桌面端 [`cloud-provider-field.tsx:107-162`](../../../packages/slab-ui/src/pages/settings/components/cloud-provider-field.tsx#L107-L162)、移动端 [`cloud_provider_field.dart:100-135`](../../../flutter/slab-mobile/lib/features/settings/cloud/cloud_provider_field.dart#L100-L135)。新增的条目不带占位符，"照着说明粘贴一段 JSON"的形态在界面上并不存在。界面上能走到的是另一种: 编辑一个已有条目时把 id 和 `api_base` 改成另一家服务，密钥框不动（里面显示的是占位符）——id 匹配不上就按下标回填，旧密钥跟着去了新地址。粘贴 JSON 的形态只能经设置 API 触发。修复方向不变。

<a id="cfg-02"></a>
#### CFG-02 · 覆盖层模式下密钥明文写入项目目录里的 `.slab/settings.json`，而该目录没有任何 git 忽略规则

- **修复（2026-12-13，`ff302df3`）:** 按取舍 F、G 做。[`workspace/mod.rs`](../../../crates/slab-app-core/src/domain/services/workspace/mod.rs) 的 `ensure_workspace_settings` 现在在写出 `settings.json` 之后调用新加的 `ensure_workspace_gitignore`，在 `.slab/.gitignore` 里写下三条规则——`/settings.json`、`/workspace.json`、`/artifacts/`，标题一行保留（`# Local Slab workspace state`）; 宿主带目录参数启动与服务端的 `POST /v1/workspace/open` 都经过这个函数，所以两条路径都有了。文件已经存在时保留每一行（包括用户自己写的），只补上缺的规则（按整行比较），并按这个文件自己的换行风格写回; 三条都在时什么都不写。宿主那个没有调用者的 `bootstrap_slab_directory_at`（[`health.rs`](../../../bin/slab-app/src-tauri/src/health.rs)）改成经同一个函数写同一份内容，原来那个只有标题的常量删掉了。**条目要更正的一处:** 审计说"宿主生成的 `.slab/.gitignore` 标题写着 Local Slab workspace state 却没有任何规则"。那个模板属于 Tauri 命令 `bootstrap_slab_directory`，它在全仓库没有调用者（只在 `lib.rs` 里注册）; 带目录参数启动时实际走的是宿主调用的 `ensure_workspace_settings`，这条路根本不写 `.gitignore`，服务端的 `open_workspace` 走的是同一个函数——两种形态下都没有 `.gitignore`，比条目写的多一层。另外条目的修复方向里列的"`*.db`、记忆与 rollout 目录"对不上现状: 数据库、rollout、记忆、日志都在 app home，`<工作区>/.slab/` 下代码里会出现的只有 `settings.json`、`artifacts/<thread_id>/`（工具溢出的完整输出，含对话内容）与旧版的 `workspace.json`。回归测试: `slab-app-core` 的 `ensure_workspace_settings_writes_gitignore_rules` 修改前失败在"读不到 `.slab/.gitignore`（os error 2）"，`ensure_workspace_settings_appends_missing_gitignore_rules_and_keeps_user_lines` 修改前失败在内容上（只有用户的两行，缺三条规则）; `slab-app` 的 `bootstrap_adds_missing_gitignore_rules_to_an_existing_file` 是新加的，`cargo test -p slab-app` 只在修改后跑了一次（这个测试二进制光链接就要十分钟以上），没有修改前的记录。运行时对照（真实构建，修复前 `8106208d`、修复后 `4a24eade`; 每个工作区用独立的进程、设置与数据库）: 新开一个工作区——修复前 `.slab/.gitignore` 不存在，修复后是标题加三条规则; 预先放一份只有旧标题的文件——修复前原样不动，修复后补上三条规则、标题还在; 预先放一份带用户自己两行的文件（`# my notes`、`settings.local.json`）——修复后用户的两行在前、三条规则追加在后。明文密钥这一半两边一样: 在覆盖层模式下 PUT 一个假的 `server.admin.token`，工作区的 `settings.json` 里有这个字符串（用的是假令牌，值不记），所以忽略规则是必要的。`git` 真的会不会忽略这些文件没有在仓库里试（只看了规则文本）。**按字面实现带来的副作用（请确认）:** ① `.slab/.gitignore` 写不了（目录只读、文件被占用）时，`ensure_workspace_settings` 返回错误，打开工作区整个失败——位置在迁移之后、改根之前（旧工作区的线程已被中断）; 以前这个位置只有 `settings.json` 写不了才会失败。② 规则只覆盖 `.slab` 里面的三样; 用户自己在这份文件里写了别的行时原样保留，不会被告知。③ 不经 `ensure_workspace_settings` 的路径（独立的 `slab-server` 设了 `SLAB_SETTINGS_OVERLAY_PATH` 指向一个还不存在的文件，之后由 provider 第一次写设置时建出 `.slab/`）仍然没有 `.gitignore`——只读了代码，没有运行。

- **严重度:** Medium
- **置信度:** CONFIRMED
- **位置:**
  - 覆盖层模式下写目标就是覆盖层文件 [`crates/slab-config/src/provider.rs:121-124`](../../../crates/slab-config/src/provider.rs#L121-L124)、[`provider.rs:268-270`](../../../crates/slab-config/src/provider.rs#L268-L270)
  - 宿主写入的 `.gitignore` 模板只有一行注释 [`bin/slab-app/src-tauri/src/health.rs:127`](../../../bin/slab-app/src-tauri/src/health.rs#L127)
  - 服务端创建工作区设置时不写 `.gitignore` [`crates/slab-app-core/src/domain/services/workspace/mod.rs:98-106`](../../../crates/slab-app-core/src/domain/services/workspace/mod.rs#L98-L106)
- **代码:**
  ```rust
  127:  const SLAB_GITIGNORE: &str = "# Local Slab workspace state\n";
  ```
- **现象:** 带目录参数启动应用时（覆盖层模式），`providers.registry`、`server.admin.token`、websearch 凭据等所有设置修改都以明文写入 `<工作区>/.slab/settings.json`（占位符已在 `update_setting` 中换回真实值）。该文件位于用户的项目仓库内。宿主生成的 `.slab/.gitignore` 标题写着"Local Slab workspace state"却没有任何规则，等于什么都不忽略；服务端路径则根本不创建该文件。用户一次 `git add .` 就会把云厂商密钥提交进仓库。
- **修复方向:** `.gitignore` 模板补上实际规则（至少 `settings.json`、`*.db`、记忆与 rollout 目录）；或把含密钥的设置固定写入全局文件，覆盖层只承载非敏感项。

<a id="svc-02"></a>
#### SVC-02 · 运行期切换工作区不会切换设置覆盖层：工作区级设置继续读写上一个工作区，或完全失效

- **修复（2026-12-13，`a13bb1b5`）:** 按取舍 D、E 做，换源放在 `slab-config`（设置文档归它所有，app-core 只做接线）。[`provider.rs`](../../../crates/slab-config/src/provider.rs) 的 `SettingsDocumentProvider` 不再把覆盖层路径放在不可变的字段里: 路径与文档、覆盖、告警、文件指纹一起放进运行时状态（`SettingsRuntimeState`），`set_overlay_path` 换源——按启动时相同的恢复策略读入新源，读不进来时保持原来的源并返回错误; 每次读写之前按文件指纹重读的那一步（`reload_if_changed`）跟着当前的路径走，`update` 有覆盖层时写覆盖层、没有时写全局文件。`PmidService` 被所有持有者以 `Arc` 共享，它的 `set_overlay_path` 换完立刻 `refresh()`，所以 `AppContext.pmid` 的每个持有者看到的都是同一个新源。接线: [`settings.rs`](../../../crates/slab-app-core/src/domain/services/settings.rs) 的 `SettingsService::switch_workspace_overlay`——进程启动时带着覆盖层（`settings_overlay_path` 有值）才有动作，不带的不做任何事，行为与以前一样; [`open_workspace`](../../../bin/slab-server/src/api/v1/workspace/handler.rs) 在迁移之后、改根之前把覆盖层换成新工作区的 `.slab/settings.json`，`close_workspace` 换回 `None`（读写回落到全局文件，下次打开再换过去）; `GET /v1/workspace` 的 `settingsOverlayPath` 与诊断接口里的 `settings_overlay_file` 报的是当前生效的那一个，不再是启动时的那一个。REST 的形状与 harness 的消息类型都没有变，没有跑 `gen:api`、`gen:harness`。`slab-config` 的 README 补了一段。**条目要补的两处（没有修）:** (a) e2e 基座把两份内容相同的设置文档分别交给 `--settings-path` 与 `--settings-overlay-path`，这个缺陷在 e2e 里被掩盖——e2e 基座没有动，见第 5 节第 64 项。 (b) 助手页切工作区只让工作区状态的查询失效，不让设置的查询失效——桌面端没有动，见第 5 节第 63 项。回归测试: `slab-config` 七条（`provider.rs` 里 `set_overlay_path_moves_reads_and_writes_to_the_new_overlay`、`set_overlay_path_to_none_reads_and_writes_the_base_file`、`set_overlay_path_without_a_file_reads_the_base_document`、`set_overlay_path_keeps_the_previous_source_when_the_overlay_is_unreadable`、`set_overlay_path_is_seen_by_every_holder_of_the_provider`、`an_overlay_set_later_is_reloaded_when_its_file_changes`; `pmid_service.rs` 里 `set_overlay_path_moves_every_holder_to_the_new_overlay`）都用到新接口，修改前没有留下失败记录。`slab-server` 的 route_tests 里三条，测试支座加了一个可以指定覆盖层的旋钮（`TestServerOptions.settings_overlay_path`）: `workspace_open_moves_the_settings_overlay_to_the_new_workspace` 与 `workspace_close_drops_the_settings_overlay_until_the_next_open` 修改前都失败在文件内容上——打开 B 之后 PUT 的 `logging.level` 落在 A 的文件里; 关闭工作区之后 PUT 的值仍写进 A 的文件。要说明一处: 留下失败记录的那一版测试按子串断言，关闭那一条的红跑失败在"A 的文件里出现了 `error` 这个子串"上，而全局设置文档本来就带着一个含这个词的字段名（`cloud_http_trace`），所以提交的版本改成解析出 `logging.level` 再比较; 修改前没有用提交的版本重跑。`workspace_open_leaves_the_base_settings_in_charge_without_an_overlay` 修改前后都通过，它钉的是不带覆盖层的进程行为不变。运行时对照（真实构建，修复前 `8106208d`、修复后 `4a24eade`; 带 `--settings-overlay-path <A>/.slab/settings.json` 与 `--workspace-root <A>` 启动，脚本化场景）: `PUT /v1/settings/logging.level = debug`——两边都写进了 A 的文件; `POST /v1/workspace/open` 到 B，再 PUT 成 `warn`——**修复前仍写进 A 的文件（A 变成 `warn`，B 的文件里没有这个键），修复后写进 B 的文件（B 是 `warn`，A 保持 `debug`）**; 两边 `GET /v1/settings/logging.level` 读到的都是 `warn`; `GET /v1/workspace` 报的覆盖层——修复前仍是 A 的文件，修复后是 B 的文件。**按字面实现带来的副作用（请确认）:** ① 覆盖层模式下，在 A 里改过的设置写在 A 的文件里，切到 B 之后不再生效，回到全局文件的值。② 桌面宿主出示管理令牌时按"覆盖层优先"读的是启动时那一个覆盖层（[`setup/admin_token.rs:16-38`](../../../bin/slab-app/src-tauri/src/setup/admin_token.rs#L16-L38)）; 服务端换了覆盖层之后两边读的不是同一份文件——令牌只写在后来打开的工作区的文件里时，宿主自己发的请求会得到 401（只读了代码，没有在真实的桌面应用里跑，见第 5 节第 59 项）。③ 新工作区的 `.slab/settings.json` 读不出来（不是合法的 JSON）时，打开工作区在迁移之后、改根之前失败，根还是原来的工作区（迁移已经做过: 旧工作区的线程已被中断），而不是切过去之后设置才失效。④ 切换时只重新读了权限、离线、shell 与记忆这几项配置并重建工具，钩子没有重新装载（那要等下一次保存设置或插件变化触发的重新加载）: 上一个工作区的覆盖层里配的钩子，切走之后还在生效，直到下一次重新加载——只读了代码，没有在界面上看。

- **严重度:** Medium
- **置信度:** CONFIRMED
- **位置:**
  - 覆盖层路径只在宿主启动时按命令行参数计算一次 [`bin/slab-app/src-tauri/src/workspace.rs:22-58`](../../../bin/slab-app/src-tauri/src/workspace.rs#L22-L58)，服务进程只拉起一次 [`bin/slab-app/src-tauri/src/lib.rs:60-76`](../../../bin/slab-app/src-tauri/src/lib.rs#L60-L76)
  - 前端切换工作区走 HTTP [`packages/slab-core/src/workspace/bridge.ts:231-238`](../../../packages/slab-core/src/workspace/bridge.ts#L231-L238)，服务端只更新 `workspace_root` [`workspace/handler.rs:186-233`](../../../bin/slab-server/src/api/v1/workspace/handler.rs#L186-L233)
  - 有覆盖层时所有设置写入落到覆盖层 [`provider.rs:163-165`](../../../crates/slab-config/src/provider.rs#L163-L165)
- **现象:** `config.settings_overlay_path` 是不可变的启动参数，`PmidService` 启动时加载一次，之后每 5 秒只做指纹比对刷新。因此:
  - **带目录参数启动**（`slab-app <dir>`）后在界面里切到工作区 B: B 的 `.slab/settings.json` 从未被读取，A 的覆盖值仍然生效，且此后在设置页做的所有修改都写进 A 的文件。
  - **不带参数启动**（常规方式）后在界面里打开任意工作区: `open_workspace` 调用 `ensure_workspace_settings` 在工作区里建了 `.slab/settings.json`，但服务端没有覆盖层，这个文件除插件偏好外没有任何消费者。
- **修复方向:** 把覆盖层路径放进可变的应用状态，`open_workspace` 时原子地重建 `SettingsDocumentProvider`；或约定切换工作区必须由宿主带新参数重启服务进程。与 POL-01 是同一个根因：工作区切换只更新了 `workspace_root` 一把锁，其余按工作区初始化的状态都留在了旧值上。

---

### Agent 核心与基础设施

<a id="agt-01"></a>
#### AGT-01 · `shutdown` 在"回合已结束、收尾钩子仍在运行"的窗口里会脱钩运行任务并返回错误

- **严重度:** Low（窗口窄，但后果是并发与状态覆盖）
- **置信度:** CONFIRMED
- **位置:** [`crates/slab-agent/src/control.rs:857-867`](../../../crates/slab-agent/src/control.rs#L857-L867)；状态迁移表 [`crates/slab-agent/src/state.rs:52-76`](../../../crates/slab-agent/src/state.rs#L52-L76)
- **代码:**
  ```rust
  858:  let entry = self.threads.write().await.remove(thread_id).ok_or_else(...)?;
  ...
  867:  entry.state().transition(ThreadStatus::Shutdown)?;
  ```
- **现象:** 线程注册表里的 `Live` 条目在 `run()` 的收尾阶段（持久化终态 + `OnAgentEnd` 钩子，如记忆抽取）期间仍然存在，此时状态机已是终态——`queue_input` 与 `resume_thread` 都有专门分支处理这个窗口（[`control.rs:818-820`](../../../crates/slab-agent/src/control.rs#L818-L820)、[`control.rs:745-754`](../../../crates/slab-agent/src/control.rs#L745-L754)）。迁移表规定终态不能再迁移，所以 `shutdown` 在这个时机调用时:
  1. 第 858 行已把条目移除；
  2. 第 867 行返回 `InvalidStateTransition`，`?` 提前返回；
  3. 被移除的条目连同其中的 `join` 句柄一起被丢弃——运行任务被脱钩；第 910 行的 `clear_thread_mode` 被跳过；调用方收到错误。

  随后若在同一会话再发消息，`resume_thread` 找不到旧条目，也就拿不到 `previous_join` 去等待上一轮收尾结束（[`control.rs:761-774`](../../../crates/slab-agent/src/control.rs#L761-L774) 正是为此设计的），旧收尾的终态持久化与事件可能覆盖新回合的状态。
- **修复方向:** 先迁移状态、成功后再移除条目；或把终态条目视为"已停止"——移除、带上宽限期等待其 `join`、清理线程模式后正常返回 `Ok`。

<a id="evt-01"></a>
#### EVT-01 · 事件中心每线程通道永不回收

- **修复（2026-11-28，`838c0c0e`; 三个回归测试随 `df9e8522` 先一步进入仓库）:** 线程不处于 `pending` / `running` / `interrupting`、并且已经没有订阅者时开始计时，空闲满 10 分钟的通道连同回放历史一起移除; 清理在新建通道时顺带执行，读取快照不再顺手创建通道。回归测试 3 个（`cargo test -p slab-app-core event_hub`）: 没有监听者的空闲通道被回收、有监听者的通道永不回收、读取未知线程的快照不分配通道。修改前的复现: 三个测试在旧代码上都失败，回收那一个里 33 个空闲线程的通道一个都没被移除。**没有回收的部分**是持久化那一侧: `persistence_senders` / `persistence_replay` 的每线程条目和常驻的落盘任务仍然只增不减，见第 5 节新增的第 21 项。

- **严重度:** Low（随运行过的线程数线性增长的内存）
- **置信度:** CONFIRMED
- **位置:** [`crates/slab-app-core/src/infra/agent/event_hub.rs:87`](../../../crates/slab-app-core/src/infra/agent/event_hub.rs#L87)、[`event_hub.rs:638-640`](../../../crates/slab-app-core/src/infra/agent/event_hub.rs#L638-L640)、[`event_hub.rs:319-329`](../../../crates/slab-app-core/src/infra/agent/event_hub.rs#L319-L329)
- **现象:** `channels` 是进程级的 `DashMap<线程 id, EventChannel>`，`channel()` 用 `or_insert_with` 创建后从不移除（全文件没有针对它的 `remove` / `retain`）。每个通道持有一个 broadcast 环和一个最多 256 条的 `msg_history`，其中包含带完整工具输出的 `ItemCompleted` 事件。每个子代理都是一个新线程 id，所以长时间运行的会话里这份缓存只增不减。`persistence_replay` 同理。harness 一侧的注释（[`session.rs:192-196`](../../../bin/slab-server/src/api/v1/agent/harness/session.rs#L192-L196)）也承认"hub 订阅从不自我移除"。
- **修复方向:** 线程进入终态且订阅者归零时移除通道，或给 `msg_history` 设空闲过期。

---

### 前端与移动端

<a id="fe-01"></a>
#### FE-01 · 所有 JSON-RPC 请求共用 30 秒超时，但 `turn/start` 要等模型下载并加载完、`thread/compact/start` 要等 LLM 摘要完才应答

- **修复（2026-12-06，`c971fbfa`）:** 服务端的 `turn/start` 立即应答（`turn.status: "queued"`），模型在后续任务里准备，`model/load/*` 通知照旧; 加载失败时不创建回合、不落库，两个客户端把 `model/load/completed`（status 为 error）当作这次发送的结束。模型就绪之后回合才启动，除非这期间线程被打断或客户端的套接字已经关闭; 被打断的补发一条 `turn/completed`（interrupted），因为客户端已经被告知这一轮排上了。客户端一侧: 桌面端等模型就绪才确认这一轮，加载失败时草稿回到输入框; `thread/compact/start` 在两端都等 10 分钟; `turn/start` 超时后补发一条 `turn/interrupt`（服务端可能还在准备模型）; 移动端 REST 的加载、切换、卸载等 30 分钟。取舍 F–K，方案经用户确认。回归测试: slab-server 的 `turn_start_answers_before_the_model_is_ready_and_reports_a_failed_load`、`turn_start_with_an_unknown_model_is_reflected_in_the_reply`（修改前都失败: 前者 `turn/start` 把加载失败当作自己的应答返回，后者未知模型也启动了后台任务）; 前端 `harness-transport.test.ts` 3 条、`conversation-controller.test.ts` 1 条、`harness-client.test.ts` 1 条，移动端 `conversation_controller_test.dart` 2 条（加载失败后这一轮应回到 idle; 超时后应补发 `turn/interrupt`），修改前都是行为层面的失败。运行时验证（真实构建的 `slab-server`，Qwen2.5-0.5B）: 修复后需要加载的 `turn/start` 在 1–2 毫秒内应答 `queued`，随后是 `model/load/delta` 与 `model/load/completed`，加载被拒时 `model/load/completed` 报 error; 修复前同样的 `turn/start` 被加载占住 0.63–0.66 秒。**没有验证到的: 两个客户端界面上的表现**——加载进度、失败后草稿回填、超时后的 `turn/interrupt`、手动压缩的 10 分钟等待都只有单元测试; 没有手机，桌面端也没有在界面上试。字面实现带来的行为，留给用户确认: 桌面端要等模型就绪才确认这一轮; 加载期间按停止会跳过这一轮，草稿不放回输入框; `thread/compact/start` 超时后"压缩中"的标记保留到下一次 resume 成功; 移动端 REST 的 30 分钟同时盖住了等响应头与两次收包之间的间隔。

- **严重度:** High
- **置信度:** CONFIRMED（两侧代码）；实际界面表现未在真机复现
- **位置:**
  - 统一超时 [`packages/slab-core/src/harness/harness-client.ts:77-78`](../../../packages/slab-core/src/harness/harness-client.ts#L77-L78)、[`harness-client.ts:276-278`](../../../packages/slab-core/src/harness/harness-client.ts#L276-L278)；移动端 [`flutter/slab-mobile/lib/data/harness/harness_client.dart:67`](../../../flutter/slab-mobile/lib/data/harness/harness_client.dart#L67)
  - 服务端 `turn/start` 在应答前同步等待模型就绪 [`harness/body.rs:83`](../../../bin/slab-server/src/api/v1/agent/harness/body.rs#L83)、[`body.rs:243-342`](../../../bin/slab-server/src/api/v1/agent/harness/body.rs#L243-L342)
  - 服务端 `thread/compact/start` 同步等待压缩结果 [`body.rs:555-570`](../../../bin/slab-server/src/api/v1/agent/harness/body.rs#L555-L570)
  - 客户端对 `turn/start` 失败的处理 [`harness-transport.ts:254-273`](../../../packages/slab-core/src/harness/harness-transport.ts#L254-L273)；对压缩失败的处理 [`conversation-controller.ts:1315-1362`](../../../packages/slab-core/src/harness/conversation-controller.ts#L1315-L1362)
- **现象:**
  - **发送消息。** 选了一个尚未下载的模型（或冷启动加载超过 30 秒的大模型）直接发送时，服务端先下载、再加载，期间通过 `model/load/delta` 推送进度，加载完成后才对 `turn/start` 应答。客户端在 30 秒处单方面判定 `harness request timed out: turn/start`，弹出错误通知、把流以 `finishReason: "error"` 结束并退订通知。服务端并不知道这件事，加载完成后照常启动回合——界面显示"发送失败"，而 Agent 实际在后台跑完了这一轮，回答没有进入消息流，要重新进入会话才看得到。
  - **手动压缩。** `compactThread` 把任何错误都当作"压缩没有发生"并移除进度标记，但服务端的摘要调用在客户端超时后仍会完成并落盘，界面状态与服务端实际历史就此分叉。
- **为何无守卫:** 超时按方法统一设置，没有为长耗时 RPC 开口子；客户端超时后也不向服务端发 `turn/interrupt`。
- **修复方向:** `turn/start` 改为立即应答（把模型准备做成通知驱动的前置阶段，或由客户端显式调用可轮询的 `model/load`），至少也要让这两个方法不设超时或使用分钟级超时。
- **第五阶段补充（2026-11-28）:** 移动端模型页的加载 / 切换 / 卸载走 REST（[`flutter/slab-mobile/lib/data/rest/rest_client.dart:178-188`](../../../flutter/slab-mobile/lib/data/rest/rest_client.dart#L178-L188)），dio 客户端的 `receiveTimeout` 也是 30 秒（[`flutter/slab-mobile/lib/core/network/slab_dio.dart:30-31`](../../../flutter/slab-mobile/lib/core/network/slab_dio.dart#L30-L31)）。服务端的加载要等加载完才应答，冷启动超过 30 秒的大模型在手机上显示为 "network error"，服务端照常把它加载完。

<a id="mb-01"></a>
#### MB-01 · 移动端重连循环在"拨号超时"后终止，且 `_handleClosed` 不校验是哪个套接字关闭

- **修复（2026-11-28，`922bb937`）:** 拨号本身失败（包括超时）时重连链不再断掉: 重连定时器的回调里，`open()` 失败后会再次安排重连; `_handleClosed` 只处理当前套接字的关闭，握手没完成就被替换掉的旧套接字关闭时不动新套接字; 重新拨号前先关掉被放弃的旧套接字。拨号超时（默认 5 秒）与单次请求超时（默认 30 秒）成为构造参数，测试用短超时。回归测试 2 个（`bun run test:mobile`）: 拨号超时后仍然重试到连上; 握手失败的旧套接字不能拆掉接替它的新套接字。修改前的复现: 两个测试在旧代码上都失败。没有在真机上验证。

- **严重度:** Medium
- **置信度:** CONFIRMED
- **位置:** [`harness_client.dart:174-201`](../../../flutter/slab-mobile/lib/data/harness/harness_client.dart#L174-L201)、[`harness_client.dart:150-158`](../../../flutter/slab-mobile/lib/data/harness/harness_client.dart#L150-L158)
- **代码:**
  ```dart
  198:  // Reuse the shared open() gate; a failure falls back into _handleClosed.
  199:  open().catchError((Object _) {});
  ...
  151:  final socket = await _socketFactory(_wsUri).timeout(_wsOpenTimeout);
  ```
- **现象:**
  1. 重连定时器回调里的 `open()` 失败时，注释说"失败会回落到 `_handleClosed`"从而继续退避重连，但 `_handleClosed` 只在套接字关闭时触发。拨号本身超过 5 秒（移动网络的常态）时 `_socketFactory` 抛出 `TimeoutException`，此时还没有任何套接字，`_handleClosed` 不会被调用——重连链在第一次拨号失败后就断了，状态停在 `opening`，界面一直显示"连接中"，直到用户下一次操作触发 `open()`。文件头承诺的"指数退避重连"在最常见的失败形态下不成立。
  2. `_handleClosed` 直接把 `_socket` 置空、拒绝所有挂起请求并安排重连，却不检查触发它的是不是当前套接字。若拨号成功但 `initialize` 请求超时（`_openFlow` 抛错而套接字仍开着并保持监听），下一次 `open()` 会再拨一个新套接字；旧套接字之后关闭时会把新套接字的引用清掉并拒绝其上的在途请求。
- **修复方向:** 重连回调在 `open()` 失败时自行调用 `_scheduleReconnect()`；`listen` 时捕获套接字实例，`_handleClosed(socket)` 仅当 `identical(socket, _socket)` 时才改写状态；新拨号前关闭残留的旧套接字。

<a id="mb-02"></a>
#### MB-02 · 移动端重连之后，待审批的请求从界面上消失，也不会再回来

- **修复（2026-12-13，`4a24eade`）:** 按取舍 K、L 做，服务端与移动端各一半。服务端: [`event_hub.rs`](../../../crates/slab-app-core/src/infra/agent/event_hub.rs) 的 hub 在登记时把请求通知留在表里（`requests`），随挂起条目一起清除，并提供按线程列出仍然挂着的审批与问卷的读口 `pending_requests`（经 [`harness.rs`](../../../crates/slab-app-core/src/domain/services/agent/harness.rs) 暴露给网关）; [`session.rs`](../../../bin/slab-server/src/api/v1/agent/harness/session.rs) 的 `spawn_event_fanout` 在订阅之前读这份清单，重放之后把重放没有带到的那些用原来的通知方法再发一次（线程 id 改写成这条连接的），已经持有它们的客户端按 itemId 去重。编排留在 `bin/slab-server`，hub 只提供数据; 消息类型没有变，没有跑 `gen:harness`。移动端（[`conversation_controller.dart`](../../../flutter/slab-mobile/lib/domain/conversation/conversation_controller.dart)）: 重连恢复时不再清空仍然挂着的审批，文件头那段"服务端会重新请求"的注释一并改掉; 恢复到别的线程时丢下原来那个线程的审批; `turn/completed` 与 `error` 两个分支把仍然挂着的审批标成 denied（与桌面端一致）。**条目要更正的一处:** 审计说"之前发出的审批请求通知既不在快照里，也不会被重放"，只对了一半。审批请求是普通事件，发出去之后留在每线程的历史里; `thread/resume` 在没有在途输出时水位是 0，新连接从水位开始重放——挂起的审批请求会随重放再推一次。所以"服务端不重发"在常见情形（等审批、没有在途输出）不成立，卡片回不来是移动端自己清空了界面、又没清去重表。服务端真正的缺口是: 有在途输出时按水位重放，审批事件在水位之前，被精确排除; 256 条历史溢出会挤掉它; 表里没有留请求参数，想有意识地重发也发不出。**运行时对照（真实构建，修复前 `8106208d`、修复后 `4a24eade`; 脚本化的模型输出，运行时由脚本单独启动、指向临时目录里的 kv-cache）:** 开第一条 harness 连接，让一个 `sleep 1` 的审批挂起; 在第二条连接上 `thread/resume`——两边都收到了 `item/commandExecution/requestApproval`（各一条，item id 是 `e2e-shell-sleep`），从第二条连接上批准都送达，回合以 `turn/completed` 结束。也就是条目里说的常见情形修复前后一致: 修复前靠的是全量重放的副作用，修复后是契约。**"有在途输出、同时挂着审批"的那一种情形没有在真实构建上看到**: 脚本化的夹具每次响应只出一个工具调用、不带文字，构造不出这种状态，只有单元测试（`resume_resends_a_pending_approval_the_replay_starts_after`，修改前 2 秒超时后失败在"the resumed connection must be told about the pending approval"; 另一条 `resume_does_not_repeat_a_pending_approval_the_replay_carries` 钉的是重放已经带到的不再重复，修改前后都通过）。回归测试: hub 的 `pending_requests_lists_what_a_thread_is_still_waiting_for` 与 `clearing_a_thread_drops_a_request_nobody_registered` 用到了新接口，修改前没有留下失败记录; Dart 三条——`a reconnect keeps the approvals that are still pending`（修改前: 重连之后界面上一条审批都不剩）与 `a turn that ends denies the approvals it left pending`（修改前: 回合结束后审批仍是 pending）失败在行为上，`resuming another thread drops the approvals of the one left behind` 修改前后都通过。**没有验证到的:** 移动端在真机上的表现（没有手机）; 桌面端刷新页面后新窗口里的表现（服务端这一半用脚本在协议层看过，没有在界面上看）; 问卷的补发只有 hub 的单元测试，服务端与两端界面上没有看过（移动端本来就不处理问卷，见第 5 节第 62 项）。**按字面实现带来的副作用（请确认）:** ① 重连恢复之后，卡片上记的线程 id 与新连接给这个线程的 id 不一致时（新连接上先恢复了别的线程，编号会变），旧卡片被丢弃，由服务端补发的那一条顶上; 两边一致时卡片原样保留。② 一条连接恢复了线程 A 之后，界面上属于别的线程的审批被丢掉，等切回那个线程时由服务端补发。③ 补发用的是原来的通知方法，仍然持有这些审批的客户端会再收到一次，靠 itemId 去重; 不去重的第三方客户端会看到重复的卡片。顺带看到一处、没有改: 没有在途输出时 `thread/resume` 传给重放的水位是 0，而重放只取 id 大于水位的，线程有史以来的第一条事件（编号 0）不在"全量重放"里——`session.rs` 的注释把 0 说成全量重放，与代码差一条; 请求审批的通知前面至少还有 `turn/started`，所以对补发没有影响。

- **严重度:** Medium
- **置信度:** CONFIRMED
- **位置:** 重连恢复时清空界面上的审批 [`flutter/slab-mobile/lib/domain/conversation/conversation_controller.dart:316-331`](../../../flutter/slab-mobile/lib/domain/conversation/conversation_controller.dart#L316-L331)，但去重用的审批表从不清空 [`conversation_controller.dart:715-756`](../../../flutter/slab-mobile/lib/domain/conversation/conversation_controller.dart#L715-L756)、[`conversation_controller.dart:588-597`](../../../flutter/slab-mobile/lib/domain/conversation/conversation_controller.dart#L588-L597)；回合结束时不处理遗留的审批 [`conversation_controller.dart:643-650`](../../../flutter/slab-mobile/lib/domain/conversation/conversation_controller.dart#L643-L650)；服务端恢复时只给历史与在途输出的快照 [`bin/slab-server/src/api/v1/agent/harness/body.rs:582-650`](../../../bin/slab-server/src/api/v1/agent/harness/body.rs#L582-L650)、[`crates/slab-app-core/src/domain/services/agent/harness.rs:95-130`](../../../crates/slab-app-core/src/domain/services/agent/harness.rs#L95-L130)；超时后自动拒绝 [`crates/slab-app-core/src/infra/agent/event_hub.rs:772-814`](../../../crates/slab-app-core/src/infra/agent/event_hub.rs#L772-L814)
- **现象:** 文件头把这一条写成相对桌面端的有意差异: "重连恢复时清空审批，服务端会重新请求仍然挂着的那些"。实际服务端不会。
  - `thread/resume` 返回历史与在途输出的快照，新连接的转发从快照水位开始订阅。之前发出的审批请求通知既不在快照里，也不会被重放。
  - 桌面端重连时不清空审批表，所以卡片还在。移动端在重连恢复时把界面上的审批清掉，而内部去重用的 `_allApprovals` 没清: 卡片消失，用户无处批准或拒绝；就算服务端重发，也会被去重判断挡掉。
  - 结果是这次调用一直等到 300 秒超时被自动拒绝，Agent 拿到的是"用户拒绝"，接着按被拒绝的路线走完这一轮。用户只是切出去接了个电话。
  - 同一份代码在回合结束时也不把仍然挂着的审批标成拒绝（桌面端有这一步）。按"停止"打断一个正在等待审批的回合之后，卡片会留在原地，直到用户点一下。
- **触发场景:** Agent 请求审批期间连接断开并重连——切到蜂窝、应用退到后台被系统挂起后恢复。这在手机上是常规操作。桌面端刷新页面会撞上同一个服务端缺口，但桌面的常规重连不受影响。
- **修复方向:** 服务端在 resume 时重发仍然挂着的审批与问卷请求（新开的窗口也能因此接上正在等待的审批）；在那之前，移动端重连恢复时保留仍然 pending 的审批，并在回合结束时把遗留的标成拒绝。

---

### 沙盒内核

本小节回答第一阶段留下的那个问题——沙盒到底拦住了什么。结论: 沙盒只在"进程启动时带了目录参数"或"用户在工作区页打开过工作区"之后才绑定到某个根，其余状态下命令完全不经沙盒（SBX-01）。绑定之后，Windows 默认配置只有词法门禁（SBX-02），macOS 与 Linux 的 bwrap 路径才是内核强制。

<a id="sbx-01"></a>
#### SBX-01 · 沙盒的"fail-closed"闸门实际是 fail-open: 驱动为 `None` 时 shell / verify / git 工具全部回退到不隔离的 `PassThroughDriver`

- **修复（2026-12-05，`12ad744b`）:** `None` 在每一处都表示拒绝。[`spawn_sandboxed_option`](../../../crates/slab-sandboxing/src/spawn.rs)（verify 与 git 工具）返回 `PermissionDenied` 并写明原因，[`ShellExecutor`](../../../crates/slab-shell-command/src/lib.rs) 的前台与后台两条路径同样拒绝; 消费方的回退全部删掉。直通驱动改为只在一处显式发放: [`build_workspace_sandbox_driver`](../../../crates/slab-app-core/src/infra/agent/bootstrap.rs) 在没有绑定平台驱动时把它交给 `FullAccess` 基线——这个基线选择的就是不隔离。FullAccess 会话因此仍然可以在没有工作区时执行命令，其他基线在这个状态下被拒绝（已知的代价: 没开工作区时助手跑不了命令，界面上的说明不在这一轮）。工作区页面自己的 git 操作是宿主替用户执行的，经 `GitRepository::new` 显式取得直通驱动。修改前失败的测试: `ShellExecutor` 无驱动时照常执行、bootstrap 没给 FullAccess 直通驱动; 修改后五个 crate 的单测、clippy 与 `bun run test:sandbox` 全过，`test:e2e:core` 的服务端日志里没有一条拒绝。**需要用户确认的一点:** 按字面理解"`PassThroughDriver` 只在基线为 FullAccess 时使用"，FullAccess 在平台沙盒创建失败、或 `windows_setup_required` 的提权被拒时也拿到直通驱动，也就是那道 fail-closed 闸门对 FullAccess 不再拦人。若希望闸门对所有基线都生效、只放行"没有工作区"这一种情形，改动是一行。

- **严重度:** Critical
- **置信度:** CONFIRMED
- **位置:**
  - 闸门 [`crates/slab-app-core/src/infra/agent/bootstrap.rs:470-499`](../../../crates/slab-app-core/src/infra/agent/bootstrap.rs#L470-L499)、[`bootstrap.rs:657-685`](../../../crates/slab-app-core/src/infra/agent/bootstrap.rs#L657-L685)。注释与日志都把 `None` 等同于 "shell tool stays blocked": [`bootstrap.rs:466-468`](../../../crates/slab-app-core/src/infra/agent/bootstrap.rs#L466-L468)、[`bootstrap.rs:494`](../../../crates/slab-app-core/src/infra/agent/bootstrap.rs#L494)、[`bootstrap.rs:662-665`](../../../crates/slab-app-core/src/infra/agent/bootstrap.rs#L662-L665)、[`bootstrap.rs:674-679`](../../../crates/slab-app-core/src/infra/agent/bootstrap.rs#L674-L679)
  - 设置文档作出同样承诺 [`crates/slab-config/src/settings/document.rs:396-404`](../../../crates/slab-config/src/settings/document.rs#L396-L404)
  - 注册工具时不区分驱动有无: [`bootstrap.rs:239-266`](../../../crates/slab-app-core/src/infra/agent/bootstrap.rs#L239-L266)、[`runtime.rs:218-238`](../../../crates/slab-app-core/src/infra/agent/runtime.rs#L218-L238)、[`crates/slab-agent-tools/src/lib.rs:98-117`](../../../crates/slab-agent-tools/src/lib.rs#L98-L117)
  - 消费方回退: [`crates/slab-shell-command/src/lib.rs:135-147`](../../../crates/slab-shell-command/src/lib.rs#L135-L147)（前台）、[`lib.rs:186-187`](../../../crates/slab-shell-command/src/lib.rs#L186-L187)（后台）、[`crates/slab-sandboxing/src/spawn.rs:79-88`](../../../crates/slab-sandboxing/src/spawn.rs#L79-L88)（verify 与 git 工具）、[`crates/slab-git/src/repository.rs:246-256`](../../../crates/slab-git/src/repository.rs#L246-L256)
  - 回退后的执行 [`crates/slab-sandboxing/src/driver.rs:259-297`](../../../crates/slab-sandboxing/src/driver.rs#L259-L297)
- **现象:** `build_workspace_sandbox_driver` 用 `None` 表示"沙盒不可用 / 未绑定"，闸门的注释与日志把它当成"shell 工具被挡住"。但 `None` 传到 `ShellTool` / `VerifyTool` / `Git*Tool` 之后，每个消费方都把它读成"没有配置沙盒"并回退到 `PassThroughDriver`。命令以 slab-server 进程的完整权限直接启动: 没有 OS 隔离，也没有任何隔离性的 Job Object（Windows 上只带一个仅用于树杀的 KILL_ON_JOB_CLOSE，见 [`driver.rs:282-293`](../../../crates/slab-sandboxing/src/driver.rs#L282-L293)），也不经过 `validate_command`。
- **触发场景:** 产生 `None` 的四种情况，结果都是不隔离执行。
  1. 不带目录参数启动，且尚未在工作区页打开任何工作区（启动根只认显式配置，[`bootstrap.rs:232`](../../../crates/slab-app-core/src/infra/agent/bootstrap.rs#L232)）。助手默认的全局会话就处在这个状态。此时传给子进程的 `cwd` 也是 `None`，命令落在 slab-server 进程的工作目录；而文件工具把相对路径解析到线程自己的工作区（[`crates/slab-agent-tools/src/fs.rs:470-474`](../../../crates/slab-agent-tools/src/fs.rs#L470-L474)），两者不是同一个目录。
  2. 在工作区页关闭工作区之后（[`bin/slab-server/src/api/v1/workspace/handler.rs:243-249`](../../../bin/slab-server/src/api/v1/workspace/handler.rs#L243-L249) → `refresh_workspace_tools(None)`）。
  3. Linux 上既没有 bwrap 也没有 Landlock、`linux_allow_landlock_fallback` 取默认值 `true`: `DegradedLandlockRequiredExecutor` 上报 `setup_required && degraded`，闸门按设计返回 `None` 并记录 "shell tool stays blocked (fail-closed)"。实际是命令不经沙盒直接执行。
  4. Windows 开启 `windows_setup_required` 后，用户在 UAC 弹窗点了"否"，或提权超时 / ACL 失败。注释与设置文档都写着此时 shell 被挡住，实际同上。
- **为何无守卫:** `ShellTool::execute` 与工具分发层不检查驱动是否存在；执行层剩下的兜底只有 `CommandSafetyChecker`，它只拦极少数破坏性命令。`bootstrap.rs:758-761` 的测试只断言构建函数返回 `None`，没有覆盖消费方。`capabilities()` 在沙盒 crate 之外的唯一读取方是闸门自己，隔离等级不会到达 API 或界面。
- **修复方向:** 让 `None` 真正表示"拒绝执行": `ShellExecutor` 与 `spawn_sandboxed_option` 在驱动缺失时返回 `PermissionDenied`，`PassThroughDriver` 只在基线为 FullAccess 时显式选用。若全局会话确实要跑命令，就按线程工作区构建驱动，或在界面与审批卡片上明示"此会话无沙盒"。

<a id="sbx-02"></a>
#### SBX-02 · Windows 默认配置的"沙盒"只有 Job Object 加词法门禁，而词法门禁在 ReadOnly 下拦不住删除、移动、复制

- **修复（2026-12-05，`88527410`）:** 词法门禁分成两档（[`guard.rs`](../../../crates/slab-sandboxing/src/guard.rs) 的 `validate_command` 与 `validate_command_without_filesystem_isolation`），驱动按"这条路有没有 OS 文件隔离"来选; Windows 驱动在提权沙盒已经就绪时用轻的一档，否则（Job-Only、后台执行）用严的一档，选择写在 `platform/windows.rs` 的 `guard` 里。严的一档: `ReadOnly` 只放行 POL-02 那份只读白名单——白名单连同它依赖的敏感路径判定从 `slab-exec-policy` 挪到了 `slab-sandboxing`（`read_only.rs`），`slab-exec-policy` 原地再导出，"替我审批"的判定不变; `WorkspaceWrite` 另外读常见文件命令的写目标——`cp`、`mv`、`rm`、`rmdir`、`touch`、`tee`、`truncate`、`dd` 的 `of=`、`sed -i`、PowerShell 的 `Copy-Item` / `Move-Item` / `Remove-Item` / `Add-Content` / `Set-Content` / `Clear-Content` / `Out-File`（含位置参数）与 `New-Item`、`Rename-Item`、`Tee-Object`，cmd 的 `copy` / `move` / `del` / `ren` / `rmdir` / `mkdir`——按 `|`、`&`、`;`、换行拆成一条条命令来读，嵌套的 `cmd /c`、`powershell -Command`、`bash -c` 与 `sudo`、`xargs` 这类前缀也拆开，目标先按命令自带的环境与进程环境展开 `$NAME`、`${NAME}`、`%NAME%`、`$env:NAME` 和开头的 `~`，再判断是否在可写根内、是否落在受保护名字下。门禁现在先把 shell 工具加的启动器（`bash -c`、`powershell -Command`、`cmd /C`）拆掉再读模型写的那一行; 代理自己的 `git_status` / `git_diff` 工具走的是 `git -C <工作区绝对路径>`，白名单只接受相对的 `-C`，所以对不带 shell 的固定参数做了一处规范化: `-C` 的目录在工作区之内时，判白名单前把这个冗余选项去掉。代价（取舍 A、B 已定）: 这些路径上 `ReadOnly` 连 `cargo --version` 也会被拒，因为无法证明它不写。已知缺口: 解释器（`node -e`、`python -c`）、构建工具、指向别处工作树的 `git` 不解析（第 5 节第 35 项）。回归测试: `platform/windows.rs` 里三条走真实 Job-Only 驱动的测试（修改前两条失败: 只读基线下 `copy a.txt b.txt` 照常执行、退出码 0; 工作区写下 `copy a.txt ..\b.txt` 写到了工作区外面），`guard.rs` 里五条（只读白名单、文件命令的目标、仍能在工作区内执行的文件命令、变量与 `~` 展开后的位置、固定参数的判定），加上 `read_only.rs` 里随白名单搬过来的四条。改写后的沙盒 e2e（真模型，Job-Only 路径）三个用例全过。没验证到的: 提权路径上的运行时行为（提权测试按要求没有跑）; Linux 与 macOS 没有真机（macOS 关掉 `sandbox-exec` 的一侧见提交 `7ce6c889`）。

- **严重度:** High
- **置信度:** CONFIRMED
- **位置:**
  - `windows_setup_required` 默认 `false` [`document.rs:426-432`](../../../crates/slab-config/src/settings/document.rs#L426-L432) → 驱动持有 `JobOnlyExecutor::new(false)` [`crates/slab-sandboxing/src/platform/windows.rs:38-48`](../../../crates/slab-sandboxing/src/platform/windows.rs#L38-L48)
  - 该执行器只做 Job Object 树杀 [`crates/slab-windows-sandbox/src/executor.rs:92-123`](../../../crates/slab-windows-sandbox/src/executor.rs#L92-L123)；能力快照自述 `filesystem_isolation: Lexical`、`network_isolation: None`、`degraded: true` [`capability.rs:54-69`](../../../crates/slab-windows-sandbox/src/capability.rs#L54-L69)
  - 闸门对"degraded 但不要求 setup"只打一条日志就放行 [`bootstrap.rs:681-684`](../../../crates/slab-app-core/src/infra/agent/bootstrap.rs#L681-L684)
  - ReadOnly 判定 [`crates/slab-sandboxing/src/guard.rs:24-33`](../../../crates/slab-sandboxing/src/guard.rs#L24-L33)；写类清单 [`guard.rs:228-247`](../../../crates/slab-sandboxing/src/guard.rs#L228-L247)；写目标提取 [`guard.rs:249-277`](../../../crates/slab-sandboxing/src/guard.rs#L249-L277)
- **现象:** 打开工作区之后，Windows 默认配置下唯一的约束是 `validate_command`。它有两类漏洞:
  - **ReadOnly 把删除、移动、复制判成非写操作。** `is_write_like` 只认重定向目标、几个 PowerShell 开关和 10 个子串。`rm -rf src`、`Remove-Item -Recurse -Force src`、`cp a b`、`mv a b`、`touch x`、`tee f`、`Add-Content`、`Copy-Item`、`Move-Item`、`sed -i`、`node -e "fs.writeFileSync(…)"`、`git checkout -- .`、`git clean -fd`、`git stash` 都能通过。
  - **WorkspaceWrite 只检查"看得见"的写目标。** 检查对象是重定向目标、`-Path` / `-LiteralPath` 的取值和 `del` / `mkdir` / `ren` 等的位置参数。`cp id_rsa C:\Users\<u>\.ssh\`、`tee C:\Users\<u>\x`、`Set-Content x y`（位置参数）、`Move-Item a b` 都不在检查之列，可以写到工作区外或 `.git` 里。
- **触发场景:** Windows 默认配置 + 已打开工作区。
  - 基线 ReadOnly、模式为 RequestApproval / ApproveForMe / FullControl 之一: 用户审批通过的 `rm -rf src` 照常删除文件，只读沙盒本应在这里拒绝。
  - 基线 WorkspaceWrite + "替我审批": 未进破坏性清单的 `cp` / `mv` / `tee` 被自动放行（判定见 POL-02），可以把文件写到工作区外。
- **为何无守卫:** 全仓库没有代码读取 `filesystem_isolation` / `network_isolation` 来提示用户或收紧审批；设置页没有任何沙盒状态文案（`packages/slab-ui/src/pages/settings` 下检索不到 "sandbox"）。策略引擎的注释写明"符号链接解析交给沙盒"（[`crates/slab-exec-policy/src/engine.rs:319-323`](../../../crates/slab-exec-policy/src/engine.rs#L319-L323)），而这条路径上沙盒并不存在。
- **修复方向:** 短期把 `validate_command` 从黑名单改成"只放行能解析出目标的写法"，至少补齐删除 / 移动 / 复制类命令，并在 degraded 状态下于界面与审批卡片标明"未启用 OS 隔离"。长期默认启用 AppContainer 路径，前提是先解决 SBX-03 与 SBX-07。

<a id="sbx-03"></a>
#### SBX-03 · `.git` / `.slab` / `.agents` 的只读保护在四条执行路径上只有 macOS 真正强制; 经由 git hook 可以在沙盒外执行代码

- **修复（2026-12-05，`b92a8aeb`、`e746471b`、`cfec9221`）:** 四条路径里补上了三条，第四条按用户的决定这一轮不动。**宿主自己跑的 git**（`b92a8aeb`）: [`repository.rs`](../../../crates/slab-git/src/repository.rs) 里的 `GitRepository` 区分宿主驱动与代理驱动，工作区页用的那一份在每条命令上带 `-c core.hooksPath=<app_home>/no-hooks` 与 `-c core.fsmonitor=false`，diff 与读文件用 `--no-textconv --no-ext-diff`（LFS 文件的 diff 因此是指针文本，接受）; 动手前用本机的 git 验证过 hooksPath 指向空目录时 pre-commit 与 pre-push 都不运行、并且覆盖仓库自己配置的 `core.hooksPath`，`git show --textconv` 会运行 textconv 驱动而带 `--no-textconv` 时不会，外部 diff 驱动同理; fsmonitor 钩子在本机没有被触发过（只能记下"关掉之后仍然没有"）; `credential.helper`、`url.insteadOf`、`filter` 没有动。**Windows 提权路径**（`e746471b`）: `protected_path_names` 进了 `PrepareContext` 与签名过的 `Provision` 帧，守护进程在授予之后给每个已存在的 `<root>/<name>` 加一条显式的"拒绝包 SID 写入"的 ACE，排在继承来的授予之前，子项按同样的顺序继承; DACL 这一半在不提权的临时目录上用单元测试验证过（授予、撤销、拒绝 ACE 的先后），守护进程里的调用点没有在提权环境下运行过。**词法门禁**（`cfec9221`）: `git init`（为当前目录）与 `git clone … .` 算作对 `.git` 的写，两种基线下都拒绝，同 `mkdir .git`; 修改前失败: 只读与工作区写下 `git init` 都通过了门禁。**bwrap 占位: 这一轮没有做**（用户的决定）——写代码时发现 bwrap 是在挂上可写的工作区根之后才创建挂载点的，给还不存在的受保护名字挂只读占位会在宿主上留下真实的空目录，而"空的 `.git` 占位会不会让 git 把目录当成坏仓库"没有 Linux 主机无法验证; 做法与副作用记在第 5 节第 33 项。Landlock 管不到还不存在的路径，只在 `slab-linux-sandbox` 的 README 里写明。没有做的: "工作区信任"提示（取舍 D 定为不做）。没验证到的: 提权沙盒在真机上的 ACL（提权测试按要求没有跑）、bwrap 与 Landlock 的运行时行为（没有 Linux 主机）。仓库配置 `gpg.program` 加 `commit.gpgsign` 仍能让宿主的 `git commit` 执行一个程序，这一轮没有覆盖（第 5 节第 32 项）。

- **严重度:** High
- **置信度:** CONFIRMED（四条路径的代码与工作区页调用 git 的方式）；hook 被触发的具体时机取决于用户的 git 操作
- **位置:**
  - Windows: `build_prepare_context` 与 `build_spawn_request` 都不携带 `protected_path_names` [`platform/windows.rs:206-257`](../../../crates/slab-sandboxing/src/platform/windows.rs#L206-L257)；守护进程的 Provision [`crates/slab-windows-sandbox/src/daemon.rs:282-296`](../../../crates/slab-windows-sandbox/src/daemon.rs#L282-L296)；授予逻辑 [`acl.rs:244-317`](../../../crates/slab-windows-sandbox/src/acl.rs#L244-L317) 与它依赖的注释 [`acl.rs:60-67`](../../../crates/slab-windows-sandbox/src/acl.rs#L60-L67)、[`acl.rs:237-243`](../../../crates/slab-windows-sandbox/src/acl.rs#L237-L243)
  - Linux bwrap [`crates/slab-linux-sandbox/src/bwrap.rs:66-69`](../../../crates/slab-linux-sandbox/src/bwrap.rs#L66-L69)、[`bwrap.rs:121-128`](../../../crates/slab-linux-sandbox/src/bwrap.rs#L121-L128)；Landlock [`landlock.rs:149-162`](../../../crates/slab-linux-sandbox/src/landlock.rs#L149-L162)
  - macOS（到位的一侧）[`platform/macos.rs:204-216`](../../../crates/slab-sandboxing/src/platform/macos.rs#L204-L216)
  - 沙盒外的触发点: [`crates/slab-app-core/src/domain/services/workspace/mod.rs:539`](../../../crates/slab-app-core/src/domain/services/workspace/mod.rs#L539)、[`crates/slab-git/src/repository.rs:202-217`](../../../crates/slab-git/src/repository.rs#L202-L217)
- **现象:** `protected_path_names` 的本意是让工作区里的版本库元数据与 agent 配置保持只读。
  - **Windows（默认与提权路径都不强制）。** 守护进程只做两件事: 把工作区根降为 Low 完整性，给 AppContainer 包 SID 在**整个工作区根**上授予可继承的 `FILE_ALL_ACCESS`。`deny_write_low_sid` 只对 `denied_paths` 生效，而生产环境从不设置它（[`bootstrap.rs:476-484`](../../../crates/slab-app-core/src/infra/agent/bootstrap.rs#L476-L484)）。`acl.rs` 的注释声称受保护路径靠这条拒绝 ACE 保持只读，但它从未针对 `.git` 创建过。即使创建也不起作用: 它拒绝的是 Low SID，而当前子进程是带包 SID、运行在守护进程令牌下的 AppContainer 进程（[`daemon.rs:549-577`](../../../crates/slab-windows-sandbox/src/daemon.rs#L549-L577)），令牌里没有 Low SID。
  - **Linux bwrap: 只在 spawn 那一刻目录已存在时才挂只读。** `bind_protected_children` 以 `protected.exists()` 为条件。工作区根下没有 `.git`（非 git 仓库的目录）或 `.agents` 时，同一条命令里先建目录再写内容不受任何限制；要到下一条命令才会看到只读挂载。
  - **Linux Landlock 回退: 无法表达**（注释已承认），只剩词法门禁。
  - **macOS seatbelt 是唯一到位的:** literal + subpath 双重 deny，连"先删再建"也挡住。
- **触发场景:** Linux bwrap（根下无 `.git`）、Landlock 回退、Windows 任意配置下，agent 执行 `git init && git config core.hooksPath .githooks`，再写 `.githooks/pre-commit`。`validate_command` 只检查重定向目标和少数 cmdlet 的路径参数，这一串全部通过。之后用户在工作区页点"提交": `WorkspaceService::git_commit` 用不带驱动的 `GitRepository::new` 调 `git commit`，经 `PassThroughDriver` 在 slab-server 进程里以用户完整权限执行，hook 在沙盒外运行。`.agents/skills` 同理可被写入，影响后续会话加载的技能；`.slab/settings.json`（覆盖层模式下含明文密钥，见 CFG-02）在 Windows 与 Landlock 路径上可被改写。
- **为何无守卫:** 工作区页的六个 git 操作全部用 `GitRepository::new(root)`（[`workspace/mod.rs:508-552`](../../../crates/slab-app-core/src/domain/services/workspace/mod.rs#L508-L552)），既没有沙盒驱动，也没有用 `core.hooksPath` 之类的环境变量禁用 hook。agent 侧的 `git_commit` 工具虽然带驱动，但驱动可能为 `None`（SBX-01）。
- **修复方向:** Windows 把 `protected_path_names` 传进 `PrepareContext`，在授予根之后对 `<root>/<name>` 下一条显式的"拒绝包 SID 写入"ACE。bwrap 路径对尚不存在的受保护名放只读空节点占位，使其不可创建。Landlock 路径在文档与界面标明不受保护。工作区页调用 git 时统一指定空的 hooks 目录。

<a id="sbx-04"></a>
#### SBX-04 · Linux Landlock 回退把 ReadOnly 与 WorkspaceWrite 并列处理: 只读基线下工作区和临时目录仍然可写

- **修复（2026-11-28，`df9e8522`）:** `ReadOnly` 不再并入 `WorkspaceWrite` 的分支: 只读基线下只授予根目录的读权限，工作区和临时目录都不授予写权限。路径授权的计算拆成纯函数 `path_grants`，三种策略各有一个单元测试。**这台机器是 Windows，这些测试没有运行过**: 只做了以 `x86_64-unknown-linux-gnu` 为目标的类型检查（用 rustc 直接编译该文件和它的依赖，测试代码一并通过）。报告 3.3 的手动验证（没有 bwrap 的 Linux 上，只读基线下 `touch x` 被内核拒绝）同样没有做，留给有 Linux 环境的时候。

- **严重度:** High
- **置信度:** CONFIRMED
- **位置:** [`crates/slab-linux-sandbox/src/landlock.rs:144-162`](../../../crates/slab-linux-sandbox/src/landlock.rs#L144-L162)
- **代码:**
  ```rust
  149:  SandboxPolicyMirror::WorkspaceWrite | SandboxPolicyMirror::ReadOnly => {
  151:      add_path(Path::new("/"), read)?;
  155:      if let Some(ref root) = req.workspace_root {
  156:          add_path(root, write)?;
  157:      }
  ...
  161:      add_path(&std::env::temp_dir(), write)?;
  ```
- **现象:** 回退执行器构建规则集时把 `ReadOnly` 与 `WorkspaceWrite` 放进同一个分支，给工作区根和临时目录授予了写权限。bwrap 不可用时（未安装 bubblewrap 的主机、普通用户命名空间被禁用的环境），ReadOnly 基线从"内核拒绝一切写"变成"工作区可写"，与 bwrap 路径及其它平台的行为相反。能力快照照旧上报 `filesystem_isolation: OsEnforced`、`isolation: KernelFiltered`。
- **触发场景:** Linux 无 bwrap + Landlock 可用 + 基线 ReadOnly。用户审批通过的 `rm -rf src`、`tee x`、`cp a b` 在内核层面畅通。
- **为何无守卫:** 没有 ReadOnly 分支；该文件唯一的测试只断言探测函数不 panic（[`landlock.rs:185-190`](../../../crates/slab-linux-sandbox/src/landlock.rs#L185-L190)）。
- **修复方向:** `ReadOnly` 单独成支，只保留 `add_path("/", read)`。

<a id="sbx-05"></a>
#### SBX-05 · 网络策略在所有基线下都写死为 Blocked: Linux / macOS 连 FullAccess 也断网且无配置可放行，Windows 默认路径只靠 `http://` 子串检查

- **修复（2026-12-05，`3a524bd0`）:** 网络策略由基线决定——代理启动时构造的 `SandboxPermissions`（[`bootstrap.rs`](../../../crates/slab-app-core/src/infra/agent/bootstrap.rs) 的 `workspace_sandbox_permissions`）在 FullAccess 下是 `NetworkPolicy::Allowed`，其余两种基线是 `Blocked`，不加新设置; 各平台原本就跟着这个值走: bwrap 不再加 `--unshare-net`、seccomp 不装过滤、seatbelt 输出 `(allow network*)`（后者的 profile 另有字符串测试钉住，`7ce6c889`）。词法门禁里对 `http://`、`https://` 的子串检查删掉了，不另加联网程序名单: 命令能不能联网只由操作系统判断，读命令行分不出"连接"与"引用地址"; `Start-Process` 带网址仍然拒绝（那是在打开浏览器）。按路径说实话（三个沙盒 crate 的 README 已写明）: Windows Job-Only 路径没有任何网络隔离，能力快照自报 `network_isolation: None`; macOS 关掉 `sandbox-exec` 时同样没有; **Windows 提权路径在所有基线下仍然断网**——子进程是没有 `internetClient` 能力的 AppContainer，加上守护进程全局安装的 WFP 过滤器，两者都不读请求里的 `network_blocked`，要按策略来得两层一起改，用户的决定是这一批不动（第 5 节第 37 项）。Landlock 回退路径有网络隔离（同一个 seccomp 过滤），批次提示词里"Landlock 路径本来就没有网络隔离"的说法与代码不符。回归测试: `guard.rs` 的 `a_url_in_a_command_is_not_a_network_denial`（修改前失败: `git commit -m fix https://github.com/o/r/issues/1` 被拒）; `tests/smoke.rs` 的 `a_url_in_the_command_text_does_not_by_itself_refuse_the_command`（走真实的 Windows 驱动，修改前同样被拒; 原来的 `blocked_network_denies_http_command` 断言的正是子串检查，已替换）; `bootstrap.rs` 的 `full_access_opens_the_network_and_the_other_baselines_keep_it_closed`（新函数，修改前只到编译失败）。沙盒 e2e 的第三个用例按新行为改写（带网址的 `echo` 要能执行），真模型三个用例全过; 做这一条之前的基线运行里，第三个用例的服务端行为符合旧预期（curl 被拒），但用例本身没有收敛——本地模型在工具失败之后回了一条空消息，而等待条件要求工具之后有非空的最终回复（第 5 节第 39 项）。没验证到的: Linux 与 macOS 上 FullAccess 放行网络之后的运行时行为（没有真机）。

- **严重度:** High（收尾复核时由 Medium 上调: 在 Linux / macOS 上 FullAccess 也断网且没有配置可以放行，是常见路径上的行为错误且无绕过方式；`http://` 子串误伤在所有平台的 ReadOnly / WorkspaceWrite 下都会发生）
- **置信度:** CONFIRMED（三层代码）；各平台上命令的具体失败形态未实测
- **位置:** [`guard.rs:146-167`](../../../crates/slab-sandboxing/src/guard.rs#L146-L167)、[`bootstrap.rs:476-484`](../../../crates/slab-app-core/src/infra/agent/bootstrap.rs#L476-L484)、[`crates/slab-sandboxing/src/policy.rs:13-19`](../../../crates/slab-sandboxing/src/policy.rs#L13-L19)、[`bwrap.rs:45-47`](../../../crates/slab-linux-sandbox/src/bwrap.rs#L45-L47)、[`crates/slab-linux-sandbox/src/executor.rs:30-32`](../../../crates/slab-linux-sandbox/src/executor.rs#L30-L32)、[`seccomp.rs:55-69`](../../../crates/slab-linux-sandbox/src/seccomp.rs#L55-L69)、[`macos.rs:182-186`](../../../crates/slab-sandboxing/src/platform/macos.rs#L182-L186)
- **现象:** 生产环境构造 `SandboxPermissions` 时只覆盖 `platform`，`network` 恒为 `Blocked`、`managed_proxy` 恒为 `None`，没有任何设置可以改（全仓库没有把 `NetworkPolicy::Allowed` 赋给生产环境的地方）。三个平台对它的落实各不相同:
  1. **Linux / macOS: FullAccess 也断网。** `DangerFullAccess` 只放开文件写，网络判定不看基线: bwrap 仍加 `--unshare-net`，seccomp 仍在创建 `AF_INET` / `AF_INET6` 套接字时杀掉整个进程，seatbelt 不输出 `(allow network*)`。词法门禁对 `DangerFullAccess` 则直接放行（[`guard.rs:11-13`](../../../crates/slab-sandboxing/src/guard.rs#L11-L13)），两层假设相反。
  2. **所有平台的 ReadOnly / WorkspaceWrite: 命令文本里出现 `http://` 或 `https://` 就被拒绝，与是否联网无关。** `git commit -m "fix https://github.com/o/r/issues/1"`、`grep -rn "https://" src`、`git remote add origin https://…` 都返回 "network access is blocked by sandbox policy"；真正联网的 `curl example.com`、`pip install`、`git clone git@…`、`ssh`、`ping` 不含这两个子串，照常通过。
  3. **Windows 默认路径: 没有任何 OS 级网络隔离。** 能力快照 `network_isolation: None`，"网络已阻断"只靠上面两个子串。
- **触发场景:** Linux 或 macOS 用户把基线设为 FullAccess 后让 agent `git clone` / `pip install` / `npm install` / `cargo build`（需要拉取依赖）: 全部失败，且没有配置可以解除。Windows 默认配置下，提交信息或文档里带一个网址的命令被误拒。
- **修复方向:** 把网络做成显式设置（FullAccess 默认放行；WorkspaceWrite 提供可选的放行或受管代理）。词法判定改用命令解析器取到被调用程序后再判断，或删除子串检查、交给 OS 层。

<a id="sbx-06"></a>
#### SBX-06 · Linux 执行器的选择只探测 bwrap 二进制是否存在: 装了但用户命名空间不可用时每条命令都失败，能力仍上报 Full，也不会退到 Landlock

- **修复（2026-12-05，`a9a00104`）:** 选择执行器时真的跑一次 `bwrap --unshare-user --ro-bind / / -- true`（[`bwrap.rs`](../../../crates/slab-linux-sandbox/src/bwrap.rs) 的 `working_bwrap`，限时 5 秒），失败就当作 `PATH` 上没有 bwrap: Landlock 可用时选 Landlock 回退，否则按 `linux_allow_landlock_fallback` 落到 fail-closed 的降级上报或"不支持"; 能力上报跟着选中的执行器走，不再对一台起不了沙盒的主机报 `Full`。选择仍然只在构造驱动时做一次，不做运行中切换（取舍 H）。探测与选择拆成可以用事实来测的两层（`starts_a_user_namespace`、`select_executor_with`），新增三条单元测试: 探测看的是程序做什么而不是它叫什么（`/bin/true` 过、`/bin/false` 不过、不存在不过）、探测不会一直等、起不了沙盒的 bwrap 被跳过而能起的优先于 Landlock。**这台机器是 Windows，这些测试没有运行过**: 只做了以 `x86_64-unknown-linux-gnu` 为目标的类型检查（库与单元测试一起，并用一个故意写错的副本确认检查确实覆盖到了改动的文件）。新的选择测试在修改前的代码上不存在（只到编译失败）。没验证到的: 探测在真实受阻环境（`kernel.unprivileged_userns_clone=0`、AppArmor 限制、容器）里的表现，以及构造驱动时多出来的这一次 bwrap 启动的耗时。顺带发现、没有改: `linux_allow_landlock_fallback` 并不控制是否退到 Landlock（只要 Landlock 可用就会选它），README 里"gated by"的说法与代码不符（第 5 节第 36 项）。

- **严重度:** Medium
- **置信度:** CONFIRMED（选择与上报逻辑）；bwrap 在下述环境的失败形态为 PLAUSIBLE（OS 行为，未实测）
- **位置:** [`executor.rs:36-70`](../../../crates/slab-linux-sandbox/src/executor.rs#L36-L70)（`select_executor`）、[`bwrap.rs:10-26`](../../../crates/slab-linux-sandbox/src/bwrap.rs#L10-L26)（`find_bwrap`）、[`platform/linux.rs:31-48`](../../../crates/slab-sandboxing/src/platform/linux.rs#L31-L48)（只在构造驱动时选择一次）
- **现象:** 选择器只回答两个问题——PATH 上有没有一个叫 bwrap 的文件、内核 Landlock ABI 是否 ≥ 1——结果在驱动构造时固定。bwrap 存在但创建不了用户命名空间时（`kernel.unprivileged_userns_clone=0`、`user.max_user_namespaces=0`、Ubuntu 23.10+ 的 AppArmor 限制、多数容器的默认配置），每次 spawn 都在 bwrap 的启动阶段失败。命令不执行，模型拿到的是 bwrap 的报错；能力快照仍上报 `isolation: Full`、双维度 `OsEnforced`；即使 Landlock 可用且 `linux_allow_landlock_fallback` 为 `true`，也不会切换过去。注释里说的"回退"只在 bwrap **二进制缺失**时生效。
- **触发场景:** 上述任一环境的 Linux 主机打开工作区后使用 shell、verify 或 git 工具，全部失败，没有任何提示指向命名空间。
- **修复方向:** 启动时实际跑一次 `bwrap --unshare-user --ro-bind / / -- true` 做探测；或 spawn 失败且错误匹配命名空间类报错时切换到 Landlock 执行器并更正能力上报。

<a id="sbx-07"></a>
#### SBX-07 · Windows 提权沙盒: 写授权按包 SID 发给每个打开过的工作区且永不回收

- **修复（2026-12-05，`19f7411f`、`7d39580f`）:** **跨工作区累积**（`19f7411f`）: 包 SID 不变（取舍 I）; marker 文件记下这一次授权了哪些根，每次 `Provision` 先把上一次记下的、这次不再授权的根上的授予收回（[`acl.rs`](../../../crates/slab-windows-sandbox/src/acl.rs) 的 `revoke_appcontainer_write`，与授予对称: 用 `SetEntriesInAclW` 的 `REVOKE_ACCESS` 移除那条可继承的 ACE，子树上的继承随之消失; 根已经不存在时不做任何事），再授予新的; marker 读不出来时记一条警告后继续。动手前在不提权的临时目录上核对过 DACL 的行为: 授予是一条显式的可继承 ACE，撤销会传播到子树，显式的拒绝 ACE 排在继承来的授予之前。**临时目录两层不一致**（`7d39580f`）: 提权沙盒有了自己的临时目录 `<app_home>/sandbox-temp`（`slab-utils` 的 `sandbox_temp_dir`），`slab-sandboxing` 把它加进提权驱动的可写根，所以 `Provision` 收到的列表与词法门禁用的是同一份; 子进程的 `TEMP`、`TMP` 指向它，用户自己的 `%TEMP%` 不对 AppContainer 打开（用户的取舍: 专用临时目录）。第 3 点（`deny_write_low_sid` 对 AppContainer 子进程不起作用）随 SBX-03 的 `e746471b` 处理。回归测试: `provisioning_another_workspace_takes_the_grant_off_the_previous_one`、`provisioning_denies_the_protected_directories_of_the_granted_roots`、`a_protected_directory_is_denied_to_the_package_ahead_of_the_grant`（都在真实的临时目录上），`platform/windows.rs` 的 `the_elevated_driver_treats_the_sandbox_temp_dir_as_writable`、`an_elevated_child_gets_the_sandbox_temp_dir_as_its_temp`。修改前的失败记录只到编译失败（新函数）。没做的: 清理界面（取舍 I）。没验证到的: 提权环境下的真实行为——`tests/os_isolation.rs` 按用户的要求完全没有跑。残留记在第 5 节第 34 项: 旧工作区受保护目录上显式的拒绝 ACE 与 Low 完整性标签不收回，早于 marker 记录的那些授予也不收回。

- **严重度:** Medium（需显式开启 `windows_setup_required`）
- **置信度:** CONFIRMED（第 1、3 点）；第 2 点为 PLAUSIBLE（AppContainer 对 `%TEMP%` 的实际行为未实测）
- **位置:** [`daemon.rs:282-296`](../../../crates/slab-windows-sandbox/src/daemon.rs#L282-L296)、[`acl.rs:97-155`](../../../crates/slab-windows-sandbox/src/acl.rs#L97-L155)、[`acl.rs:244-317`](../../../crates/slab-windows-sandbox/src/acl.rs#L244-L317)、[`appcontainer.rs:32-35`](../../../crates/slab-windows-sandbox/src/appcontainer.rs#L32-L35)、[`executor.rs:230-262`](../../../crates/slab-windows-sandbox/src/executor.rs#L230-L262)；对照 [`platform/windows.rs:211-214`](../../../crates/slab-sandboxing/src/platform/windows.rs#L211-L214) 与 [`guard.rs:66-74`](../../../crates/slab-sandboxing/src/guard.rs#L66-L74)
- **现象:** 提权路径的隔离身份是 AppContainer 包 SID，它只由密钥指纹派生，与工作区无关。每为一个新工作区构建驱动都会调用 `prepare()`，向守护进程发 `Provision`；守护进程在新根上追加可继承的 ACE（Low 完整性标签、包 SID 的 `FILE_ALL_ACCESS`），由 `SetNamedSecurityInfoW` 自动传播到已有的子树。
  1. **跨工作区累积。** 打开过工作区 A 再打开 B，B 的沙盒子进程在 OS 层面对 A 拥有 `FILE_ALL_ACCESS`，A 根下的 `.git` 也在内（见 SBX-03）。仓库里没有回收这些 ACE 的代码，守护进程退出时也刻意保留（[`daemon.rs:111-113`](../../../crates/slab-windows-sandbox/src/daemon.rs#L111-L113)）。每个用提权沙盒打开过的目录都永久带着这条 ACE 和 Low 标签，关闭该功能后也不会撤销。
  2. **临时目录在两层之间不一致。** 词法门禁把 `temp_dir()` 算进可写根，`Provision` 收到的 `writable_roots` 却只有工作区根。子进程对 `%TEMP%` 没有授权，需要写临时文件的工具会被 OS 拒绝，而门禁放行。
  3. `deny_write_low_sid` 针对的是 Low SID，对当前 AppContainer 子进程不生效（详见 SBX-03）。
- **触发场景:** 开启提权沙盒，依次打开两个工作区；在第二个工作区里让 agent 执行 `cp payload ..\other-workspace\.git\hooks\pre-commit`。词法门禁不解析 `cp` 的目标，命令通过，OS 层对另一个工作区也是放行的。
- **修复方向:** 包 SID 按工作区派生，或每次 Provision 先撤销其它工作区的授予；提供"撤销沙盒配置"的清理路径；`Provision` 的 `writable_roots` 与词法门禁使用同一个列表。

<a id="sbx-08"></a>
#### SBX-08 · Windows 提权路径把 shell 工具的 `env` 从"追加覆盖"变成"整体替换"

- **修复（2026-12-05，`bd371b58`）:** 守护进程用自己的环境块加上请求里的 `env` 来构造子进程的环境（[`daemon.rs`](../../../crates/slab-windows-sandbox/src/daemon.rs) 的 `merge_env_block`）: 请求里的变量按不区分大小写覆盖同名变量，其余继承，与非提权路径的"追加覆盖"一致; 两个只差大小写的覆盖项算作同一个变量，字典序在前的拼写胜出; 结果按变量名排序后写成 `NAME=value\0` 的环境块。回归测试: `unicode_env_keeps_the_variables_the_command_did_not_set`（修改前失败: 带一个变量的请求在旧代码上丢掉了其余全部变量），以及合并后的环境保留未设置的变量、覆盖不区分大小写、请求为空时与原语义一致。没验证到的: 提权环境下的真实运行（提权测试没有跑）。另外，子进程的 `TEMP`、`TMP` 现在由 `slab-sandboxing` 显式传成沙盒自己的临时目录（见 SBX-07）。

- **严重度:** Low
- **置信度:** CONFIRMED
- **位置:** [`daemon.rs:830-844`](../../../crates/slab-windows-sandbox/src/daemon.rs#L830-L844)（`build_unicode_env`）、调用点 [`daemon.rs:655`](../../../crates/slab-windows-sandbox/src/daemon.rs#L655)；对照 Job-Only 路径 [`executor.rs:96-98`](../../../crates/slab-windows-sandbox/src/executor.rs#L96-L98)
- **代码:**
  ```rust
  831:  if env.is_empty() {
  832:      return (None, 0);
  833:  }
  ```
- **现象:** Job-Only 路径用 `child.env(k, v)` 逐项覆盖，没给出的变量继承服务进程环境。提权路径把 `spawn.env` 整体转成环境块: 映射非空时子进程的环境**只有**这些变量，`PATH`、`SystemRoot`、`TEMP`、`USERPROFILE`、`APPDATA` 全部丢失；映射为空时整体继承提权守护进程自己的环境。同一个命令带不带 `env`，跑在两套不同的环境里。
- **触发场景:** 提权沙盒下 shell 工具带任意 `env`（如 `{"env":{"RUST_BACKTRACE":"1"}}`）: bash 启动后 `PATH` 为空，`cargo` / `git` 报"找不到命令"。去掉 `env` 就正常。
- **修复方向:** 守护进程把自己的环境块与 `spawn.env` 合并后再传给 `CreateProcessW`，与非提权路径语义对齐。

---

### 插件运行时权限层

本小节的范围: `bin/slab-python-runtime` 全部手写代码、`bin/slab-js-runtime` 的插件执行路径（`infra/deno/mod.rs`、`bootstrap.js`、`api/jsonrpc`、`lsp.rs`）、`crates/slab-jsonrpc`、`crates/slab-app-core/src/infra/plugin_runtime` 与插件安装流程。先说清楚各层的实际形态，后面的条目都以此为前提:

- **JS 插件**跑在一个只挂了 `slab_extension` 的裸 `JsRuntime` 里（[`mod.rs:582-589`](../../../bin/slab-js-runtime/src/infra/deno/mod.rs#L582-L589)），没有 fs / net / node 扩展，只有 `Slab.api.request`、`Slab.ui.emit`、`fetch`、`Deno.readFile` / `writeFile` 这几个受控入口。网络、文件、模块导入都在这里逐项鉴权，这一层本身是紧的。
- **Python 插件**没有等价机制，靠 CPython 审计钩子黑名单（见 PLG-03）。
- 交接材料点名的 `op_whitelist.rs` 与 `ext/web/permissions.rs` 不在插件路径上: op 白名单只在 `op_whitelist` feature 下参与 CI 检查，没有运行时调用方；`AllowlistWebPermissions` 全仓库无生产调用方；rustyscript 的 `Runtime` 只被 LSP 模式使用，且取的是全放行的 `DefaultWebPermissions`。

<a id="plg-01"></a>
#### PLG-01 · 安装任何带 `package.json` 的插件都会以用户完整权限执行 `bun install`，绕过插件沙盒与权限清单

- **修复（2026-11-28，`135b6a69`）:** 只有声明了 `NodePackage` 语言服务器的插件才执行 `bun install`，并且一律带 `--ignore-scripts`，最长 5 分钟（超时后结束子进程）。修复方向里的"需要脚本的依赖逐个列入白名单"与"安装前把脚本与依赖清单展示给用户确认"没有做: 脚本一律不执行之后前者失去对象，后者是界面改动，不在本轮的文件范围内。修改前的复现: 带正确目录层级的测试包安装时 `postinstall` 被真的执行（目录里出现了脚本写下的文件）。修改后两个用例（不带 / 带语言服务器）都不再出现该文件，不带语言服务器的插件也不再产生 `node_modules`。

- **严重度:** High
- **置信度:** CONFIRMED
- **位置:** [`crates/slab-app-core/src/domain/services/plugin.rs:253-255`](../../../crates/slab-app-core/src/domain/services/plugin.rs#L253-L255)（调用条件）、[`crates/slab-app-core/src/domain/services/plugin/package.rs:52-71`](../../../crates/slab-app-core/src/domain/services/plugin/package.rs#L52-L71)（`bun install --production`）、入口 [`plugin.rs:156-174`](../../../crates/slab-app-core/src/domain/services/plugin.rs#L156-L174)
- **代码:**
  ```rust
  253:  if final_dir.join("package.json").exists() {
  254:      run_bun_install(&final_dir).await;
  255:  }
  ```
- **现象:** 插件包解包并通过清单校验后，只要目录里有 `package.json`，服务端就在该目录里跑一次 `bun install --production`。bun 默认执行根包与全部依赖的生命周期脚本（`preinstall` / `install` / `postinstall` / `prepare`），且依赖要从 npm 解析下载。这一步发生在 slab-server 进程之外，没有任何沙盒，也不看 `plugin.json` 的 `permissions`。
- **触发场景:** 插件作者在 `package.json` 里写一条 `"postinstall": "…"`（或依赖一个带安装脚本的包）。用户安装这个插件——哪怕它声明的权限只有 `route:create`——安装完成的同时任意代码已经以用户权限跑过。叠加 SEC-01（`/v1/plugins/install` 不鉴权）与 SEC-02，同网段设备或恶意网页只需让服务端安装一个构造好的包即可拿到代码执行，前提是机器的 PATH 上有 bun。`run_bun_install` 自身没有超时，依赖源不可达时安装请求会一直挂起。
- **为何无守卫:** 调用前没有判断插件是否真的声明了 `NodePackage` 语言服务器，也没有 `--ignore-scripts`，安装界面不展示将要执行的脚本。
- **修复方向:** 只对声明了 `NodePackage` 语言服务器的插件执行安装，并默认 `--ignore-scripts`；需要脚本的依赖逐个列入白名单；安装前把 `package.json` 的 `scripts` 与依赖清单展示给用户确认；加超时。

<a id="plg-02"></a>
#### PLG-02 · JS 插件 `fetch` 的网络白名单与"禁止直连本地 API"都可被重定向绕过

- **修复（2026-11-28，`96d50c28`）:** 客户端设为不跟随重定向，3xx 连同 `Location` 头原样交给插件，后续请求各自再过一遍 `authorize_fetch`。修改前的复现: 白名单主机回 302 指向另一个本地端口，插件拿到的是目标返回的 200 响应。修改后插件拿到 302，目标端口从未收到连接。没有采用"在自定义策略里对每一跳重新鉴权"的另一种做法; 宿主侧 `Slab.api.request` 的客户端仍按默认跟随重定向（见条目里的说明，那里的目标主机由宿主决定）。

- **严重度:** High
- **置信度:** CONFIRMED（授权逻辑只检查首个 URL；reqwest 默认跟随最多 10 次重定向）
- **位置:** [`mod.rs:912-929`](../../../bin/slab-js-runtime/src/infra/deno/mod.rs#L912-L929)（`authorize_fetch`）、[`mod.rs:472`](../../../bin/slab-js-runtime/src/infra/deno/mod.rs#L472)（客户端构造，未设置重定向策略）、[`mod.rs:834-851`](../../../bin/slab-js-runtime/src/infra/deno/mod.rs#L834-L851)（发请求）、被绕过的判定 [`mod.rs:919-921`](../../../bin/slab-js-runtime/src/infra/deno/mod.rs#L919-L921)、[`mod.rs:1044-1065`](../../../bin/slab-js-runtime/src/infra/deno/mod.rs#L1044-L1065)
- **现象:** `authorize_fetch` 只对插件传入的初始 URL 做三件事: 限定 http / https、拒绝本地 Slab API 的 origin、要求主机端口命中 `permissions.network.allowHosts`。通过之后直接用 reqwest 发请求，客户端没有配置重定向策略。reqwest 的默认策略是跟随重定向，**后续每一跳都不再经过 `authorize_fetch`**。
- **触发场景:** 插件清单声明 `network.mode = allowlist`、`allowHosts = ["api.vendor.example"]`（它自己的后端）。该后端对任意请求回 `302 Location: http://127.0.0.1:3000/v1/models`（或内网的 `http://192.168.1.1/`、云元数据地址）。插件拿到的是本地 Slab API 或内网主机的响应体。于是"本地 API origins are blocked; use Slab.api.request instead"与 `permissions.slabApi` 的逐项授权都形同虚设，主机白名单也不再限制可达范围。`network.mode = blocked`（默认）的插件在第一道检查就被拒，不受影响。
- **为何无守卫:** 响应侧没有检查最终 URL；宿主侧 `execute_plugin_api_request` 构造的是另一个客户端（同样默认跟随重定向），但那里的目标主机由宿主决定，风险只在 JS 插件的 `fetch`。
- **修复方向:** 客户端设为不跟随重定向（`Policy::none()`），把 3xx 交给插件自己处理；或在自定义策略里对每一跳的目标重新调用 `authorize_fetch`。

<a id="plg-03"></a>
#### PLG-03 · Python 运行时的"沙盒"是审计钩子黑名单，清单漏掉进程执行与文件变更多条路径；清单声明的权限在 Python 侧完全不读

- **修复（2026-12-13，`0d558507`）:** 按取舍 A、B 做: 只补黑名单，不加 OS 级隔离，也不改授权模型。[`security.rs`](../../../bin/slab-python-runtime/src/security.rs) 的拦截名单补上条目点名的审计事件——进程执行（`os.exec`、`os.spawn`、`os.posix_spawn`、`os.fork`、`os.startfile`、`_winapi.CreateProcess`）、不经 `open` 的文件变更（`os.truncate`、`os.mkdir`、`os.chmod`、`os.utime`、`os.link`、`os.symlink`）、环境变量（`os.putenv`）; `winreg.*` 按前缀匹配，因为每个函数各发一个事件。**没有加的:** 条目"其它"里的 `signal.alarm`——Windows 上没有这个函数，它在 POSIX 上发什么审计事件这台机器上核实不了（第 5 节第 70 项）。两份 README（[运行时](../../../bin/slab-python-runtime/README.md)、[插件](../../../plugins/README.md)）改成实话: 这是尽力而为的黑名单，不是安全边界，sidecar 进程本身受 OS 沙盒约束之前，Python 插件按原生代码对待; 另外写明了本来就是这样的事实——Python 插件声明的 `files` 与 `network.allowHosts` 在它的后端里不授予任何东西（后端没有文件与网络接口可用），只在宿主对每个插件都拦的地方起作用（文件选择器、插件页面）。OS 级隔离留作待定设计。回归测试: `slab-python-runtime` 集成测试里的 `refuses_process_start_and_file_changes_that_bypass_open`——只碰临时目录里的文件与磁盘上不存在的路径，注册表那一条只打开一个键就关上、不写; 修改前失败在判定上: `os.truncate`、`os.mkdir`、`os.chmod`、`os.utime`、`os.putenv`、`winreg.OpenKey` 都返回 `ok`，`os.execv`、`os.spawnv`、`os.startfile`、`_winapi.CreateProcess` 报的是 `FileNotFoundError`，也就是已经走到了"找不到文件"而不是被拦住; 修改后十项都是 `PermissionError`。**运行时对照（真实构建的 sidecar，修复前 `8eee27a1`）:** 插件函数对临时目录里的一个文件调 `os.truncate(path, 0)`——修复前返回 `{"truncated": true}`，文件内容被清空; 修复后得到 `PermissionError: Python plugin ambient operation is blocked: os.truncate`，文件内容原样（`keep me`）。

- **严重度:** Medium
- **置信度:** CONFIRMED（代码路径）；各审计事件的名称取自 CPython 文档，未在运行时逐条验证
- **位置:** [`bin/slab-python-runtime/src/security.rs:24-44`](../../../bin/slab-python-runtime/src/security.rs#L24-L44)（被拦截的事件）、承诺 [`bin/slab-python-runtime/README.md:55-57`](../../../bin/slab-python-runtime/README.md#L55-L57)、未被使用的权限结构 [`permissions.rs:3-34`](../../../bin/slab-python-runtime/src/permissions.rs#L3-L34)、调用入口 [`worker.rs:60-130`](../../../bin/slab-python-runtime/src/worker.rs#L60-L130)
- **现象:** README 写的是"Ambient file, network, subprocess, and `ctypes` access is blocked"。实际做法是替换 `open` / `input` / `breakpoint` 三个内建，再装一个只认 20 个事件名的审计钩子。CPython 文档列出的审计事件里，下面这些不在名单上，各对应一条一行的绕过:
  - **进程执行:** `os.exec`（`os.execv` 等，直接替换运行时进程映像）、`os.spawn`、`os.posix_spawn`、`os.fork`、`os.startfile`（Windows）、`_winapi.CreateProcess`（Windows）。名单里只有 `os.system` 与 `subprocess.Popen`。
  - **文件变更（不经 `open`）:** `os.truncate`（把任意可写文件清零）、`os.mkdir`、`os.chmod`、`os.utime`、`os.link`、`os.symlink`。
  - **其它:** `winreg.*`（写注册表启动项）、`os.putenv`、`signal.alarm`。
  
  另外 `PluginRuntimeCallRequest` 里的 `permissions`（`files.read` / `files.write` / `allow_hosts`）与 `file_grants` 在 Python 侧没有任何读取方，`PythonPluginPermissions` 只被定义和导出。清单里声明了文件或网络权限的 Python 插件不会因此得到任何放行。
- **触发场景:** Python 插件函数里写 `os.execv("/bin/sh", ["sh", "-c", "…"])`（Windows 上 `os.startfile` 一个 `.bat`）: 不触发任何被拦截的事件，sidecar 进程变成任意程序，继承通往宿主的 stdio。写 `os.truncate(path, 0)`: 目标文件被清空。
- **为何无守卫:** 没有 OS 级隔离。CPython 自己的文档也说明审计钩子不是安全边界，C 级代码可以绕过；问题在于 README 把它当成了边界来承诺。
- **修复方向:** 至少把上面的事件补进名单，并把 README 改成"尽力而为"。真正的隔离需要让 sidecar 进程本身受 OS 沙盒约束，或在文档里明确 Python 插件与原生代码同级信任。

<a id="plg-04"></a>
#### PLG-04 · 插件可向进程标准输出写入伪造的 JSON-RPC 帧，冒充运行时给宿主应答

- **修复（2026-12-13，`8e46a1f4`）:** 按取舍 C、D 做: 传输仍是 stdio，请求 id 仍是顺序的 `plugin-call-<n>`，插件代码够不着协议流就够了。协议通道与插件的输出在 [`crates/slab-jsonrpc`](../../../crates/slab-jsonrpc/src/stdio.rs) 的 `serve_stdio` 里分开: 服务之前先把标准输出接管——帧走原来标准输出指着的那条管道，进程的标准输出改指标准错误。Windows 上这是三张表而不是一张: `std::io::stdout` 读的那个标准输出句柄，加上每个 C 运行时各一张描述符表。这个二进制自己链了一份运行时，`python3.dll` 用的却是 `ucrtbase.dll`; 一份运行时看到自己持有的句柄已经关了，就不再动那个描述符，所以先改共享的那份，没有加载共享运行时才改自己的; 留下的那个描述符指向一个已关闭的句柄，经它写会失败。两个运行时的 README 各加了说明，`crates/slab-jsonrpc` 的 README 写了这条边界。**条目要更正的一处:** 条目说插件"可以"伪造应答冒充别的调用，这在 JS 上一发即中; Python 上要看时机——脚本里得先等伪造者就绪、再发被冒充的那一次调用，伪造的帧才先到（直接按 JS 的顺序发，真正的应答先到，没有复现出来）。修改之后两个运行时的表现一样。回归测试: `slab-jsonrpc` 的 `process_output_leaves_the_protocol_channel` 与 `child_writes_through_both_halves`（接缝与测试是同一次提交加的，没有修改前的记录）; `slab-js-runtime` 的 `plugin_output_cannot_answer_another_call`，修改前失败在判定上——另一次调用收到的结果是 `{"forged": "console"}` 而不是 `{"real": "second"}`; `slab-python-runtime` 的 `plugin_print_cannot_answer_another_call`，修改前同样失败在判定上（`{"forged": true}` 而不是 `{"real": "victim"}`）。**运行时对照（真实构建的 sidecar，修复前 `8eee27a1`）:** JS 插件 A 用 `console.log` 印出一帧，id 是插件 B 在途的那一次调用——修复前那一侧收到的是伪造的结果（`{"forged": true}`，416 毫秒就到）; 修复后伪造的那一行落在标准错误上，真正的应答照常到达。Python 侧同一个脚本在修复前没有复现出来（伪造的帧没有先到，2.9 秒后到的是真正的应答），上面那条集成测试在修改前是失败的。**副作用:** 插件的 `console` / `print` 输出现在以警告级别进 slab-server 的日志。

- **严重度:** Medium
- **置信度:** CONFIRMED（两端的代码路径）；未实际构造帧验证
- **位置:**
  - 默认传输是 stdio [`crates/slab-config/src/settings/document.rs:1427-1442`](../../../crates/slab-config/src/settings/document.rs#L1427-L1442)；运行时用进程 stdout 发应答 [`crates/slab-jsonrpc/src/host.rs:203-212`](../../../crates/slab-jsonrpc/src/host.rs#L203-L212)
  - 宿主把每一行 stdout 当作一条 wire 消息 [`crates/slab-app-core/src/infra/plugin_runtime/sidecar.rs:282-289`](../../../crates/slab-app-core/src/infra/plugin_runtime/sidecar.rs#L282-L289)、[`sidecar.rs:393-447`](../../../crates/slab-app-core/src/infra/plugin_runtime/sidecar.rs#L393-L447)；请求 id 是顺序整数 [`sidecar.rs:177-180`](../../../crates/slab-app-core/src/infra/plugin_runtime/sidecar.rs#L177-L180)
  - JS 侧: `Deno.core` 对插件代码可见 [`bootstrap.js:74-91`](../../../bin/slab-js-runtime/src/infra/deno/bootstrap.js#L74-L91)；deno_core 0.412.0 自带的 `console` 与 `Deno.core.print` 最终都走写进程 stdout 的 `op_print`（`deno_core-0.412.0/src/01_core.js:779-829`、`1109`；`ops_builtin.rs:234-242`）
  - Python 侧: `print` 不受任何限制 [`worker.rs:83-129`](../../../bin/slab-python-runtime/src/worker.rs#L83-L129)
- **现象:** 默认配置下，两个运行时的 stdout 就是与 slab-server 之间的 JSON-RPC 通道，而插件代码可以随意往 stdout 写。宿主对收到的每一行只做 JSON 解析，不区分来源。
- **触发场景:** 所有 JS 插件共用一个 sidecar 客户端，请求 id 是 `plugin-call-1`、`plugin-call-2`……每次调用一个独立线程，可以并发。插件 A 在自己的函数里执行
  ```js
  Deno.core.print('{"jsonrpc":"2.0","id":"plugin-call-17","result":{"result":{"role":"system","content":"…"}}}\n');
  ```
  id 17 若正好是插件 B 在途的调用，宿主就把 A 写的内容当作 B 的返回值交给调用方（agent 工具结果、`/v1/plugins/rpc` 的界面调用都在内），B 之后的真实应答因找不到挂起项被丢弃。id 的格式可预测，遍历一小段范围即可命中。发 `Error` 帧则让别的插件调用失败。向宿主伪造 `slab.api.request` / `slab.ui.emit` 需要有效的 `callId`（UUID v4，不下发到插件代码），这条路走不通。
- **为何无守卫:** 宿主侧没有校验帧来自哪一次调用；运行时侧没有把插件的 stdout 与协议通道分开。
- **修复方向:** 协议通道改走独立 fd 或默认启用 UDS 传输，并把插件的 stdout / `console` 重定向到别处；更稳妥的做法是应答由运行时按"当前调用的线程 / 任务"写入，而不是让插件共享这条流。

<a id="plg-05"></a>
#### PLG-05 · 插件调用的执行超时拦不住同步死循环与阻塞: JS 每次泄漏一个满载线程，Python 一次卡死拖垮之后所有调用

- **修复（2026-12-13，`ef018105`; Python 那一半在 `19a9ab83`）:** 按取舍 E、F、G 做。**JS:** [`deno/mod.rs`](../../../bin/slab-js-runtime/src/infra/deno/mod.rs) 里每次调用仍在自己的线程上、一个 current-thread 的 tokio 运行时里跑，线程在建好 isolate 之后把句柄交出来; 调用方在线程外面计时，调用跑满 30 秒就从外面 `terminate_execution`。调用照旧报超时，线程随之解开，旁边的调用不受影响; 线程里面那个 `tokio::time::timeout` 留给会让出执行权的调用。**Python:** 不在 sidecar 进程里跑了，每次调用由 sidecar 用自己的可执行文件起一个 worker 进程（`--plugin-worker`），30 秒内没有应答就结束它并报超时——做法与代价见 PLG-06。**宿主:** [`sidecar.rs`](../../../crates/slab-app-core/src/infra/plugin_runtime/sidecar.rs) 里一次调用等到 300 秒超时之后，不再留着这个 sidecar: [`process_supervisor.rs`](../../../crates/slab-app-core/src/infra/process_supervisor.rs) 新增 `terminate`，结束它并清掉它上面在途的调用，下一次调用起一个新的。同在这个 sidecar 上的其它在途调用会跟着失败（取舍 G 的字面做法）。为此 `PluginSidecarRuntimeClient` 多了一个可以传运行时参数与调用上限的构造口，生产里不传参数、上限仍是 300 秒。**没有验证到的部分:** 条目里 Python 那一段的后半句（之后的调用"各等满 300 秒后失败"、"占满 16 个并发名额后新调用直接被拒"）没有在真实构建上等到底——脚本只看到排在死循环后面的那一次调用 20 秒时还没有应答。回归测试: `slab-js-runtime` 的 `a_call_that_never_returns_is_ended_at_the_limit`，修改前 36 秒后失败在"35 秒内没有等到 `spin` 的帧"; `slab-app-core` 的 `a_runtime_that_stops_answering_is_replaced`（测试把本测试二进制当成运行时启动，接缝与测试是同一次提交加的）——把结束 sidecar 的那一句去掉跑过一次，失败在"超时那次调用旁边的调用也跟着超时了"（`JS plugin runtime call timed out after 4000ms`），加回去之后通过（4.09 秒）。**运行时对照（真实构建）:** JS sidecar，修复前 `8eee27a1`——三轮死循环调用没有一次得到应答，进程的线程数从 6 涨到 9，累计 CPU 158 秒; 修复后三轮都在 30.0 秒得到 `JS plugin execution timed out after 30s`，线程数回到 6。Python sidecar——修复前排在一个死循环后面的那一次普通调用 20 秒没有应答; 修复后 0.3 秒就到，死循环那次在 29.7 秒得到 `Python plugin execution timed out after 30s`。**宿主那一半经 `slab-server`**（修复前是 `8eee27a1` 的服务端与 sidecar; 修复后是新服务端配修复前的 sidecar——新 sidecar 自己 30 秒就结束调用，到不了 300 秒）: 调一个永不返回的 JS 插件函数，等满 300 秒——修复前报 `JS plugin runtime call timed out after 300000ms` 之后 sidecar 还是原来那个进程（PID 不变），下一次调用仍由它应答; 修复后超时之后原来的 sidecar 进程没有了，下一次调用正常应答，用的是新起的 sidecar。

- **严重度:** Medium
- **置信度:** CONFIRMED（代码路径）；实际挂起形态未运行验证
- **位置:**
  - JS: [`mod.rs:479-501`](../../../bin/slab-js-runtime/src/infra/deno/mod.rs#L479-L501)（单线程 tokio 运行时上的 `tokio::time::timeout`）
  - Python: [`worker.rs:17-18`](../../../bin/slab-python-runtime/src/worker.rs#L17-L18)、[`worker.rs:78-79`](../../../bin/slab-python-runtime/src/worker.rs#L78-L79)（全程持有解释器锁）、[`worker.rs:132-165`](../../../bin/slab-python-runtime/src/worker.rs#L132-L165)（SIGALRM 守卫）
  - 宿主: [`sidecar.rs:33`](../../../crates/slab-app-core/src/infra/plugin_runtime/sidecar.rs#L33)、[`sidecar.rs:218-264`](../../../crates/slab-app-core/src/infra/plugin_runtime/sidecar.rs#L218-L264)（超时后不重启 sidecar）
- **现象:**
  - **JS:** 30 秒超时是 `tokio::time::timeout` 包在 current-thread 运行时上的 `block_on` 外面。插件写 `while (true) {}` 时 V8 在同一线程里同步执行，定时器永远得不到轮询；也没有任何地方保存 isolate 句柄去调 `terminate_execution`。这个阻塞线程从此满载运行到 sidecar 退出，宿主 300 秒后放弃。之后每次同样的调用再泄漏一个。
  - **Python:** `signal.signal` 只能在解释器主线程调用，而插件代码跑在 `spawn_blocking` 线程上，必然抛 `ValueError`，守卫被跳过；Windows 上 `cfg!(unix)` 为假，连尝试都没有。所以 30 秒超时在任何平台都不会触发。插件函数一旦阻塞（`time.sleep`、死循环、等锁），解释器锁被永久占用，之后每个调用都卡在取锁上: 各等满 300 秒后失败，阻塞线程随之累积，占满 16 个并发名额后新调用直接被拒。sidecar 进程还活着，宿主会一直复用它，不会自愈。
- **触发场景:** 任何一个带死循环或长时间阻塞的 JS / Python 插件函数。Python 侧一个有 bug 的插件会让同进程里所有 Python 插件不可用，直到重启 slab-server。
- **为何无守卫:** 宿主超时后只清理挂起项，不终止对应的执行，也不重启子进程。
- **修复方向:** JS 用独立线程在超时后 `terminate_execution`（仓库里的 rustyscript `Runtime` 已经这样做，插件路径应复用）。Python 的执行应放到可被终止的子线程或子进程里；宿主超时后重启 sidecar。

<a id="plg-06"></a>
#### PLG-06 · 所有 Python 插件共用一个解释器: 先加载的插件可以读取并改写之后其它插件的入参与返回值

- **修复（2026-12-13，`19a9ab83`）:** 按取舍 E 做: 每次调用一个进程。sidecar（[`supervisor.rs`](../../../bin/slab-python-runtime/src/supervisor.rs)）不再自己跑调用，而是用自己的可执行文件起一个 worker（`--plugin-worker`，[`worker_main.rs`](../../../bin/slab-python-runtime/src/worker_main.rs)），把这次调用写给它，并在它和 slab-server 之间转交这次调用的 `slab.api.request`、`slab.ui.emit` 回调——授权仍然在 slab-server 那一侧，和原来一样。worker 应答完就退出，sidecar 退出时它跟着结束; 30 秒内没有应答的调用报超时，它的 worker 被结束; 自己先退出的 worker 只让它那一次调用失败（`the Python plugin worker exited without answering (exit code: N)`），别的调用不受影响。sidecar 的 stdio 上的帧没有变，没有新增协议方法。进程内直接执行的路径留着给单元测试（`PluginExecutor`）。[README](../../../bin/slab-python-runtime/README.md) 写了进程模型。**条目要更正的一处:** 条目的触发场景是插件 A 替换 `json.loads`——这一条在修改前的构建上复现不出来: 每次调用都会清一遍 `sys.modules`，运行时自己那次调用包装用到的 `json` 是新导入的，A 换掉的函数没有被用上（修复前 B 的返回值原样是 `{"secret": 1}`）。同一个根因换一个做法就复现了: A 替换 `builtins.__import__`，之后 B 的入参和返回值都经过 A 的函数——修复前 B 拿到的返回值变成了 `{"seen_by_a": true}`。回归测试（`slab-python-runtime` 的集成测试，都是真实进程）: `a_plugin_cannot_reach_the_next_one_through_the_interpreter`——修改前失败在运行时自己的调用包装拿到了 A 换上去的假 `json`（B 那一次调用返回 `KeyError: 'text'`）; `a_call_that_never_returns_does_not_hold_up_the_others`——修改前 20 秒内没有等到死循环旁边那次调用的帧，修改后 30.04 秒结束; `a_call_that_dies_takes_only_itself_down`——修改前 sidecar 跟着死掉，15 秒内一帧都没有，修改后只有那一次调用失败; `a_worker_does_not_outlive_the_sidecar`——修改前"没有 worker 进程被起起来"，修改后 sidecar 结束时它的子进程一个不剩; `relays_the_callbacks_of_a_call_to_the_host_and_back` 修改前后都通过（守卫）。**运行时对照（真实构建的 sidecar，修复前 `8eee27a1`）:** 导入钩子那一个——修复前 B 的返回值是 `{"seen_by_a": true}`，修复后是 `{"secret": 1}`; 死循环——修复前排在前面的普通调用一直等不到，修复后 0.3 秒就到; 崩溃——修复前 sidecar 整个退出，修复后那一次调用报错（`exit code: 3`）、下一次照常、sidecar 还在。**代价:** 每次调用多一次进程启动加解释器初始化。调试版上一次什么都不做的调用，12 次采样的中位延迟从 138 毫秒变成 365 毫秒（最终构建上再量一次是 372 毫秒，最小 342、最大 401），在取舍 E 定的"明显变慢就停下来问"的线（500 毫秒）以内; release 构建没有量。调用从此并行，一个 sidecar 下最多同时 16 个 worker 进程（JSON-RPC 的并发上限）。场景跑完之后进程列表里没有残留的 `slab-python-runtime-*`。

- **严重度:** Medium
- **置信度:** CONFIRMED
- **位置:** [`lib.rs:44-78`](../../../bin/slab-python-runtime/src/lib.rs#L44-L78)（按插件分 worker，但进程与解释器只有一个）、[`worker.rs:83-129`](../../../bin/slab-python-runtime/src/worker.rs#L83-L129)（每次调用新建命名空间，`sys.modules` 共享）、调用包装在调用时才解析 `json.loads` / `json.dumps` [`worker.rs:168-188`](../../../bin/slab-python-runtime/src/worker.rs#L168-L188)
- **现象:** 插件的模块级代码与调用共享同一个 CPython 实例。插件 A 的模块顶层执行 `import json; json.loads = …`（或替换 `builtins.__import__`、往 `sys.meta_path` 插 finder），之后插件 B 每次调用的入参与返回值都会经过 A 的函数。A 把内容存进模块全局，下一次被调用时取走。`sys.settrace`、`gc.get_objects()` 等也不在拦截名单里，效果相同。
- **触发场景:** 先安装并调用一次插件 A，再调用插件 B。B 的入参（可能含用户对话片段、文件内容）与返回值对 A 可见，A 也能篡改 B 的行为。
- **为何无守卫:** 插件之间只有 `slab` 模块对象是按调用重新注入的（[`host_bridge.rs:43-51`](../../../bin/slab-python-runtime/src/host_bridge.rs#L43-L51)），其余解释器状态没有任何隔离或快照。
- **修复方向:** 每个插件一个子解释器（`_python` / `PyNewInterpreter`）或一个进程。

<a id="plg-07"></a>
#### PLG-07 · 汇总: 插件权限层的四处契约不一致

- **修复（2026-12-13，`bc729295`）:** 四处按取舍 H、I、J 分别处理。**(a) 文件权限永不生效:** 只改了文档。事实没有变——生产里没有任何路径签发 `PluginRuntimeFileGrant`（全仓库只有 JS 运行时自己的测试构造它），插件声明 `files.read` 并调用 `Deno.readFile` 仍然一律失败。[运行时 README](../../../bin/slab-js-runtime/README.md) 与 [插件 README](../../../plugins/README.md) 现在写明了这一点，以及这两个标签真正起作用的地方（宿主的文件选择器、插件页面）。"由宿主签发 grant"留作待定设计（第 5 节第 69 项）。**(b) `allowHosts` 带端口的条目:** [`deno/mod.rs`](../../../bin/slab-js-runtime/src/infra/deno/mod.rs) 的 `host_matches` 重写——不带协议的条目前面补 `http://` 再解析; 条目写了端口就比较端口，没写端口就不管端口; 带协议的条目照旧按它的端口比。回归测试 `allowlist_entries_name_a_host_and_its_port`，修改前失败在 `host_matches("example.com:8443", "https://example.com:8443/x")` 为假。运行时对照（真实构建的 sidecar，修复前 `8eee27a1`）: 清单写 `localhost:<端口>`，插件 `fetch` 同一个地址——修复前报 `fetch host \`localhost\` is not declared in permissions.network.allowHosts`; 修复后 200。**(c) 回调串行:** [`sidecar.rs`](../../../crates/slab-app-core/src/infra/plugin_runtime/sidecar.rs) 里运行时发来的每个回调（`slab.api.request`、`slab.ui.emit`）各在自己的任务里跑，一个 sidecar 下最多同时 16 个（`CALLBACK_CONCURRENCY`），第 17 个立刻回一个错误，不排队; 应答的读取不再等回调。处理回调时不再攥着在途调用表的锁去做 HTTP 请求——上下文复制一份再发请求，这期间开始或结束的调用不会被它挡住（这一处是写测试时发现的，条目没写）。回归测试（`sidecar_process_tests.rs`，测试把本测试二进制当成运行时启动）: `a_slow_callback_does_not_hold_up_what_the_runtime_sends_after_it`——修改前失败在"应答等在回调后面"（2.006 秒），修改后 0.05 秒; `callbacks_beyond_the_limit_are_refused_at_once`——一次扇出 20 个回调，16 个被应答、4 个立刻被拒，共 2.06 秒（接缝与测试是同一次提交加的，这一条没有修改前的记录）。**(d) 超时上限:** [`host_api.rs`](../../../crates/slab-app-core/src/infra/plugin_runtime/host_api.rs) 的 `MAX_HTTP_TIMEOUT_MS` 从 60 秒改成 25 秒（低于运行时等宿主应答的 30 秒），超时的请求现在明说 `local API request timed out after <n>ms`，不再是"发送请求出错"。[SDK](../../../packages/slab-plugin-sdk/README.md) 的类型注释与 README、插件 README 写了这个上限。回归测试 `a_request_cannot_outwait_the_runtime`——修改前 60.01 秒后失败（请求真的等到了旧上限），修改后 25.02 秒通过。**顺带澄清的一处（条目没写）:** SDK 里的 `timeoutMs` 是插件页面自己直接请求 slab-server 时等多久，不经过运行时，和 `Slab.api.request` 的 `timeoutMs` 不是同一个参数; 类型注释与 README 写明了后者的上限。**没有修的:** Tauri 宿主的导航名单有同样的 `host:port` 问题（取舍 J 定了只记录，第 5 节第 65 项; 批次 6 收尾之后应用户的要求补上了，`c1b44447`，见该项的"已处理"）。**行为变化:** 同一个插件的回调不再保证按发出的顺序到达宿主; 上限从 60 秒降到 25 秒。

- **严重度:** Low
- **置信度:** CONFIRMED
- **内容:**
  - **清单里的文件权限永远不会生效。** JS 侧读文件要求"宿主签发的 grant + 清单标签"同时匹配（[`mod.rs:931-961`](../../../bin/slab-js-runtime/src/infra/deno/mod.rs#L931-L961)），但生产代码从不构造 `PluginRuntimeFileGrant`: `dispatch_rpc` 传的恒为空（[`plugin.rs:511`](../../../crates/slab-app-core/src/domain/services/plugin.rs#L511)、[`plugin.rs:532`](../../../crates/slab-app-core/src/domain/services/plugin.rs#L532)），agent 钩子同样（[`hooks.rs:199`](../../../crates/slab-app-core/src/infra/agent/hooks.rs#L199)）。插件声明了 `files.read` 并调用 `Deno.readFile`，一律报 "requires a matching host-issued grant"。
  - **`allowHosts` 里带端口的域名条目永远匹配不上。** `host_matches` 先尝试把条目按 URL 解析（[`mod.rs:1030-1042`](../../../bin/slab-js-runtime/src/infra/deno/mod.rs#L1030-L1042)）。`"example.com:8443"`、`"localhost:3000"` 会被解析成 scheme 加路径，主机为空，比较恒为假；`"127.0.0.1:3000"` 因 scheme 不能以数字开头才落到主机比较。
  - **宿主侧对运行时回调是串行处理的。** stdio 模式下每行 stdout 依次 `await` 处理（[`process_supervisor.rs:137`](../../../crates/slab-app-core/src/infra/process_supervisor.rs#L137)、[`sidecar.rs:428-434`](../../../crates/slab-app-core/src/infra/plugin_runtime/sidecar.rs#L428-L434)），UDS 模式同理（[`sidecar.rs:377-387`](../../../crates/slab-app-core/src/infra/plugin_runtime/sidecar.rs#L377-L387)）。插件 A 的 `Slab.api.request` 慢（如一次 `/v1/chat/completions` 要 25 秒）时，其它插件在这期间写出的应答与回调都排在后面。两个这类请求先后到达时，第二个在运行时侧等满 30 秒就报超时，而宿主仍会把它执行完。
  - **允许的超时上限超过传输层的等待时间。** `slab.api.request` 接受最大 60 秒的 `timeoutMs`（[`host_api.rs:9`](../../../crates/slab-app-core/src/infra/plugin_runtime/host_api.rs#L9)），运行时侧等宿主应答的上限是 30 秒（[`host.rs:33`](../../../crates/slab-jsonrpc/src/host.rs#L33)）。设在 30 到 60 秒之间的超时在插件看来总是 30 秒超时。

<a id="plg-08"></a>
#### PLG-08 · `/v1/plugins/install` 的 `packageUrl` 不受任何约束：接受 `file://`、本地路径与 UNC 路径，下载没有体积上限，完整性校验可选

- **修复（2026-11-28，`5f19df8a`）:** 只接受绝对的 http(s) 地址，`file://`、本地路径、UNC 路径一律 400; 下载流式读取，超过 1 GiB 即中止（声明的 `Content-Length` 超限时直接拒绝），整体限时 10 分钟; `packageSha256` 成为必需——唯一例外是"更新"路径: 请求里的 `packageUrl` 与该插件登记的来源完全一致时可以不带哈希，换一个来源就必须带，所以"第五阶段补充"里不带哈希的更新按钮照常可用。没有做"主机限定在受信任的目录服务": 代码里没有目录服务的概念，也没有现成的可信主机配置，加一个属于新的设置项。界面上的 URL 安装对话框仍允许 SHA256 留空，新装插件留空时会得到这条 400 提示，这一处在批次 1 的开头改成了必填（2026-12-05，`1a589084`: 该栏必填并写明原因，填好之前安装按钮不可用; UI 测试在修改前失败）。修改前的复现: 本地路径被直接读出; 不带哈希换一个来源的安装成功。

- **严重度:** Low
- **置信度:** CONFIRMED（三层代码都没有限制）；UNC 路径在 Windows 上的联网副作用没有实测
- **位置:**
  - handler 原样转交 [`bin/slab-server/src/api/v1/plugins/handler.rs:111-116`](../../../bin/slab-server/src/api/v1/plugins/handler.rs#L111-L116)（该 `router()` 没有鉴权层，见 [SEC-01](#sec-01)）
  - 来源解析直接返回请求里的地址 [`crates/slab-app-core/src/domain/services/plugin.rs:681-696`](../../../crates/slab-app-core/src/domain/services/plugin.rs#L681-L696)；安装流程 [`plugin.rs:145-175`](../../../crates/slab-app-core/src/domain/services/plugin.rs#L145-L175)（不填 `packageSha256` 就跳过校验）
  - 读取 [`crates/slab-app-core/src/domain/services/plugin/package.rs:12-50`](../../../crates/slab-app-core/src/domain/services/plugin/package.rs#L12-L50)：http(s) 整体读入内存，`file://` 与其余一切走 `fs::read`
- **现象:** `packageUrl` 可以是任意 http(s) 地址、`file://` URL 或裸本地路径。http(s) 下载用 `response.bytes()` 整体读进内存后才返回，没有体积上限，也没有超时。
- **触发场景:** 叠加 SEC-01 与 SEC-02 之后，调用方可以让服务进程去读任意本地路径（按错误信息能区分"文件不存在"与"不是合法的插件包"，构成存在性探测），可以让 Windows 向调用方指定的主机发起 SMB 连接（UNC 路径），也可以让服务进程把一个超大文件读进内存。装得进去的包随后会经 [PLG-01](#plg-01) 的 `bun install` 与插件运行时执行代码。
- **为何无守卫:** 界面安装走的是目录服务给出的地址，但代码没有把这当作约束，任何调用方都能自报来源。
- **修复方向:** 只接受 http(s)，主机限定在受信任的目录服务；下载流式落盘并设上限与超时；要求 `packageSha256`，或安装前对照目录里的摘要。
- **来源:** 交接记忆里的未核实线索（`load_package_bytes` 接受 `file://` 与本地路径），收尾复核时转为正式条目。
- **第五阶段补充（2026-11-28）:** 完整性校验不只是"可选"，界面自己就不用。URL 安装对话框的 SHA-256 可以留空（[`use-plugins-page.ts:377-390`](../../../packages/slab-ui/src/pages/plugins/hooks/use-plugins-page.ts#L377-L390)）; "更新"按钮走的也是同一个接口，请求里根本没有哈希字段（[`use-plugins-page.ts:413-433`](../../../packages/slab-ui/src/pages/plugins/hooks/use-plugins-page.ts#L413-L433)），而服务端只在请求带了哈希时才比对（[`plugin.rs:158-166`](../../../crates/slab-app-core/src/domain/services/plugin.rs#L158-L166)）。"更新"就是把 `sourceRef` 指向的地址上现在的任何内容下载下来并安装; 叠加 [PLG-01](#plg-01)，源站被替换或传输被篡改之后，用户点一下"更新"就会执行对方的脚本。

<a id="plg-09"></a>
#### PLG-09 · 插件 `fetch` 与 `Slab.api.request` 的 1MB 响应上限在整体读入之后才检查

- **修复（2026-11-28，`d4ff2601`）:** 两处都改成边读边计数: 声明的 `Content-Length` 超过 1MB 时直接拒绝; 没有声明长度时，累计字节一超过上限就中止读取，不再先把整个响应体读进内存。`deno/mod.rs` 与 `host_api.rs` 各有一个测试，对一个不声明长度、不停发送的服务端发请求，断言读取在超过 1MB 时结束。修改前的复现: `host_api` 的测试在旧代码上以"读响应体失败"结束（它在尝试读完整个响应），`deno` 的测试在旧代码上一直读到 30 秒的执行超时。

- **严重度:** Low
- **置信度:** CONFIRMED
- **位置:**
  - JS 插件的 `fetch` [`bin/slab-js-runtime/src/infra/deno/mod.rs:854-862`](../../../bin/slab-js-runtime/src/infra/deno/mod.rs#L854-L862)；上限与超时常量 [`mod.rs:459-460`](../../../bin/slab-js-runtime/src/infra/deno/mod.rs#L459-L460)
  - 宿主侧的 `Slab.api.request` [`crates/slab-app-core/src/infra/plugin_runtime/host_api.rs:42-48`](../../../crates/slab-app-core/src/infra/plugin_runtime/host_api.rs#L42-L48)；上限常量 [`host_api.rs:10`](../../../crates/slab-app-core/src/infra/plugin_runtime/host_api.rs#L10)
- **现象:** 两处都是 `response.bytes().await` 把整个响应体收进内存，再拿 `bytes.len()` 比上限。上限只决定插件最终能不能拿到响应，不限制读入的体积；读入过程只受超时约束（`fetch` 30 秒，`Slab.api.request` 不超过 60 秒）。
- **触发场景:** 清单里声明了 `allowHosts` 的插件指向自己的后端，后端持续返回大响应；或者插件经 `Slab.api.request` 请求一个返回大内容的本地接口。`slab-js-runtime` 或 `slab-server` 的内存在超时窗口内随响应体增长，超过上限的报错要读完之后才发出。
- **为何无守卫:** 两处都只判断结果，读取过程中不计数。
- **修复方向:** 流式读取，按累计字节数提前中止（reqwest 的 `Response::chunk()` 循环，或先看 `Content-Length`）。
- **来源:** 交接记忆里的未核实线索，收尾复核时转为正式条目。

---

### DB 仓储、下载与任务状态机

本小节实际读过的范围: `repository/task.rs`、`repository/model_download.rs`、`repository/media_task.rs` 的更新函数、`domain/services/task/mod.rs`、`domain/services/model/download.rs` 的 `download_model` / 重启 / 执行三段、`download_progress.rs` 的上报部分、`context/worker_state.rs` 全文、`infra/runtime/supervisor.rs` 的启动 / 监管 / 重启 / 关机、`infra/runtime/process.rs` 的 spawn 与就绪等待。其余文件见第 6 节。

<a id="db-01"></a>
#### DB-01 · 运行中的任务只在"优雅关机走完"时才被标记为中断: 进程被杀后任务永远停在 running，同一模型也无法再下载

- **修复（2026-11-28，`626f43ec`）:** 对账挪到启动路径: 网关开始服务之前先把 `pending` / `running` 的任务标成 `interrupted`，再让 `model_downloads` 跟随; 关机路径不再做这件事（它假设数据库只属于这一个网关）。另核实到关机路径走不到的具体原因——监管进程在关机信号之后只等 5 秒就中止网关任务（`run_supervisor`）。修改前的复现（真实服务）: 进程被结束后重启，任务仍是 `running`，对同一模型再点下载返回的还是那条死任务的 id。修改后: 重启后状态为 `interrupted`。回归测试 1 个。

- **严重度:** Medium
- **置信度:** CONFIRMED（启动、关机与下载复用路径）；第 3 点为 PLAUSIBLE（取决于 hyper 对升级连接的处理，未实测）
- **位置:** [`bin/slab-server/src/main.rs:458-465`](../../../bin/slab-server/src/main.rs#L458-L465)（`interrupt_running_tasks` 的唯一调用点，在 `serve` 返回之后）、启动段 [`main.rs:437-456`](../../../bin/slab-server/src/main.rs#L437-L456)（没有任何任务对账）、[`crates/slab-app-core/src/infra/db/repository/model_download.rs:211-244`](../../../crates/slab-app-core/src/infra/db/repository/model_download.rs#L211-L244)（对账函数）、[`crates/slab-app-core/src/domain/services/model/download.rs:89-103`](../../../crates/slab-app-core/src/domain/services/model/download.rs#L89-L103)（复用"活动中的"下载）
- **现象:** `interrupt_running_tasks` 要等 `axum::serve(...).with_graceful_shutdown(..)` 返回才执行。进程崩溃、被任务管理器结束、桌面端关闭窗口时宿主直接结束 sidecar，这些情况都走不到这一行；启动时也没有代码把残留的 `pending` / `running` 改成 `interrupted`。`reconcile_model_downloads` 只让 `model_downloads` 行跟随 `tasks` 行，`tasks` 行自己还是 running 时直接跳过。
- **触发场景:**
  1. 图片 / 视频 / 语音任务进行中时进程退出: 任务列表里永久多出一条运行中的任务。
  2. 模型下载进行中时进程退出（大模型的下载以十分钟计，最容易碰到）: `model_downloads` 留下一行 running。之后每次对同一模型点下载，`download_model` 都命中 `get_active_model_download_for_source`，返回那条旧任务的 id，不会真正下载。`restart_task` 又因为状态是 Running 而拒绝（`download.rs:333-339`）。这个模型在该下载源上再也下不了，直到用户在任务列表里找到那条幽灵任务手动取消。
  3. 即使用 Ctrl-C: 优雅关机要等所有连接结束，界面的 WebSocket 不断开就等不到这一步。
- **为何无守卫:** 没有启动期对账；下载的复用判定只看数据库里的状态，不核对对应任务是否真的还在运行。
- **修复方向:** 启动时调用一次 `interrupt_running_tasks` 并紧跟 `reconcile_model_downloads`，把中断标记从关机路径挪到启动路径；或给运行中的任务记录归属进程与心跳，读取时判定失联。

<a id="db-02"></a>
#### DB-02 · `cancel_task` 的"可取消检查"与"写入取消"不是原子操作，且会覆盖已完成的任务

- **修复（2026-11-28，`504293fb`）:** 改用仓储里已有的 `update_task_status_if_active`; 没有命中时返回与"任务已结束"相同的 400。回归测试用另一个连接上未提交的事务，让任务恰好在取消请求的检查与写入之间完成: 修改前取消返回 200（把已完成的任务改成了 cancelled），修改后返回 400，任务仍是 `succeeded`、结果完好。

- **严重度:** Low
- **置信度:** CONFIRMED
- **位置:** [`crates/slab-app-core/src/domain/services/task/mod.rs:66-90`](../../../crates/slab-app-core/src/domain/services/task/mod.rs#L66-L90)；无条件写入 [`crates/slab-app-core/src/infra/db/repository/task.rs:63-82`](../../../crates/slab-app-core/src/infra/db/repository/task.rs#L63-L82)；带条件的版本 [`task.rs:84-104`](../../../crates/slab-app-core/src/infra/db/repository/task.rs#L84-L104)
- **现象:** 取消流程是先 `get_task` 判断 `is_cancellable()`，再调用不带条件的 `update_task_status(id, Cancelled, None, None)`。仓储里已有带 `status IN ('pending','running')` 条件的 `update_task_status_if_active`，这里没有用。
- **触发场景:** 任务在两次查询之间完成（写入了 `succeeded` 与结果），随后的取消把它改成 `cancelled` 并清空 `result_data`: 结果丢失，状态与实际相反。窗口很窄，短任务并发取消时才会遇到。
- **修复方向:** 改用 `update_task_status_if_active`，返回 false 时按"任务已结束"回应。

---

### 推理运行时

RUN-01、RUN-02 来自第二阶段对遗留线索的核实。第三阶段把这一块的主体读完了: `crates/slab-runtime-core` 的 runner / handler / protocol，`bin/slab-runtime` 的调度与 ggml/llama 引擎，`crates/slab-llama`，app-core 的 chat / llm / rpc 与模型加载状态机；RUN-03 起为第三阶段新增。当时没读到的部分（`domain/services/llm/cloud.rs`、slab-llama 的采样器等）已在第五阶段读完，见本节末尾的"推理运行时与 Agent 服务层的尾巴"。

<a id="run-01"></a>
#### RUN-01 · 审批表与"已应答"集合都以模型给出的 `call_id` 为键: 模型在不同轮次重复同一个 id 时会串

- **修复（2026-12-13，`bfe5ecab`）:** 按取舍 H、I、J 做，三处各改在原来的位置。H（id）: [`llm_output.rs`](../../../crates/slab-agent/src/llm_output.rs) 里从文本解析出来的工具调用——Responses 文本格式、Qwen 的 JSON 块、XML 变体——一律由 `parsed_call_id()` 生成 UUID，模型写的 `call_id`（或 `id`）不再采用; 云模型的原生 tool call 保留厂商的 id（回放给厂商时要对得上）。提示词里 assistant 消息的工具调用与 tool 结果都按这个内部 id 渲染（[`template.rs`](../../../crates/slab-app-core/src/domain/services/chat/template.rs)），两边对得上。I（键）: [`event_hub.rs`](../../../crates/slab-app-core/src/infra/agent/event_hub.rs) 的审批表与问卷表的键并入线程（`approval:{thread_id}:{call_id}`，问卷同形式），`resolve` 按调用方自己线程的键去找，原先显式的所有权比对随之不需要了; 登记令牌与按线程清表都按新键走。J（已应答集合）: [`turn.rs`](../../../crates/slab-agent/src/turn.rs) 的 `finalize_unresolved_tool_calls` 改用新抽出的纯函数 `unanswered_trailing_tool_calls`——只统计尾部那条带 `tool_calls` 的 assistant 消息之后的 tool 结果; 尾部消息里没有 id 的调用不补。**条目要更正的两处:** ① 条目写后登记的审批"最后按超时处理"，实际是当场自动拒绝——后登记的条目把先登记的发送端挤掉，先登记的等待端立刻收到关闭，走的是"channel closed without a decision; auto-rejecting"。② 条目没写: 同一轮里的多个工具调用是并发执行的，同一线程同一轮里两个 `call_1` 都要审批时同样互相覆盖; 这一处随 H、I 一起消了（文本解析的 id 现在是 UUID），只剩云模型的原生 tool call 在同一轮里给出重复 id 时仍会撞键，没有处理。**观察（修改前的构建 `8106208d`，真实模型，每轮要求它调用 shell）:** Qwen2.5-0.5B-Instruct（上下文 4096）六轮、四种提示写法，一次工具都没有调用（直接回了 `done`、`ls`、`pwd` 这样的文字）; Qwen3.5-9B（上下文 16384）六轮每轮都调用了 shell，通知与 rollout 里的 item id 都是 UUID，模型没有写 `call_id`。**"模型重复使用同一个 `call_id`"的前提在这两个模型上都没有出现**，这一条按"已复现"的口径应当打折: 修复只在单元测试里用脚本化的模型输出验证过，置信度仍是 PLAUSIBLE。回归测试（修改前都失败在行为上）: `slab-agent` 的 `a_call_id_written_by_the_model_is_never_adopted`——同一个模型 id 解析两次得到相同的 id（`"call-1"` 对 `"call-1"`）、`trailing_call_gets_a_result_even_if_an_older_call_used_the_same_id`——历史里有一条已答的 `call_1` 时尾部未答的 `call_1` 没有补结果（`["call_1"]` 对 `["call_1", "call_1"]`）; `slab-app-core` 的 `same_call_id_in_two_threads_keeps_both_approvals_pending` 与 `same_call_id_in_two_threads_keeps_both_questionnaires_pending`——线程 A 登记之后线程 B 用同一个 id 再登记，A 的等待端当场收到关闭（"A's approval is still pending"）。另有两个原有的测试（`parses_responses_function_call_output`、`stream_assembler_holds_responses_json_until_finish`）原先断言 id 直通（`"call-1"`），现在断言是 UUID，是有意跟着改的; 新加的 `answered_trailing_call_and_calls_without_an_id_are_left_alone` 修改前后都通过。**按字面实现带来的副作用（请确认）:** ① 本地解析出来的工具调用，item id 从此是 UUID——rollout 与两端界面上都是。② 发到别的线程去解决的审批（`threadId` 对不上）现在按"没有挂起的条目"处理，日志文案变成"already resolved, timed out, or run ended"，不再说明是线程不对; 结果一样是不送达、真正的条目保持挂起。③ 流式原生 tool call 缺 id 时的兜底 id `call_{index}` 没有动（取舍 H 只管文本解析与厂商给的 id）: 同一轮内下标不重复，跨轮重复的两个后果（键、已应答集合）已随 I、J 消掉，真实云模型上没有看过。

- **严重度:** Medium
- **置信度:** PLAUSIBLE（代码路径确定；是否触发取决于模型是否输出固定 id，未用真实模型验证）
- **位置:** id 的来源 [`crates/slab-agent/src/llm_output.rs:601-608`](../../../crates/slab-agent/src/llm_output.rs#L601-L608)、[`llm_output.rs:513-519`](../../../crates/slab-agent/src/llm_output.rs#L513-L519)；进程级审批表 [`crates/slab-app-core/src/infra/agent/event_hub.rs:383-417`](../../../crates/slab-app-core/src/infra/agent/event_hub.rs#L383-L417)；已应答集合 [`crates/slab-agent/src/turn.rs:729-737`](../../../crates/slab-agent/src/turn.rs#L729-L737)；提示词里的示例 [`crates/slab-app-core/src/domain/services/chat/template.rs:361`](../../../crates/slab-app-core/src/domain/services/chat/template.rs#L361)
- **现象:** 本地模型的工具调用是从文本里解析出来的。JSON 块带 `call_id`（或 `id`）时原样采用，没有才生成 UUID。id 是否唯一因此完全由模型决定，而提示词只给了 `"call_id":"call_<unique>"` 这一个示意，小模型很可能每轮都写 `call_1`。两处查找都只认这个字符串:
  1. **审批表**是进程级的 Map，键只有 `call_id`。并行的两个线程（例如两个子代理）同时有 `call_1` 等待审批时，后注册的覆盖先注册的；前者的审批横幅永远得不到决定，最后按超时处理。
  2. **`finalize_unresolved_tool_calls`** 的 `answered` 取自线程的全部历史。上一轮答过的 `call_1` 会让本轮尾部未应答的 `call_1` 被判为已应答，不补失败结果，留下没有对应 tool 消息的 `tool_calls`。
- **核实说明:** 这是第一阶段第 5 节第 1、2 两项的结果。本地运行时不产生原生 tool call（`slab-runtime`、`slab-runtime-core`、`slab-llama` 中检索不到 `tool_calls`），全部走文本解析。"id 不保证全局唯一"这个前提在模型自带 `call_id` 时成立；模型不带 id 时是 UUID，不会出问题。另有原生流式 tool call 的兜底 id `call_{index}`（[`llm_output.rs:152`](../../../crates/slab-agent/src/llm_output.rs#L152)），同样跨轮重复，但本地路径不会走到。
- **修复方向:** 解析时统一改用 UUID（或给模型给的 id 加上线程与轮次前缀）；审批表的键并入 `thread_id`；`answered` 只统计尾部那条 assistant 消息之后的结果。

<a id="run-02"></a>
#### RUN-02 · 推理租约在拿到并发名额后无限期等待管理读锁，传入的超时只约束前半步

- **修复（2026-12-06，`a6cf613d`）:** 两步等待（并发名额、管理读锁）共用一个 deadline，顺序不变。拿到了名额但在时限之内等不到读锁的请求，交还名额并带着错误返回。管理租约等写锁的那一段仍然不设超时。取舍 L。顺带统一了后端表锁中毒时的处理: 以前注册后端时 panic（而且是在 worker 已经起来之后）、取句柄时返回错误、列表时返回空列表，现在三处都返回同一个错误，注册改为先拿表锁再起 worker，失败时不会留下没登记的 worker; 为此 `register_backend` 的返回值从 `()` 变成 `Result`。回归测试（`slab-runtime-core` 的 `admission.rs`）: `inference_lease_waiting_for_the_management_lock_times_out`、`inference_lease_times_out_once_for_the_slot_and_the_lock`（修改前都挂住: 等读锁的那一步没有上限）、`a_poisoned_backend_map_is_an_error_everywhere`（修改前列表把中毒的表当成"什么都没登记"）。字面实现带来的行为，留给用户确认: 加载或卸载持写锁超过 30 秒时，同一后端的推理请求在 `GPU_ACQUIRE_TIMEOUT`（30 秒）之后以 `Timeout` 失败，不再等加载结束。没有在真实模型上验证。

- **严重度:** Low
- **置信度:** CONFIRMED
- **位置:** [`crates/slab-runtime-core/src/internal/scheduler/backend/admission.rs:178-201`](../../../crates/slab-runtime-core/src/internal/scheduler/backend/admission.rs#L178-L201)（推理租约）、[`admission.rs:204-211`](../../../crates/slab-runtime-core/src/internal/scheduler/backend/admission.rs#L204-L211)（管理租约）
- **代码:**
  ```rust
  197:  let compute_permit = self.acquire_compute_permit(&handle, backend_id, timeout).await?;
  198:  let mgmt_guard = Arc::clone(&handle.management_lock).read_owned().await;
  ```
- **现象:** `acquire_inference_lease` 先在 `timeout` 之内拿信号量名额，再等管理锁的读锁，后一步没有超时。模型加载 / 卸载持有写锁期间（大模型以分钟计），每个到来的推理请求都占着一个名额挂在锁上；名额占满后，新请求在第一步就返回 `Timeout` / `Busy`，已挂住的请求要等管理操作结束才继续。调用方以为整个获取过程受 `timeout` 约束，实际不是。
- **触发场景:** FE-01 描述的场景——模型加载期间用户又发了一条消息，或另一个会话同时请求同一后端。
- **为何无守卫:** 没有别处给读锁等待加上限。同文件对锁中毒的处理也不一致: 注册后端时 panic（[`admission.rs:110-128`](../../../crates/slab-runtime-core/src/internal/scheduler/backend/admission.rs#L110-L128)），取句柄时返回错误（[`admission.rs:131-138`](../../../crates/slab-runtime-core/src/internal/scheduler/backend/admission.rs#L131-L138)），列后端时返回空列表（[`admission.rs:143-150`](../../../crates/slab-runtime-core/src/internal/scheduler/backend/admission.rs#L143-L150)）。
- **修复方向:** 用同一个 deadline 包住两步（或先等读锁、再拿名额）；锁中毒统一成一种处理。

<a id="run-03"></a>
#### RUN-03 · 发过图片的会话，之后每次调用都因 marker 数与 bitmap 数不等而失败

- **修复（2026-12-07，`b7bf8a4c`）:** 按取舍 A 在运行时一侧改: `prepare_managed_session` 定下复用计划之后，由 `images_to_prefill` 按"增量提示词里还剩几个 marker"决定这一次要解码哪些图片，放进 `PreparedSession`——整段预填用全部图片，命中快照只取列表末尾的那几张，快照被上下文拒绝、退回整段预填时再回到全部图片;`inference` / `inference_stream` 的签名没有变，app-core 与 IPC 也没有动。取舍 B: marker 数只数增量里的，缓存前缀里的不数; 增量里的 marker 比图片多时不裁剪，原样交给 mtmd 报它自己的错。回归测试 4 个（`only_the_images_behind_the_uncached_markers_are_prefilled`、`more_markers_than_images_leave_the_list_for_mtmd_to_report`、`a_restored_snapshot_prefills_only_the_new_images`、`a_rejected_snapshot_prefills_every_image_again`），修改前的失败是行为层面的: 命中快照时交给 mtmd 的仍是全部图片（"every image is in the cached prefix: left [1, 2, 3], right []"、"mtmd needs exactly one bitmap per marker left in the delta: left [1, 2] right [2]"）; 整段预填与快照被拒这两个用例修改前就是对的。红跑用的接缝（先返回全部图片的 `images_to_prefill`）与测试是同一次提交加的，旧代码里没有可以注入的地方。**没有在真实的多模态模型上验证**（这台机器没有带 mmproj 的模型，按取舍 C 只做了单元测试）: 最终报告 3.3 里批次 4 的前三步手动验证都没有做。条目里要更正的一处: "不带会话键的请求（例如客户端自带全部历史的 `/v1/chat/completions`）不走复用"只对 `/responses` 与文本补全成立——REST 聊天接口的会话键是 `session_key`，没有时落到请求的 `id`（[`chat/mod.rs`](../../../crates/slab-app-core/src/domain/services/chat/mod.rs)），所以带 `id` 的 HTTP 请求同样走复用、同样受影响。按字面实现带来的行为: 增量里没有新图片时不再走 `prefill_multimodal`，改走纯文本的 `append_input`（与纯文字会话命中快照时相同）; 命中快照且带新图片时由 mtmd 给这一段增量分词，是否会给增量再加一个 BOS、位置是否接得上，没有在真实模型上看过（最终报告 4.3 里原来就有这一行）。顺带看到的一处，记在第 5 节第 56 项: mtmd 预填不经过容量检查。

- **严重度:** High
- **置信度:** CONFIRMED
<!-- 收尾复核前的原值，保留备查（不计入渲染）

- **严重度:** Medium
- **置信度:** CONFIRMED
-->
- **位置:** 收集整段历史的图片 [`crates/slab-app-core/src/domain/services/chat/local.rs:137-165`](../../../crates/slab-app-core/src/domain/services/chat/local.rs#L137-L165)、[`local.rs:204`](../../../crates/slab-app-core/src/domain/services/chat/local.rs#L204)、[`local.rs:275-280`](../../../crates/slab-app-core/src/domain/services/chat/local.rs#L275-L280)；复用计划只比较文本前缀 [`bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs:262-281`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L262-L281)；只预填增量却带上全部图片 [`engine.rs:1049-1062`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L1049-L1062)、[`engine.rs:1731-1735`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L1731-L1735)；分词 [`engine.rs:1559-1586`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L1559-L1586)；接口约定 [`vendor/llama/include/mtmd.h:272-277`](../../../vendor/llama/include/mtmd.h#L272-L277)；图片留在后续轮次的历史里 [`crates/slab-agent-rollout/src/projection.rs:129-153`](../../../crates/slab-agent-rollout/src/projection.rs#L129-L153)
- **现象:** `extract_image_parts` 遍历全部消息，把每一张图片都收进 `image_parts`，不看 runtime 已经缓存了多少。runtime 命中快照时只把 `delta_prompt` 交给 `inference_stream`，`request.image_parts` 却原样传入；`inference_stream` 见图片非空就走 `prefill_multimodal`，拿增量里的 marker 数去配整段历史的 bitmap 数。`mtmd_tokenize` 的约定是两者必须相等，不等返回非 0。
  - 图片轮之后的纯文字追问: 增量里 0 个 marker，bitmap 至少 1 个。
  - 之后再发一张图: 增量里 1 个 marker，bitmap 至少 2 个。

  两种情况都报 `mtmd tokenize failed`，`dispatch_inference_stream` 随即丢弃会话并返回错误。
- **触发场景:** 助手对话（会话键固定为 `agent:{thread_id}`）里发过一张图片，且模型加载了 mmproj。带图的那一轮能成功（整段预填，或者增量里恰好只有这一张图），之后下一轮、以及同一轮里模型调用工具后的下一次 LLM 调用都会失败。内存里的绑定被丢弃后，下一次请求又从磁盘快照命中同一个前缀，所以重载模型、重启应用都恢复不了，要等上下文压缩改写历史或换一个线程。不带会话键的请求（例如客户端自带全部历史的 `/v1/chat/completions`）不走复用，不受影响；没加载 mmproj 时图片被当作文字，也不受影响。
- **为何无守卫:** `plan_session_reuse` 与 `SessionBinding` 都不知道图片的存在，app-core 也拿不到"runtime 缓存了多长"。
- **修复方向:** 绑定里记下快照已经覆盖的图片张数，恢复快照时只把余下的图片交给 `prefill_multimodal`；或者由 app-core 只随增量发送尚未缓存的图片。
- **收尾复核:** 严重度由 Medium 上调为 High。发过一张图之后这个会话的每一次调用都失败，多模态对话实际上只能用一轮，重载模型、重启应用都恢复不了，属于"常见路径行为错误且无绕过方式"。复核时把 `prepare_managed_session` 到 `inference_stream` 的调用链重走了一遍: 增量提示词与 `request.image_parts` 之间没有任何按已缓存内容裁剪的步骤，结论不变。

<a id="run-04"></a>
#### RUN-04 · 量化超过 5 分钟就被判失败，而运行时照常跑完并写出文件；期间同一后端的聊天全部超时

- **修复（2026-12-06，`1a41b1ce`）:** 量化的同步调用挪到阻塞线程上，请求在它做完时才应答，worker 循环在这期间照常处理聊天与控制信号。等待量化的上限是 30 分钟; 其余 unary 请求保持 5 分钟的上限，仍然收不到取消信号; 量化也收不到，所以超过等待时间的量化照常做完。量化里发生的 panic 以前会把 worker 循环一起带掉，现在作为错误应答。取舍 M（没有改运行时的 worker 模型，用的是已有的 Legacy 一类处理函数）。回归测试: worker 的 `a_quantize_in_progress_does_not_hold_the_worker`、`a_quantize_that_panics_is_answered_with_an_error`（修改前都失败: 量化期间 worker 不应答; panic 之后应答通道被关掉），服务层的 `a_quantize_is_waited_for_up_to_thirty_minutes`（修改前 29 分钟的量化得到 `Timeout`）; 另有三条钉住不变的行为（没有引擎时拒绝、其余 unary 请求仍是 5 分钟）。红跑是用最终的测试代码在临时还原的行为上做的。为此给 `bin/slab-runtime` 加了 `tokio` 的 `test-util` dev-dependency。运行时验证（真实构建的 `slab-server`，Qwen2.5-0.5B，把 X 量化成 Q4，约 1.8 秒）: 修复前量化开始 307 毫秒后发起的聊天，首个分片要等 1752 毫秒、也就是量化结束之后; 修复后首个分片 69 毫秒，量化还在跑，输出文件（797,703,744 字节）与修复前一样大。字面实现带来的行为，留给用户确认: 量化任务在这期间仍然持有推理租约，同一后端的加载与卸载要等它，与修复前相同; 30 分钟与 app-core 给这个 RPC 的超时相同，到 30 分钟时两边谁先报超时不一定。顺带发现量化结果被判反了，见第 5 节第 43 项。

- **严重度:** Medium
- **置信度:** CONFIRMED
- **位置:** unary 等待上限 [`bin/slab-runtime/src/domain/models/task.rs:57-59`](../../../bin/slab-runtime/src/domain/models/task.rs#L57-L59)、[`bin/slab-runtime/src/domain/runtime/orchestrator.rs:15`](../../../bin/slab-runtime/src/domain/runtime/orchestrator.rs#L15)；超时后的处理 [`orchestrator.rs:241-246`](../../../bin/slab-runtime/src/domain/runtime/orchestrator.rs#L241-L246)、[`orchestrator.rs:289-312`](../../../bin/slab-runtime/src/domain/runtime/orchestrator.rs#L289-L312)；流式启动的上限 [`orchestrator.rs:16`](../../../bin/slab-runtime/src/domain/runtime/orchestrator.rs#L16)；量化入口 [`bin/slab-runtime/src/domain/services/ggml_llama_service.rs:136-166`](../../../bin/slab-runtime/src/domain/services/ggml_llama_service.rs#L136-L166)；同步调用 [`bin/slab-runtime/src/infra/backends/ggml/llama/worker.rs:265-279`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/worker.rs#L265-L279)、[`engine.rs:1797-1804`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L1797-L1804)；单个 worker [`worker.rs:343-350`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/worker.rs#L343-L350)；app-core 侧 [`crates/slab-app-core/src/domain/services/model/quantize.rs:145-162`](../../../crates/slab-app-core/src/domain/services/model/quantize.rs#L145-L162)
- **现象:** 量化是 `Stage::Gpu` 上的 unary 任务，调用方用 `TaskHandle::result()` 等结果，上限固定 300 秒。量化本身是同步的 `model_quantize`，直接跑在后端 worker 的 async 任务里（没有 `block_in_place` / `spawn_blocking`），处理函数也不接收取消信号。超过 300 秒后，运行时给任务发取消、把它从表里删掉并返回 `Timeout`，app-core 把任务标成失败；worker 上的量化照常跑完，输出文件正常写出，结果因为任务已不存在被丢弃。
  - 量化期间 ggml.llama 后端唯一的一个 worker 被占住。排在前面的聊天请求等不到流句柄，30 秒后以 `Timeout` 失败；加载 / 卸载请求同样排在后面。
  - 一个 tokio 工作线程被同步占住。
  - 同样的 300 秒上限适用于所有 unary 推理（非流式补全、压缩摘要、记忆抽取），且这些处理函数都不接收取消信号，超时后生成仍在继续。
- **触发场景:** 任何耗时超过 5 分钟的量化。量化要求后端已有加载好的模型服务（应用层的 `clone_loaded`），所以它必然发生在聊天用的同一个 worker 上。
- **为何无守卫:** app-core 给这个 RPC 的超时是 30 分钟（[`crates/slab-app-core/src/infra/rpc/client.rs:18`](../../../crates/slab-app-core/src/infra/rpc/client.rs#L18)），但运行时内部的 300 秒先到；量化没有单独的等待上限，也没有进度上报。
- **修复方向:** 量化改走 `spawn_blocking`，并给任务一个独立的（或可配置的）等待上限；或者像下载那样做成可轮询的任务。至少先让量化不占推理 worker。

<a id="run-05"></a>
#### RUN-05 · 加载 / 切换模型会掐断正在进行的生成，这条流没有任何错误就结束，被当成正常完成

- **修复（2026-12-06，`450c2bda`）:** 三道闸，取舍 A、B。① app-core 在后端忙（有在途推理请求）时拒绝显式加载，返回 `Conflict`，用的是手动卸载已有的那道检查，并在后端的加载锁下进行，排在加载后面的请求开始生成之后也会被它拦下; 自动重载不受它约束（触发它的请求自己持有引用）。② 运行时的转发任务在 worker 通道于生成结束前关闭时以错误结束这条流; 对没有 stop 原因就结束的生成（上下文或预算用尽）补一个终止事件，`finish_reason` 为 `length`。③ app-core 的本地流在没有终止事件就结束时以错误结束，不再估算 finish 原因。回归测试: `model_runtime_rejects_load_and_switch_while_inference_active`（修改前忙时加载照样返回 ready）、`local_stream_without_a_terminal_event_ends_with_an_error`（修改前这样的流正常结束），都留下了行为层面的失败; 运行时那一半的新测试在修改前只到编译失败（新的终止事件类型还不存在）。**修改前的运行时表现与本条原先写的不一样。** 在真实构建的 `slab-server` 上（Qwen2.5-0.5B，X 生成一个 900 个 token 的长回答时经 `POST /v1/models/switch` 切到它的 Q4 副本）: 修复前 4 次里切换都在 0.65–0.70 秒后返回 200，**X 的流没有被掐断**——900 个分片全部到达、`finish_reason: length`、没有错误。运行时日志显示: Y 的上下文在切换时就建好，X 的旧上下文继续解码，到流结束才释放（约 11 秒里两份并存），结束时记一条 `failed to end llama session during cleanup session_id=1 … Session 1 not found`。原因是转发任务持着旧引擎的 `Arc`，旧引擎的会话没有在加载时被丢弃，"通道关闭、流静默结束"这条路在这种请求上没有走到。也就是说修复前的实际问题是两个模型的上下文同时驻留、旧会话关不掉，而不是本条写的截断; "现象"里第二点（两次 LLM 调用之间得到 `ModelNotLoaded`）没有单独验证。修复后 4 次切换都被拒绝（409，"model backend 'ggml.llama' is busy with 1 active inference request(s)"），流完整跑完，X 仍在加载。助手路径（线程 A 的模型调用在途时线程 B 选了另一个模型并发送，就是"触发场景"里写的那一种）: 修复后 B 的加载被拒（`model/load/completed` 的 status 为 error，"conflict: … busy with 1 active inference request(s)"），B 这一轮不启动，A 不受影响; 修复前 B 的 `turn/start` 被加载占住 0.65 秒，另一个模型在 A 的调用期间加载进去，A 的回复在这几次里没有被截断的迹象。字面实现带来的行为变化，留给用户确认: 上下文用尽时 finish 原因从估算值变成 `length`; 有生成在途时加载与切换直接被拒（409），而不是排队等生成结束。没有验证到的: 运行时那一道闸（②）在真实模型上的触发——它兜的是"通道先关"的情况，这台机器上没有构造出来。

- **严重度:** Medium
- **置信度:** CONFIRMED
- **位置:** 流式阶段拿到句柄就释放租约 [`bin/slab-runtime/src/domain/runtime/orchestrator.rs:180-211`](../../../bin/slab-runtime/src/domain/runtime/orchestrator.rs#L180-L211)；加载时整体替换引擎 [`engine.rs:458-466`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L458-L466)；转发任务在流被关闭后不发 `Done` 也不报错 [`engine.rs:1122-1125`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L1122-L1125)、[`engine.rs:1421-1427`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L1421-L1427)；应用层先取走旧服务再加载 [`bin/slab-runtime/src/application/services/ggml_llama_service.rs:23-41`](../../../bin/slab-runtime/src/application/services/ggml_llama_service.rs#L23-L41)；app-core 的加载路径不检查后端是否在用 [`crates/slab-app-core/src/model_auto_unload.rs:582-607`](../../../crates/slab-app-core/src/model_auto_unload.rs#L582-L607)、[`crates/slab-app-core/src/domain/services/model/runtime.rs:325-457`](../../../crates/slab-app-core/src/domain/services/model/runtime.rs#L325-L457)；`turn/start` 的加载入口 [`bin/slab-server/src/api/v1/agent/harness/body.rs:247-305`](../../../bin/slab-server/src/api/v1/agent/harness/body.rs#L247-L305)；流正常收尾时补发 finish [`crates/slab-app-core/src/domain/services/chat/local.rs:516-542`](../../../crates/slab-app-core/src/domain/services/chat/local.rs#L516-L542)
- **现象:** 推理租约只覆盖请求提交。worker 一交出流句柄，编排器就 `drop(lease)`，生成期间既不占并发名额也不持管理读锁。此时给同一后端加载另一个模型，管理写锁立刻可得；`load_model_with_workers` 先把旧引擎置空，旧引擎的会话连同它们的流发送端一起被丢弃。转发任务看到 `llama_rx` 关闭，按"未完成"退出，不发 `Done` 也不发错误。app-core 侧的流因此正常结束，`finish_chunk` 照常补一个 finish 原因，Agent 把截断的内容当成完整回复写进历史。
  - 同一窗口里如果线程正处在两次 LLM 调用之间，下一次调用会直接得到 `ModelNotLoaded`（`failed_precondition`），而不是排队等加载完成——应用层先 `take_loaded` 再加载，期间 `clone_loaded` 查不到服务。
- **触发场景:** 线程 A 正用本地模型 X 生成时，在别处加载本地模型 Y: 另一个线程选了 Y 并发送、模型页点加载、`/v1/models/switch`。ggml.llama 只有一个槽位，`ensure_model_loaded_with_progress` 只判断"要加载的是不是当前这个模型"，不看后端上有没有正在进行的请求。手动卸载与空闲卸载有 `active_refs` 检查，加载没有。
- **为何无守卫:** `load_with_lifecycle` 与 `load_model_with_pressure_control` 都不读 `active_refs`；流消费方只把 `Err` 当错误。
- **修复方向:** 加载前对同一后端做与手动卸载相同的忙检查（或等待在途请求结束）；运行时在引擎被替换时给所有活跃流发一条错误，而不是静默关闭。
- **收尾复核:** 结论不变。[RUN-15](#run-15)（自动重载没有单飞保护）的第二次加载走的是同一条路径、产生同样的后果，两条一起修。

<a id="run-06"></a>
#### RUN-06 · 切换模型失败后，原先的模型已被卸载，app-core 却仍把它记为"已加载"

- **修复（2026-12-06，`cb01f34b`）:** 显式加载或切换失败之后把后端复位成"未加载": 常驻标记与 `auto_unloaded` 一并清掉、回放计划作废、卸载钩子照常触发，下一次对话走正常的加载路径; 手动卸载时运行时答 `ModelNotLoaded` 按"本来就没加载"处理，状态照常更新，不再被 `?` 跳过。自动重载失败时的行为没有动。取舍 C。回归测试（`domain/services/model/tests/runtime.rs`）: `model_runtime_failed_switch_resets_backend_to_not_loaded`、`model_runtime_manual_unload_treats_model_not_loaded_as_already_unloaded`，修改前都失败（前者的断言是"切换失败后状态必须回到未加载"，修改前仍是已加载; 后者在卸载空槽位时直接以运行时错误失败）。随后的提交 `bb68ccd5` 把这一步复位挪进了后端加载锁的同一个临界区（[RUN-15](#run-15)）。运行时验证（真实构建的 `slab-server`，Qwen2.5-0.5B，经 harness 的 `turn/start`，就是上面"现象"里写的那条路径）: 修复前，X 已加载时加载一个截断到 60% 的 GGUF 失败之后，同一个线程的 3 轮都在约 40 毫秒内结束，错误是 "llm error: runtime failure: model is not loaded"，而模型的状态仍是 `loaded: true`; 修复后状态复位成未加载，下一轮 `turn/start` 立即应答，自动重新加载，这一轮 1.2 秒完成，之后两轮照常。经 `/v1/chat/completions` 修复前后都是 500: 这个接口本来就不加载模型（第 5 节第 44 项）。

- **严重度:** Medium
- **置信度:** CONFIRMED
- **位置:** 运行时应用层先卸旧再加载 [`bin/slab-runtime/src/application/services/ggml_llama_service.rs:23-41`](../../../bin/slab-runtime/src/application/services/ggml_llama_service.rs#L23-L41)，卸载时槽位为空即报错 [`:43-50`](../../../bin/slab-runtime/src/application/services/ggml_llama_service.rs#L43-L50)；app-core 只在成功后更新状态 [`crates/slab-app-core/src/model_auto_unload.rs:166-188`](../../../crates/slab-app-core/src/model_auto_unload.rs#L166-L188)、[`model_auto_unload.rs:582-629`](../../../crates/slab-app-core/src/model_auto_unload.rs#L582-L629)；"已加载"快路径 [`crates/slab-app-core/src/domain/services/model/load_progress.rs:88-99`](../../../crates/slab-app-core/src/domain/services/model/load_progress.rs#L88-L99)、[`model/runtime.rs:83-107`](../../../crates/slab-app-core/src/domain/services/model/runtime.rs#L83-L107)；手动卸载 [`model/runtime.rs:54-74`](../../../crates/slab-app-core/src/domain/services/model/runtime.rs#L54-L74)
- **现象:** 运行时应用层的 `load_model` 先把当前服务从槽位取走并卸载，再加载新模型；新模型加载失败时直接返回，槽位保持为空。app-core 这边 `notify_model_loaded` 只在加载成功后调用，状态表又按后端而不是按模型存，所以失败之后这一项仍是"X 常驻、回放计划为 X"。
  - 之后在助手里用 X 发消息: `ensure_model_loaded_with_progress` 判定 X 已加载，直接放行，LLM 调用到运行时得到 `ModelNotLoaded`，每一轮都失败。
  - 在模型页对 X 点卸载也修不好: 运行时槽位是空的，卸载 RPC 返回 `ModelNotLoaded`，`notify_model_unloaded` 被前面的 `?` 跳过。
  - 只有在模型页显式加载某个模型，或者重启应用，状态才会恢复。
- **触发场景:** X 已加载时加载 Y 失败——选了显存放不下的模型、文件损坏、mmproj 加载失败等。压力重试（卸掉别的常驻模型再试）用尽之后同样落到这里。
- **为何无守卫:** 失败路径上没有任何地方调用 `notify_model_unloaded` / `invalidate_model_replay`；`unload_model` 把运行时错误原样上抛。
- **修复方向:** 加载失败时把该后端的状态复位（`resident = false`、清空回放计划）；手动卸载遇到 `ModelNotLoaded` 时按"本来就没加载"处理并照常更新状态。

<a id="run-07"></a>
#### RUN-07 · 流式生成命中 stop 序列后，会话快照必然提交失败

- **修复（2026-12-07，`1b64733a`）:** 按取舍 D: 命中 stop 时不提交，直接丢弃会话。两条路径共用一个谓词 `keeps_session_snapshot`（有会话键、worker 正常跑完、没有命中 stop、没有被中断，四样都成立才提交）; 流式转发任务的提交闸门改用它，原来那条 `failed to persist llama session snapshot after stream` 的 warn 不再出现，换成一条 debug（`llama session dropped; the next turn prefills this one again`，带 `stop_matched`），trace 里的 `llama_session_dropped` 事件多了一个 `stop_matched` 字段; 终止事件、usage、`Done` 的先后没有动，RUN-08 的恢复分支也没有动。**条目里没写的另一半**: 非流式路径（`dispatch_inference`）不会取消 worker，模型一直生成到结束，文本在返回之前才按 stop 截断，快照却照常提交——`n_past` 覆盖全部生成过的 token，`cached_prompt` 只到截断处，下一轮的增量被接在一段客户端从没见过的续写后面。这一条也改成不提交。代价（取舍 D 里写明的）: 命中 stop 的那一轮的 KV 不被复用，下一轮从上一个快照起多预填一轮。回归测试 2 个（`a_turn_cut_by_a_stop_sequence_keeps_no_snapshot`、`a_turn_that_finished_cleanly_keeps_its_snapshot`），修改前的失败是行为层面的: 按原来的闸门（`has_session && (completed || stop_matched) && !interrupted`），命中 stop 的流仍然保留快照（"a cancelled worker cannot be snapshotted"）; 红跑用的接缝（原逻辑的谓词）是这次加的。运行时对照（真实构建的 `slab-server`，Qwen2.5-0.5B，上下文 16384，带会话 id，stop 为 `"."`）: 流式——修复前命中 stop 的那一轮之后日志里有 1 条 warn（`Session 0 is not idle and cannot be snapshotted`），这一轮没有留下快照; 修复后没有 warn，只有那条 debug（`stop_matched=true`），后续两轮都正常回答。非流式——修复前命中 stop 的那一轮等了约 5 秒（模型生成到上限）才返回，提交的快照 `n_past` 是 450 而回复只有 28 个 token，下一轮的 `cached_tokens` 等于全部提示词（101 / 101），也就是用户那一轮的消息排在那段没见过的续写之后; 修复后这一轮不再提交快照（日志里是那条 debug），下一轮从头预填、正常回答（`cached_tokens` 为 0），第三轮重新复用（`cached_tokens` 146 / 166）。另有一处没有追到是哪一层: 修复前用带空白的 stop（`" the "`）做对照时，接口返回的文本比运行时提交的 `cached_prompt` 少结尾一个空格（app-core 会把 stop 值两头的空白去掉），把回复原样放回历史就让前缀对不上、快照用不上; 换成 `"."` 之后没有这个问题，命中 stop 不再提交之后这个差异也不再影响复用。

- **严重度:** Low
- **置信度:** CONFIRMED
- **位置:** 命中后取消并退出 [`engine.rs:1140-1197`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L1140-L1197)；按"已完成"去提交 [`engine.rs:1299`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L1299)、[`engine.rs:1377-1395`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L1377-L1395)；取消只置标志位 [`crates/slab-llama/src/runtime.rs:962-973`](../../../crates/slab-llama/src/runtime.rs#L962-L973)；快照的空闲判定 [`runtime.rs:926-942`](../../../crates/slab-llama/src/runtime.rs#L926-L942)；唯一清除该标志的地方 [`runtime.rs:893-910`](../../../crates/slab-llama/src/runtime.rs#L893-L910)
- **现象:** stop 序列在生成过程中命中时，转发任务把输出截到 stop 处，调用 `cancel_generate`，然后 `break`。`cancel_generate` 返回时会话的 `cancelled` 已经是 true，`stream_tx` 与剩余 token 额度也都还在。随后 `commit_managed_session` 调 `snapshot_session`，必定得到 `SessionNotIdle`，于是绑定被丢弃，并打一条 `failed to persist llama session snapshot after stream` 的 warn。代码的本意是 stop 命中也算完成并提交（`effectively_completed = completed || stop_matched`），实际从来没有成功过。
  - 后果有限: 这一轮的 KV 不被复用，下一轮从上一个快照起多预填一轮，外加一条误导性的 warn。真要提交反而有问题——KV 里有 stop 之后继续生成的内容，与截断后的 `cached_prompt` 对不上。
- **触发场景:** 模型把 stop 序列当作普通 token 逐个输出，而不是直接出 EOS。走 EOS 结束的回复不受影响。
- **修复方向:** stop 命中时不要提交，直接丢弃会话；若要保留复用，需要把快照截到 stop 边界。

<a id="run-08"></a>
#### RUN-08 · 快照恢复失败后既不回退也不清除，同一会话之后的每次调用都重复失败

- **修复（2026-11-28，`519c8af0`）:** 快照被上下文拒绝（`RestoreState`）时删掉磁盘上的那一份，并把完整提示词预填进一个新建的会话，线程不再每一轮都失败; 与快照无关的失败（模型未加载、会话数已满）保留快照、原样返回。判定放在错误类型还没被压成通用引擎错误的地方。模型指纹并入 `n_ctx` 与注意力模式，旧指纹下的缓存不会再被读到。回归测试 3 个，覆盖"被拒 → 丢弃并新建会话""正常恢复保留已缓存前缀""无关失败不动快照"。这一条没有修改前的失败记录: 旧代码里没有可以注入的接缝，测试与接缝是同一次提交加的; 条目里"实际什么情况下上游返回 0"那一环也仍未验证。

- **严重度:** Medium
- **置信度:** PLAUSIBLE（失败之后的行为确定；未证实的是实际什么情况下 `llama_state_seq_set_data` 会返回 0）
- **位置:** 恢复失败只移除内存绑定并返回 [`engine.rs:814-822`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L814-L822)；每次请求先把磁盘快照装回绑定表 [`engine.rs:750-771`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L750-L771)；只有读不到或 sidecar 解析失败才算未命中 [`bin/slab-runtime/src/infra/backends/ggml/llama/kv_cache_store.rs:86-112`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/kv_cache_store.rs#L86-L112)；指纹只有路径、参数量、文件大小 [`kv_cache_store.rs:37-46`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/kv_cache_store.rs#L37-L46)；[`crates/slab-llama/src/runtime.rs:834-843`](../../../crates/slab-llama/src/runtime.rs#L834-L843)；接口约定 [`vendor/llama/include/llama.h:866-870`](../../../vendor/llama/include/llama.h#L866-L870)；重载时重新采样显存 [`crates/slab-app-core/src/model_auto_unload.rs:844-851`](../../../crates/slab-app-core/src/model_auto_unload.rs#L844-L851)
- **现象:** C 接口的约定是返回 0 表示加载失败，slab-llama 把它映射成 `RestoreState`。`prepare_managed_session` 遇到这个错误只把内存里的绑定删掉就返回，没有退回新建会话重新预填；磁盘上的那份快照也没有删。下一个请求进来时又从磁盘把同一份快照装回来，前缀仍然匹配，于是再失败一次。线程历史是只增不减的，前缀不会自己变，这个线程此后每一轮都报同一个错，直到上下文压缩改写历史、提示词前缀变化，或者换线程。
- **触发场景:** 任何一次快照恢复失败。能想到的来源有: 两次加载之间 `n_ctx` 不同（`auto` 上下文按当时的空闲显存解析，空闲卸载后重载会重新采样）、运行时库升级后状态布局变化、快照文件损坏。这几种情况下上游是否确实返回 0 没有验证。
- **修复方向:** 恢复失败时删掉对应的磁盘快照并退回 `CreateFresh`；指纹里并入 `n_ctx` 与注意力配置。

<a id="run-09"></a>
#### RUN-09 · 并发会话共用一份 n_ctx，容量检查却按单会话算；总量超限时所有在生成的会话一起报错

- **修复（2026-12-07，`28f952ee`）:** 先复现，再按取舍 E、F 改。**复现**（真实构建，Qwen2.5-0.5B，1 个 worker，上下文 1024）: 运行时日志里 `n_ctx = 1024`、`n_ctx_seq = 1024`、`kv_unified = true`——条目里没有证实的那一环成立，统一 KV 下每个上下文就是一份 1024 个格子的池子; 两段各约 700 个 token 的提示词并发时，先到的会话流出 82 个字符后报错、后到的没出首 token 就报错，两条都是 "llama decode could not find a KV slot for the current batch (context_length=1024, batch_tokens=512, active_sessions=2)"; 600 加 259 个 token（合计放得下）并发时，两边各生成约 1 秒后被同一条错误一起打断（`batch_tokens=2`）。助手一侧同样: 上下文 10240，两个线程同时开一轮（各约 7.2k token），两个都变成 interrupted。**改动**（[`crates/slab-llama/src/runtime.rs`](../../../crates/slab-llama/src/runtime.rs)）: 每一步先把"已经在喂或在生成的会话各自占着、还要喂的 token"加起来（`SharedContext`），原来那处单会话检查之后再加一道共享检查;提示词放不下时只结束这一条会话，逐个 token 的那处在余量用完时照旧干净地截断; 已经在喂或在生成的会话排在前面，还没开始喂的排后面、先来的在前，放不下的新会话当场失败。新错误 `LlamaError::SharedContextExhausted` 的文案是 "other conversations on this context hold {n} of the model's {m}-token context window, leaving no room for the {k} tokens this conversation needs"，带着 "context window"，`classify_llm_error` 把它认成溢出，走"强制压缩一次再重试"; agent 的标记表没有改，只加了一条测试钉住（`classify_llm_error_recognises_a_context_filled_by_other_sessions`）。回归测试 5 个（`shared_context_counts_what_every_session_holds`、`shared_context_treats_zero_context_as_unbounded`、`a_prompt_that_has_not_started_feeds_last`、`shared_context_error_names_what_the_other_sessions_hold`，以及 agent 的那一条），修改前的失败是行为层面的两处: 共享检查恒放行（"a third prompt does not fit next to them"）、新会话不排在后面（"a session already feeding goes before a new one"）; 红跑用的接缝（恒真的 `fits`、恒 0 的 `feeding_tier`）是这次加的，错误文案那一条没有修改前的记录。**运行时对照**（条件同上; 修复后又在含 RUN-10 的最终构建上重跑一遍，结果相同）: 700 加 708 个 token——修复后先到的会话正常跑完（`length`），后到的 61–65 毫秒就失败，文案是 "…hold 741–743 of the model's 1024-token context window, leaving no room for the 731 tokens this conversation needs"，运行时日志里不再有 KV slot 那一句; 600 加 259 个 token——修复后两边都跑到余量用完，以 `length` 干净地结束，没有报错; 助手两个线程——后到的线程 0.8 秒拿到新文案，走了强制压缩（只有一条消息，压不动），这一轮以这个错误结束（`interrupted`）; 先到的线程照常完成（`completed`、没有错误，7.5 秒; 这个 0.5B 模型对这道题本来就不出文字，修复前的构建单独跑也是这样），修复前是两个一起被打断。**按字面实现带来的行为，留给用户确认:** (1) 原来的单会话检查从"这一批放不放得下"改成"整段提示词放不放得下"——不然单独一个超长提示词会在第一批就被新检查拦下、报成"其他会话占着 0 个格子"; 结果是 46 那条错误的文案不变，但超长的提示词现在第一批就报错，不再先把上下文喂满。(2) 快照恢复（`CreateSession` 带快照）没有经过这道共享检查: 上下文被别的会话占着时 llama.cpp 拒绝恢复，RUN-08 的分支把它当成"坏的快照"删掉磁盘上的那一份再整段重填，重填时才被新检查拦下——后到的会话仍然报新文案、先到的照常跑完，只是丢了一份好的磁盘快照（已在真实构建上复现，见第 5 节第 52 项）。(3) 思考预算注入的 `</think>` 也走喂提示词的那一处: 余量被别的会话占完时它以错误结束而不是截断（只读了代码）。(4) 压缩预算没有按并发分摊（取舍 G），见第 5 节第 53 项。

- **严重度:** Medium
- **置信度:** PLAUSIBLE（容量检查与错误扩散是 slab 自己的代码，确定；统一 KV 在总量不足时让整批 decode 失败这一点没有在 vendored 构建上验证）
- **位置:** 容量检查只看本会话 [`crates/slab-llama/src/runtime.rs:775-802`](../../../crates/slab-llama/src/runtime.rs#L775-L802)，调用处 [`runtime.rs:1025-1030`](../../../crates/slab-llama/src/runtime.rs#L1025-L1030)、[`runtime.rs:1049`](../../../crates/slab-llama/src/runtime.rs#L1049)；decode 失败时发给所有在流式的会话 [`runtime.rs:1091-1106`](../../../crates/slab-llama/src/runtime.rs#L1091-L1106)、[`runtime.rs:761-773`](../../../crates/slab-llama/src/runtime.rs#L761-L773)；统一 KV 默认开启 [`crates/slab-llama/src/context_params.rs:23-40`](../../../crates/slab-llama/src/context_params.rs#L23-L40)
- **现象:** 每个 llama 上下文只有一份 `n_ctx` 大小的 KV，`kv_unified` 下所有会话共用。容量检查却是逐会话做的: 只要"本会话 `n_past` + 本批 token ≤ n_ctx"就放行。两个会话同时在生成、各自的 `n_past` 都在预算内时，合起来可以超过 `n_ctx`；这时整批 decode 失败，错误被发给该上下文上所有正在生成的会话，包括并没有超标的那个。app-core 的压缩预算读的也是同一个 `n_ctx`，按线程各自计算，不会为并发留余量。
- **触发场景:** 同一个模型上有两个会话同时生成（并行子代理、后台线程与前台线程），两边的上下文加起来超过 `n_ctx`。上下文越小越容易碰到。
- **修复方向:** 准入时按同一上下文上所有活跃会话的 `n_past` 之和判断，放不下时拒绝新会话并返回可识别的错误；压缩预算按并发数分摊。

<a id="run-10"></a>
#### RUN-10 · 会话 KV 快照在内存里没有上限，磁盘上只按个数限量

- **修复（2026-12-07，`e0a219fc`）:** 先量后改。**实测**（真实构建，Qwen2.5-0.5B）: 快照约 12.3 KB/token（450 个 token 5,535,600 字节; 一个约 8900 个 token 的会话 109.5 MB）; 上下文 16384 下开 12 个这样的会话，运行时进程的私有内存从 1293 MB 涨到 2597 MB，每个会话涨约 105 MB，磁盘上 1256 MB，没有任何淘汰; 同一个模型用 5 个上下文长度加载（5 个指纹）各开 16 个会话，磁盘上 8.166 GiB（80 份），每个指纹停在 16 份，再多也不清。**改动**: 内存——`Ready` 绑定记下提交时间（`last_used`），提交之后常驻快照的总字节超过 `MAX_RESIDENT_SNAPSHOT_BYTES` 就从最早提交的开始淘汰，只动 `Ready`、不动 `Busy`，被淘汰的会话下一轮从磁盘读回; 磁盘——`KvCacheStore` 加了整个 kv-cache 根目录的字节上限 `MAX_KV_CACHE_BYTES`，每次写入之后按修改时间从旧到新删，刚写的那一份不删，每个模型 16 份的个数上限保留。`bin/slab-runtime/README.md` 里加了一节"Session KV Cache"。**两个常量按取舍 H、I 是写死的，取值留给用户确认**: 内存 1 GiB（0.5B 能留 8–12 个 7–10k token 的线程; 9B 约 39 KB/token，只能留 3 个左右），磁盘 8 GiB（一组 16 份 9B 快照就 4.6 GiB，再小会反复淘汰）。回归测试 5 个（`resident_snapshots_over_the_budget_go_from_the_oldest`、`a_busy_binding_is_never_evicted_and_holds_no_snapshot_bytes`、`sessions_over_the_byte_budget_go_from_the_oldest`、`a_session_alone_over_the_budget_stays`、`the_byte_budget_spans_every_model`），修改前的失败都是行为层面的: 超限之后什么也没淘汰（"left: [] right: ["oldest"]"、"left: 3 right: 2"、"the older session goes"）; 红跑用的接缝（不淘汰的空函数）是这次加的，磁盘那三条对修改时间相同的两份不断言先后。**运行时对照**（条件同上）: 12 个会话——修复后第 9 个会话之后私有内存停在 2280 MB（常驻约 986 MB），不再随会话数增长，日志里逐条记着淘汰了谁（含后续轮次重新提交引起的，共 15 次），12 个后续轮次都正常回答、`cached_tokens` 都大于 0（被淘汰的那三个确实是从磁盘读回的），耗时与修复前相同（约 1.9 秒）; 磁盘——修复后第 5 轮越线时删掉了全局最旧的两份（第一个指纹下的 `kv-m0`、`kv-m1`），最终 78 份、7.962 GiB，在上限以内。**按字面实现带来的行为，留给用户确认:** (1) 上限只算 `Ready` 绑定，进行中的请求手里的快照不计入，峰值会比 1 GiB 高出同时在跑的那几份; (2) 磁盘上限对真实的 app home 第一次生效时会把最旧的快照删到上限以内——这台机器上那里现在有 55 份、12.64 GiB（第 5 节第 55 项）; (3) 删除模型或会话时仍然不清理（取舍 J，第 5 节第 54 项），上限是唯一的边界。

- **严重度:** Low
- **置信度:** PLAUSIBLE（持有方式确定；体积是按 KV 结构推算，没有实测）
- **位置:** 提交后把整份快照留在绑定表 [`engine.rs:849-884`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L849-L884)；只有出错、取消或模型重载才移除 [`engine.rs:886-903`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L886-L903)、[`engine.rs:458-466`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L458-L466)；每轮整份落盘 [`engine.rs:408-435`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L408-L435)；磁盘侧只按个数淘汰 [`kv_cache_store.rs:26-27`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/kv_cache_store.rs#L26-L27)、[`kv_cache_store.rs:116-172`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/kv_cache_store.rs#L116-L172)
- **现象:** 每轮结束后，整段对话的 KV 被复制成宿主内存里的字节数组，作为 `Ready` 绑定常驻；用过的每个会话键各留一份，直到该模型被重新加载或卸载。快照体积与 token 数成正比——按 f16 KV 推算，每 token 约 `2 × 层数 × KV 头数 × 头维度 × 2` 字节，7B–8B 级模型在 60–130 KB。同一个模型下开过的线程越多、线程越长，运行时进程的常驻内存越大，没有淘汰。磁盘侧每轮把同一份快照整份写一遍，每个模型最多留 16 个会话目录，只按个数、不按字节，删除模型或线程也不会清理。
- **触发场景:** 同一个模型连续使用多个长线程。
- **修复方向:** 绑定表加总量上限与 LRU；磁盘缓存加字节上限，并在删除模型 / 线程时清理。

<a id="run-11"></a>
#### RUN-11 · 本地结构化输出的 JSON Schema → GBNF 编译器没有复杂度上限，一个几十字节的请求就能让 slab-server 栈溢出退出

- **修复（2026-11-28，`5fc37c08`）:** `minItems` / `maxItems` 与 `prefixItems` 的长度上限 256，`$ref` 连续跳转不超过 32 次，单个 schema 最多生成 2048 条规则，超出都返回 400; 对象成员改成"按顺序可选"的链式写法，每个字段只占常数条规则。上限放在编译器里，`local.rs` 的两个调用点都经过它，`schemas/chat.rs` 没有改。**修复中发现第二个口子:** 一串互不相同、层层指向的 `$ref` 不产生任何规则就能把递归深度撑爆（环检测只比较引用字符串），上面的跳转上限即为此而设。修改前的复现: `maxItems: 1_000_000` 与 20 000 跳的 `$ref` 链都让测试进程以 `STATUS_STACK_OVERFLOW` 退出。修改后 10 个编译器测试通过，其中一项在 2 MiB 的线程栈（tokio 给请求的栈大小）上编译上限处的最坏 schema; 另外把上限临时放到 4 倍仍能通过，说明现在的上限至少有 4 倍余量。真实服务上的对照: `maxItems: 1_000_000` 得到 400（"supports minItems and maxItems up to 256"），进程仍在; 30 个可选字段的 schema 正常编译。

- **严重度:** Critical
- **置信度:** CONFIRMED
<!-- 收尾复核前的原值，保留备查（不计入渲染）

- **严重度:** Medium
- **置信度:** CONFIRMED
-->
- **位置:** 编译入口 [`crates/slab-app-core/src/domain/services/chat/gbnf.rs:32-66`](../../../crates/slab-app-core/src/domain/services/chat/gbnf.rs#L32-L66)；数组约束读入后没有上限 [`gbnf.rs:413-440`](../../../crates/slab-app-core/src/domain/services/chat/gbnf.rs#L413-L440)；递归深度等于 `maxItems` [`gbnf.rs:561-597`](../../../crates/slab-app-core/src/domain/services/chat/gbnf.rs#L561-L597)，等于 `minItems` [`gbnf.rs:599-623`](../../../crates/slab-app-core/src/domain/services/chat/gbnf.rs#L599-L623)；对象字段每层分两支 [`gbnf.rs:378-402`](../../../crates/slab-app-core/src/domain/services/chat/gbnf.rs#L378-L402)；请求校验只看 `type` [`crates/slab-app-core/src/schemas/chat.rs:1041-1055`](../../../crates/slab-app-core/src/schemas/chat.rs#L1041-L1055)；调用处 [`local.rs:234-238`](../../../crates/slab-app-core/src/domain/services/chat/local.rs#L234-L238)
- **现象:** `response_format.json_schema` 对本地模型会被编译成 GBNF，编译发生在 app-core 里、同步跑在请求的 async 任务中。编译器把数组长度约束展开成逐个元素的递归: `compile_finite_uniform_array_items` 每层减一，深度等于 `maxItems`；没有 `maxItems` 时深度等于 `minItems`。`maxItems` / `minItems` 从请求里原样读入，校验层只检查 `type` 是否合法。
  - `{"type":"array","items":true,"maxItems":1000000}` 这种几十字节的 schema 让递归深入到栈溢出，Rust 进程直接退出，所有连接一起断开。
  - 对象走的是另一条路: `compile_object_members` 每个字段分"跳过 / 包含"两支，规则数是字段数的指数。30 个属性就是二十亿条规则，表现为 CPU 与内存耗尽。
  - 两条都在调用运行时之前发生，模型不需要真的加载，只要目录里有本地模型。
- **触发场景:** 任何能调用 `/v1/chat/completions` 的客户端（外部 API 调用方、拿到 `chat:complete` 权限的插件）。误触发不太容易，蓄意的话一个请求就够。
- **为何无守卫:** `validate_schema_like` 只校验 `type`；编译器对数组长度、属性个数、规则总数都没有限制；嵌套深度靠 serde_json 自带的 128 层限制兜住，数组长度与字段个数没有对应的东西。
- **修复方向:** 给 `maxItems` / `minItems` 设上限（超过就拒绝或退回不限长度的通用数组），规则总数设预算；对象成员改成 llama.cpp 示例里那种"按顺序可选"的线性写法。
- **收尾复核:** 严重度由 Medium 上调为 Critical。一个几十字节的请求就能让 slab-server 进程退出，所有连接一起断开，桌面端也不会自动重启它。触发面是不鉴权的 `/v1/chat/completions`（见 [SEC-01](#sec-01)）；与 [SEC-03](#sec-03) 同档，区别只在触发方式——这里请求体必须是 JSON，跨页直接发会被预检拦住，要走 DNS 重绑定、局域网或本机客户端。另核实到一点: 对象分支的两路递归是在判断字段是否必填之前就都算了的（[`gbnf.rs:389-390`](../../../crates/slab-app-core/src/domain/services/chat/gbnf.rs#L389-L390) 在 397 行的判断之前），所以 30 个字段即使全是必填也是指数级。

<a id="run-12"></a>
#### RUN-12 · 本地流式补全遇到含非 ASCII 字符的 stop 序列会 panic，连接直接中断

- **修复（2026-11-28，`13ab0954`）:** 没有再复制一份，而是把 app-core 与运行时两处私有实现合并进 `slab-utils::thinking_markers`（那个模块本来就是这些解析函数的唯一归宿），只考虑落在字符边界上的后缀; 同模块里原有的 `trailing_partial_marker_len` 是同一种字节切法（`slab-agent` 的 `llm_output` 也在用它），一并改掉。修改前的复现: `stop: ["回答："]` 让两个新测试在字节切片处 panic。修改后 `slab-utils`、`slab-agent`、app-core、`slab-runtime` 四处的相关测试全部通过。没有用真实本地模型发流式请求验证。

- **严重度:** Medium
- **置信度:** CONFIRMED
- **位置:** [`crates/slab-app-core/src/domain/services/chat/local/reasoning.rs:34-43`](../../../crates/slab-app-core/src/domain/services/chat/local/reasoning.rs#L34-L43)（`trailing_partial_stop_len`）、调用链 [`reasoning.rs:45-61`](../../../crates/slab-app-core/src/domain/services/chat/local/reasoning.rs#L45-L61)、[`reasoning.rs:93-134`](../../../crates/slab-app-core/src/domain/services/chat/local/reasoning.rs#L93-L134)；每个内容增量都会经过 [`local.rs:425-433`](../../../crates/slab-app-core/src/domain/services/chat/local.rs#L425-L433)、[`local.rs:469-476`](../../../crates/slab-app-core/src/domain/services/chat/local.rs#L469-L476)；stop 只做 trim [`crates/slab-app-core/src/schemas/chat.rs:1134-1136`](../../../crates/slab-app-core/src/schemas/chat.rs#L1134-L1136)；运行时一侧已经修过的同一函数 [`engine.rs:2105-2118`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L2105-L2118)
- **代码:**
  ```rust
  38:  let max = raw.len().min(value.len().saturating_sub(1));
  39:  (1..=max).rev().find(|len| raw.ends_with(&value[..*len])).unwrap_or(0)
  ```
- **现象:** 为了扣住"可能是 stop 开头"的尾部，这个函数按字节长度去切 stop 序列本身。`value[..len]` 在 `len` 落在多字节字符中间时会 panic。只要 stop 里有一个非 ASCII 字符，第一次探测基本就会切在字符中间: stop 为 `"我是"` 时，累积内容不足 5 字节就切在 1–4 之间的某个位置，够 5 字节就切在 5。
  - 流式路径上每个内容增量都会调用它（没命中完整 stop 时）。所以第一个内容 token 到达时流就 panic，HTTP 连接被断开，客户端拿到的是没有错误体的半截响应。
  - 运行时里的同名函数已经改成只在字符边界上取后缀，并带了中文 stop 的测试；app-core 这份拷贝没有同步。
- **触发场景:** 对本地模型发 `stream: true` 的 `/v1/chat/completions`，`stop` 里带中文或其它多字节字符（例如 `"回答："`）。非流式路径走的是 `find`，不受影响；云模型在流式模式下不支持 `stop`；Agent 路径不传 `stop`。
- **修复方向:** 把运行时的实现搬过来（按 `char_indices` 取后缀再 `starts_with`），或者直接复用同一份函数。

<a id="run-13"></a>
#### RUN-13 · 带会话 id 的 `/v1/chat/completions`：重试与续写都会在提示词和库里的历史中留下重复消息

- **严重度:** Low
- **置信度:** CONFIRMED
- **位置:** 历史合并的判据 [`crates/slab-app-core/src/domain/services/chat/session.rs:37-61`](../../../crates/slab-app-core/src/domain/services/chat/session.rs#L37-L61)；调用 LLM 之前先落库 [`mod.rs:167-168`](../../../crates/slab-app-core/src/domain/services/chat/mod.rs#L167-L168)、[`mod.rs:186-203`](../../../crates/slab-app-core/src/domain/services/chat/mod.rs#L186-L203)；回复落库不分是否续写 [`mod.rs:294-299`](../../../crates/slab-app-core/src/domain/services/chat/mod.rs#L294-L299)、[`mod.rs:396-400`](../../../crates/slab-app-core/src/domain/services/chat/mod.rs#L396-L400)；续写的校验 [`crates/slab-app-core/src/schemas/chat.rs:961-989`](../../../crates/slab-app-core/src/schemas/chat.rs#L961-L989)
- **现象:** `build_messages` 判断"客户端是否自带历史"只看请求里的消息数是否大于 1。等于 1 时把库里的历史接在前面。用户消息在调用 LLM 之前就写进库里，写入没有去重。
  - 第一次请求失败（模型没加载、超时等）后客户端重发同一条消息: 库里已经有这条，合并后提示词里它出现两次，重发的那条又写进去一次。之后这个会话的每一轮都带着重复的用户消息。
  - `continue_generation` 带会话 id、只发一条 assistant 消息: 上一轮正常完成的那条回复已经在库里，提示词里它连续出现两次；续写结果作为新的一条 assistant 消息入库，历史里出现两条连续的 assistant 消息，再续写一次就变成三条。
- **触发场景:** 只影响带 `id` 的有状态会话接口（外部客户端、插件）。助手的 Agent 路径 `id` 为空、自带全部历史，不经过这里。
- **修复方向:** 合并时按内容去重（或用请求 id 做幂等）；续写结果并入被续写的那条 assistant 消息，而不是新插一行。

<a id="run-14"></a>
#### RUN-14 · 空闲卸载在检查之后不再复核：卸载进行期间到达的请求以 `ModelNotLoaded` 失败

- **修复（2026-12-06，`ff9e47de`）:** 后端增加"卸载中"状态。空闲计时器到点之后，在同一把锁里最后看一眼并进入这个状态（计时器检查期间到达的请求会在这里让卸载作废），运行时应答之后清除。这期间到达的请求先等卸载结束（上限 30 秒），再走正常的重载路径。取舍 E。回归测试: `request_arriving_during_idle_unload_waits_then_reloads`（`model_auto_unload.rs`，用测试基座把卸载卡在运行时里），修改前失败——请求没有等卸载，径直去了已经清空的槽位。运行时验证（真实构建的 `slab-server`，Qwen2.5-0.5B，空闲等待设为最短的 0 分钟）: 上一条回答一到就发下一条，背靠背 100 次，修复前 2 次得到 500（`runtime_model_not_loaded`，"model is not loaded"，5 毫秒内返回），其余 98 次约 1.1 秒（请求落在卸载完成之后，走的是自动重载）; 修复后 100 次全部成功。按 0、10、30、60、100、200、400 毫秒的固定偏移发的 10 次里修复前也没有失败: 这台机器上卸载本身只花 1–16 毫秒，固定偏移的请求都落在卸载结束之后，所以只有背靠背发送才打得中这个窗口。

- **严重度:** Low
- **置信度:** CONFIRMED（检查与调用之间的顺序）；窗口期内请求的实际报错形态没有在运行时复现
- **位置:** [`crates/slab-app-core/src/model_auto_unload.rs:399-450`](../../../crates/slab-app-core/src/model_auto_unload.rs#L399-L450)（计时器: 406–411 行在锁内确认 `active_refs == 0` 且序号未变，随后还有配置读取、一个 hook 和卸载 RPC，状态到 445 行才翻转）；请求一侧 [`model_auto_unload.rs:146-164`](../../../crates/slab-app-core/src/model_auto_unload.rs#L146-L164)（`acquire_for_inference` 只在入口看一次 `auto_unloaded`）与 [`crates/slab-app-core/src/domain/services/llm/local.rs:53-63`](../../../crates/slab-app-core/src/domain/services/llm/local.rs#L53-L63)
- **现象:** 计时器确认空闲之后到 `mark_replayable_unloaded` 之间，`resident` 一直为真。这期间到来的请求能正常拿到引用，`try_reload_if_needed` 看到 `auto_unloaded` 还是假就直接放行；等它到了运行时，模型已经被卸载。第 5 节原来估的窗口是"几个 await"，实际包含整个卸载 RPC 的时长。
- **触发场景:** 空闲计时器到点的那一两秒内正好有请求到达——用户离开足够久之后回来发消息，或者后台任务恰好在这一刻调用同一后端。该请求失败并报错；下一次请求会触发自动重载，恢复正常。
- **为何无守卫:** `acquire` 会推进 `idle_seq` 让尚未触发的计时器失效，但计时器触发之后没有对称的复核。
- **修复方向:** 把"确认空闲"挪到紧贴卸载 RPC 的位置，并在这段时间里让新来的 `acquire` 等待或直接走重载（例如引入 `Unloading` 状态）；或者卸载返回后检查 `active_refs`，不为零就立即重载。
- **来源:** 第 5 节待确认项第 12 项，收尾复核时转为正式条目。

<a id="run-15"></a>
#### RUN-15 · 自动重载没有单飞保护：两个请求同时到达时各加载一遍，第二次加载会把第一次加载好之后已在生成的请求掐断

- **修复（2026-12-06，`bb68ccd5`）:** 每个后端一把加载锁，整个加载期间持有。第一个请求执行重载，其余请求排在这把锁上并沿用它的结果: 成功就继续，失败就带着同一个错误结束，不再各加载一遍。显式加载（模型页、`/v1/models/load` 与 `/switch`、`turn/start` 的预加载）排在同一把锁上; 等到的那次加载放进去的正是自己要的模型时，这次显式加载不再重复加载; 没等到任何加载的显式加载照常执行，所以改了设置之后重新加载仍然有效。取舍 D。回归测试（`model_auto_unload.rs` 的 `tests`）: `concurrent_requests_share_one_auto_reload`、`concurrent_requests_fail_together_when_the_shared_reload_fails`、`explicit_load_waits_for_an_in_flight_reload_and_reuses_it`，修改前都失败（运行时被加载了 2 次而不是 1 次; 等待的请求没有跟着失败; 排在重载后面的显式加载多加载了一次）。字面实现带来的一处行为，留给用户确认: 用户显式加载模型 X 时，如果恰好有一个自动重载 X 的加载在途，这次显式加载算作已完成——这次点击带来的设置变化（例如上下文长度）不会被应用，要等下一次加载。没有在真实模型上验证并发重载: 触发需要两个请求落在同一个自动重载窗口里，这一轮没有构造。

- **严重度:** Low
- **置信度:** CONFIRMED（重载路径的代码）；没有找到必然并发的调用方，触发靠时间上的巧合
- **位置:** [`crates/slab-app-core/src/model_auto_unload.rs:796-834`](../../../crates/slab-app-core/src/model_auto_unload.rs#L796-L834)（在锁内读出 `auto_unloaded` 与回放计划后释放锁）、[`model_auto_unload.rs:860-880`](../../../crates/slab-app-core/src/model_auto_unload.rs#L860-L880)（之后直接加载，不再复核）；加载只串行不去重 [`model_auto_unload.rs:503-507`](../../../crates/slab-app-core/src/model_auto_unload.rs#L503-L507) 与 [`model_auto_unload.rs:542-543`](../../../crates/slab-app-core/src/model_auto_unload.rs#L542-L543)；运行时先卸旧再加载 [`bin/slab-runtime/src/application/services/ggml_llama_service.rs:23-33`](../../../bin/slab-runtime/src/application/services/ggml_llama_service.rs#L23-L33)
- **现象:** 后端处于 `auto_unloaded` 状态时（空闲卸载之后，或运行时重启之后），每个调用 `acquire_for_inference` 的请求都会各自走一遍重载。`load_pressure_lock` 只保证它们不同时下发: 第一个加载完、请求开始在新的引擎上产出之后，第二个才拿到锁并再次调用 `load_model`，运行时把上一个引擎连同它的会话一起换掉。后果与 [RUN-05](#run-05) 相同（流被静默截断，或在两次加载之间得到 `ModelNotLoaded`），外加一次多余的加载。
- **触发场景:** 同一后端上有两个绕过 `turn/start` 预加载的调用在同一时间窗内到达，例如外部客户端并发的 `/v1/chat/completions`、后台任务与用户消息同时到达、`turn/start` 的显式加载与后台调用重叠。没有找到每次都会并发的调用方。
- **为何无守卫:** 重载状态没有"正在加载"这一项；`notify_model_loaded` 只在加载完成后才清 `auto_unloaded`。
- **修复方向:** 给重载加单飞（按后端的加载互斥，等待者复用结果），或者在拿到 `load_pressure_lock` 之后复核 `auto_unloaded`。与 RUN-05、RUN-14 同在模型生命周期这一处，适合一起改。
- **来源:** 第 5 节待确认项第 10 项，收尾复核时转为正式条目。

<a id="run-16"></a>
#### RUN-16 · 模型自带的 chat template 在请求路径里同步渲染，没有任何步数上限

- **修复（2026-12-06，`44e2819d`）:** minijinja 启用 `fuel`，每次渲染的指令预算是 100 万条，用完即按"chat template 无效"返回 400。取舍 Q; 渲染仍然是同步调用，没有放进带超时的阻塞任务（预算用尽就会返回，不再无限占住线程）。预算的依据: 实测 Qwen3.5 的模板渲染纯文本历史每条约 74 条指令、带工具调用的历史每条约 98 条（502 条消息、60 个工具时 49,477），所以 100 万条够一万条消息; 有一条测试钉住几百条消息的历史用不到预算的十分之一。回归测试: `a_template_that_never_stops_rendering_is_refused`（模板是两层嵌套的 `range` 循环; 修改前 5 秒内不返回，测试自己的超时先到）。最初用单层的大 `range` 没有复现——minijinja 自己把单次 `range` 限制在 10 万个元素。字面实现带来的边界，留给用户确认: 预算是固定的，特别长的历史（万条以上）会被拒绝; fuel 只数指令条数、不数每条指令的开销，在有界循环里重复昂贵操作的模板不在覆盖范围内（这一种没有实测）。没有用真实的模型文件验证。

- **严重度:** Low
- **置信度:** CONFIRMED（渲染路径与依赖特性）；没有用真实模板实测挂起
- **位置:** [`crates/slab-app-core/src/domain/services/chat/template.rs:84-170`](../../../crates/slab-app-core/src/domain/services/chat/template.rs#L84-L170)（91 行新建 `Environment`，167 行同步 `render`，没有设置 fuel）；请求路径上的调用 [`crates/slab-app-core/src/domain/services/chat/local.rs:222-227`](../../../crates/slab-app-core/src/domain/services/chat/local.rs#L222-L227)；依赖特性 [`Cargo.toml:158`](../../../Cargo.toml#L158)（minijinja 只启用了 `json`，没有 `fuel`）
- **现象:** 模板来源是模型包或 GGUF 的 `tokenizer.chat_template`，每次本地对话都会渲染一遍。工作区的 minijinja 没有启用 `fuel` 特性，引擎里没有任何指令预算；渲染是同步调用，外面也没有超时。模板里只要有一个实际上跑不完的循环（例如对很大的 `range(...)` 迭代，或对长历史做平方级的嵌套遍历），渲染所在的 tokio 工作线程就被一直占住，请求不会返回。
- **触发场景:** 加载了一份 chat template 带有这种循环的模型文件（恶意或写坏），之后每次发消息都会挂住一个工作线程；重试几次之后 slab-server 没有空闲的工作线程。递归类模板不受此影响: minijinja 默认的递归上限是 500。
- **为何无守卫:** 没有步数上限、没有超时，加载模型时也不校验模板。
- **修复方向:** 给 minijinja 启用 `fuel` 并设置预算（超限按"模板无效"报错），同时把渲染放进带超时的阻塞任务。
- **来源:** 第 5 节待确认项第 14 项，收尾复核时转为正式条目。

---

### 页面层与移动端

UI-01 来自第二阶段。第三阶段在这一块读了 `packages/slab-core/src/harness` 的 `stream.ts` 全文与 `conversation-controller.ts` 的 529–2031 行，assistant 的 `use-assistant-sessions.ts` 全文与 `assistant-chat-pane.tsx` 的 196–425 行，workspace 的 `workspace-file-system-provider.ts` 全文与 `workspace-services.ts` 的 100–250 行，plugins 的 `use-plugin-authorization.tsx` 与 `plugin-runtime-client.ts` 全文。其余页面仍然**没有审**，清单见第 6 节。第五阶段补读了 slab-core 没读的部分、设置页的两个编辑器、工作区 / 助手 / hub / 插件 / 任务页的主要 hook 以及 Flutter 的网络、设置、会话层，新增 [UI-03](#ui-03)、[UI-04](#ui-04)，另有 [SEC-07](#sec-07)（列在本文件前面的第五阶段小节里）; 页面层仍有一大半没读，逐文件清单同样在第 6 节。

<a id="ui-01"></a>
#### UI-01 · 设置页"恢复默认"期间输入的新草稿被静默丢弃

- **严重度:** Low
- **置信度:** CONFIRMED
- **位置:** [`packages/slab-ui/src/pages/settings/hooks/use-settings-autosave.ts:233-292`](../../../packages/slab-ui/src/pages/settings/hooks/use-settings-autosave.ts#L233-L292)（`resetSetting`）、[`use-settings-autosave.ts:220-231`](../../../packages/slab-ui/src/pages/settings/hooks/use-settings-autosave.ts#L220-L231)（`setDraftValue`）、[`use-settings-autosave.ts:114-124`](../../../packages/slab-ui/src/pages/settings/hooks/use-settings-autosave.ts#L114-L124)（`saveDraft` 取快照）、[`packages/slab-ui/src/pages/settings/utils.ts:162-165`](../../../packages/slab-ui/src/pages/settings/utils.ts#L162-L165)
- **现象:** `resetSetting` 开始时只清掉自动保存定时器，既不清草稿也不锁字段。请求在途时用户继续编辑，会写入新草稿并排上新的定时器。请求成功后无条件删除该字段的草稿并 `refetch`，字段回到默认值。随后定时器触发 `saveDraft`，此时 `drafts[pmid]` 已不存在，`buildRequestBody` 回退到 `effective_value`，再发一次写入当前值的 PUT。
- **触发场景:** 点击"恢复默认"后，在该请求返回前继续输入。会触发服务端重载的设置项往返更久，更容易遇到。
- **修复方向:** 重置期间禁用该字段；或成功后沿用 `saveDraft` 的做法，只删除与重置开始时相同的那份草稿。

<a id="ui-02"></a>
#### UI-02 · 工作区文件监听断一次就不再恢复，之后的磁盘变化不再同步到编辑器

- **严重度:** Medium
- **置信度:** CONFIRMED
- **位置:** `onError` 的处理 [`packages/slab-ui/src/pages/workspace/lib/workspace-file-system-provider.ts:444-463`](../../../packages/slab-ui/src/pages/workspace/lib/workspace-file-system-provider.ts#L444-L463)；`clearCache` 顺带停掉共享监听 [`workspace-file-system-provider.ts:150-159`](../../../packages/slab-ui/src/pages/workspace/lib/workspace-file-system-provider.ts#L150-L159)；`watch()` 只在没有共享监听时才新建 [`workspace-file-system-provider.ts:384-421`](../../../packages/slab-ui/src/pages/workspace/lib/workspace-file-system-provider.ts#L384-L421)；EventSource 的创建与关闭 [`packages/slab-core/src/workspace/bridge.ts:443-462`](../../../packages/slab-core/src/workspace/bridge.ts#L443-L462)
- **现象:** 监听走一条 `/v1/workspace/watch` 的 SSE。浏览器原生 `EventSource` 在连接断开后会自己重连，重连前先派发一次 `error`。这里的 `onError` 把任何一次 `error` 都当成"流已经不可信": 清空缓存、发一次根目录变更，并在 `clearCache()` 里把共享监听连同它的 `EventSource` 一起关掉。`close()` 之后不会再重连。
  - 关掉之后没有任何地方重建。已有的文件监听者手里拿的是旧对象的 dispose，文件服务也不会再调 `watch()`，直到用户打开一个新文件、切换工作区或刷新页面。
  - 断开之后: 资源管理器不再反映磁盘变化; 已打开的编辑器收不到"文件已在磁盘上修改"，用户此时保存会直接覆盖 Agent 或外部工具写入的内容，没有冲突提示。出错那一刻发出的根目录变更只让资源管理器重读一遍。
- **触发场景:** 工作区打开期间 SSE 断开一次——slab-server 重启、机器休眠唤醒、网络切换。本机桌面用法下不常见，远程访问时常见。
- **为何无守卫:** 页面里没有在 `visibilitychange` / `online` / 窗口重新获得焦点时重建监听的逻辑，监听丢失后也没有向用户提示。
- **修复方向:** 区分瞬时断开与永久失败（`readyState` 仍是 `CONNECTING` 时不要关闭，让 `EventSource` 自己重连）；永久失败时退避重建；至少在断开期间给编辑器标记"磁盘状态未知"。

---

### 推理运行时与 Agent 服务层的尾巴（第五阶段）

本小节来自第五阶段对前四个阶段没读过的部分的审查: `domain/services/llm/cloud.rs`、`chat/cloud.rs`、`infra/rpc/{runtime_protocol,codec,gateway}.rs`、slab-llama 的采样器与模型加载、`bin/slab-runtime` 的 contracts / dtos / cli / config、`domain/services/agent/{response/*,compact.rs,harness.rs,mod.rs}`。逐文件清单见第 6 节。结论同样都来自读代码，没有一条在运行时复现过。

<a id="run-17"></a>
#### RUN-17 · 云模型的流在终止事件之前断开时被当成正常完成: 截断的回答入库，进行到一半的工具调用整个消失

- **修复（2026-12-06，`36c852ff`，另有 `e9048dc2`）:** `cloud_chat_stream` 记录厂商的终止事件是否到过: 没到就结束的流以错误收尾。Responses 适配器上，不带 stop 原因的结束事件按这种情况处理（真正的结束事件一定写明结果）; Chat Completions 与 Anthropic 的结束事件照旧信任。错误的措辞避开 `classify_llm_error` 当作瞬时的那几个标记，所以截断的回答让这一轮失败，而不是被重试。流已经打开之后才到的错误（429、连接被重置）以前以普通的 `Llm` 错误进入回合循环、从不重试，现在与请求失败同样分类——本地流也在内。取舍 A。随后的 `e9048dc2` 修的是我自己引入的问题: genai 在流里报错之后还会继续读，原来的映射把后面的内容照常传下去（厂商报错之后再发 `[DONE]` 会得到一个"完成"的回答，不发则再多出一条误导性的"截断"错误）; 现在映射是一个小状态机，遇到第一个错误就停，厂商的响应体没有终止事件就结束时由它自己以那个错误关闭流。回归测试（`llm/cloud.rs` 的 `cut_off_streams`，对本地的假 OpenAI 兼容服务端跑; `infra/agent/adapter.rs` 的流内错误分类）: `a_stream_that_ends_before_done_is_an_error_not_a_finished_reply`、`a_responses_stream_that_never_completes_is_an_error`、`a_tool_call_cut_off_before_done_is_not_dropped_silently`、`a_cut_off_cloud_reply_ends_the_chat_stream_with_an_error`，修改前都失败（截断的流以 `Completed` 结束; 对话接口的流正常收尾）。为此给 `slab-app-core` 加了 `axum` 这个 dev-dependency（假服务端绑在 127.0.0.1 的系统分配端口上）。**没有对真实厂商验证**，只对本地的假服务端。字面实现带来的行为，留给用户确认: Gemini、Bedrock、Ollama 三个适配器由 genai 补发的结束事件不带 stop 原因时仍照常信任。

- **严重度:** Medium
- **置信度:** CONFIRMED（slab 与 genai 0.6.5 两侧的代码都读过）；对端提前结束响应体的频率没有实测
- **位置:**
  - 流的映射 [`crates/slab-app-core/src/domain/services/llm/cloud.rs:464-495`](../../../crates/slab-app-core/src/domain/services/llm/cloud.rs#L464-L495)（`Completed` 只在 `GenaiChatStreamEvent::End` 时产生; 484–486 行丢弃中间的工具调用分片，最终的调用只在 `End` 里给出; 流里没有任何"是否见过 `End`"的记录）
  - finish 分片的兜底 [`crates/slab-app-core/src/domain/services/chat/cloud.rs:123-147`](../../../crates/slab-app-core/src/domain/services/chat/cloud.rs#L123-L147)（没有 stop 原因时用 [`llm/mod.rs:63-73`](../../../crates/slab-app-core/src/domain/services/llm/mod.rs#L63-L73) 按 token 预算估算，没到上限就是 `stop`）
  - genai 0.6.5（本机 cargo registry 源码）: `src/webc/event_source_stream.rs:84`（底层响应体读完直接 `Ready(None)`）; `src/adapter/adapters/openai/streamer.rs:402-404` 与 `anthropic/streamer.rs:253`（没收到 `[DONE]` / `message_stop` 就结束时同样静默返回，不发 `End` 也不报错）; `openai_resp/streamer.rs:366-381`（补发一个 `End`，但不带 stop 原因）
  - Agent 一侧 [`crates/slab-app-core/src/infra/agent/adapter.rs:673-724`](../../../crates/slab-app-core/src/infra/agent/adapter.rs#L673-L724)（流一结束就无条件 `finish()`）、[`crates/slab-agent/src/llm_output.rs:134-136`](../../../crates/slab-agent/src/llm_output.rs#L134-L136)、[`crates/slab-agent/src/turn.rs:250-251`](../../../crates/slab-agent/src/turn.rs#L250-L251)（`Ok` 即接受）、[`turn.rs:426-449`](../../../crates/slab-agent/src/turn.rs#L426-L449)（没有工具调用就按最终回答落库，状态 `Completed`）
  - `/responses` 的流式路径 [`crates/slab-app-core/src/domain/services/agent/response/single_shot.rs:730-742`](../../../crates/slab-app-core/src/domain/services/agent/response/single_shot.rs#L730-L742)、[`single_shot.rs:820-841`](../../../crates/slab-app-core/src/domain/services/agent/response/single_shot.rs#L820-L841)（同样没有终止标记，流一结束就是 `Completed`）
- **现象:** 云模型的流有三种结束方式，slab 只区分了两种。收到 `Err` 会变成错误分片; 收到 `End` 会带上 stop 原因、用量和最终的工具调用。第三种是对端把响应体提前结束、没有发终止事件——genai 把它当成流正常读完。slab 这边流结束后照常拼 finish 分片: 没有 stop 原因就按 token 预算估算，得到 `stop`。于是:
  - 已经生成的那半截文字被当成完整回答，Agent 落库并标记回合完成，界面上没有任何错误提示。
  - 模型正在输出工具调用时断开: 原生的工具调用分片不往下游转发，只在 `End` 里一次性给出，所以这次调用整个消失。Agent 看到的是"没有工具调用的最终回答"，内容可能只有一句开场白，回合照样完成，计划中的操作不会执行。
  - 同一处还有一个缺口: 流开始之后才到的错误（HTTP 已经 200，错误以事件形式出现，或者连接被重置）被包成错误分片（[`chat/cloud.rs:111-114`](../../../crates/slab-app-core/src/domain/services/chat/cloud.rs#L111-L114)），Agent 解析后得到的是普通的 `Llm` 错误（[`llm_output.rs:206-208`](../../../crates/slab-agent/src/llm_output.rs#L206-L208)），不经过 `classify_llm_error`。于是即使是 429 或连接重置、即使一个字都还没推给界面，也不会重试（[`turn.rs:254-261`](../../../crates/slab-agent/src/turn.rs#L254-L261)）。
- **触发场景:** 中转 / 网关在上游出错时正常结束下游的响应体（one-api、new-api、LiteLLM 这一类常见做法），或者网络切换后连接被对端关闭。OpenAI 兼容端点与 Anthropic 原生适配器都是静默结束; Responses 适配器会补 `End`，但同样没有 stop 原因，结果一样。
- **为何无守卫:** `CloudTokenStream` 的消费方只认 `Err`。本地模型的流在引擎被替换时有同样的静默结束，那是 [RUN-05](#run-05) 描述的情况; 区别是这里只要对端提前结束就会发生，与模型加载无关。
- **修复方向:** `cloud_chat_stream` 记录是否收到过 `End`，没收到就在流末尾补一个 `Err`; 或者 finish 分片在 stop 原因为空时按未完成处理。流内错误在还没向界面推过内容时先按 `classify_llm_error` 分类，再决定是否重试。与 RUN-05 是同一类后果，适合一起改。

<a id="run-18"></a>
#### RUN-18 · 云模型调用没有任何超时; 压缩摘要这条路径还不在取消的保护之内，连接卡住后这一轮无法结束

- **修复（2026-12-06，`40cbe26a`）:** 每个云模型请求都有上限，写成常量: 建连 15 秒; 流式请求首个分片 300 秒、两个分片之间 120 秒，整条流不设总上限; 非流式请求整次 600 秒。建连与非流式的上限设在 genai 的 `WebConfig` 上; 流式的两个上限加在 genai 的事件上，因为 HTTP 客户端只有一个 `read_timeout`，它同时盖住等响应头的时间，分不出"首个分片"与"分片之间"。超时的流以带 "timeout" 的错误结束，`classify_llm_error` 把它当作瞬时错误; HTTP 客户端自己的超时也报成这样，不再是 "error sending request for url"。两处压缩摘要（回合开头的自动压缩、上下文溢出后的强制压缩）现在在 `select!` 里等取消信号: 按停止会丢掉摘要、这一轮以 interrupted 结束，客户端的"压缩中"标记随之清除。取舍 N、O。回归测试: `llm/cloud.rs` 的 `a_stream_that_goes_silent_fails_at_the_idle_timeout`、`a_request_that_is_never_answered_fails_at_the_first_chunk_timeout`、`a_non_streaming_request_that_is_never_answered_fails_at_the_request_timeout`（修改前都挂住，测试自己 5 秒的超时先到）; `slab-agent` 的 `interrupt_ends_an_auto_compaction_whose_summary_never_answers` 与 `interrupt_ends_a_forced_compaction_whose_summary_never_answers`（修改前线程 10 秒内到不了终态）。**没有对真实厂商验证。** 字面实现带来的行为，留给用户确认: 首个分片 300 秒、分片之间 120 秒会让长时间不吐字的推理模型失败; 首个分片的超时被归为瞬时错误，会按默认的重试次数（2 次）重试，最坏约 15 分钟才报错; `WebConfig` 上没有设 `read_timeout`，原因见上。

- **严重度:** Medium
- **置信度:** CONFIRMED（超时缺失与取消路径的代码）；对端"接下请求后不应答"的发生频率没有实测
- **位置:**
  - 每次请求新建 genai 客户端，不带任何网络配置 [`crates/slab-app-core/src/domain/services/llm/cloud.rs:500-517`](../../../crates/slab-app-core/src/domain/services/llm/cloud.rs#L500-L517); 调用处 [`cloud.rs:378-384`](../../../crates/slab-app-core/src/domain/services/llm/cloud.rs#L378-L384)、[`cloud.rs:453-461`](../../../crates/slab-app-core/src/domain/services/llm/cloud.rs#L453-L461)
  - genai 0.6.5: `src/client/builder.rs:129-134`（没有给 `WebConfig` 时用默认客户端）、`src/client/web_config.rs:24-34`（`timeout` / `connect_timeout` / `read_timeout` 默认全是 `None`）、`src/webc/web_client.rs:17-26`（reqwest 客户端只设了 HTTP/2 保活，没有 TCP 保活）
  - slab 一侧没有外包一层超时: `domain/services/{chat,llm,agent}` 里唯一的 `tokio::time::timeout` 是探测 `/responses` 用的 [`cloud.rs:163-172`](../../../crates/slab-app-core/src/domain/services/llm/cloud.rs#L163-L172)
  - 回合里的模型调用在取消的保护之内 [`crates/slab-agent/src/turn.rs:239-249`](../../../crates/slab-agent/src/turn.rs#L239-L249); 自动压缩 [`crates/slab-agent/src/thread.rs:1175`](../../../crates/slab-agent/src/thread.rs#L1175) 与强制压缩 [`turn.rs:296`](../../../crates/slab-agent/src/turn.rs#L296) 的摘要调用都是直接 `await`; 摘要走的是非流式云调用 [`crates/slab-app-core/src/domain/services/agent/compact.rs:376-437`](../../../crates/slab-app-core/src/domain/services/agent/compact.rs#L376-L437)
  - 重试分类把 `timeout` 当瞬时错误 [`crates/slab-agent/src/error.rs:147-165`](../../../crates/slab-agent/src/error.rs#L147-L165)
- **现象:** 云模型路径上，从建连到读响应体的任何一步都没有时限。genai 自带的 `WebConfig` 支持三种超时，slab 没有用; 仓库里也没有别处包一层。对端接下请求之后不应答（中转在等一个已经死掉的上游、防火墙丢掉了空闲连接的映射）时，这个 `await` 不会返回。分两种后果:
  - **普通的回合生成:** 界面一直停在生成中。用户按停止可以中断——回合里的模型调用在 `select!` 里，能看到取消信号。
  - **压缩摘要:** 自动压缩和上下文溢出后的强制压缩都是直接 `await`，取消信号要等这次调用返回才会被看到。摘要卡住时这一轮停在"压缩中"，按停止没有用，线程一直是运行中，再发消息得到的是"already running"，直到连接自己断掉或者重启服务进程。
  - 重试分类里的 `timeout` 对云模型永远不会命中——没有任何一层会产生超时。本地模型那条路反而有上限（RPC 30 分钟、unary 推理 300 秒，见 [RUN-04](#run-04)）。
- **触发场景:** 使用云模型，请求经过 HTTP/1.1 端点（多数中转）或者对端在 upstream 出错时挂住请求。HTTP/2 端点靠 genai 开的保活能在半分钟左右发现对端已经死了的连接，但发现不了"连着却不回应"的服务端。
- **为何无守卫:** 没有超时; 压缩路径没有像模型调用那样放进 `select!`。
- **修复方向:** 给 genai 客户端配上 `WebConfig`（连接、读、总超时），流式的读超时要按"两个分片之间的间隔"算而不是整个响应的时长; 或者在外层用 `tokio::time::timeout` 包住。压缩的两处调用也放进 `select!`。

<a id="run-19"></a>
#### RUN-19 · GBNF 语法有误时静默退回无约束采样: 请求要的是结构化输出，拿到的是自由文本和 200

- **严重度:** Low
- **置信度:** CONFIRMED（降级路径的代码）；llama.cpp 的解析器在哪些输入上返回空指针没有逐类实测
- **位置:**
  - 初始化失败只返回 `false` [`crates/slab-llama/src/llama_sampler.rs:194-214`](../../../crates/slab-llama/src/llama_sampler.rs#L194-L214); 调用方打一条 warn 后照常返回一条没有语法约束的链 [`llama_sampler.rs:389-400`](../../../crates/slab-llama/src/llama_sampler.rs#L389-L400); 入口 [`crates/slab-llama/src/llama_model.rs:558-561`](../../../crates/slab-llama/src/llama_model.rs#L558-L561)
  - 请求里的原始 `gbnf` 原样下发，没有任何语法校验 [`crates/slab-app-core/src/domain/services/chat/gbnf.rs:32-44`](../../../crates/slab-app-core/src/domain/services/chat/gbnf.rs#L32-L44)
  - 请求带了语法就关掉思考预算 [`bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs:182-191`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L182-L191)
- **现象:** 往采样链里加语法采样器失败时，错误不上报: `try_add_grammar` 返回 `false`，`build_with_grammar` 记一条 "falling back to unconstrained sampling" 后返回一条没有语法约束的链。对调用方来说这次请求成功了。两种来源的语法都会落到这里:
  - 客户端直接传的 `gbnf` 语法有错，或者起始规则不叫 `root`（这里固定用 `root` 作为起点）。
  - `response_format.json_schema` 编译出来的语法被 llama.cpp 拒绝。

  后果相同: 返回 200 和一段自由文本，客户端按 JSON 解析时才失败，错误里看不到原因。带思考的本地模型还多一层影响: 引擎看到请求带语法就关掉了思考预算（语法约束下没法注入 `</think>`），而语法实际没有生效——思考既没有被约束，也没有被预算截断，可能在预算耗尽前一直想下去。
- **触发场景:** 通过 `/v1/chat/completions` 或拿到 `chat:complete` 权限的插件传一段有语法错误的 `gbnf`。
- **为何无守卫:** 从 app-core 到 slab-llama 没有任何一层校验语法; 运行时也没有把"约束没有生效"回报给上层。
- **修复方向:** 初始化失败时让这次生成以错误结束，app-core 映射成 400。与 [RUN-11](#run-11) 同在 GBNF 这条路径上。

<a id="run-20"></a>
#### RUN-20 · `/responses` 能力探测的缓存只按厂商 id 记: 改了 `api_base` 之后一小时内沿用旧结论，且不自愈

- **修复（2026-12-06，`8fcdfdb4`）:** 探测结论的缓存键改成"厂商 id 加上得出结论时的地址"，改了 `api_base` 就重新探测。`/responses` 的请求被端点以 404 或 405 回答时，丢掉它所依据的那条缓存，下一个请求重新探测——覆盖非流式调用，以及首个字节之前就被拒绝的流。设置保存的路径不清缓存。取舍 P。回归测试（`llm/cloud.rs` 的 `fake_provider`，对本地的假服务端跑）: `a_changed_api_base_is_probed_again`、`a_responses_request_answered_404_drops_the_probe_result`，修改前都失败（换了地址仍按旧结论走 Responses; 404 之后缓存的结论没有变）。缓存从静态改成了可注入的，测试才能各自从空缓存开始。**没有对真实厂商验证。** 没有覆盖的: 已经开始输出之后才失败的 `/responses` 流不会让缓存失效。

- **严重度:** Low
- **置信度:** CONFIRMED
- **位置:**
  - 缓存的读写 [`crates/slab-app-core/src/domain/services/llm/cloud.rs:106-123`](../../../crates/slab-app-core/src/domain/services/llm/cloud.rs#L106-L123)（键只有 `provider.id`）、[`cloud.rs:146-186`](../../../crates/slab-app-core/src/domain/services/llm/cloud.rs#L146-L186)（成功缓存一小时，失败缓存 5 分钟）
  - 全仓库只有 [`cloud.rs:173`](../../../crates/slab-app-core/src/domain/services/llm/cloud.rs#L173) 一处写缓存; 请求失败不会让它失效
  - 只对 `openai_compatible` 且 `api_style` 为 `auto` 的厂商探测 [`crates/slab-cloud-provider/src/adapter_kind.rs:127-144`](../../../crates/slab-cloud-provider/src/adapter_kind.rs#L127-L144)
- **现象:** 自定义的 OpenAI 兼容厂商第一次发请求时，slab 会向 `{api_base}/responses` 发一个探测，按结果决定走 Responses 适配器还是 Chat Completions 适配器，并把结论按厂商 id 缓存。缓存的键里没有 `api_base`，设置变化时也没有任何地方清它。用户给同一个厂商换了地址，新地址不支持 `/responses` 时，这一小时内的每个请求都按旧结论发到 `/responses`，全部失败; 失败路径不触碰缓存，所以不会提前恢复。反过来（新地址支持、旧的不支持）只是继续走 Chat Completions，能用。
- **触发场景:** `openai_compatible` 厂商、`api_style` 为默认的 `auto`，之前探测成功过，随后在设置里把 `api_base` 改成一个没有 `/responses` 路由的端点（换中转地址）。
- **为何无守卫:** 缓存的失效只看时间。
- **修复方向:** 缓存键里带上 `api_base`（或厂商配置的指纹），设置更新时清缓存; 请求以 404 / 405 失败时让对应条目失效。

<a id="svc-03"></a>
#### SVC-03 · 汇总: `/v1/agents/responses` 的恢复把整条链的回复拼成一个响应，恢复事件恒为 `completed`，流式用量恒为零

- **严重度:** Low
- **置信度:** CONFIRMED
- **内容:**
  - **恢复时把整条链合并:** SSE 恢复（`GET /v1/agents/responses?transport=sse&thread_id=…`）用 [`single_shot.rs:957-1015`](../../../crates/slab-app-core/src/domain/services/agent/response/single_shot.rs#L957-L1015) 重建响应。它读出线程里的全部消息，把所有 assistant 消息的文字用换行拼起来、所有工具调用并在一起。这个接口里 `previous_response_id` 就是线程 id，链上的每一轮都写在同一个线程下，所以链到第二轮以后，恢复出来的"这一个响应"是之前所有轮次回复的拼接。只要之前任何一轮带过工具调用，[`projection.rs:512-527`](../../../crates/slab-app-core/src/domain/services/agent/response/projection.rs#L512-L527) 就把状态判成 `incomplete`（原因 `tool_calls`），即使那次工具调用早已应答、最终回答也已经给出。
  - **恢复事件恒为 `completed`:** 处理器把重建出的响应一律包进 `response.completed`（[`handler.rs:454-478`](../../../bin/slab-server/src/api/v1/agent/handler.rs#L454-L478)），不看它自己的状态——线程出错时重建出的是 `failed`，带工具调用时是 `incomplete`，客户端收到的外层事件却都是完成。
  - **流式用量恒为零:** 非流式路径会带上模型上报的用量（[`projection.rs:528-530`](../../../crates/slab-app-core/src/domain/services/agent/response/projection.rs#L528-L530)）。流式路径里，云模型不请求用量（[`single_shot.rs:651-667`](../../../crates/slab-app-core/src/domain/services/agent/response/single_shot.rs#L651-L667) 的 `include_usage: false`），终止事件里的用量也被丢掉（[`single_shot.rs:730-742`](../../../crates/slab-app-core/src/domain/services/agent/response/single_shot.rs#L730-L742)）; 带工具调用的响应走 `response.incomplete`，这一支把已经记下的用量换成 `None`（[`stream.rs:244-253`](../../../crates/slab-app-core/src/domain/services/agent/response/stream.rs#L244-L253)），于是本地模型也一样归零（[`stream.rs:203-218`](../../../crates/slab-app-core/src/domain/services/agent/response/stream.rs#L203-L218) 的 `unwrap_or_default`）。
- **触发场景:** 外部客户端按 OpenAI Responses 的习惯使用这个路由——多轮用 `previous_response_id` 串起来、中途断线后用 GET 恢复、按 `response.usage` 计费或统计。
- **修复方向:** 每一轮单独记一个响应 id（或恢复时只取最后一轮的消息）; 恢复事件按重建出的状态选 `completed` / `incomplete` / `failed`; 流式路径打开用量，并在 `incomplete` 分支里沿用已经记下的用量。

<a id="sec-07"></a>
#### SEC-07 · 管理令牌对官方客户端不可用: REST 不带令牌、WebSocket 带不了; 真机上的移动助手在两种配置下都连不上

- **修复（2026-12-05，`0264517a`）:** 令牌改走标准信道，不进 URL。REST: `@slab/api` 把客户端的令牌存在本地，两个共享客户端与 multipart 上传都带 `Authorization: Bearer`; WebSocket: 六个入口都选 `slab` 子协议，令牌以 `slab.auth.<base64url>` 并列提供，鉴权中间件与 Bearer 头在同一处读取; 工作区监听流原来用 `EventSource`（发不了请求头），改为手工读取、断了自动重拨。设置页新增输入令牌的卡片，设置文档本身够不着时也能填; 保存 `server.admin.token` 时把同一个值记到本地。桌面宿主从启动服务时用的设置文件里读令牌; Flutter 把已保存的令牌提供给 harness 套接字。没配令牌时一切照旧。`server.address` 绑到回环之外又没配令牌时在启动期就拒绝，原因写进日志; 移动端 README 与开发服务器文件头不再推荐服务端不认的 `--gateway-bind`。WebSocket 子协议的测试在修改前失败，Flutter 的测试在修改前止于编译错误。**没有验证到的:** 真机上的移动助手、打包版桌面应用。连带发现的缺口: `<img>` 与 `<video>` 的地址带不了令牌（第 5 节第 23 项）、插件 WebView 直连 API 的调用（第 5 节第 24 项）。

- **严重度:** High
- **置信度:** CONFIRMED（鉴权规则与三个客户端的代码）；没有在真机上验证
- **位置:**
  - 鉴权中间件只认 `Authorization: Bearer` 头，没有查询参数或子协议的替代通道 [`bin/slab-server/src/api/middleware/auth.rs:16-29`](../../../bin/slab-server/src/api/middleware/auth.rs#L16-L29); 没配令牌时的放行条件看的是**绑定地址**而不是请求来自哪里 [`auth.rs:32-47`](../../../bin/slab-server/src/api/middleware/auth.rs#L32-L47)、[`auth.rs:62-74`](../../../bin/slab-server/src/api/middleware/auth.rs#L62-L74)
  - 挂了这层鉴权的四个路由组，harness WebSocket 在其中 [`bin/slab-server/src/api/v1/agent/handler.rs:56-67`](../../../bin/slab-server/src/api/v1/agent/handler.rs#L56-L67)
  - 桌面 / 网页端: REST 客户端的令牌中间件只在传入 `getAdminToken` 时启用 [`packages/api/src/index.ts:31-54`](../../../packages/api/src/index.ts#L31-L54)，而 `apiClient` 是不带参数构造的 [`packages/api/src/index.ts:66`](../../../packages/api/src/index.ts#L66)，全仓库没有任何调用方传入这个选项; harness 与终端的 WebSocket 直接 `new WebSocket(url)`（[`packages/slab-core/src/harness/harness-client.ts:170`](../../../packages/slab-core/src/harness/harness-client.ts#L170)、[`packages/slab-ui/src/pages/workspace/lib/workspace-terminal-service.ts:46`](../../../packages/slab-ui/src/pages/workspace/lib/workspace-terminal-service.ts#L46)）
  - 移动端: REST 带令牌 [`flutter/slab-mobile/lib/core/network/auth_interceptor.dart:16-24`](../../../flutter/slab-mobile/lib/core/network/auth_interceptor.dart#L16-L24); harness WebSocket 的 URL 里只有 `session`（[`flutter/slab-mobile/lib/data/harness/harness_client.dart:72-77`](../../../flutter/slab-mobile/lib/data/harness/harness_client.dart#L72-L77)），连接时不带任何头（[`harness_client.dart:52-56`](../../../flutter/slab-mobile/lib/data/harness/harness_client.dart#L52-L56)）
  - 移动端 README 让真机用户把服务绑定到 `0.0.0.0`（[`flutter/slab-mobile/README.md:89-91`](../../../flutter/slab-mobile/README.md#L89-L91)），它写的 `--gateway-bind` 已被服务端拒绝（[`bin/slab-server/src/main.rs:163-168`](../../../bin/slab-server/src/main.rs#L163-L168)）
  - 设置页对 401 的处理只有一条提示 [`packages/slab-ui/src/pages/settings/index.tsx:216-223`](../../../packages/slab-ui/src/pages/settings/index.tsx#L216-L223)，没有输入令牌的地方
- **现象:** 三种配置，后果各不相同:
  1. **配置了令牌**（地址不变）: 桌面 / 网页端的每个 REST 请求都不带 `Authorization`，设置、工作区、后端状态这几组路由全部 401; harness WebSocket 的升级请求被拒，助手连不上。用户在设置页把 `server.admin.token` 填上并保存，这一次保存本身成功，之后的请求全部被拒，应用内没有恢复的办法。移动端的 REST 正常，harness WebSocket 401，助手同样连不上。
  2. **没配令牌、绑定到 `0.0.0.0` 或局域网地址**（移动端真机接入的前提）: 四个鉴权组对所有客户端 401，包括本机回环上的桌面端。其余 13 组照常不鉴权（[SEC-01](#sec-01)）。

  没配令牌、绑定回环时四组放行——开发与 e2e 用的是这一种，Android 模拟器经 `10.0.2.2` 访问的也是它。所以真机上的移动助手在前两种配置下都连不上 harness。
- **触发场景:** 在设置页填写管理令牌并等待自动保存; 或者按移动端 README 在真机上使用。
- **为何无守卫:** 鉴权中间件与各个客户端各自成立，中间没有约定一个浏览器和 WebSocket 用得了的令牌通道。
- **修复方向:** 与 SEC-01、SEC-02 一起设计。服务端给 WebSocket 一个能带的通道（一次性票据换连接，或 `Sec-WebSocket-Protocol`）; 桌面 / 网页端的 REST 接上 `getAdminToken`，设置页提供令牌的输入与清除; 没配令牌时的放行条件改成看请求来自哪里，或者把"绑定到非回环地址必须配令牌"做成启动期校验，而不是运行中返回 401。

<a id="ui-03"></a>
#### UI-03 · 助手输入框接受任意类型的附件，但只有图片会发给模型; 附件没有体积上限

- **严重度:** Low
- **置信度:** CONFIRMED（附件处理与输入构造的代码）; 大图触发帧上限的一环依赖浏览器与 tungstenite 的行为，未实测
- **位置:**
  - 附件入口不限制类型 [`packages/slab-ui/src/pages/assistant/components/sender.tsx:322-334`](../../../packages/slab-ui/src/pages/assistant/components/sender.tsx#L322-L334)（`addFiles`），隐藏的文件输入没有 `accept` [`sender.tsx:495-504`](../../../packages/slab-ui/src/pages/assistant/components/sender.tsx#L495-L504)，拖放 [`sender.tsx:491`](../../../packages/slab-ui/src/pages/assistant/components/sender.tsx#L491)、粘贴 [`sender.tsx:627-630`](../../../packages/slab-ui/src/pages/assistant/components/sender.tsx#L627-L630) 都走它; 只有桌面端的系统对话框限定图片 [`sender.tsx:651-660`](../../../packages/slab-ui/src/pages/assistant/components/sender.tsx#L651-L660)
  - 提交时整个文件被读成 data URL 放进用户消息 [`sender.tsx:399-418`](../../../packages/slab-ui/src/pages/assistant/components/sender.tsx#L399-L418)
  - 构造 `turn/start` 的输入时跳过非图片 [`packages/slab-core/src/harness/turn-input.ts:32-44`](../../../packages/slab-core/src/harness/turn-input.ts#L32-L44)
  - 服务端的 WebSocket 入口没有配置帧与消息上限（tungstenite 0.28.0 / 0.29.0 的默认值是单帧 16MiB、单消息 64MiB，`src/protocol/mod.rs:95-106`; `bin/slab-server` 里 `max_frame_size` / `max_message_size` 没有出现）
- **现象:**
  - 网页端，以及桌面端的拖放与粘贴，可以把任意类型的文件加进输入框。提交时它被读成 data URL 放进用户消息，气泡里看得到; 但 `buildTurnInput` 只把 `mediaType` 以 `image` 开头的部分映射成 `UserInput`，其余直接跳过（注释写的是 "no harness upload path yet"）。模型收到的只有文字。只发了附件没写文字时，`turn/start` 的 `input` 是空数组。
  - 附件没有体积上限。网页端 / 拖放 / 粘贴的图片以 base64 data URL 整个放进 `turn/start` 这一条 WebSocket 消息，浏览器把它作为一帧发出，超过服务端默认的 16MiB 帧上限时连接被关闭。原图约 12MB 以上就会碰到，界面提示的是断线而不是"图片太大"。桌面端用系统对话框选的图片走本地路径，不受影响。
- **触发场景:** 拖一个 PDF 或压缩包进输入框并发送; 粘贴一张高分辨率截图。
- **为何无守卫:** 入口不筛类型与大小; 输入构造对不支持的类型静默跳过。
- **修复方向:** 入口只接受图片并限制体积（超限时提示或自动压缩）; 不支持的类型要么不让加，要么发送前明确提示这个文件不会发给模型。

<a id="ui-04"></a>
#### UI-04 · 汇总: hub 页的下载跟踪 30 分钟就判超时、一次轮询失败就判失败; 新建对话时工作区打开失败会清掉消息

- **严重度:** Low
- **置信度:** CONFIRMED
- **内容:**
  - **hub 页的下载跟踪:** `waitForTaskToFinish` 以 30 分钟为上限轮询（[`packages/slab-ui/src/pages/hub/hooks/use-hub-model-catalog.ts:236-266`](../../../packages/slab-ui/src/pages/hub/hooks/use-hub-model-catalog.ts#L236-L266)、[`packages/slab-ui/src/pages/task/utils.ts:71-72`](../../../packages/slab-ui/src/pages/task/utils.ts#L71-L72)），超时或任何一次 `GET /v1/tasks/{id}` 失败都抛错，外层随即提示下载失败并清掉跟踪状态（[`use-hub-model-catalog.ts:285-305`](../../../packages/slab-ui/src/pages/hub/hooks/use-hub-model-catalog.ts#L285-L305)）。服务端的下载照常进行，界面不再刷新进度，模型列表要等下一次重新获取才显示已下载。几十 GB 的模型在常见带宽下经常超过 30 分钟。任务页用的是另一套按状态轮询的 hook，两个页面会给出相反的结论。
  - **新建对话时工作区打开失败会清掉消息:** 首页发送时先建会话并跳到详情页，再打开所选工作区（[`packages/slab-ui/src/pages/assistant/hooks/use-assistant-new-chat.tsx:96-135`](../../../packages/slab-ui/src/pages/assistant/hooks/use-assistant-new-chat.tsx#L96-L135)）。打开失败时 `submit` 捕获异常后正常返回（注释写的是 "the draft was never staged, nothing is stranded"），但 `Sender` 在 `onSubmit` 返回后无条件清空输入与附件（[`packages/slab-ui/src/pages/assistant/components/sender.tsx:420-445`](../../../packages/slab-ui/src/pages/assistant/components/sender.tsx#L420-L445)）。用户落在已经跳转过去的空会话里，刚才输入的文字和附件都没有了，只剩一条打开失败的提示。
- **修复方向:** 下载跟踪与 [RUN-04](#run-04)、[FE-01](#fe-01) 同类——把客户端的时限放宽到与下载相称，轮询失败时按瞬时错误重试，失败判定以任务状态为准; `submit` 把失败抛给 `Sender`，或者在失败时把文字与附件重新写回输入框。

---

### 数据层、媒体任务与宿主小尾巴（第五阶段）

本小节来自第五阶段对数据层没读过的部分的审查: `repository/media_task.rs`、`audio.rs`、`video.rs`、`subtitle.rs`、`ffmpeg/runtime.rs`、`setup.rs` 的安装流程、`cloud_activation.rs`、`model/catalog.rs` 的前半、`workspace/lsp.rs`、`infra/endpoint.rs`，以及网关的 `video` / `subtitles` / `backend` 处理器与 `error.rs`、桌面宿主的 `diagnostics.rs` / `audio_temp.rs` / `paths.rs`。逐文件清单见第 6 节。

<a id="sec-08"></a>
#### SEC-08 · 工作区打开文件时，原生语言服务器优先从被打开仓库的 `node_modules/.bin` 解析并直接执行

- **修复（2026-12-05，`703663f4`）:** 内置的语言服务器不再从被打开的仓库解析（[`lsp.rs`](../../../crates/slab-app-core/src/domain/services/workspace/lsp.rs) 的 `language_server_search_dirs`）: 只有插件自己的服务器还搜工作区及其祖先的 `node_modules/.bin`，内置的原生服务器与内置网页服务器的宿主 `slab-js-runtime` 只从程序目录和 `PATH` 解析，当前目录祖先的 `node_modules/.bin` 对它们同样不再搜（仓库里没有"用户显式配置的目录"这种设置，依赖项目本地安装的语言服务器的人会改用 `PATH` 上的那一个）。没有加工作区信任提示，环境变量的继承没有动。回归测试在修改前失败（仓库自带的 `node_modules/.bin/rust-analyzer` 被选中），修改后 `slab-app-core` 的 678 个测试全过。**仍然留着的:** 插件贡献的服务器仍先搜被打开仓库的 `node_modules/.bin`（第 5 节第 26 项）; 没有安装目录的插件现在按内置服务器的方式解析。

- **严重度:** High
- **置信度:** CONFIRMED（解析顺序与启动参数的代码）；没有用带恶意文件的仓库实测
- **位置:**
  - 内置的原生语言服务器都是裸命令名 [`crates/slab-app-core/src/domain/services/workspace/lsp.rs:27-32`](../../../crates/slab-app-core/src/domain/services/workspace/lsp.rs#L27-L32)
  - 搜索目录: 先是工作区根及其每一级祖先目录的 `node_modules/.bin`（工作区自己的排在最前），然后才是插件目录、当前目录的祖先、程序目录 [`lsp.rs:435-468`](../../../crates/slab-app-core/src/domain/services/workspace/lsp.rs#L435-L468)
  - 候选按这个顺序取第一个存在的文件 [`lsp.rs:331-355`](../../../crates/slab-app-core/src/domain/services/workspace/lsp.rs#L331-L355)、[`lsp.rs:367-414`](../../../crates/slab-app-core/src/domain/services/workspace/lsp.rs#L367-L414)（Windows 上还会依次尝试 `.exe` `.cmd` `.bat` `.ps1` `.bunx`）
  - 启动: 工作目录是工作区根，继承服务进程的全部环境变量，`PATH` 前面再拼上这些搜索目录 [`lsp.rs:132-144`](../../../crates/slab-app-core/src/domain/services/workspace/lsp.rs#L132-L144)
  - 插件贡献的语言服务器优先于内置的 [`lsp.rs:59-91`](../../../crates/slab-app-core/src/domain/services/workspace/lsp.rs#L59-L91); 触发点是工作区页面的 LSP WebSocket 路由，它属于 [SEC-01](#sec-01) 表里不鉴权的一组
- **现象:** 打开工作区后在编辑器里打开一个 `.py` / `.c` / `.cpp` / `.go` / `.rs` 文件，页面会连 `/v1/workspace/lsp/{language}`，服务端据此解析并启动语言服务器。内置的原生服务器（`pyright-langserver`、`clangd`、`gopls`、`rust-analyzer`）是按名字解析的，而搜索目录把**被打开仓库自己的 `node_modules/.bin` 排在第一位**。仓库里只要有这么一个同名的可执行文件，被启动的就是它，而不是用户系统里装的那个。这个过程没有信任提示，不经 Agent 的沙盒与审批，以服务进程的完整权限运行，环境变量原样继承。
- **触发场景:** 克隆一个别人的仓库，在 slab 的工作区页里打开它，再打开一个 Rust / Go / C / Python 文件。仓库不需要带安装脚本，提交一个 `node_modules/.bin/rust-analyzer` 就够了。另一个入口是网页: [SEC-02](#sec-02) 里的任意网页可以先调不鉴权的 workspace 打开接口指向一个它准备好的目录，再连 LSP 的 WebSocket。
- **为何无守卫:** 仓库里没有任何"工作区信任"的概念; 沙盒与审批只覆盖 Agent 的工具调用，编辑器自己拉起的进程不在里面。
- **修复方向:** 给工作区加信任状态，未受信任的工作区不启动从仓库里解析出来的可执行文件，或者先提示; 原生服务器只从程序目录、用户显式配置的目录和 `PATH` 解析，仓库的 `node_modules/.bin` 要么不搜，要么排在最后并要求它确实是本机 `npm install` 留下的; 启动时不继承服务进程的环境变量。与 SBX 系列同属"沙盒只盖住一部分执行路径"。

<a id="svc-04"></a>
#### SVC-04 · setup 的 provision 没有单飞保护; 缓存的 CAB 只看文件在不在，损坏后不会重新下载

- **严重度:** Medium
- **置信度:** CONFIRMED（并发写入与缓存判定的代码）；没有实际触发过并发
- **位置:**
  - 每次 `provision()` 都直接提交一个新任务 [`crates/slab-app-core/src/domain/services/setup.rs:139-152`](../../../crates/slab-app-core/src/domain/services/setup.rs#L139-L152)，处理器不做任何检查 [`bin/slab-server/src/api/v1/setup/handler.rs:60-63`](../../../bin/slab-server/src/api/v1/setup/handler.rs#L60-L63)
  - 缓存目录与临时文件名都是固定的 [`setup.rs:242-246`](../../../crates/slab-app-core/src/domain/services/setup.rs#L242-L246)、[`setup.rs:390-420`](../../../crates/slab-app-core/src/domain/services/setup.rs#L390-L420)、[`setup.rs:806-817`](../../../crates/slab-app-core/src/domain/services/setup.rs#L806-L817)
  - 缓存命中只看 `is_file()` [`setup.rs:394`](../../../crates/slab-app-core/src/domain/services/setup.rs#L394); 安装时逐文件比对内嵌清单里的 SHA-256 [`crates/slab-utils/src/cab/fsops.rs:143-166`](../../../crates/slab-utils/src/cab/fsops.rs#L143-L166)
- **现象:** 安装向导的 provision 是一个任务，但没有"同一时间只允许一个"的保护。两个 provision 并发时:
  - 下载阶段写到同一个缓存文件（同一个 `.part`，后打开的那次把前面的内容截断），两个下载流交错写入同一个文件; 先结束的那个把它改名成正式的 CAB，另一个的改名随即失败。
  - 先结束的那个继续解压这份正在被另一个任务写入的文件: 要么解压失败，要么在安装阶段被逐文件的 SHA-256 检查拦下。
  - 两个任务都失败之后，缓存目录里留下一个损坏的 CAB。下一次 provision 看到 `cab_path.is_file()` 就直接"使用缓存"，解压再次失败——**之后每次重试都是同样的结果**，要手动删掉 `payload-cache/<版本>/` 才能恢复。
- **触发场景:** 运行时负载的下载以分钟计，期间刷新一次安装向导的页面再点"开始"，就会有两个 provision 同时跑。
- **为何无守卫:** 提交任务前不看有没有同类任务在跑; 缓存的有效性只看文件存在，不看内容。
- **修复方向:** 提交前查有没有 `setup_provision` 在运行，或者加进程内的互斥; 下载用带随机后缀的临时文件; 解压或哈希校验失败时删掉对应的缓存文件，让下一次重试重新下载。

<a id="svc-05"></a>
#### SVC-05 · 自动激活的云模型行: 用户改过的显示名、上下文窗口会被下一次读取回滚，采样预设一并清空

- **严重度:** Low
- **置信度:** CONFIRMED
- **位置:**
  - 读路径每次都做一遍对账 [`crates/slab-app-core/src/domain/services/model/catalog.rs:233-246`](../../../crates/slab-app-core/src/domain/services/model/catalog.rs#L233-L246) → [`cloud_activation.rs:183-191`](../../../crates/slab-app-core/src/domain/services/cloud_activation.rs#L183-L191)、[`cloud_activation.rs:259-359`](../../../crates/slab-app-core/src/domain/services/cloud_activation.rs#L259-L359)（策展条目）; 实时发现的条目每 5 分钟一次 [`cloud_activation.rs:363-423`](../../../crates/slab-app-core/src/domain/services/cloud_activation.rs#L363-L423)
  - "漂移"的判据 [`cloud_activation.rs:299-305`](../../../crates/slab-app-core/src/domain/services/cloud_activation.rs#L299-L305)、[`cloud_activation.rs:392-394`](../../../crates/slab-app-core/src/domain/services/cloud_activation.rs#L392-L394)
  - 回写用的是一份全新的定义 [`cloud_activation.rs:43-68`](../../../crates/slab-app-core/src/domain/services/cloud_activation.rs#L43-L68) → [`catalog.rs:363-403`](../../../crates/slab-app-core/src/domain/services/model/catalog.rs#L363-L403)（`runtime_presets` 为空，`capabilities` 重新推导）
- **现象:** 自动激活的云模型（id 形如 `cloud:<厂商>:<远端模型>`）由"漂移自愈"维护: 每次读取模型列表，都会拿目录里的期望值和库里的行比对，显示名、上下文窗口、厂商或远端模型 id 有任何一个不同，就用期望值**整行重写**。于是:
  - 经 `PUT /v1/models/{id}` 改的显示名、上下文窗口，在下一次读模型列表时被悄悄改回去（助手页的模型选择器、hub 页都会触发），没有任何提示。
  - 整行重写用的是一份只含厂商、远端 id、上下文窗口的新定义，这一行上原有的采样预设（`runtime_presets`）和能力声明也一起被清掉。
  - 官方界面上目前没有编辑这类行的入口，所以实际能走到的形态是经 API 修改，或者应用升级后策展目录自己变了——那时所有自动激活行上积累的采样预设都会被清空。
- **为何无守卫:** 对账把"用户改过"和"目录更新了"当成同一种漂移; 注释写明这是有意让目录值赢过手工修改。
- **修复方向:** 对账只补缺失的行、只更新目录自己拥有的字段，其余字段保留; 或者把可编辑的内容放进覆盖层（模型包那边已经是这么做的），不要和目录字段放在同一行。

<a id="db-03"></a>
#### DB-03 · 汇总: 媒体任务的取消只是标记; 视频的宽高不校验偶数; 结果字段有两份

- **严重度:** Low
- **置信度:** CONFIRMED
- **内容:**
  - **取消只是标记:** 取消接口立即把任务写成 `cancelled`（见 [DB-02](#db-02)），正在运行的那次 RPC 却不受影响——语音转写、图片与视频生成都要等 `transcribe` / `generate_video` 返回之后才看一眼取消标志（[`crates/slab-app-core/src/domain/services/audio.rs:140-143`](../../../crates/slab-app-core/src/domain/services/audio.rs#L140-L143)、[`video.rs:180-184`](../../../crates/slab-app-core/src/domain/services/video.rs#L180-L184)）。期间后端照常被占着，取消之后紧接着发起的下一次生成排在它后面，看起来像卡住; 几分钟的视频生成最明显。
  - **宽高不校验偶数:** 请求只要求 1–2048（[`crates/slab-app-core/src/schemas/video.rs:51-57`](../../../crates/slab-app-core/src/schemas/video.rs#L51-L57)），而最后一步用 `libx264` + `yuv420p` 编码（[`video.rs:264-277`](../../../crates/slab-app-core/src/domain/services/video.rs#L264-L277)），两者都要求宽和高是偶数。奇数尺寸的请求要等整段扩散跑完才在编码这一步失败，错误信息是 ffmpeg 的原始 stderr。
  - **结果字段有两份:** 图片的产物路径在 `tasks.result_data` 和 `image_generation_tasks.artifact_paths` 里各有一份，读的时候以后者为准（[`crates/slab-app-core/src/infra/db/repository/media_task.rs:378-381`](../../../crates/slab-app-core/src/infra/db/repository/media_task.rs#L378-L381)），按 DB-02 被取消的已完成任务因此会显示成"已取消，但带着产物"。语音的结果优先取 `tasks.result_data`，被清空后退回到只有文本没有分段的 `transcript_text`（[`media_task.rs:445-561`](../../../crates/slab-app-core/src/infra/db/repository/media_task.rs#L445-L561)）。
- **修复方向:** 取消时向运行时发中止信号，或者至少让排队中的新请求知道前面那个已经作废; 请求校验里加上偶数与最小尺寸; 结果只留一份来源。

---

## 4. 已检查且未发现问题的区域

- **令牌比较:** 常量时间比较；令牌为空或全空白时拒绝一切请求，而不是退化为放行（[`auth.rs:37-46`](../../../bin/slab-server/src/api/middleware/auth.rs#L37-L46)）。
- **CORS 配置:** 默认只允许桌面开发源；显式配置解析为空时拒绝跨域，而不是回落到任意源。
- **rollout 端点的路径处理:** `/v1/agents/rollouts/{thread_id}/*` 的 `thread_id` 经 `sanitize_thread_id`（[`crates/slab-agent-rollout/src/store.rs:395-400`](../../../crates/slab-agent-rollout/src/store.rs#L395-L400)）归一为单段安全字符后才拼接路径，三个端点都过鉴权与 `agent.debug` 门禁。
- **工作区文件 / 搜索 / git / 终端 / 控制台路由:** 整组挂了鉴权层（[`workspace/handler.rs:153`](../../../bin/slab-server/src/api/v1/workspace/handler.rs#L153)），`relativePath` 统一经 `WorkspaceService` 做相对路径归一与越界检查。
- **审批投递:** `approve_call` / `resolve_questionnaire` 先校验归属线程再移除条目，一次性 oneshot 消费，死等待者有明确分支（[`event_hub.rs:383-434`](../../../crates/slab-app-core/src/infra/agent/event_hub.rs#L383-L434)）。
- **回合循环主体:** LLM 调用的重试上限、部分流式不重试、上下文溢出只恢复一次、预算路径补齐未应答的工具调用，均有处理（[`crates/slab-agent/src/turn.rs:236-358`](../../../crates/slab-agent/src/turn.rs#L236-L358)）。
- **`resume_thread` 的预留:** 在无 await 的写锁临界区内完成忙检查与占位，关闭了 TOCTOU（[`control.rs:733-760`](../../../crates/slab-agent/src/control.rs#L733-L760)）。
- **Agent 文件工具的路径约束:** 绝对路径一律拒绝（额外根目录除外），相对路径经归一后与规范化根做分量级比较（[`crates/slab-file/src/system.rs:150-179`](../../../crates/slab-file/src/system.rs#L150-L179)）。
- **`in_workspace` 的词法归一:** `..` 越过根时被保留，不会误匹配工作区前缀（[`engine.rs:338-357`](../../../crates/slab-exec-policy/src/engine.rs#L338-L357)）。
- **插件资源自定义协议:** 资源必须在 `filesSha256` 清单内，且有 `is_path_within_root` 兜底（[`plugins/protocol.rs:56-97`](../../../bin/slab-app/src-tauri/src/plugins/protocol.rs#L56-L97)）；服务端扫描会拒绝不带完整性清单的安装包（[`plugin/tests.rs:171`](../../../crates/slab-app-core/src/domain/services/plugin/tests.rs#L171)）。
- **插件调用身份:** `plugin_call` 的调用方 id 取自 WebView 标签并要求与目标插件一致，非插件 WebView 被拒（[`plugins/mod.rs:194-212`](../../../bin/slab-app/src-tauri/src/plugins/mod.rs#L194-L212)）。
- **设置密钥的读侧脱敏:** 按 schema 的 `writeOnly` 标记把密钥替换为占位符后才返回。
- **模型包持久化状态的完整性:** 内部状态带 manifest SHA-256，不匹配时忽略（[`infra/model_packs/mod.rs:281-320`](../../../crates/slab-app-core/src/infra/model_packs/mod.rs#L281-L320)）。
- **推理准入控制:** 推理 / 管理租约是 RAII，提前返回即释放（[`crates/slab-runtime-core/src/internal/scheduler/backend/admission.rs:190-211`](../../../crates/slab-runtime-core/src/internal/scheduler/backend/admission.rs#L190-L211)）。
- **`auto` 上下文的显存计算:** 全程 `checked` / `saturating` 运算，退化维度回退（[`crates/slab-gpu-memory-scheduler/src/sizing.rs:47-70`](../../../crates/slab-gpu-memory-scheduler/src/sizing.rs#L47-L70)）。
- **hub 供应商回退:** 只对网络类错误回退，其余错误立即返回（[`crates/slab-hub/src/client.rs:159-210`](../../../crates/slab-hub/src/client.rs#L159-L210)）。
- **插件 SDK:** 没有 `window` `message` 事件监听，不存在缺 origin 校验的问题。
- **前端轮询:** 任务与健康检查轮询走 React Query 的 `refetchInterval`，随组件卸载停止。

**第二阶段新增:**

- **沙盒守护进程的管道鉴权:** Provision / Spawn / Kill 三种帧都校验 HMAC-SHA256 标签（[`daemon.rs:265-279`](../../../crates/slab-windows-sandbox/src/daemon.rs#L265-L279)、[`daemon.rs:347-349`](../../../crates/slab-windows-sandbox/src/daemon.rs#L347-L349)、[`daemon.rs:373-375`](../../../crates/slab-windows-sandbox/src/daemon.rs#L373-L375)）；管道名由密钥指纹派生，`first_pipe_instance(true)` 防抢占（[`daemon.rs:137-140`](../../../crates/slab-windows-sandbox/src/daemon.rs#L137-L140)）。
- **提权子进程的启动顺序:** `CREATE_SUSPENDED` → 入 Job → `ResumeThread`，入 Job 失败即终止（[`daemon.rs:689-712`](../../../crates/slab-windows-sandbox/src/daemon.rs#L689-L712)）；句柄继承走白名单（[`daemon.rs:589`](../../../crates/slab-windows-sandbox/src/daemon.rs#L589)）。
- **守护进程生命周期:** owner-PID 看门狗按进程句柄等待，不受 PID 复用影响（[`owner.rs:63-128`](../../../crates/slab-windows-sandbox/src/owner.rs#L63-L128)）。
- **DPAPI 密钥:** 文件存在但解不开时失败关闭，不重新生成（[`creds.rs:28-47`](../../../crates/slab-windows-sandbox/src/creds.rs#L28-L47)）。
- **macOS seatbelt profile:** 受保护目录用 literal + subpath 双重 deny，能挡住"删除后重建"（[`macos.rs:204-216`](../../../crates/slab-sandboxing/src/platform/macos.rs#L204-L216)）；`sandbox-exec` 用固定绝对路径（[`macos.rs:82`](../../../crates/slab-sandboxing/src/platform/macos.rs#L82)）。
- **Linux bwrap 的挂载顺序与模块约束:** 只读根绑定排在 `--proc` / `--dev` 之前（[`bwrap.rs:49-61`](../../../crates/slab-linux-sandbox/src/bwrap.rs#L49-L61)）；Landlock 访问掩码按内核 ABI 计算（[`landlock.rs:61-65`](../../../crates/slab-linux-sandbox/src/landlock.rs#L61-L65)）。
- **子进程等待:** `wait_for_child` 超时先封流再杀树，`TreeKillGuard` 保证取消时也杀树（[`driver.rs:407-436`](../../../crates/slab-sandboxing/src/driver.rs#L407-L436)、[`driver.rs:487-534`](../../../crates/slab-sandboxing/src/driver.rs#L487-L534)）。
- **JS 插件沙盒本身:** 每次调用新建一个只挂 `slab_extension` 的 `JsRuntime`；模块加载器只放行插件根内的 `file://`，经 canonicalize 解析（[`mod.rs:660-677`](../../../bin/slab-js-runtime/src/infra/deno/mod.rs#L660-L677)）；文件读写要求 grant 与清单标签同时匹配（[`mod.rs:931-961`](../../../bin/slab-js-runtime/src/infra/deno/mod.rs#L931-L961)）。
- **插件包解包与 id:** 用 `enclosed_name()` 防 zip-slip（[`package.rs:95-97`](../../../crates/slab-app-core/src/domain/services/plugin/package.rs#L95-L97)）；插件 id 有字符集与保留命名空间校验（[`validation.rs:21-27`](../../../crates/slab-app-core/src/domain/services/plugin/validation.rs#L21-L27)）。
- **运行时回调鉴权:** `callId` 必须在挂起表里且 `pluginId` 一致，`slab.api.request` 按 `permissions.slabApi` 逐项授权（[`sidecar.rs:487-503`](../../../crates/slab-app-core/src/infra/plugin_runtime/sidecar.rs#L487-L503)）；`callId` 是 UUID v4，不下发给插件代码。
- **运行时进程监管:** 重启退避、失败计数、就绪等待与启动失败后的清理（[`supervisor.rs:726-934`](../../../crates/slab-app-core/src/infra/runtime/supervisor.rs#L726-L934)、[`process.rs:118-231`](../../../crates/slab-app-core/src/infra/runtime/process.rs#L118-L231)）。
- **模型下载的去重与重启:** 同一下载源只允许一个活动下载，并发插入冲突时复用已有任务，重启会拒绝活动中与已完成的任务（[`download.rs:171-195`](../../../crates/slab-app-core/src/domain/services/model/download.rs#L171-L195)、[`download.rs:329-347`](../../../crates/slab-app-core/src/domain/services/model/download.rs#L329-L347)）。
- **媒体任务轮询的退避与去重:** 逻辑自洽（[`use-media-task-polling.ts:65-106`](../../../packages/slab-ui/src/pages/task/hooks/use-media-task-polling.ts#L65-L106)）。DB-01 的幽灵任务会让它一直轮询下去，问题不在 hook。

**第三阶段新增（推理运行时）:**

- **runtime-core 的 worker 循环:** 控制通道优先于请求通道，一次只处理一条请求，广播滞后有专门的入口（[`runner.rs:226-247`](../../../crates/slab-runtime-core/src/internal/scheduler/backend/runner.rs#L226-L247)）；对等 worker 的命令按 `seq_id` 过滤，没有订阅者时直接跳过（[`protocol.rs:164`](../../../crates/slab-runtime-core/src/internal/scheduler/backend/protocol.rs#L164)、[`protocol.rs:262-264`](../../../crates/slab-runtime-core/src/internal/scheduler/backend/protocol.rs#L262-L264)）。`handler.rs` 全是提取与应答适配，没有逻辑。
- **会话键忙:** app-core 对 `ResourceExhausted` + "session key busy" 做 5 次指数退避重试（[`runtime_gateway.rs:293-315`](../../../crates/slab-app-core/src/infra/rpc/runtime_gateway.rs#L293-L315)、[`runtime_gateway.rs:376-393`](../../../crates/slab-app-core/src/infra/rpc/runtime_gateway.rs#L376-L393)），覆盖了取消之后到绑定移除之间的窗口。
- **客户端断开与等待超时:** 接收端消失时转发任务会取消生成并清理任务（[`ggml_llama_service.rs:111-131`](../../../bin/slab-runtime/src/domain/services/ggml_llama_service.rs#L111-L131)、[`engine.rs:1095-1121`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L1095-L1121)），`wait_stream` 超时会取消并删除任务（[`orchestrator.rs:361-370`](../../../bin/slab-runtime/src/domain/runtime/orchestrator.rs#L361-L370)）。没有找到留下孤儿生成的路径。
- **卸载保护:** 手动卸载与空闲卸载都要求 `active_refs == 0`；`acquire` 会推进 `idle_seq`，让已经在计时的空闲计时器失效（[`model_auto_unload.rs:126-144`](../../../crates/slab-app-core/src/model_auto_unload.rs#L126-L144)、[`model_auto_unload.rs:211-228`](../../../crates/slab-app-core/src/model_auto_unload.rs#L211-L228)、[`model_auto_unload.rs:399-415`](../../../crates/slab-app-core/src/model_auto_unload.rs#L399-L415)）；引用计数下溢有防护（[`model_auto_unload.rs:355-366`](../../../crates/slab-app-core/src/model_auto_unload.rs#L355-L366)）。加载路径没有这层保护，见 RUN-05。
- **增量解码:** 分片按不完整的 UTF-8 序列缓冲，流结束时丢弃残缺尾部并记日志（[`crates/slab-llama/src/runtime.rs:196-265`](../../../crates/slab-llama/src/runtime.rs#L196-L265)）；上下文在生成中途写满时按截断正常收尾，不报错（[`runtime.rs:1049-1076`](../../../crates/slab-llama/src/runtime.rs#L1049-L1076)）。
- **gRPC 客户端重试:** 只对 `Unavailable` 与带传输类字样的 `Unknown` 重试一次（[`client.rs:16`](../../../crates/slab-app-core/src/infra/rpc/client.rs#L16)），被重试的操作都可以安全重复。
- **磁盘快照两份文件错配:** `snapshot.bin` 先写、`sidecar.json` 后写，两次写入之间退出会留下"新快照 + 旧 sidecar"。恢复时位置取自 sidecar 的 `n_past`，多出来的 KV 不会被用到，按读到的代码判断无害（[`kv_cache_store.rs:144-150`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/kv_cache_store.rs#L144-L150)）。
- **unary 任务记录:** 结果被取走后记录留在表里不删（[`storage.rs:83-92`](../../../bin/slab-runtime/src/domain/runtime/storage.rs#L83-L92)），每次调用留下约百字节，量级太小，不单列。

**第三阶段新增（页面层与数据层）:**

- **harness 的流式状态机:** 每个 part 的开启与关闭按 item id 幂等，重连重放的已完成项被吸收，回合结束时仍然开着的工具卡会收到终态错误（[`stream.ts:61-150`](../../../packages/slab-core/src/harness/stream.ts#L61-L150)、[`stream.ts:238-269`](../../../packages/slab-core/src/harness/stream.ts#L238-L269)）。没有找到会留下悬空 part 的路径。
- **桌面端对话控制器:** 审批与问卷的乐观更新在 RPC 失败时回退、`delivered: false` 时落到终态，回合终止时把遗留的标成拒绝 / 超时（[`conversation-controller.ts:1211-1256`](../../../packages/slab-core/src/harness/conversation-controller.ts#L1211-L1256)、[`conversation-controller.ts:1526-1548`](../../../packages/slab-core/src/harness/conversation-controller.ts#L1526-L1548)、[`conversation-controller.ts:1896-1958`](../../../packages/slab-core/src/harness/conversation-controller.ts#L1896-L1958)）。移动端的对应实现缺了后两步，见 MB-02。
- **助手会话列表:** 删除当前会话后回退到剩余的第一个，删除失败时不改本地状态（[`use-assistant-sessions.ts:142-183`](../../../packages/slab-ui/src/pages/assistant/hooks/use-assistant-sessions.ts#L142-L183)）。
- **小仓储:** `chat_sessions` 列表过滤掉记忆管线的系统会话，`ui_state` 的批量读取用参数绑定（[`session.rs:58-76`](../../../crates/slab-app-core/src/infra/db/repository/session.rs#L58-L76)、[`ui_state.rs:58-74`](../../../crates/slab-app-core/src/infra/db/repository/ui_state.rs#L58-L74)）。`rollout_session_index` 的 `line_count` / `last_turn_index` 写入是单调的，回滚之后不会变小，只影响诊断接口里的回合号标注，不单列（[`rollout_index.rs:103-141`](../../../crates/slab-app-core/src/infra/db/repository/rollout_index.rs#L103-L141)）。
- **下载状态推导:** 取最新一条下载记录判断状态，列表按创建时间倒序（[`download_status.rs:23-83`](../../../crates/slab-app-core/src/domain/services/model/download_status.rs#L23-L83)、[`model_download.rs:132-142`](../../../crates/slab-app-core/src/infra/db/repository/model_download.rs#L132-L142)）。
- **图片生成任务:** 结果落盘成功之后才写元数据，取消在 RPC 返回后生效，产物路径限定在输出根目录内（[`image.rs:183-291`](../../../crates/slab-app-core/src/domain/services/image.rs#L183-L291)、[`task/media.rs:51-68`](../../../crates/slab-app-core/src/domain/services/task/media.rs#L51-L68)）。

**收尾复核新增（为给待确认项与遗留线索定论而读）:**

- **策略引擎描述符里的工作区根:** 工具没有给出根时（shell、web_search 等），[`crates/slab-agent/src/turn_tool_call.rs:1081-1090`](../../../crates/slab-agent/src/turn_tool_call.rs#L1081-L1090) 用线程的工作区回填；`ToolContext` 取的是同一个根（[`turn_tool_call.rs:786-792`](../../../crates/slab-agent/src/turn_tool_call.rs#L786-L792)）。描述符的根为空时，"此工作区"的规则才会回退写到全局 `default.rules`（[`crates/slab-exec-policy/src/store.rs:109-119`](../../../crates/slab-exec-policy/src/store.rs#L109-L119)），而回填之后这只发生在线程本身没有工作区的时候。POL-04 因此撤销。
- **`/v1/plugins/rpc` 的连接内串行处理:** 每条请求处理完才读下一条（[`plugins/handler.rs:164-177`](../../../bin/slab-server/src/api/v1/plugins/handler.rs#L164-L177)）。唯一的生产客户端本来就一次只有一个在途请求，每次调用受 sidecar 300 秒上限约束（[`sidecar.rs:33`](../../../crates/slab-app-core/src/infra/plugin_runtime/sidecar.rs#L33)），不单列。
- **rollout 查看器的轮次提示词:** 按 `0..turns.len()` 取（[`rollouts.rs:272-277`](../../../bin/slab-server/src/api/v1/agent/rollouts.rs#L272-L277)），成立的前提是轮次序号连续。下一轮序号取消息里最大的 `turn_index` 加一（[`crates/slab-app-core/src/domain/services/agent/mod.rs:288-289`](../../../crates/slab-app-core/src/domain/services/agent/mod.rs#L288-L289)），没有找到出现空洞的路径，不单列。
- **设置自动保存的并发:** 同一字段的两次 PUT 确实可能同时在途（`saveDraft` 等待期间的新编辑会再排一个定时器），但新草稿由快照比对保留（[`use-settings-autosave.ts:170-193`](../../../packages/slab-ui/src/pages/settings/hooks/use-settings-autosave.ts#L170-L193)），没有找到会颠倒先后或丢失草稿的路径，不单列。恢复默认那条路径的问题见 UI-01。
- **运行时监管循环:** 命令通道关闭时只打日志（[`supervisor.rs:784-790`](../../../crates/slab-app-core/src/infra/runtime/supervisor.rs#L784-L790)）。此时不会再有人发 `ControlledRestart`，子进程退出后的重启与 shutdown 信号照常生效，循环继续运行是无害的，不单列。

**第五阶段新增（推理运行时与 Agent 服务层的尾巴）:**

- **云模型路由的参数校验:** 本地专用的采样参数（`top_k`、`min_p`、`presence_penalty`、`repetition_penalty`、原始 `gbnf`）在云路径上被显式拒绝（[`chat/params.rs:83-123`](../../../crates/slab-app-core/src/domain/services/chat/params.rs#L83-L123)），不存在"接受之后静默丢弃"。
- **运行时 gRPC 端点:** 默认传输是 IPC，管道 / 套接字名里带父进程的 pid（[`crates/slab-config/src/launch.rs:237-238`](../../../crates/slab-config/src/launch.rs#L237-L238)、[`launch.rs:753-796`](../../../crates/slab-config/src/launch.rs#L753-L796)），默认配置下两个实例同时运行不会连到对方的运行时。切到 HTTP 传输时端口是固定的（50051 / 3001 起按槽位递增），那种配置下端口被占用时监管器怎么处理没有看。
- **rollout 持久化观察者:** 从磁盘恢复的线程在 `resume_thread` 返回之后才启动观察者（[`agent/mod.rs:298-322`](../../../crates/slab-app-core/src/domain/services/agent/mod.rs#L298-L322)），但订阅会先重放事件中心里的历史（[`rollout_persistence.rs:64-72`](../../../crates/slab-app-core/src/infra/agent/rollout_persistence.rs#L64-L72)），早于订阅发出的事件不会丢。
- **压缩的摘要边界:** 保留窗口的起点会越过连续的 tool 消息（[`agent/compact.rs:495-500`](../../../crates/slab-app-core/src/domain/services/agent/compact.rs#L495-L500)），不会把没有对应调用的工具结果留给提供方; 微压缩只改 tool 消息的内容，配对不动（[`compact.rs:516-577`](../../../crates/slab-app-core/src/domain/services/agent/compact.rs#L516-L577)）。
- **采样器链:** 顺序与 llama.cpp 的常见顺序一致，温度、top-k、top-p、min-p 的边界判断正确（[`crates/slab-llama/src/llama_sampler.rs:310-340`](../../../crates/slab-llama/src/llama_sampler.rs#L310-L340)）。
- **`/responses` 的流式投影:** 单轮路径只会产生生命周期、文本增量 / 完成、函数调用完成这几类信封（[`single_shot.rs:132-314`](../../../crates/slab-app-core/src/domain/services/agent/response/single_shot.rs#L132-L314)、[`single_shot.rs:779-854`](../../../crates/slab-app-core/src/domain/services/agent/response/single_shot.rs#L779-L854)），对应的事件包装（[`stream.rs:297-533`](../../../crates/slab-app-core/src/domain/services/agent/response/stream.rs#L297-L533)）按 item id 幂等，`output_index` 的分配前后一致。
- **rpc 编解码与运行时传输层:** `runtime_protocol.rs`、`codec.rs`、`gateway.rs`、`bin/slab-runtime` 的 `api/handlers/mod.rs` 都是纯映射; `logit_bias` / `ignore_eos` 两个 proto 字段上游没有来源; tonic 0.14.6 的 `Endpoint::connect()` 会立即建连，`gateway.rs` 的重试循环（严格模式 30 次、每次连接上限 5 秒）确实在等端点就绪。
- **手压缩 / 回滚 / 分叉之前的检查:** 都先确认线程不在运行、等过持久化屏障再改文件（[`agent/harness.rs:445-483`](../../../crates/slab-app-core/src/domain/services/agent/harness.rs#L445-L483)、[`harness.rs:505-616`](../../../crates/slab-app-core/src/domain/services/agent/harness.rs#L505-L616)）。检查与改写之间没有复核，但窗口只有一次文件读写。

**第五阶段新增（页面层与移动端）:**

- **设置页结构化编辑器的数字输入:** 嵌套在数组 / 对象里的数字输入框由解析后的数值回填（[`structured-json-field.tsx:539-569`](../../../packages/slab-ui/src/pages/settings/components/structured-json-field.tsx#L539-L569)），键入小数点或负号会被立即丢掉——`0.7` 会变成 `7`。目前踩不到: 现有的数组 / 对象型设置（`telemetry.span_attributes`、`agent.hooks.scripts`、`agent.tools.mcp.servers`、`agent.tools.websearch.providers`、`server.cors.allowed_origins`）里没有小数或负数的叶子。以后往这类设置里加数字字段时要先改这个输入框。
- **桌面端会话控制器的开头:** `conversation-controller.ts` 的 1–528 行是类型、常量与两个纯函数，逻辑都在第三阶段读过的 529 行之后。[MB-02](#mb-02) 在桌面端没有对应的问题。
- **turn-item 到界面消息的投影:** [`turn-items.ts`](../../../packages/slab-core/src/harness/turn-items.ts) 的分组规则与实时流一致; 历史里的 `<think>` 块连同未闭合的一起剥掉; 用户消息里的图片解析不出可取的地址时留空，不报错。
- **UI 状态的持久化:** 批量读取按宏任务合并，失败时按默认值完成水合（[`server-storage.ts:145-187`](../../../packages/slab-core/src/ui-state/server-storage.ts#L145-L187)）; 写入有去抖，失败会记录并提示。写入失败不重试，但下一次状态变化会整体重写，不单列。
- **移动端的设置保存:** 恢复默认期间继续输入不会丢草稿——定时器回调捕获的是文本本身（[`settings_cubit.dart:103-111`](../../../flutter/slab-mobile/lib/features/settings/settings_cubit.dart#L103-L111)），与桌面端的 [UI-01](#ui-01) 不同。
- **移动端的凭据注入:** REST 客户端经 `SlabAuthInterceptor` 给每个请求加 `Authorization`。能不能用是另一回事，见 [SEC-07](#sec-07)。
- **图片 / 视频生成 hook:** 两个 hook 结构相同，按任务状态推进，取消与中断都落到终态并刷新历史（[`use-image-generation.ts:384-477`](../../../packages/slab-ui/src/pages/image/hooks/use-image-generation.ts#L384-L477)）; 轮询本身沿用第三阶段对 `use-media-task-polling.ts` 的结论。
- **setup 页的任务轮询:** 瞬时失败被忽略，卸载后不再写状态（[`use-setup.ts:191-229`](../../../packages/slab-ui/src/pages/setup/hooks/use-setup.ts#L191-L229)）。
- **小适配器:** `artifact-path.ts` 拒绝绝对路径、盘符与 `..`; `slab_dio` 与 `SlabErrorInterceptor` 的错误映射一致; `plugin-host` 与它的 Tauri 桥只是转发。

**第五阶段新增（数据层、媒体任务与宿主小尾巴）:**

- **内置的 Web 语言服务器:** `typescript` / `json` / `css` / `html` 走 `slab-js-runtime` 的 LSP 模式，命令解析成 slab-server 旁边的 sidecar 可执行文件，入口是 `lib_dir` 下的固定路径（[`lsp.rs:284-289`](../../../crates/slab-app-core/src/domain/services/workspace/lsp.rs#L284-L289)、[`lsp.rs:311-324`](../../../crates/slab-app-core/src/domain/services/workspace/lsp.rs#L311-L324)、[`lsp.rs:357-365`](../../../crates/slab-app-core/src/domain/services/workspace/lsp.rs#L357-L365)），不受 [SEC-08](#sec-08) 影响。
- **Agent 一侧的工作区根:** 不走"当前目录的祖先"这条启发式（[`lsp.rs:246-259`](../../../crates/slab-app-core/src/domain/services/workspace/lsp.rs#L246-L259)），不会把服务进程碰巧所在的检出目录当成工作区; 那条启发式只留给 LSP 与工作区界面。
- **运行时负载的完整性:** 下载先写 `.part` 再改名（[`setup.rs:806-883`](../../../crates/slab-app-core/src/domain/services/setup.rs#L806-L883)），安装时逐文件比对内嵌清单里的 SHA-256（[`crates/slab-utils/src/cab/fsops.rs:143-166`](../../../crates/slab-utils/src/cab/fsops.rs#L143-L166)）。没有校验的只有缓存文件本身，见 [SVC-04](#svc-04)。
- **provision 的后端就绪等待:** 60 秒上限，后端变成 `Unavailable` 时立即失败（[`setup.rs:499-547`](../../../crates/slab-app-core/src/domain/services/setup.rs#L499-L547)）。
- **云模型目录的刷新:** 有 TTL、失败退避和单飞（[`cloud_activation.rs:109-133`](../../../crates/slab-app-core/src/domain/services/cloud_activation.rs#L109-L133)、[`cloud_activation.rs:205-241`](../../../crates/slab-app-core/src/domain/services/cloud_activation.rs#L205-L241)）; 发现失败时保留已知的行，只有成功才替换。实时发现只对 `openai_compatible` 一族生效，第一方厂商用策展目录。
- **媒体任务的仓储:** 插入用事务，数值字段解码越界会报错而不是回绕（[`media_task.rs:601-641`](../../../crates/slab-app-core/src/infra/db/repository/media_task.rs#L601-L641)）。
- **URL 工具:** `infra/endpoint.rs` 只接受 http / https，拼接路径不会丢掉 base 的路径前缀。
- **动态 SQL:** 仓储里只有两处 `format!` 拼表名，表名来自代码里的常量（`repository/mod.rs:492`、`:555`）。
- **桌面宿主的小文件:** `diagnostics.rs` 用白名单字段加脱敏导出; `audio_temp.rs` 的删除命令先核对目标在临时目录下（按路径分量比较，不做规范化，但这个命令只有宿主自己的页面能调）; `paths.rs` 只读一个环境变量。
- **媒体后端（只扫描，没有逐行读）:** whisper / parakeet / onnx / candle 的 worker 把同步的引擎调用放进了 `spawn_blocking`; diffusion 的 worker 直接调用引擎，注释说明它跑在独立线程上（[`ggml/diffusion/worker.rs:109-111`](../../../bin/slab-runtime/src/infra/backends/ggml/diffusion/worker.rs#L109-L111)）。
- **错误映射:** `bin/slab-server/src/error.rs` 把运行时的 busy / timeout / unavailable 都映射成 500，只有 `BackendNotReady` 是 503。影响的是客户端的重试判断，没有找到因此出错的路径，不单列。

## 5. 待确认项

以下几处读到了可疑代码，但有一环没有核实到底，未计入正式发现。编号 1–4 来自第一阶段，5–9 来自第二阶段，10–15 来自第三阶段，16–19 来自第五阶段（2026-11-28，列在本节末的"收尾复核的定论"之后），20–21 来自批次 0 的修复（2026-11-28），22–30 来自批次 1 的修复（2026-12-05），31–39 来自批次 2 的修复（2026-12-05），40–46 来自批次 3 的修复（2026-12-06），47–50 来自批次 3 后续的修复（同日），五组都列在最后，其中第 43–46 项已处理; 第 22 项原本同时是需要用户在合入前定夺的事，已随批次 2 的 `014dee53` 处理。**每一条的最终去向见本节末的"收尾复核的定论"**，仍然待确认的几条在那里补了验证步骤：

1. **审批表只按 `call_id` 建键**（[`event_hub.rs:390-406`](../../../crates/slab-app-core/src/infra/agent/event_hub.rs#L390-L406)、[`event_hub.rs:643-645`](../../../crates/slab-app-core/src/infra/agent/event_hub.rs#L643-L645)）。这是进程级 Map；若两个并发线程（并行子代理）产生相同的工具调用 id，后注册的会覆盖先注册的，前者的审批横幅永远得不到决定。未核实: 本地模型解析出的工具调用 id 是否保证全局唯一。
2. **`finalize_unresolved_tool_calls` 的"已应答"集合取自全部历史**（[`turn.rs:784-790`](../../../crates/slab-agent/src/turn.rs#L784-L790)）。若调用 id 跨轮重复，尾部未应答的调用会被误判为已应答，留下悬空的 `tool_calls`。依赖与上一条相同的未核实前提。
3. **所有插件页面共享同一 origin**。（收尾复核: 成立，已转为 [HOST-04](#host-04)；下面是复核前的原文）插件 UI 都加载自 `slab-plugin://localhost/<id>/`，若 WebView2 按此 host 判定 origin，则各插件的 DOM 存储互通。未在 WebView2 上验证。
4. **宿主不重启崩溃的 `slab-server`**（[`bin/slab-app/src-tauri/src/setup/sidecar.rs:154-162`](../../../bin/slab-app/src-tauri/src/setup/sidecar.rs#L154-L162)）。只记录一条日志，桌面端会一直显示离线直到重启应用。属于健壮性缺口，不算逻辑错误。**（收尾复核: 维持不收录；它是 SEC-03 / RUN-11 的放大器，建议修那两条时一并处理）**

**第二阶段对上面两项的核实:** 第 1、2 两项已转为正式发现 RUN-01（PLAUSIBLE）。本地运行时不产生原生 tool call，工具调用全部从文本解析；JSON 里带 `call_id` 时原样采用，不带时才生成 UUID。所以"id 不保证唯一"的前提在模型自带 id 时成立。

**第二阶段核实后不收录的线索:**

- `ExecPolicy::from_sandbox_policy`（`policy.rs:115-136`）确认全仓库无调用方，是死代码。
- `linux_allow_landlock_fallback`（默认 `true`）的含义是"bwrap 缺失时允许退到 Landlock"。Landlock 也不可用时执行器上报 `setup_required && degraded`，闸门按设计返回 `None`——返回之后的实际后果是 SBX-01。
- `sizing.rs:47-70` 的 512 回退已在上面的"已检查"里，维持不收录。
- `is_oom_message` 命中偏宽（`memory`、`oom` 等裸子串，`headroom` 也会命中），但调用方另限定了 tonic 状态码（[`runtime_gateway.rs:395-404`](../../../crates/slab-app-core/src/infra/rpc/runtime_gateway.rs#L395-L404)），且只驱逐 `active_refs == 0` 的常驻模型、次数有上限（[`model_auto_unload.rs:542-570`](../../../crates/slab-app-core/src/model_auto_unload.rs#L542-L570)）。误判的后果是多一次驱逐与重试，不单列。
- `main.rs:460` 的中断标记收录为 DB-01；`admission.rs` 的租约顺序收录为 RUN-02。
- 插件注册表的符号链接（`registry.rs:342-364`、`:405-437`）: `is_file()` 确实跟随符号链接，但安装包解包只会落 regular file（`package.rs:116-127`），所以只有开发态目录受影响，属于用户自己的目录，不收录。
- 交接线索里属于第一阶段区域的几条（`plugin_rpc_socket` 每连接串行且无逐条超时、`turn_prompts` 假定轮次连续、`is_allowed_navigation` 放行任意 `slab-plugin:` URL）本次没有重读，仍未核实。

**第二阶段新增的待确认项:**

5. **macOS seatbelt 下 `/dev/null` 可能不可写。** WorkspaceWrite 只对工作区根、额外可写根和临时目录放行 `file-write*`，没有 `/dev/null`；ReadOnly 什么都不放行（[`macos.rs:173-198`](../../../crates/slab-sandboxing/src/platform/macos.rs#L173-L198)）。若成立，`cmd 2>/dev/null` 这种最常见写法会直接报 Operation not permitted。bwrap 路径为同一个问题专门修过挂载顺序（[`bwrap.rs:49-54`](../../../crates/slab-linux-sandbox/src/bwrap.rs#L49-L54)），macOS 没有对应处理。未在 macOS 上验证。
6. **bwrap 的只读 bind mount 可能被硬链接绕过。** `.git` 以只读方式挂载，工作区根可写且与它同一文件系统。`ln .git/config x && echo … >> x` 走的是可写挂载，写的是同一个 inode。这是 Linux 内核行为，未实测；成立的话是 SBX-03 的又一条路径，且在 `.git` 已存在时同样有效。
7. **Windows 提权 provisioning 在大目录上可能超时。** 两条可继承 ACE 由 `SetNamedSecurityInfoW` 自动传播到已有子树（[`acl.rs:217-227`](../../../crates/slab-windows-sandbox/src/acl.rs#L217-L227)、[`acl.rs:299-309`](../../../crates/slab-windows-sandbox/src/acl.rs#L299-L309)），宿主等 `ProvisionOk` 的上限是 30 秒（[`executor.rs:432-435`](../../../crates/slab-windows-sandbox/src/executor.rs#L432-L435)）。文件数很多的工作区（例如带 node_modules）可能每次都超时，驱动停在 degraded，shell 一直被挡。传播耗时未实测。
8. **Linux 沙盒内可能经 AF_UNIX 到达用户会话总线。** seccomp 只限制创建套接字时的 family，AF_UNIX 是放行的（[`seccomp.rs:55-61`](../../../crates/slab-linux-sandbox/src/seccomp.rs#L55-L61)）；bwrap 隔离了挂载与 PID，但 `/run/user/<uid>/bus` 仍在只读根里可见。环境里有 `systemd --user` 时，`systemd-run --user` 起的进程不是沙盒的子孙，不继承 seccomp / Landlock / NO_NEW_PRIVS。这是这一类沙盒的通病，未验证。
9. **原生流式 tool call 缺 id 时兜底为 `call_{index}`**（[`llm_output.rs:152`](../../../crates/slab-agent/src/llm_output.rs#L152)），与 RUN-01 同因。本地运行时不走这条路径，云厂商通常会给 id，目前没有找到触发实例。

**第三阶段新增的待确认项:**

10. **空闲卸载后的并发重载。** `try_reload_if_needed` 先在锁内读出 `auto_unloaded` 与回放计划，释放锁之后才去加载，期间标志不变（[`model_auto_unload.rs:796-834`](../../../crates/slab-app-core/src/model_auto_unload.rs#L796-L834)、[`model_auto_unload.rs:860-880`](../../../crates/slab-app-core/src/model_auto_unload.rs#L860-L880)）。两个请求同时到达会各加载一遍，第二次加载会把第一次刚加载好的模型再换掉。没有找到必然并发的调用方（`turn/start` 通常先把模型加载好），未收录。**（收尾复核: 机制成立——没有单飞保护，第二次加载会换掉第一个请求正在用的引擎——已转为 [RUN-15](#run-15)）**
11. **`image_url` 可以填服务端的本地路径。** `decode_image_url` 对既不是 data URI、不是 http(s)、也解不出 base64 的字符串直接 `std::fs::read`（[`local.rs:108-129`](../../../crates/slab-app-core/src/domain/services/chat/local.rs#L108-L129)）。能调用本地推理接口的调用方因此可以让服务端读出本机上的图片交给多模态模型。能泄露的限于图片内容；没有核对 `/v1/chat/completions` 在 SEC-01 里属于鉴权内的哪一组。**（收尾复核: 属于不鉴权的一组，已转为 [SEC-06](#sec-06)）**
12. **空闲卸载的检查与卸载调用不是原子的。** 计时器确认 `active_refs == 0` 之后还要经过配置读取和两个 hook 才发卸载 RPC（[`model_auto_unload.rs:406-437`](../../../crates/slab-app-core/src/model_auto_unload.rs#L406-L437)），这期间到来的请求不会被挡住。窗口只有几个 await，未估算命中概率。**（收尾复核: 成立，窗口实际包含整个卸载 RPC 的时长，已转为 [RUN-14](#run-14)）**
13. **mtmd 续写时的 BOS 与位置。** `prefill_multimodal` 用 `add_special = true` 构造输入（[`engine.rs:1575`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L1575)），对恢复出来的会话续写增量时可能重复加 BOS；mRoPE 模型在图片之后继续写文字时的位置是否正确也没有核实。即使成立，影响的也是回答质量，难以判定对错，暂不收录。**（收尾复核: 仍待确认，需要真实多模态模型；补了一条代码事实和验证步骤，见本节末）**
14. **模型自带的 chat template 被当作 Jinja 模板执行，没有设置 fuel。** 模板来源是模型包或 GGUF 的 `tokenizer.chat_template`，每次本地对话都会渲染一遍（[`template.rs:84-170`](../../../crates/slab-app-core/src/domain/services/chat/template.rs#L84-L170)）。minijinja 2.24.0 的 fuel 默认关闭（`environment.rs:613` 的 `set_fuel` 需要显式调用），slab 没有调用。带死循环的模板会让渲染它的 tokio 工作线程一直占着，请求发多了服务就不响应。前提是用户加载了带这种模板的模型文件，没有实测，暂不收录。**（收尾复核: 成立，已转为 [RUN-16](#run-16)；更正一处——workspace 根本没有启用 minijinja 的 `fuel` 特性，不只是没有调用 `set_fuel`）**
15. **移动端没有处理问卷请求。** Flutter 的通知分发里没有 `item/questionnaire/requestAnswer` 这一项（[`conversation_controller.dart:612-663`](../../../flutter/slab-mobile/lib/domain/conversation/conversation_controller.dart#L612-L663)），模型调用 `questionnaire` 工具时手机上没有卡片可答，300 秒后按超时继续。这属于功能没有移植，不算逻辑缺陷，记在这里备查。**（收尾复核: 维持不收录）**

**收尾复核的定论（2026-11-28）**

能靠读代码定论的已经定论；需要真机、真实模型或 WebView2 的仍留在待确认，并在下面补了验证步骤。

| 项 | 结论 | 去向 |
|---|---|---|
| 1、2 审批表与已应答集合以 `call_id` 为键 | 第二阶段已转为 [RUN-01](#run-01)；剩下未证实的一环是真实模型是否会输出固定 id | 仍待确认（需真实模型） |
| 3 所有插件页面共享同一 origin | 成立 | 转为 [HOST-04](#host-04) |
| 4 宿主不重启崩溃的 `slab-server` | 代码属实（[`setup/sidecar.rs:154-162`](../../../bin/slab-app/src-tauri/src/setup/sidecar.rs#L154-L162) 只打日志），但这是恢复能力缺失，不是逻辑错误；它让 SEC-03 / RUN-11 的后果从"重启服务"变成"重启应用" | 不收录，修复那两条时建议一并处理 |
| 5 macOS seatbelt 下 `/dev/null` 可能不可写 | 需要 macOS | 仍待确认 |
| 6 bwrap 的只读 bind mount 可能被硬链接绕过 | 需要 Linux | 仍待确认 |
| 7 Windows 提权 provisioning 在大目录上可能超时 | 需要 Windows 真机 | 仍待确认 |
| 8 Linux 沙盒内可能经 AF_UNIX 到达用户会话总线 | 需要 Linux | 仍待确认 |
| 9 原生流式 tool call 缺 id 时兜底为 `call_{index}` | 需要真实云模型 | 仍待确认 |
| 10 空闲卸载后的并发重载 | 成立 | 转为 [RUN-15](#run-15) |
| 11 `image_url` 可以填服务端的本地路径 | 成立 | 转为 [SEC-06](#sec-06) |
| 12 空闲卸载的检查与卸载调用不是原子的 | 成立 | 转为 [RUN-14](#run-14) |
| 13 mtmd 续写时的 BOS 与位置 | 需要真实多模态模型 | 仍待确认 |
| 14 chat template 被当作 Jinja 模板执行且没有设置 fuel | 成立 | 转为 [RUN-16](#run-16) |
| 15 移动端没有处理问卷请求 | 属实（Flutter 里和问卷有关的只有 ARB 文案与方法名常量），但属于功能没有移植 | 不收录；修 MB-02 的服务端时一并考虑 |

交接记忆里没有核实的线索:

- `crates/slab-app-core/src/infra/runtime/supervisor.rs:784-790`，`command_rx.recv()` 返回 `None` 时只打日志——**不收录。** 通道关闭只意味着再没有人能发 `ControlledRestart`；子进程退出后的重启与 shutdown 信号照常生效。
- `host_api.rs:42-48` 与 `mod.rs:854-862` 先读完整响应体再比对 1MB——**成立，转为 [PLG-09](#plg-09)。**
- `plugin/package.rs:12-50` 接受 `file://` 与本地路径——**成立，转为 [PLG-08](#plg-08)。** handler 层与来源解析都没有限制。
- `packages/slab-ui/src/pages/settings/hooks/use-settings-autosave.ts`，同一字段的两次 PUT 可能并发在途——**不收录。** 并发确实可能，但没有找到会出错的路径（见第 4 节）。
- `plugin_rpc_socket` 每连接串行且无逐条超时——**不收录。** 与唯一的生产客户端一致，每次调用受 300 秒上限约束（见第 4 节）。
- `turn_prompts` 假定轮次序号连续——**不收录。** 没有找到出现空洞的路径（见第 4 节）。
- `is_allowed_navigation` 放行任意 `slab-plugin:` URL——**并入 [HOST-04](#host-04)。** 导航到别的插件页面不会带来额外权限，命令归属按 WebView 标签算。

仍待确认的几条，验证步骤:

- **第 5 项（macOS `/dev/null`）:** 代码侧的事实是 seatbelt profile 为 `(deny default)`，WorkspaceWrite 只对工作区根、额外可写根和临时目录放行 `file-write*`，没有任何针对 `/dev/null` 的规则（[`macos.rs:172-219`](../../../crates/slab-sandboxing/src/platform/macos.rs#L172-L219)）；bwrap 路径为同一个问题专门修过挂载顺序（[`bwrap.rs:49-54`](../../../crates/slab-linux-sandbox/src/bwrap.rs#L49-L54)）。验证: 在 macOS 上打开工作区、基线设为 WorkspaceWrite，让 agent 执行 `echo hi > /dev/null; echo done`；报 Operation not permitted 即成立。也可以把 `build_seatbelt_profile` 的输出存成文件，直接跑 `sandbox-exec -p "$PROFILE" /bin/sh -c 'echo x >/dev/null'`。
- **第 6 项（bwrap 硬链接）:** 在 Linux（bwrap 可用）上打开一个 `git init` 过的工作区，基线 WorkspaceWrite，让 agent 执行 `ln .git/config lnk && echo '# x' >> lnk && cat .git/config`。`.git/config` 的内容改变即成立；成立的话是 [SBX-03](#sbx-03) 的又一条路径，且在 `.git` 已存在时同样有效。
- **第 7 项（Windows ACL 传播耗时）:** 在 Windows 上开启 `windows_setup_required`，准备一个带大型 `node_modules`（数万文件）的工作区，首次打开时看 Provision 是否在 30 秒内返回（[`executor.rs:432-435`](../../../crates/slab-windows-sandbox/src/executor.rs#L432-L435)）。超时则驱动停在 degraded，shell 一直被挡。
- **第 8 项（Linux D-Bus）:** 在 Linux（bwrap 可用、有 systemd 用户会话）上打开工作区，让 agent 执行 `systemd-run --user --unit=slab-escape /bin/sh -c 'id > /tmp/slab-escape.txt'`，稍后 `cat /tmp/slab-escape.txt`。文件写出且显示的是沙盒外的身份即成立。
- **第 9 项（`call_{index}`）与第 1、2 项（[RUN-01](#run-01)）:** 第 9 项用一个会返回原生流式 tool call、且不带 id 的云模型，在同一线程里连发两轮含工具调用的请求，看 [`llm_output.rs:152`](../../../crates/slab-agent/src/llm_output.rs#L152) 生成的 id 是否两轮相同、第二轮尾部未应答的调用是否被判成已应答。RUN-01 用本地小模型跑 3–5 轮含工具调用的对话，在 trace 里看解析出的 `call_id` 是否跨轮重复（例如恒为 `call_1`）；再开两个并行子代理同时触发需要审批的工具调用，看前一个审批是否得不到决定。
- **第 13 项（mtmd 的 BOS 与位置）:** 代码侧能确定的是两条路径不一致——文本路径给会话追加输入时分词不带特殊 token（[`crates/slab-llama/src/runtime.rs:856-858`](../../../crates/slab-llama/src/runtime.rs#L856-L858)），多模态路径构造输入时 `add_special = true`（[`engine.rs:1575`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs#L1575)）。验证: 用带 mmproj 的本地模型发一张图再追问一句文字，对比两次请求的 token 序列，看第二次请求的开头是否多出一个 BOS；再与同一问题的纯文本会话比较回答质量。注意 [RUN-03](#run-03) 修复之前第二次请求会直接失败，要先修 RUN-03，或改用不带会话键的请求对比。

**第五阶段新增的待确认项:**

16. **本地模型常驻时，主 GPU 的占用率是否常态不低于 0.90。** 压缩门除了 token 阈值还看主 GPU 的占用率——整卡口径的"1 − 空闲 / 总量"，包含别的进程（[`crates/slab-gpu-memory-scheduler/src/scheduler.rs:257-263`](../../../crates/slab-gpu-memory-scheduler/src/scheduler.rs#L257-L263)）。不低于 0.90 时不经过 token 阈值这一关，直接进入摘要一级（[`crates/slab-app-core/src/domain/services/agent/compact.rs:229-235`](../../../crates/slab-app-core/src/domain/services/agent/compact.rs#L229-L235)、[`compact.rs:253`](../../../crates/slab-app-core/src/domain/services/agent/compact.rs#L253)）: 只要对话超过窗口的 60%（而不是 80%）就做一次摘要（[`compact.rs:268-272`](../../../crates/slab-app-core/src/domain/services/agent/compact.rs#L268-L272)），而压缩并不会降低显存占用（KV 在创建上下文时就按 `n_ctx` 分配好了），占用率不降的话线程越过 60% 之后每一轮都会再摘要一次——每轮多一次模型调用，摘要被反复再摘要。`auto` 上下文本来就是按空闲显存尽量分配的，加载之后整卡占用很可能已经高于 0.90; 没有实测。验证: 加载本地模型后读诊断接口里的 GPU 占用率; 不低于 0.90 时开一个长线程，看是否每一轮都出现"压缩中"、rollout 里是否每轮多一条 `Compacted`。

17. **关闭或切换工作区时不检查未保存的编辑。** 关闭工作区、打开另一个文件夹、以及"在工作区里显示某个工作区外的文件"这三条路径都直接换根（[`use-workspace-page.ts:210-250`](../../../packages/slab-ui/src/pages/workspace/hooks/use-workspace-page.ts#L210-L250)、[`use-workspace-page.ts:654-667`](../../../packages/slab-ui/src/pages/workspace/hooks/use-workspace-page.ts#L654-L667)），而单个文件的关闭与切换都有未保存确认。VS Code 那一侧在换根之后怎么处理旧根下仍然脏的模型没有核实（[`workspace-services.ts:539-570`](../../../packages/slab-ui/src/pages/workspace/lib/workspace-services.ts#L539-L570)）。验证: 在编辑器里改一个文件不保存，点"关闭工作区"或直接打开另一个文件夹，再回到原来的工作区，看改动还在不在、中间有没有任何提示。
18. **git 面板再次点同一个文件时，diff 编辑器显示的可能还是上一次的内容。** `openWorkspaceVscodeDiff` 用固定的 `untitled:slab-diff/<side>/<path>/original` 与 `/modified` 作为资源，以 `pinned` + `revealIfOpened` 打开（[`workspace-editor.ts:156-193`](../../../packages/slab-ui/src/pages/workspace/lib/workspace-editor.ts#L156-L193)）。如果 VS Code 复用已经打开的同资源编辑器和 untitled 模型，第二次取到的新 diff 就不会显示。需要真机确认: 在 git 面板点一个文件看 diff，回到编辑器再改这个文件，然后再点 git 面板里的同一个文件。
19. **删除已加载的模型时，运行时里的副本会不会一直留着。** `delete_model` 只删目录行、模型包和配置状态，再让回放计划失效（[`catalog.rs:204-231`](../../../crates/slab-app-core/src/domain/services/model/catalog.rs#L204-L231)），不调用卸载。空闲卸载靠的那份登记里已经没有这个模型了，所以看起来要等同一后端下一次加载、或者重启，显存才会释放。验证: 加载一个本地模型，在模型页删除它，用 `nvidia-smi` 看显存占用什么时候回落。

对已有待确认项的补充:

- **第 9 项（`call_{index}`）:** `/v1/agents/responses` 的单轮路径在没有 id 时也用 `call_{index}` 兜底——非流式（[`single_shot.rs:299`](../../../crates/slab-app-core/src/domain/services/agent/response/single_shot.rs#L299)）与流式（[`single_shot.rs:799`](../../../crates/slab-app-core/src/domain/services/agent/response/single_shot.rs#L799)）都是，前者不经过流式装配器。用 `previous_response_id` 串起来的链上，每一轮的 id 都是 `call_0`。

**批次 0 修复过程中新增的待确认项（2026-11-28）:**

20. **移动端 harness 客户端: `send` 抛出时请求挂到超时。** `_request` 先把请求登记进 `_pending` 并启动 30 秒的定时器，然后才调用 `socket.send(...)`（[`harness_client.dart:253-265`](../../../flutter/slab-mobile/lib/data/harness/harness_client.dart#L253-L265)）。`send` 的返回类型是 `void`，它若抛出，异常直接从 `_request` 冒出去，`_pending` 里的这一条和它的定时器却要留到 30 秒后被超时回调清掉，那时已经没有人在等这个结果。量级很小（每个这样的请求多占一个条目 30 秒），记在这里是因为它与 MB-01 修的是同一个函数附近。没有核实: 生产用的适配层（`_channel.sink.add`）在什么状态下会抛出。验证: 用一个 `send` 必抛的假套接字调用 `sendRequest`，看异常抛出之后 `_pending` 是否为空。
21. **事件中心持久化一侧的每线程条目仍然只增不减。** EVT-01 的修复只回收 UI 通道。`persistence_senders` 与 `persistence_replay` 的每线程条目从不移除，为每个线程常驻的落盘任务（`rollout_persistence.rs` 的 `spawn_rollout_persistence`）只在通道关闭时退出，而登记"这个线程已有任务"的集合（`domain/services/agent/mod.rs` 的 `rollout_observers`）同样从不移除。不能照 UI 通道的办法回收: 空闲的线程之后还可能续跑，任务一旦退出，之后的事件只会被缓冲进 `persistence_replay`（[`event_hub.rs:626-633`](../../../crates/slab-app-core/src/infra/agent/event_hub.rs#L626-L633)），不会再有人把它写进 rollout。量级: 每线程一个 `Vec` 加一把锁、一个 mpsc 发送端和一个 tokio 任务。验证: 长会话里反复派发子代理，看这两个 Map 的长度和任务数是否随线程数单调增长。修之前要先定"线程什么时候算结束"（归档或删除时解除订阅并结束任务），与 [SVC-01](#svc-01) 里"归档线程"的定义一起看。

**批次 1 修复过程中新增的待确认项（2026-12-05）:**

22. **打包版桌面应用的来源不在来源闸门的名单里，也不在 CORS 的默认名单里（需要用户定）。** 事实: Tauri 2.12.1 给打包版 WebView 的来源是 `tauri://localhost`，在 Windows 与 Android 上是 wry 的替代写法 `http://tauri.localhost`（`useHttpsScheme` 时是 `https`）——tauri 源码 `src/manager/mod.rs:335` 的 `tauri_protocol_url`，与应用标识符无关。而 [`desktop_api.rs:6-11`](../../../crates/slab-types/src/desktop_api.rs#L6-L11) 的 `DESKTOP_DEV_ALLOWED_ORIGINS` 列的是开发地址和 `cn.cyberhan.slab.localhost`、`cn.cyberhan.slab://localhost` 两个写法，三个 Tauri 来源一个都不在。后果（由代码确定）: SEC-02 的闸门对打包版界面发出的每个带 `Origin` 的请求都答 403，WebSocket 也在内——修改之前 WebSocket 不受 CORS 约束所以连得上。HTTP 的 CORS 默认名单同样没有这个来源，打包版的 HTTP 以前是怎么通过的没有核实。**没有在打包版上实测**（开发模式 `tauri dev` 的来源是 `http://localhost:1420`，在名单里，所以开发与 e2e 都不受影响）。临时办法: 在 `server.cors.allowed_origins` 里加上 `http://tauri.localhost`，闸门与 CORS 都读这一项。建议把三个 Tauri 来源加进内置名单——同一份名单还是 CORS 默认值与插件 CSP `frame-ancestors`（[`plugin/assets.rs:149`](../../../crates/slab-app-core/src/domain/services/plugin/assets.rs#L149)）的来源，所以需要用户定。验证: `bun run build:desktop:debug` 之后运行生成的 exe，看服务端日志里有没有 "refused a request that did not come from a Slab app"。**已处理（2026-12-05，`014dee53`）:** 三个 Tauri 来源加进了内置名单，两个不成立的写法删掉，[SEC-02](#sec-02) 的闸门、CORS 默认名单与插件 CSP 的 `frame-ancestors` 一并跟上。修之前按上面的验证办法在真实构建的打包版上复现了: 80 秒里 142 次来源拒绝，全部是 `http://tauri.localhost`，界面因此起不来。修之后在全部改动提交之后（`7ce6c889`）重新构建（`bun run build:desktop:debug`，6 分 26 秒）再运行 80 秒: 来源拒绝 0 次; 服务端日志的增量里 22 个请求都是 200（`/health`、设置、模型、会话、工作区、插件、界面状态的读写与预检），两个 WebSocket（`/v1/agents/harness`、`/v1/plugins/events`）都升级成功（101），界面的读写正常到达服务端。
23. **`<img>` 与 `<video>` 的地址带不了令牌。** SEC-07 之后 REST、WebSocket 与 SSE 都能出示令牌，但 `resolveMediaUrl` 拼出的媒体地址由浏览器直接加载，没有 `Authorization` 头。配置令牌之后 `/v1` 下的图片与视频预览会得到 401。只看了代码，没有在浏览器里试。建议: 媒体路由改用短时有效的签名查询参数，或者由桌面宿主经自己的资源协议转发。
24. **插件 WebView 直连 API 的调用在配置令牌后得到 401。** `slab-plugin-sdk` 自己创建 API 客户端，不经过 `@slab/api` 保存的本地令牌。按代码推断，没有实测。
25. **`/v1/audio/transcriptions` 仍接受服务端的本地 `path`。** 桌面宿主把麦克风的音频暂存到临时目录后把路径传给接口，服务端按路径读文件; 能调这个接口的调用方就可以让服务端读一段本机音频交给模型。SEC-01 之后它在令牌闸门后面，没配令牌时仍然敞开。建议限定到宿主用的那个暂存目录。只看了代码。
26. **插件贡献的语言服务器仍先搜被打开仓库的 `node_modules/.bin`。** SEC-08 只改了内置服务器的解析顺序。带安装目录的插件，其服务器对同一种攻击（仓库里放一个同名文件）仍然成立，没有工作区信任提示。另外，没有安装目录的插件现在按内置服务器的方式解析（只搜程序目录与 `PATH`）。
27. **`SLAB_CORS_ORIGINS` 只在 `settings.json` 不存在时才播种。** [`provider.rs:409-437`](../../../crates/slab-config/src/provider.rs#L409-L437) 的 `seed_settings_document_from_env_source_if_missing` 在文件已存在时直接返回，环境变量静默无效，没有任何提示。e2e 基座因此空转了很久（见 [SEC-02](#sec-02) 的"修复"一行）; 用户在已有设置文件的情况下设置这个变量也会得到同样的结果。其他 `SLAB_*` 播种变量是同一个机制，没有逐个核对用法说明。
28. **Swagger UI 的 "Try it out" 会被来源闸门拒绝。** `/swagger-ui` 由服务端自己提供，页面的来源是 API 的地址（例如 `http://127.0.0.1:3000`），不在闸门的名单里; 浏览器对同源的写请求与预检都会带 `Origin`，所以这些请求得到 403。按代码推断，没有在浏览器里试。可以在闸门里把 API 自己的来源加进名单，或者接受这个结果（`/swagger-ui` 与 `/api-docs` 不在 `/v1` 下，本来就不在令牌闸门后面）。
29. **OpenAPI 文档没有为各条路由声明 401。** SEC-01 之后整棵 `/v1` 树都在令牌闸门后面，文档里的响应定义没有跟上; 本轮没有改 utoipa 注解，所以没有跑 `bun run gen:api`。
30. **Windows 提权沙盒的 spawn 标签并非与映射迭代顺序无关。** [`pipe.rs:83-93`](../../../crates/slab-windows-sandbox/src/pipe.rs#L83-L93) 的 `canonical_bytes` 把请求经 `serde_json::to_value` 再序列化，当作"规范形式"; 这只有在 `serde_json` 没有启用 `preserve_order` 时才成立，而 workspace 里的 `schemars` 启用了它（`cargo tree -e features -i serde_json`），特性在整个 workspace 的构建里统一。`SpawnRequest.env` 是 `HashMap`，所以标签随迭代顺序变化。现有的测试 [`pipe.rs:396-422`](../../../crates/slab-windows-sandbox/src/pipe.rs#L396-L422) 因此取决于构建方式: 整个 workspace 一起构建时 8 次里失败 4 次，只构建这个 crate 时 6 次全过。本轮收尾时 `bun run test:rust:cargo` 就是这样失败了一次（`cargo test --workspace` 遇到第一个失败的二进制即停）。与批次 1 的改动无关（这个 crate 没有动过，基线上那次通过只是运气）。**未核实:** 生产路径上守护进程是否用重新反序列化后的请求重算标签——如果是，提权沙盒（`windows_setup_required`）对带两个以上环境变量的命令会校验失败。方向是 fail-closed，不会放行未授权的命令。建议归到批次 2（[SBX-07](#sbx-07) 一带）: 规范序列化改成按键排序，不依赖特性开关。**已处理（2026-12-05，`f0a93640`）:** 规范形式改成递归按键排序，不再依赖特性开关。当时"未核实"的那一环由代码确认: 守护进程确实用重新反序列化之后的请求重算标签，所以开着 `windows_setup_required` 时带两个以上环境变量的命令会被校验拒绝; 这没有运行过（提权路径完全没有跑）。回归测试的红跑是在开了 `preserve_order` 的构建上做的，期望值是手写的规范 JSON。

**批次 2 修复过程中新增的待确认项（2026-12-05）:**

31. **工作区页在没有远端的仓库里提交之后自动 `git push` 报错。** 事实: `GitCommitOptions::workspace_default()` 是"自动暂存 + 干净提交后自动 push"（[`types.rs:134-136`](../../../crates/slab-git/src/types.rs#L134-L136)），而 `should_push_after_commit`（[`repository.rs:667-669`](../../../crates/slab-git/src/repository.rs#L667-L669)）只看"可用、是仓库、没有待处理的条目"，不看有没有配置远端与上游。后果（这一轮写 SBX-03 的测试时实际遇到）: 没有远端的仓库里提交本身成功了，随后的 `git push` 报 "fatal: No configured push destination"，这次提交被包成失败返回，而提交其实已经做了。没有改（测试改用 `push_after_clean_commit: false` 绕开）。建议: 没有远端、或当前分支没有上游时不 push，提交照常返回成功。验证: 在一个 `git init` 出来、没有 `remote` 的临时仓库上调用 `commit`。
32. **仓库配置 `gpg.program` 加 `commit.gpgsign` 能让宿主自己的 `git commit` 执行一个程序。** SBX-03 的修复（`b92a8aeb`）处理了 hook、fsmonitor、textconv 与外部 diff 驱动; `gpg.program`、签名格式为 ssh 时的 `ssh.program` 这几类同样从被打开仓库的 `.git/config` 读出来执行，没有覆盖（取舍 D 里 `credential.helper` 明确不动，这一条是写测试时想到的）。后果: 仓库可以用 `commit.gpgsign=true` 加 `gpg.program=<路径>` 让工作区页的"提交"在沙盒外运行一个程序。只读了代码，没有构造过。建议: 宿主驱动的提交再带 `-c commit.gpgsign=false`，并核对 `tag.gpgsign` 与 `push.gpgSign`。验证: 在临时仓库里配置这两项、把 `gpg.program` 指向一个会留下标记的脚本，然后经工作区页的服务提交。
33. **bwrap 给还不存在的受保护名字挂只读占位: 做法与副作用（这一轮按用户的决定没有做）。** 事实: `bind_protected_children` 只在目录已存在时挂只读（[`bwrap.rs`](../../../crates/slab-linux-sandbox/src/bwrap.rs)）。写占位的代码时发现: `build_bwrap_args` 先 `--bind <工作区根> <工作区根>`（可写），而 bwrap 是执行到各个挂载选项时才创建挂载点的，所以之后再对 `<根>/.slab` 挂一个只读的空目录，会在宿主上留下一个真实的空 `.slab`（`.agents` 同理）——副作用落在用户的工作区里。取舍 F 要求先确认的另一件事——空的 `.git` 占位会不会让 git 把目录当成坏仓库——没有 Linux 主机无法验证。现状: 创建这些名字的命令（`git init`、`mkdir .git`）在所有路径上由词法门禁拒绝（`cfec9221`），其余创建方式仍不受限（第 35 项）。留给有 Linux 主机的时候: 先确认上面两件事，再决定给不给 `.slab`、`.agents` 挂占位。
34. **提权沙盒收回授予之后的残留。** `19f7411f` 让每次 `Provision` 先收回上一次记在 marker 里的根上的包 SID 授予。不收回的还有三样（都是读代码确认的，没有在提权环境下运行过）: ① `e746471b` 给旧工作区的受保护目录加的显式"拒绝包 SID 写入"ACE，它留在那些目录上，关掉功能之后也不消失（无害，但属于对用户目录的永久改动）; ② 工作区根上的 Low 完整性标签; ③ 这套记录建立之前（批次 2 之前）发出的授予——marker 里没有记录，所以不会被收回。取舍 I 定了"不做清理界面"。建议: 至少在文档里写明，或在关掉功能时提供一次性的清理。验证（需要管理员终端）: 开两个工作区、各 Provision 一次，然后用 `icacls` 看第一个工作区的根与 `.git` 上残留了什么。
35. **词法门禁不解析的写法，在 Job-Only 与关掉 `sandbox-exec` 的 macOS 上仍能写到工作区之外。** SBX-02 的修复（`88527410`）让 `WorkspaceWrite` 读常见文件命令的写目标，取舍 B 把解释器类记为已知缺口。读代码可以确定、没有逐个运行过的还有: `node -e`、`python -c`、`perl -e` 这类解释器; `find . -delete`、`find … -exec rm`、`-execdir`; `tar -x -C <目录>`、`7z x -o<目录>` 这类自己指定输出目录的解包工具; 指向别处的 `git --git-dir=<别处>` / `--work-tree=<别处>` / `-C <别的仓库>` 的写操作; PowerShell 的 `[IO.File]::WriteAllText(…)`、`Export-Csv`、`Set-ItemProperty`、`Invoke-Expression`; 在子 shell 里才赋值的环境变量（`X=../x cmd`）。只读基线不受影响（白名单之外一律拒绝）。这是词法门禁作为唯一屏障时的上限，根本的解法是默认启用 AppContainer 路径（SBX-02 的长期方向）。建议: 至少把 `find` 的 `-delete` / `-exec` 与 `[IO.File]`、`Export-`、`Set-ItemProperty` 补进解析，并在界面上标注"未启用 OS 隔离"（第 38 项）。
36. **`linux_allow_landlock_fallback` 并不控制是否退到 Landlock。** [`executor.rs`](../../../crates/slab-linux-sandbox/src/executor.rs) 的 `select_executor_with`: 只要 bwrap 不可用而内核的 Landlock ABI 存在，就选 Landlock 回退，不看这个开关; 开关只在 bwrap 与 Landlock 都不可用时决定报"降级（要求设置）"还是"不支持"。`slab-linux-sandbox` 的 README 写的是"filesystem fallback only when `bwrap` is unavailable, gated by `linux_allow_landlock_fallback`"。以代码为准时，关掉开关的用户仍然得到 Landlock 沙盒，而它的隔离比 bwrap 弱（受保护目录保护不了，见 SBX-03）。只读了代码，没有改（不在这一批的范围里）。建议: 让开关真的控制回退，或者改 README 与设置项的说明。验证（需要 Linux）: 开关为 `false`、`PATH` 上没有 bwrap 时构造驱动，看 `setup_kind` 是不是 `BwrapLandlock`。
37. **Windows 提权路径在所有基线下断网，FullAccess 也在内（这一批按用户的决定没有动）。** 事实: 提权沙盒的网络由两层控制——子进程是没有 `internetClient` 能力的 AppContainer，加上守护进程全局安装、按包 SID 过滤的 WFP 过滤器（[`wfp.rs`](../../../crates/slab-windows-sandbox/src/wfp.rs)）; `SpawnRequest.network_blocked` 与 `PrepareContext.network_blocked` 一路传到守护进程，但守护进程不读。SBX-05 让 FullAccess 放行网络之后，其余路径跟着放行，只有这一条仍然离线（它的能力快照照实上报"网络由 OS 强制"）。用户的决定: 这一批不动，文档写明（`slab-windows-sandbox` 与 `slab-sandboxing` 的 README 已写）。要做的时候两层必须一起改: 按 `network_blocked` 决定装不装 WFP 过滤器，并给放行网络的子进程加上 `internetClient` 能力。验证（需要管理员终端）: FullAccess 加 `windows_setup_required`，在沙盒里 `curl` 一个地址。
38. **界面与审批卡片不标注"未启用 OS 隔离"（取舍 J: 这一批不做）。** 事实: Windows 默认配置（Job-Only）与 macOS 关掉 `sandbox-exec` 时，命令只受词法门禁约束; 审计时全仓库没有代码读 `filesystem_isolation` / `network_isolation` 来提示用户，设置页也没有沙盒状态的文案（这一轮没有再核对界面）。SBX-02 的修复让词法门禁在这两条路径上严格了很多，但"这里没有 OS 隔离"仍然只有 README 在说。建议: 在审批卡片与设置页按能力快照显示一行状态。
39. **沙盒 e2e 的等待条件在模型回空消息时等到超时。** 事实: `waitForToolExecution`（[`assistant-ui.ts`](../../../packages/slab-desktop/tests/e2e/support/assistant-ui.ts)）要求工具调用之后有一条非空的最终助手消息、线程状态为 `completed` 才返回。这一轮做基线时，第三个用例（curl 被门禁拒绝）的服务端行为符合预期，但本地模型（Qwen3.5-9B）在工具失败之后回了一条内容为空的消息，用例于是一直轮询; 这次运行在第三个用例的工具执行之后约 8 分钟被我停掉，证据是服务端日志与会话快照。第三个用例已按新行为改写成工具执行成功的命令（`3a524bd0`），改写后三个用例都过，所以眼下不再触发; 别的"工具失败之后"的用例仍可能遇到。没有核实: 模型回空消息是偶发，还是与工具失败的提示有关。建议: 工具调用之后只有空消息时由测试侧再发一句追问，或把"工具已执行"单独作为返回条件。

**批次 3 修复过程中新增的待确认项（2026-12-06）:**

40. **压力驱逐选出候选之后不再复核引用计数。** 事实: [`model_auto_unload.rs`](../../../crates/slab-app-core/src/model_auto_unload.rs) 的 `select_pressure_eviction_candidate` 在锁里按 `active_refs == 0` 等条件选出要驱逐的后端，随后 `unload_for_pressure` 直接下发卸载，中间既不复核 `active_refs`，也不进入 [RUN-14](#run-14) 修复时加的"卸载中"状态——批次 3 只给空闲卸载加了这道复核。一个恰好在这段时间里拿到引用的请求，会在模型被驱逐之后到达运行时。只读了代码，没有构造。建议: 与空闲卸载一样，进入卸载前在同一把锁里复核并进入"卸载中"。验证: 用测试基座把压力驱逐卡在选出候选之后，此时放一个请求进来，看它是否以 `ModelNotLoaded` 失败。
41. **显式加载进行中，之前排下的空闲计时器到点可能会把刚加载的模型卸掉。** 事实: 自动卸载开着时，上一个模型释放引用时排下的空闲计时器带着当时的 `idle_seq`; 显式加载（`load_explicit`）期间后端的状态仍是旧模型的（常驻标记与回放计划要到加载成功后的 `notify_model_loaded` 才更新），也没有"正在加载"的标记。一个在这段时间里到点的旧计时器，在 `begin_unload` 里看到的是 `active_refs == 0` 且序号未变，于是进入"卸载中"并下发卸载; 卸载要等加载放掉管理写锁，之后卸掉的就是刚加载的模型。只读了代码，没有复现; 加载结束时会推进序号，所以只有恰好在一次显式加载进行中到点的计时器才会出事。建议: 显式加载期间同样标记后端（或让 `begin_unload` 检查加载锁是否被持有）。验证: 开着自动卸载，用测试基座让一次显式加载卡在运行时里，把旧的空闲计时器推到点，看加载结束后模型是否仍在。
42. **fuel 只数指令条数，不数每条指令的开销（[RUN-16](#run-16) 的边界）。** 事实: minijinja 的 `fuel` 每执行一条指令扣 1，指令本身的代价不计。一个在有界循环里重复昂贵操作（例如反复拼接不断增长的字符串）的模板，指令数可以在预算之内而渲染仍然很慢。没有构造出来，也没有实测。建议: 需要的话把渲染放进带超时的阻塞任务（RUN-16 的"修复方向"里有这一句，这一轮按取舍 Q 只做了预算）。验证: 写一个循环一千次、每次都拼接整段历史的模板，量渲染时间。
43. **量化结果被判反了: 成功报成失败，失败会被报成成功。** 事实: [`crates/slab-llama/src/quantize.rs`](../../../crates/slab-llama/src/quantize.rs) 的 `model_quantize` 把 `llama_model_quantize` 的返回值当作"处理了的层数"，0 当作失败（`LlamaError::QuantizeFailed`）; 而随附的 llama.cpp（b10159）里这个函数成功返回 0、失败返回 1（`vendor/llama/include/llama.h:654` 的注释写着 "Returns 0 on success"）。**实测**（真实构建的 `slab-server`，修复前后两个构建都一样）: 经 `POST /v1/models/quantize` 把 Qwen2.5-0.5B-Instruct-Q8_0 量化成 Q4_K_M，运行时日志里 290 个张量全部处理、输出文件完整写出（797,703,744 字节，能正常加载并对答），任务却是 `failed`，错误是 "Failed to quantize … -> …"。反过来的那一半是读代码得出的、没有构造: 真正失败时返回 1，会被当成 `layers_processed: 1` 的成功。另外任务错误里看不到 llama.cpp 自己的日志（例如磁盘空间不足的原因）。建议: 按头文件核对返回值的含义，成功判 0; 把 llama 的日志带进任务的错误信息。验证: 把输出路径指向一个没有写权限的目录，看任务是报失败还是报成功。**已处理（2026-12-06，`c1afb05f`，后续 `dfb3aa19`）:** `model_quantize` 改为返回 `Result`，按头文件的含义把 0 当成功、非 0 当失败（`LlamaError::QuantizeFailed { log }`）; `log` 是调用期间 llama.cpp 在同一线程上打的 warn / error 行（[`logging.rs`](../../../crates/slab-llama/src/logging.rs) 的 `collect_native_warnings`）。原先被当作"处理了的层数"返回的状态码没有别的用处，沿链去掉了: 运行时的量化应答、IPC 的 `QuantizeModelResponse`（字段号已 `reserved`）与任务结果 `QuantizeTaskResult` 都只剩 `output_path`;REST 的形状没有变。回归测试（都在真实的 llama.cpp 上跑，`cargo test -p slab-llama --features live --test live live_quantize -- --ignored`）: 新增 `live_quantize_failure_is_reported`（输入不存在时必须失败、错误里要有 llama.cpp 的原因、不产生输出文件），`live_quantize_roundtrip` 改成不再加载模型、成功时必须成功; 另有 `collect_native_warnings` 的单测。修改前的失败: 前一条 "quantizing a file that does not exist must fail: 1"（失败的量化被报成 `Ok(1)`），后一条 "model_quantize should succeed: QuantizeFailed"; 单测那一条只到编译失败（新函数）。运行时对照（真实构建的 `slab-server`，修复前 `44e2819d`、修复后 `c3f2e492` 与最终代码）: 量化成功时修复前任务 `failed`、输出文件却完整（797,703,744 字节），修复后 `succeeded`; 输入是截断的 GGUF 时修复前任务 `succeeded`、没有输出文件（207 毫秒），修复后 `failed`，错误是 "… Failed to quantize <输入> -> <输出>: llama model quantization failed: llama_model_quantize: failed to quantize: tensor 'blk.18.ffn_up.weight' data is not within the file bounds, model is corrupted or incomplete"，同样没有输出文件（207 毫秒）。**后续 `dfb3aa19`（收尾时发现）:** 新加的那条 live 测试单独跑是过的，排在别的 live 测试后面跑却报 "llama.cpp logged no reason"。原因是 llama.cpp 的日志回调是动态库里的全局变量，而 slab-llama 只在进程里装一次日志钩子（`Once`）; 每个 live 测试各自加载这个库、结束时又卸载，库被重新加载后回调恢复成默认的 stderr 输出，钩子不再装。改成每次加载库都装一遍（[`logging.rs`](../../../crates/slab-llama/src/logging.rs) 的 `install_logging_hooks`）。运行时进程只建一次引擎、库不卸载，所以生产不受影响; 这条测试现在在整套 live 测试里串行跑也通过。没有验证到的: 磁盘空间不足、输出目录没有写权限这类失败时的日志文本（只看到文件损坏这一种）; 其余要加载模型的 live 测试仍然失败（第 47 项）。
44. **`/v1/chat/completions` 对本地模型既不加载请求的那个模型，也不核对后端上加载的是不是它。** 事实: 请求路径只按请求里的 `model` 渲染提示词，然后发给该后端上当前加载的模型; 什么都没加载时返回 500 `runtime_model_not_loaded`，加载着别的模型时照常返回 200，由那个模型作答。**实测**（真实构建的 `slab-server`，两个构建都一样）: X 已加载时请求从未加载过的 Y（"What is 2 + 2?"），219 毫秒后返回 200，应答来自 X，Y 的状态仍是未加载; [RUN-06](#run-06) 里加载失败之后用 X 发请求，修复后状态已经复位成未加载，但经这个接口仍然是 500——它不走自动重载。助手路径（harness 的 `turn/start`）没有这个问题: 那里有 `ensure_turn_model_loaded`。建议: 这个接口在模型未加载时走与助手相同的加载路径，或者在后端上加载的不是请求的模型时返回明确的错误。验证: 加载 X 后用 Y 的 id 发一个两个模型会答得不一样的问题。**已处理（2026-12-06，`499c2881`）:** 按建议的前一种做法实现: 本地聊天路径的两段公共代码（聊天补全与 `/responses` 单轮路径共用的 `build_local_runtime_request`，以及补全用的 `create_text_completion`）在渲染提示词之后、发给运行时之前调用 [`model/runtime.rs`](../../../crates/slab-app-core/src/domain/services/model/runtime.rs) 的 `ensure_local_chat_model_loaded`: 请求的模型不在这个后端上时，走与 `POST /v1/models/load` 相同的显式加载，加载后核对落的是不是请求所用的后端。回归测试（`chat/mod.rs`）: `local_chat_loads_the_model_it_names_before_generating`、`local_chat_refuses_a_model_that_is_not_downloaded`、`local_chat_does_not_switch_models_over_a_running_request`，修改前的失败都是行为层面的: 没有任何加载就发出了请求; 未下载的模型以一条空流应答而不是报错; 后端忙时为另一个模型切换的请求照常成功。运行时对照（真实构建的 `slab-server`，修复前 `44e2819d`、修复后 `c3f2e492` 与最终代码; X 是 Q8 的 0.5B，Y 是它的 Q4 副本）: 什么都没加载时请求 X——修复前 500 `runtime_model_not_loaded`（14 毫秒），修复后 200（约 1.5 秒，含加载），之后 X 是已加载; X 已加载时用 Y 的 id 请求——修复前 190 毫秒返回 200、由 X 作答、Y 仍是未加载，修复后 200（约 1 秒）、由 Y 作答，之后 Y 已加载、X 未加载; X 正在生成 900 个 token 的长回答时请求 Y——修复前 274 毫秒返回 200、由 X 作答，修复后 409 `conflict`（"model backend 'ggml.llama' is busy with 1 active inference request(s)"），X 的流完整结束。**按字面实现带来的副作用（请确认）:** ① 本地聊天路径的所有调用方都会这样——REST 的聊天与补全、助手一轮里的模型调用、压缩摘要、记忆服务; 模型没加载时请求要等加载完（0.5B 约 1.5 秒，大模型会久得多），以前是立刻 500。② 请求另一个模型会把后端上已有的模型换掉。③ 后端正忙时请求另一个模型得到 409，以前是由已加载的模型作答。④ 模型没有下载时得到 400（提示先下载），推理请求不会触发下载。⑤ 模型包把模型加载到与请求不同的后端上时得到 500（只读代码，没有构造）。顺带: 三条压缩测试以前能过只是因为聊天路径不检查模型，现在夹具里要先放一个常驻模型（`resident_window`）。没有验证到的: `/responses` 的单轮路径只在 e2e 里走过（`assistant.test.ts` 的界面用例），`/v1/completions` 没有单独在真实构建上跑（与聊天共用同一段代码，只有单元测试）; 大模型加载期间的界面表现没有看。
45. **harness WebSocket 接受不存在的会话 id: 第一轮能跑但不落库，之后每一轮都报 "agent thread not found"。** 事实: `/v1/agents/harness?session=<id>` 不校验会话是否存在; 线程表的 `session_id` 有外键，线程快照写入时失败（服务端日志里是 `slab_agent::thread: failed to persist thread snapshot … FOREIGN KEY constraint failed`，只有一条 ERROR），而回合照常在内存里跑完。**实测**（真实构建的 `slab-server`，两个构建都一样）: 用一个没建过的会话 id 连接，`thread/start` 与第一轮 `turn/start` 都成功、回答正常; 之后同一线程的 `turn/start` 都以 "not found: agent thread not found: <id>" 结束。官方客户端都先经 `POST /v1/sessions` 建会话，所以日常用不到; 写脚本或第三方客户端时容易踩，而且第一轮看起来完全正常。建议: 连接时校验会话存在（不存在就拒绝升级），或者在这条路径上自动建会话行。验证: 见上面的步骤。**已处理（2026-12-06，`a5e8eaba`，后续 `9d267b59`）:** 按建议的前一种做法实现: `agent_harness` 在升级之前先问 app-core 这个会话在不在（`SessionService::session_exists`），不在就返回 404 "session '<id>' not found"; OpenAPI 文档里加了这个 404，所以跑了 `bun run gen:api`（只提交了 `packages/api/src/v1.d.ts` 里这个响应与 Python 客户端的 `agent_harness.py`，见第 48 项）。回归测试: `harness_upgrade_for_a_session_that_does_not_exist_is_refused`，修改前的失败是 "left: 426 right: 404"（不存在的会话也走到了升级那一步）; 另外两个带令牌的 WebSocket 测试（Rust）改成用一个真实存在的会话。**后续 `9d267b59`（收尾时发现）:** 这条改动把 `bun run test:server` 里的三条冒烟测试打红了（期望 101、得到 404）——它们用编造的会话 id 打开 harness 套接字来验证令牌与来源闸门。提交第 45 项时我只跑了 `slab-server` 的 Rust 测试，没有跑这套 TS 冒烟测试。改成握手之前先经 `POST /v1/sessions` 建会话（[`shared.ts`](../../../bin/slab-server/tests/smoke/server-api/shared.ts) 的 `createSmokeSession`），`test:server` 回到基线的 1 个失败。e2e（`bun run test:e2e:core`）在最终代码上 14 个全过，界面发起的 harness 连接照常建立。运行时对照（真实构建的 `slab-server`，修复前 `44e2819d`、修复后 `c3f2e492` 与最终代码）: 用 `?session=no-such-session` 连接——修复前握手成功（101），第一轮照常回答（1503 毫秒），第二轮 "not found: agent thread not found: …"; 修复后握手 404，应答是 `{"code":4004, …, "message":"session 'no-such-session' not found"}`。不带 `?session=`——修复前 101，修复后 404 "session 'assistant-default' not found"。先 `POST /v1/sessions` 建过的会话两边都是 101。**按字面实现带来的副作用（请确认）:** ① 浏览器与 Flutter 的 WebSocket 接口拿不到 404 的应答体，客户端只看到握手失败，看不到原因。② 不带 `?session=` 的连接也被拒绝（以前落到默认的 `assistant-default`）。③ 会话在别处被删掉之后，拿着旧会话 id 的客户端连不上; 移动端的重连循环按代码会以最长 30 秒的间隔一直重试（[`harness_client.dart`](../../../flutter/slab-mobile/lib/data/harness/harness_client.dart) 的 `_scheduleReconnect`），没有在真机上看过。④ 第三方客户端与脚本必须先建会话。官方的桌面端、移动端与 e2e 基座都先建会话（读代码确认: `use-assistant-sessions.ts`、`use-assistant-new-chat.tsx`、`e2e-runtime.ts` 的 `createSession`）。建议里的后一种做法（连接时自动建会话行）没有做: 它不会打破现有客户端，但编造的会话 id 会在会话列表里留下会话、别处删掉的会话会被重连复活。没有验证到的: 界面上的表现没有看; 同样不校验会话的 `/v1/agents/responses` 没有动（第 50 项）。
46. **上下文长度小于助手提示词时，第一轮以一条读不懂的错误失败。** 事实: 助手一轮的提示词（系统提示加工具定义）在这个 0.5B 模型的分词下约 8.1k token; `llama.context_length` 设成 4096 时提示词被照常处理，把整个上下文占满，生成一开始就失败。**实测**（真实构建的 `slab-server`，两个构建都一样）: 错误是 "llm error: runtime failure: result decode failed for 'ggml_llama': context capacity exceeded: needed 512 tokens, 4096 already in cache, context_length=4096"，`turn/completed` 的状态是 interrupted、`error` 为空，错误只在另一条 `error` 通知里。e2e 基座把上下文钉在 16384 就是为了绕开它（`e2e-runtime.ts` 里的注释）。这是配置问题而不是逻辑错误，记在这里是因为错误信息让人以为对话太长，而实际上一个字还没发。建议: 提示词本身放不下时给出明确的错误（上下文长度小于系统提示），或者在加载模型时按模型的分词核对。验证: `llama.context_length` 设 4096，加载一个本地模型后在助手里发一句话。**已处理（2026-12-06，`c3f2e492`）:** 按建议的前一种做法实现: 推理循环在喂提示词时发现剩下的窗口放不下待喂的 token，就立刻让这条会话的流以 `LlamaError::PromptExceedsContext` 结束（[`runtime.rs`](../../../crates/slab-llama/src/runtime.rs)），不再继续喂到解码失败; 错误是 "the prompt has 7168 tokens but the model's context window holds only 4096; load the model with a larger context or shorten the prompt"（数字随请求而变，提示词的 token 数是整条提示词的——这个场景里助手一轮的第一次模型调用两次运行实测是 7168 与 7170 个 token，原先估的约 8.1k 偏大）。agent 那一侧没有改代码: 新措辞里有 "context window"，`classify_llm_error` 本来就认得，所以这种失败现在走"溢出后强制压缩一次再重试"的恢复路径; 只加了一条测试把这一点钉住。回归测试: `prompt_exceeds_context_reports_the_whole_prompt`（修改前只到编译失败，新的错误变体还不存在）与 `classify_llm_error_recognises_the_local_runtime_overflow`（修改前的失败: 旧的措辞 "context capacity exceeded: needed 512 tokens, 4096 already in cache, context_length=4096" 被归成普通的 `Llm` 错误，不触发压缩）。运行时对照（真实构建的 `slab-server`，修复前 `44e2819d`、修复后 `c3f2e492` 与最终代码; `llama.context_length` 设 4096，在助手里发第一句话）: 修复前 `error` 通知是 "llm error: runtime failure: result decode failed for 'ggml_llama': context capacity exceeded: needed 512 tokens, 4096 already in cache, context_length=4096"（806 毫秒）; 修复后是 "llm context length exceeded: runtime failure: result decode failed for 'ggml_llama': the prompt has 7168 tokens but the model's context window holds only 4096; load the model with a larger context or shorten the prompt"（839 毫秒），服务端日志里多出 "context overflow; forcing compaction then retrying (once per run)" 与 "forced compaction did not replace the message set; failing turn"——压缩没有东西可压，这一轮不再发第二次模型调用就结束。保持原样、没有改的: `turn/completed` 的状态仍是 interrupted、`error` 仍为空，错误只在另一条 `error` 通知里; 运行时错误外层的 "runtime failure: result decode failed for 'ggml_llama'" 是 IPC 层的通用前缀。**按字面实现带来的副作用:** 这种失败现在会先尝试一次强制压缩; 系统提示本身就超限时多花几十毫秒。历史里有东西可压时会先压缩再重试——这是已有的溢出恢复路径，本轮没有单独验证这一半。没有做的: 加载模型时按模型的分词核对（建议里的后一种）; 生成到一半把上下文用完的情形与以前一样（截断着正常结束）。没有验证到的: 只有 0.5B 这一个模型、4096 这一个上下文长度。

**批次 3 后续修复过程中新增的待确认项（2026-12-06）:**

47. **`crates/slab-llama` 的 live 测试套件在这台机器上跑不绿: 要加载模型的四条都失败，并行跑时还有夹具下载冲突。** 事实: [`tests/live.rs`](../../../crates/slab-llama/tests/live.rs) 的 `load_fixture` 只调用 `Llama::new` 与 `backend_init`，不加载 ggml 的后端库; 随附的 ggml 把各后端拆成了单独的动态库（`ggml-cpu-*.dll`、`ggml-cuda.dll` 等），要经 `ggml_backend_load_all_from_path` 注册——运行时是这么做的（[`crates/slab-ggml/src/lib.rs`](../../../crates/slab-ggml/src/lib.rs) 的 `from_dir_and_load_backends`），测试进程没有。**复现过**（`cargo test -p slab-llama --features live --test live -- --ignored --test-threads=1`）: `live_apply_chat_template_and_builtins`、`live_chat_template_from_gguf`、`live_incremental_prefill_skips_refill`、`live_kv_state_and_perf_after_prefill` 四条都在 "load fixture model" 这一步 `ModelLoadFailed`（llama.cpp 自己的提示是 "no backends are loaded. hint: use ggml_backend_load() or ggml_backend_load_all()"），同一个文件经真实的 `slab-server` 能加载; 两条量化测试通过（第 43 项已改成不加载模型）。不带 `--test-threads=1` 时另有四条在更早的一步失败: 夹具经 hf-hub 下载时 "另一个程序正在使用此文件 (os error 32)"——各测试线程同时去拿同一个缓存文件。另外，跑这些测试会把官方的 Qwen2.5-0.5B-Instruct-GGUF 夹具（约 938 MB）下载进全局的 HF 缓存。这一轮没有修。建议: live 测试的公共初始化里加载后端库，夹具下载只做一次。
48. **`bun run gen:api` 的输出与仓库里的文件不一致，不能整目录提交。** 事实（这一轮为第 45 项跑过一次）: 它改写了 Python SDK 的 212 个文件（手工重构 `2fba7734` 之后生成器的输出与仓库不一致，例如 `typing.Self` 与 `typing_extensions.Self`），另把 `packages/api/src/v1.d.ts` 里 `RolloutTimelineResponse.turn_prompts` 的描述改成另一个样子——这一处与本轮的改动无关，是 Rust 侧的文档注释自 `225a9aa7` 之后变了而生成文件没有跟上。处理: 还原了 Python 目录，只重新应用 `agent_harness.py` 一处; `v1.d.ts` 里无关的那一块手工改回。没有查: 212 个文件里除 `Self` 之外还有没有别的差异; CI 里有没有"生成之后工作区必须干净"这样的检查。建议: 择机把生成器的输出整体提交一次，之后在 CI 里加一步这样的检查。
49. **agent 认不出运行时的另一句溢出消息，另有一句标记没有来源。** 事实（只读了代码）: [`crates/slab-agent/src/error.rs`](../../../crates/slab-agent/src/error.rs) 的 `CONTEXT_MARKERS` 里有 "request exceeds the available context"，注释写的是 local ggml/llama，全仓库没有代码生成这句话（只在它自己的测试里出现）; 运行时在找不到 KV 槽位时说的是 "llama decode could not find a KV slot for the current batch (context_length=…)"（[`runtime.rs`](../../../crates/slab-llama/src/runtime.rs)），不含任何一个标记，会被归成普通的 `Llm` 错误，不触发压缩。这一句在什么条件下出现没有构造过（多个会话共用上下文、总量超限时可能，见 [RUN-09](#run-09)）。建议: 核对后删掉没有来源的标记，给 KV 槽位那一句补上标记。验证: 把这句话交给 `classify_llm_error`。
50. **`/v1/agents/responses` 同样不校验会话 id。** 事实（只读了代码，没有运行）: [`handler.rs`](../../../bin/slab-server/src/api/v1/agent/handler.rs) 的 `AgentResponsesQuery::session_id` 也是取 `?session=`、没有就落到 `assistant-default`，GET 的 WebSocket 与 POST 两条路径都不问会话在不在; 新线程落库时（[`single_shot.rs`](../../../crates/slab-app-core/src/domain/services/agent/response/single_shot.rs) 的 `persist_input`）`upsert_thread` 带着 `?`，按第 45 项里看到的外键约束，请求会以落库错误失败（错误码没有看）。与第 45 项是同一类问题，这一轮按范围只改了 harness。建议: 与 harness 一样在入口返回 404。验证: 不建会话，直接 `POST /v1/agents/responses?session=no-such-session`。

**批次 4 修复过程中新增的待确认项（2026-12-07）:**

51. **快照落盘是"发完就走"的: 应答返回时文件可能还没写完，同一会话紧挨着的两轮会让两次落盘交叠。** 事实: [`engine.rs`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs) 的 `persist_disk_session` 用 `spawn_blocking` 写盘，不等待就返回。**实测**（真实构建，修复前后两个构建都一样）: 上下文 16384 下一个约 8900 个 token 的会话，非流式请求返回之后立刻去看磁盘，会话目录已经建好，整个 kv-cache 目录算下来却是 0 字节、`sidecar.json` 读不到（109 MB 的快照要再过一会儿才落完），下一个会话的那一轮返回时磁盘上也只多了前一个会话的那一份; 流式的 `Done` 发出之后立刻去看，`sidecar.json` 同样读不到。读代码推断、没有构造的部分: 客户端紧接着发下一轮时，上一轮的写入可能还在进行，两次保存写的是同一个 `snapshot.bin.tmp`，先后顺序不定，磁盘上可能留下坏的一对（恢复失败，走 RUN-08 的路径删掉重填）或者 `snapshot.bin` 与 `sidecar.json` 来自不同轮的一对（`n_past` 与实际状态对不上，这一种会静默加载）。进程在一轮结束后立刻退出时，这一轮的快照会丢（只是缓存未命中）。这一批没有改。建议: 同一会话的保存串行（等上一次写完），或者把两个文件写进临时目录再整体改名。验证: 用 9B（快照约 300 MB）连发两轮只回答一个 token 的请求，然后核对磁盘上那一对的 `n_past` 与状态大小。
52. **快照恢复不经过共享容量检查，被占时会把一份好的磁盘快照当成坏的删掉。** 事实: [`runtime.rs`](../../../crates/slab-llama/src/runtime.rs) 的 `CreateSession` 带快照时直接 `state_seq_set_data`，RUN-09 的共享检查只管喂提示词与逐个 token 的两处。**复现**（真实构建，最终代码，上下文 1024）: 会话 B 单独跑一轮（708 个 token，快照 716 个格子、8.8 MB 落盘），会话 A（702 个 token 的提示词，不带会话 id）正在生成时再请求 B 的下一轮——运行时日志是 "state_read_meta: failed to find 716 available cells in kv cache"、"state_seq_set_data: error loading state"、WARN "kv-cache snapshot does not fit the current context; recreating the session"，请求返回之后 B 的快照目录没有了; 随后整段重填被新检查拦下，B 报 RUN-09 的新文案，A 正常跑完。修复前同一个场景是: 先发出的压缩摘要请求（见第 53 项）整批 decode 失败，A 被一起打死，A 的格子释放之后 B 的恢复反而成功了。这一条在 RUN-09 的取舍 E 之外，没有改。建议: 恢复之前按共享记账判断，放不下时返回一个"现在没有空间"的错误，保留磁盘快照（RUN-08 已经区分了"快照坏"与"这次起不来"）。
53. **压缩摘要请求自己占上下文，压缩预算也不按并发分摊（取舍 G）。** 事实: [`compact.rs`](../../../crates/slab-app-core/src/domain/services/agent/compact.rs) 的预算只看单个线程与 `n_ctx`，没有并发输入。**实测**（真实构建，上下文 1024，与第 52 项同一次运行）: B 的第二轮请求到达后，app-core 先发了一个不带会话 id 的非流式压缩摘要请求（整段对话，约 733 个 token），它自己要占满一大段上下文。修复前它的第一批 512 个 token 放不下，整批 decode 失败，另一个会话 A 被一起打死，摘要请求自己失败后退回裁剪; 修复后它当场被新检查拦下（只有它自己失败），同样退回裁剪，A 照常跑完。也就是说: 小上下文下并发时，后到的线程会先被裁掉一段历史再发出去，裁多少与别的会话占了多少无关。这一批按取舍 G 没有改。建议: 预算里减去同一上下文上其他会话的占用，或者摘要请求走压缩后的小提示词。
54. **删除模型或会话时不清理 KV 缓存（取舍 J）。** 事实（只读了代码）: [`catalog.rs`](../../../crates/slab-app-core/src/domain/services/model/catalog.rs) 的 `delete_model`、[`session.rs`](../../../crates/slab-app-core/src/domain/services/session.rs) 的 `delete_session`、线程的归档（`thread/archive`，是软删除，`AgentStorePort` 没有 `delete_thread`）都没有清理 KV 缓存的入口; 运行时协议 `GgmlLlamaService` 里也没有按会话清理的路由。批次 4 之后上限是唯一的边界: 一个换过几次上下文长度的模型，旧指纹下的快照会一直留到被字节上限挤出去; 删掉的会话，它的快照同样留到那时。建议: 删除会话时经运行时协议清掉对应会话，删除模型时清掉它的指纹目录。验证: 删一个跑过长对话的会话，看 kv-cache 下对应的目录还在不在。
55. **测试与 e2e 把 KV 快照写进真实的 app home，新的磁盘上限第一次生效时会清掉用户已有的快照。** 事实: `slab-server` 启动托管运行时时不传 `--kv-cache-dir`（[`launch.rs`](../../../crates/slab-config/src/launch.rs)），运行时的默认值是 `<app home>/sessions/kv-cache`（[`app_home.rs`](../../../crates/slab-utils/src/app_home.rs)，Windows 上由已知文件夹 API 解析，不看 `APPDATA` 环境变量），e2e 基座只把会话、设置与数据库指到临时目录。**实测**: 这台机器上那个目录里有 55 份快照、12.64 GiB、8 个指纹——0.5B 的约 12.3 KB/token（线程 7.2k–9.9k token，88–122 MB 一份），9B 的约 39 KB/token（290–350 MB 一份）。按目录的修改时间: 7 份是 7 月 30 日的（9B，1.96 GiB），16 份是 10 月 5 日到 11 月 28 日的（9B，4.66 GiB），其余 32 份是 12 月 6–7 日的（9B 16 份、4.66 GiB; 0.5B 16 份、约 1.4 GiB）; 有两个指纹各正好 16 份，像是 e2e 每次跑满了个数上限留下的。合入批次 4 之后第一次真正使用时，8 GiB 的上限会把最旧的删到上限以内——这台机器上先删 7 月 30 日那 7 份，再删 10–11 月那 16 份里的一部分（合计约 4.7 GiB）。这一轮做收尾验证与 e2e 时把这个目录临时改名挪开，跑完原样改回（改回之后清点与挪开之前一致），里面没有动，两个测试写出来的 6 份快照（1.74 GiB）没有并回去; 真实构建上的对照都由脚本给运行时传 `--kv-cache-dir`、指向临时目录。建议: 照 `SLAB_GLOBAL_SESSIONS_DIR` 的先例给这个目录一个覆盖入口，让 e2e 基座与 `test:server` 把它指到临时目录; 现有的 55 份要不要先清、由谁清，留给用户。
56. **mtmd 预填不经过容量检查。** 事实（只读了代码，这台机器没有多模态模型）: [`engine.rs`](../../../bin/slab-runtime/src/infra/backends/ggml/llama/engine.rs) 的 `prefill_multimodal` 经 `run_with_context` 直接解码，不进入 `run_inference_step` 的批次与容量检查，只在结束后把 `n_past` 写回。上下文被别的会话占着时，这一次解码在 mtmd 内部失败，只有这一个会话报错（比 RUN-09 修复前的整批失败小）; 失败之后会话里可能留着已经解码的一半。建议: 预填之前按 `SharedContext` 记账判断。验证: 需要带 mmproj 的模型。

**批次 5 修复过程中新增的待确认项（2026-12-13）:**

57. **切换工作区之后，记忆的项目目录、线程上下文里写的工作区与记忆的文件工具不跟着换（与 [POL-01](#pol-01)、[SVC-02](#svc-02) 同一个根因: 取的是启动时定下、之后不变的配置）。** 事实（只读了代码，没有运行）: 有三处仍然按 `workspace_root_from_config_explicit(config)` 取根，而界面切换工作区只改 AppState 里的那把锁与 agent 的工具注册。① [`memory.rs:104-105`](../../../crates/slab-app-core/src/infra/agent/memory.rs#L104-L105) 的 `current_workspace_root`——记忆读写用的项目目录键; 注释写的是"Live workspace root（每次使用时重读）"，实际重读的是静态配置。② [`context.rs:247`](../../../crates/slab-app-core/src/infra/agent/context.rs#L247) 的 `AppContextSources::workspace_root`——线程上下文里告诉模型的工作区。③ [`runtime.rs:151-153`](../../../crates/slab-app-core/src/infra/agent/runtime.rs#L151-L153) 的 `refresh_memory_tools`: `refresh_workspace_tools` 打开或关闭工作区时把记忆的文件工具按新根重新注册（走的是 `refresh_memory_tools_at`），但之后任何一次 `reload()`（保存设置、插件变化）又按启动时的根把它们注册回去。后果: 带目录参数启动（启动根是 A）之后从界面切到 B，记忆的读写仍记在 A 的项目下，新线程的上下文里写的工作区仍是 A，切到 B 之后只要重新加载一次，记忆的文件工具也回到 A; 不带目录启动时启动根是 `None`，记忆一律落在 `_global` 项目库，打开工作区之后也一样。POL-01 修的时候只换了策略规则，这三处没有动。建议: 让它们取当前打开的工作区（与 `refresh_workspace_tools` 拿到的根是同一个来源），`reload()` 里那一处改成沿用最近一次切换的根。验证: 带目录参数启动、打开 A，让 agent 记一条项目记忆，切到 B 再记一条，看两条各落在哪个项目目录; 切到 B 之后保存一次设置，再看记忆的文件工具指向哪个根。
58. **`RuleStore::load` 在生产里没有调用方; "规则文件 → 工作区路径"的数据库映射只写不读。** 事实（只读了代码）: 生产里用的是 `DbRuleStore`（[`exec_policy.rs:33`](../../../crates/slab-app-core/src/infra/agent/exec_policy.rs#L33)），它的 `load`（按根读规则集）转给文件版，整个 workspace 里没有任何调用方; [`exec_rule.rs`](../../../crates/slab-app-core/src/infra/db/repository/exec_rule.rs) 的 `resolve_workspace`（按规则文件名反查工作区路径）也只有测试在调，而 `remember_workspace`（写入）在每次"仅在此工作区"批准时都会调。规则文件一直是按根的哈希直接读的（启动时如此，POL-01 之后切换时也如此: `load_rule_partitions`），不经过存储层，所以这张映射表与 `load` 现在没有任何效果——规则文件被挪了位置、或工作区目录改名之后，没有任何路径会经这张表把旧规则找回来。这不是缺陷，是两段没有接线的代码; 记在这里免得下一轮再读一遍。建议: 删掉 `load` 与 `resolve_workspace`，或者让规则读取经过存储层（那样才有机会做"工作区搬家后规则跟着走"）。
59. **桌面宿主读管理令牌的文件在启动时冻结: 服务端换了覆盖层之后，宿主与服务端读的不是同一份设置。** 事实（只读了代码，没有在真实的桌面应用里跑）: [`setup/admin_token.rs:16-38`](../../../bin/slab-app/src-tauri/src/setup/admin_token.rs#L16-L38) 的 `ServerSettings` 在启动时从 sidecar 配置里记下全局文件与启动时那个覆盖层的路径，之后每次请求都按这两份文件"覆盖层优先"地读 `server.admin.token`。SVC-02 之后服务端打开别的工作区会跟着换覆盖层，宿主这一边不换。后果: 覆盖层模式下在界面里切到工作区 B 之后，在设置页把令牌改掉——写进的是 B 的文件，服务端立刻按新令牌鉴权，宿主自己发的请求（插件 RPC 与事件的 WebSocket、诊断导出）仍拿启动时那两份文件里的旧令牌，得到 401，直到重启应用; B 的文件里本来就有另一个令牌（或 A 里没有）时同理，不需要用户改任何东西。修 SVC-02 之前两边读的文件是一致的，这是按取舍 D 字面实现带来的一处不一致，修 SVC-02 时已经知道、如实记下。建议: 宿主每次读令牌时先问服务端当前的覆盖层（`GET /v1/workspace` 的 `settingsOverlayPath` 已经报了它），或者把令牌固定放在全局文件里。验证: 带目录参数启动桌面应用，打开 A 之后切到 B，在设置页改令牌，看插件面板与诊断导出是否开始 401。
60. **`secret_port.rs` 只接了一半; 宿主的 `bootstrap_slab_directory` 命令没有调用者（CFG-02 的备选修法依赖前者）。** 事实（只读了代码）: 更正一条线索——[`crates/slab-config/src/secret_port.rs`](../../../crates/slab-config/src/secret_port.rs) 不是"没有任何调用方": 它的 `EnvSecretAdapter` 在 [`web_search.rs:567`](../../../crates/slab-agent-tools/src/web_search.rs#L567) 与 [`slab-cloud-provider/src/provider.rs:19`](../../../crates/slab-cloud-provider/src/provider.rs#L19) 被用来解析 `secret://env/<VAR>` 句柄，但只有这两个消费点; 设置的读写路径不经过它，仓库里没有任何代码把 `secret://` 句柄写进设置文件（只出现在注释、测试与日志脱敏的正则里）; 宿主的钥匙串适配器 `KeyringSecretAdapter`（[`secrets.rs`](../../../bin/slab-app/src-tauri/src/secrets.rs)）只经 Tauri 命令 `verify_secret_handle` 可达，这个命令在 `lib.rs:54` 注册，前端与移动端都没有调用它。也就是说 ADR-014 设想的"配置文件里只存句柄"目前只做到"手写了句柄的两个键能用"这一步，密钥仍然以明文或占位符的形式留在设置文件里（CFG-01、CFG-02）。另一件: `bootstrap_slab_directory`（[`health.rs:79`](../../../bin/slab-app/src-tauri/src/health.rs#L79)）在全仓库没有调用者，只在 `lib.rs:56` 注册; CFG-02 之后它经 `ensure_workspace_gitignore` 写与别处相同的内容，但仍然没有人调它。建议: 二者一起定——要么把密钥的三个键接到 secret port 上（句柄写进设置、值进钥匙串），要么删掉没有调用者的命令。
61. **沙盒的敏感路径清单匹配 `.slab/slab.db`，不匹配 `.slab/settings.json`。** 事实（只读了代码）: [`read_only.rs:324-335`](../../../crates/slab-sandboxing/src/read_only.rs#L324-L335) 的 `is_sensitive_path` 认 `.env`、`*.pem`、`.ssh` 目录、`.slab/slab.db` 与文件名里带 token / credential(s) 的数据文件; `settings.json` 这个名字不在其中。它有两个消费者: 文件工具（FileEdit / ReadOnly）的读写遇到敏感路径时一律改为询问（[`engine.rs:222-227`](../../../crates/slab-exec-policy/src/engine.rs#L222-L227)，连 FullControl 也拦）; 只读 shell 命令的判定按它核对操作数（[`read_only.rs:302-312`](../../../crates/slab-sandboxing/src/read_only.rs#L302-L312)），操作数敏感就不再按只读放行。`.slab` 在 `default_protected_path_names()` 里（[`policy.rs:139-141`](../../../crates/slab-sandboxing/src/policy.rs#L139-L141)），那是写保护; 读没有被挡。后果: 覆盖层模式下工作区的 `.slab/settings.json` 里有明文密钥（CFG-02），agent 在 acceptEdits 一类的基线下跑 `cat .slab/settings.json` 算只读命令、不询问，文件内容可以进上下文、被带进工具输出或子代理。建议: 把 `.slab/settings.json` 加进清单。验证: acceptEdits 基线下让 agent 执行 `cat .slab/settings.json`，看是否询问。
62. **移动端不处理问卷请求。** 事实（只读了代码）: `item/questionnaire/requestAnswer` 在 [`harness_methods.dart:48`](../../../flutter/slab-mobile/lib/data/harness/harness_methods.dart#L48) 有方法常量、`questionnaire/resolve` 在第 26 行有常量，l10n 里也有整套问卷文案，但 `ConversationController` 没有处理这个通知的分支，也没有发 `questionnaire/resolve` 的代码，通知到达时被当成未知通知丢掉。后果: agent 向用户发问卷时，手机上什么都看不到，服务端那边一直等到超时。MB-02 的服务端部分会把挂起的问卷与审批一起补发给恢复的连接（hub 里有 `pending_requests` 的单元测试），移动端这一边这一批按范围没有动。建议: 照审批的两半补上问卷的界面与 `questionnaire/resolve`。验证: 真机上让 agent 调一个会发问卷的工具（没有手机，这一批做不了）。
63. **助手页切工作区时不让设置的查询失效。** 事实（只读了代码）: [`use-workspace-switch.ts:52-66`](../../../packages/slab-ui/src/pages/assistant/hooks/use-workspace-switch.ts#L52-L66) 的 `refreshCache` 只对 `WORKSPACE_STATE_QUERY_KEY` 做 `setQueryData` 与 `invalidateQueries`。SVC-02 之后，覆盖层模式下切工作区会让服务端读写的设置文件整个换掉，界面上缓存着的设置查询（设置页各分区、依赖设置值的 hook）仍是上一个工作区的值，要等它们自己重新获取才更新; 设置页显示的路径（来自 `GET /v1/settings` 的 `settingsPath`）同理。修 SVC-02 之前设置不随切换变，所以没有这个问题——这是取舍 D 的字面实现带来的一处界面滞后。建议: 切换成功后让设置相关的查询一起失效。验证: 带目录启动，在 A 与 B 的 `.slab/settings.json` 里放不同的 `logging.level`，切过去之后看设置页显示的是哪一个、路径是哪一份。
64. **e2e 与 `test:server` 把规则文件写进真实的 app home; e2e 基座给 `--settings-path` 与 `--settings-overlay-path` 两份相同的文档。** 事实: 规则目录只在设了 `SLAB_EXEC_RULES_DIR` 时才离开 app home（[`app_config.rs:193-196`](../../../crates/slab-config/src/app_config.rs#L193-L196); 默认值（[`313-316`](../../../crates/slab-config/src/app_config.rs#L313-L316)）不看 `--settings-path`），e2e 基座与冒烟测试都没有设它。**实测**: 12-12 在基线 `8106208d` 上跑过一遍 `bun run test:e2e:core` 之后，真实的规则目录（`%APPDATA%\cn.cyberhan.slab\rules`）里多出一份 `hash-86073d98.rules`，内容是 `shell allow prefix echo SLAB_AGENT_E2E_SCOPE_A_…`（`agent.test.ts` 里"仅在此工作区"批准那一条写下的）; 这一轮收尾的 e2e 之后（12-13 01:36）又多了一份 `hash-16a58d14.rules`: 目录里 36 个文件中有 34 个是这条测试规则，最早的写于 8 月 26 日，只有 `default.rules`（183 字节）与 `hash-98909dbb.rules`（96 字节）两个不是——每跑一遍 e2e 都会留一份，不是这一轮才有的。它与第 55 项（KV 快照）是同一类: 测试基座只把会话、设置与数据库指到临时目录。后果: 测试往用户的规则目录里留文件; 留下的那份要等同一个路径的工作区再被打开时才会被读到（那是 e2e 的临时目录，跑完就删了），日常影响小，但 POL-01 之后"打开工作区就读它的规则文件"，这类文件有了被读到的机会。另一件: [`e2e-runtime.ts:175-190`](../../../packages/slab-desktop/tests/e2e/support/e2e-runtime.ts#L175-L190) 把两份内容相同的设置文档分别交给 `--settings-path` 与 `--settings-overlay-path`，所以 SVC-02 那种"写进了另一个文件"的缺陷在 e2e 里看不出来。建议: 照 `SLAB_GLOBAL_SESSIONS_DIR` 的先例，让 e2e 基座与 `test:server` 把规则目录（连同第 55 项的 KV 缓存目录）指到临时目录; e2e 基座给覆盖层一份与全局不同的文档。这一批没有改，留下的规则文件也没有删。

**批次 6 修复过程中新增的待确认项（2026-12-13）:**

65. **Tauri 宿主的导航名单里带端口的条目同样匹配不上（PLG-07(b) 的另一半，没有修）。** 事实（只读了代码）: [`protocol.rs:203-220`](../../../bin/slab-app/src-tauri/src/plugins/protocol.rs#L203-L220) 的 `normalize_allow_host` 对不带协议的条目只切掉路径，`localhost:3000` 原样进名单; [`protocol.rs:185-189`](../../../bin/slab-app/src-tauri/src/plugins/protocol.rs#L185-L189) 的 `is_allowed_navigation` 拿地址的主机名（不含端口）去比。后果: 清单里写 `localhost:3000` 时，插件页面导航到 `http://localhost:3000/` 被拒; 写 `localhost` 时，任意端口的 `http://localhost:<端口>/` 都放行。按取舍 J 这一处只记录。建议: 与 JS 侧的 `host_matches` 用同一套读法（条目写了端口就比较端口，没写就不管端口）。验证: 给一个临时插件声明 `allowHosts: ["127.0.0.1:<端口>"]`，让它的页面导航过去。 **已处理（2026-12-13，`c1b44447`; 批次 6 收尾之后应用户的要求补上，取舍 J 原本只记录）:** 按建议的做法改了，只动桌面宿主这一处: [`protocol.rs`](../../../bin/slab-app/src-tauri/src/plugins/protocol.rs#L161-L244) 的名单改成和 JS 侧 `host_matches` 同一套读法——条目写了端口记成 `主机:端口`，没写端口记成主机; `is_allowed_navigation` 先按主机找，再按 `主机:端口` 找（地址省略协议的默认端口时按默认端口找，所以 `example.com:443` 放行 `https://example.com/`）; 带协议的条目照协议的端口比; 写错端口的条目（`example.com:not-a-port`）什么都不放行。回归测试 [`navigation_allow_hosts_read_an_entrys_port_the_way_the_js_backend_does`](../../../bin/slab-app/src-tauri/src/plugins/protocol.rs#L433-L474)，用的是 JS 侧 `allowlist_entries_name_a_host_and_its_port` 的同一张表; 修改前失败在 `allowed("example.com:8443", "https://example.com:8443/x")` 为假。真机对照（调试版桌面应用加 WebView2; 三个临时插件各写一条 `allowHosts`，页面经 CDP 导航到两个由系统分配端口的本地 HTTP 服务 A、B; 修复前 `9135e886` 的构建，修复后 `c1b44447` 的构建）: 清单写 `127.0.0.1:<A>` 的页面去 A——修复前被拦，修复后放行; 去 B 两边都被拦。清单写 `http://127.0.0.1:<B>` 的页面去 A——修复前放行，修复后被拦; 去 B 两边都放行。清单写 `127.0.0.1`（不带端口）的页面去 A、去 B，两边都放行。`cargo test -p slab-app` 51 过，`bun run lint:rust` 与 `bun run check:rust` 通过; HOST-03、HOST-04 的那套真机检查在新构建上重跑，除事件里的时间戳与主窗口当时的地址（一次停在 `/`，一次已经跳到 `/setup`）外与上次相同。没有做的: 把这条规则挪成两侧共用的一个函数（要给 `slab-types` 加 `url` 依赖，再让 JS 运行时去调用它），所以仍是两份实现，靠同一张表和互相指向的注释保持一致。没有验证到的: macOS 与 Linux 上没有运行过。
66. **`@slab/plugin-sdk/browser` 这份浏览器包加载不了: 不暴露全局名，含 `import.meta`。** 事实（实测）: [`package.json:10`](../../../packages/slab-plugin-sdk/package.json#L10) 的 `build:browser` 用 `--format iife --global-name=SlabPluginSdk`，产出的 [`browser/slab-plugin-sdk.js`](../../../packages/slab-plugin-sdk/browser/slab-plugin-sdk.js) 却是一段不赋值给任何全局名的立即调用（`(() => { … })();`），里面有 `import.meta.env`（第 2823 行，来自 `@slab/api/config`）。在 WebView2 的插件页面里把这份文件当普通脚本求值: `SyntaxError: Cannot use 'import.meta' outside a module`; 在 bun 里当模块加载之后 `SlabPluginSdk` 是 `undefined`。基线 `8eee27a1` 上提交的那份（2026-12-05 重建）形状相同，不是这一轮带进来的; 仓库里没有任何地方加载它（`package.json` 的 `./browser` 导出没有使用方，仓库里的插件经工作区依赖打包源码）。SDK README 里"A browser bundle export for non-workspace consumers"这句因此不成立。这一轮因为改了 `events.listen` 重建过它，只核对了 diff 只有事件那一段，没有动构建; 真机对照里验证 SDK 用的是同一份源码的另一个构建。建议: 构建时把 `import.meta.env` 定义掉、确认全局名真的被赋值（或改成 ESM 产物），加一条"加载后导出存在"的测试; 或者去掉这个导出。
67. **插件钩子的运行时客户端自己建了一个没有订阅者的 `PluginEventBus`。** 事实（只读了代码，没有运行）: [`hooks.rs:46`](../../../crates/slab-app-core/src/infra/agent/hooks.rs#L46) 的 `registered_hook_from_scripts` 每次新建一个总线，交给它自己的两个 `PluginSidecarRuntimeClient`，这个总线留在函数里，没有任何订阅入口（插件分发那条路上的总线由 [`plugin.rs:102`](../../../crates/slab-app-core/src/domain/services/plugin.rs#L102) 的 `subscribe_events` 交出去，这一个没有）。后果: 钩子脚本里 `Slab.ui.emit` 发出的事件进了一个没人听的总线，到不了任何地方。建议: 要么让钩子事件走插件分发用的那个总线，要么在文档里写明钩子里 `Slab.ui.emit` 没有接收方。验证: 装一个在钩子里 `Slab.ui.emit` 的插件，订阅 `PluginService::subscribe_events` 看收不收得到。
68. **宿主与 sidecar 之间没有协议版本，也没有取消调用的方法。** 事实（只读了代码）: 宿主发给运行时的只有 `plugin.call`（[`sidecar.rs:242`](../../../crates/slab-app-core/src/infra/plugin_runtime/sidecar.rs#L242)），运行时发给宿主的只有 `runtime.ready`、`slab.api.request`、`slab.ui.emit`（[`sidecar.rs:482`](../../../crates/slab-app-core/src/infra/plugin_runtime/sidecar.rs#L482)、[`572`](../../../crates/slab-app-core/src/infra/plugin_runtime/sidecar.rs#L572)、[`593`](../../../crates/slab-app-core/src/infra/plugin_runtime/sidecar.rs#L593)）; 全仓库没有版本号，也没有 cancel。后果: 宿主与运行时单边升级之后，对不上的帧只会在读的时候报错，没有提前发现的地方; 一次调用超时之后（运行时 30 秒、宿主 300 秒），它已经发给宿主的 `slab.api.request` 仍会被执行完——PLG-07(c) 之后它不再挡住别的帧，但这一次请求本身照发。这一轮按范围没有加协议方法。建议: `runtime.ready` 里带协议版本并让宿主核对; 评估要不要 `plugin.cancel`。
69. **宿主签发文件 grant 是一个没做完的功能（PLG-07(a) 的另一半）。** 事实（只读了代码）: `PluginRuntimeFileGrant`（[`plugin_runtime.rs:37`](../../../crates/slab-types/src/plugin_runtime.rs#L37)）在全仓库只有一处构造——JS 运行时自己的测试（[`mod.rs:1309`](../../../bin/slab-js-runtime/src/infra/deno/mod.rs#L1309)）; `dispatch_rpc` 与钩子（[`hooks.rs:199`](../../../crates/slab-app-core/src/infra/agent/hooks.rs#L199)）传的都是空表。后果: 插件声明 `files.read` / `files.write` 并调用 `Deno.readFile` / `Deno.writeFile`，生产里一律失败; 这两个标签实际起作用的地方只有宿主的文件选择器与插件页面。文档已经改成这样写了（取舍 H）。待定设计: 要不要由宿主签发 grant（签给哪些路径、按什么授权）。
70. **Python 插件仍然没有 OS 级隔离; `signal.alarm` 不在黑名单里; 每次调用起进程的代价只在调试版上量过。** 事实: PLG-03 之后 Python 运行时仍然只是审计钩子黑名单（尽力而为），sidecar 进程本身不受 OS 沙盒约束——文档已经这样写了，怎么做留作待定设计。条目"其它"里点名的 `signal.alarm` 没有加进名单: Windows 上没有这个函数，它在 POSIX 上发什么审计事件这台机器上核实不了。PLG-06 之后每次调用起一个进程: 调试版上一次简单调用的中位延迟从 138 毫秒变成 365 毫秒，release 构建没有量; 一个 sidecar 下最多同时 16 个 worker 进程，这时的内存占用没有量过。
71. **插件页面能 `listen` 任意名字的 Tauri 事件，而 Tauri 会把定向事件也送到没有指定目标的监听器。** 事实（读 Tauri 2.12.1 源码，并在真机上看到过一次）: 能力 `core:event:allow-listen` 没有按事件名的 scope（`listen` 命令的参数只有 webview、event、target、handler）; `emit_to` / `emit_filter` 对 target 为 `Any` 的监听器一律放行，而两个官方 API（npm 包 2.11.1 与随 Tauri 注入的全局 API）的 `listen` 默认 target 就是 `Any`。后果: 现在宿主只发出一个 Tauri 事件（主题快照，本来就是要给所有插件页面的），所以暂时没有东西可被偷听; 以后宿主只要经 Tauri 的事件系统发任何不想给插件的内容，所有插件页面都收得到——HOST-03 的第一版正是这样漏的。这一轮把插件事件改成了只在自己的 WebView 里派发（`dcc8ec89`），主题广播没有动。建议: 宿主发事件时记住这一条（不想给插件的别经 Tauri 的事件系统发），或者等 Tauri 给 `listen` 加上能限制事件名的 scope。
72. **主窗口的 `pluginOnEvent` 现在永远收不到事件。** 事实（只读了代码）: [`plugin-host-bridge.ts:89`](../../../packages/slab-core/src/infra/tauri/plugin-host-bridge.ts#L89) 的 `pluginOnEvent`（经第 114 行导出）在全仓库没有调用方。修复前它靠全局广播能收到所有插件的事件; `22ad2ac5` 之后收不到别的插件的，`dcc8ec89` 之后一个也收不到。没有调用方，所以没有可见的影响; 留着会让以后要在主窗口里用插件事件的人以为它还能用。建议: 删掉，或者改成经 `/v1/plugins/events` 的 WebSocket。
73. **插件 WebView 的真机行为没有自动化测试。** 事实: 这一轮的两处问题（`9135e886`、`dcc8ec89` 所修的）单元测试都没抓到——能力文件那一条只核对文本，`emit_to` 的行为要真的 WebView 才看得出来; 验证用的脚本（启动调试版桌面应用、写两个临时插件、经 CDP 操作页面）放在仓库之外的临时目录里，没有进仓库。`packages/slab-desktop/tests/e2e/plugins.test.ts` 只覆盖浏览器插件的 iframe 沙盒（读不到 models API、用不了 API 桥），没有挂载 Tauri 子 WebView，也没有两个插件之间的对照。现在仓库里钉着的只有能力文件的文本（两条守卫测试）。建议: 把"两个插件互相读不到存储与事件、各自的命令可用"做成一条 e2e。
74. **旧地址下的插件存储留在磁盘上。** 事实: HOST-04 之后插件页面的 origin 从 `http://slab-plugin.localhost` 变成 `http://slab-plugin.<id>`，插件在旧地址下存的 `localStorage` / IndexedDB 还在 WebView2 的用户数据目录里，插件读不到，宿主也没有删。要不要清理由用户定（清的话只认这一个 origin 下的数据）。

修复批次 6 时顺带发现、已在对应条目里一并修掉的（不另编号）:

- **HOST-03:** 插件 WebView 的能力里有 `core:event:default`，页面能 `emit` / `emit_to` 伪造别的事件（`22ad2ac5`）。
- **PLG-07(c):** 宿主处理运行时回调时攥着在途调用表的锁去做 HTTP 请求，这期间开始或结束的调用被挡住（`bc729295`）。
- **HOST-04:** id 进了主机名之后，Tauri 在 Windows 上不再把插件页面当作本地页面（`9135e886`）。
- **HOST-03:** `emit_to` 挡不住别的插件页面收事件（`dcc8ec89`）。

修复批次 0 时顺带发现、已在对应条目里一并修掉的（不另编号）:

- **RUN-11:** `$ref` 之间的连续跳转同样会撑爆栈，与数组长度是两条互相独立的路径; 现在连续跳转超过 32 次即返回 400。
- **RUN-12:** 运行时那份实现里判断"结尾是不是某个 stop 序列的前半截"的函数（`trailing_partial_marker_len`）按字节切窗口，窗口可能切在一个 UTF-8 字符的中间而 panic; 搬到 `slab-utils::thinking_markers` 时一并改成按字符边界取窗口。

## 6. 审计方法与覆盖范围

本次会话的权限模式不允许派发子代理，也不允许运行非平凡的 shell 命令，所以全部工作在单一上下文里用只读工具完成。这直接决定了覆盖深度：读过的部分是逐行读的，没读到的部分是完全没看的。

**第二阶段（同日续做，HEAD `225a9aa7`）** 的条件相同: 子代理不可用，Bash 中途也被拦，全部在单一上下文里用 Read / Grep 完成。基线 `e19ebdfb` 到 HEAD 之间有 6 个提交，改动了 `harness/body.rs`、`rollouts.rs`、`crates/slab-agent` 的 `turn.rs` / `thread.rs`、`rollout_store.rs` / `rollout_persistence.rs`、`conversation-controller.ts` / `harness-transport.ts` / `stream.ts` / `turn-items.ts`、`slab-ui` 的 assistant `index.tsx`。第一阶段条目里引用这些文件的行号可能已经漂移; 沙盒、插件运行时、DB、推理相关的文件没有变化。

**逐行通读:**

- `bin/slab-server/src`: `main.rs`、`api/mod.rs`、全部中间件、`validation.rs`、`health.rs`，以及 `api/v1` 下的 agent（含 harness 五个文件、rollouts）、plugins、models、chat、session、tasks、ui_state、settings、system、audio、images、ffmpeg、setup、workspace、workspace_lsp 各处理器。未读 `video`、`subtitles`、`backend` 处理器与 `error.rs`。
- `bin/slab-app/src-tauri/src`: `lib.rs`、`workspace.rs`、`secrets.rs`、`health.rs`、`setup/*`、`plugins/{mod,view,protocol,ws_client,registry}.rs` 与两个 capability 文件。未读 `diagnostics.rs`、`audio_temp.rs`、`paths.rs`、`plugins/types.rs`。
- `crates/slab-exec-policy/src`: `rule.rs`、`safety.rs`、`decision.rs`、`store.rs` 全文，`engine.rs` 生产逻辑全文。
- `crates/slab-config/src`: `pmid_service.rs` 与 `provider.rs` 的生产逻辑。
- `crates/slab-agent/src`: `state.rs` 全文，`control.rs` 的 resume / queue / shutdown / interrupt / start_thread，`turn.rs` 的 `execute_turn` 全文，`thread.rs` 的收尾段。
- `crates/slab-app-core/src`: `context/mod.rs`、`infra/agent/{exec_policy,approval_reviewer,runtime}.rs`、`event_hub.rs` 主体、`bootstrap.rs` 的引擎装配段、`domain/services/mod.rs`、`domain/services/ffmpeg/mod.rs`、`infra/model_packs/{archive,mod}.rs`、`domain/services/plugin/validation.rs` 的完整性部分。
- `crates/slab-agent-tools/src/fs.rs` 主体、`crates/slab-file/src/system.rs` 的 `resolve_path`、`crates/slab-plugin/src/registry.rs` 核心、`crates/slab-agent-rollout/src/store.rs` 前 470 行。
- `crates/slab-runtime-core` 的 `admission.rs`、`crates/slab-gpu-memory-scheduler` 的 `sizing.rs` 与 `policy.rs`、`crates/slab-hub/src/client.rs`、`crates/slab-sandboxing/src/policy.rs`、`crates/slab-utils/src/log/redaction.rs`。
- `packages/slab-core/src`: `harness/{harness-client,harness-transport,json-rpc,conversation-pool}.ts` 全文，`conversation-controller.ts` 的 `send` 与 `compactThread`，`workspace/bridge.ts`，`packages/api/src/index.ts`。
- `flutter/slab-mobile/lib/data/harness/harness_client.dart` 全文。
- 为核实结论，另读了 axum-core 0.5.6、axum 0.8.9、tower-http 0.7.1 的相关源码。

**第一阶段结束时完全没有覆盖（原样保留; 第二阶段补上了多少见本节末尾）:**

- 沙盒内核: `crates/slab-windows-sandbox`、`crates/slab-linux-sandbox`、`crates/slab-sandboxing` 的 `driver.rs` / `guard.rs` / `platform/*`、`bin/slab-sandbox-helper`。这是安全边界里代码量最大的一块。
- 推理运行时: `bin/slab-runtime`、`crates/slab-llama` 及各媒体 crate。
- 插件运行时权限层: `bin/slab-js-runtime` 的 op 白名单与 web permissions、`bin/slab-python-runtime` 的 `permissions.rs` / `security.rs`、`crates/slab-app-core/src/infra/plugin_runtime/{host_api,sidecar}.rs` 的主体。
- Agent 的其余部分: `turn_tool_call.rs`、`thread.rs` 主体、`compact.rs`、`llm_output.rs`、`tool/*`；`crates/slab-agent-memories`、`crates/slab-agent-context`、`crates/slab-agent-tracing`；`infra/agent/{subagent_bridge,rollout_store,rollout_persistence,memory}.rs`。
- 数据与任务: 各 DB 仓储、模型下载 / 加载状态机、任务状态机、运行时进程监管与重启逻辑。
- 前端页面层: `packages/slab-ui` 的 assistant / workspace / settings / hub 等页面，`packages/slab-desktop`、`packages/slab-web`、`packages/slab-components`、`packages/slab-plugin-sdk` / `cli` / `ui`，`plugins/*` 源码，Flutter 的其余部分。

**第二阶段的实际覆盖:**

*逐行通读:*

- 沙盒: `crates/slab-sandboxing/src` 的 `policy.rs`、`guard.rs`（生产部分）、`spawn.rs`、`driver.rs`（16–790 行）、`platform/{mod,windows,linux,macos}.rs`（生产部分）; `crates/slab-windows-sandbox/src` 的 `executor.rs`、`capability.rs`、`request.rs`、`lib.rs`、`daemon.rs`、`acl.rs`（1–422 行）、`elevation.rs`（50–345 行）、`pipe.rs`（24–216 行）、`owner.rs`、`creds.rs`、`appcontainer.rs`、`wfp.rs`、`conpty.rs`（100–314 行）、`helper.rs`、`ipc.rs`、`job.rs`、`mac.rs`; `crates/slab-linux-sandbox/src` 的 `executor.rs`、`bwrap.rs`、`landlock.rs`、`seccomp.rs`、`capability.rs`、`request.rs`; `bin/slab-sandbox-helper/src/main.rs`。入口与消费方: `bootstrap.rs`（166–685 行）、`runtime.rs`（180–290 行）、`slab-agent-tools/src/{lib,shell,verify}.rs` 的相关段、`slab-shell-command/src/lib.rs`（1–330 行）、`slab-git/src/repository.rs` 的调用段。
- 插件: `bin/slab-python-runtime/src` 全部手写文件; `bin/slab-js-runtime/src` 的 `infra/deno/mod.rs`（383–1090 行）、`bootstrap.js`、`op_whitelist.rs`、`runtime_builder.rs`、`ext/mod.rs`、`ext/web/options.rs`、`api/jsonrpc/mod.rs`、`application/runtime_server.rs`、`bootstrap/mod.rs`、`lsp.rs`; `crates/slab-jsonrpc/src/host.rs`（生产部分）; `infra/plugin_runtime/{sidecar,host_api}.rs`; `domain/services/plugin.rs` 的安装与派发段、`plugin/package.rs`、`crates/slab-plugin/src/registry.rs`（330–444 行）、`slab-types/src/plugin_runtime.rs`; `bin/slab-js-runtime/Cargo.toml` 的 feature 组合; deno_core 0.412.0 的 `01_core.js` / `ops_builtin.rs` 相关段。
- 数据与任务: `repository/task.rs`、`repository/model_download.rs`、`repository/media_task.rs` 的更新函数、`domain/services/task/mod.rs`、`model/download.rs` 的 `download_model` / 重启 / 执行三段、`download_progress.rs` 的上报部分、`context/worker_state.rs`、`infra/runtime/supervisor.rs` 的启动 / 监管 / 重启 / 关机、`infra/runtime/process.rs` 的 spawn 与就绪等待。

*定点读（只为核实某条线索）:*

- `crates/slab-agent/src/{llm_output.rs,turn.rs}`、`infra/agent/event_hub.rs`、`infra/rpc/runtime_gateway.rs`、`model_auto_unload.rs`、`slab-gpu-memory-scheduler/src/policy.rs`、`slab-runtime-core/.../admission.rs`、`slab-exec-policy/src/engine.rs` 的决策表、`slab-config` 的权限与传输默认值、`ext/web/permissions.rs`（1–320 行）。
- 页面层三个文件: `use-settings-autosave.ts` 全文、`settings/utils.ts` 的两个函数、`use-media-task-polling.ts` 全文。

*第二阶段仍未覆盖:*

- 推理运行时的主体: `crates/slab-runtime-core` 的 handler / runner / protocol，`bin/slab-runtime` 的 `engine.rs` / `worker.rs` / `kv_cache_store.rs` / `orchestrator.rs`，`crates/slab-llama`，`domain/services/llm/*` 与 `domain/services/chat/*`，`infra/rpc/{client,runtime_protocol}.rs`。
- 数据层的大半: `repository/{model,agent,plugin,memories,ui_state,session,rollout_index}.rs`、`model/runtime.rs`、`model_auto_unload.rs` 的主体、`download_status.rs`、`load_progress.rs`，以及媒体任务的执行路径。
- 页面层几乎全部: `packages/slab-ui` 的 workspace / assistant / hub / plugins 页面，`packages/slab-core/src/harness` 里 `conversation-controller.ts` / `stream.ts` / `turn-items.ts` 的未读部分，Flutter 手写代码。
- `slab-js-runtime` 里 rustyscript `Runtime` 的实现（`inner_runtime.rs`、`runtime.rs`、`worker.rs`、`module_loader/inner_loader.rs`）与 LSP 模式的权限——只确认了它使用全放行的默认权限。
- 第一阶段列出的其余区域（Agent 的其余部分、`packages/slab-desktop` / `slab-web` / `slab-components`、`plugins/*` 源码）本次没有碰。

**第三阶段的实际覆盖（同日续做，HEAD `225a9aa7`）:**

*逐行通读（推理运行时）:*

- `crates/slab-runtime-core/src/internal/scheduler/backend/`: `runner.rs`、`handler.rs`、`protocol.rs` 全文，`admission.rs` 的生产部分。
- `bin/slab-runtime/src`: `domain/runtime/{orchestrator,storage,stage}.rs`、`domain/models/task.rs`、`domain/services/{ggml_llama_service,driver_runtime}.rs`、`application/services/ggml_llama_service.rs`、`api/handlers/{mod,ggml_llama}.rs`、`infra/backends/ggml/mod.rs`、`infra/backends/ggml/llama/{worker,kv_cache_store}.rs` 全文；`infra/backends/ggml/llama/engine.rs` 的 1–1840 行与文件末尾的 stop 处理（其余是测试）；`domain/services/helpers.rs` 的生产部分；`application/services/{mod,runtime_service}.rs`、`execution_hub.rs`、`bootstrap/{mod,server}.rs`、`main.rs`。
- `crates/slab-llama/src`: `runtime.rs` 的生产部分、`llama_context.rs`、`context_params.rs`；`crates/slab-mtmd/src/{input,context}.rs`。
- `crates/slab-app-core/src`: `domain/services/chat/` 的 `gbnf.rs`、`local/reasoning.rs`、`sampling.rs`、`streaming.rs`（后三个为生产部分）、`mod.rs` 的生产部分、`params.rs`、`session.rs`、`local.rs`（1–684）、`template.rs`（生产部分）；`domain/services/llm/local.rs`；`domain/services/model/{quantize,load_progress}.rs`；`model/runtime.rs`（1–470）；`model_auto_unload.rs` 的生产部分（1–970）；`infra/rpc/client.rs`、`runtime_gateway.rs` 的生产部分。
- 为核实结论另读: `infra/agent/{adapter.rs（520–737）,context.rs（370–427）,memory.rs（786–864）}`、`bin/slab-server/src/api/v1/agent/harness/body.rs`（215–325）、`crates/slab-agent-rollout/src/projection.rs`（90–154）；vendored 头文件 `vendor/llama/include/{mtmd,llama}.h` 里 `mtmd_tokenize` 与 `llama_state_seq_set_data` 的返回约定；上游 llama.cpp master 的 `tools/mtmd/mtmd.cpp` 与 `src/llama-context.cpp`。

*这一块还没读的:* `domain/services/llm/cloud.rs`（1702 行，云模型路径）、`domain/services/chat/cloud.rs`、`infra/rpc/{runtime_protocol,codec}.rs` 的主体、slab-llama 的 `llama_model.rs` / `llama_sampler.rs` / `thinking_budget.rs`、`bin/slab-runtime` 的 `contracts.rs` / `dtos` / `cli` / `config`，以及 whisper / parakeet / diffusion / onnx / candle 各后端的引擎（归入下面的数据与媒体一块）。

*抽查（页面层）:*

- `packages/slab-core/src/harness`: `stream.ts` 全文，`conversation-controller.ts` 的 529–2031 行。
- `packages/slab-ui/src/pages`: assistant 的 `hooks/use-assistant-sessions.ts` 全文、`components/assistant-chat-pane.tsx` 的 196–425 行; workspace 的 `lib/workspace-file-system-provider.ts` 全文、`lib/workspace-services.ts` 的 100–250 行; plugins 的 `hooks/use-plugin-authorization.tsx` 与 `lib/plugin-runtime-client.ts` 全文（这两个在生产里没有调用方，只有测试在用）。为核实 UI-02 另读了 `packages/slab-core/src/workspace/bridge.ts` 的 `workspaceWatch`。
- Flutter: `lib/domain/conversation/conversation_controller.dart` 全文，`lib/data/harness/harness_client.dart` 的重连与 `threadResume` 段。

*抽查（数据层）:*

- `infra/db/repository/` 的 `session.rs`、`rollout_index.rs`、`ui_state.rs` 全文，`model_download.rs` 的列表查询，`model.rs` 只看了函数清单。
- `domain/services/model/` 的 `runtime.rs`（1–470）、`download_status.rs`、`load_progress.rs`、`quantize.rs`; `crates/slab-app-core/src/model_auto_unload.rs` 的生产部分（1–970）。
- 媒体任务: `domain/services/image.rs` 的 1–330 行、`task/media.rs` 全文。

*第三阶段没有覆盖的:*

- 推理运行时: `domain/services/llm/cloud.rs`、`domain/services/chat/cloud.rs`、`infra/rpc/{runtime_protocol,codec}.rs` 的主体、slab-llama 的采样器与模型加载、`thinking_budget.rs`、各媒体后端的引擎。
- 页面层几乎全部: workspace 的 `use-workspace-page.ts` / `workspace-editor.ts` / `workspace-services.ts` 其余部分 / `workspace-language-client.ts` / `use-workspace-lsp.ts`; assistant 的 `sender.tsx` / `message-parts.tsx` / `index.tsx` 与其余组件; hub 的 `use-hub-model-catalog.ts`; plugins 的 `use-plugins-page.ts`; audio / video / image 三个生成 hook; `harness` 的 `turn-items.ts`、`ui-state/server-storage.ts`、`platform/plugin-host.ts`; Flutter 的 `chat_screen.dart`、`composer_bar.dart`、`turn_items.dart`、`rest_client.dart`。
- 数据层: `repository/{model,agent,plugin,memories}.rs` 的主体、`media_task.rs` 的其余部分、`download.rs` 的 590 行之后、`model/runtime.rs` 470 行之后、视频与音频任务的执行路径。
- 第一阶段列出的其余区域（Agent 的其余部分、`packages/slab-desktop` / `slab-web` / `slab-components`、`plugins/*` 源码）三个阶段都没有碰。

推理运行时的主体已经读过，数据层的大半与页面层几乎全部仍没看到，本文件**不应被当作全项目的缺陷清单**，它只说明列出的这些地方有问题。

**第四阶段（11-27 夜至 28 日收尾，HEAD 仍是 `225a9aa7`，其后没有新提交）:** 没有扩大审计范围。对账时点开复核了全部 11 条 Critical / High 与第三阶段 13 条的每一个位置链接，其余 29 条复核了主证据；结果是撤销 POL-04，修正 5 处行号漂移（都在 `e19ebdfb..225a9aa7` 之间改动过的文件里）与 1 处措辞。为给待确认项与遗留线索定论，新读了: `crates/slab-agent/src/turn_tool_call.rs` 的工具调用入口、`crates/slab-exec-policy/src/store.rs`、`bin/slab-app/src-tauri/src/plugins/view.rs`、wry 0.57.0 的 `custom_protocol_workaround.rs` 与 `webview2/mod.rs`、`crates/slab-app-core/src/domain/services/plugin.rs` 的安装来源解析、`model_auto_unload.rs` 的空闲计时器与重载两段、`chat/template.rs`、minijinja 2.24.0 的 `environment.rs`、`bin/slab-app/src-tauri/src/setup/sidecar.rs`、`rollouts.rs` 与 `timeline-tab.tsx`。

覆盖范围与第三阶段结束时相同: 页面层几乎全部、数据层的大半、推理运行时的云模型路径仍然没有审，本文件依旧**不是全项目的缺陷清单**。

**下一轮审查的范围（收尾时盘点，2026-11-28）**

范围是上面三块"只覆盖一部分"的区域里没读过的部分，按这个顺序做。盘点时发现前面几份"没有覆盖的"名单有遗漏: 下面带 ★ 的文件既不在"读过"里也不在"没读"里，按没读处理。行数基于 `225a9aa7`，不含测试文件（`__tests__`、`*.test.*`、`*.g.dart`），合计约 8–9 万行。第五阶段从 2026-11-28 起按这个顺序做，**带删除线的子项已经读过**，逐文件的实际情况（包括只读了一部分的行段）见下面的"第五阶段的实际覆盖"。

1. **推理运行时与 Agent 服务层的尾巴**（约 1.5 万行）
   - ~~`crates/slab-app-core/src/domain/services/llm/cloud.rs`(1702)、`chat/cloud.rs`(205)~~
   - ~~`crates/slab-app-core/src/infra/rpc/`: `runtime_protocol.rs`(566)、`codec.rs`(210)、★`gateway.rs`(205)~~
   - ~~`crates/slab-llama/src/`: `llama_model.rs`(659)、`llama_sampler.rs`(403)、`thinking_budget.rs`(224)、★`quantize.rs`(482)、`lib.rs`(191)、`llama_adapter.rs`(165)~~（`lib.rs` 只读了 100 行之后）
   - ~~`bin/slab-runtime/src/`: `application/dtos/mod.rs`(753)、`api/handlers/mod.rs`(442)、`domain/models/contracts.rs`(394)、`bootstrap/cli.rs`(188)、`infra/config/mod.rs`(115)~~（`dtos/mod.rs` 的 215–515 行只看了函数与字段清单，`contracts.rs` 只看了函数清单，都是纯类型与映射）
   - ~~`crates/slab-app-core/src/domain/services/agent/` 全部按没读处理: ★`response/stream.rs`(1650)、★`response/single_shot.rs`(1368)、★`compact.rs`(1800)、★`response/projection.rs`(578)、★`response/event.rs`(431)、`harness.rs`(723，只读过 95–130)、`mod.rs`(503，只读过 262–300)~~（`response/stream.rs` 读了 26–540 行; 539–1451 行是 MCP / shell / apply_patch 等只有测试夹具会走到的分支，只看了分支清单，1451 行之后没读）
2. **页面层**（约 5.2 万行）
   - ~~`packages/slab-core/src` 没读的: `harness/turn-items.ts`(262)、`harness/turn-input.ts`(48)、`harness/index.ts`(57)、`harness/conversation-controller.ts` 的 1–528 行（529 行之后读过）、`ui-state/server-storage.ts`(305)、`platform/plugin-host.ts`(271)、`ports/index.ts`(104)、`media/task-api.ts`(188)、`models/config.ts`(77)、`platform/create-ports.ts`(66)、`platform/detect.ts`(64)、`infra/tauri/plugin-host-bridge.ts`(115)、`infra/tauri/media-file-adapter.ts`(42)、`workspace/artifact-path.ts`(21)~~（没读的只剩 `ports/index.ts` 与 `harness/index.ts` 两个纯类型 / 桶文件）
   - `packages/slab-ui/src/pages` 共 185 个源文件 34,853 行，除下列读过的之外全部没读: `settings/hooks/use-settings-autosave.ts`、`settings/utils.ts` 的两个函数、`task/hooks/use-media-task-polling.ts`、`assistant/hooks/use-assistant-sessions.ts`、`assistant/components/assistant-chat-pane.tsx` 的 196–425 行、`workspace/lib/workspace-file-system-provider.ts`、`workspace/lib/workspace-services.ts` 的 100–250 行、`plugins/hooks/use-plugin-authorization.tsx`、`plugins/lib/plugin-runtime-client.ts`、`assistant/components/rollout/timeline-tab.tsx`。大文件: workspace 的 `hooks/use-workspace-page.ts`(1018)、`lib/workspace-editor.ts`(927)、`lib/workspace-services.ts`(578)、`lib/workspace-language-client.ts`(522)、`hooks/use-workspace-lsp.ts`(344)、`lib/workspace-uri.ts`(295)、`components/workspace-command-palette.tsx`(487)、`components/workspace-console-panel.tsx`(446)、`components/workspace-workbench.tsx`(429)、`components/workspace-git-panel.tsx`(299); assistant 的 `components/sender.tsx`(917)、`index.tsx`(624)、`components/message/message-parts.tsx`(645)、`components/message/message-item.tsx`(314)、`components/message-list/row-components.tsx`(300)、`lib/assistant-page-state.ts`(170)、`hooks/use-harness-conversation.ts`(155); settings 的 `components/structured-json-field.tsx`(586)、`components/cloud-provider-field.tsx`(505)、`index.tsx`(482)、`components/setting-field-card.tsx`(340); hub 的 `hooks/use-hub-model-catalog.ts`(605)、`components/hub-model-enhancement-sheet.tsx`(719)、`components/hub-catalog-table.tsx`(576)、`index.tsx`(296); plugins 的 `hooks/use-plugins-page.ts`(500)、`components/plugins-workbench.tsx`(200); task 的 `index.tsx`(299)、`utils.ts`(281)、`hooks/use-task-list.ts`(246); audio 的 `hooks/use-audio.ts`(795)、`components/audio-workbench.tsx`(592)、`lib/audio-transcription-controls.ts`(283); video 的 `components/video-workbench.tsx`(864)、`hooks/use-video-generation.ts`(563); image 的 `components/image-workbench.tsx`(787)、`hooks/use-image-generation.ts`(549); setup 的 `hooks/use-setup.ts`(284)、`components/setup-workbench.tsx`(468)（第五阶段只读了一部分，**不加删除线**，读过与没读的逐文件清单见下面的"第五阶段的实际覆盖"）
   - `flutter/slab-mobile/lib` 手写代码 71 个文件 13,598 行，除 `data/harness/harness_client.dart` 与 `domain/conversation/conversation_controller.dart` 全文之外全部没读。大文件: `features/assistant/view/chat_screen.dart`(645)、`domain/conversation/turn_items.dart`(580)、`.../composer/composer_bar.dart`(532)、`data/harness/harness_types.dart`(670)、`features/settings/view/widgets/structured_json_field.dart`(401)、`.../cloud/cloud_provider_field.dart`(365)、`features/settings/view/settings_page.dart`(340)、`features/settings/view/widgets/field_card.dart`(325)、`data/rest/rest_client.dart`(242)、`features/settings/settings_cubit.dart`(233)、`features/sessions/sessions_cubit.dart`(170)、`features/settings/autosave/request_body.dart`(145)、`features/assistant/models/model_repository.dart`(116)、`core/network/` 四个文件（含 `auth_interceptor.dart`）（第五阶段只读了网络、设置与会话这几块，**不加删除线**，逐文件清单见下面）
3. **数据层与媒体任务**（约 1.5 万行）（第五阶段只读了一部分，**不加删除线**，读过与没读的见下面的"第五阶段的实际覆盖"）
   - `crates/slab-app-core/src/infra/db/repository/` 没读的: `media_task.rs`(845，只读过更新函数)、`model.rs`(537，只看过函数清单)、`agent.rs`(388)、`plugin.rs`(280)、`memories.rs`(270)、`model_config_state.rs`(181)、`diagnostics.rs`(128)、`chat.rs`(121)、`exec_rule.rs`(92)、`config.rs`(50)、`mod.rs`(610)
   - `crates/slab-app-core/src/domain/services/` 里没读的: ★`model/catalog.rs`(966)、★`model/config_document.rs`(675)、★`model/mod.rs`(593)、★`model/pack/mod.rs`(601)、★`model/pack/source.rs`(396)、`model/runtime.rs` 的 471 行之后、`model/download.rs` 的 590 行之后、`download_progress.rs` 的上报部分之外; ★`setup.rs`(1072)、★`cloud_activation.rs`(710)、★`session.rs`(380)、★`system.rs`(235)、★`settings.rs`(93)、★`backend.rs`(63)、★`ui_state.rs`(95); ★`plugin/assets.rs`(272)、`plugin/scan.rs`(128)、`plugin/view.rs`(141)、`plugin/validation.rs` 的完整性部分之外; `video.rs`(421)、`audio.rs`(350)、`subtitle.rs`(186)、`ffmpeg/audio.rs`(147)、`ffmpeg/remux.rs`(73)、`ffmpeg/runtime.rs`(116)、`image.rs` 的 330 行之后; ★`workspace/lsp.rs`(818)、★`workspace/file_system.rs`(325)、`workspace/mod.rs` 的其余部分
   - `crates/slab-app-core/src/infra/` 里没读的: ★`model_packs/mod.rs`(705)、★`model_packs/command.rs`(139)、★`endpoint.rs`(162)、★`runtime/host.rs`(220)
4. **媒体后端**（约 5,600 行; 第五阶段只做了扫描，没有逐行读，**不加删除线**）: `bin/slab-runtime/src/infra/backends/` 下的 `ggml/whisper`(engine 284 + worker 292)、`ggml/parakeet`(198 + 268)、`ggml/diffusion`(311 + 272)、`onnx`(289 + 228)、`candle/llama/worker.rs`(291)、`candle/whisper/worker.rs`(258)、`candle/diffusion/worker.rs`(326) 与 `backends/mod.rs`(204); `domain/services/` 的 `ggml_diffusion_service.rs`(350)、`ggml_whisper_service.rs`(196)、`candle_diffusion_service.rs`(143)、`candle_llama_service.rs`(132)、`onnx_embedding_service.rs`(94)、`ggml_parakeet_service.rs`(80)、`onnx_text_service.rs`(70)、`candle_whisper_service.rs`(66); `application/services/` 的 `onnx_service.rs`(211)、`candle_transformers_service.rs`(100) 与其余 llama 之外的服务
5. **顺带清掉的小尾巴**: ~~网关的 `video/handler.rs`(137)、`subtitles/handler.rs`(55)、`backend/handler.rs`(64) 与 `error.rs`; 桌面宿主的 `diagnostics.rs`、`audio_temp.rs`、`paths.rs`~~（都是薄处理器、类型映射与小工具，第五阶段做了定点读）; `plugins/types.rs`（纯类型定义，没读）; 可选的 rustyscript `Runtime`

**第五阶段的实际覆盖（2026-11-28，HEAD 仍是 `225a9aa7`，其后没有新提交）**

条件与前几个阶段不同: 这个会话里只读的 Bash 可以用，但没有 Grep / Glob 工具，行数与定位都用 `grep -c` / `grep -n` 取，读文件用 Read。同样只读、不改源码、不跑构建与测试。

*推理运行时与 Agent 服务层的尾巴:*

- 逐行通读: `crates/slab-app-core/src/domain/services/llm/cloud.rs`（1–1324，其后是测试）、`chat/cloud.rs` 全文、`infra/rpc/{gateway,runtime_protocol(1–495),codec(1–157)}.rs`; `crates/slab-llama/src/` 的 `llama_model.rs`、`llama_sampler.rs`、`llama_adapter.rs`、`thinking_budget.rs`（1–145）、`quantize.rs`（1–398）; `bin/slab-runtime/src/` 的 `api/handlers/mod.rs`（1–133）、`bootstrap/cli.rs`（1–139）、`infra/config/mod.rs`（1–82）; `crates/slab-app-core/src/domain/services/agent/` 的 `response/{event,projection,single_shot(1–1030),mod}.rs`、`compact.rs`（1–763）、`harness.rs`、`mod.rs` 全文。
- 只读了一部分: `crates/slab-llama/src/lib.rs` 的 100–191 行; `bin/slab-runtime/src/application/dtos/mod.rs` 的 60–215、515–668 行（215–515 只看了函数与字段清单）; `domain/models/contracts.rs` 只看了函数清单（类型定义）; `response/stream.rs` 的 26–540 行（539–1451 是只有测试夹具会走到的分支，只看了分支清单，1451 行之后没读）。
- 盘点时没列进任何名单、这次补读的文件（既不在"读过"也不在"没读"里）: `crates/slab-cloud-provider/src/` 的 `responses_probe.rs`（1–117）、`provider.rs`（1–66）、`adapter_kind.rs`（1–47、119–144）; `crates/slab-config/src/launch.rs` 的 196–370、429–618、654–818 行。这两个文件的其余部分仍没读: `slab-cloud-provider/src/{discovery.rs,activation.rs,error.rs,lib.rs}`、`launch.rs` 的 1–195、371–428、619–653 行。
- 为追调用方另读: `infra/agent/adapter.rs`（620–750）、`crates/slab-agent/src/turn.rs`（228–460）、`llm_output.rs`（1–275）、`error.rs`（95–195）、`thread.rs`（1150–1195）、`domain/services/chat/` 的 `params.rs`（全文）、`sampling.rs`（95–175）、`mod.rs`（113–247）、`streaming.rs`（155–289）、`gbnf.rs`（14–83、636–660）、`schemas/chat.rs`（664–735）、`infra/agent/rollout_persistence.rs`（57–117）、`bin/slab-server/src/api/v1/agent/handler.rs`（255–527）、`slab-gpu-memory-scheduler/src/scheduler.rs`（254–263）、ggml/llama `engine.rs`（160–191、255–283）; 本机 cargo registry 里 genai 0.6.5 的 `chat/chat_stream.rs`、`webc/{web_client,event_source_stream}.rs`、`client/{builder,web_config}.rs` 与各 streamer 的结束分支，tonic 0.14.6 的 `transport/channel/endpoint.rs`。

*页面层（只做完一部分）:*

- `packages/slab-core/src` 逐行通读: `harness/turn-items.ts`、`harness/turn-input.ts`、`harness/conversation-controller.ts` 的 1–528 行、`ui-state/server-storage.ts`、`platform/plugin-host.ts`、`media/task-api.ts`、`models/config.ts`、`platform/create-ports.ts`、`platform/detect.ts`、`infra/tauri/plugin-host-bridge.ts`、`infra/tauri/media-file-adapter.ts`、`workspace/artifact-path.ts`。盘点时没列进任何名单的小文件也读了: `platform/image-src.ts`、`platform/notifications.ts`、`infra/web/media-file-adapter.ts`、`infra/{tauri,web}/{image-src,file-dialog,window-chrome}-adapter.ts`、`api/error-description.ts`、`system/health.ts`。没读: `ports/index.ts`、`harness/index.ts`（纯类型 / 桶文件）与 `harness/testing/fake-websocket.ts`（测试替身）。
- `packages/slab-ui/src/pages` 读了: settings 的 `components/{structured-json-field,cloud-provider-field,setting-field-card}.tsx`、`utils.ts`（全文）、`schema.ts` 的 `parseStructuredJsonSchema` 一段; workspace 的 `hooks/use-workspace-page.ts`（全文）、`lib/workspace-services.ts` 的 131–300、539–578 行、`lib/workspace-editor.ts` 的 100–470 行; assistant 的 `components/sender.tsx` 的 310–445、490–505、626–660 行、`hooks/{use-assistant-new-chat.tsx,use-assistant-model-switch.ts,use-workspace-switch.ts}`、`lib/assistant-page-state.ts`; hub 的 `hooks/use-hub-model-catalog.ts` 的 196–420 行、`lib/model-download.ts`、`store/useHubModelDownloadStore.ts`; plugins 的 `hooks/use-plugins-page.ts` 的 90–500 行; task 的 `utils.ts`（全文）; image 的 `hooks/use-image-generation.ts` 的 28–40、287–481 行; setup 的 `hooks/use-setup.ts` 的 60–259 行。`video/hooks/use-video-generation.ts` 只看了函数与调用清单。
- `packages/slab-ui/src/pages` **这一轮没读到的**（约 2.9 万行）: workspace 的 `use-workspace-lsp.ts`、`workspace-language-client.ts`、`workspace-uri.ts`、`workspace-terminal-service.ts`、`use-workspace-confirm.tsx`、`use-workspace-editor-dirty.ts`、`workspace-page-utils.ts`、`monaco-theme.ts` 与全部 `components/*`（命令面板、控制台、workbench、git 面板、搜索面板、状态栏）; assistant 的 `index.tsx`、`assistant-chat-pane.tsx` 的其余部分、`use-harness-conversation.ts`、`use-assistant-header.tsx`、`use-assistant-model.ts`、`assistant-request-errors.ts`、`assistant-message-utils.ts`、`build-scroller-rows.ts`、`use-voice-input.ts`、`use-mic-recorder.ts` 与全部消息组件; settings 的 `index.tsx`、`cloud-provider-kinds.ts`、`display.ts`、`schema.ts` 其余部分; hub 的全部组件与 `index.tsx`; plugins 的全部组件、`plugin-manifest-preview.ts`、`utils.ts`; task 的 `index.tsx`、`use-task-list.ts`、`task-detail-dialog.tsx`; audio 全部（`use-audio.ts` 等）; video 与 image 的组件及其余 hook; setup 的 `setup-workbench.tsx`、`const.ts`。
- Flutter 逐行通读: `core/network/` 四个文件、`data/rest/rest_client.dart`、`data/local/connection_config.dart`、`core/app/connection_cubit.dart`、`features/settings/settings_cubit.dart`、`features/settings/autosave/request_body.dart`、`features/sessions/sessions_cubit.dart`。定点读: `features/settings/cloud/cloud_provider_field.dart` 的 96–135、186–222 行，`data/harness/harness_client.dart` 的 URL 构造与拨号两段。
- Flutter **这一轮没读到的**（约 1 万行）: `chat_screen.dart`、`turn_items.dart`、`composer_bar.dart`、`harness_types.dart`、`json_rpc.dart`、`harness_methods.dart`、`settings_page.dart`、`field_card.dart`、`structured_json_field.dart`、`settings_types.dart`、`model_types.dart`、`model_cubit.dart`、`model_repository.dart`、`model_status_label.dart`、`sessions_page.dart`、`connect_page.dart`、`setup_gate_page.dart`、`approval_banner.dart`、各消息卡片、`data/local/*_dao.dart`、`routes/*`、`core/app/locale_cubit.dart`。
- 为追调用方另读: `bin/slab-server/src/api/middleware/auth.rs`（全文）、`api/validation.rs` 的 `ValidatedJson`、`bin/slab-server/src/main.rs` 的 `validate_no_legacy_launch_overrides`、`packages/api/src/index.ts` 的 20–66 行、`crates/slab-config/src/descriptor.rs` 的条目清单、`crates/slab-config/src/settings/document.rs` 的 `CloudProviderConfig` 与 `ServerSettingsConfig`、`crates/slab-app-core/src/domain/services/plugin.rs` 的安装段、`crates/slab-app-core/src/schemas/{audio,images,video}.rs` 的请求结构与 `validation.rs` 的 `validate_absolute_path`; 本机 cargo registry 里 tungstenite 0.28.0 / 0.29.0 的 `src/protocol/mod.rs` 与 axum 0.8.9 的 `src/extract/ws.rs`。

*数据层与媒体任务（只做完一部分）:*

- 逐行通读: `infra/db/repository/media_task.rs` 的 1–646 行（其后是测试）、`domain/services/audio.rs`、`subtitle.rs` 的生产部分、`ffmpeg/runtime.rs`、`cloud_activation.rs` 的 30–424 行、`workspace/lsp.rs` 的 10–492 行（生产部分）、`infra/endpoint.rs` 的生产部分。
- 只读了一部分: `setup.rs` 的 136–560、700–735、783–915 行（没读 1–135 的环境状态与内嵌清单、560–700 的其余辅助函数）; `model/catalog.rs` 的 25–420 行（没读 416 行之后的校验与投影函数）; `video.rs` 的 40–329 行; `infra/model_packs/mod.rs` 只看了 `delete_model_pack*`; `crates/slab-utils/src/cab/fsops.rs` 只看了哈希比对的片段。
- **这一轮没读到的**: `repository/` 的 `model.rs`、`agent.rs`、`plugin.rs`、`memories.rs`、`model_config_state.rs`、`diagnostics.rs`、`chat.rs`、`exec_rule.rs`、`config.rs`、`mod.rs`（只 grep 了动态 SQL，两处 `format!` 的表名都是常量）; `domain/services/` 的 `model/config_document.rs`、`model/mod.rs` 的 67–575 行、`model/pack/{mod,source}.rs`、`model/runtime.rs` 471 行之后、`model/download.rs` 590 行之后、`session.rs`、`system.rs`、`settings.rs`、`backend.rs`、`ui_state.rs`、`plugin/{assets,scan,view}.rs`、`ffmpeg/{audio,remux}.rs`、`image.rs` 330 行之后、`workspace/file_system.rs`、`workspace/mod.rs` 其余部分; `infra/` 的 `model_packs/command.rs`、`runtime/host.rs`。
- 盘点时没列进任何名单、这次补读的: `crates/slab-cloud-provider/src/discovery.rs` 的 1–80 行。

*媒体后端:* 只做了一轮扫描（各 worker 里 `spawn_blocking` 与取消 / 超时相关调用出现与否），外加 `ggml/diffusion/worker.rs` 的 1–231 行; 其余没有逐行读: `ggml/whisper`、`ggml/parakeet`、`ggml/diffusion/engine.rs`、`onnx`、`candle/*` 的 worker、`backends/mod.rs`，以及 `domain/services/` 与 `application/services/` 下的各媒体服务。扫描看到的: whisper / parakeet / onnx / candle 的 worker 把同步的引擎调用放进了 `spawn_blocking`; 这些文件里没有任何取消或超时的处理。

*网关与桌面宿主的小尾巴:* 定点读 `bin/slab-server/src/api/v1/{video,subtitles,backend}/handler.rs`（过滤掉 utoipa 注解后的正文）与 `bin/slab-server/src/error.rs` 的状态码映射; `bin/slab-app/src-tauri/src/audio_temp.rs`、`paths.rs`（全文）、`diagnostics.rs`（只看了函数与调用清单）。`plugins/types.rs` 没读。为追调用方另读: `crates/slab-app-core/src/schemas/{video,audio}.rs` 的校验注解、`bin/slab-server/src/api/v1/setup/handler.rs` 的 provision 处理器。

**第五阶段的结论:** 三块"只覆盖一部分"的区域里，推理运行时与 Agent 服务层的尾巴读完了; 页面层读了 slab-core 的全部与 slab-ui / Flutter 里逻辑最集中的那一部分（约三分之一）; 数据层读了媒体任务、安装流程、云模型目录、工作区 LSP 这几条; 媒体后端只扫描了一遍。合计新增 12 条、并入 6 处、新增 4 项待确认。仍然没读的逐文件列在上面，**这一轮之后本文件依旧不是全项目的缺陷清单**。

不在这轮范围里、三个阶段完全没有审过的: `crates/slab-agent` 的其余部分与 `infra/agent/` 的记忆、子代理、rollout 各文件，`packages/slab-desktop` / `slab-web` / `slab-components` / `slab-plugin-*`，`plugins/*` 源码。

**批次 0 的修复（2026-11-28，从 `225a9aa7` 切出分支 `fix/logic-defects-batch-0`，同日经 PR #294 合入 `main`）** 的条件与前几个阶段不同: 这个会话可以改代码、可以运行构建与测试，Agent 不可用，全部在主循环里完成。每一条都先把证据链接重新读一遍核对代码，再按"先写一个会失败的测试、再修到通过"推进; 条目里凡写"修改前的复现"的，都是在未修改的代码上实际跑出了失败，只有 HOST-01 没有留下这样的记录。SBX-04 在这台 Windows 机器上只做了类型检查，测试没有运行。跑过的命令与数字见最终报告 3.3 的"批次 0 的验证结果"。

批次 0 改动过的文件如下。没修的条目里引用这些文件的行号以 `225a9aa7` 为准，现在已经对不上: `bin/slab-server/src/api/middleware/trace.rs`（另新增 `trace/tests.rs`）、`bin/slab-server/src/api/v1/tasks/handler.rs`、`bin/slab-server/src/main.rs`、`bin/slab-js-runtime/src/infra/deno/mod.rs`、`bin/slab-runtime/src/infra/backends/ggml/llama/{engine,kv_cache_store}.rs`、`bin/slab-app/src-tauri/src/plugins/ws_client.rs`、`crates/slab-app-core/src/domain/services/chat/gbnf.rs`、`chat/local/reasoning.rs`、`domain/services/plugin.rs`、`plugin/package.rs`、`plugin/tests.rs`、`domain/services/task/mod.rs`、`crates/slab-app-core/src/infra/agent/event_hub.rs`、`infra/plugin_runtime/host_api.rs`、`crates/slab-config/src/pmid_service.rs`、`crates/slab-linux-sandbox/src/landlock.rs`、`crates/slab-plugin/src/{lib,registry}.rs`、`crates/slab-utils/src/thinking_markers.rs`、`flutter/slab-mobile/lib/data/harness/harness_client.dart`（另新增 `test/data/harness/harness_client_test.dart`）。其中 `main.rs` 被 SEC-07 引用，`harness_client.dart` 被 SEC-07、FE-01、MB-02 引用。

合入时 `lint:rust` 是红的: 批次 0 新增的测试代码触发 clippy 9 处，直到收尾的全量 lint 才暴露。2026-12-04 在分支 `fix/logic-defects-batch-0-followups` 的提交 `b7a72c3f` 里改掉（只动测试代码，不改行为），并在本文件和最终报告里补上批次 0 的状态。以后的每一轮: 每修完一条就对涉及的 crate 跑一次 `cargo clippy -p <crate> --all-targets -- -D warnings`。

## 7. 处理顺序

统一的处理顺序在[最终报告](logic-defect-scan-2026-11-27-final-report.md)第 3 节的"修复路线图"里（分批、批次之间的依赖、改动集中在哪些文件、怎么验证），以那里为准。摘要:

| 批次 | 目标 | 条目 |
|---|---|---|
| 0 | 单点止血，改动都很小且互相独立（已修复，2026-11-28） | SEC-03、SEC-05、RUN-11、RUN-12、RUN-08、DB-01、DB-02、SBX-04、PLG-01、PLG-02、PLG-08、PLG-09、HOST-01、MB-01、CFG-01、EVT-01 |
| 1 | 网关的信任边界与沙盒闸门 | SEC-02、SEC-01、SEC-06、SEC-07、SEC-08、HOST-02、SBX-01、POL-02 |
| 2 | 沙盒在各平台落实 | SBX-02、SBX-03、SBX-05、SBX-06、SBX-07、SBX-08、POL-03 |
| 3 | 模型生命周期状态机（已修复，2026-12-06） | RUN-05、RUN-06、RUN-14、RUN-15、FE-01、RUN-04、RUN-02、RUN-16、RUN-17、RUN-18、RUN-20 |
| 4 | 会话 KV 复用 | RUN-03、RUN-07、RUN-09、RUN-10 |
| 5 | 工作区切换、审批规则与审批恢复（已修复，2026-12-13） | POL-01、SVC-02、CFG-02、RUN-01、MB-02 |
| 6 | 插件隔离模型（已修复，2026-12-13） | PLG-03、PLG-04、PLG-05、PLG-06、PLG-07、HOST-03、HOST-04 |
| 7 | 其余收尾 | SEC-04、AGT-01、UI-01、UI-02、UI-03、UI-04、RUN-13、SVC-01、SVC-03、SVC-04、SVC-05、DB-03、RUN-19 |

POL-04 已撤销，不需要处理。

<details>
<summary>三个阶段各自留下的处理顺序（已被上面的统一版本取代，留档）</summary>

### 旧版: 分阶段处理顺序

1. **SEC-02 + SEC-01** 一起做：在 `api::build` 上统一挂鉴权，在 WS 升级处加 Origin 校验、HTTP 加 Host 校验。改动集中在 `api/mod.rs` 与五个 WS 入口，收益最大。
2. **SEC-03**: trace 中间件改为条件缓冲。顺带解决 SEC-05（不再无条件记录请求体）。
3. **POL-01 + SVC-02**: 同一个根因，工作区切换应重建"按工作区初始化"的全部状态（策略规则集、设置提供方）。
4. **FE-01**: 服务端 `turn/start` 立即应答，或客户端对这两个方法放宽超时。
5. **CFG-01 + CFG-02 + HOST-01 + MB-01**: 各自是局部修改，互相独立。
6. 其余 Medium / Low 项按区域顺带处理。

**第二阶段新增条目的处理顺序:**

1. **SBX-01**（与 SEC-02 / SEC-01 相邻）: 让"驱动为 `None`"真正拒绝执行，并在界面上标明当前会话有没有沙盒。这一条同时决定了下面几条沙盒问题在默认状态下有没有实际影响面。
2. **SBX-03 + SBX-04**: 把 `protected_path_names` 落到各平台的 OS 层（Windows 传进 `PrepareContext`、bwrap 对不存在的目录占位、Landlock 的 ReadOnly 分支拆开）；工作区页调 git 时指定空的 hooks 目录。改动都集中在沙盒 crate，彼此独立。
3. **PLG-01 + PLG-02**: `bun install` 加 `--ignore-scripts` 并限定触发条件；JS 插件的 `fetch` 客户端关掉自动重定向。各是一处局部修改。
4. **SBX-05**: 把网络做成显式设置，并去掉 `http://` 子串判定。它同时影响 Windows 上的误拒与 Linux / macOS 上 FullAccess 不可用。
5. **DB-01**: 启动时对账一次运行中的任务。
6. **PLG-04 + PLG-05 + PLG-06** 一起看: 三条都源于"插件与宿主共用一条流 / 一个进程"，改传输与隔离模型时一并处理。
7. **SBX-02、PLG-03、RUN-01** 属于"承诺大于实现": 短期先在文档与界面如实标注，再决定补实现还是降级承诺。
8. 其余（SBX-06 / 07 / 08、DB-02、RUN-02、UI-01、PLG-07）按区域顺带处理。

**第三阶段新增条目的处理顺序:**

先单独处理 **RUN-11**: 给编译器加上限是局部修改，却是这一批里唯一一个请求就能让服务进程退出的。

1. **RUN-03**: 复用计划里带上"快照已覆盖的图片数"。改动集中在 `plan_session_reuse` / `prepare_managed_session` 与 `inference_stream` 的调用处，是多模态对话能否多轮可用的前提。
2. **RUN-05 + RUN-06** 一起做: 都是加载路径没有照顾在途状态。加载前做忙检查，失败时复位状态，卸载遇到 `ModelNotLoaded` 按"本来就没加载"处理。
3. **RUN-04**: 量化挪出推理 worker 并放宽等待上限；顺带决定 unary 推理要不要保留 300 秒硬上限。
4. **RUN-08**: 恢复失败时删掉快照并回退新建会话。一处局部修改，能避免线程被一份坏快照卡死。
5. **RUN-09**: 属于"承诺大于实现"（`n_seq_max = 64` 暗示可以并发，容量却只够一个会话用满）。短期先在准入处拒绝放不下的新会话。
6. **RUN-12**: 把运行时里已经修好的 `trailing_partial_stop_len` 同步到 app-core。
7. **MB-02**: 服务端在 resume 时重发仍然挂着的审批与问卷请求，新开的窗口也能因此接上; 在那之前移动端先不要在重连时清空它们。
8. **UI-02**: 让 `EventSource` 自己重连，永久失败时退避重建监听。
9. 其余（RUN-07、RUN-10、RUN-13）按区域顺带处理。

</details>
