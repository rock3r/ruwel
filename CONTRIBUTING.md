# Contributing to Ruwel

**Open an issue before you write code**, unless the change is very small. Ruwel follows Jewel closely, so an idea that looks good can
still be wrong for it. The maintainers may say no, or may take a long time to answer.

A security problem goes to the maintainers in private. See [SECURITY.md](SECURITY.md).

## What fits

- **A difference from Jewel** in colours, sizes, states or behaviour. Say how Jewel does it, with a picture if you can.
- **A bug** on any system, with the steps to see it.
- **Documentation** that is wrong or hard to understand.

A new component must exist in Jewel. A bug in Jewel itself goes to
[JetBrains' issue tracker](https://youtrack.jetbrains.com/issues/JEWEL), and a bug in Rune to
[Rune](https://github.com/anomalyco/rune/issues).

## Build and test

You need git, [rustup](https://rustup.rs), a JDK and Python 3. The [README](README.md#requirements) has the details.

```sh
./setup.sh                                                            # once: gets Rune and Jewel, and applies the patches
cd rune-intui
cargo run -p ruwel-showcase --bin showcase                            # shows all components
cargo clippy --all-targets -- -D warnings && cargo test               # must pass before a pull request
```

`setup.sh` was run on macOS and Linux. Ruwel itself also builds and passes its tests on Windows, but the script was not tried there.

**The comparison with Jewel's pixels needs a Mac with a display** (`./run_parity.sh`). If you can't run it, say so in the pull
request. A maintainer runs it for you.

## Pull requests

- Do one thing in each pull request, and name its issue.
- Add a test that fails without your change. For a change that one can see, add pictures from before and after.
- Update the guide in `docs/` and the page in the showcase when they change.
- Write in plain English. A commit message is a plain sentence, without a prefix such as `fix:`.
- Don't put names of computers, paths of your home folder or other private data in files, commits or pictures. GitHub can
  [hide your email address](https://docs.github.com/en/account-and-profile/setting-up-and-managing-your-personal-account-on-github/managing-email-preferences/setting-your-commit-email-address).
- You can use AI tools. You must understand and check the result, and you are responsible for it.

GitHub runs no checks on a pull request yet. A maintainer runs them before the merge.

## License

Your contribution is under the [Apache License 2.0](LICENSE), as Ruwel is. You must have the right to give it. When you copy or port
code from another project, say so in the file, keep its license text, and add it to `NOTICE`.
