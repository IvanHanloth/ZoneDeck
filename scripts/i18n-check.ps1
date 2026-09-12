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
#   7. 术语守卫：界面、核心文案与用户指南都不出现 PRD 1.3 术语表的禁用写法
#
# 用法：
#   pwsh -File scripts/i18n-check.ps1              # 全量检查
#   pwsh -File scripts/i18n-check.ps1 -Staged      # 只在相关文件进暂存区时检查（pre-commit 钩子用）
#   pwsh -File scripts/i18n-check.ps1 -SkipVitest  # 跳过 catalog 单测（无 node_modules 的环境）

param(
    [switch]$Staged,
    [switch]$SkipVitest
)

$ErrorActionPreference = "Stop"
# 控制台按 UTF-8 输出，否则中文提示在 Git Bash / CI 里是乱码
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$root = Split-Path -Parent $PSScriptRoot
$docs = Join-Path $root "docs"
$ui = Join-Path $root "apps\config\ui"
$locales = Join-Path $ui "src\locales"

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
# 扫描三份 locale 的值、catalog.rs 按语言分段的字符串、三语 guide 正文，
# 命中 PRD 1.3 术语表的禁用写法即失败。
#
# 规则按「被禁的那个意思」写，不是整词黑名单：同一个字面在别处是另一个意思，
# 必须照样通过。逐条豁免判据见各规则的 Why，靠三种方式收紧：
#   - 上下文短语：如 capture 只在宾语是 window / workspace 时算违规；
#   - 否定环视：如「热键与鼠标」后接「触发 / 监听 / 监控」是通道名，不是页名；
#   - 键名限定：SkipKey 排除某个键，OnlyKey 把规则限制在某组键上（仅对 locale 生效）。
$termRules = @(
    # 工作区
    @{ Lang = "zh-CN"; Pattern = "未命名工作区"; Want = "工作区 {n}" }
    @{ Lang = "en"; Pattern = "Unnamed workspace"; Want = "Workspace {n}" }
    @{ Lang = "zh-TW"; Pattern = "未命名工作區"; Want = "工作區 {n}" }
    @{ Lang = "*"; Pattern = "\bDeck\b"; Want = "工作区 / Workspace / 工作區"
        Why = "ZoneDeck 里的 Deck 不成词，不会命中" }

    # 根层页面：全局配置 / 热键
    @{ Lang = "zh-CN"; Pattern = "默认配置"; Want = "全局配置"; SkipKey = "^state\.configFallback$"
        Why = "state.configFallback 指解析失败后回到的出厂默认值，不是「全局配置」这个页面" }
    @{ Lang = "zh-TW"; Pattern = "預設設定"; Want = "全域設定"; SkipKey = "^state\.configFallback$"
        Why = "同上" }
    @{ Lang = "zh-CN"; Pattern = "(全局|应用)热键"; Want = "热键" }
    @{ Lang = "en"; Pattern = "\b(Global|App) hotkeys\b"; Want = "Hotkeys" }
    @{ Lang = "zh-TW"; Pattern = "(全域|應用程式)快速鍵"; Want = "快速鍵" }

    # 单独设置 / 改回全局
    @{ Lang = "zh-CN"; Pattern = "工作区级|单独改过|不再跟随全局|特有项|特有的(设置|配置)"; Want = "单独设置" }
    @{ Lang = "en"; Pattern = "workspace-level"; Want = "Custom" }
    @{ Lang = "zh-TW"; Pattern = "工作區級|單獨改過|不再跟隨全域|特有項|特有的(設定|配置)"; Want = "單獨設定" }
    @{ Lang = "zh-CN"; Pattern = "还原[^，。；！？]{0,6}全局|全局[^，。；！？]{0,6}还原|使用全局配置"; Want = "改回全局"
        Why = "「还原」只在指「重新跟随全局」时禁用；窗口还原按钮、窗口大小还原与全局无关，不会命中" }
    @{ Lang = "zh-TW"; Pattern = "還原[^，。；！？]{0,6}全域|全域[^，。；！？]{0,6}還原|使用全域設定"; Want = "改回全域"
        Why = "同上" }
    @{ Lang = "en"; Pattern = "(?i)use the global setting again|(?i)hand every item back"; Want = "Reset to global / Reset all to global" }

    # 启用 / 打开 / 概览
    @{ Lang = "zh-CN"; Pattern = "启用此工作区|改动下次启用时(才)?生效"; Want = "启用 / 未启用" }
    @{ Lang = "en"; Pattern = "Activate this workspace"; Want = "Activate" }
    @{ Lang = "zh-TW"; Pattern = "啟用此工作區|改動下次啟用時(才)?生效"; Want = "啟用 / 未啟用" }
    @{ Lang = "zh-CN"; Pattern = "修改其他配置|编辑配置"; Want = "打开" }
    @{ Lang = "en"; Pattern = "Edit other settings"; Want = "Open" }
    @{ Lang = "zh-TW"; Pattern = "修改其他設定|編輯設定"; Want = "開啟" }
    @{ Lang = "zh-CN"; Pattern = "工作区首页"; Want = "概览" }
    @{ Lang = "en"; Pattern = "(?i)workspace home"; Want = "Overview" }
    @{ Lang = "zh-TW"; Pattern = "工作區首頁"; Want = "概覽" }

    # 绑定 / 进程 / 托盘：繁中用词
    @{ Lang = "zh-TW"; Pattern = "繫結"; Want = "綁定" }
    @{ Lang = "zh-TW"; Pattern = "行程"; Want = "處理程序" }
    @{ Lang = "zh-TW"; Pattern = "系統匣"; Want = "通知區域圖示" }

    # 指选 / 收录当前窗口
    @{ Lang = "zh-CN"; Pattern = "捕获"; Want = "指选 / 收录当前窗口" }
    @{ Lang = "zh-TW"; Pattern = "擷取"; Want = "指選 / 收錄目前視窗" }
    @{ Lang = "en"; Pattern = "(?i)captur\w*\s+(the\s+)?(open\s+)?(window|workspace)|(?i)(window|workspace)s?\s+(are\s+|were\s+)?captured"; Want = "Pick / Add open windows"
        Why = "只禁「选中 / 收录窗口」这层意思；capture the keyboard（录制时独占键盘）与 captured combination（录到的组合）宾语不是窗口，不会命中" }

    # 替换绑定 / 从当前窗口新建
    @{ Lang = "zh-CN"; Pattern = "窗口布局|按当前布局|覆盖当前工作区"; Want = "用当前窗口替换绑定 / 从当前窗口新建工作区" }
    @{ Lang = "en"; Pattern = "(?i)(save|overwrite)[^.]{0,20}window layout|(?i)workspace from current layout|(?i)overwrite the current workspace"; Want = "Replace bindings with open windows / New workspace from open windows" }
    @{ Lang = "zh-TW"; Pattern = "視窗版面|依目前配置新增|覆蓋目前工作區"; Want = "以目前視窗取代綁定 / 從目前視窗新增工作區" }

    # 其余功能名
    @{ Lang = "en"; Pattern = "Cycle through workspaces"; Want = "Cycle workspaces" }
    @{ Lang = "*"; Pattern = "效能模式"; Want = "效率模式" }
    @{ Lang = "zh-CN"; Pattern = "热键与鼠标(?!触发|监听|监控)"; Want = "鼠标与空闲"
        Why = "「热键与鼠标触发 / 监听 / 监控」说的是核心在听哪些通道，不是那个页面的名字" }
    @{ Lang = "zh-TW"; Pattern = "快速鍵與滑鼠(?!觸發|監聽|監控)"; Want = "滑鼠與閒置"; Why = "同上" }
    @{ Lang = "en"; Pattern = "(?i)hotkeys? and mouse(?! trigger| input| monitor)"; Want = "Mouse & idle"; Why = "同上" }
    @{ Lang = "zh-CN"; Pattern = "已关闭"; Want = "未设置"; OnlyKey = "^recorder\."
        Why = "热键状态的文案只在 recorder.* 下；开机自启、托盘图标处的「已关闭」是另一回事" }
    @{ Lang = "en"; Pattern = "(?i)\bdisabled\b"; Want = "Not set"; OnlyKey = "^recorder\."; Why = "同上" }
    @{ Lang = "zh-TW"; Pattern = "已關閉"; Want = "未設定"; OnlyKey = "^recorder\."; Why = "同上" }
)

