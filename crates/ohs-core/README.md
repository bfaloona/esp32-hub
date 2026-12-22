# ohs-core

The shared part of the [ohs crates](../../docs/hotspot-crates/README.md), which run an offline Wi-Fi hotspot with its own pages. It is `no_std` with `alloc`, and has no hardware code and no sockets, so its tests need no board.

It holds the `App` trait and the request types, the HTTP head and form parsers, the captive-portal rules, the DNS answer, the lease list, the hotspot password and its flash record, and the request exchange over `embedded-io-async`. A runtime crate connects these to a network: `ohs-esp-hal` on a board, `ohs-std` on a Mac or Linux computer.

It has no chip features.

## License

MIT or Apache-2.0, at your choice: [`LICENSE-MIT`](LICENSE-MIT), [`LICENSE-APACHE`](LICENSE-APACHE).
