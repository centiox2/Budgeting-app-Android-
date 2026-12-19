# Quick add — Design system

A budgeting app built around one idea: **log an expense in three taps** (amount → category → save). This guide records the colors, type, spacing and components used across the eight screens in `screens/`, so the design can be built or extended consistently.

---

## 1. Principles

1. **Fast entry first.** The add button sits in the centre of the tab bar on every main screen. Repeat expenses can be logged in one tap from Home ("Log again").
2. **Answer three questions at a glance.** How much have I spent? What's left? What needs my attention?
3. **Calm by default, alarm only when needed.** Mostly green and white; orange appears only when a budget is close to its limit.
4. **Show the consequence before you commit.** The add screen says what a category will have left *before* you save.
5. **Encouraging, never judgmental.** Copy celebrates staying on track ("still on track") and states facts plainly.
6. **Built for Kenya.** Amounts in KES; M-Pesa is the default payment method; categories include Airtime, Chama and School fees.

---

## 2. Color

### Brand and surfaces

| Token | Hex | Use |
|---|---|---|
| `green-900` (Ink) | `#10231B` | Main text, dark buttons, Budgets summary card |
| `green-950` (Night) | `#0D1F17` | Home header base behind the liquid effect |
| `green-backdrop` | `#0B1A14` | Dimmed backdrop behind the add-expense panel |
| `green-600` (Primary) | `#0A7D55` | Primary buttons, selected states, active tab, links, Saved screen background |
| `green-500` | `#12936A` | Liquid header blob |
| `green-300` (Mint) | `#5CD6A4` | Progress fill on dark backgrounds, liquid highlight |
| `green-100` | `#E6F4EE` | Selected tile fill, category icon tiles |
| `green-50` | `#F1F6F3` | Quick-log cards, secondary chips, summary tiles |
| `gray-50` | `#F3F6F4` | Keypad keys |
| `surface` | `#FFFFFF` | Cards, panels, screens |
| `surface-alt` | `#F7F9F8` | Categories screen background |

### Text

| Token | Hex | Use |
|---|---|---|
| `text-primary` | `#10231B` | Headings, amounts, body |
| `text-secondary` | `#4A5D54` | Labels, metadata, inactive tabs |
| `text-on-dark` | `#FFFFFF` | Text on green and dark surfaces |
| `text-on-dark-muted` | `#CFE3DA` / `#D3E8DE` | Secondary text on the dark header |

### Lines

| Token | Hex | Use |
|---|---|---|
| `border` | `#DCE4E0` | Inputs, unselected tiles and chips |
| `divider` | `#EEF2EF` | List separators, progress-bar tracks |
| `border-dashed` | `#B5C4BD` / `#9FB3AA` | "More" and "Create a category" |

### Status and category groups

| Token | Hex | Use |
|---|---|---|
| `warning` | `#E08A3C` | Budget bar above about 80% |
| `warning-text` | `#C8531F` / `#9A3F16` | Warning dots, Wants icons |
| `warning-bg` | `#FDF0E8` | Alert banner, Wants icon tiles |
| `positive-text` | `#0A6B49` | Income amounts (+71,000) |
| `savings` | `#2848A8` | Savings and giving bars and icons |
| `savings-bg` | `#E8EEFB` | Savings icon tiles |

**Category groups:** Needs = green, Wants = orange, Savings and giving = blue.

**Contrast:** all body text meets WCAG AA (4.5:1). Never put `green-300` text on white.

---

## 3. Typography

