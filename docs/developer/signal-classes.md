# Choosing a signal class for a state

A signal scheme has 16 signal classes. Their keys and meanings are fixed and the same in every
edition of the signal scheme; an edition changes only color values. This page says which class a
module uses for which state, so that "waiting" or "overdue" looks the same in every module.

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

The names and meanings are the module's texts (`signal-<key>` and `signal-<key>-meaning` in
`i3cm/i18n/`).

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
- **`done` is for work that is finished, `approved` for a person's approval, `ok` for a passed
  check or a successful run.** Do not use one for the other.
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
| Open item | open | `waiting` |
| | partly paid | `progress` |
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

A module names the class; it never names a color. Two things are planned for this, in the kernel
and in the frame (see the kernel's
[browser UI](https://github.com/i3cm-org/i3cm-base/blob/main/docs/developer/ui.md)):

- **The mapping lives once, in the type** (planned, with kernel 0.12.x): the annotation
  `@signals({ <value>: "<key>", … })` on an enum or boolean attribute. A value that is left out
  gets no signal.

  ```ts
  // planned
  @signals({ in_progress: "progress", waiting: "waiting", done: "done", cancelled: "neutral" })
  status!: Enum<"open" | "in_progress" | "waiting" | "done" | "cancelled">;
  ```

- **The frame element `<base-signal>`** (planned) shows the icon, color and name of a class:
  `<base-signal attr="status">` follows the attribute's mapping, `<base-signal key="overdue">`
  names a fixed class, for example for a state a view computes.

Until both exist, use the values `--i3cm-signal-<key>`, `-text` and `-surface`
([values for CSS](ui.md#values-for-css)) and keep the mapping in one place of the module.

The [rules for signals](ui.md#signals) hold in every case: a signal shows its icon together with
its color, and it is never placed on a module header.
