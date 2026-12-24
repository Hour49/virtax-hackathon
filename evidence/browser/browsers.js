import { chromium, firefox } from "playwright-core";

export const BROWSERS = {
  chromium: (options) => chromium.launch(options),
  // Playwright turns off the cookie rule that Firefox really ships with (5: cookies of other sites are
  // kept apart for each outer site).
  firefox: () => firefox.launch({ firefoxUserPrefs: { "network.cookie.cookieBehavior": 5 } }),
};