**Typeface:** [Plus Jakarta Sans](https://fonts.google.com/specimen/Plus+Jakarta+Sans) (free from Google Fonts), weights 400, 500, 600 and 700. Fallback: `system-ui, sans-serif`.

| Style | Size / weight | Letter-spacing | Example |
|---|---|---|---|
| Amount XL | 52px / 700 | −0.03em | Add-expense amount "650" |
| Display | 44px / 700 | −0.03em | Home balance "KES 48,250" |
| Title L | 34px / 700 | −0.02em | "Saved" |
| Title | 28px / 700 | −0.02em | "Activity", "Budgets" |
| Title S | 20px / 700 | — | "Details", "Choose category" |
| Section | 15–16px / 700 | — | "Log again", "Today", "Needs" |
| Body | 15px / 500–600 | — | Transaction names, list rows |
| Body S | 13–14px / 400–500 | — | Chips, helper text |
| Caption | 12px / 400–600 | — | Metadata ("Groceries · 07:55"), tile labels |
| Micro | 11px / 400–700 | — | Tab-bar labels |

The currency prefix "KES" is set at about 40% of the amount's size, in `text-secondary`, so the number leads.

---

## 4. Spacing, layout and shape

- **Frame:** 390 × 844 (iPhone 14/15). Screen padding is 20px at the sides (24px in headers), 52px at the top for the status bar, and 24–28px at the bottom.
- **Spacing scale:** 4, 6, 8, 10, 12, 14, 16, 18, 20, 24, 28px. Stacked sections use 14–18px gaps.
- **Grids:** category tiles use 4 columns with an 8px gap; the keypad uses 3 columns with a 6px gap; summary tiles use 2 columns with a 10px gap.

| Radius | Use |
|---|---|
| 28px | Bottom sheets and the Home content panel (top corners only) |
| 22–24px | Large cards (Saved summary, Budgets summary) |
| 16px | Buttons, quick-log cards, banners, category tiles |
| 14px | Inputs and selectable tiles |
| 12px | Keypad keys, icon tiles |
| 999px | Chips, filter pills, circular buttons |

**Elevation:** almost flat. Two shadows are used:
- Add button: `0 8px 20px rgba(10,125,85,0.35)`
- Selected segment: `0 1px 2px rgba(0,0,0,0.08)`

---

## 5. Components

### Buttons
| Variant | Spec |
|---|---|
| Primary | `green-600` fill, white 16px/700 text, 56px tall, 16px radius ("Save KES 650") |
| Dark | `green-900` fill, white text, 56px ("Done" on Details) |
| Inverse | White fill, `green-600` text, used on the green Saved screen |
| Outline | 1.5px border, transparent fill, 52px ("Undo") |
| Dashed | 1.5px dashed border, for creating something new |
| Icon | 44 × 44 circle on `green-50` (close, back, search) |
| Add (tab bar) | 58 × 58 circle, `green-600`, white plus icon, raised with a shadow |

### Bottom sheet (add expense and add income)
- White panel, top corners 28px, a 40 × 5px grab handle, over a `#0B1A14` backdrop.
- Order, top to bottom: Expense/Income switch with close → amount with a live budget hint → 8 category tiles → detail chips (M-Pesa, Today, Note) → keypad → Save button.
- The Save button repeats the amount ("Save KES 650") so the person can confirm at a glance.

### Category tile
- 4-column grid, 58–80px tall, icon above a 12px label.
- Default: white fill, 1px `border`. Selected: 2px `green-600` border, `green-100` fill, bold label.
- "More" uses a dashed border.

### Keypad
- 3 × 4 grid of 48–50px keys on `gray-50`, 22px/600 digits.
- The bottom row is `00`, `0` and delete. `00` speeds up shilling amounts.

### Chips and segmented controls
- **Detail chip:** 40px tall, `green-50` fill, opens Details.
- **Filter pill:** 40px; selected is `green-900` fill with white text, unselected is white with a border.
- **Segmented control:** `#EEF3F0` track with a white selected segment (Expense/Income, M-Pesa/Cash/Card, Today/Yesterday/Pick).

### Progress bars
- 8–10px tall, fully rounded, on a `divider` track.
- Fill is `green-600` when on track, `warning` above about 80%, and `savings` for savings goals.
- Each bar has a caption underneath ("5,400 left · about 450 a day").

### Transaction row
- 40px icon tile, then name (15px/600) over metadata (12px "Category · time"), with the amount right-aligned.
- Spending shows as "−650"; income is green with a plus sign ("+71,000").
- Rows are grouped under day headers that show the day's total.

### Cards
- **Quick-log card:** `green-50`, 64px, label over amount. One tap logs it.
- **Alert banner:** `warning-bg` with a dot, message and chevron.
- **Summary card:** `green-900` with a 76px progress ring (Budgets).

### Tab bar
- 5 slots: Home, Activity, **Add (centre)**, Budgets, Categories.
- 20px stroke icons with 11px labels. Active is `green-600` and bold; inactive is `text-secondary`. Each slot is at least 48px tall.

### Icons
- Line icons on a 24px grid, 1.8px stroke, round caps, drawn at 16–22px. No emoji.

### Liquid header (Home)
- Five blurred blobs (`filter: blur(34px)`) behind the balance, on a `#0D1F17` base, coloured `#0E5A40`, `#12936A`, `#5CD6A4` (45% opacity), `#0A6B49` and `#07150F`.
- Each blob slowly drifts, rotates and changes shape over 13–23 seconds, alternating direction.
- The brightest blob stays top-right, away from the large balance, so text stays readable.
- The profile button and progress track are see-through (`rgba(255,255,255,0.14–0.16)`) so the colour shows through.

---

## 6. Motion

| Moment | Motion |
|---|---|
| Liquid header | Continuous drift, 13–23s per cycle, ease-in-out |
| Saved checkmark | Scales from 0.6 to 1 over 0.35s, ease-out |
| Bottom sheet | Should slide up about 250ms (ease-out) and fade in the backdrop |

All motion stops when the phone's **Reduce Motion** setting is on.

---

## 7. Content and voice

- **Amounts:** comma thousands separators, no decimals ("KES 48,250"). Use "KES" in headlines; drop it in lists where the context is clear.
- **Signs:** a true minus (−) for spending and a plus (+) for income.
- **Time:** 24-hour ("13:42"), relative day labels (Today, Yesterday, then "Mon 15").
- **Tone:** short, specific and positive. Examples:
  - "Dining will have KES 1,350 left"
  - "That's about two more meals out — still on track."
  - "Move 8,450 by month end to hit your goal"

---

## 8. Accessibility

- Touch targets are at least 44 × 44px; primary actions are 52–58px.
- Text meets WCAG AA contrast.
- Icon-only buttons have labels (Close, Back, Delete digit, Add expense).
- Selected states use a heavier border and bold text as well as colour.
- Form fields have visible labels.

---

## 9. Screens and flow

| # | Screen | Purpose | Goes to |
|---|---|---|---|
| 01 | Home | Balance, safe-to-spend, one-tap "Log again", today's list, budget alert | Add, Saved, Activity, Budgets |
| 02 | Add expense | Amount + category + save | Details, Categories, Income, Saved, Home |
| 03 | More details | Payment method, date, place, note, receipt, repeat, split | Add expense |
| 04 | Saved | Confirmation and the updated budget | Add another, Undo, Home |
| 05 | Add income | Same layout with income categories | Add expense, Saved |
| 06 | All categories | Search plus Needs / Wants / Savings and giving | Add expense |
| 07 | Activity | Transactions grouped by day, with filters | Tab bar |
| 08 | Budgets | Monthly ring and a bar for each category | Tab bar |

**Core flow:** Home → + → type amount → pick a category → Save → Saved → Done.
