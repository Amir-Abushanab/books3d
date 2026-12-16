---
"@books3d/core": patch
---

The text over an open book's pages is no longer a tab stop. With its links out of the tab order (0.5.0), Chrome made the clipped layer itself keyboard-focusable, as a scroller with nothing in it to focus, so Tab from the book stopped on nothing before reaching its links.