# 一条文案过一遍术语表。$Key 为空表示不是 locale 条目（文档正文 / 核心文案）。
function Test-TermsIn([string]$Lang, [string]$Text, [string]$Where, [string]$Key) {
    foreach ($rule in $termRules) {
        if ($rule.Lang -ne "*" -and $rule.Lang -ne $Lang) { continue }
        if ($rule.OnlyKey -and ($null -eq $Key -or $Key -notmatch $rule.OnlyKey)) { continue }
        if ($rule.SkipKey -and $Key -and $Key -match $rule.SkipKey) { continue }
        if ($rule.SkipFile -and $Where -match $rule.SkipFile) { continue }
        foreach ($m in [regex]::Matches($Text, $rule.Pattern)) {
            Add-Problem "$Where 用了禁用写法 `"$($m.Value)`"，术语表写作「$($rule.Want)」"
        }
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
            Test-TermsIn $e.Lang $e.Value "catalog.rs Msg::$($e.Key)（$($e.Lang)）" $null
        }
    }
    if (Test-ShouldCheck "docs/*") {
        foreach ($lang in $docRoots.Keys) {
            $dir = Join-Path $docRoots[$lang] "guide"
            if (-not (Test-Path $dir)) { continue }
            Get-ChildItem $dir -Recurse -File -Filter *.md | ForEach-Object {
                $rel = $_.FullName.Substring($root.Length + 1).Replace('\', '/')
                $lines = Get-DocProseLines $_.FullName
                for ($i = 0; $i -lt $lines.Count; $i++) {
                    if ($lines[$i]) { Test-TermsIn $lang $lines[$i] "$rel :$($i + 1)" $null }
                }
            }
        }
    }
}

# ---- 执行 --------------------------------------------------------------------
Push-Location $root
try {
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
