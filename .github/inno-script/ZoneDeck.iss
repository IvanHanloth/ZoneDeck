; ZoneDeck 安装脚本
; 由 scripts/package.ps1 -Installer 或 CI 调用：
; MyAppVersion  展示用版本号，可含预发布后缀（3.1.0-rc.1）
; MyAppVersion4 文件资源用四段数字号，必须纯数字（3.1.0.0）
; SignedUninstallerDir 可选，卸载程序签名文件所在目录（见 package.ps1 -PrepareUninstaller）
;
; 依赖 package.ps1 先组装好便携文件夹 dist\ZoneDeck，安装包的文件与许可协议都取自那里。
; 需要 Inno Setup 7+：简繁中文语言包自 7.0 起才随官方安装包分发（见 scripts/install-inno.ps1）。

; 不设默认值：写死的版本号迟早会过期，装出一个版本号对不上的包比编译失败更难发现。
#ifndef MyAppVersion
  #error "缺少 MyAppVersion：请用 scripts/package.ps1 -Installer 编译，由它从 Cargo.toml 取版本号传入"
#endif
#ifndef MyAppVersion4
  #error "缺少 MyAppVersion4：请用 scripts/package.ps1 -Installer 编译"
#endif

#define MyAppName "ZoneDeck"
#define MyAppPublisher "Ivan Hanloth"
#define MyAppURL "https://github.com/IvanHanloth/ZoneDeck"
#define CoreExe "ZoneDeck.exe"
; 改名（Boss Key → ZoneDeck）前的核心映像名，升级时用于结束旧进程并删除旧文件
#define LegacyCoreExe "Boss Key.exe"
#define LegacyAppName "Boss Key"
; v2 的映像名。v2 是另一个安装包（AppId 不同），装 ZoneDeck 不会替换它的文件
#define V2Exe "Boss-Key.exe"
#define ConfigExe "config.exe"
#define SourceDir "..\..\dist\ZoneDeck"
; 文件名须与 crates/common/src/paths.rs 的 INSTALLED_MARKER 一致
#define InstalledMarker "installed.marker"
; 须与 crates/platform/src/ui/toast.rs 的 AUMID 一致，见 [Icons]
#define AppUserModelID "IvanHanloth.ZoneDeck"
#define AppGuid "{BA8E9784-B92D-48EE-B447-99709232260B}"

