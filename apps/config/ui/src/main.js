import { mount } from "svelte";
import App from "./App.svelte";
import "./app.css";
import { invoke } from "./lib/ipc/index.js";
import { applyTheme, loadPreference } from "./lib/ui/theme.js";
import { setBackdropClass } from "./lib/ui/backdrop.js";
import { backdropState, setBackdropSupport } from "./lib/stores/backdrop.svelte.js";

// 问后端窗口材质：Mica 可用且用户没关云母效果时 body 留透明让 DWM 画，否则
// （Win10、浏览器预览、用户关掉）维持不透明底色。不等待应答，以免挡住挂载。
// 用户关了云母效果时结果必是纯色，先把 class 写上，免得探测返回前多一次切换。
if (!backdropState.mica) setBackdropClass("solid");
invoke("backdrop_kind")
  .then(setBackdropSupport)
  .catch(() => setBackdropSupport("solid"));

// 挂载前先应用主题，避免配色跳变。
applyTheme(loadPreference());

const app = mount(App, { target: document.getElementById("app") });

export default app;
