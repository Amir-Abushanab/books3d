---
"@books3d/core": minor
---

Links on a book's pages work. A press or tap on a link in the open pages' HTML follows it instead of turning the page, and the link's words are washed while the pointer is on them. The keyboard reaches the same links through the spread's text beside the canvas, and the one it is on is washed on the page. The copies laid over the page are no longer in the tab order: they were tabbable inside an `aria-hidden` layer. A link to `#id` turns the book to the page holding that id. New options: `links` (default `true`; `false` keeps the old behaviour, where a press on a link turns the page) and `onLink(link)`, which hears each link first and can take it over with `link.event.preventDefault()`. The washes take their colours from `--books3d-link-hover` and `--books3d-link-focus`.
