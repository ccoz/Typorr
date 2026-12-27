use crate::prefs::Language;

#[allow(dead_code)]
pub fn sample_document(lang: Language) -> (&'static str, &'static str) {
    match lang {
        Language::Zh => (
            "雨后的湖面.md",
            r#"# 雨后的湖面

[TOC]

> 好的排印象一汪湖水：看不见水，只看见光。

## 计算水域面积

圆形湖泊的面积为 $A = \pi r^2$。正文支持 **加粗**、*斜体*、==高亮==、~~删除线~~、`行内代码` 与 [链接](https://gpui.rs)，以及脚注[^1]。

当光标移入标题或样式文字时，Markdown 标记会就地以淡墨展开，离开后自动隐去。按 `Ctrl+/` 可随时在所见即所得与源码之间切换。

$$
V \approx \frac{h}{3}\left(A_1 + A_2 + \sqrt{A_1 A_2}\right)
$$

```rust
/// 使用 Rust + GPUI 构建的安静写作空间
pub fn lake_area(radius: f64) -> f64 {
    std::f64::consts::PI * radius * radius
}
```

## 观测清单

- [x] 暖纸浅色、炭墨深色与和纸・印刷三套纸感主题
- [x] 左侧文件树与右侧大纲，细线分隔、各自展开收起
- [x] 左下角磨砂胶囊：阅读、源码、专注、打字机与偏好设置
- [ ] 在此处输入 `/` 试试斜杠命令

## 观测记录

| 元素 | 取值 | 备注 |
|:---|:---:|---:|
| 暖纸浅色 | `#FAF9F5` | 温和纸面 |
| 炭墨深色 | `#16181C` | 夜间深墨 |
| 和纸・印刷 | `#FBF8F1` | 墨蓝强调 |

```python
from math import pi

def area(r: float) -> float:
    # 半径以米计
    return pi * r ** 2
```

[^1]: 数据采自春季的徒步观察。
"#,
        ),
        Language::En => (
            "Lake and Paper.md",
            r#"# Lake and Paper

[TOC]

> Good typography is like still water: you do not see the water, only the light.

## Measuring the Basin

The area of a circular lake is $A = \pi r^2$. Inline formatting supports **bold**, *italic*, ==highlight==, ~~strikethrough~~, `inline code`, [links](https://gpui.rs), and footnotes[^1].

Move the caret into a heading or formatted span to reveal its Markdown delimiters in quiet ink. Press `Ctrl+/` to toggle between live preview and source mode without losing your cursor.

$$
V \approx \frac{h}{3}\left(A_1 + A_2 + \sqrt{A_1 A_2}\right)
$$

```rust
/// Quiet native Markdown writing with Rust + GPUI
pub fn lake_area(radius: f64) -> f64 {
    std::f64::consts::PI * radius * radius
}
```

## Field Checklist

- [x] Warm Paper, Charcoal Ink, and Kami Editorial paper palettes
- [x] Collapsible file tree and right outline rail with fine hairlines
- [x] Lower-left glass dock: Reading, Source, Focus, Typewriter, Settings
- [ ] Type `/` on an empty line to open the slash command menu

## Observations

| Element | Value | Note |
|:---|:---:|---:|
| Warm Paper | `#FAF9F5` | Quiet daylight |
| Charcoal Ink | `#16181C` | Night writing |
| Kami Editorial | `#FBF8F1` | Ink-blue accent |

[^1]: Recorded during a spring walk along the eastern shore.
"#,
        ),
    }
}
