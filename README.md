# localegap

**Finds missing translations and broken placeholders in JSON language files.**

[![CI](https://github.com/Ibeneme/localegap/actions/workflows/ci.yml/badge.svg)](https://github.com/Ibeneme/localegap/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

```console
$ localegap locales
fr  66% translated
  missing (1):
    bye
  placeholders differ (1):
    cart.items: expected {count}, found {nombre}
ig  66% translated
  empty (1):
    cart.title
```

A missing key shows your users `cart.checkout.title`. A mistyped placeholder shows them `{nombre}`. `localegap` finds both before they do.

- **Missing and empty translations**, with a percentage for each language.
- **Placeholders that do not match:** `{name}`, `{{name}}`, `%{name}`, `${name}`, `%s`, `%d` and ICU messages.
- **Understands plurals.** Languages need different forms, so `items_few` in Polish is fine.

## Install

You need [Rust 1.85 or newer](https://rustup.rs). It is one small program that uses serde_json to read JSON.

```sh
cargo install --locked --git https://github.com/Ibeneme/localegap
```

## Usage

```sh
localegap locales             # compare everything with en
localegap locales --base fr   # compare with another language
localegap locales --only fr   # check one language
localegap locales --extra     # also fail on keys the base does not have
```

### In GitHub Actions

```yaml
- uses: actions/checkout@v7
- run: cargo install --locked --git https://github.com/Ibeneme/localegap
- run: localegap locales
```

Exit codes: `0` fine, `1` problems found, `2` something went wrong.

## Folder layouts

```text
locales/en.json          locales/en/common.json
locales/fr.json    or    locales/en/cart.json
                         locales/fr/common.json
```

## Limits

- JSON files only.
- Every `.json` file in a one-file-per-language folder is treated as a language.
- It checks that a translation exists, not that it is right.

## Related tools

- [git-grump](https://github.com/Ibeneme/git-grump) grades your commit messages, and grumbles about the bad ones
- [envowed](https://github.com/Ibeneme/envowed) finds undocumented environment variables
- [casetrap](https://github.com/Ibeneme/casetrap) finds file name case mistakes that break on Linux
- [git-stray](https://github.com/Ibeneme/git-stray) finds work that exists only on your computer
- [git-heavy](https://github.com/Ibeneme/git-heavy) finds what makes a repository big
- [mdsnag](https://github.com/Ibeneme/mdsnag) finds broken links in Markdown

## Contributing

Bug reports and pull requests are welcome. Please run this first:

```sh
cargo fmt && cargo clippy --all-targets -- -D warnings && cargo test
```

## License

[MIT](LICENSE)
