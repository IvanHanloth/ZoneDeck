<script>
  import { onMount, tick } from "svelte";
  import TitleBar from "./components/shell/TitleBar.svelte";
  import NavView from "./components/shell/NavView.svelte";
  import ResizeHandles from "./components/shell/ResizeHandles.svelte";
  import HomePanel from "./components/pages/Home.svelte";
  import DeckHomePanel from "./components/pages/DeckHome.svelte";
  import SetsPanel from "./components/pages/Sets.svelte";
  import GlobalHotkeysPanel from "./components/pages/GlobalHotkeys.svelte";
  import GlobalScopePanel from "./components/pages/GlobalScope.svelte";
  import DeckScopePanel from "./components/pages/DeckScope.svelte";
  import StatsPanel from "./components/pages/Stats.svelte";
  import DeckBar from "./components/shell/DeckBar.svelte";
  import BindingPanel from "./components/pages/Binding.svelte";
  import WhitelistPanel from "./components/pages/Whitelist.svelte";
  import OptionsPanel from "./components/pages/Options.svelte";
  import AboutPanel from "./components/pages/About.svelte";
  import StatusBar from "./components/shell/StatusBar.svelte";
  import RestoreWindowsModal from "./components/modals/RestoreWindows.svelte";
  import LogViewerModal from "./components/modals/LogViewer.svelte";
  import UpdateModal from "./components/modals/Update.svelte";
  import SurveyModal from "./components/modals/Survey.svelte";
  import AnnouncementModal from "./components/modals/Announcement.svelte";
  import ErrorReportModal from "./components/modals/ErrorReport.svelte";
  import DataNoticeModal from "./components/modals/DataNotice.svelte";
  import AnalyticsConsentModal from "./components/modals/AnalyticsConsent.svelte";
  import PrivacyNoticeModal from "./components/modals/PrivacyNotice.svelte";
  import BroadRegexModal from "./components/modals/BroadRegex.svelte";
  import Toast from "./components/shell/Toast.svelte";
  import Onboarding from "./components/onboarding/Onboarding.svelte";
  import {navItem, navOf} from "./lib/ui/nav.js";
  import {editingDeck, editingKind} from "./lib/stores/editing.svelte.js";
  import { invoke, onAppEvent, win } from "./lib/ipc/index.js";
  import {app, openAboutTab, openRestoreTool} from "./lib/stores/app.svelte.js";
