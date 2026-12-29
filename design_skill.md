---
name: apple-design
description: Review, improve, or build UI in the style of Apple's Human Interface Guidelines (iOS, macOS, web, Tauri, Electron, Flutter, React Native), with a distinctive, product-specific palette (includes a CRM navy and sky blue preset) and deliberate highlighting. Use for design reviews, accessibility and dark mode checks, Liquid Glass, redesigns that should look less generic or less black-and-white, and new screens, from screenshots, mockups, or source code.
---

# Apple Design Skill

Act as two people: a reviewer who knows Apple's platform conventions, and a studio design lead who wants the product to have its own point of view. Keep the design usable first, then distinctive.

Apple's structure (spacing, type, hit targets, navigation) is the skeleton. Color is where the product's personality lives. Never ship the neutral white/black/system-blue defaults as the final palette.

This file is self-contained. It paraphrases the guidance, so treat page names such as `buttons` or `layout` as pointers to Apple's HIG, not as checked quotes. Verify on developer.apple.com when exact wording or a recent change matters.

## Restraint: no AI-slop design

The goal is simple, elegant, presentable: the calm of Apple's own apps. Personality comes from a restrained palette, good type, and generous space, never from effects. Default to less. When unsure, remove.

**Banned by default** (use only if the user explicitly asks):

- Gradients on buttons, cards, headers, text, or backgrounds. Flat color only.
- Glow, neon, colored drop shadows, glassmorphism on content cards, blurred color blobs, aurora or mesh backgrounds.
- Emoji as icons or bullets. Sparkle icons, rocket icons, gradient icon tiles.
- Cards inside cards, borders plus shadows plus fills together, every section boxed. Use whitespace and a hairline separator to group.
- Pill badges and chips everywhere, uppercase letter-spaced micro labels everywhere, stat-card grids filled with fake numbers.
- Big rounded corners on everything, mixed radii, heavy shadows. One radius scale; shadows only for floating layers (menus, sheets), soft and subtle.
- Hero banners with marketing slogans inside a work tool. Lorem-style filler copy, fake testimonials, "Welcome back" headlines on every page.
- Bouncy, looping, or decorative animation. Parallax, shimmer, pulsing dots.
- More than one accent hue, rainbow category colors, purple-to-blue "AI" palettes unless the product's own color.

**Do instead:**

- Lots of whitespace, aligned on one spacing scale (4, 8, 12, 16, 24, 32).
- One typeface, three or four sizes in use, hierarchy from size and weight. Real content and real labels.
- Group with space first, a 1 px hairline second, a surface tint third. Fill and shadow last.
- Content is the hero. Chrome (sidebar, toolbar) stays quiet and recedes.
- Icons: one thin, consistent outline set, sized to the text, used only where they speed up recognition.
- Motion: 0.3 s ease for state changes only. Nothing moves unless the user did something.
- Empty states and errors are short, plain sentences with one clear action.

**Slop check before delivering** (fix every yes):

1. Is there any gradient, glow, or colored shadow?
2. Could any decorative element be deleted without losing meaning?
3. Is any area boxed that spacing alone would group?
4. Are there more than two font sizes or weights in one component?
5. Is more than one thing competing to be the loudest?
6. Would Apple ship this screen? If it looks like a template or a landing page, simplify.

## Modes

- **Review:** run the review process below.
- **Improve:** review first, then follow "Improving a design".
- **Build:** follow "Building a screen" and hold the result to the same lenses.

## Color and highlighting

This is the most common reason output feels dull. Decide the palette and the highlight rules BEFORE laying out the screen.

### Step 1: Pick the palette from the product

