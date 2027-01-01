# What Stays the Same

From version 1.0, these keep working until 2.0:

- **[Command-line options](commands.md)** and what they mean.
- **[Your config file](configuration.md).** Settings keep their names and meanings, and files from before 0.5.0 are still converted.
- **[`--json`](../scripts.md#json).** Fields may be added. `format` changes if anything else does.
- **[Keys](keys.md).** New ones may appear; those listed keep what they do.

Use `--json` in scripts: the layout of the screen and of the other output may change. So may the Rust library inside the package, which is only there for `ztl` itself. A newer version may need a newer Rust to build.
