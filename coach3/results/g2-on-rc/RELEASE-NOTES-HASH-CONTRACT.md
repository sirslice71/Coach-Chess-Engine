# Unchanged 3.1 Kit: Release Notes Hash Contract

Release-prep remains 8be187e301062810d0acd5d743971f54d37ff70b. No publisher or kit modification.

publish.py validates notesSha256 against the bundled UNCHANGED template bytes before rendering. render() substitutes {{KS60_*}} values in memory. publish() writes filled notes to a separate temporary file for gh release create. Filled notes are not compared against the template hash.

Supply real values through --wins, --draws, --losses, --score and --elo. Do NOT manually edit the bundled template: a changed template intentionally fails checksum validation.

Green regression [50354036659](https://github.com/sirslice71/Coach-Chess-Engine/actions/runs/50354036659), source21a9a7883981251c4335c3a7c54641b6a77da24a: 12 tests (8 original, 4 new contract tests). Exact original artifact from run50344817310 was verified, not a regenerated kit. Filled preview and mocked publication succeed; template and manifest remain unchanged. All GitHub reads/writes and executable invocation in publication tests are mocked; no live publication I/O.

Checked kit SHA-256: e3681e07fdc86f0e8432a881b6355f704453d6091c277505038d99402755f99e
Template notesSha256: 19cb75ec4157eafdfb5ff4d3cac051036d3f48ea857472d6c54bd4b7de79225a

No tag, release, merge or release-prep branch change. Release remains on HOLD pending KS60 PASS and Sir's explicit tag approval.
