// 예제 HTML → PNG (out/). 실행: node design/render.js
const { chromium } = require('playwright');
const path = require('path');
const pages = [['desktop', 1440, 900], ['components', 1440, 1000]];
(async () => {
  const browser = await chromium.launch();
  for (const [name, w, h] of pages) {
    const page = await browser.newPage({ viewport: { width: w, height: h }, deviceScaleFactor: 2 });
    await page.goto('file://' + path.join(__dirname, name + '.html'));
    await page.waitForTimeout(300);
    await page.screenshot({ path: path.join(__dirname, 'out', name + '.png'), fullPage: true });
    console.log('out/' + name + '.png');
  }
  await browser.close();
})();
