# connect4-engine-macro

Internal procedural macros for `connect4_engine`.

This crate generates the supported board shape implementations for `W >= 4`,
`H >= 4`, and `W * (H + 1) <= 128`. It is not intended for direct use outside
`connect4_engine`.

When publishing, publish this crate before `connect4_engine` and keep both
versions aligned.

## License

This project is licensed under the GNU Affero General Public License v3.0 or
later (AGPL-3.0-or-later). See `LICENSE` in this package.