import {refreshStatus, startCore, startStatusPolling} from "./lib/stores/core.svelte.js";
import {flushSave, hasUnsavedChanges, scheduleSave} from "./lib/stores/save.svelte.js";
import {loadAll} from "./lib/stores/session.svelte.js";
import {maybeOpenOnboarding, onboarding} from "./lib/stores/onboarding.svelte.js";
import {analyticsUnanswered, privacyNoticeDue, trackFeatures} from "./lib/stores/telemetry.svelte.js";
import {checkForUpdate, loadAnnouncements, refreshLocalizedContent} from "./lib/stores/updates.svelte.js";
import {listenSurveys, receiveSurvey} from "./lib/stores/surveys.svelte.js";
  import { flush as flushAnalytics, track } from "./lib/services/analytics.js";
  import { resolve, setLangPref, t } from "./lib/stores/i18n.svelte.js";
  import { applyTheme, loadPreference } from "./lib/ui/theme.js";

  // 双栏页与根层首页要撑满可用高度，其余页按内容自然增高后滚动。
  const FILL_TABS = ["home", "binding", "whitelist"];

  const pageTitle = $derived(t(navItem(app.tab).labelKey));
  const PageIcon = $derived(navItem(app.tab).icon);
  const fill = $derived(FILL_TABS.includes(app.tab));
  const inDeck = $derived(app.level === "deck");
  const bodyKey = $derived(inDeck ? `${app.tab}@${editingDeck()?.id}` : app.tab);

  // 导航折叠：窄窗口自动收起，点汉堡后以用户意愿为准。
  let innerWidth = $state(globalThis.innerWidth ?? 1024);
  let navOverride = $state(null);
  const navCollapsed = $derived(navOverride ?? innerWidth < 820);

  // 语言偏好改动后立即换文案；核心侧由 save_config 触发的重载配置跟进。
  // 首次由 loadAll 拉取，之后每次真的换了语言才按新语言重取服务端内容。
  let appliedLang = null;
  $effect(() => {
    const pref = app.config?.setting?.language;
    if (!pref) return;
    setLangPref(pref);
    const applied = resolve(pref, globalThis.navigator?.language);
    if (appliedLang === applied) return;
    if (appliedLang !== null) {
      refreshLocalizedContent();
      listenSurveys();
    }
    appliedLang = applied;
  });

  // 记下用户看了哪些页签。配置读完才知道授权没有；引导盖着主界面时不算。
  $effect(() => {
    const tab = app.tab;
    if (!app.config || onboarding.open) return;
    track("page_view", { tab });
  });

  // 换层后把焦点交给新页面的标题，不让它掉回 body。
  let headEl = $state(null);
  let focusedLevel = app.level;
  $effect(() => {
    const level = app.level;
    if (level === focusedLevel) return;
    focusedLevel = level;
    tick().then(() => headEl?.querySelector("h1")?.focus());
  });

  // 加载阶段不自动保存；loadAll 完成后才武装。
  let autoSaveReady = false;

  // 任何配置或绑定改动，停顿后自动写盘。
  $effect(() => {
    const cfg = app.config;
    if (!cfg) return;
    // 深度读取以建立对所有字段的依赖追踪。
    JSON.stringify($state.snapshot(cfg));
    if (!autoSaveReady) return;
    scheduleSave();
  });

  onMount(() => {
    // main.js 已在挂载前应用过一次，此处只跟随系统变化。
    const media = matchMedia("(prefers-color-scheme: dark)");
    const onSystemTheme = () => applyTheme(loadPreference());
    media.addEventListener("change", onSystemTheme);

    // 托盘直达：冷启动时从启动参数读，已在运行时由单实例插件发来事件。
    invoke("startup_action").then((a) => {
      if (a === "restore") openRestoreTool();
      else if (a === "about") openAboutTab();
    });

    loadAll().then(() => {
      autoSaveReady = true;
      // 有待走的新手引导就先走引导；匿名统计的征询与新公告都等引导结束，不叠在它上面。
      maybeOpenOnboarding();
      // 排在埋点之前：以事件触发的调查，登记之前的事件不算数。
      listenSurveys();
      // 配置读完才知道用户授权没有，埋点一律排在它后面。
      trackFeatures();
      checkForUpdate();
      loadAnnouncements({
        popNew: !analyticsUnanswered() && !privacyNoticeDue() && !onboarding.open,
      });
    });
    const stopPolling = startStatusPolling(2000);
    const stopRestoreEvent = onAppEvent("open-restore", openRestoreTool);
    const stopAboutEvent = onAppEvent("open-about", openAboutTab);
    const stopSurveyEvent = onAppEvent("survey", (e) => receiveSurvey(e.payload));

    // 首次启动时若核心未运行则自动拉起。
    refreshStatus().then(() => {
      if (app.status.running === false) startCore(false);
    });

    // 跟踪最大化状态，控制圆角 / 缩放热区 / 还原按钮图标。
    win.isMaximized().then((m) => (app.maximized = m));
    const resizedReg = win.onResized(async () => {
      app.maximized = await win.isMaximized();
    });

    // 关窗前把未落盘的改动写完；写盘失败时留在窗口，再次关闭不再阻拦。
    // 收尾走完之后自己调 close，那一次不能再拦，否则关不掉。
    let closing = false;
    const closeReg = win.onCloseRequested(async (e) => {
      if (closing) return;
      e.preventDefault();
      // 攒着的埋点要赶在进程消失前送出去。
      await flushAnalytics();
      // 写盘失败就留在窗口里，再次关闭时重来一遍。
      if (hasUnsavedChanges() && !(await flushSave())) return;
      closing = true;
      win.close();
    });

    return () => {
      stopPolling();
      stopRestoreEvent();
      stopAboutEvent();
      stopSurveyEvent();
      // 清理挂在注册的 promise 上，卸载先于注册完成时监听器也能解除。
      resizedReg.then((fn) => fn());
      closeReg.then((fn) => fn());
      media.removeEventListener("change", onSystemTheme);
    };
  });
