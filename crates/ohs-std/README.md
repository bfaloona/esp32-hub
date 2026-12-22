# ohs-std

Serves an [ohs](../../docs/hotspot-crates/README.md) app on a Mac or Linux computer over tokio. Each connection goes through the same request exchange a board runs, so a browser shows what a phone gets from the hotspot.

It replaces the web server only: there is no Wi-Fi network, DHCP or captive DNS. To try it, run this from the repo root and open http://127.0.0.1:8091/:

```sh
cargo run -p ohs-std --example hello
```

## License

MIT or Apache-2.0, at your choice: [`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE).
