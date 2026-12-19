# Contributing

The hub is a proof of concept. Its code runs in a simulator on a Mac and has not run on its real board yet.

| Topic | State |
|---|---|
| Whether pull requests from outside are welcome | TBD (Brandon to fill) |
| How a change gets reviewed and merged | TBD (Brandon to fill) |
| Where to ask a question | TBD (Brandon to fill) |

## Before you change code

Read the [development guide](docs/development.md). It covers setup, the checks, the tests and how to add a page or a packet type. The [architecture document](docs/lora-hub/two-board-hub/two-board-hub-architecture.md) shows how the parts connect.

## What a change needs

1. Run `just ci`. It must end with "All checks passed."
2. Add a test beside the example test in the place you changed.
3. Use the conventional commit format for the commit message: `feat:`, `fix:`, `docs:`, `test:`, `ci:`, `chore:`.
4. Use invented names in test data, example data and screenshots.
5. Add a line to [`CHANGELOG.md`](CHANGELOG.md) for a change that a user or a developer can see.

GitHub Actions runs `just ci` on each push to a branch of this repo. A pull request from a fork does not start a run.

## Report a problem

- A bug or an idea: open an issue at https://github.com/bfaloona/esp32-hub/issues.
- A security problem: follow [`SECURITY.md`](SECURITY.md). Do not open a public issue.

## Conduct

The [code of conduct](CODE_OF_CONDUCT.md) applies to this project.

## License

The project uses the MIT license (see [`LICENSE`](LICENSE)).

| Topic | State |
|---|---|
| The license terms for a contribution | TBD (Brandon to fill) |
