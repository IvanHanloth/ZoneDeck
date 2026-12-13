# ZoneDeck i18n 一致性检查
#
# 覆盖单元测试够不着的部分：测试只能校验 catalog 内部（键集 / 空值 / 占位符），
# 校验不了"代码引用的键是否存在""文档三语是否配套"这类跨文件的事情。
#
# 检查项：
#   1. 文档三语页面集一致（docs/ 为简中，docs/en/、docs/zh-tw/ 必须同名同构）
#   2. 文档站内链不跨语言（英文页链到 /guide/… 会把读者甩回中文页，VitePress 查不出来）
#   3. 前端 t("键") 引用的键在 zh-CN.js 中存在（缺失时界面直接显示原始键名）
#   4. 前端 catalog 无死键（删功能时漏删的残留文案）
#   5. 核心 Msg 枚举变体全部登记进测试的 ALL_MSGS（漏登记会让该条文案跳过跨语言校验）
#   6. 三份 catalog 的键集 / 空值 / 占位符 —— 交给既有的 vitest 用例，不重复实现
#   7. 术语守卫：界面、核心文案、用户文档与文档站文案都不出现 PRD 1.3 术语表的禁用写法
#   8. 术语守卫自测：一张「该报 / 不该报」样本表跑在规则函数上，防止规则被改宽后静默失效
#
# 用法：
#   pwsh -File scripts/i18n-check.ps1              # 全量检查（含术语守卫自测）
#   pwsh -File scripts/i18n-check.ps1 -Staged      # 只在相关文件进暂存区时检查（pre-commit 钩子用）
#   pwsh -File scripts/i18n-check.ps1 -SkipVitest  # 跳过 catalog 单测（无 node_modules 的环境）
#   pwsh -File scripts/i18n-check.ps1 -SelfTest    # 只跑术语守卫自测（改规则时的快速回归）

param(
    [switch]$Staged,
    [switch]$SkipVitest,
    [switch]$SelfTest
)

$ErrorActionPreference = "Stop"
# 控制台按 UTF-8 输出，否则中文提示在 Git Bash / CI 里是乱码
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$root = Split-Path -Parent $PSScriptRoot
$docs = Join-Path $root "docs"
$ui = Join-Path $root "apps\config\ui"

# 文档语言目录：简中在 docs/ 根下，另两种语言各占一个子目录
$docRoots = @{ "zh-CN" = $docs; "en" = (Join-Path $docs "en"); "zh-TW" = (Join-Path $docs "zh-tw") }
# 三语共有的顶层内容目录；.vitepress / public 等非内容目录不参与比对
$docSections = @("guide", "dev", "changelog")

$problems = New-Object System.Collections.Generic.List[string]

function Add-Problem([string]$Message) {
    $problems.Add($Message)
    Write-Host "::error::$Message"
}

# 统一用 .NET 读文件：Windows PowerShell 5.1 的 Get-Content 按 ANSI 处理会把中文读成乱码
function Read-TextFile([string]$Path) {
    return [System.IO.File]::ReadAllText($Path)
}

# 暂存区里的文件（相对仓库根、正斜杠）。-Staged 模式下据此决定跳过哪些检查。
function Get-StagedFiles {
    $out = git -C $root diff --cached --name-only --diff-filter=ACMR
    if ($LASTEXITCODE -ne 0) { throw "读取暂存区失败" }
    return @($out | Where-Object { $_ })
}

# 变量名不能写成 $staged：PowerShell 变量名不区分大小写，会把开关参数 $Staged 覆盖掉
$stagedFiles = if ($Staged) { Get-StagedFiles } else { @() }

# -Staged 模式下：暂存区里没有匹配 $Pattern 的文件就跳过该项检查
function Test-ShouldCheck([string]$Pattern) {
    if (-not $Staged) { return $true }
    return [bool]($stagedFiles | Where-Object { $_ -like $Pattern })
}

