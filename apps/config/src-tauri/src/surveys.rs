//! 快速调查：题目、投放对象与弹出时机都在 Verhub 后台设置，这里只负责把该展示的
//! 调查转交给界面，再把答案交回 SDK。
//!
//! 调查跟着匿名统计的授权走：没同意时 SDK 不请求清单也不弹出，撤回后本地记录一并删除。
//! 断网时答卷由 SDK 存进统计的状态文件，下次有网时补发。

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, MutexGuard};

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use verhub_sdk::models::JsonObject;
use verhub_sdk::{Error, Survey, SurveyAnswers, SurveyOptions, SurveyQuestion, SurveyQuestionKind};

use crate::verhub;

/// 通知界面有一条调查要展示的事件，内容为 [`SurveyView`]。
const SURVEY_EVENT: &str = "survey";

/// 已转交给界面、还没提交或关闭的调查，按 id 存放。
static OPEN: LazyLock<Mutex<HashMap<String, Survey>>> = LazyLock::new(Mutex::default);

/// 交给界面渲染的调查。
#[derive(Debug, Clone, Serialize)]
struct SurveyView {
    id: String,
    title: String,
    description: Option<String>,
    questions: Vec<SurveyQuestion>,
}

/// 提交失败的原因。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SubmitError {
    message: String,
    /// 改正答案后能否再交；为假时重填也没有用。
    retryable: bool,
}

impl From<Error> for SubmitError {
    fn from(err: Error) -> Self {
        let retryable = err.status() == Some(400);
        let message = match err {
            Error::Api { message, .. } => message,
            other => other.to_string(),
        };
        Self { message, retryable }
    }
}

fn open_surveys() -> MutexGuard<'static, HashMap<String, Survey>> {
    OPEN.lock().unwrap_or_else(|e| e.into_inner())
}

/// 登记调查回调；换语言后再调一次即可按新语言取题目。须在 tokio 运行时里调用。
pub fn listen(app: AppHandle, locale: String) {
    let Ok(client) = verhub::client() else {
        return;
    };
    client.public().on_survey(
        move |survey| {
            let Some(questions) = answerable(survey.questions.clone()) else {
                zonedeck_common::log_warn!("调查 {} 含有本版本不支持的题型，未展示", survey.key);
                return;
            };
            let view = SurveyView {
                id: survey.id.clone(),
                title: survey.title.clone(),
                description: survey.description.clone(),
                questions,
            };
            open_surveys().insert(survey.id.clone(), survey);
            let _ = app.emit(SURVEY_EVENT, view);
        },
        SurveyOptions {
            locale: Some(locale),
            ..Default::default()
        },
    );
}

/// 去掉本版本不认识的选填题；有不认识的必答题、或一题不剩时返回 `None`，这样的调查答不了。
fn answerable(questions: Vec<SurveyQuestion>) -> Option<Vec<SurveyQuestion>> {
    let (unknown, known): (Vec<_>, Vec<_>) = questions
        .into_iter()
        .partition(|q| matches!(q.kind, SurveyQuestionKind::Other(_)));
    (!known.is_empty() && !unknown.iter().any(|q| q.required)).then_some(known)
}

/// 提交答案。断网时由 SDK 存下稍后补发，同样算成功；已不在展示中的调查按成功处理。
pub async fn submit(id: &str, answers: JsonObject) -> Result<(), SubmitError> {
    let Some(survey) = open_surveys().get(id).cloned() else {
        return Ok(());
    };
    let result = survey
        .submit(&SurveyAnswers::from(answers))
        .await
        .map_err(SubmitError::from);
    // 只有改正后还能再交的才留着。
    if !result.as_ref().is_err_and(|e| e.retryable) {
        open_surveys().remove(id);
    }
    result
}

/// 用户没作答就关掉了，之后不再弹出这一条。
pub fn dismiss(id: &str) {
    let survey = open_surveys().remove(id);
    if let Some(survey) = survey {
        survey.dismiss();
    }
}

/// 撤回授权后丢掉还没作答的调查。
pub fn clear() {
    open_surveys().clear();
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn unknown(required: bool) -> SurveyQuestion {
        serde_json::from_value(json!({
            "key": "future", "title": "新题型", "required": required, "type": "matrix",
        }))
        .unwrap()
    }

    #[test]
    fn unknown_optional_questions_are_skipped() {
        let kept = answerable(vec![SurveyQuestion::boolean("a", "A"), unknown(false)]).unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].key, "a");
    }

    #[test]
    fn survey_that_cannot_be_completed_is_not_shown() {
        assert!(answerable(vec![SurveyQuestion::boolean("a", "A"), unknown(true)]).is_none());
        assert!(answerable(vec![unknown(false)]).is_none());
        assert!(answerable(Vec::new()).is_none());
    }

    /// 界面按 `type` 与同级字段渲染题目，SDK 改了序列化形态要在这里暴露出来。
    #[test]
    fn questions_serialize_to_the_shape_the_ui_reads() {
        let value = serde_json::to_value(SurveyQuestion::rating("score", "打分", 0, 10)).unwrap();
        assert_eq!(
            value,
            json!({
                "key": "score", "title": "打分", "required": true,
                "type": "rating", "min": 0, "max": 10,
            })
        );
    }

    #[test]
    fn only_invalid_answers_can_be_retried() {
        let api = |status| Error::Api {
            status,
            message: "原因".into(),
            body: None,
        };
        let invalid = SubmitError::from(api(400));
        assert!(invalid.retryable);
        assert_eq!(invalid.message, "原因");
        assert!(!SubmitError::from(api(403)).retryable);
        assert!(!SubmitError::from(Error::MissingProjectKey).retryable);
    }
}
