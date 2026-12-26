const { test, expect } = require('@playwright/test');
const { pathToFileURL } = require('node:url');
const path = require('node:path');

test.use({ channel: process.env.VT_BROWSER || 'chrome' });

for (const file of ['faq', 'privacy']) {
  for (const width of [360, 1280, 1920]) {
    test(file + ' at ' + width + 'px', async ({ page }) => {
      const errors = [];
      page.on('pageerror', e => errors.push(e.message));
      await page.setViewportSize({ width, height: 800 });
      await page.goto(pathToFileURL(path.resolve('assets', file + '.html')).href);
      await expect(page.getByRole('heading', { level: 1 })).toContainText('Volume Tools');
      await expect(page.getByRole('heading', { level: 2 })).toHaveCount(9);
      const body = page.locator('body');
      for (const phrase of [
        'working Volume Tools virtual output', 'This installer does not install the driver',
        'without processing system audio', 'main 3D Sound switch', 'gear in the upper-right',
        'Amp controls restoration and Clean output controls peak safety', '316.23× (about +50 dB)', 'linked lookahead protection',
        'reduce the slider', 'Piper voices also download a verified 62 MB',
        'BOOST INACTIVE', 'Provider has 21 options', '20 choices each for Speech, Translate and Voice',
        '10 fixed profiles', '19 Piper voices', 'Fahrettin', 'Fettah', 'mBART-50', 'Riva Translate',
        'SambaNova', 'Scaleway', 'NVIDIA NIM',
        'Duck lowers the original audio', '0.75× to 2.00×', 'Smart Match', 'NLLB-200', 'Python 3.12', 'Paola (Italian)', 'Pokka Mini', 'Hy-MT3 7B', 'OpenRouter', 'Inference Providers permission', 'Local is the default',
        'PolyForm Shield 1.0.0', 'Earlier MIT grants remain valid', 'SysVAD driver uses MS-PL',
        'Shared WASAPI is tried first', 'fallback if supported', 'Code 52', 'low device volume', '24-bit PCM at 48 kHz', '32-bit float'
      ]) {
        await expect(body).toContainText(phrase);
      }
      await expect(body).not.toContainText(/play audio file|click\s+studio|\+100 dB|±0\.995|600%–1000%|RAW APO bypass/i);
      await expect(body).not.toContainText(/MyMemory|Auto \(online\)|All models|exceeds 30 GB|spoken dubbing output volume|dubbing voice boost/i);
      const overflow = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
      expect(overflow).toBeLessThanOrEqual(1);
      if (file === 'faq') {
        const links = page.locator('nav a[href^="#"]');
        await expect(links).toHaveCount(9);
        for (const link of await links.all()) {
          const hash = await link.getAttribute('href');
          await expect(page.locator(hash)).toHaveCount(1);
          await link.click();
          await expect(page.locator(hash)).toBeInViewport();
        }
      }
      expect(errors).toEqual([]);
    });
  }
}