# ---- 1. 文档三语页面集一致 ----------------------------------------------------
function Test-DocParity {
    $sets = @{}
    foreach ($lang in $docRoots.Keys) {
        $base = $docRoots[$lang]
        $pages = New-Object System.Collections.Generic.List[string]
        foreach ($section in $docSections) {
            $dir = Join-Path $base $section
            if (-not (Test-Path $dir)) { continue }
            Get-ChildItem $dir -Recurse -File -Include *.md, *.ts | ForEach-Object {
                $pages.Add($_.FullName.Substring($base.Length + 1).Replace('\', '/'))
            }
        }
        if (Test-Path (Join-Path $base "index.md")) { $pages.Add("index.md") }
        $sets[$lang] = $pages | Sort-Object
    }

    foreach ($lang in @("en", "zh-TW")) {
        $missing = $sets["zh-CN"] | Where-Object { $_ -notin $sets[$lang] }
        $extra = $sets[$lang] | Where-Object { $_ -notin $sets["zh-CN"] }
        foreach ($p in $missing) { Add-Problem "文档缺 $lang 版：$($docRoots[$lang] | Split-Path -Leaf)/$p（简中已有 docs/$p）" }
        foreach ($p in $extra) { Add-Problem "文档多出 $lang 版：$p 在简中没有对应页面" }
    }
}

# ---- 2. 站内链接不跨语言 ------------------------------------------------------
# 英文 / 繁中页面必须链到自己语言的路径；简中页面反之不得链到 /en/、/zh-tw/。
function Test-DocLinks {
    $expect = @{
        "en"    = @{ Dir = "en"; Bad = '\]\(/(guide|dev|changelog)/'; Hint = "应加 /en/ 前缀" }
        "zh-TW" = @{ Dir = "zh-tw"; Bad = '\]\(/(guide|dev|changelog)/'; Hint = "应加 /zh-tw/ 前缀" }
    }
    foreach ($lang in $expect.Keys) {
        $rule = $expect[$lang]
        $dir = Join-Path $docs $rule.Dir
        if (-not (Test-Path $dir)) { continue }
        Get-ChildItem $dir -Recurse -File -Filter *.md | ForEach-Object {
            $lines = (Read-TextFile $_.FullName) -split "`r?`n"
            for ($i = 0; $i -lt $lines.Count; $i++) {
                if ($lines[$i] -match $rule.Bad) {
                    $rel = $_.FullName.Substring($root.Length + 1).Replace('\', '/')
                    Add-Problem "$rel :$($i + 1) 链接指向简中页面（$($rule.Hint)）：$($Matches[0])…"
                }
            }
        }
    }

    # 简中页面链到其他语言，同样是串页
    foreach ($section in $docSections + @(".")) {
        $dir = Join-Path $docs $section
        if (-not (Test-Path $dir)) { continue }
        Get-ChildItem $dir -File -Recurse:($section -ne ".") -Filter *.md | ForEach-Object {
            $lines = (Read-TextFile $_.FullName) -split "`r?`n"
            for ($i = 0; $i -lt $lines.Count; $i++) {
                if ($lines[$i] -match '\]\(/(en|zh-tw)/') {
                    $rel = $_.FullName.Substring($root.Length + 1).Replace('\', '/')
                    Add-Problem "$rel :$($i + 1) 简中页面链到了 $($Matches[1]) 版页面"
                }
            }
        }
    }
}

# ---- 3 / 4. 前端 t() 引用与 catalog 互相覆盖 ----------------------------------
function Get-CatalogKeys {
    # 用 node 读 catalog：locale 文件是 ES module，值里有多行字符串，正则解析不可靠
    $keys = node --input-type=module -e "import c from './apps/config/ui/src/locales/zh-CN.js'; console.log(Object.keys(c).join('\n'))"
    if ($LASTEXITCODE -ne 0) { throw "读取 zh-CN.js 失败（node 是否可用？）" }
    return @($keys -split "`r?`n" | Where-Object { $_ })
}

function Test-CatalogUsage {
    $defined = Get-CatalogKeys
    # 测试文件里有故意的未知键（用于验证回落行为），不参与比对
    $sources = Get-ChildItem (Join-Path $ui "src") -Recurse -File -Include *.svelte, *.js |
        Where-Object { $_.Name -notlike "*.test.js" -and $_.Directory.Name -ne "locales" }

    # 缺键方向只认 t("字面量")：这是唯一能确定"这就是个文案键"的形式，不会误报
    $called = @{}
    # 死键方向认任意字符串字面量：键常经变量中转（labelKey: "tab.about"、
    # t(cond ? "a" : "b")），只按 t(...) 匹配会把它们全误判成无人引用
    $literals = New-Object System.Collections.Generic.HashSet[string]
    foreach ($file in $sources) {
        $text = Read-TextFile $file.FullName
        foreach ($m in [regex]::Matches($text, '\bt\(\s*"([^"]+)"')) {
            $called[$m.Groups[1].Value] = $file.Name
        }
        foreach ($m in [regex]::Matches($text, '"([^"\r\n]*)"')) {
            [void]$literals.Add($m.Groups[1].Value)
        }
    }

    foreach ($key in $called.Keys | Sort-Object) {
        if ($key -notin $defined) {
            Add-Problem "$($called[$key]) 用了未定义的文案键 `"$key`"（界面会直接显示键名）"
        }
    }
    foreach ($key in $defined | Sort-Object) {
        if (-not $literals.Contains($key)) {
            Add-Problem "文案键 `"$key`" 已无人引用，请从三份 catalog 一并删除"
        }
    }
}

# ---- 5. Msg 变体是否都登记进 ALL_MSGS ----------------------------------------
# 文案目录与它的跨语言校验分处两个文件：变体定义在 catalog.rs，登记表在 mod.rs 的用例里。
function Test-RustMsgRegistration {
    $catalog = Read-TextFile (Join-Path $root "crates\common\src\i18n\catalog.rs")
    $text = Read-TextFile (Join-Path $root "crates\common\src\i18n\mod.rs")

    if ($catalog -notmatch '(?ms)pub enum Msg \{(.*?)^\}') { throw "未能在 catalog.rs 中找到 Msg 枚举" }
    $variants = [regex]::Matches($Matches[1], '(?m)^\s{4}(\w+),') | ForEach-Object { $_.Groups[1].Value }

    if ($text -notmatch '(?ms)const ALL_MSGS: \[Msg; (\d+)\] = \[(.*?)^\s*\];') { throw "未能在 i18n/mod.rs 中找到 ALL_MSGS" }
    $declared = [int]$Matches[1]
    $registered = [regex]::Matches($Matches[2], 'Msg::(\w+)') | ForEach-Object { $_.Groups[1].Value }

    foreach ($v in $variants) {
        if ($v -notin $registered) { Add-Problem "Msg::$v 未登记进 ALL_MSGS，跨语言校验会漏掉它" }
    }
    foreach ($v in $registered) {
        if ($v -notin $variants) { Add-Problem "ALL_MSGS 里的 Msg::$v 在枚举中已不存在" }
    }
    if ($declared -ne $registered.Count) {
        Add-Problem "ALL_MSGS 声明长度 $declared 与实际条目数 $($registered.Count) 不符"
    }
}

# ---- 6. catalog 内部一致性：复用既有 vitest 用例 ------------------------------
function Test-CatalogWithVitest {
    pnpm --dir $ui test -- src/lib/stores/i18n.test.js 2>&1 | Out-String | Write-Verbose
    if ($LASTEXITCODE -ne 0) {
        Add-Problem "catalog 单测未通过，请运行：pnpm --dir apps/config/ui test -- src/lib/stores/i18n.test.js"
    }
}

# ---- 7. 术语守卫 --------------------------------------------------------------
# 扫描三份 locale 的值、catalog.rs 按语言分段的字符串、三语文档正文（guide / dev / 首页）、
# 文档站侧栏与主题组件里的三语文案，命中 PRD 1.3 术语表的禁用写法即失败。
#
# 规则按「被禁的那个意思」写；豁免判据见各规则的 Why。四种收紧方式：
#   - 上下文短语：如 capture 只在宾语是 window / workspace 时算违规；
#   - 环视：如「监听热键与鼠标」「热键与鼠标触发」是通道名，不是页名；
#   - 键名限定：SkipKey 排除某个键，OnlyKey 把规则限制在某组键上（仅对 locale 条目生效）；
#   - 文件限定：OnlyFile 把规则限制在某些文件上（用于只在特定页面才成立的判据）。
# 规则改动由第 8 项的样本表把关。
$termRules = @(
    # 工作区
    @{ Lang = "zh-CN"; Pattern = "未命名工作区"; Want = "工作区 {n}" }
    @{ Lang = "en"; Pattern = "(?i)unnamed workspace"; Want = "Workspace {n}" }
    @{ Lang = "zh-TW"; Pattern = "未命名工作區"; Want = "工作區 {n}" }
    @{ Lang = "*"; Pattern = "(?i)(?<![A-Za-z_])decks?(?![A-Za-z_])"; Want = "工作区 / Workspace / 工作區"
        Why = "ZoneDeck / zonedeck 的 Deck 前面是字母，deck_scope / switch_deck 一类标识符两侧是下划线，都不会命中" }

    # 根层页面：全局配置 / 热键
    @{ Lang = "zh-CN"; Pattern = "默认配置"; Want = "全局配置"; SkipKey = "^state\.configFallback$"
        Why = "state.configFallback 指解析失败后回到的出厂默认值，不是「全局配置」这个页面" }
    @{ Lang = "zh-TW"; Pattern = "預設設定"; Want = "全域設定"; SkipKey = "^state\.configFallback$"
        Why = "同上" }
    @{ Lang = "zh-CN"; Pattern = "(全局|应用)热键"; Want = "热键" }
    @{ Lang = "en"; Pattern = "(?i)\b(global|app) hotkeys?\b"; Want = "Hotkeys" }
    @{ Lang = "zh-TW"; Pattern = "(全域|應用程式)快速鍵"; Want = "快速鍵" }

    # 单独设置 / 改回全局
    @{ Lang = "zh-CN"; Pattern = "工作区级|单独改过|不再跟随全局|特有项|特有的(设置|配置)"; Want = "单独设置" }
    @{ Lang = "en"; Pattern = "(?i)workspace-level"; Want = "Custom" }
    @{ Lang = "zh-TW"; Pattern = "工作區級|單獨改過|不再跟隨全域|特有項|特有的(設定|配置)"; Want = "單獨設定" }
    @{ Lang = "zh-CN"; Pattern = "还原[^，。；！？]{0,6}全局|全局[^，。；！？]{0,6}还原|使用全局配置|全部还原|还原[^。；！？]{0,8}跟随全局"; Want = "改回全局"
        Why = "「还原」只在指「重新跟随全局」时禁用；窗口还原按钮、窗口大小还原与全局无关，不会命中" }
    @{ Lang = "zh-TW"; Pattern = "還原[^，。；！？]{0,6}全域|全域[^，。；！？]{0,6}還原|使用全域設定|全部還原|還原[^。；！？]{0,8}跟隨全域"; Want = "改回全域"
        Why = "同上" }
    @{ Lang = "zh-CN"; Pattern = "还原"; Want = "改回全局"; OnlyKey = "^(override|deckHome)\."
        Why = "改回全局的按钮与对话框都在 override.* / deckHome.* 下，这两组键里的「还原」只会是这个意思" }
    @{ Lang = "zh-TW"; Pattern = "還原"; Want = "改回全域"; OnlyKey = "^(override|deckHome)\."; Why = "同上" }
    @{ Lang = "en"; Pattern = "(?i)use the global setting again|hand every item back"; Want = "Reset to global / Reset all to global" }

    # 启用 / 打开 / 概览
    @{ Lang = "zh-CN"; Pattern = "启用此工作区|改动下次启用时(才)?生效"; Want = "启用 / 未启用" }
    @{ Lang = "en"; Pattern = "(?i)activate this workspace"; Want = "Activate" }
    @{ Lang = "zh-TW"; Pattern = "啟用此工作區|改動下次啟用時(才)?生效"; Want = "啟用 / 未啟用" }
    @{ Lang = "zh-CN"; Pattern = "修改其他配置|编辑配置"; Want = "打开" }
    @{ Lang = "en"; Pattern = "(?i)edit other settings"; Want = "Open" }
    @{ Lang = "zh-TW"; Pattern = "修改其他設定|編輯設定"; Want = "開啟" }
    @{ Lang = "zh-CN"; Pattern = "工作区首页"; Want = "概览" }
    @{ Lang = "en"; Pattern = "(?i)workspace home"; Want = "Overview" }
    @{ Lang = "zh-TW"; Pattern = "工作區首頁"; Want = "概覽" }

    # 绑定 / 进程 / 托盘：繁中用词
    @{ Lang = "zh-TW"; Pattern = "繫結"; Want = "綁定" }
    @{ Lang = "zh-TW"; Pattern = "行程"; Want = "處理程序" }
    @{ Lang = "zh-TW"; Pattern = "(?<!處理)程序"; Want = "處理程序"
        Why = "指程序本身写「程式」，不含「程序」二字，不会命中" }
    @{ Lang = "zh-TW"; Pattern = "系統匣"; Want = "通知區域圖示" }
    @{ Lang = "zh-TW"; Pattern = "螢幕擷取"; Want = "螢幕截圖" }

# 捕获：旧名不再用
    @{ Lang = "zh-CN"; Pattern = "指选"; Want = "捕获" }
    @{
        Lang = "zh-TW"; Pattern = "指選"; Want = "擷取"
        Why = "en 侧不设这条：Pick 是普通动词（pick a different one），禁不得"
    }

# 收录已打开的窗口：不借用「捕获」的说法
    @{
        Lang = "zh-CN"; Pattern = "捕获工作区"; Want = "收录已打开的窗口 / 从已打开的窗口新建工作区"
        Why = "「捕获」是在屏幕上点一个窗口的按钮名，「捕获窗口」说的正是它，放行；宾语写成工作区就成了另一个功能"
    }
    @{ Lang = "zh-TW"; Pattern = "擷取工作區"; Want = "收錄已開啟的視窗 / 從已開啟的視窗新增工作區"; Why = "同上" }
    @{
        Lang = "en"; Pattern = "(?i)captur\w*(?:\s+\w+){0,3}\s+(?:windows|workspace)|(?:window|workspace)s?(?:\s+\w+){0,2}\s+captur"; Want = "Add open windows"
        Why = "单数 window 是「捕获」按钮本身，放行；capture the keyboard（录制时独占键盘）与 captured combination（录到的组合）宾语不是窗口，也不会命中"
    }
    @{
        Lang = "zh-CN"; Pattern = "捕获"; Want = "收录已打开的窗口"; OnlyFile = "guide/hotkeys\.md"
        Why = "热键页没有「捕获」按钮，那里说捕获只会是收录已打开的窗口那个热键"
    }
    @{ Lang = "zh-TW"; Pattern = "擷取"; Want = "收錄已開啟的視窗"; OnlyFile = "guide/hotkeys\.md"; Why = "同上" }
    @{ Lang = "en"; Pattern = "(?i)captur\w*(?:\s+\w+){0,3}\s+windows?"; Want = "Add open windows"; OnlyFile = "guide/hotkeys\.md"; Why = "同上" }

    # 替换绑定 / 从已打开的窗口新建
    @{ Lang = "zh-CN"; Pattern = "布局|覆盖当前工作区"; Want = "用已打开的窗口替换绑定 / 从已打开的窗口新建工作区" }
    @{ Lang = "en"; Pattern = "(?i)(?:save|overwrite)[^.]{0,20}\blayout\b|workspace from current layout|overwrite the current workspace"; Want = "Replace bindings with open windows / New workspace from open windows"
        Why = "en 的 layout 另有「项目结构」「键盘布局」等正当用法，只在与保存 / 覆盖同句时算违规" }
    @{ Lang = "zh-TW"; Pattern = "版面|依目前配置新增|覆蓋目前工作區"; Want = "以已開啟的視窗取代綁定 / 從已開啟的視窗新增工作區" }

    # 其余功能名
    @{ Lang = "en"; Pattern = "(?i)cycle through (the )?workspaces"; Want = "Cycle workspaces" }
    @{ Lang = "*"; Pattern = "效能模式"; Want = "效率模式" }
    @{ Lang = "zh-CN"; Pattern = "(?<!监听)热键与鼠标(?!触发|监听|监控)"; Want = "鼠标与空闲"
        Why = "「监听热键与鼠标」「热键与鼠标触发 / 监听 / 监控」说的是核心在听哪些通道，不是那个页面的名字" }
    @{ Lang = "zh-TW"; Pattern = "(?<!監聽)快速鍵與滑鼠(?!觸發|監聽|監控)"; Want = "滑鼠與閒置"; Why = "同上" }
    @{ Lang = "en"; Pattern = "(?i)hotkeys? (?:and|&) mouse(?! trigger| input| monitor)"; Want = "Mouse & idle"; Why = "同上" }

    # 热键未设置：界面按键名限定，热键页按文件限定，其余位置靠上下文
    @{ Lang = "zh-CN"; Pattern = "已关闭"; Want = "未设置"; OnlyKey = "^(recorder\.|home\.hotkey)"
        Why = "热键状态的文案在 recorder.* 与 home.hotkey* 下；开机自启、托盘图标处的「已关闭」是另一回事" }
    @{ Lang = "en"; Pattern = "(?i)\bdisabled\b"; Want = "Not set"; OnlyKey = "^(recorder\.|home\.hotkey)"; Why = "同上" }
    @{ Lang = "zh-TW"; Pattern = "已關閉"; Want = "未設定"; OnlyKey = "^(recorder\.|home\.hotkey)"; Why = "同上" }
    @{ Lang = "zh-CN"; Pattern = "已关闭"; Want = "未设置"; OnlyFile = "guide/hotkeys\.md"
        Why = "热键页里的「已关闭」只会是热键状态；其他页面的「窗口已关闭」靠下一条的上下文判断" }
    @{ Lang = "en"; Pattern = "(?i)\bdisabled\b"; Want = "Not set"; OnlyFile = "guide/hotkeys\.md"; Why = "同上" }
    @{ Lang = "zh-TW"; Pattern = "已關閉"; Want = "未設定"; OnlyFile = "guide/hotkeys\.md"; Why = "同上" }
    @{ Lang = "zh-CN"; Pattern = "(热键|快捷键)[^。，、；！？]{0,6}已关闭|已关闭[^。，、；！？]{0,6}(热键|快捷键)"; Want = "未设置"
        Why = "文档正文与核心文案没有键名，只在同句里出现热键时才算热键状态" }
    @{ Lang = "en"; Pattern = "(?i)(hotkey|shortcut)s?[^.]{0,24}\bdisabled\b|\bdisabled\b[^.]{0,16}(hotkey|shortcut)s?"; Want = "Not set"; Why = "同上" }
    @{ Lang = "zh-TW"; Pattern = "(快速鍵|捷徑)[^。，、；！？]{0,6}已關閉|已關閉[^。，、；！？]{0,6}(快速鍵|捷徑)"; Want = "未設定"; Why = "同上" }
)

# 一条文案过一遍术语表，返回命中的禁用写法。$Key 为空表示不是 locale 条目（文档正文 / 核心文案）。
function Get-TermHits([string]$Lang, [string]$Text, [string]$Key, [string]$Where) {
    $hits = New-Object System.Collections.Generic.List[object]
    # 占位符名是代码标识符，不是用户看到的字，留白后再判。
    $Text = [regex]::Replace($Text, "\{[A-Za-z0-9_]+\}", { " " * $args[0].Length })
    foreach ($rule in $termRules) {
        if ($rule.Lang -ne "*" -and $rule.Lang -ne $Lang) { continue }
        if ($rule.OnlyKey -and $Key -notmatch $rule.OnlyKey) { continue }
        if ($rule.OnlyFile -and $Where -notmatch $rule.OnlyFile) { continue }
        if ($rule.SkipKey -and $Key -and $Key -match $rule.SkipKey) { continue }
        foreach ($m in [regex]::Matches($Text, $rule.Pattern)) {
            $hits.Add([pscustomobject]@{ Term = $m.Value; Want = $rule.Want })
        }
    }
    return $hits
}

function Test-TermsIn([string]$Lang, [string]$Text, [string]$Where, [string]$Key) {
    foreach ($hit in @(Get-TermHits $Lang $Text $Key $Where)) {
        Add-Problem "$Where 用了禁用写法 `"$($hit.Term)`"，术语表写作「$($hit.Want)」"
    }
}

# 三份 locale 的键与值。值里有多行字符串，只能交给 node 读，正则解析不可靠。
function Get-LocaleEntries {
    $script = @"
const langs = [["zh-CN", "zh-CN.js"], ["en", "en.js"], ["zh-TW", "zh-TW.js"]];
for (const [lang, file] of langs) {
  const catalog = (await import("./apps/config/ui/src/locales/" + file)).default;
  for (const [key, value] of Object.entries(catalog)) {
    console.log(JSON.stringify({ lang, key, value: String(value) }));
  }
}
"@
    $out = node --input-type=module -e $script
    if ($LASTEXITCODE -ne 0) { throw "读取三份 locale 失败（node 是否可用？）" }
    return @($out | Where-Object { $_ } | ForEach-Object { $_ | ConvertFrom-Json })
}

# catalog.rs 按语言分段的文案字面量。
function Get-CatalogMessages {
    $text = Read-TextFile (Join-Path $root "crates\common\src\i18n\catalog.rs")
    $entries = New-Object System.Collections.Generic.List[object]
    foreach ($seg in @(@("zh_cn", "zh-CN"), @("en", "en"), @("zh_tw", "zh-TW"))) {
        if ($text -notmatch "(?ms)const fn $($seg[0])\(self\).*?\{(.*?)^    \}") {
            throw "未能在 catalog.rs 中找到 $($seg[0]) 分段"
        }
        foreach ($m in [regex]::Matches($Matches[1], '(?s)Msg::(\w+) =>\s*\{?\s*"((?:[^"\\]|\\.)*)"')) {
            $entries.Add([pscustomobject]@{
                    Lang  = $seg[1]
                    Key   = $m.Groups[1].Value
                    Value = $m.Groups[2].Value
                })
        }
    }
    return $entries
}

# 参与术语检查的文档：guide / dev 两个目录加各语言首页。changelog 是历史记录，不参与。
function Get-DocFiles([string]$Base) {
    $files = New-Object System.Collections.Generic.List[string]
    foreach ($section in @("guide", "dev")) {
        $dir = Join-Path $Base $section
        if (-not (Test-Path $dir)) { continue }
        Get-ChildItem $dir -Recurse -File -Filter *.md | ForEach-Object { $files.Add($_.FullName) }
    }
    $index = Join-Path $Base "index.md"
    if (Test-Path $index) { $files.Add($index) }
    return $files
}

# 文档站侧栏 / 导航与主题组件里的三语文案，按文件中的语言小节归属。
function Get-SiteCopyEntries {
    $files = New-Object System.Collections.Generic.List[string]
    $config = Join-Path $docs ".vitepress\config.mts"
    if (Test-Path $config) { $files.Add($config) }
    $themeDir = Join-Path $docs ".vitepress\theme\components"
    if (Test-Path $themeDir) {
        Get-ChildItem $themeDir -File -Filter *.vue | ForEach-Object { $files.Add($_.FullName) }
    }

    $entries = New-Object System.Collections.Generic.List[object]
    foreach ($file in $files) {
        $rel = $file.Substring($root.Length + 1).Replace('\', '/')
        $lang = $null
        $depth = 0
        $lines = (Read-TextFile $file) -split "`r?`n"
        for ($i = 0; $i -lt $lines.Count; $i++) {
            if (-not $lang -and $lines[$i] -match "^\s*'?(root|zh-CN|en|zh-tw|zh-TW)'?\s*:\s*\{") {
                $lang = switch ($Matches[1]) {
                    "root" { "zh-CN" }
                    "zh-tw" { "zh-TW" }
                    default { $Matches[1] }
                }
                $depth = 0
            }
            if (-not $lang) { continue }
            # 链接地址与模板串不是文案
            $text = $lines[$i] -replace "'(?:/|https?:)[^']*'", "" -replace '`[^`]*`', ''
            if ($text -match "[A-Za-z一-鿿]") {
                $entries.Add([pscustomobject]@{ Lang = $lang; Text = $text; Where = "$rel :$($i + 1)" })
            }
            # 数括号找小节结尾，字符串里的括号不算；小节外的样式与模板不归任何语言
            $code = $lines[$i] -replace "'[^']*'", "" -replace '"[^"]*"', "" -replace '`[^`]*`', ''
            $depth += [regex]::Matches($code, '\{').Count - [regex]::Matches($code, '\}').Count
            if ($depth -le 0) { $lang = $null }
        }
    }
    return $entries
}

# 文档正文：剔除代码围栏、行内代码、链接地址与 HTML 注释，只留读者看得见的字。
function Get-DocProseLines([string]$Path) {
    $lines = (Read-TextFile $Path) -split "`r?`n"
    $inFence = $false
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -match '^\s*```') { $inFence = -not $inFence; $lines[$i] = ""; continue }
        if ($inFence) { $lines[$i] = ""; continue }
        $lines[$i] = $lines[$i] -replace '`[^`]*`', '' -replace '\]\([^)]*\)', ']' -replace '<!--.*?-->', ''
    }
    return $lines
}

function Test-BannedTerms {
    if (Test-ShouldCheck "apps/config/ui/*") {
        foreach ($e in Get-LocaleEntries) {
            Test-TermsIn $e.lang $e.value "locales/$($e.lang).js `"$($e.key)`"" $e.key
        }
    }
    if (Test-ShouldCheck "crates/*") {
        foreach ($e in Get-CatalogMessages) {
            Test-TermsIn $e.Lang $e.Value "catalog.rs Msg::$($e.Key)（$($e.Lang)）" ""
        }
    }
    if (Test-ShouldCheck "docs/*") {
        foreach ($lang in $docRoots.Keys) {
            foreach ($file in Get-DocFiles $docRoots[$lang]) {
                $rel = $file.Substring($root.Length + 1).Replace('\', '/')
                $lines = Get-DocProseLines $file
                for ($i = 0; $i -lt $lines.Count; $i++) {
                    if ($lines[$i]) { Test-TermsIn $lang $lines[$i] "$rel :$($i + 1)" "" }
                }
            }
        }
        foreach ($e in Get-SiteCopyEntries) {
            Test-TermsIn $e.Lang $e.Text $e.Where ""
        }
    }
}

# ---- 8. 术语守卫自测 ----------------------------------------------------------
# 「该报 / 不该报」样本表，直接跑 Get-TermHits，不改真实文件。
#   Ban = $true  该报：PRD 1.3 明确禁用的写法，含反向验证批 A / 批 B 的全部注入内容；
#   Ban = $false 不该报：按语境豁免的真实文案，逐条取自仓库（长句取含该词的整句）。
# Key 为 locale 键名（留空表示文档正文 / 核心文案），Where 供 OnlyFile 判定。
$termCases = @(
    # --- 批 A：豁免范围内的真正违规，必须仍然报错 ---
    # 占位符名不是文案，留白后不该报
    @{ Ban = $false; Lang = "zh-CN"; Where = "catalog.rs Msg::MigrationDeckField（zh-CN）"; Text = '「{deck}」{field}：{old} → {new}'; Note = "占位符名" }
    @{ Ban = $false; Lang = "en"; Where = "catalog.rs Msg::MigrationDeckItems（en）"; Text = '“{deck}” {items}'; Note = "占位符名" }
    @{ Ban = $true; Lang = "en"; Key = "deckHome.title"; Text = 'Rename this deck'; Note = "占位符之外的 deck 照样报" }
    @{ Ban = $true; Lang = "zh-CN"; Key = "status.monitorOnTitle"; Text = '打开「热键与鼠标」页'; Note = "批 A：页名语境" }
    @{ Ban = $true; Lang = "zh-CN"; Key = "recorder.notSet"; Text = '已关闭'; Note = "批 A：热键状态" }
    @{ Ban = $true; Lang = "zh-CN"; Key = "state.autostartOff"; Text = '默认配置'; Note = "批 A：SkipKey 只锁 state.configFallback" }
    @{ Ban = $true; Lang = "zh-CN"; Key = "state.configFallbackExtra"; Text = '默认配置'; Note = "批 A：SkipKey 必须锚定整键名" }
    @{ Ban = $true; Lang = "en"; Key = "state.coreStartFailed"; Text = 'The Hotkeys and mouse page'; Note = "批 A：页名语境" }
    @{ Ban = $true; Lang = "zh-TW"; Key = "status.monitorOnTitle"; Text = '開啟「快速鍵與滑鼠」頁'; Note = "批 A：頁名語境" }
    @{ Ban = $true; Lang = "zh-TW"; Key = "state.autostartOff"; Text = '預設設定'; Note = "批 A：SkipKey 只锁 state.configFallback" }
    @{ Ban = $true; Lang = "zh-CN"; Where = "catalog.rs Msg::StartBody（zh-CN）"; Text = '「热键与鼠标」页的设置已生效'; Note = "批 A：核心文案里的页名" }
    @{ Ban = $true; Lang = "zh-CN"; Where = "docs/guide/hiding.md :54"; Text = '还原到全局'; Note = "批 A：改回全局" }
    @{ Ban = $true; Lang = "en"; Where = "docs/en/guide/hotkeys.md :35"; Text = 'capture the open window'; Note = "批 A：收录当前窗口" }

    # --- 批 B：术语表同样禁用、此前被放过的写法 ---
    @{ Ban = $true; Lang = "en"; Where = "docs/en/guide/hotkeys.md :35"; Text = 'Capture all open windows'; Note = "批 B：插入词" }
    @{ Ban = $true; Lang = "en"; Where = "docs/en/guide/hotkeys.md :35"; Text = 'Capture the current windows'; Note = "批 B：插入词" }
    @{ Ban = $true; Lang = "en"; Where = "docs/en/guide/hotkeys.md :35"; Text = 'Decks'; Note = "批 B：复数" }
    @{ Ban = $true; Lang = "en"; Where = "docs/en/guide/hotkeys.md :35"; Text = 'each deck'; Note = "批 B：小写" }
    @{ Ban = $true; Lang = "en"; Where = "docs/en/guide/hotkeys.md :35"; Text = 'global hotkeys'; Note = "批 B：小写" }
    @{ Ban = $true; Lang = "en"; Where = "docs/en/guide/hotkeys.md :35"; Text = 'The hotkey may be disabled'; Note = "批 B：热键状态（文档）" }
    @{ Ban = $true; Lang = "zh-CN"; Key = "override.revertTitle"; Text = '还原'; Note = "批 B：裸「还原」按钮" }
    @{ Ban = $true; Lang = "zh-CN"; Key = "home.hotkeyUnset"; Text = '直达热键已关闭'; Note = "批 B：热键状态第二处键" }
    @{ Ban = $true; Lang = "zh-CN"; Where = "docs/guide/hiding.md :54"; Text = '这一项可以还原，重新跟随全局'; Note = "批 B：标点断开" }
    @{ Ban = $true; Lang = "zh-CN"; Where = "docs/guide/hiding.md :54"; Text = '保存当前布局'; Note = "批 B：裸「布局」" }
    @{ Ban = $true; Lang = "zh-CN"; Where = "docs/guide/hotkeys.md :25"; Text = '| 隐藏与显示 | **仅隐藏窗口** | 已关闭 | 只隐藏，不恢复 |'; Note = "批 B：热键页默认值列" }

    # --- 其余禁用写法 ---
    @{ Ban = $true; Lang = "en"; Text = 'capture the workspace'; Note = "宾语是工作区" }
    @{ Ban = $true; Lang = "en"; Text = 'Capture your open windows into the workspace'; Note = "多个插入词" }
    @{ Ban = $true; Lang = "en"; Text = 'Window capture'; Note = "名词序" }
    @{ Ban = $true; Lang = "en"; Text = 'the windows are captured'; Note = "被动式" }
    @{ Ban = $true; Lang = "en"; Text = 'Global hotkey'; Note = "单数" }
    @{ Ban = $true; Lang = "en"; Text = 'App hotkeys'; Note = "根层页名" }
    @{ Ban = $true; Lang = "en"; Text = 'unnamed workspace'; Note = "小写" }
    @{ Ban = $true; Lang = "en"; Text = 'activate this workspace'; Note = "小写" }
    @{ Ban = $true; Lang = "en"; Text = 'Workspace-level override'; Note = "大写" }
    @{ Ban = $true; Lang = "en"; Text = 'Cycle through the workspaces'; Note = "插入 the" }
    @{ Ban = $true; Lang = "en"; Text = 'Edit other settings'; Note = "打开" }
    @{ Ban = $true; Lang = "en"; Text = 'Workspace home'; Note = "概览" }
    @{ Ban = $true; Lang = "en"; Text = 'Save this layout'; Note = "裸 layout 与保存同句" }
    @{ Ban = $true; Lang = "en"; Text = 'the Hotkeys & Mouse page'; Note = "& 形式的旧页名" }
    @{ Ban = $true; Lang = "en"; Text = 'Use the global setting again'; Note = "改回全局" }
    @{ Ban = $true; Lang = "en"; Text = 'Hand every item back to global'; Note = "全部改回全局" }
    @{ Ban = $true; Lang = "en"; Text = 'Deck 1'; Note = "界面不写 Deck" }
    @{ Ban = $true; Lang = "en"; Key = "recorder.notSet"; Text = 'Disabled'; Note = "热键状态" }
    @{ Ban = $true; Lang = "en"; Where = "docs/en/guide/hotkeys.md :25"; Text = '| Hide / show windows | Disabled |'; Note = "热键页默认值列" }
    @{ Ban = $true; Lang = "zh-CN"; Text = '当前 Deck 的绑定'; Note = "界面不写 Deck" }
    @{ Ban = $true; Lang = "zh-CN"; Text = '全部还原'; Note = "全部改回全局" }
    @{ Ban = $true; Lang = "zh-CN"; Text = '使用全局配置'; Note = "改回全局" }
    @{ Ban = $true; Lang = "zh-CN"; Text = '捕获工作区'; Note = "从当前窗口新建工作区" }
    @{ Ban = $false; Lang = "zh-CN"; Key = "binding.captureTitle"; Text = '在屏幕上捕获窗口（左键选定，Esc 或右键取消）'; Note = "「捕获」按钮本身" }
    @{ Ban = $true; Lang = "zh-CN"; Text = '指选'; Note = "捕获" }
    @{ Ban = $true; Lang = "zh-CN"; Text = '工作区级'; Note = "单独设置" }
    @{ Ban = $true; Lang = "zh-CN"; Text = '不再跟随全局'; Note = "单独设置" }
    @{ Ban = $true; Lang = "zh-CN"; Text = '未命名工作区'; Note = "工作区 {n}" }
    @{ Ban = $true; Lang = "zh-CN"; Text = '启用此工作区'; Note = "启用" }
    @{ Ban = $true; Lang = "zh-CN"; Text = '改动下次启用时才生效'; Note = "未启用" }
    @{ Ban = $true; Lang = "zh-CN"; Text = '工作区首页'; Note = "概览" }
    @{ Ban = $true; Lang = "zh-CN"; Text = '编辑配置'; Note = "打开" }
    @{ Ban = $true; Lang = "zh-CN"; Text = '覆盖当前工作区'; Note = "用当前窗口替换绑定" }
    @{ Ban = $true; Lang = "zh-CN"; Text = '效能模式'; Note = "效率模式" }
    @{ Ban = $true; Lang = "zh-CN"; Text = '全局热键'; Note = "热键" }
    @{ Ban = $true; Lang = "zh-CN"; Where = "docs/guide/workspaces.md :20"; Text = '该热键已关闭，需要时自行录制'; Note = "热键状态（上下文）" }
    @{ Ban = $true; Lang = "zh-TW"; Text = '行程'; Note = "處理程序" }
    @{ Ban = $true; Lang = "zh-TW"; Text = '綁定視窗與程序'; Note = "裸「程序」" }
    @{ Ban = $true; Lang = "zh-TW"; Text = '繫結'; Note = "綁定" }
    @{ Ban = $true; Lang = "zh-TW"; Text = '系統匣'; Note = "通知區域圖示" }
    @{ Ban = $true; Lang = "zh-TW"; Text = '擷取工作區'; Note = "從目前視窗新增工作區" }
    @{ Ban = $false; Lang = "zh-TW"; Key = "binding.captureTitle"; Text = '在螢幕上擷取視窗（左鍵選定，Esc 或右鍵取消）'; Note = "「擷取」按鈕本身" }
    @{ Ban = $true; Lang = "zh-TW"; Text = '指選'; Note = "擷取" }
    @{ Ban = $true; Lang = "zh-TW"; Text = '未命名工作區'; Note = "工作區 {n}" }
    @{ Ban = $true; Lang = "zh-TW"; Text = '視窗版面'; Note = "以目前視窗取代綁定" }
    @{ Ban = $true; Lang = "zh-TW"; Text = '依目前版面新增'; Note = "從目前視窗新增工作區" }
    @{ Ban = $true; Lang = "zh-TW"; Text = '全部還原'; Note = "全部改回全域" }
    @{ Ban = $true; Lang = "zh-TW"; Key = "override.revertTitle"; Text = '還原'; Note = "裸「還原」按鈕" }
    @{ Ban = $true; Lang = "zh-TW"; Key = "recorder.notSet"; Text = '已關閉'; Note = "快速鍵狀態" }
    @{ Ban = $true; Lang = "zh-TW"; Where = "docs/zh-tw/guide/hotkeys.md :25"; Text = '| 隱藏與顯示 | 已關閉 |'; Note = "快速鍵頁預設值欄" }
    @{ Ban = $true; Lang = "zh-TW"; Where = "docs/zh-tw/guide/workspaces.md :20"; Text = '該快速鍵已關閉'; Note = "快速鍵狀態（上下文）" }
    @{ Ban = $true; Lang = "zh-TW"; Where = "docs/zh-tw/dev/docs-site.md :76"; Text = '圖片與螢幕擷取畫面'; Note = "截圖写「螢幕截圖」" }

    # --- 按语境豁免的真实文案：热键与鼠标 / hotkeys and mouse（通道，不是页名）---
    @{ Ban = $false; Lang = "zh-CN"; Key = "status.monitorOnTitle"; Text = '核心正在监听热键与鼠标触发'; Note = "豁免 B1" }
    @{ Ban = $false; Lang = "zh-CN"; Key = "state.coreStartFailed"; Text = '核心启动失败，热键与鼠标触发都不会生效。'; Note = "豁免 B1" }
    @{ Ban = $false; Lang = "zh-CN"; Where = "catalog.rs Msg::StartBody（zh-CN）"; Text = '热键与鼠标触发已开始监听'; Note = "豁免 B1" }
    @{ Ban = $false; Lang = "zh-CN"; Where = "docs/dev/ipc-protocol.md :29"; Text = '临时停用 / 恢复热键与鼠标监控'; Note = "豁免 B1" }
    @{ Ban = $false; Lang = "zh-CN"; Where = "docs/dev/ipc-protocol.md :47"; Text = '核心是否正在监听热键与鼠标（被 停用时为 ）。'; Note = "豁免 B1：豁免词在前" }
    @{ Ban = $false; Lang = "zh-TW"; Key = "status.monitorOnTitle"; Text = '核心正在監聽快速鍵與滑鼠觸發'; Note = "豁免 B1" }
    @{ Ban = $false; Lang = "zh-TW"; Key = "state.coreStartFailed"; Text = '核心啟動失敗，快速鍵與滑鼠觸發都不會生效。'; Note = "豁免 B1" }
    @{ Ban = $false; Lang = "zh-TW"; Where = "catalog.rs Msg::StartBody（zh-TW）"; Text = '快速鍵與滑鼠觸發已開始監聽'; Note = "豁免 B1" }
    @{ Ban = $false; Lang = "zh-TW"; Where = "docs/zh-tw/dev/ipc-protocol.md :29"; Text = '暫時停用／復原快速鍵與滑鼠監控'; Note = "豁免 B1" }
    @{ Ban = $false; Lang = "zh-TW"; Where = "docs/zh-tw/dev/ipc-protocol.md :47"; Text = '核心是否正在監聽快速鍵與滑鼠（被 停用時為 ）。'; Note = "豁免 B1：豁免詞在前" }
    @{ Ban = $false; Lang = "en"; Key = "state.coreStartFailed"; Text = 'The core failed to start; hotkeys and mouse triggers will not work.'; Note = "豁免 B1" }
    @{ Ban = $false; Lang = "en"; Where = "catalog.rs Msg::StartBody（en）"; Text = 'Hotkey and mouse triggers are now being watched'; Note = "豁免 B1" }
    @{ Ban = $false; Lang = "en"; Where = "docs/en/dev/ipc-protocol.md :47"; Text = 'whether the core is currently listening for hotkeys and mouse input ( while suspended by ).'; Note = "豁免 B1" }
    @{ Ban = $false; Lang = "en"; Where = "docs/en/guide/getting-started.md :78"; Text = 'shows whether the core is currently listening for hotkeys and mouse input.'; Note = "豁免 B1" }

# --- 按语境豁免的真实文案：capture（「捕获」按钮 / 独占键盘 / 录到的组合）---
    @{ Ban = $false; Lang = "en"; Key = "common.capture"; Text = 'Capture'; Note = "豁免 B2：按钮名" }
    @{ Ban = $false; Lang = "en"; Where = "docs/en/guide/binding.md :40"; Text = 'You can also click **Capture** on a list and then click a window on screen'; Note = "豁免 B2：宾语是单个窗口" }
    @{ Ban = $false; Lang = "en"; Key = "recorder.captureFailed"; Text = 'The keyboard could not be captured exclusively; keys pressed while recording may still trigger other programs.'; Note = "豁免 B2" }
    @{ Ban = $false; Lang = "en"; Key = "recorder.captureFailed"; Text = 'trusting ZoneDeck restores exclusive capture.'; Note = "豁免 B2" }
    @{ Ban = $false; Lang = "en"; Where = "catalog.rs Msg::ErrKeyCaptureFailed（en）"; Text = 'Cannot capture the keyboard exclusively; keys pressed while recording may trigger other programs'; Note = "豁免 B2" }
    @{ Ban = $false; Lang = "en"; Where = "docs/en/guide/hotkeys.md :35"; Text = 'the display settles on the captured combination once you let go, and **Save** applies it. ZoneDeck captures the keyboard exclusively while recording, so the keys do not reach other programs'; Note = "豁免 B2" }
    @{ Ban = $false; Lang = "en"; Where = "docs/en/guide/hotkeys.md :39"; Text = 'If the captured combination is already used by another ZoneDeck hotkey (direct hotkeys included), the dialog says'; Note = "豁免 B2" }
    @{ Ban = $false; Lang = "en"; Where = "docs/en/guide/hotkeys.md :104"; Text = 'as with hotkey recording, ZoneDeck captures the keyboard exclusively meanwhile, so recording  does not open the Start menu.'; Note = "豁免 B2" }

    # --- 按语境豁免的真实文案：出厂默认值 / 窗口还原 / 反序列化 ---
    @{ Ban = $false; Lang = "zh-CN"; Key = "state.configFallback"; Text = '配置文件解析失败，已恢复默认配置；原文件的备份情况见详细信息。'; Note = "豁免 B3" }
    @{ Ban = $false; Lang = "zh-TW"; Key = "state.configFallback"; Text = '設定檔解析失敗，已恢復預設設定；原檔案的備份情況見詳細資訊。'; Note = "豁免 B3" }
    @{ Ban = $false; Lang = "zh-CN"; Key = "titlebar.restore"; Text = '还原'; Note = "豁免 B4：窗口还原按钮" }
    @{ Ban = $false; Lang = "zh-TW"; Key = "titlebar.restore"; Text = '還原'; Note = "豁免 B4：視窗還原按鈕" }
    @{ Ban = $false; Lang = "zh-CN"; Where = "docs/guide/hiding.md :54"; Text = '开启后，隐藏窗口**前**会先把它**最小化**，恢复时再还原成隐藏前的大小。'; Note = "豁免 B4" }
    @{ Ban = $false; Lang = "zh-CN"; Where = "docs/guide/hiding.md :57"; Text = '隐藏前是**最大化**的窗口，恢复后仍是最大化，不会被还原成普通大小。'; Note = "豁免 B4" }
    @{ Ban = $false; Lang = "zh-CN"; Where = "docs/guide/hiding.md :58"; Text = '隐藏前**就已最小化**的窗口保持最小化——ZoneDeck 没有替你最小化它，恢复时自然也不替你还原。'; Note = "豁免 B4" }
    @{ Ban = $false; Lang = "zh-TW"; Where = "docs/zh-tw/guide/hiding.md :54"; Text = '開啟後，隱藏視窗**前**會先把它**最小化**，復原時再還原成隱藏前的大小。'; Note = "豁免 B4" }
    @{ Ban = $false; Lang = "zh-TW"; Where = "docs/zh-tw/dev/config-reference.md :136"; Text = '僅用於還原序列化移轉，移轉後歸零、不再寫回檔案。'; Note = "豁免 B4：反序列化" }
    @{ Ban = $false; Lang = "zh-TW"; Where = "docs/zh-tw/guide/options.md :95"; Text = '預設的「警告」下，日常的隱藏與還原**不會寫進記錄檔**'; Note = "豁免 B4" }
    @{ Ban = $false; Lang = "zh-TW"; Where = "docs/zh-tw/dev/docs-site.md :76"; Text = '圖片與螢幕截圖'; Note = "截圖的正确写法" }
    @{ Ban = $false; Lang = "zh-TW"; Where = "docs/zh-tw/dev/testing.md :60"; Text = 'PNG 結構解析 + 真實 explorer.exe 提取'; Note = "圖示提取的正确写法" }

    # --- 不该报：收紧后仍须通过的正确写法与技术表述 ---
    @{ Ban = $false; Lang = "zh-CN"; Key = "override.revertTitle"; Text = '改回全局'; Note = "正确写法" }
    @{ Ban = $false; Lang = "zh-CN"; Key = "deckHome.noOverrides"; Text = '全部跟随全局配置'; Note = "正确写法" }
    @{ Ban = $false; Lang = "zh-TW"; Key = "deckHome.revertAll"; Text = '全部改回全域'; Note = "正确写法" }
    @{ Ban = $false; Lang = "en"; Key = "deckHome.revertAll"; Text = 'Reset all to global'; Note = "正确写法" }
    @{ Ban = $false; Lang = "zh-CN"; Text = '鼠标与空闲'; Note = "正确页名" }
    @{ Ban = $false; Lang = "en"; Text = 'Mouse & idle'; Note = "正确页名" }
    @{ Ban = $false; Lang = "zh-CN"; Key = "recorder.notSet"; Text = '未设置'; Note = "正确写法" }
    @{ Ban = $false; Lang = "en"; Text = 'ZoneDeck'; Note = "产品名不是 Deck" }
    @{ Ban = $false; Lang = "en"; Text = 'zonedeck.exe'; Note = "小写产品名" }
    @{ Ban = $false; Lang = "zh-CN"; Text = 'deck_scope 与 switch_deck 是代码标识符'; Note = "标识符两侧是下划线" }
    @{ Ban = $false; Lang = "en"; Where = "docs/en/dev/architecture.md :64"; Text = 'Project layout (Cargo workspace)'; Note = "项目结构" }
    @{ Ban = $false; Lang = "en"; Where = "docs/en/guide/hotkeys.md :81"; Text = 'What a punctuation key types depends on the keyboard layout, so the config file stores the **key position**'; Note = "键盘布局" }
    @{ Ban = $false; Lang = "en"; Where = "docs/en/guide/whitelist.md :11"; Text = 'The layout mirrors Binding windows & processes: existing windows on the left, whitelist entries on the right.'; Note = "页面结构" }
    @{ Ban = $false; Lang = "zh-CN"; Where = "docs/guide/recovery.md :38"; Text = '**有记录对不上**（窗口已关闭、句柄被系统回收给了别的窗口）：这些记录将被丢弃'; Note = "窗口已关闭不是热键状态" }
    @{ Ban = $false; Lang = "zh-TW"; Where = "docs/zh-tw/guide/recovery.md :38"; Text = '**有紀錄對不上**（視窗已關閉、控制代碼被系統回收給了別的視窗）：這些紀錄將被捨棄'; Note = "視窗已關閉不是快速鍵狀態" }
    @{ Ban = $false; Lang = "zh-CN"; Key = "state.autostartOff"; Text = '已关闭开机自启'; Note = "开机自启不是热键状态" }
    @{ Ban = $false; Lang = "en"; Where = "docs/en/guide/autostart.md :16"; Text = 'After toggling (unless you disabled the matching notification), a notification reports the new state.'; Note = "通知开关不是热键状态" }
    @{ Ban = $false; Lang = "en"; Where = "docs/en/dev/frontend.md :94"; Text = 'Eight-direction startResizeDragging resize zones at the edges (disabled automatically when maximised);'; Note = "控件禁用不是热键状态" }
    @{ Ban = $false; Lang = "zh-TW"; Key = "deckHome.counts"; Text = '視窗 {w} · 處理程序 {p}'; Note = "處理程序是正确写法" }
    @{ Ban = $false; Lang = "zh-TW"; Key = "recorder.dialogHint"; Text = '錄製期間按鍵不會傳給其他程式。'; Note = "程式指程序本身" }
    @{ Ban = $false; Lang = "zh-CN"; Key = "recorder.dialogHint"; Text = '录制期间按键不会传给其他程序。'; Note = "简中的「程序」不受繁中规则约束" }
    @{ Ban = $false; Lang = "zh-CN"; Where = "docs/dev/config-reference.md :44"; Text = '键盘热键全部为全局配置，不随工作区切换'; Note = "全局配置页名，不是全局热键" }
)

function Test-TermGuardSamples {
    foreach ($case in $termCases) {
        $key = if ($case.Key) { $case.Key } else { "" }
        $where = if ($case.Where) { $case.Where } elseif ($key) { "locales/$($case.Lang).js" } else { "selftest" }
        $brief = if ($case.Text.Length -gt 48) { $case.Text.Substring(0, 48) + "…" } else { $case.Text }
        $hits = @(Get-TermHits $case.Lang $case.Text $key $where)
        if ($case.Ban -and $hits.Count -eq 0) {
            Add-Problem "术语守卫自测：该报却放过了 [$($case.Lang)] `"$brief`"（$($case.Note)）"
        }
        if (-not $case.Ban -and $hits.Count -gt 0) {
            Add-Problem "术语守卫自测：不该报却报了 [$($case.Lang)] `"$($hits[0].Term)`" 于 `"$brief`"（$($case.Note)）"
        }
    }
}

# ---- 执行 --------------------------------------------------------------------
Push-Location $root
try {
    if ($SelfTest) {
        Test-TermGuardSamples
    }
    else {
        if (Test-ShouldCheck "docs/*") {
            Test-DocParity
            Test-DocLinks
        }
        if (Test-ShouldCheck "apps/config/ui/*") {
            Test-CatalogUsage
            if (-not $SkipVitest) { Test-CatalogWithVitest }
        }
        if (Test-ShouldCheck "crates/*") {
            Test-RustMsgRegistration
        }
        Test-BannedTerms
        Test-TermGuardSamples
    }
}
finally {
    Pop-Location
}

if ($problems.Count -gt 0) {
    Write-Host ""
    Write-Host "i18n 检查未通过：$($problems.Count) 处问题（见上）" -ForegroundColor Red
    exit 1
}

Write-Host "i18n 检查通过" -ForegroundColor Green
