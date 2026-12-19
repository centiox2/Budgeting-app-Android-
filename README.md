# Quick add — budgeting for Android, in Rust + Slint

Log an expense in three taps: **amount → category → save**. Quick add is an Android budgeting app written entirely in Rust, with its UI in [Slint](https://slint.dev). It follows the *Quick add* design system (see [`design/DESIGN-SYSTEM.md`](design/DESIGN-SYSTEM.md)) and adds theming and motion on top of it.

| Home | Add expense | Saved | Budgets (Plum, dark) |
|---|---|---|---|
| ![](docs/screens/01-home.png) | ![](docs/screens/02-add-expense.png) | ![](docs/screens/04-saved.png) | ![](docs/screens/13-budgets-plum-dark.png) |

## Features

- **Home:** your **total balance** (M-PESA + M-Shwari) on a liquid header (five soft blobs drifting on 13–23 s loops), with a pill for each account, today's safe-to-spend amount, one-tap **Log again** cards, today's list, and a budget alert that pulses gently.
- **Balances from SMS:** on Android the app reads Safaricom's confirmation messages ("New M-PESA balance is Ksh…", "M-Shwari balance is Ksh…") and uses the newest balance for each account. It syncs at launch and every time you come back to the app. Fuliza limits and amounts owed are ignored. Tap the balance to see where each figure came from, sync again, or type a balance yourself. A newer SMS replaces a typed figure.
- **M-PESA transactions from SMS:** payments ("paid to", "sent to"), airtime and money received are added to Activity automatically, from the last two months. The transaction cost is included in the amount, with a note. Each one keeps its M-PESA code, so syncing again never adds duplicates. Payees are sorted by keyword (Naivas → Groceries, Uber → Transport…); unknown ones land in *Other* or *Received*. Change the category once and that payee's other imports follow, and future ones use it too. If you'd already logged the same amount by hand within six hours, the SMS is attached to your entry instead of adding a second one. Moves between M-PESA and M-Shwari, withdrawals and Fuliza aren't spending, so they're skipped. Deleted or reversed transactions don't come back. The first real import clears the sample data. You can turn importing off in Settings.
- **Add sheet:** Expense/Income switch, a keypad with `00`, a live hint ("Dining will have KES 1,350 left") shown before you save, eight category tiles, and M-Pesa as the default payment method.
- **Details:** payment method, date (today, yesterday, or any of the last two weeks), place, note, monthly repeat, and an even split that records only your half.
- **Saved:** a circular reveal from the Save button, a check that pops and draws itself, ripples, and the category's budget bar filling to its new level. **Undo** works from here.
- **Activity:** transactions grouped by day with day totals, filters (All, Spent, Received, M-Pesa), and search. Tap a row to delete it.
- **Budgets:** a progress ring and spending pace, plus a bar for each category (orange from 80%). **Edit** lets you set or remove any limit.
- **Categories:** Needs, Wants, Savings & giving, and Income, with search. You can create your own categories with a name, group, icon and budget.
- **Themes:** five accents (Emerald, Ocean, Plum, Ember, Graphite), each in light or dark. Switching cross-fades every colour token over 650 ms.
- **Reduce motion** stops the liquid header, the caret blink, and all transitions.
- Data is saved on the device as JSON in the app's private storage and written atomically. Nothing leaves the phone, including SMS contents: only the balances and the details of each M-PESA transaction (code, amount, payee, time) are kept, never the message text.

### About the SMS permission

The app asks for `READ_SMS` the first time it opens. If you say no, everything else still works and you can enter balances by hand. You can turn it on later in *Settings › Apps › Quick add › Permissions*.

Google Play only allows `READ_SMS` for apps that are the default SMS app or qualify for an exception. That's fine for sideloading, but a Play Store release would need a different approach, such as a share-to-app action or Safaricom's API.

## Motion

| Moment | Motion |
|---|---|
| Bottom sheets | Slide up in 460 ms on `cubic-bezier(.32,.72,0,1)` over a fading backdrop; drag the handle down to dismiss |
| Tabs | Quick 140 ms cross-fade; a pill slides behind the active icon with a little overshoot. Each screen's entrance (staggered rows, filling bars, counting numbers) plays the first time it opens, not on every switch |
| Press feedback | Every tappable surface shrinks to 93–98% and springs back |
| Balance & ring | Count up on entry; the balance glides to its new value after each save |
| Lists & tiles | Staggered fade-and-rise (45 ms per row, 28 ms per tile) |
| Amount | Bumps on each keypress; the caret blinks |
| Add button | Its plus rotates into an × while the sheet is open |
| Saved | Circular reveal → check pops (0.6 → 1, overshoot) → check draws in → ripples → card rises → bar fills |
| Theme switch | Every token animates, so the app recolours in place |

All animations run through `Theme.ms()`, which returns zero when Reduce Motion is on.

## Project layout

```
src/
  model.rs      data: categories, transactions, budgets, wallet, persistence (unit-tested)
  sms.rs        parses balances and transactions out of Safaricom SMS (unit-tested)
  android_sms.rs  READ_SMS permission + inbox query through JNI (Android only)
  app.rs        glue: fills the Slint models and implements every UI callback
  lib.rs        android_main + desktop entry
ui/
  theme.slint   palettes, tokens, type scale, number formatting
  icons.slint   73 line icons (24 px grid, 1.8 px round stroke), 54 of them offered for categories: boda boda, fuel, gas, school, receipt, TV, Wi-Fi, medicine, shamba, church, salon, chama, loans, bank…
  components.slint  buttons, tiles, keypad, progress bar, ring, rows, Stage helper
  sheet.slint   BottomSheet (drag to dismiss) and the Draft entry state
  state.slint   the `App` global: everything Rust provides and every action
  screens/      home, activity, budgets, categories, add + details, saved, extras
  app.slint     window, tab bar, navigation, overlays, theme animator, Back key
examples/screenshot.rs  headless renderer used to produce docs/screens
```

## Build

### Desktop preview (fastest way to iterate)

```sh
cargo run
```

### Android APK

You need the Android SDK (platform 34, build-tools 34), the NDK (r27), and [`cargo-apk`](https://crates.io/crates/cargo-apk):

```sh
rustup target add aarch64-linux-android
cargo install cargo-apk
export ANDROID_HOME=/path/to/android-sdk
export ANDROID_NDK_ROOT=$ANDROID_HOME/ndk/27.2.12479018
cargo apk build --release --lib          # → target/release/apk/QuickAdd.apk
cargo apk run --release --lib            # build, install and launch on a connected device
```

Release builds are signed with the debug key. Before publishing, add a `[package.metadata.android.signing.release]` section that points at your own keystore.

Slint's Android renderer links a prebuilt Skia that expects one libc++ helper (`std::__ndk1::__hash_memory`) that current NDKs don't ship. Without it the library fails to load and the app closes the moment it opens. `src/lib.rs` defines that symbol. If you upgrade Slint, check the APK with `llvm-nm -D --undefined-only libpesa.so | grep ndk1`: the output should be empty.

The GitHub Actions workflow (`.github/workflows/android.yml`) runs the tests and uploads the APK as a build artifact on every push.

### Screenshots

```sh
cargo run --release --example screenshot -- docs/screens            # every screen
cargo run --release --example screenshot -- out 04a 08              # only some
SHOT_W=412 SHOT_H=915 SHOT_TOP=24 SHOT_BOTTOM=0 cargo run --release --example screenshot -- out   # another phone (default: OPPO A5 2025, 360×802 dp)
```

The harness drives a fake clock frame by frame, so it can capture animations part-way through (the `*a-*` files).

### Tests

```sh
cargo test --lib
```

## Credits

Typeface: [Plus Jakarta Sans](https://github.com/tokotype/PlusJakartaSans), SIL Open Font License 1.1 (`ui/fonts/OFL.txt`).
