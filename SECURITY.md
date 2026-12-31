# Security policy

Derbe is a portfolio project, run by one developer. It's live at https://derbe.app.
If you find a security problem, please report it privately so it can be fixed before
it's made public.

## Reporting a vulnerability

Use **[Report a vulnerability](../../security/advisories/new)** on this repository's
Security tab. Only the maintainer sees the report.

Please don't open a public issue, pull request or discussion about it.

A useful report says:

- what the problem is and what someone could do with it
- the steps to reproduce it, or a short proof of concept
- the affected URL, endpoint, file or commit, if you know it

## What to expect

- An acknowledgement within 7 days.
- An assessment, and a plan for a fix, within 30 days.
- A credit in the advisory once it's fixed, if you'd like one.

This is a personal project, so there is no bug bounty.

## Supported versions

Only the latest commit on `main`, which is what https://derbe.app runs.

## Scope

In scope: this repository's code and configuration, and the deployment at
https://derbe.app.

Out of scope:

- Reports from automated scanners with no demonstrated impact
- Missing best-practice headers or settings with no practical exploit
- Denial of service, including load testing and brute force
- Social engineering, phishing, or physical attacks
- Third-party services Derbe uses (Hetzner, Resend, Anthropic, GitHub), which should be
  reported to those providers

## Testing guidelines

Good-faith research within these limits is welcome, and won't be treated as an attack:

- Use only accounts you were given, and don't access, change or delete other people's
  data. If you reach someone else's data by accident, stop and report it.
- Don't send email to real people, for example through invitations or password resets.
- Keep request rates low. Sign-in is rate-limited, and hitting the limit isn't a finding.
- Give a reasonable time for a fix before disclosing anything publicly.