</script>

<svelte:window bind:innerWidth />

<div class="window" class:maximized={app.maximized}>
  {#if onboarding.open}
    <Onboarding />
  {:else}
  <TitleBar />

    <!-- key 到层上：换层时导航与正文整块重建，按方向推入，同 Win11 设置的二级页。 -->
    {#key app.level}
        <div class="shell" class:push-in={app.navDir === "in"} class:push-out={app.navDir === "out"}>
    <NavView
            items={navOf(app.level, editingKind())}
      bind:active={app.tab}
      collapsed={navCollapsed}
      ariaLabel={t("app.tabsAria")}
      ontoggle={() => (navOverride = !navCollapsed)}
    />

    <main class="content">
      <!-- 标题不进 key 块：换页时标题直接切换，不跟正文动画。 -->
        <div bind:this={headEl} class="head" class:wide={fill}>
            {#if inDeck}
                <DeckBar page={pageTitle}/>
            {:else}
                <h1 class="type-subtitle page-title" tabindex="-1">
                    <PageIcon width="22" height="22"/>
                    {pageTitle}
                </h1>
            {/if}
        </div>
      <!-- 换页或换编辑的工作区时正文整块重建，进场动画随之重播，滚动也回到顶部。 -->
      {#key bodyKey}
        <div class="page-body" class:fill>
          <div class="page-inner">
            {#if !app.config}
              <p class="hint loading">{t("app.loadingConfig")}</p>
            {:else if app.tab === "home"}
              <HomePanel />
            {:else if app.tab === "sets"}
              <SetsPanel />
            {:else if app.tab === "globalHotkeys"}
                <GlobalHotkeysPanel/>
            {:else if app.tab === "globalScope"}
                <GlobalScopePanel/>
            {:else if app.tab === "stats"}
                <StatsPanel/>
            {:else if app.tab === "deckHome"}
                <DeckHomePanel deck={editingDeck()}/>
            {:else if app.tab === "binding"}
                <BindingPanel deck={editingDeck()}/>
            {:else if app.tab === "whitelist"}
              <WhitelistPanel />
            {:else if app.tab === "hotkeys"}
                <DeckScopePanel which="hotkeys"/>
            {:else if app.tab === "hide"}
                <DeckScopePanel which="hide"/>
            {:else if app.tab === "power"}
                <DeckScopePanel which="power"/>
            {:else if app.tab === "options"}
              <OptionsPanel />
            {:else}
              <AboutPanel />
            {/if}
          </div>
        </div>
      {/key}
    </main>
  </div>
    {/key}

  <StatusBar />
  {/if}

  <RestoreWindowsModal bind:open={app.restoreOpen} />
  <LogViewerModal />
  <!-- 只在没有别的对话框时弹出，所以排在前面：之后弹出的都盖在它上面 -->
  <SurveyModal />
  <AnnouncementModal />
  <DataNoticeModal />
  {#if !onboarding.open}
    <AnalyticsConsentModal />
    <PrivacyNoticeModal />
  {/if}
  <BroadRegexModal />
  <ErrorReportModal />
  <!-- 放最后，强制更新的遮罩层级最高 -->
  <UpdateModal />
  <Toast />
  <ResizeHandles />
</div>

<style>
  .window {
    height: 100vh;
    display: flex;
    flex-direction: column;
    border: 1px solid var(--stroke);
    border-radius: var(--r-window);
    overflow: hidden;
  }
  .window.maximized {
    border: none;
    border-radius: 0;
  }

  .shell {
    flex: 1;
    min-height: 0;
    display: flex;
      position: relative;
      left: 0;
  }

  .content {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  /* 标题固定，只有下方内容滚动。左右留白算上 page-body 的滚动条槽，与卡片左缘对齐。 */
  .head {
    --gutter: calc(var(--content-pad) + var(--scrollbar-w));
    flex: none;
    width: min(100%, calc(var(--content-max) + var(--gutter) * 2));
    margin: 0 auto;
    padding: 2px var(--gutter) 14px;
  }

  .head.wide {
    width: min(100%, calc(var(--content-max-wide) + var(--gutter) * 2));
  }

  .page-title {
      display: flex;
      align-items: center;
      gap: 12px;
  }
  /* 滚动条贴内容区右缘，不跟着居中的内容走。
     both-edges 让两侧都预留滚动条的位置，居中的内容才真的对称，
     标题也才和卡片左缘对得上（否则一律偏左半个滚动条宽）。 */
  .page-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-gutter: stable both-edges;
    padding: 0 var(--content-pad) var(--content-pad);
  }
  .page-body.fill {
    overflow: hidden;
  }
  .page-inner {
    width: 100%;
    max-width: var(--content-max);
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 24px;
  }
  .page-body.fill .page-inner {
    height: 100%;
    max-width: var(--content-max-wide);
  }

  .loading {
    text-align: center;
    padding: 48px 0;
  }

  /* 换层动效：参考 Win11 设置，进二级页时整块从右侧推入盖住上一层，
     返回时从左侧推回。位移走 translate 会让页内 position:fixed 的下拉与
     弹窗以此为包含块而错位，故与换页动画一样改用 relative + left。
     left: 0 不能省：关键帧只给了 from，隐式的 to 取元素自身的值，不写就是
     auto，而长度与 auto 之间没法插值。 */
  .shell.push-in {
      animation: shell-in var(--dur-slow) var(--ease-out) both;
  }

  .shell.push-out {
      animation: shell-out var(--dur-slow) var(--ease-out) both;
  }

  @keyframes shell-in {
      from {
          left: 56px;
          opacity: 0;
      }
  }

  @keyframes shell-out {
      from {
          left: -56px;
          opacity: 0;
      }
  }

  @media (prefers-reduced-motion: reduce) {
      .shell.push-in,
      .shell.push-out {
          animation: none;
      }
  }

  /* 换页进场：正文整块从下往上滑出来，全程不透明，没有渐显；标题不动。

     位移刻意走 relative + top，不用 translate：任何非 none 的 transform／translate
     都会让元素变成 position:fixed 后代的包含块，页内的下拉、录制弹窗、Issue 弹窗
     就会以这里为基准定位而错位（fill-mode 留下的 translate:0 同样算数）。

     位移只有 18px：--dur-page 是 300ms，距离再长，同样时间里走得就快，看着发跳。

     page-appear 只用来在开场那段空档里藏住内容，step-start 让它在延迟结束的一瞬
     整块显形。这里换成任何有时长的 opacity 过渡都会变回渐显。

     top: 0 不能省：关键帧只给了 from，隐式的 to 取元素自身的值，不写就是 auto，
     而长度与 auto 之间没法插值，浏览器会退化成在中点硬翻一次——那样根本没有
     滑动。起始距离同理必须写成字面量，关键帧里的 var() 也插值不了。 */
  .page-inner {
    position: relative;
    top: 0;
    animation:
      page-slide var(--dur-page) var(--ease-out) var(--delay-page) both,
      page-appear var(--dur-page) step-start var(--delay-page) both;
  }
  @keyframes page-slide {
    from {
      top: 18px;
    }
  }
  @keyframes page-appear {
    from {
      opacity: 0;
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .page-inner {
      animation: none;
    }
  }
</style>
