use serde::{Deserialize, Serialize};

pub const PIPE_NAME: &str = r"\\.\pipe\zonedeck";

/// 核心的单实例互斥体：核心从启动握到退出。管道在两次连接之间会短暂不存在，
/// 核心刚启动时也还没建好，它在不在运行以这个互斥体为准。
pub const CORE_MUTEX_NAME: &str = "ZoneDeck_SingleInstance_Mutex";

/// 监控停用的看门狗时长：超过这么久没收到心跳，核心自动恢复监控。
pub const SUSPEND_TIMEOUT_MS: u32 = 15_000;
/// 配置程序重发停用心跳的建议间隔，须显著小于 `SUSPEND_TIMEOUT_MS`。
pub const SUSPEND_HEARTBEAT_MS: u32 = 4_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum Command {
    /// 重新读取配置文件。新配置要切去设了访问密码的工作区时，其余改动照常生效，切换这一项
    /// 先按住：回 [`Response::AuthRequired`]，没法向用户要密码则回 [`Response::Error`]。
    ReloadConfig,
    GetState,
    GetElevation,
    /// 一次往返取回全部状态（隐藏态 + 权限）。
    GetStatus,
    Hide,
    Show,
    Toggle,
    SetAutostart {
        enabled: bool,
        /// `true` 注册最高权限计划任务；仅在 `enabled=true` 时有意义。
        admin: bool,
    },
    /// 临时停用 / 恢复全局热键与鼠标监控。停用有状态，须持续心跳续期。
    SetHotkeys {
        enabled: bool,
    },
    /// 窗口恢复工具：恢复显示指定句柄。在隐藏记录里的窗口按整进程释放，
    /// 不在记录里的直接恢复显示。
    ReleaseWindows {
        hwnds: Vec<i64>,
    },
    /// 窗口恢复工具：隐藏指定句柄并纳入核心隐藏记录，不施加静音 / 冻结 / 暂停键。
    AdoptWindows {
        hwnds: Vec<i64>,
    },
    /// 切换到指定工作区：藏起当前工作区的窗口，恢复目标工作区的。
    SwitchDeck {
        id: String,
    },
    /// 循环切换到下一个工作区。
    CycleDeck,
    /// 显示或隐藏指定窗口组；回 [`Response::HiddenSets`]。
    ToggleSet {
        id: String,
    },
    /// 列出临时归入各工作区的窗口；回 [`Response::TemporaryWindows`]。
    GetTemporaryWindows,
    /// 打开配置界面。
    OpenSettings,
    /// 把能效统计清零。核心在运行时必须走这里，否则它内存里的旧值会覆盖回文件。
    ResetPowerStats,
    Quit,
    /// 来晚的管理员实例请普通权限的核心让位；回 [`Response::Yielding`]。
    /// 与 `Quit` 不同：任何地方还藏着东西就不答应，不会放出窗口，也不索要密码。
    YieldToElevated,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    Ok,
    State {
        hidden: bool,
    },
    Elevated {
        elevated: bool,
    },
    /// `monitoring`：核心是否正在监听热键与鼠标。
    /// `auto_hide_enabled`：自动隐藏当前是否启用。
    Status {
        hidden: bool,
        elevated: bool,
        monitoring: bool,
        #[serde(default)]
        auto_hide_enabled: bool,
        /// 核心当前启用的工作区 id。
        #[serde(default)]
        active_deck: String,
        /// 核心自行写配置的次数，启动时为 0；配置界面据此判断手里的副本是否过期。
        #[serde(default)]
        config_rev: u64,
        /// 此刻处于隐藏状态的窗口组 id，按配置里的次序。
        #[serde(default)]
        hidden_sets: Vec<String>,
        /// 核心正在等用户输入访问密码。
        #[serde(default)]
        auth_pending: bool,
    },
    /// 该动作会放出设了访问密码的工作区或窗口组的窗口：动作尚未执行，
    /// 核心已开始向用户索要密码，通过后自行执行。
    AuthRequired,
    /// 切换窗口组之后，此刻处于隐藏状态的窗口组 id。
    HiddenSets {
        ids: Vec<String>,
    },
    /// 是否答应让位；答应了随即退出。
    Yielding {
        accepted: bool,
    },
    /// 临时归入各工作区的窗口，只列有临时窗口的工作区，按配置里的次序。
    TemporaryWindows {
        groups: Vec<TemporaryGroup>,
    },
    Error {
        message: String,
    },
}

/// 临时归入某个工作区的一组窗口：工作区启用期间新打开、没被任何规则认领的窗口。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemporaryGroup {
    pub deck_id: String,
    pub windows: Vec<TemporaryWindow>,
}

/// 一个临时归属的窗口。`visible` 为假时它正随所属工作区藏着。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemporaryWindow {
    pub hwnd: i64,
    pub title: String,
    pub process: String,
    #[serde(default)]
    pub path: String,
    pub visible: bool,
}

impl Command {
    pub fn to_line(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn from_line(line: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(line)
    }
}

impl Response {
    pub fn to_line(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn from_line(line: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(line)
    }
}

/// 连接常驻核心命名管道服务端的客户端。
pub struct PipeClient {
    pipe_name: String,
    connect_attempts: u32,
    connect_interval: std::time::Duration,
}

impl PipeClient {
    pub fn new(pipe_name: impl Into<String>) -> Self {
        Self {
            pipe_name: pipe_name.into(),
            connect_attempts: 25,
            connect_interval: std::time::Duration::from_millis(40),
        }
    }

    pub fn connect_default() -> Self {
        Self::new(PIPE_NAME)
    }

