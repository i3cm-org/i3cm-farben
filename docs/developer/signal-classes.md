# Choosing a signal class for a state

A signal scheme has 16 signal classes. Their keys and meanings are fixed and the same in every
signal scheme. The editions of a built-in scheme differ only in color values; a copy made by a
tenant may also change groups and icons, but never the keys. This page says which class a module
uses for which state, so that "waiting" or "overdue" looks the same in every module.

## The 16 classes

| Key | Name | Meaning |
|---|---|---|
| `ok` | OK | Succeeded, check passed |
| `done` | Done | Finished, nothing left open |
| `approved` | Approved | Approved by a person |
| `info` | Info | Neutral information, nothing to do |
| `new` | New | New or unread: added since you last looked |
| `progress` | In progress | Running, the result follows |
| `warning` | Warning | Something may go wrong; action recommended |
| `hint` | Notice | Worth attention, not an error |
| `overdue` | Overdue | A deadline has passed |
| `error` | Error | Failed; action needed |
| `critical` | Critical | Danger to data or security; act now |
| `rejected` | Rejected | Turned down, not pursued further |
| `draft` | Draft | Not valid yet, can be changed |
| `waiting` | Waiting | Waiting for something or someone |
| `locked` | Locked | Frozen or locked; cannot be changed |
| `neutral` | Neutral | No particular state, or archived |

The names and meanings are the texts of the `colors` module (keys `signal-<key>` and
`signal-<key>-meaning` in [`i3cm/i18n/en.ftl`](../../i3cm/i18n/en.ftl)).

## Guideline

- **The calm normal state gets no signal.** A signal draws attention; a list in which every row
  carries one says nothing.
- **`ok` is "succeeded" or "check passed"**, the result of something that ran. It is not "open"
  and not "normal".
- **`new` is "new or unread since you last looked".** It is not "open": an open thing you have
  seen carries no signal.
- **`overdue` wins over the status signal**: a waiting thing past its deadline shows `overdue`,
  not `waiting`. It never applies to finished things (done, cancelled, cleared, archived).
- **`neutral` is for cancelled or archived without judgement; `rejected` only when someone turned
  the thing down.**
- **`locked` is for frozen or finalized things**, which can no longer be changed; **`draft` for
  things that are not valid yet** and can still be changed.
- **`done` is for work that someone or something finished**, where the outcome is "it is over":
  a task, a step, a mailing that was sent. **`ok` is for a result that was checked and passed**:
  a job succeeded, a check passed, a connection is fine. **`approved` is for a person's
  approval.** Do not swap them.
- **`error` is for something that failed**: it is over and did not work, and someone has to act.
  A failed job, a failed rendering, a mail that could not be sent are `error`.
- **`warning` is for something that may still fail or looks wrong, but has not failed**: a
  blocked step, a run that finished with warnings, a mailing where some recipients failed.
- **`waiting` is for a state where it is someone else's turn.** Queued and other passing states
  get `waiting` where the table says so, otherwise no signal.
- **`info` and `hint` are for notes on a thing, not for its status:** `info` for a neutral remark
  with nothing to do, `hint` for something worth a look that is not an error.
- **`critical` is reserved** for danger to data or security.

## Recommended classes per kind of status

| Kind | State | Class |
|---|---|---|
| Task | open | none; `new` only for a newly assigned task not seen yet |
| | in progress | `progress` |
| | waiting | `waiting` |
| | done | `done` |
| | cancelled | `neutral` |
| | past its deadline and not finished (computed by a view) | `overdue` |
| Project step | planned | none; `draft` if still editable as a plan |
| | active | `progress` |
| | blocked | `warning` |
| | done | `done` |
| | cancelled | `neutral` |
| Document or record | draft | `draft` |
| | in review, approval pending | `waiting` |
| | approved | `approved` |
| | rejected | `rejected` |
| | final, frozen | `locked` |
| | archived | `neutral` |
| Outgoing mail, send status of a mailing | awaiting approval | `waiting` |
| | queued | `waiting` |
| | sending | `progress` |
| | sent | `done` |
| | partly failed | `warning` |
| | failed | `error` |
| Booking, journal | draft | `draft` |
| | finalized | `locked` |
| Open item | open | none |
| | partly paid | `progress`: payment has started, the rest follows |
| | cleared | `done` |
| | past its due date and not cleared | `overdue` |
| Fiscal period | open | none |
| | closed | `locked` |
| Import or synchronization job | running | `progress` |
| | succeeded | `ok` |
| | succeeded with warnings | `warning` |
| | failed | `error` |
| Security incident, loss of data | | `critical` |

For a state that is not listed, take the class whose meaning fits and check it against the
guideline; if none fits, show no signal.

## Applying it in a module

A module names the class; it never names a color. Two things are planned for this (see the
[building blocks](https://github.com/i3cm-org/i3cm-base/blob/main/docs/developer/ui.md#building-blocks)
in the kernel's documentation):

- **The mapping lives once, in the type** (planned from kernel 0.12.x): the annotation
  `@signals({ <value>: "<key>", … })` on an enum or boolean attribute. A value that is left out
  gets no signal. A module that uses `@signals` sets `minKernel` accordingly.

  ```ts
  // types of a module (planned); `open` is left out on purpose: it gets no signal
  @signals({ in_progress: "progress", waiting: "waiting", done: "done", cancelled: "neutral" })
  status!: Enum<"open" | "in_progress" | "waiting" | "done" | "cancelled">;
  ```

- **The frame element `<base-signal>`** (planned, in the frame at the latest in 0.13) shows the icon, color and name of a class:
  `<base-signal attr="status">` follows the attribute's mapping, `<base-signal key="overdue">`
  names a fixed class, for example for a state a view computes.

Until both exist, use the values `--i3cm-signal-<key>`, `-text` and `-surface`
([values for CSS](ui.md#values-for-css)) and keep the mapping in one place of the module.

The [rules for signals](ui.md#signals) hold in every case: a signal shows its icon together with
its color, and it is never placed on a module header.
