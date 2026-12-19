# User manual

The hub is a small box that shares a few pages with phones nearby, with no internet and no app. You join its Wi-Fi, open a browser, and read.

> **The hub is a proof of concept.** The pages in this manual run today in a simulator on a Mac, and the screenshots come from it. The hub runs on the core board, the ThinkNode M2, but most of this manual is not yet tested there. Sections marked **Needs the core board (POC-1b)** will be written when it is. Sections marked **TBD (Brandon to fill)** wait on a decision.

## What you need

A phone, tablet or laptop with Wi-Fi and a web browser.

## Join the hub

1. Open the Wi-Fi settings on your phone.
2. Pick the hub's network.
3. If the hub's start page does not open by itself, open your browser and go to the hub's address.

| Detail | State |
|---|---|
| The network name | Needs the core board (POC-1b) |
| Whether the network has a password | TBD (Brandon to fill) |
| The hub's address in a browser | `http://192.168.4.1` |
| The start page opening by itself after you join | Seen on an Android phone. Not yet tried on an iPhone. |
| How many phones can join at once | Needs the core board (POC-1b) |

Your phone may warn you that this network has no internet. That is expected, so stay connected.

## The start page

<img src="images/landing.png" alt="The start page, with links to Messages, Survival info and Status" width="320">

The start page links to everything on the hub. The same links run along the top of every page.

| Detail | State |
|---|---|
| Whether phones see the Debug page on the real hub | Not in a normal build. A development build with the teaching output on shows it to every phone. |

## Messages

<img src="images/messages.png" alt="The messages page, with three short messages and the name of each sender" width="320">

The hub listens to MeshCore, a network of small radios that pass short text messages from one to the next. This page shows what the hub has heard on the public channel, with the newest message at the top.

Under each message you can see how long ago the hub heard it and how it arrived. "Heard directly" means the message lists no radio that passed it along. "2 hops" means two other radios passed the message along.

- You can read but you cannot post yet.
- A name is whatever the sender typed. Nobody checks it, so treat a message as you would a note pinned to a public board.
- The page refreshes itself every few seconds.
- The hub keeps the 50 newest messages. It forgets them all when it restarts. When many of them are long, the page shows as many of the newest as fit and says how many it left out.
- A very long name or message is cut short. A message that reaches the hub by two paths shows once.

| Detail | State |
|---|---|
| Posting a message from your phone | Not built yet. When it is, your post goes out under the hub's name, with the name you type in front of your text. Limits and channels: TBD (Brandon to fill) |
| How far away the hub can hear other radios | Needs the core board (POC-1b) |

## Survival info

<img src="images/info.png" alt="The survival info page, with a placeholder notice and links to Water, Shelter and warmth, and Meeting points" width="320">

Short pages to read when you need them, stored on the hub itself: water, shelter and warmth, and meeting points.

These pages are placeholders. They hold no real advice yet.

| Detail | State |
|---|---|
| The content of each page | TBD (Brandon to fill) |
| How the owner changes the pages | TBD (Brandon to fill) |

## Status

<img src="images/status.png" alt="The status page, with battery, nodes heard, last message, up for and mode, then a list of three radios heard" width="320">

| Line | What it tells you |
|---|---|
| Battery | How much charge is left, or "not measured yet" |
| Nodes heard | How many other radios have announced themselves to the hub |
| Last message | How long ago the hub last heard a message, or "none yet" |
| Up for | How long the hub has been running since it was switched on |
| Mode | What the hub is running right now. See [Modes](#modes). |

Below these, the page lists each radio the hub has heard, with its type (a chat node is a person's radio, a repeater passes messages along; the other types are room server and sensor) and when the hub last heard it. These names are not checked either. The hub lists up to 32 radios. When the list is full, it forgets the one it has not heard from for the longest time.

The page refreshes itself every few seconds. In the simulator the battery and the radios are fake, and the page labels them "simulated". When the simulator takes live packets from a MeshCore node (`--node`), only the battery has the label.

| Detail | State |
|---|---|
| A real battery reading | Needs the core board (POC-1b) |
| The time of day | Needs the core board (POC-1b). The hub has no clock, so it shows times as "5 min ago". |

## The small screen

The hub has a small screen of its own, so you can check on it without a phone. It shows:

```
Hub core mode
Msgs 4 new 1
Nodes 3
Batt 87%
```

| Line | Meaning |
|---|---|
| `Hub core mode` | The mode the hub is in |
| `Msgs 4 new 1` | Four messages stored, one that nobody has opened the messages page to read |
| `Nodes 3` | Three other radios heard |
| `Batt 87%` | Battery charge. `Batt --` means the hub has not measured it. In the simulator the line ends in `sim`. |

| Detail | State |
|---|---|
| The screen on the real hub | Needs the core board (POC-1b) |
| Buttons, and how to wake the screen | Needs the core board (POC-1b) |

## Modes

| Mode | What runs | What you can do |
|---|---|---|
| Core mode | The small core board, with its Wi-Fi up | Join the hub and read every page |
| Standby | The core board with its Wi-Fi off, to save battery | Nothing from a phone. The hub still listens to the radio and stores messages for later. |
| Expanded mode | The core board and the large touchscreen | Not built yet |

| Detail | State |
|---|---|
| How the hub goes into standby and comes back | TBD (Brandon to fill) |
| Which settings you can change, and where | Not built yet. The plan: a menu on the small screen, worked with the hub's FUNCTION button, for the Wi-Fi, the radio, the screen and the touchscreen. A page on your phone may switch the Wi-Fi off, after a step that tells you how to bring it back from the menu. |
| The touchscreen and what it adds | TBD (Brandon to fill) |

## Power and charging

| Detail | State |
|---|---|
| How to switch the hub on and off | Needs the core board (POC-1b) |
| How to charge it, and from what | Not built yet. The plan: one solar charger for the whole hub. The model is not chosen: TBD (Brandon to fill) |
| How long a charge lasts | Needs the core board (POC-1b). Nothing is measured yet. |

## If something goes wrong

| What you see | What to try |
|---|---|
| "Page not found" | Use the link on that page to go back to the start page. |
| The messages page says "Nothing heard yet" | Wait. Messages show up as the radio picks them up. |
| The hub's network is not in your Wi-Fi list | The hub may be in standby, switched off, or out of range. |

| Detail | State |
|---|---|
| Problems seen on the real hub | Needs the core board (POC-1b) |

## Try it on a Mac

You can see every page above without a hub. Follow "Run the simulator" in the [README](../../../README.md).
