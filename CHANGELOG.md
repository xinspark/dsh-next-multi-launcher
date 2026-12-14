# 更新日志



格式参考 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，
版本号遵循 [语义化版本](https://semver.org/lang/zh-CN/)。

## [1.1.8] - 2026-12-15

### 变更

- **适配 DSH-NEXT `2.0.28-next` / 内核 `0.3.0-rc.2`**：指针 / `desktop-next-last-home.json` /
  `DSH_DESKTOP_NEXT_HOME` 优先级 / 数据目录确认框 / `--next-safe-mode` / host 启动参数 / 单实例锁
  逐条复核**均未变化，启动器代码零改动**。运行中的 2.0.28 实例命令行实测仍可反推出 home
  （`--user-data-dir=…\electron-user-data`、host 含 `--expose-internals` + `\profiles\desktop`）；
  已装 1.1.7 启动时自动把 `versions\2.0.24-next` 改名为 `2.0.28-next` 并把 8 个实例的版本字段回填。
- **设计 token 重抽**：1249 → 1294（+49 / −4 / 5 个值变化，dark 271 → 274）。删掉的 4 个与改值的 5 个
  均未被启动器自有样式引用；282 个 `var()` 引用在新名册下全部命中。

### 修复

- **`tools/extract-tokens.mjs` 不再写死 primitives CSS 路径**：2.0.28 把 `Menu / HoverCard / FileTypeIcon.module.css`
  从 `…/dsh-client-ui-primitives/lib/` 搬到了 `src/client/`，旧路径读不到时会静默产出一份
  `parts: 0`、`metrics: []` 的残缺 lock。现在按 asar 索引在包内寻址（`src/client` 优先、`lib` 次之，
  命中路径写进 `lock.parts[].source`），parts 与 metrics 共用；必需片段缺失/读取失败时非零退出、
  不覆盖任何基线。
- **`tools/verify-tokens.mjs` 规则 C 查应有片段名单**：不只核对"锁里已有的 parts"，还要求
  `Menu.module.css`、`HoverCard.module.css` 必须在列，防止丢一份仍能通过。
- `design/parts/` 两份参考副本按新上游内容更新（Menu 11,691 → 13,222 B，HoverCard 2,318 → 4,673 B）。

### 文档

- `compatibility.md`：新增 `2.0.28-next / 0.3.0-rc.2` 行与「2.0.28 这一版动了什么」，行号引用改为
  2.0.28 快照（`lib/main.js:4848` 根、`:7966` 调用；host 参数在 `lib/host-process-<hash>.js`），指纹表更新。
- `data-format.md` 示例版本改为 `2.0.28-next`。

## [1.1.7] - 2026-11-28

### 修复

- **「下载源加载失败」只出现在正式渠道，且错误信息无法定位**：正式与预览各自向同一个
  `/releases` 地址发一次请求（每次约 600 KB），10 秒超时覆盖整个响应体；任一条连接被
  代理/中间设备截断，就只剩 `error decoding response body` 这句外层文案——真正原因在
  error 的 source 链里，被丢掉了。现在：两条渠道**共用一次请求**（新增 `catalog_pair`）；
  失败时的错误文本带上"经某前缀 / 不经前缀 + 状态码 + Content-Type + 已读字节数 + 错误链"；
  加速前缀失败自动**不经前缀再试**；刷新失败时保留上次成功的清单，并在界面上标注"上次成功 HH:MM"。
- **加速前缀疑似"清不空"**：输入框的 placeholder 本身就是真实镜像地址
  （`https://gh-proxy.com/`），与预设按钮同值，"空"与"已填"在视觉上无法区分。
  现在 placeholder 改为「留空 = 不经加速前缀」，输入框只显示真实值；
  「清空」按钮改名「不经前缀（清空）」。
- **加速前缀默认值**：按其设计意图默认用 `https://gh-proxy.com/`（新配置生效；旧配置里
  显式写成空串的仍保持不经前缀）。配合前面的兜底策略，代理失效不会让整块功能不可用。

- **保存后仍显示「有未保存的修改」**：后端会对输入的加速前缀、数据目录树根、默认数据目录做归一化
  （去尾部 `/` 或分隔符），而设置页拿**草稿**与**已保存值**比较，于是永远"脏"：保存按钮下不去、
  再点保存也没有变化。现在 `config_set` 的返回值（落盘后的配置）会回填草稿，设置页保存后即同步。
- - **点一下预设就"脏"**：后端保存时会把加速前缀的尾部 `/`、目录的尾部分隔符归一化，
  而设置页此前拿**草稿原文**与**已保存值**比较——`https://gh-proxy.com/` 与
  `https://gh-proxy.com` 被判成两个值，于是"再次点相同的快捷填充"依旧提示有未保存的修改。
  现在草稿、预设、比较、提交四处用同一套归一化规则。
- **版本页入口指错仓库**：原生 DSH 的「打开 Releases / GitHub」原先指向 DSH-NEXT 与启动器自己的仓库。
  现在两条渠道各给各的：NEXT → `anywhere-labs/dsh-desktop` + 官网 `dshdesktop.cn`；
  原生 DSH → `deepseek-ai/deepseek-harness` + 官网 `deepseek.com/harness`（新增「前往官网」按钮）；
  原生渠道不再摆两个"—"，改为「官网只提供最新版」。
### 变更

- **默认数据目录改为四态，双击习惯不再被"改树根"带走**：新增 `defaultHomeMode`——
  `native`（原生 DSH 的 `%USERPROFILE%\.dsh`，出厂默认）/ `root`（跟随数据目录树根）/
  `custom`（自定义绝对路径）/ `last`（**上次用过**：不还原指针，双击图标进上次使用的环境）。
  之前是拿 `defaultHome` 与「旧根 + \.dsh」比相等来"猜"跟随，而出厂值恰好等于它，
  于是初始化向导里一改树根就把默认环境一起搬走。
- `apply_home_root` 只在 `root` 模式重算；`config_set` 允许留空（= `last`），只有 `custom`
  才校验绝对路径；「恢复默认」按钮在 `last` 模式下禁用并说明原因。
- 旧配置没有 `defaultHomeMode` 时按值推断（空 → last，等于原生目录 → native，
  等于 `<树根>\.dsh` → root，其余 → custom），无需手改 `app.json`。
- 设置页把默认数据目录换成一个四选一 + 只读推导值（`native`/`root` 不可手填，`custom` 才可编辑）。

### 网络

- **双击启动时不走系统代理**：reqwest 的系统代理分两半——环境变量属于默认特性，Windows 注册表
  （「Internet 选项」里的 `ProxyEnable`/`ProxyServer`）属于 `system-proxy` 特性；本仓库之前
  `default-features = false` 且没开它，于是从桌面/资源管理器启动（没有 `HTTP(S)_PROXY`）时是裸连，
  取不到 GitHub 清单。现已打开该特性：环境变量优先，注册表兜底，`ProxyOverride` 自动当 `NO_PROXY`。
- 请求超时拆成连接 5 s / 整体 20 s（原先是 10 s 覆盖整段约 680 KB 响应体，经代理读一半就断）；
  传输层与解码失败**原地重试一次**，HTTP 4xx/5xx 不重试。
- 版本目录与更新检查的失败现在写进 `launcher-YYYYMMDD.log`（WARN，带完整错误链）；
  文案把所有"直连"改成"不经加速前缀"，并在设置页与版本页说明"仍会走系统代理"。

### 测试

- 单测 89 → 94（一次载荷切两渠道、镜像前缀拼接、默认目录四态推断/同步/还原目标）；
- `tools/e2e.mjs` 仍为 22 条。

## [1.1.6] - 2026-11-28

### 修复

- **换包（解包目录）形态的安装树被误判为无效**：Purge 一类工具会把 `resources\app.asar`
  移走、换成解包的 `resources\app\` 目录（Electron 原生支持这种入口——换包后运行中的渲染进程
  命令行就是 `--app-path=…\resources\app`）。启动器原先只认 `app.asar`，于是版本页显示
  「无效：缺少 resources\app.asar」，新建实例与改版本被 `E1004` 挡住。
  现在新增 `appmeta.rs`：按 Electron 的顺序（`app.asar` → `app` → `default_app.asar`）解析入口，
  版本号、内核版本、`valid` 判定都从命中入口的 `package.json` 读；
  `versions.rs` / `store.rs` / `discover.rs` / `errors.rs` 里四处重复的判据统一收口。
  `VersionInfo` 新增 `appKind`（`asar` / `dir` / `none`），版本页对解包态显示中性的「解包目录」徽标。
- `E1004` 文案改为「缺少 DSH NEXT.exe 或 app 入口（app.asar / app 目录）」。

### 测试

- 单测 84 → 89（`appmeta` 四条解析路径、解包版本树扫描、换回 asar 后立刻改判）；
- `tools/e2e.mjs` 19 → 24：A8（解包目录形态三条）+ A9（`last` 模式启动后指针停在该实例）。

## [1.1.5] - 2026-11-19

### 变更

- **适配 DSH-NEXT `2.0.24-next` / 内核 `0.2.2-rc.5`**：指针、`desktop-next-last-home.json`、
  `DSH_DESKTOP_NEXT_HOME` 优先级、数据目录确认框、`--next-safe-mode`、host 启动参数、单实例锁
  逐条复核后**均未变化，无需改代码**。设计 token 仍 1249 个且值逐项相同，只把 asar 指纹
  （sha256 `3bccf05a…`、索引 28904 → 28922 条）推回 `design/tokens.lock.json`、
  `src/styles/tokens.css`、`design/controls.md`。实测：真实 2.0.24 实例的命令行仍能被 `scan.rs`
  反推出 home，`--e2e-status` 读到 `shell 2.0.24-next` / `kernel 0.2.2-rc.5`。
  版本树是原地升级的，`versions\2.0.24-next` 由启动时的 `reconcile` 自动改名并回填实例版本字段。

### 修复

- `tools/extract-tokens.mjs` 现在拒绝未知参数并给出可用参数表。此前写错参数（例如把核对写成
  `--check`）会被静默忽略，然后按默认路径**覆盖** `design/tokens.lock.json` / `design/controls.md`
  / `src/styles/tokens.css`——本轮实际踩到一次，靠 `pnpm verify` 抓到 lock 缺 `generatedCss`。
- `pnpm tokens` 补上 `--css src/styles/tokens.css`（与 `tokens:css` 合并为一条）；少了它 lock 一定缺
  `generatedCss`，`pnpm verify` 必 FAIL。

## [1.1.4] - 2026-11-15

### 新增

- **文案门禁** `tools/check-i18n.mjs`（`pnpm check:i18n`，已接入 CI）：字典是"手写两遍"的结构，
  缺键不报错、只静默回落成另一种语言。五条规则——键集对称、同字典内不重复、占位符集合一致、
  `en` 值零中日韩字符（`header.lang` 白名单）、代码里 `t('…')` 引用的键必须存在。
  当前 302 键一一对应、代码引用 270 键全部命中。
- **真机多开验收脚本** `tools/accept-real.ps1`：把"真实 DSH-NEXT 窗口多开"里能自动化的部分
  （`--selftest` 指针可写 → A 启动且指针还原 → B 启动后两个 home 同时在线 → 重复启动得 `E1003`
  且指针未动 → 优雅停 / 强制停 → 无残留 → 指针文件逐字节复原、测试实例与 home 已删）固化成
  一条命令；剩下的"两个窗口、无「数据目录与上次不同」弹框、重启菜单"仍是人眼项，脚本结束时会列出来。
  末尾的 A8 顺带判定"上游认不认私有 `%APPDATA%`"。
- **实例注册表 `ipc\\instances.json`（1.2 地基，W1a）**：启动器是唯一知道全部实例的进程，
  插件是唯一知道会话归属的一方，两者之间只走这个文件（不开端口、不开服务）。
  结构见 `docs/reference/data-format.md` §6；组装是纯函数（`ipc::build`），落盘原子写、
  按 id 排序、大小写与尾斜杠不敏感的 home 比较，6 项单测覆盖。
  `--ipc-write` 可不开窗口写一份真实注册表（联调/排障用）。周期写（W1b）与插件（W2）见
  `docs-private/plan-1.2-work-protocol.md`。
- **`isolateAppData` 实验位（默认关闭）**：给每个实例一份私有 `%APPDATA%`
  （`<数据目录>\appdata\<id>`）并注入 `DSH_DESKTOP_NEXT_HOME=<home>`。上游把定位文件与
  last-home 放在 `app.getPath('appData')` 下（`lib/main.js:3030` / `5681`），**如果** Electron
  认这个环境变量，实例内重启就会读到自己那份指针 —— 「DSH 内部重启非默认实例会落回默认环境」
  的根因随之消失。全局指针**照写**做兜底，因此该开关不改变现有行为；是否真的生效需真机判定，
  取证与后续（默认值、去掉指针还原、放开串行队列）见 `docs-private/decision-appdata.md`。
  **2026-11-15 实机判定：上游不认这个变量**（私有目录为空），故保持默认关闭。
  替身进程也按上游顺序解析 home（定位文件 > `DSH_DESKTOP_NEXT_HOME` > 默认），e2e 用例 A7 覆盖。

### 修复

- **真机验收脚本被无关的实例状态拦住**：`accept-real.ps1` 原来拿 `--selftest ok` 当闸门，而它还会
  把**每一个实例**拿到当前版本树下校验。拿仓库这份二进制跑真实数据目录时，那些引用安装态 tag 的
  实例必然 `E1004`（仓库 `versions\` 里的登记名与安装态不同），于是 A0 直接中止。现在闸门只由真正
  影响启动的项决定（paths / config / versions / atomicWrite / 指针可写），
  "实例无效"与"登记名≠真实版本"降级为 INFO，并说明与本次验收无关。
- `--e2e-status` 新增 `staleVersions`：把"`versions\<tag>` 的安装树实际是别的版本"点出来
  —— GUI 启动会改名对账，CLI 不会，这正是上面那次误判的来源。
- `--selftest` 的 `instances` 项本身保持严格（它对"登记是否自洽"有诊断价值），只是不再被当成
  验收前提。
- **`design/controls.md` 头部的基线 asar 路径又写死了本机绝对路径**：`tools/extract-tokens.mjs`
  只有 lock / css 走了 `portablePath()`，controls.md 这条漏了，于是生成物里出现
  `E:\FXS\APP\DSH NEXT\resources\app.asar`（与 1.1.0「生成物不再记录本机路径」的承诺矛盾）。
  改为 `<install>/resources/app.asar`，并重抽一次确认 `tokens.lock.json` / `tokens.css` 逐字节未变。
- **`pnpm` 构建脚本放行名单静默失效，连带整条脚本链不可用**：pnpm 11 只认
  `pnpm-workspace.yaml` 的 `allowBuilds`（映射），旧的 `package.json` 的
  `pnpm.onlyBuiltDependencies`（数组）被忽略且不报错，install 结尾抛
  `ERR_PNPM_IGNORED_BUILDS`；而 `pnpm check` / `pnpm build` / `pnpm tauri build` 前置的依赖
  校验会先跑一次 install，于是全部失败。改为 `allowBuilds: { esbuild: true }`，并补
  `engines.pnpm >= 10`。

### 文档

- `docs/testing.md`：新增 §1.3.3 文案门禁；§3 的真机验收改为"脚本 + 三条人眼项"；
  §4「复跑全部」补两道门禁。
- `docs/guide/troubleshooting.md` §2：补"进程被会话限制，不是 ACL"的判据与处理
  （同目录 `New-Item` 能写、启动器写不了 → 受限会话；现象是 `E1001` + `拒绝访问。 (os error 5)`）。
- `CONTRIBUTING.md`：pnpm 版本要求、`onlyBuiltDependencies` 新位置、pnpm 11 要求 purge
  `node_modules` 时的三种处理。

## [1.1.3] - 2026-11-14

### 变更

- **适配 DSH-NEXT `2.0.23-next` / 内核 `0.2.2-rc.3`**：设计 token 由 1191 增至 **1249**（+69 / −11），
  `design/tokens.lock.json`、`design/controls.md` 与 `src/styles/tokens.css` 重新抽取；
- **上游 parts 由 5 份减到 2 份**：`scrollbar.css` / `focus.css` / `corner-shape.css` 在 2.0.23 已不再提供。
  本仓对应的两处样式（滚动条、焦点环）原本就是 `base.css` 里的手工移植，因此只删除参考副本与文档措辞，样式行为不变；
- 依赖契约逐条复核：指针与 `desktop-next-last-home.json`、数据目录确认框、`--next-safe-mode` / `safe-mode`、
  宿主进程 `--expose-internals … lib\host.js … <home>\profiles\<profile>` **均未变化**，启动器无需改代码。

### 说明

- 真机多开验收尚未完成：本次只在无窗口环境里核对了契约、版本扫描（`shell 2.0.23-next` / `kernel 0.2.2-rc.3`）
  与门禁；升级后建议起一个实例确认状态、指针还原与「数据目录与上次不同」不再出现。

## [1.1.2] - 2026-11-06

### 新增

- **启动器有新版本时的顶部绿色提示**：更新检查发现新版本后，主界面顶部出现一条绿色横幅
  「检查到启动器版本更新，请前往设置页进行版本更新」，右侧「前往设置」直达设置页；
  已经在设置页时不再重复提示。配色复用原生 `state-success-*` 表层色
  （`state-success-tertiary` 底 + 40% `state-success-primary` 描边），几何与全站黄条/红条
  同一套 approval 块。仍然只提示、不下载、不替换文件（与「关于更新」的既有口径一致）。
- **顶部横幅加了优先级与上限**：按 `danger > warn > info > success` 排序，最多同时显示 2 条，
  其余折成一行「还有 N 条提示」（可展开）。最坏曾有 5 条同时成立（约 240px 高），
  把启动页列表压掉三分之一。
- `tools/check-topbar.mjs`（`pnpm check:topbar`，已接入 CI）：静态门——两条 chrome 必须
  `flex: none` + 固定 40px + `padding: 0 20px`、两条等高、提示条不得再出现 `min-height` 兜底、
  横幅上限常量仍在。

### 变更

- **移除设置项「启动时静默检查一次」**：更新检查已与版本目录合并进同一个刷新器
  （启动一次 + 之后每 10 分钟一次），这个开关既不改变启动时那次检查，也不再影响其它路径，
  留着只会让人以为「关掉就不检查了」；`localStorage` 里的 `dshla.autoUpdate` 从此不再读取。

### 修复

- **顶部提示条与指针条的高度会随视图漂移**：两者都是 `.app`（flex 列）的子项、高度靠内容撑，
  页面内容一长就被按 flex-basis 比例压缩——同一构建在三个视图里实测出 44 / 40 / 30 三种高度
  （设置页最矮），指针条还因为 `overflow: hidden` 没有下限，极端情况下会被压到裁掉路径文字。
  现在两条都 `flex: none` + 固定 40px + 通栏 20px 内边距，合起来是整块 80px 的窗口 chrome；
  提示条的 `min-height: 30px` 兜底已删（它正是"被压到 30px"的来源）。
- **提示条文本补 `title` 全文**：单行省略此前没有任何办法读到完整文案（两条签名说明最长）。

## [1.1.1] - 2026-11-05

### 变更

- **适配 DSH-NEXT `2.0.22-next` / 内核 `0.2.2-rc.1`**：设计 token 由 1158 增至 1191
  （+34 / −1 / 33 个改值），`design/tokens.lock.json` 与 `src/styles/tokens.css` 重新抽取；
  菜单表面 `--dsw-menu-surface-fill` 随之更新（浅 `#f8f9fa94 → #fcfdfeb3`、深 `#43454a73 → #303136a3`）

### 修复

- **原地升级后版本页仍显示旧版本号**：`versions\<tag>` 的目录名是登记那一刻写死的，
  DSH-NEXT 原地升级只换掉链接目标里的内容，于是版本页停在旧号、实例版本字段也跟着过时、
  「在线下载」认不出新版本已安装（旧版本反倒挂上「已安装」）。启动时对账
  （`versions::reconcile`）：把链接改名成 asar 里的真实版本号，引用旧 tag 的实例一并改过来；
  真实目录不改名，新版本号已有登记则跳过
- **切换实例被「数据目录与上次不同」模态拦住**：DSH-NEXT 除指针外还维护
  `desktop-next-last-home.json`，两者不一致就弹框，且默认按钮「改用上次的目录」会把这次启动
  改回上一个实例（接着就是 `E1005` 超时）。新增 `pointer::LastHome`：与指针同写、失败同回滚、
  成功后一起还原成默认 home
- **指针备份无限增长**：`.launcher-bak[N]` 只是诊断用途，实测在 home 目录攒到 39 份。
  旧值改为只留在内存里用于回滚，目录里不再落备份文件

## [1.1.0] - 2026-11-03

### 变更

- **样式改造：以原生「插件详情页」为标尺**。逐项对齐原生控件的几何、字阶与表面，
  规格与取证见 `docs-private/样式改造.md`（原生 CSS 真值存档在 `docs-private/ref-plugin-detail-css.txt`）：
  - 圆角按元素层级分档：卡片 `8 → radius-lg(16)`、输入框 `8 → radius-md(12)`；
    此前控件层几乎全用 `radius-sm`，是"不像原生"的最大单一来源
  - 输入框对齐原生 `Input`：描边 `border-l3 → l4`、底色 `bg-layer-2 → bg-layer-1`、内边距 `10 → 8`；
    卡片内边距 `12/14 → 12`、间距 `10 → 8`
  - 页标题 `15px/600 → 20/28/500`（原生 `pageTitle`）；向导标题 `15/600 → 18/26/600`（原生 `wizardTitle`）
  - 13 处裸 `font-size` 改为 token 或「原生档位 + 显式行高」，`font-weight: 700` 收回 600
  - 顶栏视图切换、版本渠道切换、语言、主题统一成原生 `SegmentedControl` 形态：
    轨道 `radius-md` + `interactive-bg-hover`，选中项是抬起的 `bg-layer-1` 胶囊 + `shadow-lv1`
  - 顶部提示条改为原生 `guide` 块（`border-l4` + `radius-lg` + `bg-layer-1`）；
    黄条 / 红条改为原生 `approval` 块（`radius-lg` + `warn-tertiary` 底 + 40% 混色描边）
  - 「下一条」由裸文字按钮改为小号 ghost 规格（24px / `radius-sm` / `border-l3`）
  - 焦点环改走 `--dsw-focus-ring-color` + 输入模态分流（鼠标点击不画环、键盘导航才画）；
    补 `prefers-reduced-motion` 降级；折叠条改由 `aria-expanded` 驱动箭头旋转
- **两类浮层分清楚**（此前一律按同一种画，导致"半透明看得见穿"）：
  - 菜单（重启等）用官方 **MenuSurface 三件套**：`--dsw-menu-surface-fill` + `blur(40px) saturate(150%)`
    + `elevation-prominent`；行高 32px / `radius-md` / 16px 图标位
  - 选择器（版本等）用 **registry 浮层**：`registryToggle` 闭合态 + `registry` / `registryOption` 展开态
    （选中行加粗 + 对勾）；原生 `<select>` 的弹出列表无法上样式，已由 `SelectMenu.svelte` 取代
- **顶栏改三列栅格**：左右各 `1fr`、中间 `auto`，分段控件永远停在窗口正中，
  不再随右侧按钮数量（启动页多一个「新建实例」）左右漂移
- **页头位置统一**：指针条与全部横幅上移到三视图共用区，启动视图补上 `page-head`
  （标题「启动」+ 运行中/实例数）；三视图标题实测落在同一个 y 与左边距
- 补原生 `Switch`（36×20 / 16 拇指 / 状态键在 `aria-checked`）：设置页「恢复指针」「自动检查更新」
  由复选框换成开关；**多选**（版本候选、删除确认）继续用 `checkbox`，按原生 `Checkbox` 对齐 16×16 + `accent-color`
- **图标**：新增原生图标渲染口，path 逐字取自 `dsh-client-ui-primitives` 的 `Icon*Artwork`
  （16×16 / `fill:none` / 描边继承 `currentColor`），替换 `✕`、`▾`×2、`▸`、`+` 四处字符图形
  （「新建实例」文案同步去掉前置加号）；重启按钮箭头改为 12px 原生 chevron
- 「新建实例」主操作用中号按钮（36px，原生 `Button.md`），与顶栏其余小号按钮区分层级

### 修复

- **菜单在窗口底部被裁**：详情面板底部那颗菜单总是向下开，开出窗口一半不可见。
  加 `position-try-fallbacks: flip-block`，空间不够自动向上翻
- **菜单悬停看不见**：`button:hover` 用了与浮层底色相同的 `bg-layer-2`，改成 `interactive-bg-hover`
- **横幅被拉成整屏高**：`.app` 原本写死 5 行栅格，而横幅数量在 0~7 条之间变化，
  多出来的一条会落进 `1fr` 行；改成纵向 flex + 内容区 `flex: 1`
- **版本页「本地导入」**的输入框占位符是开发者本机路径（且反斜杠被双重转义），改为字典文案；
  该行补上「选择目录」按钮

### 新增

- `tools/lint-css.mjs`（`pnpm lint:css`，已接入 CI）：样式门禁四条规则——禁裸颜色、圆角只用 token、
  **字号必须与行高成对**、字重不出界
- `src/lib/Icon.svelte` + `src/lib/icons.ts`：原生图标的唯一渲染口与 path 名册
- `src/lib/Switch.svelte`：原生开关
- `src/lib/SelectMenu.svelte`：原生风格下拉选择（替代原生 `<select>`）
- `src/lib/DirPickButton.svelte`：「选择目录」按钮，设置 / 向导 / 版本导入三处共用

### 维护

- **样式按层拆分**：`app.css`（1519 行）→ `base.css` / `chrome.css` / `panes.css` / `views.css`，
  导入顺序即层叠顺序；拆分前后声明序列逐条比对一致（1219 条）
- **生成物不再记录本机路径**：`extract-tokens` 的 asar 位置改为 `--asar` → `DSH_ASAR` → 常见安装目录，
  lock / controls / 生成的 `tokens.css` 头部只写可移植路径；
  `icon-linked` 同理（`DSH_APP_ICON`）
- 删除一次性宣传脚本 `tools/promo/`（引用私有路径与凭据文件）；测试夹具里的本机路径统一为中性示例

## [1.0.5] - 2026-11-03

### 新增

- **主题系统**：设置 → 常规里可选 `跟随系统 / 浅色 / 深色`，默认跟随系统；
  实现上 `system` 交给 CSS 的 `prefers-color-scheme`（token 里已有该分支），
  `light`/`dark` 用 `data-theme` 显式覆盖，保存后立即生效。
  **原生窗口外框**同步切（`apply_window_theme`，否则浅色界面会顶一个深色标题栏），
  **应用图标**也换成浅色变体（浅色底板 + 保留品牌蓝鲸鱼块）
- **换新图标**：蓝色底 + 白色 DSH 鲸鱼，右下角白色胶囊下标「NUL」（对齐 DSH-NEXT 图标的 NEXT 下标样式）；	auri icon 重新生成整套图标，exe 内嵌图标同步
- 顶部提示条启动时**随机**选一条开始轮播（此前固定从第 1 条开始，后面几条几乎看不到）
- **关于更新**新增常驻「前往浏览器下载」按钮（有更新时指向该 Release，否则指向 Releases 列表），
  并提示「下载后需要手动替换旧版本」——本启动器不自动替换文件
## [1.0.4] - 2026-11-03

### 变更

- **启动器数据目录移到「文档」**：`<文档>\DSH-NEXT-Multi`（跟随用户重定向，可能在 D: 或 OneDrive）。
  老位置的 `%LOCALAPPDATA%\DSH-NEXT-Multi` 会在首次启动时**搬一次**：同卷直接 rename，
  跨卷只搬配置/实例/备份/日志，缓存重建
- **在线状态统一刷新**：版本目录与「关于更新」一起拉——启动时一次，之后**每 10 分钟**一次；
  切换视图/渠道不再触发请求，其余时候只有手动「刷新」
- 设置页标签更明确：「实例数据目录」「新实例数据目录树根」「DSH-NEXT默认数据目录」「启动器维护」
- 版本页：`刷新` 按钮移到渠道 tab 同一行，标题行显示「上次刷新 HH:MM:SS」
- 首次拉取时 DSH-NEXT **正式 + 预览**一次拉齐，切 tab 不再等网络

### 修复

- **便携模式被误判为需要提权**：`needs_elevation` 原先用「数据目录是否等于标准路径」推断，
  导致自定义数据目录时横幅谎称「指针目录不可写」。现在只取决于指针目录能否写
- 向导副标题写着「四步」，实际是五步

## [1.0.3] - 2026-11-03

### 新增

- **三视图布局**：顶栏 `启动 / 版本 / 设置`，`#launch` / `#versions` / `#settings` 可深链；
  提示条跨三视图常驻；设置与导入从弹窗改为独立页面
- **版本页**：已登记版本、在线下载（DSH-NEXT 正式 / 预览 / 原生 DSH 三渠道）、本地导入三段合一
- **在线版本目录**：GitHub Releases 枚举（正式取 `-next`、预览取 `prerelease`），
  每条给出 tag / 日期 / 大小 / 是否已安装；原生 DSH 标注为「仅 latest、无公开哈希」
- **设置页**：常规（语言）、数据目录（树根 + 默认环境）、启动（超时 / 轮询 / 还原指针）、
  维护（打开数据/版本/日志目录、GitHub）、关于更新（检查更新 + 启动静默检查）、
  关于启动器（版本、MIT、求星卡片）；底部脏检测保存栏
- **检查更新**：`update_check` 命令（只提示不下载）+ `--check-update` 排障入口；
  版本号按数字段比较（`1.0.10 > 1.0.9`）
- **打开链接**：`open_url` 命令（仅允许 http/https），供求星、更新说明、下载页使用

### 修复

- **在线下载卡在「正在获取版本列表…」，既不成功也不失败**：
  原先在 `$effect` 里调用 `load()`，而 `load()` 会读并写 `catalogs` / `catalogErrors`，
  effect 被自己的写入反复触发形成微任务死循环，IPC 回包永远排不上队
  （转圈是 CSS 动画，所以看起来还在动）。改为挂载时拉一次，之后由切 tab / 重试显式触发；
  同一渠道已有请求在飞时不再重复发送
- **在线下载优先给安装包**：同一 release 同时挂安装包与便携包时按优先级挑选
  （`Setup` / `Installer` / 非便携 `.exe` → `.zip` → `*Portable.exe`），行内标注「安装包 / 便携版」
- **下载源请求不再冻界面**：`catalog_list` / `update_check` 改为异步命令 + 阻塞线程池。
  此前是同步命令（跑在主线程），GitHub 请求最长 10 秒会把窗口一起卡住，加载动画根本画不出来
- **原生 DSH 提示改正**：明确「本启动器不支持原生 DSH 的多开与版本导入」，
  不再误称安装后可用「自动扫描」导入
- **构建：关闭 JS/CSS 压缩**。vite 6 锁定的 esbuild 0.25.12 在压缩本工程产物时会在
  minifier 里段错误（`mangleIf` → `SimplifyUnusedExpr`，`unexpected fault address`），
  且与源码无关（HEAD 版同样崩、同一份源码时崩时不崩）。`build.minify: false` 后构建稳定；
  代价是 bundle 123 KB → 287 KB（桌面端本地加载，无实际影响）

### 新增

- **在线下载的加载态与失败态**：按渠道独立显示失败原因、可原地「重试」；
  GitHub 渠道失败时附国内网络说明；失败时「打开 Releases / GitHub」入口仍可用
- **新错误码 `E1013 下载源请求失败`**：此前任何目录错误都报成 `E1012 参数无效`（误导）；
  现在 GitHub 403/429 会被翻成「限流：未登录每小时 60 次，HH:MM 后恢复；也可用「打开 Releases」」
- **在线下载默认只列最新 3 个**，其余折叠（`展开全部 N 个` / `收起`）
- **`latest` 条目（实时，不写死）**：每次加载都用当次 GitHub 请求的结果现算——
  取最新 release 的版本号、安装包地址与内核版本，复制出一条 `tag=latest` 的条目；
  行内显示「应用 vX」+「内核 X」，和普通版本一样可下载
- **每个版本标注对应内核版本**：从 release 正文的 `上游版本：DeepSeek Harness vX` 实时解析
  （解析不到就留空，不猜）
- **下载加速前缀（设置里可改，默认空）**：GitHub 在国内不可用时，把安装包地址、
  **版本目录查询（API）**与**启动器自身更新检查**一起拼到该前缀后面
  （实测 `gh-proxy.com` 能代理 `api.github.com`，`ghproxy.net` 只代理下载不代理 API）。
  不写死任何第三方服务——免费加速随时会失效，失效就换一个或清空；
  命令行 `--catalog` / `--check-update` 也读同一份设置，排障时行为与界面一致
- **原生 DSH 行显示「内核 —」**：官网该渠道不公开内核版本
  （`latest.json`/`latest.yml`/`version.json` 全 404，安装器响应头只有 `Last-Modified`），
  悬停给出原因，而不是把字段留空
- **初始化向导（首次启动单页面板）**：① 语言（默认跟随系统）→ ② 环境体检 →
  ③ 默认数据目录树根（只做文件夹选择，留空=跟随系统默认）→ ④ 选 DSH-NEXT →
  ⑤ 实例（已有实例时说清楚，可「新建实例」直接跳主界面新建对话框）。
  从未完成/跳过时自动展开；「跳过」写入 `skippedAt` 后不再打扰；
  设置页「重新运行初始化向导」可随时重开。任何一步失败都不阻塞，底部按钮固定在面板底部。
  规格见 [docs/design-onboarding.md](docs/design-onboarding.md)

### 修复

- **`home_root` 允许留空**（= 跟随 `%USERPROFILE%`），此前留空会报 `E1012`
- **两处 i18n key 拼错导致界面露 key 名**：`version.removed`/`version.imported`
  应为 `versions.*`；另补齐 6 个只在中文里存在的 `versions.*` 英文文案
  （现中英各 287 条，无缺口）

### 移除

- 设置弹窗与导入版本弹窗（内容已迁到对应视图）

### 计划中

- 内置下载器（下载 → sha256 校验 → 解压 → 自动登记；当前为浏览器下载）
- 每实例重定向 `%APPDATA%`（实验性，彻底隔离多开重启）

## [1.0.2] - 2026-11-02

### 修复

- **自动扫描扫不出中文路径**：改用 Windows 原生 API（COM `IShellLink` + `winreg`），
  不再调用 PowerShell。此前经子进程 stdout 往返时，PowerShell 5.1 的系统代码页会把
  `D:\豆包\…`、`E:\DSH-工具` 变成 `D:\?????-`，候选全部被判为无效目录；
  现在直接读 UTF-16，且**不依赖任何外部命令**（详见 [docs/experience/07](docs/experience/07-扫描乱码.md)）
- 快捷方式解析用 `SLGP_RAWPATH`，目标被移动后仍能拿到原始路径
- 注册表 `DisplayIcon` 现在会去掉引号与 `,<index>` 后缀再取目录

### 验证

- 53 项 Rust 单测（新增「中文路径原样保留」回归用例）
- 中文路径夹具实测：`target\中文测试\DSH 安装` → `valid=true`、`shellVersion=2.9.9-cn`

## [1.0.1] - 2026-11-02

### 新增

- **自动扫描安装目录**：导入版本时可一键发现本机已安装的 DSH-NEXT，来源依次为
  快捷方式（开始菜单 / 桌面）、注册表卸载项、常见安装路径、运行中的进程；
  结果按有效性与是否已登记排序，可勾选后批量导入
- 排障入口 `--discover`：命令行打印扫描结果（来源 / 路径 / 版本 / 是否有效）

### 修复

- `versions::install_candidates` 里硬编码了某一台机器的安装路径，
  在别人的机器上恒为无效候选；改为只依据环境变量与运行中进程推断

## [1.0.0] - 2026-11-02

首个对外版本。

### 新增

- 多实例管理：每个实例独立的名称、ID、数据目录（home）与 DSH-NEXT 版本
- 串行启动队列：启动前写入全局指针，失败自动回滚，成功后还原为默认 home
- 版本树：以目录链接（junction）登记已解包安装目录，不复制文件
- 实例操作：启动 / 停止（优雅 → 超时 → 强制）/ 归档 / 删除 / 重启
- 重启下拉：重启、重启并进入安全模式、重启并退出安全模式（`--next-safe-mode`）
- 安全模式监测：按进程命令行与 userData 目录识别，界面显示徽标与提示条
- 权限探测：关键目录不可写时自动以管理员身份重启，界面提供手动入口
- 原生对齐：从 DSH-NEXT `app.asar` 抽取设计 token，`verify-tokens` 四规则门禁
- 端到端验收：替身进程验证启动管道（A1–A6），15 项断言
- 本机自签名：`tools/sign-exe.ps1` 消除「未知发布者」提示

### 已知限制

- 非默认实例的重启只能在启动器内进行（DSH-NEXT 内部重启会重读全局指针）
- 多开时全局指针唯一，同时运行多个非默认实例时只有最后启动的那个能正确重启
- SmartScreen 对未签名 exe 的红色拦截无法用自签名消除

[Unreleased]: https://github.com/XinSpark/dsh-next-multi-launcher/compare/v1.1.3...HEAD
[1.1.3]: https://github.com/XinSpark/dsh-next-multi-launcher/releases/tag/v1.1.3
[1.1.2]: https://github.com/XinSpark/dsh-next-multi-launcher/releases/tag/v1.1.2
[1.1.1]: https://github.com/XinSpark/dsh-next-multi-launcher/releases/tag/v1.1.1
[1.1.0]: https://github.com/XinSpark/dsh-next-multi-launcher/releases/tag/v1.1.0
[1.0.5]: https://github.com/XinSpark/dsh-next-multi-launcher/releases/tag/v1.0.5
[1.0.4]: https://github.com/XinSpark/dsh-next-multi-launcher/releases/tag/v1.0.4
[1.0.3]: https://github.com/XinSpark/dsh-next-multi-launcher/releases/tag/v1.0.3
[1.0.0]: https://github.com/XinSpark/dsh-next-multi-launcher/releases/tag/v1.0.0