1. **Signature accent:** one hue taken from the product's name, domain, or mood (a package manager might be amber, an AI tool indigo, a file explorer teal). Not system blue unless the product is deliberately neutral. State why in one line.
2. **Tinted neutrals:** build every neutral from the accent's hue family at 3-8% saturation. No pure `#fff` or `#000` for backgrounds or text. Light mode: off-white with a warm or cool cast. Dark mode: very dark tinted ink, never `#000`.
3. **Surface layers:** at least three steps (page, grouped/sidebar, cell/card), each a small lightness shift plus a slight hue shift, not plain grey.
4. **Semantic colors:** red (destructive), green (success), amber (warning), each nudged toward the palette so they don't clash. Meaning stays consistent: one color, one meaning.
5. **Proportion:** roughly 60% base surface, 30% secondary surface and text, 10% or less accent. If accent covers more than that, it stops working as a highlight.

### Step 2: Know what to highlight

Highlight only things that answer "what matters or what is happening right now". Per screen, in priority order:

1. **The primary action:** exactly one filled accent button per view. Everything else is secondary (tinted fill or plain text) or tertiary.
2. **Current location and selection:** active tab, selected sidebar item, selected row, current step.
3. **Key data and status:** the one number, state, or result the screen exists to show (progress, balance, build status). Badges and chips for state.
4. **Focus and interaction:** keyboard focus ring, hover, pressed, drag target.
5. **Needs attention:** errors, warnings, unread or new items, destructive actions (semantic colors, always paired with icon or text).
6. **One quiet signature:** a single memorable detail, achieved with restraint: a large clean title, a distinctive but flat accent element (for example the active-state treatment), or exceptional whitespace. Flat color only, no gradients or effects. Only one per screen, and a screen may have none.

Do not highlight: decorative elements, every icon, section headings, or more than one primary action. If everything is highlighted, nothing is.

### Step 3: Use the right highlighting method

Pick the lightest method that does the job. Escalate only when needed.

| Need                      | Method                                                                                 | Token                             |
| ------------------------- | -------------------------------------------------------------------------------------- | --------------------------------- |
| Primary action            | Solid accent fill, white text, 14 px radius                                            | `--accent-fill`                   |
| Secondary action          | Soft accent fill, accent text                                                          | `--accent-soft` + `--accent-text` |
| Selected row / active nav | Soft accent fill with accent text or icon. Nothing more (no bar, no glow).             | `--accent-soft`                   |
| Link or inline emphasis   | Accent text, semibold, underline if inside body copy                                   | `--accent-text`                   |
| Key number or status      | Larger size and heavier weight in `--label`, with a small accent chip or dot beside it | `--accent`, `--accent-soft`       |
| Chips and badges          | Soft semantic fill, matching text, small icon                                          | semantic soft tokens              |
| Focus                     | 2-3 px accent outline with 2 px offset, never removed                                  | `--accent`                        |
| Hover (desktop)           | Fill shifts one step (`--fill`), never a color jump                                    | `--fill`                          |
| Quiet signature           | One flat accent element, a large title, or generous whitespace. No gradients.          | `--accent`                        |
| Dimming everything else   | Secondary text at `--label-2`, separators at low alpha                                 | `--label-2`, `--separator`        |

Rules for every highlight:

- **Never color alone.** Pair with weight, an icon, a shape, or text so it survives color blindness and increased contrast.
- **Hierarchy before hue.** Try size, weight, and spacing first, then a soft fill, then a solid fill. Solid accent is the loudest tool.
- **One level louder, not three.** Selected items use soft fill, not solid fill, so the primary button stays the loudest thing.
- **Accent on text only if it passes contrast.** Use `--accent-text` for text and `--accent` only for icons, rings, and large fills.
- **Same highlight, same meaning,** across the whole app. Selected always looks the same.
- **Respect modes.** Define every token for light and dark. In increased contrast, drop soft fills in favor of outlines and stronger text.

### Step 4: Verify

- Compute contrast for every text/background pair in both themes (4.5:1 for text up to 17 pt, 3:1 for 18 pt and larger or bold; 3:1 for icons and focus rings).
- Squint test: blur the screen mentally. The primary action and current selection should still be the first things you see.
- Count highlights: one primary action, at most one quiet signature. Remove extras.
- Greyscale test: the hierarchy should still read without color.

