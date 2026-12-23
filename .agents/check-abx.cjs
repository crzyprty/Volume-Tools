// Run after prepare_abx.py. Chrome is muted. Automated answers are never listening data.
const { chromium } = require('@playwright/test');
const { pathToFileURL } = require('node:url');
const path = require('node:path');
const assert = require('node:assert/strict');

(async () => {
  const browser = await chromium.launch({ channel: process.env.VT_BROWSER || 'chrome', args: ['--mute-audio'] });
  try {
    const page = await browser.newPage();
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    await page.goto(pathToFileURL(path.resolve('target/spatial-audit/VolumeTools-ABX.html')).href);
    for (const width of [360, 800, 1280]) {
      await page.setViewportSize({width, height: 900});
      assert.equal(await page.evaluate(() => document.documentElement.scrollWidth > innerWidth), false);
    }
    await page.screenshot({path: 'target/spatial-audit/abx-preview.png'});
    assert.ok(await page.locator('#next').isDisabled());
    // Decode and play the three real embedded WAV buffers once, at accelerated speed.
    await page.evaluate(() => {audio.defaultPlaybackRate = 8; audio.muted = true;});
    for (let n = 0; n < 12; n++) {
      if (n === 1) {
        await page.evaluate(() => {audio.play = async function() { this.onended(); };});
      }
      for (const button of await page.locator('.play').all()) {
        await button.click();
        await page.waitForFunction(() => !playing);
      }
      assert.ok(await page.locator('#next').isDisabled());
      const answer = await page.evaluate(() => map[0] === map[2] ? 0 : 1);
      await page.locator('#guess button').nth(answer).click();
      await page.locator('#preference button').last().click();
      await page.locator('#next').click();
    }
    const result = await page.locator('#result').innerText();
    assert.match(result, /12 \/ 12 doğru/);
    assert.match(result, /Eşit · 12/);
    assert.deepEqual(errors, []);
    console.log('ABX UI passed · 3 widths, 3 decoded plays, 12 automated rounds');
  } finally { await browser.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
