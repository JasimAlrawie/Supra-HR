# Changelog

## 0.1.1
- Fix Windows CI build: enable `rand_core/getrandom` so `OsRng` resolves
  for Argon2 salt generation; remove unused `supra-i18n` dependency
  from `supra-db`.

## 0.1.0
- Initial release: Arabic-first RTL Slint UI with runtime ar/en switching.
- Employees, attendance, leave, loans, payroll run/lock with Iraqi SS
  defaults (5%/12%), overtime, absence and cash-rounding to 250 IQD.
- CSV (BOM), RTL XLSX, bank file and payslip HTML exports with tafqeet.
- Argon2id auth, audit log, SQLite WAL, backup, demo company seed.
- GitHub Actions workflow: test + build Windows x64 portable ZIP and
  Inno Setup installer, SHA256 checksums, tag releases.
