---
name: volume-tools-web-e2e
description: Run Playwright browser checks on Volume Tools HTML pages, including help links, mobile layout and regressions.
---

Use Node.js 22+ and installed Chrome. Run `npm ci --ignore-scripts` in the checkout, then `./.agents/qa.ps1 web`. On Linux run `npm test`. Set VT_BROWSER to msedge if testing installed Edge.

The tests open local HTML files without logging into accounts. Use roles and visible text for assertions. Verify all anchors, headings, JavaScript errors and horizontal overflow at 360, 1280 and 1920 pixels. Inspect a failing case with `npx playwright test qa/web --workers=1 --trace retain-on-failure`. Keep traces and screenshots out of Git. Fix the cause and rerun the suite. Do not weaken assertions to hide a failure.

Playwright covers the HTML surfaces. For native egui and WASAPI checks follow volume-tools-qa. Log the browser, result and remaining gaps in docs/journal.md.

References: [Microsoft Playwright CLI](https://github.com/microsoft/playwright-cli) and [Anthropic webapp-testing](https://github.com/anthropics/skills/tree/main/skills/webapp-testing).
