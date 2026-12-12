---
"@books3d/core": patch
---

A long shelf now draws every book in its view. It used to draw the 32 books nearest the one in hand, so a spiral bookcase of more than 32 books showed bare treads about a turn above and below that book (worse in a tall, narrow canvas), and the library's lit shelf was only 32 books wide. Books are now picked by whether they are in the view or near it, and drawn 32 at a time, in WebGPU and WebGL 2 alike. Shelves of up to 32 books draw as before.
