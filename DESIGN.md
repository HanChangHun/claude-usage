# Widget design contract

Preserve the existing compact Windows widget and vanilla JavaScript components.
The source of truth is `app/src/style.css`: warm dark backgrounds, Inter body
text, Fraunces branding, orange usage bars, amber warning and red critical states.
Reuse `row`, `row-head`, `label`, `pct`, `reset`, `bar`, `fill`, `toggle`, and
`settings-btn`. Percentages represent used quota. Do not repeat the remaining percentage.

Codex is an optional section in the scrollable usage area, enabled in Settings.
Its requests and errors are independent of Claude, triggered by the shared backend refresh signal. Default is off;
the choice persists locally. Disabling clears displayed data and stops polling.
Show the main Codex seven-day window and the five-hour window when reported; omit Spark.
Preserve the existing Claude API-driven rows: the user's current account reports
Session (5h), Weekly (all models), and Fable weekly (hidden by the Show Fable
weekly toggle). Do not inject legacy Opus or
Sonnet rows. These three plus one compact Codex weekly row must fit at 440x420
with settings closed. Codex has no redundant section heading above its row.
An absent window has no row,
never 0%. A failure clears old rows and shows login instructions; retry uses the shared top/tray refresh.

Use existing color tokens and 1rem horizontal padding. Section labels use the
existing 0.88rem row typography, helper text and provider status lines 0.74rem,
the Settings message 0.78rem.
The Codex row follows the same row spacing with no separate divider, refresh button or success timestamp. Do not introduce a new theme.
The app remains 440x420, supports 240x180 and scrolls when content exceeds space.
Usage and settings share one scroll container beneath the fixed header. Opening
settings scrolls them into view; no nested scrollbars or squeezed usage pane.
Use a slim rounded scrollbar with a transparent track and no arrow buttons.
Reuse the muted text colors for its thumb, with the accent color while dragging.
Keep native scrolling behavior and the system scrollbar in high-contrast mode.
Hide the thumb when idle outside the content area. Reveal it on hover and for
one second after scrolling, keeping the scrollbar width fixed to avoid layout shifts.
Buttons and toggles remain keyboard accessible. Respect reduced motion.
`--text-faint` is the quietest text color and keeps a contrast of
at least 4.5:1 on the background and on cards.

The badge says how old the Claude rows are, or Error or Not signed in until the
next good reading. The reason is its tooltip. At the default width the two problem
texts fit and the age is only a dot; at 430px and less the badge is always a dot.
Failures and Settings messages are `role="status"` elements. A Claude failure that
repeats at each refresh is announced once, and the age in the badge not at all.

Accepted existing scope: Claude rendering, fonts, update flow and authentication
remain as implemented. This feature does not redesign the application or add a
web dashboard. Validate native WebView2 behavior and small-window overflow.

Account identity appears only inside the Settings panel, before its toggles.
The default usage screen contains no email, account label, or plan label.
The shared `account-info` primitive shows provider and reported plan on the left,
email on the right, using `--text-muted`, `--text`, and 0.74rem helper typography.
Use 0.6rem between account lines and 1rem before the settings controls.
Long emails truncate with an ellipsis; the full address remains available in a
tooltip and accessible text. No new controls, dividers, or animation are needed.
Claude identity comes from the widget's claude.ai session and the organization
whose usage is queried. Codex identity comes from the same CLI app-server process
as its quota and is read with it; Claude identity is read about once an hour.
Clear both on sign-out, errors, or disable.
An unavailable profile must not prevent quota display or imply a guessed plan.
Emails are rendered as text, kept in memory, and never persisted or logged.

Display order in Settings lets users drag Claude, each Codex account and Gemini
independently or use the arrow keys and buttons. Keep all limits and status messages
with their account. Save only stable provider IDs in local storage. The presentation
order leaves account configuration, polling, history and the Local API unchanged.

Antigravity is an optional section following Codex by default in the scrollable usage area,
enabled in Settings (default off, persisted locally). It reuses the same row
components, spacing, error status pattern, and short-window behavior, and
listens to the same refresh signal as Claude and Codex. Show only reported
Gemini 5-hour and weekly limits (used percentage converted from remaining
fraction, omitting Unix epoch placeholder reset times) and omit the separate
Claude and GPT model pool. Because `agy --print /usage --output-format json` does
not report account email or plan, omit an Antigravity account line rather than
guessing. The data comes only from the unmodified `agy` CLI in headless mode,
which the Antigravity terms permit since 2026-12-01; never read its tokens or
call Google's internal APIs. Keep `agy` runs rare: at most every 5 minutes in
the background and every 30 seconds on a manual refresh.

Show Fable weekly is the first settings toggle (default on, persisted locally)
and only hides the Claude Fable weekly row. The experimental Combine 5h and
weekly rows toggle sits after the Antigravity toggle (default off, persisted
locally) and carries an outlined accent `badge` that reads Experimental. When it
is on, each provider that reports both a 5-hour and a weekly window shows one
`pair-row`: the provider name, two `pair-pct` groups with a faint uppercase
`win` tag (5H, 7D) before each percentage, one reset line with both countdowns
separated by a faint dot, and two stacked bars as thick as other rows' bars with
the 5-hour bar on top. Each percentage and bar keeps its own warn and crit
state. A provider with only one of the two windows, and per-model rows such as
Fable weekly, stay ordinary rows. The layout logic lives in `app/src/rows.js`.

The Local API toggle sits after the combine toggle and before Start with
Windows. It reuses the `toggle` and `codex-help` primitives; the helper line is
an aria-live status that shows the listening URL, or the error in `--crit`.
Default off, persisted locally; a failed start keeps the choice, so the next
launch tries again. It adds no usage rows, no new controls on the
default screen, and no theme changes.

Usage history opens from a quiet three-bar icon at the left of the bottom bar,
next to the refresh interval hint, so it stays in one place with Settings open.
Keep the compact widget geometry unchanged. The separate history window uses
the same dark palette, with orange Claude and muted lavender Codex charts.
Use actual five-minute observations, a stepped percentage line, and optional
percentage-point change bars that add up the rise in clock-aligned bins of at
most a day (15 minutes for 6 hours, an hour for 24 hours, a day for 30 and 90 days).
Time labels sit on clock boundaries. A period is a preset or a custom From and
To pair, also set by dragging across the chart. Never smooth, backfill, join different account
segments, or count a quota reset as consumption. Exact local timestamps must be
available through pointer inspection and arrow keys on the focused chart, with
no separate slider. A refresh keeps the reading that is being inspected.
Every other Codex account with a folder gets its own provider button named after
its label and its own history (`codex_<id>`), in the same lavender. Antigravity history uses a
muted teal and its button appears while Show Antigravity usage is on; agy
reports no account, so each sign-in error starts a new segment. Two readings belong to one
quota cycle when their reported reset times differ by at most 5 minutes, since
each poll reports the same reset a little differently.
Shared-account attribution is not inferred. Identity remains in memory; stored
history contains only quota rows, times, provider names, and opaque segments.
