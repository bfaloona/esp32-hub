# RT-27: MeshCore node types and bridges
Status: research done 2026-12-17. No decision is pending.

MeshCore has three official roles and three example programs. Every bridge to another system comes from the community.

## Question

Which MeshCore node types exist, official or experimental? Which of them connect the mesh to other ways of communicating, serve more people than nodes, or give other styles of use?

Sources: upstream `meshcore-dev/MeshCore` at commit `0ec9083` (2026-12-10), with the `examples/` folder read through the GitHub API on 2026-12-17. Web pages read on 2026-12-17. Earlier repo research on multi-user tools: [`CF-3-post-names.md`](CF-3-post-names.md), section 2.

## Summary

| Point | Finding |
|---|---|
| Official roles | Three: companion, repeater, room server. |
| Other upstream programs | Three examples: simple sensor, simple secure chat, KISS modem. |
| Bridges to other systems | All from the community. None comes from the MeshCore project. |
| More people than nodes | Two patterns. One shared identity with names in the text, or one key per person on a room server. |
| IRC or Matrix | No MeshCore bridge found. |

## Upstream programs

The `examples/` folder holds six programs.

| Program | What it does | People per node |
|---|---|---|
| Companion radio (`companion_radio`) | One person's radio. A phone app drives it over BLE, USB or Wi-Fi. It sends and receives channel and direct messages under its node name. | 1 |
| Repeater (`simple_repeater`) | Relays packets to extend the mesh. It has no user. | 0 |
| Room server (`simple_room_server`) | A bulletin board on the mesh. Each user logs in with their own node key and a password. It stores posts and sends them to each user. It can also repeat, but guides advise against it. | Many, each with their own key |
| Simple sensor (`simple_sensor`) | Sends telemetry and alerts, and keeps time-series data. Release 1.18.0 added telemetry push. | 0 (data only) |
| Simple secure chat (`simple_secure_chat`) | A chat client typed over the serial port. It keeps up to 100 contacts and imports `meshcore://` contact cards. | 1 |
| KISS modem (`kiss_modem`) | Gives a host computer raw packets in KISS frames, the framing that packet-radio software uses. Extra commands let the host use the node's key to sign, encrypt and exchange keys, and set the radio. | Depends on the host |

## Community bridges and multi-user tools

| Kind | Examples | What it adds |
|---|---|---|
| MQTT gateways | Meshcore-Repeater-MQTT-Gateway (beta firmware, two-way, raw or decoded packets); meshcore-mqtt (Python, over TCP, serial or BLE); MeshCore-EastMesh room server (Wi-Fi, a web panel, an MQTT bridge, post sync between room servers); DutchMeshCore MQTT | Mesh traffic to and from internet services. Links meshes that radio cannot reach. |
| Meshtastic bridges | mesh-bridge, meshbridge (`[MT] name: message`), hoplink (also Discord) | Messages that cross between the two mesh systems |
| Chat-app bridges | meshcore-bot (one-way webhooks to Discord and Telegram, 30 s rate limit per user); mesh-api (Telegram, Discord and MQTT into the mesh) | Mesh messages in chat apps |
| BBS bridge | bpq-meshcore | Many BBS users behind one MeshCore radio, matched by the name before the colon |
| Web over the node's own Wi-Fi | serenity, DisAHRsterRadio-MeshCore, StoopNet, the LoRa Hub | Many phones behind one node |

A general chat bridge such as Matterbridge has IRC and Matrix support. Joined to an MQTT gateway, it might carry mesh messages to those systems. This is not tested.

## More people than nodes

| Pattern | How | Limit |
|---|---|---|
| Shared identity | The hub, bridges and bots post many people's words under one node name, with each person's name in the text. | Nobody can check the names in the text. |
| One key per person | A room server gives each user their own key, so the mesh can tell them apart. | Each user needs a MeshCore radio to log in. A phone on a hotspot does not have one. |

The LoRa Hub uses the shared identity pattern (CF-3 decision D1, `HubName: TypedName: text`).

## Gaps

- It is not clear which room server release is current. GitHub lists room server v1.19.0, dated 2026-12-03, but its changelog was not read. A Czech MeshCore wiki, last verified by its authors on 2026-11-04, lists 1.18.0.
- The community tools were read from their READMEs and release pages only. None was run.

## Sources

- [meshcore-dev/MeshCore](https://github.com/meshcore-dev/MeshCore) and [its releases](https://github.com/meshcore-dev/MeshCore/releases)
- [Room Server v1.16.0](https://github.com/meshcore-dev/MeshCore/releases/tag/room-server-v1.16.0), [Room Server v1.15.0](https://github.com/meshcore-dev/MeshCore/releases/tag/room-server-v1.15.0)
- [nodakmesh MeshCore releases](https://nodakmesh.org/meshcore/releases), [meshcore.cz versions](https://meshcore.cz/en:reference:verze)
- [D-Central MeshCore guide](https://d-central.tech/meshcore-guide/), [JRAT MeshCore guide](https://jrattechworks.com/meshcore-lora-mesh-network-guide/)
- [MeshCore-EastMesh](https://github.com/xJARiD/MeshCore-EastMesh) and [its MQTT bridge release](https://github.com/xJARiD/MeshCore-EastMesh/releases/tag/room-server-eastmesh-bridge-mqtt-v2026.11.2)
- [Meshcore-Repeater-MQTT-Gateway](https://github.com/jmead/Meshcore-Repeater-MQTT-Gateway), [meshcore-mqtt](https://github.com/ipnet-mesh/meshcore-mqtt), [DutchMeshCore MQTT](https://github.com/Dutch-MeshCore/DutchMeshCore.nl-MQTT)
- [meshcore-bot](https://github.com/agessaman/meshcore-bot), [mesh-api changelog](https://raw.githubusercontent.com/mr-tbot/mesh-api/main/CHANGELOG.md), [Mesh-Bridge](https://github.com/IceNet-01/Mesh-Bridge)
- [eastmesh/serenity](https://github.com/eastmesh/serenity), [DisAHRsterRadio-MeshCore](https://github.com/Pietwars/DisAHRsterRadio-MeshCore)
- [awesome-meshcore](https://github.com/meshcore-ita/awesome-meshcore)
- [Matterbridge](https://git.linux.ucla.edu/lug/matterbridge/src/commit/52fc94c1fe4f4615d776ce0c2a7e87c774e3cd53)
