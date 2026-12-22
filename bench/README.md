# Hardware checks (bench)

Checks for the two hotspot firmwares on the Heltec WiFi LoRa 32 V4, run with [rustyfarian-bench](https://github.com/datenkollektiv/rustyfarian-bench). The bench key `s3-heltec-v4` is local to this repo: the tool's own catalog has the V3 only.

| Check | Firmware | What it proves |
|---|---|---|
| `hello-hotspot` | the example firmware of the hotspot crates, in `examples/hello-hotspot` | country US, a WPA2 hotspot, no reset in 60 s, a phone joins and leaves |
| `hub-firmware` | the LoRa Hub | the same, and the hotspot password comes back from flash |

## Use

Needs `just`, `uv`, `espflash` and the ESP toolchain (`firmware` recipe in the `justfile`).

```sh
just bench-list                                       # load every check; no board needed
just bench-detect                                     # probe the ports; resets the board on each
just bench s3-heltec-v4 --unattended --port PORT      # the steps that need no person
just bench s3-heltec-v4 --attended --port PORT        # the join, the join page and the leave
```

Run the attended half yourself in a terminal: its questions read your keyboard. A full pass needs both halves. The board ends on `hub-firmware`.

`hello-hotspot` makes a new password at each flash. A phone that saved `ohs-hello` before can keep sending the old password and not ask for the new one, so forget the network on the phone before the attended half.

The tool builds with `just bench-build` and flashes with `just bench-flash` (app only, no monitor), so the saved messages and the hotspot password stay.

## Logs stay out of git

`bench/*/logs/`, `bench/*/results.jsonl` and `bench/bench.local.toml` are git-ignored. The logs hold the hotspot password and the board's MAC address. Do not copy them into a commit, an issue or a pull request.

## Last full pass

| Board | Date (both halves passed) |
|---|---|
| `s3-heltec-v4` | 2026-12-20, before `hello-hotspot` moved to `examples/` |
