# Security Policy

## Scope

`psefo` evaluates claims against local, frozen JSONL data and performs no network requests, database execution, or arbitrary code execution. Security issues of primary interest include:

- Parser or evaluator panics, unbounded memory growth, or denial of service on untrusted `.psefo` inputs.
- Integrity or hashing bugs in prints (`claim`, `measures`, `data`, `text`) that allow undetected tampering with frozen datasets or records.

## Reporting a Vulnerability

Please do not open a public issue for security vulnerabilities. Report them privately through GitHub Security Advisories for this repository, including a minimal `.psefo` or JSONL reproduction when possible.
