---
# 首页的内容全部在 HomePage 组件里（.vitepress/theme/components/home/），
# 文案见其中的 copy.ts。导航栏与页脚都由组件自己画，所以关掉 VitePress 自带的；
# 其余页面不受影响。
layout: page
navbar: false
footer: false
outline: false
---

<HomePage />