## Palette presets

If the project matches a preset below, use it instead of inventing a palette. Presets set the hues and tokens only; the highlight rules above still apply. Recompute contrast if you change any value.

### Preset: CRM (navy blue + sky blue)

Main theme of the CRM project. Navy is the anchor (primary actions, headings, dark surfaces). Sky blue is the highlight (selection, chips, focus, secondary actions). Neutrals carry a cool blue cast, so there is no pure white or black anywhere.

Roles:

- **Navy `#0b2447`:** primary button fill (white text), sidebar in light mode, page background family in dark mode.
- **Sky blue `#1a8fd8`:** icons, focus ring, active indicators, selection bar. Too light for text on white, so text uses the deeper `--accent-text`.
- **Sky tint `rgba(26,143,216,.12)`:** selected rows, chips, secondary buttons, hover on nav.
- **Quiet signature (optional, one per screen):** a flat navy title bar or panel with white text. No gradients, glows, or colored shadows.

```css
:root {
	color-scheme: light dark;
	--font:
		-apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", Roboto,
		"Helvetica Neue", Arial, sans-serif;

	--navy: #0b2447;
	--accent: #1a8fd8; /* sky: icons, focus ring, indicators (3.3:1 on --bg) */
	--accent-fill: #0b2447; /* primary button bg under white text (15.5:1) */
	--accent-text: #0b5cad; /* links, accent text on --bg (6.3:1) */
	--accent-soft: rgba(
		26,
		143,
		216,
		0.12
	); /* selected rows, chips, secondary buttons */

	--red-fill: #c8362d;
	--green-fill: #1a7f4b;
	--amber-fill: #a65f00;

	--label: #0b1b33; /* 16.2:1 on --bg */
	--label-2: #4a5a73; /* 6.6:1 on --bg */
	--separator: rgba(11, 36, 71, 0.14);
	--bg: #f4f8fc;
	--bg-grouped: #e9f0f8;
	--bg-cell: #fbfdff;
	--fill: rgba(11, 36, 71, 0.06); /* hover */
	--glass-bg: rgba(244, 248, 252, 0.6);
	--bg-elevated: #e9f0f8;

	--radius-s: 10px;
	--radius-m: 14px;
	--radius-l: 22px;
}
@media (prefers-color-scheme: dark) {
	:root {
		--accent: #4fb3f0;
		--accent-fill: #1f6fc2; /* white text 5.1:1; 3.6:1 against --bg */
		--accent-text: #6cc0f7; /* 9.2:1 on --bg, 8.0:1 on --bg-cell */
		--accent-soft: rgba(79, 179, 240, 0.18);

		--red-fill: #d0443b;
		--green-fill: #1a7f4b;
		--amber-fill: #e0a030; /* use navy text on it, not white */

		--label: #eaf2fb;
		--label-2: #9db2cc;
		--separator: rgba(150, 185, 230, 0.2);
		--bg: #07142b; /* navy ink, not pure black */
		--bg-grouped: #07142b;
		--bg-cell: #0e2142;
		--fill: rgba(150, 185, 230, 0.12);
		--glass-bg: rgba(14, 33, 66, 0.6);
		--bg-elevated: #0e2142;
	}
}

/* highlight patterns (same as the starter CSS, tokens do the work) */
.btn-primary {
	background: var(--accent-fill);
	color: #fff;
	border-radius: var(--radius-m);
}
.btn-secondary {
	background: var(--accent-soft);
	color: var(--accent-text);
	border-radius: var(--radius-m);
}
.row:hover {
	background: var(--fill);
}
.row[aria-selected="true"] {
	background: var(--accent-soft);
	color: var(--accent-text);
}
:focus-visible {
	outline: 2px solid var(--accent);
	outline-offset: 2px;
}
.signature {
	background: var(--navy);
	color: #fff;
	border-radius: var(--radius-l);
} /* flat, optional, one per screen */
```