    /// 快速失败模式：只尝试连接一次，不重试。
    pub fn fast(mut self) -> Self {
        self.connect_attempts = 1;
        self
    }

    pub fn send(&self, command: &Command) -> std::io::Result<Response> {
        use std::io::{BufRead, BufReader, Write};

        let file = self.open_with_retry()?;
        let mut writer = file.try_clone()?;
        let mut line = command.to_line().map_err(json_to_io)?;
        line.push('\n');
        writer.write_all(line.as_bytes())?;
        writer.flush()?;

        let mut reader = BufReader::new(file);
        let mut response = String::new();
        reader.read_line(&mut response)?;
        Response::from_line(response.trim_end()).map_err(json_to_io)
    }

    fn open_with_retry(&self) -> std::io::Result<std::fs::File> {
        let mut last_err = None;
        for _ in 0..self.connect_attempts.max(1) {
            match std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&self.pipe_name)
            {
                Ok(file) => return Ok(file),
                Err(e) => {
                    last_err = Some(e);
                    std::thread::sleep(self.connect_interval);
                }
            }
        }
        Err(last_err
            .unwrap_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "命名管道不可用")))
    }
}

fn json_to_io(e: serde_json::Error) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_round_trip_all_variants() {
        let cases = [
            Command::ReloadConfig,
            Command::GetState,
            Command::GetElevation,
            Command::GetStatus,
            Command::Hide,
            Command::Show,
            Command::Toggle,
            Command::SetAutostart {
                enabled: true,
                admin: true,
            },
            Command::SetAutostart {
                enabled: false,
                admin: false,
            },
            Command::SetHotkeys { enabled: true },
            Command::SetHotkeys { enabled: false },
            Command::ReleaseWindows {
                hwnds: vec![1, 2, 3],
            },
            Command::ReleaseWindows { hwnds: vec![] },
            Command::AdoptWindows { hwnds: vec![42] },
            Command::ResetPowerStats,
            Command::Quit,
            Command::YieldToElevated,
        ];
        for c in cases {
            let line = c.to_line().unwrap();
            assert_eq!(Command::from_line(&line).unwrap(), c);
        }
    }

    #[test]
    fn command_tag_uses_snake_case() {
        assert_eq!(
            Command::ReloadConfig.to_line().unwrap(),
            r#"{"cmd":"reload_config"}"#
        );
        assert_eq!(
            Command::SetAutostart {
                enabled: false,
                admin: false
            }
            .to_line()
            .unwrap(),
            r#"{"cmd":"set_autostart","enabled":false,"admin":false}"#
        );
    }

    #[test]
    fn response_round_trip_all_variants() {
        let cases = [
            Response::Ok,
            Response::Yielding { accepted: true },
            Response::State { hidden: true },
            Response::State { hidden: false },
            Response::Elevated { elevated: true },
            Response::Elevated { elevated: false },
            Response::Status {
                hidden: true,
                elevated: false,
                monitoring: true,
                auto_hide_enabled: false,
                active_deck: "default".to_string(),
                config_rev: 7,
                hidden_sets: vec!["set-chat".to_string()],
                auth_pending: false,
            },
            Response::Status {
                hidden: false,
                elevated: true,
                monitoring: false,
                auto_hide_enabled: true,
                active_deck: String::new(),
                config_rev: 0,
                hidden_sets: Vec::new(),
                auth_pending: false,
            },
            Response::HiddenSets {
                ids: vec!["set-a".to_string(), "set-b".to_string()],
            },
            Response::Error {
                message: "出错了".to_string(),
            },
        ];
        for r in cases {
            let line = r.to_line().unwrap();
            assert_eq!(Response::from_line(&line).unwrap(), r);
        }
    }

    #[test]
    fn a_status_from_an_older_core_reads_config_rev_as_zero() {
        let status = Response::from_line(
            r#"{"type":"status","hidden":false,"elevated":false,"monitoring":true}"#,
        )
        .unwrap();
        assert_eq!(
            status,
            Response::Status {
                hidden: false,
                elevated: false,
                monitoring: true,
                auto_hide_enabled: false,
                active_deck: String::new(),
                config_rev: 0,
                hidden_sets: Vec::new(),
                auth_pending: false,
            }
        );
    }

    #[test]
    fn toggle_set_round_trips() {
        let cmd = Command::ToggleSet {
            id: "set-chat".to_string(),
        };
        let line = cmd.to_line().unwrap();
        assert_eq!(line, r#"{"cmd":"toggle_set","id":"set-chat"}"#);
        assert_eq!(Command::from_line(&line).unwrap(), cmd);
    }

    #[test]
    fn temporary_windows_round_trip() {
        let cmd = Command::GetTemporaryWindows;
        assert_eq!(cmd.to_line().unwrap(), r#"{"cmd":"get_temporary_windows"}"#);
        let resp = Response::TemporaryWindows {
            groups: vec![TemporaryGroup {
                deck_id: "default".to_string(),
                windows: vec![TemporaryWindow {
                    hwnd: 42,
                    title: "记事本".to_string(),
                    process: "notepad.exe".to_string(),
                    path: String::new(),
                    visible: false,
                }],
            }],
        };
        let line = resp.to_line().unwrap();
        assert!(line.starts_with(r#"{"type":"temporary_windows","groups":"#));
        assert_eq!(Response::from_line(&line).unwrap(), resp);
    }

    #[test]
    fn response_tag_uses_snake_case() {
        assert_eq!(Response::Ok.to_line().unwrap(), r#"{"type":"ok"}"#);
        assert_eq!(
            Response::State { hidden: true }.to_line().unwrap(),
            r#"{"type":"state","hidden":true}"#
        );
    }
}
