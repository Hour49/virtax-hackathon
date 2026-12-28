import './wish'
import './how'
/* What stands further down is fetched when the first screen is there, or at once when the address leads to it. */
const rest = (): void => { void import('./main') }
if (/^#(p=|view=|into=|break|info|safe|any|against|engineers|run|kill|yours)/.test(location.hash)) rest()
else if ('requestIdleCallback' in window) requestIdleCallback(rest, { timeout: 2500 })
else setTimeout(rest, 1200)
