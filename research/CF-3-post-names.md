# CF-3: Names on posts from phones
Status: research done 2026-12-12. Decided 2026-12-12 by the owner: option D1 (`HubName: TypedName: text`). Q2 to Q4 (rate limit, channels, real-name warning) are open.

## Question

Phones on the hub's hotspot will post to MeshCore public channels. All posts leave through the hub's one node identity. Who names each post?



Sources: upstream `meshcore-dev/MeshCore` at commit `0ec9083` (2026-12-10, the same commit as RT-4), read from a shallow clone. Web pages read on 2026-12-12. Example names in this file (`TrailHub`, `Robin`) are invented.

## Summary

| Point | Finding |
|---|---|
| Where the name goes | Inside the encrypted text, as `sender name: message`. There is no name field. |
| Who checks it | Nobody. Channel messages carry no signature, so any sender can write any name. |
| Tied to the advert name? | Only by habit of the firmware. Stock firmware puts its own node name in front. The protocol does not require it. |
| What the hub can do | The hub builds its own packets (RT-4), so it can write any prefix. Every option below is open to it. |
| Patterns in use by bridges | Two: the bridge's name in front with the person's name in the text, and the person's name as sender with an origin tag. "Hub/Name" was not found in use. |

## 1. How the protocol carries the sender name

