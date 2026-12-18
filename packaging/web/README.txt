Numerals in the browser
=======================

This folder is the whole web app: index.html and the pkg folder. Put it on any web server that
serves static files (it needs no server code) and open index.html through that server.

To try it on your own machine:

    python3 -m http.server 8000

then open http://localhost:8000/ in a browser. Opening index.html straight from disk does not
work: browsers will not load WebAssembly from file:// addresses.

Your song and settings are kept in the browser's local storage for the address you serve it from.
Files you open come from the browser's file chooser, and files you save are downloaded.
Sound packs are kept in the browser's cache storage, which needs https:// or localhost;
without it a pack lasts until the page is closed.

Source and license: https://github.com/nikkomiu/numerals (GPL-3.0-or-later)
