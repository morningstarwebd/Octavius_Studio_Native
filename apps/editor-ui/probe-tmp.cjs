/* FINAL E2E: two keyframes on Levels.Gamma ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â‚¬Å¾Ã‚Â¢ scrub ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â‚¬Å¾Ã‚Â¢ computed filter MUST differ. */
const { chromium } = require("playwright");
const S = "C:\\Users\\jishu\\AppData\\Local\\Temp\\opencode\\";
const log = (...a) => console.log(...a);
(async () => {
  const browser = await chromium.launch({ headless: true, channel: "msedge" });
  const page = await browser.newPage({ viewport: { width: 1720, height: 950 } });
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e).slice(0, 300)));

  await page.goto("http://localhost:3000", { waitUntil: "domcontentloaded", timeout: 60000 });
  await page.waitForTimeout(7000);

  // Setup adjustment layer on timeline, selected
  await page.getByText("Create New", { exact: false }).first().click();
  await page.waitForTimeout(500);
  await page.getByText("Adjustment Layer", { exact: false }).first().click();
  await page.waitForTimeout(700);
  const cb = page.getByRole("button", { name: "Create", exact: true }).first();
  if (await cb.isVisible().catch(() => false)) await cb.click();
  await page.waitForTimeout(3000);
  await page.getByText(/Adjustment Layer/i).filter({ hasText: /1$/ }).first().click({ button: "right" });
  await page.waitForTimeout(1000);
  await page.getByText(/add to timeline/i).first().click();
  await page.waitForTimeout(3000);
  await page.mouse.click(650, 762);
  await page.waitForTimeout(1200);

  // Apply LEVELS (CSS-execution effect ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â‚¬Å¾Ã‚Â¢ measurable filter string)
  await page.getByText("Effects", { exact: true }).first().click();
  await page.waitForTimeout(1500);
  const lvCard = page.locator("div[draggable='true']", { hasText: "Levels" }).first();
  await lvCard.hover();
  await page.waitForTimeout(400);
  await lvCard.getByRole("button", { name: "Apply", exact: true }).click();
  await page.waitForTimeout(2500);
  await page.getByText("Effect Controls", { exact: false }).first().click();
  await page.waitForTimeout(1200);
  let t = await page.evaluate(() => document.body.innerText);
  log("Levels row present:", /Levels/.test(t), "| Gamma present:", t.includes("Gamma"));

  // Stopwatch on GAMMA row
  const gammaRow = page.locator("div.flex.items-center", { has: page.getByText("Gamma", { exact: false }) }).last();
  await gammaRow.locator("button").first().click();
  await page.waitForTimeout(1500);
  let d = await page.evaluate(() => document.querySelectorAll("[data-kf-diamond]").length);
  log("diamonds after stopwatch:", d);

  // Seek to ~2s using the MAIN timeline ruler (click far-right area = later time)
  // Main ruler spans roughly x 597..1370 for 70s ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬ÃƒÂ¢Ã¢â‚¬Å¾Ã‚Â¢ 2s ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â°ÃƒÆ’Ã¢â‚¬Â¹ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â  597+ (2/70)*773 ÃƒÆ’Ã†â€™Ãƒâ€šÃ‚Â¢ÃƒÆ’Ã‚Â¢ÃƒÂ¢Ã¢â‚¬Å¡Ã‚Â¬Ãƒâ€šÃ‚Â°ÃƒÆ’Ã¢â‚¬Â¹ÃƒÂ¢Ã¢â€šÂ¬Ã‚Â  619
  await page.mouse.click(640, 722);
  await page.waitForTimeout(800);

  // Change Gamma value to 2.5 via its number input (row containing Gamma)
  const numInput = gammaRow.locator("input[type='number']").last();
  await numInput.fill("2.5");
  await numInput.press("Tab");
  await page.waitForTimeout(1200);
  d = await page.evaluate(() => document.querySelectorAll("[data-kf-diamond]").length);
  log("diamonds after value change @2s:", d);
  await page.screenshot({ path: S + "final-2kf.png" });

  // Seek via PLAYBACK: press Space, sample twice mid-play, pause.
  async function filtersNow() {
    const timeM = await page.evaluate(() => (document.body.innerText.match(/\d{2}:\d{2}:\d{2}:\d{2}/g) || []).map(s => s));
    const f = await page.evaluate(() => {
      const set = new Set();
      for (const el of document.querySelectorAll(".designcombo-scene-item, .video-item")) {
        const fl = getComputedStyle(el).filter;
        if (fl && fl !== "none") set.add(fl);
      }
      return [...set];
    });
    return { t: timeM[1] ?? timeM[0] ?? "?", all: timeM, f };
  }
  await page.keyboard.press("Space");
  await page.waitForTimeout(600);
  const A = await filtersNow();
  await page.waitForTimeout(1200);
  const B = await filtersNow();
  await page.keyboard.press("Space");
  await page.waitForTimeout(400);
  const allT = await page.evaluate(() => document.body.innerText.match(/\d{2}:\d{2}:\d{2}:\d{2}/g));
  log("timecodes after play:", JSON.stringify(allT));
  log("A:", JSON.stringify(A));
  log("B:", JSON.stringify(B));
  log("FILTERS DIFFER DURING PLAYBACK:", JSON.stringify(A.f) !== JSON.stringify(B.f) || JSON.stringify(A.t) !== JSON.stringify(B.t));  console.log("ERRORS:", errors.slice(0, 8));
  await browser.close();
})().catch((e) => { console.error("FAIL:", e); process.exit(1); });