| Fact | Source |
|---|---|
| Group text plaintext is a 4-byte timestamp, a flags byte, then text of the form `sender name: message`. | [docs/payloads.md L274](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/docs/payloads.md?plain=1#L274) |
| "The sender name is unverified message text. Group messages contain no sender signature, so any channel-key holder can choose any sender name." | [docs/payloads.md L276-L277](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/docs/payloads.md?plain=1#L276-L277) |
| The send function writes `"%s: "` with the given name, then the text. | [src/helpers/BaseChatMesh.cpp L540](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/helpers/BaseChatMesh.cpp#L540) |
| The name counts against the text limit. If name plus text is too long, the text is cut without an error. | [BaseChatMesh.cpp L544](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/helpers/BaseChatMesh.cpp#L544) |
| The text limit is 160 bytes (`10*CIPHER_BLOCK_SIZE`, block size 16). | [src/helpers/BaseChatMesh.h L8](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/helpers/BaseChatMesh.h#L8), [src/MeshCore.h L14](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/MeshCore.h#L14) |
| Stock companion firmware's channel text command (`CMD_SEND_CHANNEL_TXT_MSG`) always passes its own `node_name` as the sender. A tool can avoid that only by building the whole packet and sending it with `CMD_SEND_RAW_PACKET`, as hoplink does. | [examples/companion_radio/MyMesh.cpp L1167-L1183](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/examples/companion_radio/MyMesh.cpp#L1167-L1183), [L2036](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/examples/companion_radio/MyMesh.cpp#L2036) |
| Receivers drop group text with any text type other than plain. A "signed plain text" type exists for direct messages and room servers, but channels do not accept it. | [BaseChatMesh.cpp L430](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/helpers/BaseChatMesh.cpp#L430), [docs/payloads.md txt_type table](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/docs/payloads.md?plain=1#L205-L212) |
| Advert names can use up to 23 bytes with a location and 31 bytes without. Emoji take more than one byte. | [docs/cli_commands.md L360](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/docs/cli_commands.md?plain=1#L360) |

### How receivers split the name from the text

| Client | Rule | Source |
|---|---|---|
| meshcore-decoder (MIT, commit `819242d`) | Splits on the first `": "` if it is within 50 characters. Rejects the sender part if it holds `:`, `[` or `]`; the whole line then shows as text with no sender. | [src/crypto/channel-crypto.ts L72-L87](https://github.com/michaelhart/meshcore-decoder/blob/819242d/src/crypto/channel-crypto.ts#L72-L87) |
| meshcore-web | Links a sender name to a contact when exactly one contact has that name. Several matches open a contact search. Unknown names stay plain text. Closed 2026-10-17. | [RByers/meshcore-web issue #12](https://github.com/RByers/meshcore-web/issues/12) |
| Official MeshCore phone app | No source found for how it splits or shows the name. | None |

## 2. How multi-user tools handle names

| Tool | How names appear on the mesh | Source |
|---|---|---|
| Room server (upstream) | Each user logs in with their own node key. The server pushes each post with the first 4 bytes of the author's public key, not a name. The name does not travel in the post text; the code read does not show how the client turns the key prefix into a name. Default guest password is `hello`. | [examples/simple_room_server/MyMesh.cpp L71-L86](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/examples/simple_room_server/MyMesh.cpp#L71-L86), [docs/faq.md L260](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/docs/faq.md?plain=1#L260) |
| mesh-bridge (Meshtastic to MeshCore) | Sends through a companion, so the bridge's node name is the sender. The person's name goes in the text. Example on the page: sender `MT`, text `Bob: hi`. | [dp138504/mesh-bridge](https://github.com/dp138504/mesh-bridge) |
| meshbridge (Meshtastic to MeshCore) | Puts `[MT] name: message` in the text. The page says the 160-byte limit includes the bridge radio's name. That suggests the on-air text is `BridgeName: [MT] name: message`, the same pattern as mesh-bridge, but the page does not state the sender. | [mauricecyril/meshbridge](https://github.com/mauricecyril/meshbridge) |
| hoplink (MeshCore, Meshtastic, Discord) | Builds raw packets, so the person's name is the sender: `Alice: hello`. Setting `sender_format` (`none`, `short`, `full`; default `none`) adds an origin tag, for example `Alice (DC)`. Paces its own sends: `min_tx_spacing_ms` default 3000, waits for a quiet channel. | [A13xB0/hoplink](https://github.com/A13xB0/hoplink) |
| meshcore-bot (Python) | Connects to one radio, so replies likely go out under that radio's node name; the page does not say. Sample config limits replies: 30 seconds per user (by public key, or by sender name if no key), 2 seconds between any replies. | [agessaman/meshcore-bot](https://github.com/agessaman/meshcore-bot) |
| meshcore.js (bot library) | Since a change merged 2026-09-23, bot commands ignore the Public channel unless the developer opts in. The PR text, cut off where it was read, gives a rate limit of 10 parts per 5 minutes per channel. | [meshcorejs/meshcore.js PR #10](https://github.com/meshcorejs/meshcore.js/pull/10) |
| meshcore-web | One browser, one companion radio. No multi-user mode found. | [RByers/meshcore-web](https://github.com/RByers/meshcore-web) |
| bpq-meshcore (BBS bridge) | One MeshCore radio serves many users, each mapped to a BBS login with a call sign. It matches channel users by the name before the colon, and warns that "anyone with the key can type any name." It recommends matching direct messages by public key instead. Unlisted names are ignored. | [jayflanzbaum-svg/bpq-meshcore](https://github.com/jayflanzbaum-svg/bpq-meshcore) |

### Meshtastic, for contrast

| Fact | Source |
|---|---|
| Each packet carries the sending node's ID (`from`). An MQTT gateway's ID is a separate `sender` field. Names come from the node's own info, not from the message text. | [meshtastic.org MQTT integration](https://meshtastic.org/docs/software/integrations/mqtt/) |
| Firmware 2.8 and later can sign channel broadcasts. The Apple app shows a green shield on a verified broadcast and the radio drops broadcasts that fail the check. | [meshtastic.org Apple messages](https://meshtastic.org/docs/software/apple/user/messages/) |
| For licensed use, the user sets the long name to the call sign and turns on the licensed operator option. The page says encryption is illegal on amateur bands. Licensed and unlicensed modes do not interoperate. | [meshtastic.org FAQ, Amateur Radio](https://meshtastic.org/docs/faq/#amateur-radio-ham) |

MeshCore has none of these three: no sender ID in channel messages, no channel signing, and no ham mode.

## 3. Community norms

| Topic | What sources say | Source |
|---|---|---|
| Impersonation | An open proposal (2026-10-15) says "The sender name is just a text prefix on the message, no key attached." It proposes an optional signature packet per message. One commenter objects that the extra packet costs airtime. No reply marked as a maintainer is in the thread on 2026-12-12. | [MeshCore issue #3597](https://github.com/meshcore-dev/MeshCore/issues/3597) |
| Spam with rotating names | A UK report (2026-10-10) describes the same message sent "with a different contact name each time," all from one first-hop repeater. A commenter announced a repeater plugin that blocks the entry repeater. | [MeshCore issue #3572](https://github.com/meshcore-dev/MeshCore/issues/3572) |
| Block by key, not name | A regional RFC (2026-10-12) says "Don't sinkhole based on name alone. Use public keys," and a commenter notes a spammer "can trivially change the display name." | [Colorado-Mesh organization PR #2](https://github.com/Colorado-Mesh/organization/pull/2) |
| Personal names | Colorado Mesh's companion name tool: "do NOT use your real name!", "Avoid special characters", an optional emoji that "should be unique and used across all your companions", and a suffix from the public key or a role. | [Colorado Mesh companion name tool](https://tools.meshcore.coloradomesh.org/companion_name_tool/) |
| Bots on channels | The Czech community page says bots and auto-responders do not belong in any channel, with one approved bot. A `#test` channel keeps test messages off Public. | [meshcore.cz channels](https://meshcore.cz/en:reference:kanaly) |
| Test messages | Greater Boston Mesh asks users to send tests on `#test`, not Public. Its name advice: pick a descriptive, reasonably unique name, and avoid very short or generic ones. | [bostonme.sh getting started](https://bostonme.sh/docs/MeshCore/meshcore-getting-started/) |
| Call signs | A ham-focused article found no amateur mode and no call sign field in MeshCore. | [hamradiofornontechies.com](https://hamradiofornontechies.com/meshcore-vs-meshtastic-ham-radio/) |
| Name length and emoji on channels | No community rule found beyond the 23 or 31 byte advert limit in section 1. | None |
| Gateways that post for many people | No norm found. Bridges exist (section 2) but no guide says how they should name posts. | None |

Gaps:
- A web search for r/meshcore threads on names returned no threads.
- The MeshCore Discord was not reachable for this review.
- The Colorado Mesh naming guide pages and the Bay Area channels page block automated reads. Only the Colorado name tool was read.
- meshcore.co.uk publishes posts on spam and on a signed "Public 2" channel, but its pages returned 403. That site belongs to the other party in the 2026 project split, not to the meshcore-dev project, per [Wikipedia: MeshCore](https://en.wikipedia.org/wiki/MeshCore), which flags its own sourcing. Its claims are not used here.

## 4. Risks

| Risk | Detail | Source |
|---|---|---|
| Impersonation | Any typed name can match a real local user's node name. Clients that link names to contacts (meshcore-web) then link the post to that person. | [meshcore-web issue #12](https://github.com/RByers/meshcore-web/issues/12), [payloads.md L276](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/docs/payloads.md?plain=1#L276) |
| Spam from an open hotspot | Anyone in Wi-Fi range can post. Every post enters the mesh through the repeaters in range of the hub. Operators trace spam by its first-hop repeater and block it there, so abuse through the hub can get that repeater path blocked for everyone who uses it. | [issue #3572](https://github.com/meshcore-dev/MeshCore/issues/3572) |
| Name-based blocking | With a typed name, a spammer changes the name each post and name blocks fail. With a fixed hub name in front, one name block silences every phone user of the hub. | [Colorado-Mesh PR #2](https://github.com/Colorado-Mesh/organization/pull/2) |
| Rate limits | MeshCore has no channel rate limit in the protocol. Tools set their own: hoplink 3 s between sends, meshcore-bot 30 s per user, meshcore.js 10 parts per 5 minutes per channel. | Section 2 sources |
| Airtime | Estimate below. A longer prefix adds an AES block (16 bytes) at a time. | Below |
| Message room | The prefix comes out of the 160 bytes. A 31-byte hub name plus `/`, a 10-byte typed name and `": "` leaves about 115 bytes. | [BaseChatMesh.h L8](https://github.com/meshcore-dev/MeshCore/blob/0ec9083/src/helpers/BaseChatMesh.h#L8) |
| Privacy | People type real names into forms. Community advice is not to use a real name on the mesh. | [Colorado name tool](https://tools.meshcore.coloradomesh.org/companion_name_tool/) |
| Legal, US ISM use | MeshCore in the US runs as an unlicensed Part 15 device in 902-928 MHz, per a ham-focused article. No source read for this review sets a name or ID rule for that use. | [hamradiofornontechies.com](https://hamradiofornontechies.com/meshcore-vs-meshtastic-ham-radio/) |
| Legal, if run under an amateur license | Part 97 bars "messages encoded for the purpose of obscuring their meaning" (97.113(a)(4)) and requires the call sign at least every 10 minutes (97.119(a)). Posts typed by unlicensed phone users are third-party traffic: the control operator must be "present at the control point and is continuously monitoring and supervising" (97.115(b)(1)). An unattended open hotspot does not fit that. | [97.113](https://www.law.cornell.edu/cfr/text/47/97.113), [97.119](https://www.law.cornell.edu/cfr/text/47/97.119), [97.115](https://www.law.cornell.edu/cfr/text/47/97.115) |

### Airtime estimate

This estimate uses the Semtech AN1200.13 time-on-air formulas, as [avbentem/airtime-calculator](https://github.com/avbentem/airtime-calculator) implements them; the Semtech document itself was not re-read. It uses the RT-4 US preset: SF7, 62.5 kHz, CR 4/5, 16-symbol preamble, explicit header, CRC on. Packet size is header, path length, channel hash, MAC and padded ciphertext, with an empty path. The figures are for the first send only. Each repeater sends the packet again.

| Name plus text (bytes) | Packet (bytes) | Time on air (ms) |
|---|---|---|
| 20 | 37 | 181 |
| 40 | 53 | 222 |
| 80 | 101 | 365 |
| 120 | 133 | 457 |
| 160 | 181 | 601 |

## 5. Options

Example: hub node name `TrailHub`, phone user types `Robin`, message `water at the north gate`.

| Option | Text on the air | Shows on other clients as | Effort | Risks |
|---|---|---|---|---|
| A. Person types a name | `Robin: water at the north gate` | Sender `Robin`. No sign it came through the hub. Same as hoplink's default. | Name field on the post form, a length cap, and removal of `:`, `[`, `]`. | Highest impersonation risk: any name, including a real neighbor's node name. Spammers rotate names, so name blocks fail. |
| B. Hub name only | `TrailHub: water at the north gate` | Sender `TrailHub`. Same as any companion owner's post. | Least. No name field. | Readers cannot tell phone users apart. Replies cannot address a person. One abuser can get `TrailHub` blocked for all users. The owner's node name carries every post. |
| C. Hub name plus typed name | `TrailHub/Robin: water at the north gate` | Sender `TrailHub/Robin`. Passes the meshcore-decoder rule (`/` is allowed). Not found in use. | Same as A, plus a shorter cap so the prefix fits. | Origin is visible, so readers know the name is unverified. An exact-name block misses a post when the typed part changes. Uses the most bytes. |
| D1. Hub name in front, person's name in the text | `TrailHub: Robin: water at the north gate` | Sender `TrailHub`, text `Robin: water ...`. This is what bridges on stock companion firmware produce (mesh-bridge; likely meshbridge too, with a `[MT]` tag in the text). | Same as A. | Clear origin. A name block on `TrailHub` stops all hub posts. The typed name is still unverified, but it is not in the sender slot, so name-to-contact links (meshcore-web) do not apply to it. |
| D2. Person's name with an origin tag | `Robin (TH): water at the north gate` | Sender `Robin (TH)`. Pattern from hoplink `sender_format` `short`. | Same as A. | Origin visible. Tag is short, so it is easy to fake by hand from any node. |
| D3. Bracket tag in the sender slot | `[TH] Robin: water at the north gate` | meshcore-decoder rejects a sender with `[` or `]` and shows the whole line as text with no sender. Not found in use as a sender. | Same as A. | Breaks sender parsing in at least one client. |
| D4. Signed posts | Text as in A or C, plus a signature packet | Clients without support show the text only. | High. Proposal only (issue #3597), no client support found. | Adds a second packet to each post; a commenter on the proposal objects to the airtime cost. |

Every option needs a send rate limit on the hub, because the hotspot is open. For scale, the tools in section 2 use 3 seconds between any two sends (hoplink) and 30 seconds per user (meshcore-bot sample config).

### Fit with community norms

Options C and D1 fit the norms found best. Community concern centers on impersonation and on spam that hides behind changing names (issues #3572 and #3597, Colorado-Mesh PR #2). C and D1 both show that a post came through the hub, so readers and operators can see the source and block it as one source. D1 is the pattern that existing companion-based bridges produce. C keeps the person's name in the sender slot but no source shows it in use. Option A matches hoplink's default but gives the most room to impersonate. Option B matches how bots post but loses who said what.

## Open questions for the owner

| ID | Question |
|---|---|
| Q1 | Which option (A to D4)? Answered 2026-12-12: D1. |
| Q2 | Post rate limit per phone and for the whole hub? |
| Q3 | Which channels may phones post to: Public only, a hub channel, or both? |
| Q4 | Should the post form warn people not to type a real name? |
