# Supra HR (سوبرا للموارد البشرية)

Native Windows desktop Human Resources & Payroll Management application written in **Rust** with **Slint UI** (Skia renderer) and embedded **SQLite** (WAL mode).

## Key Features

- **Bilingual Arabic (RTL) & English (LTR):** Instant runtime switching via Slint bundled translations (`@tr()` + `slint::select_bundled_translation`) and Rust-side `supra-i18n` catalog.
- **Exact-Integer Iraqi Dinar (IQD) Math:** All monetary values use `Iqd(i64)` with checked overflow arithmetic, basis-point percentage calculations, optional `250 IQD` cash rounding with balanced rounding delta, and Arabic/English *Tafqeet* (amount in words).
- **Configurable Iraqi Labor Defaults:** Pre-seeded non-oil private sector defaults aligned with Labour Law No. 37 of 2015 and Social Security Law No. 18 of 2023 (12% employer / 5% employee SS, 21 annual leave days, 1.5x/2.0x overtime, 2 weeks EOS gratuity per completed year). All rates are editable in Settings.
- **Local-First & Secure:** Embedded SQLite in WAL mode, online backup API with integrity checks, Argon2id password hashing, and immutable audit logs.
- **Reporting & Exports:** Right-to-left Excel (`rust_xlsxwriter`), UTF-8 with BOM CSV for Windows Excel compatibility, and printable bilingual HTML / Typst payslips.

## Workspace Layout

```text
supra-hr/
├── .github/workflows/
│   ├── ci.yml                # Format, Clippy, tests, PO check (windows-latest)
│   └── release-windows.yml   # Windows x64 MSVC release ZIP + NSIS installer
├── crates/
│   ├── supra-core/           # Pure domain models, Iqd math, safe formula AST, payroll engine
│   ├── supra-i18n/           # Arabic/English Tafqeet, BiDi isolate helpers, string catalog
│   ├── supra-db/             # SQLite WAL, migrations, repositories, audit logs, Argon2id, backup
│   ├── supra-reports/        # RTL XLSX, UTF-8 BOM CSV, bilingual payslip HTML & Typst source
│   └── supra-app/            # Slint UI (.slint), Light/Dark & RTL/LTR shell, background worker
├── packaging/installer.nsi   # NSIS Windows 64-bit installer script
└── translations/             # Bundled gettext PO files (ar/en)
```

## GitHub Actions (Windows 64-bit Build)

1. Push this repository to GitHub.
2. **CI** runs automatically on pushes/PRs to `main` using `windows-latest`, `dtolnay/rust-toolchain@stable`, and `Swatinem/rust-cache@v2`.
3. **Release Build:** Trigger manually from **Actions → Build & Release Windows x86_64 → Run workflow**, or push a version tag:
   ```bash
   git tag v0.1.0
   git push origin v0.1.0
   ```
   The workflow builds `target/x86_64-pc-windows-msvc/release/supra-app.exe`, packages a portable `.zip`, builds an NSIS installer (`SupraHR-Setup-0.1.0-x64.exe`), generates SHA-256 checksums, and publishes them as artifacts / GitHub Release assets.

## Licensing & Compliance Notes

- **Slint License:** Slint is dual-licensed (`GPL-3.0-only`, `Royalty-free 2.0`, or commercial `Slint-Software-3.0`). Ensure your distribution complies with the applicable Slint license tier and attribution requirements.
- **Legal Defaults:** Verify social security, income tax brackets, and labor policy rates for your jurisdiction (e.g., Oil & Gas, Public Sector, or Kurdistan Region) before running live payroll.
- **Default Login:** On first run, the app seeds a local administrator account:
  - Username: `admin`
  - Password: `ChangeMe!2026` *(change immediately in Settings)*
