# Supra HR — سوبرا للموارد البشرية والرواتب

Arabic-first (RTL) Iraqi HR & payroll desktop app for Windows 64-bit,
built with **Rust + Slint + SQLite**. All money is integer Iraqi dinars —
no floating point anywhere near a salary.

تطبيق سطح مكتب عراقي للموارد البشرية والرواتب، بالعربية أولاً مع دعم
كامل للاتجاه من اليمين لليسار، ويعمل على ويندوز 64-بت.

[icon](assets/icon.png)

## Get the Windows .exe from GitHub Actions

This repo ships a ready workflow: `.github/workflows/build-windows.yml`

1. Push this project to a GitHub repository (branch `main`).
2. Open the **Actions** tab → **Build Windows x64** → it runs automatically
   on every push (or press **Run workflow**).
3. When it finishes, download the **`SupraHR-Windows-x64`** artifact. It contains:
   - `SupraHR-Setup-x64.exe` — per-user installer (no admin needed)
   - `SupraHR-Windows-x64.zip` — portable version, just unzip and run `SupraHR.exe`
   - `.sha256` checksum files
4. To publish a versioned download page, push a tag:
   `git tag v0.1.0 && git push origin v0.1.0`
   The workflow then attaches the installer + ZIP to a GitHub Release.

The workflow first runs the full test suite and a translation-completeness
check on `windows-latest`, builds `x86_64-pc-windows-msvc` in release mode,
smoke-tests the produced `.exe` with `--self-test`, then packages the
portable ZIP and an Inno Setup installer.

## First run

- Login: **`admin` / `Admin@123`** — change it immediately in **Settings**.
- Press **Load demo data** (تحميل البيانات التجريبية) to explore with 12
  realistic Iraqi employees, attendance, a loan and a leave request.
- Language: **العربية / English** button (or `Ctrl+Shift+L`). Arabic is the
  default and the whole layout mirrors for RTL. Theme button toggles dark mode.
- Shortcuts: `Ctrl+1` … `Ctrl+5` switch pages.
- Data lives in `%LOCALAPPDATA%\SupraHR\supra-hr.db`
  (override with the `SUPRA_HR_DATA_DIR` environment variable).
  Exports go to `exports\`, backups to `backups\` inside that folder.

## What works today (v0.1.0)

- **Employees**: add/search/delete, Arabic + English names, departments
  (ADMIN/HR/FIN/OPS/SALES), basic salary + allowances, bank reference.
- **Attendance**: manual check-in/out against an 08:00–16:00 shift with
  15-minute grace; late, worked and overtime minutes computed automatically.
  A CSV importer for biometric-device exports is in `supra-reports`.
- **Leave**: ANNUAL (21 days) / SICK / UNPAID / MATERNITY requests with
  approval flow and pending counter on the dashboard.
- **Payroll**: monthly run with exact integer IQD math —
  social security **employee 5% / employer 12%** on (basic + allowances),
  overtime at 150% from attendance, absence deduction (basic/30 per day),
  loan installments capped at the remaining balance and at net pay,
  optional **cash rounding to 250 IQD** with the delta tracked,
  anomaly flags (negative net, missing bank account, high deduction ratio).
  Drafts can be recalculated; **locked runs are immutable** and locking
  applies loan deductions exactly once.
- **Loans & advances**: principal, monthly installment, remaining balance.
- **Exports**: payroll CSV (UTF-8 BOM so Arabic opens correctly in Excel),
  RTL Excel `.xlsx`, generic bank-transfer CSV, and print-ready bilingual
  payslip HTML with **amount in words (التفقيط)** — open and Ctrl+P to PDF.
- **Safety**: Argon2id password hashing, audit log table, WAL-mode SQLite,
  online backup button, integrity check, soft deletes.
- **i18n**: bundled gettext catalogs (`translations/ar`, `translations/en`)
  compiled into the binary; runtime language switching; Arabic-Indic digit
  conversion and BiDi-safe IQD formatting in `supra-i18n`.
- **Core engines** (tested, ready to surface in UI): safe pay-component
  formula evaluator (`BASIC * 0.10`, `MIN(...)`, no `eval`), progressive
  income-tax brackets, end-of-service gratuity estimate, leave accrual.

### Payroll example (verified by tests)

Basic 1,000,000 + allowances 250,000 → gross 1,250,000;
employee SS 5% = 62,500; loan installment 100,000;
**net = 1,087,500 IQD**; employer SS 12% = 150,000 (cost, not deducted).

## Architecture

| Crate | Responsibility |
| --- | --- |
| `crates/supra-core` | Integer `Iqd` money, payroll, attendance, leave, EOS, tax, formula engine. No I/O. |
| `crates/supra-i18n` | ar/en catalog, tafqeet (amount in words), digits, BiDi-safe formatting. |
| `crates/supra-db` | SQLite schema/migrations, repositories, Argon2 auth, audit, backup, payroll run + lock. |
| `crates/supra-reports` | CSV/XLSX/bank exports, payslip HTML, CSV import parsers. |
| `crates/supra-app` | Slint UI (`ui/app.slint`), callbacks, Windows icon/manifest, `--self-test`. |

The schema already includes branches, shifts, documents with expiry,
public holidays, roles/permissions, candidates, training and warnings
tables so the extended-HR modules from the blueprint can be added without
migrations breaking existing databases.

## Build locally (Windows)

```powershell
# Install Rust from https://rustup.rs (MSVC toolchain) + Visual Studio Build Tools
cargo run --release -p supra-app
cargo test --workspace
.\target\release\supra-hr.exe --self-test
```

Optional Skia renderer: `cargo build --release -p supra-app --features skia`
(default FemtoVG keeps CI builds fast and reliable).

After your first local build, commit the generated `Cargo.lock` for fully
reproducible builds (CI also uploads it as an artifact).

## Roadmap (from the blueprint)

Income-tax deduction wired into the run, EOS settlement screen, document
expiry alerts, recruitment/training/warnings UI, employee self-service,
multi-branch payroll, ZKTeco direct sync, code signing for the installer.

## Compliance note

Defaults reflect common Iraq private-sector practice (SS 5%/12%, 21 days
annual leave, 8-hour day) and are stored in the `compliance_profiles`
table so they can be adjusted. **Verify current labour/social-security law
and your sector's rules before filing or paying** — this software is a
calculation tool, not legal advice. Income tax is not deducted by default.

## License

MIT — see `LICENSE`.
