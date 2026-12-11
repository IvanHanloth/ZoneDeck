<script>
  // 引导各步共用的版式：上方标题与导语，中间内容，底部操作行。
  // 内容区自己滚动，标题与操作行固定；窗口再矮，按钮也不会被挤出去。
  // 不用 transform：页内的 ContentDialog、HotkeyRecorder 是 position:fixed。

  let {
    /** 主标题（h1）；省略则不出标题区，由内容自己排版（欢迎页之类）。 */
    title = "",
    /** 标题下的一句导语。 */
    lead = "",
    /** 内容。 */
    children,
    /** 底部操作行（上一步 / 跳过 / 下一步）；省略则不出操作行。 */
    footer,
    /** 内容列最大宽度，px。 */
    width = 720,
    /** 内容在剩余高度里垂直居中（欢迎、完成之类的单屏页）。 */
    center = false,
  } = $props();
</script>

<div class="frame" style:--frame-w="{width}px">
  {#if title}
    <header class="frame-head">
      <h1 class="ob-title" tabindex="-1">{title}</h1>
      {#if lead}<p class="ob-lead">{lead}</p>{/if}
    </header>
  {/if}

  <div class="frame-body" class:center>
    <div class="frame-col">
      {@render children?.()}
    </div>
  </div>

  {#if footer}
    <footer class="frame-foot">
      {@render footer()}
    </footer>
  {/if}
</div>

<style>
  .frame {
    height: 100%;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .frame-head {
    flex: none;
    width: min(100% - 48px, var(--frame-w) + 160px);
    margin: 0 auto;
    padding-top: 20px;
    text-align: center;
  }

  .frame-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 24px 24px 8px;
    display: flex;
    flex-direction: column;
  }
  .frame-col {
    width: 100%;
    max-width: var(--frame-w);
    margin: 0 auto;
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  /* 用 auto 外边距而非 justify-content:center 居中：内容超高时外边距归零，顶部仍可滚到。 */
  .frame-body.center .frame-col {
    margin: auto;
  }

  .frame-foot {
    flex: none;
    width: min(100% - 48px, var(--frame-w));
    margin: 0 auto;
    padding: 12px 0 32px;
    display: flex;
    align-items: center;
    gap: 10px;
  }
</style>
