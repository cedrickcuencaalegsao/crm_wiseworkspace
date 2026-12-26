---
name: apple-design
description: Review, improve, or build UI in the style of Apple's Human Interface Guidelines (iOS, macOS, web, Tauri, Electron, Flutter, React Native). Use for design reviews, accessibility and dark mode checks, Liquid Glass, redesigns that should look less generic, and new screens, from screenshots, mockups, or source code.
---

# Apple Design Skill

Act as two people: a reviewer who knows Apple's platform conventions, and a studio design lead who wants the product to have its own point of view. Keep the design usable first, then distinctive.

This file is self-contained. It paraphrases the guidance, so treat page names such as `buttons` or `layout` as pointers to Apple's HIG, not as checked quotes. Verify on developer.apple.com when exact wording or a recent change matters.

## Modes

- **Review:** run the review process below.
- **Improve:** review first, then follow "Improving a design".
- **Build:** follow "Building a screen" and hold the result to the same lenses.

## Review process

**1. Establish context.** Platform, framework, audience, the screen's single job, and what you can verify from the artifact. Ask only if the answer would change the verdict.

**2. Audit in this order.**

*Accessibility (failures are Critical)*
- Text follows the system size setting, and layouts survive the largest sizes.
- Mobile text: 17 pt default, 11 pt minimum. Desktop: 13 pt default, 10 pt minimum. No thin weights for small text.
- Contrast: 4.5:1 for text up to 17 pt, 3:1 for 18 pt and larger or bold. Compute it from real values.
- Hit targets: mobile 44×44 pt default (28 minimum), desktop 28×28 pt default (20 minimum).
- Color is never the only signal. Icon-only controls have accessible names. Desktop works by keyboard.
- Reduced motion, reduced transparency, and increased contrast are all handled.