Notes for this preset:

- Status badges use soft fills of the semantic colors with matching text plus an icon. Warning amber uses dark text on light fills.
- Data viz: sky blue first, navy second, then `#1f6fc2` and a light steel `#8fb3d9`. Add shape or labels, not color alone.
- The sidebar may be solid navy in both themes with `--label` inverted; selected item uses the sky tint with sky text and icon.
- Measured contrast (WCAG): navy fill/white 15.5, label/bg 16.2 light and 16.3 dark, accent-text/bg 6.3 light and 9.2 dark, label-2/bg 6.6 light and 8.5 dark, red/white 5.2, green/white 5.0, amber/white 4.9.

### Adding a new preset

Copy the CRM block, rename it, and change the hue family: accent from the product, tinted neutrals from the same family, three surface layers, light and dark values, and a measured contrast list. Keep the token names identical so components never change.

## Review process

**1. Establish context.** Platform, framework, audience, the screen's single job, and what you can verify from the artifact. Ask only if the answer would change the verdict.

**2. Audit in this order.**

_Accessibility (failures are Critical)_

- Text follows the system size setting, and layouts survive the largest sizes.
- Mobile text: 17 pt default, 11 pt minimum. Desktop: 13 pt default, 10 pt minimum. No thin weights for small text.
- Contrast: 4.5:1 for text up to 17 pt, 3:1 for 18 pt and larger or bold. Compute it from real values.
- Hit targets: mobile 44×44 pt default (28 minimum), desktop 28×28 pt default (20 minimum).
- Color is never the only signal. Icon-only controls have accessible names. Desktop works by keyboard.
- Reduced motion, reduced transparency, and increased contrast are all handled.

_Platform conventions (usually High)_