[Setup]
AppId={{#AppGuid}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
VersionInfoVersion={#MyAppVersion4}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}
; 程序只有 64 位版本，安装程序也用 64 位：x64 同时把 ArchitecturesAllowed 与
; ArchitecturesInstallIn64BitMode 的默认值变为 x64compatible，按机器安装时装进
; Program Files，卸载信息写在注册表的 64 位视图。
SetupArchitecture=x64
; 3.2.0 及以前是 32 位安装模式，按机器安装的那些须原地升级，见 [Code] 的 LegacyMachineDir。
DefaultDirName={code:DefaultAppDir}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
; 复用便携版里的那份，避免和仓库根 LICENSE 各自漂移
LicenseFile={#SourceDir}\LICENSE.txt
; 默认普通权限安装（{autopf} 此时为 %LocalAppData%\Programs）：不必为装个隐藏窗口的小工具
; 弹 UAC。仍允许在启动对话框改选「为所有用户安装」装进 Program Files。
; 两种模式下数据都在 %APPDATA%\ZoneDeck，与安装目录无关，见 crates/common/src/paths.rs。
; 升级时 Inno 沿用上次的安装模式（UsePreviousPrivileges 默认开）；它看不到 32 位视图里的
; 按机器安装，那种情形由 [Code] 的 InitializeSetup 处理。
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..\..\dist\installer
OutputBaseFilename=ZoneDeck-{#MyAppVersion}-Setup
SetupIconFile=static\icon.ico
UninstallDisplayIcon={app}\{#CoreExe}
#ifdef SignedUninstallerDir
SignedUninstaller=yes
SignedUninstallerDir={#SignedUninstallerDir}
#endif
Compression=lzma
SolidCompression=yes
WizardStyle=modern
; 关闭正在运行的核心/配置程序后再安装
CloseApplications=yes
CloseApplicationsFilter=*.exe

; InfoBeforeFile 为隐私声明页，正文由 scripts/gen-privacy.ps1 从 docs 下的 Markdown 生成，
; 产物不入库；直接调 ISCC 而不先跑 package.ps1 时这三个文件不存在，编译会在此报错。
[Languages]
Name: "chinesesimplified"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"; InfoBeforeFile: "privacy\PRIVACY.chinesesimplified.txt"
Name: "chinesetraditional"; MessagesFile: "compiler:Languages\ChineseTraditional.isl"; InfoBeforeFile: "privacy\PRIVACY.chinesetraditional.txt"
Name: "english"; MessagesFile: "compiler:Default.isl"; InfoBeforeFile: "privacy\PRIVACY.english.txt"

; 覆盖 Inno 内置的「信息」页文案，让它明说这一页是隐私声明。
[Messages]
chinesesimplified.WizardInfoBefore=隐私声明
chinesesimplified.InfoBeforeLabel=请在继续安装前阅读 ZoneDeck 隐私声明。
chinesesimplified.InfoBeforeClickLabel=阅读完毕后，请点击“下一步”继续安装。
chinesetraditional.WizardInfoBefore=隱私權聲明
chinesetraditional.InfoBeforeLabel=請在繼續安裝前閱讀 ZoneDeck 隱私權聲明。
chinesetraditional.InfoBeforeClickLabel=閱讀完畢後，請按「下一步」繼續安裝。
english.WizardInfoBefore=Privacy Statement
english.InfoBeforeLabel=Please read the ZoneDeck Privacy Statement before continuing.
english.InfoBeforeClickLabel=When you have finished reading, click Next to continue.

[CustomMessages]
chinesesimplified.KeepConfigPrompt=是否保留配置文件（config.json）？%n%n选择“是”将保留你的设置与能效统计，重新安装后可继续使用；%n选择“否”将删除包括配置文件在内的全部数据。
chinesetraditional.KeepConfigPrompt=是否保留設定檔（config.json）？%n%n選擇「是」將保留你的設定與能效統計，重新安裝後可繼續使用；%n選擇「否」將刪除包括設定檔在內的全部資料。
english.KeepConfigPrompt=Do you want to keep your settings file (config.json)?%n%nChoose "Yes" to keep your settings and power stats for a future reinstall;%nchoose "No" to delete all data, including the settings file.
chinesesimplified.AppStillRunning=ZoneDeck 仍在运行，无法替换程序文件。%n%n请先从托盘图标菜单退出 ZoneDeck（它以管理员身份运行时，需在提权提示中选择“是”才能自动结束），然后重新运行安装程序。
chinesetraditional.AppStillRunning=ZoneDeck 仍在執行，無法取代程式檔案。%n%n請先從系統匣圖示選單結束 ZoneDeck（它以系統管理員身分執行時，需在權限提示中選擇「是」才能自動結束），然後重新執行安裝程式。
english.AppStillRunning=ZoneDeck is still running, so its program files cannot be replaced.%n%nPlease exit ZoneDeck from its tray icon menu (when it runs as administrator, choose "Yes" at the elevation prompt to have it closed automatically), then run Setup again.
chinesesimplified.TasksRemain=ZoneDeck 的计划任务需要管理员权限才能删除，现在仍留在系统里。%n%n请打开 Windows 的“任务计划程序”，在“任务计划程序库”中删除以下任务，以免其他程序借它们取得管理员权限：%n%n%1
chinesetraditional.TasksRemain=ZoneDeck 的排程工作需要系統管理員權限才能刪除，現在仍留在系統裡。%n%n請開啟 Windows 的「工作排程器」，在「工作排程器程式庫」中刪除以下工作，以免其他程式藉由它們取得系統管理員權限：%n%n%1
english.TasksRemain=Deleting ZoneDeck's scheduled tasks needs administrator rights, so they are still on this computer.%n%nTo keep other programs from using them to gain administrator rights, open Windows Task Scheduler and delete these tasks from the Task Scheduler Library:%n%n%1
chinesesimplified.SettingsShortcut=设置
chinesetraditional.SettingsShortcut=設定
english.SettingsShortcut=Settings

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

; 旧品牌安装的残留：同 AppId 原地升级不会替换掉旧文件名的 exe 与旧名称的快捷方式，须显式删除。
[InstallDelete]
Type: files; Name: "{app}\{#LegacyCoreExe}"
Type: files; Name: "{autodesktop}\{#LegacyAppName}.lnk"
Type: filesandordirs; Name: "{autoprograms}\{#LegacyAppName}"
; 便携版首次弹通知时会在开始菜单根目录自建一个同名快捷方式（见 crates/platform/src/ui/toast.rs）。
; 装过之后 {group} 下已有带同一 AppUserModelID 的那份，留着它只会让开始菜单出现两个入口。
Type: files; Name: "{userprograms}\{#MyAppName}.lnk"
; 删掉中文名的设置快捷方式，否则非简中安装会与本地化名称并存
Type: files; Name: "{group}\{#MyAppName} 设置.lnk"; Languages: chinesetraditional english

[UninstallDelete]
; 同上：卸载只会自动清掉 [Icons] 建的那些，便携版自建的这个得显式删。
Type: files; Name: "{userprograms}\{#MyAppName}.lnk"
; 从 32 位安装模式升级而来时，当初勾选创建的桌面快捷方式不在新的卸载日志里。
Type: files; Name: "{autodesktop}\{#MyAppName}.lnk"

[Files]
Source: "{#SourceDir}\{#CoreExe}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\{#ConfigExe}"; DestDir: "{app}"; Flags: ignoreversion
; GPL 要求随程序附上许可全文
Source: "{#SourceDir}\LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#SourceDir}\NOTICE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "static\icon.ico"; DestDir: "{app}"; Flags: ignoreversion
; 安装版标记：程序据它把数据存到 %APPDATA%\ZoneDeck 而非安装目录（见 crates/common/src/paths.rs）。
; 不放在便携文件夹 dist\ZoneDeck 里，故直接从脚本目录取——便携版有了它就不便携了。
Source: "{#InstalledMarker}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
; AppUserModelID 是 Toast 通知的前提：未打包的 Win32 程序必须有一条带该属性的
; 快捷方式，通知平台才认领它。取值须与 crates/platform/src/ui/toast.rs 的 AUMID 逐字相同，
; 对不上时核心会认领这条快捷方式、把属性改成它认的值（见 ensure_registered）。
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#CoreExe}"; AppUserModelID: "{#AppUserModelID}"
Name: "{group}\{#MyAppName} {cm:SettingsShortcut}"; Filename: "{app}\{#ConfigExe}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#CoreExe}"; AppUserModelID: "{#AppUserModelID}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#CoreExe}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[Code]
// 自启残留项，须与 crates/platform/src/autostart.rs 中的常量保持一致。
// Legacy* 为改名（Boss Key → ZoneDeck）前的名称，仅用于清理旧残留。
const
  AutostartTaskName = 'ZoneDeckAutostart';
  // 免确认提权任务（autostart.rs 的 ELEVATED_TASK_NAME）及其路径记录值。
  ElevatedTaskName = 'ZoneDeckElevated';
  ElevatedMarkerValue = 'ElevatedTaskExe';
  LegacyAutostartTaskName = 'BossKeyAutostart';
  RunSubkey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  RunValueName = 'ZoneDeck Application';
  LegacyRunValueName = 'Boss Key Application';
  // 登录时上报匿名用量的启动项，须与 autostart.rs 的 REPORT_REG_VALUE_NAME 一致。
  ReportRunValueName = 'ZoneDeck Usage Report';
  // 自启迁移标记，须与 autostart.rs 的 MIGRATION_MARKER_* 一致：安装前必须删掉旧
  // 看门狗任务，核心首启时旧残留已不在，只能凭此标记得知用户此前开着自启并重建。
  MigrationMarkerSubkey = 'Software\ZoneDeck';
  MigrationMarkerValue = 'MigrateAutostart';
  // 配置界面（Tauri）的 WebView2 用户数据目录名，等于 tauri.conf.json 里的 identifier。
  WebViewDataDirName = 'cn.hanloth.zonedeck.config';
  LegacyWebViewDataDirName = 'cn.hanloth.bosskey.config';
  UninstallSubkey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#AppGuid}_is1';

// 3.2.0 及以前按机器安装的目录，没有则为空串。那时是 32 位安装模式，卸载信息写在 HKLM 的
// 32 位视图；现在的 64 位安装模式只查 64 位视图，不特意去找就会当成全新安装，装出第二份。
function LegacyMachineDir: String;
begin
  Result := '';
  if RegQueryStringValue(HKLM32, UninstallSubkey, 'Inno Setup: App Path', Result) then
    Result := RemoveBackslashUnlessRoot(Result);
  if (Result <> '') and not DirExists(Result) then
    Result := '';
end;

// 旧的按机器安装沿用原目录，不搬进 64 位的 Program Files：自启任务、免确认提权任务与
// 用量上报启动项都记着旧 exe 的绝对路径，换目录会让它们全部失效。
function DefaultAppDir(Param: String): String;
begin
  Result := '';
  if IsAdminInstallMode then
    Result := LegacyMachineDir;
  if Result = '' then
    Result := ExpandConstant('{autopf}\{#MyAppName}');
end;

function HasParam(Name: String): Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), Name) = 0 then
      Result := True;
end;

// 传给重新启动的安装程序的参数：去掉 Inno 内部参数与会重复给出的那些，其余原样带上。
function RelaunchParams: String;
var
  I: Integer;
  P, U: String;
begin
  Result := '/ALLUSERS /LANG=' + ActiveLanguage;
  for I := 1 to ParamCount do
  begin
    P := ParamStr(I);
    U := Uppercase(P);
    if (Pos('/SL5=', U) = 1) or (Pos('/SPAWNWND=', U) = 1) or (Pos('/NOTIFYWND=', U) = 1) or
       (Pos('/LANG=', U) = 1) or (U = '/ALLUSERS') then
      Continue;
    Result := Result + ' ' + AddQuotes(P);
  end;
end;

// 已有旧的按机器安装、却在按用户模式下运行：改以「所有用户」模式重新启动去升级它，
// 否则会在用户目录里另装一份。等同于 UsePreviousPrivileges 对 64 位安装所做的事，
// 同样只在没有用命令行指定安装模式时生效。
function InitializeSetup: Boolean;
var
  ResultCode: Integer;
begin
  Result := True;
  if IsAdminInstallMode or HasParam('/CURRENTUSER') or (LegacyMachineDir = '') or
     RegKeyExists(HKEY_CURRENT_USER, UninstallSubkey) then
    Exit;
  Log('发现 32 位安装模式的按机器安装，改以所有用户模式重新启动：' + LegacyMachineDir);
  Result := not Exec(ExpandConstant('{srcexe}'), RelaunchParams, '',
    SW_SHOWNORMAL, ewNoWait, ResultCode);
end;

// 原地升级不该让用户改目录；Inno 对认得出的旧安装本就跳过这一页。
function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := (PageID = wpSelectDir) and IsAdminInstallMode and (LegacyMachineDir <> '');
end;

// 装完后清掉旧的 32 位安装留下的卸载信息，否则「已安装的应用」里会有两条。
// 两种安装模式的卸载日志不能续写，Inno 会另建 unins001，原来的 unins000 也一并删掉。
procedure RemoveLegacyUninstaller;
var
  AppDir, Current: String;
  Rec: TFindRec;
begin
  AppDir := RemoveBackslashUnlessRoot(ExpandConstant('{app}'));
  if IsAdminInstallMode and (CompareText(LegacyMachineDir, AppDir) = 0) then
    RegDeleteKeyIncludingSubkeys(HKLM32, UninstallSubkey);

  Current := ChangeFileExt(ExtractFileName(ExpandConstant('{uninstallexe}')), '');
  if FindFirst(AppDir + '\unins*.*', Rec) then
  try
    repeat
      if CompareText(ChangeFileExt(Rec.Name, ''), Current) <> 0 then
        DeleteFile(AppDir + '\' + Rec.Name);
    until not FindNext(Rec);
  finally
    FindClose(Rec);
  end;
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
    RemoveLegacyUninstaller;
end;

// 强制结束核心与配置进程（新旧映像名都杀，升级时旧核心仍在运行）。
// 核心是无窗口常驻进程，CloseApplications 关不掉它；
// 且旧映像名 "Boss Key.exe" 含空格，taskkill 的 /IM 值必须加引号，否则参数被拆断而失败。
procedure KillRunningApps;
var
  ResultCode: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM "{#CoreExe}"', '',
    SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM "{#LegacyCoreExe}"', '',
    SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM "{#ConfigExe}"', '',
    SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

// 核心、旧品牌核心或配置程序是否还有进程在。用 tasklist 而非 taskkill 的退出码判断：
// 它能列出提权进程的映像名，不受安装程序自身权限的限制。读不到进程列表时当作已结束。
function AppsStillRunning: Boolean;
var
  ResultCode, I: Integer;
  Output: TExecOutput;
  Line: String;
begin
  Result := False;
  if not ExecAndCaptureOutput(ExpandConstant('{sys}\tasklist.exe'), '/NH /FO CSV', '',
     SW_HIDE, ewWaitUntilTerminated, ResultCode, Output) then
    Exit;
  for I := 0 to GetArrayLength(Output.StdOut) - 1 do
  begin
    // CSV 每行以带引号的映像名开头，如 "ZoneDeck.exe","1234",...
    Line := Lowercase(Output.StdOut[I]);
    if (Pos('"' + Lowercase('{#CoreExe}') + '"', Line) = 1) or
       (Pos('"' + Lowercase('{#LegacyCoreExe}') + '"', Line) = 1) or
       (Pos('"' + Lowercase('{#ConfigExe}') + '"', Line) = 1) then
    begin
      Result := True;
      Exit;
    end;
  end;
end;

// taskkill /F 只是发出终止请求，进程对象（以及对 exe 的占用）要稍后才释放，等它真正消失。
function WaitAppsExited(TimeoutMs: Integer): Boolean;
begin
  Result := not AppsStillRunning;
  while (not Result) and (TimeoutMs > 0) do
  begin
    Sleep(250);
    TimeoutMs := TimeoutMs - 250;
    Result := not AppsStillRunning;
  end;
end;

// 结束核心与配置进程，必要时提权。返回是否都已结束。
// 开着「始终以管理员身份运行」时核心是管理员进程，由它拉起的配置程序也是；而安装程序默认按
// 普通权限运行（PrivilegesRequired=lowest），taskkill 会因拒绝访问而失败，Restart Manager
// 同样关不掉它们，文件替换随之失败。此时经 UAC 提权再执行一次 taskkill，只弹这一次。
function CloseRunningApps: Boolean;
var
  ErrorCode: Integer;
begin
  KillRunningApps;
  Result := WaitAppsExited(3000);
  if Result or IsAdmin then
    Exit;
  Log('普通权限无法结束正在运行的 ZoneDeck（可能以管理员身份运行），请求提权后重试');
  if ShellExec('runas', ExpandConstant('{sys}\taskkill.exe'),
       '/F /IM "{#CoreExe}" /IM "{#LegacyCoreExe}" /IM "{#ConfigExe}" /IM "{#V2Exe}"', '',
       SW_HIDE, ewWaitUntilTerminated, ErrorCode) then
    Result := WaitAppsExited(3000)
  else
    Log('提权被拒绝或失败：' + SysErrorMessage(ErrorCode));
end;

// 结束仍在运行的 v2，否则它会继续占着同样的热键。只在安装时做：
// v2 与 ZoneDeck 各装各的，卸载 ZoneDeck 不该动它。
procedure KillV2;
var
  ResultCode: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM "{#V2Exe}"', '',
    SW_HIDE, ewWaitUntilTerminated, ResultCode);
end;

// 清理旧品牌的自启残留。安装与卸载都要做：升级会删掉旧 exe，旧任务再触发只会空转报错。
procedure RemoveLegacyAutostart;
var
  ResultCode: Integer;
begin
  Exec(ExpandConstant('{sys}\schtasks.exe'),
    '/Delete /F /TN "' + LegacyAutostartTaskName + '"', '',
    SW_HIDE, ewWaitUntilTerminated, ResultCode);
  RegDeleteValue(HKEY_CURRENT_USER, RunSubkey, LegacyRunValueName);
end;

// 计划任务是否存在。普通权限也查得到本账户的管理员任务，只是删不掉。
function TaskExists(Name: String): Boolean;
var
  ResultCode: Integer;
begin
  Result := Exec(ExpandConstant('{sys}\schtasks.exe'), '/Query /TN "' + Name + '"', '',
    SW_HIDE, ewWaitUntilTerminated, ResultCode) and (ResultCode = 0);
end;

// 旧品牌的自启注册（计划任务或 Run 值）是否存在。
function LegacyAutostartPresent: Boolean;
var
  Value: string;
begin
  Result := RegQueryStringValue(HKEY_CURRENT_USER, RunSubkey, LegacyRunValueName, Value) or
    TaskExists(LegacyAutostartTaskName);
end;

// 清理自启残留：先删计划任务，否则任务里的失败自动重启（看门狗）会在卸载途中
// 把核心重新拉起、重新占用文件；再删注册表启动项。
procedure RemoveAutostart;
var
  ResultCode: Integer;
begin
  Exec(ExpandConstant('{sys}\schtasks.exe'),
    '/Delete /F /TN "' + AutostartTaskName + '"', '',
    SW_HIDE, ewWaitUntilTerminated, ResultCode);
  RegDeleteValue(HKEY_CURRENT_USER, RunSubkey, RunValueName);
  RegDeleteValue(HKEY_CURRENT_USER, RunSubkey, ReportRunValueName);
  RemoveLegacyAutostart;
  // 提权任务指向的 exe 即将被删，留着就是一个指向空位置的最高权限任务。
  Exec(ExpandConstant('{sys}\schtasks.exe'),
    '/Delete /F /TN "' + ElevatedTaskName + '"', '',
    SW_HIDE, ewWaitUntilTerminated, ResultCode);
  RegDeleteValue(HKEY_CURRENT_USER, MigrationMarkerSubkey, ElevatedMarkerValue);
  // 未被核心消费的迁移标记一并清掉（装完从未运行核心就卸载的情形）。
  RegDeleteValue(HKEY_CURRENT_USER, MigrationMarkerSubkey, MigrationMarkerValue);
  RegDeleteKeyIfEmpty(HKEY_CURRENT_USER, MigrationMarkerSubkey);
end;

// 还没删掉的计划任务，每行一个；都删掉了则为空串。
function RemainingTasks: String;
begin
  Result := '';
  if TaskExists(AutostartTaskName) then
    Result := Result + AutostartTaskName + #13#10;
  if TaskExists(ElevatedTaskName) then
    Result := Result + ElevatedTaskName + #13#10;
  if TaskExists(LegacyAutostartTaskName) then
    Result := Result + LegacyAutostartTaskName + #13#10;
end;

// 卸载时摘掉自启并结束进程。管理员注册的任务、管理员身份的核心，普通权限都动不了；
// 只要剩下一样，就经 UAC 一并处理，只弹这一次。任务必须删干净：程序文件夹可能是普通权限
// 可写的，留下最高权限的任务，别的程序放一个同名 exe 进去就能拿到管理员权限。
procedure RemoveAutostartAndCloseApps;
var
  ErrorCode: Integer;
  AppsClosed: Boolean;
  Tasks, SchTasks: String;
begin
  RemoveAutostart;
  KillRunningApps;
  AppsClosed := WaitAppsExited(3000);
  Tasks := RemainingTasks;
  if AppsClosed and (Tasks = '') then
    Exit;

  if not IsAdmin then
  begin
    Log('普通权限删不掉计划任务或结束不了 ZoneDeck，请求提权后重试');
    SchTasks := '"' + ExpandConstant('{sys}\schtasks.exe') + '" /Delete /F /TN ';
    // 先删任务再结束进程，否则任务的失败自动重启会把核心重新拉起。
    // cmd /S 只去掉最外层的一对引号，里面的原样执行。
    if ShellExec('runas', ExpandConstant('{sys}\cmd.exe'),
         '/D /S /C "' + SchTasks + AutostartTaskName +
         ' & ' + SchTasks + ElevatedTaskName +
         ' & ' + SchTasks + LegacyAutostartTaskName +
         ' & "' + ExpandConstant('{sys}\taskkill.exe') +
         '" /F /IM "{#CoreExe}" /IM "{#LegacyCoreExe}" /IM "{#ConfigExe}""', '',
         SW_HIDE, ewWaitUntilTerminated, ErrorCode) then
      WaitAppsExited(3000)
    else
      Log('提权被拒绝或失败：' + SysErrorMessage(ErrorCode));
    Tasks := RemainingTasks;
  end;

  if Tasks = '' then
    Exit;
  Log('以下计划任务未能删除：' + Tasks);
  if not UninstallSilent then
    MsgBox(FmtMessage(CustomMessage('TasksRemain'), [Tasks]), mbError, MB_OK);
end;

// 安装前结束正在运行的核心（无窗口进程，CloseApplications 无法关闭它），并摘掉
// 旧品牌的自启看门狗——它指向的旧 exe 即将被删除。删之前若发现旧自启存在，先写
// 迁移标记，核心首次启动据它按用户偏好在新名称下重建（autostart.rs migrate_legacy）。
function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  if LegacyAutostartPresent then
    RegWriteStringValue(HKEY_CURRENT_USER, MigrationMarkerSubkey, MigrationMarkerValue, '1');
  RemoveLegacyAutostart;
  KillV2;
  // 关不掉就停在这一页说明原因，别往下走到一半再报「文件被占用」。
  if CloseRunningApps then
    Result := ''
  else
    Result := CustomMessage('AppStillRunning');
end;

// 清理一个数据目录里的运行时产物（日志、恢复文件、用量计数、缓存、写入残留）。
// 配置文件 config.json 与能效统计 stats.json 除外，它们的去留由用户决定。
// 程序新增数据文件时须同步到这里。带 * 的会连同 .tmp（写到一半）与 .corrupt（解析失败留底）一起删。
// config.json.tmp 是原子保存的中间文件，写到一半崩溃会留下；
// .ZoneDeck-write-probe-* 是可写性探测的探针文件，进程被强杀时会留下（旧版前缀为 .BossKey-）。
// 二者都不该留在磁盘上，且留着会让空目录删不掉。
procedure RemoveRuntimeFiles(Dir: string);
begin
  DelTree(Dir + '\logs', True, True, True);
  DelTree(Dir + '\recovery.json*', False, True, False);
  DelTree(Dir + '\tray_icons.json*', False, True, False);
  DeleteFile(Dir + '\stats.json.tmp');
  DeleteFile(Dir + '\stats.json.corrupt');
  DelTree(Dir + '\usage.json*', False, True, False);
  DelTree(Dir + '\usage_sent.json*', False, True, False);
  DeleteFile(Dir + '\verhub_cache.json');
  // SDK 的中间文件名为 verhub_analytics.<进程号>.tmp。
  DelTree(Dir + '\verhub_analytics.*', False, True, False);
  DeleteFile(Dir + '\config.json.tmp');
  DelTree(Dir + '\.ZoneDeck-write-probe-*', False, True, False);
  DelTree(Dir + '\.BossKey-write-probe-*', False, True, False);
end;

// 清理配置界面的 WebView2 用户数据目录（%LOCALAPPDATA%\<identifier>\EBWebView）。
// 它不在数据目录里，位置由 Tauri 按 identifier 决定，不删会残留几十 MB 的浏览器缓存。
// 里面只有缓存与本地存储，用户设置在 config.json 中，故不受「是否保留配置」影响。
procedure RemoveWebViewData;
begin
  DelTree(ExpandConstant('{localappdata}\' + WebViewDataDirName), True, True, True);
  DelTree(ExpandConstant('{localappdata}\' + LegacyWebViewDataDirName), True, True, True);
end;

// 卸载时清理：
// - usUninstall（删文件前）：摘掉自启看门狗并结束进程，确保核心不会被重新拉起、文件不被占用。
// - usPostUninstall（删文件后）：清理运行时产物（日志、恢复文件、用量计数、缓存、WebView2 用户数据），
//   并询问是否保留配置文件；保留则留下 config.json 与能效统计 stats.json，不保留则连同整个目录一起删除。
//   静默卸载不弹窗，默认保留配置。
//
// 安装版的数据在 %APPDATA%\ZoneDeck（见 crates/common/src/paths.rs）。安装目录里也扫一遍：
// 早期版本把数据放在那里，迁移时删不掉的原文件会留下。
//
// 提权卸载（按机器安装）时 {userappdata} / {localappdata} 指向执行卸载的账户：与当初安装的是
// 同一账户（UAC 提权自己）时正确，由另一个管理员账户授权时则指向错误的用户目录，那里找不到
// 文件、什么也不会删。宁可留下也不去遍历所有用户目录误删别人的数据。
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  AppDir, UserDir, LegacyUserDir: string;
  KeepConfig: Boolean;
begin
  if CurUninstallStep = usUninstall then
  begin
    // 卸载无法中途停下，关不掉时由 Inno 照常提示文件被占用。
    RemoveAutostartAndCloseApps;
    Exit;
  end;

  if CurUninstallStep <> usPostUninstall then
    Exit;
  AppDir := ExpandConstant('{app}');
  UserDir := ExpandConstant('{userappdata}\ZoneDeck');
  // 旧品牌数据目录：程序启动时会自动迁走，但迁移被占用挡下时它还在原处。
  LegacyUserDir := ExpandConstant('{userappdata}\BossKey');
  RemoveRuntimeFiles(AppDir);
  RemoveRuntimeFiles(UserDir);
  RemoveRuntimeFiles(LegacyUserDir);
  RemoveWebViewData;

  if FileExists(AppDir + '\config.json') or FileExists(UserDir + '\config.json') then
  begin
    KeepConfig := UninstallSilent or
      (MsgBox(CustomMessage('KeepConfigPrompt'), mbConfirmation, MB_YESNO) = IDYES);
    if not KeepConfig then
    begin
      DelTree(AppDir, True, True, True);
      DelTree(UserDir, True, True, True);
      DelTree(LegacyUserDir, True, True, True);
      Exit;
    end;
  end
  else
  begin
    // 没有配置可保留，单独剩下的能效统计也不留。
    DeleteFile(AppDir + '\stats.json');
    DeleteFile(UserDir + '\stats.json');
  end;

  // 只在目录已空时收尾，留着配置的目录会被跳过。
  RemoveDir(AppDir);
  RemoveDir(UserDir);
  RemoveDir(LegacyUserDir);
end;