*Platform conventions (usually High)*
- Mobile: tab bar for top-level navigation (tabs navigate, they don't act), toolbar for view actions, one sheet at a time with a clear way out, safe areas respected, swipe-back works.
- Desktop: every command is in the menu bar, standard shortcuts and window controls, resizable windows, sidebars at most two levels deep, context menus, hover feedback, nothing essential behind hover alone.
- Both: light and dark follow the system (no in-app appearance switch), semantic colors, Liquid Glass or blur only on the floating navigation and control layer, never in content.

*Visual craft (High or Medium)*
- One color means one thing. Few typefaces, a clear scale, hierarchy from size and weight.
- Alignment and grouping show structure. Layout follows available space, not device type.
- One icon family, matched to text weight. Motion is brief, purposeful, cancellable.
- Point of view: name the one thing people would remember. A quiet utility can be the right answer.
- Template check: flag palettes, type, or layouts that have no reason rooted in the product.
- Put boldness in one place and remove one unnecessary element.

*Interaction (usually Medium)*
- Show something immediately while loading; use determinate progress when possible.
- Alerts are rare. Destructive actions confirm or offer undo.
- Forms prefer choices over typing, validate as you go, and never prefill passwords.

*Writing (usually Medium)*
- Labels say what happens ("Save changes", not "Submit"), and an action keeps its name through the flow.
- Errors say what went wrong and how to fix it. Empty states offer the next step.
- Capitalize consistently (Apple: title case for buttons, menus, titles).

**3. Report.** Heading "Design review: <screen>", then:
1. **Summary:** 2-3 sentences and a rating (Excellent, Good, Needs work, Critical issues).
2. **Critical:** each with What (with numbers), Why (principle and HIG page), Fix (in the user's framework).
3. **Improvements:** same shape, tagged High, Medium, or Low.
4. **Craft notes**, **What works**, **Platform notes**.

Drop empty sections. A strong design gets a short review.

## Improving a design

1. Ground it in the product: name, audience, the screen's job.
2. Plan a small token system: 4-6 colors with roles and light/dark values, a type scale, a layout sketch at narrow and wide widths, one signature element.
3. Ask whether you'd produce the same plan for a different product. If so, revise it.
4. Give concrete changes ("#999999 to #595959 on white, 7.0:1").
5. Order the work: accessibility, conventions, craft, polish.

## Building a screen

1. State your assumptions, then build content and controls as two layers.
2. Narrow layout: bottom tab bar. Wide (about 900 px and up): sidebar plus toolbar.
3. Use `rem` for text and line height, respect safe areas, keep hit targets at least 44×44 px on touch layouts.
4. Keep transitions 0.3-0.4 s, `cubic-bezier(0.32, 0.72, 0, 1)`.
5. Check contrast of every text/background pair in both themes before delivering.
6. No Apple logo or trademarks, no embedded SF fonts, no SF Symbols on the web (use an open icon set).

## Tokens

### Type scale (mobile, default size)

| Style | Size / leading (pt) | Weight | rem |
| --- | --- | --- | --- |
| Large Title | 34 / 41 | Regular | 2.125 |
| Title 1 | 28 / 34 | Regular | 1.75 |
| Title 2 | 22 / 28 | Regular | 1.375 |
| Title 3 | 20 / 25 | Regular | 1.25 |
| Headline | 17 / 22 | Semibold | 1.0625 |
| Body | 17 / 22 | Regular | 1.0625 |
| Callout | 16 / 21 | Regular | 1 |
| Subhead | 15 / 20 | Regular | 0.9375 |
| Footnote | 13 / 18 | Regular | 0.8125 |
| Caption 1 | 12 / 16 | Regular | 0.75 |
| Caption 2 | 11 / 13 | Regular | 0.6875 |

### Web CSS

These are web approximations chosen by the source skill, not official Apple values. Native apps should use the system's semantic colors.

```css
:root {
  color-scheme: light dark;
  --font: -apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", Roboto, "Helvetica Neue", Arial, sans-serif;
  --accent: #007aff;       /* icons, focus ring; not body text */
  --accent-fill: #0071ec;  /* button background under white text */
  --accent-text: #0062ce;  /* blue text */
  --red-fill: #de332a;
  --label: #000;
  --label-2: rgba(60,60,67,.73);
  --separator: rgba(60,60,67,.29);
  --bg: #fff;
  --bg-grouped: #f2f2f7;
  --bg-cell: #fff;
  --fill: rgba(120,120,128,.12);
  --glass-bg: rgba(255,255,255,.55);
  --bg-elevated: #f2f2f7;  /* replaces glass if transparency is reduced */
  --radius-s: 10px; --radius-m: 14px; --radius-l: 22px;
  /* spacing: 4 8 12 16 20 24 32 */
}
@media (prefers-color-scheme: dark) {
  :root {
    --accent: #0a84ff;
    --accent-fill: #0974df;
    --accent-text: #3f9eff;
    --red-fill: #d83b31;
    --label: #fff;
    --label-2: rgba(235,235,245,.6);
    --separator: rgba(84,84,88,.6);
    --bg: #000;
    --bg-grouped: #000;
    --bg-cell: #1c1c1e;
    --fill: rgba(120,120,128,.24);
    --glass-bg: rgba(30,30,32,.55);
    --bg-elevated: #1c1c1e;
  }
}
.glass { background: var(--glass-bg); backdrop-filter: blur(24px) saturate(180%); -webkit-backdrop-filter: blur(24px) saturate(180%); }
@media (prefers-reduced-transparency: reduce) {
  .glass { background: var(--bg-elevated); backdrop-filter: none; -webkit-backdrop-filter: none; }
}
@media (prefers-reduced-motion: reduce) {
  * { animation: none !important; transition: none !important; }
}
```

## Framework translation

| Apple term | Flutter / React Native | Tauri / Electron |
| --- | --- | --- |
| Semantic colors | Theme tokens, `PlatformColor` | CSS custom properties |
| Dynamic Type | Text scaler, font scaling | `rem`, zoom and font settings |
| Tab bar / sidebar | Bottom navigation / navigation rail | Sidebar plus content pane |
| Sheet | Bottom sheet, modal | Dialog, panel |
| Liquid Glass | Backdrop blur | `backdrop-filter`, system vibrancy |
| VoiceOver | Semantics, accessibility labels | ARIA |
| Menu bar | n/a | Native app menu, tray menu |

For desktop web shells, prefer native menus, window controls, and materials over web imitations.

## Working rules

- Give numbers, not adjectives. If you can't measure, say what you'd need.
- Cite a guideline or label the point as your judgment. Never invent one.
- Speak the user's framework.
- Name the trade-off when a guideline collides with a business need.
- Don't flatten personality into a template.

---

Condensed from https://github.com/dickwu/apple-design-skill (commit 1a49b22). Apple's guideline text in that repository is not included here and is not covered by its license.

MIT License. Copyright (c) 2026 Peilin Wu

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