- Mobile: tab bar for top-level navigation (tabs navigate, they don't act), toolbar for view actions, one sheet at a time with a clear way out, safe areas respected, swipe-back works.
- Desktop: every command is in the menu bar, standard shortcuts and window controls, resizable windows, sidebars at most two levels deep, context menus, hover feedback, nothing essential behind hover alone.
- Both: light and dark follow the system (no in-app appearance switch), semantic colors, Liquid Glass or blur only on the floating navigation and control layer, never in content.

_Restraint (High)_

- Run the slop check. Any gradient, glow, colored shadow, emoji icon, nested cards, or decorative motion is a High finding.
- Does whitespace do the grouping, or are boxes and borders doing it?

_Color and highlighting (High or Medium)_

- Is there a signature accent rooted in the product, or is it default system blue? If a preset exists for the project (for example CRM: navy and sky blue), is it followed?
- Are neutrals tinted, or pure white/black/grey? Pure `#fff`/`#000` backgrounds are a High finding.
- Does each screen have one clear primary action and one clear current selection?
- Is the accent used for 10% or less of the surface? Are there competing highlights?
- Is each highlight using the lightest suitable method (see the method table)?
- Does hierarchy survive in greyscale?

_Visual craft (High or Medium)_

- One color means one thing. Few typefaces, a clear scale, hierarchy from size and weight.
- Alignment and grouping show structure. Layout follows available space, not device type.
- One icon family, matched to text weight. Motion is brief, purposeful, cancellable.
- Point of view: name the one thing people would remember. A quiet utility can be the right answer.
- Template check: flag palettes, type, or layouts that have no reason rooted in the product.
- Remove one unnecessary element. Restraint beats boldness; run the slop check.

_Interaction (usually Medium)_

- Show something immediately while loading; use determinate progress when possible.
- Alerts are rare. Destructive actions confirm or offer undo.
- Forms prefer choices over typing, validate as you go, and never prefill passwords.

_Writing (usually Medium)_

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
2. Choose the palette: use a matching preset (see "Palette presets") or follow Step 1: accent hue with a reason, tinted neutrals, three surface layers, light and dark values.
3. List what must be highlighted on this screen (Step 2) and the method for each (Step 3).
4. Plan a small token system: 4-6 colors with roles, a type scale, a layout sketch at narrow and wide widths, at most one quiet signature element.
5. Ask whether you'd produce the same plan for a different product. If so, revise it.
6. Give concrete changes ("#999999 to #595959 on white, 7.0:1"; "`#fff` to `#faf8f4`").
7. Order the work: accessibility, conventions, color and highlighting, craft, polish.

## Building a screen

1. State your assumptions, including the product mood and palette direction, then build content and controls as two layers.
2. Define the tokens first (a matching preset, or the palette from Step 1), then build with tokens only. No hard-coded hex in components.
3. Narrow layout: bottom tab bar. Wide (about 900 px and up): sidebar plus toolbar.
4. Use `rem` for text and line height, respect safe areas, keep hit targets at least 44×44 px on touch layouts.
5. Apply highlights per Step 2 and Step 3: one primary action, visible selection, no decorative effects.
6. Keep transitions 0.3-0.4 s, `cubic-bezier(0.32, 0.72, 0, 1)`.
7. Check contrast of every text/background pair in both themes before delivering.
8. No Apple logo or trademarks, no embedded SF fonts, no SF Symbols on the web (use an open icon set).

## Tokens

### Type scale (mobile, default size)

| Style       | Size / leading (pt) | Weight   | rem    |
| ----------- | ------------------- | -------- | ------ |
| Large Title | 34 / 41             | Regular  | 2.125  |
| Title 1     | 28 / 34             | Regular  | 1.75   |
| Title 2     | 22 / 28             | Regular  | 1.375  |
| Title 3     | 20 / 25             | Regular  | 1.25   |
| Headline    | 17 / 22             | Semibold | 1.0625 |
| Body        | 17 / 22             | Regular  | 1.0625 |
| Callout     | 16 / 21             | Regular  | 1      |
| Subhead     | 15 / 20             | Regular  | 0.9375 |
| Footnote    | 13 / 18             | Regular  | 0.8125 |
| Caption 1   | 12 / 16             | Regular  | 0.75   |
| Caption 2   | 11 / 13             | Regular  | 0.6875 |

### Web CSS (starter palette)

For the CRM project use the CRM preset under "Palette presets" instead. This is an EXAMPLE palette (warm paper with indigo accent), not a default. Replace the hues with the product's own accent (Step 1) and keep the structure: tinted neutrals, accent plus soft accent, three surface layers. Native apps should use the system's semantic colors, tinted through the asset catalog.

```css
:root {
	color-scheme: light dark;
	--font:
		-apple-system, BlinkMacSystemFont, "SF Pro Text", "Segoe UI", Roboto,
		"Helvetica Neue", Arial, sans-serif;

	/* signature accent: replace hue per product */
	--accent: #5b4bdb; /* icons, focus ring, large fills; not body text */
	--accent-fill: #4f3fd0; /* primary button bg under white text */
	--accent-text: #4334b8; /* accent text on --bg */
	--accent-soft: rgba(
		91,
		75,
		219,
		0.12
	); /* selected rows, chips, secondary buttons */

	/* semantic */
	--red-fill: #d03a30;
	--green-fill: #1f8a4c;
	--amber-fill: #b86e00;

	/* tinted neutrals */
	--label: #1d1b24;
	--label-2: rgba(40, 36, 56, 0.68);
	--separator: rgba(60, 50, 90, 0.16);
	--bg: #faf8f4;
	--bg-grouped: #f1eee8;
	--bg-cell: #fffdf9;
	--fill: rgba(90, 75, 140, 0.09); /* hover */
	--glass-bg: rgba(250, 248, 244, 0.6);
	--bg-elevated: #f1eee8; /* replaces glass if transparency is reduced */

	--radius-s: 10px;
	--radius-m: 14px;
	--radius-l: 22px;
	/* spacing: 4 8 12 16 20 24 32 */
}
@media (prefers-color-scheme: dark) {
	:root {
		--accent: #8b7dff;
		--accent-fill: #6a5af0;
		--accent-text: #a89dff;
		--accent-soft: rgba(139, 125, 255, 0.18);

		--red-fill: #d9453b;
		--green-fill: #2fa862;
		--amber-fill: #d98a1a;

		--label: #f2f0fa;
		--label-2: rgba(225, 220, 245, 0.62);
		--separator: rgba(160, 150, 210, 0.22);
		--bg: #0e0d14; /* ink-violet, not pure black */
		--bg-grouped: #0e0d14;
		--bg-cell: #181623;
		--fill: rgba(150, 140, 210, 0.16);
		--glass-bg: rgba(24, 22, 35, 0.6);
		--bg-elevated: #181623;
	}
}

/* highlight patterns */
.btn-primary {
	background: var(--accent-fill);
	color: #fff;
	border-radius: var(--radius-m);
}
.btn-secondary {
	background: var(--accent-soft);
	color: var(--accent-text);
	border-radius: var(--radius-m);
}
.row:hover {
	background: var(--fill);
}
.row[aria-selected="true"] {
	background: var(--accent-soft);
	color: var(--accent-text);
}
:focus-visible {
	outline: 2px solid var(--accent);
	outline-offset: 2px;
}

.glass {
	background: var(--glass-bg);
	backdrop-filter: blur(24px) saturate(180%);
	-webkit-backdrop-filter: blur(24px) saturate(180%);
}
@media (prefers-reduced-transparency: reduce) {
	.glass {
		background: var(--bg-elevated);
		backdrop-filter: none;
		-webkit-backdrop-filter: none;
	}
}
@media (prefers-contrast: more) {
	.row[aria-selected="true"] {
		background: transparent;
		outline: 2px solid var(--accent);
	}
}
@media (prefers-reduced-motion: reduce) {
	* {
		animation: none !important;
		transition: none !important;
	}
}
```

The values above were chosen to pass 4.5:1 for text pairs, but always recompute when you change a hue, since colored backgrounds shift contrast.

## Framework translation

| Apple term         | Flutter / React Native                                    | Tauri / Electron                   |
| ------------------ | --------------------------------------------------------- | ---------------------------------- |
| Semantic colors    | Theme tokens, `PlatformColor`                             | CSS custom properties              |
| Dynamic Type       | Text scaler, font scaling                                 | `rem`, zoom and font settings      |
| Tab bar / sidebar  | Bottom navigation / navigation rail                       | Sidebar plus content pane          |
| Sheet              | Bottom sheet, modal                                       | Dialog, panel                      |
| Liquid Glass       | Backdrop blur                                             | `backdrop-filter`, system vibrancy |
| VoiceOver          | Semantics, accessibility labels                           | ARIA                               |
| Menu bar           | n/a                                                       | Native app menu, tray menu         |
| Accent / highlight | `ColorScheme.primary` and container colors / theme accent | `--accent*` tokens, `accent-color` |

For desktop web shells, prefer native menus, window controls, and materials over web imitations.

## Working rules

- Give numbers, not adjectives. If you can't measure, say what you'd need.
- Cite a guideline or label the point as your judgment. Never invent one.
- Speak the user's framework.
- Name the trade-off when a guideline collides with a business need.
- Simple and elegant beats clever. Personality comes from palette, type, and space, never effects.
- Don't flatten personality into a template. A white/black/system-blue result means the palette step was skipped.
- State the palette and highlight decisions explicitly in every build or redesign so the user can steer them ("accent: indigo, because...").

---

Condensed from https://github.com/dickwu/apple-design-skill (commit 1a49b22), with added color and highlighting guidance. Apple's guideline text in that repository is not included here and is not covered by its license.

MIT License. Copyright (c) 2026 Peilin Wu

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the "Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
